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

/// Without `thm-restate` papers give the theorem its number by hand, and so
/// does `byetex export`.
#[test]
fn a_number_given_by_hand_is_printed() {
    let out = convert_str(
        r"\documentclass{article}
\newtheorem{theorem}{Theorem}
\renewcommand{\thetheorem}{\Alph{theorem}}
\begin{document}
\begin{theorem}\label{t}One.\end{theorem}
{\renewcommand{\thetheorem}{\ref{t}}%
\begin{theorem}[again]
Two.
\end{theorem}
}
\begingroup
\renewcommand\thetheorem{4.2}
\addtocounter{theorem}{-1}
\begin{theorem}
Three.
\end{theorem}
\endgroup
\begin{theorem}Four.\end{theorem}
\end{document}",
    );
    let t = &out.typst;
    assert!(t.contains("*Theorem @t[] (again).* Two."), "{t}");
    assert!(t.contains("*Theorem 4.2.* Three."), "{t}");
    assert_eq!(t.matches("#figure(kind: \"theorem\"").count(), 2, "{t}");
}
