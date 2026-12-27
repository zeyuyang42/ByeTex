//! The LaTeX grammar hands every `{…}` after a command to that command, but a symbol
//! such as `\exp` or `\alpha` takes no arguments: the group is simply what comes next.
//! It used to be deleted, with no warning.

fn convert(src: &str) -> byetex_core::ConvertOutput {
    byetex_core::convert(src, &Default::default())
}

fn math(src: &str) -> String {
    convert(&format!("${src}$")).typst.trim().trim_matches('$').to_string()
}

#[test]
fn a_group_after_an_operator_survives() {
    assert_eq!(math(r"\log {n}"), "log n");
    assert_eq!(math(r"\exp{-x^2}"), "exp -x^2");
}

#[test]
fn a_group_after_a_symbol_survives() {
    assert_eq!(math(r"\alpha {x}"), "alpha x");
    assert_eq!(math(r"\sum{x}"), "sum x");
}

#[test]
fn a_delimited_group_survives() {
    assert_eq!(math(r"\exp { \left(\frac{a}{b}\right)}"), "exp ((a) / (b))");
}

#[test]
fn every_group_survives() {
    assert_eq!(math(r"\exp{a}{b}"), "exp a b");
}

#[test]
fn what_follows_the_group_still_follows_it() {
    assert_eq!(math(r"\min{x} + y"), "min x + y");
    assert_eq!(math(r"\log{n}^2"), "log n^2");
}

#[test]
fn an_empty_group_adds_nothing() {
    assert_eq!(math(r"\alpha{}"), "alpha");
    assert_eq!(math(r"\alpha{} + 1"), "alpha + 1");
}

#[test]
fn delimiter_sizing_commands_still_emit_nothing_themselves() {
    assert_eq!(math(r"\left(x\right)"), "(x)");
    assert_eq!(math(r"\big\{x\big\}"), r"\{x\}");
}

#[test]
fn a_comma_that_survives_does_not_split_the_root() {
    // `sqrt(a, b)` is a compile error. Keeping `{X,X}` brought this one to light:
    // corpus 2605.22736 compiled only because its content had been deleted.
    assert_eq!(
        math(r"\sqrt{\langle{X,X}\rangle}"),
        "sqrt(chevron.l X\",\"X chevron.r)"
    );
    assert_eq!(math(r"\sqrt{a,b}"), "sqrt(a\",\"b)");
    assert_eq!(math(r"\sqrt{f(a,b)}"), "sqrt(f(a,b))");
}
