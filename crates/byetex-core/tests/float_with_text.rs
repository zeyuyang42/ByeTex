//! A float whose body is neither a picture nor a table came out as a grey box
//! that says "(figure)": rules, formulas, code and algorithms were lost.

use byetex_core::{convert, ConvertOptions, ConvertOutput};

fn run(src: &str) -> ConvertOutput {
    convert(src, &ConvertOptions::default())
}

fn silent(src: &str) -> String {
    let out = run(src);
    assert!(out.warnings.is_empty(), "{:#?}", out.warnings);
    assert!(!out.typst.contains("(figure)"), "{}", out.typst);
    out.typst
}

#[test]
fn text_and_formulas_are_the_body() {
    let typst = silent(
        r"See \ref{fig:rules}.
\begin{figure}[t]
\centering
\begin{minipage}{\linewidth}The rules are $x = y$.\end{minipage}
\[ a \]
\caption{The rules.}
\label{fig:rules}
\end{figure}",
    );
    assert!(typst.contains("The rules are $x = y$."), "{typst}");
    assert!(typst.contains("$ a $"), "{typst}");
    assert!(typst.contains("caption: [The rules.]"), "{typst}");
    assert_eq!(typst.matches("<fig:rules>").count(), 1, "{typst}");
    assert_eq!(typst.matches("The rules.").count(), 1, "{typst}");
}

#[test]
fn a_formula_keeps_its_label() {
    let typst = silent(
        r"See \eqref{a} and \ref{f}.
\begin{figure*}
\begin{equation}\label{a} x = y \end{equation}
\caption{Long.}\label{f}
\end{figure*}",
    );
    assert!(typst.contains("$ <a>"), "{typst}");
    assert!(typst.contains(") <f>"), "{typst}");
}

/// The name that `newfloat` and minted give to code.
#[test]
fn a_listing_is_a_float() {
    let typst = silent(
        r"\DeclareFloatingEnvironment[name=Listing]{listing}
See \ref{code}.
\begin{listing}[htbp]
\begin{verbatim}
a = b
\end{verbatim}
\caption{Code.}\label{code}
\end{listing}",
    );
    assert!(typst.contains(r#"#raw("a = b", block: true)"#), "{typst}");
    assert!(typst.contains("kind: raw"), "{typst}");
    assert!(typst.contains("<code>"), "{typst}");
}

#[test]
fn an_algorithm_without_a_package_keeps_its_text() {
    let typst = silent(
        r"\begin{algorithm}[t]
\caption{Training}
\textbf{Input:} data
\begin{enumerate} \item Draw a batch. \end{enumerate}
\end{algorithm}",
    );
    assert!(typst.contains("Draw a batch."), "{typst}");
    assert!(typst.contains(r#"kind: "algorithm""#), "{typst}");
}

/// Numerical mathematics declares it with the theorems.
#[test]
fn an_algorithm_can_be_a_theorem() {
    let typst = silent(
        r"\newtheorem{algorithm}{Algorithm}
\begin{algorithm}[Newton]\label{n} Let $x$ be given. \end{algorithm}",
    );
    assert!(typst.contains("Let $x$ be given."), "{typst}");
    assert!(!typst.contains("figure(\n"), "{typst}");
}

#[test]
fn a_wrapped_algorithm_is_one_float() {
    let typst = silent(
        r"\begin{wrapfigure}{r}{0.5\textwidth}
\begin{algorithm}[H]
\caption{Prediction}\label{p}
\textbf{Input:} data
\end{algorithm}
\end{wrapfigure}",
    );
    assert_eq!(typst.matches("Prediction").count(), 1, "{typst}");
    assert!(typst.contains("*Input:*"), "{typst}");
    assert!(!typst.contains("0.5"), "{typst}");
}

/// A drawing cannot come along, and its coordinates are no text.
#[test]
fn a_drawing_is_still_told() {
    let out =
        run(r"\begin{figure}\begin{tikzpicture}\node {A};\end{tikzpicture}\caption{B}\end{figure}");
    assert!(!out.warnings.is_empty());
    assert!(out.typst.contains("(figure)"), "{}", out.typst);
}

#[test]
fn adjustbox_reads_a_picture_like_graphicx() {
    let out = run(
        r"\begin{figure}\adjincludegraphics[width=\linewidth,trim={{.5\width} 0 0 0},clip]{a.png}\caption{B}\end{figure}",
    );
    assert!(out.typst.contains(r#"image("a.png""#), "{}", out.typst);
}
