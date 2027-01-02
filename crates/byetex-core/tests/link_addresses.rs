//! The address of a link is code to LaTeX as to Typst, with other escapes.

use byetex_core::{convert, ConvertOptions};

fn typst(src: &str) -> String {
    let out = convert(src, &ConvertOptions::default()).typst;
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `\doibase` is REVTeX's, in every `.bbl` of the APS.
#[test]
fn doibase_is_the_resolver() {
    for tex in [
        "\\href {\\doibase\n  10.1103/PhysRev.5.01} {Phys. Rev.}",
        "\\href {\\doibase https://doi.org/10.1103/PhysRev.5.01} {Phys. Rev.}",
    ] {
        assert_eq!(
            typst(tex),
            r#"#link("https://doi.org/10.1103/PhysRev.5.01")[Phys. Rev.]"#
        );
    }
}

#[test]
fn escapes_are_those_of_an_address() {
    assert_eq!(
        typst(r"\href{https://a.org/x\_y?p=5\%25\#top}{A}"),
        r##"#link("https://a.org/x_y?p=5%25#top")[A]"##
    );
}
