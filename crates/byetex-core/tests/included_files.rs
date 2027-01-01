//! What an `\input` file uses, the main file has to set up.

use std::fs;

use byetex_core::project::plan_project;

fn typst(included: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("s.tex"), included).unwrap();
    let main = dir.path().join("main.tex");
    fs::write(
        &main,
        "\\documentclass{article}\n\\usepackage{amsthm}\n\\newtheorem{thm}{Theorem}\n\
         \\begin{document}\n\\input{s}\n\\end{document}\n",
    )
    .unwrap();
    plan_project(&main, false, false).unwrap().main_typst
}

/// The word "Theorem" and the number were missing in every paper with its
/// sections in files.
#[test]
fn a_theorem_has_its_head() {
    let out = typst("\\begin{thm}\\label{a} Foo. \\end{thm}\nSee \\ref{a}.");
    assert!(
        out.contains("#show figure.where(kind: \"theorem\")"),
        "{out}"
    );
}

#[test]
fn a_label_in_the_text_is_hidden() {
    let out = typst("Text\\label{a} and \\ref{a}.");
    assert!(
        out.contains("#show figure.where(kind: \"anchor\")"),
        "{out}"
    );
}

#[test]
fn every_line_of_an_align_has_a_number() {
    let out = typst("\\begin{align} a &= b \\label{q} \\\\ c &= d \\end{align} See \\ref{q}.");
    assert!(out.contains("@preview/equate"), "{out}");
}

/// Old drafts stand behind it, and were printed.
#[test]
fn nothing_behind_endinput_is_read() {
    let out = typst("New.\n\\newcommand{\\x}{a\\endinput}\n\\ifdefined\\y\\endinput\\fi\nMore.\n% \\endinput\n50\\%.\n\\endinput\nOld.");
    for text in ["New.", "More.", "50%."] {
        assert!(out.contains(text), "{out}");
    }
    assert!(!out.contains("Old."), "{out}");
}
