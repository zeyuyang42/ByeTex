//! Equations → LaTeX maths.

use typst::diag::SourceResult;
use typst::foundations::{Packed, StyleChain};
use typst::introspection::SplitLocator;
use typst::math::EquationElem;

use super::{label_name, Ctx};
use crate::ir;

pub fn inline(
    ctx: &mut Ctx,
    elem: &Packed<EquationElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<String> {
    let _ = (ctx, locator, styles);
    Ok(elem.body.plain_text().to_string())
}

pub fn display(
    ctx: &mut Ctx,
    elem: &Packed<EquationElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<ir::Equation> {
    let tex = inline(ctx, elem, locator, styles)?;
    Ok(ir::Equation {
        rows: vec![ir::EquationRow {
            tex,
            ..Default::default()
        }],
        numbered: elem.numbering.get_ref(styles).is_some(),
        label: elem.label().map(label_name),
    })
}
