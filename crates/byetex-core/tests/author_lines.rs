//! `Name \\ Place \\ mail \and …`, as the LaTeX book has it.

use byetex_core::{convert, ConvertOptions};

fn title_page(authors: &str) -> String {
    let tex = format!(
        "\\documentclass{{article}}\n\\title{{T}}\n\\author{{{authors}}}\n\
         \\begin{{document}}\\maketitle\n\\end{{document}}"
    );
    convert(&tex, &ConvertOptions::default()).typst
}

/// The whole block became the name, with the backslashes of its last line.
#[test]
fn every_author_has_lines_of_their_own() {
    for and in ["\\and", "\\And", "\\AND"] {
        let out = title_page(&format!(
            "Ann Lee\\\\ Dept of Maths \\\\\n Univ One\\\\\n \\texttt{{ann@a.org}} \\\\\n {and}\n \
             Bo Ek \\\\[2pt] Univ Two\\\\\n"
        ));
        assert!(
            out.contains("author: (\"Ann Lee\", \"Bo Ek\",)"),
            "{and}: {out}"
        );
        for text in ["Dept of Maths, Univ One", "Univ Two", "ann\\@a.org"] {
            assert!(out.contains(text), "{and}: {text} in {out}");
        }
        assert!(!out.contains("2pt"), "{and}: {out}");
        assert!(!out.contains("\\\\"), "{and}: {out}");
    }
}

/// Only the first line of a shared address was kept.
#[test]
fn a_shared_address_keeps_all_its_lines() {
    let out = title_page("Ann Lee, Bo Ek\\\\ Dept of Maths\\\\ Univ One");
    assert!(out.contains("Dept of Maths, Univ One"), "{out}");
}
