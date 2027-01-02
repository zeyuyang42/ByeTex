//! Block-level lowering: paragraphs, headings, lists, quotes, code, layout.

use comemo::Track;
use typst::diag::SourceResult;
use typst::foundations::{Content, Context, Smart, StyleChain};
use typst::introspection::{Locator, MetadataElem, SplitLocator, TagElem};
use typst::layout::{
    AlignElem, BlockBody, BlockElem, BoxElem, ColbreakElem, ColumnsElem, FixAlignment,
    FixedAlignment, GridElem, HElem, HideElem, MoveElem, PadElem, PagebreakElem, PlaceElem,
    PlacementScope, StackChild, StackElem, VElem,
};
use typst::layout::{RepeatElem, RotateElem, ScaleElem, SkewElem};
use typst::math::EquationElem;
use typst::model::{
    Attribution, BibliographyElem, DividerElem, EnumElem, FigureElem, HeadingElem, ListElem,
    ListMarker, OutlineElem, ParElem, ParbreakElem, QuoteElem, Refable, TableElem, TermsElem,
    TitleElem,
};
use typst::routines::Pair;
use typst::text::{RawElem, SpaceElem};
use typst::visualize::{
    CircleElem, CurveElem, EllipseElem, ImageElem, LineElem, RectElem, SquareElem,
};
use typst_html::HtmlElem;

use super::front::{BOX_CLOSE, BOX_OPEN};
use super::{end_of, label_name, started, Ctx, Look};
use crate::engine::{BODY_END, BODY_START};
use crate::ir::{self, Block};

use super::{algorithm, figure, theorem};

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
    parts.body = theorem::in_flow(std::mem::take(&mut parts.body));
    parts.after = theorem::in_flow(std::mem::take(&mut parts.after));
    for blocks in [&mut parts.body, &mut parts.after] {
        theorem::take_labels(blocks, &ctx.shown_numbers);
    }
    super::steps::settle(&mut [&mut parts.body, &mut parts.after]);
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
    // The size of the text around the last table.
    let mut around = None;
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
                            ctx.lenient_blocks(
                                elem,
                                styles,
                                locator,
                                &mut out,
                                |ctx, locator, out| {
                                    let inside = &pairs[i + 1..end];
                                    super::math::block(ctx, elem, inside, styles, locator, out)
                                },
                            );
                            // Its end tag is next.
                            i = end;
                            continue;
                        }
                        Some(end) => {
                            if let Some(heading) = elem.to_packed::<HeadingElem>() {
                                let inside = &pairs[i + 1..end];
                                let shown = ctx.lenient(|ctx| {
                                    shown_number(ctx, heading, inside, styles, locator)
                                });
                                ctx.shown = shown.unwrap_or_default();
                            }
                            // Lower the element itself; keep the tags inside.
                            let from = ctx.nodes.len();
                            if elem.is::<FigureElem>() {
                                let shown =
                                    pairs[i + 1..end].iter().find(|(c, _)| !c.is::<TagElem>());
                                ctx.place = shown.map(|(_, s)| s.get(AlignElem::alignment));
                                let on = styles.get_ref(EquationElem::numbering).is_some();
                                ctx.uncounted = on
                                    && shown.is_some_and(|(_, s)| {
                                        s.get_ref(EquationElem::numbering).is_none()
                                    });
                            }
                            if let Some(figure) = elem.to_packed::<FigureElem>() {
                                let inside = &pairs[i + 1..end];
                                let example =
                                    ctx.lenient(|ctx| figure::example(ctx, figure, inside, styles));
                                if let Some(Some(blocks)) = example {
                                    ctx.place = None;
                                    ctx.uncounted = false;
                                    out.extend(blocks);
                                    i = end + 1;
                                    continue;
                                }
                            }
                            // `show figure: set math.equation(numbering: none)`
                            let numbers = ctx.place.is_some().then(|| {
                                let shown = pairs[i + 1..end].iter();
                                shown.filter(|(c, _)| !c.is::<TagElem>()).map(|(_, s)| {
                                    EquationElem::numbering
                                        .set(s.get_cloned(EquationElem::numbering))
                                        .wrap()
                                })
                            });
                            let numbers = numbers.and_then(|mut n| n.next());
                            let styles = match &numbers {
                                Some(numbers) => styles.chain(numbers),
                                None => styles,
                            };
                            // `show table: it => { show table.cell: …; it }`
                            let mut inside = pairs[i + 1..end].iter();
                            let own = inside.find(|(c, _)| !c.is::<TagElem>());
                            let own = own.filter(|_| elem.is::<TableElem>());
                            let styles = own.map_or(styles, |(_, inner)| *inner);
                            // `show figure: it => { show ref: …; it }`
                            let inner = (elem.is::<FigureElem>())
                                .then(|| {
                                    let mut inside = pairs[i + 1..end].iter();
                                    inside.find(|(c, _)| c.is::<FigureElem>())
                                })
                                .flatten()
                                .filter(|(_, s)| s.recipes().count() > styles.recipes().count());
                            let styles = inner.map_or(styles, |(_, inner)| *inner);
                            ctx.lenient_blocks(
                                elem,
                                styles,
                                locator,
                                &mut out,
                                |ctx, locator, out| block(ctx, elem, styles, locator, out),
                            );
                            if let (Some(elem), Some(Block::Figure(figure))) =
                                (elem.to_packed::<FigureElem>(), out.last_mut())
                            {
                                let shown = &pairs[i + 1..end];
                                let more = ctx.lenient(|ctx| {
                                    figure::lines_below(ctx, elem, styles, shown, figure)
                                });
                                figure.body.extend(more.unwrap_or_default());
                            }
                            if let (Some(elem), Some(Block::Theorem(t))) =
                                (elem.to_packed::<FigureElem>(), out.last_mut())
                            {
                                let label = t.label.clone();
                                if let Some(label) =
                                    label.filter(|l| t.body.is_empty() && ctx.empty.contains_key(l))
                                {
                                    let shown = &pairs[i + 1..end];
                                    let blank =
                                        ctx.lenient(|ctx| figure::shows_nothing(ctx, elem, shown));
                                    if blank == Some(true) {
                                        out.pop();
                                        out.push(Block::Par(vec![ir::Inline::Anchor(label)]));
                                        ctx.tags_once(from, &pairs[i + 1..=end]);
                                        i = end + 1;
                                        continue;
                                    }
                                    ctx.empty.remove(&label);
                                }
                                let nameless = t.name.as_ref().is_none_or(Vec::is_empty);
                                // The rule may print `2.1` where the figure counts 1.
                                let short = t.number.as_ref().is_some_and(|n| !n.contains('.'));
                                let small = !t.word.contains(char::is_uppercase);
                                if nameless || (short || small || !t.italic) && t.kind != "proof" {
                                    let shown = &pairs[i + 1..end];
                                    let head =
                                        ctx.lenient(|ctx| figure::shown_head(ctx, elem, shown));
                                    let (head, italic, bare) = head.unwrap_or_default();
                                    let theorem::Head { word, number, name } = head;
                                    let proof = t.kind == "proof";
                                    if !proof && figure::is_called(&word, &t.word) {
                                        t.word = word;
                                    }
                                    t.italic |= italic && !proof;
                                    if bare {
                                        (t.numbered, t.number) = (false, None);
                                    }
                                    // One piece has one place: in the text, it is no name.
                                    let twice = |n: &Vec<_>| theorem::begins_with_name(&t.body, n);
                                    if nameless && !name.as_ref().is_some_and(twice) {
                                        t.name = name;
                                    }
                                    let own = t.number.clone().unwrap_or_default();
                                    if let Some(number) =
                                        number.filter(|n| n.ends_with(&format!(".{own}")))
                                    {
                                        t.number = Some(number);
                                    }
                                }
                            }
                            if let (
                                Some(raw),
                                Some(Block::Code {
                                    numbered,
                                    text,
                                    title,
                                    ..
                                }),
                            ) = (elem.to_packed::<RawElem>(), out.last_mut())
                            {
                                if raw.block.get(styles) {
                                    let shown = &pairs[i + 1..end];
                                    let around =
                                        ctx.lenient(|ctx| around_code(ctx, elem, shown, text));
                                    let (numbers, name) = around.unwrap_or_default();
                                    *numbered |= numbers;
                                    *title = name;
                                }
                            }
                            ctx.tags_once(from, &pairs[i + 1..=end]);
                            if elem.is::<HeadingElem>() {
                                ctx.lenient(|ctx| resets(ctx, elem, &pairs[i + 1..end]));
                            }
                            around = elem.is::<FigureElem>().then(|| text_size(pairs[i].1));
                            i = end + 1;
                            continue;
                        }
                        // Its end is inside the paragraph that follows.
                        None => ctx.open.push(elem.clone()),
                    }
                } else if let Some(label) = elem.label() {
                    // A paragraph that a link leads to, or something unseen
                    // beside it that carries the label.
                    let prose = elem.is::<ParElem>()
                        || elem.is::<BlockElem>()
                        || elem.is::<GridElem>()
                        || elem.is::<MetadataElem>();
                    let text = ctx.figures == 0 && !ctx.watch.before_headings();
                    if prose && text && super::refs::is_jump_target(ctx, label) {
                        out.push(Block::Par(vec![ir::Inline::Anchor(label_name(label))]));
                    }
                }
            }
            i += 1;
            continue;
        }
        let from = out.len();
        ctx.lenient_blocks(child, styles, locator, &mut out, |ctx, locator, out| {
            block(ctx, child, styles, locator, out)
        });
        i += 1;
        // Small print right under a table explains it.
        let small = |size: &f64| child.is::<ParElem>() && text_size(styles) < size * 0.95;
        if around.as_ref().is_some_and(small) && out.len() == from + 1 && from > 0 {
            let (before, last) = out.split_at_mut(from);
            if let (Some(Block::Figure(figure)), Block::Par(line)) = (before.last_mut(), &last[0]) {
                if super::floats::is_small_print(line, figure) {
                    figure.body.push(Block::Par(line.clone()));
                    out.truncate(from);
                }
            }
        }
        if !child.is::<typst::layout::VElem>() && !child.is::<ParbreakElem>() {
            around = None;
        }
    }
    super::table::rejoin(&mut out);
    anchored(&mut out);
    Ok(out)
}

/// Before what is set out to the left of the line that follows.
const MARK: &str = "byetex-mark";

/// `*`, `#` or `??` in front of a sentence: how good it is, not a drawing.
fn is_mark(body: &Content) -> bool {
    let text = body.plain_text();
    let text = text.trim();
    (1..=3).contains(&text.chars().count()) && text.chars().all(|c| "*#?%!†‡✓√".contains(c))
}

/// Whether an element stands beyond the text, at its left or its right.
fn is_set_out(elem: &PlaceElem, styles: StyleChain) -> bool {
    let dx = elem.dx.resolve(styles);
    let dx = dx.abs.to_pt() + dx.rel.get() * 100.0;
    let right = match elem.alignment.get(styles) {
        Smart::Custom(a) => matches!(
            a.x(),
            Some(typst::layout::HAlignment::Right | typst::layout::HAlignment::End)
        ),
        Smart::Auto => false,
    };
    if right {
        dx > 4.0
    } else {
        dx < -4.0
    }
}

/// `5`, `12a` or `[7]`: the number of a paragraph.
fn is_paragraph_number(line: &ir::Inlines) -> bool {
    let text = super::front::text::plain(line);
    let core = text
        .trim()
        .trim_matches(['(', ')', '[', ']', '.', '§', '¶', ' ', '\u{a0}']);
    let digits = core.trim_end_matches(|c: char| c.is_ascii_lowercase());
    (1..=4).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
        && core.len() <= digits.len() + 1
}

/// Puts the anchor of a paragraph into it.
fn anchored(blocks: &mut Vec<Block>) {
    for at in (1..blocks.len()).rev() {
        let (before, rest) = blocks.split_at_mut(at);
        if let (Some(Block::Par(anchor)), Block::Par(text)) = (before.last(), &mut rest[0]) {
            if matches!(anchor.as_slice(), [ir::Inline::Anchor(n)] if !n.starts_with("byetex-")) {
                text.insert(0, anchor[0].clone());
                blocks.remove(at - 1);
            } else if matches!(anchor.first(), Some(ir::Inline::Anchor(n)) if n == MARK) {
                text.splice(0..0, anchor[1..].to_vec());
                blocks.remove(at - 1);
            }
        }
    }
    for block in blocks {
        if let Block::Par(line) = block {
            line.retain(|i| !matches!(i, ir::Inline::Anchor(n) if n == MARK));
        }
    }
}

fn text_size(styles: StyleChain) -> f64 {
    styles.resolve(typst::text::TextElem::size).to_pt()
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

fn rule(
    ctx: &mut Ctx,
    child: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Option<String>> {
    let fits = child.is::<StackElem>()
        || child.is::<GridElem>()
        || child.is::<BoxElem>()
        || child.is::<BlockElem>();
    if !fits {
        return Ok(None);
    }
    let part = if let Some(grid) = child.to_packed::<GridElem>() {
        1.0 / grid.columns.get_ref(styles).0.len().max(1) as f64
    } else {
        let width = child.to_packed::<BlockElem>().map(|b| b.width.get(styles));
        match width.unwrap_or_default() {
            Smart::Custom(width) => super::graphic::part(ctx, Some(width), styles),
            Smart::Auto => 1.0,
        }
    };
    let share = ctx.share;
    ctx.share *= part;
    let read = super::math::rules::read(ctx, child, styles, locator);
    ctx.share = share;
    read
}

/// Lowers one block-level element.
pub fn block(
    ctx: &mut Ctx,
    child: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Vec<Block>,
) -> SourceResult<()> {
    let alone = child
        .to_packed::<ParElem>()
        .and_then(|p| only_block(&p.body));
    if let Some(inner) = alone {
        block(ctx, inner, styles, locator, out)?;
    } else if let Some(elem) = child.to_packed::<ParElem>() {
        // A paragraph all in one font has nothing to stand out from.
        let mono = std::mem::replace(&mut ctx.base.mono, Look::of(styles).mono);
        let from = out.len();
        let done = par(ctx, out, |ctx| ctx.inlines(&elem.body, locator, styles));
        // Entries of several lines, and those after them.
        let hangs = elem.hanging_indent.get(styles) != typst::layout::Length::zero();
        let mark = |b: &Block| matches!(b, Block::Par(p) if is_hung(p));
        let follows = from > 0 && mark(&out[from - 1]);
        if let (true, [Block::Par(line)]) = (hangs, &mut out[from..]) {
            if follows || line.iter().any(|i| matches!(i, ir::Inline::Break)) {
                line.push(ir::Inline::Anchor(super::HANGS.into()));
            }
        }
        ctx.base.mono = mono;
        done?;
    } else if let Some(rule) = rule(ctx, child, styles, locator)? {
        ctx.seen.text += 1;
        out.push(Block::Par(vec![ir::Inline::Math(rule)]));
    } else if let Some(elem) = child.to_packed::<HeadingElem>() {
        let level = elem.resolve_level(styles).get();
        ctx.seen.text += 1;
        let shown = std::mem::take(&mut ctx.shown);
        let own = elem.numbering.get_ref(styles).as_ref();
        let numbering = own.filter(|_| shown == Shown::Usual);
        let numbered = numbering.is_some() || matches!(shown, Shown::Extra { .. });
        let mut body = ctx.plain_inlines(&elem.body, locator, heading_styles(styles))?;
        let (before, after) = std::mem::take(&mut ctx.around);
        if !before.is_empty() {
            body.insert(0, ir::Inline::Text(before + " "));
        }
        if !after.is_empty() {
            body.push(ir::Inline::Text(format!(" {after}")));
        }
        let mut count = match (elem.location(), numbering.is_some()) {
            (Some(at), true) => {
                let context = Context::new(Some(at), Some(styles));
                let state = elem.counter().get(ctx.engine, context.track(), elem.span());
                state.map(|s| s.0.to_vec()).unwrap_or_default()
            }
            _ => Vec::new(),
        };
        if let Some(typst::model::Numbering::Pattern(p)) = numbering {
            ctx.section_sign |= p
                .pieces
                .first()
                .is_some_and(|(before, _)| before.contains('§'));
        }
        if let (true, Some(printed)) = (level == 1, printed_number(ctx, elem, styles)) {
            let before = match count_of(&printed).as_slice() {
                [first, rest @ ..] if *rest == *count => *first,
                _ => 0,
            };
            let first = *ctx.chapter.get_or_insert(before);
            if first != before && !ctx.in_appendix {
                ctx.chapter = Some(0);
            }
        }
        let mut lettered = numbering.is_some() && level == 1 && is_lettered(ctx, elem, styles);
        if let Shown::Extra {
            count: own,
            letter,
            sign,
        } = shown
        {
            // Short of the numbers above it, the class has to go by its own.
            if own.len() == level {
                count = own;
            }
            lettered = letter;
            ctx.section_sign |= sign;
        }
        if numbered {
            ctx.printed.clone_from(&count);
        }
        if level == 1 && numbering.is_some() {
            if let Some(start) = new_series(ctx, elem, styles, &count) {
                out.push(start);
                lettered = false;
            }
        }
        if level == 1 && numbered && !ctx.in_appendix && (ctx.series.is_none() || lettered) {
            if !lettered {
                ctx.sections += 1;
            } else if ctx.sections > 0
                || calls_itself_appendix(elem, styles)
                || out.iter().any(|b| matches!(b, Block::Bibliography { .. }))
            {
                // Letters from the first heading on are just a numbering.
                ctx.in_appendix = true;
                ctx.series = None;
                // Some papers count on and only print letters.
                let first = count.first().copied().unwrap_or(1);
                let printed = whole_number(ctx, elem, styles);
                let letter = printed.and_then(|p| series_of(&p, first));
                let letter = letter.filter(|(s, _)| s.numerals == ir::Numerals::Letters);
                let number = letter.map_or(1, |(_, number)| number);
                ctx.before_appendix = first.saturating_sub(number);
                out.push(Block::AppendixStart);
            }
        }
        if level == 1 && ctx.in_appendix && lettered {
            out.extend(new_word(ctx, elem, styles));
        }
        let shifted = ctx.in_appendix || ctx.series.is_some();
        if let (Some(first), true) = (count.first_mut(), shifted) {
            *first = first.saturating_sub(ctx.before_appendix);
        }
        ctx.watch.heading(&body);
        out.push(Block::Heading {
            level,
            body,
            label: elem.label().map(label_name),
            numbered,
            count,
        });
    } else if let Some(elem) = child.to_packed::<TitleElem>() {
        let body = match elem.clone().pack().field_by_name("body") {
            Ok(typst::foundations::Value::Content(body)) => Some(body),
            // `#title()` prints what `set document` says.
            _ => styles.get_cloned(typst::model::DocumentElem::title),
        };
        if let Some(body) = body {
            let body = ctx.plain_inlines(&body, locator, styles)?;
            out.push(Block::Heading {
                level: 0,
                body,
                label: None,
                numbered: false,
                count: Vec::new(),
            });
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
        let seen = ctx.seen;
        figure::figure(ctx, elem, styles, locator, out)?;
        ctx.seen = seen;
        ctx.seen.text += 1;
    } else if let Some(elem) = child.to_packed::<TableElem>() {
        let mut table = super::table::table(ctx, elem, styles, locator)?;
        if let Some(table) = table.as_mut().filter(|_| ctx.pseudocode) {
            out.extend(super::table::title_of_steps(table));
        }
        match table {
            Some(table) if ctx.pseudocode && super::table::is_plain(&table) => {
                super::table::pseudocode_rows(table, out);
            }
            Some(table) if super::table::is_gallery(&table) => {
                out.push(Block::Grid(super::table::side_by_side(table)));
            }
            Some(table) => match super::table::inference_rules(&table)
                .filter(|_| !super::table::has_lines(&table))
            {
                Some(rules) => {
                    out.push(Block::Align(ir::Align::Center, vec![Block::Par(rules)]));
                }
                None => out.push(Block::Table(table)),
            },
            None => {}
        }
    } else if let Some(elem) = child.to_packed::<GridElem>() {
        whole_or(ctx, child, styles, locator, out, |ctx, locator, out| {
            super::table::grid(ctx, elem, styles, locator, out)
        })?;
    } else if let Some(elem) = child.to_packed::<ImageElem>() {
        if let Some(graphic) = super::graphic::image(ctx, elem, styles, locator)? {
            out.push(Block::Graphic(graphic));
        }
    } else if let Some(elem) = child.to_packed::<BibliographyElem>() {
        out.extend(super::bib::bibliography(ctx, elem, styles, locator)?);
    } else if let Some(elem) = child.to_packed::<RawElem>() {
        if elem.block.get(styles) {
            let numbered = line_numbers(ctx, elem, styles, locator)?;
            ctx.seen.text += 1;
            out.push(Block::Code {
                numbered,
                text: super::raw_text(child),
                lang: elem.lang.get_cloned(styles).map(Into::into),
                title: None,
            });
        } else {
            push_par(out, vec![ir::Inline::Code(super::raw_text(child))]);
        }
    } else if let Some(elem) = child.to_packed::<QuoteElem>() {
        let mut body = ctx.blocks(&elem.body, locator, styles)?;
        if elem.quotes.get(styles) == Smart::Custom(true) {
            if let [Block::Par(said)] = body.as_mut_slice() {
                *said = vec![ir::Inline::Quoted(std::mem::take(said))];
            }
        }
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
        // In pseudocode the author may have set it to nothing.
        let sign = match elem.marker.get_ref(styles) {
            _ if !ctx.pseudocode => None,
            ListMarker::Content(signs) => {
                let depth = styles.get(ListElem::depth).0 % signs.len().max(1);
                signs.get(depth).map(|s| s.plain_text().to_string())
            }
            ListMarker::Func(_) => Some("•".into()),
        };
        for item in &elem.children {
            items.push(ir::ListItem {
                number: None,
                mark: sign.clone(),
                label: item.label().map(label_name),
                body: ctx.blocks(&item.body, locator, styles)?,
            });
        }
        out.push(Block::List(ir::List {
            ordered: false,
            pattern: None,
            start: 1,
            look: None,
            tight: elem.tight.get(styles),
            items,
        }));
    } else if let Some(elem) = child.to_packed::<EnumElem>() {
        out.push(Block::List(enumeration(ctx, elem, styles, locator)?));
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
            // Our own rule put this block around an element we read ourselves.
            Some(BlockBody::Content(body))
                if body.is::<QuoteElem>() || body.is::<RawElem>() || body.is::<EquationElem>() =>
            {
                let from = out.len();
                block(ctx, body, styles, locator, out)?;
                if let (true, [Block::Equation(eq)]) = (has_frame(elem, styles), &mut out[from..]) {
                    *eq = super::math::typed::framed(eq);
                }
            }
            Some(BlockBody::Content(body)) => {
                if let Some(found) = figure::typed_algorithm(ctx, body, styles, locator)? {
                    out.push(found);
                    return Ok(());
                }
                let text = in_text(ctx, out);
                let framed = has_frame(elem, styles);
                let spare = elem.inset.get_cloned(styles).left;
                let boxed = elem.inset.get_cloned(styles).unwrap_or_default() != Default::default()
                    || !elem.width.get(styles).is_auto();
                whole_or(ctx, child, styles, locator, out, |ctx, locator, out| {
                    ctx.seen.frames += usize::from(framed);
                    let part = match elem.width.get(styles) {
                        Smart::Custom(width) => super::graphic::part(ctx, Some(width), styles),
                        Smart::Auto => 1.0,
                    };
                    let share = ctx.share;
                    ctx.share *= part;
                    let sides = elem.inset.get_cloned(styles);
                    let side = |s: Option<_>| s.map_or(0.0, |s| em(s, styles));
                    let set_in = side(sides.left) >= 1.0 && !framed;
                    let spaced = ctx.spaced;
                    ctx.spaced |= set_in && has_gaps(body);
                    let mut inner = ctx.blocks(body, locator, styles)?;
                    ctx.spaced = spaced;
                    ctx.share = share;
                    super::graphic::shrink(&mut inner, part);
                    if ctx.pseudocode {
                        if let Some(left) = spare {
                            algorithm::shift(&mut inner, em(left, styles));
                        }
                    }
                    let inset = is_set_in(side(sides.left), side(sides.right))
                        || side(sides.left) >= 0.5 && has_bar(elem, styles)
                        || part < 0.95 && is_centred(styles) && !is_centred_inside(body);
                    let deep = side(sides.left).min(side(sides.right)) >= 1.5;
                    if !framed
                        && (inset && is_quotation(ctx, without_list(&inner, deep), text)
                            || set_in && is_verse(ctx, &inner, text))
                    {
                        out.push(Block::Quote {
                            body: inner,
                            attribution: None,
                        });
                        return Ok(());
                    }
                    let plain = framed || !boxed;
                    if !plain {
                        ctx.mark(out, BOX_OPEN);
                    }
                    container(ctx, inner, framed, out);
                    if !plain {
                        ctx.mark(out, BOX_CLOSE);
                    }
                    Ok(())
                })?;
            }
            Some(_) => draw(ctx, child, styles, locator, out)?,
            None => {
                // A block of colour or a frame around nothing.
                if elem.fill.get_ref(styles).is_some() {
                    draw(ctx, child, styles, locator, out)?;
                }
            }
        }
    } else if let Some(elem) = child.to_packed::<AlignElem>() {
        let place = elem.alignment.get(styles);
        let body = elem.body.clone().set(AlignElem::alignment, place);
        let in_text = in_text(ctx, out);
        let before = std::mem::replace(&mut ctx.in_text, in_text);
        let inner = ctx.blocks(&body, locator, styles)?;
        ctx.in_text = before;
        let align = match elem.alignment.get(styles).x() {
            Some(x) => match x.fix(typst::layout::Dir::LTR) {
                FixedAlignment::Start => ir::Align::Left,
                FixedAlignment::Center => ir::Align::Center,
                FixedAlignment::End => ir::Align::Right,
            },
            None => ir::Align::Left,
        };
        if align == ir::Align::Left || matches!(inner.as_slice(), [Block::Quote { .. }]) {
            out.extend(inner);
        } else if !inner.is_empty() {
            out.push(Block::Align(align, inner));
        }
    } else if let Some(elem) = child.to_packed::<PadElem>() {
        let [left, right] =
            [elem.left.get(styles), elem.right.get(styles)].map(|side| em(side, styles));
        let spaced = ctx.spaced;
        ctx.spaced |= left >= 1.0 && has_gaps(&elem.body);
        // A picture far from the margins is small.
        let size = styles.resolve(typst::text::TextElem::size).to_pt();
        let part = 1.0 - (left + right) * size / super::graphic::available(ctx, styles);
        let part = if (0.05..0.8).contains(&part) {
            part
        } else {
            1.0
        };
        let share = ctx.share;
        ctx.share *= part;
        let mut inner = ctx.blocks(&elem.body, locator, styles)?;
        ctx.share = share;
        super::graphic::shrink(&mut inner, part);
        ctx.spaced = spaced;
        let text = in_text(ctx, out);
        if ctx.pseudocode {
            algorithm::shift(&mut inner, em(elem.left.get(styles), styles));
        }
        ctx.mark(out, BOX_OPEN);
        let quoted = is_set_in(left, right)
            && is_quotation(ctx, without_list(&inner, left.min(right) >= 1.5), text)
            || left >= 1.0 && is_verse(ctx, &inner, text);
        match quoted {
            true => out.push(Block::Quote {
                body: inner,
                attribution: None,
            }),
            false => out.extend(inner),
        }
        ctx.mark(out, BOX_CLOSE);
    } else if let Some(elem) = child.to_packed::<ColumnsElem>() {
        let outer = (ctx.share, ctx.span);
        let n = elem.count.get(styles).get() as f64;
        let gutter = elem.gutter.resolve(styles);
        let room = super::graphic::available(ctx, styles);
        let gutter = gutter.rel.get() + gutter.abs.to_pt() / room;
        let part = ((1.0 - (n - 1.0) * gutter) / n).clamp(0.1, 1.0);
        ctx.share *= part;
        ctx.span *= part;
        let body = ctx.blocks(&elem.body, locator, styles);
        (ctx.share, ctx.span) = outer;
        out.extend(body?);
    } else if let Some(elem) = child.to_packed::<MoveElem>() {
        ctx.seen.places += 1;
        out.extend(ctx.blocks(&elem.body, locator, styles)?);
    } else if let Some(elem) = child.to_packed::<PlaceElem>() {
        if !elem.float.get(styles) {
            ctx.seen.places += 1;
        }
        let mark = !elem.float.get(styles) && is_mark(&elem.body);
        if mark {
            ctx.seen.places -= 1;
        }
        let outer = (ctx.share, ctx.span);
        let across = elem.scope.get(styles) == PlacementScope::Parent;
        if across {
            ctx.across(styles);
        }
        let body = ctx.blocks(&elem.body, locator, styles);
        (ctx.share, ctx.span) = outer;
        let mut body = body?;
        if let [Block::Par(line)] = body.as_mut_slice() {
            let number = !elem.float.get(styles)
                && ctx.figures == 0
                && is_set_out(elem, styles)
                && is_paragraph_number(line);
            if number {
                line.push(ir::Inline::NoBreakSpace);
            }
            if mark || number {
                line.insert(0, ir::Inline::Anchor(MARK.into()));
            }
        }
        // Several figures next to each other had a part of the page each.
        let parts = in_columns(&elem.body)
            && body
                .iter()
                .filter(|b| matches!(b, Block::Figure(_)))
                .count()
                > 1;
        if across && !parts {
            body.iter_mut().for_each(widen);
        }
        out.extend(body);
    } else if let Some(elem) = child.to_packed::<ScaleElem>() {
        out.extend(ctx.blocks(&elem.body, locator, styles)?);
    } else if let Some(elem) = child.to_packed::<RotateElem>() {
        let from = out.len();
        turned(ctx, child, &elem.body, styles, locator, out)?;
        // Upright names of columns and rows.
        let angle = -elem.angle.get(styles).to_deg().round() as i32;
        if let [Block::Par(text)] = &mut out[from..] {
            let words = figure::words_inline(text);
            if angle.abs() == 90 && (1..=6).contains(&words) {
                *text = vec![ir::Inline::Turned(angle, std::mem::take(text))];
            }
        }
    } else if let Some(elem) = child.to_packed::<SkewElem>() {
        turned(ctx, child, &elem.body, styles, locator, out)?;
    } else if let Some(elem) = child.to_packed::<StackElem>() {
        whole_or(ctx, child, styles, locator, out, |ctx, locator, out| {
            stack(ctx, elem, styles, locator, out)
        })?;
    } else if let Some(elem) = child.to_packed::<RectElem>() {
        shape(
            ctx,
            child,
            elem.body.get_ref(styles).as_ref(),
            styles,
            locator,
            out,
        )?;
    } else if let Some(elem) = child.to_packed::<SquareElem>() {
        shape(
            ctx,
            child,
            elem.body.get_ref(styles).as_ref(),
            styles,
            locator,
            out,
        )?;
    } else if let Some(elem) = child.to_packed::<CircleElem>() {
        shape(
            ctx,
            child,
            elem.body.get_ref(styles).as_ref(),
            styles,
            locator,
            out,
        )?;
    } else if let Some(elem) = child.to_packed::<EllipseElem>() {
        shape(
            ctx,
            child,
            elem.body.get_ref(styles).as_ref(),
            styles,
            locator,
            out,
        )?;
    } else if let Some(elem) = child.to_packed::<HtmlElem>() {
        if let Some(body) = elem.body.get_ref(styles) {
            if super::inline::handles(body) {
                par(ctx, out, |ctx| {
                    let mut inline = Vec::new();
                    super::inline::element(ctx, body, styles, locator, &mut inline)?;
                    Ok(inline)
                })?;
            } else {
                out.extend(ctx.blocks(body, locator, styles)?);
            }
        }
    } else if child.is::<PagebreakElem>() {
        // Page breaks are the class's business; a weak one is not even visible.
    } else if child.is::<DividerElem>() {
        out.push(Block::Rule);
    } else if let Some(elem) = child.to_packed::<LineElem>() {
        if is_rule(elem, styles) {
            out.push(Block::Rule);
        } else {
            draw(ctx, child, styles, locator, out)?;
        }
    } else if let Some(blank) = super::blank::read(ctx, child, styles) {
        let line = matches!(
            blank,
            ir::Inline::Blank {
                width: None,
                dots: false
            }
        );
        // Above the text it sets the parts of the title page apart.
        match (ctx.sections > 0 || ctx.watch.in_text(), line) {
            (true, _) => out.push(Block::Par(vec![blank])),
            (false, true) if !child.is::<RepeatElem>() => out.push(Block::Rule),
            (false, _) => {}
        }
    } else if let Some(elem) = child.to_packed::<BoxElem>() {
        if let Some(body) = elem.body.get_ref(styles) {
            let framed = is_framed_box(child, styles);
            whole_or(ctx, child, styles, locator, out, |ctx, locator, out| {
                ctx.seen.frames += usize::from(framed);
                let part = match elem.width.get(styles) {
                    typst::layout::Sizing::Rel(width) => {
                        super::graphic::part(ctx, Some(width), styles)
                    }
                    _ => 1.0,
                };
                let share = ctx.share;
                ctx.share *= part;
                let mut inner = ctx.blocks(body, locator, styles)?;
                ctx.share = share;
                super::graphic::shrink(&mut inner, part);
                container(ctx, inner, framed, out);
                Ok(())
            })?;
        }
    } else if let Some(elem) = child.to_packed::<HideElem>() {
        // What is hidden may carry the label of a statement typed by hand.
        let known = ctx.empty.len();
        let inner = figure::aside(ctx, |ctx| ctx.blocks(&elem.body, locator, styles))?;
        if ctx.empty.len() > known {
            let anchor = |b: &Block| match b {
                Block::Par(p) => match p.as_slice() {
                    [ir::Inline::Anchor(name)] => ctx.empty.contains_key(name),
                    _ => false,
                },
                _ => false,
            };
            out.extend(inner.into_iter().filter(anchor));
        }
    } else if child.is::<OutlineElem>() {
        // The class makes its own list, with a heading of its own.
        let listed = |b: &Block| {
            matches!(
                b,
                Block::Heading {
                    numbered: false,
                    ..
                }
            )
        };
        if out.last().is_some_and(listed) {
            out.pop();
        }
    } else if is_unseen(child, styles)
        || child.is::<SpaceElem>()
        || child.is::<ParbreakElem>()
        || child.is::<ColbreakElem>()
        || child.is::<HElem>()
        || child.is::<VElem>()
        || child.is::<RepeatElem>()
    {
        // A table of contents is regenerated by classes that want one; the
        // rest is spacing.
    } else if super::inline::handles(child) {
        par(ctx, out, |ctx| {
            let mut inline = Vec::new();
            super::inline::element(ctx, child, styles, locator, &mut inline)?;
            Ok(inline)
        })?;
    } else {
        draw(ctx, child, styles, locator, out)?;
    }
    Ok(())
}

/// Lowers a container with `lower`, unless it turns out to be a drawing.
fn whole_or(
    ctx: &mut Ctx,
    child: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Vec<Block>,
    lower: impl FnOnce(&mut Ctx, &mut SplitLocator, &mut Vec<Block>) -> SourceResult<()>,
) -> SourceResult<()> {
    let result = figure::or_draw(
        ctx,
        child,
        styles,
        locator,
        |ctx, locator| {
            let mut inner = Vec::new();
            lower(ctx, locator, &mut inner)?;
            Ok(inner)
        },
        |blocks| figure::words(blocks),
    )?;
    match result {
        Ok(inner) => out.extend(inner),
        Err(graphic) => out.push(Block::Graphic(graphic)),
    }
    Ok(())
}

/// Lines that the author divides, with gaps wider than a space in them.
fn has_gaps(body: &Content) -> bool {
    let (mut breaks, mut gaps) = (false, false);
    let _ = body.traverse(&mut |c: Content| {
        breaks |= c.is::<typst::text::LinebreakElem>();
        gaps |= c.to_packed::<HElem>().is_some_and(|h| match h.amount {
            typst::layout::Spacing::Rel(rel) => {
                rel.abs.em.get() >= 0.8 || rel.abs.abs.to_pt() >= 8.0
            }
            typst::layout::Spacing::Fr(_) => false,
        });
        std::ops::ControlFlow::<()>::Continue(())
    });
    breaks && gaps
}

/// Whether the title page is over: also behind a heading of any name and two
/// real paragraphs, or one if nothing on a title page has that name.
fn in_text(ctx: &Ctx, before: &[Block]) -> bool {
    let long = |b: &&Block| matches!(b, Block::Par(p) if super::front::text::plain(p).len() > 200);
    let heading = before
        .iter()
        .rposition(|b| matches!(b, Block::Heading { .. }));
    let section = |at: usize| match &before[at] {
        Block::Heading { body, .. } => {
            let name = super::front::text::plain(body);
            use super::front::words::{head, lead};
            at > 0 && lead(&name).is_none() && head(&name).is_none()
        }
        _ => false,
    };
    ctx.sections > 0
        || ctx.in_text
        || ctx.watch.in_text()
        || heading.is_some_and(|at| {
            let said = before[at..].iter().filter(long).count();
            said > 1 || section(at) && before[at..].iter().any(|b| matches!(b, Block::Par(_)))
        })
}

/// Short lines divided by the author, as in a poem.
fn is_verse(ctx: &Ctx, inner: &[Block], in_text: bool) -> bool {
    use ir::Inline;
    let is_break = |i: &Inline| matches!(i, Inline::Break);
    let short = |line: &[Inline]| {
        let text = super::front::text::plain(line);
        text.chars().count() <= 60 && text.chars().any(char::is_alphabetic)
    };
    // A name in bold is the head of something else.
    let verse = |p: &[Inline]| {
        !matches!(p.first(), Some(Inline::Strong(_))) && p.split(is_break).all(short)
    };
    !ctx.pseudocode
        && !ctx.words_only
        && in_text
        && inner.iter().all(|b| matches!(b, Block::Par(p) if verse(p)))
        && inner
            .iter()
            .any(|b| matches!(b, Block::Par(p) if p.iter().any(is_break)))
}

fn is_centred(styles: StyleChain) -> bool {
    let x = styles.get(AlignElem::alignment).x();
    x.is_some_and(|x| matches!(x.fix(typst::layout::Dir::LTR), FixedAlignment::Center))
}

/// Whether the text in a block in the middle is not set to the left again.
fn is_centred_inside(body: &Content) -> bool {
    let left = body.traverse(&mut |c: Content| {
        let align = c
            .to_packed::<AlignElem>()
            .map(|a| a.alignment.get(StyleChain::default()));
        let x = align.and_then(|a| a.x());
        match x.map(|x| x.fix(typst::layout::Dir::LTR)) {
            Some(FixedAlignment::Start) => std::ops::ControlFlow::Break(()),
            _ => std::ops::ControlFlow::Continue(()),
        }
    });
    left.is_continue()
}

/// From both sides, or so far from the left that it is no list. In ems.
fn is_set_in(left: f64, right: f64) -> bool {
    left.min(right) >= 0.5 || left >= 2.1
}

/// What is quoted before a list of its parts: `deep` if it is set in so far
/// that the list does not explain it.
fn without_list(inner: &[Block], deep: bool) -> &[Block] {
    match inner {
        [text @ .., Block::List(_)] if deep && !text.is_empty() => text,
        _ => inner,
    }
}

/// Whether text set in from both sides is a quotation: whole sentences without
/// a head such as `Proof.`, and not on the title page.
fn is_quotation(ctx: &Ctx, inner: &[Block], in_text: bool) -> bool {
    use ir::Inline;
    let said: String = inner
        .iter()
        .map(|b| match b {
            Block::Par(body) => super::front::text::plain(body) + " ",
            _ => String::new(),
        })
        .collect();
    let Some(Block::Par(first)) = inner.first() else {
        return false;
    };
    let mut shown = first
        .iter()
        .filter(|i| !matches!(i, Inline::Anchor(_)))
        .skip_while(|i| matches!(i, Inline::Text(t) if t.trim().is_empty()));
    let head = match shown.next() {
        Some(Inline::Strong(_) | Inline::SmallCaps(_)) => true,
        Some(Inline::Colored(_, b)) => matches!(b.first(), Some(Inline::Strong(_))),
        Some(Inline::Emph(b)) => {
            let words = super::front::text::plain(b);
            let closed =
                words.trim_end().ends_with(['.', ':']) && words.split_whitespace().count() <= 8;
            match shown.next() {
                Some(Inline::Text(t)) => closed || t.trim_start().starts_with(['.', ':']),
                next => closed && next.is_some(),
            }
        }
        _ => false,
    };
    !ctx.pseudocode
        && !ctx.words_only
        && in_text
        && match inner {
            // Who said it stands at the right.
            [text @ .., Block::Align(ir::Align::Right, who)] => [text, who],
            text => [text, &[]],
        }
        .iter()
        .all(|part| part.iter().all(|b| matches!(b, Block::Par(_))))
        && !head
        && said.split_whitespace().count() >= 8
}

/// What a block holds: a theorem, a box, or just its content.
fn container(ctx: &Ctx, inner: Vec<Block>, framed: bool, out: &mut Vec<Block>) {
    if inner.is_empty() {
        return;
    }
    if ctx.pseudocode {
        out.extend(inner);
        return;
    }
    let inner = match theorem::several(theorem::with_labels(inner)) {
        Ok(statements) => {
            out.extend(statements);
            return;
        }
        Err(inner) => inner,
    };
    match theorem::from_block(inner) {
        Ok(theorem) => out.push(Block::Theorem(theorem)),
        // The lines above and below are what is left of the box.
        Err(mut inner) if framed && matches!(inner.as_slice(), [Block::Table(_)]) => {
            if let [Block::Table(table)] = inner.as_mut_slice() {
                if table.vrules.iter().all(|v| !v) {
                    for rule in [0, table.rows.len()] {
                        if let Some(rule @ ir::RowRule::None) = table.rules.get_mut(rule) {
                            *rule = ir::RowRule::Full { heavy: true };
                        }
                    }
                }
            }
            out.extend(inner);
        }
        // The box around a theorem, a table or a picture is decoration.
        Err(inner)
            if framed
                && !matches!(
                    inner.as_slice(),
                    [Block::Theorem(_)
                        | Block::Table(_)
                        | Block::Graphic(_)
                        | Block::Figure(_)
                        | Block::Algorithm(_)
                        | Block::Code { .. }
                        | Block::Boxed(_)]
                ) =>
        {
            // One frame is enough for a title bar and the text under it.
            let boxes = inner.iter().all(|b| matches!(b, Block::Boxed(_)));
            out.push(Block::Boxed(if boxes || theorem::has_title_bar(&inner) {
                theorem::unbox(inner)
            } else {
                inner
            }));
        }
        Err(inner) => out.extend(inner),
    }
}

pub(super) fn is_framed_box(child: &Content, styles: StyleChain) -> bool {
    child.to_packed::<BoxElem>().is_some_and(|elem| {
        let stroke = elem.stroke.get_cloned(styles);
        let sides = stroke.iter().filter(|s| matches!(s, Some(Some(_))));
        is_framed(elem.fill.get_ref(styles).as_ref(), sides.count())
    })
}

/// A line down the left side only, as web pages mark a quotation.
fn has_bar(elem: &BlockElem, styles: StyleChain) -> bool {
    let sides = elem.stroke.get_cloned(styles);
    is_bar(&sides)
}

fn is_bar<T>(sides: &typst::layout::Sides<Option<Option<T>>>) -> bool {
    let drawn = |s: &Option<Option<T>>| matches!(s, Some(Some(_)));
    drawn(&sides.left) && sides.iter().filter(|s| drawn(s)).count() == 1
}

fn has_frame(elem: &BlockElem, styles: StyleChain) -> bool {
    let sides = elem.stroke.get_cloned(styles);
    let sides = sides.iter().filter(|s| matches!(s, Some(Some(_))));
    is_framed(elem.fill.get_ref(styles).as_ref(), sides.count())
}

/// Lines above and below, or a bar at the side, do not make a box.
fn is_framed(fill: Option<&typst::visualize::Paint>, sides: usize) -> bool {
    use typst::visualize::Paint;
    let filled = fill.is_some_and(|paint| match paint {
        Paint::Solid(color) => {
            let c = color.to_rgb();
            c.alpha > 0.02 && (c.red, c.green, c.blue) != (1.0, 1.0, 1.0)
        }
        _ => true,
    });
    filled || sides >= 3
}

/// A rectangle or circle: a box when it holds prose, a drawing otherwise.
fn shape(
    ctx: &mut Ctx,
    child: &Content,
    body: Option<&Content>,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Vec<Block>,
) -> SourceResult<()> {
    let Some(body) = body else {
        return draw(ctx, child, styles, locator, out);
    };
    if let Some(c) = super::inline::in_circle(child, styles) {
        out.push(Block::Par(vec![ir::Inline::Text(c.into())]));
        return Ok(());
    }
    if let Some(found) = figure::typed_algorithm(ctx, body, styles, locator)? {
        out.push(found);
        return Ok(());
    }
    let bar = child.to_packed::<RectElem>().is_some_and(|rect| {
        let sides = rect.stroke.get_cloned(styles);
        rect.fill.get_ref(styles).is_none() && matches!(sides, Smart::Custom(s) if is_bar(&s))
    });
    let text = in_text(ctx, out);
    ctx.seen.frames += usize::from(!bar);
    let inner = ctx.blocks(body, locator, styles)?;
    if bar && is_quotation(ctx, &inner, text) {
        out.push(Block::Quote {
            body: inner,
            attribution: None,
        });
        return Ok(());
    }
    container(ctx, inner, !bar, out);
    Ok(())
}

/// Turned text reads the same; turned drawings have to be drawn.
fn turned(
    ctx: &mut Ctx,
    child: &Content,
    body: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Vec<Block>,
) -> SourceResult<()> {
    let before = ctx.seen;
    let inner = ctx.blocks(body, locator, styles)?;
    if ctx.seen.shapes + ctx.seen.frames + ctx.seen.places + ctx.seen.images
        > before.shapes + before.frames + before.places + before.images
        && ctx.seen.text == before.text
    {
        ctx.seen = before;
        return draw(ctx, child, styles, locator, out);
    }
    out.extend(inner);
    Ok(())
}

fn in_columns(body: &Content) -> bool {
    let grid = body.traverse(&mut |c: Content| {
        let grid = c.to_packed::<GridElem>();
        match grid.map(|g| g.columns.get_ref(StyleChain::default()).0.len()) {
            Some(2..) => std::ops::ControlFlow::Break(()),
            _ => std::ops::ControlFlow::Continue(()),
        }
    });
    grid.is_break()
}

/// Figures across the page, like the content they stand in.
fn widen(block: &mut Block) {
    match block {
        Block::Figure(figure) => figure.wide = true,
        Block::Align(_, inner) => inner.iter_mut().for_each(widen),
        _ => {}
    }
}

/// Whether the author's show rule for lines puts numbers in front of them.
fn line_numbers(
    ctx: &mut Ctx,
    elem: &typst::foundations::Packed<RawElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<bool> {
    let lines = elem.lines.as_deref().unwrap_or_default();
    let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
        return Ok(false);
    };
    let seen = ctx.seen;
    for (line, number) in [(first, 1), (last, lines.len())] {
        let shown = ctx.inlines(&line.clone().pack(), locator, styles)?;
        let shown = super::front::text::plain(&shown);
        let (shown, own) = (shown.trim_start(), line.text.trim_start());
        let number = number.to_string();
        if !shown.starts_with(&number) || own.starts_with(&number) {
            ctx.seen = seen;
            return Ok(false);
        }
    }
    ctx.seen = seen;
    Ok(true)
}

/// Counters that a show rule for headings sets inside a block of its own.
fn resets(ctx: &mut Ctx, elem: &Content, shown: &[Pair]) -> SourceResult<()> {
    use typst::foundations::ContextElem;
    use typst::introspection::{CounterUpdateElem, StateUpdateElem, Tag};
    let nested: Vec<Pair> = shown
        .iter()
        .filter(|(c, _)| c.is::<BlockElem>() || c.is::<AlignElem>() || c.is::<PadElem>())
        .copied()
        .collect();
    let (Some(at), false) = (elem.location(), nested.is_empty()) else {
        return Ok(());
    };
    let nodes = figure::aside(ctx, |ctx| {
        let from = ctx.nodes.len();
        blocks(ctx, &nested, &mut Locator::synthesize(at).split())?;
        Ok(ctx.nodes.split_off(from))
    })?;
    let mut inside = Vec::new();
    ctx.strand(&nodes);
    for node in nodes {
        let typst_html::HtmlNode::Tag(tag) = &node else {
            continue;
        };
        let keep = match tag {
            // What looks at a counter has to know its place.
            Tag::Start(c, _)
                if c.is::<CounterUpdateElem>()
                    || c.is::<StateUpdateElem>()
                    || c.is::<ContextElem>() =>
            {
                inside.extend(c.location());
                true
            }
            Tag::Start(..) => false,
            Tag::End(at, ..) => inside.contains(at),
        };
        if keep {
            ctx.nodes.push(node);
        }
    }
    Ok(())
}

/// What a show rule for the whole of the code set around it: whether there are
/// numbers beside it, and the name of the language in a corner.
fn around_code(
    ctx: &mut Ctx,
    elem: &Content,
    shown: &[Pair],
    text: &str,
) -> SourceResult<(bool, Option<String>)> {
    let squeeze = |s: &str| s.split_whitespace().collect::<String>();
    let Some(at) = elem.location() else {
        return Ok((false, None));
    };
    // Our own rule shows the code as it is.
    let own = |c: &Content| match c
        .to_packed::<BlockElem>()
        .map(|b| b.body.get_cloned(StyleChain::default()))
    {
        Some(Some(BlockBody::Content(body))) => body.is::<RawElem>(),
        _ => c.is::<TagElem>() || c.is::<RawElem>(),
    };
    if shown.iter().all(|(c, _)| own(c)) {
        // The rule may still have put a number before each line.
        let block = shown.iter().find(|(c, _)| !c.is::<TagElem>());
        let numbered = match (elem.to_packed::<RawElem>(), block) {
            (Some(raw), Some((_, styles))) => figure::aside(ctx, |ctx| {
                let mut locator = Locator::synthesize(at).split();
                line_numbers(ctx, raw, *styles, &mut locator)
            })?,
            _ => false,
        };
        return Ok((numbered, None));
    }
    // A name laid over the code would make it a drawing.
    let figures = std::mem::take(&mut ctx.figures);
    let outer = std::mem::replace(&mut ctx.words_only, true);
    let shown = figure::aside(ctx, |ctx| {
        let mut locator = Locator::synthesize(at).split();
        blocks(ctx, shown, &mut locator)
    });
    ctx.words_only = outer;
    ctx.figures = figures;
    let mut lines = Vec::new();
    super::front::text::visit_lines(&mut shown?, &mut |line| {
        lines.push(super::front::text::plain(line).trim().to_string());
    });
    let seen: String = lines.iter().map(|l| squeeze(l)).collect();
    let first = squeeze(text.lines().next().unwrap_or_default());
    let numbered = !first.starts_with('1') && seen.contains(&format!("1{first}"));

    let code: Vec<String> = text.lines().map(squeeze).collect();
    let mut names = lines.iter().filter(|line| {
        let bare = squeeze(line);
        line.starts_with(char::is_alphabetic)
            && line.chars().count() <= 25
            && !code
                .iter()
                .any(|c| *c == bare || c.len() > 1 && bare.contains(c.as_str()))
    });
    let name = match (names.next(), names.next()) {
        (Some(name), None) => Some(name.clone()),
        _ => None,
    };
    Ok((numbered, name))
}

fn stack(
    ctx: &mut Ctx,
    elem: &typst::foundations::Packed<StackElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Vec<Block>,
) -> SourceResult<()> {
    let bodies: Vec<&Content> = elem
        .children
        .iter()
        .filter_map(|item| match item {
            StackChild::Block(body) => Some(body),
            StackChild::Spacing(_) => None,
        })
        .collect();
    let across = elem.dir.get(styles).axis() == typst::layout::Axis::X;
    let inside = ctx.figures > 0 || !ctx.watch.before_headings();
    if !across || !inside || bodies.len() < 2 {
        let mut parts = Vec::new();
        for body in bodies {
            parts.push(ctx.blocks(body, locator, styles)?);
        }
        let cells: Vec<&[Block]> = parts.iter().map(Vec::as_slice).collect();
        let marked = super::table::marked(&cells).filter(|_| across && inside);
        match super::math::rules::in_a_row(&parts).filter(|_| across) {
            Some(row) => out.push(Block::Par(row)),
            None if marked.is_some() => out.extend(marked.into_iter().flatten()),
            None => out.extend(parts.into_iter().flatten()),
        }
        return Ok(());
    }
    // Side by side in a figure: one row of a grid.
    let share = ctx.share;
    let n = bodies.len();
    let mut cells = Vec::new();
    for (x, body) in bodies.into_iter().enumerate() {
        // A box with a width of its own is the cell.
        let own = body
            .to_packed::<BoxElem>()
            .is_some_and(|b| !matches!(b.width.get(styles), typst::layout::Sizing::Auto));
        ctx.share = if own { share } else { share / n as f64 };
        cells.push(ir::GridCell {
            x,
            y: 0,
            colspan: 1,
            body: ctx.blocks(body, locator, styles)?,
        });
    }
    ctx.share = share;
    let parts: Vec<_> = cells.iter().map(|c| c.body.as_slice()).collect();
    if let Some(row) = super::math::rules::in_a_row(&parts) {
        out.push(Block::Par(row));
        return Ok(());
    }
    if let Some(blocks) = super::table::marked(&parts).filter(|_| ctx.figures == 0) {
        out.extend(blocks);
        return Ok(());
    }
    if let Some(line) = super::table::line_of(&parts).filter(|_| ctx.figures == 0) {
        out.push(Block::Par(line));
        return Ok(());
    }
    let mut widths = vec![1.0 / n as f64; n];
    // A share of the width is one of the whole line here, not of a cell.
    let shares: Vec<_> = cells
        .iter_mut()
        .filter_map(|c| share_of(&mut c.body))
        .collect();
    let sum: f64 = shares.iter().map(|s| **s).sum();
    if shares.len() == n && sum <= 1.0 {
        for (width, share) in widths.iter_mut().zip(shares) {
            *width = std::mem::replace(share, 1.0);
        }
    }
    out.push(Block::Grid(ir::Grid { widths, cells }));
    Ok(())
}

/// The share of the line that the one picture in `blocks` takes.
fn share_of(blocks: &mut [Block]) -> Option<&mut f64> {
    match blocks {
        [Block::Graphic(ir::Graphic {
            width: Some(ir::Size::Relative(share)),
            ..
        })] => Some(share),
        [Block::Figure(ir::Figure { body, .. }) | Block::Align(_, body)] => share_of(body),
        _ => None,
    }
}

fn enumeration(
    ctx: &mut Ctx,
    elem: &typst::foundations::Packed<EnumElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<ir::List> {
    use typst::model::Numbering;

    let numbering = elem.numbering.get_ref(styles);
    let pattern = match numbering {
        Numbering::Pattern(p) => Some(pattern_text(p)),
        Numbering::Func(_) => None,
    };
    let reversed = elem.reversed.get(styles);
    let full = elem.full.get(styles);
    let mut parents = styles.get_cloned(EnumElem::parents);
    let count = elem.children.len() as u64;
    let start = elem
        .start
        .get(styles)
        .unwrap_or(if reversed { count } else { 1 });
    let mut number = start;
    let mut items = Vec::new();
    let mut look: Option<Option<&'static str>> = None;
    for item in &elem.children {
        number = item.number.get(styles).unwrap_or(number);
        let mark = match numbering {
            Numbering::Pattern(p) if !full => p
                .apply_kth(ctx.engine, item.span(), parents.len(), number)
                .to_string(),
            _ => {
                let numbers = if full {
                    parents.push(number);
                    let numbers = parents.clone();
                    parents.pop();
                    numbers
                } else {
                    [number].into_iter().collect()
                };
                let context = Context::new(None, Some(styles));
                let shown = numbering
                    .apply(ctx.engine, context.track(), item.span(), &numbers)?
                    .display();
                // A number that is set with `place` makes no drawing.
                let seen = ctx.seen;
                let parts = ctx.inlines(&shown, locator, styles)?;
                ctx.seen = seen;
                let all = |set: fn(&ir::Inline) -> bool| {
                    let blank =
                        |i: &ir::Inline| matches!(i, ir::Inline::Text(t) if t.trim().is_empty());
                    parts.iter().any(set) && parts.iter().all(|i| set(i) || blank(i))
                };
                let own = match () {
                    _ if all(|i| matches!(i, ir::Inline::Strong(_))) => Some("textbf"),
                    _ if all(|i| matches!(i, ir::Inline::Emph(_))) => Some("emph"),
                    _ => None,
                };
                look = Some(look.map_or(own, |l| l.filter(|l| Some(*l) == own)));
                shown.plain_text().to_string()
            }
        };
        let body = item
            .body
            .clone()
            .set(EnumElem::parents, [number].into_iter().collect());
        items.push(ir::ListItem {
            number: Some(number),
            mark: Some(mark),
            label: item.label().map(label_name),
            body: ctx.blocks(&body, locator, styles)?,
        });
        number = if reversed {
            number.saturating_sub(1)
        } else {
            number.saturating_add(1)
        };
    }
    Ok(ir::List {
        ordered: true,
        pattern,
        start,
        look: look.flatten(),
        tight: elem.tight.get(styles),
        items,
    })
}

/// A length in ems of the text around it.
fn em(length: typst::layout::Rel<typst::layout::Length>, styles: StyleChain) -> f64 {
    use typst::foundations::Resolve;
    let size = styles.resolve(typst::text::TextElem::size).to_pt();
    let part = length.rel.get() * super::graphic::column_width(styles);
    (length.abs.resolve(styles).to_pt() + part) / size.max(1.0)
}

/// A long horizontal line separates; anything else is part of a drawing.
fn is_rule(elem: &typst::foundations::Packed<LineElem>, styles: StyleChain) -> bool {
    use typst::foundations::Resolve;
    let length = elem.length.get(styles);
    let level = elem.end.get(styles).is_none()
        && elem.start.get(styles).x.is_zero()
        && elem.start.get(styles).y.is_zero()
        && elem.angle.get(styles).to_deg().rem_euclid(180.0).abs() < 0.5;
    level && (length.rel.get() > 0.15 || length.abs.resolve(styles).to_pt() > 60.0)
}

/// Draws whatever has no LaTeX equivalent as a vector picture.
/// A curve that is neither drawn nor filled.
fn is_unseen(child: &Content, styles: StyleChain) -> bool {
    child.to_packed::<CurveElem>().is_some_and(|c| {
        c.fill.get_ref(styles).is_none()
            && matches!(c.stroke.get_cloned(styles), Smart::Custom(None))
    })
}

fn draw(
    ctx: &mut Ctx,
    child: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Vec<Block>,
) -> SourceResult<()> {
    ctx.seen.shapes += 1;
    if let Some(graphic) = super::graphic::draw(ctx, child, styles, locator)? {
        out.push(Block::Graphic(graphic));
    }
    Ok(())
}

/// Lowers a paragraph; blocks inside its text split it.
pub fn par(
    ctx: &mut Ctx,
    out: &mut Vec<Block>,
    lower: impl FnOnce(&mut Ctx) -> SourceResult<ir::Inlines>,
) -> SourceResult<()> {
    let outer = std::mem::replace(&mut ctx.hold, true);
    let body = lower(ctx);
    ctx.hold = outer;
    for part in split(body?) {
        match part {
            Ok(text) => push_par(out, text),
            Err(blocks) => out.extend(blocks),
        }
    }
    Ok(())
}

/// Cuts text at the blocks held in it, repeating the markup around them.
fn split(body: ir::Inlines) -> Vec<Result<ir::Inlines, Vec<Block>>> {
    use ir::Inline;
    let mut out: Vec<Result<ir::Inlines, Vec<Block>>> = Vec::new();
    let mut push = |part: Result<Inline, Vec<Block>>| match (part, out.last_mut()) {
        (Ok(inline), Some(Ok(text))) => text.push(inline),
        (Ok(inline), _) => out.push(Ok(vec![inline])),
        (Err(blocks), _) => out.push(Err(blocks)),
    };
    for inline in body {
        let wrapped = match &inline {
            Inline::Strong(b)
            | Inline::Emph(b)
            | Inline::SmallCaps(b)
            | Inline::Underline(b)
            | Inline::Overline(b)
            | Inline::Turned(_, b)
            | Inline::Strike(b)
            | Inline::Highlight(_, b)
            | Inline::Colored(_, b)
            | Inline::Quoted(b) => b,
            _ => {
                match inline {
                    Inline::Held(blocks) => push(Err(blocks)),
                    other => push(Ok(other)),
                }
                continue;
            }
        };
        let mut parts = split(wrapped.clone());
        if parts.len() == 1 && matches!(parts.first(), Some(Ok(_))) {
            push(Ok(inline));
            continue;
        }
        // No space beside a display.
        let held: Vec<bool> = parts.iter().map(Result::is_err).collect();
        for (i, part) in parts.iter_mut().enumerate() {
            let Ok(text) = part else { continue };
            if let (true, Some(Inline::Text(t))) = (i > 0 && held[i - 1], text.first_mut()) {
                *t = t.trim_start().to_string();
            }
            if let (Some(true), Some(Inline::Text(t))) = (held.get(i + 1), text.last_mut()) {
                *t = t.trim_end().to_string();
            }
            text.retain(|i| !matches!(i, Inline::Text(t) if t.is_empty()));
        }
        parts.retain(|p| !matches!(p, Ok(text) if text.is_empty()));
        for part in parts.drain(..) {
            push(match part {
                Err(mut blocks) => {
                    if matches!(inline, Inline::Strong(_)) {
                        embolden(&mut blocks);
                    }
                    Err(blocks)
                }
                Ok(b) => Ok(match &inline {
                    Inline::Strong(_) => Inline::Strong(b),
                    Inline::Emph(_) => Inline::Emph(b),
                    Inline::SmallCaps(_) => Inline::SmallCaps(b),
                    Inline::Underline(_) => Inline::Underline(b),
                    Inline::Overline(_) => Inline::Overline(b),
                    Inline::Turned(angle, _) => Inline::Turned(*angle, b),
                    Inline::Strike(_) => Inline::Strike(b),
                    Inline::Highlight(c, _) => Inline::Highlight(*c, b),
                    Inline::Colored(color, _) => Inline::Colored(*color, b),
                    _ => Inline::Quoted(b),
                }),
            });
        }
    }
    out
}

/// Marked as an entry whose later lines are set in.
pub fn is_hung(body: &[ir::Inline]) -> bool {
    matches!(body.last(), Some(ir::Inline::Anchor(name)) if name == super::HANGS)
}

/// Bold around a list is bold in every item.
fn embolden(blocks: &mut [Block]) {
    for block in blocks {
        match block {
            Block::Par(body) if !body.is_empty() => {
                *body = vec![ir::Inline::Strong(std::mem::take(body))];
            }
            Block::List(list) => list.items.iter_mut().for_each(|i| embolden(&mut i.body)),
            Block::Align(_, inner) => embolden(inner),
            _ => {}
        }
    }
}

fn push_par(out: &mut Vec<Block>, body: ir::Inlines) {
    let body = super::inline::tidy(body);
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

/// What an appendix is called, if that is not what those before it are
/// called, or the class.
fn new_word(
    ctx: &mut Ctx,
    elem: &typst::foundations::Packed<HeadingElem>,
    styles: StyleChain,
) -> Option<Block> {
    use typst::foundations::Smart;
    if !calls_itself_appendix(elem, styles) {
        return None;
    }
    let Smart::Custom(Some(typst::model::Supplement::Content(word))) =
        elem.supplement.get_ref(styles)
    else {
        return None;
    };
    let word = word.plain_text().trim().to_string();
    let lang = styles.get(typst::text::TextElem::lang);
    let known = ctx.appendix_word.replace(word.clone());
    let small = word.to_lowercase();
    let usual = match known {
        Some(known) => known.to_lowercase() == small,
        None => lang.as_str() == "fr" || !small.starts_with("annex") && !small.starts_with("anexo"),
    };
    (!usual).then_some(Block::AppendixWord(word))
}

/// Whether references to a section say `Appendix`.
fn calls_itself_appendix(
    elem: &typst::foundations::Packed<HeadingElem>,
    styles: StyleChain,
) -> bool {
    use typst::foundations::Smart;
    match elem.supplement.get_ref(styles) {
        Smart::Custom(Some(typst::model::Supplement::Content(word))) => {
            let word = word.plain_text().to_lowercase();
            super::headings::APPENDIX
                .iter()
                .any(|w| word.starts_with(w))
        }
        _ => false,
    }
}

/// Whether this heading is numbered `A`, perhaps with a word before it.
pub fn is_lettered(
    ctx: &mut Ctx,
    elem: &typst::foundations::Packed<HeadingElem>,
    styles: StyleChain,
) -> bool {
    use typst::model::Numbering;
    if let Some(Numbering::Pattern(p)) = elem.numbering.get_ref(styles) {
        return p
            .pieces
            .first()
            .is_some_and(|(_, kind)| kind.shorthand() == Some("A"));
    }
    let Some(text) = printed_number(ctx, elem, styles) else {
        return false;
    };
    // `A.`, `Appendix A`, `ANHANG A:`
    let text = apart(&text);
    let mut words = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .rev();
    // `4.A` in the fourth chapter of a book, whose sections are 4.1 and 4.2.
    let digits = |w: &str| w.chars().all(|c| c.is_ascii_digit());
    words.next() == Some("A") && words.all(|w| w.chars().all(char::is_alphabetic) || digits(w))
}

/// `S1` after section 5: the block that starts another way of counting.
fn new_series(
    ctx: &mut Ctx,
    elem: &typst::foundations::Packed<HeadingElem>,
    styles: StyleChain,
    count: &[u64],
) -> Option<Block> {
    let first = *count.first()?;
    let (series, number) = series_of(&whole_number(ctx, elem, styles)?, first)?;
    let plain = series.prefix.is_empty();
    ctx.roman_sections |= series.numerals == ir::Numerals::Roman && number > 1;
    // Back to letters or to the numbers of the paper, or an appendix that is
    // numbered like the sections before it.
    let starts = if ctx.series.as_ref() == Some(&series) {
        false
    } else if !plain || ctx.series.is_some() {
        true
    } else if series.numerals == ir::Numerals::Letters {
        false
    } else if ctx.in_appendix {
        true
    } else {
        ctx.sections > 0 && number == 1 && calls_itself_appendix(elem, styles)
    };
    if !starts {
        return None;
    }
    ctx.before_appendix = first.saturating_sub(number);
    if plain && series.numerals == ir::Numerals::Letters && !ctx.in_appendix {
        ctx.series = None;
        ctx.in_appendix = true;
        return Some(Block::AppendixStart);
    }
    ctx.series = Some(series.clone());
    Some(Block::Series(series))
}

/// `附錄A` as `附錄 A`: Chinese and Japanese leave no space before a number.
fn apart(number: &str) -> String {
    let mut out = String::new();
    for c in number.chars() {
        let wide = |c: char| ('\u{3040}'..='\u{9fff}').contains(&c);
        let meets = |last: char| {
            wide(last) && c.is_ascii_alphanumeric() || wide(c) && last.is_ascii_alphanumeric()
        };
        if out.chars().last().is_some_and(meets) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// The number of a top-level heading taken apart: `SI-2` is the second of
/// those with `SI-`.
fn series_of(printed: &str, count: u64) -> Option<(ir::Series, u64)> {
    use ir::Numerals;
    let word =
        |w: &str| (w.chars().count() > 3 || !w.is_ascii()) && w.chars().all(char::is_alphabetic);
    let printed = apart(printed);
    let words: Vec<&str> = printed.split_whitespace().filter(|w| !word(w)).collect();
    let [number] = words.as_slice() else {
        return None;
    };
    let number = number
        .trim_start_matches('§')
        .trim_matches(['(', ')', '[', ']', '.', ':', '—', '–', '|']);
    let at = number.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (prefix, digits) = number.split_at(at);
    if let Ok(n) = digits.parse::<u64>() {
        let letters = prefix.trim_end_matches(['-', '.']);
        let own = letters.len() <= 3
            && letters.chars().all(|c| c.is_ascii_uppercase())
            && (prefix.is_empty() || !letters.is_empty());
        let prefix = prefix.to_string();
        let numerals = Numerals::Arabic;
        return own.then_some((ir::Series { prefix, numerals }, n));
    }
    let numerals = match count_of(number).as_slice() {
        // `C` is the third letter, not a hundred and not the third number.
        [n] if *n == count && number == crate::write::roman(count) => Numerals::Roman,
        [_] if number.len() == 1 => {
            let letter = number.bytes().next()?;
            let n = u64::from(letter.wrapping_sub(b'A')) + 1;
            let numerals = Numerals::Letters;
            let prefix = String::new();
            return (n <= 26).then_some((ir::Series { prefix, numerals }, n));
        }
        _ => return None,
    };
    let prefix = String::new();
    Some((ir::Series { prefix, numerals }, count))
}

/// The number of a heading with everything that is printed around it.
pub(super) fn whole_number(
    ctx: &mut Ctx,
    elem: &typst::foundations::Packed<HeadingElem>,
    styles: StyleChain,
) -> Option<String> {
    let at = elem.location()?;
    let numbering = elem.numbering.get_ref(styles).as_ref()?;
    let number = elem
        .counter()
        .display_at(ctx.engine, at, styles, numbering, elem.span());
    Some(super::figure::text_at(ctx, &number.ok()?, at, styles))
}

/// The number of a heading as a function of the author's prints it.
fn printed_number(
    ctx: &mut Ctx,
    elem: &typst::foundations::Packed<HeadingElem>,
    styles: StyleChain,
) -> Option<String> {
    use typst::model::{Numbering, Refable};
    let numbering @ Numbering::Func(_) = elem.numbering.get_ref(styles).as_ref()? else {
        return None;
    };
    let at = elem.location()?;
    let number = elem
        .counter()
        .display_at(ctx.engine, at, styles, numbering, elem.span());
    Some(super::figure::text_at(ctx, &number.ok()?, at, styles))
}

/// What a show rule does to the number of a heading.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Shown {
    #[default]
    Usual,
    /// Many templates leave it out for acknowledgements.
    Hidden,
    /// From a counter of the author's own.
    Extra {
        count: Vec<u64>,
        letter: bool,
        /// Behind a section sign.
        sign: bool,
    },
}

/// Compares what a show rule prints for a heading with its title.
fn shown_number(
    ctx: &mut Ctx,
    elem: &typst::foundations::Packed<HeadingElem>,
    inside: &[Pair],
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Shown> {
    let numbered = elem.numbering.get_ref(styles).is_some();
    // A reference to it still needs a number.
    if numbered
        && elem
            .label()
            .is_some_and(|label| super::refs::is_jump_target(ctx, label))
    {
        return Ok(Shown::Usual);
    }
    let text = |blocks: &[Block]| -> String {
        let text: Vec<String> = blocks.iter().map(super::front::text::block_text).collect();
        text.join(" ")
    };
    let bare = |text: &str| -> String {
        let letters = text.chars().filter(|c| c.is_alphanumeric());
        letters.flat_map(char::to_lowercase).collect()
    };
    // Only to look at: nothing of it stays.
    let (nodes, counted) = (ctx.nodes.len(), ctx.counted());
    let watch = std::mem::take(&mut ctx.watch);
    let (seen, open) = (ctx.seen, std::mem::take(&mut ctx.open));
    // The same places as in `resets`.
    let printed = match elem.location() {
        Some(at) => {
            let is_nested =
                |c: &Content| c.is::<BlockElem>() || c.is::<AlignElem>() || c.is::<PadElem>();
            let mut own = Locator::synthesize(at).split();
            let mut out = Vec::new();
            let mut done = Ok(());
            for pair in inside {
                let from = std::slice::from_ref(pair);
                let some = if is_nested(pair.0) {
                    blocks(ctx, from, &mut own)
                } else {
                    blocks(ctx, from, locator)
                };
                match some {
                    Ok(some) => out.extend(some),
                    Err(e) => done = Err(e),
                }
            }
            done.map(|()| out)
        }
        None => blocks(ctx, inside, locator),
    };
    let title = ctx.plain_inlines(&elem.body, locator, heading_styles(styles));
    ctx.forget(nodes);
    ctx.recount(counted);
    ctx.watch = watch;
    (ctx.seen, ctx.open) = (seen, open);
    // The rule may also show the heading as it is, with something around it.
    fn is_heading(block: &Block) -> bool {
        match block {
            Block::Heading { .. } => true,
            Block::Align(_, inner) | Block::Boxed(inner) => inner.iter().any(is_heading),
            _ => false,
        }
    }
    let title = text(&[Block::Par(title?)]);
    let printed = printed?;
    if bare(&title).is_empty() || printed.iter().any(is_heading) {
        return Ok(Shown::Usual);
    }
    let printed = text(&printed);
    let number = whole_number(ctx, elem, styles).filter(|_| numbered);
    ctx.around = around(&printed, &title, number.as_deref());
    if numbered {
        let hidden = bare(&printed) == bare(&title);
        return Ok(if hidden { Shown::Hidden } else { Shown::Usual });
    }
    // The rule may set the title in capitals.
    let (printed, title) = (printed.trim(), title.trim().to_lowercase());
    if !printed.to_lowercase().ends_with(&title) {
        return Ok(Shown::Usual);
    }
    let size = printed
        .chars()
        .count()
        .saturating_sub(title.chars().count());
    let front: String = printed.chars().take(size).collect();
    let count = count_of(&front);
    // One that did not go on belongs to the heading before, also below a
    // chapter that only the rule knows.
    let level = elem.resolve_level(styles).get();
    let stale = count == ctx.printed || (count.len() > level && count.ends_with(&ctx.printed));
    let fits = !count.is_empty() && !count.contains(&0) && !stale;
    Ok(if fits {
        Shown::Extra {
            letter: front.trim_end_matches(['.', ':', ' ']).ends_with('A') && count.len() == 1,
            sign: front.contains('§'),
            count,
        }
    } else {
        Shown::Usual
    })
}

/// The words that are printed before and after a title, without its number.
fn around(printed: &str, title: &str, number: Option<&str>) -> (String, String) {
    let title = title.trim();
    let parts: Vec<&str> = printed.split(title).collect();
    let [before, after] = parts.as_slice() else {
        return Default::default();
    };
    // Not the `A` of `Appendix A`.
    let own = number
        .and_then(|n| before.trim_start().strip_prefix(n.trim()))
        .filter(|rest| !rest.starts_with(char::is_alphanumeric));
    let before = own.unwrap_or(before);
    let mut words: Vec<&str> = before.split_whitespace().collect();
    // `Chapter 2 |`
    for n in [2, 1] {
        if words.len() >= n && !count_of(&words[..n].join(" ")).is_empty() {
            words.drain(..n);
            break;
        }
    }
    let said = |text: &str| {
        let mut words = text.split(|c: char| !c.is_alphabetic());
        words.any(|w| w.chars().count() > 2) && text.chars().count() <= 60
    };
    let keep = |text: String| if said(&text) { text } else { String::new() };
    let after = after.split_whitespace().collect::<Vec<_>>().join(" ");
    (keep(words.join(" ")), keep(after))
}

/// The one block that is all there is in a paragraph.
fn only_block(body: &Content) -> Option<&Content> {
    use typst::foundations::SequenceElem;
    let Some(all) = body.to_packed::<SequenceElem>() else {
        return (body.is::<PadElem>() || body.is::<BlockElem>()).then_some(body);
    };
    let mut all = all.children.iter();
    let one = all.find(|c| !c.is::<typst::text::SpaceElem>())?;
    let rest = all.all(|c| c.is::<typst::text::SpaceElem>());
    rest.then(|| only_block(one)).flatten()
}

/// The numbers in `§2.1`, `IV.` or `Appendix B:`, or nothing if that is not
/// all there is.
pub(crate) fn count_of(text: &str) -> Vec<u64> {
    const BEFORE: &[&str] = &[
        "section",
        "chapter",
        "part",
        "abschnitt",
        "kapitel",
        "teil",
        "chapitre",
        "partie",
        "capítulo",
        "sección",
        "parte",
        "capitolo",
        "sezione",
        "глава",
        "appendix",
        "anhang",
        "annexe",
        "apéndice",
        "appendice",
        "приложение",
    ];
    let text = text.trim_start_matches(['§', ' ', '\u{a0}']);
    let mut words: Vec<&str> = text.split_whitespace().collect();
    if words
        .first()
        .is_some_and(|w| BEFORE.contains(&w.to_lowercase().as_str()))
    {
        words.remove(0);
    }
    let [number] = words.as_slice() else {
        return Vec::new();
    };
    let number = number.trim_matches(['(', ')', '[', ']', '.', ':', '—', '–', '|', '/']);
    let read = |part: &str| -> Option<u64> {
        if let Ok(n) = part.parse() {
            return Some(n);
        }
        let value = |c| "IVXLC".find(c).map(|i| [1, 5, 10, 50, 100][i]);
        let roman: Option<Vec<u64>> = part.chars().map(value).collect();
        if let (Some(all), true) = (&roman, part != "C" && part != "L") {
            let next = all.iter().skip(1).chain([&0]);
            let signed = all.iter().zip(next);
            let sum: i64 = signed
                .map(|(a, b)| if a < b { -(*a as i64) } else { *a as i64 })
                .sum();
            return u64::try_from(sum).ok().filter(|n| *n > 0);
        }
        let mut chars = part.chars();
        match (chars.next(), chars.next()) {
            (Some(c @ 'A'..='Z'), None) => Some(c as u64 - 'A' as u64 + 1),
            _ => None,
        }
    };
    let parts: Option<Vec<u64>> = number.split('.').map(read).collect();
    parts.unwrap_or_default()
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
