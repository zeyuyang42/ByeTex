//! Never gives up on a paper because one thing in it cannot be read.
//!
//! What fails is taken back, printed as plain words and told. While the paper
//! has not settled, a failure is nothing special: a number may not be known
//! yet. So errors wait until the end, as they do in Typst.

use typst::diag::{SourceDiagnostic, SourceResult};
use typst::foundations::{Content, StyleChain};
use typst::model::HeadingElem;

use super::{figure, Ctx};
use crate::ir::{Block, Inline, Inlines};

impl Ctx<'_, '_> {
    /// Runs `lower`; if it fails, everything is as before.
    pub fn lenient<T>(&mut self, lower: impl FnOnce(&mut Self) -> SourceResult<T>) -> Option<T> {
        let mark = figure::Mark::set(self);
        let state = State::of(self);
        let error = match caught(|| lower(self)) {
            Ok(Ok(out)) => return Some(out),
            Ok(Err(errors)) => Some(errors),
            Err(()) => None,
        };
        mark.undo(self);
        state.restore(self);
        let errors = error.unwrap_or_else(|| {
            let what = "a part of the paper could not be read";
            ecow::eco_vec![SourceDiagnostic::error(
                typst::syntax::Span::detached(),
                what
            )]
        });
        self.engine.sink.delayed_errors(errors);
        None
    }

    /// Lowers into `out`, or puts the words of `content` there.
    pub fn lenient_blocks(
        &mut self,
        content: &Content,
        styles: StyleChain,
        out: &mut Vec<Block>,
        lower: impl FnOnce(&mut Self, &mut Vec<Block>) -> SourceResult<()>,
    ) {
        let before = out.len();
        if self.lenient(|ctx| lower(ctx, out)).is_some() {
            return;
        }
        out.truncate(before);
        let words = words(content);
        if words.is_empty() {
            return;
        }
        out.push(match content.to_packed::<HeadingElem>() {
            Some(heading) => Block::Heading {
                level: heading.resolve_level(styles).get(),
                body: words,
                label: heading.label().map(super::label_name),
                numbered: heading.numbering.get_ref(styles).is_some(),
                count: Vec::new(),
            },
            None => Block::Par(words),
        });
    }

    /// The same inside a paragraph.
    pub fn lenient_inlines(
        &mut self,
        content: &Content,
        out: &mut Inlines,
        lower: impl FnOnce(&mut Self, &mut Inlines) -> SourceResult<()>,
    ) {
        let before = out.len();
        if self.lenient(|ctx| lower(ctx, out)).is_none() {
            out.truncate(before);
            out.extend(words(content));
        }
    }
}

fn words(content: &Content) -> Inlines {
    let text = content.plain_text();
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
