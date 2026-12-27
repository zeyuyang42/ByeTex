//! Pictures: image files are shipped as they are, everything drawn in Typst is
//! laid out by the compiler and shipped as a vector PDF.

use typst::diag::SourceResult;
use typst::foundations::{Content, Derived, Packed, Smart, StyleChain, Target, TargetElem};
use typst::introspection::SplitLocator;
use typst::layout::{Abs, Axes, Frame, FrameItem, Region, Rel, Sides, Size};
use typst::loading::DataSource;
use typst::model::DocumentInfo;
use typst::text::{BottomEdge, TextElem, TextSize, TopEdge};
use typst::utils::hash128;
use typst::visualize::ImageElem;
use typst_html::{HtmlFrame, HtmlNode};
use typst_layout::{Page, PagedDocument};

use super::Ctx;
use crate::engine::TEXT_WIDTH_PT;
use crate::ir;

pub fn image(
    ctx: &mut Ctx,
    elem: &Packed<ImageElem>,
    styles: StyleChain,
) -> SourceResult<Option<ir::Graphic>> {
    let Derived {
        source,
        derived: loaded,
    } = &elem.source;
    let name = match source {
        DataSource::Path(path) => super::file_name(path),
        DataSource::Bytes(_) => None,
    };
    let data = loaded.data.to_vec();
    let key = hash128(&data);
    let asset = match ctx.drawn.get(&key) {
        Some(&index) => index,
        None => {
            let name = name.unwrap_or_else(|| format!("image-{}.bin", ctx.assets.len() + 1));
            let index = add_asset(ctx, &format!("figures/{name}"), data, None);
            ctx.drawn.insert(key, index);
            index
        }
    };
    let width = match elem.width.get(styles) {
        Smart::Custom(width) => Some(size(width, styles)),
        Smart::Auto => None,
    };
    Ok(Some(ir::Graphic {
        asset,
        width,
        alt: elem.alt.get_cloned(styles).map(Into::into),
    }))
}

fn size(width: Rel<typst::layout::Length>, styles: StyleChain) -> ir::Size {
    use typst::foundations::Resolve;
    let rel = width.rel.get();
    if rel > 0.0 {
        ir::Size::Relative(rel)
    } else {
        ir::Size::Points(width.abs.resolve(styles).to_pt())
    }
}

/// Lays out content and keeps it as a picture. `None` when there is nothing to
/// see.
pub fn draw(
    ctx: &mut Ctx,
    content: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Option<ir::Graphic>> {
    let paged = TargetElem::target.set(Target::Paged).wrap();
    let locator = locator.next(&content.span());
    let frame = (ctx.engine.library.routines.layout_frame)(
        ctx.engine,
        content,
        locator,
        styles.chain(&paged),
        Region::new(
            Size::new(Abs::pt(TEXT_WIDTH_PT), Abs::inf()),
            Axes::splat(false),
        ),
    )?;
    ctx.nodes.push(HtmlNode::Frame(HtmlFrame::new(
        frame.clone(),
        styles,
        content.span(),
    )));
    if frame.width().to_pt() < 0.5 || frame.height().to_pt() < 0.5 {
        return Ok(None);
    }
    let width = frame.width().to_pt();
    let key = hash128(&frame);
    let asset = match ctx.drawn.get(&key) {
        Some(&index) => index,
        None => {
            let page = Page {
                frame,
                bleed: Sides::splat(Abs::zero()),
                fill: Smart::Custom(None),
                numbering: None,
                supplement: Content::empty(),
                number: 1,
            };
            let doc = PagedDocument::new(ecow::eco_vec![page], DocumentInfo::default());
            let data = typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default())?;
            let name = format!("figures/drawing-{}.pdf", ctx.assets.len() + 1);
            let index = add_asset(ctx, &name, data, Some(width));
            ctx.drawn.insert(key, index);
            index
        }
    };
    Ok(Some(ir::Graphic {
        asset,
        width: Some(ir::Size::Points(width)),
        alt: None,
    }))
}

/// Draws the characters that no LaTeX font can be expected to have, one per
/// page, so that each can be set like a letter. Chinese and Japanese ones come
/// from the font family that has most of them, which is returned too.
pub fn glyphs(
    ctx: &mut Ctx,
    front: &ir::Front,
    body: &[ir::Block],
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<(Option<&'static str>, Option<ir::Glyphs>)> {
    // Every string of the paper shows up in its debug text.
    let mut text = format!("{front:?}{body:?}{:?}", ctx.math_parts);
    for bib in &ctx.bib {
        text.push_str(&bib.text);
    }
    let mut chars: std::collections::BTreeSet<char> = text
        .chars()
        .filter(|c| crate::tex::needs_picture(*c))
        .collect();
    let cjk = crate::tex::cjk_family(&chars);
    if let Some(family) = cjk {
        chars.retain(|c| !crate::tex::in_cjk(family, *c));
    }
    let paged = TargetElem::target.set(Target::Paged).wrap();
    let styles = styles.chain(&paged);
    let mut found = Vec::new();
    let mut pages = ecow::EcoVec::new();
    for c in chars {
        let content = TextElem::packed(c.to_string())
            .set(TextElem::size, TextSize(Abs::pt(10.0).into()))
            .set(TextElem::top_edge, TopEdge::Length(Abs::pt(10.0).into()))
            .set(
                TextElem::bottom_edge,
                BottomEdge::Length(Abs::pt(-2.5).into()),
            );
        let frame = (ctx.engine.library.routines.layout_frame)(
            ctx.engine,
            &content,
            locator.next(&content.span()),
            styles,
            Region::new(Size::splat(Abs::pt(100.0)), Axes::splat(false)),
        )?;
        if !has_glyphs(&frame) || frame.width().to_pt() < 0.1 {
            continue;
        }
        found.push(c);
        pages.push(Page {
            frame,
            bleed: Sides::splat(Abs::zero()),
            fill: Smart::Custom(None),
            numbering: None,
            supplement: Content::empty(),
            number: found.len() as u64,
        });
    }
    if found.is_empty() {
        return Ok((cjk, None));
    }
    let doc = PagedDocument::new(pages, DocumentInfo::default());
    let data = typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default())?;
    let asset = add_asset(ctx, "figures/letters.pdf", data, None);
    let glyphs = ir::Glyphs {
        chars: found,
        asset,
    };
    Ok((cjk, Some(glyphs)))
}

/// Whether some font had all the characters of a drawn text.
fn has_glyphs(frame: &Frame) -> bool {
    frame.items().all(|(_, item)| match item {
        FrameItem::Text(text) => text.glyphs.iter().all(|g| g.id != 0),
        FrameItem::Group(group) => has_glyphs(&group.frame),
        _ => true,
    })
}

fn add_asset(ctx: &mut Ctx, path: &str, data: Vec<u8>, width_pt: Option<f64>) -> usize {
    let clean: String = path
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "/.-".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect();
    let mut name = clean.clone();
    let mut n = 2;
    while ctx.assets.iter().any(|a| a.path == name) {
        let (stem, ext) = clean.rsplit_once('.').unwrap_or((&clean, "bin"));
        name = format!("{stem}-{n}.{ext}");
        n += 1;
    }
    ctx.assets.push(ir::Asset {
        path: name,
        data,
        width_pt,
    });
    ctx.assets.len() - 1
}
