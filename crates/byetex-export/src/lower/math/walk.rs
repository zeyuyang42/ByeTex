//! Walks realized maths content, mirroring `typst-library/src/math/ir`.

use std::sync::Arc;

use codex::styling::{to_style, MathStyle, MathVariant};
use typst::diag::SourceResult;
use typst::foundations::{Content, NativeElement, Packed, Resolve, Smart, StyleChain, SymbolElem};
use typst::introspection::{MetadataElem, SplitLocator, TagElem};
use typst::layout::grid::resolve::CellGrid;
use typst::layout::{BoxElem, Em, GridElem, HElem, HideElem, Rel, Spacing};
use typst::math::*;
use typst::model::{EmphElem, FootnoteElem, LinkElem, RefElem, StrongElem, TableElem};
use typst::routines::{Arenas, RealizationKind};
use typst::text::{
    BottomEdge, BottomEdgeMetric, LinebreakElem, RawElem, SmallcapsElem, SpaceElem, TextElem,
    TextSize, TopEdge, TopEdgeMetric,
};
use typst::utils::default_math_class;
use typst::visualize::{Paint, RectElem};
use typst_html::HtmlElem;
use unicode_math_class::MathClass;
use unicode_segmentation::UnicodeSegmentation;

use super::item::*;
use super::symbols::{self, Alphabet, Glyph};
use crate::ir::{self, Break, BreakKind, Inline};
use crate::lower::{end_of, started, Ctx, Look};
use crate::tex;

type Out = Vec<Raw>;

/// Realizes content and appends its pieces.
pub fn walk(
    ctx: &mut Ctx,
    content: &Content,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    let arenas = Arenas::default();
    let mut locator = locator.next(&content.span()).split();
    let pairs = (ctx.engine.library.routines.realize)(
        RealizationKind::Math,
        ctx.engine,
        &mut locator,
        &arenas,
        content,
        styles,
    )?;
    let mut i = 0;
    while i < pairs.len() {
        let (child, styles) = pairs[i];
        if let Some(tag) = child.to_packed::<TagElem>() {
            ctx.tag(&tag.tag);
            if let Some(elem) = started(child) {
                if elem.is::<MetadataElem>() {
                    out.push(Raw::Marker);
                } else if is_reference(elem) {
                    if let Some(end) = elem.location().and_then(|l| end_of(&pairs, i + 1, l)) {
                        if elem.is::<RefElem>() {
                            // Its show rule may print less than `Equation 1`.
                            let mut inlines = Vec::new();
                            let inside = &pairs[i + 1..end];
                            crate::lower::inline::semantic(
                                ctx,
                                elem,
                                inside,
                                styles,
                                &mut locator,
                                &mut inlines,
                            )?;
                            set_part(ctx, inlines, styles, out);
                        } else {
                            element(ctx, elem, &mut locator, styles, out)?;
                        }
                        for (inner, _) in &pairs[i + 1..=end] {
                            if let Some(tag) = inner.to_packed::<TagElem>() {
                                ctx.tag(&tag.tag);
                            }
                        }
                        i = end;
                    }
                }
            }
        } else {
            element(ctx, child, &mut locator, styles, out)?;
        }
        i += 1;
    }
    Ok(())
}

fn is_reference(elem: &Content) -> bool {
    elem.is::<RefElem>() || elem.is::<typst::model::CiteGroup>() || elem.is::<FootnoteElem>()
}

fn env(styles: StyleChain) -> Env {
    Env {
        size: styles.get(EquationElem::size),
        color: Look::of(styles).color,
    }
}

/// Content that stands on its own, such as a numerator. Rows and alignment
/// points inside it are kept as a small array.
fn group(
    ctx: &mut Ctx,
    content: &Content,
    locator: &mut SplitLocator,
    styles: StyleChain,
    around: Env,
) -> SourceResult<Group> {
    let mut raw = Vec::new();
    walk(ctx, content, locator, styles, &mut raw)?;
    if let [Raw::Item(item)] = raw.as_mut_slice() {
        name(item);
    }
    Ok(close(raw, around))
}

/// The word in `sqrt("area")` is a quantity: a bold caption leaves it alone.
fn name(item: &mut Item) {
    let Body::Text { look, plain, .. } = &item.body else {
        return;
    };
    let word = !plain.is_empty() && plain.chars().all(|c| c.is_ascii_alphabetic());
    if word && *look == TextLook::default() {
        item.body = Body::Tex(format!("\\mathrm{{{plain}}}"));
    }
}

/// Finishes pieces that may hold line breaks.
pub fn close(raw: Vec<Raw>, around: Env) -> Group {
    if !raw.iter().any(|r| matches!(r, Raw::Break)) {
        return finish(raw, around);
    }
    let rows = split(raw, around);
    let aligned = rows.iter().any(|r| r.cells.len() > 1);
    let small = around.size <= MathSize::Script;
    let name = match (small, aligned) {
        (true, false) => "substack",
        (false, false) => "gathered",
        (_, true) => "aligned",
    };
    let lines: Vec<String> = rows.iter().map(Row::tex).collect();
    let tex = if name == "substack" {
        format!("\\substack{{{}}}", lines.join(" \\\\ "))
    } else {
        format!(
            "\\begin{{{name}}}{}\\end{{{name}}}",
            super::matrix::rows(&lines)
        )
    };
    let height = rows.len() as f32 * 1.3 * scale(around.size);
    Group {
        tex,
        extent: Extent::new(
            rows.iter().map(Row::width).fold(0.0, f32::max),
            height / 2.0 + AXIS,
            height / 2.0 - AXIS,
        ),
        len: 1,
        dangling: false,
        open: false,
        after_tall: false,
        ..Group::default()
    }
}

/// One row of a display.
#[derive(Debug, Default)]
pub struct Row {
    pub cells: Vec<Group>,
    pub label: Option<String>,
    /// Something invisible was put here, e.g. a "no number" mark.
    pub marked: bool,
    /// Marks for the whole display, from `byetex-core`.
    pub marks: Vec<Mark>,
}

/// What Typst has no words for, in formulas that were LaTeX before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    /// Every row has its own number.
    Rows,
    /// Numbers go `(1a)`, `(1b)`, …; this many letters are gone already.
    Letter(u8),
    /// This row has a number that the author typed, `\tag`.
    Tag(String),
    /// `#h(1fr)`: what follows was meant for the margin.
    Fill,
}

fn from_hex(hex: &str) -> Option<String> {
    let bytes: Option<Vec<u8>> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect();
    String::from_utf8(bytes?).ok()
}

impl Row {
    pub fn tex(&self) -> String {
        let mut out = String::new();
        for (i, cell) in self.cells.iter().enumerate() {
            if i > 0 {
                let tight = cell.tex.is_empty() || i % 2 == 1 && cell.dangling;
                out.push_str(if tight { " &" } else { " & " });
            }
            out.push_str(&cell.tex);
            // `x = & y`: TeX would set `=` without its right-hand space.
            if cell.open && i % 2 == 0 && i + 1 < self.cells.len() {
                out.push_str("{}");
            }
        }
        out.trim().to_string()
    }

    pub fn width(&self) -> f32 {
        let signs = self.cells.iter().skip(1).filter(|c| c.dangling).count();
        let cells: f32 = self.cells.iter().map(|c| c.extent.width).sum();
        // The room before the `=` in `x &= y`.
        cells + 0.5 * signs as f32
    }

    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(|c| c.tex.is_empty())
    }
}

/// `"s.t." & x` keeps its space.
fn space_at_points(raw: &mut [Raw]) {
    let mut points = 0;
    for i in 0..raw.len() {
        match raw[i] {
            Raw::Break => points = 0,
            Raw::Align => {
                points += 1;
                let next = raw[i + 1..].iter().find(|r| !matches!(r, Raw::Space));
                let plain = next.and_then(Raw::item).is_some_and(|item| {
                    matches!(
                        item.class,
                        MathClass::Normal | MathClass::Alphabetic | MathClass::Opening
                    )
                });
                if points % 2 == 0 || !plain || i < 2 || !matches!(raw[i - 1], Raw::Space) {
                    continue;
                }
                if let Raw::Item(item) = &mut raw[i - 2] {
                    if let Body::Text { after, .. } = &mut item.body {
                        *after = true;
                    }
                }
            }
            _ => {}
        }
    }
}

/// Splits pieces at line breaks and alignment points.
pub fn split(raw: Vec<Raw>, around: Env) -> Vec<Row> {
    split_cells(raw, around, false)
}

/// `apart`: columns have room between them, so that no space is needed there.
pub fn split_cells(raw: Vec<Raw>, around: Env, apart: bool) -> Vec<Row> {
    let mut raw = raw;
    if !apart {
        space_at_points(&mut raw);
    }
    let mut rows = Vec::new();
    let mut row = Row::default();
    let mut cell = Vec::new();
    let mut spaced = false;
    for piece in raw {
        match piece {
            Raw::Break => {
                row.cells.push(finish(std::mem::take(&mut cell), around));
                rows.push(std::mem::take(&mut row));
            }
            Raw::Align => {
                spaced = !apart && matches!(cell.last(), Some(Raw::Space));
                row.cells.push(finish(std::mem::take(&mut cell), around));
            }
            Raw::Label(label) => row.label = Some(label),
            Raw::Marker => row.marked = true,
            Raw::Mark(mark) => row.marks.push(mark),
            mut other => {
                // `x &"if" y` keeps its space.
                if let (true, true, Raw::Item(item)) = (spaced, cell.is_empty(), &mut other) {
                    if let Body::Text { before, .. } = &mut item.body {
                        // Pairs of columns stand apart anyway.
                        *before = row.cells.len() % 2 == 1
                            && row.cells.last().is_some_and(|c| c.len > 0 && !c.open);
                    }
                }
                if !matches!(other, Raw::Space) {
                    spaced = false;
                }
                if !(cell.is_empty() && matches!(other, Raw::Space)) {
                    cell.push(other);
                }
            }
        }
    }
    row.cells.push(finish(cell, around));
    rows.push(row);
    rows.retain(|r| !r.is_empty());
    rows
}

/// Pushes a piece made of finished LaTeX.
fn push(out: &mut Out, tex: String, class: MathClass, styles: StyleChain, extent: Extent) {
    out.push(Raw::Item(Box::new(made(tex, class, styles, extent))));
}

fn made(tex: String, class: MathClass, styles: StyleChain, extent: Extent) -> Item {
    let Env { size, color } = env(styles);
    let mut item = Item::new(Body::Tex(tex), class, size, color);
    item.extent = extent;
    item
}

/// Text-level content inside maths, printed by the writer.
fn part(ctx: &mut Ctx, inlines: ir::Inlines) -> String {
    let index = match ctx
        .math_parts
        .iter()
        .position(|p| format!("{p:?}") == format!("{inlines:?}"))
    {
        Some(index) => index,
        None => {
            ctx.math_parts.push(inlines);
            ctx.math_parts.len() - 1
        }
    };
    format!("{}{index}{}", ir::MATH_PART, ir::MATH_PART_END)
}

fn element(
    ctx: &mut Ctx,
    elem: &Content,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    let here = env(styles);
    let unit = scale(here.size);
    if let Some(elem) = elem.to_packed::<SymbolElem>() {
        symbol(ctx, elem, locator, styles, out)?;
    } else if elem.is::<SpaceElem>() {
        out.push(Raw::Space);
    } else if let Some(elem) = elem.to_packed::<TextElem>() {
        let double = styles.get(EquationElem::variant) == Some(MathVariant::DoubleStruck);
        // Fonts of LaTeX have only a double-struck one.
        if double && elem.text != "1" && elem.text.chars().all(|c| c.is_ascii_digit()) {
            for c in elem.text.chars() {
                let sign = to_style(c, MathStyle::DoubleStruck).collect::<ecow::EcoString>();
                draw(ctx, &SymbolElem::packed(sign), locator, styles, out)?;
            }
            return Ok(());
        }
        text(ctx, &elem.text, styles, out);
    } else if let Some(elem) = elem.to_packed::<AttachElem>() {
        attach(ctx, elem, locator, styles, out)?;
    } else if let Some(elem) = elem.to_packed::<LrElem>() {
        fence(ctx, elem, locator, styles, out)?;
    } else if let Some(elem) = elem.to_packed::<OpElem>() {
        operator(ctx, elem, locator, styles, out)?;
    } else if let Some(elem) = elem.to_packed::<HElem>() {
        if let Spacing::Rel(rel) = elem.amount {
            let size = styles.resolve(TextElem::size);
            let em = rel.abs.resolve(styles).to_pt() / size.to_pt().max(0.1);
            // Even a space of zero counts: it turns the automatic one off.
            out.push(Raw::Skip {
                em: em as f32,
                weak: elem.weak.get(styles) && em != 0.0,
            });
        } else {
            out.push(Raw::Mark(Mark::Fill));
        }
    } else if elem.is::<AlignPointElem>() {
        out.push(Raw::Align);
    } else if elem.is::<LinebreakElem>() {
        out.push(Raw::Break);
    } else if let Some(elem) = elem.to_packed::<PrimesElem>() {
        let mut item = made(
            "\\prime".into(),
            MathClass::Normal,
            styles,
            Extent::default(),
        );
        item.primes = elem.count;
        out.push(Raw::Item(Box::new(item)));
    } else if let Some(elem) = elem.to_packed::<ClassElem>() {
        class(ctx, elem, locator, styles, out)?;
    } else if let Some(elem) = elem.to_packed::<FracElem>() {
        fraction(ctx, elem, locator, styles, out)?;
    } else if let Some(elem) = elem.to_packed::<BinomElem>() {
        let num = style_for_numerator(styles);
        let den = style_for_denominator(styles);
        let (num, den) = (styles.chain(&num), styles.chain(&den));
        let upper = group(ctx, &elem.upper, locator, num, env(num))?;
        let mut lower = Vec::new();
        for content in &elem.lower {
            lower.push(group(ctx, content, locator, den, env(den))?);
        }
        let below: Vec<String> = lower.iter().map(|g| g.tex.clone()).collect();
        let args = format!("{{{}}}{{{}}}", upper.tex, below.join(", "));
        let mut extent = stacked(&upper, &lower[..1.min(lower.len())], unit);
        extent.width += 0.8 * unit;
        let mut item = made(format!("\\binom{args}"), MathClass::Normal, styles, extent);
        item.sized = Some((format!("\\dbinom{args}"), format!("\\tbinom{args}")));
        out.push(Raw::Item(Box::new(item)));
    } else if let Some(elem) = elem.to_packed::<RootElem>() {
        let body = group(ctx, &elem.radicand, locator, styles, here)?;
        let mut tex = "\\sqrt".to_string();
        if let Some(index) = elem.index.get_ref(styles) {
            let small = EquationElem::size.set(MathSize::ScriptScript).wrap();
            let small = styles.chain(&small);
            let index = group(ctx, index, locator, small, env(small))?;
            if index.tex.contains(']') {
                tex.push_str(&format!("[{{{}}}]", index.tex));
            } else {
                tex.push_str(&format!("[{}]", index.tex));
            }
        }
        tex.push_str(&format!("{{{}}}", body.tex));
        let mut extent = body.extent;
        extent.width += 0.85 * unit;
        extent.up += 0.2 * unit;
        push(out, tex, MathClass::Normal, styles, extent);
    } else if let Some(elem) = elem.to_packed::<AccentElem>() {
        accent(ctx, elem, locator, styles, out)?;
    } else if let Some(elem) = elem.to_packed::<UnderlineElem>() {
        wrap(ctx, "\\underline", &elem.body, locator, styles, out)?;
    } else if let Some(elem) = elem.to_packed::<OverlineElem>() {
        wrap(ctx, "\\overline", &elem.body, locator, styles, out)?;
    } else if let Some(elem) = elem.to_packed::<UnderbraceElem>() {
        let note = elem.annotation.get_ref(styles).as_ref();
        spread(
            ctx,
            "\\underbrace",
            true,
            &elem.body,
            note,
            locator,
            styles,
            out,
        )?;
    } else if let Some(elem) = elem.to_packed::<OverbraceElem>() {
        let note = elem.annotation.get_ref(styles).as_ref();
        spread(
            ctx,
            "\\overbrace",
            false,
            &elem.body,
            note,
            locator,
            styles,
            out,
        )?;
    } else if let Some(elem) = elem.to_packed::<UnderbracketElem>() {
        let note = elem.annotation.get_ref(styles).as_ref();
        spread(
            ctx,
            "\\underbracket",
            true,
            &elem.body,
            note,
            locator,
            styles,
            out,
        )?;
    } else if let Some(elem) = elem.to_packed::<OverbracketElem>() {
        let note = elem.annotation.get_ref(styles).as_ref();
        spread(
            ctx,
            "\\overbracket",
            false,
            &elem.body,
            note,
            locator,
            styles,
            out,
        )?;
    } else if let Some(elem) = elem.to_packed::<UnderparenElem>() {
        let note = elem.annotation.get_ref(styles).as_ref();
        spread(
            ctx,
            "\\underparen",
            true,
            &elem.body,
            note,
            locator,
            styles,
            out,
        )?;
    } else if let Some(elem) = elem.to_packed::<OverparenElem>() {
        let note = elem.annotation.get_ref(styles).as_ref();
        spread(
            ctx,
            "\\overparen",
            false,
            &elem.body,
            note,
            locator,
            styles,
            out,
        )?;
    } else if let Some(elem) = elem.to_packed::<UndershellElem>() {
        let note = elem.annotation.get_ref(styles).as_ref();
        spread(
            ctx,
            "\\undershell",
            true,
            &elem.body,
            note,
            locator,
            styles,
            out,
        )?;
    } else if let Some(elem) = elem.to_packed::<OvershellElem>() {
        let note = elem.annotation.get_ref(styles).as_ref();
        spread(
            ctx,
            "\\overshell",
            false,
            &elem.body,
            note,
            locator,
            styles,
            out,
        )?;
    } else if let Some(elem) = elem.to_packed::<CancelElem>() {
        let command = if elem.cross.get(styles) {
            "\\xcancel"
        } else if elem.inverted.get(styles) {
            "\\bcancel"
        } else {
            "\\cancel"
        };
        let paint = elem.stroke.get_cloned(styles).paint;
        let color = match paint {
            Smart::Custom(Paint::Solid(color)) => Some(crate::lower::rgb(&color)),
            _ => None,
        };
        wrap(ctx, command, &elem.body, locator, styles, out)?;
        if let (Some(c), Some(Raw::Item(item))) = (color, out.last_mut()) {
            if color != env(styles).color {
                let own = format!("\\color[HTML]{{{:02X}{:02X}{:02X}}}", c.r, c.g, c.b);
                let tex = item.tex();
                item.body = Body::Tex(format!("{{\\renewcommand{{\\CancelColor}}{{{own}}}{tex}}}"));
            }
        }
    } else if let Some(elem) = elem.to_packed::<LimitsElem>() {
        let mut item = single(ctx, &elem.body, locator, styles)?;
        item.limits = if elem.inline.get(styles) {
            Limits::Always
        } else {
            Limits::Display
        };
        out.push(Raw::Item(Box::new(item)));
    } else if let Some(elem) = elem.to_packed::<ScriptsElem>() {
        let mut item = single(ctx, &elem.body, locator, styles)?;
        item.limits = Limits::Never;
        out.push(Raw::Item(Box::new(item)));
    } else if let Some(elem) = elem.to_packed::<StretchElem>() {
        let mut item = single(ctx, &elem.body, locator, styles)?;
        item.stretched = true;
        let size = elem.size.get(styles);
        let em = styles.resolve(TextElem::size).to_pt();
        let abs = size.abs.resolve(styles).to_pt() / em.max(1.0);
        item.length = size.rel.get() as f32 * item.extent.width + abs as f32;
        if item.length > 1.2 * item.extent.width {
            if let Some(command) = item.symbol.and_then(extensible) {
                item.body = Body::Tex(format!("{command}{{{}}}", padded("", 0.0, item.length)));
            }
        }
        out.push(Raw::Item(Box::new(item)));
    } else if let Some(elem) = elem.to_packed::<MidElem>() {
        let start = out.len();
        // `math.mid("|")`
        let sign = elem.body.to_packed::<TextElem>().and_then(|t| {
            let mut chars = t.text.chars();
            chars.next().filter(|_| chars.next().is_none())
        });
        match sign {
            Some(sign) => walk(ctx, &SymbolElem::packed(sign), locator, styles, out)?,
            None => walk(ctx, &elem.body, locator, styles, out)?,
        }
        for piece in &mut out[start..] {
            if let Raw::Item(item) = piece {
                item.middle = true;
                item.class = MathClass::Relation;
                item.rclass = MathClass::Relation;
            }
        }
    } else if let Some(elem) = elem.to_packed::<MatElem>() {
        super::matrix::mat(ctx, elem, locator, styles, out)?;
    } else if let Some(elem) = elem.to_packed::<VecElem>() {
        super::matrix::vec(ctx, elem, locator, styles, out)?;
    } else if let Some(elem) = elem.to_packed::<CasesElem>() {
        super::matrix::cases(ctx, elem, locator, styles, out)?;
    } else if let Some(elem) = elem.to_packed::<HideElem>() {
        wrap(ctx, "\\phantom", &elem.body, locator, styles, out)?;
    } else if let Some(c) = crate::lower::inline::in_circle(elem, styles) {
        text(ctx, c.encode_utf8(&mut [0; 4]), styles, out);
    } else if let Some(elem) = elem.to_packed::<BoxElem>() {
        boxed(ctx, elem, locator, styles, out)?;
    } else if let Some(elem) = elem.to_packed::<RectElem>() {
        let plain = elem.width.get(styles).is_auto() && elem.fill.get_ref(styles).is_none();
        match elem.body.get_ref(styles) {
            Some(body) if plain => frame(ctx, body, locator, styles, out)?,
            _ => draw(ctx, elem.pack_ref(), locator, styles, out)?,
        }
    } else if let Some(grid) = grid_of(elem) {
        if !super::matrix::table(ctx, &grid, locator, styles, out)? {
            draw(ctx, elem, locator, styles, out)?;
        }
    } else if let Some(elem) = elem.to_packed::<HtmlElem>() {
        if let Some(body) = elem.body.get_ref(styles) {
            wrapped(ctx, body, locator, styles, out)?;
        }
    } else if is_reference(elem) {
        wrapped(ctx, elem, locator, styles, out)?;
    } else if elem.is::<MetadataElem>() || elem.is::<typst::layout::PlaceElem>() {
        // Nothing to see.
    } else {
        draw(ctx, elem, locator, styles, out)?;
    }
    Ok(())
}

/// The cells of a table or grid in a formula.
fn grid_of(elem: &Content) -> Option<Arc<CellGrid>> {
    match (elem.to_packed::<TableElem>(), elem.to_packed::<GridElem>()) {
        (Some(table), _) => table.grid.clone(),
        (_, Some(grid)) => grid.grid.clone(),
        _ => None,
    }
}

/// Text-level elements, which reach us in a wrapper (see `engine`).
fn wrapped(
    ctx: &mut Ctx,
    body: &Content,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    if let Some(elem) = body.to_packed::<EquationElem>() {
        return walk(ctx, &elem.body, locator, styles, out);
    }
    if let Some(elem) = body.to_packed::<StrongElem>() {
        let bold = EquationElem::bold.set(true).wrap();
        return walk(ctx, &elem.body, locator, styles.chain(&bold), out);
    }
    // Maths fonts have neither italics nor small capitals of this kind, so
    // Typst prints plain letters.
    if let Some(elem) = body.to_packed::<EmphElem>() {
        let italic = EquationElem::italic.set(Some(true)).wrap();
        let slanted = styles.chain(&italic);
        let styles = if text_font(styles) { slanted } else { styles };
        return walk(ctx, &elem.body, locator, styles, out);
    }
    if let Some(elem) = body.to_packed::<SmallcapsElem>() {
        return walk(ctx, &elem.body, locator, styles, out);
    }
    // Typst decorates and raises words, but no signs of a formula.
    if let Some(inner) = decorated(body).filter(|inner| only_signs(inner)) {
        return walk(ctx, inner, locator, styles, out);
    }
    if body.is::<RawElem>() {
        let raw = crate::lower::raw_text(body);
        if let Some(name) = raw.strip_prefix('<').and_then(|r| r.strip_suffix('>')) {
            let ok = |c: char| c.is_alphanumeric() || "-_:.".contains(c);
            if name == "equate:revoke" {
                out.push(Raw::Marker);
                return Ok(());
            }
            if let Some(mark) = name.strip_prefix("byetex:") {
                let letter = mark.strip_prefix("letter.").and_then(|n| n.parse().ok());
                let tag = mark.strip_prefix("tag.").and_then(from_hex);
                out.push(Raw::Mark(match (letter, tag) {
                    (Some(letter), _) => Mark::Letter(letter),
                    (_, Some(tag)) => Mark::Tag(tag),
                    _ => Mark::Rows,
                }));
                return Ok(());
            }
            if !name.is_empty() && name.chars().all(ok) {
                out.push(Raw::Label(name.to_string()));
                return Ok(());
            }
        }
        let mono = EquationElem::variant
            .set(Some(MathVariant::Monospace))
            .wrap();
        text(ctx, &raw, styles.chain(&mono), out);
        return Ok(());
    }
    if let Some(elem) = body.to_packed::<LinkElem>() {
        // A link around symbols is just the symbols.
        let mut inner = Vec::new();
        walk(ctx, &elem.body, locator, styles, &mut inner)?;
        if !inner
            .iter()
            .filter_map(Raw::item)
            .all(|i| matches!(i.body, Body::Text { .. }))
        {
            out.extend(inner);
            return Ok(());
        }
    }
    if crate::lower::inline::handles(body) {
        let mut inlines = Vec::new();
        crate::lower::inline::element(ctx, body, styles, locator, &mut inlines)?;
        set_part(ctx, inlines, styles, out);
        return Ok(());
    }
    walk(ctx, body, locator, styles, out)
}

/// What a line, a mark or a raised position applies to.
fn decorated(body: &Content) -> Option<&Content> {
    use typst::text::{HighlightElem, OverlineElem, StrikeElem, SubElem, SuperElem, UnderlineElem};
    if let Some(elem) = body.to_packed::<UnderlineElem>() {
        return Some(&elem.body);
    }
    if let Some(elem) = body.to_packed::<HighlightElem>() {
        return Some(&elem.body);
    }
    if let Some(elem) = body.to_packed::<OverlineElem>() {
        return Some(&elem.body);
    }
    if let Some(elem) = body.to_packed::<StrikeElem>() {
        return Some(&elem.body);
    }
    if let Some(elem) = body.to_packed::<SuperElem>() {
        return Some(&elem.body);
    }
    Some(&body.to_packed::<SubElem>()?.body)
}

fn only_signs(content: &Content) -> bool {
    match content.to_packed::<TextElem>() {
        Some(text) => text.text.chars().all(|c| c.is_ascii_digit()),
        None => content.is::<EquationElem>() || content.is::<SymbolElem>(),
    }
}

/// Puts text-level content into the formula.
fn set_part(ctx: &mut Ctx, inlines: ir::Inlines, styles: StyleChain, out: &mut Out) {
    if inlines.is_empty() {
        return;
    }
    let is_note = matches!(inlines.as_slice(), [Inline::Footnote { .. }]);
    let tex = part(ctx, inlines);
    let tex = if is_note {
        tex
    } else {
        format!("\\text{{{tex}}}")
    };
    let extent = Extent::new(2.0, 0.7, 0.2);
    let mut item = made(tex, MathClass::Alphabetic, styles, extent);
    item.spaced = !is_note;
    out.push(Raw::Item(Box::new(item)));
}

/// Content reduced to one piece, for elements that act on "the" base.
fn single(
    ctx: &mut Ctx,
    content: &Content,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<Item> {
    let mut raw = Vec::new();
    walk(ctx, content, locator, styles, &mut raw)?;
    raw.retain(|r| !matches!(r, Raw::Marker | Raw::Label(_) | Raw::Mark(_)));
    if let [Raw::Item(item)] = raw.as_slice() {
        return Ok((**item).clone());
    }
    let fenced = matches!((raw.first(), raw.last()), (Some(Raw::Item(a)), Some(Raw::Item(b)))
        if a.class == MathClass::Opening && b.rclass == MathClass::Closing);
    let last = raw
        .iter()
        .rev()
        .find_map(Raw::item)
        .map(|i| (i.rclass, i.scripts, i.extent, (i.size, i.color)));
    let ends = (
        raw.iter().find_map(Raw::item).map(|i| i.class),
        last.map(|l| l.0),
    );
    let body = close(raw, env(styles));
    // TeX hangs scripts on the last symbol, which is fine when that is as tall
    // as the whole.
    let level = last.is_some_and(|l| {
        l.0 != MathClass::Large
            && l.1 == (false, false)
            && (l.2.up - body.extent.up).abs() < 0.1
            && (l.2.down - body.extent.down).abs() < 0.1
            && l.3 == (env(styles).size, env(styles).color)
    });
    let closed = last.is_some_and(|l| l.0 == MathClass::Closing && l.1 == (false, false));
    // `\mathrm{SO}` is a group already.
    let word = body.tex.strip_prefix("\\mathrm{").is_some_and(|rest| {
        rest.strip_suffix('}')
            .is_some_and(|name| name.chars().all(|c| c.is_ascii_alphanumeric()))
    });
    let tex = if fenced || level || closed || word || body.len == 0 {
        body.tex
    } else {
        format!("{{{}}}", body.tex)
    };
    let mut item = made(tex, MathClass::Normal, styles, body.extent);
    if fenced {
        item.class = MathClass::Opening;
        item.rclass = MathClass::Closing;
    } else if closed || level {
        if ends.0 == Some(MathClass::Large) {
            item.class = MathClass::Large;
        }
        if ends.1 == Some(MathClass::Closing) {
            item.rclass = MathClass::Closing;
        }
    }
    Ok(item)
}

/// Whether the author chose a font for text here, which has italics.
fn text_font(styles: StyleChain) -> bool {
    let first = styles.get_ref(TextElem::font).into_iter().next();
    first.is_some_and(|f| !f.as_str().contains("math"))
}

fn style_of(styles: StyleChain, c: char, italic: Option<bool>) -> MathStyle {
    let bold = styles.get(EquationElem::bold) || Look::of(styles).bold;
    MathStyle::select(c, styles.get(EquationElem::variant), bold, italic)
}

fn symbol(
    ctx: &mut Ctx,
    elem: &Packed<SymbolElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    for cluster in elem.text.graphemes(true) {
        let mut chars = cluster.chars();
        let Some(c) = chars.next().map(narrow) else {
            continue;
        };
        if symbols::is_nothing(c) {
            continue;
        }
        let rest: Vec<char> = chars.collect();
        // A mark on its own belongs to the letter before it.
        if symbols::is_mark(c) && rest.is_empty() && mark_last(out, c) {
            continue;
        }
        let marked = rest.iter().any(|c| symbols::is_mark(*c));
        // Two kinds of dots must not become one.
        let larger = symbols::larger(c, |other| ctx.shapes.contains(&other));
        let item = match (character(c, &rest, styles), larger) {
            (Some(mut item), Some(tex)) if rest.is_empty() => {
                item.body = Body::Tex(tex.into());
                Some(item)
            }
            (item, _) => item.filter(|_| !taken(ctx, c)),
        };
        match item {
            // Letters of other scripts, as running text has them.
            None if c.is_alphabetic()
                && !marked
                && !matches!(c, '\u{1d400}'..='\u{1d7ff}')
                && symbols::glyph(c, MathStyle::Plain) == Glyph::Unknown =>
            {
                let tex = format!("\\text{{{}}}", plain_words(ctx, cluster));
                let extent = Extent::new(0.8 * scale(env(styles).size), 0.7, 0.2);
                push(out, tex, MathClass::Alphabetic, styles, extent);
            }
            Some(item) => out.push(Raw::Item(Box::new(item))),
            None => {
                let content = SymbolElem::packed(ecow::EcoString::from(cluster));
                draw(ctx, &content, locator, styles, out)?;
                if let Some(Raw::Item(item)) = out.last_mut() {
                    item.spaced = false;
                    let class = default_math_class(c).unwrap_or(MathClass::Normal);
                    classify(item, c, class);
                    item.native = Native::Beside;
                    let command = match class {
                        MathClass::Relation => "\\mathrel",
                        MathClass::Binary | MathClass::Vary => "\\mathbin",
                        MathClass::Opening => "\\mathopen",
                        MathClass::Closing => "\\mathclose",
                        MathClass::Large => {
                            item.native = Native::Operator(true);
                            "\\mathop"
                        }
                        _ => "",
                    };
                    if !command.is_empty() {
                        item.body = Body::Tex(format!("{command}{{{}}}", item.tex()));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Whether another sign of this paper has the command for this one.
fn taken(ctx: &mut Ctx, c: char) -> bool {
    match symbols::symbol(c).filter(|_| symbols::is_shape(c)) {
        Some(tex) => *ctx.signs.entry(tex).or_insert(c) != c,
        None => false,
    }
}

/// Sets a combining mark on the last piece, if there is one right here.
fn mark_last(out: &mut Out, mark: char) -> bool {
    let Some(Raw::Item(item)) = out.last_mut() else {
        return false;
    };
    let relation = item.class == MathClass::Relation;
    let Some(tex) = symbols::marked(&item.tex(), mark, relation) else {
        return false;
    };
    item.body = Body::Tex(tex);
    item.symbol = None;
    item.extent.up += 0.2;
    true
}

/// One character as a piece, or `None` when it has to be drawn.
fn character(c: char, rest: &[char], styles: StyleChain) -> Option<Item> {
    let Env { size, color } = env(styles);
    let unit = scale(size);
    let class = default_math_class(c).unwrap_or(MathClass::Normal);
    if let '\'' | '′' | '″' | '‴' | '⁗' = c {
        let mut item = Item::new(Body::Tex("\\prime".into()), MathClass::Normal, size, color);
        item.primes = match c {
            '\'' | '′' => 1,
            '″' => 2,
            '‴' => 3,
            _ => 4,
        };
        return Some(item);
    }
    if let Some(raised) = symbols::raised(c) {
        let mut item = Item::new(Body::Tex(raised.clone()), MathClass::Normal, size, color);
        item.symbol = Some(c);
        item.scripts = (raised.contains('^'), raised.contains('_'));
        return Some(item);
    }
    // Zero-like empty set, serif cups: only the first is another shape in LaTeX.
    let glyph = if c == '∅' && rest.contains(&'\u{fe00}') {
        Glyph::Symbol("\\emptyset")
    } else {
        match c {
            'ℜ' => Glyph::Symbol("\\Re"),
            'ℑ' => Glyph::Symbol("\\Im"),
            _ => symbols::glyph(c, style_of(styles, c, styles.get(EquationElem::italic))),
        }
    };
    let mut item = match glyph {
        Glyph::Letter(l) => Item::new(
            Body::Letters {
                alphabet: l.alphabet,
                bold: l.bold,
                tex: l.tex,
            },
            class,
            size,
            color,
        ),
        Glyph::Symbol(tex) => Item::new(Body::Tex(tex.into()), class, size, color),
        Glyph::Text => Item::new(
            Body::Tex(format!("\\text{{{}}}", tex::escape(&c.to_string()))),
            class,
            size,
            color,
        ),
        Glyph::Unknown => return None,
    };
    let relation = class == MathClass::Relation;
    for &mark in rest
        .iter()
        .filter(|c| !matches!(c, '\u{fe00}'..='\u{fe0f}' | '\u{200d}'))
    {
        item.body = Body::Tex(symbols::marked(&item.tex(), mark, relation)?);
    }
    classify(&mut item, c, class);
    item.extent = letter_extent(c, &item, unit);
    if styles.get(EquationElem::bold) && c.is_alphabetic() {
        item.extent.width *= 1.13;
    }
    if matches!(c, '⋮' | '⋱' | '⋰') && size <= MathSize::Script {
        // LaTeX has them in one size.
        let tex = item.tex();
        item.body = Body::Tex(format!("\\mathinner{{\\scalebox{{{unit}}}{{${tex}$}}}}"));
    }
    Some(item)
}

fn classify(item: &mut Item, c: char, class: MathClass) {
    item.class = class;
    item.rclass = class;
    item.symbol = Some(c);
    item.limits = Limits::for_char_with_class(c, Some(class));
    if class == MathClass::Large {
        item.native = Native::Operator(matches!(item.limits, Limits::Display));
    }
}

/// Widths of the letters of Computer Modern, in em.
fn letter_width(c: char) -> Option<f32> {
    const WIDTHS: &[(&str, f32)] = &[
        ("l", 0.280),
        ("itι", 0.360),
        ("jϵℓ", 0.400),
        ("bcqrIδζξτ", 0.440),
        ("egosvyzηθνε", 0.480),
        ("adkpγρ∂", 0.520),
        ("fhuxJβκπσυ", 0.560),
        ("nSTVYλμϕ", 0.600),
        ("FPαφχψωΓ", 0.640),
        ("LUZΛΞ", 0.680),
        ("wCEΣΦΩ", 0.720),
        ("ABORΘΠΨ", 0.760),
        ("GNQ", 0.800),
        ("DHKXΔ∇", 0.840),
        ("m", 0.880),
        ("MW", 0.960),
        ("()⟨⟩", 0.380),
        ("∞", 1.0),
    ];
    WIDTHS.iter().find(|(set, _)| set.contains(c)).map(|w| w.1)
}

/// The size of a sign, roughly.
fn letter_extent(c: char, item: &Item, unit: f32) -> Extent {
    if item.class == MathClass::Large {
        let big = if item.size == MathSize::Display {
            1.4
        } else {
            1.0
        };
        let integral = matches!(item.limits, Limits::Never);
        let half = if integral { 0.8 * big } else { 0.5 * big };
        let width = if integral { 0.6 } else { 1.0 };
        return Extent::new(
            width * big * unit,
            (AXIS + half) * unit,
            (half - AXIS) * unit,
        );
    }
    let (width, up, down) = match c {
        'i' | 'l' | 'j' | '!' | '\'' | '(' | ')' | '[' | ']' | '|' => (0.36, 0.75, 0.25),
        ',' | '.' | ';' | ':' | '⋅' | '·' => (0.28, 0.45, 0.2),
        '…' | '⋯' | '⋱' => (1.25, 0.45, 0.0),
        'm' | 'w' | 'ω' | 'π' | 'ψ' | 'φ' => (0.74, 0.45, 0.0),
        'M' | 'W' => (0.97, 0.7, 0.0),
        'A'..='Z' => (0.74, 0.7, 0.0),
        'b' | 'd' | 'f' | 'h' | 'k' | 't' => (0.5, 0.7, 0.05),
        'g' | 'p' | 'q' | 'y' => (0.49, 0.45, 0.2),
        '0'..='9' => (0.5, 0.65, 0.0),
        '{' | '}' | '‖' => (0.5, 0.75, 0.25),
        _ if matches!(
            item.class,
            MathClass::Relation | MathClass::Binary | MathClass::Vary
        ) =>
        {
            let long = matches!(c, '⟵'..='⟿');
            let arrow = matches!(c, '←'..='⇿');
            let width = match (long, arrow) {
                (true, _) => 1.6,
                (_, true) => 1.0,
                _ => 0.8,
            };
            (width, 0.6, 0.1)
        }
        _ => (0.55, 0.7, 0.2),
    };
    let width = letter_width(c).unwrap_or(width);
    Extent::new(width * unit, up * unit, down * unit)
}

/// Signs as a Chinese or Japanese keyboard writes them, such as `（`.
fn narrow(c: char) -> char {
    match c {
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
        _ => c,
    }
}

fn text(ctx: &mut Ctx, content: &str, styles: StyleChain, out: &mut Out) {
    let Env { size, color } = env(styles);
    let content = match styles.get(TextElem::case) {
        Some(case) => case.apply(content),
        None => content.to_string(),
    };
    let mut content = content.replace(symbols::is_nothing, "");
    if !content.is_ascii() && content.chars().all(|c| narrow(c).is_ascii()) {
        content = content.chars().map(narrow).collect();
    }
    let content = content.trim_matches('\n');
    if content.is_empty() {
        return;
    }
    if let Some((sign, number)) = comparison(content) {
        if let Some(item) = character(sign, &[], styles) {
            out.push(Raw::Item(Box::new(item)));
            return text(ctx, number, styles, out);
        }
    }
    if content.chars().all(symbols::is_mark) && content.chars().all(|c| mark_last(out, c)) {
        return;
    }
    let unit = scale(size);
    let slanted = text_font(styles) && Look::of(styles).italic;
    let italic = styles.get(EquationElem::italic).or(Some(slanted));
    let bold = styles.get(EquationElem::bold) || Look::of(styles).bold;
    if let (Some(tex), false) = (figures(content, out), bold) {
        let mut item = Item::new(Body::Tex(tex), MathClass::Normal, size, color);
        let width = content.chars().count() as f32 * 0.45 * unit;
        item.extent = Extent::new(width, 0.7 * unit, 0.2 * unit);
        out.push(Raw::Item(Box::new(item)));
        return;
    }
    // `T"-"algebra`: no minus.
    if content == "-" {
        let mut item = Item::new(
            Body::Tex("\\text{-}".into()),
            MathClass::Alphabetic,
            size,
            color,
        );
        item.extent = Extent::new(0.33 * unit, 0.3 * unit, 0.0);
        out.push(Raw::Item(Box::new(item)));
        return;
    }
    let variant = styles.get(EquationElem::variant);

    let number = content.chars().any(|c| c.is_ascii_digit())
        && content.chars().all(|c| c.is_ascii_digit() || c == '.')
        && content.matches('.').count() <= 1;
    let lettered = matches!(
        variant,
        Some(
            MathVariant::DoubleStruck
                | MathVariant::Chancery
                | MathVariant::Roundhand
                | MathVariant::Fraktur
        )
    );
    // One letter, and letters in a decorative alphabet, are symbols.
    let one = content.chars().count() == 1 && content != " ";
    if (one || lettered) && !number {
        let items: Option<Vec<Item>> = content
            .chars()
            .map(|c| {
                let set = EquationElem::italic.set(italic).wrap();
                character(c, &[], styles.chain(&set))
            })
            .collect();
        if let Some(items) = items {
            for mut item in items {
                item.class = MathClass::Alphabetic;
                item.rclass = MathClass::Alphabetic;
                item.limits = Limits::Never;
                if item.symbol.and_then(symbols::raised).is_none() {
                    item.symbol = None;
                }
                // `5 "m"` keeps its space.
                item.spaced = one;
                out.push(Raw::Item(Box::new(item)));
            }
            return;
        }
    }
    let letter = |c: char| match c {
        'i' | 'l' | 't' | 'j' | 'f' | 'I' | '.' | ',' | ' ' => 0.32,
        'm' | 'w' | 'M' | 'W' => 0.85,
        _ if c.is_uppercase() => 0.72,
        _ => 0.5,
    };
    let width = content.chars().map(letter).sum::<f32>() * unit;
    let extent = Extent::new(width, 0.7 * unit, 0.2 * unit);
    if number {
        let plain = !bold && variant.is_none();
        let mut item = Item::new(
            Body::Tex(content.to_string()),
            MathClass::Normal,
            size,
            color,
        );
        if !plain {
            let mut tex = String::new();
            let mut alphabet = Alphabet::Default;
            let mut heavy = false;
            for c in content.chars() {
                if let Glyph::Letter(l) = symbols::glyph(c, style_of(styles, c, italic)) {
                    alphabet = l.alphabet;
                    heavy = l.bold;
                }
                tex.push(c);
            }
            item.body = Body::Letters {
                alphabet,
                bold: heavy,
                tex,
            };
        }
        item.extent = extent;
        out.push(Raw::Item(Box::new(item)));
        return;
    }
    let look = TextLook {
        bold,
        italic: italic == Some(true),
        sans: variant == Some(MathVariant::SansSerif),
        mono: variant == Some(MathVariant::Monospace)
            || text_font(styles) && Look::of(styles).mono && !ctx.base.mono,
    };
    let tex = words(ctx, content);
    let mut item = Item::new(
        Body::Text {
            look,
            plain: content.to_string(),
            tex,
            before: false,
            after: false,
            prose: false,
        },
        MathClass::Alphabetic,
        size,
        color,
    );
    item.spaced = true;
    item.extent = extent;
    out.push(Raw::Item(Box::new(item)));
}

/// A number written as text, such as `0,5`, `−40`, `10 000`, or the decimal
/// comma of one, as maths.
fn figures(content: &str, before: &Out) -> Option<String> {
    if content == "," {
        return Some("{,}".into());
    }
    let bare = content.trim_start_matches(['−', '-', '+', '±']);
    let signs = content.chars().count() - bare.chars().count();
    let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    let plain = signs == 0 && bare.chars().all(|c| c.is_ascii_digit() || c == '.');
    if signs > 1 || plain || !digit(bare.chars().next()) || !digit(bare.chars().last()) {
        return None;
    }
    let mut tex = String::new();
    if signs == 1 {
        let sign = match content.chars().next()? {
            '±' => "\\pm",
            '+' => "+",
            _ => "-",
        };
        // Between two things it would be taken for an operation.
        let prev = before.iter().rev().find(|r| !matches!(r, Raw::Space));
        let alone = match prev {
            Some(Raw::Item(p)) => matches!(
                p.rclass,
                MathClass::Relation | MathClass::Opening | MathClass::Punctuation
            ),
            _ => true,
        };
        tex = if alone {
            sign.into()
        } else {
            format!("{{{sign}}}")
        };
        if sign.ends_with('m') && alone {
            tex.push(' ');
        }
    }
    let mut last = '0';
    for c in bare.chars() {
        match c {
            '0'..='9' => tex.push(c),
            '.' => tex.push('.'),
            ',' => tex.push_str("{,}"),
            '\u{2009}' | '\u{202f}' => tex.push_str("\\,"),
            _ => return None,
        }
        if !c.is_ascii_digit() && !last.is_ascii_digit() {
            return None;
        }
        last = c;
    }
    Some(tex)
}

/// `"< 0.001"`, as statistics are pasted into a formula.
fn comparison(content: &str) -> Option<(char, &str)> {
    let mut chars = content.trim().chars();
    let sign = chars
        .next()
        .filter(|c| matches!(c, '<' | '>' | '=' | '≤' | '≥' | '≈' | '∼'))?;
    let number = chars.as_str().trim_start();
    let digits = number.trim_start_matches(['−', '-']);
    let fits = digits.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        && digits.ends_with(|c: char| c.is_ascii_digit())
        && digits
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ','));
    fits.then_some((sign, number))
}

/// Words as LaTeX text; signs in them are set as maths.
fn words(ctx: &mut Ctx, content: &str) -> String {
    let mut out = String::new();
    let mut run = String::new();
    for c in content.chars() {
        let sign = !c.is_ascii() && !c.is_alphabetic();
        match symbols::symbol(c).filter(|tex| sign && !tex.starts_with("\\text")) {
            Some(sign) => {
                out.push_str(&plain_words(ctx, &std::mem::take(&mut run)));
                out.push_str(&format!("${sign}$"));
            }
            None => run.push(c),
        }
    }
    out.push_str(&plain_words(ctx, &run));
    out
}

fn plain_words(ctx: &mut Ctx, run: &str) -> String {
    if run.is_ascii() {
        tex::escape(run)
    } else {
        part(ctx, vec![Inline::Text(run.to_string())])
    }
}

fn operator(
    ctx: &mut Ctx,
    elem: &Packed<OpElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    let base = single(ctx, &elem.text, locator, styles)?;
    let limits = elem.limits.get(styles);
    let mut item = base.clone();
    item.class = MathClass::Large;
    item.rclass = MathClass::Large;
    item.symbol = None;
    item.spaced = false;
    item.limits = if limits {
        Limits::Display
    } else {
        Limits::Never
    };
    match &base.body {
        Body::Text { look, plain, .. } if *look == TextLook::default() && plain == "mod" => {
            item.body = Body::Tex("\\bmod".into());
        }
        Body::Text { look, plain, .. } => {
            let plain = &plain.replace('\u{2009}', " ");
            let tex = words(ctx, plain);
            if let (Some((command, native)), true) =
                (symbols::operator(plain), *look == TextLook::default())
            {
                item.body = Body::Tex(command.into());
                item.native = Native::Operator(native);
            } else {
                // `\operatorname` is maths: it has no `á` and no `$`.
                let maths = plain
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || " -*/:'().,;+=[]!?@_%#&".contains(c));
                let command = match (maths, look) {
                    (true, TextLook { mono: true, .. }) => "\\mathtt",
                    (true, TextLook { sans: true, .. }) => "\\mathsf",
                    (true, TextLook { bold: true, .. }) => "\\mathbf",
                    (true, TextLook { italic: true, .. }) => "\\mathit",
                    (true, _) => "",
                    (false, look) if *look == TextLook::default() => "\\textnormal",
                    (false, _) => "",
                };
                let mut tex = tex.trim().to_string();
                if maths {
                    tex = tex.replace(' ', "\\,");
                }
                if !command.is_empty() {
                    tex = format!("{command}{{{tex}}}");
                } else if !maths {
                    tex = worded(*look, &tex);
                }
                item.body = Body::Operator { tex, star: false };
                item.native = Native::Operator(false);
            }
        }
        Body::Letters { .. } => {
            let tex = match &base.body {
                Body::Letters {
                    alphabet: Alphabet::Rm,
                    bold: false,
                    tex,
                } => tex.clone(),
                Body::Letters {
                    alphabet: Alphabet::Default,
                    bold: false,
                    tex,
                } if tex.chars().all(|c| c.is_ascii_alphabetic()) => {
                    format!("\\mathit{{{tex}}}")
                }
                _ => base.tex(),
            };
            item.body = Body::Operator { tex, star: false };
            item.native = Native::Operator(false);
        }
        Body::Tex(_) if base.class == MathClass::Large => {}
        _ => {
            item.body = Body::Tex(format!("\\mathop{{{}}}", base.tex()));
            item.native = Native::Operator(true);
        }
    }
    out.push(Raw::Item(Box::new(item)));
    Ok(())
}

fn class(
    ctx: &mut Ctx,
    elem: &Packed<ClassElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    let mut item = single(ctx, &elem.body, locator, styles)?;
    let class = elem.class;
    if class != item.class {
        use MathClass::*;
        let ordinary = |c| {
            matches!(
                c,
                Normal
                    | Alphabetic
                    | Unary
                    | Vary
                    | Fence
                    | GlyphPart
                    | Space
                    | Special
                    | Diacritic
            )
        };
        let command = match class {
            Relation => "\\mathrel",
            Binary => "\\mathbin",
            Large => "\\mathop",
            Opening => "\\mathopen",
            Closing => "\\mathclose",
            Punctuation => "\\mathpunct",
            _ if ordinary(item.class) => "",
            _ => "\\mathord",
        };
        if !command.is_empty() {
            item.body = Body::Tex(format!("{command}{{{}}}", item.tex()));
        }
        item.native = if class == Large {
            Native::Operator(true)
        } else {
            Native::Beside
        };
    }
    item.class = class;
    item.rclass = class;
    item.symbol = None;
    item.limits = Limits::for_class(class);
    out.push(Raw::Item(Box::new(item)));
    Ok(())
}

/// Extent of one thing over another.
fn stacked(num: &Group, den: &[Group], unit: f32) -> Extent {
    let mut below = Extent::default();
    for d in den {
        below.beside(d.extent);
    }
    let shift = if unit < 1.0 { 0.4 } else { 0.55 } * unit;
    Extent::new(
        num.extent.width.max(below.width) + 0.2 * unit,
        shift + num.extent.down + num.extent.up,
        shift + below.up + below.down - 0.1,
    )
}

fn fraction(
    ctx: &mut Ctx,
    elem: &Packed<FracElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    let style = elem.style.get(styles);
    if style == FracStyle::Horizontal {
        let brackets = |body: &Content, on: bool| {
            if on {
                LrElem::new(Content::sequence([
                    SymbolElem::packed('('),
                    body.clone(),
                    SymbolElem::packed(')'),
                ]))
                .pack()
            } else {
                body.clone()
            }
        };
        let num = brackets(&elem.num, elem.num_deparenthesized.get(styles));
        let den = brackets(&elem.denom, elem.denom_deparenthesized.get(styles));
        walk(ctx, &num, locator, styles, out)?;
        if let Some(slash) = character('/', &[], styles) {
            out.push(Raw::Item(Box::new(slash)));
        }
        return walk(ctx, &den, locator, styles, out);
    }
    let num_style = style_for_numerator(styles);
    let den_style = style_for_denominator(styles);
    let (above, below) = (styles.chain(&num_style), styles.chain(&den_style));
    let num = group(ctx, &elem.num, locator, above, env(above))?;
    let den = group(ctx, &elem.denom, locator, below, env(below))?;
    let args = format!("{{{}}}{{{}}}", num.tex, den.tex);
    let unit = scale(styles.get(EquationElem::size));
    if style == FracStyle::Skewed {
        let extent = Extent::new(num.extent.width + den.extent.width + 0.4, 0.8, 0.3);
        push(
            out,
            format!("\\nicefrac{args}"),
            MathClass::Normal,
            styles,
            extent,
        );
        return Ok(());
    }
    let mut extent = stacked(&num, std::slice::from_ref(&den), unit);
    if styles.get(EquationElem::size) != MathSize::Display {
        extent.up -= 0.12 * unit;
        extent.down -= 0.12 * unit;
    }
    let mut item = made(format!("\\frac{args}"), MathClass::Normal, styles, extent);
    item.sized = Some((format!("\\dfrac{args}"), format!("\\tfrac{args}")));
    out.push(Raw::Item(Box::new(item)));
    Ok(())
}

fn wrap(
    ctx: &mut Ctx,
    command: &str,
    body: &Content,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    let body = group(ctx, body, locator, styles, env(styles))?;
    let mut extent = body.extent;
    if command == "\\overline" {
        extent.up += 0.15;
    }
    let mut tex = format!("{command}{{{}}}", body.tex);
    let mut class = MathClass::Normal;
    // A sign that is struck out keeps the room around it.
    let sign = body.only.as_ref().filter(|_| command.ends_with("cancel"));
    let before = out.iter().rev().find_map(|r| r.item());
    let infix = before.is_some_and(|b| {
        matches!(
            b.rclass,
            MathClass::Normal | MathClass::Alphabetic | MathClass::Closing | MathClass::Fence
        )
    });
    // Alone, a plus is no operator yet.
    let sum = |s: &Item| matches!(s.symbol, Some('+' | '−' | '-' | '±' | '∓'));
    match sign.map(|s| if sum(s) { MathClass::Vary } else { s.class }) {
        Some(MathClass::Relation) => {
            tex = format!("\\mathrel{{{tex}}}");
            class = MathClass::Relation;
        }
        Some(MathClass::Binary | MathClass::Vary) if infix => {
            tex = format!("\\mathbin{{{tex}}}");
            class = MathClass::Binary;
        }
        _ => {}
    }
    push(out, tex, class, styles, extent);
    Ok(())
}

fn accent(
    ctx: &mut Ctx,
    elem: &Packed<AccentElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    let c = elem.accent.0;
    let mut base = group(ctx, &elem.base, locator, styles, env(styles))?;
    let mut class = MathClass::Normal;
    if let Some(only) = &mut base.only {
        class = only.class;
        if elem.dotless.get(styles) && !elem.accent.is_bottom() {
            if let Body::Letters { alphabet, tex, .. } = &mut only.body {
                let dotless = match tex.as_str() {
                    "i" => Some("\\imath"),
                    "j" => Some("\\jmath"),
                    _ => None,
                };
                if let Some(dotless) = dotless {
                    match alphabet {
                        Alphabet::Default | Alphabet::Bold => *tex = dotless.into(),
                        Alphabet::Bf => {
                            *alphabet = Alphabet::Bold;
                            *tex = dotless.into();
                        }
                        // Text alphabets have the dotless letters as text.
                        Alphabet::Rm => {
                            let letter = if tex == "i" { "\\i" } else { "\\j" };
                            only.body = Body::Tex(format!("\\text{{{letter}}}"));
                        }
                        _ => {}
                    }
                    if (only.size, only.color) == (env(styles).size, env(styles).color) {
                        base.tex = only.tex();
                    }
                }
            }
        }
    }
    let wide = base.len > 1 || base.extent.width > 0.99 * scale(styles.get(EquationElem::size));
    let is_mark = symbols::is_mark(c);
    let known = symbols::accent(c).is_some() || symbols::mark(c).is_some();
    let tex = if let (true, false) = (is_mark, known) {
        match symbols::marked(&base.tex, c, class == MathClass::Relation) {
            Some(tex) => tex,
            None => return draw(ctx, &elem.clone().pack(), locator, styles, out),
        }
    } else if let Some((narrow, over)) = symbols::accent(c) {
        let command = if wide { over } else { narrow };
        format!("{command}{{{}}}", base.tex)
    } else {
        let below = elem.accent.is_bottom();
        let command = if below { "\\underset" } else { "\\overset" };
        let small = style_for_superscript(styles);
        let mark = match symbols::mark(c) {
            Some(mark) => mark.to_string(),
            None => {
                let mark = SymbolElem::packed(c);
                let small = styles.chain(&small);
                group(ctx, &mark, locator, small, env(small))?.tex
            }
        };
        format!("{command}{{{mark}}}{{{}}}", base.tex)
    };
    let mut extent = base.extent;
    extent.up += 0.22;
    push(out, tex, class, styles, extent);
    Ok(())
}

/// Braces and brackets over or under something, with a note.
#[allow(clippy::too_many_arguments)]
fn spread(
    ctx: &mut Ctx,
    command: &str,
    below: bool,
    body: &Content,
    note: Option<&Content>,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    let body = group(ctx, body, locator, styles, env(styles))?;
    let mut tex = match command {
        "\\overparen" if body.extent.width <= 3.0 => format!("\\wideparen{{{}}}", body.tex),
        // The nearest shape LaTeX draws.
        "\\undershell" => format!("\\underbracket{{{}}}", body.tex),
        "\\overshell" => format!("\\overbracket{{{}}}", body.tex),
        _ => format!("{command}{{{}}}", body.tex),
    };
    let mut extent = body.extent;
    if below {
        extent.down += 0.4;
    } else {
        extent.up += 0.4;
    }
    if let Some(note) = note {
        let small = style_for_superscript(styles);
        let small = styles.chain(&small);
        let note = group(ctx, note, locator, small, env(small))?;
        extent.width = extent.width.max(note.extent.width);
        let room = note.extent.up + note.extent.down + 0.1;
        let stacks = ["\\overbr", "\\underbr", "\\overparen", "\\underparen"]
            .iter()
            .any(|c| tex.starts_with(c));
        tex = match (stacks, below) {
            (true, true) => format!("{tex}_{}", note.script()),
            (true, false) => format!("{tex}^{}", note.script()),
            (false, true) => format!("\\underset{{{}}}{{{tex}}}", note.tex),
            (false, false) => format!("\\overset{{{}}}{{{tex}}}", note.tex),
        };
        if below {
            extent.down += room;
        } else {
            extent.up += room;
        }
    }
    let mut item = made(tex, MathClass::Normal, styles, extent);
    item.scripts = (note.is_some() && !below, note.is_some() && below);
    item.native = Native::Stacked;
    out.push(Raw::Item(Box::new(item)));
    Ok(())
}

/// Arrows that grow with what is written on them.
fn extensible(c: char) -> Option<&'static str> {
    Some(match c {
        '→' | '⟶' => "\\xrightarrow",
        '←' | '⟵' => "\\xleftarrow",
        '⇒' | '⟹' => "\\xRightarrow",
        '⇐' | '⟸' => "\\xLeftarrow",
        '↔' | '⟷' => "\\xleftrightarrow",
        '⇔' | '⟺' => "\\xLeftrightarrow",
        '↦' | '⟼' => "\\xmapsto",
        '↪' => "\\xhookrightarrow",
        '↩' => "\\xhookleftarrow",
        '⇌' => "\\xrightleftharpoons",
        '⇋' => "\\xleftrightharpoons",
        '=' => "\\xlongequal",
        _ => return None,
    })
}

/// A note over an arrow, with the room that makes the arrow `length` em long.
fn padded(note: &str, width: f32, length: f32) -> String {
    // The arrow is a little longer than its note, which is set small.
    let rest = (length - 0.9 - width) / 0.7;
    match (rest > 0.1, note.is_empty()) {
        (false, _) => note.to_string(),
        (true, true) => format!("\\hspace{{{rest:.1}em}}"),
        (true, false) => {
            let half = rest / 2.0;
            format!("\\hspace{{{half:.1}em}}{note}\\hspace{{{half:.1}em}}")
        }
    }
}

/// The six places around a base, in Typst's order.
type Slots = [Option<Content>; 6];
const T: usize = 0;
const B: usize = 1;
const TL: usize = 2;
const TR: usize = 3;
const BR: usize = 5;

fn attach(
    ctx: &mut Ctx,
    elem: &Packed<AttachElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    // Nested attachments: collect the levels from the outside in, then let
    // outer ones move into free places further in, as Typst does.
    let mut levels: Vec<Slots> = Vec::new();
    let mut elem = elem;
    let mut base;
    loop {
        levels.push([
            elem.t.get_cloned(styles),
            elem.b.get_cloned(styles),
            elem.tl.get_cloned(styles),
            elem.tr.get_cloned(styles),
            elem.bl.get_cloned(styles),
            elem.br.get_cloned(styles),
        ]);
        base = &elem.base;
        while let Some(equation) = base.to_packed::<EquationElem>() {
            base = &equation.body;
        }
        match base.to_packed::<AttachElem>() {
            Some(inner) => elem = inner,
            None => break,
        }
    }
    levels.reverse();
    let own: Vec<(bool, bool)> = levels
        .iter()
        .map(|l| (l[T].is_some(), l[TR].is_some()))
        .collect();
    for slot in 0..6 {
        let filled: Vec<Content> = levels.iter_mut().filter_map(|l| l[slot].take()).collect();
        for (level, content) in levels.iter_mut().zip(filled) {
            level[slot] = Some(content);
        }
    }

    let mut item = single(ctx, base, locator, styles)?;
    for i in 0..levels.len() {
        let mut slots = std::mem::take(&mut levels[i]);
        if slots.iter().all(Option::is_none) {
            continue;
        }
        let limits = item.limits.active(styles);
        let mut primes = 0;
        if !limits {
            let count = slots[TR]
                .as_ref()
                .and_then(|c| c.to_packed::<PrimesElem>())
                .map(|p| p.count);
            match (slots[T].take(), count) {
                (Some(t), Some(count)) => {
                    let outer_t = own[i..].iter().any(|o| o.0);
                    if !own[i].1 && outer_t && i + 1 < levels.len() && own[i].0 {
                        // The primes came later than this superscript.
                        let mut moved = slots[TR].replace(t);
                        for level in &mut levels[i + 1..] {
                            std::mem::swap(&mut level[TR], &mut moved);
                        }
                    } else {
                        primes = count;
                        slots[TR] = Some(t);
                    }
                }
                (Some(t), None) if slots[TR].is_none() => slots[TR] = Some(t),
                (t, _) => slots[T] = t,
            }
            if slots[BR].is_none() {
                slots[BR] = slots[B].take();
            }
        }
        item = scripts(ctx, item, slots, primes, locator, styles)?;
        item.spaced = false;
    }
    out.push(Raw::Item(Box::new(item)));
    Ok(())
}

fn scripts(
    ctx: &mut Ctx,
    base: Item,
    slots: Slots,
    mut primes: usize,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<Item> {
    let above = style_for_superscript(styles);
    let below = style_for_subscript(styles);
    let (above, below) = (styles.chain(&above), styles.chain(&below));
    let mut parts: [Option<Group>; 6] = Default::default();
    for (i, slot) in slots.iter().enumerate() {
        if let Some(content) = slot {
            let styles = if matches!(i, T | TL | TR) {
                above
            } else {
                below
            };
            let group = group(ctx, content, locator, styles, env(styles))?;
            if group.len > 0 || !group.tex.is_empty() {
                parts[i] = Some(group);
            }
        }
    }
    let [mut t, mut b, tl, mut tr, bl, br] = parts;
    // A superscript of nothing but primes.
    if let Some(count) = tr
        .as_ref()
        .and_then(|g| g.only.as_ref())
        .map(|i| i.primes)
        .filter(|&n| n > 0)
    {
        primes += count;
        tr = None;
    }

    let size = styles.get(EquationElem::size);
    let unit = scale(size);
    let display = size == MathSize::Display;
    let mut extent = base.extent;
    let mut item = base;
    if item.color != env(styles).color {
        // The colour is that of the base alone.
        let tex = coloured(&item.tex(), item.color);
        item.body = Body::Tex(match item.native {
            Native::Operator(true) => format!("\\mathop{{{tex}}}"),
            Native::Operator(false) => format!("\\mathop{{{tex}}}\\nolimits"),
            _ => tex,
        });
        item.color = env(styles).color;
        item.symbol = None;
    }
    let mut tex = item.tex();

    // Above and below.
    if t.is_some() || b.is_some() {
        let arrow = item
            .symbol
            .filter(|_| item.native == Native::Beside)
            .and_then(extensible)
            .filter(|c| item.stretched || matches!(*c, "\\xrightarrow" | "\\xleftarrow"));
        let room = |g: &Option<Group>| {
            g.as_ref()
                .map_or(0.0, |g| g.extent.up + g.extent.down + 0.12)
        };
        let wide = |g: &Option<Group>| g.as_ref().map_or(0.0, |g| g.extent.width);
        extent.up += room(&t);
        extent.down += room(&b);
        extent.width = extent.width.max(wide(&t)).max(wide(&b));
        if let Some(arrow) = arrow {
            extent.width = (extent.width + 0.6).max(item.length);
            tex = arrow.to_string();
            if let Some(b) = b.take() {
                tex.push_str(&format!("[{}]", bracketed(&b.tex)));
            }
            let width = wide(&t);
            let t = t.take().map(|t| t.tex).unwrap_or_default();
            tex.push_str(&format!("{{{}}}", padded(&t, width, item.length)));
        } else if item.native == Native::Stacked && !(item.scripts.0 || item.scripts.1) {
            for (g, sign) in [(b.take(), '_'), (t.take(), '^')] {
                if let Some(g) = g {
                    tex.push_str(&format!("{sign}{}", g.script()));
                }
            }
        } else if let Native::Operator(native) = item.native {
            if let Body::Operator { tex: name, .. } = &item.body {
                item.body = Body::Operator {
                    tex: name.clone(),
                    star: true,
                };
                tex = item.tex();
                if !display {
                    tex.push_str("\\limits");
                }
            } else if !(native && display) {
                tex.push_str("\\limits");
            }
            // Scripts beside the operator as well.
            let mut side = String::new();
            if let Some(g) = &br {
                side.push_str(&format!("_{}", g.script()));
            }
            if primes > 0 && tr.is_none() {
                side.push_str(&"'".repeat(primes));
            } else if let Some(g) = &tr {
                side.push_str(&match primes {
                    0 => format!("^{}", g.script()),
                    _ => format!("^{{{}{}}}", "\\prime".repeat(primes), g.tex),
                });
            }
            let mut left = String::new();
            if let Some(g) = &bl {
                left.push_str(&format!("_{}", g.script()));
            }
            if let Some(g) = &tl {
                left.push_str(&format!("^{}", g.script()));
            }
            if !side.is_empty() || !left.is_empty() {
                // It takes one thing as the operator, before any `\limits`.
                let (name, limits) = match tex.strip_suffix("\\limits") {
                    Some(name) => (name, "\\limits"),
                    None => (tex.as_str(), ""),
                };
                let command = name.strip_prefix('\\').unwrap_or(name);
                let name = if command.chars().all(|c| c.is_ascii_alphabetic()) {
                    name.to_string()
                } else {
                    format!("{{{name}}}")
                };
                tex = format!("\\sideset{{{left}}}{{{side}}}{name}{limits}");
            }
            for (g, sign) in [(b.take(), '_'), (t.take(), '^')] {
                if let Some(g) = g {
                    tex.push_str(&format!("{sign}{}", g.script()));
                }
            }
            item.scripts = (true, true);
            item.body = Body::Tex(tex);
            item.extent = extent;
            item.symbol = None;
            item.primes = 0;
            return Ok(item);
        } else {
            if let Some(b) = b.take() {
                tex = format!("\\underset{{{}}}{{{tex}}}", b.tex);
            }
            if let Some(t) = t.take() {
                tex = format!("\\overset{{{}}}{{{tex}}}", t.tex);
            }
        }
    }

    let sup = tr.is_some() || primes > 0;
    let sub = br.is_some();
    if sup || sub {
        // The star changes nothing in running text, but survives a move into a
        // display.
        if let (false, Limits::Display, Body::Operator { tex: name, .. }) =
            (display, &item.limits, &item.body)
        {
            tex = format!("\\operatorname*{{{name}}}");
        }
        // `x^2` cannot take another superscript as it is.
        if tex.is_empty() {
            // `T_a ""^b`: the indices do not stand above each other.
            tex.push_str("{}");
            item.bare = true;
        } else if (sup && item.scripts.0)
            || (sub && item.scripts.1)
            || item.native == Native::Stacked
        {
            tex = format!("{{{tex}}}");
            item.scripts = (false, false);
        }
        if display && matches!(item.native, Native::Operator(true)) {
            tex.push_str("\\nolimits");
        }
        if primes > 0 {
            tex.push_str(&"'".repeat(primes));
            extent.width += 0.25 * primes as f32 * unit;
        }
        let shift = (item.extent.up - 0.386 * unit).max(0.413 * unit);
        let mut add = |g: &Group, sign: char| {
            // TeX reads `\frac` and friends after `^` wrongly without braces.
            tex.push_str(&format!("{sign}{}", g.script()));
        };
        // After primes the superscript has to come first.
        if primes > 0 {
            if let Some(g) = &tr {
                add(g, '^');
            }
        }
        if let Some(g) = &br {
            add(g, '_');
            extent.down = extent
                .down
                .max(item.extent.down.max(0.2 * unit) + g.extent.down);
        }
        if primes == 0 {
            if let Some(g) = &tr {
                add(g, '^');
            }
        }
        if let Some(g) = &tr {
            extent.up = extent.up.max(shift + g.extent.up);
        }
        let wide = |g: &Option<Group>| g.as_ref().map_or(0.0, |g| g.extent.width);
        extent.width += wide(&tr).max(wide(&br)) + 0.1;
    }
    item.scripts = (item.scripts.0 || sup, item.scripts.1 || sub);

    if tl.is_some() || bl.is_some() {
        let mut left = "{}".to_string();
        if let Some(g) = &bl {
            left.push_str(&format!("_{}", g.script()));
            extent.width += g.extent.width;
        }
        if let Some(g) = &tl {
            left.push_str(&format!("^{}", g.script()));
            if bl.is_none() {
                extent.width += g.extent.width;
            }
        }
        glue(&mut left, &tex, false);
        tex = left;
    }
    item.body = Body::Tex(tex);
    item.extent = extent;
    item.symbol = None;
    item.primes = 0;
    Ok(item)
}

fn bracketed(tex: &str) -> String {
    if tex.contains(']') {
        format!("{{{tex}}}")
    } else {
        tex.to_string()
    }
}

/// Brackets around something, grown where Typst grows them.
fn fence(
    ctx: &mut Ctx,
    elem: &Packed<LrElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    let mut body = &elem.body;
    if let Some(equation) = body.to_packed::<EquationElem>() {
        body = &equation.body;
    }
    let size = elem.size.get(styles);
    if let Some(lr) = body.to_packed::<LrElem>() {
        if lr.size.get(styles) == Rel::one() {
            body = &lr.body;
        }
    }
    let mut raw = Vec::new();
    walk(ctx, body, locator, styles, &mut raw)?;
    fenced(raw, size, styles, out);
    Ok(())
}

pub fn fenced(
    mut raw: Vec<Raw>,
    size: Rel<typst::layout::Length>,
    styles: StyleChain,
    out: &mut Out,
) {
    let here = env(styles);
    let unit = scale(here.size);
    let is_blank = |r: &Raw| matches!(r, Raw::Space | Raw::Marker | Raw::Label(_) | Raw::Mark(_));
    let first = raw.iter().position(|r| !is_blank(r));
    let last = raw.iter().rposition(|r| !is_blank(r));
    let (Some(first), Some(last)) = (first, last) else {
        out.extend(raw);
        return;
    };
    let delimiter = |r: &Raw| {
        r.item().is_some_and(|i| {
            matches!(
                i.class,
                MathClass::Opening | MathClass::Closing | MathClass::Fence
            ) && i.symbol.is_some()
                && i.scripts == (false, false)
        })
    };
    let open = (last > first && delimiter(&raw[first])).then(|| raw[first].clone());
    let shut = (last > first && delimiter(&raw[last])).then(|| raw[last].clone());
    let tail: Vec<Raw> = raw.drain(last + 1..).collect();
    if shut.is_some() {
        raw.pop();
    }
    let head: Vec<Raw> = raw.drain(..first).collect();
    if open.is_some() {
        raw.remove(0);
    }
    out.extend(head);

    // `(mod n)`
    let modulo = |r: &Raw| {
        r.item()
            .is_some_and(|i| matches!(&i.body, Body::Tex(t) if t == "\\bmod"))
    };
    let round = |r: &Option<Raw>, c| {
        r.as_ref()
            .and_then(Raw::item)
            .is_some_and(|i| i.symbol == Some(c))
    };
    if raw.first().is_some_and(modulo) && round(&open, '(') && round(&shut, ')') {
        raw.remove(0);
        let body = finish(raw, here);
        let extent = Extent::new(body.extent.width + 3.5, 0.75, 0.25);
        // It leaves the wide gap of a display in an index, too.
        let small = matches!(env(styles).size, MathSize::Script | MathSize::ScriptScript);
        let tex = match small {
            true => format!("\\;(\\operatorname{{mod}} {})", body.tex),
            false => format!("\\pmod{{{}}}", body.tex),
        };
        // It brings its own space.
        while matches!(out.last(), Some(Raw::Space | Raw::Skip { .. })) {
            out.pop();
        }
        out.push(Raw::Space);
        push(out, tex, MathClass::Alphabetic, styles, extent);
        out.extend(tail);
        return;
    }

    // How tall Typst wants them.
    let mut inner = Extent::default();
    for piece in raw.iter().filter_map(Raw::item) {
        inner.beside(piece.extent);
    }
    let em = styles.resolve(TextElem::size).to_pt().max(0.1);
    let natural = 2.0 * inner.reach(unit).max(0.5 * unit);
    let asked = size.rel.get() as f32 * natural + (size.abs.resolve(styles).to_pt() / em) as f32
        - 0.1 * unit;
    let grown = asked / unit > 1.29;
    let auto = size == Rel::one();
    let rows = raw.iter().any(|r| matches!(r, Raw::Break | Raw::Align));

    let tex_of = |r: &Raw, prefix: &str| {
        let c = r.item().and_then(|i| i.symbol)?;
        symbols::grown(c, prefix)
    };
    let single = open.is_none() && shut.is_none();
    if single && raw.len() == 1 {
        // `lr(|, size: #200%)` around one delimiter.
        let target = raw[0].item().map_or(0.0, |i| {
            size.rel.get() as f32 * (i.extent.up + i.extent.down)
                + (size.abs.resolve(styles).to_pt() / em) as f32
        });
        let tex = big(target / unit).and_then(|big| tex_of(&raw[0], big));
        if let (true, Some(tex), Raw::Item(item)) = (grown || !auto, tex, &mut raw[0]) {
            item.body = Body::Tex(tex);
        }
    }
    let growable = [&open, &shut]
        .iter()
        .all(|d| d.as_ref().is_none_or(|d| tex_of(d, "").is_some()));
    if single || !grown || !growable {
        flat(open, raw, shut, out);
        out.extend(tail);
        return;
    }

    // `\left … \right` would hold a long part of a sentence together.
    let long = here.size == MathSize::Text && inner.width > 6.0;
    if !auto || rows || long {
        // A fixed size, or brackets that open and close on different rows.
        let big = big(asked / unit);
        let command = |which: &str| big.map_or(String::new(), |b| format!("{b}{which}"));
        let resize = |piece: Option<Raw>, which: &str| {
            piece.map(|mut piece| {
                let command = command(which);
                let tex = tex_of(&piece, &command).unwrap_or_else(|| format!("{command}."));
                if let Raw::Item(item) = &mut piece {
                    item.body = Body::Tex(tex);
                    let class = if which == "l" {
                        MathClass::Opening
                    } else {
                        MathClass::Closing
                    };
                    item.class = class;
                    item.rclass = class;
                    item.extent = Extent::new(0.6 * unit, asked / 2.0 + AXIS, asked / 2.0 - AXIS);
                    item.symbol = None;
                }
                piece
            })
        };
        out.extend(resize(open, "l"));
        for mut piece in raw {
            let tex = tex_of(&piece, &command("m"));
            if let (Raw::Item(item), Some(tex)) = (&mut piece, tex) {
                if item.middle {
                    item.body = Body::Tex(tex);
                    item.symbol = None;
                }
            }
            out.push(piece);
        }
        out.extend(resize(shut, "r"));
        out.extend(tail);
        return;
    }

    let gaps = middle_gaps(&raw);
    for (piece, (before, after)) in raw.iter_mut().zip(gaps) {
        let tex = tex_of(piece, "\\middle");
        if let (Raw::Item(item), Some(tex)) = (&mut *piece, tex) {
            if item.middle {
                let gap = |on: bool| if on { "\\;" } else { "" };
                item.body = Body::Tex(format!("{}{tex}{}", gap(before), gap(after)));
                item.class = MathClass::Opening;
                item.rclass = MathClass::Opening;
                item.symbol = None;
                item.middle = false;
            }
        }
    }
    let side = |r: &Option<Raw>, prefix: &str| {
        r.as_ref()
            .and_then(|r| tex_of(r, prefix))
            .unwrap_or_else(|| format!("{prefix}."))
    };
    let mut tex = side(&open, "\\left");
    let r = side(&shut, "\\right");
    let body = finish(raw, here);
    glue(&mut tex, &body.tex, true);
    tex.push_str(&format!(" {r}"));
    let mut extent = body.extent;
    // Brackets get wider as they grow, and `\left … \right` adds room.
    let brackets = (0.5 + 0.35 * (extent.up + extent.down)).min(1.9);
    extent.width += brackets;
    let from = tex.len() - r.len() - 1 - body.tex.len();
    let mut item = made(tex, MathClass::Normal, styles, extent);
    item.breaks = tall_breaks(&body, from, brackets / 2.0);
    if open.is_some() {
        item.class = MathClass::Opening;
    }
    if shut.is_some() {
        item.rclass = MathClass::Closing;
    }
    out.push(Raw::Item(Box::new(item)));
    out.extend(tail);
}

/// The places where a formula may break between brackets that grow.
fn tall_breaks(body: &Group, from: usize, bracket: f32) -> Vec<Break> {
    let size = match body.extent.up + body.extent.down {
        s if s < 1.5 => 0,
        s if s < 2.1 => 1,
        s if s < 2.7 => 2,
        _ => 3,
    };
    let rank = |kind| match kind {
        BreakKind::Clause | BreakKind::Comma => Some(0),
        BreakKind::Relation => Some(1),
        BreakKind::Binary => Some(2),
        // Inside brackets of its own.
        BreakKind::Tall(_, rank) if rank < 3 => Some(rank + 3),
        _ => None,
    };
    let places = body.breaks.iter().filter_map(|b| {
        Some(Break {
            at: b.at + from,
            width: b.width + (bracket * 1000.0) as u32,
            kind: BreakKind::Tall(size, rank(b.kind)?),
        })
    });
    places.collect()
}

fn big(size: f32) -> Option<&'static str> {
    Some(match size {
        s if s < 1.1 => return None,
        s if s < 1.5 => "\\big",
        s if s < 2.1 => "\\Big",
        s if s < 2.7 => "\\bigg",
        _ => "\\Bigg",
    })
}

/// Brackets at their normal size, as separate pieces.
/// Whether Typst leaves room before and after each `mid(…)`. Bra-kets switch
/// it off with a space of zero.
pub(super) fn middle_gaps(raw: &[Raw]) -> Vec<(bool, bool)> {
    let room = |piece: Option<&Raw>| match piece {
        Some(Raw::Item(item)) => !item.middle,
        Some(Raw::Space) => true,
        _ => false,
    };
    (0..raw.len())
        .map(|i| {
            let before = i.checked_sub(1).and_then(|j| raw.get(j));
            (room(before), room(raw.get(i + 1)))
        })
        .collect()
}

fn flat(open: Option<Raw>, mut raw: Vec<Raw>, shut: Option<Raw>, out: &mut Out) {
    let symbol = |r: &Option<Raw>| r.as_ref().and_then(Raw::item).and_then(|i| i.symbol);
    let bar = |c: Option<char>| match c {
        Some('|') => Some(("\\lvert", "\\rvert")),
        Some('‖') => Some(("\\lVert", "\\rVert")),
        _ => None,
    };
    // Next to an operator or a sign, plain bars get the wrong spacing.
    let touchy = |r: Option<&Raw>| {
        r.and_then(Raw::item).is_some_and(|i| {
            matches!(
                i.class,
                MathClass::Vary | MathClass::Binary | MathClass::Relation | MathClass::Large
            )
        })
    };
    let solid = |r: &&Raw| !matches!(r, Raw::Space);
    let needs = touchy(raw.iter().find(solid))
        || touchy(raw.iter().rev().find(solid))
        || touchy(out.iter().rev().find(solid))
            && matches!(out.iter().rev().find(solid).and_then(Raw::item),
                Some(i) if i.class == MathClass::Large);
    let side = |piece: Option<Raw>, opening: bool| {
        piece.map(|mut piece| {
            if let Raw::Item(item) = &mut piece {
                let natural = item.class;
                let class = if opening {
                    MathClass::Opening
                } else {
                    MathClass::Closing
                };
                if let Some((l, r)) = bar(item.symbol) {
                    if needs {
                        item.body = Body::Tex(if opening { l } else { r }.into());
                    }
                } else if natural != class && natural != MathClass::Fence {
                    // `]0, 1[`
                    let command = if opening { "\\mathopen" } else { "\\mathclose" };
                    item.body = Body::Tex(format!("{command}{{{}}}", item.tex()));
                }
                item.class = class;
                item.rclass = class;
            }
            piece
        })
    };
    let paired = symbol(&open).is_some();
    out.extend(side(open, true));

    let gaps = middle_gaps(&raw);
    for (piece, gaps) in raw.iter_mut().zip(gaps) {
        let Raw::Item(item) = piece else { continue };
        if !item.middle || gaps != (true, true) {
            continue;
        }
        item.body = Body::Tex(match item.symbol {
            Some('|') => "\\mid".into(),
            Some('‖') => "\\parallel".into(),
            _ => format!("\\mathrel{{{}}}", item.tex()),
        });
        item.class = MathClass::Relation;
        item.rclass = MathClass::Relation;
        item.symbol = None;
    }
    if paired {
        separators(&mut raw);
    }
    out.append(&mut raw);
    out.extend(side(shut, false));
}

/// A box with a frame becomes `\boxed`, any other box is just its content.
fn boxed(
    ctx: &mut Ctx,
    elem: &Packed<BoxElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    let Some(body) = elem.body.get_ref(styles) else {
        // A small empty square, such as an end mark.
        let sides = elem.stroke.get_cloned(styles);
        if elem.fill.get_ref(styles).is_some() || sides.iter().any(|s| matches!(s, Some(Some(_)))) {
            return draw(ctx, elem.pack_ref(), locator, styles, out);
        }
        if let typst::layout::Sizing::Rel(rel) = elem.width.get(styles) {
            let em = rel.abs.resolve(styles).to_pt() / styles.resolve(TextElem::size).to_pt();
            if em != 0.0 {
                out.push(Raw::Skip {
                    em: em as f32,
                    weak: false,
                });
            }
        }
        return Ok(());
    };
    if let Some(tex) = super::rules::read(ctx, elem.pack_ref(), styles, locator)? {
        let width = crate::write::rule_width(&tex) as f32;
        let extent = Extent::new(width.max(3.0), 1.6, 1.0);
        push(out, tex, MathClass::Normal, styles, extent);
        return Ok(());
    }
    // Things put at a position make one picture, such as a diagram.
    let is_placed = |c: &Content| {
        c.is::<typst::layout::PlaceElem>()
            || c.is::<typst::visualize::LineElem>()
            || c.is::<typst::visualize::CurveElem>()
    };
    let placed = body.traverse(&mut |c: Content| match is_placed(&c) {
        true => std::ops::ControlFlow::Break(()),
        false => std::ops::ControlFlow::Continue(()),
    });
    if placed.is_break() {
        return draw(ctx, elem.pack_ref(), locator, styles, out);
    }
    let stroke = elem.stroke.get_cloned(styles);
    let framed = [&stroke.left, &stroke.top, &stroke.right, &stroke.bottom]
        .iter()
        .all(|s| matches!(s, Some(Some(_))));
    if framed {
        return frame(ctx, body, locator, styles, out);
    }
    let Some(Paint::Solid(color)) = elem.fill.get_ref(styles) else {
        return contents(ctx, body, locator, styles, out);
    };
    let color = crate::lower::rgb(color);
    if (color.r, color.g, color.b) == (255, 255, 255) {
        return contents(ctx, body, locator, styles, out);
    }
    let mut raw = Vec::new();
    contents(ctx, body, locator, styles, &mut raw)?;
    let lone = raw.len() == 1;
    let body = close(raw, env(styles));
    let small = body.tex.strip_prefix("{\\textstyle ");
    let small = small.and_then(|t| t.strip_suffix('}')).filter(|_| lone);
    let tex = if let Some(small) = small {
        small.to_string()
    } else if styles.get(EquationElem::size) == MathSize::Display && !same_in_display(&body.tex) {
        format!("\\displaystyle {}", body.tex)
    } else {
        body.tex.clone()
    };
    let marked = Inline::Highlight(color, vec![Inline::Math(tex)]);
    let tex = format!("\\text{{{}}}", part(ctx, vec![marked]));
    push(out, tex, MathClass::Normal, styles, body.extent);
    Ok(())
}

fn frame(
    ctx: &mut Ctx,
    body: &Content,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    let mut raw = Vec::new();
    contents(ctx, body, locator, styles, &mut raw)?;
    let body = close(raw, env(styles));
    let mut extent = body.extent;
    extent.width += 0.8;
    extent.up += 0.4;
    extent.down += 0.4;
    // `\boxed` switches to display style.
    let tex = if styles.get(EquationElem::size) == MathSize::Display {
        format!("\\boxed{{{}}}", body.tex)
    } else {
        format!("\\fbox{{${}$}}", body.tex)
    };
    push(out, tex, MathClass::Normal, styles, extent);
    Ok(())
}

/// The inside of a box: maths stays maths, everything else is text.
fn contents(
    ctx: &mut Ctx,
    body: &Content,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    // What is put at a position comes out only when the body is realized.
    let read = crate::lower::figure::attempt(ctx, |ctx| {
        let places = ctx.seen.places;
        let inlines = ctx.inlines(body, locator, styles)?;
        Ok((ctx.seen.places == places).then_some((inlines, ctx.seen)))
    })?;
    let Some((mut inlines, seen)) = read else {
        return draw(ctx, body, locator, styles, out);
    };
    ctx.seen = seen;
    if let Some(Inline::Held(blocks)) = inlines.iter().find(|i| matches!(i, Inline::Held(_))) {
        // No place for a block here.
        match crate::lower::inline::lone_words(blocks) {
            Some(words) if inlines.len() == 1 => inlines = words.clone(),
            _ => return draw(ctx, body, locator, styles, out),
        }
    }
    let start = out.len();
    for inline in inlines {
        match inline {
            Inline::Math(tex) => {
                let tex = if out.len() > start || styles.get(EquationElem::size) == MathSize::Text {
                    tex
                } else if styles.get(EquationElem::size) == MathSize::Display {
                    match tex.strip_prefix("\\displaystyle ") {
                        Some(tex) => tex.to_string(),
                        None if same_in_display(&tex) => tex,
                        None => format!("{{\\textstyle {tex}}}"),
                    }
                } else {
                    tex
                };
                let width = crate::write::rule_width(&tex).max(0.4) as f32;
                let extent = Extent::new(width, 0.8, 0.3);
                let mut item = made(tex, MathClass::Normal, styles, extent);
                item.spaced = true;
                out.push(Raw::Item(Box::new(item)));
            }
            Inline::Text(t) => {
                let words = t.trim();
                let from = t.len() - t.trim_start().len();
                blank(ctx, &t[..from], styles, out);
                if !words.is_empty() {
                    text(ctx, words, styles, out);
                    blank(ctx, &t[from + words.len()..], styles, out);
                }
            }
            other => {
                // `(3)`, or `Eq. (3)`
                let more = if matches!(other, Inline::Ref(_)) {
                    1.8
                } else {
                    0.0
                };
                let width = crate::write::text_width(std::slice::from_ref(&other)) + more;
                let tex = format!("\\text{{{}}}", part(ctx, vec![other]));
                let extent = Extent::new(width.max(0.4) as f32, 0.7, 0.2);
                let mut item = made(tex, MathClass::Alphabetic, styles, extent);
                item.spaced = true;
                out.push(Raw::Item(Box::new(item)));
            }
        }
    }
    Ok(())
}

/// The space around words: `~` and `\,` have a width of their own.
fn blank(ctx: &mut Ctx, space: &str, styles: StyleChain, out: &mut Out) {
    let own: String = space.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    if !own.is_empty() {
        text(ctx, &own, styles, out);
    } else if !space.is_empty() {
        out.push(Raw::Space);
    }
}

/// Whether a formula looks the same in display style.
fn same_in_display(tex: &str) -> bool {
    const TALL: &[&str] = &[
        "\\frac", "\\binom", "\\sum", "\\prod", "\\coprod", "\\int", "\\iint", "\\iiint", "\\oint",
        "\\big", "\\lim", "\\min", "\\max", "\\sup", "\\inf", "\\det", "\\gcd", "\\Pr", "\\oper",
        "\\oiint",
    ];
    !TALL.iter().any(|t| tex.contains(t))
}

/// What LaTeX has nothing for is drawn, centred on the maths axis.
/// How far a drawn letter may reach below the line, in em.
const BELOW: f64 = 0.3;

fn draw(
    ctx: &mut Ctx,
    elem: &Content,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Out,
) -> SourceResult<()> {
    // A symbol has to be drawn whole, also below the line, and in its size.
    let symbol = elem.to_packed::<SymbolElem>();
    let unit = scale(styles.get(EquationElem::size));
    // Letters stand on the line, some of them reach below it.
    let letter = symbol.is_some_and(|s| s.text.chars().all(char::is_alphanumeric));
    let edges = match letter {
        true => (
            TopEdge::Length(Em::new(0.8).into()),
            BottomEdge::Length(Em::new(-BELOW).into()),
        ),
        false => (
            TopEdge::Metric(TopEdgeMetric::Bounds),
            BottomEdge::Metric(BottomEdgeMetric::Bounds),
        ),
    };
    let equation = symbol.map(|_| {
        // Integrals are larger in displayed formulas.
        let body = match styles.get(EquationElem::size) {
            MathSize::Display => elem.clone().set(EquationElem::size, MathSize::Display),
            _ => elem.clone(),
        };
        EquationElem::new(body)
            .pack()
            .set(TextElem::size, TextSize(Em::new(unit.into()).into()))
            .set(TextElem::top_edge, edges.0)
            .set(TextElem::bottom_edge, edges.1)
    });
    let content = equation.as_ref().unwrap_or(elem);
    if let Some(graphic) = crate::lower::graphic::draw(ctx, content, styles, locator)? {
        let width = match graphic.width {
            // It keeps its size, whatever that of the letters is in LaTeX.
            Some(ir::Size::Points(pt)) => pt / 10.0,
            _ => 2.0,
        };
        let height = 1.0;
        let picture = part(ctx, vec![Inline::Graphic(graphic)]);
        let tex = if letter {
            let below = f64::from(unit) * BELOW * styles.resolve(TextElem::size).to_pt();
            format!("\\raisebox{{-{below:.1}bp}}{{{picture}}}")
        } else {
            format!("\\vcenter{{\\hbox{{{picture}}}}}")
        };
        let mut item = made(
            tex,
            MathClass::Normal,
            styles,
            Extent::new(width as f32, height, 0.5),
        );
        item.spaced = true;
        out.push(Raw::Item(Box::new(item)));
    }
    Ok(())
}
