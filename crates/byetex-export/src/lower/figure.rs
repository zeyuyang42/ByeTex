//! Figures, and the things papers build out of figures: theorems, algorithms,
//! panels, drawings.

use typst::diag::SourceResult;
use typst::engine::Engine;
use typst::foundations::{
    Content, NativeElement, Packed, Smart, StyleChain, Transformation, Value,
};
use typst::introspection::{Location, Locator, SplitLocator, TagElem};
use typst::layout::{AlignElem, Alignment, PlacementScope};
use typst::math::EquationElem;
use typst::model::{FigureElem, FigureKind, Refable, TableElem};
use typst::routines::Pair;
use typst::text::RawElem;
use typst::visualize::ImageElem;

use super::{algorithm, graphic, label_name, theorem, Ctx};
use crate::ir::{self, Block, Inline, Inlines};

/// What a figure stands for.
pub enum Role {
    Float(ir::FigureKind),
    /// Environment family, e.g. `lemma`.
    Theorem(String),
    Algorithm,
}

/// Running counts of what tells a drawing from text.
#[derive(Debug, Clone, Copy, Default)]
pub struct Seen {
    /// Lines, curves, circles and the like.
    pub shapes: usize,
    /// Boxes with a border or a background.
    pub frames: usize,
    /// Things put at a position.
    pub places: usize,
    pub images: usize,
    /// Tables, code, headings, figures: never part of a drawing.
    pub text: usize,
}

impl Seen {
    fn since(self, before: Self) -> Self {
        Self {
            shapes: self.shapes - before.shapes,
            frames: self.frames - before.frames,
            places: self.places - before.places,
            images: self.images - before.images,
            text: self.text - before.text,
        }
    }

    /// Whether this much in a figure's body makes it a drawing.
    fn is_figure(self, words: usize, formulas: usize) -> bool {
        if self.text > 0 {
            return false;
        }
        let marks = self.shapes + self.places + self.frames;
        self.places > 0
            || self.images == 0
                && (self.shapes > 0 && words <= 150
                    || self.frames > 1 && words <= 40 * self.frames.min(5)
                    || marks == 1 && words + 2 * formulas <= 12)
    }

    /// Outside figures, only what is clearly drawn is taken for a drawing.
    fn is_loose(self, words: usize) -> bool {
        // The title of a box of text is put into its corner.
        let titled = self.shapes == 0 && self.places == 1 && words > 20;
        self.text == 0
            && !titled
            && words <= 120
            && self.places > 0
            && (self.shapes + self.frames > 0 || self.places > 2)
    }

    /// Whether it is worth a look at the page.
    fn may_be_joined(self, words: usize) -> bool {
        self.text + self.images == 0 && words <= 120 && self.shapes + self.frames > 0
    }
}

pub fn role(elem: &Packed<FigureElem>) -> Role {
    let kind = match elem.kind.get_ref(StyleChain::default()) {
        Smart::Custom(kind) => kind.clone(),
        Smart::Auto => return Role::Float(ir::FigureKind::Image),
    };
    match kind {
        FigureKind::Elem(e) if e == TableElem::ELEM => Role::Float(ir::FigureKind::Table),
        FigureKind::Elem(e) if e == RawElem::ELEM => Role::Float(ir::FigureKind::Code),
        FigureKind::Elem(e) if e == ImageElem::ELEM => Role::Float(ir::FigureKind::Image),
        FigureKind::Elem(e) => Role::Float(ir::FigureKind::Other(word(elem, e.name()))),
        FigureKind::Name(name) => {
            let lower = name.to_lowercase();
            let printed = supplement_word(elem);
            let first = printed.to_lowercase();
            if ["algo", "pseudocode"].iter().any(|w| lower.starts_with(w))
                || ["algorit", "algorithm", "алгоритм"]
                    .iter()
                    .any(|w| first.starts_with(w))
            {
                return Role::Algorithm;
            }
            if let Some(family) = theorem::family(&printed).or_else(|| theorem::family(&lower)) {
                return Role::Theorem(family.to_string());
            }
            if ["theorem", "thm", "statement"]
                .iter()
                .any(|w| lower.contains(w))
            {
                return Role::Theorem(theorem::slug(if printed.is_empty() {
                    "theorem"
                } else {
                    &printed
                }));
            }
            match lower.as_str() {
                "image" | "figure" | "fig" => Role::Float(ir::FigureKind::Image),
                "table" | "tbl" => Role::Float(ir::FigureKind::Table),
                "raw" | "code" | "listing" => Role::Float(ir::FigureKind::Code),
                _ => Role::Float(ir::FigureKind::Other(word(elem, &name))),
            }
        }
    }
}

fn supplement_word(elem: &Packed<FigureElem>) -> String {
    match elem.clone().pack().field_by_name("supplement") {
        Ok(Value::Content(content)) => content.plain_text().trim().to_string(),
        _ => String::new(),
    }
}

fn word(elem: &Packed<FigureElem>, kind: &str) -> String {
    let word = supplement_word(elem);
    if word.is_empty() {
        kind.to_string()
    } else {
        word
    }
}

/// What this content says at a place in the paper.
pub fn text_at(ctx: &mut Ctx, content: &Content, at: Location, styles: StyleChain) -> String {
    let mut asks = false;
    let _ = content.traverse(&mut |c: Content| {
        asks |= c.is::<typst::foundations::ContextElem>();
        std::ops::ControlFlow::<()>::Continue(())
    });
    if !asks {
        return content.plain_text().to_string();
    }
    let link = typst::introspection::LocatorLink::measure(at, content.span());
    let text = aside(ctx, |ctx| {
        ctx.plain_inlines(content, &mut Locator::link(&link).split(), styles)
    });
    text.map_or_else(|_| String::new(), |t| super::front::text::plain(&t))
}

/// The number the author's PDF prints.
fn printed_number(ctx: &mut Ctx, elem: &Packed<FigureElem>, styles: StyleChain) -> Option<String> {
    let numbering = elem.numbering.get_cloned(styles)?;
    let location = elem.location()?;
    let engine: &mut Engine = ctx.engine;
    let number = elem
        .counter()
        .display_at(engine, location, styles, &numbering, elem.span())
        .ok()?;
    let text = text_at(ctx, &number, location, styles);
    let text = text.trim().trim_end_matches('.');
    (!text.is_empty()).then(|| text.to_string())
}

/// The number of words in a figure of a kind of its own that holds text and
/// nothing else, such as "Rule 3". As a float it would lose its number.
fn is_text(
    ctx: &mut Ctx,
    elem: &Packed<FigureElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Option<usize>> {
    let mark = Mark::set(ctx);
    let body = ctx.blocks(&elem.body, locator, styles)?;
    let seen = ctx.seen.since(mark.seen);
    mark.undo(ctx);
    let text = |b: &Block| {
        matches!(
            b,
            Block::Par(_)
                | Block::List(_)
                | Block::Terms(_)
                | Block::Pairs(_)
                | Block::Equation(_)
                | Block::Align(..)
        )
    };
    let plain = seen.shapes + seen.places + seen.images + seen.frames == 0;
    Ok((plain && body.iter().all(text)).then(|| words(&body)))
}

/// Whether the figure has a picture and hardly a word beside it.
fn is_picture(
    ctx: &mut Ctx,
    elem: &Packed<FigureElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<bool> {
    // Where the author's rule prints the word, it is a heading.
    let whole = elem.clone().pack();
    let own = styles.recipes().any(|recipe| {
        let hit = recipe.selector();
        !matches!(recipe.transform(), Transformation::Style(_))
            && hit.is_some_and(|s| s.matches(&whole, Some(styles)))
    });
    if own {
        return Ok(false);
    }
    let mark = Mark::set(ctx);
    ctx.figures += 1;
    let body = body_or_drawing(ctx, &elem.body, styles, locator);
    ctx.figures -= 1;
    mark.undo(ctx);
    let body = body?;
    let things = body.iter().filter(|b| !is_blank(b));
    let drawn = things.clone().count() > 0
        && things.clone().all(|b| match b {
            Block::Graphic(_) | Block::Table(_) => true,
            Block::Align(_, inner) => {
                matches!(inner.as_slice(), [Block::Graphic(_) | Block::Table(_)])
            }
            _ => false,
        });
    Ok(drawn || crate::write::has_graphic(&body) && words(&body) <= 20)
}

/// Whether a figure with nothing in it stays empty on the page, too: a show
/// rule may print its head, for a text that comes after.
pub fn shows_nothing(
    ctx: &mut Ctx,
    elem: &Packed<FigureElem>,
    shown: &[Pair],
) -> SourceResult<bool> {
    let Some(at) = elem.location() else {
        return Ok(true);
    };
    let own = |c: &Content| c.is::<TagElem>() || c.is::<FigureElem>();
    if shown.iter().all(|(c, _)| own(c)) {
        return Ok(true);
    }
    let link = typst::introspection::LocatorLink::measure(at, elem.span());
    let blocks = aside(ctx, |ctx| {
        super::block::blocks(ctx, shown, &mut Locator::link(&link).split())
    })?;
    Ok(blocks.iter().all(is_blank))
}

/// What a show rule prints in the heading of a theorem, and whether it sets
/// the statement in italics.
/// `shown` is what the rule made of the figure.
pub fn shown_head(
    ctx: &mut Ctx,
    elem: &Packed<FigureElem>,
    shown: &[Pair],
) -> SourceResult<(theorem::Head, bool, bool)> {
    let own = |c: &Content| c.is::<TagElem>() || c.is::<FigureElem>();
    let Some(at) = elem
        .location()
        .filter(|_| !shown.iter().all(|(c, _)| own(c)))
    else {
        return Ok(Default::default());
    };
    let outer = std::mem::replace(&mut ctx.words_only, true);
    // Counters in the heading have to see where it stands.
    let link = typst::introspection::LocatorLink::measure(at, elem.span());
    let blocks = aside(ctx, |ctx| {
        super::block::blocks(ctx, shown, &mut Locator::link(&link).split())
    });
    ctx.words_only = outer;
    let mut blocks = blocks?;
    blocks.retain(|b| !is_blank(b));
    if let Some(Block::Theorem(t)) = blocks.first() {
        let (word, number) = (t.word.clone(), t.number.clone());
        let name = t.name.clone();
        return Ok((theorem::Head { word, number, name }, t.italic, !t.numbered));
    }
    let word = supplement_word(elem);
    if let Some(name) = theorem::take_proof_head(&mut blocks) {
        let word = "proof".to_string();
        let number = None;
        return Ok((theorem::Head { word, number, name }, false, false));
    }
    let start = first_words(&blocks);
    let head = theorem::take_head(&mut blocks, Some(&word)).unwrap_or_default();
    let number = printed_number(ctx, elem, StyleChain::default());
    let bare = is_unnumbered(&head, number.as_deref(), &start);
    let italic = !blocks.is_empty() && theorem::upright(&mut blocks);
    Ok((head, italic, bare))
}

/// Lines that a show rule sets under a figure, like "Source: own work.", for
/// its body. `shown` is what the rule made of it.
pub fn lines_below(
    ctx: &mut Ctx,
    elem: &Packed<FigureElem>,
    styles: StyleChain,
    shown: &[Pair],
    figure: &ir::Figure,
) -> SourceResult<Vec<Block>> {
    let own = |c: &Content| c.is::<TagElem>() || c.is::<FigureElem>();
    let ours = |recipe: &typst::foundations::Recipe| {
        let hit = recipe.selector();
        !matches!(recipe.transform(), Transformation::Style(_))
            && hit.is_some_and(|s| s.matches(&elem.clone().pack(), Some(styles)))
    };
    let Some(at) = elem.location() else {
        return Ok(Vec::new());
    };
    if figure.caption.is_none() || shown.iter().all(|(c, _)| own(c)) || !styles.recipes().any(ours)
    {
        return Ok(Vec::new());
    }
    let outer = std::mem::replace(&mut ctx.words_only, true);
    let link = typst::introspection::LocatorLink::measure(at, elem.span());
    let read = aside(ctx, |ctx| {
        let mut locator = Locator::link(&link).split();
        let all = super::block::blocks(ctx, shown, &mut locator)?;
        let body = ctx.blocks(&elem.body, &mut locator, styles)?;
        Ok((all, body))
    });
    ctx.words_only = outer;
    let (all, body) = read?;
    let letters = |text: &str| -> String {
        let letters = text.chars().filter(|c| c.is_alphabetic());
        letters.flat_map(char::to_lowercase).collect()
    };
    let text = |blocks: &[Block]| -> String {
        let text: String = blocks.iter().map(super::front::text::block_text).collect();
        letters(&text)
    };
    let caption = figure.caption.as_deref().map(super::front::text::plain);
    let (caption, body) = (letters(&caption.unwrap_or_default()), text(&body));
    let word = letters(&supplement_word(elem));
    let mut out = Vec::new();
    // Only behind the body: what stands above it has to do with the caption.
    let mut past = body.is_empty();
    let mut flat = Vec::new();
    flatten(all, &mut flat);
    for block in flat {
        let Block::Par(line) = &block else {
            (past, out) = (true, Vec::new());
            continue;
        };
        let words = letters(&super::front::text::plain(line));
        if words.len() > 2 && body.contains(&words) {
            past = true;
        } else if past
            && words.len() > 4
            && words != word
            && !caption.contains(&words)
            && !(words.contains(&caption) && !caption.is_empty())
        {
            out.push(block);
        }
    }
    Ok(out)
}

fn flatten(blocks: Vec<Block>, out: &mut Vec<Block>) {
    for block in blocks {
        match block {
            Block::Align(_, inner) | Block::Boxed(inner) => flatten(inner, out),
            Block::Par(p) if p.iter().all(|i| matches!(i, Inline::Graphic(_))) => {
                out.push(Block::Rule);
            }
            other => out.push(other),
        }
    }
}

/// What a statement begins with on the page.
fn first_words(blocks: &[Block]) -> String {
    let text = blocks.first().map(super::front::text::block_text);
    text.unwrap_or_default().chars().take(60).collect()
}

/// Whether a statement with the number `number` prints its heading without it:
/// "Remark." A number in an odd place still counts.
fn is_unnumbered(head: &theorem::Head, number: Option<&str>, start: &str) -> bool {
    let number = number
        .unwrap_or_default()
        .trim_matches(['(', ')', '.', ' ']);
    !head.word.is_empty() && head.number.is_none() && !number.is_empty() && !start.contains(number)
}

/// Whether the page calls a statement otherwise than its supplement, which
/// may be a name that only the package knows: "theorem" for "Satz".
pub fn is_called(printed: &str, supplement: &str) -> bool {
    let small = !supplement.contains(char::is_uppercase);
    let other = printed.to_lowercase() != supplement.to_lowercase();
    printed.starts_with(char::is_uppercase) && (small || other)
        || other && theorem::family(printed).is_some()
}

pub fn figure(
    ctx: &mut Ctx,
    elem: &Packed<FigureElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Vec<Block>,
) -> SourceResult<()> {
    let place = ctx.place.take();
    let uncounted = std::mem::take(&mut ctx.uncounted);
    if super::refs::numbers_a_row(elem) && elem.body.plain_text().is_empty() {
        return Ok(());
    }
    let label = elem.label().map(label_name);
    let numbered = elem.numbering.get_ref(styles).is_some();
    let caption = match elem.caption.get_ref(styles) {
        Some(caption) => Some(ctx.plain_inlines(&caption.body, locator, styles)?),
        None => None,
    };
    let caption = caption.filter(|c| !c.is_empty());
    if let (Some(caption), Some(number)) = (&caption, printed_number(ctx, elem, styles)) {
        let caption = super::front::text::plain(caption);
        ctx.float_numbers.insert(caption, number);
    }
    let printed = supplement_word(elem);
    let mut role = role(elem);
    // Glossary entries and the like: text in a figure that has nothing of one,
    // only so that a label can be put on it.
    if let (Role::Float(ir::FigureKind::Other(_)), false) = (&role, numbered) {
        let text = is_text(ctx, elem, styles, locator)?;
        let carrier = match (&caption, text) {
            (None, Some(_)) => Some(ctx.blocks(&elem.body, locator, styles)?),
            (Some(line), Some(0)) if printed.is_empty() => Some(vec![Block::Par(line.clone())]),
            _ => None,
        };
        if let Some(mut body) = carrier {
            if let Some(label) = label {
                let anchor = Inline::Anchor(label);
                match body.first_mut() {
                    Some(Block::Par(line)) => line.insert(0, anchor),
                    _ => body.insert(0, Block::Par(vec![anchor])),
                }
            }
            out.extend(body);
            return Ok(());
        }
    }
    if let (Role::Float(ir::FigureKind::Other(word)), None, true) = (&role, &caption, numbered) {
        // References can be numbered figures too.
        let entry = ["bib", "ref", "cit"].iter().any(|w| word.starts_with(w));
        if !entry && is_text(ctx, elem, styles, locator)?.is_some_and(|n| n > 0) {
            role = Role::Theorem(theorem::slug(word));
        }
    }
    // Nothing but a place for a label, beside a statement typed by hand.
    let own_kind = match &role {
        Role::Theorem(kind) => kind != "proof",
        Role::Float(kind) => matches!(kind, ir::FigureKind::Other(_)),
        Role::Algorithm => false,
    };
    if own_kind && caption.is_none() && elem.body.plain_text().trim().is_empty() {
        let body = aside(ctx, |ctx| ctx.blocks(&elem.body, locator, styles))?;
        if body.iter().all(is_blank) {
            if let (Some(label), Some(number)) = (&label, printed_number(ctx, elem, styles)) {
                ctx.shown_numbers.insert(label.clone(), number);
                ctx.empty.insert(label.clone(), printed.clone());
            }
            role = Role::Theorem(match role {
                Role::Theorem(kind) => kind,
                _ => theorem::slug(&printed),
            });
        }
    }
    // "Example 2" under a picture is its caption.
    if let (Role::Theorem(kind), Some(_), true) = (&role, &caption, numbered) {
        if is_picture(ctx, elem, styles, locator)? {
            role = Role::Float(ir::FigureKind::Other(word(elem, kind)));
        }
    }
    match role {
        Role::Theorem(kind) => {
            let body = ctx.blocks(&elem.body, locator, styles)?;
            let number = printed_number(ctx, elem, styles);
            let theorem = statement(kind, printed, number, body);
            out.push(Block::Theorem(ir::Theorem {
                name: theorem.name.or(caption),
                label,
                // A number typed in the heading counts as well.
                numbered: (numbered && theorem.numbered || theorem.number.is_some())
                    && theorem.kind != "proof",
                ..theorem
            }));
        }
        Role::Algorithm => {
            let outer = std::mem::replace(&mut ctx.pseudocode, true);
            let body = ctx.blocks(&elem.body, locator, styles);
            ctx.pseudocode = outer;
            let mut body = body?;
            let mut caption = caption;
            if caption.is_none() {
                caption = printed_title(&mut body, &printed);
            }
            if numbered && !ctx.algorithms.contains(&elem.span()) {
                ctx.algorithms.push(elem.span());
            }
            if let Some((lines, line_numbers)) = algorithm::read(&body) {
                out.push(Block::Algorithm(ir::Algorithm {
                    word: printed,
                    caption,
                    label,
                    numbered,
                    number: printed_number(ctx, elem, styles).filter(|_| numbered),
                    lines,
                    line_numbers,
                }));
                return Ok(());
            }
            algorithm::clean_blocks(&mut body);
            out.push(Block::Figure(ir::Figure {
                kind: ir::FigureKind::Other("Algorithm".into()),
                word: printed,
                body,
                caption,
                label,
                numbered,
                number: printed_number(ctx, elem, styles).filter(|_| numbered),
                wide: false,
                placement: ir::Placement::Here,
                panels: Vec::new(),
                panel_columns: 0,
                sided: false,
                letters: ir::Letters::Lower,
                room: 0.0,
            }));
        }
        Role::Float(kind) => {
            let image = !matches!(kind, ir::FigureKind::Table | ir::FigureKind::Code);
            ctx.figures += 1;
            // Typst centres what is in a figure, unless the author says not to.
            let place = place
                .or_else(|| Some(styles.get(AlignElem::alignment)))
                .filter(|a| *a != Alignment::default())
                .unwrap_or(Alignment::CENTER);
            let mut content = elem.body.clone().set(AlignElem::alignment, place);
            if uncounted {
                content = content.set(EquationElem::numbering, None);
            }
            let wide = elem.scope.get(styles) == PlacementScope::Parent;
            let outer = (ctx.share, ctx.span);
            if wide {
                ctx.across(styles);
            }
            let room = super::graphic::column_width(styles) * ctx.span;
            let body = if image {
                body_or_drawing(ctx, &content, styles, locator)
            } else {
                ctx.blocks(&content, locator, styles)
            };
            (ctx.share, ctx.span) = outer;
            ctx.figures -= 1;
            let mut body = body?;

            // A figure that prints "Condition 2." itself, whatever its kind.
            if caption.is_none() && matches!(kind, ir::FigureKind::Other(_)) {
                if let [Block::Theorem(t)] = body.as_mut_slice() {
                    let mut t = t.clone();
                    t.label = label;
                    out.push(Block::Theorem(t));
                    return Ok(());
                }
                if let Some(head) = theorem::take_head(&mut body, Some(&printed)) {
                    let italic = theorem::upright(&mut body);
                    out.push(Block::Theorem(ir::Theorem {
                        kind: theorem::slug(&head.word),
                        word: head.word,
                        name: head.name,
                        label,
                        numbered,
                        number: head.number.or(printed_number(ctx, elem, styles)),
                        italic,
                        body,
                    }));
                    return Ok(());
                }
            }

            let placement = match elem.placement.get(styles) {
                None => ir::Placement::Here,
                Some(Smart::Auto) => ir::Placement::Auto,
                Some(Smart::Custom(align)) => match align {
                    typst::layout::VAlignment::Bottom => ir::Placement::Bottom,
                    _ => ir::Placement::Top,
                },
            };
            let (body, mut panels, mut panel_columns) = panels(body);
            // `figure(none, caption: …)` under a row of pictures.
            if body.is_empty() && panels.is_empty() && caption.is_some() {
                panels = parts_before(out);
                panel_columns = if panels.len() == 3 { 3 } else { 2 };
                for panel in &mut panels {
                    panel.width = 1.0 / panel_columns as f64;
                }
            }
            let letters = take_letters(&mut panels);
            out.push(Block::Figure(ir::Figure {
                kind,
                word: printed,
                body,
                caption,
                label,
                numbered,
                number: printed_number(ctx, elem, styles).filter(|_| numbered),
                wide,
                placement,
                panels,
                panel_columns,
                sided: false,
                letters,
                room,
            }));
        }
    }
    Ok(())
}

/// A numbered example whose own rule or body prints the number in front, as
/// linguists have them: text with a list's mark, neither float nor theorem.
pub fn example(
    ctx: &mut Ctx,
    elem: &Packed<FigureElem>,
    shown: &[Pair],
    styles: StyleChain,
) -> SourceResult<Option<Vec<Block>>> {
    let own_kind = matches!(
        elem.kind.get_ref(StyleChain::default()),
        Smart::Custom(FigureKind::Name(_))
    );
    if !own_kind
        || elem.caption.get_ref(styles).is_some()
        || matches!(role(elem), Role::Algorithm)
        || elem.body.plain_text().trim().is_empty()
    {
        return Ok(None);
    }
    // Rules that only set something leave the figure as it is.
    let mut as_is = shown.iter().filter(|(c, _)| !c.is::<TagElem>());
    let as_is = match (as_is.next(), as_is.next()) {
        (Some((c, styles)), None) if c.is::<FigureElem>() => Some(*styles),
        _ if shown.iter().any(|(c, _)| c.is::<FigureElem>()) => return Ok(None),
        _ => None,
    };
    let Some(number) = printed_number(ctx, elem, styles) else {
        return Ok(None);
    };
    let label = elem.label().map(label_name);
    let link = elem
        .location()
        .map(|at| typst::introspection::LocatorLink::measure(at, elem.span()));
    let Some(link) = link else {
        return Ok(None);
    };
    attempt(ctx, |ctx| {
        let mut locator = Locator::link(&link).split();
        let mut blocks = match as_is {
            Some(styles) => ctx.blocks(&elem.body, &mut locator, styles)?,
            None => super::block::blocks(ctx, shown, &mut locator)?,
        };
        blocks.retain(|b| !is_blank(b));
        while let [Block::Align(_, inner)] = blocks.as_mut_slice() {
            blocks = std::mem::take(inner);
        }
        // An example that is only a formula is a numbered formula.
        if let [Block::Equation(eq)] = blocks.as_mut_slice() {
            if own_number(eq, &number) {
                eq.label = eq.label.take().or(label);
                return Ok(Some(blocks));
            }
        }
        Ok(match own_mark(&mut blocks, &number) {
            Some(item) => {
                item.label = label;
                Some(blocks)
            }
            None => None,
        })
    })
}

fn bare(mark: &str) -> &str {
    let mark = mark.trim().trim_end_matches('.');
    mark.trim_matches(['(', ')', '[', ']'])
}

fn own_number(eq: &ir::Equation, number: &str) -> bool {
    let [row] = eq.rows.as_slice() else {
        return false;
    };
    let own = row.tag.as_ref().or(row.number.as_ref());
    let own = own.or(eq.number.as_ref());
    own.is_some_and(|n| {
        let n = n
            .strip_prefix("\\tag{")
            .and_then(|n| n.strip_suffix('}'))
            .unwrap_or(n);
        bare(n) == bare(number)
    })
}

/// The list item at the start that has this number for its mark. A paragraph
/// that starts with the number becomes one.
fn own_mark<'a>(blocks: &'a mut Vec<Block>, number: &str) -> Option<&'a mut ir::ListItem> {
    if let Some(Block::Par(line)) = blocks.first_mut() {
        let Some(Inline::Text(text)) = line.first_mut() else {
            return None;
        };
        let (mark, rest) = text.trim_start().split_once([' ', '\u{a0}'])?;
        let digits: u64 = bare(mark).parse().ok()?;
        if !mark.ends_with(')') || bare(mark) != bare(number) {
            return None;
        }
        let mark = mark.to_string();
        *text = rest.trim_start().to_string();
        let body = std::mem::take(blocks);
        blocks.push(Block::List(ir::List {
            ordered: true,
            pattern: None,
            start: digits,
            look: None,
            tight: true,
            items: vec![ir::ListItem {
                number: Some(digits),
                mark: Some(mark),
                label: None,
                body,
            }],
        }));
    }
    match blocks.first_mut()? {
        Block::List(list) if list.ordered && list.items.len() == 1 => list
            .items
            .first_mut()
            .filter(|i| i.mark.as_deref().is_some_and(|m| bare(m) == bare(number))),
        _ => None,
    }
}

/// A theorem whose word is known, with the printed heading taken off.
fn statement(
    kind: String,
    word: String,
    number: Option<String>,
    mut body: Vec<Block>,
) -> ir::Theorem {
    // A coloured theorem box, or one that its own block gave away.
    while let [Block::Boxed(inner)] = body.as_mut_slice() {
        body = std::mem::take(inner);
    }
    let mut inside = body.iter().filter(|b| !is_blank(b));
    if let (Some(Block::Theorem(inner)), None) = (inside.next(), inside.next()) {
        return ir::Theorem {
            number: inner.number.clone().or(number),
            ..inner.clone()
        };
    }
    // Our marks and gaps for the title page say nothing about a statement.
    body.retain(|b| {
        !matches!(b, Block::Par(p) if matches!(p.as_slice(), [Inline::Anchor(n)] if n.starts_with("byetex-box")))
    });
    for block in &mut body {
        if let Block::Par(p) = block {
            for inline in p {
                if let Inline::Text(t) = inline {
                    *t = t.replace(super::front::text::GAP, " ");
                }
            }
        }
    }
    let start = first_words(&body);
    // "**Preuve.**", where the class would say "Démonstration".
    let proof = (kind == "proof").then(|| theorem::take_proof_head(&mut body));
    let named = proof.flatten();
    let head = match theorem::take_bar(Some(&word), &mut body).filter(|_| named.is_none()) {
        Some((head, _)) => {
            body = theorem::unbox(body);
            head
        }
        None if named.is_some() => Default::default(),
        None => theorem::take_head(&mut body, Some(&word)).unwrap_or_default(),
    };
    let bare = is_unnumbered(&head, number.as_deref(), &start);
    // The supplement may be a name for the package only; the head is printed.
    let word = match is_called(&head.word, &word) {
        true => head.word.clone(),
        false => word,
    };
    let italic = kind != "proof" && theorem::upright(&mut body);
    if kind == "proof" {
        theorem::strip_qed(&mut body);
    }
    ir::Theorem {
        kind,
        word: if word.is_empty() { head.word } else { word },
        name: named.flatten().or(head.name).map(theorem::inked),
        label: None,
        numbered: !bare,
        // What the reader sees counts; packages keep counters of their own.
        number: head.number.or(number).filter(|_| !bare),
        italic,
        body,
    }
}

/// A paragraph that prints no word, picture or formula.
pub fn is_blank(block: &Block) -> bool {
    matches!(block, Block::Par(p) if p.iter().all(|i| match i {
        Inline::Text(t) => !t.chars().any(char::is_alphanumeric),
        Inline::Break | Inline::NoBreakSpace => true,
        // Our own marks around things on the title page.
        Inline::Anchor(name) => name.starts_with("byetex-"),
        _ => false,
    }))
}

/// A block in the text with "**Algorithm 1** (Search)" over lines of code. Its
/// number has to be the one that the class will print.
pub fn typed_algorithm(
    ctx: &mut Ctx,
    body: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Option<Block>> {
    if ctx.pseudocode || ctx.figures > 0 || ctx.in_cell || ctx.watch.before_headings() {
        return Ok(None);
    }
    let text = body.plain_text();
    let mut words = text.split_whitespace();
    let word = words.next().unwrap_or_default().to_string();
    let lower = word.to_lowercase();
    if !["algorit", "алгоритм"].iter().any(|w| lower.starts_with(w)) {
        return Ok(None);
    }
    let number = words.next().unwrap_or_default().trim_matches(['.', ':']);
    let known = ctx.algorithms.iter().position(|s| *s == body.span());
    let due = known.unwrap_or(ctx.algorithms.len()) + 1;
    if number != due.to_string() {
        return Ok(None);
    }
    attempt(ctx, |ctx| {
        ctx.pseudocode = true;
        let blocks = ctx.blocks(body, locator, styles);
        ctx.pseudocode = false;
        let mut blocks = blocks?;
        let caption = printed_title(&mut blocks, &word);
        let lines = algorithm::read(&blocks);
        let Some((lines, line_numbers)) = lines.filter(|(l, _)| l.len() > 2) else {
            return Ok(None);
        };
        if known.is_none() {
            ctx.algorithms.push(body.span());
        }
        Ok(Some(Block::Algorithm(ir::Algorithm {
            word,
            caption,
            label: None,
            numbered: true,
            number: Some(due.to_string()),
            lines,
            line_numbers,
        })))
    })
}

/// "**Algorithm 1** Priced routing" set as the first line of the body.
fn printed_title(body: &mut Vec<Block>, word: &str) -> Option<Inlines> {
    let first = match body.first()? {
        Block::Par(_) => 0,
        Block::Align(_, _) | Block::Boxed(_) if body.len() == 1 => {
            let (Block::Align(_, inner) | Block::Boxed(inner)) = &mut body[0] else {
                return None;
            };
            return printed_title(inner, word);
        }
        _ => return None,
    };
    // The first line has the title, unless it is no more than the number.
    if let Block::Par(line) = &body[first] {
        if let Some(at) = line.iter().position(|i| matches!(i, Inline::Break)) {
            let mut one = vec![Block::Par(line[..at].to_vec())];
            let code = line[at + 1..].to_vec();
            if let Some(title) = printed_title(&mut one, word) {
                body[first] = Block::Par(code);
                return Some(title);
            }
        }
    }
    let mut one = vec![body[first].clone()];
    let head = theorem::take_head(&mut one, Some(word))?;
    if head.word.is_empty() {
        return None;
    }
    // What follows the title on further lines is code.
    let mut title = head.name.unwrap_or_default();
    let mut rest = match one.pop() {
        Some(Block::Par(rest)) => rest,
        _ => Vec::new(),
    };
    let stop = rest.iter().position(|i| matches!(i, Inline::Break));
    let code = match stop {
        Some(at) => rest.split_off(at + 1),
        None => Vec::new(),
    };
    title.extend(rest.into_iter().filter(|i| !matches!(i, Inline::Break)));
    algorithm::clean(&mut title);
    if code.is_empty() {
        body.remove(first);
    } else {
        body[first] = Block::Par(code);
    }
    let title = super::inline::tidy(title);
    (!title.is_empty()).then_some(title)
}

// ---------------------------------------------------------------- drawings

/// What a lowering may have added, so that it can be taken back.
pub struct Mark {
    nodes: usize,
    assets: usize,
    warnings: usize,
    seen: Seen,
    counted: super::Counted,
}

impl Mark {
    pub fn set(ctx: &Ctx) -> Self {
        Self {
            nodes: ctx.nodes.len(),
            assets: ctx.assets.len(),
            warnings: ctx.warnings.len(),
            seen: ctx.seen,
            counted: ctx.counted(),
        }
    }

    pub fn undo(self, ctx: &mut Ctx) {
        ctx.forget(self.nodes);
        ctx.assets.truncate(self.assets);
        ctx.warnings.truncate(self.warnings);
        ctx.drawn.retain(|_, index| *index < self.assets);
        ctx.seen = self.seen;
        ctx.recount(self.counted);
        ctx.open.clear();
    }
}

/// Lowers something that may turn out to be something else.
pub fn attempt<T>(
    ctx: &mut Ctx,
    lower: impl FnOnce(&mut Ctx) -> SourceResult<Option<T>>,
) -> SourceResult<Option<T>> {
    let mark = Mark::set(ctx);
    let open = std::mem::take(&mut ctx.open);
    let out = lower(ctx)?;
    match out {
        // What it is drawn with no longer counts.
        Some(_) => ctx.seen = mark.seen,
        None => mark.undo(ctx),
    }
    ctx.open = open;
    Ok(out)
}

/// Lowers something only to look at it.
pub fn aside<T>(ctx: &mut Ctx, lower: impl FnOnce(&mut Ctx) -> SourceResult<T>) -> SourceResult<T> {
    let mark = Mark::set(ctx);
    let open = std::mem::take(&mut ctx.open);
    let out = lower(ctx);
    mark.undo(ctx);
    ctx.open = open;
    out
}

/// Lowers a figure's body, or draws it as one picture when that is what it is.
fn body_or_drawing(
    ctx: &mut Ctx,
    content: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Vec<Block>> {
    let mark = Mark::set(ctx);
    let blocks = ctx.blocks(content, locator, styles)?;
    let seen = ctx.seen.since(mark.seen);
    // Panels are looked at one by one.
    let (said, formulas) = (words(&blocks), formulas(&blocks));
    let drawn = seen.is_figure(said, formulas)
        || seen.text == 0 && said <= 2 * formulas && are_rules(&blocks);
    if drawn && !has_drawn_cells(&blocks) && !live_rules(&blocks) {
        mark.undo(ctx);
        if let Some(graphic) = graphic::draw(ctx, content, styles, locator)? {
            ctx.seen.shapes += 1;
            return Ok(vec![Block::Graphic(graphic)]);
        }
        return ctx.blocks(content, locator, styles);
    }
    Ok(blocks)
}

/// A grid whose cells hold a picture each, with "(a) …" under it.
fn has_drawn_cells(blocks: &[Block]) -> bool {
    match blocks {
        [Block::Grid(grid)] => grid.cells.len() > 1 && to_panels(grid).is_some_and(|p| p.len() > 1),
        [Block::Align(_, inner) | Block::Boxed(inner)] => has_drawn_cells(inner),
        _ => false,
    }
}

/// Lowers `child` with `lower`; when what came out is a loose drawing, takes
/// it back and draws it whole.
pub fn or_draw<T>(
    ctx: &mut Ctx,
    child: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
    lower: impl FnOnce(&mut Ctx, &mut SplitLocator) -> SourceResult<T>,
    count: impl FnOnce(&T) -> usize,
) -> SourceResult<Result<T, ir::Graphic>> {
    let mark = Mark::set(ctx);
    let out = lower(ctx, locator)?;
    let seen = ctx.seen.since(mark.seen);
    if ctx.words_only {
        return Ok(Ok(out));
    }
    let words = count(&out);
    let whole = seen.is_loose(words)
        || seen.may_be_joined(words) && graphic::is_drawing(ctx, child, styles)?;
    if !whole {
        return Ok(Ok(out));
    }
    let before = mark.nodes;
    let kept = ctx.nodes.split_off(before);
    let assets = ctx.assets.len();
    match graphic::draw(ctx, child, styles, locator)? {
        Some(graphic) => {
            ctx.strand(&kept);
            // Pictures of the parts stay in the list; only used ones ship.
            ctx.seen = mark.seen;
            ctx.seen.shapes += 1;
            debug_assert!(ctx.assets.len() >= assets);
            Ok(Err(graphic))
        }
        None => {
            ctx.nodes.truncate(before);
            ctx.nodes.extend(kept);
            Ok(Ok(out))
        }
    }
}

fn formulas(blocks: &[Block]) -> usize {
    let mut count = 0;
    super::front::text::visit(&mut blocks.to_vec(), &mut |line| {
        count += line.iter().filter(|i| matches!(i, Inline::Math(_))).count();
    });
    count
}

/// Inference rules that are fractions already, perhaps in a frame.
fn live_rules(blocks: &[Block]) -> bool {
    let live = |block: &Block| match block {
        Block::Par(body) => super::math::rules::are_rules(body),
        Block::Align(_, inner) | Block::Boxed(inner) => live_rules(inner),
        _ => false,
    };
    !blocks.is_empty() && blocks.iter().all(live)
}

/// Fractions with their names beside them: typing rules that only their places
/// on the page hold together.
fn are_rules(blocks: &[Block]) -> bool {
    let mut alone = 0;
    super::front::text::visit(&mut blocks.to_vec(), &mut |line| {
        if let [Inline::Math(tex)] = line.as_slice() {
            alone += usize::from(tex.contains("\\frac"));
        }
    });
    alone > 1
}

/// Words a reader would see.
pub fn words(blocks: &[Block]) -> usize {
    blocks
        .iter()
        .map(|block| match block {
            Block::Par(body) | Block::Heading { body, .. } => words_inline(body),
            Block::Align(_, inner) | Block::Boxed(inner) => words(inner),
            Block::Quote { body, .. } => words(body),
            Block::List(list) => list.items.iter().map(|i| words(&i.body)).sum(),
            Block::Terms(items) | Block::Pairs(items) => {
                items.iter().map(|(t, b)| words_inline(t) + words(b)).sum()
            }
            Block::Grid(grid) => grid.cells.iter().map(|c| words(&c.body)).sum(),
            Block::Theorem(t) => words(&t.body),
            Block::Equation(_) => 1,
            _ => 0,
        })
        .sum()
}

pub fn words_inline(body: &[Inline]) -> usize {
    body.iter()
        .map(|inline| match inline {
            Inline::Text(t) => t.split_whitespace().count(),
            Inline::Strong(b)
            | Inline::Emph(b)
            | Inline::SmallCaps(b)
            | Inline::Underline(b)
            | Inline::Overline(b)
            | Inline::Turned(_, b)
            | Inline::Highlight(_, b)
            | Inline::Quoted(b)
            | Inline::Colored(_, b)
            | Inline::Link { body: b, .. } => words_inline(b),
            Inline::Held(b) => words(b),
            Inline::Stack(lines) => lines.iter().map(|l| words_inline(l)).sum(),
            _ => 0,
        })
        .sum()
}

// ------------------------------------------------------------------ panels

/// Splits a figure's body into panels where it has them.
fn panels(body: Vec<Block>) -> (Vec<Block>, Vec<ir::Panel>, usize) {
    let mut grids = 0;
    let mut nested = 0;
    count(&body, &mut grids, &mut nested);
    let body = lift(body);
    // Figures one after the other, without a grid.
    if nested > 0 && grids == 0 {
        let mut panels = Vec::new();
        let mut rest = Vec::new();
        for block in body {
            match block {
                Block::Figure(inner) => panels.push(panel(inner, 1.0)),
                other => rest.push(other),
            }
        }
        let columns = if panels.len() > 1 { 2 } else { 1 };
        for panel in &mut panels {
            panel.width = 1.0 / columns as f64;
        }
        return (rest, panels, columns);
    }
    if let Some(at) = body.iter().position(|b| matches!(b, Block::Grid(_))) {
        if let Block::Grid(grid) = &body[at] {
            if let Some(panels) = to_panels(grid) {
                let columns = grid.widths.len();
                // Anything around the grid stays in the body, below it.
                let mut rest = body;
                rest.remove(at);
                return (rest, panels, columns);
            }
        }
    }
    // `image(width: 49%) image(width: 49%)` on one line.
    let share = |b: &Block| match b {
        Block::Graphic(g) => match g.width {
            Some(ir::Size::Relative(share)) => Some(share),
            _ => None,
        },
        _ => None,
    };
    let blank = |c: char| c.is_whitespace() || c == super::front::text::GAP;
    let line = match body.as_slice() {
        [Block::Par(line)] => {
            let pictures = line.iter().filter_map(|i| match i {
                Inline::Graphic(g) => Some(Block::Graphic(g.clone())),
                _ => None,
            });
            let only = line.iter().all(|i| {
                matches!(i, Inline::Graphic(_) | Inline::NoBreakSpace)
                    || matches!(i, Inline::Text(t) if t.trim_matches(blank).is_empty())
            });
            if only {
                pictures.collect()
            } else {
                Vec::new()
            }
        }
        _ => body.clone(),
    };
    let shares: Option<Vec<f64>> = line.iter().map(share).collect();
    if let Some(shares) = shares.filter(|s| s.len() > 1 && s.iter().sum::<f64>() <= 1.0) {
        let columns = line.len();
        let part = |(mut block, width): (Block, f64)| {
            if let Block::Graphic(g) = &mut block {
                g.width = Some(ir::Size::Relative(1.0));
            }
            ir::Panel {
                width,
                body: vec![block],
                caption: None,
                label: None,
            }
        };
        let panels = line.into_iter().zip(shares).map(part).collect();
        return (Vec::new(), panels, columns);
    }
    (body, Vec::new(), 0)
}

/// Takes the figures without a word of their own ("(a)", "(b)") that end
/// `out`: they are the parts of the figure whose caption follows.
fn parts_before(out: &mut Vec<Block>) -> Vec<ir::Panel> {
    let is_part = |b: &Block| {
        matches!(b, Block::Figure(f) if f.word.is_empty()
            && f.panels.is_empty()
            && matches!(f.kind, ir::FigureKind::Other(_)))
    };
    let start = out
        .iter()
        .rposition(|b| !is_part(b) && !is_blank(b))
        .map_or(0, |i| i + 1);
    let (parts, rest): (Vec<_>, Vec<_>) = out.drain(start..).partition(is_part);
    out.extend(rest);
    parts
        .into_iter()
        .filter_map(|b| match b {
            Block::Figure(f) => Some(panel(f, 1.0)),
            _ => None,
        })
        .collect()
}

fn count(blocks: &[Block], grids: &mut usize, figures: &mut usize) {
    for block in blocks {
        match block {
            Block::Grid(_) => *grids += 1,
            Block::Figure(_) => *figures += 1,
            Block::Align(_, inner) => count(inner, grids, figures),
            _ => {}
        }
    }
}

/// Alignment around everything in a figure is the class's business.
fn lift(blocks: Vec<Block>) -> Vec<Block> {
    let mut out = Vec::new();
    for block in blocks {
        match block {
            Block::Align(ir::Align::Center, inner) => out.extend(lift(inner)),
            other => out.push(other),
        }
    }
    out
}

fn panel(figure: ir::Figure, width: f64) -> ir::Panel {
    let mut body = figure.body;
    // Panels inside panels are rare; keep their pictures in order.
    for inner in figure.panels {
        body.extend(inner.body);
        if let Some(caption) = inner.caption {
            body.push(Block::Par(caption));
        }
    }
    ir::Panel {
        width,
        body,
        caption: figure.caption,
        label: figure.label,
    }
}

/// Reads the cells of a grid as panels: figures of their own, pictures with a
/// lettered line, or pictures with lettered cells next to them.
fn to_panels(grid: &ir::Grid) -> Option<Vec<ir::Panel>> {
    let mut panels: Vec<(usize, usize, ir::Panel)> = Vec::new();
    let mut captioned = false;
    for cell in &grid.cells {
        let width = grid
            .widths
            .iter()
            .skip(cell.x)
            .take(cell.colspan)
            .sum::<f64>();
        let body = lift(cell.body.clone());
        if body.is_empty() {
            continue;
        }
        if let [Block::Figure(inner)] = body.as_slice() {
            captioned |= inner.caption.is_some();
            panels.push((cell.x, cell.y, panel(inner.clone(), width)));
            continue;
        }
        let picture = |b: &Block| {
            matches!(b, Block::Graphic(_) | Block::Table(_))
                || matches!(b, Block::Par(p) if p.iter().any(|i| matches!(i, Inline::Graphic(_))))
        };
        if body.iter().any(picture) {
            let (body, caption) = split_caption(body);
            captioned |= caption.is_some();
            panels.push((
                cell.x,
                cell.y,
                ir::Panel {
                    width,
                    body,
                    caption,
                    label: None,
                },
            ));
            continue;
        }
        // A cell of words belongs to the picture above it, or beside it.
        let [Block::Par(words)] = body.as_slice() else {
            return None;
        };
        let owner = panels
            .iter_mut()
            .rev()
            .find(|(x, y, p)| *x == cell.x && *y < cell.y && p.caption.is_none())?;
        owner.2.caption = Some(words.clone());
        captioned = true;
    }
    if panels.len() < 2 && !captioned {
        return None;
    }
    Some(panels.into_iter().map(|(_, _, p)| p).collect())
}

/// Splits "picture (a) Maximum load" into the picture and its caption.
fn split_caption(body: Vec<Block>) -> (Vec<Block>, Option<Inlines>) {
    let mut pictures = Vec::new();
    let mut words = Vec::new();
    for block in body {
        match block {
            Block::Par(p) => {
                let mut text = Vec::new();
                for inline in p {
                    match inline {
                        Inline::Graphic(g) => pictures.push(Block::Graphic(g)),
                        Inline::Break if text.is_empty() => {}
                        other => text.push(other),
                    }
                }
                let text = super::inline::tidy(text);
                if words_inline(&text) > 0 || !text.is_empty() {
                    if !words.is_empty() {
                        words.push(Inline::Text(" ".into()));
                    }
                    words.extend(text);
                }
            }
            Block::Align(_, inner) => {
                let (inner, caption) = split_caption(inner);
                pictures.extend(inner);
                words.extend(caption.unwrap_or_default());
            }
            other => pictures.push(other),
        }
    }
    (pictures, (!words.is_empty()).then_some(words))
}

/// Takes the author's letters off the captions of the panels, since the class
/// prints its own. Returns the alphabet they were from.
fn take_letters(panels: &mut [ir::Panel]) -> ir::Letters {
    use ir::Letters::{Cyrillic, Lower, Roman, Upper};
    // `($a$)` is a letter too.
    for caption in panels.iter_mut().filter_map(|p| p.caption.as_mut()) {
        if let [Inline::Text(open), Inline::Math(m), Inline::Text(close), ..] = caption.as_slice() {
            let letter = m.trim();
            if open.trim() == "(" && letter.len() == 1 && close.starts_with(')') {
                caption[1] = Inline::Text(letter.to_string());
            }
        }
    }
    let style = [Lower, Upper, Roman, Cyrillic].into_iter().find(|style| {
        let captions = panels.iter().enumerate();
        let captions = captions.filter_map(|(i, p)| Some((i, p.caption.as_ref()?)));
        let hits: Vec<bool> = captions
            .map(|(i, c)| style.get(i).is_some_and(|l| letter_end(c, l).is_some()))
            .collect();
        // "A. thaliana" alone is no letter.
        !hits.is_empty() && hits.iter().filter(|h| **h).count() >= hits.len().min(2)
    });
    let Some(style) = style else {
        return Lower;
    };
    for (i, panel) in panels.iter_mut().enumerate() {
        if let (Some(caption), Some(letter)) = (&mut panel.caption, style.get(i)) {
            if let Some(end) = letter_end(caption, letter) {
                *caption = theorem::slice(caption, end, usize::MAX);
            }
        }
    }
    style
}

/// Where the text starts behind "(a)", "a)", "a." or a bold "a".
fn letter_end(caption: &[Inline], letter: &str) -> Option<usize> {
    let mut text = String::new();
    let mut set_off = 0;
    for (i, inline) in caption.iter().take(4).enumerate() {
        match inline {
            Inline::Text(t) => text.push_str(t),
            Inline::Strong(b) | Inline::Emph(b) => match b.as_slice() {
                [Inline::Text(t)] => {
                    text.push_str(t);
                    if i == 0 {
                        set_off = text.len();
                    }
                }
                _ => text.push('\u{fffc}'),
            },
            _ => text.push('\u{fffc}'),
        }
    }
    let start = text.len() - text.trim_start().len();
    let rest = &text[start..];
    let marks = [
        format!("({letter})"),
        format!("{letter})"),
        format!("{letter}."),
        format!("{letter}:"),
    ];
    let mark = marks.iter().find(|m| rest.starts_with(m.as_str()));
    let mut end = match mark {
        Some(mark) => start + mark.len(),
        None if text[..set_off].trim() == letter => set_off,
        // Nothing but the letter.
        None if rest.trim_end() == letter && caption.len() <= 2 => text.len(),
        None => return None,
    };
    while text[end..].starts_with([' ', '.', ':', ',', '\u{a0}']) {
        end += text[end..].chars().next().map_or(1, char::len_utf8);
    }
    Some(text[..end].chars().count())
}
