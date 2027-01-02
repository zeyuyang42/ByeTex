//! `\NewDocumentCommand`: its arguments were not read, so `#1` was printed.

use byetex_core::{convert, ConvertOptions};

fn body(define: &str, text: &str) -> String {
    let out = convert(&format!("{define}\n{text}"), &ConvertOptions::default());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.typst.trim().to_string()
}

#[test]
fn arguments_come_as_the_command_says() {
    let pair = r"\NewDocumentCommand\pair{O{x} m}{(#1)(#2)}";
    assert_eq!(body(pair, r"\pair{q} \pair[w]{q}."), "(x)(q) (w)(q).");
    let group = r"\NewDocumentCommand{\both}{m G{none}}{#1-#2}";
    assert_eq!(body(group, r"\both{a}{b}, \both{a}."), "a-b, a-none.");
    let round = r"\NewDocumentCommand{\at}{t+ r() D<>{z} m}{#2#3#4}";
    assert_eq!(body(round, r"\at+(a)<b>{c} \at(a){c}"), "abc azc");
}

#[test]
fn a_condition_takes_one_side() {
    let mean = "\\NewDocumentCommand{\\Exp}{ m o }{%\n\\mathbb{E}\\IfValueT{#2}{_{#2}}[#1]}";
    assert_eq!(
        body(mean, r"$\Exp{a}[b]$, $\Exp{a}$"),
        "$bb(E)_(b)[a]$, $bb(E)[a]$"
    );
    let either =
        r"\NewDocumentCommand{\x}{s o}{\IfBooleanTF{#1}{star}{none}\IfNoValueTF{#2}{}{ #2}}";
    assert_eq!(body(either, r"\x*[y], \x."), "star y, none.");
}
