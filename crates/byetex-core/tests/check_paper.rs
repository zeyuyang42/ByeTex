//! `byetex check`: does this Typst say what the LaTeX says?
//! These run the real `typst`, because its query output is what `check` reads.

use byetex_core::check::{check, Report};
use std::fs;

fn has_typst() -> bool {
    std::process::Command::new("typst")
        .arg("--version")
        .output()
        .is_ok()
}

fn run(preamble: &str, tex: &str, typ: &str) -> Option<Report> {
    if !has_typst() {
        eprintln!("SKIPPED: typst is not installed");
        return None;
    }
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("out")).unwrap();
    let (t, o) = (d.path().join("paper.tex"), d.path().join("out/main.typ"));
    fs::write(
        &t,
        format!("\\documentclass{{article}}\n{preamble}\n\\begin{{document}}\n{tex}\n\\end{{document}}\n"),
    )
    .unwrap();
    fs::write(&o, typ).unwrap();
    Some(check(&t, &o).unwrap())
}

/// The kinds of problem found, in order.
fn kinds(preamble: &str, tex: &str, typ: &str) -> Option<Vec<String>> {
    run(preamble, tex, typ).map(|r| r.problems.iter().map(|p| p.kind.to_string()).collect())
}

#[track_caller]
fn same(preamble: &str, tex: &str, typ: &str) {
    if let Some(r) = run(preamble, tex, typ) {
        assert!(r.problems.is_empty(), "{tex}  vs  {typ}\n{:#?}", r.problems);
        assert!(r.equations.total > 0, "nothing was compared");
        assert_eq!(r.equations.unread, 0, "an equation was not read");
    }
}

#[track_caller]
fn differs(tex: &str, typ: &str, kind: &str) {
    if let Some(k) = kinds("", tex, typ) {
        assert_eq!(k, [kind], "{tex}  vs  {typ}");
    }
}

#[test]
fn different_spellings_of_the_same_maths_pass() {
    same("", r"$f_n(x)^2$", "$f_n (x)^2$");
    same("", r"$f_n(x)^2$", "$f_(n)(x)^2$");
    same(
        "",
        r"\[\sum_{i=1}^n \frac{a+b}{2c}\sqrt{x}\]",
        "$ sum_(i=1)^n (a+b)/(2c) sqrt(x) $",
    );
    same(
        "",
        r"$\hat{x} + \bar y + x'$",
        "$hat(x) + overline(y) + x'$",
    );
    same("", r"$\mathbb{R}^d \to \mathcal{H}$", "$RR^d -> cal(H)$");
    same(
        "",
        r"$\phi \varphi \epsilon \varepsilon$",
        "$phi.alt phi epsilon.alt epsilon$",
    );
    same(
        "",
        r"$\begin{pmatrix}a&b\\c&d\end{pmatrix}$",
        "$mat(a,b;c,d)$",
    );
    same(
        "",
        r"$\underset{x}{\arg\max}\; \lVert x\rVert$",
        r#"$op("arg max", limits: #true)_x norm(x)$"#,
    );
    same(
        "",
        r"$x \notin A, a \neq b, x \leqslant y$",
        "$x in.not A, a != b, x <= y$",
    );
    same(
        "",
        r"$\binom{n}{k}, 90^\circ, a \setminus b$",
        "$binom(n,k), 90 degree, a without b$",
    );
    same(
        "",
        r"$x = \begin{cases}1 & \text{if } a\\0\end{cases}$",
        r#"$x = cases(1 &"if " a, 0)$"#,
    );
    same(
        "",
        r"\begin{align}a&=b\\c&=d\label{e}\end{align}",
        "$ a &= b \\ c &= d $",
    );
}

#[test]
fn a_slash_may_be_stacked_and_equations_may_be_split() {
    same("", r"$a/b$", "$a/b$");
    same(
        "",
        r"\begin{align}a&=b\\c&=d\end{align}",
        "$ a = b $\n$ c = d $",
    );
    same("", r"$a=b$, $c$", "$a=b, c$");
}

#[test]
fn macros_are_expanded_on_both_sides() {
    same(
        r"\newcommand{\norm}[1]{\lVert #1\rVert}\DeclareMathOperator*{\argmin}{arg\,min}\def\bx{\mathbf{x}}
          \newcommand{\be}{\begin{equation}}\newcommand{\ee}{\end{equation}}\newcommand{\pr}[2][P]{#1(#2)}",
        r"\be \norm{\bx} = \argmin_x \pr{x} \pr[Q]{x}\ee",
        "#let nrm(x) = $norm(#x)$\n$ nrm(bold(x)) = op(\"arg min\")_x P(x) Q(x) $",
    );
    // The names are taken apart before being put back together: no infinite loop.
    same(
        r"\let\oldphi\phi\renewcommand{\phi}{\oldphi}",
        r"$\phi$",
        "$phi.alt$",
    );
}

#[test]
fn wrong_maths_is_named() {
    differs(r"$k_X(X_i)$", "$k_X(X_i)$", "script");
    differs(r"$x\frac{a}{b}$", "$x(a)/(b)$", "fraction");
    differs(r"$\phi_i + 1$", "$phi_i + 1$", "symbols");
    differs(r"$x^2 + y$", "$x_2 + y$", "script");
    differs(r"$\log n + b$", "$log + b$", "symbols");
    differs(r"$i < j$", "$j < i$", "order");
    differs(r"$\hat x + y$", "$x + y$", "symbols");
    differs(r"$a = b + c$", "Nothing here.", "missing");
}

#[test]
fn a_problem_says_where_and_what() {
    let Some(r) = run("", "First.\n\n$\\phi_i + 1$", "$phi_i + 1$") else {
        return;
    };
    let p = &r.problems[0];
    assert_eq!((p.file.as_str(), p.line), ("paper.tex", 6));
    assert!(p.latex.contains(r"\phi_i"), "{p:?}");
    assert!(p.note.contains('ϕ') && p.note.contains('φ'), "{p:?}");
}

#[test]
fn what_cannot_be_read_is_said_never_passed_or_failed() {
    let Some(r) = run("", r"$a \mystery b$", "$a + b$") else {
        return;
    };
    assert!(r.problems.is_empty(), "{r:#?}");
    assert_eq!(r.equations.unread, 1);
    assert_eq!(r.equations.same, 0);
    assert_eq!(r.unreadable, [r"\mystery"]);
}

#[test]
fn lost_content_is_found() {
    let tex = "\\section{Main results}\nWe consider several rather curious things whenever possible \\cite{knuth84}.\n\n\
        The second paragraph contains completely different wording throughout, unfortunately.\n\n\
        \\begin{tabular}{p{2.5cm}l} a & 0.912 \\\\ b & 0.733 \\end{tabular}\n\\includegraphics[width=0.5\\textwidth]{figs/plot.pdf}";
    let good = "= Main results\nWe consider several *rather* curious things whenever possible #metadata(\"knuth84\").\n\n\
        The second paragraph contains completely different wording throughout, unfortunately.\n\n\
        #table(columns: 2, [a], [0.912], [b], [0.733])\n// \n#let img = \"figs/plot.png\"";
    let kinds = |typ: &str| kinds("", tex, typ);
    let Some(none) = kinds(good) else { return };
    assert!(none.is_empty(), "{none:?}");
    assert_eq!(
        kinds(&good.replace("= Main results", "")).unwrap(),
        ["heading"]
    );
    assert_eq!(
        kinds(&good.replace("0.733", "0.773")).unwrap(),
        ["table number"]
    );
    assert_eq!(kinds(&good.replace("knuth84", "x")).unwrap(), ["citation"]);
    assert_eq!(
        kinds(&good.replace("plot.png", "x.png")).unwrap(),
        ["figure"]
    );
    assert_eq!(
        kinds(&good.replace("contains completely different wording throughout", "is")).unwrap(),
        ["text"]
    );
    assert_eq!(
        kinds(&format!("{good}\n#[\\\\cite]")).unwrap(),
        ["leaked LaTeX"]
    );
}

#[test]
fn a_file_that_does_not_compile_is_an_error_not_a_pass() {
    let Some(k) = kinds("", "$a$", "$ a ") else {
        return;
    };
    assert_eq!(k, ["compile"]);
}

#[test]
fn details_the_corpus_taught() {
    // A macro defined inside a drawing stays there.
    same(
        r"\DeclareMathOperator{\dist}{dist}",
        r"$\dist(x)$ \begin{tikzpicture}\def\dist{0.34}\end{tikzpicture}",
        r#"$op("dist")(x)$"#,
    );
    // Markers for the `equate` package are not shown.
    same("", r"$a = b$", r#"$a = b #"<equate:revoke>"$"#);
    same(
        "",
        r"$\ell \searrow 0, f \circ g$",
        "$ell arrow.br 0, f compose g$",
    );
    same(
        r"\newcommand{\cc}[1]{C\ifstrempty{#1}{}{_{#1}}}",
        r"$\cc{} + \cc{a}$",
        "$C + C_a$",
    );
    // Stray braces are printed by Typst.
    differs(r"$n = 4{,}000$", "$n = 4{,}000$", "brackets");
    differs(r"$Q[|e|]$", "$Q[|e|]$", "symbols");
}

#[test]
fn a_phrase_used_twice_must_appear_twice() {
    let phrase = "the squared Hilbert Schmidt norm";
    let tex = format!("Here {phrase} matters.\n\nLater {phrase} returns.");
    assert_eq!(
        kinds("", &tex, &tex).unwrap_or_default(),
        Vec::<String>::new()
    );
    let Some(k) = kinds(
        "",
        &tex,
        &format!("Here {phrase} matters.\n\nLater returns."),
    ) else {
        return;
    };
    assert_eq!(k, ["text"]);
}

#[test]
fn a_citation_key_may_be_respelled_for_typst() {
    // `+` cannot stand in a Typst label.
    let k = kinds("", r"\cite{Lia+25a}", "#metadata(\"Lia-25a\")");
    assert_eq!(k.unwrap_or_default(), Vec::<String>::new());
}

#[test]
fn a_reference_may_bring_its_own_noun() {
    let tex = "Notably Table~\\ref{t} shows results; Appendix~\\ref{a} presents further details.";
    let typ = "Notably shows results; presents further details.";
    assert_eq!(
        kinds("", tex, typ).unwrap_or_default(),
        Vec::<String>::new()
    );
}

#[test]
fn only_the_branch_latex_prints_counts() {
    same(
        r"\newif\ifshort\shorttrue",
        r"\ifshort $a$ \else $b$ \fi",
        "$a$",
    );
}

#[test]
fn repeated_leaks_are_one_problem() {
    let Some(r) = run("", r"\textbf{a} and $x$", "$x$ \\textbf \\textbf") else {
        return;
    };
    assert_eq!(r.problems.len(), 1, "{r:#?}");
    assert_eq!(r.problems[0].times, 2);
}
