//! Never gives up on a paper because one thing in it cannot be read.
//!
//! What fails is taken back and read again piece by piece, so that only the
//! piece itself is left with its plain words; and it is told. While the paper
//! has not settled, a failure is nothing special: a number may not be known
//! yet. So errors wait until the end, as they do in Typst.

use typst::diag::{SourceDiagnostic, SourceResult};
use typst::foundations::{Content, SequenceElem, StyleChain, StyledElem};
use typst::introspection::{SplitLocator, TagElem};
use typst::math::EquationElem;
use typst::model::StrongElem;
use typst::model::{CiteElem, CiteGroup, EmphElem, HeadingElem, ParElem, ParbreakElem, RefElem};

use super::{figure, Ctx};
use crate::engine::NEAR;
use crate::ir::{self, Block, Inline, Inlines};

impl Ctx<'_, '_> {
    /// Runs `lower`; if it fails, everything is as before.
    pub fn lenient<T>(&mut self, lower: impl FnOnce(&mut Self) -> SourceResult<T>) -> Option<T> {
        match self.reversible(lower) {
            Ok(out) => Some(out),
            Err(errors) => {
                self.engine.sink.delayed_errors(errors);
                None
            }
        }
    }

    /// The same for a part of the paper whose words can say where it is.
    fn lenient_at<T>(
        &mut self,
        content: &Content,
        lower: impl FnOnce(&mut Self) -> SourceResult<T>,
    ) -> Option<T> {
        let errors = match self.reversible(lower) {
            Ok(out) => return Some(out),
            Err(errors) => errors,
        };
        let text = body_of(content).as_ref().unwrap_or(content).plain_text();
        let words: Vec<&str> = text.split_whitespace().take(8).collect();
        let near = format!("{NEAR}{}", words.join(" "));
        let named = |error: SourceDiagnostic| match words.is_empty() {
            true => error,
            false => error.with_hint(near.as_str()),
        };
        let errors = errors.into_iter().map(named).collect();
        self.engine.sink.delayed_errors(errors);
        None
    }

    fn reversible<T>(
        &mut self,
        lower: impl FnOnce(&mut Self) -> SourceResult<T>,
    ) -> SourceResult<T> {
        let mark = figure::Mark::set(self);
        let state = State::of(self);
        let errors = match caught(|| lower(self)) {
            Ok(Ok(out)) => return Ok(out),
            Ok(Err(errors)) => errors,
            Err(()) => {
                let what = "a part of the paper could not be read";
                let nowhere = typst::syntax::Span::detached();
                ecow::eco_vec![SourceDiagnostic::error(nowhere, what)]
            }
        };
        mark.undo(self);
        state.restore(self);
        Err(errors)
    }

    /// Lowers into `out`, or puts there what can be read of `content`.
    pub fn lenient_blocks(
        &mut self,
        content: &Content,
        styles: StyleChain,
        locator: &mut SplitLocator,
        out: &mut Vec<Block>,
        lower: impl FnOnce(&mut Self, &mut SplitLocator, &mut Vec<Block>) -> SourceResult<()>,
    ) {
        let before = out.len();
        let whole = self.lenient_at(content, |ctx| lower(ctx, locator, out));
        if whole.is_some() {
            return;
        }
        out.truncate(before);
        if let Some(heading) = content.to_packed::<HeadingElem>() {
            let mut body = Vec::new();
            self.pieces(&heading.body, styles, locator, &mut body);
            if !body.is_empty() {
                out.push(Block::Heading {
                    level: heading.resolve_level(styles).get(),
                    body,
                    label: heading.label().map(super::label_name),
                    numbered: heading.numbering.get_ref(styles).is_some(),
                    count: Vec::new(),
                });
            }
            return;
        }
        self.parts(content, styles, locator, out);
    }

    /// The same inside a paragraph.
    pub fn lenient_inlines(
        &mut self,
        content: &Content,
        styles: StyleChain,
        locator: &mut SplitLocator,
        out: &mut Inlines,
        lower: impl FnOnce(&mut Self, &mut SplitLocator, &mut Inlines) -> SourceResult<()>,
    ) {
        let before = out.len();
        let whole = self.lenient_at(content, |ctx| lower(ctx, locator, out));
        if whole.is_none() {
            out.truncate(before);
            self.pieces(content, styles, locator, out);
        }
    }

    /// The paragraphs of something that failed as a whole.
    fn parts(
        &mut self,
        content: &Content,
        styles: StyleChain,
        locator: &mut SplitLocator,
        out: &mut Vec<Block>,
    ) {
        if let Some(styled) = content.to_packed::<StyledElem>() {
            return self.parts(&styled.child, styles.chain(&styled.styles), locator, out);
        }
        if let Some(sequence) = content.to_packed::<SequenceElem>() {
            let breaks = |c: &Content| c.is::<ParbreakElem>();
            for part in sequence.children.split(breaks).filter(|p| !p.is_empty()) {
                let part = Content::sequence(part.iter().cloned());
                // What failed is told already.
                match self.reversible(|ctx| ctx.blocks(&part, locator, styles)) {
                    Ok(blocks) => out.extend(blocks),
                    Err(_) => self.paragraph(&part, styles, locator, out),
                }
            }
            return;
        }
        let inner = match content.is::<ParElem>() {
            true => None,
            false => body_of(content),
        };
        match inner {
            Some(body) => self.parts(&body, styles, locator, out),
            None => self.paragraph(content, styles, locator, out),
        }
    }

    fn paragraph(
        &mut self,
        content: &Content,
        styles: StyleChain,
        locator: &mut SplitLocator,
        out: &mut Vec<Block>,
    ) {
        let mut line = Vec::new();
        self.pieces(content, styles, locator, &mut line);
        if !line.is_empty() {
            out.push(Block::Par(line));
        }
    }

    /// The pieces of a line that failed as a whole, each read by itself.
    fn pieces(
        &mut self,
        content: &Content,
        styles: StyleChain,
        locator: &mut SplitLocator,
        out: &mut Inlines,
    ) {
        if let Some(sequence) = content.to_packed::<SequenceElem>() {
            for child in &sequence.children {
                self.piece(child, styles, locator, out);
            }
        } else if let Some(styled) = content.to_packed::<StyledElem>() {
            self.piece(&styled.child, styles.chain(&styled.styles), locator, out);
        } else if let Some(body) = body_of(content) {
            let mut inner = Vec::new();
            self.piece(&body, styles, locator, &mut inner);
            match () {
                _ if inner.is_empty() => {}
                _ if content.is::<StrongElem>() => out.push(Inline::Strong(inner)),
                _ if content.is::<EmphElem>() => out.push(Inline::Emph(inner)),
                _ => out.append(&mut inner),
            }
        } else {
            out.extend(words(content));
        }
    }

    fn piece(
        &mut self,
        content: &Content,
        styles: StyleChain,
        locator: &mut SplitLocator,
        out: &mut Inlines,
    ) {
        let line = self.reversible(|ctx| ctx.inlines(content, locator, styles));
        let Ok(line) = line else {
            return self.pieces(content, styles, locator, out);
        };
        // By itself a piece has no blanks at its ends.
        let blank = || Inline::Text(" ".into());
        let (before, after) = (is_blank(content, false), is_blank(content, true));
        out.extend(before.then(blank));
        let whole = !line.is_empty();
        out.extend(line);
        out.extend((after && whole).then(blank));
    }
}

/// Whether some text begins or ends with a blank.
fn is_blank(content: &Content, end: bool) -> bool {
    if let Some(sequence) = content.to_packed::<SequenceElem>() {
        let mut seen = sequence.children.iter().filter(|c| !c.is::<TagElem>());
        let edge = match end {
            true => seen.next_back(),
            false => seen.next(),
        };
        return edge.is_some_and(|c| is_blank(c, end));
    }
    match content.to_packed::<StyledElem>() {
        Some(styled) => is_blank(&styled.child, end),
        None => content.is::<typst::text::SpaceElem>(),
    }
}

/// What an element holds, unless that is no text.
fn body_of(content: &Content) -> Option<Content> {
    if content.is::<EquationElem>() {
        return None;
    }
    match content.field_by_name("body") {
        Ok(typst::foundations::Value::Content(body)) => Some(body),
        _ => None,
    }
}

/// What a single element says by itself.
fn words(content: &Content) -> Inlines {
    if let Some(reference) = content.to_packed::<RefElem>() {
        return vec![Inline::Ref(ir::Ref {
            label: super::label_name(reference.target),
            target: ir::RefTarget::Other,
            supplement: Vec::new(),
            custom: false,
            page: false,
            part: false,
        })];
    }
    let item = |cite: &CiteElem| ir::CiteItem {
        key: super::label_name(cite.key),
        supplement: None,
        shown: Vec::new(),
    };
    let cites = match content.to_packed::<CiteGroup>() {
        Some(group) => {
            let cites = group
                .children
                .iter()
                .filter_map(|c| c.to_packed::<CiteElem>());
            cites.map(|c| item(c)).collect()
        }
        None => content
            .to_packed::<CiteElem>()
            .map(|c| item(c))
            .into_iter()
            .collect(),
    };
    let cites: Vec<ir::CiteItem> = cites;
    if !cites.is_empty() {
        return vec![Inline::Cite(ir::Cite {
            items: cites,
            form: ir::CiteForm::Normal,
        })];
    }
    let text = match content.to_packed::<EquationElem>() {
        // Its own words have `Equation` before them.
        Some(formula) => formula.body.plain_text(),
        None => content.plain_text(),
    };
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.is_empty() {
        true => Vec::new(),
        false => vec![Inline::Text(text)],
    }
}

/// What lowering changes for a while and an error leaves changed.
struct State {
    base: super::Look,
    figures: usize,
    place: Option<typst::layout::Alignment>,
    flags: [bool; 8],
    share: f64,
    span: f64,
    shown: super::block::Shown,
}

impl State {
    fn of(ctx: &Ctx) -> Self {
        Self {
            base: ctx.base,
            figures: ctx.figures,
            place: ctx.place,
            flags: [
                ctx.uncounted,
                ctx.hold,
                ctx.pseudocode,
                ctx.spaced,
                ctx.in_text,
                ctx.words_only,
                ctx.in_cell,
                ctx.numbers.again,
            ],
            share: ctx.share,
            span: ctx.span,
            shown: ctx.shown.clone(),
        }
    }

    fn restore(self, ctx: &mut Ctx) {
        ctx.base = self.base;
        ctx.figures = self.figures;
        ctx.place = self.place;
        [
            ctx.uncounted,
            ctx.hold,
            ctx.pseudocode,
            ctx.spaced,
            ctx.in_text,
            ctx.words_only,
            ctx.in_cell,
            ctx.numbers.again,
        ] = self.flags;
        ctx.share = self.share;
        ctx.span = self.span;
        ctx.shown = self.shown;
    }
}

/// A mistake of ours must not cost the whole paper either.
#[cfg(not(target_arch = "wasm32"))]
fn caught<T>(run: impl FnOnce() -> T) -> Result<T, ()> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).map_err(|_| ())
}

#[cfg(target_arch = "wasm32")]
fn caught<T>(run: impl FnOnce() -> T) -> Result<T, ()> {
    Ok(run())
}
