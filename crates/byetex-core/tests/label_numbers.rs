//! What `\ref` prints for a label in a list or in an algorithm.

use std::fs;

use byetex_core::project::plan_for_export;
use byetex_core::{convert, ConvertOptions, ConvertOutput};

fn convert_str(src: &str) -> ConvertOutput {
    convert(src, &ConvertOptions::default())
}

const LIST: &str = r"\begin{enumerate}
\item\label{a} One.
\item Two. \label{b}
\begin{enumerate}[label=(\roman*)]
\item Inner. \label{c}
\end{enumerate}
\end{enumerate}
See \ref{a}, \ref{b}, \ref{c}.
";

const STEPS: &str = r"\begin{algorithm}
\begin{algorithmic}[1]
\State One.
\State\label{s} Two.
\end{algorithmic}
\caption{Steps}\label{alg}
\end{algorithm}
See \ref{s} and \ref{alg}.
";

fn paper(body: &str) -> String {
    format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\\end{{document}}\n")
}

fn exported(body: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("main.tex");
    fs::write(&main, paper(body)).unwrap();
    plan_for_export(&main, false).unwrap().plan.main_typst
}

#[test]
fn an_item_has_its_own_number() {
    let t = convert_str(&paper(LIST)).typst;
    for (label, number) in [("a", "1"), ("b", "2"), ("c", "(i)")] {
        let anchor = format!("numbering: _ => \"{number}\", [])<{label}>]");
        assert!(t.contains(&anchor), "{anchor}\n{t}");
    }
}

#[test]
fn a_step_has_the_number_of_its_line() {
    let t = convert_str(&paper(STEPS)).typst;
    assert!(t.contains("numbering: _ => \"2\", [])<s>]"), "{t}");
    assert_eq!(t.matches("<s>").count(), 1, "{t}");
}

/// The exporter writes an invisible place and not an empty theorem.
#[test]
fn the_export_gets_a_place_and_a_link() {
    let t = exported(LIST);
    assert!(t.contains("#metadata(none)<a>"), "{t}");
    assert!(
        t.contains("See #link(<a>)[1], #link(<b>)[2], #link(<c>)[(i)]."),
        "{t}"
    );
    assert!(!t.contains("anchor"), "{t}");
    assert!(
        exported(STEPS).contains("See #link(<s>)[2] and @alg[]."),
        "{}",
        exported(STEPS)
    );
}

/// Anywhere else LaTeX prints the number of the section.
#[test]
fn a_place_in_the_text_means_its_section() {
    let t = exported("\\section{A}\nText\\label{p}. See \\ref{p}.\n");
    assert!(t.contains("#metadata(none)<p>"), "{t}");
    assert!(t.contains("#link(<p>)[#byetex-section(<p>)]"), "{t}");
    assert!(t.contains("#let byetex-section("), "{t}");
}

/// A list with a name of its own, `\newlist`.
#[test]
fn a_named_list_is_a_list() {
    let t = exported(
        "\\newlist{steps}{enumerate}{2}\n\\setlist[steps,1]{\nlabel={\\alph*:}, ref={x}, itemsep=0pt}\n\
         \\begin{steps}[nosep]\n\\item One. \\item Two. \\label{b}\n\\end{steps} See \\ref{b}.\n",
    );
    assert!(t.contains("#enum(numbering: \"a:\""), "{t}");
    assert!(t.contains("#link(<b>)[b:]"), "{t}");
}
