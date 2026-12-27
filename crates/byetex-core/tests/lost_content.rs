//! Text that used to disappear without a warning.

use byetex_core::{convert, ConvertOptions};

fn typ(body: &str) -> String {
    let source = format!("\\documentclass{{article}}\\begin{{document}}\n{body}\n\\end{{document}}");
    convert(&source, &ConvertOptions::default()).typst
}

#[test]
fn a_braced_cell_behind_a_rule_or_a_row_end_stays() {
    let t = typ(
        "\\begin{tabular}{lr}\n\\toprule\n{\\bfseries head} & x\\\\\n\\midrule\n\
         {\\bfseries lift} & 2\\\\\n{\\em gate} & 3\\\\\n\\end{tabular}",
    );
    for cell in ["[#strong[head]], [x]", "[#strong[lift]], [2]", "[#emph[gate]], [3]"] {
        assert!(t.contains(cell), "{cell} in:\n{t}");
    }
}

#[test]
fn number_columns_and_own_column_types_count() {
    let t = typ("\\begin{tabular}{ldD{.}{.}{2}S[table-format=1.2]Y}\na & 1 & 2 & 3 & last\\\\\n\\end{tabular}");
    assert!(t.contains("columns: 5"), "{t}");
    assert!(t.contains("[a], [1], [2], [3], [last]"), "{t}");
}

#[test]
fn a_label_inside_a_title_names_the_title() {
    let t = typ(
        "\\section{\\label{sec:a}First}\nSee \\ref{sec:a} and \\ref{fig:b}.\n\
         \\begin{figure}\\includegraphics{b.png}\n\\caption{\\label{fig:b}(a) A cloud.}\n\\end{figure}",
    );
    assert!(t.contains("= First <sec:a>"), "{t}");
    assert!(t.contains(") <fig:b>"), "{t}");
    assert!(!t.contains("kind: \"anchor\""), "{t}");
}

#[test]
fn a_caption_stays_when_the_body_has_a_reference() {
    let t = typ(
        "\\begin{equation}x\\label{eq:a}\\end{equation}\n\
         \\begin{algorithm}\\caption{Rating}\n\\begin{algorithmic}\n\
         \\State compute by \\eqref{eq:a}\n\\State return\n\\end{algorithmic}\\end{algorithm}",
    );
    assert!(t.contains("caption: [Rating]"), "{t}");
    assert!(t.contains("[2.]"), "the second line is a line: {t}");
}

#[test]
fn text_behind_a_proof_is_a_new_paragraph() {
    let t = typ("\\begin{proof}\nClear.\n\\end{proof}\nThe rates combine.");
    assert!(t.contains("$square$\n\n\nThe rates") || t.contains("$square$\n\nThe rates"), "{t}");
}

#[test]
fn every_letter_of_a_mixed_word_is_a_variable() {
    let t = typ("$ab12345678abc123456abcdef$ and $x^{2ab3cd}$");
    assert!(!t.contains("abc") && !t.contains("3cd"), "{t}");
}

#[test]
fn a_citation_with_brackets_in_its_keys_is_no_panic() {
    let t = typ("Refs.~\\cite{[See ]a,*[x][{, and y}]b} end.");
    assert!(t.contains("end."), "{t}");
}
