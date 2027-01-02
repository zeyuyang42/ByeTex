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

/// Exports `head` and `body` and returns the LaTeX and what was said.
fn moved(source: &str, journal: &str) -> (String, String) {
    let dir = project(source);
    let run = export(dir.path(), &["paper.tex", "-j", journal, "-o", "out"]);
    assert!(run.status.success(), "{}", errors(&run));
    let tex = fs::read_to_string(dir.path().join("out/paper.tex")).unwrap();
    // Without the line on what to do next.
    let said = errors(&run);
    let notes = said.split_inclusive('\n').filter(|l| !l.starts_with("next: "));
    (tex, notes.collect())
}

#[track_caller]
fn has(tex: &str, parts: &[&str]) {
    for part in parts {
        assert!(tex.contains(part), "{part} is missing:\n{tex}");
    }
}

#[test]
fn the_title_page_of_elsarticle_moves() {
    let (tex, _) = moved(
        r"\documentclass[preprint,12pt]{elsarticle}
\journal{Clay}
\begin{document}
\begin{frontmatter}
\title{Drying of clay\tnoteref{t1}}
\tnotetext[t1]{Funded by the Clay Foundation.}
\author[a]{Fatima El Amrani\corref{cor1}}
\ead{fatima@example.org}
\author[a,b]{Pieter de Wit}
\cortext[cor1]{Corresponding author}
\affiliation[a]{organization={Atlas School}, city={Rabat}, country={Morocco}}
\affiliation[b]{organization={Delta Institute}, city={Delft}, country={The Netherlands}}
\begin{abstract}
Clay cracks.
\end{abstract}
\begin{keyword}
clay \sep cracks
\end{keyword}
\end{frontmatter}
\section{Introduction}
Text.
\end{document}
",
        "prb",
    );
    has(
        &tex,
        &[
            "\\title{Drying of clay}",
            "\\author{Fatima El Amrani}",
            "{fatima@example.org}",
            "\\affiliation{Atlas School, Rabat, Morocco}",
            "\\affiliation{Delta Institute, Delft, The Netherlands}",
            "Funded by the Clay Foundation.",
            "Clay cracks.",
            "\\keywords{clay, cracks}",
        ],
    );
}

#[test]
fn the_title_page_of_llncs_moves() {
    let (tex, _) = moved(
        r"\documentclass[runningheads]{llncs}
\begin{document}
\title{Clocked Automata}
\author{Giulia Moser\inst{1}\orcidID{0000-0003-1415-9269} \and Henrik B{\o}gh\inst{1,2}}
\institute{University of Bolzano, Bolzano, Italy \email{lab@example.org} \and
Limfjord University, Aalborg, Denmark}
\maketitle
\begin{abstract}
We decide emptiness.
\keywords{Automata \and Clocks}
\end{abstract}
\section{Introduction}
Text.
\begin{credits}
\subsubsection{\ackname} Funded by a grant.
\end{credits}
\end{document}
",
        "elsevier",
    );
    has(
        &tex,
        &[
            "\\title{Clocked Automata}",
            "{Giulia Moser",
            "{Henrik Bøgh}",
            "\\ead{lab@example.org}",
            "University of Bolzano",
            "Limfjord University",
            "We decide emptiness.",
            "Automata \\sep Clocks",
            "*{Acknowledgments}",
            "Funded by a grant.",
        ],
    );
}

#[test]
fn numbers_of_equations_stay_with_their_lines() {
    let (tex, said) = moved(
        r"\documentclass[aps,prb,reprint]{revtex4-2}
\usepackage{amsmath}
\begin{document}
\title{Rates}
\author{Ada Lovelace}
\affiliation{Analytical Lab, London, UK}
\maketitle
\section{\label{sec:a}Theory}
\begin{align}
a &= b/c \label{eq:a}\\
b &= \phi \nonumber\\
c &= \frac{x}{2} \label{eq:c}
\end{align}
\begin{subequations}\label{eq:both}
\begin{eqnarray}
u &=& 1, \label{eq:u}\\
v &=& 2. \label{eq:v}
\end{eqnarray}
\end{subequations}
\begin{equation*}
z = 0
\end{equation*}
By (\ref{eq:a}), Eqs.~(\ref{eq:both}), \eqref{eq:v} and Sec.~\ref{sec:a}.
\end{document}
",
        "ieee",
    );
    has(
        &tex,
        &[
            "b/c",
            "\\label{eq:a}",
            "\\phi \\notag",
            "\\frac{x}{2}",
            "\\label{eq:c}",
            "\\begin{subequations}\\label{eq:both}",
            "u &= 1",
            "\\label{eq:v}",
            "\\begin{equation*}",
            "By \\eqref{eq:a}, Eqs.~\\eqref{eq:both}, \\eqref{eq:v} and Sec.~\\ref{sec:a}.",
        ],
    );
    assert_eq!(said, "");
}

#[test]
fn the_same_journal_keeps_the_class_line() {
    let source = r"\documentclass[sigconf,anonymous]{acmart}
\acmConference[HCI '25]{Days of HCI}{May 2025}{Tampere}
\ccsdesc[500]{Human-centered computing}
\begin{document}
\title{Kiosks}
\author{Aino Salmela}
\received{1 May 2025}
\affiliation{\institution{Lakeside University}\city{Tampere}\country{Finland}}
\begin{abstract}
People whisper.
\end{abstract}
\maketitle
\section{Introduction}
Text.
\end{document}
";
    let (tex, _) = moved(source, "acm-sigconf");
    has(
        &tex,
        &[
            "\\documentclass[sigconf,anonymous]{acmart}",
            "\\acmConference[HCI '25]{Days of HCI}{May 2025}{Tampere}",
            "\\ccsdesc[500]{Human-centered computing}",
            "\\received{1 May 2025}",
        ],
    );
    let (tex, _) = moved(source, "acm");
    has(&tex, &["[acmsmall,anonymous]{acmart}", "\\ccsdesc[500]"]);
    assert!(!tex.contains("\\acmConference"), "{tex}");
    let (tex, _) = moved(source, "ieee");
    assert!(!tex.contains("ccsdesc"), "{tex}");
}

#[test]
fn typed_equation_numbers_move() {
    let (tex, _) = moved(
        r"\documentclass{IEEEtran}
\usepackage{amsmath}
\begin{document}
\title{Tags}
\maketitle
\begin{equation*} a = c \tag{$2.6'$}\label{q} \end{equation*}
\begin{align} a &= b \\ c &= d \tag{P}\label{p} \\ e &= f \label{s} \end{align}
See \eqref{q}, \eqref{p} and \eqref{s}.
\end{document}
",
        "prb",
    );
    has(
        &tex,
        &[
            r"\tag{$2.6'$}",
            r"c &= d \tag{P} \label{p}",
            r"e &= f \label{s}",
        ],
    );
    // `See (` goes on in the text and is no line of the title page.
    assert!(!tex.contains("original title page"), "{tex}");
}

#[test]
fn an_eps_picture_is_passed_on() {
    let source = PAPER.replace("img/dot.png", "img/old");
    let dir = project(&source);
    let eps = "%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 200 100\nshowpage\n";
    fs::write(dir.path().join("img/old.eps"), eps).unwrap();
    let run = export(dir.path(), &["paper.tex", "-j", "prb", "-o", "out"]);
    assert!(run.status.success(), "{}", errors(&run));
    let copy = fs::read_to_string(dir.path().join("out/figures/old.eps")).unwrap();
    assert_eq!(copy, eps);
    let tex = fs::read_to_string(dir.path().join("out/paper.tex")).unwrap();
    has(&tex, &["{figures/old.eps}"]);
    assert!(!tex.contains("byetex:"), "{tex}");
    assert!(errors(&run).contains("old.eps"), "{}", errors(&run));
}

#[test]
fn a_whole_bibliography_stays_whole() {
    let source = PAPER
        .replace("~\\cite{knuth84}", "")
        .replace("\\bibliographystyle", "\\nocite{*}\n\\bibliographystyle");
    let (tex, _) = moved(&source, "lncs");
    has(&tex, &[r"\nocite{*}"]);
}

#[test]
fn a_blind_paper_stays_blind() {
    let body = r"\begin{document}
\title{Kiosks}
\author{Aino Salmela}
\affiliation{\institution{Lakeside University}\city{Tampere}\country{Finland}}
\email{aino@lakeside.example.org}
\begin{abstract}
People whisper.
\end{abstract}
\maketitle
\section{Introduction}
We work at \anon[a large university]{Lakeside University}, near \anon{Tampere}.
\begin{acks}
Thanks to Lakeside University.
\end{acks}
\end{document}
";
    let source = format!("\\documentclass[sigconf, anonymous=true, review]{{acmart}}\n{body}");
    for journal in ["acm-sigconf", "ieee", "prb", "elsevier", "lncs"] {
        let (tex, said) = moved(&source, journal);
        has(
            &tex,
            &["Anonymous Author(s)", "a large university", "ANONYMIZED"],
        );
        for name in ["Aino", "Salmela", "Lakeside", "Tampere", "Thanks to"] {
            assert!(!tex.contains(name), "{journal}: {tex}");
        }
        assert!(said.contains("without its authors"), "{said}");
    }

    let source = r"\documentclass[preprint,doubleblind]{elsarticle}
\begin{document}
\begin{frontmatter}
\title{Kiosks}
\author[a]{Aino Salmela}
\ead{aino@lakeside.example.org}
\address[a]{Lakeside University, Tampere}
\begin{abstract}
People whisper.
\end{abstract}
\end{frontmatter}
\section{Introduction}
Text.
\end{document}
";
    for blind in [true, false] {
        let source = match blind {
            true => source.to_string(),
            false => source.replace(",doubleblind", ""),
        };
        let (tex, _) = moved(&source, "ieee");
        for name in ["Salmela", "Lakeside"] {
            assert_eq!(!tex.contains(name), blind, "{tex}");
        }
    }
}

#[test]
fn acm_authors_share_the_next_affiliation() {
    let source = r"\documentclass[acmsmall]{acmart}
\acmJournal{TOPLAS}
\begin{document}
\title{Kiosks}
\author{Aino Salmela}
\authornote{Both authors contributed equally to this research.}
\author{Ben Oduya}
\authornotemark[1]
\affiliation{\institution{Lakeside University}\city{Tampere}\country{Finland}}
\author{Cleo Park}
\affiliation{\institution{Lakeside University}\city{Tampere}\country{Finland}}
\affiliation{\institution{Hilltop College}\city{Turku}\country{Finland}}
\begin{abstract}
People whisper.
\end{abstract}
\maketitle
\section{Introduction}
Text.
\end{document}
";
    let (tex, said) = moved(source, "acm");
    has(
        &tex,
        &[
            "\\documentclass[acmsmall]{acmart}",
            "\\acmJournal{TOPLAS}",
            "\\authornote{Both authors contributed equally to this research.}",
        ],
    );
    assert_eq!(tex.matches("contributed equally").count(), 1, "{tex}");
    assert_eq!(tex.matches("Lakeside University").count(), 3, "{tex}");
    assert_eq!(tex.matches("Hilltop College").count(), 1, "{tex}");
    assert!(!tex.contains("nocountry"), "{tex}");
    assert_eq!(said, "");
}

/// Nothing is downloaded, so a paper with a package this computer has never
/// seen has to say how the package gets here.
#[test]
fn a_missing_package_is_named_with_the_way_to_get_it() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("paper.typ"),
        "#import \"@preview/nowhere:1.2.3\": hi\n= One\n#hi",
    )
    .unwrap();
    let run = export(dir.path(), &["paper.typ"]);
    assert!(!run.status.success());
    let told = errors(&run);
    for part in [
        "paper.typ:1: the package @preview/nowhere:1.2.3 is not on this computer",
        "`typst compile paper.typ`",
        "preview/nowhere/1.2.3 with --package-path",
    ] {
        assert!(told.contains(part), "{part}\n{told}");
    }
}

#[test]
fn pictures_beside_the_papers_folder_come_along() {
    let dir = project(PAPER);
    let at = |name: &str| dir.path().join(name);
    fs::create_dir(at("main")).unwrap();
    fs::write(at("main/p.tex"), PAPER.replace("{img/", "{../img/")).unwrap();
    fs::copy(at("more.tex"), at("main/more.tex")).unwrap();
    fs::copy(at("refs.bib"), at("main/refs.bib")).unwrap();
    for (out, root) in [("a", &[][..]), ("b", &["--root", "."][..])] {
        let run = export(dir.path(), &[&["main/p.tex", "-o", out], root].concat());
        assert!(run.status.success(), "{}", errors(&run));
        assert!(at(out).join("figures/dot.png").exists());
    }
}

#[test]
fn a_latin_1_paper_moves() {
    let dir = project(PAPER);
    let paper = PAPER.replace("Ada Lovelace", "Kurt G?del").into_bytes();
    let paper: Vec<u8> = paper
        .into_iter()
        .map(|b| if b == b'?' { 0xF6 } else { b })
        .collect();
    fs::write(dir.path().join("paper.tex"), paper).unwrap();
    let run = export(dir.path(), &["paper.tex", "-j", "elsevier", "-o", "out"]);
    assert!(run.status.success(), "{}", errors(&run));
    assert!(
        errors(&run).contains("note: paper.tex: the file is not in UTF-8 and was read as Latin-1")
    );
    let tex = fs::read_to_string(dir.path().join("out/paper.tex")).unwrap();
    assert!(tex.contains("Kurt Gödel"), "{tex}");
}

#[test]
fn latex_that_latex_cannot_read_stops_with_its_line() {
    let dir = project(&PAPER.replace("\\section{Introduction}", "\\section{Introduction"));
    let run = export(dir.path(), &["paper.tex", "-o", "out"]);
    assert!(!run.status.success());
    assert!(
        errors(&run).contains("line 11 of paper.tex: the brace behind \\section is never closed"),
        "{}",
        errors(&run)
    );
    assert!(!dir.path().join("out").exists());
}
