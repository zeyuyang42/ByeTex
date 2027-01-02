//! Formulas that Typst set differently from LaTeX although every symbol was
//! right: braces that only group were printed, scripts moved over their
//! relation, and brackets lost their size or shape.

use byetex_core::{convert, ConvertOptions};

fn formula(tex: &str) -> String {
    let out = convert(&format!("${tex}$"), &ConvertOptions::default());
    assert!(out.warnings.is_empty(), "{tex}: {:#?}", out.warnings);
    let typst = out.typst.trim();
    let typst = typst.strip_prefix('$').and_then(|t| t.strip_suffix('$'));
    typst.unwrap_or_else(|| panic!("{tex}")).trim().to_string()
}

fn check(cases: &[(&str, &str)]) {
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(tex, want)| {
            let got = formula(tex);
            (got != *want).then(|| format!("{tex}\n   got {got}\n  want {want}"))
        })
        .collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn braces_that_group_are_not_printed() {
    check(&[
        (r"175{,}344", r#"175","344"#),
        (r"{a}b", "a b"),
        (r"{x}{y}", "x y"),
        (r"{}^2", r#"""^2"#),
        (r"{a+b}", "a+b"),
        (r"f{(x)}", "f (x)"),
        (r"{\rm d}x", "upright(d) x"),
    ]);
}

/// LaTeX sets `{=}` without the space of a relation.
#[test]
fn a_sign_in_braces_has_no_space_around_it() {
    check(&[
        (r"x{=}y", r#"x class("normal", =) y"#),
        (r"(M, {\leq}, 1)", r#"(M, class("normal", <=), 1)"#),
        (r"a{\cdot}b", r#"a class("normal", dot.c) b"#),
        (r"{!}v", r#"class("normal", !) v"#),
    ]);
}

/// Typst puts them above and below every relation.
#[test]
fn the_scripts_of_a_relation_stand_beside_it() {
    check(&[
        (r"\Gamma \vdash^n e", "Gamma scripts(tack.r)^n e"),
        (r"\vdash_\rho^{a b}", "scripts(tack.r)_(rho)^(a b)"),
        (r"a \leq_k b", "a scripts(<=)_k b"),
        (r"a =_d b", "a scripts(=)_d b"),
        (r"e \rightsquigarrow^k v", "e scripts(arrow.r.squiggly)^k v"),
        (r"\sum_i x_i", "sum_i x_i"),
    ]);
}

#[test]
fn matrices_keep_their_brackets() {
    check(&[
        (r"\begin{pmatrix}a&b\\c&d\end{pmatrix}", "mat(a, b; c, d)"),
        (
            r"\begin{bmatrix}a&b\\c&d\end{bmatrix}",
            r#"mat(delim: "[", a, b; c, d)"#,
        ),
        (r"\begin{Bmatrix}a\end{Bmatrix}", r#"mat(delim: "{", a)"#),
        (r"\begin{vmatrix}a\end{vmatrix}", r#"mat(delim: "|", a)"#),
        (
            r"\begin{Vmatrix}a\end{Vmatrix}",
            "mat(delim: \"\u{2016}\", a)",
        ),
        (r"\begin{matrix}a&b\end{matrix}", "mat(delim: #none, a, b)"),
        (
            r"\begin{bmatrix}1,2&3\end{bmatrix}",
            r#"mat(delim: "[", 1","2, 3)"#,
        ),
    ]);
}

/// It has no brace of its own; that is what `\left\{` is for.
#[test]
fn an_array_is_a_matrix_without_brackets() {
    check(&[
        (
            r"\left(\begin{array}{cc}a&b\\c&d\end{array}\right)",
            "(mat(delim: #none, a, b; c, d))",
        ),
        (
            r"f=\left\{\begin{array}{ll}a&b\\c&d\end{array}\right.",
            "f=cases(a&b, c&d)",
        ),
    ]);
}

/// Typst stretches what belongs together by itself, but not these.
#[test]
fn left_and_right_stretch_every_bracket() {
    check(&[
        (r"\left( \frac{a}{b} \right)", "((a) / (b))"),
        (r"\left\{ \frac{a}{b} \right\}", r"lr(\{(a) / (b)\})"),
        (r"\left. \frac{a}{b} \right|_0", "lr((a) / (b)|)_0"),
        (r"\left| \frac{a}{b} \right|", "lr(|(a) / (b)|)"),
        (r"\left[ a, b \right)", r#"lr(\[a","b\))"#),
    ]);
}

#[test]
fn words_in_a_math_font_are_words() {
    check(&[
        (r"\mathsf{Int}", r#"sans("Int")"#),
        (r"\mathbf{tick}", r#"bold("tick")"#),
        (r"\mathtt{ab1}", r#"mono("ab1")"#),
        (r"\mathsf{S}", "sans(S)"),
        (r"\bm{ab}", "bold(a b)"),
        (r"\mathbf{x+y}", "bold(x+y)"),
    ]);
}

#[test]
fn spaces_keep_their_width() {
    check(&[
        (r"a\hspace{5em}b", "a #h(5em) b"),
        (r"a\hspace{1em}(b)", "a #h(1em) (b)"),
        (r"\max(a, \allowbreak b)", "max(a, b)"),
    ]);
}

/// A formula in a box that only changes its size.
#[test]
fn a_box_around_a_formula_is_that_formula() {
    check(&[
        (
            "\\adjustbox{max width=0.9\\columnwidth}{%\n$\\displaystyle a = b$}",
            "a = b",
        ),
        (r"\scalebox{0.9}{$a = b$}", "a = b"),
        // A dollar that is printed ends no formula.
        (r"\scalebox{0.9}{$\$ n \leq b$}", r"\$ n <= b"),
    ]);
    let out = convert(
        "A \\adjustbox{max width=\\linewidth}{in $x$} b.",
        &ConvertOptions::default(),
    );
    assert_eq!(out.typst.trim(), "A in $x$ b.");
    assert!(out.warnings.is_empty(), "{:#?}", out.warnings);
}

#[test]
fn a_reference_in_the_text_of_a_formula_is_one() {
    let out = convert(
        "\\begin{equation}\\label{a} x \\end{equation}\n\\[ y \\quad \\text{by \\eqref{a}} \\]",
        &ConvertOptions::default(),
    );
    assert!(out.typst.contains("#[by (@a[])]"), "{}", out.typst);
}

/// A Butcher tableau; the word `hline` was printed.
#[test]
fn rules_in_an_array_are_drawn() {
    check(&[
        (
            r"\begin{array}{c|c} c & A \\\hline & b \end{array}",
            "mat(delim: #none, augment: #(hline: (1,), vline: (1,)), c, A; , b)",
        ),
        (
            r"\begin{array}{|@{}l|r|} \hline a & b \\ \hline \end{array}",
            "mat(delim: #none, augment: #(hline: (0, 1,), vline: (0, 1, 2,)), a, b)",
        ),
    ]);
}

/// `\mbox{…}` printed the dollars, and `\boldmath` with its backslash.
#[test]
fn a_formula_in_the_text_of_a_formula_is_one() {
    check(&[
        (r"\mbox{if $a = b$}", r#""if " a = b"#),
        (r"\textbf{cost \$5}", r#""cost $5""#),
        (r"\mbox{\boldsymbol{$\beta$}}^T", "bold(beta)^T"),
        (r"\mbox{\boldmath$a + b$}", "bold(a + b)"),
        (r"\mbox{\bm{$x$}}_1", "bold(x)_1"),
        (r"L_{\textup{\textsc{pmh}}(a)}", r#"L_("pmh"(a))"#),
        (r"\text{\small if \emph{all} of \$5}", r#""if all of $5""#),
    ]);
}

/// Silent or nearly silent losses: the degree of a root, what a box holds, the
/// modulus, a negation, and the name of a font in front of an open bracket.
#[test]
fn nothing_of_a_formula_gets_lost() {
    check(&[
        (r"\sqrt[3]{x}", "root(3, x)"),
        (r"\sqrt[n+1] {\frac{a}{b}} c", "root(n+1, (a) / (b)) c"),
        (
            r"\boxed{a = b}",
            "#box(stroke: 0.5pt, inset: 3pt, baseline: 3pt)[$a = b$]",
        ),
        (r"a \pmod{n}", "a quad (mod n)"),
        (r"a \pmod n", "a quad (mod n)"),
        (r"a \mod{n}", "a quad mod n"),
        (r"a \pod{n}", "a quad (n)"),
        (r"a \not\in B", "a in.not B"),
        (r"a \not= b", "a eq.not b"),
        (r"a \not\mathrel{R} b", "a cancel(R) b"),
        (r"\binom{a,b}{c}", r"binom(a\,b, c)"),
        (r"\mathbf{[0,1)}", r"bold(\[0\,1\))"),
        (r"\widehat{(a,b]}", r"hat(\(a\,b\])"),
    ]);
}

/// Without braces the script of `^\frac{1}{k}` was `"frac"`.
#[test]
fn a_script_can_be_a_fraction() {
    check(&[
        (r"x^\frac{1}{k} + y", "x^((1) / (k)) + y"),
        (r"x_\sqrt{2}", "x_(sqrt(2))"),
        (r"x^\binom{a}{b}_2", "x^(binom(a, b))_2"),
        (r"x^é", "x^é"),
        (r"a \triangleq b", "a eq.delta b"),
        (r"a^\S", "a^(section)"),
    ]);
}
