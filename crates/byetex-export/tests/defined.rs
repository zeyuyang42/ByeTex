//! Every environment in the file has to be defined, in every class.

use byetex_export::{export, journals, Options};

/// One of everything that becomes an environment, in many places.
const PAPER: &str = r#"#set heading(numbering: "1.1")
#set math.equation(numbering: "(1)")
#let env(kind, it) = figure(kind: lower(kind), supplement: [#kind], block(it))
#show figure.where(kind: "note"): it => block[*Note #it.counter.display().* #it.body]
#show figure.where(kind: "puzzle"): it => block[*Puzzle #it.counter.display().* #it.body]
#align(center)[#text(17pt)[*A Fine Title*]\ Ann Bee]

*Abstract.* We show it.

= One
#env("Puzzle")[Why?] <p>
#env("Note")[It is so.] <n>
*Theorem 1.* _All is well._

*Proof.* As in @p and @n. $square$

*Remark.* Yes.
#figure(caption: [T.], [#table(columns: 2)[a][b] *Note.* All of it.])
#figure(caption: [C.], kind: raw, supplement: [Listing], ```py
x = 1
```)
#figure(caption: [A.], kind: "algorithm", supplement: [Algorithm], [1: *for* $i$ *do* \ 2: #h(1em) $x$ \ 3: *end for*])
#figure(caption: [G.], grid(columns: 2, figure(rect(), caption: [Left.]), figure(circle(), caption: [Right.])))
#figure(caption: [S.], kind: "scheme", supplement: [Scheme], rect())
#block(stroke: 1pt, inset: 4pt)[A box.]
#quote(block: true)[Said.]
+ one
- two
/ Term: three
$ a &= b \ c &= d $
$ mat(1, 0; 0, 1) = cases(1 "if" x, 0) $
#table(columns: 2, [- in a cell], [#table(columns: 1)[in]])
#text(lang: "zh")[中文]

= Acknowledgements
Thanks.

= References
[1] A. Bee, A work, 2001.

[2] C. Dee, Another, 2002.
"#;

#[test]
fn no_environment_is_left_to_chance() {
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    std::fs::write(&paper, PAPER).unwrap();
    for journal in journals::all() {
        let options = Options {
            journal: journal.id.into(),
            ..Options::default()
        };
        let tex = export(&paper, &options).unwrap().tex;
        let guard = tex.lines().find(|l| l.contains("\\ifcsname"));
        let guard = guard.filter(|l| l.contains("\\newenvironment"));
        assert!(guard.is_none(), "{}: {}", journal.id, guard.unwrap());
        let natbib = tex.contains("{natbib}") || journal.provides.contains(&"natbib");
        assert!(natbib || !tex.contains("\\setcitestyle"), "{}", journal.id);
        for name in tex.split("\\begin{").skip(1) {
            let name = name.split('}').next().unwrap();
            assert!(
                tex.contains(&format!("\\end{{{name}}}")),
                "{}: {name}",
                journal.id
            );
        }
    }
}
