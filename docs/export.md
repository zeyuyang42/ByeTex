# From Typst to a journal's LaTeX

`byetex export` turns a paper written in Typst into LaTeX in a journal's own
class: clean, editable source with real sections, equations, references and
citations, ready to submit.

```bash
byetex export paper.typ --journal ieee        # → paper-ieee/paper.tex, .bib, figures/
byetex export paper.typ -j elsevier-5p -o submission/
byetex export old.tex -j prb                  # moves a LaTeX paper to another journal
byetex export --list                          # all journals
```

The output folder holds the `.tex`, the bibliography and every picture. Things
worth a look are printed as notes, and the last line says how to build the PDF. A
paper that Typst itself rejects is not exported; you get Typst's own errors.

`byetex` downloads nothing and needs no `typst` beside it. Packages come from the
usual Typst folders, from `packages/` beside the paper, or from `--package-path`,
all laid out as `preview/<name>/<version>/`. If one is missing, run
`typst compile paper.typ` once, which fetches it.

`--force` writes into a folder that is not empty. Changes you made there by hand
are lost, but a file that belongs to the paper itself is never overwritten.

## What comes out

- **Title page.** Title, authors, affiliations, e-mails, ORCIDs, notes, abstract
  and keywords go into the commands the class has for them, whether they came
  from a template call or were typed by hand. What the page does not print stays
  out: the names behind an anonymous submission stay out of the title page, and a
  note tells where else one is left, such as in the description of a picture. A line the
  new class has no place for (the old journal's name, "Received …") is kept word
  for word in a `% From the original title page:` comment, and a note says so.
- **Equations** are native LaTeX, numbered, labelled and broken as in the paper.
- **References and citations** are live (`\ref`, `\eqref`, `\cite`), and the
  bibliography is a `.bib` file in the journal's style.
- **Figures, tables, theorems, algorithms and code** use the class's own
  environments where it has them. Drawings made in Typst become vector PDFs.
- **No passage leaves quietly.** The words on the paper's printed pages are compared
  with the LaTeX. A passage that is missing is put back, or kept in a
  `% On the paper's pages, but not in this file:` comment with a note. Running
  heads, backgrounds and attached files are left out with a note.
- **Languages.** German, French, Spanish, Russian, Greek, Chinese, Japanese and
  others load `babel` or `CJKutf8` only when the paper has such text.

## How it works

The Typst compiler itself is built in, so functions, show rules, counters,
packages and computed tables have already run when the paper is read.

```text
paper.typ
  → world      the project's files, fonts and packages
  → engine     Typst's own compile loop with our rules: structure stays structure
  → lower/     Typst elements → a neutral model of a paper (ir.rs)
  → net/       the printed pages against the model: what is missing goes back in
  → write/     the model → LaTeX, with journals/ for what each class wants
```

A new journal is one entry in `crates/byetex-export/src/journals/`: its class,
options, bibliography style and title page.

## How well it works

Measured on ten sets of 54 invented papers that were written after the code they
tested, each exported to IEEE, ACM, Physical Review, Elsevier and Springer LNCS
(270 exports a set). Each row is the first run, before anything was fixed.

| | 8th set | 9th set | 10th set |
|---|---|---|---|
| give a PDF | 268 | 270 | 270 |
| meet the whole goal, counting text kept in comments | 233 | 247 | 255 |
| meet the whole goal, printed text only | 207 | 224 | 237 |
| no real fault for a careful reader | 172 | 184 | 205 |
| a serious fault | 42 | 27 | 20 |

The whole goal: LaTeX runs without an error, at least 99.5 % of the words are kept,
and every display equation, reference and citation matches. All 20 serious faults
of the tenth set were on title pages, in four papers. The sets differ in how hard
they are, so small differences between them mean little.

The papers are invented. Real papers from arXiv and packages from Typst Universe
have not been tried.

## Limits

- One or two words that a show rule prints in the middle of a line can be missing
  without a note. So can looks: rotation, scaling, gradients and hidden content.
- Fields of your `.bib` file and its `@preamble` go to BibTeX as they are, as they
  would in any LaTeX paper: commands in them run. Look into a `.bib` file from
  somebody else before you build.
- Text in Korean and right-to-left scripts becomes small pictures under
  pdfLaTeX; a note says so.
- What a journal asks for and the paper does not say (ACM concepts, MSC codes)
  is left as a `TODO` comment in the `.tex`.
- Title pages are free in Typst, so an unusual one can put a name or an address
  in the wrong place. Read that part of the `.tex` first. A warning that starts
  with `Check the authors:` names a line the exporter was unsure about, but it
  does not notice every mistake.
- Several bibliographies in one paper are merged into one.

## Building without it

The exporter needs Rust 1.92 and brings the Typst compiler along. For a small
binary that only converts LaTeX to Typst, Rust 1.85 is enough:

```bash
cargo install --locked --git https://github.com/zeyuyang42/ByeTex byetex --no-default-features
```
