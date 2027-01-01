# Using ByeTex from an AI agent

> **New here? Read [`AGENTS.md`](../AGENTS.md) first** — it's the cold-start guide
> to the repair loop. This document is the deeper technical reference (schema,
> jq recipes).

This document is for AI coding agents (Claude Code, Cursor, Codex, etc.) that
want to convert a LaTeX document to Typst as part of a larger workflow.

## Four invariants

1. **`byetex convert input.tex` exits 0 on success**, even when warnings are
   emitted. Inspect the sidecar JSON, not the exit code.
2. **Warnings live in `<stem>.warnings.json`** next to the `.typ`. The file
   is always written, even if empty (`[]`).
3. **Skills are reachable in two ways**:
   - `byetex skills list` and `byetex skills read <name>` from the CLI.
   - `skills/<name>/SKILL.md` in the release archive (or this repo).
4. **The output `.typ` is always written.** Even if some constructs are
   unconvertible, ByeTex emits something — possibly with `#text(red)[\foo]`
   placeholders — and points you at the warning + skill needed to repair it.

## Quickstart

```bash
# Install the latest release (resolves your platform automatically):
curl -fsSL https://raw.githubusercontent.com/zeyuyang42/ByeTex/main/install.sh | sh

# Convert:
./byetex convert paper.tex

# Inspect:
cat paper.warnings.json | jq '.[].category.kind' | sort | uniq -c
typst compile paper.typ
```

## Workflow

When the goal is **"make it compile"**, the [diagnose-first repair loop](#repair-loop)
below is the headline path — `byetex diagnose` compiles the output and maps each
error back to its LaTeX fragment + skill. The `convert` + `warnings.json` flow shown
here is the lower-level path for inspecting conversion gaps that compile but render
approximately.

```
   ┌─────────────────┐       ┌─────────────────┐       ┌─────────────────┐
   │  paper.tex      │──────▶│ byetex convert │──────▶│  paper.typ      │
   └─────────────────┘       └─────────────────┘       │  paper.warnings.│
                                      │                │      json       │
                                      ▼                └─────────────────┘
                             ┌─────────────────┐                │
                             │ byetex skills  │                │
                             │ read <suggested>│◀───────────────┘
                             └─────────────────┘
                                      │
                                      ▼
                             Edit paper.typ at the warned ranges
                                      │
                                      ▼
                             typst compile paper.typ
```

1. Run `byetex convert input.tex`.
2. If `input.warnings.json` is `[]`, you're done — `typst compile` and move
   on.
3. Otherwise:
   1. Group warnings by `category.kind`.
   2. For each kind, read the file named by `suggested_skill` (when set).
      That skill explains the resolution pattern.
   3. Apply edits to the `.typ` at the byte ranges given.
   4. Re-run `typst compile input.typ`.

## CLI subcommands

Every capability is a `byetex` subcommand:

| Command             | Purpose                                                        |
|---------------------|----------------------------------------------------------------|
| `convert`           | Convert a `.tex` file or project, write `.typ` + sidecars.     |
| `diagnose`          | Compile the output and map each typst error to its LaTeX fragment + skill. |
| `doctor`            | Stage-0 oracle: compile the *input* with tectonic to tell a broken source from a ByeTex bug. |
| `compile`           | `typst compile` a `.typ`/`.tex` → PDF with **structured** errors `{ok, errors, pdf_path}`. |
| `render`            | Render to per-page PNGs at a DPI → `{ok, errors, image_paths}` (visual inspection / grading). |
| `explain`           | Per-node LaTeX → Typst map — "why did this LaTeX emit this Typst?". |
| `skills list`       | List bundled skills (`name`, `description`).                   |
| `skills read`       | Read a skill's full markdown body.                             |
| `agent-brief`       | `convert --compile` — folds a real `typst` log into the brief. |
| `review`            | Build a visual grading packet (truth↔typst page images).       |
| `export`            | Typst paper → LaTeX in a journal's class (`-j ieee`, `--list`); also moves a `.tex` to another journal. Prints the path of the `.tex`, and `note:` lines on stderr. See [`export.md`](export.md). |
| `corpus`            | Harvest / run the regression corpus.                           |

## Reading `warnings.json`

The complete JSON schema is at [`warnings.schema.json`](warnings.schema.json).
A minimal recipe:

```bash
# Total warnings
jq 'length' paper.warnings.json

# Group by category
jq 'group_by(.category.kind) | map({kind: .[0].category.kind, count: length})' paper.warnings.json

# Pretty-print warnings with their skill suggestions
jq '.[] | {line: .range.start_line, kind: .category.kind, skill: .suggested_skill, snippet}' paper.warnings.json
```

Categories you will see:

- `unsupported_command` — a backslash command outside the v1 subset (e.g. `\marginpar`, `\title`).
- `unsupported_environment` — a LaTeX environment outside the v1 subset.
- `custom_macro` — `\newcommand` / `\def`. Rare path; ByeTex passes them through.
- `tikz` — TikZ picture; CeTZ migration recommended.
- `parse_error` — tree-sitter could not parse that region.
- `ambiguous_math` — math command without a Typst equivalent. The `.typ` will
  contain a `#text(red)[\foo]` placeholder at the position. Read
  `byetex skills read byetex-math`.
- `unknown_package` — `\usepackage{...}` with no known mapping.
- `drop_only` — benign drop, already handled.
- `needs_manual_review` — converted approximately; verify against the original PDF.

## Recovering from `parse_error`

These usually come from:

- Mismatched `{` / `}` in the original `.tex`.
- `\verb` with unusual delimiters.
- Custom `\def` that produces unbalanced output.

Read `byetex skills read byetex-parse-error` for the full procedure.

## Repair loop

When a converted `.typ` does not compile, use `byetex diagnose` to drive a
targeted fix cycle. For the full procedure read the bundled skill:

```bash
byetex skills read byetex-repair-loop
```

Outline:

```
byetex diagnose paper.tex
  → paper.typ + paper.diagnostics.json  (per error: src_fragment, typ_region, skill_name)
  → for each error: read skill, edit paper.typ
  → typst compile paper.typ  ──(errors?)──┐
        ▲                                  │ loop until clean
        └──────────────────────────────────┘
```

Key rule: **do not re-run `byetex diagnose` between edits** — it overwrites
`paper.typ` from source, discarding your fixes. Use `typst compile paper.typ`
to iterate; re-run `diagnose` only to start over from the LaTeX.

## When ByeTex isn't enough

If too many warnings have `needs_manual_review` and you can't make progress,
the best escape hatch is to render the original LaTeX fragment to PDF/SVG
using `pdflatex` or `tectonic`, then `#image("frag.pdf")` from Typst. This is
documented in `byetex-unsupported-environment.md`.
