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
worth a look are printed as notes. Nothing is downloaded: packages come from the
usual Typst folders, from `packages/` in the project, or from `--package-path`.

## What comes out

- **Title page.** Title, authors, affiliations, e-mails, ORCIDs, notes, abstract
  and keywords go into the commands the class has for them, whether they came
  from a template call or were typed by hand. What the page does not print stays
  out: the names behind an anonymous submission are never written. A line the
  new class has no place for (the old journal's name, "Received …") is kept word
  for word in a `% From the original title page:` comment, and a note says so.
- **Equations** are native LaTeX, numbered, labelled and broken as in the paper.
- **References and citations** are live (`\ref`, `\eqref`, `\cite`), and the
  bibliography is a `.bib` file in the journal's style.
- **Figures, tables, theorems, algorithms and code** use the class's own
  environments where it has them. Drawings made in Typst become vector PDFs.
- **Nothing leaves quietly.** The words on the paper's printed pages are compared
  with the LaTeX. A passage that is missing is put back, or kept in a
  `% On the paper's pages, but not in this file:` comment with a note.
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

## Limits

- Text in Korean and right-to-left scripts becomes small pictures under
  pdfLaTeX; a note says so.
- What a journal asks for and the paper does not say (ACM concepts, MSC codes)
  is left as a `TODO` comment in the `.tex`.
- Title pages are free in Typst, so an unusual one can put a name or an address
  in the wrong place. Read that part of the `.tex` first.
- Several bibliographies in one paper are merged into one.

## Building without it

The exporter needs Rust 1.92 and brings the Typst compiler along. For a small
binary that only converts LaTeX to Typst, Rust 1.84 is enough:

```bash
cargo install --git https://github.com/zeyuyang42/ByeTex byetex --no-default-features
```
