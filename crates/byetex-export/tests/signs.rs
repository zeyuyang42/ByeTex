//! No sign vanishes: everything that Typst's `sym` has comes out in formulas
//! and in running text. `fixtures/signs/pages.py` compares the printed shapes.

use byetex_export::{export, Options};

const SIGNS: &str = include_str!("fixtures/signs/sym.txt");

fn run(source: &str) -> byetex_export::Export {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    std::fs::write(&path, source).unwrap();
    export(&path, &Options::default()).unwrap()
}

/// As a string of Typst.
fn quoted(sign: &str) -> String {
    let code = |c: char| format!("\\u{{{:x}}}", c as u32);
    format!("\"{}\"", sign.chars().map(code).collect::<String>())
}

#[test]
fn every_sign_is_in_formulas() {
    let formulas: String = SIGNS
        .lines()
        .map(|s| format!("$ H #symbol({}) K $\n\n", quoted(s)))
        .collect();
    let tex = run(&format!("= One\n{formulas}")).tex;
    let shown: Vec<&str> = tex
        .split("\\begin{equation*}\n")
        .skip(1)
        .filter_map(|part| part.split("\n\\end{equation*}").next())
        .collect();
    assert_eq!(shown.len(), SIGNS.lines().count());
    for (sign, tex) in SIGNS.lines().zip(shown) {
        let inner = tex.trim().trim_start_matches('H').trim_end_matches('K');
        let ink = inner.replace("\\ ", "").replace("\\,", "");
        assert!(!ink.trim().is_empty(), "{sign} ({}): {tex}", quoted(sign));
    }
}

#[test]
fn every_sign_is_in_running_text() {
    let words: String = SIGNS
        .lines()
        .map(|s| format!("Before #{} after.\n\n", quoted(s)))
        .collect();
    let out = run(&format!("= One\nSome words.\n\n{words}"));
    for (sign, line) in SIGNS
        .lines()
        .zip(out.tex.lines().filter(|l| l.starts_with("Before ")))
    {
        let inner = line.trim_start_matches("Before").trim_end_matches("after.");
        assert!(
            !inner.trim().is_empty(),
            "{sign} ({}): {line}",
            quoted(sign)
        );
    }
    let lost = out.warnings.iter().find(|w| w.contains("No font has"));
    assert_eq!(lost, None);
}
