//! To the grammar every `{…}` behind a command is its argument. What the command
//! does not take is the text that follows, and was lost without a warning.

use byetex_core::{convert, ConvertOptions};

fn typst(src: &str) -> String {
    let out = convert(src, &ConvertOptions::default());
    assert!(out.warnings.is_empty(), "{src}: {:?}", out.warnings);
    out.typst.trim().to_string()
}

#[test]
fn a_group_behind_a_command_without_arguments() {
    for command in [
        r"\quad",
        r"\,",
        r"\hfill",
        r"\par",
        r"\noindent",
        r"\bf",
        r"\it",
        r"\bfseries",
        r"\LaTeX",
        r"\ldots",
        r"\medskip",
        r"\color{gray}",
        r"\vspace{2pt}",
        r"\hspace{2pt}",
    ] {
        let t = typst(&format!("Start {command} {{the group}} end."));
        assert_eq!(t.matches("the group").count(), 1, "{command}: {t}");
        assert!(t.contains("end."), "{command}: {t}");
    }
}

#[test]
fn a_group_behind_the_last_argument() {
    for command in [
        r"\textcolor{red}{a}",
        r"\textbf{a}",
        r"\emph{a}",
        r"\footnote{a}",
        r"\texttt{a}",
        r"\mbox{a}",
        r"\url{a}",
    ] {
        let t = typst(&format!("Start {command} {{\\itshape the $x$ group}} end."));
        assert_eq!(t.matches("the $x$ group").count(), 1, "{command}: {t}");
    }
}

#[test]
fn a_group_in_a_formula() {
    for (source, expected) in [
        (r"$\mathbf{x} {y}$", "$bold(x) y$"),
        (r"$\frac{a}{b} {c}$", "$(a) / (b) c$"),
        (r"$\hat{a}{b}$", "$hat(a) b$"),
        (r"$\sqrt{2}{b}_1$", "$sqrt(2) b_1$"),
        (r"$x_\mathrm{a}{b}$", "$x_(\"a\") b$"),
    ] {
        assert_eq!(typst(source).replace("  ", " "), expected, "{source}");
    }
}

/// The user's own command may have taken the name.
#[test]
fn a_new_meaning_counts() {
    let t = typst("\\renewcommand{\\L}[1]{(#1)}\n\\L{one}{two}");
    assert_eq!(t.matches("one").count(), 1, "{t}");
    assert_eq!(t.matches("two").count(), 1, "{t}");
}
