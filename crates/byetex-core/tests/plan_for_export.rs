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

/// `byetex export` writes addresses with places to break.
#[test]
fn addresses_with_breaks_are_read() {
    let p = plan(
        r"\documentclass[journal]{IEEEtran}
\begin{document}
\title{T}
\author{Ann Lee and Bo Tan%
\thanks{A. Lee and B. Tan are with the X Lab, Oslo (e-mail: \texttt{a.lee@\allowbreak x.\allowbreak org}; \texttt{bo@\allowbreak x.\allowbreak org}).}}
\maketitle
Text.
\end{document}",
    );
    let typst = &p.plan.main_typst;
    for mail in ["a.lee@x.org", "bo@x.org"] {
        assert!(typst.contains(mail), "{mail}: {typst}");
    }
}

#[test]
fn the_language_of_the_paper_comes_along() {
    for (packages, lang) in [
        (r"\usepackage[ngerman,provide=*]{babel}", "de"),
        (r"\usepackage[english,french]{babel}", "fr"),
        (r"\usepackage[main=spanish,english]{babel}", "es"),
        (
            r"\usepackage{polyglossia}\setmainlanguage[variant=brazilian]{portuguese}",
            "pt",
        ),
    ] {
        let p = plan(&format!(
            "\\documentclass{{article}}\n{packages}\n\\begin{{document}}\nX.\n\\end{{document}}"
        ));
        let typst = &p.plan.main_typst;
        assert!(
            typst.contains(&format!("#set text(lang: \"{lang}\")")),
            "{packages}: {typst}"
        );
    }
    let p = plan("\\documentclass{article}\n\\begin{document}\nX.\n\\end{document}");
    assert!(!p.plan.main_typst.contains("lang:"));
}

#[test]
fn authors_are_joined_in_their_language() {
    let p = plan(
        r"\documentclass[journal]{IEEEtran}
\usepackage[ngerman]{babel}
\begin{document}
\title{T}
\author{Jan Otto, Ute Kern und Eva Moll%
\thanks{J. Otto und U. Kern: Institut A, 21255 Tostedt.}%
\thanks{E. Moll: Werk B, 21073 Hamburg.}}
\maketitle
Text.
\end{document}",
    );
    let typst = &p.plan.main_typst;
    assert!(!typst.contains("Kern und"), "{typst}");
    assert!(typst.contains("Eva Moll"), "{typst}");
}

/// The abstract was in a file with `\endinput`, and the paper ended there.
#[test]
fn endinput_ends_its_own_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("abstract.tex"),
        "\\begin{abstract}\nShort.\n\\end{abstract}\n\\endinput\nscraps\n",
    )
    .unwrap();
    let main = dir.path().join("main.tex");
    std::fs::write(
        &main,
        "\\documentclass{article}\n\\begin{document}\n\\input{abstract}\nThe body.\n\\end{document}\n",
    )
    .unwrap();
    let typst = plan_for_export(&main, false).unwrap().plan.main_typst;
    assert!(typst.contains("The body."), "{typst}");
    assert!(!typst.contains("scraps"), "{typst}");
}

/// `\\[-6mm]\notag` in the end only moves the text up, and a label in a line
/// without a number means the number that follows.
#[test]
fn a_label_goes_to_the_line_with_the_number() {
    let p = plan(
        r"\documentclass{article}
\begin{document}
\begin{align}\label{a}
 x &= y\,.\\[-6mm]\notag
\end{align}
\begin{align}
 x &= y \label{b} \nonumber \\ z &= w
\end{align}
See \eqref{a} and \eqref{b}.
\end{document}",
    );
    let typst = &p.plan.main_typst;
    assert!(typst.contains("x &= y thin. $ <a>"), "{typst}");
    assert!(typst.contains("z &= w #<b>"), "{typst}");
}

/// A group that stays open is no fault to LaTeX, and no argument of the
/// command in the paragraph before.
#[test]
fn a_group_open_at_the_end_does_not_stop_the_export() {
    let p = plan(
        "\\documentclass{article}\n\\begin{document}\nText.\n\\bibliography{refs}\n\n{\n\\small\nEnd.\n\\end{document}\n",
    );
    assert!(p.plan.main_typst.contains("End."));
    assert!(
        p.notes.iter().any(|n| n.starts_with("line 6:")),
        "{:?}",
        p.notes
    );
}

/// Steps, panels and their labels are read like those of the main file.
#[test]
fn the_body_of_a_float_can_be_a_file() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("alg")).unwrap();
    fs::write(
        dir.path().join("alg/steps.tex"),
        "% The steps\n\\begin{algorithmic}[1]\n\\State One.\n\n\\State\\label{s} Two.\n\\end{algorithmic}\n",
    )
    .unwrap();
    let main = dir.path().join("main.tex");
    fs::write(
        &main,
        "\\documentclass{article}\n\\begin{document}\n\\begin{algorithm}[t]\n\\input{alg/steps}\n\
         \\caption{Steps}\\label{a}\n\\end{algorithm}\nSee \\ref{s}. \\unknowncommand\n\\end{document}\n",
    )
    .unwrap();
    let p = plan_for_export(&main, false).unwrap();
    let typst = &p.plan.main_typst;
    assert!(typst.contains("Two."), "{typst}");
    assert!(typst.contains("See #link(<s>)[2]."), "{typst}");
    // The lines keep their numbers.
    assert!(
        p.plan.warnings.iter().any(|w| w.range.start_line == 7),
        "{:?}",
        p.plan.warnings
    );
}

/// A table in `layout(…)` cannot be read: its citations were not found.
#[test]
fn a_table_that_is_made_to_fit_comes_as_it_is() {
    let p = plan(
        r"\documentclass{article}
\begin{document}
\begin{table}
\resizebox{\textwidth}{!}{\begin{tabular}{l} a \\ \end{tabular}}
\caption{One}
\end{table}
\resizebox{\textwidth}{!}{\begin{tabular}{l} b \\ \end{tabular}}
\end{document}",
    );
    let typst = &p.plan.main_typst;
    assert!(!typst.contains("byetex-fit"), "{typst}");
    assert_eq!(typst.matches("table(").count(), 2, "{typst}");
}
