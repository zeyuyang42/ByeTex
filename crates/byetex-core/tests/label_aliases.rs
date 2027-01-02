//! `\label{a}\label{b}` are two names for one thing. Typst has one per
//! element; a reference by the other name had the number of a hidden figure.

use byetex_core::{convert, ConvertOptions};

fn typst(body: &str) -> String {
    let src = format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\n\\end{{document}}");
    convert(&src, &ConvertOptions::default()).typst
}

#[test]
fn both_names_refer_to_the_element() {
    for body in [
        "\\section{One}\n\\label{a}\n\\label{b}\nSee \\ref{a} and \\ref{b}.",
        "\\begin{equation}\\label{a} \\label{b} x \\end{equation} \\ref{a} and \\ref{b}.",
        "\\begin{figure}\\includegraphics{x.png}\\caption{C}\\label{a}% the old one\n\\label{b}\\end{figure} \\ref{a} and \\ref{b}.",
    ] {
        let out = typst(body);
        assert!(out.contains("@a[] and @a[]."), "{body}\n{out}");
    }
}

/// The label behind each caption belongs to that caption.
#[test]
fn a_float_with_two_captions_has_two_labels() {
    let out = typst(
        "\\begin{figure}\n\\begin{tabular}{c}a\\end{tabular}\n\\captionof{table}{T}\n\\label{t}\n\
         \\includegraphics{x.png}\n\\captionof{figure}{F}\\label{f}\n\\end{figure}\nSee \\ref{t}, \\ref{f}.",
    );
    let table = out.find("caption: [T]").unwrap();
    let figure = out.find("caption: [F]").unwrap();
    let place = |label: &str| out.find(label).unwrap_or(0);
    assert!((table..figure).contains(&place("<t>")), "{out}");
    assert!(place("<f>") > figure, "{out}");
    assert!(!out.contains("#hide"), "{out}");
}
