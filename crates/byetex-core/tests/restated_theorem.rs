//! `thm-restate`: the theorem is set where it stands and once more by name.

use byetex_core::{convert, ConvertOptions, ConvertOutput};

fn convert_str(src: &str) -> ConvertOutput {
    convert(src, &ConvertOptions::default())
}

const PAPER: &str = r"\documentclass{article}
\usepackage{amsthm,thm-restate}
\newtheorem{lem}{Lemma}
\begin{document}
\begin{restatable}[Neyman]{lem}{Ney}
\label{th:n}
Let it hold that
\begin{align}\label{q1} a=b. \end{align}
\end{restatable}
See \ref{th:n} and \ref{q1}.
\Ney*
\end{document}";

#[test]
fn a_restatable_theorem_is_a_theorem() {
    let out = convert_str(PAPER);
    let t = &out.typst;
    assert!(
        t.contains("#figure(kind: \"lemma\", supplement: [Lemma], caption: [Neyman], ["),
        "{t}"
    );
    assert!(t.contains(") <th:n>"), "{t}");
    assert!(!t.contains("Ney\\b") && !t.contains("lem]"), "{t}");
}

#[test]
fn it_comes_again_with_the_same_number() {
    let out = convert_str(PAPER);
    let t = &out.typst;
    assert_eq!(t.matches("Let it hold that").count(), 2, "{t}");
    assert!(t.contains("Lemma @th:n[]"), "{t}");
    assert_eq!(t.matches("<q1>").count(), 1, "{t}");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}
