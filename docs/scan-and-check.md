# `byetex scan` and `byetex check`

Two read-only tools for an agent converting a paper, with or without `byetex convert`.
Prototype: the output may still change.

## `byetex scan <paper.tex | folder>`

Files, outline with line numbers and what each section holds, the paper's own macros that
its text really uses, and what needs care: missing files and graphics, formats Typst cannot
show, pictures drawn in LaTeX, `\newif` flags that decide what is printed, equation commands
`check` cannot read. `--json` for all of it.

## `byetex check <paper.tex | folder> <file.typ>`

```
equations 687/688 same; headings 20/20
paragraphs 98/98; citations 10/10; figures 4/4; table numbers 12/12
main.tex:355 [script] O(B\,n^2)
    in a different sub/superscript: 2. Typst shows: O(Bn_(2))
PROBLEMS FOUND
```

Exit 0: nothing wrong found. Exit 1: problems. Needs `typst`, not LaTeX.

| Kind | Means |
|---|---|
| `compile` | Typst rejects the file; headings and equations were not checked |
| `missing` | the equation is not there |
| `symbols` | a symbol, accent or prime was lost, added or swapped |
| `script` | something moved into or out of a sub- or superscript |
| `fraction` | something is on the wrong side of a fraction |
| `brackets` | brackets lost or added, including stray `{ }`, which Typst prints |
| `order` | the right symbols in the wrong order |
| `heading`, `citation`, `figure`, `table number` | not in the Typst |
| `text` | a stretch of prose is gone or reworded |
| `leaked LaTeX` | a command of the paper's left in the Typst |

**How equations are compared.** LaTeX is read with the paper's macros expanded; Typst from
`typst query`, after its functions have run. Both become symbols with their nesting, so
`f_n (x)`, `f_(n)(x)` and a helper function are all the same. Splitting, merging and moving
equations passes, and so does `a/b` set as a fraction.

An equation using something the reader does not know counts as **not readable**: never as
right, never as wrong. The commands are listed so they can be compared by eye.

**Not checked:** fonts (`\mathbb`, `\mathbf`), punctuation, matrix row and column breaks,
grouping when a slash became a fraction, invented extra content, whole numbers in tables,
the nesting of algorithms, cross-reference targets, and looks.

## How far to trust it

The code shares nothing with the converter, nor with the benchmark's scorer
(`scripts/bench_math.py`, which renders both sides), so agreement means something.

- Four finished conversions of `2605.22549` by agents: no problems in any, 688/688 equations.
- 110 random single faults put into those four files (a flipped script, a swapped sign, a
  deleted sentence …): 109 reported. The other one was in layout code and changed no content.
- Raw converter output for ten papers: `check` and the scorer mostly agree. The differences
  looked at were the scorer reading drawings or `\if` branches LaTeX never prints, or `check`
  comparing brackets, which the scorer does not.

One paper supplied all the clean files, so expect some false alarms on others. The ones known
are settings inside unusual environments (`minted`, `tcolorbox`) read as prose.
