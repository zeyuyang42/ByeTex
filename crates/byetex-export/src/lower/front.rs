//! Title page: who wrote what, by role.

use typst::diag::SourceResult;
use typst::foundations::{Repr, StyleChain, Value};
use typst::introspection::SplitLocator;
use typst::model::DocumentInfo;

use super::block::Parts;
use super::{Captured, Ctx};
use crate::ir::{self, Block, Inline};

/// Works out the title page and returns it with the paper's own text.
pub fn resolve(
    ctx: &mut Ctx,
    captured: &Captured,
    info: &DocumentInfo,
    parts: Parts,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<(ir::Front, Vec<Block>)> {
    let mut front = ir::Front::default();
    if let Some(title) = &info.title {
        front.title = vec![Inline::Text(title.to_string())];
    }
    for name in &info.author {
        front.authors.push(ir::Author {
            name: name.to_string(),
            ..Default::default()
        });
    }
    let _ = (ctx, captured, locator, styles, Value::None.repr());
    let mut body = parts.body;
    body.extend(parts.after);
    Ok((front, body))
}
