//! `\\` takes no `{…}`: what stands in the braces is the start of the next line.

use byetex_core::{convert, ConvertOptions};

fn typst(src: &str) -> String {
    convert(src, &ConvertOptions::default()).typst
}

#[test]
fn a_group_starts_the_next_line_of_a_formula() {
    let t = typst(r"\begin{align*} x &= a \\ {y}_2 &= b \\[2pt] {\mathcal S}_3 &= c \end{align*}");
    assert!(t.contains("y_2 "), "{t}");
    assert!(t.contains("cal(S)"), "{t}");
    let t = typst(r"$\begin{pmatrix} a \\ {b} \end{pmatrix}$");
    assert!(t.contains("mat(a; b)"), "{t}");
}

#[test]
fn a_group_starts_the_next_row_or_line() {
    let t = typst("\\begin{tabular}{ll} a & b \\\\ {c} & d \\\\\n{\\bf e} & f \\end{tabular}");
    assert!(t.contains("[c]"), "{t}");
    assert!(t.contains('e'), "{t}");
    let t = typst(r"Text \\ {more} text \newline {and} more.");
    assert!(t.contains("more text"), "{t}");
    assert!(t.contains("and more"), "{t}");
}
