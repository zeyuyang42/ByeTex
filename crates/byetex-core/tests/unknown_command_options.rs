//! What an unknown command takes with it when it is left out, and the code
//! blocks of fancyvrb. Both are in the LaTeX that `byetex export` writes, which
//! has to be readable again.

use byetex_core::{convert, ConvertOptions, ConvertOutput};

fn run(src: &str) -> ConvertOutput {
    convert(src, &ConvertOptions::default())
}

#[test]
fn the_option_goes_with_the_command() {
    let out = run(r"Before \unk[t] after.");
    assert_eq!(out.typst.trim(), "Before  after.");
    assert_eq!(out.warnings.len(), 1, "{:#?}", out.warnings);
}

/// One argument may be the author's text, several are a definition.
#[test]
fn text_behind_an_option_stays() {
    let out = run(r"Before \unk[t]{some text} after.");
    assert_eq!(out.typst.trim(), "Before some text after.");
    let out = run(r"Before \unk[sections]{l}{1}{} after.");
    assert_eq!(out.typst.trim(), "Before  after.");
}

/// These lost their text, or printed the options.
#[test]
fn boxes_print_what_is_in_them() {
    for (tex, typst) in [
        (r"\hyperref[par:case]{Case 1}", "Case 1"),
        (r"\makebox{in $x$}", "in $x$"),
        (
            r"\makebox[\dimexpr\textwidth-4em\relax][c]{in $x$}",
            "in $x$",
        ),
        (r"\framebox[2em][c]{f}", "f"),
        (r"\raisebox{1ex}{up}", "up"),
        (r"\raisebox{1ex}[0pt][0pt]{up}", "up"),
        (r"\parbox[t]{4em}{par}", "par"),
        (r"\parbox{4em}{par}", "par"),
        (r"\rotatebox[origin=c]{90}{turned}", "turned"),
    ] {
        let out = run(&format!("A {tex} b."));
        assert_eq!(out.typst.trim(), format!("A {typst} b."), "{tex}");
        assert!(out.warnings.is_empty(), "{tex} {:#?}", out.warnings);
    }
}

/// Only what stands right behind the command is its own.
#[test]
fn brackets_behind_a_space_are_text() {
    let out = run(r"Before \unk [see below] after.");
    assert!(out.typst.contains("see below"), "{}", out.typst);
}

#[test]
fn suppressfloats_is_silent() {
    let out = run("One.\n\n\\suppressfloats[t] % no figure above\nTwo. \\suppressfloats\nThree.");
    assert!(!out.typst.contains("[t]"), "{}", out.typst);
    assert!(out.typst.contains("Three."), "{}", out.typst);
    assert!(out.warnings.is_empty(), "{:#?}", out.warnings);
}

#[test]
fn fancyvrb_is_verbatim() {
    let out = run("Code:\n\\begin{Verbatim}[fontsize=\\small, frame=single]
def f(x): return x % 2  # {odd
  \\foo & \"bar\"
\\end{Verbatim}\nAfter.");
    assert!(
        out.typst
            .contains(r#"#raw("def f(x): return x % 2  # {odd\n  \\foo & \"bar\"", block: true)"#),
        "{}",
        out.typst
    );
    assert!(out.typst.contains("After."), "{}", out.typst);
    assert!(out.warnings.is_empty(), "{:#?}", out.warnings);
}
