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

/// The text of a box stood right behind the sentence before it, and a dot
/// between them became a part of a label.
#[test]
fn a_box_begins_a_paragraph() {
    for (define, name) in [
        ("\\newtcolorbox{mybox}{colback=gray}\n", "mybox"),
        ("", "tcolorbox"),
    ] {
        let out = converted(&format!(
            "{define}One.\n\\begin{{{name}}}\nTwo.\n\\end{{{name}}}\nThree."
        ));
        let text = out.typst.trim().replace("\n\n\n", "\n\n");
        assert_eq!(text, "One.\n\nTwo.\n\nThree.", "{name}");
    }
}

#[test]
fn minted_is_code() {
    for options in ["", "[fontsize=\\footnotesize,breaklines]"] {
        let out = converted(&format!(
            "\\begin{{minted}}{options}{{python}}\ndef f():\n    return \"$x$\"\n\\end{{minted}}"
        ));
        let want = r#"#raw("def f():\n    return \"$x$\"", block: true, lang: "python")"#;
        assert_eq!(out.typst.trim(), want);
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    }
}

/// `escapeinside` lets LaTeX into the code: what it prints is not the source.
#[test]
fn latex_within_code_is_named() {
    for env in ["minted", "lstlisting"] {
        let language = if env == "minted" { "{python}" } else { "" };
        let out = converted(&format!(
            "\\newcommand{{\\size}}{{K}}\n\
             \\begin{{{env}}}[escapeinside=@@]{language}\nf(@$\\size$@, @$a_1$@)\n\\end{{{env}}}"
        ));
        assert!(out.typst.contains(r#"#raw("f(K, a_1)"#), "{}", out.typst);
    }
}

/// The length behind `\vskip` and `\kern` was printed.
#[test]
fn a_length_without_braces_is_a_space() {
    for (tex, typst) in [
        (r"a\vskip 0.3in\noindent b", "a#v(0.3in);b"),
        (r"a\vskip .2in plus 1fil minus 2pt b", "a#v(.2in); b"),
        (r"a\hskip 2pt\relax b\kern-1pt c", "a#h(2pt); b#h(-1pt); c"),
        (r"a\vskip-\parskip b", "a b"),
        (
            r"$a\kern-.1em b\mskip 9mu c$",
            "$a #h(-.1em) b #h(0.500em) c$",
        ),
    ] {
        let out = converted(tex);
        assert_eq!(out.typst.trim(), typst, "{tex}");
        assert!(out.warnings.is_empty(), "{tex}: {:?}", out.warnings);
    }
}
