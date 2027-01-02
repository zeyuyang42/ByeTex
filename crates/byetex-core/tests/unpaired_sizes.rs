//! `\bigl(` needs no `\bigr)` in LaTeX. To the parser it is half of a pair, and
//! one alone took the sections and formulas around it with it.

use byetex_core::{convert, ConvertOptions};

fn body(text: &str) -> String {
    let tex = format!("\\documentclass{{article}}\n\\begin{{document}}\n{text}\n\\end{{document}}");
    let out = convert(&tex, &ConvertOptions::default()).typst;
    out[out.find("= One").unwrap_or(0)..].trim().to_string()
}

#[test]
fn one_side_alone_does_no_harm() {
    for (tex, typst) in [
        (r"\bigl(x)+ y", "(x)+ y"),
        (r"(x\Bigr)+ y", "(x)+ y"),
        (r"\smash{\bigl\{a}b\bigr\}", r"\{a b\}"),
        (r"\biggl[a &= b \biggr]", "[a &= b]"),
        (r"\bigl(a\bigr)", "(a)"),
        (r"\bigl.a\bigr|", "a|"),
    ] {
        let out = body(&format!(
            "\\section{{One}}\nText $a$.\n\\begin{{align*}}\n {tex}\n\\end{{align*}}\nMore.\n\\section{{Two}}"
        ));
        assert!(out.starts_with("= One"), "{tex}: {out}");
        assert!(out.ends_with("= Two"), "{tex}: {out}");
        assert!(!out.contains("begin"), "{tex}: {out}");
        let formula = out.split("$ ").nth(1).and_then(|f| f.split(" $").next());
        let formula = formula.unwrap_or_default().replace([' ', '\n'], "");
        assert_eq!(formula, typst.replace(' ', ""), "{tex}: {out}");
    }
}

#[test]
fn code_keeps_it() {
    let out = body("\\section{One}\n\\begin{verbatim}\n\\bigl(x\n\\end{verbatim}\n\\verb|\\bigr)|");
    assert!(out.contains(r#"#raw("\\bigl(x""#), "{out}");
    assert!(out.contains(r"\bigr)"), "{out}");
}

#[test]
fn a_pair_can_be_in_a_macro() {
    let out = body(
        "\\newcommand{\\br}[1]{\\left[#1\\right]}\n\\section{One}\n\\begin{align*}\n\
         a &= \\br{b\\right.\\\\ &\\left. + c} + \\left(\\begin{array}{cc} d & e \\\\ f & g \\end{array}\\right)\n\
         \\end{align*}\n\\section{Two}",
    );
    assert!(out.starts_with("= One") && out.ends_with("= Two"), "{out}");
    assert!(!out.contains("begin") && !out.contains("\\br"), "{out}");
    assert!(out.contains("[b") && out.contains("+ c]"), "{out}");
    assert!(out.contains("mat("), "{out}");
}

#[test]
fn two_formulas_can_touch() {
    let out = body(
        "\\section{One}\nocc$_{0}$$\\uparrow$ x\\$ $$y$$ z $$a$$\n\\begin{table}\n\\begin{tabular}{l} q \\\\ \\end{tabular}\n\
         \\end{table}\n\\section{Two}",
    );
    assert!(out.contains("$\"\"_(0)$$arrow.t$ x\\$"), "{out}");
    assert!(out.contains("$ y $") && out.contains("$ a $"), "{out}");
    assert!(out.contains("table(") && out.ends_with("= Two"), "{out}");
}

#[test]
fn a_range_of_references() {
    let out = body(
        "\\section{One}\\label{s:a_b}\nUnder \\crefrange{s:a_b}{s:c_d}, \\Crefrange*{s:a_b} {s:c_d}.\n\
         \\verb|\\crefrange{a}{b}|\n\\section{Two}\\label{s:c_d}\n",
    );
    assert!(
        out.contains("Under @s:a_b to @s:c_d[], @s:a_b to @s:c_d[]."),
        "{out}"
    );
    assert!(out.contains("crefrange{a}{b}"), "{out}");
}

#[test]
fn what_is_a_pair_stays_as_it_is() {
    let out = body(
        "\\def\\l{\\left(}\\def\\r{\\right)}\n\\section{One}\n$\\exp\\l d\\r$\n\\begin{align*}\n\
         \\bigl[\\begin{smallmatrix}a & b\\\\0&0\\end{smallmatrix}\\bigr],&c=1\n\\end{align*}",
    );
    assert!(out.contains("$exp( d)$"), "{out}");
    assert!(out.contains("[mat(delim: #none, a, b; 0, 0)]"), "{out}");
}
