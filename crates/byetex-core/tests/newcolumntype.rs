//! `\newcolumntype` (array.sty): a letter of the author's stands for a column
//! with a width, an alignment or a font. The definition was dropped with a
//! warning, its rest leaked into the text, and `C{3cm}` was read as the three
//! columns `C`, `c` and `m`.

use byetex_core::{convert, ConvertOptions, ConvertOutput};

fn run(src: &str) -> ConvertOutput {
    convert(src, &ConvertOptions::default())
}

fn clean(src: &str) -> String {
    let out = run(src);
    assert!(out.warnings.is_empty(), "warnings:\n{:#?}", out.warnings);
    out.typst
}

fn has(typst: &str, wanted: &[&str]) {
    for want in wanted {
        assert!(typst.contains(want), "want {want};\noutput:\n{typst}");
    }
}

#[test]
fn a_column_with_a_width() {
    let t = clean(
        r"\newcolumntype{C}[1]{>{\centering\arraybackslash}p{#1}}
\begin{tabular}{lC{3cm}C{0.2\textwidth}}
a & b & c \\
\end{tabular}",
    );
    has(
        &t,
        &["columns: (auto, 3cm, 20%)", "align: (left, center, center)"],
    );
}

#[test]
fn the_unit_can_be_in_the_definition() {
    let t = clean(
        r"\newcolumntype{x}[1]{>{\centering\arraybackslash}p{#1pt}}
\begin{tabular}{l*{2}{x{40}}}
a & b & c \\
\end{tabular}",
    );
    has(
        &t,
        &[
            "columns: (auto, 40pt, 40pt)",
            "align: (left, center, center)",
        ],
    );
}

#[test]
fn a_definition_prints_nothing_and_warns_of_nothing() {
    let t = clean(
        r"\newcolumntype{L}[1]{>{\raggedright\arraybackslash}p{#1}}
\newcolumntype{Y}{>{\RaggedRight\arraybackslash}X}
Text",
    );
    assert_eq!(t.trim(), "Text");
}

#[test]
fn a_font_in_the_definition_reaches_its_own_column() {
    let t = clean(
        r"\newcolumntype{B}{>{\bfseries}X}
\begin{tabularx}{\textwidth}{Bl}
a & b \\
\end{tabularx}",
    );
    has(&t, &["[#strong[a]], [b]"]);
}

#[test]
fn a_type_made_of_another_type() {
    let t = clean(
        r"\newcolumntype{R}[1]{>{\raggedleft\arraybackslash}p{#1}}
\newcolumntype{S}{R{2cm}}
\begin{tabular}{S|l}
a & b \\
\end{tabular}",
    );
    has(&t, &["columns: (2cm, auto)", "align: (right, left)"]);
}

/// A type that names itself must not go on forever.
#[test]
fn a_type_made_of_itself() {
    let t = clean(
        r"\newcolumntype{c}{>{\bfseries}c}
\begin{tabular}{cl}
a & b \\
\end{tabular}",
    );
    has(&t, &["columns: 2"]);
}

/// `H` hides its column. That is not supported, so the user has to hear of it.
#[test]
fn what_is_not_supported_still_warns() {
    let out = run(r"\newcolumntype{H}{>{\setbox0=\hbox\bgroup}c<{\egroup}@{}}
\begin{tabular}{lH}
a & b \\
\end{tabular}");
    let warned = out
        .warnings
        .iter()
        .filter(|w| format!("{:?}", w.category).contains("newcolumntype"))
        .count();
    assert_eq!(warned, 1, "warnings:\n{:#?}", out.warnings);
    has(&out.typst, &["columns: 2"]);
    assert!(!out.typst.contains("setbox"), "{}", out.typst);
}

/// `\arraybackslash` gives `\\` its meaning back; rows are read without it.
#[test]
fn arraybackslash_in_a_cell_is_silent() {
    let t = clean("\\begin{tabular}{ll}\na & \\arraybackslash b \\\\\n\\end{tabular}");
    has(&t, &["[a], [b]"]);
}

/// `tt` is what url.sty starts with and `same` is how links come out here.
/// Another style asks for a change that is not made.
#[test]
fn urlstyle_warns_only_when_it_changes_something() {
    assert!(run("\\urlstyle{tt}\nText").warnings.is_empty());
    assert!(run("\\urlstyle{same}\nText").warnings.is_empty());
    assert_eq!(run("\\urlstyle{sf}\nText").warnings.len(), 1);
}
