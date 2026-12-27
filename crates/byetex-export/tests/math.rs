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
            ("\"KL\"(p || q)", "\\mathrm{KL}(p \\parallel q)"),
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
            ("5 \"kg\"", "5 \\text{ kg}"),
            ("#[some *bold* words]", "\\text{some \\textbf{bold} words}"),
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
        "$x$ & $\\displaystyle \\frac{a}{b}$",
        "Of $\\alpha$ and $\\displaystyle \\beta$",
        "\\footnote{See $y$.}",
        "\\textbf{Bold $\\boldsymbol{z}$}",
        "\\end{equation*}\n\nNew",
    ] {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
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
