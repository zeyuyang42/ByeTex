//! Equations: small Typst snippets and the LaTeX a careful author would type.

use std::path::PathBuf;

use byetex_export::{export, Options};

/// Exports a paper and returns the whole `.tex`.
fn tex(name: &str, source: &str) -> String {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("byetex-math-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("paper.typ");
    std::fs::write(&path, source).unwrap();
    let out = export(&path, &Options::default());
    let _ = std::fs::remove_dir_all(&dir);
    out.unwrap().tex
}

/// Exports many inline formulas at once and compares each.
fn check(name: &str, cases: &[(&str, &str)]) {
    let source: String = cases
        .iter()
        .map(|(typst, _)| format!("QQ ${typst}$ QQ\n\n"))
        .collect();
    let tex = tex(name, &source);
    let found: Vec<&str> = tex
        .split("QQ")
        .skip(1)
        .step_by(2)
        .map(|part| part.trim().trim_matches('$'))
        .collect();
    assert_eq!(found.len(), cases.len(), "{tex}");
    let wrong: Vec<String> = cases
        .iter()
        .zip(found)
        .filter(|((_, wanted), found)| wanted != found)
        .map(|((typst, wanted), found)| format!("{typst}\n  wanted {wanted}\n  found  {found}"))
        .collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// The body of a paper that holds `source`.
fn body(name: &str, source: &str) -> String {
    let tex = tex(name, source);
    let (_, body) = tex.split_once("\\maketitle").unwrap_or(("", &tex));
    body.replace("\\end{document}", "").trim().to_string()
}

#[test]
fn scripts_and_primes() {
    check(
        "scripts",
        &[
            ("x_i^2", "x_i^2"),
            ("x^10", "x^{10}"),
            ("a_(i j)^(n+1)", "a_{ij}^{n+1}"),
            ("f'(x) + f''", "f'(x) + f''"),
            ("f'_n", "f'_n"),
            ("limits(A)_1^2", "\\overset{2}{\\underset{1}{A}}"),
            (
                "display(scripts(sum)_1^2)",
                "\\displaystyle \\sum\\nolimits_1^2",
            ),
            ("attach(X, tl: a, bl: b, tr: c, br: d)", "{}_b^aX_d^c"),
            ("e^(-x^2/2)", "e^{-\\frac{x^2}{2}}"),
            ("sum_(i=1)^n i", "\\sum_{i=1}^n i"),
            ("min_(x in RR^d) f(x)", "\\min_{x \\in \\mathbb{R}^d} f(x)"),
        ],
    );
}

#[test]
fn fractions_and_roots() {
    check(
        "fractions",
        &[
            ("a/b", "\\frac{a}{b}"),
            ("a\\/b", "a/b"),
            ("(a+b)/2", "\\frac{a+b}{2}"),
            ("frac(a, b, style: \"horizontal\")", "a/b"),
            ("binom(n, k)", "\\binom{n}{k}"),
            ("sqrt(x)", "\\sqrt{x}"),
            ("root(3, x)", "\\sqrt[3]{x}"),
        ],
    );
}

#[test]
fn brackets_grow_only_where_typst_stretches_them() {
    check(
        "brackets",
        &[
            ("(x + 1)", "(x + 1)"),
            ("(x_i^2)", "(x_i^2)"),
            ("[0, 1)", "[0, 1)"),
            ("{x | x > 0}", "\\{x \\mid x > 0\\}"),
            ("\"KL\"(p || q)", "\\operatorname{KL}(p \\parallel q)"),
            ("P(x|y)", "P(x|y)"),
            ("abs(x)", "|x|"),
            ("norm(x)_2", "\\|x\\|_2"),
            ("floor(x)", "\\lfloor x \\rfloor"),
            ("ceil(x)", "\\lceil x \\rceil"),
            (
                "display((a/b))",
                "\\displaystyle \\left( \\frac{a}{b} \\right)",
            ),
            (
                "display(lr({ a/b mid(|) c }))",
                "\\displaystyle \\left\\{ \\frac{a}{b} \\;\\middle|\\; c \\right\\}",
            ),
            ("chevron.l x, y chevron.r", "\\langle x, y \\rangle"),
        ],
    );
}

#[test]
fn letters_and_alphabets() {
    check(
        "letters",
        &[
            ("alpha beta Gamma", "\\alpha \\beta \\Gamma"),
            // Typst's `phi` is the open form, LaTeX's `\varphi`.
            ("phi phi.alt", "\\varphi \\phi"),
            ("epsilon epsilon.alt", "\\varepsilon \\epsilon"),
            ("theta theta.alt", "\\theta \\vartheta"),
            ("RR NN", "\\mathbb{R} \\mathbb{N}"),
            ("cal(L)", "\\mathcal{L}"),
            ("scr(L)", "\\mathscr{L}"),
            ("frak(g)", "\\mathfrak{g}"),
            ("bold(x)", "\\boldsymbol{x}"),
            ("bold(nabla) f", "\\boldsymbol{\\nabla} f"),
            ("bold(upright(x))", "\\mathbf{x}"),
            ("upright(d)", "\\mathrm{d}"),
            ("sans(upright(T))", "\\mathsf{T}"),
            ("mono(x)", "\\mathtt{x}"),
            ("hat(x) tilde(y) arrow(v)", "\\hat{x} \\tilde{y} \\vec{v}"),
            ("hat(x y)", "\\widehat{xy}"),
            ("overline(x + y)", "\\overline{x + y}"),
            ("A^top", "A^\\top"),
        ],
    );
}

#[test]
fn operators_and_relations() {
    check(
        "operators",
        &[
            ("sin x", "\\sin x"),
            ("log(x)", "\\log(x)"),
            ("a <= b >= c != d", "a \\leq b \\geq c \\neq d"),
            ("x in.not A", "x \\notin A"),
            ("f: A -> B", "f\\colon A \\to B"),
            ("x |-> y", "x \\mapsto y"),
            ("a mod n", "a \\bmod n"),
            ("a equiv b (mod n)", "a \\equiv b \\pmod{n}"),
            ("a times b dot c", "a \\times b \\cdot c"),
            ("1, ..., n", "1, \\ldots, n"),
            ("1 + dots.c + n", "1 + \\cdots + n"),
            ("op(\"tr\") A", "\\operatorname{tr} A"),
            (
                "op(\"arg min\", limits: #true)_x f",
                "\\operatorname*{arg\\,min}_x f",
            ),
            ("a quad b", "a \\quad b"),
            ("a thin b", "a \\,b"),
            ("integral f dif x", "\\int f \\,\\mathrm{d}x"),
            ("integral f thin dif x", "\\int f \\,\\mathrm{d}x"),
            ("nabla^2 + V", "\\nabla^2 + V"),
            ("E^circle.small", "E^\\circ"),
        ],
    );
}

#[test]
fn text_in_formulas() {
    check(
        "text",
        &[
            ("x \"if\" y", "x \\text{ if } y"),
            ("x_\"max\"", "x_{\\mathrm{max}}"),
            ("5 \"kg\"", "5 \\,\\mathrm{kg}"),
            ("#[some *bold* words]", "some \\textbf{bold} words"),
            (
                "text(fill: #red, x) + 1",
                "\\textcolor[HTML]{FF4136}{x} + 1",
            ),
            ("cancel(x)", "\\cancel{x}"),
            (
                "underbrace(a + b, \"two\")",
                "\\underbrace{a + b}_{\\mathrm{two}}",
            ),
        ],
    );
}

#[test]
fn matrices_and_cases() {
    let tex = body(
        "matrices",
        "$ mat(1, 2; 3, 4) $\n$ mat(delim: \"[\", a, b) $\n$ vec(x, y) $\n\
         $ mat(delim: #none, a) $\n$ mat(1, 2; 3, 4; augment: #1) $\n\
         $ f(x) = cases(1 &\"if\" x > 0, 0 &\"otherwise\") $",
    );
    for needle in [
        "\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}",
        "\\begin{bmatrix} a & b \\end{bmatrix}",
        "\\begin{pmatrix} x \\\\ y \\end{pmatrix}",
        "\\left( \\begin{array}{c|c} 1 & 2 \\\\ 3 & 4 \\end{array} \\right)",
        "f(x) = \\begin{cases}\n1 & \\text{if } x > 0 \\\\\n0 & \\text{otherwise}\n\\end{cases}",
    ] {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
}

#[test]
fn shape_of_displays() {
    let tex = body(
        "displays",
        "#set math.equation(numbering: \"(1)\")\n$ a = b $ <one>\n$ a &= b \\ &= c $ <two>\n\
         $ a \\ b $\n#set math.equation(numbering: none)\n$ a = b $\n$ a &= b \\ c &= d $\n\
         $ a \\ b $\n@one, @two",
    );
    for needle in [
        "\\begin{equation}\\label{one}\na = b\n\\end{equation}",
        "\\begin{equation}\\label{two}\n\\begin{split}\na &= b \\\\\n&= c\n\\end{split}\n\\end{equation}",
        "\\begin{equation}\n\\begin{gathered}\na \\\\\nb\n\\end{gathered}\n\\end{equation}",
        "\\begin{equation*}\na = b\n\\end{equation*}",
        "\\begin{align*}\na &= b \\\\\nc &= d\n\\end{align*}",
        "\\begin{gather*}\na \\\\\nb\n\\end{gather*}",
        "\\eqref{one}, \\eqref{two}",
    ] {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
}

#[test]
fn numbers_per_section() {
    let source = "#set heading(numbering: \"1.\")\n\
        #set math.equation(numbering: n => numbering(\"(1.1)\", counter(heading).get().first(), n))\n\
        #show heading.where(level: 1): it => { counter(math.equation).update(0); it }\n\
        = One\n$ a $\n$ b $\n= Two\n$ c $";
    let tex = tex("sections", source);
    assert!(tex.contains("\\numberwithin{equation}{section}"), "{tex}");
    assert!(!tex.contains("(1.1)"), "{tex}");
}

/// What packages such as `equate` do: a number, and maybe a label, per row.
const PER_ROW: &str = r##"
#let split(body) = {
  let lines = ((),)
  for c in body.children {
    if c.func() == linebreak { lines.push(()) } else { lines.last().push(c) }
  }
  lines
}
#let rows(pattern, body) = {
  show math.equation.where(block: true): it => {
    if it.numbering == none { return it }
    show figure.where(kind: math.equation): it => it.body
    let row = counter("row")
    row.update(0)
    grid(columns: 2, ..split(it.body).map(line => {
      let line = line.filter(c => c != [ ])
      let name = label(line.pop().text.slice(1, -1))
      let number = context numbering(pattern, ..counter(math.equation).get(), ..row.get())
      (math.equation(block: true, numbering: none, line.join()),
       [#row.step()#number#figure(kind: math.equation, supplement: none, [])#name])
    }).flatten())
  }
  show ref: it => link(it.target, [?])
  set math.equation(numbering: "(1)")
  body
}
"##;

#[test]
fn rows_with_numbers_of_their_own() {
    let tex = body(
        "rows",
        &format!(
            "{PER_ROW}#show: rows.with(\"(1a)\")\n\
             $ a &= b #<first> \\ c &= d #<second> $ <both>\n@first @second @both"
        ),
    );
    for needle in [
        "\\begin{subequations}\\label{both}\n\\begin{align}\na &= b \\label{first} \\\\\n\
         c &= d \\label{second}\n\\end{align}\n\\end{subequations}",
        "\\eqref{first} \\eqref{second} \\eqref{both}",
    ] {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
}

#[test]
fn long_formulas_break_at_relations() {
    let tex = body(
        "long",
        "$ f(x) = a_1 x + a_2 x^2 + a_3 x^3 + a_4 x^4 + a_5 x^5 + a_6 x^6 + a_7 x^7 = g(x) $\n\
         $ f(x) = a x + b $",
    );
    assert!(
        tex.contains("f(x) &= a_1 x") && tex.contains("\\\\\n&\\quad + a_"),
        "{tex}"
    );
    assert!(tex.contains("\nf(x) = ax + b\n"), "{tex}");
}

#[test]
fn everywhere_in_a_paper() {
    let tex = body(
        "places",
        "= On $x^2$\n+ first $ a = 1 $\n\n#figure(table(columns: 2, $x$, [$ a/b $]), \
         caption: [Of $alpha$ and $ beta $])\nNote#footnote[See $y$.]. *Bold $z$*\n\n\
         End $ a $\n\nNew",
    );
    for needle in [
        "\\section*{On $x^2$}",
        "\\item first\n\\begin{equation*}\na = 1\n\\end{equation*}\n\\end{enumerate}",
        "$x$ & \\roomy{$\\displaystyle \\frac{a}{b}$}",
        "Of $\\alpha$ and $\\displaystyle \\beta$",
        "\\footnote{See $y$.}",
        "\\textbf{Bold $\\boldsymbol{z}$}",
        "\\end{equation*}\n\nNew",
    ] {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
}

/// The body of a paper for another journal.
fn journal(name: &str, journal: &str, source: &str) -> String {
    let dir = std::env::temp_dir().join(format!("byetex-math-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("paper.typ");
    std::fs::write(&path, source).unwrap();
    let options = Options {
        journal: journal.into(),
        ..Options::default()
    };
    let out = export(&path, &options);
    let _ = std::fs::remove_dir_all(&dir);
    out.unwrap().tex
}

#[test]
fn bra_kets_stay_close() {
    let source = "#let ketbra(a, b) = $ lr(|#a#h(0pt)mid(chevron.r#h(0pt)chevron.l)#h(0pt)#b|) $\n\
         #let braket(a, b) = $ lr(chevron.l #a#h(0pt)mid(|)#h(0pt)#b chevron.r) $\n\
         QQ $ketbra(psi, psi)$ QQ $braket(a, b)$ QQ $lr({x mid(|) x > 0})$ QQ";
    let tex = body("ket", source);
    assert!(tex.contains("$|\\psi \\rangle \\langle \\psi|$"), "{tex}");
    assert!(tex.contains("$\\langle a | b \\rangle$"), "{tex}");
    assert!(tex.contains("$\\{x \\mid x > 0\\}$"), "{tex}");
}

#[test]
fn chemistry_and_functions() {
    check(
        "chemistry",
        &[
            (
                "upright(C O_2 + H_2 O)",
                "\\mathrm{CO}_2 + \\mathrm{H}_2 \\mathrm{O}",
            ),
            ("upright(B a S O)_4", "\\mathrm{BaSO}_4"),
            ("\"SL\"_2 (ZZ)", "\\mathrm{SL}_2(\\mathbb{Z})"),
            ("D = tau \"diag\"(x)", "D = \\tau \\operatorname{diag}(x)"),
            ("Gamma tack.r e : A -> B", "\\Gamma \\vdash e : A \\to B"),
            ("a equiv b quad (mod p)", "a \\equiv b \\pmod{p}"),
            ("A triangle.stroked.t B", "A \\mathbin{\\triangle} B"),
            ("bb(k) bb(b)", "\\Bbbk \\mathbbm{b}"),
        ],
    );
}

#[test]
fn long_inline_formulas_can_break() {
    let long = "QQ $D = \"diag\"(gamma_1^2 lambda_1^2, dots, gamma_J^2 lambda_J^2, 0,91)$ QQ \
         $K = 0.0869 thin \"mPa s\" thin \"cm\"^3 thin \"g\"^(-1) thin \"s\"^(-1)$ QQ \
         $x > 0 \"for all large enough\" n$ QQ $(a, b, c)$ QQ";
    let tex = body("long-inline", long);
    assert!(tex.contains(", \\allowbreak"), "{tex}");
    assert!(tex.contains("0,91"), "{tex}");
    assert!(
        tex.contains("\\allowbreak\\mathrm") || tex.contains("\\allowbreak\\text"),
        "{tex}"
    );
    assert!(tex.contains("$x > 0$ for all large enough $n$"), "{tex}");
    assert!(tex.contains("$(a, b, c)$"), "{tex}");
}

#[test]
fn words_stay_upright_in_italic_theorems() {
    let source = "#figure(kind: \"theorem\", supplement: [Theorem], numbering: \"1\", \
         [Then $x > 0 \"if\" y$ holds.])\n\nThen $x > 0 \"if\" z$.";
    let tex = body("upright", source);
    if tex.contains("\\begin{theorem}") {
        assert!(tex.contains("\\textup{ if } y"), "{tex}");
    }
    assert!(tex.contains("\\text{ if } z"), "{tex}");
}

#[test]
fn numbers_written_as_text() {
    check(
        "numbers",
        &[
            ("beta = 0\",\"083", "\\beta = 0{,}083"),
            ("x = \"0,5\"", "x = 0{,}5"),
            ("T = \"−40\"", "T = -40"),
            ("x \"−3\"", "x {-}3"),
            ("n = \"10\u{2009}000\"", "n = 10\\,000"),
            ("\"±5\"", "\\pm 5"),
            ("0,083", "0,083"),
            ("p >= 3\",\"", "p \\geq 3,"),
            ("\"1,2,3\"", "1{,}2{,}3"),
        ],
    );
}

#[test]
fn arrows_over_vectors_in_llncs() {
    let tex = journal("orivec", "lncs", "= A\n\nWe see $arrow(E)$ here.");
    assert!(tex.contains("orivec"), "{tex}");
}

#[test]
fn two_symbol_packages_share_a_name() {
    // Both stmaryrd and wasysym define `\\lightning`.
    let tex = journal(
        "lightning",
        "ieee",
        "= A\n\nHere $a arrow.zigzag b, x_♀$ too.",
    );
    assert!(tex.contains("wasysym"), "{tex}");
    assert!(tex.contains("\\let\\lightning\\relax"), "{tex}");
}

#[test]
fn other_scripts_in_formulas() {
    let tex = body(
        "scripts2",
        "= A\n\nHere $x_\"сумма\" + \"最大\"$ and −1,62 are.",
    );
    assert!(
        tex.contains("{\\fontencoding{T2A}\\selectfont сумма}"),
        "{tex}"
    );
    assert!(tex.contains("\\text{最大}"), "{tex}");
    assert!(tex.contains("$-1{,}62$"), "{tex}");
}

#[test]
fn odd_input_is_harmless() {
    let tex = body(
        "odd",
        "a $$ b $ $ c\n$ mat() cases() vec() $\n$ \"\" $\n$ & \\ & $\n$ #none x #[] $\n\
         $ \"a$b&c%d#e_f\" $\n$ \"one—two\" $",
    );
    assert!(!tex.contains("$$"), "{tex}");
    assert!(tex.contains("\\text{a\\$b\\&c\\%d\\#e\\_f}"), "{tex}");
    assert!(tex.contains("\\text{one---two}"), "{tex}");
}

#[test]
fn packages_only_when_needed() {
    let plain = tex("plain", "$x + y$");
    for package in ["bm", "stmaryrd", "mathrsfs", "cancel", "upgreek", "xcolor"] {
        assert!(!plain.contains(package), "{package}\n{plain}");
    }
    let fancy = tex(
        "fancy",
        "$scr(L) cancel(x) bracket.l.stroked x bracket.r.stroked$",
    );
    for package in ["{mathrsfs}", "{cancel}", "{stmaryrd}"] {
        assert!(fancy.contains(package), "{package}\n{fancy}");
    }
}

#[test]
fn the_source_reads_as_typed_by_hand() {
    check(
        "by-hand",
        &[
            ("p#[]\"< 0.001\"", "p < 0.001"),
            ("a, quad quad b", "a, \\qquad b"),
            ("x = - kappa y", "x = -\\kappa y"),
            ("e^(- kappa h)", "e^{-\\kappa h}"),
            ("a + - b", "a + -b"),
            ("sum_(i=1)^n (a_i + b)", "\\sum_{i=1}^n (a_i + b)"),
            ("log_2(x)", "\\log_2(x)"),
            ("integral_a^b (f + g)", "\\int_a^b (f + g)"),
            ("y thin | thin theta", "y \\,|\\, \\theta"),
            ("f( dot, x)", "f(\\cdot, x)"),
            ("c?(x)^d", "c?(x)^d"),
            ("integral f dif tau", "\\int f \\,\\mathrm{d}\\tau"),
            ("x \"if\" w , y", "x \\text{ if } w, y"),
            ("x^#smallcaps[Ab]", "x^{\\mathrm{Ab}}"),
            ("(dif f)/(dif x)", "\\frac{\\mathrm{d}f}{\\mathrm{d}x}"),
            (
                "(a/b)(c/d)",
                "\\left( \\frac{a}{b} \\right) \\left( \\frac{c}{d} \\right)",
            ),
        ],
    );
    let tex = body(
        "by-hand-rows",
        "$ A = mat(cos k, 0, 1; 0, sin k, 0; 1, 0, tan k), quad b = vec(1, 2) $",
    );
    assert!(
        tex.contains("\\begin{pmatrix}\n\\cos k & 0 & 1 \\\\\n0 & \\sin k & 0 \\\\\n"),
        "{tex}"
    );
    assert!(
        tex.contains("\\begin{pmatrix} 1 \\\\ 2 \\end{pmatrix}"),
        "{tex}"
    );
}

#[test]
fn units_are_maths() {
    check(
        "units",
        &[
            ("77 \"GHz\"", "77 \\,\\mathrm{GHz}"),
            ("77 thin \"GHz\"", "77 \\,\\mathrm{GHz}"),
            ("8 thin \"g cm\"^(-3)", "8 \\,\\mathrm{g\\,cm}^{-3}"),
            ("5 \"K\"", "5 \\,\\mathrm{K}"),
            ("5 \"m/s\"", "5 \\,\\mathrm{m/s}"),
            (
                "\"kJ\"/(\"mol\" \"K\")",
                "\\frac{\\mathrm{kJ}}{\\mathrm{mol} \\,\\mathrm{K}}",
            ),
            ("20 \"per site\"", "20 \\text{ per site}"),
            ("\"pH\" = 7", "\\mathrm{pH} = 7"),
            ("\"MT\" = a", "\\mathrm{MT} = a"),
        ],
    );
}

/// Names of operators with letters that maths fonts do not have.
#[test]
fn operators_with_other_letters() {
    check(
        "accents",
        &[
            (
                "op(\"arg máx\", limits: #true)_s p",
                "\\operatorname*{\\textnormal{arg máx}}_s p",
            ),
            ("op(\"lím\") x", "\\operatorname{\\textnormal{lím}} x"),
            ("op(\"tr−1\") x", "\\operatorname{\\textnormal{tr$-$1}} x"),
            ("op(bold(\"máx\")) x", "\\operatorname{\\textbf{máx}} x"),
            ("op(\"arg max\") x", "\\operatorname{arg\\,max} x"),
            ("op(A) x", "\\operatorname{\\mathit{A}} x"),
        ],
    );
}

#[test]
fn marks_on_letters() {
    check(
        "marks",
        &[
            ("#symbol(\"ψ\\u{304}\")", "\\bar{\\psi}"),
            ("x#\"\\u{302}\" y", "\\hat{x} y"),
            ("#symbol(\"a\\u{338}\") b", "\\slashed{a} b"),
            ("#symbol(\"=\\u{338}\") b", "\\not= b"),
            ("accent(x, #symbol(\"\\u{20f0}\"))", "\\overset{*}{x}"),
            ("accent(x, #symbol(\"\\u{331}\"))", "\\underline{x}"),
            ("♦#\"\\u{fe0e}\" x", "\\text{\\ding{169}} x"),
            (
                "op(\"ψ̄\") x",
                "\\operatorname{\\textnormal{$\\bar{\\psi}$}} x",
            ),
        ],
    );
}

/// Brackets that LaTeX has only once are doubled, never dropped.
#[test]
fn double_brackets() {
    let latex = tex("one-1", "$ mat(delim: #(\"⟪\",\"⟫\"), a, b; c, d) $");
    let double = "\\left\\langle\\!\\left\\langle";
    assert!(latex.contains(double), "{latex}");
    assert!(
        latex.contains("\\right\\rangle\\!\\right\\rangle"),
        "{latex}"
    );
    let latex = tex("one-2", "$ lr(⦀ a/b ⦀) $");
    let triple = "\\left|\\!\\left|\\!\\left| \\frac{a}{b}";
    assert!(latex.contains(triple), "{latex}");
    let latex = tex("one-3", "$ mat(delim: #(\"⟅\",\"⟆\"), a, b) $");
    assert!(latex.contains("\\left\\lgroup"), "{latex}");
}

/// A colour stays on what the author coloured.
#[test]
fn coloured_base() {
    check(
        "colour",
        &[(
            "#text(fill: rgb(\"ff0000\"))[$x$]_i^2",
            "\\textcolor[HTML]{FF0000}{x}_i^2",
        )],
    );
}

#[test]
fn operators_with_scripts_on_all_sides() {
    let latex = tex(
        "one-4",
        "$attach(op(\"ad\", limits: #true), t: a, b: b, tl: c, br: f)$",
    );
    assert!(
        latex.contains("\\sideset{^c}{_f^a}{\\operatorname*{ad}}\\limits_b"),
        "{latex}"
    );
}

#[test]
fn concatenation_and_other_signs() {
    check(
        "signs",
        &[
            ("p #sym.paren.t q", "p^\\frown q"),
            ("a #sym.minus.dot b", "a \\mathbin{\\dot{-}} b"),
            (
                "a #sym.prec.double b",
                "a \\mathrel{\\prec\\mkern-8mu\\prec} b",
            ),
        ],
    );
}

#[test]
fn tables_in_formulas_are_arrays() {
    let latex = tex(
        "moves",
        "$ #table(columns: 3, stroke: none, align: center, [I], $x_0$, [], [II], [], $x_1$) $",
    );
    assert!(latex.contains("\\begin{matrix}"), "{latex}");
    assert!(latex.contains("x_0"), "{latex}");
    assert!(!latex.contains("\\includegraphics"), "{latex}");
}

/// Maths fonts have no small capitals: Typst prints the letters as typed.
#[test]
fn small_capitals_in_formulas() {
    let latex = tex("caps", "$R_#smallcaps[cI]$");
    assert!(!latex.contains("\\textsc"), "{latex}");
    assert!(latex.contains("cI"), "{latex}");
}

/// A line ends before the fraction, not inside the braces.
#[test]
fn long_left_sides_keep_brackets_whole() {
    let latex = tex(
        "treat",
        "#set page(columns: 2)\n$ E{q_0 (Z, X) | W, A = 0, X} &= 1 / (P(A = 0 | W, X)), \\
  E{q_1 (Z, M, X) | W, A = 1, M, X} &= E{q_0 (Z, X) | W, A = 0, M, X} (P(A = 0 | W, M, X)) / (P(A = 1 | W, M, X)). $",
    );
    assert!(
        latex.contains("&\\quad = E\\{q_0(Z, X) \\mid W, A = 0, M, X\\} \\\\\n&\\qquad \\frac"),
        "{latex}"
    );
}

/// Nothing can break inside a brace: the formula shrinks to the line.
#[test]
fn wide_braces_shrink() {
    let latex = tex(
        "brace",
        "#set page(columns: 2)\n$ U = &a \\ &- underbrace(alpha (1 - F^(n-1)(b slash beta)) E[v - max_(j != i) b_j | b \"loses\", v > max_j b_j], \"regret\") $",
    );
    assert!(latex.contains("max width=\\columnwidth"), "{latex}");
    let latex = tex(
        "number",
        "#set page(columns: 2)\n#set math.equation(numbering: \"(1)\")\n$ underbrace(alpha (1 - F^(n-1)(b slash beta)) E[v - max_(j != i) b_j | b \"loses\", v > max_j b_j - alpha], \"regret\") $",
    );
    assert!(latex.contains("max width=0.88\\columnwidth"), "{latex}");
}

/// `\text` would turn bold in a bold caption.
#[test]
fn a_word_alone_is_a_quantity() {
    check(
        "word",
        &[
            ("sqrt(\"area\")", "\\sqrt{\\mathrm{area}}"),
            ("bold(\"Per\")", "\\mathbf{Per}"),
            ("M in bold(\"Per\"), N", "M \\in \\mathbf{Per}, N"),
            (
                "\"mass\" / (\"two words\")",
                "\\frac{\\mathrm{mass}}{\\text{two words}}",
            ),
        ],
    );
}

/// The fonts of this class have no `\coprod`, one epsilon and no bold.
#[test]
fn times_maths_borrows_what_it_lacks() {
    let dir = std::env::temp_dir().join(format!("byetex-times-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("paper.typ");
    std::fs::write(&path, "= A\nThe sign ∐ and $epsilon.alt bold(alpha)$").unwrap();
    let options = Options {
        journal: "economica".into(),
        ..Options::default()
    };
    let out = export(&path, &options);
    let _ = std::fs::remove_dir_all(&dir);
    let latex = out.unwrap().tex;
    for wanted in [
        "\\DeclareMathSymbol{\\coprod}{\\mathop}{cmlarge}{\"60}",
        "\\DeclareMathSymbol{\\epsilon}{\\mathord}{cmletters}{\"0F}",
        "\\let\\boldsymbol\\pmb",
    ] {
        assert!(latex.contains(wanted), "{latex}");
    }
}

/// Two packages define `\lightning`, whichever comes first in the paper.
#[test]
fn lightning_in_any_order() {
    let latex = tex("lightning", "$x arrow.zigzag y$ and $gender.female$");
    assert!(latex.contains("{\\lightning}{\\mathord}{stmry}"), "{latex}");
}

const START: &str = "= Introduction\n\nThis sentence begins the text of the paper.\n\n";

#[test]
fn numbers_typed_into_formulas_are_real() {
    let out = body(
        "typed",
        &format!(
            "{START}The law
$ E = m c^2 #h(3cm) (1) $
then
$ F = m a. quad quad (2) $
then
$ p = m v, quad \"(3)\" $
then
$ L = r times p #h(1fr) (4) $
Not a number: $ a_n = 2^n, quad (n >= 1) $ and $ f(1) + g (2) $
From (1) and (2) we get (3). See Eq. (4) or equations (1)--(3). It has (2) parts."
        ),
    );
    assert!(
        out.contains("\\begin{equation}\\label{eq:1}\nE = m c^2\n\\end{equation}"),
        "{out}"
    );
    assert!(
        out.contains("\\begin{equation}\\label{eq:2}\nF = ma.\n\\end{equation}"),
        "{out}"
    );
    assert!(out.contains("p = mv,\n\\end{equation}"), "{out}");
    assert!(out.contains("L = r \\times p\n\\end{equation}"), "{out}");
    assert!(out.contains("a_n = 2^n, \\quad (n \\geq 1)"), "{out}");
    assert!(out.contains("f(1) + g(2)"), "{out}");
    assert!(
        out.contains("From \\eqref{eq:1} and \\eqref{eq:2} we get \\eqref{eq:3}"),
        "{out}"
    );
    assert!(out.contains("Eq.~\\eqref{eq:4}"), "{out}");
    assert!(
        out.contains("equations~\\eqref{eq:1}--\\eqref{eq:3}"),
        "{out}"
    );
    assert!(out.contains("has (2) parts"), "{out}");
}

#[test]
fn numbers_typed_next_to_rows_are_real() {
    let out = body(
        "typed-rows",
        &format!(
            "{START}The system
$ x + y &= 1 && quad (1) \\
  x - y &= 3 && quad (2) $
and
$ a &= b + c, \\
  d &= e. #h(4em) & (3) $
Adding (1) and (2) gives $x = 2$."
        ),
    );
    assert!(
        out.contains(
            "\\begin{align}\nx + y &= 1 \\label{eq:1} \\\\\nx - y &= 3 \\label{eq:2}\n\\end{align}"
        ),
        "{out}"
    );
    assert!(
        out.contains("a &= b + c, \\notag \\\\\nd &= e.\n\\end{align}"),
        "{out}"
    );
}

#[test]
fn numbers_beside_formulas_are_real() {
    let out = body(
        "beside",
        &format!(
            "#let eqn(body, n) = grid(columns: (1fr, auto), align: (center, right + horizon), body, [(#n)])
#let c = counter(\"eq\")
#let neq(body) = {{ c.step(); block(width: 100%, {{ align(center, body); place(right + horizon, context c.display(\"(1)\")) }}) }}
{START}The law is
#eqn($ E = m c^2 $, 1)
and
#eqn($ F = m a $, 2)
as (2) shows. Another way is
#grid(columns: (1fr, auto, 1fr), align: horizon, [], $ p = m v $, align(right)[(3)])
and with a table
#table(columns: (1fr, 1cm), stroke: none, $ L = r times p $, [(4)])
and on the line

#h(1fr) $display(T = m v^2)$ #h(1fr) (5)

and with a function #neq($ q = 1 $) which ends it."
        ),
    );
    for (tex, label) in [
        ("E = m c^2", ""),
        ("F = ma", "\\label{eq:2}"),
        ("p = mv", ""),
        ("L = r \\times p", ""),
        ("T = m v^2", ""),
    ] {
        let wanted = format!("\\begin{{equation}}{label}\n{tex}\n\\end{{equation}}");
        assert!(out.contains(&wanted), "{wanted}\n{out}");
    }
    // Counts from one again.
    assert!(out.contains("\\begin{equation}\\tag{1}\nq = 1"), "{out}");
    assert!(out.contains("as \\eqref{eq:2} shows"), "{out}");
}

#[test]
fn marks_as_numbers() {
    let out = body(
        "typed-marks",
        &format!(
            "#let num(x, n) = math.equation(block: true, numbering: _ => n, x)
#set math.equation(numbering: \"(1)\")
{START}#num($p = m v$, \"(1')\")
#num($p = m w$, $(star)$)
#num($p = m u$, \"(3a)\")
$ q = 1 $
#math.equation(block: true, numbering: none, $E = m c^2 quad quad (star)$)
By $(star)$ it holds."
        ),
    );
    assert!(out.contains("\\tag{$1'$}\np = mv"), "{out}");
    assert!(out.contains("\\tag{$\\star$}\np = mw"), "{out}");
    assert!(out.contains("\\tag{3a}\np = mu"), "{out}");
    assert!(out.contains("\\begin{equation}\nq = 1"), "{out}");
    assert!(out.contains("\\tag{$\\star$}\\label{eq:mark"), "{out}");
    assert!(out.contains("By \\eqref{eq:mark"), "{out}");
}

#[test]
fn a_rule_that_numbers_the_last_line() {
    let out = body(
        "rule-numbers",
        &format!(
            "#let lines = counter(\"lines\")
#set math.equation(numbering: n => none)
#show math.equation.where(block: true): it => {{
  if it.numbering == none {{ return it }}
  grid(columns: (1fr, auto), align: horizon,
    math.equation(it.body, block: true, numbering: none),
    grid(row-gutter: 0.65em, [], {{ lines.step(); context lines.display(\"(1)\") }}))
}}
{START}$ J &= m #metadata(\"nonum\") \\ K &= 0 $"
        ),
    );
    assert!(out.contains("J &= m \\notag \\\\\nK &= 0"), "{out}");
}

#[test]
fn supplements_number_with_a_letter() {
    let out = body(
        "supplement",
        &format!(
            "#set math.equation(numbering: \"(1)\")
{START}$ a = b $
= Supplement
#counter(math.equation).update(0)
#set math.equation(numbering: \"(S1)\")
$ c = d $
$ e = f $
#counter(math.equation).update(1)
#set math.equation(numbering: \"(1)\")
$ g = h $"
        ),
    );
    let at = |s: &str| out.find(s).unwrap_or_else(|| panic!("{s}\n{out}"));
    let start = at("\\setcounter{equation}{0}\n\\gdef\\theequation{S\\arabic{equation}}");
    let end = at("\\setcounter{equation}{1}\n\\gdef\\theequation{\\arabic{equation}}");
    assert!(at("a = b") < start && start < at("c = d"), "{out}");
    assert!(at("e = f") < end && end < at("g = h"), "{out}");
    assert_eq!(out.matches("\\gdef").count(), 2, "{out}");
}

#[test]
fn sections_in_typed_numbers() {
    let out = body(
        "typed-sections",
        "#set heading(numbering: \"1.\")
= Introduction
This sentence begins the text of the paper.
$ a = b #h(1fr) (1.1) $
$ a = c #h(1fr) (1.2) $
= Next
$ c = d #h(1fr) (2.1) $
By (1.2) and (2.1).",
    );
    assert!(!out.contains("\\tag"), "{out}");
    assert!(
        out.contains("By \\eqref{eq:1.2} and \\eqref{eq:2.1}"),
        "{out}"
    );
}

#[test]
fn looks_that_maths_fonts_lack() {
    check(
        "emph",
        &[
            ("u_#[_eff_]", "u_{\\mathrm{eff}}"),
            ("u_#emph[eff]", "u_{\\mathrm{eff}}"),
            ("bold(sans(\"GL\"))", "\\boldsymbol{\\mathsf{GL}}"),
            ("sans(\"GL\")", "\\mathsf{GL}"),
            (
                "u_#text(font: \"Libertinus Serif\", style: \"italic\")[eff]",
                "u_{\\mathit{eff}}",
            ),
        ],
    );
}

#[test]
fn references_in_formulas_say_what_the_page_says() {
    let out = body(
        "ref-inside",
        &format!(
            "#set math.equation(numbering: \"(1)\")
#show ref: it => {{
  let el = it.element
  if el != none and el.func() == math.equation {{
    link(el.location())[(#counter(math.equation).at(el.location()).first())]
  }} else {{ it }}
}}
{START}$ a = b $ <one>
$ c = d \"by\" #ref(<one>) $"
        ),
    );
    assert!(out.contains("\\text{ by } \\text{\\eqref{one}}"), "{out}");
    assert!(!out.contains("Equation"), "{out}");
}

#[test]
fn frames_around_displays() {
    let out = body(
        "frames",
        &format!(
            "#set math.equation(numbering: \"(1)\")
{START}#rect[$ a = b $]
#block(stroke: 0.5pt, inset: 5pt)[$ c = d $]
#align(center, box(stroke: 1pt, inset: 6pt, $ e &= f \\ &= g $))
#figure(kind: \"eq\", supplement: [Equation], numbering: \"(1)\", $ h = i $) <e>
See @e."
        ),
    );
    assert!(out.contains("\\begin{equation}\n\\boxed{a = b}\n"), "{out}");
    assert!(out.contains("\\begin{equation}\n\\boxed{c = d}\n"), "{out}");
    assert!(
        out.contains("\\boxed{\\begin{aligned}\ne &= f \\\\\n&= g"),
        "{out}"
    );
    assert!(
        out.contains("\\begin{equation}\\label{e}\nh = i\n\\end{equation}\nSee \\eqref{e}"),
        "{out}"
    );
}

#[test]
fn a_mark_among_reasons_is_no_number() {
    let out = body(
        "reasons",
        &format!("{START}$ a &= b && \"by induction\" \\ &= c && (1) $\nand $ a &= b + c && (1) \\ &= d. $"),
    );
    assert!(out.contains("&= c & & (1)"), "{out}");
    assert!(out.contains("a &= b + c \\\\\n&= d. \\notag"), "{out}");
}

#[test]
fn numbers_of_other_things_stay_text() {
    let out = body(
        "enumerations",
        &format!(
            "{START}$ a = b quad quad (1) $
$ c = d quad quad (2) $

We (1) read the data, (2) sort it. See Table (1), Smith (2) and case (2).

L'inégalité (1), appliquée à (2), suffit. Into (2) we put it."
        ),
    );
    assert!(out.contains("We (1) read the data, (2) sort it."), "{out}");
    assert!(out.contains("(1), Smith (2) and case (2)."), "{out}");
    assert!(out.contains("inégalité \\eqref{eq:1}"), "{out}");
    assert!(out.contains("appliquée à \\eqref{eq:2}"), "{out}");
    assert!(out.contains("Into \\eqref{eq:2}"), "{out}");
}

#[test]
fn rows_with_dotted_numbers() {
    let tex = body(
        "dotted",
        &format!(
            "{PER_ROW}#show: rows.with(\"(1.1)\")\n\
             $ a &= b #<first> \\ c &= d #<second> $ <both>\n\
             $ e &= f #<third> \\ g &= h #<fourth> $ <again>\n@first @fourth @both"
        ),
    );
    assert!(
        tex.contains(
            "\\begin{subequations}\\label{both}\n\\renewcommand{\\theequation}{\\theparentequation.\\arabic{equation}}\n\\begin{align}\na &= b \\label{first}"
        ),
        "{tex}"
    );
    assert!(!tex.contains("numberwithin"), "{tex}");
}

#[test]
fn units_with_powers_stand_apart() {
    check(
        "powers",
        &[
            ("\"kg\" \"m\"^(-3)", "\\mathrm{kg} \\,\\mathrm{m}^{-3}"),
            ("5 \"W\" \"m\"^(-2)", "5 \\,\\mathrm{W} \\,\\mathrm{m}^{-2}"),
        ],
    );
}

#[test]
fn numbers_that_a_show_rule_sets_beside_the_rows() {
    let tex = body(
        "beside-rows",
        "#let mark(c) = c.func() == raw\n\
         #let lines(it) = {\n  let kids = if it.body.has(\"children\") { it.body.children } else { () }\n  \
         if not kids.any(mark) { return it }\n  \
         let names = kids.filter(mark).map(c => c.text.slice(1, -1))\n  \
         grid(columns: (1fr, auto),\n    \
         math.equation(block: true, numbering: none, kids.filter(c => not mark(c)).join()),\n    \
         stack(..names.enumerate().map(((i, m)) => {\n      \
         if i > 0 { counter(math.equation).step() }\n      \
         [#figure(kind: \"line\", supplement: none, numbering: \"1\", context counter(math.equation).display(\"(1)\"))#label(m)]\n    })))\n}\n\
         #set math.equation(numbering: \"(1)\")\n\
         #show math.equation.where(block: true): lines\n\
         #show figure.where(kind: \"line\"): it => it.body\n\
         $ a &= b, #raw(\"<one>\") \\ c &= d #raw(\"<two>\") $\n$ e = f $ <three>\nBy @two and @three.",
    );
    assert!(
        tex.contains("a &= b, \\label{one} \\\\\nc &= d \\label{two}"),
        "{tex}"
    );
    assert!(tex.contains("\\eqref{two}"), "{tex}");
}

#[test]
fn one_drawn_number_for_several_rows() {
    let tex = body(
        "one-drawn",
        "#table(columns: (1fr, auto), stroke: none, $ e &= f \\ &= g $, [(1)])\nBy (1).",
    );
    assert!(tex.contains("e &= f"), "{tex}");
    assert!(!tex.contains("tabular"), "{tex}");
    assert!(tex.contains("By \\eqref{eq:1}."), "{tex}");
    let tex = body(
        "all-drawn",
        "#grid(columns: (1fr, auto), $ e &= f \\ &= g $, stack(spacing: 1em, [(1)], [(2)]))\nBy (2).",
    );
    assert!(tex.contains("&= g \\label{eq:2}"), "{tex}");
    assert!(tex.contains("By \\eqref{eq:2}."), "{tex}");
}

#[test]
fn rows_that_a_show_rule_sets_one_by_one() {
    let rule = |numbering: &str| {
        format!(
            "#set math.equation(numbering: \"(1)\")\n\
             #show math.equation.where(block: true): it => {{\n  \
             if it.numbering == none or not it.body.has(\"children\") {{ return it }}\n  \
             let rows = it.body.children.split(linebreak())\n  \
             if rows.len() < 2 {{ return it }}\n  \
             for (i, row) in rows.enumerate() {{ {numbering} }}\n}}\n\
             $ a = b \\ c = d $"
        )
    };
    let none = "math.equation(block: true, numbering: none, row.join())";
    let tex = body("one-by-one", &rule(none));
    assert!(tex.contains("\\begin{gather*}"), "{tex}");
    let each = "if i == 0 { counter(math.equation).update(n => n - 1) }; \
                math.equation(block: true, numbering: \"(1)\", row.join())";
    let tex = body("one-by-one-numbered", &rule(each));
    assert!(tex.contains("\\begin{gather}"), "{tex}");
}

#[test]
fn a_bar_from_a_function() {
    let tex = body(
        "bar",
        "#let st(..x) = $lr({ #x.pos().join(math.mid(\"|\")) })$\n$st(x, x > 0)$",
    );
    assert!(tex.contains("\\{x \\mid x > 0\\}"), "{tex}");
}

#[test]
fn primes_that_stand_alone() {
    check(
        "lone-primes",
        &[
            ("y^(prime prime)", "y''"),
            ("x^2 prime", "x^2 {}'"),
            ("a, prime", "a, {}'"),
            ("z prime.double prime", "z'''"),
        ],
    );
}

#[test]
fn numbers_in_circles() {
    let tex = body(
        "circles",
        "#let ring(n) = box(circle(radius: 5pt, stroke: 0.5pt)[#set align(center + horizon); #n])\n\
         #let dot(n) = box(fill: black, radius: 50%, inset: 2pt, text(white, 7pt)[#n])\n\
         By #ring[1], #dot[4], #ring[AB] and ② we get $a =^#ring[2] b$, $#dot[3]$, $①$, $#ring[x y]$.",
    );
    assert!(!tex.contains("framed"), "{tex}");
    assert!(
        tex.contains("By \\ding{172}, \\ding{185}, AB and \\ding{173} we get"),
        "{tex}"
    );
    assert!(
        tex.contains("a \\overset{\\text{\\ding{173}}}{=} b"),
        "{tex}"
    );
    assert!(tex.contains("$\\text{\\ding{184}}$"), "{tex}");
}

#[test]
fn a_shaded_part_of_a_formula() {
    let tex = body("shaded", "$ a + #box(fill: yellow, outset: 2pt, $x^2$) $");
    assert!(tex.contains("\\highlight{FFDC00}{$x^2$}"), "{tex}");
    let tex = body("shaded-sum", "$ #box(fill: yellow, $sum_i y$) $");
    assert!(tex.contains("{$\\sum_i y$}"), "{tex}");
}

#[test]
fn a_rule_that_numbers_and_labels_the_formula_anew() {
    let tex = body(
        "anew",
        "#let show-equation(it, prefix: \"eqt:\") = {\n  \
         if not it.block or it.has(\"label\") and str(it.label).starts-with(prefix) { return it }\n  \
         let eq = math.equation(it.body, block: true, numbering: _ => numbering(\"(1.1)\", 1, 2))\n  \
         if it.has(\"label\") { [#eq #label(prefix + str(it.label))] } else { [#eq #label(prefix)] }\n}\n\
         #show math.equation: show-equation\n$ a = b $ <first>\n\n$ c &= d \\ &= e $ <->\n\nSee @eqt:first.",
    );
    assert!(tex.contains("\\begin{equation}\\label{first}"), "{tex}");
    assert!(tex.contains("\\eqref{first}"), "{tex}");
    assert!(!tex.contains("equation*"), "{tex}");
    assert!(!tex.contains("label{-}"), "{tex}");
}

#[test]
fn typed_numbers_with_letters() {
    let tex = body(
        "typed-letters",
        "$ a = b #h(1fr) (1) $\n\
         #grid(columns: 3, $c$, $= d,$, [(2a)], $e$, $= f.$, [(2b)])\n\
         $ g = h #h(1fr) (3) $\nBy (2b) and (3).\n\
         $ i = j #h(1fr) (4a) $\nand\n$ k = l #h(1fr) (4b) $\n$ m = n #h(1fr) (5) $",
    );
    assert!(!tex.contains("\\tag"), "{tex}");
    assert!(
        tex.contains("\\begin{subequations}\n\\begin{align}\nc &= d, \\\\\ne &= f. \\label{eq:2b}"),
        "{tex}"
    );
    assert_eq!(tex.matches("begin{subequations}").count(), 2, "{tex}");
}

#[test]
fn other_looks_of_typed_numbers() {
    let tex = body(
        "typed-looks",
        "$ a = b wide [1] $\n$ c = d wide \"Eq. (2)\" $\n$ e = f wide dots.c dots.c (3) $\n\
         $ g = h wide \"(Eq. 4)\" $\n$ i = j #h(1fr) #text(gray)[(5)] $\n$ k = x_1 + dots.c + x_n $\n\
         By Eq. 1, Eqs. 2 and 3, Eq. [4] and Equation 5, not in 2 or Table 3.",
    );
    assert!(!tex.contains("\\tag"), "{tex}");
    assert_eq!(tex.matches("\\begin{equation}\\label").count(), 5, "{tex}");
    assert!(
        tex.contains(
            "By Eq.~\\eqref{eq:1}, Eqs.~\\eqref{eq:2} and \\eqref{eq:3}, Eq.~\\eqref{eq:4} and Equation~\\eqref{eq:5}, not in 2 or Table 3."
        ),
        "{tex}"
    );
}

#[test]
fn numbers_in_wide_brackets_or_with_a_dash() {
    let tex = body(
        "wide-brackets",
        "#set math.equation(numbering: \"（1）\")\n$ a = b $ <a>\nBy @a.",
    );
    assert!(!tex.contains("tag"), "{tex}");
    let tex = body(
        "typed-wide",
        "$ a = b #h(1fr) （1） $\n$ c = d wide \"（2）\" $\n由式（2）得",
    );
    assert_eq!(tex.matches("\\begin{equation}").count(), 2, "{tex}");
    assert!(tex.contains("\\eqref{eq:2}"), "{tex}");
    let dashed = tex_of_dashed();
    assert!(
        dashed.contains("\\numberwithin{equation}{section}"),
        "{dashed}"
    );
}

fn tex_of_dashed() -> String {
    tex(
        "dashed",
        "#set heading(numbering: \"1\")\n\
         #set math.equation(numbering: n => numbering(\"(1-1)\", counter(heading).get().first(), n))\n\
         #show heading: it => { counter(math.equation).update(0); it }\n\
         = One\n$ a = b $\n= Two\n$ c = d $",
    )
}

#[test]
fn a_frame_around_a_large_formula_in_the_line() {
    let tex = body(
        "large-frame",
        "#align(center)[#box(stroke: red, inset: 5pt)[$display(sum_k x_k = 1)$]]",
    );
    assert!(tex.contains("\\boxed{\\sum_k x_k = 1}"), "{tex}");
}

#[test]
fn a_long_row_beside_a_long_left_side_goes_under_it() {
    let source = "$ integral_0^infinity t^(alpha-2) v^2 (1 + t^2) v^2 dif t &= 2/(1-alpha) integral_0^infinity t^(alpha-1) v v' dif t \\\n &<= 2/(1-alpha) (integral_0^infinity t^(alpha-2) v^2 dif t)^(1/2) (integral_0^infinity t^alpha |v'|^2 dif t)^(1/2), $ <eq>\n@eq";
    let source = format!("#set math.equation(numbering: \"(1)\")\n= One\n{source}");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    std::fs::write(&path, source).unwrap();
    let options = byetex_export::Options {
        journal: "prl".into(),
        ..Default::default()
    };
    let tex = byetex_export::export(&path, &options).unwrap().tex;
    assert!(
        tex.contains("v^2 \\,\\mathrm{d}t \\\\\n&\\quad = "),
        "{tex}"
    );
}

#[test]
fn a_unit_after_a_power_stands_apart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    std::fs::write(&path, "A $h^(-1) \"Mpc\"$ and $h^(-1)\"Mpc\"$.").unwrap();
    let tex = byetex_export::export(&path, &Default::default())
        .unwrap()
        .tex;
    assert!(
        tex.contains("$h^{-1} \\,\\mathrm{Mpc}$ and $h^{-1}\\mathrm{Mpc}$"),
        "{tex}"
    );
}

#[test]
fn a_citation_behind_a_formula_is_no_equation() {
    let tex = body(
        "cited-formula",
        "$ a = b quad quad quad (6) $\n\nThe rate follows from Kramers' formula [6] and Eq. (6).",
    );
    assert!(tex.contains("formula [6] and Eq.~\\eqref{eq:6}"), "{tex}");
}

#[test]
fn a_hyphen_in_a_formula_is_no_minus() {
    let tex = body("hyphen", "$D: cal(J) -> T\"-\"sans(\"Alg\")$ and $a - b$");
    assert!(tex.contains("T\\text{-}\\mathsf{Alg}"), "{tex}");
    assert!(tex.contains("$a - b$"), "{tex}");
}

#[test]
fn figures_may_have_equations_without_numbers() {
    let tex = body(
        "figure-numbers",
        "#show figure.where(kind: image): set math.equation(numbering: none)\n\
         #set math.equation(numbering: \"(1)\")\n\
         #figure($ a ::= b $, kind: image, supplement: [Figure], caption: [Syntax.])\n\
         $ c = d $",
    );
    let figure = tex.split("\\end{figure}").next().unwrap_or_default();
    assert!(!figure.contains("begin{equation}"), "{tex}");
    assert_eq!(tex.matches("\\begin{equation}").count(), 1, "{tex}");
}

const RULES: &str = "#let stacked(name, prem, concl) = box(stack(dir: ttb, spacing: 3pt,\n\
      align(left, smallcaps(name)), stack(dir: ltr, spacing: 1em, ..prem),\n\
      line(length: 100%, stroke: .4pt), concl))\n\
    #let tree(name, concl, ..prem) = context {\n\
      let top = grid(columns: prem.pos().len(), column-gutter: 1em, align: bottom, ..prem.pos())\n\
      let w = calc.max(measure(top).width, measure(concl).width)\n\
      box(baseline: 40%, grid(columns: 2, align: horizon,\n\
        stack(dir: ttb, spacing: 2pt, box(width: w, align(center, top)), line(length: w), \n\
          box(width: w, align(center, concl))),\n\
        pad(left: 3pt, text(.75em, name))))\n\
    }\n\
    #let lined(name, concl, ..prem) = box(grid(columns: 2, align: horizon,\n\
      grid(align: center, row-gutter: 4pt, $#prem.pos().join($quad$)$, grid.hline(stroke: .5pt), concl),\n\
      text(8pt, smallcaps(name))))\n\
    #let edge(concl, prem) = box(stack(dir: ttb, box(stroke: (bottom: .5pt), inset: 3pt, prem), concl))\n";

#[test]
fn rules_drawn_with_a_line_are_fractions() {
    let tex = body(
        "drawn-rules",
        &format!(
            "{RULES}= Rules\n\nThe rules are these.\n\n#align(center, stacked(\"Abs\", ($Gamma, x : A tack e : B$, [$x$ fresh]), $Gamma tack lambda x. e : A -> B$))\n\n\
             #lined(\"App\", $Gamma tack e f : B$, $Gamma tack e : A -> B$, $Gamma tack f : A$)\n\n\
             Here #edge($B$, $A$) is short.\n"
        ),
    );
    assert!(
        tex.contains("\\textsc{Abs} \\\\ \\dfrac{\\Gamma, x : A \\vdash e : B \\quad x\\ \\text{fresh}}{\\Gamma \\vdash \\lambda x.e : A \\to B}"),
        "{tex}"
    );
    assert!(
        tex.contains("\\dfrac{\\Gamma \\vdash e : A \\to B \\quad \\Gamma \\vdash f : A}{\\Gamma \\vdash ef : B} \\; \\textsc{App}"),
        "{tex}"
    );
    assert!(tex.contains("Here $\\dfrac{A}{B}$ is short"), "{tex}");
}

#[test]
fn derivations_drawn_with_lines_are_nested_fractions() {
    let tex = body(
        "drawn-tree",
        &format!("{RULES}#align(center, tree([R], $C$, tree([L], $A$, $D$), $B$))\n"),
    );
    assert!(
        tex.contains("\\dfrac{\\dfrac{D}{A} \\; \\text{L} \\quad B}{C} \\; \\text{R}"),
        "{tex}"
    );
}

#[test]
fn a_box_with_a_line_is_not_always_a_rule() {
    let tex = body(
        "no-rule",
        "#block(width: 100%)[*Head* #line(length: 100%) Some words with $x$ and more words.]\n\n\
         #stack(dir: ttb, spacing: 4pt, [First], line(length: 100%), [Second])",
    );
    assert!(!tex.contains("frac"), "{tex}");
}

#[test]
fn a_protocol_with_a_line_is_no_rule() {
    let tex = body(
        "protocol-line",
        "#figure(grid(columns: 2, gutter: 6pt, [*Server* $s$], [*Client* $x$], grid.hline(stroke: .5pt), \
         $h <- H(x)$, $h <- H(x)$, $y <- h^s$, $Y <- y^2$), caption: [A protocol.])",
    );
    assert!(!tex.contains("frac"), "{tex}");
}

#[test]
fn a_derivation_with_a_placed_name_leaves_its_proof_alone() {
    let tex = body(
        "placed-name",
        "#let rule(label, concl, ..prem) = context {\n\
           let top = grid(columns: prem.pos().len(), column-gutter: 1em, align: bottom, ..prem.pos())\n\
           let w = calc.max(measure(top).width, measure(concl).width)\n\
           box(grid(columns: (w, auto), row-gutter: 3pt, align: (center + bottom, left), top, [],\n\
             grid.cell(line(length: w, stroke: .5pt)), box(height: 0pt, place(dy: -4pt, text(8pt, label))), concl, []))\n\
         }\n\
         = Cuts\n\n_Proof._ The critical case is a cut against the second rule:\n\
         #align(center, scale(92%, rule([cut], $Gamma$, rule($square$, $Gamma, A$, $B$), $Delta, A$)))\n\
         The left premise yields the claim.\n",
    );
    assert!(
        tex.contains("\\dfrac{\\dfrac{B}{\\Gamma, A} \\; \\square \\quad \\Delta, A}{\\Gamma} \\; \\text{cut}"),
        "{tex}"
    );
    assert!(tex.contains("The left premise yields the claim."), "{tex}");
}

#[test]
fn a_figure_of_rules_puts_them_side_by_side() {
    let tex = body(
        "rules-figure",
        &format!(
            "{RULES}= Typing\n\n#figure(block(stroke: .5pt, grid(columns: 2, column-gutter: 1fr, row-gutter: 8pt,\n\
             stacked(\"Var\", ($x : A in Gamma$,), $Gamma tack x : A$), stacked(\"Abs\", ($Gamma, x : A tack e : B$,), $Gamma tack lambda x. e : A -> B$),\n\
             stacked(\"App\", ($Gamma tack e : A -> B$, $Gamma tack f : A$), $Gamma tack e f : B$), [])), caption: [Rules.])"
        ),
    );
    assert_eq!(tex.matches("\\dfrac").count(), 3, "{tex}");
    assert_eq!(tex.matches("\\qquad").count(), 1, "{tex}");
    assert!(
        !tex.contains("tabular") && !tex.contains("minipage"),
        "{tex}"
    );
}

#[test]
fn the_premises_of_an_argument_are_a_list_with_a_line_under_it() {
    let tex = body(
        "argument",
        "#let part(name, body) = block(inset: (left: 2em), grid(columns: (2.6em, 1fr), [(#name)], body))\n\
         = Trust\n\nThe view can be set out as an argument.\n\n\
         #part[P1][To trust somebody is to rely on them to do what they said they would.]\n\
         #part[P2][Betrayal is a fitting response only to agents, and to nobody else at all.]\n\
         #block(inset: (left: 2em), { line(length: 60%, stroke: .4pt); grid(columns: (2.6em, 1fr), [(C)], [There is no fitting trust in instruments, whatever people say.]) })\n\n\
         I shall not dispute any of the premises.\n",
    );
    let at = |s: &str| tex.find(s).unwrap_or_else(|| panic!("{s} in {tex}"));
    assert!(at("(P\\arabic{enumi})") < at("\\hrulefill"), "{tex}");
    assert!(
        at("\\hrulefill") < at("[{(C)}] There is no fitting"),
        "{tex}"
    );
    assert_eq!(tex.matches("\\item").count(), 3, "{tex}");
}

#[test]
fn several_bars_with_room_around_them_separate() {
    check(
        "bars",
        &[
            ("e ::= x | e e | y", "e ::= x \\mid ee \\mid y"),
            (
                "t ::= n | t -> t | forall a. t",
                "t ::= n \\mid t \\to t \\mid \\forall a.t",
            ),
            ("| x | = | y |", "| x | = | y |"),
            ("|x| + |y|", "|x| + |y|"),
            ("hat(f g)(x)", "\\widehat{fg}(x)"),
            ("hat(x)", "\\hat{x}"),
        ],
    );
}

#[test]
fn a_line_that_stays_too_wide_after_breaking_is_made_smaller() {
    let sum = (1..24).map(|i| format!("a_{i}")).collect::<Vec<_>>();
    let set = format!("({})/b", sum.join(" + "));
    let out = tex(
        "too-wide",
        &format!("= One\n$ {set} quad \"and\" quad {{sans(\"Sim\")(italic(\"sk\"))}} $"),
    );
    assert!(out.contains("\\adjustbox{max width"), "{out}");
    // Brackets are such a place, too.
    let set = "lr({(italic(\"sk\"), italic(\"ct\")_0, italic(\"ct\")_1, K) : (italic(\"ct\")_0, sigma) limits(<-)^(\"RR\") sans(\"Encaps\")_0, (italic(\"ct\")_1, K) <- sans(\"Encaps\")_1 (sigma, italic(\"pk\"))})";
    let out = tex(
        "too-wide",
        &format!("= One\n$ {set} quad \"and\" quad {{sans(\"Sim\")(italic(\"sk\"))}} $"),
    );
    assert!(
        out.contains("\\Bigl\\{") && out.contains("\\Bigr\\}"),
        "{out}"
    );
    let rows = "$ r U &= b \\ &quad + max_(macron(x)) {lambda mu integral_0^(macron(x)) integral_(w_R (x))^infinity [W(w, x) - U] dif F(w) dif x - c(macron(x)) + c(x)} $";
    let out = tex("too-wide", &format!("= One\n{rows}"));
    assert!(!out.contains("adjustbox"), "{out}");
    assert!(
        out.contains("\\Biggl\\{") && out.contains("\\Biggr\\}"),
        "{out}"
    );
    // With a place to break, the size stays.
    let out = tex("too-wide", "= One\n$ a_1 + a_2 + a_3 + a_4 + a_5 + a_6 + a_7 + a_8 + a_9 + a_10 + a_11 + a_12 + a_13 + a_14 = b_1 + b_2 $");
    assert!(!out.contains("adjustbox") && out.contains("\\\\"), "{out}");
}

#[test]
fn rules_set_as_small_tables_are_fractions_too() {
    let infer = "#let infer(name: none, ..premises, conclusion) = {\n  let ps = premises.pos()\n  box(baseline: 40%, {\n\
                 set par(first-line-indent: 0pt)\n    grid(columns: (auto, auto), align: horizon, column-gutter: .4em,\n\
                 table(columns: 1, stroke: none, inset: (x: .3em, y: .35em), align: center,\n\
                 if ps.len() == 0 { [] } else { ps.join(h(1.2em)) }, table.hline(stroke: .5pt), conclusion),\n\
                 if name != none { text(.8em, smallcaps(name)) })\n  })\n}\n\
                 #let rules(..rs) = align(center, block(rs.pos().map(r => box(inset: (y: .5em), r)).join(h(1.8em))))\n";
    let tex = body(
        "table-rules",
        &format!(
            "{infer}= Rules\n\nThe rules are these.\n\n#rules(infer(name: \"T-Pair\", $Gamma tack e_1 : A$, $Gamma tack e_2 : B$, $Gamma tack (e_1, e_2) : A times B$), infer(name: \"T-Var\", $Gamma, x : A tack x : A$))\n\n\
             #table(columns: 1, stroke: none, [$x$], table.hline(), [$y$], [$z$])\n"
        ),
    );
    assert!(
        tex.contains("\\dfrac{\\Gamma \\vdash e_1 : A \\quad \\Gamma \\vdash e_2 : B}{\\Gamma \\vdash (e_1, e_2) : A \\times B} \\; \\textsc{T-Pair}$\\qquad"),
        "{tex}"
    );
    assert_eq!(tex.matches("\\begin{tabular}").count(), 1, "{tex}");
}

/// The ways in which packages and authors draw inference rules.
const TREES: &str = "\
    #let rule(name: none, ..prem, concl) = box(baseline: 30%, context {\n\
      let top = stack(dir: ltr, spacing: 1em, ..prem.pos())\n\
      let w = calc.max(measure(top).width, measure(concl).width)\n\
      let mark = if name == none { [] } else { name }\n\
      stack(dir: ttb, spacing: 3pt, box(width: w, align(center, top)),\n\
        box(width: w, height: 0pt, { place(line(length: w, stroke: .4pt)); place(dx: w + 3pt, dy: -4pt, mark) }),\n\
        box(width: w, align(center, concl)))\n\
    })\n\
    #let infer(name: none, ..prem, concl) = box(baseline: 40%, grid(columns: (auto, auto), align: horizon,\n\
      table(columns: 1, stroke: none, align: center, prem.pos().join(h(1.2em)), table.hline(stroke: .5pt), concl),\n\
      if name != none { text(.8em, smallcaps(name)) }))\n";

#[test]
fn a_bar_and_a_name_at_positions_of_their_own_make_a_rule() {
    let tex = body(
        "placed-bar",
        &format!(
            "{TREES}$ #rule(name: $sans(\"mix\")$, $A tack B$, $B tack C$, $A tack C$) $\n\n\
             $ #rule(name: $sans(\"cut\")$, rule(name: $sans(\"L\")$, $D$, $A$), $B$, $C$) quad \"if\" A in B $\n\n\
             In a line #rule($A$, $B$) stands one."
        ),
    );
    assert!(
        tex.contains("\\dfrac{A \\vdash B \\quad B \\vdash C}{A \\vdash C} \\; \\mathsf{mix}"),
        "{tex}"
    );
    assert!(
        tex.contains(
            "\\dfrac{\\dfrac{D}{A} \\; \\mathsf{L} \\quad B}{C} \\; \\mathsf{cut} \\quad \\text{if } A \\in B"
        ),
        "{tex}"
    );
    assert!(
        tex.contains("In a line $\\dfrac{A}{B}$ stands one."),
        "{tex}"
    );
    assert!(!tex.contains("includegraphics"), "{tex}");
}

#[test]
fn a_table_of_one_column_with_a_line_is_a_rule() {
    let tex = body(
        "table-rule",
        &format!(
            "{TREES}= One\n\n#align(center, block({{ box(infer(name: \"T-Gen\", $A$, $B$, $C$)); h(1.8em); box(infer($D$, $E$)) }}))\n\n\
             #figure({{ infer(name: \"T-One\", $A$, $B$); linebreak(); infer(name: \"T-Two\", $C$, $D$) }}, kind: image, caption: [Rules.])"
        ),
    );
    for rule in [
        "\\dfrac{A \\quad B}{C} \\; \\textsc{T-Gen}$\\qquad\n$\\dfrac{D}{E}$",
        "\\dfrac{A}{B} \\; \\textsc{T-One}$ \\\\\n$\\dfrac{C}{D} \\; \\textsc{T-Two}$",
    ] {
        assert!(tex.contains(rule), "{rule}: {tex}");
    }
    assert!(!tex.contains("tabular"), "{tex}");
}

#[test]
fn a_framed_figure_of_rules_stays_text() {
    let rule = |name: &str| {
        format!("#box(math.equation(block: false, math.display[$frac(A tack B quad B tack C, A tack C)$] + h(.3em) + smallcaps[{name}]))")
    };
    let tex = body(
        "framed-rules",
        &format!(
            "= One\n\n#figure(block(width: 100%, stroke: .4pt, inset: 8pt)[#set align(center)\n{} #h(2em) {}\n#linebreak()\n{}], caption: [Rules.])",
            rule("One"),
            rule("Two"),
            rule("Three")
        ),
    );
    assert_eq!(tex.matches("frac{A \\vdash B").count(), 3, "{tex}");
    assert!(
        tex.contains("{\\centering\n") && !tex.contains("includegraphics"),
        "{tex}"
    );
}

#[test]
fn what_is_placed_in_a_box_in_a_formula_is_drawn() {
    let tex = body(
        "placed-in-box",
        "$ x = #box(context { box(width: 2em, height: 1em, { place(line(length: 2em)); place(dy: 4pt, circle(radius: 2pt)); place(dx: 1em, dy: 5pt)[a] }) }) $",
    );
    assert!(tex.contains("includegraphics"), "{tex}");
}

#[test]
fn text_in_two_styles_keeps_both() {
    check(
        "two-styles",
        &[
            (
                "x sans(\"in\") bold(sans(\"each\")) y",
                "x \\text{ \\textsf{in} \\textbf{\\textsf{each}} } y",
            ),
            (
                "x bold(sans(\"T-App 2\")) y",
                "x \\textbf{\\textsf{ T-App 2 }} y",
            ),
            (
                "x bold(italic(\"of a\")) y",
                "x \\textbf{\\textit{ of a }} y",
            ),
            ("x_bold(italic(\"up\"))", "x_{\\boldsymbol{\\mathit{up}}}"),
        ],
    );
}

#[test]
fn letters_that_latex_has_not_in_an_alphabet_are_drawn() {
    for letter in ["bb(2)", "bb(gamma)", "bb(Pi)"] {
        let tex = body("rare-letters", &format!("$ x + {letter} $"));
        assert!(tex.contains("includegraphics"), "{letter}: {tex}");
    }
    let tex = body("rare-letters", "$ bb(1) + bb(k) + bb(R) $");
    assert!(!tex.contains("includegraphics"), "{tex}");
}

#[test]
fn brackets_that_latex_has_only_tall_are_drawn_when_small() {
    let tex = body("small-brackets", "$ ⟬x⟭ + ❲y❳ + ⎰ z ⎱ $");
    assert!(
        !tex.contains("group") && !tex.contains("moustache"),
        "{tex}"
    );
    assert!(tex.contains("includegraphics"), "{tex}");
}

#[test]
fn centred_rules_one_below_the_other_have_room_between_them() {
    let tex = body(
        "rules-below",
        &format!(
            "{TREES}= One\n\n#align(center)[\n#infer(name: \"One\", $A$, $B$)\n\n#infer(name: \"Two\", $C$, $D$)]"
        ),
    );
    assert!(tex.contains("\\lineskip=8pt"), "{tex}");
    assert!(tex.contains("\\textsc{One}$ \\\\\n$"), "{tex}");
}

#[test]
fn names_of_equations_keep_their_index() {
    let tex = body(
        "index-names",
        "#set math.equation(numbering: \"(1)\")\n\
         #let ax(name, body) = math.equation(block: true, numbering: _ => [(#name)], body)\n\
         #ax([U#sub[S]], $a = 1$) <us>\n#ax($upright(M)_1$, $b = 1$) <mone>\n\
         #ax([MT#super[$prime$]], $c = 1$) <mt>\n#ax(smallcaps[Assoc], $d = 1$) <as>\n\
         By @us, @mone, @mt and @as.\n",
    );
    for tag in [
        "\\tag{$\\text{U}_{\\text{S}}$}\\label{us}",
        "\\tag{$\\mathrm{M}_1$}\\label{mone}",
        "\\tag{$\\text{MT}^{\\prime}$}\\label{mt}",
        "\\tag{$\\text{\\textsc{Assoc}}$}\\label{as}",
    ] {
        assert!(tex.contains(tag), "{tag}: {tex}");
    }
}

#[test]
fn rows_of_rules_in_a_framed_figure_stay_rows_in_the_middle() {
    let tex = body(
        "framed-rows",
        &format!(
            "{TREES}= One\n#let row(..x) = align(center, stack(dir: ltr, spacing: 2em, ..x))\n\
             #figure(block(stroke: 1pt, inset: 9pt, width: 100%, stack(dir: ttb, spacing: 1em,\n\
             row(rule(name: $sans(\"a\")$, $A$, $B$), rule(name: $sans(\"b\")$, $C$, $D$)),\n\
             row(rule(name: $sans(\"c\")$, $E$, $F$), rule(name: $sans(\"d\")$, $G$, $H$)))), caption: [Rules.])"
        ),
    );
    assert!(
        tex.contains("\\centering\n{\\parindent=0pt \\rightskip=0pt plus 1fil\n\\lineskiplimit=8pt \\lineskip=8pt\n$\\dfrac{A}{B} \\; \\mathsf{a}$\\qquad\n"),
        "{tex}"
    );
    assert!(tex.contains("\\mathsf{b}$ \\\\\n$\\dfrac{E}{F}"), "{tex}");
}

/// Rules whose names are formulas of a smaller size.
const NAMED: &str = "\
    #let rule(name, prem, concl) = box(stack(dir: ltr, spacing: 3pt,\n\
      box(baseline: 30%, stack(dir: ttb, spacing: 3pt, box(width: 3cm, align(center, prem)),\n\
        line(length: 3cm, stroke: .5pt), box(width: 3cm, align(center, concl)))),\n\
      align(bottom, box(text(.75em, name)))))\n";

#[test]
fn a_formula_beside_the_bar_is_the_name_of_the_rule() {
    let tex = body(
        "named-by-formula",
        &format!(
            "{NAMED}#let two(..x) = stack(dir: ltr, spacing: 1em, ..x)\n= One\n\n\
             #align(center, rule($or^circle.filled.tiny$, $A$, $B$))\n\n\
             #align(center, rule($square_\"L\"^compose$, $A$, $B$))\n\n\
             #align(center, rule($R_\"mix\" + 1$, two(rule($and^circle.filled.tiny$, $C$, $D$), $E$), $B$))\n"
        ),
    );
    for rule in [
        "\\dfrac{A}{B} \\; \\vee^{\\bullet}$",
        "\\dfrac{A}{B} \\; \\square_{\\mathrm{L}}^\\circ$",
        "\\dfrac{\\dfrac{C}{D} \\; \\wedge^",
        "\\quad E}{B} \\; R_{\\mathrm{mix}} + 1$",
    ] {
        assert!(tex.contains(rule), "{rule}: {tex}");
    }
}

#[test]
fn a_displayed_rule_in_a_slanted_statement_stays_displayed() {
    let tex = body(
        "rule-in-lemma",
        &format!(
            "{NAMED}= One\n#emph[The rules\n#align(center, grid(columns: 2, gutter: 3em, rule([w], $A$, $B$), rule([c], $C$, $D$)))\n\
             are admissible.]\n\n#emph[A formula is valid by the rule #align(center, rule([cut], $A$, $B$))]"
        ),
    );
    assert_eq!(tex.matches("\\begin{center}").count(), 2, "{tex}");
    // No new paragraph.
    assert!(
        tex.contains("\\end{center}\n\\emph{are admissible.}"),
        "{tex}"
    );
}

#[test]
fn signs_that_the_paper_tells_apart_stay_apart() {
    let tex = body(
        "two-dots",
        "= One\n$a^bullet$ and $b^circle.filled.tiny$ and $c^bullet$ and $x arrow.r.squiggly y$, \
         $x arrow.r.wave y$, $x arrow.r.long.squiggly y$, $diamond.filled$.",
    );
    assert_eq!(tex.matches("\\bullet").count(), 2, "{tex}");
    assert_eq!(tex.matches("\\rightsquigarrow").count(), 1, "{tex}");
    assert_eq!(tex.matches("\\includegraphics").count(), 3, "{tex}");
    assert!(tex.contains("\\ding{117}"), "{tex}");
}

#[test]
fn one_sign_alone_keeps_its_command() {
    let tex = body(
        "one-dot",
        "= One\n$a^circle.filled.tiny$ and $a * b ast.op c - d$",
    );
    assert!(tex.contains("a^{\\bullet}"), "{tex}");
    assert!(!tex.contains("includegraphics"), "{tex}");
}

#[test]
fn many_alphabets_leave_room_for_each_other() {
    let many =
        "$bold(a) bold(upright(B)) upright(sans(A)) mono(A) bb(A) frak(A) scr(A) = italic(\"ab\")$";
    let out = tex("many-alphabets", many);
    for name in ["mathtt", "mathsf", "mathfrak"] {
        assert!(
            out.contains(&format!("\\renewcommand{{\\{name}}}[1]{{\\text{{")),
            "{out}"
        );
    }
    assert!(!tex("few-alphabets", "$bold(a) sans(A) bb(A) mono(A)$").contains("saves a maths font"));
    let bold = many.replace("frak(A)", "bold(frak(A))");
    assert!(!tex("bold-alphabets", &bold).contains("command{\\mathfrak}"));
}

#[test]
fn a_modulus_in_an_index_has_no_wide_gap() {
    let tex = body(
        "modulus",
        "$ sum_(t equiv k thick (mod d)) p_t quad a equiv b (mod n) $",
    );
    assert!(
        tex.contains("t \\equiv k \\;(\\operatorname{mod} d)}"),
        "{tex}"
    );
    assert!(tex.contains("a \\equiv b \\pmod{n}"), "{tex}");
}

#[test]
fn a_coloured_line_through_a_formula_keeps_its_colour() {
    let tex = body("red-line", "$cancel(x, stroke: #red)$ and $cancel(y)$");
    assert!(
        tex.contains("\\renewcommand{\\CancelColor}{\\color[HTML]{FF4136}}\\cancel{x}"),
        "{tex}"
    );
    assert!(tex.contains("$\\cancel{y}$"), "{tex}");
}

#[test]
fn a_formula_with_a_short_rest_behind_a_wide_matrix_shrinks_whole() {
    let cell = "\"He\"(A W + B Y) + overline(Q) - 4 overline(R)";
    let tex = body(
        "short-rest",
        &format!("$ Phi = mat({cell}, {cell}, {cell}; 1, 2, 3) prec 0, $"),
    );
    assert!(tex.contains("adjustbox"), "{tex}");
    assert!(!tex.contains("\\\\\n&\\prec"), "{tex}");
}

#[test]
fn a_decimal_comma_is_no_place_to_break() {
    let long = "a b c d(e) + f(x, y) + a[b] + 2x + 3 y z + u v w";
    let tex = body(
        "decimal-comma",
        &format!("$ {long} + 1,5 z + 1000 + x_10 + y_11 + z_12 $"),
    );
    assert!(tex.contains("1,5z") || tex.contains("1, 5z"), "{tex}");
}

#[test]
fn lines_and_marks_around_formulas_inside_maths_print_nothing() {
    let tex = body(
        "decorated",
        "$#underline($a$) + #underline[ab] + #super[2] + #highlight($z$) + #strike($c$)$",
    );
    assert!(
        tex.contains("$a + \\text{\\underline{ab}} + 2 + z + c$"),
        "{tex}"
    );
}

#[test]
fn stretched_signs_have_the_length_that_the_author_gave() {
    let tex = tex(
        "stretched",
        "$ stretch(=, size: #3em)^\"def\" + stretch(->, size: #4em) + stretch(->)^f + stretch(=>, size: #0.9em) $",
    );
    assert!(tex.contains("\\xlongequal{\\hspace{"), "{tex}");
    assert!(tex.contains("[2][]{\\ext@arrow 0099"), "{tex}");
    assert!(
        tex.contains("\\xrightarrow{\\hspace{4.4em}} + \\xrightarrow{f} + \\Rightarrow"),
        "{tex}"
    );
}

#[test]
fn curved_brackets_stay_curved() {
    let tex = tex(
        "curved",
        "$ underparen(a + b + c, n) + overparen(a + b + c + d + e, k) $",
    );
    assert!(
        tex.contains("\\underparen{a + b + c}_n + \\overparen{"),
        "{tex}"
    );
    assert!(tex.contains("\\providecommand{\\underparen}"), "{tex}");
}

#[test]
fn remarks_beside_a_derivation_stay_near() {
    let tex = body(
        "remarks",
        "$ a &= b & \"since\" x > 0 \\ &= c & \"by definition\" $",
    );
    assert!(
        tex.starts_with("\\begin{equation*}\n\\begin{aligned}"),
        "{tex}"
    );
}

#[test]
fn bold_script_letters_and_typewriter_words() {
    let tex = body(
        "bold-script",
        "$bold(scr(A)) + bold(cal(B)) + #text(font: \"DejaVu Sans Mono\")[map] x$",
    );
    assert!(
        tex.contains("\\pmb{\\mathscr{A}} + \\boldsymbol{\\mathcal{B}} + "),
        "{tex}"
    );
    assert!(
        tex.contains("\\mathtt{map}") || tex.contains("\\texttt{map"),
        "{tex}"
    );
}

#[test]
fn a_frame_around_a_formula_in_the_line() {
    let tex = body(
        "small-frame",
        "= One\nSo #box(stroke: 1pt, inset: 4pt)[$y = 2$] holds, #box(fill: yellow)[$z$] too.",
    );
    assert!(
        tex.contains("So $\\fbox{$y = 2$}$ holds, $z$ too."),
        "{tex}"
    );
}

#[test]
fn a_coloured_operator_keeps_its_limits() {
    let tex = body(
        "red-sum",
        "$ #text(red)[$sum$]_i^n a_i + #text(red)[$integral$]_0^1 x $",
    );
    assert!(
        tex.contains("+ \\mathop{\\textcolor[HTML]{FF4136}{\\int}}\\nolimits_0^1"),
        "{tex}"
    );
    assert!(
        tex.contains("\\mathop{\\textcolor[HTML]{FF4136}{\\sum}}_i^n a_i"),
        "{tex}"
    );
}

#[test]
fn a_drawn_square_at_the_end_of_a_formula() {
    let tex = body(
        "drawn-square",
        "$ x in A quad #box(stroke: .5pt, width: 6pt, height: 6pt) $",
    );
    assert!(tex.contains("includegraphics"), "{tex}");
}

#[test]
fn a_grid_of_fractions_with_judgements_is_a_set_of_rules() {
    let tex = body(
        "fraction-rules",
        "#let rule(name, concl, ..prem) = $frac(#prem.pos().join($quad$), #concl) thick #name$\n= One\n\
         #align(center, grid(columns: 2, column-gutter: 3em, row-gutter: 1em,\n\
         rule([(id)], $A => A$, $$), rule([(con)], $A => C$, $A, A => C$) + $#h(0.4em) (A \"not a box\")$,\n\
         rule($(→\"L\")$, $B => C$, $A => A$, $B => C$), rule($(→\"R\")$, $C => B$, $A => B$)))",
    );
    assert_eq!(tex.matches("$\\dfrac{").count(), 4, "{tex}");
    assert!(!tex.contains("tabular"), "{tex}");
}

#[test]
fn no_break_between_the_letters_of_a_quantifier() {
    let tex = body(
        "quantifier",
        "$ x models A -> B + C + D quad <==> quad forall y, z (R x y z \"and\" y models A \"imply\" z models B + C) $",
    );
    assert!(tex.contains("\\forall y, z"), "{tex}");
}

#[test]
fn a_formula_that_nearly_fits_does_not_leave_a_piece_alone() {
    let tex = body(
        "nearly",
        "#set math.equation(numbering: \"(1)\")\n$ u(r) = cases(1/(4 k_1) (r_0^2 - r^2) + 1/(4 k_2) (1 - r_0^2) + (alpha r_0)/2 & quad r < r_0, 1/(4 k_2) (1 - r^2) & quad r > r_0) $",
    );
    assert!(!tex.contains("\\begin{split}"), "{tex}");
}

#[test]
fn fractions_in_a_table_do_not_touch() {
    let tex = body(
        "table-fractions",
        "= One\n#align(center, table(columns: 2, [Rule], [Name], $(A tack B)/(A tack C)$, [cut], $a/b$, [weak]))",
    );
    assert_eq!(tex.matches("\\roomy{$\\frac{").count(), 2, "{tex}");
}

#[test]
fn indices_one_after_the_other_stay_so() {
    let tex = body(
        "staggered",
        "#let tensor(T, ..i) = { $#T$; for (p, x) in i.pos() { if p == \"u\" { $attach(zws, t: #x)$ } else { $attach(zws, b: #x)$ } } }\n\
         = One\n$ tensor(G, #(\"d\", $mu$), #(\"u\", $nu$)) + R^mu\"\"_nu + S_a^b $",
    );
    assert!(
        tex.contains("G_\\mu{}^\\nu + R^\\mu{}_\\nu + S_a^b"),
        "{tex}"
    );
}

#[test]
fn a_formula_far_too_long_breaks_rather_than_shrinks() {
    let tex = body(
        "far-too-long",
        "#set math.equation(numbering: \"(1)\")\n$ u(t, x) = (p_t * u_0)(x) + integral_0^t integral_(RR^d) p_(t-s)(x - y) u(s, y) thin delta W(s, y) quad \"a.s.\" $",
    );
    assert!(
        tex.contains("\\begin{split}") && !tex.contains("adjustbox"),
        "{tex}"
    );
}

#[test]
fn formulas_of_their_own_start_together() {
    let tex = body(
        "own-formulas",
        "#set math.equation(numbering: \"(1)\")\n$ E{V/rho (Y - m) | x} = E(Y - m | x), quad E{(1 - V/rho)(tilde(Y) - overline(m)) | x} = 0. $",
    );
    assert!(tex.contains("& E") && !tex.contains("&\\quad"), "{tex}");
}

#[test]
fn breaks_stand_before_terms_and_outside_brackets() {
    let tex = body(
        "breaks-terms",
        "$ b_(i t) = beta_0 + beta_1 v_(i t) + beta_2 v_(i t) times n_i + beta_3 v_(i t) times \"feedback\"_i + u_i + u_(g(i)) + epsilon_(i t) $",
    );
    assert!(
        tex.contains("\\\\") && !tex.contains("&\\quad \\times"),
        "{tex}"
    );
}

#[test]
fn a_condition_does_not_line_up_as_a_statement() {
    let tex = body(
        "condition",
        "$ integral_Omega abs(nabla u)^2 dif x >= (n - 2)^2/4 integral_Omega u^2/abs(x)^2 dif x + integral_Omega abs(u)^2 dif x, quad forall u in H_0^1 (Omega). $",
    );
    assert!(tex.contains("\\forall u \\in H"), "{tex}");
}

#[test]
fn nabla_and_its_dot_stay_together() {
    let tex = body(
        "nabla-dot",
        "$ integral_(cal(C)_g) (bold(z) - bold(mu)_i)^top bold(h)_g (bold(z)) phi(bold(z)) dif bold(z) = integral_(cal(C)_g) nabla dot bold(h)_g (bold(z)) phi(bold(z) - bold(mu)_i) dif bold(z) + a_1 $\n\nA star$\"\"^*$ here.",
    );
    assert!(!tex.contains("\\nabla \\\\"), "{tex}");
    assert!(!tex.contains("star${}"), "{tex}");
}

#[test]
fn a_centred_word_in_a_box_does_not_split_the_sentence() {
    let tex = body(
        "centred-word",
        "= One\nThe column #box(width: 20pt, stack(dir: ttb, spacing: 3pt, [top], align(center)[low])) stands in the line.",
    );
    assert!(!tex.contains("{center}"), "{tex}");
}

#[test]
fn drawings_keep_their_width_beside_small_letters() {
    let tex = journal(
        "drawings-small-text",
        "acm-sigconf",
        "#set page(width: 16cm)\n#set math.equation(numbering: \"(1)\")\n= One\n\
         #let d = box(width: 3.2cm, height: 1cm, { place(line(start: (0pt, 0pt), end: (3.2cm, 1cm))); place(circle(radius: 4mm)) })\n\
         $ #d wide <--> wide #d $",
    );
    assert!(tex.contains("width=0.3"), "{tex}");
    assert!(tex.contains("\\begin{split}"), "{tex}");
}

#[test]
fn a_larger_and_a_smaller_triangle_are_both_signs() {
    let tex = body(
        "two-triangles",
        "Let $triangle.r$ and $triangle.r.small A -> A$ and $x triangle.l y$, $triangle.l.small z$.",
    );
    assert!(tex.contains("\\rhd"), "{tex}");
    assert!(tex.contains("$\\triangleright A \\to A$"), "{tex}");
    assert!(
        tex.contains("\\lhd") && tex.contains("\\triangleleft"),
        "{tex}"
    );
    assert!(!tex.contains("includegraphics"), "{tex}");
}

#[test]
fn dots_in_small_fractions_are_small() {
    let tex = body(
        "small-dots",
        "$ x = 1/(b - 1/(c - 1/(d - dots.down))), quad mat(1, dots.h; dots.v, dots.down) $",
    );
    assert!(tex.contains("\\scalebox{0.5}{$\\ddots$}"), "{tex}");
    assert!(tex.contains("\\vdots & \\ddots"), "{tex}");
}

#[test]
fn long_brackets_break_with_a_fixed_size() {
    let tex = journal(
        "tall-break",
        "ieee",
        "$ Omega = 1/(-2 V) { 5/6912 (V_1/V_2)^4 (77 + 188 alpha^2) - 1/384 (V_3^2 V_4)/V_5^3 (51 + 100 alpha^2) + 1/7 W }, $\n",
    );
    assert!(!tex.contains("adjustbox"), "{tex}");
    assert!(
        tex.contains("\\Biggl\\{") && tex.contains("\\Biggr\\}"),
        "{tex}"
    );
    // The inner ones stay as they are.
    assert!(tex.contains("\\left( \\frac{V_1}{V_2} \\right)^4"), "{tex}");
}

#[test]
fn a_bar_in_broken_brackets_has_their_size() {
    let tex = journal(
        "tall-bar",
        "ieee",
        "$ cal(P)_n = lr({ p_(F, sigma) mid(|) F = sum_(j >= 1) w_j delta_(theta_j), abs(theta_j) <= R_n \"for\" j <= H_n, sum_(j > H_n) w_j <= epsilon_n, sigma in [a_n, b_n] }) $\n",
    );
    assert!(!tex.contains("adjustbox"), "{tex}");
    assert!(
        !tex.contains("\\middle") && !tex.contains("\\left"),
        "{tex}"
    );
    assert!(tex.matches("gl\\{").count() == 1, "{tex}");
    assert!(tex.matches("gm|").count() == 1, "{tex}");
}

#[test]
fn an_operator_after_brackets_may_start_a_line() {
    let tex = journal(
        "before-log",
        "ieee",
        "$ (T_1, dots, T_m) = limits(\"arg min\")_(T_1 < dots < T_m) sum_(j=1)^(m+1) (T_j - T_(j-1)) log det(1/(T_j - T_(j-1)) sum_(t = T_(j-1) + 1)^(T_j) g_t g'_t) . $\n",
    );
    assert!(tex.contains("(T_j - T_{j-1}) \\\\\n"), "{tex}");
    assert!(tex.contains("\\log \\det"), "{tex}");
}

#[test]
fn a_word_between_wide_spaces_goes_with_what_follows() {
    let tex = journal(
        "for-goes-on",
        "ieee",
        "$ \"Nu\"/\"Nu\"_0 = 1 + 4.9 (delta/D)^(0.85) (\"Re\"/10^4)^(-0.04) + a_1 + b_1 quad \"for\" quad 0.1 <= delta <= 0.3. $\n",
    );
    assert!(!tex.contains("\\text{for} \\\\"), "{tex}");
    assert!(tex.contains("\\text{for} \\quad"), "{tex}");
}

#[test]
fn remarks_beside_wide_formulas_go_below() {
    let tex = journal(
        "remarks-below",
        "ieee",
        "$ q_theta (v) v - alpha_theta p_theta (v) - c_theta t_theta (v) &>= q_(theta') (v') v - alpha_theta p_(theta') (v') && quad \"for all\" (v, theta), (v', theta'), \\\n\
         q_theta (v) v &>= 0 && quad \"for all\" (v, theta). $\n",
    );
    assert!(!tex.contains("adjustbox"), "{tex}");
    assert!(tex.contains("\\\\\n&\\quad \\text{for all }"), "{tex}");
    assert!(tex.contains("&\\geq 0 \\quad \\text{for all }"), "{tex}");
}

#[test]
fn premises_without_room_stand_on_two_lines() {
    let tex = journal(
        "premises",
        "ieee",
        "#let rule(name, a, b) = math.display(math.frac(a, b)) + $thick #smallcaps(name)$\n\
         #align(center, rule(\"Handle\", $Gamma tack.r c : A quad Gamma, x : A tack.r c_r : B times C times D quad [Gamma, x : A_i, k : A_i -> B times C tack.r c_i : B times C]_(i in I)$, $Gamma tack.r h(c) : B$))\n",
    );
    assert!(tex.contains("\\dfrac{\\begin{array}{@{}c@{}}"), "{tex}");
    assert!(tex.contains("\\\\\n{}["), "{tex}");
}

#[test]
fn long_numbers_keep_their_room() {
    let tex = journal(
        "long-number",
        "ieee",
        "#set math.equation(numbering: \"(1.1.1)\")\n#set heading(numbering: \"1.\")\n= One\n\
         $ P = (a + b + c + d + e + f + g + h + k + l + m + n + p + q + r + s + t + u + v + w + x + y + z)/(1 + 2 + 3 + 4 + 5) $\n",
    );
    let share = tex.split("max width=0.").nth(1).map(|t| &t[..2]);
    assert!(share.is_none_or(|s| s <= "88"), "{tex}");
}

#[test]
fn unpaired_brackets_leave_bars_and_words_as_they_stand() {
    let tex = body(
        "unpaired",
        "$G = chevron.l a, b mid(|) a^2 = b^3 chevron.r$ and $bracket.l.stroked \"skip\" bracket.r.stroked = \"id\"$ and $x \"for all\" y$",
    );
    assert!(tex.contains("\\langle a, b \\mid a^2"), "{tex}");
    assert!(
        tex.contains("\\llbracket \\mathrm{skip} \\rrbracket"),
        "{tex}"
    );
    assert!(tex.contains("x \\text{ for all } y"), "{tex}");
}

#[test]
fn a_long_left_side_does_not_push_the_lines_out() {
    let tex = journal(
        "pushed",
        "ieee",
        "#set math.equation(numbering: \"(1)\")\n$ X = X' union.plus X'', f'''(x) = lim_(h -> 0) (f''(x + h) - f''(x))/h, f^((n))_(a b) (0, 1) = n! a_n $\n",
    );
    assert!(tex.contains("\\\\\n& f_{ab}^{(n)}(0, 1) = n!"), "{tex}");
}

#[test]
fn a_row_that_just_fits_by_estimate_stays_in_the_column() {
    let tex = journal(
        "just-fits",
        "prl",
        "$ overline(Z) &prop integral product_(a=1)^q dif x_a thin exp{ - (beta p J N) / 2 sum_a x_a^2 } sum_({s}) e^(-beta cal(H)_0 + beta p J sum_a x_a N_a) \\\n\
         &= integral product_(a=1)^q dif x_a thin e^(-beta N f(bold(x))) , $\n",
    );
    assert!(
        tex.contains("\\adjustbox{max width=\\columnwidth}"),
        "{tex}"
    );
}

#[test]
fn breaks_stay_out_of_brackets_within_brackets() {
    let tex = journal(
        "deep",
        "ieee",
        "$ 0 = 2 (x^T + epsilon dot(x)^T) P ((A + B K) x + A_d x(t - h(t)) - B psi - dot(x) + A_1 x(t, r) + C) , $\n",
    );
    assert!(
        tex.contains("x(t - h(t))") && tex.contains("x(t, r)"),
        "{tex}"
    );
    assert!(tex.contains("\\\\\n"), "{tex}");
    let tex = journal(
        "where",
        "ieee",
        "$ abs({i in U mid(|) i < r}) <= k, quad \"where\" quad r = 1 + max({1, dots, ell} without U) + min(a_1, a_2). $\n",
    );
    assert!(tex.contains("\\\\\n& \\text{where} \\quad r = 1"), "{tex}");
}

#[test]
fn a_left_side_is_not_left_behind() {
    let tex = journal(
        "stranded",
        "ieee",
        "#set math.equation(numbering: \"(1)\")\n$ rho_(A B) = sum_(i, j) sqrt(p_i p_j) thin |i chevron.r chevron.l j| times.o |i chevron.r chevron.l j|, quad S(rho) = - tr(rho log_2 rho), quad F(rho, sigma) = (tr sqrt(sqrt(rho) sigma sqrt(rho)))^2 $\n",
    );
    assert!(tex.contains("\\\\\nS(\\rho) &= "), "{tex}");
}

#[test]
fn signs_that_stand_like_letters_are_in_braces() {
    let tex = body(
        "ordinary",
        "Let $(M, <=, dot, 1)$ and $Gamma tack.r !_n A$ and $n! <= m!$ and $a = b$.",
    );
    assert!(tex.contains("(M, {\\leq}, "), "{tex}");
    assert!(tex.contains("\\vdash {!}_n A"), "{tex}");
    assert!(tex.contains("n! \\leq m!"), "{tex}");
}

#[test]
fn short_lists_in_scripts_have_the_face_of_words() {
    let tex = body(
        "listed",
        "$t_\"d,min\" + R_\"DS,on\" + V_\"in\"$ and $p \" < .001\"$",
    );
    assert!(tex.contains("t_{\\mathrm{d,min}}"), "{tex}");
    assert!(tex.contains("p < .001"), "{tex}");
}

#[test]
fn rows_with_remarks_and_numbers_keep_them_near() {
    let tex = body(
        "alignat",
        &format!(
            "{PER_ROW}#show: rows.with(\"(1a)\")\n\
             $ a &= b && quad \"in\" Omega #<first> \\ c &= d && quad \"on\" S #<second> $ <both>"
        ),
    );
    assert!(tex.contains("\\begin{alignat}{2}\n"), "{tex}");
    assert!(tex.contains("\\end{alignat}"), "{tex}");
    assert!(!tex.contains("newenvironment{alignat}"), "{tex}");
}

#[test]
fn a_sentence_goes_on_below_a_formula() {
    let tex = body(
        "goes-on",
        "#set par(first-line-indent: 1em)\nThe ratio is\n\n$ r = a/b $\n\nwith a small error.\n\n\
         $ s = 1 $\n\nThen it ends.\n",
    );
    assert!(tex.contains("\\end{equation*}\nwith a small"), "{tex}");
    assert!(tex.contains("\\end{equation*}\n\nThen it"), "{tex}");
}

#[test]
fn a_rule_that_is_a_little_too_wide_keeps_its_form() {
    let rule = |premises: &str| {
        journal(
            "little-wide",
            "ieee",
            &format!("The rule is\n\n$display(frac(Gamma tack.r e_1 : tau quad {premises}, Gamma tack.r e : tau))$\n"),
        )
    };
    let long = "Gamma tack.r e_2 : tau -> tau' quad Delta tack.r e_3 : tau' times tau''";
    let little = rule(&format!(
        "{long} quad Delta tack.r e_4 : tau quad rho in.not S_1 union S union S"
    ));
    assert!(!little.contains("{array}"), "{little}");
    let much = rule(&format!("{long} quad {long}"));
    assert!(much.contains("\\begin{array}"), "{much}");
}

#[test]
fn a_long_left_side_that_ends_with_its_relation_stands_alone() {
    let tex = journal(
        "relation-left",
        "ieee",
        "#set math.equation(numbering: \"(1)\")\n$ integral_(C_g) (z - mu_i)^top h_g (z) phi.alt(z - mu_i) thin d z = & integral_(C_g) nabla dot h_g (z) phi.alt(z - mu_i) thin d z \\\n & - integral.cont_(partial C_g) h_g (z)^top n thin phi.alt(z - mu_i) thin d S, $\n",
    );
    assert!(
        tex.contains("&\\quad = {} \\int") || tex.contains("&\\quad ={} \\int"),
        "{tex}"
    );
    assert_eq!(tex.matches("\\phi(z - \\mu_i)").count(), 3, "{tex}");
}

#[test]
fn bars_with_room_around_them_separate() {
    let tex = body(
        "bars",
        "$A ::= p | bot | A and B$\n\n\
         $chevron.l g_1, dots, g_k | p_i g_i + h = 0 chevron.r$\n\n\
         $chevron.l psi | phi chevron.r$",
    );
    for needle in [
        "p \\mid \\bot \\mid A \\wedge B",
        "g_k \\mid p_i g_i + h = 0 \\rangle",
        "\\langle \\psi | \\varphi \\rangle",
    ] {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
}

#[test]
fn a_sum_in_two_tall_brackets_breaks_before_it_shrinks() {
    let tex = journal(
        "two-tall",
        "prl",
        "$ M = [ 1/(3 n - m) sum_(i=1)^n ( ((N_i^\"exp\" - N_i^\"mod\")/sigma)^2 + ((C_i^\"exp\" - C_i^\"mod\")/sigma)^2 + ((S_i^\"exp\" - S_i^\"mod\")/sigma)^2 ) ]^(1/2) $",
    );
    assert!(!tex.contains("adjustbox{max"), "{tex}");
    assert!(
        tex.contains("\\Biggl[") && tex.contains("\\Biggr)"),
        "{tex}"
    );
    assert!(tex.contains("&\\quad + \\left("), "{tex}");
}

#[test]
fn a_product_a_little_too_wide_stays_in_one_piece() {
    let tex = journal(
        "product",
        "acm-sigconf",
        "$ h(tau) = 2^(2/3) (g_s M alpha')^2 epsilon^(-8/3) integral_tau^infinity dif x thin (x coth x - 1)/(sinh^2 x) (sinh 2 x - 2 x)^(1/3) $",
    );
    assert!(!tex.contains("&\\quad ("), "{tex}");
}

#[test]
fn quantities_in_formulas_keep_the_space_that_the_page_shows() {
    let set = "#let U = $upright(\"mm\")$\n#let V = $upright(W)\\/upright(m)^2$\n#let S = $degree\"C\"$\n";
    for (source, printed) in [
        // As packages write them: a box with a number, a space and a formula.
        ("#box[1.6~#U]", "1.6~\\mathrm{mm}"),
        ("#box[1.6 #U]", "1.6 \\,\\mathrm{mm}"),
        ("#box[1.6#sym.space.thin#U]", "1.6\\, \\mathrm{mm}"),
        (
            "#box[1.6#sym.space.nobreak.narrow#U]",
            "1.6\\, \\mathrm{mm}",
        ),
        ("#box[3~#V]", "3~\\mathrm{W}/\\mathrm{m}^2"),
        ("#box[4--5~#U]", "\\text{4--5}~\\mathrm{mm}"),
        ("#box[#box[1.6]~#U]", "1.6~\\mathrm{mm}"),
        ("#box[45~#S]", "45~{}^\\circ\\mathrm{C}"),
        ("#box[~#U]", "~\\mathrm{mm}"),
        ("#[1.6~#U]", "1.6~\\mathrm{mm}"),
        ("#[4 to 5 #U]", "$4 to 5 $\\mathrm{mm}"),
        ("\"4 to 5\" #U", "$4 to 5 $\\mathrm{mm}"),
        ("#[about 5 #U] + b", "\\text{about 5 } \\mathrm{mm} + b"),
        ("1.6 \"mm\"", "1.6 \\,\\mathrm{mm}"),
        ("1.6 thin upright(\"mm\")", "1.6 \\,\\mathrm{mm}"),
        ("2 \"mm\" b", "2 \\,\\mathrm{mm} \\ b"),
        ("(5 plus.minus 1) \"mm\"", "(5 \\pm 1) \\ \\mathrm{mm}"),
        ("(5 plus.minus 1)\"mm\"", "(5 \\pm 1)\\mathrm{mm}"),
        ("2 \"mm\" |x|", "2 \\,\\mathrm{mm} \\ |x|"),
        // Signs in scripts and bars between two things stay even.
        ("x_(5 \"mm\" = b)", "x_{5 \\,\\mathrm{mm}=b}"),
        ("x_(\"mm\" | b)", "x_{\\mathrm{mm}|b}"),
        (
            "x^(chevron.l \"fs\" | b chevron.r)",
            "x^{\\langle\\mathrm{fs}|b\\rangle}",
        ),
        // No space on the page.
        ("#box[1.6#U]", "1.6\\mathrm{mm}"),
        ("1.6\"mm\"", "1.6\\mathrm{mm}"),
        ("\"4 to 5\"#U", "$4 to 5$\\mathrm{mm}"),
        ("#box[45#S]", "45{}^\\circ\\mathrm{C}"),
        ("#box[45#$degree$]", "45{}^\\circ"),
        ("#box[5#$%$]", "5\\%"),
        ("5%", "5\\%"),
        ("45 degree", "45^\\circ"),
        ("3 \"mm\"^2", "3 \\mathrm{mm}^2"),
    ] {
        let tex = body("quantities", &format!("{set}$a = {source}$"));
        let whole = tex.split("$a =").nth(1).unwrap_or_default();
        let whole = whole.trim_start().trim_end().trim_end_matches('$');
        assert_eq!(whole, printed, "{source}");
    }
}

#[test]
fn references_in_headings_survive_the_capitals_of_the_class() {
    let bib = "#bibliography(bytes(\"@article{alpha, author={Moreau, Alice}, title={On widgets}, journal={J. Widgets}, year={2001}}\"))";
    let source = format!(
        "#set heading(numbering: \"1.1\")\n#set math.equation(numbering: \"(1)\")\n= Zero <zero>\n$ a = b $ <eq-main>\n= Proof of @eq-main and @zero\nText.\n= After #cite(<alpha>, form: \"prose\")\nText.\n{bib}"
    );
    for (class, prose) in [("acm-sigconf", true), ("prl", true), ("ams", false)] {
        let tex = journal("capitals", class, &source);
        let line = |word: &str| {
            let found = tex
                .lines()
                .find(|l| l.contains(word) && l.contains("section"));
            found.unwrap_or_default().to_string()
        };
        // LaTeX changes the case of a label here, except in `\ref` and `\cite`.
        let proof = line("Proof of");
        assert!(proof.contains("(\\ref{eq-main})"), "{class}: {proof}");
        assert!(proof.contains("\\ref{zero}"), "{class}: {proof}");
        let after = line("After");
        assert!(!after.contains("\\citet"), "{class}: {after}");
        assert_eq!(tex.contains("{\\citet{alpha}}"), prose, "{class}: {tex}");
    }
    // TeX's own way to capitals changes every label.
    let tex = journal("capitals", "mnras", &source);
    assert!(tex.contains("{\\eqref{eq-main}}"), "{tex}");
    let tex = journal("capitals", "ieee", &source);
    assert!(tex.contains("\\eqref{eq-main} and"), "{tex}");
}

#[test]
fn algorithms_keep_the_numbers_that_the_page_shows() {
    let one = |caption: &str, label: &str| {
        format!(
            "#figure(kind: \"algorithm\", supplement: [Algorithm], caption: [{caption}], block(stroke: 0.5pt)[\n+ *for* $i = 1$ *to* $n$ *do*\n  + $x <- x + i$\n+ *return* $x$\n]) {label}\n"
        )
    };
    let two = format!(
        "= One\nText.\n{}\nText.\n{}\nSee @b.",
        one("Sum", ""),
        one("More", "<b>")
    );
    let of = |setup: &str| journal("algorithm-numbers", "ieee", &format!("{setup}\n{two}"));
    let tex = of("#set figure(numbering: n => \"3.\" + str(n))");
    assert!(
        tex.contains("\\renewcommand{\\thealgorithm}{3.\\arabic{algorithm}}"),
        "{tex}"
    );
    let tex = of("#counter(figure.where(kind: \"algorithm\")).update(3)");
    assert!(
        tex.contains("\\setcounter{algorithm}{3}\n\\begin{algorithm}"),
        "{tex}"
    );
    let tex = of("#show figure.where(kind: \"algorithm\"): set figure(numbering: \"A\")");
    assert!(
        tex.contains("\\renewcommand{\\thealgorithm}{\\Alph{algorithm}}"),
        "{tex}"
    );
    assert!(!of("").contains("thealgorithm"));
}

#[test]
fn the_language_is_that_of_most_of_the_text() {
    let table = "#figure(table(columns: 2, [a], [b], [1], [2]), caption: [Values])\n";
    let words = "This is a study of the words that one language takes from another. ".repeat(4);
    let tex = body(
        "language-word",
        &format!(
            "#let ja(s) = text(lang: \"ja\", s)\n= One\n{words} The word #ja[ケーキ].\n{table}"
        ),
    );
    assert!(!tex.contains("表"), "{tex}");
    let tex = journal(
        "language-abstract",
        "lncs",
        &format!(
            "#text(lang: \"en\")[Loans.]\n#set text(lang: \"de\")\n= Eins\n{}\n{table}",
            "Dies ist eine Untersuchung der entlehnten Wörter. ".repeat(6)
        ),
    );
    assert!(tex.contains("ngerman"), "{tex}");
}

#[test]
fn a_typed_table_number_is_that_of_the_typed_table() {
    let typed = "#align(center)[\nTable 1: Stock\n\n#table(columns: 2, [a], [b], [1], [2])\n]\n";
    let auto = "#figure(table(columns: 2, [c], [d], [3], [4]), caption: [Decay]) <b>\n";
    for (name, source) in [
        (
            "typed-first",
            format!("= One\nTable 1 lists it.\n\n{typed}\nText.\n\n{auto}\nSee @b."),
        ),
        (
            "typed-last",
            format!("= One\nTable 1 lists it.\n\n{auto}\nText.\n\n{typed}\nSee @b."),
        ),
    ] {
        let tex = body(name, &source);
        assert!(
            tex.contains("Table~\\ref{tab-1} lists it."),
            "{name}: {tex}"
        );
        assert!(
            tex.contains("\\caption{Stock}\n\\label{tab-1}"),
            "{name}: {tex}"
        );
    }
}

#[test]
fn a_class_that_drops_the_third_level_gets_it_back() {
    let tex = journal(
        "third-level",
        "worlddev",
        "= Zero\nText.\n\n= One\n== Two\n=== Three\nText.",
    );
    assert!(tex.contains("\\renewcommand{\\subsubsection}"), "{tex}");
    let tex = journal(
        "third-level",
        "worlddev",
        "= Zero\nText.\n\n= One\n== Two\nText.",
    );
    assert!(!tex.contains("\\renewcommand{\\subsubsection}"), "{tex}");
}

#[test]
fn struck_out_signs_keep_their_room() {
    for (source, printed) in [
        ("a cancel(=) b", "a \\mathrel{\\cancel{=}} b"),
        ("a cancel(+) b", "a \\mathbin{\\cancel{+}} b"),
        ("(cancel(-) a)", "(\\cancel{-} a)"),
        ("a cancel(+ b) c", "a \\cancel{+b} c"),
    ] {
        let tex = body("struck", &format!("QQ ${source}$ QQ"));
        assert!(tex.contains(&format!("${printed}$")), "{source}: {tex}");
    }
}

/// The text after `mark` up to the next empty line.
fn passage<'a>(tex: &'a str, mark: &str) -> &'a str {
    let rest = tex
        .split_once(mark)
        .unwrap_or_else(|| panic!("no {mark}\n{tex}"));
    rest.1.trim_start().split("\n\n").next().unwrap()
}

#[test]
fn names_stay_with_rules_that_bring_their_line() {
    let tex = tex(
        "named-rules",
        r#"= One
#let above(n, p, c) = box(stack(dir: ttb, spacing: 6pt, smallcaps(n), $display(#p / #c)$))
#let beside(n, p, c) = box(grid(columns: 2, column-gutter: 5pt, align: horizon, $display(#p / #c)$, smallcaps(n)))
R1 begins. #above("Var", $Gamma(x) = tau$, $Gamma tack x : tau$) #above("App", $Gamma tack f : A$, $Gamma tack f e : B$)

R2 begins. #align(center)[#beside("Sub", $Gamma tack e : A quad A <: B$, $Gamma tack e : B$)#h(2em)#beside("Nil", $Gamma tack n : N$, $Gamma tack [] : L$)]

R3 begins. The share #above("Mean", $a$, $b$) is a number.
"#,
    );
    // Each name comes right before its own line.
    let row = passage(&tex, "R1 begins.");
    let var = row.find("\\textsc{Var}").unwrap();
    let app = row.find("\\textsc{App}").unwrap();
    let first = row.find("\\vdash x").unwrap();
    assert!(var < first && first < app, "{row}");
    assert!(row.matches("\\begin{array}").count() >= 2, "{row}");
    let row = passage(&tex, "R2 begins.\n\n");
    let sub = row.find("\\textsc{Sub}").unwrap_or_else(|| panic!("{tex}"));
    let nil = row.find("\\textsc{Nil}").unwrap();
    assert!(row.find("< :").unwrap() < sub && sub < nil, "{row}");
    assert!(row.matches("\\dfrac").count() == 2, "{row}");
}

#[test]
fn coloured_words_keep_the_space_around_them() {
    let tex = tex(
        "coloured",
        r#"#let kw(x) = math.op(text(fill: blue, x))
QQ $kw("eat") rho$ QQ and QQ $x kw("in") y$ QQ
"#,
    );
    assert!(tex.contains("{\\operatorname{eat}} \\, \\rho$"), "{tex}");
    assert!(tex.contains("$x \\, \\textcolor"), "{tex}");
    assert!(tex.contains("{\\operatorname{in}} \\, y$"), "{tex}");
}

#[test]
fn lines_numbered_by_hand_keep_the_letter_of_their_appendix() {
    let tex = tex(
        "appendix-lines",
        r#"#set math.equation(numbering: "(1)")
#set heading(numbering: "1")
#show math.equation.where(block: true): it => {
  if it.body.has("children") and it.body.children.any(c => c.func() == linebreak) {
    let n = counter(math.equation).get().first()
    grid(columns: (1fr, auto), row-gutter: 1em,
      $a = b$, [(#n;a)], $c = d$, [(#n;b)])
  } else { it }
}
= One
$ x = y $
#counter(heading).update(0)
#counter(math.equation).update(0)
#set heading(numbering: "A", supplement: [Appendix])
#set math.equation(numbering: n => numbering("(A1)", counter(heading).get().first(), n))
= More
$ z = y $ <z>
$ a &= b \ c &= d $ <two>
By @two and @z.
"#,
    );
    assert!(tex.contains("\\begin{subequations}\\label{two}"), "{tex}");
    assert!(!tex.contains("\\counterwithout"), "{tex}");
}

#[test]
fn lines_with_the_bare_count_keep_it_and_the_label_has_the_letter() {
    let tex = tex(
        "bare-count",
        r#"#set math.equation(numbering: "(1)")
#show math.equation.where(block: true): it => {
  if not it.body.has("children") { return it }
  let lines = ((),)
  for c in it.body.children {
    if c.func() == linebreak { lines.push(()) } else { lines.last().push(c) }
  }
  if lines.len() < 2 { return it }
  let n = counter(math.equation).get().first()
  grid(columns: (1fr, auto), row-gutter: .9em, ..lines.enumerate(start: 1).map(((i, l)) =>
    (math.equation(block: false, math.display(l.join())), [(#n#numbering("a", i))])).flatten())
}
#set heading(numbering: "1")
= One
$ a = b $
#counter(heading).update(0)
#counter(math.equation).update(0)
#set heading(numbering: "A", supplement: [Appendix])
#set math.equation(numbering: (..n) => numbering("(A1)", counter(heading).get().first(), ..n))
= Proof
$ c = d $ <one>
$ e = f \
  g = h $ <two>
From @two and @one."#,
    );
    let at = tex.find("\\begin{subequations}\\label{two}\n\\renewcommand{\\theequation}{\\arabic{parentequation}\\alph{equation}}");
    assert!(at.is_some(), "{tex}");
    assert!(
        !tex.contains("\\tag") && !tex.contains("counterwithout"),
        "{tex}"
    );
}

#[test]
fn a_word_keeps_its_space_before_a_sign_that_joins_nothing() {
    // TeX leaves no gap around a sign without something on both sides.
    check(
        "lone-signs",
        &[
            (
                "ell in S \"and\" star in.not S",
                "\\ell \\in S \\text{ and } \\star \\notin S",
            ),
            ("x \"or\" star", "x \\text{ or } \\star"),
            ("f \"with\" dot, g", "f \\text{ with } \\cdot, g"),
            ("x \"or\"star", "x \\text{ or} \\star"),
            // Between two things TeX makes the gap.
            ("x \"and\" star y", "x \\text{ and} \\star y"),
        ],
    );
}

/// `equate` sets the number into the formula and takes half an em back.
#[test]
fn a_number_in_the_formula_with_space_after_it() {
    let source = "#set math.equation(numbering: \"(1)\")\n\
        #show math.equation.where(block: true): it => if it.has(\"label\") and it.label == <own> { it } else [\n\
        #math.equation(block: true, numbering: _ => none, it.body + h(2cm) + box(width: 1cm, align(right, \"(1)\")) + h(-0.5em))<own>]\n\
        $ x = y + 1 $ <ox>\nSee @ox.";
    let tex = body("equate", source);
    for needle in ["\\begin{equation}\\label{ox}", "\\eqref{ox}"] {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
}
