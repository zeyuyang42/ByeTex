//! Every command is an environment, too: `\begin{small}` is `{\small`.

use byetex_core::{convert, ConvertOptions, ConvertOutput};

fn converted(src: &str) -> ConvertOutput {
    convert(src, &ConvertOptions::default())
}

#[test]
fn the_text_in_a_font_environment_stays() {
    for env in [
        "small",
        "footnotesize",
        "bfseries",
        "itshape",
        "em",
        "sffamily",
    ] {
        let out = converted(&format!(
            "A.\n\\begin{{{env}}}\nThe text $x$.\n\\end{{{env}}}\nB."
        ));
        assert!(out.typst.contains("The text $x$."), "{env}: {}", out.typst);
        assert!(out.warnings.is_empty(), "{env}: {:?}", out.warnings);
    }
    let out = converted(r"$x = \begin{displaystyle} \frac{a}{b} \end{displaystyle}$");
    assert!(out.typst.contains("(a) / (b)"), "{}", out.typst);
}

/// Options over several lines, with `blue!10` in them.
#[test]
fn a_frame_with_options_keeps_its_text() {
    let out = converted(
        "\\documentclass{article}\n\\newmdenv[\n  backgroundcolor=blue!10,\n  linecolor=gray!60!black,\n  \
         roundcorner=8pt\n]{findings}\n\\begin{document}\n\\begin{findings}\nThey imply nothing.\n\
         \\end{findings}\n\\end{document}\n",
    );
    assert!(out.typst.contains("They imply nothing."), "{}", out.typst);
}

/// What journals ask for next to the abstract.
#[test]
fn subject_classes_stay() {
    let out = converted("\\begin{AMS}\n62F35, 62H25\n\\end{AMS}");
    assert!(out.typst.contains("62F35, 62H25"), "{}", out.typst);
}

#[test]
fn small_signs_in_the_text() {
    let out = converted("A \\\nB, \\textlangle x\\textrangle, 5\\,\\euro{} and \\texteuro.");
    assert!(out.typst.contains("B, ⟨x⟩, 5"), "{}", out.typst);
    assert_eq!(out.typst.matches('€').count(), 2, "{}", out.typst);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn the_title_of_a_box_stays() {
    let out = converted(
        "\\begin{tcolorbox}[enhanced, title={Prompt, \\emph{long}}, colback=white]\nBody.\n\\end{tcolorbox}",
    );
    assert!(out.typst.contains("*Prompt, _long_*"), "{}", out.typst);
    assert!(out.typst.contains("Body."), "{}", out.typst);
    let out = converted("\\begin{tcolorbox}[subtitle style={x}]\nBody.\n\\end{tcolorbox}");
    assert_eq!(out.typst.trim(), "Body.");
}

/// The options of `\newtcblisting` stood at the top of the paper.
#[test]
fn a_definition_of_a_listing_prints_nothing() {
    let out = converted(
        "\\newtcblisting{prompt}[1][]{\n  listing only,\n  listing options={basicstyle=\\ttfamily},\n  #1\n}\nText.",
    );
    assert_eq!(out.typst.trim(), "Text.");
}

/// Panels with code in them have no picture, and were left out.
#[test]
fn code_in_a_panel_stays() {
    let out = converted(
        "\\begin{figure}\n\\begin{subfigure}[t]{0.3\\textwidth}\n\\begin{verbatim}\ndef first():\n\\end{verbatim}\n\
         \\end{subfigure}%\n\\hfill%\n\\begin{subfigure}[t]{0.3\\textwidth}\n\\begin{verbatim}\ndef second():\n\
         \\end{verbatim}\n\\end{subfigure}\n\\caption{Code}\n\\end{figure}",
    );
    for text in ["def first():", "def second():", "Code"] {
        assert!(out.typst.contains(text), "{}", out.typst);
    }
    assert!(!out.typst.contains("0.3"), "{}", out.typst);
}

/// The bar for the same authors in a bibliography of BibTeX.
#[test]
fn a_rule_in_the_text_is_a_dash() {
    let out = converted(r"\leavevmode\vrule height 2pt depth -1.6pt width 23pt, \emph{A title}");
    assert_eq!(out.typst.trim(), "———, _A title_");
    let out = converted(r"\vrule width 23pt{} and \vrule height 2pt b");
    assert_eq!(out.typst.replace("  ", " ").trim(), "——— and b");
}
