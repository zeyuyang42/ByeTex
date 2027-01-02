//! Pictures: image files are shipped as they are when pdfLaTeX can read them;
//! everything else, and everything drawn in Typst, is laid out by the compiler
//! and shipped as a vector PDF.

use typst::diag::SourceResult;
use typst::foundations::{
    Content, Derived, Packed, Resolve, Smart, StyleChain, Target, TargetElem,
};
use typst::introspection::{Locator, SplitLocator};
use typst::layout::{
    Abs, Axes, Dir, Frame, FrameItem, PageElem, Point, Ratio, Region, Rel, Sides, Size, Sizing,
    Transform,
};
use typst::loading::DataSource;
use typst::model::DocumentInfo;
use typst::syntax::RootedPath;
use typst::text::{BottomEdge, FontFamily, FontList, TextDir, TextElem, TextSize, TopEdge};
use typst::utils::hash128;
use typst::visualize::{
    ExchangeFormat, ImageElem, ImageFit, ImageFormat, RasterFormat, VectorFormat,
};
use typst::World;
use typst_html::{HtmlFrame, HtmlNode};
use typst_layout::{Page, PagedDocument};

use super::Ctx;
use crate::engine::TEXT_WIDTH_PT;
use crate::ir;

/// Width of a text column on the author's own page.
pub fn column_width(styles: StyleChain) -> f64 {
    let a4 = (595.28, 841.89);
    let mut width = match styles.get(PageElem::width) {
        Smart::Custom(w) => w.resolve(styles).to_pt(),
        Smart::Auto => return TEXT_WIDTH_PT,
    };
    let mut height = match styles.get(PageElem::height) {
        Smart::Custom(h) => h.resolve(styles).to_pt(),
        Smart::Auto => a4.1,
    };
    if styles.get(PageElem::flipped) {
        std::mem::swap(&mut width, &mut height);
    }
    let auto = 2.5 / 21.0 * width.min(height);
    let margin = styles.get(PageElem::margin);
    let side = |s: Option<Smart<Rel<typst::layout::Length>>>| match s {
        Some(Smart::Custom(rel)) => rel.rel.get() * width + rel.abs.resolve(styles).to_pt(),
        _ => auto,
    };
    let text = match margin {
        Smart::Custom(m) => width - side(m.sides.left) - side(m.sides.right),
        Smart::Auto => width - 2.0 * auto,
    };
    let columns = styles.get(PageElem::columns).get() as f64;
    // Typst's default gutter is 4% of the text width.
    let column = (text - (columns - 1.0) * 0.04 * text) / columns;
    if column.is_finite() && column > 50.0 {
        column
    } else {
        TEXT_WIDTH_PT
    }
}

/// Space there is at this point of the author's layout.
pub fn available(ctx: &Ctx, styles: StyleChain) -> f64 {
    (column_width(styles) * ctx.share).max(20.0)
}

/// The share of the room here that a box of this width takes.
pub fn part(ctx: &Ctx, width: Option<Rel<typst::layout::Length>>, styles: StyleChain) -> f64 {
    let full = available(ctx, styles);
    let width = width.map(|w| w.rel.get() + w.abs.resolve(styles).to_pt() / full);
    width.filter(|w| (0.01..1.0).contains(w)).unwrap_or(1.0)
}

/// Pictures that count their width from a box now count it from the line.
pub fn shrink(blocks: &mut [ir::Block], part: f64) {
    for block in blocks {
        match block {
            ir::Block::Graphic(g) => shrink_one(g, part),
            ir::Block::Par(text) => shrink_inline(text, part),
            ir::Block::Align(_, inner) => shrink(inner, part),
            ir::Block::Figure(figure) => shrink(&mut figure.body, part),
            _ => {}
        }
    }
}

pub fn shrink_inline(text: &mut ir::Inlines, part: f64) {
    for inline in text {
        match inline {
            ir::Inline::Graphic(g) => shrink_one(g, part),
            ir::Inline::Held(blocks) => shrink(blocks, part),
            _ => {}
        }
    }
}

/// Gives the pictures of figures the size they have in a cell this wide.
pub fn fix_size(blocks: &mut [ir::Block], width: f64) {
    for block in blocks {
        match block {
            ir::Block::Figure(figure) if figure.panels.is_empty() => {
                for part in &mut figure.body {
                    if let ir::Block::Graphic(g) = part {
                        if let Some(ir::Size::Relative(share)) = g.width {
                            g.width = Some(ir::Size::Points(share * width));
                        }
                    }
                }
            }
            ir::Block::Align(_, inner) => fix_size(inner, width),
            _ => {}
        }
    }
}

fn shrink_one(graphic: &mut ir::Graphic, part: f64) {
    if let Some(ir::Size::Relative(share)) = &mut graphic.width {
        *share *= part;
    }
}

pub fn image(
    ctx: &mut Ctx,
    elem: &Packed<ImageElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Option<ir::Graphic>> {
    ctx.seen.images += 1;
    let Derived {
        source,
        derived: loaded,
    } = &elem.source;
    let name = match source {
        DataSource::Path(path) => super::file_name(path),
        DataSource::Bytes(_) => None,
    };
    let alt: Option<String> = elem.alt.get_cloned(styles).map(Into::into);
    let passed = alt.as_deref().and_then(|alt| passed_on(ctx, elem, alt));
    let alt = alt.filter(|_| passed.is_none());
    let full = available(ctx, styles);

    let format = match elem.format.get(styles) {
        Smart::Custom(format) => Some(format),
        Smart::Auto => ImageFormat::detect(&loaded.data),
    };
    let extension = match format {
        Some(ImageFormat::Raster(RasterFormat::Exchange(ExchangeFormat::Png))) => Some("png"),
        Some(ImageFormat::Raster(RasterFormat::Exchange(ExchangeFormat::Jpg))) => Some("jpg"),
        Some(ImageFormat::Vector(VectorFormat::Pdf)) if elem.page.get(styles).get() == 1 => {
            Some("pdf")
        }
        _ => None,
    };
    let extension = match passed {
        Some(_) => Some("eps"),
        None => extension,
    };

    // The size it has on the page: what is not given follows from the picture.
    let natural = elem.decode(ctx.engine, styles).ok().map(|image| {
        let scale = 72.0 / image.dpi().unwrap_or(72.0);
        (image.width() * scale, image.height() * scale)
    });
    let aspect = natural.map(|(w, h)| w / h.max(1e-6));
    let resolve =
        |rel: Rel<typst::layout::Length>| rel.rel.get() * full + rel.abs.resolve(styles).to_pt();
    let width = match elem.width.get(styles) {
        Smart::Custom(rel) => Some((resolve(rel), rel.rel.get() > 0.0)),
        Smart::Auto => None,
    };
    let height = match elem.height.get(styles) {
        Sizing::Rel(rel) if rel.rel.get() == 0.0 => Some(rel.abs.resolve(styles).to_pt()),
        _ => None,
    };
    // Cropped or squeezed pictures are only right when Typst sets them.
    let bent = match (width, height, aspect) {
        (Some((w, _)), Some(h), Some(aspect)) if elem.fit.get(styles) != ImageFit::Contain => {
            (w / h.max(1e-6) / aspect - 1.0).abs() > 0.03
        }
        _ => false,
    };

    let Some(extension) = extension.filter(|_| !bent) else {
        let stem = name
            .as_deref()
            .and_then(|n| n.rsplit_once('.'))
            .map(|(stem, _)| stem.to_string());
        let graphic = draw_as(ctx, elem.pack_ref(), styles, locator, stem)?;
        return Ok(graphic.map(|g| ir::Graphic {
            width: width
                .filter(|(_, relative)| *relative)
                .map(|(w, _)| ir::Size::Relative((w / full).min(1.0)))
                .or(g.width),
            alt,
            ..g
        }));
    };

    let size = match (width, height, aspect) {
        (Some((w, true)), None, _) => ir::Size::Relative(w / full),
        (Some((w, _)), None, _) => ir::Size::Points(w),
        (Some((w, _)), Some(h), Some(aspect)) => ir::Size::Points(w.min(h * aspect)),
        (None, Some(h), Some(aspect)) => ir::Size::Points(h * aspect),
        _ => match natural {
            Some((w, _)) if w < 0.98 * full => ir::Size::Points(w),
            _ => ir::Size::Relative(1.0),
        },
    };

    let (name, data) = match passed {
        Some((name, data)) => (Some(name), data),
        None => (name, loaded.data.to_vec()),
    };
    let key = hash128(&data);
    let asset = match ctx.drawn.get(&key) {
        Some(&index) => index,
        None => {
            let stem = match &name {
                Some(name) => name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s),
                None => "image",
            };
            let path = format!("figures/{}.{extension}", stem.replace('.', "-"));
            let index = add_asset(ctx, &path, data, None);
            ctx.assets[index].ratio = aspect.map(|a| 1.0 / a.max(1e-6));
            ctx.drawn.insert(key, index);
            index
        }
    };
    Ok(Some(ir::Graphic {
        asset,
        width: Some(size),
        alt,
    }))
}

/// A picture that Typst cannot read came from LaTeX and goes back to it as it
/// is: `byetex-core` put an empty one there that names the file.
fn passed_on(ctx: &mut Ctx, elem: &Packed<ImageElem>, alt: &str) -> Option<(String, Vec<u8>)> {
    let path = alt.strip_prefix("byetex:file:")?;
    let here = elem.span().id()?;
    let file = here.get().vpath().parent()?.join(path).ok()?;
    let file = RootedPath::new(here.get().root().clone(), file).intern();
    let data = ctx.engine.world.file(file).ok()?;
    let name = path.rsplit('/').next().unwrap_or(path);
    ctx.warn(format!(
        "{name} is passed on as it is; pdfLaTeX needs Ghostscript to show it, so a PDF of it is safer."
    ));
    Some((name.to_string(), data.to_vec()))
}

/// Lays out content and keeps it as a picture. `None` when there is nothing to
/// see.
pub fn draw(
    ctx: &mut Ctx,
    content: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Option<ir::Graphic>> {
    draw_as(ctx, content, styles, locator, None)
}

/// Whether the page shows one drawing here, whatever it is made of.
pub fn is_drawing(ctx: &mut Ctx, content: &Content, styles: StyleChain) -> SourceResult<bool> {
    let paged = TargetElem::target.set(Target::Paged).wrap();
    let region = Size::new(Abs::pt(available(ctx, styles)), Abs::inf());
    let frame = (ctx.engine.library.routines.layout_frame)(
        ctx.engine,
        content,
        Locator::root(),
        styles.chain(&paged),
        Region::new(region, Axes::splat(false)),
    )?;
    Ok(super::joined::is_drawing(&frame))
}

fn draw_as(
    ctx: &mut Ctx,
    content: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
    name: Option<String>,
) -> SourceResult<Option<ir::Graphic>> {
    let paged = TargetElem::target.set(Target::Paged).wrap();
    let locator = locator.next(&content.span());
    let frame = (ctx.engine.library.routines.layout_frame)(
        ctx.engine,
        content,
        locator,
        styles.chain(&paged),
        Region::new(
            Size::new(Abs::pt(available(ctx, styles)), Abs::inf()),
            Axes::splat(false),
        ),
    )?;
    ctx.nodes.push(HtmlNode::Frame(HtmlFrame::new(
        frame.clone(),
        styles,
        content.span(),
    )));
    let Some(frame) = whole(frame) else {
        return Ok(None);
    };
    let width = frame.width().to_pt();
    let height = frame.height().to_pt();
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
            let words = crate::net::Printed::read(&doc).words();
            let data = typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default())?;
            let path = match name {
                Some(stem) => format!("figures/{}.pdf", stem.replace('.', "-")),
                None => "figures/drawing.pdf".to_string(),
            };
            let index = add_asset(ctx, &path, data, Some(width));
            ctx.assets[index].ratio = Some(height / width.max(1e-6));
            ctx.assets[index].words = words;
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

/// Grows a frame so that nothing sticks out of it: labels placed outside their
/// box are common, and a PDF page would cut them off.
fn whole(frame: Frame) -> Option<Frame> {
    let mut ink: Option<(Point, Point)> = None;
    extent(&frame, Transform::identity(), &mut ink);
    let (min, max) = ink?;
    let zero = Abs::zero();
    let (left, top) = (min.x.min(zero), min.y.min(zero));
    let (right, bottom) = (max.x.max(frame.width()), max.y.max(frame.height()));
    let size = Size::new(right - left, bottom - top);
    let fine = |v: Abs| v.to_pt().is_finite() && v.to_pt() >= 0.5;
    if !fine(size.x) || !fine(size.y) {
        return None;
    }
    if (size.x - frame.width()).to_pt() < 0.3 && (size.y - frame.height()).to_pt() < 0.3 {
        return Some(frame);
    }
    let mut out = Frame::soft(size);
    out.push_frame(Point::new(-left, -top), frame);
    Some(out)
}

/// Bounds of what is visible in a frame.
fn extent(frame: &Frame, outer: Transform, ink: &mut Option<(Point, Point)>) {
    let mut add = |ts: Transform, min: Point, max: Point| {
        for corner in [min, max, Point::new(min.x, max.y), Point::new(max.x, min.y)] {
            let p = corner.transform(ts);
            let (lo, hi) = ink.get_or_insert((p, p));
            *lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
            *hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
        }
    };
    let mut groups = Vec::new();
    for (pos, item) in frame.items() {
        let ts = outer.pre_concat(Transform::translate(pos.x, pos.y));
        match item {
            FrameItem::Group(group) => {
                let ts = ts.pre_concat(group.transform);
                if group.clip.is_some() {
                    add(ts, Point::zero(), group.frame.size().to_point());
                } else {
                    groups.push((&group.frame, ts));
                }
            }
            FrameItem::Text(text) => add(
                ts,
                Point::new(Abs::zero(), text.size * -0.8),
                Point::new(text.width(), text.size * 0.25),
            ),
            FrameItem::Shape(shape, _) => {
                let bbox = shape.bbox(true);
                add(ts, bbox.min, bbox.max);
            }
            FrameItem::Image(_, size, _) => add(ts, Point::zero(), size.to_point()),
            FrameItem::Link(..) | FrameItem::Tag(_) => {}
        }
    }
    for (frame, ts) in groups {
        extent(frame, ts, ink);
    }
}

/// Has nearly every sign, and comes with Typst.
const MATHS_FONT: &str = "New Computer Modern Math";

/// Draws the characters that no LaTeX font can be expected to have, one per
/// page, so that each can be set like a letter. Chinese and Japanese ones come
/// from the font family that has most of them, which is returned too.
pub fn glyphs(
    ctx: &mut Ctx,
    front: &ir::Front,
    body: &[ir::Block],
    lang: &str,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<(Option<&'static str>, Option<ir::Glyphs>)> {
    // Every string of the paper shows up in its debug text.
    let mut text = format!("{front:?}{body:?}{:?}", ctx.math_parts);
    let main = crate::rtl::is_language(lang);
    let mut words = crate::rtl::words_in_debug(&text, main);
    for bib in &ctx.bib {
        text.push_str(&bib.text);
        crate::rtl::collect(&bib.text, false, true, &mut words);
    }
    let mut chars: std::collections::BTreeSet<char> = crate::tex::composed(&text)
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
    let mut whole = Vec::new();
    let mut pages = ecow::EcoVec::new();
    let letters = chars.iter().map(|c| (c.to_string(), false));
    for (text, is_word) in letters.chain(words.into_iter().map(|w| (w, true))) {
        let dir = match text.contains(crate::rtl::is_rtl) {
            true => Dir::RTL,
            false => Dir::LTR,
        };
        let content = TextElem::packed(text.clone())
            .set(TextElem::dir, TextDir(Smart::Custom(dir)))
            .set(TextElem::size, TextSize(Abs::pt(10.0).into()))
            .set(TextElem::top_edge, TopEdge::Length(Abs::pt(10.0).into()))
            .set(
                TextElem::bottom_edge,
                BottomEdge::Length(Abs::pt(-2.5).into()),
            );
        // Typst does not always find the maths font by itself, or finds signs
        // that do not match it first.
        let sign = text
            .chars()
            .all(|c| matches!(c, '\u{2190}'..='\u{23ff}' | '\u{27c0}'..='\u{2bff}'));
        let maths = content
            .clone()
            .set(TextElem::font, FontList(vec![FontFamily::new(MATHS_FONT)]));
        let mut drawn = None;
        let fonts = if sign {
            [maths, content]
        } else {
            [content, maths]
        };
        for content in fonts {
            let frame = (ctx.engine.library.routines.layout_frame)(
                ctx.engine,
                &content,
                locator.next(&content.span()),
                styles,
                Region::new(
                    Size::new(Abs::pt(400.0), Abs::pt(100.0)),
                    Axes::splat(false),
                ),
            )?;
            if has_glyphs(&frame) && frame.width().to_pt() >= 0.1 {
                let frame = fitted(frame);
                drawn = Some(match text.contains(crate::rtl::is_shaped) {
                    true => frame,
                    false => widened(frame),
                });
                break;
            }
        }
        let Some(frame) = drawn else { continue };
        if is_word {
            whole.push(text);
        } else {
            found.extend(text.chars());
        }
        pages.push(Page {
            frame,
            bleed: Sides::splat(Abs::zero()),
            fill: Smart::Custom(None),
            numbering: None,
            supplement: Content::empty(),
            number: (found.len() + whole.len()) as u64,
        });
    }
    if pages.is_empty() {
        return Ok((cjk, None));
    }
    let doc = PagedDocument::new(pages, DocumentInfo::default());
    let data = typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default())?;
    let asset = add_asset(ctx, "figures/letters.pdf", data, None);
    let glyphs = ir::Glyphs {
        chars: found,
        words: whole,
        asset,
    };
    Ok((cjk, Some(glyphs)))
}

/// Makes a sign smaller that is too tall for its page.
fn fitted(frame: Frame) -> Frame {
    let line = Abs::pt(10.0);
    let (mut up, mut down) = (line, Abs::pt(2.5));
    reach(&frame, -line, &mut up, &mut down);
    let share = (line / up).min(Abs::pt(2.5) / down);
    if !(0.05..0.97).contains(&share) {
        return frame;
    }
    let mut out = Frame::soft(Size::new(frame.width() * share, frame.height()));
    let mut inner = frame;
    inner.transform(Transform::scale(Ratio::new(share), Ratio::new(share)));
    out.push_frame(Point::with_y(line * (1.0 - share)), inner);
    out
}

/// Gives room to marks that stand out at the sides of the page.
fn widened(frame: Frame) -> Frame {
    fn sides(frame: &Frame, at: Abs, left: &mut Abs, right: &mut Abs) {
        for (pos, item) in frame.items() {
            match item {
                FrameItem::Text(text) => {
                    let ink = text.bbox();
                    left.set_min(at + pos.x + ink.min.x);
                    right.set_max(at + pos.x + ink.max.x);
                }
                FrameItem::Group(group) => sides(&group.frame, at + pos.x, left, right),
                _ => {}
            }
        }
    }
    let (mut left, mut right) = (Abs::zero(), frame.width());
    sides(&frame, Abs::zero(), &mut left, &mut right);
    // Letters may touch the edge a little.
    let slack = Abs::pt(0.5);
    if left > -slack && right < frame.width() + slack {
        return frame;
    }
    let mut out = Frame::soft(Size::new(right - left, frame.height()));
    out.push_frame(Point::with_x(-left), frame);
    out
}

/// How far the letters of a frame reach above and below the line.
fn reach(frame: &Frame, at: Abs, up: &mut Abs, down: &mut Abs) {
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Text(text) => {
                // Its `max` is the top.
                let ink = text.bbox();
                up.set_max(-(at + pos.y + ink.max.y));
                down.set_max(at + pos.y + ink.min.y);
            }
            FrameItem::Group(group) => reach(&group.frame, at + pos.y, up, down),
            _ => {}
        }
    }
}

/// Whether some font had all the characters of a drawn text.
fn has_glyphs(frame: &Frame) -> bool {
    frame.items().all(|(_, item)| match item {
        // Some fonts have an empty box for signs that they lack.
        FrameItem::Text(text) => {
            text.glyphs.iter().all(|g| g.id != 0) && !text.bbox().size().y.approx_eq(Abs::zero())
        }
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
    // Many disks do not tell `Fig.png` from `fig.png`.
    while ctx
        .assets
        .iter()
        .any(|a| a.path.eq_ignore_ascii_case(&name))
    {
        let (stem, ext) = clean.rsplit_once('.').unwrap_or((&clean, "bin"));
        name = format!("{stem}-{n}.{ext}");
        n += 1;
    }
    ctx.assets.push(ir::Asset {
        path: name,
        data,
        width_pt,
        ratio: None,
        words: String::new(),
    });
    ctx.assets.len() - 1
}
