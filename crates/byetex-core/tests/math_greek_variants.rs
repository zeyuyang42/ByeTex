//! `\phi` and `\varphi` (and `\epsilon`/`\varepsilon`) are different symbols, and
//! Typst names them the other way round from LaTeX: LaTeX's plain `\phi` is the
//! straight ϕ, which Typst calls `phi.alt`; Typst's plain `phi` is the curly φ.
//! `\theta`, `\rho`, `\sigma`, `\pi` and `\kappa` agree in both.

fn math(src: &str) -> String {
    let out = byetex_core::convert(&format!("${src}$"), &Default::default()).typst;
    out.trim().trim_matches('$').to_string()
}

#[test]
fn phi_and_varphi_keep_their_shapes() {
    assert_eq!(math(r"\phi"), "phi.alt");
    assert_eq!(math(r"\varphi"), "phi");
}

#[test]
fn epsilon_and_varepsilon_keep_their_shapes() {
    assert_eq!(math(r"\epsilon"), "epsilon.alt");
    assert_eq!(math(r"\varepsilon"), "epsilon");
}

#[test]
fn the_other_variants_are_not_swapped() {
    assert_eq!(math(r"\theta \vartheta"), "theta theta.alt");
    assert_eq!(math(r"\rho \varrho"), "rho rho.alt");
    assert_eq!(math(r"\sigma \varsigma"), "sigma sigma.alt");
    assert_eq!(math(r"\pi \varpi"), "pi pi.alt");
    assert_eq!(math(r"\kappa \varkappa"), "kappa kappa.alt");
}

#[test]
fn a_dotted_name_does_not_call_its_argument() {
    // `phi.alt(x)` is a Typst error: "expected function, found symbol".
    assert_eq!(math(r"\phi(x)"), "phi.alt (x)");
}
