//! Emphasis that says something: bold for the significant, red for the bad.

use byetex_export::{export, Options};

const HEAD: &str =
    "#align(center)[#text(17pt)[*On Oxen*]\n\nAda Smith]\n\n= Hills\nWe count the oxen.\n\n";

fn tex(body: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    std::fs::write(&paper, format!("{HEAD}{body}")).unwrap();
    export(&paper, &Options::default()).unwrap().tex
}

fn table(rules: &str, cells: &str) -> String {
    tex(&format!(
        "{rules}\n#figure(table(columns: 3, {cells}), caption: [Bold: large.])"
    ))
}

fn has(tex: &str, parts: &[&str]) {
    for part in parts {
        assert!(tex.contains(part), "missing {part}\n{tex}");
    }
}

const BOLD: &str = "\\textbf{\\boldmath$-2.44$}";

#[test]
fn numbers_with_a_minus_are_bold_too() {
    let shown = table(
        "#let sig(x) = if calc.abs(x) > 2 { strong(str(x)) } else { str(x) }",
        "[*−2.44*], [−1.1], [*α−2 → β*], sig(-2.44), sig(-1.5), [*−2* and *$x$*]",
    );
    has(
        &shown,
        &[
            &format!("{BOLD} & $-1.1$ & \\textbf{{{{\\boldmath$"),
            &format!("{BOLD} & $-1.5$ & "),
        ],
    );
    let shown = tex("Some *words −2.44 here* and so on.");
    has(&shown, &["\\textbf{words {\\boldmath$-2.44$} here}"]);
}

#[test]
fn rules_for_cells_count() {
    let cells = "[a], [−2.44], [b], [c], [2.1], [d]";
    for rule in [
        "#show table.cell.where(x: 1): strong",
        "#show table.cell.where(x: 1): set text(weight: \"bold\")",
        "#show table.cell.where(x: 1): it => text(weight: \"bold\", it)",
        "#show table.cell: it => if it.x == 1 { strong(it) } else { it }",
        "#show table.cell: it => { if it.x == 1 { set text(weight: 700); it } else { it } }",
        "#show table: it => { show table.cell.where(x: 1): strong; it }",
    ] {
        let shown = format!("{rule}\n{}", table(rule, cells));
        has(
            &shown,
            &[&format!("a & {BOLD} & b"), "c & \\textbf{2.1} & d"],
        );
    }
    let shown = table(
        "#show table.cell.where(y: 0): set text(fill: rgb(\"#c00000\"))\n#show table.cell.where(y: 1): emph",
        "[a], [b], [c], [d], [e], [f]",
    );
    has(&shown, &["\\textcolor{textred}{a}", "\\emph{e}"]);
    let shown = table(
        "#show table.cell: it => if it.body == [n] { highlight(it) } else { it }",
        "[a], [n], [c]",
    );
    has(&shown, &["highlight{", "{n}"]);
}

#[test]
fn a_boxed_number_keeps_its_box() {
    let shown = table("", "[a], box(stroke: 1pt, inset: 2pt)[2.4], [c]");
    has(&shown, &["\\fbox{2.4}"]);
}

#[test]
fn a_note_to_bold_words_is_not_bold() {
    let shown = tex("*Oxen $q_1$ stand#footnote[As $q_2$ and _others_ say.]* and _cows#footnote[And _calves_.]_.");
    has(
        &shown,
        &["\\boldsymbol{q_1}", "As $q_2$ and", "\\emph{calves}"],
    );
    assert!(!shown.contains("boldsymbol{q_2"), "{shown}");
}
