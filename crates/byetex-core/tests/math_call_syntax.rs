//! In Typst math a name touching `(` is a function call, and `/` builds a fraction.
//! LaTeX has neither rule, so text copied across changes meaning without an error:
//!
//! * `f_n(x)` sets `(x)` inside the subscript;
//! * `x(a) / (b)`, for `x\frac{a}{b}`, puts `x(a)` over `b`;
//! * `1/2n` becomes a stacked half times n, and `f_n (x)/2` puts only `(x)` over 2.

fn convert(src: &str) -> String {
    byetex_core::convert(src, &Default::default()).typst
}

fn math(src: &str) -> String {
    convert(&format!("${src}$")).trim().trim_matches('$').to_string()
}

#[test]
fn a_letter_script_does_not_call_the_bracket_after_it() {
    assert_eq!(math(r"f_n(x)"), "f_n (x)");
    assert_eq!(math(r"x^n(y)"), "x^n (y)");
    assert_eq!(math(r"E_t[x]"), "E_t [x]");
    assert_eq!(math(r"x_i\left(y\right)"), "x_i (y)");
}

#[test]
fn scripts_that_were_already_safe_are_unchanged() {
    assert_eq!(math(r"x_1(y)"), "x_1(y)");
    assert_eq!(math(r"x_{ij}(y)"), "x_(i j)(y)");
    assert_eq!(math(r"x_i^2(y)"), "x_i^2(y)");
    assert_eq!(math(r"f(x)"), "f(x)");
}

#[test]
fn display_and_aligned_math_are_covered_too() {
    let out = convert(r"\[ k_X(a) \]");
    assert!(out.contains("k_X (a)"), "{out}");
    let out = convert("\\begin{align} f_n(x) &= g_n(y) \\end{align}");
    assert!(out.contains("f_n (x)") && out.contains("g_n (y)"), "{out}");
    let out = convert(r"$\begin{pmatrix} f_n(x) & 1 \end{pmatrix}$");
    assert!(out.contains("mat(f_n (x), 1)"), "{out}");
}

#[test]
fn a_fraction_does_not_absorb_what_precedes_it() {
    assert_eq!(math(r"x\frac{a}{b}"), "x (a) / (b)");
    assert_eq!(math(r"\sigma\frac{a}{b}"), "sigma (a) / (b)");
    assert_eq!(math(r"\log\frac{a}{b}"), "log (a) / (b)");
    assert_eq!(math(r"\mathrm{d}\frac{a}{b}"), "\"d\" (a) / (b)");
    assert_eq!(math(r"x_n\frac{a}{b}"), "x_n (a) / (b)");
}

#[test]
fn a_slash_is_a_slash() {
    assert_eq!(math(r"1/2n"), r"1\/2n");
    assert_eq!(math(r"f_n(x)/2"), r"f_n (x)\/2");
    assert_eq!(math(r"n^{1/2}"), r"n^(1\/2)");
    assert_eq!(math(r"\alpha/\beta"), r"alpha\/beta");
    assert_eq!(math(r"\mathbb{R}/\mathbb{Z}"), r"bb(R)\/bb(Z)");
}

#[test]
fn a_real_fraction_is_still_a_fraction() {
    assert_eq!(math(r"\frac{a}{b}"), "(a) / (b)");
    assert_eq!(math(r"\frac{a/c}{b}"), r"(a\/c) / (b)");
}

#[test]
fn a_slash_in_math_text_or_plain_text_is_untouched() {
    assert_eq!(math(r"\text{km/h}"), "\"km/h\"");
    assert_eq!(convert("and/or").trim(), "and/or");
}

#[test]
fn matrix_rows_still_split_when_cells_contain_slashes() {
    let out = convert(r"$\begin{pmatrix} a/b & c \\ d & e/f \end{pmatrix}$");
    assert!(out.contains(r"mat(a\/b, c; d, e\/f)"), "{out}");
}
