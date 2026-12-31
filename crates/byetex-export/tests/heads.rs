//! Heads of statements that a show rule prints in pieces, labels on figures
//! with nothing in them, words before references, and rules side by side.

fn run(journal: &str, body: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.typ");
    let source = format!("#set heading(numbering: \"1.\")\n= One <one>\n{body}");
    std::fs::write(&path, source).unwrap();
    let options = byetex_export::Options {
        journal: journal.into(),
        ..Default::default()
    };
    byetex_export::export(&path, &options).unwrap().tex
}

#[track_caller]
fn has(tex: &str, parts: &[&str]) {
    for part in parts {
        assert!(tex.contains(part), "no {part:?} in\n{tex}");
    }
}

#[track_caller]
fn lacks(tex: &str, parts: &[&str]) {
    for part in parts {
        assert!(!tex.contains(part), "{part:?} in\n{tex}");
    }
}

const HEAD: &str = r#"#show figure.where(kind: "thm"): it => block(align(left)[*#it.supplement #it.counter.display()*#it.body])
#let th(k, b) = figure(kind: "thm", supplement: k, numbering: "1", b)
"#;

#[test]
fn the_end_of_a_head_is_no_part_of_the_statement() {
    let body = r#"
#th([Theorem])[. #emph[Aone if all is well.]]
#th([Theorem])[ (Main result). #emph[Btwo if all is well.]]
#th([Lemma])[: Cthree if all is well.]
#th([Lemma])[ (*Bold name*)*.* Dfour if all is well.]
#th([Corollary])[ --- Efive if all is well.]
#th([Theorem])[ (see @one). Fsix if all is well.]
#th([Proposition])[ (Weak form, 1987)#h(0.5em) #emph[Gseven if all is well.]]
#th([Lemma])[ [Square name]. #emph[Height if all is well.]]
"#;
    let tex = run("ieee", &format!("{HEAD}{body}"));
    has(
        &tex,
        &[
            "\\begin{theorem}\nAone",
            "\\begin{theorem}[Main result]\nBtwo",
            "\\begin{lemma}\nCthree",
            "\\begin{lemma}[Bold name]\nDfour",
            "\\begin{corollary}\nEfive",
            "\\begin{theorem}[see Section~\\ref{one}]\nFsix",
            "\\begin{proposition}[Weak form, 1987]\nGseven",
            "\\begin{lemma}[Square name]\nHeight",
        ],
    );
}

#[test]
fn a_statement_may_begin_with_a_bracket_or_a_point() {
    let body = r#"
#th([Theorem])[ (a) Aone the first holds. (b) The second holds.]
#th([Remark])[ (X, d) is a space and Btwo is its height.]
#th([Theorem])[ ... Cthree and so on.]
#th([Theorem])[ .5 is the Dfour bound.]
"#;
    let tex = run("ieee", &format!("{HEAD}{body}"));
    has(
        &tex,
        &[
            "\\begin{theorem}\n(a) Aone",
            "\\begin{remark}\n(X, d) is",
            "\\begin{theorem}\n\\ldots{} Cthree",
            "\\begin{theorem}\n.5 is",
        ],
    );
}

#[test]
fn a_figure_with_nothing_in_it_only_carries_a_label() {
    let empty = |word: &str, body: &str| {
        format!("#figure(kind: \"x{word}\", supplement: [{word}], numbering: \"1\", {body})<p>")
    };
    let a = empty("Lemma", "[]");
    let tex = run("ieee", &format!("By @p.\n#block(fill: luma(245), inset: 8pt)[\n{a}\n#v(-1em)\n*Lemma 1.* A network has two layers.]"));
    has(
        &tex,
        &["\\begin{lemma}\\label{p}\nA network", "Lemma~\\ref{p}"],
    );
    assert_eq!(tex.matches("\\begin{lemma}").count(), 1, "{tex}");
    let a = empty("Theorem", "none");
    let tex = run(
        "ieee",
        &format!("By @p.\n\n{a}\n*Theorem 1.* _A network has two layers._"),
    );
    has(&tex, &["\\begin{theorem}\\label{p}\nA network"]);
    let a = empty("Theorem", "v(0pt)");
    let tex = run(
        "ieee",
        &format!("By @p.\n\n*Theorem 1.* _A network has two layers._ {a}\n\nMore."),
    );
    has(&tex, &["\\begin{theorem}\\label{p}\nA network"]);
    assert_eq!(tex.matches("\\begin{theorem}").count(), 1, "{tex}");
}

#[test]
fn a_reference_to_an_empty_figure_says_what_the_page_says() {
    for (kind, word) in [("step", "Step"), ("remark", "Remark")] {
        let tex = run("ieee", &format!("By @p we go on.\n\n#figure(kind: \"{kind}\", supplement: [{word}], numbering: \"1\", [])<p>\nWe first choose a network.\n"));
        has(
            &tex,
            &[&format!("By \\hyperref[p]{{{word} 1}} we"), "\\label{p}"],
        );
        lacks(&tex, &["\\begin{step}", "\\begin{remark}", "\\caption"]);
    }
    let tex = run("ieee", "By @p.\n\n#hide[#figure(kind: \"definition\", supplement: [Definition], numbering: \"1\", [ ])<p>]\n*Definition 1* (Network)*.* A network has two layers.");
    has(&tex, &["\\begin{definition}[Network]\\label{p}"]);
}

#[test]
fn no_word_is_added_to_a_reference_that_has_one() {
    let maths = "#set math.equation(numbering: \"(1)\")\n$ a = b $ <a>\n$ c = d $ <b>\n";
    let none = "#set ref(supplement: it => if it.func() == math.equation { none } else { it.supplement })\n";
    for journal in ["ieee", "elsevier", "prl", "acm-sigconf", "lncs"] {
        let tex = run(
            journal,
            &format!("{maths}{none}See Eqs.~(@a) and (@b); the relation @a holds."),
        );
        has(
            &tex,
            &["See Eqs.~\\eqref{a} and \\eqref{b}; the relation \\eqref{a} holds."],
        );
        let tex = run(
            journal,
            &format!("{maths}See Eqs. (@a), (@b) and equation (@a) in @one."),
        );
        has(
            &tex,
            &["See Eqs. \\eqref{a}, \\eqref{b} and equation \\eqref{a} in"],
        );
    }
    let tex = run(
        "elsevier",
        &format!("{maths}The table (@a) says it, and so (see @b) it is."),
    );
    has(
        &tex,
        &["The table (Eq.~\\eqref{a}) says", "(see Eq.~\\eqref{b})"],
    );
}

#[test]
fn a_statement_in_brackets_keeps_its_word() {
    let tex = run(
        "ieee",
        &format!("{HEAD}#th([Theorem])[. Aone.] <x>\nBy the main theorem (@x) all is well."),
    );
    has(&tex, &["the main theorem (Theorem~\\ref{x}) all"]);
}

#[test]
fn a_word_may_come_from_a_function() {
    let maths = "#set math.equation(numbering: \"(1)\", supplement: it => [Rel.])\n$ a = b $ <a>\n";
    let tex = run(
        "arxiv",
        &format!(
            "#set text(lang: \"nl\")\n{maths}#set ref(supplement: it => [Vgl.])\nZie @a hier."
        ),
    );
    has(&tex, &["Zie Vgl.~\\eqref{a} hier"]);
}

const RULES: [&str; 2] = [
    "$frac(Gamma tack e_1 : A -> B quad Gamma tack e_2 : A quad A <= A' quad B <= B', Gamma tack e_1 e_2 : B)$",
    "$frac(Gamma tack v : A quad (l : A => B) in R quad R subset.eq S, Gamma tack sans(\"do\") l v : B)$",
];

#[test]
fn rules_with_names_in_a_grid_are_rules() {
    let [a, b] = RULES;
    for (one, two, first) in [
        (
            format!("[{a} #smallcaps[App]]"),
            format!("[{b} #smallcaps[Do]]"),
            "\\; \\textsc{App}$",
        ),
        (
            format!("[(App) {a}]"),
            format!("[(Do) {b}]"),
            "$\\text{(App)} \\; \\dfrac",
        ),
        (
            format!("[{a} #text(size: 0.8em)[\\[app\\]]]"),
            format!("[{b} #text(size: 0.8em)[\\[do\\]]]"),
            "\\; \\text{[app]}$",
        ),
    ] {
        let tex = run("ieee", &format!("Text.\n#figure(grid(columns: 2, column-gutter: 2em, {one}, {two}), caption: [Rules.])"));
        has(&tex, &[first, "\\lineskiplimit=8pt"]);
        lacks(&tex, &["\\begin{tabular}", "\\begin{minipage}"]);
    }
}

#[test]
fn a_side_condition_stands_beside_its_rule() {
    let [a, b] = RULES;
    let tex = run(
        "ieee",
        &format!("#figure(grid(columns: 2, [{a} ($x in.not B$)], [{b}]), caption: [R.])"),
    );
    has(&tex, &["\\; \\text{(}x \\notin B\\text{)}$"]);
    let tex = run(
        "ieee",
        &format!(
            "#figure(grid(columns: 2, [{a}$thick \"(a)\"$], [{b}$thick \"(b)\"$]), caption: [R.])"
        ),
    );
    has(&tex, &["\\text{(a)}$"]);
    lacks(&tex, &["\\; \\;"]);
}

#[test]
fn rules_in_a_line_of_text_keep_their_distance() {
    let rule = |n: &str, p: &str, c: &str| {
        format!("box(baseline: 40%, grid(columns: 2, align: horizon, grid(align: center, inset: 3pt, ${p}$, grid.hline(stroke: .5pt), ${c}$), h(4pt) + text(.8em, smallcaps(\"{n}\"))))")
    };
    let a = rule(
        "par-l",
        "(H, e_1) --> (H', e'_1)",
        "(H, e_1 parallel e_2) --> (H', e'_1 parallel e_2)",
    );
    let b = rule(
        "par-r",
        "(H, e_2) --> (H', e'_2)",
        "(H, e_1 parallel e_2) --> (H', e_1 parallel e'_2)",
    );
    let tex = run("ieee", &format!("The steps are:\n#align(center, block(width: 96%, {{ set par(leading: 1.3em); ({a}, {b}).join(h(2em, weak: true) + sym.zws) }}))\nMore."));
    has(
        &tex,
        &["\\lineskiplimit=8pt", "\\textsc{par-l}", "\\textsc{par-r}"],
    );
}

#[test]
fn a_formula_wider_than_its_cell_does_not_run_into_the_next() {
    let wide = "integral_0^infinity e^(-s t) f(t) dif t = F(s) + G(s) + H(s) + sum_(k=1)^n a_k b_k";
    let tex = run(
        "ieee",
        &format!("Two.\n#figure(grid(columns: (1fr, 1fr), gutter: 1em, $ {wide} $, $ {wide} $), caption: [C.])\nMore."),
    );
    lacks(&tex, &["\\begin{minipage}"]);
    // One that fits stays where it is.
    let tex = run(
        "ieee",
        "Two.\n#figure(grid(columns: (1fr, 1fr), gutter: 1em, $ a = b $, $ c = d $), caption: [C.])\nMore.",
    );
    has(&tex, &["\\begin{minipage}"]);
}

#[test]
fn rules_in_a_table_without_lines_are_rules() {
    let [a, b] = RULES;
    let body = |stroke: &str| {
        format!("#figure(table(columns: 1, stroke: {stroke}, [{a} (app)], [{b} (do)]), caption: [Rules.])")
    };
    has(&run("ieee", &body("none")), &["\\lineskiplimit=8pt"]);
    has(&run("ieee", &body("0.5pt")), &["\\begin{tabular}"]);
}

#[test]
fn premises_set_apart_by_any_space_go_on_several_lines() {
    let part = "Gamma\\, x_1 : A_1 tack M_1 : B_1 -> C_1";
    let premises = [part; 4].join(" #h(1.8em) ");
    let tex = run(
        "ieee",
        &format!("#figure([$frac({premises}, Gamma tack M : C)$], caption: [A rule.])"),
    );
    has(&tex, &["\\begin{array}{@{}c@{}}"]);
}
