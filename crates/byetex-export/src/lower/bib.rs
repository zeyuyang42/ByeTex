//! Bibliographies.

use typst::diag::SourceResult;
use typst::foundations::{Bytes, Packed, Smart, StyleChain};
use typst::introspection::SplitLocator;
use typst::loading::DataSource;
use typst::model::BibliographyElem;
use typst::World;

use super::Ctx;
use crate::ir;

/// Collects the `.bib` files and returns the title the author gave the list.
pub fn bibliography(
    ctx: &mut Ctx,
    elem: &Packed<BibliographyElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Option<ir::Inlines>> {
    for source in &elem.sources.source.0 {
        let (name, data) = match source {
            DataSource::Path(path) => {
                let name = super::file_name(path).unwrap_or_else(|| "refs.bib".into());
                let data: Option<Bytes> = path
                    .resolve_if_some(elem.span().id())
                    .ok()
                    .and_then(|p| ctx.engine.world.file(p.intern()).ok());
                (name, data)
            }
            DataSource::Bytes(bytes) => ("refs.bib".to_string(), Some(bytes.clone())),
        };
        let Some(data) = data else {
            ctx.warn(format!("Could not read the bibliography file {name}."));
            continue;
        };
        let text = String::from_utf8_lossy(&data).into_owned();
        ctx.bib.push(ir::BibFile { name, text });
    }
    match elem.title.get_ref(styles) {
        Smart::Custom(Some(title)) => Ok(Some(ctx.plain_inlines(title, locator, styles)?)),
        _ => Ok(None),
    }
}
