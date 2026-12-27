//! `byetex export paper.tex -j <journal>`: a LaTeX paper moves to another
//! journal in one command.
#![cfg(feature = "export")]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const PAPER: &str = r"\documentclass[conference]{IEEEtran}
\usepackage{amsmath,graphicx}
\begin{document}
\title{Fast Widgets}
\author{\IEEEauthorblockN{Ada Lovelace}
\IEEEauthorblockA{Analytical Lab, London, UK\\ ada@example.org}}
\maketitle
\begin{abstract}
We make widgets fast.
\end{abstract}
\section{Introduction}
\label{sec:intro}
Widgets are slow~\cite{knuth84}. See \eqref{eq:one} and Fig.~\ref{fig:dot}.
\begin{equation}
  E = m c^2 \label{eq:one}
\end{equation}
\begin{figure}
  \includegraphics[width=\linewidth]{img/dot.png}
  \caption{A dot.}\label{fig:dot}
\end{figure}
\input{more}
\bibliographystyle{IEEEtran}
\bibliography{refs}
\end{document}
";

/// A white pixel.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0, 0, 0,
    1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 0x90, 0x77, 0x53, 0xDE, 0, 0, 0, 0x0C, 0x49, 0x44, 0x41, 0x54,
    0x78, 0x9C, 0x63, 0xF8, 0xFF, 0xFF, 0x3F, 0, 5, 0xFE, 2, 0xFE, 0x0D, 0xEF, 0x46, 0xB8, 0, 0, 0,
    0, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

fn project(tex: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    fs::write(at("paper.tex"), tex).unwrap();
    fs::write(at("more.tex"), "The rest is in another file.\n").unwrap();
    fs::write(
        at("refs.bib"),
        "@book{knuth84, author={Donald E. Knuth}, title={The TeXbook}, publisher={Addison-Wesley}, year={1984}}\n",
    )
    .unwrap();
    fs::create_dir(at("img")).unwrap();
    fs::write(at("img/dot.png"), PNG).unwrap();
    dir
}

fn export(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_byetex"))
        .current_dir(dir)
        .arg("export")
        .args(args)
        .output()
        .unwrap()
}

fn errors(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_latex_paper_moves_to_another_journal() {
    let dir = project(PAPER);
    let run = export(dir.path(), &["paper.tex", "-j", "prb", "-o", "out"]);
    assert!(run.status.success(), "{}", errors(&run));
    let out = dir.path().join("out");
    let tex = fs::read_to_string(out.join("paper.tex")).unwrap();
    for part in [
        "{revtex4-2}",
        "Fast Widgets",
        "Ada Lovelace",
        "Analytical Lab",
        "We make widgets fast.",
        "\\section{Introduction}",
        "knuth84",
        "\\includegraphics",
        "The rest is in another file.",
    ] {
        assert!(tex.contains(part), "{part} is missing:\n{tex}");
    }
    let bib = fs::read_dir(&out)
        .unwrap()
        .filter_map(|e| e.ok())
        .any(|e| e.path().extension().is_some_and(|e| e == "bib"));
    assert!(bib, "no bibliography file");
    // Nothing is left beside the paper.
    let mut names: Vec<String> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["img", "more.tex", "out", "paper.tex", "refs.bib"]);
}

#[test]
fn warnings_of_the_converter_reach_the_user() {
    let dir = project(&PAPER.replace(
        "\\section{Introduction}",
        "\\frobnicate{a}\n\\frobnicate{b}\n\\section{Introduction}",
    ));
    let run = export(dir.path(), &["paper.tex", "-j", "acm-sigconf"]);
    assert!(run.status.success(), "{}", errors(&run));
    let said = errors(&run);
    // Once, with both places.
    assert_eq!(said.matches("\\frobnicate").count(), 1, "{said}");
    assert!(said.contains("paper.tex, lines 11 and 12"), "{said}");
    assert!(dir.path().join("paper-acm-sigconf/paper.tex").is_file());
}

#[test]
fn a_conversion_that_typst_rejects_is_told_in_one_sentence() {
    // A picture that is no picture: Typst cannot read it.
    let dir = project(PAPER);
    fs::write(dir.path().join("img/dot.png"), "no picture").unwrap();
    let run = export(dir.path(), &["paper.tex", "-j", "prb", "-o", "out"]);
    assert!(!run.status.success());
    let said = errors(&run);
    let last: Vec<&str> = said.lines().filter(|l| l.starts_with("Error")).collect();
    assert_eq!(last.len(), 1, "{said}");
    assert!(last[0].contains("line 17 of paper.tex"), "{said}");
    assert!(!said.contains("main.typ"), "{said}");
    assert!(!dir.path().join("out").exists());
}

#[test]
fn the_source_is_never_overwritten() {
    let dir = project(PAPER);
    let run = export(
        dir.path(),
        &["paper.tex", "-j", "prb", "-o", ".", "--force"],
    );
    assert!(!run.status.success());
    let kept = fs::read_to_string(dir.path().join("paper.tex")).unwrap();
    assert_eq!(kept, PAPER);
}

#[test]
fn a_file_without_a_class_is_no_paper() {
    let dir = project("Only text.\n");
    let run = export(dir.path(), &["paper.tex", "-j", "prb", "-o", "out"]);
    assert!(!run.status.success());
    assert!(errors(&run).contains("\\documentclass"), "{}", errors(&run));
}
