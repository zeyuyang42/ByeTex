# Changelog

Notable changes to ByeTex. Format loosely follows
[Keep a Changelog](https://keepachangelog.com); versions follow semver.

## [0.7.4] — unreleased

### Added
- **`byetex export`: a Typst paper as LaTeX in a journal's own class.** 65 journal
  formats (`--list`), with title page, live references and citations, native
  equations, tables, theorems, algorithms and a `.bib` file. A `.tex` input moves a
  paper from one journal to another. The Typst compiler is built in, which needs
  Rust 1.92; `--no-default-features` leaves it out. See `docs/export.md`.

### Changed
- The release binary grows from about 6 to 49 MB (21 MB to download), because the
  Typst compiler and its fonts are inside. Start-up and `convert` are as fast as before.
- Release archives carry `NOTICE` and `THIRD-PARTY-LICENSES.txt`, the licence texts of
  everything in the binary.
- Without the exporter the lowest Rust version is 1.85; the 1.84 stated before had not
  worked since a dependency moved on. Install from source with `--locked`.

### Fixed
- **Text that disappeared without a warning when converting LaTeX:** a table cell in
  braces after a rule or a row end, number columns (`S`, `D`) and own column types, a
  caption whose algorithm holds a reference, and a `\label` inside a title or caption.
  Also the text, code and formulas of a float without a picture (a grey box stood
  there), the content of `\makebox`, `\parbox` and `\hyperref` with options, and
  `listing` floats.
- **More text that disappeared without a warning:** what stands in braces after a
  command that takes none (`\quad {text}`, `\textbf{a} {text}`, `\color{gray}{text}`,
  `\\ {text}`), everything in `\begin{small}`, `\begin{bfseries}` and the like,
  a `restatable` theorem and its repetition, the title of a `tcolorbox`, code in
  panels, and the lines after `\\` in `\author`.
- **Authors with marks** (`Ann$^{1}$, Bo$^{2,3}$ \\ … \\ $^{1}$Univ One`) get all their
  addresses, and the names of a second line are no longer lost.
- **`\NewDocumentCommand`:** its arguments and `\IfValueTF` are read. Until now `#1` and
  `IfValueT` were printed, and table cells and formulas made with such a command were
  empty.
- **Text that does not belong there is gone:** what stands behind `\endinput`, and the
  length behind `\vskip`, `\hskip` and `\kern`.
- **A quote, a centred line or a box begins its own paragraph**; its text was glued to
  the sentence in front (`One.Two`).
- **`minted`** is code, also with options and with LaTeX in it.
- **`\bigl(` without its `\bigr)`**, `\left…\right` spread over a macro's argument, and
  `$a$$b$` no longer spoil the formulas, tables and headings around them.
- **`\crefrange{a}{b}`** prints both references.
- **A theorem stated once more** with `\renewcommand{\thetheorem}{\ref{…}}` keeps its number.
- **A work cited in a field of a `.bib` entry** is named there, as in `Lovelace et al. (2024)`.
- **Files read with `\input` are treated like the main file:** theorems there had no
  "Theorem 1" in front, and the lines of an `align` no numbers of their own.
- **Labels keep their numbers:** `\ref` to a list item, an algorithm line or a second
  label of the same equation prints the number LaTeX prints.
- **Papers that did not compile:** `\path{...}` in a table cell, and a BibTeX month
  with its day in front (`month = {02 Jul}`).
- **Formulas as LaTeX sets them:** braces that only group are no longer printed
  (`{\leq}`, `1{,}000`), `\in^\theta` keeps its scripts beside the relation,
  `\left|…\right|` and `\left\{…\right\}` stretch, an `array` is a matrix with its
  rules and not a list of cases, `\hspace{2cm}` is 2 cm wide, and a word in
  `\mathsf` is one word. `\sqrt[3]{x}` keeps its degree, `\boxed`, `\pmod` and
  `\not` are set, `x^\frac{1}{2}` is one exponent, and a comma in `\mathtt{a,b}` no
  longer ends the argument.
- **Code keeps its characters:** `\texttt{a\_b}` printed the backslash.
- **LaTeX files in Latin-1 or Windows-1252 are read**, and a file with an argument or
  an environment that never ends stops `byetex export` with the line of the fault.
- **Beamer decks rendered at roughly twice their real physical size.** touying's
  `aspect-ratio:` only selects a Typst presentation *preset* —
  `presentation-4-3` is 280x210mm and `presentation-16-9` is 297x167mm, against
  the 128x96mm and 160x90mm slides beamer actually produces — so every deck came
  out 1.9-2.2x oversize in each dimension, and the metropolis theme's 20pt body
  text with it. That is not merely cosmetic: an absolute length keeps its value
  while the page around it grows, so a `\includegraphics[width=6cm]` that covers
  47% of a real slide covered 21% of ours. `aspectratio=1610` and `=149` were
  additionally mapped onto `presentation-16-9`, giving the wrong *shape* as well
  as the wrong size. Decks now pin `config-page(width:, height:)` to beamer's own
  slide size — measured from a tectonic render of each `aspectratio=` option, not
  derived from the ratio digits, since beamer's 14:9 is 140x90mm and its "1:1.41"
  is 148.5x105mm — and restate beamer's body size (11pt default, or the class
  option; beamer accepts 8-20pt where the standard classes take 10/11/12pt). The
  body size is what rescales the deck as a whole, because the theme's margins,
  header, footer and chrome are all em-derived. All eight of beamer's tabled
  sizes are covered, including `aspectratio=2013` (140x91mm, which follows no
  rule), and an unlisted value now takes beamer's computed fallback — height
  fixed at 96mm, width scaled by the digits split down the middle — instead of
  silently becoming 4:3. `aspectratio = 169` with spaces around the `=` is
  honoured too. Across the corpus's 4 decks the page-area ratio against truth
  goes 4.79/4.79/3.45/3.45 to 1.00, the body-font ratio 2.00/1.84 to 1.00, and
  leading 1.44/1.53 to 0.96/0.98; `gh-bard-metropolis` and `gh-mtheme-demo` are
  promoted out of `known_bad` for `layout_body_font_ratio` in
  `scripts/layout_floors.json` accordingly.
- **LaTeX spacing commands inside `\text{}` rendered as visible backslashes.**
  `\ `, `\,`, `\;`, `\quad` are spacing in LaTeX but literal characters inside a
  Typst string, so `\text{ a.e.\ in }\Omega` rendered `a.e.\ inΩ` — a stray
  backslash mid-sentence, and the next symbol glued on because the argument was
  also trimmed of LaTeX's real edge spaces. 24 corpus papers, 197 occurrences,
  invisible to `byetex diagnose` (its leak scan reads the body, never inside an
  emitted string). `\mathrm`/`\mathnormal` share the emit path but are MATH mode,
  where LaTeX ignores whitespace, so they keep trimming.
- **A `\ref`/`\cite` inside a TABLE CELL rendered as dead literal text.** The
  per-cell escaper runs over already-emitted content and escapes `@` — correct
  for an `@` that came from the source (an email in a cell must not become a
  Typst reference) but wrong for a token ByeTex itself emitted, so
  `[see Fig.~\@fig:a]` printed "@fig:a" and never resolved. 19 corpus papers,
  258 occurrences. The token is now marked at the emit site, where it is known
  to be ours, so a source `@` is still escaped. Refs reached through a macro
  (`\figref{x}`) or a font wrapper (`{\bf \ref{x}}`) are covered too, as are
  nested tables (whose cells are escaped twice).
- **`align` numbered only once, shifting every later equation number.** LaTeX
  numbers EVERY line of `align`/`gather`/`eqnarray`/`flalign`; ByeTex emitted one
  Typst block, so it got one number and everything downstream was wrong for the
  rest of the document — a reference to "(21)" landed on equation 19. Corpus-wide
  that was 32 papers and 472 lost numbers (one paper lost 187). Such a document
  now pulls in `@preview/equate` in per-line mode, conditionally, the same way
  multi-caption floats pull in `@preview/subpar`. `\nonumber`/`\notag` lines are
  revoked so they stay unnumbered, and `equation`/`multline` — which LaTeX numbers
  ONCE even with a `split`/`aligned` body — keep a single number.
  Known limitation: a `\label` inside an align still resolves to the block's
  FIRST line rather than its own line. Numbers are right and every reference
  resolves; exact per-line label binding is a follow-up.
- **`Fig.~\ref{x}` rendered "Fig. Figure 3".** LaTeX's plain `\ref` prints the counter
  only, but ByeTex mapped it to Typst's `@key`, which auto-prepends the target's
  supplement — so the extremely common `Fig.~\ref{}` / `Section~\ref{}` / `Table~\ref{}`
  idiom came out with a doubled prefix. `\eqref` and cleveref's no-prefix `\labelcref`
  had the same defect — `\eqref`'s in a louder form:
  `(@key)` rendered "(Equation 1)" instead of "(1)". Both now emit the empty-supplement
  shorthand `@key[]` (and `#ref(<key>, supplement: none)` inside math). `\cref`, `\Cref`
  and `\autoref` do print a prefix in LaTeX, so they keep the bare `@key`.
  Two incidental wins: the self-terminating form no longer needs the adjacency space
  that turned `\ref{a}--\ref{b}` into "1 –2", and it can't be absorbed by a closing
  `_`, so `\emph{… \ref{x}}` keeps the compact shorthand.
- **`\begin{cases}` rendered literal square brackets.** Each row was wrapped in
  `[...]` to stop internal commas being read as `cases()` argument separators —
  correct in Typst *markup*, where that is a content block, but in **math mode**
  `[`/`]` are literal bracket glyphs. Every case row therefore rendered as
  `[1 quad "if" x > 0,]`, brackets and all (22 corpus papers, 123 occurrences).
  Rows are now escaped and then comma-protected — a top-level comma becomes the
  quoted string `","`, the same idiom already used for `;` — and emitted bare.
  The `&` column separator is also kept as Typst's own rather than flattened to
  `quad`, restoring LaTeX's value/condition alignment. The same defect in the
  `\left\{\begin{array}{ll}…` piecewise idiom is fixed alongside it.
  Nothing flagged this: the wrong output compiles perfectly well, so it was
  invisible to `warnings.json`, to `byetex diagnose`, and to the compile gate.

## [0.7.3] — 2026-07-26

### Fixed
- **TikZ pictures were dropped silently.** No placeholder, no warning —
  `warnings.json` came back `[]`. That broke the documented "anything ByeTex can't
  translate becomes a visible placeholder plus a structured warning" guarantee on the
  most common untranslatable construct in academic LaTeX: a paper whose figures are
  TikZ lost them with zero signal. A `tikzpicture` now leaves a marked placeholder and
  a `tikz` warning, which also makes the bundled `byetex-tikz-to-typst` skill reachable
  via `suggested_skill` for the first time — the category was never constructed.
- **Converting a file read every other `.tex` in its directory.** `plan_project`
  harvested `\ref` targets from the whole parent directory, and flat
  `byetex convert paper.tex` routes through it, so converting a paper in a directory
  holding unrelated LaTeX projects injected THEIR label keys as hidden anchors (measured:
  145 junk lines in a 16-line document). It also meant the same input produced different
  output depending on its neighbours. The harvest is now scoped to the entry file's
  `\input` closure; pointing at a directory still scans the whole declared project.

### Changed
- `--no-toml` is hidden and documented as a no-op: `typst.toml` generation is disabled
  (`derive_manifest` returns `None`), so the flag never did anything. `typst.toml` is no
  longer listed as project-mode output.
- Release archives now bundle `skills/`, which the README and `docs/for-agents.md`
  already promised. `cargo install byetex` and `brew install` are no longer advertised —
  neither has ever existed.

## [0.7.2] — unreleased

### Fixed
- **Table rules are drawn where the LaTeX declares them** (backlog O1). The emitter drew
  a fixed booktabs shape — top, one rule after the first row, bottom — regardless of the
  source, so every mid-table `\midrule` group separator collapsed into a single rule and
  a `\midrule` after a two-row header landed a row early. Corpus 2605.22821 declares 91
  full-width rules and got 45; it now emits exactly 91, plus all 11 `\cmidrule` spans.

  The row a rule follows now comes from the SAME split the emission loop iterates: the
  rule commands emit sentinels into the rendered body while it is being emitted, and
  `emit_tabular` reads them back out of its own row split. The previous attempt derived
  the index from a second raw-byte scan of the source counting `\\`, which is unsound in
  both directions — `\tabularnewline` is a `\\` synonym the scan misses, `\\` inside
  `\makecell{a \\ b}` is a line break within one cell rather than a row separator, and
  `\newline` in a cell makes emitted rows outnumber source breaks (97 tabulars across 24
  corpus papers were miscounted). The unsound scan (`parse_cmidrule_rules`) is deleted.
- `\cmidrule{a-b}` written without a `(trim)`/`[width]` prefix produced no rule at all:
  tree-sitter absorbs the `{a-b}` group into the command node, so the trailing-source scan
  never saw it (corpus 2605.22507, 8 occurrences).
- A row that collapses to no cells — the standard `\multirow` placeholder row — no longer
  swallows the rules declared at the boundary after it, which dropped the `\bottomrule` of
  any table ending in one.

## [0.7.1] — unreleased

### Fixed
- **A table whose header is ruled by `\cmidrule` got a full-width line drawn straight
  through it.** The emitter injected a "header rule" after the first row of ANY ruled
  table, so `\cmidrule(lr){2-3}` produced its correct partial rule *plus* a spurious
  full-width one. `\cmidrule` appears in 23 of the 59 corpus papers, 224 times. The same
  heuristic also gave a plain `\toprule`/`\bottomrule` table an inner rule LaTeX never
  draws. It is now gated on the source actually declaring a full-width inner rule
  (`\midrule` / `\hline`).

  Rules are still drawn in the canonical booktabs positions rather than where the source
  puts them — a `\midrule` after a two-row header, or between two data groups, still
  lands after the first row. Placing them faithfully needs a row index shared with the
  emitter's own row split; deriving one from a second raw-byte `\\` scan is unsound
  (`\tabularnewline` is a `\\` synonym the scan misses, `\newline`-in-cell makes emitted
  rows outnumber source breaks, and `\\` inside `\makecell{…}` is not a row break at
  all — 97 tabulars across 24 corpus papers are miscounted that way). Tracked as a
  separate backlog item.

## [0.7.0] — unreleased

### Fixed
- **Multi-file projects lost most of their body.** The pre-parse guard that neutralises
  `_` inside `\label`/`\ref`/`\cref` keys (0.6.67) ran only on the entry file, so every
  `\input`ed file was still parsed raw and kept hitting the tree-sitter cascade it was
  written to fix — the chapter-per-file layout `--project` mode exists for. The same
  guard now runs on included files, on local `.sty`/`.cls` expansion, and on the three
  project pre-scans (macros, referenced labels, `\chapter` detection), which previously
  harvested nothing from a file whose parse had collapsed.
- **A non-ASCII verbatim delimiter panicked the whole conversion.** `\verb§…§`,
  `\verb*`, `\path`, `\lstinline` and `\mintinline` read the delimiter as a single byte
  and then sliced the source at `byte + 1`, landing mid-codepoint (`byte index N is not
  a char boundary`, exit 1, no output). Delimiters are decoded as chars now, and
  `safe_copy` widens to enclosing char boundaries rather than panicking.
- **A `.bib` registered twice was materialised EMPTY**, breaking every citation. The
  `@key`-dedup state is shared across `.bib` files, so a second copy of the same
  destination found every key already seen and wrote an empty file over the good one.
  Assets now dedupe on (source, destination).
- **A repeated `\bibliography{}` / `\printbibliography` emitted two `#bibliography(…)`
  calls**, which Typst rejects outright ("multiple bibliographies are not yet
  supported") — the generated project could not compile at all. Only the first is
  emitted; the rest warn.
- **A float body that rendered as several expressions produced invalid Typst.** A
  `\vspace{-0.3cm}` ahead of a `tabular` yielded `v(-0.3cm)#table(…)` in code position
  ("the character `#` is not valid in code", corpus 2605.22507). Leading spacing calls
  are dropped and any remaining multi-expression body is wrapped in a content block.
- **`diagnose --project --out DIR` silently deleted the contents of a user-named
  directory** — it hardcoded the overwrite that `convert --project` gates behind
  `--force`. `diagnose` now has `--force` too; the default byetex-owned
  `<stem>.typst-project/` still regenerates itself so the repair loop is unaffected.
- **`diagnose` destroyed a pre-existing PDF beside the `.typ`.** It compiled to
  `<stem>.pdf` and then removed it, so `byetex diagnose main.typ` — documented as a
  non-destructive in-place scan — deleted the user's `main.pdf`. The scratch PDF now
  goes to a temp directory.
- **Symlinked directories were invisible to the whole project pre-scan.** The walk
  tested `is_dir()` before `is_symlink()`, and `symlink_metadata` reports a
  symlink-to-directory as neither a dir nor a file, so such entries fell through both
  arms and their macros/labels/chapters were silently dropped. Symlinked directories are
  now followed (cycle- and size-bounded), matching what `\input` resolution already did.
- **A directory with more than one `\documentclass` was unconvertible.** That is the
  normal shape of a real LaTeX repository (a root `main.tex` beside an `examples/` or
  `templates/` tree) and it hard-failed 5 of the 60 corpus projects. `detect_entry_file`
  now prefers the shallowest candidate, then `main.tex`, and only reports an ambiguity
  when neither singles one out.
- **`byetex review` could grade against a random figure PDF.** The cached-truth probe
  returned the first `.pdf` `read_dir` happened to yield, so a paper shipping figure PDFs
  at its root (8 corpus papers do) was compared against a one-page plot —
  non-deterministically, since `read_dir` order is unspecified. Only `<entry-stem>.pdf`
  counts now.
- **Stale page PNGs from an earlier render were reported as current output.**
  `render_typ` / `rasterize_pdf` globbed their output directory afterwards, so a
  document that got shorter still reported the older, longer page list into the grading
  packet. Matching PNGs are cleared first.
- **The refkey sentinel leaked into `warnings.json`.** Warning snippets are cut from the
  neutralised source, so they carried a raw `U+001F` where the author wrote `_` — making
  the snippet ungreppable against the real LaTeX, on the surface agents are pointed at
  for repairs. Snippets, messages and reasons are restored along with the Typst output.

### Removed
- **The MCP server (`byetex serve`) and the `byetex-mcp` crate.** Every MCP tool was a
  1:1 thin wrapper over `byetex-core` — the same functions the CLI already exposes
  (`convert`, `diagnose`, `validate`, `compile`, `render`, `explain`, `skills`) — so it
  added no capability, only surface area and the `rmcp` / `tokio` / `schemars`
  dependencies. Agents (including Claude Code) drive the CLI directly; its structured
  JSON sidecars (`warnings.json`, `diagnostics.json`, `doctor.json`) and structured
  compile errors already make it agent-first. The Claude Code plugin now bundles the
  repair/grading skills only (it no longer auto-registers an MCP server), and stock
  `cargo install` / release binaries are leaner (no MCP dependency tree). No conversion
  capability is lost.

## [0.6.74] — unreleased

### Fixed
- `\twocolumn[top-matter]` (and `\onecolumn[…]`) no longer leak their optional-argument
  brackets and `\vskip` residue into the body. tree-sitter parses the optional `[…]` as
  detached document-level siblings (a bare `[` token, the title/author commands, an
  optional `\vskip`, a bare `]`); the title block is captured and re-emitted as a spanning
  float, but the `[…]` delimiters + `\vskip` leaked as a stray `\[ … 0.3in … \]` block
  between the abstract and the first section (corpus 2605.22579, 2606.12411). The new
  handler renders that span into a discarded buffer so the title/author captures still run
  while the delimiters/residue are dropped. Targeted emit-level fix (no parser change), per
  the byte/sibling-scan altitude the lowering-IR analysis established for detached-arg quirks.

## [0.6.73] — unreleased

### Changed
- NeurIPS, ICML, ICLR and ACL papers now render their body in **Libertinus Serif**
  instead of New Computer Modern. All four styles set their body in **Times**
  (NeurIPS `\rmdefault{ptm}`, ICML newtx/times, ICLR `times`, ACL `\usepackage{times}`),
  but byetex rendered them in Computer Modern — both wrong and ~10% wider, inflating the
  page count. This extends the 0.6.72 IEEEtran fix to the Times-using conference classes
  (~21 corpus papers), improving density and font faithfulness (e.g. ICML 2605.22579
  30→27 pages, ACL 2605.31563 19→17). Class-scoped — non-conference output is byte-identical.

## [0.6.72] — unreleased

### Changed
- IEEEtran papers now render their body in **Libertinus Serif** instead of New Computer
  Modern. IEEE sets its body in Times (a narrow serif); Computer Modern is both wrong for
  IEEE and ~10% wider, over-wrapping every line and inflating the page count. Libertinus is
  a bundled (reproducible) Times-adjacent serif — both denser and far closer to IEEE's Times.
  Across the 4 corpus IEEEtran papers this improves fidelity on every axis: `2605.31549`
  page_ratio 1.40→1.20 (7→6 pages), word_recall 0.920→0.927, SSIM 0.43→0.443; `2605.22779`
  page_ratio 1.33→1.25, word_recall 0.918→0.930. No paper regresses; IEEEtran-subset
  fidelity 0.816→0.834. Class-scoped — non-IEEEtran output is byte-identical.

## [0.6.71] — unreleased

### Fixed
- `byetex diagnose`'s `\[..\]` leak scanner no longer flags a *compact alphabetic* literal
  like `\[dB\]`, `\[IU\]`, `\[mV\]` (unit/abbreviation literals byetex escaped correctly).
  Follow-up to 0.6.70: the compact-marker branch now flags only digit/symbol markers
  (`\[1\]`, `\[*\]` — genuine footnote/affiliation leaks) and math-signal spans
  (`\cmd`/`^`/`_`), matching real leaks. Across the `2605.31*` sample this cut `\[..\]`
  diagnostics a further 103 → 43 (−60, 9 papers); combined with 0.6.70 that is 141 → 43
  (~70%). Surfaced by the autonomous-dev dogfood loop: `2605.31499` flagged `[SNR \[dB\]]`
  in a table cell as a false positive. The leak scanner is now load-bearing for the dogfood
  agents (a 0.6.70 run improved `2605.22728` fidelity +0.032 by fixing scanner-found leaks),
  so its precision matters.

## [0.6.70] — unreleased

### Fixed
- `byetex diagnose`'s leaked-LaTeX scanner no longer false-flags a *literal* `[..]` written
  in prose. byetex escapes such brackets as `\[..\]` in the `.typ` (Typst renders that as
  `[..]` — correct), but the scanner reported every `\[..\]` as a "possible leaked LaTeX
  marker". It now only flags a compact marker (`\[1\]`, no inner whitespace — a real
  footnote/affiliation leak) or a span carrying a math/LaTeX signal (`\cmd`/`^`/`_`, e.g.
  leaked display math), and skips whitespace-bearing prose. Across the `2605.31*` corpus
  sample this cut `\[..\]` diagnostics 141 → 103 (−38 false positives, 5 papers), while
  keeping genuine marker leaks flagged. Matters because the `byetex-using-warnings-json`
  skill (updated last release) now routes agents to this scanner for leak-hunting — false
  positives there send the dogfood agent chasing ghosts.

## [0.6.69] — unreleased

### Changed
- `byetex-using-warnings-json` skill now points agents to the leaked-LaTeX body scan
  (`byetex diagnose main.typ`) for *partial/garbled* translations — a `\begin{align}`/`\section`/
  `\begin{proof}` wrapper that leaked into the body as literal text. These are NOT recorded in
  `warnings.json` (which only lists clean drops), so an empty `warnings.json` does not prove a
  leak-free body. The leak-scan capability already existed (the `.typ`-input diagnose does both a
  compile and a body scan); this surfaces it from the skill agents actually consult for leaks, which
  previously had no mention of it (recurring dogfood friction on 2605.22728 — the agent grepped
  `main.typ` by hand because it believed diagnose "only gives compile errors").

## [0.6.68] — unreleased

### Fixed
- A leaked `\begin{document}` / `\end{document}` no longer renders as literal text in the body.
  These markers only reach the body when tree-sitter fails to form the `document` environment
  (ERROR recovery on a malformed/over-complex parse) and leaves the delimiter as a standalone
  `begin`/`end` node; the emitter now drops such loose document-markers (they have no Typst
  rendering). The well-formed case is unchanged, and a `\begin{document}` shown inside a
  verbatim/listing is a string token (not a `begin` node) so it is preserved. Closes L1 sub-fix
  (a); corpus 2605.22728, 2605.22786, 2605.31203 lose the stray marker.

## [0.6.67] — unreleased

### Fixed
- Underscores in cross-reference/label keys (`\label{a_b}`, `\eqref{a_b}`, `\cref`, `\ref`, …) no
  longer derail tree-sitter's parse. tree-sitter-latex mis-reads the `_` as a math subscript; on
  complex documents the accumulated mis-parses prevented the `document` environment from forming at
  all (the parse root became one giant ERROR node), so the emitter raw-copied the unrecognized gaps
  — leaking `\begin{document}`, dropping section headings, truncating captions, and leaking raw
  `\ref{…` fragments. A pre-parse pass now neutralizes `_` inside those keys with a same-byte-length
  sentinel (offsets preserved), restored to `_` in `sanitize_label_key` so the whole emit pipeline
  shares one keyspace; `\cite` keys and math subscripts are untouched. Corpus-wide effect: 2605.22728
  recovers 1→8 section headings, and ~30 other papers gain complete captions / resolved references /
  emitted label anchors that the misparse had silently corrupted. (The residual `\begin{document}`
  text-leak on 2605.22728 is tracked separately as L1 sub-fix (a).)

## [0.6.66] — unreleased

### Fixed
- IEEEtran inline-`\IEEEauthorrefmark` author blocks now parse correctly. Previously every author
  collapsed to a single affiliation marker `[1]`, `X and Y` merged into one name, and the
  affiliation legend was dropped (dogfood 2605.31499). A new `parse_ieee_refmark_authors` splits the
  author row on `,`/` and `, captures each name's `\IEEEauthorrefmark{n}` superscripts, parses the
  `\IEEEauthorrefmark{n}<affiliation>` legend, and attaches each author's primary (first) mark — so
  authors sharing an affiliation share a superscript. (The `\IEEEauthorblockN` form is unchanged.
  Secondary-only affiliation marks aren't shown — a limitation of the single-affiliation author
  model.)

## [0.6.65] — unreleased

### Fixed
- Letter/symbol-named text accents are now converted instead of being dropped: dot-above `\.`,
  macron `\=`, caron `\v`, breve `\u`, double-acute `\H`, ring `\r`, cedilla `\c`, ogonek `\k`
  (e.g. `\.{I}`→İ, `\v{s}`→š, `\c{c}`→ç, `\H{o}`→ő). Previously only `\'`/`\"`/`\^`/`` \` ``/`\~`
  were handled, so `TÜB\.{I}TAK` rendered as `TÜBTAK`/`TÜB.ITAK` (dogfood 2605.31499). Covered in
  both the body emitter and the author-block sanitizer; precomposed Unicode where it exists, else a
  combining-mark fallback. The single-letter forms are guarded against user redefinition
  (`\newcommand{\c}{…}` still expands), and `\v{…}` etc. only parse as accents when brace-delimited
  so `\vec`/`\url` are unaffected.

## [0.6.64] — unreleased

### Fixed
- Starred math spacing/tag primitives `\hspace*`, `\vspace*`, and `\tag*` now behave like their
  non-starred forms instead of leaking the bare command name as an `ambiguous_math` string. In math
  mode they previously fell through to the unknown-command path and rendered as the literal text
  `"hspace*"` / `"vspace*"` / `"tag*"` (corpus 2605.22159, 2605.22728). `\hspace*`→thin space,
  `\vspace*`→dropped, `\tag*`→dropped-with-warning, matching `\hspace`/`\vspace`/`\tag`.

## [0.6.63] — unreleased

### Fixed
- authblk's `\affil[n]{body}` (and `\affil{body}`) no longer leaks its optional `[n]` index or its
  body into the document. tree-sitter parses the indexed form as a bare `generic_command` whose
  `[n]` and `{body}` are siblings, so the old handler (which read the body via `first_curly_like`
  but never advanced `skip_until`) leaked both as raw text — e.g. `\affil[1]{Dept…}` → `\[1\]Dept…`
  (corpus 2605.22724, 2605.31394). The handler now byte-scans from the command name past the
  optional `[n]` to the `{body}`, captures the affiliation, and skips the whole span. The same
  `\email`/`\orcid`/`\affiliation`/`\address`/`\institution` family benefits.

## [0.6.62] — unreleased

### Fixed
- `\algnewcommand` / `\algrenewcommand` (algorithmicx package) are now harvested as macro
  definitions instead of leaking their body into the document. Both syntactic forms are handled —
  `\algnewcommand{\name}[N]{body}` and the bare `\algnewcommand\name{body}` — at all three sites
  (main prepass, `\input` harvest, and emit-time skip). Previously the definition body leaked as
  raw text (dogfood 2605.31499: `\algnewcommand{\LeftComment}[1]{\Statex \(\triangleright\) #1}` →
  `\[1\] $gt.tri$ \#1`) and the macro never expanded at its call sites.

## [0.6.61] — unreleased

### Fixed
- Old-style (plain-TeX) math font declarations now map to their real Typst math wrappers
  instead of being dropped or mis-rendered: `\cal`/`\scr` → `cal(...)`, `\mit` → `italic(...)`,
  and `\frak` → `frak(...)` (previously `\cal`/`\mit` warned `ambiguous_math` and leaked as the
  literal text `"cal"`/`"mit"`). `\sf`/`\sffamily` now map to `sans(...)` rather than folding onto
  `upright(...)`, so sans-serif math sets correctly. Corpus 2605.30718 (calligraphic `\cal T`
  tensors) drops from 13 `ambiguous_math` warnings to 0 and renders proper calligraphic letters.

## [0.6.60] — unreleased

### Fixed
- Restored the stray-brace `ERROR`-drop arm in `emit_node` that Phase C1 removed. That arm
  suppresses any lone `{`/`}` parsed as an `ERROR` node — not just the ones from
  underscore-truncated label keys — so removing it let an unbalanced brace leak a literal `}` into
  output (`\textbf{x} extra }` → `*x* extra }`). The IR's `normalize_truncated_labels` only prunes
  braces *inside* truncated label keys, so the arm stays as a general safety net (code-review #1).

### Changed
- Hardened `ir::normalize_truncated_labels` against malformed/misnested label braces. The brace
  scan is now a flat, single-line `label_brace_end` that bails on a nested `{` or a newline, so a
  label whose own `}` is missing can no longer balance against an unrelated later `}` and have the
  tree-mutating prune delete the intervening real content (code-review #2); the escape skip is now
  bounds-safe for a key ending in `\` (#4). The synthesized close brace is identified via a mirrored
  tree-sitter `is_missing()` bit rather than a zero-width-span guess (#11), and only the `label` leaf
  actually clipped at the truncation point is extended (#5). `byte_to_point` now resolves positions
  through a precomputed line-start table (binary search) instead of rescanning from byte 0 on every
  call, removing a latent O(labels × file-size) cost (#6).
- The `\ref`/`\cref` glue guard decodes the next char and reuses `is_typst_label_char` uniformly, so
  the ASCII and non-ASCII paths can't drift and `&str` slicing is always char-boundary safe (#7).

## [0.6.59] — unreleased

### Changed
- Underscore-truncated label/ref keys are now repaired once in the lowering IR (Phase C1).
  `tree-sitter-latex` stops a label key at the first `_`, so `\label{eq:edl_objective}` parsed with
  the key truncated to `eq:edl` and the tail (`_objective`) plus an orphan `}` leaking out as
  sibling nodes. `ir::lower`'s new `normalize_truncated_labels` rebuilds the `curly_group_label`
  span to the real closing brace and prunes the leaked nodes, so the emit layer reads the key
  straight off the node span. The scattered workarounds this replaces are removed: the source
  byte-scan in `extract_label_name_and_end`/`extract_label_ref_keys_and_end` and the orphan-brace
  `ERROR`-drop arm in `emit_node`. Behavior-preserving (snapshots byte-identical; acceptance
  PASS=68).

### Fixed
- A reference immediately followed by `.`+text (`\Cref{def:shape_regular}.ii`, corpus 2605.22159)
  no longer glues the trailing text onto the Typst `@key` reference (which produced a dangling
  `@def:shape_regular.ii`). The ref boundary guard now also separates a `.` that is followed by a
  label char, while leaving a bare sentence-ending `.` untouched. (This latent bug was previously
  masked by an incidental space the truncated-label tail used to emit.)

## [0.6.58] — unreleased

### Changed
- The emitter now walks the owned lowering IR (`byetex_core::ir`) instead of `tree_sitter::Node`
  directly (Phase B). All 11 `emit/` modules import `crate::ir::Node`, and every parse-then-walk
  site routes through `ir::parse_and_lower`. Because the IR is a faithful 1:1 lowering, this is a
  pure mechanical type substitution with **byte-identical output** — proven by the full snapshot
  suite passing unchanged (and acceptance PASS=68, no compile regression). tree-sitter is now
  isolated behind `parser.rs` + `ir.rs`; `emit/` no longer depends on it. This sets up Phase C,
  where grammar-quirk normalizers move into `lower()` and the scattered emit-side workarounds are
  deleted.

## [0.6.57] — unreleased

### Added
- New internal lowering IR (`byetex_core::ir`) sitting between the tree-sitter parse tree and the
  emitter — an owned, arena-backed 1:1 mirror of the parse tree whose `ir::Node` handle exposes the
  exact subset of the `tree_sitter::Node` API the emitter uses. This is Phase A of decoupling the
  17k-line emit layer from tree-sitter so grammar quirks can be normalized once during lowering
  instead of worked around ad hoc throughout `emit/`. Additive and behavior-preserving: nothing
  consumes the IR yet (the emitter is migrated onto it in a later phase). Covered by structural
  round-trip tests asserting the lowered tree mirrors tree-sitter's kinds, spans, child order,
  named-child filtering, and field names.

## [0.6.56] — unreleased

### Changed
- Class-faithful title/heading casing is now declarative: `StyleProfile` carries `title_uppercase`,
  `heading_centered`, and `heading_uppercase` fields (set per DocClass) instead of scattered
  `matches!(class, …)` conditionals at the title and heading-rule emit points. amsart/REVTeX behavior
  unchanged; adding an amsart-like class is now a profile row, not edits across two files.

## [0.6.55] — unreleased

### Fixed
- Author email capture now unwraps font/link wrappers at the source: `extract_email_token` runs the `@`-token
  through `strip_unknown_author_cmds`, so `\texttt{a@b}`/`\textsf{a@b}`/etc. yield a clean address instead of
  a mangled `texttt{a@b` that a downstream stripper had to special-case. The downstream font-wrapper stripper
  is simplified accordingly (proper `\cmd{}` forms only, with a fast path) — handles more wrappers, no fixed
  list to maintain.

## [0.6.54] — unreleased

### Fixed
- REVTeX heading numbering no longer mis-numbers levels deeper than sub-subsection. The numbering closure's
  catch-all reused the sub-subsection counter (p.at(2)) for \paragraph (depth 4); now depth 1-3 number as
  I./A./1. and deeper levels are unnumbered, matching RevTeX's secnumdepth=3.

## [0.6.53] — unreleased

### Fixed
- Figure image emission hardened (code-review findings): multi-image figures now choose stack direction by
  width — full-width panels stack VERTICALLY (horizontal overflowed off-page) while small/scaled panels stay
  side-by-side; the missing-asset placeholder `rect` now carries its `#` sigil (it was silently dropped for a
  standalone include in project mode); `render_caption_block` emits ALL images in a caption segment (was
  first-only); and a figure holding both a subfigure panel and a direct `\includegraphics` keeps both. The
  three figure paths now share one `emit_image_group` helper (removes the copy-pasted float-body dance that
  caused these parallel-path bugs).

## [0.6.52] — unreleased

### Fixed
- Springer LNCS section headings no longer have a trailing period ("1 Introduction", "1.1 Setup" — was
  "1."/"1.1."). Uses Typst numbering "1.1". Found by the visual grader on 2605.31597.

## [0.6.51] — unreleased

### Fixed
- REVTeX/APS section headings now render in the class style: roman section numbers ("I."), per-section
  letter subsections ("A."), arabic sub-subsections ("1."), uppercase and centered. ByeTex used arabic
  "1." left-aligned headings. Found by the visual grader on 2605.31203; benefits all APS papers.

## [0.6.50] — unreleased

### Fixed
- amsart (AMS math-journal class) now renders its title in UPPERCASE and CENTERS section headings, matching
  the class (`\MakeUppercase` title + centered `\section`). Added a `DocClass::Amsart` (mapped from
  amsart/amsproc/amsbook). Found by the visual grader on 2605.22485; affects 4 corpus papers.

## [0.6.49] — unreleased

### Fixed
- Font commands in the author/affiliation/email block (`\texttt{email}` etc.) no longer leak their macro
  name as literal text (e.g. `texttt{jane@x.edu`). The affiliation/email is captured as raw LaTeX (with the
  backslash stripped); `\texttt`/`\textbf`/`\emph`/… wrappers are now removed, keeping the inner text.
  Found by the visual grader on 2605.31603 (a fairmeta paper repeated the leaked email 12×).

## [0.6.48] — unreleased

### Fixed
- A `figure` with several `\includegraphics` placed DIRECTLY in it (multi-panel figures that don't use
  subfigure) now renders ALL of them — `emit_figure` captured only the first. One image stays bare; several
  sit side-by-side in a `stack`. Mirrors the subfigure multi-image fix. Found by the visual grader on
  2605.22312 (a 3-panel figure showed only 1 image).

## [0.6.47] — unreleased

### Fixed
- `\title*{...}` (svmult / Springer book chapters) is now rendered. It was treated as a running-head
  variant and DROPPED, losing the chapter title entirely — but `\title*` is the MAIN title (the running
  head is `\titlerunning`). Now harvested like `\title`. Found by the visual grader on 2605.22312.

## [0.6.46] — unreleased

### Fixed
- A `\newenvironment`/`\newcommand` whose definition body contains a `\begin{...}` no longer leaks its
  raw source into the document. The inner `\begin` (no matching `\end` inside the brace) made tree-sitter
  wrap the whole definition in an ERROR node, so it was emitted as literal text
  (`\newenvironment{smallbmatrix}{\left[\begin{smallmatrix}…`). Such ERROR-wrapped definitions are now
  skipped (their `{…}`/`[…]` arg groups are balanced at the source level). Found by the visual grader on
  2605.22485 (amsart); affects 6 corpus papers.

## [0.6.45] — unreleased

### Fixed
- A `\includegraphics` NOT inside a `\begin{figure}` float (standalone in body text, or in a
  `center` block — common for teaser figures) is no longer DROPPED. It emitted a bare `image(...)` with
  no `#`, which Typst treats as a string literal and ignores. Standalone images now get the `#` sigil;
  float-body images stay bare (the `#figure(...)` wrapper supplies it). Found by the visual grader on
  2605.31597 (LNCS teaser figure absent).

## [0.6.44] — unreleased

### Fixed
- REVTeX/apsrev `.bbl` bibliographies no longer leak macro tokens. APS `.bbl` files wrap every reference
  field in custom macros (`\bibinfo{field}{value}`, `\bibnamefont`, `\bibfield`, `\BibitemShut{NoStop}`,
  …); ByeTex dropped the wrapped values (authors/journals/volumes vanished) and leaked the structural
  markers as literal text ("bibitemNoStop"). The value macros are now unwrapped and the markers dropped,
  so the whole reference list renders. Found by the visual grader on 2605.31203; affects every APS physics
  paper.

## [0.6.43] — unreleased

### Fixed
- ulem/soul text decorations now keep their text: `\sout`/`\xout`/`\st` → `#strike[…]`,
  `\uline`/`\uuline`/`\uwave` → `#underline[…]`. They were dropped, taking the wrapped text with
  them (`\sout{struck}` rendered empty). Found by direct validation.

## [0.6.42] — unreleased

### Fixed
- Nested `itemize`/`enumerate`/`description` lists now preserve their hierarchy. A sub-list's markers
  were emitted at column 0 (same level as the parent) and glued to the parent item (`+ A+ A1`), so
  Typst flattened the nesting. Markers are now indented two spaces per level and the sub-list starts on
  its own line. Found by direct validation (~19 corpus papers use nested lists).

## [0.6.41] — unreleased

### Fixed
- siunitx quantity macros now render instead of being DROPPED: `\SI{3}{\meter\per\second}` →
  `3 m/s`, `\qty{5}{\kilo\gram}` → `5 kg`, `\si{\ohm\meter\squared}` → `Ωm²`, `\ang{45}` → `45°`.
  Unit macros map to symbols (with `\per`→`/`, `\squared`/`\cubed` superscripts and SI prefixes);
  unknown units fall back to their name. Previously the value AND unit vanished. Found on 2605.31009
  (iopjournal, 31 siunitx uses); affects physics/engineering papers broadly.

## [0.6.40] — unreleased

### Fixed
- Documents now carry page numbers (`#set page(numbering: "1")`) to match the source PDF; ByeTex
  emitted none. Cover pages (thesis/report `\coverimage`) suppress the number. Found by the visual
  grader on 2605.22281 (SIAM).

## [0.6.39] — unreleased

### Fixed
- Table captions now sit ABOVE the table (LaTeX convention) via a document-level
  `#show figure.where(kind: table): set figure.caption(position: top)`. Typst's `#figure` defaults table
  captions below; figures keep their caption below. Found by the visual grader on 2605.22786.

## [0.6.38] — unreleased

### Fixed
- Bold/italic in table cells (`\textbf{}`/`\emph{}`) now render as the function form `#strong[…]`/
  `#emph[…]` instead of `*…*`/`_…_` shorthand. The per-cell escape pass was escaping the markers to
  literal `\*…\*`, so bold table headers showed VISIBLE ASTERISKS (`*Topology*`) instead of bold.
  Body-text emphasis is unchanged. Found by the visual grader on 2605.22786 (every result table's bold
  headers leaked asterisks; 237 cells fixed in that paper alone).

## [0.6.37] — unreleased

### Fixed
- `algorithm` floats now render their `algorithmic`/algpseudocode pseudocode as STRUCTURED lines —
  one numbered statement per line, bold control keywords (for/while/if/else/end…, Require:/Ensure:/
  return), `do`/`then` suffixes, indentation by nesting depth, and top/bottom rules — instead of
  collapsing every `\State`/`\For`/… into one prose run with the keywords dropped. The float carries
  kind `algorithm` so its caption reads "Algorithm N". Handles both algpseudocode (`\State`) and the
  older algorithmic (`\STATE`). Found by the visual grader on 2605.22549; affects 8+ corpus papers.

## [0.6.36] — unreleased

### Fixed
- amsthm `plain`-style theorems (Theorem/Lemma/Proposition/Corollary/…) now render their BODY in
  italic, matching LaTeX; `\theoremstyle{definition}`/`{remark}` kinds stay upright. ByeTex set every
  theorem body upright. The active `\theoremstyle` is tracked in document order per `\newtheorem`, and
  italics apply only when amsthm is loaded (base-LaTeX `\newtheorem` is upright). Found by the visual
  grader on 2605.22159; affects 34 amsthm papers in the corpus (16 of which use `\theoremstyle{definition}`).

## [0.6.35] — unreleased

### Fixed
- `\begin{proof}` now ends with a flush-right QED tombstone (`□`) like amsthm, and honors an
  optional `\begin{proof}[Proof of Theorem 1]` argument as the proof title instead of dropping it
  (was always `*Proof.*` with no tombstone). Found by the visual grader on 2605.22159 (15+ proofs,
  every one missing the `□`).

## [0.6.34] — unreleased

### Fixed
- IEEE (IEEEtran) papers now use the IEEE caption conventions: figures are labelled `Fig. N`
  (abbreviated) and tables `TABLE N` (all-caps, roman-numbered) instead of Typst's default
  `Figure N` / `Table N`. Set via per-kind `#set figure(supplement)` in the IEEEtran preamble;
  other classes keep the defaults. Found by the visual grader on 2605.22779.

## [0.6.33] — unreleased

### Fixed
- A `subfigure`/`subcaption` panel that stacks SEVERAL `\includegraphics` (multiple image rows in
  one panel) now emits ALL of them, not just the first. `render_subfigure_panel` captured the image
  with an `is_none()` guard, silently dropping the remaining panels (2605.22507's MNIST grids lost
  ~3 images). Multiple images are wrapped in a vertical `stack(dir: ttb, …)` (a single valid Typst
  expr in the figure slot). Found by the visual grader on 2605.22507.

## [0.6.32] — unreleased

### Fixed
- `\includegraphics[…]{` with the path on the FOLLOWING line (common when the options make the
  line long) no longer drops the image. tree-sitter glues the newline between `{` and the filename
  onto the path node (`path "\nimg/…"`), and ByeTex fed that untrimmed to the asset resolver, so
  `base_dir.join("\nimg/…")` never matched and the existing figure was emitted as a `(missing)`
  placeholder (2605.22507's appendix lost several MNIST grids). The extracted path is now trimmed.
  Found by the visual grader on 2605.22507.

## [0.6.31] — unreleased

### Fixed
- biblatex `\printbibliography` now renders even when `\addbibresource` is declared in a class or
  config file the prepass never sees (e.g. `internshipreport.cls`). Previously the resource-path list
  was empty, the `#bibliography` was dropped, and every `\cite` dangled — hard-failing the whole
  Typst compile. When no resource path is known, ByeTex now discovers `.bib` files in the project
  tree (incl. subdirectories) and renders from those. Flips `gh-sikatikenmogne-report` to a clean
  compile (22 pages). Found via the cross-doc-type render gallery.

## [0.6.30] — unreleased

### Fixed
- A `\cite{key}` whose key is not in the bibliography no longer hard-fails the whole Typst
  compile (`label <key> does not exist`, where pdflatex would render `[?]`). ByeTex already
  degrades an undefined cite to a `[cite: missing key …]` placeholder, but only when the
  bibliography-key set is non-empty — and the prepass only harvested `.bib`/`.bbl` files, not
  an inline `\begin{thebibliography}`. So with an inline bibliography and no `.bib`, every cite
  was emitted as `@key` and a single dangling one sank the compile. The prepass now also
  harvests inline `\bibitem{key}` keys. Found via the cross-doc-type render gallery.

## [0.6.29] — 2026-06-25

A **beamer-fidelity release** (everything since v0.6.6), driven by a vision-based
visual grader scoring each converted deck against its LaTeX **truth render**. The
metropolis demo deck went from 11 pages with raw-LaTeX leaks and an orange theme to
**15 pages — matching the truth exactly** — with the deck's real teal accent.
Highlights:

- **Beamer slide structure** — metropolis `\section`s now render their section-divider
  slides, `\begin{frame}[standout]` becomes a touying `#focus-slide` (dark focus slide),
  and a titleless `\begin{frame}` is its own slide instead of merging onto the previous one.
- **Beamer theme colour** — a deck's accent set via `\setbeamercolor{alerted text}` (or
  `structure`) now drives touying's `primary` (progress bar / section rule / `\alert`),
  resolved even through an `\input`ed colour file.
- **Raw-LaTeX leaks fixed** — `\usetheme[opts]{name}`, `\institute[short]{…}` + `\inst{N}`
  markers, the `\color{name}` switch form, and nested `\texttt{\textit{…}}` no longer leak
  source text onto slides; `\begin{verbatim}` renders as a `#raw` block instead of being
  dropped; the beamer `\appendix` heading no longer shows a degenerate `-.1`.
- **Corpus** — four presentation decks added (three metropolis + one Madrid/default theme),
  each truth-rendered, measured, and gated in the fidelity baseline.



### Fixed
- Beamer decks that set the accent via `\setbeamercolor{alerted text}{fg=…}` (the metropolis idiom)
  now drive touying's accent (`config-colors(primary)`) — the progress bar, section-divider rule and
  `\alert` use the deck's colour instead of touying's default orange. Three underlying gaps were
  fixed so this works through an `\input`ed `setup-colors.tex`: (1) the `alerted text` element is
  harvested; (2) a `{%` comment opening the option group no longer breaks the `fg=` parse; (3)
  `\definecolor` is now registered at emit time (not only in the main-file prescan) so a colour
  defined and used in the same included file resolves; and the captured colours flow back across the
  `\input` boundary. Visual grader, gh-klb2-beamer (teal accent rendered orange).

## [0.6.28] — 2026-06-25

### Fixed
- A beamer `\begin{frame}` with NO title (no `{title}` argument and no `\frametitle`) is now its
  own slide. It emitted no `==` heading, so its body merged onto the previous slide (the
  "Frame without a title" case dropped gh-klb2 from 15→14 slides). A titleless frame now forces a
  `#pagebreak(weak: true)` boundary — deck slide count now matches truth exactly (15). Visual grader
  (V9), gh-klb2-beamer.

## [0.6.27] — 2026-06-25

### Fixed
- `\begin{frame}[standout]` (metropolis focus slide) now renders as touying's `#focus-slide[…]`
  — a full dark-background slide with large centered text — instead of leaking the body onto a
  neighbouring frame as ordinary text. The `[standout]` option (a `brack_group` child of the
  `begin` node) is detected and the body wrapped accordingly. Visual grader, gh-klb2-beamer.

## [0.6.26] — 2026-06-25

### Fixed
- Metropolis beamer decks now render a section-divider slide at each `\section` (the theme
  installs a section page internally). ByeTex tagged level-1 sections `<touying:hidden>` unless the
  deck *explicitly* had `\AtBeginSection` / `\setbeamertemplate{section page}`, so metropolis decks
  lost their dividers. Detect `\usetheme{metropolis}` (incl. the `[opts]{name}` form) and propagate
  the flag through `\input`. Lifted fidelity across the metropolis decks (page_ratio 0.80→0.87 /
  0.85→0.97 / 0.81→0.96; recall up). Visual grader, gh-klb2-beamer.

## [0.6.25] — 2026-06-25

### Fixed
- Beamer `\appendix` no longer prefixes the backup-slide frame title with a degenerate `-.1`.
  ByeTex emitted article-style `#set heading(numbering: "A.1")`, which numbered the appendix frame
  title (a level-2 heading) against a 0-valued level-1 counter. In beamer, `\appendix` marks backup
  slides (appendixnumberbeamer changes the slide number, not heading numbers) — frame titles stay
  unnumbered, so the numbering reset is now skipped for beamer. Visual grader, gh-klb2-beamer.

## [0.6.24] — 2026-06-25

### Fixed
- `\texttt{\textit{X}}` / `\texttt{\textbf{X}}` no longer render the nested font switch as a
  literal `#raw("\textit{X}")` string. `\texttt` emits its argument verbatim, so a whole-argument
  `\textit`/`\emph`/`\textbf` wrapper leaked as text. The wrappers are now peeled and the style is
  applied: `#text(style/weight)[#raw("X")]` (monospace italic/bold). Plain `\texttt{X}` is
  unchanged. Visual grader, gh-klb2-beamer font-feature slide.

## [0.6.23] — 2026-06-25

### Fixed
- Beamer `\inst{N}` affiliation markers no longer leak literal `{`/`}` braces into the title
  author/institution block. Two causes: `latex_text_to_typst` didn't know `\inst` (now normalised
  to `\textsuperscript` and stripped), and the author parser split on the first `\\` even when it
  was nested inside the captured `\institute{… \\ …}` — splitting mid-braces orphaned the
  brace. The `\\` split is now brace-aware (top-level only). Visual grader re-grade, gh-klb2-beamer.

## [0.6.22] — 2026-06-25

### Fixed
- `\institute[short]{content}` (beamer title slide, with the optional `[short]`) no longer leaks
  the affiliation into the body. The optional `[…]` makes tree-sitter parse `\institute` as a bare
  command with the `[short]`/`{content}` as siblings, so the child lookup missed the content; it is
  now byte-scanned past the optional arg, captured into the title block, and consumed. Visual grader,
  gh-klb2-beamer.

## [0.6.21] — 2026-06-25

### Fixed
- The `\color{name}` *switch* form (vs `\textcolor{name}{content}`) no longer leaks the colour
  name as body text. It has only the colour group and no content, but `emit_textcolor` took the lone
  `{name}` as the content — emitting `red`, or an unresolvable xcolor blend like `bgcolorAlt!90!fgcolor`,
  as text. The switch is now dropped (the affected text, a sibling, still renders). Visual grader,
  gh-klb2-beamer `\seprule`.

## [0.6.20] — 2026-06-25

### Fixed
- `\begin{verbatim}…\end{verbatim}` is no longer dropped — its content rendered as a Typst
  `#raw(block: true)` code block (indentation preserved), like `lstlisting`. tree-sitter parses
  verbatim as its own node kind with the body in a `comment` child, which ByeTex did not handle,
  so the body was lost and the delimiters leaked (visual grader, gh-klb2-beamer).

## [0.6.19] — 2026-06-25

### Fixed
- Beamer theme commands with options — `\usetheme[progressbar=frametitle]{metropolis}` and
  friends (`\usecolortheme`/`\setbeamertemplate`/…) — no longer leak the `[options]{name}`
  as slide body text. tree-sitter parses the command as a bare `generic_command` (no children),
  so the `[opts]`/`{name}` landed as following siblings the drop did not cover; now consumed.
  Found by the visual grader on gh-klb2-beamer.

## [0.6.18] — 2026-06-25

### Changed
- `\metroset{...}` (the beamer `metropolis` theme config command) is now dropped silently
  instead of warning `unsupported_command` — it is presentation-only styling with no
  document output. (Also adds two more metropolis decks to the test corpus.)

## [0.6.17] — 2026-06-25

### Fixed
- Beamer `columns` using the `\column{width}` **command** form (vs nested `column`
  environments) — `\begin{columns} \column{w} … \column{w} … \end{columns}` — now split
  into a `#grid` instead of leaking the `\column` commands and dropping the cells. The
  `\column` markers are scattered across tree-sitter `text` nodes, so the environment body
  is byte-scanned (corpus gh-klb2-beamer: 5 leaked `\column` → 0, 2 column grids).

## [0.6.16] — 2026-06-25

### Added
- `\DeclarePairedDelimiter{\name}{L}{R}` (mathtools) is now supported: `\name` is registered
  as a delimiter-wrapping macro so `\abs{x}`/`\ceil{x}`/`\norm{x}` etc. render as `L x R`
  instead of leaking the bare name and dropping the argument. Handles both the braced
  (`{\name}`) and unbraced (`\name`) declaration forms (3 corpus papers).

## [0.6.15] — 2026-06-25

### Fixed
- Beamer decks that split their `frame`s across `\input`ed files (the common multi-file deck
  layout) now convert those frames to slides. The `\input` sub-emitter inherited the parent's
  macros / chapter layout / citation mode but not its detected document class, so an included
  file defaulted to `article` and every `\begin{frame}` was flagged `unsupported_environment`
  and dropped. The sub-emitter now inherits `detected_class` (gh-klb2-beamer: 12 dropped
  frames → 0; 10 → 26 rendered pages).

## [0.6.14] — 2026-06-25

### Fixed
- `\operatorname{\mathrm{argmin}}` (and `\text{…}`/`\mbox{…}` wrappers) no longer render the
  literal `\mathrm{argmin}`. `op(...)` already renders upright, so the redundant wrapper —
  previously quoted verbatim — is now unwrapped to `op("argmin")`. Common via
  `\DeclareMathOperator*{\argmin}{\mathrm{argmin}}` (5 corpus papers; K1 follow-up).

## [0.6.13] — 2026-06-25

### Fixed
- The starred `\operatorname*{X}` (limits-above form, e.g. `\operatorname*{argmin}_x`) now
  renders `op("X", limits: #true)` instead of dropping its argument and leaking the bare
  string `operatorname*`. tree-sitter keeps the `*` in the command name, so the
  `\operatorname` dispatch missed it; the plain `\operatorname{X}` → `op("X")` was already
  correct (dogfood backlog K1; 5 corpus papers affected).

## [0.6.12] — 2026-06-25

### Changed
- `byetex-tables-layout` skill: rewrote the stale two-column guidance. It told agents the
  body is wrapped in `#columns(2)[...]`, but the converter actually auto-emits *page-level*
  `#set page(columns: 2)` for two-column classes (ACL/IEEEtran). The skill now says not to
  add `#columns(2)` by hand, gives the `#place(scope: "parent", float: true)` spanning-float
  syntax, and notes that NeurIPS/ICML/ICLR are single-column (so a single-column render is
  correct) — fixing a repeated agent misdiagnosis.

## [0.6.11] — 2026-06-25

### Fixed
- A "wrapper" `\newcommand` that defines another `\newcommand`
  (`\newcommand{\mytok}[2]{\newcommand{#1}{{\color{\colourtok}#2}}}`) no longer leaks its
  inner definition body into the output. tree-sitter parses the nested `\newcommand{#1}` as
  an `ERROR` node, truncating the outer definition so the rest of the body
  (`{{\color{…}#2}}`) re-parsed as top-level sibling groups and leaked as text (e.g.
  `black#2`, `ForestGreen#2`). The `new_command_definition` handler now skips to the
  brace-matched true end of the body (dogfood backlog H3 colour residue, 2605.22821: 8
  leaked lines → 0).

## [0.6.10] — 2026-06-25

### Fixed
- expl3 helper macros no longer leak their internals into the body. A command
  defined inside `\ExplSyntaxOn…\ExplSyntaxOff` (e.g. `\NewDocumentCommand{\AppendToList}…`
  whose body is pure expl3 code like `\clist_map_inline:nn`/`\seq_gput_right:Nx`) was still
  harvested by the macro prepass, so *calling* it after `\ExplSyntaxOff` spliced the expl3
  internals into the document as garbage text. Such a macro produces no document output, so
  the call (and its arguments) is now dropped with a warning (dogfood backlog H3, 2605.22821).

## [0.6.9] — 2026-06-25

### Fixed
- A `\newcommand` body where a control word is immediately followed by a parameter
  (`\newcommand{\tok}[1]{\langle#1\rangle}`) no longer glues them on expansion:
  `\tok{do}` produced `\langledo` (an unknown control word that leaked as the literal
  math string `"langledo"`) instead of `\langle do` (→ `chevron.l do chevron.r`). The
  macro-arg substitution now inserts the terminating space TeX would have consumed when a
  control word precedes a letter-starting argument. (2605.22821: 8 garbage `langle*`
  tokens → 0; also the root cause of the garbled `ambiguous_math` snippets.)

## [0.6.8] — 2026-06-25

### Fixed
- `\llbracket`/`\rrbracket` (stmaryrd double square brackets ⟦ ⟧) now emit Typst's modern
  `bracket.l.stroked`/`bracket.r.stroked` instead of the deprecated `bracket.l.double`/
  `bracket.r.double` (Typst 0.14 deprecated the `.double` bracket modifier in favour of
  `.stroked`). Completes the Typst-0.14 math-symbol deprecation sweep started in 0.6.7 — an
  audit of all 366 emitted math symbols against the Typst 0.14.2 compiler now shows zero
  deprecations.

## [0.6.7] — 2026-06-25

### Fixed
- Math circled operators now emit Typst's modern `.o` modifier instead of the deprecated
  `.circle` form: `\otimes`/`\oplus`/`\ominus`/`\odot` → `times.o`/`plus.o`/`minus.o`/`dot.o`
  (no more Typst 0.14 deprecation warnings), and `\oslash` → `slash.o` (the old
  `slash.circle` was not a valid Typst modifier at all). Consistent with the big operators
  (`\bigoplus` → `plus.o.big`), which already used `.o`.

## [0.6.6] — 2026-06-24

A fidelity-driven release (everything since v0.5.20), grounded against a reproducible
**truth render** of each source. Highlights:

- **Beamer decks now convert to real Typst `touying` presentations** (metropolis theme):
  the dark header bar + footer/slide-number chrome, `\section` dividers gated on
  `\AtBeginSection`, detected theme colors, and incremental overlay builds
  (`\pause`/`\item<n->`/`\only<n>`). The demo deck went from a flat 8-page dump to a
  faithful build with proper slide chrome.
- **Thesis/report fidelity** — a generic cover page for `\coverimage`/`\makecover`, and
  chapter-per-page density (each `\chapter` starts a fresh page); the tudelft thesis went
  from ~6 pages to 10 (of the truth's 12).
- **Paper fidelity** — ACL title size (`\Large` per `acl.sty`) and a reworked ACL author
  block (real institutions kept + keyed, `\thanks`/`\footnotemark` no longer leaking).
- **Math** — a comma in `\overset`/`\stackrel` over-text no longer breaks Typst `attach`
  (closed an acceptance blind spot — 2605.31063 now compiles).
- **Truth-render pipeline** — `scripts/setup_truth_deps.sh` provisions a version-matched
  biber + fonts so every corpus paper has a reference render, and corpus ingestion now
  gates on a successful truth render.

### Fixed
- Book/report `\tableofcontents` outline depth now follows `\setcounter{tocdepth}{N}` (harvested
  in the prepass) instead of a hard-coded depth 3; unchanged when no tocdepth is set (health-check P4).

## [0.6.5] — 2026-06-24

### Fixed
- **Comma in `\overset`/`\stackrel`/`\underset`/`\accentset` over-text broke `attach`.**
  These map to Typst `attach(base, t|b: script)`, where the script is ONE argument. A
  top-level comma in the over-text (e.g. `\overset{x_0, x_1}{=}`) leaked into the arg
  list, so Typst read the tail as a stray SECOND positional argument →
  `error: unexpected argument`. This silently failed `typst compile` on corpus
  2605.31063 despite the paper being acceptance `known_pass` (a gate blind spot). ByeTex
  now wraps a comma-bearing script in `#box[$ … $]` — which contains the comma yet adds
  NO visible delimiters and renders the over-text as proper inline math. Comma-free
  scripts keep the bare form, so the common `\overset{x}{=}` case is byte-identical.

## [0.6.4] — 2026-06-24

### Added
- **Chapter-per-page density for book/report/thesis classes.** In a chapter-bearing class
  (`book`/`report`/thesis) every `\chapter` (and `\chapter*`) issues a `\clearpage` in
  LaTeX, so each chapter starts on a fresh page. ByeTex previously emitted chapter headings
  with no page break, so chapters packed together and converted theses ran roughly half the
  page count of the truth (the tudelft thesis was ~6 pages vs the truth's 12). ByeTex now
  emits a `#pagebreak(weak: true)` before each top-level (level-1 = `\part`/`\chapter`)
  heading. Applies to both numbered `\chapter{…}` and starred `\chapter*{…}` (frontmatter
  Preface / Summary / Nomenclature). `weak: true` collapses the break against an existing
  one (the cover page, the titlepage isolation, a `\frontmatter`/`\mainmatter` numbering
  switch), so the first chapter never leaves a blank page. Gated on chapter-bearing classes
  only — the article family keeps `\section`s inline (`\section`/`\subsection`, level ≥ 2,
  never break). The tudelft thesis now renders 10 pages (was 6).

- **Generic thesis/report cover page for `\coverimage` + `\makecover`** (Phase 4). Thesis
  and report classes (e.g. `tudelft-report`) define a designed cover page — a
  near-full-bleed cover image plus a banner carrying the title / subtitle / subject /
  author — that ByeTex previously dropped entirely (the directives `\coverimage`,
  `\makecover`, `\subject` were unhandled). ByeTex now detects `\coverimage{path}` (the
  asset is resolved and copied into the project output via the existing AssetRef
  plumbing) and, on `\makecover`, emits a generic cover page as the document's first
  page: a full-page `#image(..., fit: "cover")` with an overlaid dark title banner. Gated
  on chapter-bearing classes so articles/papers are unaffected; degrades gracefully to a
  banner-only page when the cover image is missing. The bespoke per-class art (logo, exact
  banner colours/fonts) is approximated, not replicated. The tudelft thesis now renders a
  cover page that was previously dropped.
- **Beamer overlays become touying incremental builds** (Phase 3c). Previously every
  overlay collapsed to its final state (everything shown at once); now beamer build
  specs drive sub-slide reveals: `\pause` → `#pause`; a sequential
  `\item<1->`/`<2->`/`<3->` list reveals one item per sub-slide (a `#pause` is injected
  between the spec-bearing items); a slide-top-level `\only<n>{X}` → `#only("n")[X]` and
  `\uncover`/`\onslide`/`\visible<n->{X}` → `#uncover("n-")[X]`. Reveals work inside the
  native `#grid`/`#block` that columns/blocks emit; only a reveal nested inside another
  reveal (which touying panics on, "Unsupported mark `touying-fn-wrapper`") is rendered
  collapsed. Incremental (`<+->`) and multi-segment (`<1,3>`) specs are also rendered
  collapsed for now. All gated on the beamer document class; non-beamer overlay handling
  is unchanged. The beamer-demo deck grows from 5 to 9 pages as the three-item
  "Why Scaling Laws?" frame and the `\only<2>` of "Loss Model" expand into build steps.

### Changed
- **Beamer theme colors map onto touying, and section-divider slides are gated**
  (Phase 3b refinement of the touying conversion). A detected beamer "structure" color
  — from `\setbeamercolor{frametitle|structure}{fg=…}` or `\usecolortheme{name}`
  (`beaver`/`crane`/`default`/…) — is now mapped to the metropolis accent via
  `config-colors(primary: …)`, so the header progress line / accent matches the deck's
  theme instead of metropolis's default orange. Detect-don't-hardcode: no override is
  emitted when the source defines no theme color. Section-divider slides are now gated on
  the deck actually installing one: a `\section` produces a standalone divider slide only
  when the preamble has `\AtBeginSection` (or `\setbeamertemplate{section page}`), matching
  real beamer; otherwise the section becomes a navigation-only heading
  (`= X <touying:hidden>`) that no longer renders a spurious extra page. The beamer-demo
  deck drops from 8 pages (title + outline + 3 dividers + 3 content) to 5 (title + outline
  + 3 content), matching the LaTeX truth.

### Added
- **Beamer decks now emit native Typst `touying` slides** (Phase 3a). A `beamer`
  document is converted to a `touying` presentation with the `metropolis` theme — a real
  slide framework with a dark header bar carrying the frame title, a footer with the slide
  number, and the accent progress line — instead of the old hand-rolled
  `#set page(paper: "presentation-…")` plain-Typst slides. Mapping:
  `\documentclass[aspectratio=…]{beamer}` + `\title`/`\subtitle`/`\author`/`\institute`/`\date`
  → `#show: metropolis-theme.with(aspect-ratio:, config-info(…))`; `\frame{\titlepage}` →
  `#title-slide()`; `\begin{frame}{T}` / `\frametitle{T}` → a `== T` slide; `\section{X}` →
  a `= X` section-divider slide; `\subsection` → a `=== ` in-slide heading;
  `\tableofcontents` → `#outline(title: none, indent: 1em)`; a bare `\frame{…}` →
  `#slide[…]`. Columns/blocks/`\alert` are unchanged (they already produce valid Typst that
  works inside touying slides). Overlays remain collapsed to their final state (no
  `#pause`/`#only` is emitted); real overlays and theme-color mapping are deferred to later
  phases. The compile gate resolves `@preview/touying:0.7.3` from the package cache.

## [0.5.23] — 2026-06-24

### Fixed
- ACL author blocks: route through the NeurIPS-style author parser (same `\textbf{Name
  \textsuperscript{n}}` + `\textsuperscript{n} Institution` legend). Real institutions are now
  kept and keyed per author, a `\thanks{Correspondence…}` note is no longer mis-used as the
  affiliation, and `\thanks`/`\footnotemark` no longer leak into names (Phase 2).

## [0.5.22] — 2026-06-24

### Fixed
- ACL papers: the title now renders at `\Large` (1.44em) per `acl.sty`, matching the truth,
  instead of the oversized neutral 1.5em it inherited (the title was visibly too large).

## [0.5.21] — 2026-06-24

### Fixed
- Chapter-bearing layout (`\section` level under `\chapter`, `\tableofcontents`→`#outline`,
  `\frontmatter`/`\mainmatter` page numbering) is now decided by whether the document
  actually uses `\chapter` — detected in the entry-file prepass and via a project-wide scan
  of `\input`'d files — instead of a brittle class-NAME substring heuristic. Fixes false
  positives (`booklet`/`workbook` were treated as chapter-based) and false negatives (a
  custom chapter class whose chapters live in `\input`'d files; health-check P1).

## [0.5.20] — 2026-06-22

First release since v0.3.0 — it bundles all the 0.4.x/0.5.x work below. Highlights:

- **Beamer presentation support** — a LaTeX beamer deck converts to Typst slides: frames
  (one page each), `columns`→grid, blocks→titled `#block`, the title slide, overlays
  collapsed, per-deck theme colors (detected, not hard-coded), and 4:3 / 16:9 geometry.
- **Book/report/thesis support** — chapter/section heading hierarchy, `\tableofcontents`→
  `#outline`, `\frontmatter`/`\mainmatter` page numbering, `longtable`→`#table`, `\subtitle`,
  `\appendix` lettering, and isolated `\begin{titlepage}`.
- **Agent surface** — `diagnose <.typ>` leaked-LaTeX scan, a `warnings.json` sidecar from
  `diagnose --project`, and new `byetex-beamer` / `byetex-book` skills (15 skills total).
- **Converter fixes** — author-block marker leaks, `\addtocounter`/theorem-`\label`
  underscore leaks, `\text{$…$}` inner-math, the `\abstract`/algorithm-block recipes, and
  many more (see the per-version sections below).

### Fixed
- `\begin{titlepage}` is now isolated on its own page (pagebreak before + after) instead
  of its content flowing into the following frontmatter/chapter (round-6 dogfood A6).

## [0.5.19] — 2026-06-22

### Fixed
- `\appendix` now resets the heading counter (`#counter(heading).update(0)`), so the
  first appendix is A — previously appendices continued the body count (e.g. D/E after
  three chapters; round-6 dogfood).

## [0.5.18] — 2026-06-22

### Added
- New `byetex-book` skill documenting how ByeTex converts book/report/thesis classes
  natively (ToC, page numbering, chapter/section hierarchy, long tables) and the few
  constructs to fix by hand — so agents stop re-implementing what works (round-5 T3).
  Linked from `byetex-getting-started` (doc-type routing) and the skills INDEX.

## [0.5.17] — 2026-06-22

### Fixed
- Book/report `\frontmatter`/`\mainmatter` now switch page numbering (roman → arabic
  reset to 1) via Typst `#set page(numbering:)` + a page-counter reset, instead of being
  dropped (round-5 dogfood T-frontmatter).

## [0.5.16] — 2026-06-22

### Fixed
- Book/report/thesis `\tableofcontents` now renders a `#outline` of the chapters/sections
  instead of being dropped (extends the beamer ToC to chapter-bearing classes; round-5 T-toc).

## [0.5.15] — 2026-06-22

### Fixed
- Book/report/thesis heading hierarchy: in a chapter-bearing class (`book`/`report`/
  `memoir`/KOMA/thesis), `\section` now renders at heading level 2 under `\chapter`
  (subsection at 3, …) instead of being flattened to level 1 (round-5 dogfood T2).

## [0.5.14] — 2026-06-22

### Fixed
- `\subtitle{…}` is now rendered under the title for ALL document classes (report, book,
  thesis, article-with-subtitle-package), not just beamer — it was dropped elsewhere,
  losing the subtitle on title pages (round-5 dogfood T1).

## [0.5.13] — 2026-06-22

### Fixed
- `longtable`/`longtable*`/`xltabular` (multi-page tables, common in theses and papers)
  now render as a Typst `#table` instead of being dropped wholesale; the page-break
  markers (`\endhead`/`\endfoot`/…) are dropped no-ops (round-5 dogfood). The table
  `\caption` is not yet carried over.

## [0.5.12] — 2026-06-22

### Fixed
- `byetex diagnose --project`/`--flat` now writes a `<stem>.warnings.json` sidecar next to
  the `.typ`, so an agent repairing a diagnosed project (e.g. the dogfood harness) can see
  silently-dropped constructs instead of only compile errors (round-4 dogfood R2).

## [0.5.11] — 2026-06-22

### Fixed
- `\text{…}` inside math now re-converts an embedded `$…$` to Typst math (e.g.
  `\text{if $x_t = y$}` in a `cases()` condition) instead of leaving the dollar signs
  literal. Handles escaped `\$`, unbalanced `$`, and quote/backslash escaping safely
  (round-4 dogfood A5).

## [0.5.10] — 2026-06-22

### Fixed
- `\label{key_with_underscore}` inside a theorem-like environment no longer leaks its
  tail (`_to_denoiser`) as body text — tree-sitter truncates the key at the first `_`, so
  the whole `\label{…}` is now consumed (round-4 dogfood A2).

## [0.5.9] — 2026-06-22

### Fixed
- Beamer `\section`/`\subsection` between frames now starts its own section slide
  instead of the heading bleeding onto the previous slide (round-4 B6).

## [0.5.8] — 2026-06-22

### Fixed
- Beamer `\tableofcontents` now renders a section outline (`#outline`) on the slide
  instead of being dropped — the Outline slide lists the deck's sections (round-4 B-toc).

## [0.5.7] — 2026-06-22

### Fixed
- `\addtocounter{c}{-1}` (and the counter-setter family) no longer leak as literal body
  text when a value breaks the parse — a negative step parses as a greedy ERROR node; the
  command + its args are now dropped while following content is preserved (round-4 A1).

## [0.5.6] — 2026-06-22

### Fixed
- Beamer `\subtitle{…}` is rendered under the title on the title slide instead of being
  dropped (round-4 dogfood B-subtitle).

## [0.5.5] — 2026-06-22

### Added
- New `byetex-beamer` skill documenting how ByeTex converts beamer presentations
  natively (frames, columns, blocks, overlays, theme colors) and the few constructs to
  fix by hand — so agents stop re-implementing what the converter already does. Linked
  from `byetex-getting-started` and `byetex-unsupported-environment` (round-4 dogfood R1).

## [0.5.4] — 2026-06-22

### Fixed
- Beamer `\alt<spec>{default}{alternative}` now shows the default arg and drops the
  spec + the alternative (was leaking the `<spec>` and rendering both args).

## [0.5.3] — 2026-06-22

### Fixed
- Beamer title slide shows the author and `\institute` as plain centered lines instead
  of the academic-paper superscript-numbered affiliation footnoting.

## [0.5.2] — 2026-06-22

### Added
- Beamer frame titles now render in the deck's theme color, DETECTED per deck:
  `\setbeamercolor{frametitle|structure}{fg=…}` + `\definecolor` are honored exactly,
  `\usecolortheme{name}` maps to the theme's structure color, and a stock deck falls
  back to beamer's default structure blue (instead of a hard-coded blue for all decks).

## [0.5.1] — 2026-06-22

### Fixed
- Beamer aspect ratio: decks now default to the beamer-standard **4:3** slide page and
  honor `\documentclass[aspectratio=169]{beamer}` (and 16:10/14:9) for widescreen,
  instead of always forcing 16:9. (Class-option parsing now keeps `key=value` values.)

## [0.5.0] — 2026-06-22

Autonomous-dev cycle: a self-improving loop that raises converter fidelity and
hardens the agent surface, dogfooded by a fresh model each tick. Highlights below.

### Added
- **`byetex diagnose <file.typ>`** — diagnose an already-edited Typst file IN PLACE
  (compile + map errors, no re-convert), so an agent's fixes survive; wired into the
  CLI, the MCP `diagnose` tool, and the agent_brief / repair-loop guidance.
- **ACL venue page geometry** — auto-detect `acl.sty` and apply a4 paper, 2.5cm
  margins and a 10pt body (the values the venue forces over the class options).
- **`tcolorbox` recipe** — a reusable `#block`-based translation in the
  `byetex-unsupported-environment` skill, plus `needs_manual_review` skill routing.
- **overset family** — `\overset`/`\underset`/`\stackrel`/`\accentset` → Typst
  `attach(base, t|b: script)` (previously dropped both args).

### Fixed
- array `>{…}` column-decorator alignment now propagates to the Typst column.
- Numerous body-leak bugs: `\footnotemark[N]`, heading underscore `\label`, TeX
  register/penalty `=NNNN` tails, `\ExplSyntaxOn…\ExplSyntaxOff` expl3 regions,
  `\setminted`/counter-command arguments.
- `figure*` / `table*` now span both columns in two-column layouts.
- `byetex-math` skill: `op(..., limits: #true)` (bare `true` doesn't compile) +
  `chevron.l/.r` over deprecated `angle.l/.r`; `byetex-getting-started` gained a
  fidelity-phase section.
- `algorithm` floats now render their `algorithmic` pseudocode instead of an empty
  placeholder.
- `\abstract{…}` **command** form (class-redefined, e.g. bytedance) is now captured
  like the `abstract` environment instead of being dropped.
- Author-block marker leak: `\footnotemark[N]` (and other `\cmd[opt]` markers) no
  longer leak their `[N]` as literal text next to author names.
- NeurIPS multi-author blocks (`\textbf{Name}$^{n}$ \quad …` with a `$^{n}$`
  affiliation legend) now split into separate authors instead of one concatenated name.
- `byetex-using-warnings-json` skill: actionable triage table for `unsupported_command`
  (most are benign drops) instead of a circular self-pointer; range note clarified.
- `byetex-unsupported-environment` skill: `algorithm`/`algorithmic` pseudocode recipe
  (captioned `#figure` + numbered `#enum`, with a `\STATE`/`\FOR`/`\IF` line mapping).
- `byetex diagnose <file.typ>` (in-place) now also scans for **leaked LaTeX**
  (un-converted `\command`s and `\[..\]` markers that compile but render literally),
  surfacing fidelity issues that `typst compile` reports as clean.
- `byetex-getting-started` skill documents the new in-place leaked-LaTeX scan so agents
  discover it.

### Added
- Foundational **beamer** (LaTeX presentations) support: the `beamer` class is detected
  and each `frame` renders as its own page with a bold slide title (`\begin{frame}{T}`
  or `\frametitle{T}`) instead of being dropped. (Columns, blocks, and the title slide
  are follow-ups.)
- Beamer `columns`/`column` → a Typst `#grid` (column widths mapped to `fr` ratios),
  so two-column slide layouts keep their content instead of being dropped.
- Beamer `block`/`alertblock`/`exampleblock` → a titled `#block` (accent-colored header
  + left rule) instead of being dropped.
- Beamer `\frame{…}` command form renders as a slide (short-form slides no longer
  dropped); `\frame{\titlepage}`/`\titlepage` resolve to the auto-emitted title slide.
- Beamer decks now render on a landscape 16:9 slide page (presentation geometry: larger
  base font, tight margins, ragged-right) instead of the us-letter article layout.
- Beamer overlay specs (`\item<1->`, `\pause`, `\only`/`\uncover`/`\onslide`/`\visible`/
  `\alert`) are handled: content is shown unconditionally and the `<…>` spec no longer leaks.

## [0.3.0] — 2026-06-15

Agent-in-the-loop hardening + distribution. The MCP server grows from 7 to
**11 tools**, the visual-fidelity loop becomes one command, and ByeTex ships as a
Claude Code plugin.

### Added
- **Agent tools (7 → 11), MCP + CLI parity:** `validate` (Stage-0 input oracle),
  `compile` (typst → PDF with structured errors), `render` (→ per-page PNGs),
  `explain` (per-node LaTeX → Typst map).
- `byetex convert -c <code>` / `-` (stdin) — convert a snippet to stdout, no files.
- `convert_fragment` now honours its `context_hint` (math hints wrap the fragment
  so bare math converts as math, not an unknown text command).
- `byetex review <paper>` — one-command visual grading packet (truth↔typst page
  images) for the `byetex-visual-grading` skill.
- Two-layer fidelity regression gate: `scripts/fidelity_gate.sh` (deterministic
  structural metrics) + `scripts/findings_diff.py` (vision-graded findings).
- **Claude Code plugin:** `.claude-plugin/plugin.json` + `marketplace.json`,
  `.mcp.json`, and a SessionStart hook; skills restructured to
  `skills/<name>/SKILL.md`.
- Distribution: `install.sh`, a Homebrew formula (`packaging/byetex.rb`), and
  crates.io metadata.

### Changed
- CLI package renamed `byetex-cli` → `byetex` so `cargo install byetex` works
  (binary name and the `crates/byetex-cli` directory are unchanged).
- `byetex_core` gains shared `validate`, `compile`, and `snippet` modules,
  mirroring `diagnose` (pure logic + an orchestrator both surfaces share).

## [0.2.0] · [0.1.0]

See the git history (`git log v0.1.0..v0.2.0`). Highlights: the hand-rolled
LaTeX → Typst core, project mode, the `diagnose` repair loop + skills, per-class
fidelity, and the corpus reaching 100 % compile.
