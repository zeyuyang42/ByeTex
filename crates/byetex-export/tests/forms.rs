//! What authors set by hand keeps its form.

use byetex_export::{export, Options};

const HEAD: &str =
    "#align(center)[#text(17pt)[*On Oxen*]\n\nAda Smith]\n\n= Hills\nWe count the oxen.\n\n";
const SAID: &str = "The oxen were standing on the hill as they had stood there every morning.";

fn tex(journal: &str, body: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    std::fs::write(&paper, format!("{HEAD}{body}")).unwrap();
    let options = Options {
        journal: journal.into(),
        ..Options::default()
    };
    export(&paper, &options).unwrap().tex
}

fn has(tex: &str, parts: &[&str]) {
    for part in parts {
        assert!(tex.contains(part), "missing {part}\n{tex}");
    }
}

#[test]
fn text_set_in_is_a_quotation_right_from_the_start() {
    for set_in in [
        format!("#pad(x: 2em)[{SAID}]"),
        format!("#block(inset: (x: 2em))[{SAID}]"),
        format!("#block(width: 100%, inset: (left: 1.5cm, right: 1.5cm), text(9pt)[{SAID}])"),
        format!("#align(center, block(width: 80%, align(left)[{SAID}]))"),
    ] {
        has(
            &tex("ieee", &format!("{set_in}\n\nMore.")),
            &["\\begin{quote}"],
        );
    }
    // In the middle it is something else.
    let shown = tex(
        "ieee",
        &format!("#align(center, block(width: 80%)[{SAID}])"),
    );
    has(&shown, &["\\begin{center}"]);
}

#[test]
fn end_marks_in_words_end_the_proof() {
    for mark in ["Q.E.D.", "q.e.d.", "QED", "c.q.d.", "CQFD", "w.z.b.w."] {
        let proof = format!("*Theorem 1.* _Oxen stand._\n\n_Proof._ We look, and they stand. #h(1fr) {mark}\n\nMore.");
        let symbol = format!("\\qedsymbol}}{{{mark}}}");
        has(&tex("ieee", &proof), &["and they stand.\n\\end{", &symbol]);
        has(
            &tex("lncs", &proof),
            &[&format!("and they stand.\\hfill {mark}\n\\end{{")],
        );
    }
    let not = "*Theorem 1.* _Oxen stand._\n\n_Proof._ We look at them and at the aqed.\n\nMore.";
    has(&tex("ieee", not), &["aqed"]);
}

#[test]
fn numbered_lines_of_any_look_are_headings() {
    for [a, b] in [
        ["#text(12pt)[2.1 Sample]", "#text(12pt)[2.2 Method]"],
        ["_2.1_ #h(0.5em) _Sample_", "_2.2_ #h(0.5em) _Method_"],
        ["*_2.1 Sample_*", "*_2.2 Method_*"],
    ] {
        let body = format!(
            "#align(center)[#text(17pt)[*On Oxen*]\n\nAda Smith]\n\n*1 Introduction*\n\n{SAID}\n\n*2 The study*\n\n\
             {SAID}\n\n{a}\n\n{SAID}\n\n{b}\n\n{SAID}\n\n*3 Results*\n\n{SAID}"
        );
        let dir = tempfile::tempdir().unwrap();
        let paper = dir.path().join("paper.typ");
        std::fs::write(&paper, body).unwrap();
        let out = export(&paper, &Options::default()).unwrap();
        has(&out.tex, &["\\subsection{Sample}", "\\subsection{Method}"]);
    }
}
