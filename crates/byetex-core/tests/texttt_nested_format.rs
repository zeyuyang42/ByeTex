//! `\texttt{\textit{X}}` / `\texttt{\textbf{X}}` rendered the nested font-switch
//! as a literal string — `#raw("\textit{X}")` — because `\texttt` emits its
//! argument verbatim. Peel `\textit`/`\textbf`/`\emph` wrappers and emit a
//! styled monospace form: `#text(style/weight)[#raw("X")]`. Plain `\texttt{X}`
//! is unchanged. Found by the visual grader on gh-klb2-beamer (font-feature slide).

use byetex_core::{convert, ConvertOptions};

fn typ(src: &str) -> String {
    convert(src, &ConvertOptions::default()).typst
}

#[test]
fn plain_texttt_unchanged() {
    let t = typ(r"\documentclass{article}\begin{document}\texttt{plain}\end{document}");
    assert!(t.contains(r#"#raw("plain")"#), "plain texttt changed; got:\n{t}");
}

#[test]
fn texttt_italic_renders_styled_not_literal() {
    let t = typ(r"\documentclass{article}\begin{document}\texttt{\textit{Mono Italic}}\end{document}");
    assert!(!t.contains(r"\textit"), "leaked \\textit literal; got:\n{t}");
    assert!(t.contains(r#"style: "italic""#), "italic style not applied; got:\n{t}");
    assert!(t.contains(r#"#raw("Mono Italic")"#), "lost monospace content; got:\n{t}");
}

#[test]
fn texttt_bold_renders_styled_not_literal() {
    let t = typ(r"\documentclass{article}\begin{document}\texttt{\textbf{Mono Bold}}\end{document}");
    assert!(!t.contains(r"\textbf"), "leaked \\textbf literal; got:\n{t}");
    assert!(t.contains(r#"weight: "bold""#), "bold weight not applied; got:\n{t}");
    assert!(t.contains(r#"#raw("Mono Bold")"#), "lost monospace content; got:\n{t}");
}

#[test]
fn texttt_bold_italic_combines() {
    let t = typ(r"\documentclass{article}\begin{document}\texttt{\textbf{\textit{BI}}}\end{document}");
    assert!(!t.contains(r"\text"), "leaked a font command literal; got:\n{t}");
    assert!(t.contains(r#"weight: "bold""#) && t.contains(r#"style: "italic""#), "bold+italic not combined; got:\n{t}");
    assert!(t.contains(r#"#raw("BI")"#), "lost content; got:\n{t}");
}

/// LaTeX's escapes stand for the character behind them. `\texttt{a\_b}` was
/// printed with its backslash.
#[test]
fn texttt_escapes_are_read() {
    for (latex, raw) in [
        (r"a\_b", "a_b"),
        (r"50\%", "50%"),
        (r"x\&y \#1 \$2", "x&y #1 $2"),
        (r"\{k\}", "{k}"),
        (r"a\textbackslash b", r"a\\b"),
        (r"a\textbackslash{}b", r"a\\b"),
        (r"\textasciitilde/x\textasciicircum{}2", "~/x^2"),
        (r"\~{}/x", "~/x"),
        (r"a~b\ c", "a b c"),
        (r"ann@\allowbreak x.\-org", "ann@x.org"),
        ("one\n  two", "one two"),
        (r"{\_}x", "_x"),
        (r"\textbf{a\_b}", "a_b"),
    ] {
        let t = typ(&format!(
            r"\begin{{document}}\texttt{{{latex}}}\end{{document}}"
        ));
        assert!(
            t.contains(&format!("#raw(\"{raw}\")")),
            "{latex}: want {raw}; got:\n{t}"
        );
    }
}

/// What is more than characters is read as LaTeX, and set in the same font.
#[test]
fn texttt_with_commands_is_read_as_latex() {
    let t = typ(r"\newcommand{\tool}{By\_x}
\begin{document}Use \texttt{\tool{} -n $k$} now.\end{document}");
    assert!(!t.contains("tool"), "the macro is not expanded; got:\n{t}");
    assert!(
        t.contains(r#"#text(font: "DejaVu Sans Mono")[By\_x -n $k$] now."#),
        "got:\n{t}"
    );
}

/// The `&` of LaTeX is an `&` in the string, and no border of a cell.
#[test]
fn texttt_in_a_table_cell_keeps_its_ampersand() {
    let t = typ("\\begin{tabular}{ll}\n\\texttt{R\\&D} & x \\\\\n\\end{tabular}");
    assert!(t.contains(r#"[#raw("R&D")], [x]"#), "got:\n{t}");
}
