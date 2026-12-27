//! Block-level lowering: paragraphs, headings, lists, quotes, code, layout.

use typst::diag::SourceResult;
use typst::foundations::{Content, Smart, StyleChain};
use typst::introspection::{MetadataElem, SplitLocator, TagElem};
use typst::layout::{
    AlignElem, BlockBody, BlockElem, BoxElem, ColbreakElem, ColumnsElem, FixAlignment,
    FixedAlignment, GridElem, HElem, HideElem, MoveElem, PadElem, PagebreakElem, PlaceElem,
    StackChild, StackElem, VElem,
};
use typst::math::EquationElem;
use typst::model::{
    Attribution, BibliographyElem, DividerElem, EnumElem, FigureElem, HeadingElem, ListElem,
    OutlineElem, ParElem, ParbreakElem, QuoteElem, TableElem, TermsElem, TitleElem,
};
use typst::routines::Pair;
use typst::text::{RawElem, SpaceElem};
use typst::visualize::{ImageElem, LineElem, RectElem};
use typst_html::HtmlElem;

use super::front::{BOX_CLOSE, BOX_OPEN};
use super::{end_of, label_name, started, Ctx};
use crate::engine::{BODY_END, BODY_START};
use crate::ir::{self, Block};

/// The document cut at the body markers.
#[derive(Debug, Default)]
pub struct Parts {
    /// What the template put before the author's text.
    pub before: Vec<Block>,
    pub body: Vec<Block>,
    pub after: Vec<Block>,
    /// Whether there were markers at all.
    pub marked: bool,
}

pub fn split_document(
    ctx: &mut Ctx,
    pairs: &[Pair],
    locator: &mut SplitLocator,
) -> SourceResult<Parts> {
    let all = blocks(ctx, pairs, locator)?;
    let mut parts = Parts::default();
    let mut stage = 0;
    flatten(all, &mut stage, &mut parts);
    parts.marked = stage > 0;
    if !parts.marked {
        std::mem::swap(&mut parts.before, &mut parts.body);
    }
    Ok(parts)
}

/// Distributes blocks over the parts, looking for the markers inside
/// containers that a template may have put around the text.
fn flatten(blocks: Vec<Block>, stage: &mut usize, parts: &mut Parts) {
    for block in blocks {
        if is_marker(&block, BODY_START) {
            // With several show rules in a row, the last one is the innermost.
            parts.before.append(&mut parts.body);
            *stage = 1;
            continue;
        }
        if is_marker(&block, BODY_END) {
            *stage = 2;
            continue;
        }
        let block = match block {
            Block::Align(_, inner) | Block::Boxed(inner) if inner.iter().any(has_marker) => {
                flatten(inner, stage, parts);
                continue;
            }
            // Text that starts on the marker's own line.
            Block::Par(body) if body.iter().any(is_marker_inline) => {
                let mut line = Vec::new();
                let mut pieces = Vec::new();
                for inline in body {
                    if is_marker_inline(&inline) {
                        pieces.push(std::mem::take(&mut line));
                        pieces.push(vec![inline]);
                    } else {
                        line.push(inline);
                    }
                }
                pieces.push(line);
                let blocks = pieces
                    .into_iter()
                    .filter(|p| !p.is_empty())
                    .map(Block::Par)
                    .collect();
                flatten(blocks, stage, parts);
                continue;
            }
            block => block,
        };
        match stage {
            0 => parts.before.push(block),
            1 => parts.body.push(block),
            _ => parts.after.push(block),
        }
    }
}

fn is_marker(block: &Block, name: &str) -> bool {
    matches!(block, Block::Par(body)
        if matches!(body.as_slice(), [ir::Inline::Anchor(label)] if label == name))
}

fn is_marker_inline(inline: &ir::Inline) -> bool {
    matches!(inline, ir::Inline::Anchor(name) if name == BODY_START || name == BODY_END)
}

fn has_marker(block: &Block) -> bool {
    match block {
        Block::Align(_, inner) | Block::Boxed(inner) => inner.iter().any(has_marker),
        Block::Par(body) => body.iter().any(is_marker_inline),
        _ => false,
    }
}

/// The name of a body marker, if this is one.
pub fn marker(elem: &Content) -> Option<String> {
    match &elem.to_packed::<MetadataElem>()?.value {
        typst::foundations::Value::Str(s) if s.as_str() == BODY_START || s.as_str() == BODY_END => {
            Some(s.to_string())
        }
        _ => None,
    }
}

/// Lowers a realized flow.
pub fn blocks(
    ctx: &mut Ctx,
    pairs: &[Pair],
    locator: &mut SplitLocator,
) -> SourceResult<Vec<Block>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < pairs.len() {
        let (child, styles) = pairs[i];
        if let Some(tag) = child.to_packed::<TagElem>() {
            ctx.tag(&tag.tag);
            if let Some(elem) = started(child) {
                if let Some(name) = marker(elem) {
                    out.push(Block::Par(vec![ir::Inline::Anchor(name)]));
                } else if is_semantic(elem) {
                    match elem.location().and_then(|loc| end_of(pairs, i + 1, loc)) {
                        Some(end) if elem.is::<EquationElem>() => {
                            super::math::block(
                                ctx,
                                elem,
                                &pairs[i + 1..end],
                                styles,
                                locator,
                                &mut out,
                            )?;
                            // Its end tag is next.
                            i = end;
                            continue;
                        }
                        Some(end) => {
                            // Lower the element itself; keep the tags inside.
                            block(ctx, elem, styles, locator, &mut out)?;
                            for (inner, _) in &pairs[i + 1..=end] {
                                if let Some(tag) = inner.to_packed::<TagElem>() {
                                    ctx.tag(&tag.tag);
                                }
                            }
                            i = end + 1;
                            continue;
                        }
                        // Its end is inside the paragraph that follows.
                        None => ctx.open.push(elem.clone()),
                    }
                }
            }
            i += 1;
            continue;
        }
        block(ctx, child, styles, locator, &mut out)?;
        i += 1;
    }
    Ok(out)
}

/// Elements that we read from their tag, whatever a show rule made of them.
fn is_semantic(elem: &Content) -> bool {
    elem.is::<HeadingElem>()
        || elem.is::<FigureElem>()
        || elem.is::<EquationElem>()
        || elem.is::<BibliographyElem>()
        || elem.is::<OutlineElem>()
        || elem.is::<RawElem>()
        || elem.is::<TableElem>()
        || elem.is::<ImageElem>()
        || super::inline::is_semantic(elem)
}

/// Lowers one block-level element.
pub fn block(
    ctx: &mut Ctx,
    child: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Vec<Block>,
) -> SourceResult<()> {
    if let Some(elem) = child.to_packed::<ParElem>() {
        let body = ctx.inlines(&elem.body, locator, styles)?;
        push_par(out, body);
    } else if let Some(elem) = child.to_packed::<HeadingElem>() {
        let level = elem.resolve_level(styles).get();
        let numbering = elem.numbering.get_ref(styles);
        let body = ctx.plain_inlines(&elem.body, locator, heading_styles(styles))?;
        if !ctx.in_appendix && is_appendix(level, numbering.as_ref()) {
            ctx.in_appendix = true;
            out.push(Block::AppendixStart);
        }
        ctx.watch.heading(&body);
        out.push(Block::Heading {
            level,
            body,
            label: elem.label().map(label_name),
            numbered: numbering.is_some(),
        });
    } else if let Some(elem) = child.to_packed::<TitleElem>() {
        if let Ok(value) = elem.clone().pack().field_by_name("body") {
            if let typst::foundations::Value::Content(body) = value {
                let body = ctx.plain_inlines(&body, locator, styles)?;
                out.push(Block::Heading {
                    level: 0,
                    body,
                    label: None,
                    numbered: false,
                });
            }
        }
    } else if let Some(elem) = child.to_packed::<EquationElem>() {
        if elem.block.get(styles) {
            out.push(Block::Equation(super::math::display(
                ctx, elem, locator, styles,
            )?));
        } else {
            let tex = super::math::inline(ctx, elem, locator, styles)?;
            push_par(out, vec![ir::Inline::Math(tex)]);
        }
    } else if let Some(elem) = child.to_packed::<FigureElem>() {
        super::figure::figure(ctx, elem, styles, locator, out)?;
    } else if let Some(elem) = child.to_packed::<TableElem>() {
        out.push(Block::Table(super::table::table(
            ctx, elem, styles, locator,
        )?));
    } else if let Some(elem) = child.to_packed::<GridElem>() {
        super::table::grid(ctx, elem, styles, locator, out)?;
    } else if let Some(elem) = child.to_packed::<ImageElem>() {
        if let Some(graphic) = super::graphic::image(ctx, elem, styles)? {
            out.push(Block::Graphic(graphic));
        }
    } else if let Some(elem) = child.to_packed::<BibliographyElem>() {
        out.extend(super::bib::bibliography(ctx, elem, styles, locator)?);
    } else if let Some(elem) = child.to_packed::<RawElem>() {
        if elem.block.get(styles) {
            out.push(Block::Code {
                text: super::raw_text(child),
                lang: elem.lang.get_cloned(styles).map(Into::into),
            });
        } else {
            push_par(out, vec![ir::Inline::Code(super::raw_text(child))]);
        }
    } else if let Some(elem) = child.to_packed::<QuoteElem>() {
        let body = ctx.blocks(&elem.body, locator, styles)?;
        let attribution = match elem.attribution.get_ref(styles) {
            Some(Attribution::Content(content)) => Some(ctx.inlines(content, locator, styles)?),
            Some(Attribution::Label(label)) => {
                Some(vec![super::refs::cite_label(label_name(*label))])
            }
            None => None,
        };
        out.push(Block::Quote { body, attribution });
    } else if let Some(elem) = child.to_packed::<ListElem>() {
        let mut items = Vec::new();
        for item in &elem.children {
            items.push(ir::ListItem {
                number: None,
                label: item.label().map(label_name),
                body: ctx.blocks(&item.body, locator, styles)?,
            });
        }
        out.push(Block::List(ir::List {
            ordered: false,
            pattern: None,
            start: 1,
            tight: elem.tight.get(styles),
            items,
        }));
    } else if let Some(elem) = child.to_packed::<EnumElem>() {
        let pattern = match elem.numbering.get_ref(styles) {
            typst::model::Numbering::Pattern(p) => p.pieces.first().map(|_| pattern_text(p)),
            typst::model::Numbering::Func(_) => None,
        };
        let mut items = Vec::new();
        for item in &elem.children {
            items.push(ir::ListItem {
                number: match item.number.get(styles) {
                    Smart::Custom(n) => Some(n),
                    Smart::Auto => None,
                },
                label: item.label().map(label_name),
                body: ctx.blocks(&item.body, locator, styles)?,
            });
        }
        out.push(Block::List(ir::List {
            ordered: true,
            pattern,
            start: elem.start.get(styles).unwrap_or(1),
            tight: elem.tight.get(styles),
            items,
        }));
    } else if let Some(elem) = child.to_packed::<TermsElem>() {
        let mut items = Vec::new();
        for item in &elem.children {
            let term = ctx.inlines(&item.term, locator, styles)?;
            let body = ctx.blocks(&item.description, locator, styles)?;
            items.push((term, body));
        }
        out.push(Block::Terms(items));
    } else if let Some(elem) = child.to_packed::<BlockElem>() {
        match elem.body.get_ref(styles) {
            // Our own wrapping; realizing it again would wrap it again.
            Some(BlockBody::Content(body)) if body.is::<QuoteElem>() => {
                block(ctx, body, styles, locator, out)?;
            }
            Some(BlockBody::Content(body)) => {
                let framed = elem.fill.get_ref(styles).is_some()
                    || elem
                        .stroke
                        .get_cloned(styles)
                        .iter()
                        .any(|s| matches!(s, Some(Some(_))));
                let inner = ctx.blocks(body, locator, styles)?;
                if framed && !inner.is_empty() {
                    out.push(Block::Boxed(inner));
                } else if elem.inset.get_cloned(styles).unwrap_or_default() == Default::default()
                    && elem.width.get(styles).is_auto()
                {
                    out.extend(inner);
                } else {
                    ctx.watch.mark(out, BOX_OPEN);
                    out.extend(inner);
                    ctx.watch.mark(out, BOX_CLOSE);
                }
            }
            Some(_) => draw(ctx, child, styles, locator, out)?,
            None => {}
        }
    } else if let Some(elem) = child.to_packed::<AlignElem>() {
        let inner = ctx.blocks(&elem.body, locator, styles)?;
        let align = match elem.alignment.get(styles).x() {
            Some(x) => match x.fix(typst::layout::Dir::LTR) {
                FixedAlignment::Start => ir::Align::Left,
                FixedAlignment::Center => ir::Align::Center,
                FixedAlignment::End => ir::Align::Right,
            },
            None => ir::Align::Left,
        };
        if align == ir::Align::Left {
            out.extend(inner);
        } else if !inner.is_empty() {
            out.push(Block::Align(align, inner));
        }
    } else if let Some(elem) = child.to_packed::<PadElem>() {
        ctx.watch.mark(out, BOX_OPEN);
        out.extend(ctx.blocks(&elem.body, locator, styles)?);
        ctx.watch.mark(out, BOX_CLOSE);
    } else if let Some(body) = child
        .to_packed::<RectElem>()
        .filter(|r| r.height.get(styles).is_auto())
        .and_then(|r| r.body.get_ref(styles).as_ref())
    {
        // A frame around text, not a drawing.
        let inner = ctx.blocks(body, locator, styles)?;
        if !inner.is_empty() {
            out.push(Block::Boxed(inner));
        }
    } else if let Some(elem) = child.to_packed::<ColumnsElem>() {
        out.extend(ctx.blocks(&elem.body, locator, styles)?);
    } else if let Some(elem) = child.to_packed::<MoveElem>() {
        out.extend(ctx.blocks(&elem.body, locator, styles)?);
    } else if let Some(elem) = child.to_packed::<PlaceElem>() {
        out.extend(ctx.blocks(&elem.body, locator, styles)?);
    } else if let Some(elem) = child.to_packed::<StackElem>() {
        for item in &elem.children {
            if let StackChild::Block(body) = item {
                out.extend(ctx.blocks(body, locator, styles)?);
            }
        }
    } else if let Some(elem) = child.to_packed::<HtmlElem>() {
        if let Some(body) = elem.body.get_ref(styles) {
            if super::inline::handles(body) {
                let mut inline = Vec::new();
                super::inline::element(ctx, body, styles, locator, &mut inline)?;
                push_par(out, inline);
            } else {
                out.extend(ctx.blocks(body, locator, styles)?);
            }
        }
    } else if child.is::<PagebreakElem>() {
        // Page breaks are the class's business; a weak one is not even visible.
    } else if child.is::<LineElem>() || child.is::<DividerElem>() {
        out.push(Block::Rule);
    } else if let Some(elem) = child.to_packed::<BoxElem>() {
        if let Some(body) = elem.body.get_ref(styles) {
            out.extend(ctx.blocks(body, locator, styles)?);
        }
    } else if child.is::<OutlineElem>()
        || child.is::<HideElem>()
        || child.is::<SpaceElem>()
        || child.is::<ParbreakElem>()
        || child.is::<ColbreakElem>()
        || child.is::<HElem>()
        || child.is::<VElem>()
    {
        // A table of contents is regenerated by classes that want one; the
        // rest is spacing.
    } else if super::inline::handles(child) {
        let mut inline = Vec::new();
        super::inline::element(ctx, child, styles, locator, &mut inline)?;
        push_par(out, inline);
    } else {
        draw(ctx, child, styles, locator, out)?;
    }
    Ok(())
}

/// Draws whatever has no LaTeX equivalent as a vector picture.
fn draw(
    ctx: &mut Ctx,
    child: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Vec<Block>,
) -> SourceResult<()> {
    if let Some(graphic) = super::graphic::draw(ctx, child, styles, locator)? {
        out.push(Block::Graphic(graphic));
    }
    Ok(())
}

fn push_par(out: &mut Vec<Block>, body: ir::Inlines) {
    let blank = body.iter().all(|i| match i {
        ir::Inline::Text(t) => t.trim().is_empty(),
        ir::Inline::Break | ir::Inline::NoBreakSpace => true,
        _ => false,
    });
    if !blank {
        out.push(Block::Par(body));
    }
}

/// The heading's own look is the class's business.
fn heading_styles(styles: StyleChain) -> StyleChain {
    styles
}

fn is_appendix(level: usize, numbering: Option<&typst::model::Numbering>) -> bool {
    use typst::model::Numbering;
    level == 1
        && matches!(numbering, Some(Numbering::Pattern(p))
            if p.pieces.first().is_some_and(|(_, kind)| kind.shorthand() == Some("A")))
}

fn pattern_text(pattern: &typst::model::NumberingPattern) -> String {
    let mut text = String::new();
    for (prefix, kind) in &pattern.pieces {
        text.push_str(prefix);
        text.push_str(kind.shorthand().unwrap_or("1"));
    }
    text.push_str(&pattern.suffix);
    text
}
