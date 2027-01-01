//! `byetex export paper.typ`: what the command says, returns and leaves alone.
#![cfg(feature = "export")]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const PAPER: &str = "= Intro
We cite @k.
#figure(image(\"/fig.svg\"), caption: [One])
#figure(image(\"figures/fig.svg\"), caption: [Two])
#bibliography(\"refs.bib\")
";

const BIB: &str = "% keep this\n@article{k, author={A. Kay}, title={On Keys}, journal={J}, year={2020}, file={/home/me/k.pdf}}\n";

fn svg(color: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" height=\"10\">\
         <rect width=\"20\" height=\"10\" fill=\"{color}\"/></svg>"
    )
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    fs::create_dir(at("figures")).unwrap();
    fs::write(at("paper.typ"), PAPER).unwrap();
    fs::write(at("refs.bib"), BIB).unwrap();
    fs::write(at("fig.svg"), svg("red")).unwrap();
    fs::write(at("figures/fig.svg"), svg("blue")).unwrap();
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

/// Every file with its content.
fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(files(&path));
        } else {
            out.push((path.display().to_string(), fs::read(&path).unwrap()));
        }
    }
    out.sort();
    out
}

#[test]
fn nothing_that_was_read_is_overwritten() {
    let dir = project();
    let before = files(dir.path());
    let run = export(dir.path(), &["paper.typ", "-o", ".", "--force"]);
    assert_eq!(run.status.code(), Some(1), "{}", errors(&run));
    let said = errors(&run);
    assert!(said.contains("refs.bib"), "{said}");
    assert!(said.contains("another output folder"), "{said}");
    assert!(files(dir.path()) == before, "a file has changed");
}

#[test]
fn an_old_export_is_overwritten_when_asked() {
    let dir = project();
    let run = export(dir.path(), &["paper.typ", "-o", "out"]);
    assert!(run.status.success(), "{}", errors(&run));
    let first = files(&dir.path().join("out"));
    let run = export(dir.path(), &["paper.typ", "-o", "out"]);
    assert_eq!(run.status.code(), Some(1));
    assert!(errors(&run).contains("--force"), "{}", errors(&run));
    let run = export(dir.path(), &["paper.typ", "-o", "out", "--force"]);
    assert!(run.status.success(), "{}", errors(&run));
    assert!(files(&dir.path().join("out")) == first);
}

#[test]
fn a_latex_paper_s_files_are_safe_too() {
    let dir = project();
    let at = |name: &str| dir.path().join(name);
    fs::write(
        at("old.tex"),
        "\\documentclass{article}\\begin{document}\\title{On Cats}\\author{Ann Bee}\\maketitle
\\section{One}Text \\cite{k}.\\bibliographystyle{plain}\\bibliography{refs}\\end{document}\n",
    )
    .unwrap();
    fs::create_dir(at("sub")).unwrap();
    fs::rename(at("old.tex"), at("sub/old.tex")).unwrap();
    fs::rename(at("refs.bib"), at("sub/refs.bib")).unwrap();
    // The `.tex` has a name that is free, its bibliography has not.
    fs::copy(at("sub/old.tex"), at("sub/new.ltx")).unwrap();
    let before = files(dir.path());
    let run = export(dir.path(), &["sub/new.ltx", "-o", "sub", "--force"]);
    assert_eq!(run.status.code(), Some(1), "{}", errors(&run));
    assert!(errors(&run).contains("refs.bib"), "{}", errors(&run));
    assert!(files(dir.path()) == before, "a file has changed");
}

#[test]
fn the_last_line_says_what_to_do_next() {
    let dir = project();
    let run = export(dir.path(), &["paper.typ", "-o", "out"]);
    assert_eq!(run.status.code(), Some(0), "{}", errors(&run));
    // For scripts: the file and nothing else.
    let shown = String::from_utf8_lossy(&run.stdout).into_owned();
    assert_eq!(shown.trim(), "out/paper.tex");
    let said = errors(&run);
    let last = said.lines().last().unwrap_or_default();
    assert!(
        last.contains("latexmk -pdf paper.tex") && last.contains("out"),
        "{said}"
    );
}

#[test]
fn a_paper_that_typst_rejects_ends_with_an_error() {
    let dir = project();
    fs::write(dir.path().join("paper.typ"), "= A\nSee @gone.\n").unwrap();
    let run = export(dir.path(), &["paper.typ", "-o", "out"]);
    assert_eq!(run.status.code(), Some(1));
    let said = errors(&run);
    assert!(said.contains("paper.typ:2:"), "{said}");
    assert!(said.contains("label `<gone>` does not exist"), "{said}");
    assert!(run.stdout.is_empty());
    assert!(!dir.path().join("out").exists());
}

#[test]
fn a_reference_without_a_target_does_not_stop_a_latex_paper() {
    let dir = project();
    fs::write(
        dir.path().join("old.tex"),
        "\\documentclass{article}\\begin{document}\\title{On Cats}\\author{Ann Bee}\\maketitle
\\section{One}Text in Section~\\ref{gone}.\\end{document}\n",
    )
    .unwrap();
    let run = export(dir.path(), &["old.tex", "-o", "out"]);
    assert!(run.status.success(), "{}", errors(&run));
    assert!(errors(&run).contains("gone"), "{}", errors(&run));
}
