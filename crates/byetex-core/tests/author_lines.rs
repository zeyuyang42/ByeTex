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

/// Names over two lines with marks: those of the second line were lost, and all
/// had the first address.
#[test]
fn marks_lead_to_the_address() {
    let out = title_page(
        "\n\tAnn Lee$^{1}$, Bo Ek$^{*\\dagger2,1}$, \\\\\n\tCy Fox$^{1}$, and \\hskip 24pt\\rule{0pt}{24pt} Di Gao$^{*3}$\\thanks{Mail: d@x.org} \\\\\n\
         \\vspace{0.5em}\n\\small $^{1}$Univ One, Oslo, $^{2}$Univ Two, \\\\\n\\small $^{*3}$Univ Three\\\\ * Equal_work #1, $\\ddagger$ Lead \\\\ $^\\dagger$Mail us \\\\ Page: \\url{x.org}\n",
    );
    for text in [
        "author: (\"Ann Lee\", \"Bo Ek\", \"Cy Fox\", \"Di Gao\",)",
        "Ann Lee#super[1], Bo Ek#super[2,1], Cy Fox#super[1], Di Gao#super[3]",
        "#super[1] Univ One, Oslo",
        "#super[2] Univ Two",
        "#super[3] Univ Three",
        "\\* Equal\\_work \\#1, ‡ Lead",
        "†Mail us",
        "Page: x.org",
    ] {
        assert!(out.contains(text), "{text} in {out}");
    }
    assert_eq!(out.matches("d\\@x.org").count(), 1, "{out}");
}
