//! What `byetex export` asks of the converter for a `.tex` paper.

use std::fs;
use std::path::Path;

use byetex_core::project::{plan_for_export, ExportPlan};

fn write(dir: &Path, name: &str, data: impl AsRef<[u8]>) {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
}

fn plan(tex: impl AsRef<[u8]>) -> ExportPlan {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "p.tex", tex);
    plan_for_export(&dir.path().join("p.tex"), false).unwrap()
}

/// The missing brace closes at the end of the paper, far behind the title page.
#[test]
fn an_open_brace_on_the_title_page_is_no_panic() {
    let p = plan(
        r"\documentclass{acmart}
\begin{document}
\title{A paper}
\author{Ann Bee}
\affiliation{\institution{University of X}
\maketitle
\section{One}
Some \emph{text} here.}
\end{document}",
    );
    assert!(p.plan.main_typst.contains("A paper"));
}

/// LaTeX makes nothing of it either, and what came out was garbage.
#[test]
fn an_argument_that_is_never_closed_stops() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "p.tex",
        "\\documentclass{article}\n\\begin{document}\n\\section{One {two}\nText $x$.\n\\end{document}",
    );
    let error = plan_for_export(&dir.path().join("p.tex"), false).unwrap_err();
    assert_eq!(
        error.to_string(),
        "line 3 of p.tex: the brace behind \\section is never closed, and LaTeX stops there; \
         close it and try again"
    );
}

/// LaTeX only remarks on this one.
#[test]
fn a_group_that_is_never_closed_is_told() {
    let p = plan("\\documentclass{article}\n\\begin{document}\nA {\\bf b.\n\\end{document}");
    assert_eq!(
        p.notes,
        ["line 3: the brace that opens here is never closed; the text from here on may be damaged"]
    );
}

#[test]
fn a_brace_too_many_and_an_open_environment_are_told() {
    let p = plan("\\documentclass{article}\n\\begin{document}\nA } b.\n\\begin{itemize}\n\\item c\n\\end{document}");
    assert_eq!(
        p.notes,
        [
            "line 3: this brace closes nothing; the text around it may be damaged",
            "line 4: \\begin{itemize} has no \\end{itemize}; the text from here on may be damaged",
        ]
    );
}

/// None of these is a mistake.
#[test]
fn a_sound_paper_gets_no_such_note() {
    let p = plan(
        r"\documentclass{article}
\newenvironment{foo}{\begin{quote}}{\end{quote}}
\newcommand{\be}{\begin{equation}}
\def\ee{\end{equation}}
\begin{document}
\verb|{| and \verb+\begin{x}+ and \{ and \lstinline!}!. % {
\begin{verbatim}
{ \begin{itemize}
\end{verbatim}
\begin{lstlisting}[language=C]
if (x) {
\end{lstlisting}
\be a \ee
\begin{comment}
{{{
\end{comment}
\begin{foo}x\end{foo}
\end{document}
} what follows is not read",
    );
    assert!(p.notes.is_empty(), "{:#?}", p.notes);
}

/// Old papers are in Latin-1 (or what Windows made of it).
#[test]
fn a_latin_1_paper_is_read() {
    let mut tex = b"\\documentclass{article}\n\\usepackage[latin1]{inputenc}\n\\begin{document}\nM\xFCller \x96 caf\xE9\n\\end{document}".to_vec();
    let p = plan(&tex);
    assert!(
        p.plan.main_typst.contains("Müller – café"),
        "{}",
        p.plan.main_typst
    );
    assert_eq!(
        p.notes,
        ["the file is not in UTF-8 and was read as Latin-1"]
    );

    // One stray byte in a UTF-8 file.
    tex = "\\documentclass{article}\n\\begin{document}\nŁódź ".into();
    tex.extend(b"caf\xE9\n\\end{document}");
    let p = plan(&tex);
    assert!(p.plan.main_typst.contains("Łódź café"));
}

/// Another alphabet cannot be guessed.
#[test]
fn an_encoding_we_cannot_read_is_named() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "p.tex",
        b"\\documentclass{article}\n\\usepackage[koi8-r]{inputenc}\n\\begin{document}\n\xC1\xC2\n\\end{document}",
    );
    let error = plan_for_export(&dir.path().join("p.tex"), false)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("koi8-r") && error.contains("save it as UTF-8"),
        "{error}"
    );
}

/// Included files and the bibliography are read the same way.
#[test]
fn an_included_latin_1_file_is_read() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "p.tex",
        "\\documentclass{article}\n\\begin{document}\n\\input{more}\n\\end{document}",
    );
    write(dir.path(), "more.tex", b"Erd\xF6s was here.");
    let p = plan_for_export(&dir.path().join("p.tex"), false).unwrap();
    assert!(
        p.plan.main_typst.contains("Erdös was here."),
        "{}",
        p.plan.main_typst
    );
}

/// The picture is in a folder beside the paper's. Typst reads nothing outside
/// its project, so it has to come inside.
#[test]
fn a_picture_in_a_sibling_folder_comes_into_the_project() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "figs/a.png", "x");
    write(dir.path(), "main/figs/a.png", "y");
    write(
        dir.path(),
        "main/p.tex",
        "\\documentclass{article}\n\\begin{document}\n\\includegraphics{../figs/a.png}\n\\includegraphics{figs/a.png}\n\\end{document}",
    );
    let p = plan_for_export(&dir.path().join("main/p.tex"), false).unwrap();
    assert!(!p.plan.main_typst.contains(".."), "{}", p.plan.main_typst);
    let mut dests = Vec::new();
    for asset in &p.plan.assets {
        let dest = asset.rel_dest.to_str().unwrap();
        assert!(p.plan.main_typst.contains(&format!("\"{dest}\"")), "{dest}");
        dests.push(dest);
    }
    dests.sort();
    dests.dedup();
    assert_eq!(dests.len(), 2, "{dests:?}");
}

/// "Re-create with cetz" helps nobody who wants LaTeX.
#[test]
fn a_tikz_picture_is_told_in_terms_of_latex() {
    let p = plan(
        "\\documentclass{article}\n\\begin{document}\n\\begin{tikzpicture}\\draw (0,0);\\end{tikzpicture}\n\\end{document}",
    );
    let said = format!("{} {:?}", p.plan.main_typst, p.plan.warnings[0].message);
    assert!(!said.contains("cetz"), "{said}");
    assert!(said.contains("copy it from"), "{said}");
}

/// One line has no lines to hang a label on: it was lost, and so was every
/// reference to it.
#[test]
fn the_label_of_an_align_of_one_line_is_that_of_the_equation() {
    let p = plan(
        r"\documentclass{article}
\begin{document}
See \eqref{a}, \eqref{b} and \eqref{c}.
\begin{align}\label{a}
 x &= y
\end{align}
\begin{align}
 x &= y \label{b} \\ z &= w \label{c}
\end{align}
\end{document}",
    );
    let typst = &p.plan.main_typst;
    assert!(typst.contains("x &= y $ <a>"), "{typst}");
    assert_eq!(typst.matches("<a>").count(), 1, "{typst}");
    for row in ["#<b>", "#<c>"] {
        assert!(typst.contains(row), "{typst}");
    }
}
