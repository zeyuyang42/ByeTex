//! `byetex scan` and `byetex check` as an agent calls them.

use std::fs;
use std::process::{Command, Output};

fn byetex(args: &[&str], dir: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_byetex"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn paper() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("src")).unwrap();
    fs::write(
        d.path().join("src/main.tex"),
        "\\documentclass{article}\n\\newcommand{\\R}{\\mathbb{R}}\n\\begin{document}\n\\section{Intro}\nLet $x \\in \\R$ and $k_X(X_i)$.\n\\end{document}\n",
    )
    .unwrap();
    d
}

#[test]
fn scan_takes_a_folder_and_gives_line_numbers() {
    let d = paper();
    let out = byetex(&["scan", "src"], d.path());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{out:?}");
    assert!(text.contains("4 Intro  2 eq"), "{text}");
    assert!(text.contains("1x \\R = \\mathbb{R}"), "{text}");
}

#[test]
fn check_exits_0_only_when_nothing_is_wrong() {
    if Command::new("typst").arg("--version").output().is_err() {
        eprintln!("SKIPPED: typst is not installed");
        return;
    }
    let d = paper();
    let good = "= Intro\nLet $x in RR$ and $k_X (X_i)$.\n";
    fs::write(d.path().join("good.typ"), good).unwrap();
    fs::write(d.path().join("bad.typ"), good.replace("k_X (", "k_X(")).unwrap();

    let out = byetex(&["check", "src", "good.typ"], d.path());
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("equations 2/2 same"), "{text}");

    let out = byetex(&["check", "src", "bad.typ"], d.path());
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("main.tex:5 [script] k_X(X_i)"), "{text}");

    let out = byetex(&["check", "src", "bad.typ", "--json"], d.path());
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["problems"][0]["kind"], "script");
}
