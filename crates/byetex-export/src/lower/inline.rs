//! Text-level lowering.

use typst::diag::SourceResult;
use typst::foundations::{Content, Resolve, StyleChain, SymbolElem};
use typst::introspection::{SplitLocator, TagElem};
use typst::layout::{BoxElem, HElem, InlineElem, Spacing};
use typst::math::EquationElem;
use typst::model::{
    CiteElem, CiteGroup, DirectLinkElem, EmphElem, FigureElem, FootnoteBody, FootnoteElem,
    HeadingElem, LinkElem, ParElem, ParbreakElem, QuoteElem, RefElem, StrongElem,
};
use typst::routines::Pair;
use typst::text::{
    HighlightElem, LinebreakElem, OverlineElem, RawElem, SmallcapsElem, SmartQuoteElem,
    SmartQuoter, SmartQuotes, SpaceElem, StrikeElem, SubElem, SuperElem, TextElem, UnderlineElem,
    WeightDelta,
};
use typst::visualize::ImageElem;
use typst_html::HtmlElem;

use super::{end_of, label_name, refs, started, Ctx, Look};
use crate::ir::{Inline, Inlines};

/// Inline elements that we read from their tag, whatever a show rule made of
/// them.
pub fn is_semantic(elem: &Content) -> bool {
    elem.is::<RefElem>()
        || elem.is::<CiteGroup>()
        || elem.is::<FootnoteElem>()
        || elem.is::<EquationElem>()
        || elem.is::<RawElem>()
}

/// Whether [`element`] knows this element.
pub fn handles(elem: &Content) -> bool {
    is_semantic(elem)
        || elem.is::<StrongElem>()
        || elem.is::<EmphElem>()
        || elem.is::<SubElem>()
        || elem.is::<SuperElem>()
        || elem.is::<UnderlineElem>()
        || elem.is::<OverlineElem>()
        || elem.is::<StrikeElem>()
        || elem.is::<HighlightElem>()
        || elem.is::<SmallcapsElem>()
        || elem.is::<LinkElem>()
        || elem.is::<DirectLinkElem>()
        || elem.is::<QuoteElem>()
        || elem.is::<CiteElem>()
        || elem.is::<TextElem>()
        || elem.is::<SymbolElem>()
        || elem.is::<SpaceElem>()
        || elem.is::<LinebreakElem>()
        || elem.is::<SmartQuoteElem>()
        || elem.is::<BoxElem>()
        || elem.is::<HtmlElem>()
}

/// Lowers the inside of a paragraph.
pub fn inlines(ctx: &mut Ctx, pairs: &[Pair], locator: &mut SplitLocator) -> SourceResult<Inlines> {
    let mut out = Vec::new();
    let mut i = 0;

    // An element that opened just before this paragraph and closes inside it.
    for elem in std::mem::take(&mut ctx.open) {
        let Some(end) = elem.location().and_then(|loc| end_of(pairs, i, loc)) else {
            continue;
        };
        let styles = super::math::styles_inside(&pairs[i..end])
            .filter(|_| elem.is::<EquationElem>())
            .unwrap_or(pairs[end].1);
        element(ctx, &elem, styles, locator, &mut out)?;
        for (inner, _) in &pairs[i..=end] {
            if let Some(tag) = inner.to_packed::<TagElem>() {
                ctx.tag(&tag.tag);
            }
        }
        i = end + 1;
    }

    while i < pairs.len() {
        let (child, styles) = pairs[i];
        if let Some(tag) = child.to_packed::<TagElem>() {
            ctx.tag(&tag.tag);
            if let Some(elem) = started(child) {
                // `show heading: box` puts a heading into the paragraph.
                let boxed = ctx.hold && (elem.is::<HeadingElem>() || elem.is::<FigureElem>());
                if let Some(name) = super::block::marker(elem) {
                    out.push(Inline::Anchor(name));
                } else if is_semantic(elem) || boxed {
                    if let Some(end) = elem.location().and_then(|loc| end_of(pairs, i + 1, loc)) {
                        let styles = super::math::styles_inside(&pairs[i + 1..end])
                            .filter(|_| elem.is::<EquationElem>())
                            .unwrap_or(styles);
                        element(ctx, elem, styles, locator, &mut out)?;
                        for (inner, _) in &pairs[i + 1..=end] {
                            if let Some(tag) = inner.to_packed::<TagElem>() {
                                ctx.tag(&tag.tag);
                            }
                        }
                        i = end + 1;
                        continue;
                    }
                }
            }
            i += 1;
            continue;
        }
        element(ctx, child, styles, locator, &mut out)?;
        i += 1;
    }
    Ok(tidy(out))
}

/// Lowers one inline element.
pub fn element(
    ctx: &mut Ctx,
    child: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Inlines,
) -> SourceResult<()> {
    if let Some(elem) = child.to_packed::<TextElem>() {
        let text = match styles.get(TextElem::case) {
            Some(case) => case.apply(&elem.text),
            None => elem.text.to_string(),
        };
        push_text(ctx, out, text, styles);
    } else if let Some(elem) = child.to_packed::<SymbolElem>() {
        push_text(ctx, out, elem.text.to_string(), styles);
    } else if child.is::<SpaceElem>() {
        push_raw(out, " ");
    } else if child.is::<LinebreakElem>() || child.is::<ParbreakElem>() {
        out.push(Inline::Break);
    } else if let Some(elem) = child.to_packed::<SmartQuoteElem>() {
        let double = elem.double.get(styles);
        let quote = if elem.enabled.get(styles) {
            let quotes = SmartQuotes::get(
                elem.quotes.get_ref(styles),
                styles.get(TextElem::lang),
                styles.get(TextElem::region),
                elem.alternative.get(styles),
            );
            let mut quoter = SmartQuoter::new();
            // Replaying the paragraph so far keeps the quoter's nesting right.
            replay(&mut quoter, out, &quotes);
            quoter.quote(last_char(out), &quotes, double).to_string()
        } else {
            SmartQuotes::fallback(double).to_string()
        };
        push_text(ctx, out, quote, styles);
    } else if let Some(elem) = child.to_packed::<ParElem>() {
        if !out.is_empty() {
            out.push(Inline::Break);
        }
        out.extend(ctx.inlines(&elem.body, locator, styles)?);
    } else if let Some(elem) = child.to_packed::<HtmlElem>() {
        if let Some(body) = elem.body.get_ref(styles) {
            if handles(body) {
                element(ctx, body, styles, locator, out)?;
            } else {
                out.extend(ctx.inlines(body, locator, styles)?);
            }
        }
    } else if let Some(elem) = child.to_packed::<BoxElem>() {
        let framed = elem.fill.get_ref(styles).is_some()
            || elem
                .stroke
                .get_cloned(styles)
                .iter()
                .any(|s| matches!(s, Some(Some(_))));
        let Some(body) = elem.body.get_ref(styles) else {
            // A bar or a patch of colour.
            if framed {
                ctx.seen.shapes += 1;
                let graphic = super::graphic::draw(ctx, child, styles, locator)?;
                out.extend(graphic.map(Inline::Graphic));
            }
            return Ok(());
        };
        {
            let result = super::figure::or_draw(
                ctx,
                child,
                styles,
                locator,
                |ctx, locator| {
                    ctx.seen.frames += usize::from(framed);
                    ctx.inlines(body, locator, styles)
                },
                |body| super::figure::words_inline(body),
            )?;
            match result {
                Ok(body) => out.extend(body),
                Err(graphic) => out.push(Inline::Graphic(graphic)),
            }
        }
    } else if let Some(elem) = child.to_packed::<StrongElem>() {
        // Maths in it is bold too.
        let delta = TextElem::delta
            .set(WeightDelta(elem.delta.get(styles)))
            .wrap();
        let body = ctx.inlines(&elem.body, locator, styles.chain(&delta))?;
        out.push(Inline::Strong(body));
    } else if let Some(elem) = child.to_packed::<EmphElem>() {
        let body = ctx.inlines(&elem.body, locator, styles)?;
        out.push(Inline::Emph(body));
    } else if let Some(elem) = child.to_packed::<SubElem>() {
        let body = ctx.inlines(&elem.body, locator, styles)?;
        out.push(Inline::Sub(body));
    } else if let Some(elem) = child.to_packed::<SuperElem>() {
        let body = ctx.inlines(&elem.body, locator, styles)?;
        out.push(Inline::Super(body));
    } else if let Some(elem) = child.to_packed::<UnderlineElem>() {
        let body = ctx.inlines(&elem.body, locator, styles)?;
        out.push(Inline::Underline(body));
    } else if let Some(elem) = child.to_packed::<OverlineElem>() {
        out.extend(ctx.inlines(&elem.body, locator, styles)?);
    } else if let Some(elem) = child.to_packed::<StrikeElem>() {
        let body = ctx.inlines(&elem.body, locator, styles)?;
        out.push(Inline::Strike(body));
    } else if let Some(elem) = child.to_packed::<HighlightElem>() {
        let body = ctx.inlines(&elem.body, locator, styles)?;
        out.push(Inline::Highlight(body));
    } else if let Some(elem) = child.to_packed::<SmallcapsElem>() {
        let body = ctx.inlines(&elem.body, locator, styles)?;
        out.push(Inline::SmallCaps(body));
    } else if let Some(elem) = child.to_packed::<QuoteElem>() {
        let body = ctx.inlines(&elem.body, locator, styles)?;
        out.push(Inline::Quoted(body));
    } else if let Some(elem) = child.to_packed::<EquationElem>() {
        if elem.block.get(styles) && ctx.hold {
            hold(ctx, child, styles, locator, out)?;
        } else if elem.block.get(styles) {
            let eq = super::math::display(ctx, elem, locator, styles)?;
            out.push(Inline::Math(super::math::in_line(&eq)));
        } else {
            out.push(Inline::Math(super::math::inline(
                ctx, elem, locator, styles,
            )?));
        }
    } else if child.is::<RawElem>() {
        out.push(Inline::Code(super::raw_text(child)));
    } else if let Some(elem) = child.to_packed::<RefElem>() {
        refs::reference(ctx, elem, styles, locator, out)?;
    } else if let Some(elem) = child.to_packed::<CiteGroup>() {
        refs::cites(ctx, &elem.children, styles, locator, out)?;
    } else if child.is::<CiteElem>() {
        refs::cites(ctx, std::slice::from_ref(child), styles, locator, out)?;
    } else if let Some(elem) = child.to_packed::<LinkElem>() {
        refs::link(ctx, elem, styles, locator, out)?;
    } else if let Some(elem) = child.to_packed::<DirectLinkElem>() {
        out.extend(ctx.inlines(&elem.body, locator, styles)?);
    } else if let Some(elem) = child.to_packed::<FootnoteElem>() {
        match &elem.body {
            FootnoteBody::Content(body) => {
                let body = ctx.blocks(body, locator, styles)?;
                out.push(Inline::Footnote {
                    body,
                    label: elem.label().map(label_name),
                });
            }
            FootnoteBody::Reference(label) => {
                out.push(Inline::FootnoteRef(label_name(*label)));
            }
        }
    } else if let Some(elem) = child.to_packed::<ImageElem>() {
        if let Some(graphic) = super::graphic::image(ctx, elem, styles, locator)? {
            out.push(Inline::Graphic(graphic));
        }
    } else if let Some(elem) = child.to_packed::<HElem>() {
        if ctx.pseudocode {
            let mark = match elem.amount {
                Spacing::Fr(_) => super::algorithm::FILL.to_string(),
                Spacing::Rel(rel) => {
                    let size = styles.resolve(TextElem::size).to_pt();
                    let em = rel.abs.resolve(styles).to_pt() / size.max(1.0);
                    super::algorithm::indent(em)
                }
            };
            push_raw(out, &mark);
            return Ok(());
        }
        // A wide gap may be all that sets two authors apart.
        let wide = match elem.amount {
            Spacing::Fr(_) => true,
            Spacing::Rel(rel) => rel.resolve(styles).abs.to_pt() >= 9.0,
        };
        if ctx.watch.open && wide {
            push_raw(out, &super::front::text::GAP.to_string());
        } else if !elem.amount.is_zero() {
            push_raw(out, " ");
        }
    } else if child.is::<InlineElem>() {
        ctx.seen.shapes += 1;
        if let Some(graphic) = super::graphic::draw(ctx, child, styles, locator)? {
            out.push(Inline::Graphic(graphic));
        }
    } else {
        hold(ctx, child, styles, locator, out)?;
    }
    Ok(())
}

/// Block content inside a line: splits the paragraph, or where only a line
/// fits, leaves its words.
fn hold(
    ctx: &mut Ctx,
    child: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Inlines,
) -> SourceResult<()> {
    let hold = std::mem::replace(&mut ctx.hold, false);
    let mut blocks = Vec::new();
    let result = super::block::block(ctx, child, styles, locator, &mut blocks);
    ctx.hold = hold;
    result?;
    use crate::ir::Block;
    let small = |b: &Block| matches!(b, Block::Par(_) | Block::Graphic(_) | Block::Align(..));
    if hold && !blocks.iter().all(small) {
        out.push(Inline::Held(blocks));
    } else {
        out.extend(flatten(blocks));
    }
    Ok(())
}

/// Text of block content where only a line fits, e.g. a caption.
pub fn flatten(blocks: Vec<crate::ir::Block>) -> Inlines {
    use crate::ir::Block;
    let mut out = Vec::new();
    for block in blocks {
        let part = match block {
            Block::Par(body) | Block::Heading { body, .. } => body,
            Block::Align(_, inner) | Block::Boxed(inner) => flatten(inner),
            Block::Theorem(theorem) => flatten(theorem.body),
            Block::Grid(grid) => flatten(grid.cells.into_iter().flat_map(|c| c.body).collect()),
            Block::Graphic(graphic) => vec![Inline::Graphic(graphic)],
            Block::Equation(eq) => vec![Inline::Math(super::math::in_line(&eq))],
            Block::Code { text, .. } => vec![Inline::Code(text)],
            Block::Figure(figure) => {
                let mut inner = figure.body;
                inner.extend(figure.panels.into_iter().flat_map(|p| p.body));
                let mut inner = flatten(inner);
                if let Some(caption) = figure.caption {
                    inner.push(Inline::Break);
                    inner.extend(caption);
                }
                inner
            }
            Block::Table(table) => table
                .rows
                .into_iter()
                .flat_map(|r| r.cells)
                .flat_map(|c| {
                    flatten(c.body)
                        .into_iter()
                        .chain([Inline::Text(" ".into())])
                })
                .collect(),
            Block::Terms(items) => items
                .into_iter()
                .flat_map(|(term, body)| {
                    [Inline::Strong(term), Inline::Text(" ".into())]
                        .into_iter()
                        .chain(flatten(body))
                        .chain([Inline::Break])
                })
                .collect(),
            Block::Quote { body, attribution } => {
                let mut inner = flatten(body);
                inner.extend(attribution.unwrap_or_default());
                inner
            }
            Block::Algorithm(algorithm) => algorithm
                .lines
                .into_iter()
                .flat_map(|l| l.body.into_iter().chain([Inline::Break]))
                .collect(),
            Block::List(list) => list
                .items
                .into_iter()
                .flat_map(|item| flatten(item.body).into_iter().chain([Inline::Break]))
                .collect(),
            _ => Vec::new(),
        };
        if !out.is_empty() && !part.is_empty() {
            out.push(Inline::Break);
        }
        out.extend(part);
    }
    out
}

/// Adds text with the markup its styles call for.
fn push_text(ctx: &mut Ctx, out: &mut Inlines, text: String, styles: StyleChain) {
    let look = Look::of(styles);
    if ctx.watch.open {
        ctx.watch.runs.push(super::front::Run {
            text: text.clone(),
            size: styles.resolve(TextElem::size).to_pt(),
            bold: look.bold,
        });
    }
    let base = ctx.base;
    if look == base || text.trim().is_empty() {
        push_raw(out, &text);
        return;
    }
    let mut inline = Inline::Text(text);
    if look.italic && !base.italic {
        inline = Inline::Emph(vec![inline]);
    }
    if look.bold && !base.bold {
        inline = Inline::Strong(vec![inline]);
    }
    if look.color != base.color {
        if let Some(color) = look.color {
            inline = Inline::Colored(color, vec![inline]);
        }
    }
    out.push(inline);
}

fn push_raw(out: &mut Inlines, text: &str) {
    if let Some(Inline::Text(last)) = out.last_mut() {
        last.push_str(text);
    } else {
        out.push(Inline::Text(text.to_string()));
    }
}

/// The last character before the end, as the smart quoter wants it.
pub fn last_char(out: &[Inline]) -> Option<char> {
    match out.last()? {
        Inline::Text(t) => t.chars().last(),
        Inline::Strong(b)
        | Inline::Emph(b)
        | Inline::SmallCaps(b)
        | Inline::Underline(b)
        | Inline::Strike(b)
        | Inline::Sub(b)
        | Inline::Super(b)
        | Inline::Colored(_, b)
        | Inline::Highlight(b)
        | Inline::Quoted(b)
        | Inline::Link { body: b, .. } => last_char(b),
        Inline::Break => Some('\n'),
        _ => Some('x'),
    }
}

/// Rebuilds the quoter's state from the quotes already printed.
fn replay(quoter: &mut SmartQuoter, out: &[Inline], quotes: &SmartQuotes) {
    let mut before = None;
    for inline in out {
        if let Inline::Text(text) = inline {
            for c in text.chars() {
                let s = c.to_string();
                if s == quotes.double_open || s == quotes.double_close {
                    quoter.quote(before, quotes, true);
                } else if s == quotes.single_open || s == quotes.single_close {
                    quoter.quote(before, quotes, false);
                }
                before = Some(c);
            }
        } else {
            before = Some('x');
        }
    }
}

fn join(a: &mut Inlines, b: Inlines) {
    for inline in b {
        match (a.last_mut(), inline) {
            (Some(Inline::Text(a)), Inline::Text(b)) => a.push_str(&b),
            (_, inline) => a.push(inline),
        }
    }
}

/// Merges neighbouring text and equal markup, trims the ends.
pub fn tidy(input: Inlines) -> Inlines {
    let mut out: Inlines = Vec::with_capacity(input.len());
    for inline in input {
        match (out.last_mut(), inline) {
            (Some(Inline::Text(a)), Inline::Text(b)) => a.push_str(&b),
            (Some(Inline::Strong(a)), Inline::Strong(b)) => join(a, b),
            (Some(Inline::Emph(a)), Inline::Emph(b)) => join(a, b),
            (Some(Inline::Colored(c, a)), Inline::Colored(d, b)) if *c == d => join(a, b),
            (_, inline) => out.push(inline),
        }
    }
    if let Some(Inline::Text(t)) = out.first_mut() {
        *t = t.trim_start_matches([' ', '\n']).to_string();
    }
    if let Some(Inline::Text(t)) = out.last_mut() {
        *t = t.trim_end_matches([' ', '\n']).to_string();
    }
    out.retain(|i| !matches!(i, Inline::Text(t) if t.is_empty()));
    out
}
