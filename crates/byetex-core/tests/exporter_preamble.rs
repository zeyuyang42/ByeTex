//! What `byetex export` writes into a preamble, and newfloat, babel and
//! fancyvrb know: none of it prints anything.

use byetex_core::{convert, ConvertOptions, ConvertOutput};

fn run(src: &str) -> ConvertOutput {
    convert(src, &ConvertOptions::default())
}

#[test]
fn set_up_of_fonts_and_code_is_silent() {
    let out = run(r"\documentclass{article}
\setlocalecaption{ngerman}{figure}{Bild}
\DeclareUnicodeCharacter{2011}{\nobreak\mbox{-}\nobreak\hspace{0pt}}
\DeclareMathAlphabet{\mathsfit}{T1}{\sfdefault}{\mddefault}{\sldefault}
\SetMathAlphabet{\mathsfit}{bold}{T1}{\sfdefault}{\bfdefault}{\sldefault}
\fvset{breakanywheresymbolpre={},breakaftersymbolpre={}}
\begin{document}
Text $\mathsfit{x}$.
\end{document}");
    assert!(out.warnings.is_empty(), "{:#?}", out.warnings);
    assert!(
        out.typst.trim().ends_with("Text $sans(x)$."),
        "{}",
        out.typst
    );
}

/// The mark is in a table, the text behind it. As two notes, one was empty.
#[test]
fn a_footnote_mark_finds_its_text() {
    let out = run(r"One\footnotemark{} and two\footnotemark.
\footnotetext{The first.}
\footnotetext{The $x$.}
End.");
    let flat = out.typst.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(
        flat,
        "One#footnote[The first.] and two#footnote[The $x$.]. End."
    );
}

/// Two marks for one text, which only the author can sort out.
#[test]
fn a_footnote_mark_without_a_partner_stays() {
    let out = run(r"One\footnotemark{} and two\footnotemark.
\footnotetext{The first.}");
    assert!(out.typst.contains("#footnote[The first.]"), "{}", out.typst);
}
