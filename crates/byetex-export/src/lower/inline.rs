//! Text-level lowering.

use typst::diag::SourceResult;
use typst::foundations::{
    Content, NativeElement, Packed, Resolve, Smart, StyleChain, StyledElem, SymbolElem,
};
use typst::introspection::{Counter, SplitLocator, TagElem};
use typst::layout::{BoxElem, HElem, InlineElem, Sizing, Spacing};
use typst::math::EquationElem;
use typst::model::{
    Attribution, CiteElem, CiteGroup, DirectLinkElem, EmphElem, FigureElem, FootnoteBody,
    FootnoteElem, HeadingElem, LinkElem, Numbering, ParElem, ParbreakElem, QuoteElem, RefElem,
    StrongElem,
};
use typst::routines::Pair;
use typst::text::{
    HighlightElem, LinebreakElem, OverlineElem, RawElem, SmallcapsElem, SmartQuoteElem,
    SmartQuoter, SmartQuotes, SpaceElem, StrikeElem, SubElem, SuperElem, TextElem, UnderlineElem,
    WeightDelta,
};
use typst::visualize::{CircleElem, Color, EllipseElem, ImageElem, Paint};
use typst_html::HtmlElem;

use super::{end_of, label_name, refs, started, Ctx, Look};
use crate::ir::{Inline, Inlines};

/// `box(circle[3])`, or a box with round ends: the character `③`.
pub fn in_circle(child: &Content, styles: StyleChain) -> Option<char> {
    if let Some(styled) = child.to_packed::<StyledElem>() {
        return in_circle(&styled.child, styles.chain(&styled.styles));
    }
    let (body, fill) = if let Some(elem) = child.to_packed::<CircleElem>() {
        (
            elem.body.get_ref(styles).as_ref()?,
            elem.fill.get_ref(styles),
        )
    } else if let Some(elem) = child.to_packed::<EllipseElem>() {
        (
            elem.body.get_ref(styles).as_ref()?,
            elem.fill.get_ref(styles),
        )
    } else {
        let elem = child.to_packed::<BoxElem>()?;
        let body = elem.body.get_ref(styles).as_ref()?;
        let round = elem.radius.get_cloned(styles).iter().all(|corner| {
            corner.is_some_and(|r| r.rel.get() >= 0.4 || r.abs.resolve(styles).to_pt() >= 5.0)
        });
        let sides = elem.stroke.get_cloned(styles);
        let drawn = sides.iter().all(|s| matches!(s, Some(Some(_))));
        if !round || !(drawn || elem.fill.get_ref(styles).is_some()) {
            return in_circle(body, styles);
        }
        (body, elem.fill.get_ref(styles))
    };
    let dark = match fill {
        Some(Paint::Solid(color)) => {
            let c = super::rgb(color);
            u32::from(c.r) + u32::from(c.g) + u32::from(c.b) < 450
        }
        _ => false,
    };
    let text = body.plain_text();
    let text = text.trim();
    let from = |first: char, n: u32| char::from_u32(first as u32 + n);
    if let Ok(n @ 1..=20) = text.parse::<u32>() {
        return match n {
            1..=10 if dark => from('❶', n - 1),
            _ => from('①', n - 1),
        };
    }
    let mut chars = text.chars();
    match (chars.next()?, chars.next()) {
        (c @ 'A'..='Z', None) => from('Ⓐ', c as u32 - 'A' as u32),
        (c @ 'a'..='z', None) => from('ⓐ', c as u32 - 'a' as u32),
        _ => None,
    }
}

/// The words of a shape that holds nothing else.
pub fn lone_words(blocks: &[crate::ir::Block]) -> Option<&Inlines> {
    use crate::ir::Block;
    match blocks {
        [Block::Par(words)] => Some(words),
        [Block::Boxed(inner) | Block::Align(_, inner)] => lone_words(inner),
        _ => None,
    }
}

/// Inline elements that we read from their tag, whatever a show rule made of
/// them.
pub fn is_semantic(elem: &Content) -> bool {
    elem.is::<RefElem>()
        || elem.is::<CiteGroup>()
        || elem.is::<FootnoteElem>()
        || elem.is::<EquationElem>()
        || elem.is::<RawElem>()
        || elem.is::<LinkElem>()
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
        || elem.is::<typst::layout::RepeatElem>()
        || elem.is::<HtmlElem>()
}

/// The lines of a box in the text that holds a few words over each other.
fn stacked(body: &[Inline]) -> Option<Vec<Inlines>> {
    let lines: Vec<Inlines> = body
        .split(|i| matches!(i, Inline::Break))
        .map(<[Inline]>::to_vec)
        .filter(|line| !super::front::text::plain(line).trim().is_empty())
        .collect();
    let short = |line: &Inlines| {
        super::front::text::plain(line).chars().count() <= 30
            && !line.iter().any(|i| matches!(i, Inline::Graphic(_)))
    };
    ((2..=4).contains(&lines.len()) && lines.iter().all(short)).then_some(lines)
}

/// `box(width: 1.5em)[3]`: a number with a place of its own before the line.
fn is_slot(child: &Content, styles: StyleChain) -> bool {
    let Some(elem) = child.to_packed::<BoxElem>() else {
        return false;
    };
    let fixed = matches!(elem.width.get(styles), Sizing::Rel(_));
    let body = elem.body.get_ref(styles).as_ref();
    let text = body.map(|b| b.plain_text().trim().to_string());
    fixed
        && text
            .is_some_and(|t| (1..=4).contains(&t.len()) && t.contains(|c: char| c.is_ascii_digit()))
}

fn note_number(ctx: &mut Ctx, elem: &Packed<FootnoteElem>, styles: StyleChain) -> Option<u64> {
    let at = elem.location()?;
    let plain = Numbering::Pattern("1".parse().ok()?);
    let count = Counter::of(FootnoteElem::ELEM);
    let count = count.display_at(ctx.engine, at, styles, &plain, elem.span());
    count.ok()?.plain_text().parse().ok()
}

fn has_break(body: &[Inline]) -> bool {
    body.iter().any(|i| matches!(i, Inline::Break))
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
        ctx.lenient_inlines(&elem, styles, locator, &mut out, |ctx, locator, out| {
            semantic(ctx, &elem, &pairs[i..end], styles, locator, out)
        });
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
                } else if let Some((page, end)) = refs::page_number(ctx, elem, pairs, i) {
                    out.push(Inline::Ref(page));
                    for (inner, _) in &pairs[i + 1..=end] {
                        if let Some(tag) = inner.to_packed::<TagElem>() {
                            ctx.tag(&tag.tag);
                        }
                    }
                    i = end + 1;
                    continue;
                } else if is_semantic(elem) || boxed {
                    if let Some(end) = elem.location().and_then(|loc| end_of(pairs, i + 1, loc)) {
                        let styles = super::math::styles_inside(&pairs[i + 1..end])
                            .filter(|_| elem.is::<EquationElem>())
                            .unwrap_or(styles);
                        let from = ctx.nodes.len();
                        ctx.lenient_inlines(
                            elem,
                            styles,
                            locator,
                            &mut out,
                            |ctx, locator, out| {
                                semantic(ctx, elem, &pairs[i + 1..end], styles, locator, out)
                            },
                        );
                        ctx.tags_once(from, &pairs[i + 1..=end]);
                        i = end + 1;
                        continue;
                    }
                } else if let Some(label) = elem.label() {
                    if refs::is_jump_target(ctx, label) {
                        out.push(Inline::Anchor(label_name(label)));
                    }
                }
            }
            i += 1;
            continue;
        }
        ctx.lenient_inlines(child, styles, locator, &mut out, |ctx, locator, out| {
            element(ctx, child, styles, locator, out)
        });
        if ctx.pseudocode && is_slot(child, styles) {
            push_raw(&mut out, &super::algorithm::indent(0.1));
        }
        i += 1;
    }
    Ok(tidy(out))
}

/// Lowers an element that we read from its tag. `inside` is what a show rule
/// may have made of it.
pub fn semantic(
    ctx: &mut Ctx,
    elem: &Content,
    inside: &[Pair],
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Inlines,
) -> SourceResult<()> {
    if let Some(heading) = elem.to_packed::<HeadingElem>() {
        // At the front of its paragraph; the rule may leave the number out.
        let numbered = heading.numbering.get_ref(styles).is_some();
        let named = |label| refs::is_jump_target(ctx, label);
        if numbered && !elem.label().is_some_and(named) {
            let (count, counted) = (ctx.nodes.len(), ctx.counted());
            let printed = words(&inlines(ctx, inside, locator)?);
            let title = words(&ctx.inlines(&heading.body, locator, styles)?);
            ctx.forget(count);
            ctx.recount(counted);
            let bare = |text: &str| -> String {
                let letters = text.chars().filter(|c| c.is_alphanumeric());
                letters.flat_map(char::to_lowercase).collect()
            };
            if !bare(&title).is_empty() && bare(&printed) == bare(&title) {
                ctx.shown = super::block::Shown::Hidden;
            }
        }
    }
    if let Some(eq) = elem.to_packed::<EquationElem>() {
        if ctx.hold && eq.block.get(styles) {
            return holding(ctx, out, |ctx, out| {
                super::math::block(ctx, elem, inside, styles, locator, out)
            });
        }
    }
    let Some(reference) = elem.to_packed::<RefElem>() else {
        return element(ctx, elem, styles, locator, out);
    };
    // The rule may also print the reference as it is, with something around it.
    let untouched = inside.iter().any(|(c, _)| {
        c.to_packed::<HtmlElem>()
            .and_then(|e| e.body.get_ref(StyleChain::default()).as_ref())
            .is_some_and(|b| b.is::<RefElem>())
    });
    let shown = if untouched {
        None
    } else {
        // The tags inside are recorded by the caller.
        let count = ctx.nodes.len();
        let body = inlines(ctx, inside, locator)?;
        ctx.forget(count);
        Some(refs::Shown {
            text: words(&body),
            body,
        })
    };
    refs::reference(ctx, reference, styles, locator, shown, out)
}

/// The plain text of lowered content.
pub fn words(body: &[Inline]) -> String {
    let mut out = String::new();
    for inline in body {
        match inline {
            Inline::Text(t) | Inline::Code(t) => out.push_str(t),
            Inline::Math(t) => out.push_str(t),
            Inline::Strong(b)
            | Inline::Emph(b)
            | Inline::SmallCaps(b)
            | Inline::Underline(b)
            | Inline::Overline(b)
            | Inline::Turned(_, b)
            | Inline::Strike(b)
            | Inline::Sub(b)
            | Inline::Super(b)
            | Inline::Colored(_, b)
            | Inline::Highlight(_, b)
            | Inline::Quoted(b)
            | Inline::Jump { body: b, .. }
            | Inline::Link { body: b, .. } => out.push_str(&words(b)),
            Inline::Break | Inline::NoBreakSpace => out.push(' '),
            _ => {}
        }
    }
    out
}

/// Whether some markup's body starts or ends with a space. That space belongs
/// to the sentence, but goes missing when the body is realized on its own.
fn edges(body: &Content) -> (bool, bool) {
    let children = body
        .to_packed::<typst::foundations::SequenceElem>()
        .map(|s| s.children.as_slice())
        .unwrap_or_default();
    let blank = |c: Option<&Content>| {
        c.is_some_and(|c| {
            c.is::<SpaceElem>()
                || c.to_packed::<TextElem>()
                    .is_some_and(|t| !t.text.is_empty() && t.text.trim().is_empty())
        })
    };
    (blank(children.first()), blank(children.last()))
}

/// Lowers the body of some markup and wraps it.
fn marked(
    ctx: &mut Ctx,
    body: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Inlines,
    wrap: fn(Inlines) -> Inline,
) -> SourceResult<()> {
    let inner = ctx.inlines(body, locator, styles)?;
    let (before, after) = edges(body);
    if before {
        push_raw(out, " ");
    }
    if !inner.is_empty() {
        out.push(wrap(inner));
    }
    if after {
        push_raw(out, " ");
    }
    Ok(())
}

fn rule(
    ctx: &mut Ctx,
    child: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Option<String>> {
    if !child.is::<BoxElem>() {
        return Ok(None);
    }
    super::math::rules::read(ctx, child, styles, locator)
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
    } else if let Some(blank) = super::blank::read(ctx, child, styles) {
        out.push(blank);
    } else if let Some(c) = in_circle(child, styles) {
        out.push(Inline::Text(c.into()));
    } else if let Some(rule) = rule(ctx, child, styles, locator)? {
        out.push(Inline::Math(rule));
    } else if super::aside::read(ctx, child, styles, locator, out)? {
    } else if let Some(elem) = child.to_packed::<BoxElem>() {
        let sides = elem.stroke.get_cloned(styles);
        let outlined = sides.iter().all(|s| matches!(s, Some(Some(_))));
        let framed =
            elem.fill.get_ref(styles).is_some() || sides.iter().any(|s| matches!(s, Some(Some(_))));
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
                    let part = match elem.width.get(styles) {
                        Sizing::Rel(width) => super::graphic::part(ctx, Some(width), styles),
                        _ => 1.0,
                    };
                    // A picture without a size fills the height of its box.
                    let filled = match (body.to_packed::<ImageElem>(), elem.height.get(styles)) {
                        (Some(image), Smart::Custom(height))
                            if elem.width.get(styles) == Sizing::Auto
                                && image.width.get(styles).is_auto()
                                && image.height.get(styles) == Sizing::Auto =>
                        {
                            let mut image = image.clone();
                            image.height.set(Sizing::Rel(height));
                            Some(image.pack())
                        }
                        _ => None,
                    };
                    let share = ctx.share;
                    ctx.share *= part;
                    let mut inner =
                        ctx.inlines(filled.as_ref().unwrap_or(body), locator, styles)?;
                    ctx.share = share;
                    if let (true, [Inline::Held(blocks)]) = (framed, inner.as_mut_slice()) {
                        if let [crate::ir::Block::Equation(eq)] = blocks.as_mut_slice() {
                            *eq = super::math::typed::framed(eq);
                        }
                    }
                    if let (true, [Inline::Math(tex)]) = (framed, inner.as_mut_slice()) {
                        if let Some(large) = tex.strip_prefix("\\displaystyle ") {
                            *tex = format!("\\boxed{{{large}}}");
                        } else if outlined && !tex.contains("\\fbox") {
                            *tex = format!("\\fbox{{${tex}$}}");
                        }
                    }
                    if let (true, [Inline::Text(t)]) =
                        (outlined && !ctx.words_only, inner.as_slice())
                    {
                        if (1..=12).contains(&t.trim().chars().count()) {
                            let text = crate::tex::escape(t.trim());
                            inner = vec![Inline::Math(format!("\\fbox{{{text}}}"))];
                        }
                    }
                    // The name of a key.
                    if let (true, [Inline::Code(t)]) =
                        (outlined && !ctx.words_only, inner.as_slice())
                    {
                        if (1..=12).contains(&t.trim().chars().count()) {
                            let text = crate::tex::escape(t.trim());
                            inner = vec![Inline::Math(format!("\\fbox{{\\texttt{{{text}}}}}"))];
                        }
                    }
                    if let [Inline::Held(blocks)] = inner.as_slice() {
                        if let Some(words) = lone_words(blocks) {
                            inner = words.clone();
                        }
                    }
                    super::graphic::shrink_inline(&mut inner, part);
                    Ok(inner)
                },
                |body| super::figure::words_inline(body),
            )?;
            match result {
                Ok(body)
                    if !framed
                        && (ctx.sections > 0 || ctx.watch.in_text())
                        && stacked(&body).is_some() =>
                {
                    out.extend(stacked(&body).map(Inline::Stack));
                }
                // Authors side by side on the title page, each in a box.
                Ok(body) if ctx.watch.open && has_break(&body) => {
                    out.push(Inline::Break);
                    out.extend(body);
                    out.push(Inline::Break);
                }
                Ok(body) => out.extend(body),
                Err(graphic) => out.push(Inline::Graphic(graphic)),
            }
        }
    } else if let Some(elem) = child.to_packed::<StrongElem>() {
        // Maths in it is bold too.
        let delta = TextElem::delta
            .set(WeightDelta(elem.delta.get(styles)))
            .wrap();
        let styles = styles.chain(&delta);
        marked(ctx, &elem.body, styles, locator, out, Inline::Strong)?;
    } else if let Some(elem) = child.to_packed::<EmphElem>() {
        marked(ctx, &elem.body, styles, locator, out, Inline::Emph)?;
    } else if let Some(elem) = child.to_packed::<SubElem>() {
        marked(ctx, &elem.body, styles, locator, out, Inline::Sub)?;
    } else if let Some(elem) = child.to_packed::<SuperElem>() {
        marked(ctx, &elem.body, styles, locator, out, Inline::Super)?;
    } else if let Some(elem) = child.to_packed::<UnderlineElem>() {
        match super::blank::under(ctx, &elem.body, styles) {
            Some(blank) => out.push(blank),
            None => marked(ctx, &elem.body, styles, locator, out, Inline::Underline)?,
        }
    } else if let Some(elem) = child.to_packed::<OverlineElem>() {
        marked(ctx, &elem.body, styles, locator, out, Inline::Overline)?;
    } else if let Some(elem) = child.to_packed::<StrikeElem>() {
        marked(ctx, &elem.body, styles, locator, out, Inline::Strike)?;
    } else if let Some(elem) = child.to_packed::<HighlightElem>() {
        let color = match elem.fill.get_ref(styles) {
            Some(Paint::Solid(color)) => super::rgb(color),
            Some(_) => super::rgb(&Color::YELLOW),
            // A frame only.
            None => {
                out.extend(ctx.inlines(&elem.body, locator, styles)?);
                return Ok(());
            }
        };
        let at = out.len();
        marked(ctx, &elem.body, styles, locator, out, Inline::Quoted)?;
        for inline in &mut out[at..] {
            if let Inline::Quoted(body) = inline {
                *inline = Inline::Highlight(color, std::mem::take(body));
            }
        }
    } else if let Some(elem) = child.to_packed::<SmallcapsElem>() {
        marked(ctx, &elem.body, styles, locator, out, Inline::SmallCaps)?;
    } else if let Some(elem) = child.to_packed::<QuoteElem>() {
        if elem.quotes.get(styles).unwrap_or(true) {
            marked(ctx, &elem.body, styles, locator, out, Inline::Quoted)?;
        } else {
            out.extend(ctx.inlines(&elem.body, locator, styles)?);
        }
        // In a line Typst prints a work, and not a name.
        if let Some(Attribution::Label(label)) = elem.attribution.get_ref(styles) {
            out.push(Inline::Text(" ".into()));
            out.push(refs::cite_label(label_name(*label)));
        }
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
        let text = super::raw_text(child);
        // `raw("a\nb")` in a line or in a cell.
        for (i, line) in text.trim_end().split('\n').enumerate() {
            if i > 0 {
                out.push(Inline::Break);
            }
            if !line.is_empty() {
                out.push(Inline::Code(line.to_string()));
            }
        }
    } else if let Some(elem) = child.to_packed::<RefElem>() {
        refs::reference(ctx, elem, styles, locator, None, out)?;
    } else if let Some(elem) = child.to_packed::<CiteGroup>() {
        refs::cites(ctx, &elem.children, Some(elem), styles, locator, out)?;
    } else if child.is::<CiteElem>() {
        refs::cites(ctx, std::slice::from_ref(child), None, styles, locator, out)?;
    } else if let Some(elem) = child.to_packed::<LinkElem>() {
        refs::link(ctx, elem, styles, locator, out)?;
    } else if let Some(elem) = child.to_packed::<DirectLinkElem>() {
        out.extend(ctx.inlines(&elem.body, locator, styles)?);
    } else if let Some(elem) = child.to_packed::<FootnoteElem>() {
        match &elem.body {
            FootnoteBody::Content(body) => {
                // A note to bold words is not bold itself.
                let body = body
                    .clone()
                    .set(TextElem::delta, WeightDelta(-styles.get(TextElem::delta).0))
                    .set(TextElem::emph, styles.get(TextElem::emph));
                let body = ctx.blocks(&body, locator, styles)?;
                let number = note_number(ctx, elem, styles);
                out.push(Inline::Footnote {
                    body,
                    label: elem.label().map(label_name),
                    number,
                    bare: false,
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
        // The author moves letters closer, or hardly apart: no space to read.
        let small = match elem.amount {
            Spacing::Rel(rel) if rel.rel.is_zero() => {
                let size = styles.resolve(TextElem::size).to_pt();
                Some(rel.abs.resolve(styles).to_pt() / size.max(1.0)).filter(|em| *em < 0.2)
            }
            _ => None,
        };
        if let Some(em) = small {
            if em >= 0.08 {
                let text = ctx.sections > 0 || ctx.watch.in_text();
                push_raw(out, if text { THIN } else { " " });
            }
        } else if let (true, Spacing::Rel(rel)) = (ctx.spaced, elem.amount) {
            let size = styles.resolve(TextElem::size).to_pt();
            let em = rel.abs.resolve(styles).to_pt() / size.max(1.0);
            let quads = (em.max(0.0) + 0.2).min(6.0) as usize;
            push_raw(out, if quads > 0 { "\u{2003}" } else { " " });
            (1..quads).for_each(|_| push_raw(out, "\u{2003}"));
        } else if ctx.watch.open && wide {
            push_raw(out, &super::front::text::GAP.to_string());
        } else {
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
    holding(ctx, out, |ctx, out| {
        super::block::block(ctx, child, styles, locator, out)
    })
}

fn holding(
    ctx: &mut Ctx,
    out: &mut Inlines,
    lower: impl FnOnce(&mut Ctx, &mut Vec<crate::ir::Block>) -> SourceResult<()>,
) -> SourceResult<()> {
    let hold = std::mem::replace(&mut ctx.hold, false);
    let mut blocks = Vec::new();
    let result = lower(ctx, &mut blocks);
    ctx.hold = hold;
    result?;
    use crate::ir::Block;
    // On the title page only what they say counts.
    let title = ctx.watch.before_headings();
    let small = |b: &Block| match b {
        Block::Par(_) | Block::Graphic(_) => true,
        Block::Align(_, inner) => title || !inner.iter().any(is_display),
        _ => false,
    };
    if hold && !blocks.iter().all(small) {
        out.push(Inline::Held(blocks));
    } else {
        out.extend(flatten(blocks));
    }
    Ok(())
}

/// Whether a block is a formula set apart, not a line of words or a drawing.
fn is_display(block: &crate::ir::Block) -> bool {
    use crate::ir::Block;
    match block {
        Block::Par(p) => {
            let mut full = p.iter().filter(|i| match i {
                Inline::Text(t) => !t.trim().is_empty(),
                Inline::Break | Inline::NoBreakSpace => false,
                _ => true,
            });
            full.clone().next().is_some() && full.all(|i| matches!(i, Inline::Math(_)))
        }
        Block::Align(_, inner) => inner.iter().any(is_display),
        Block::Graphic(_) => false,
        _ => true,
    }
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
            Block::Pairs(items) => items
                .into_iter()
                .flat_map(|(label, body)| {
                    (label.into_iter())
                        .chain([Inline::Text(" ".into())])
                        .chain(flatten(body))
                        .chain([Inline::Break])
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
    if look == (Look { mono: true, ..base }) {
        if let Some(Inline::Code(last)) = out.last_mut() {
            last.push_str(&text);
            return;
        }
    }
    // `▶` from a font for code.
    let sign = text.chars().all(|c| !c.is_ascii() && !c.is_alphanumeric());
    let mut inline = if look.mono && !base.mono && !sign {
        Inline::Code(text)
    } else {
        Inline::Text(text)
    };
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

/// Part of a space.
const THIN: &str = "\u{2009}";

fn push_raw(out: &mut Inlines, text: &str) {
    if let Some(Inline::Text(last)) = out.last_mut() {
        if [" ", THIN].contains(&text) && last.ends_with(' ') {
            return;
        }
        // Beside a space it is not seen.
        if text == " " && last.ends_with(THIN) {
            last.truncate(last.len() - THIN.len());
        }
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
        | Inline::Overline(b)
        | Inline::Turned(_, b)
        | Inline::Strike(b)
        | Inline::Sub(b)
        | Inline::Super(b)
        | Inline::Colored(_, b)
        | Inline::Highlight(_, b)
        | Inline::Quoted(b)
        | Inline::Link { body: b, .. } => last_char(b),
        Inline::Break => Some('\n'),
        _ => Some('x'),
    }
}

/// What is printed so far; `x` stands for what is not text.
fn printed(out: &[Inline], text: &mut String) {
    for inline in out {
        match inline {
            Inline::Text(t) => text.push_str(t),
            Inline::Strong(b)
            | Inline::Emph(b)
            | Inline::SmallCaps(b)
            | Inline::Underline(b)
            | Inline::Colored(_, b)
            | Inline::Link { body: b, .. } => printed(b, text),
            Inline::Break => text.push('\n'),
            Inline::NoBreakSpace => text.push(' '),
            _ => text.push('x'),
        }
    }
}

/// Rebuilds the quoter's state from the quotes already printed.
fn replay(quoter: &mut SmartQuoter, out: &[Inline], quotes: &SmartQuotes) {
    let mut text = String::new();
    printed(out, &mut text);
    let mut before = None;
    let mut rest = text.as_str();
    while let Some(c) = rest.chars().next() {
        // French marks are two characters long.
        let mark = |s: &str| !s.is_empty() && rest.starts_with(s);
        let len = if mark(quotes.double_open) {
            quoter.quote(before, quotes, true);
            quotes.double_open.len()
        } else if mark(quotes.double_close) {
            quoter.quote(before, quotes, true);
            quotes.double_close.len()
        } else if mark(quotes.single_open) {
            quoter.quote(before, quotes, false);
            quotes.single_open.len()
        } else if mark(quotes.single_close) {
            quoter.quote(before, quotes, false);
            quotes.single_close.len()
        } else {
            c.len_utf8()
        };
        before = rest[..len].chars().last();
        rest = &rest[len..];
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
        // `@a @b` is one citation of two works.
        if let Inline::Cite(cite) = &inline {
            let gap = matches!(out.last(), Some(Inline::Text(t)) if t.trim().is_empty());
            let at = out.len().checked_sub(if gap { 2 } else { 1 });
            if let Some(Inline::Cite(last)) = at.and_then(|at| out.get_mut(at)) {
                if last.form == cite.form && cite.form == crate::ir::CiteForm::Normal {
                    last.items.extend(cite.items.iter().cloned());
                    if gap {
                        out.pop();
                    }
                    continue;
                }
            }
        }
        match (out.last_mut(), inline) {
            (Some(Inline::Text(a)), Inline::Text(b)) => a.push_str(&b),
            (Some(Inline::Strong(a)), Inline::Strong(b)) => join(a, b),
            (Some(Inline::Emph(a)), Inline::Emph(b)) => join(a, b),
            (Some(Inline::Colored(c, a)), Inline::Colored(d, b)) if *c == d => join(a, b),
            (_, inline) => out.push(inline),
        }
    }
    if let Some(Inline::Text(t)) = out.first_mut() {
        *t = t.trim_start_matches([' ', '\n', '\u{2009}']).to_string();
    }
    if let Some(Inline::Text(t)) = out.last_mut() {
        *t = t.trim_end_matches([' ', '\n', '\u{2009}']).to_string();
    }
    out.retain(|i| !matches!(i, Inline::Text(t) if t.is_empty()));
    out
}
