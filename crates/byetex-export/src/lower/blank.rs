//! Lines to write on, as in forms and questionnaires: `Name: ____`.

use typst::foundations::{Content, Resolve, SequenceElem, StyleChain, StyledElem, SymbolElem};
use typst::layout::{BoxElem, HElem, RepeatElem, Sizing};
use typst::text::{SpaceElem, TextElem};
use typst::visualize::{LineElem, Paint, Stroke};

use super::Ctx;
use crate::ir::{Block, Inline};

/// Shorter ones are signs in a legend or in a drawing.
const SHORTEST: f64 = 24.0;

/// Reads an empty box with a line below it, or a box filled with a line or
/// with dots.
pub fn read(ctx: &Ctx, child: &Content, styles: StyleChain) -> Option<Inline> {
    if let Some(elem) = child.to_packed::<RepeatElem>() {
        let dots = repeated(&elem.body)?;
        return Some(Inline::Blank { width: None, dots });
    }
    let elem = child.to_packed::<BoxElem>()?;
    if elem.fill.get_ref(styles).is_some() {
        return None;
    }
    let room = super::graphic::available(ctx, styles);
    let mut width = match elem.width.get(styles) {
        Sizing::Fr(_) => None,
        Sizing::Rel(w) => Some(w.rel.get() * room + w.abs.resolve(styles).to_pt()),
        Sizing::Auto => Some(0.0),
    };
    let sides = elem.stroke.get_cloned(styles);
    let side = |s: &Option<Option<Stroke>>| s.clone().flatten();
    let body = elem.body.get_ref(styles).as_ref();
    let dots = match (side(&sides.top), side(&sides.bottom)) {
        (None, Some(line)) if side(&sides.left).is_none() && side(&sides.right).is_none() => {
            if !body.is_none_or(is_empty) {
                return None;
            }
            plain(&line, styles)?
        }
        (None, None) => {
            let body = only(body?)?;
            if let Some(line) = body.to_packed::<LineElem>() {
                if line.end.get(styles).is_some() || line.angle.get(styles).to_deg().abs() > 0.5 {
                    return None;
                }
                let length = line.length.get(styles);
                let within = width.unwrap_or(room);
                let long = length.rel.get() * within + length.abs.resolve(styles).to_pt();
                let whole = width.is_none() && length.rel.get() > 0.95;
                width = (!whole).then_some(long);
                plain(&line.stroke.get_cloned(styles), styles)?
            } else {
                repeated(&body.to_packed::<RepeatElem>()?.body)?
            }
        }
        _ => return None,
    };
    if width.is_some_and(|w| w < SHORTEST) {
        return None;
    }
    // As long as the line, it starts one.
    let width = width.filter(|w| *w < room * 0.98);
    Some(Inline::Blank { width, dots })
}

/// Reads `underline(h(3cm))`.
pub fn under(ctx: &Ctx, body: &Content, styles: StyleChain) -> Option<Inline> {
    if !is_empty(body) {
        return None;
    }
    let width = skip(body, super::graphic::available(ctx, styles), styles);
    let width = match width {
        Some(w) if w < SHORTEST => return None,
        other => other,
    };
    Some(Inline::Blank { width, dots: false })
}

/// Width of the gaps in it. `None` when one fills the line.
fn skip(body: &Content, room: f64, styles: StyleChain) -> Option<f64> {
    if let Some(all) = body.to_packed::<SequenceElem>() {
        return all.children.iter().map(|c| skip(c, room, styles)).sum();
    }
    match body.to_packed::<HElem>().map(|h| h.amount) {
        Some(typst::layout::Spacing::Fr(_)) => None,
        Some(typst::layout::Spacing::Rel(w)) => {
            Some(w.rel.get() * room + w.abs.resolve(styles).to_pt())
        }
        None => Some(3.0 * body.plain_text().chars().count() as f64),
    }
}

/// Makes lines to write on of the ones that answer a question.
pub fn answers(blocks: &mut [Block]) {
    let mut from = 0;
    while from < blocks.len() {
        let to = blocks[from..]
            .iter()
            .position(|b| !matches!(b, Block::Rule))
            .map_or(blocks.len(), |n| from + n);
        let asked = from > 0
            && matches!(&blocks[from - 1], Block::Par(p)
                if super::inline::words(p).trim_end().ends_with(['?', ':']));
        if to - from > 2 || to - from == 2 && asked {
            for block in &mut blocks[from..to] {
                *block = Block::Par(vec![LINE]);
            }
        }
        from = to.max(from + 1);
    }
}

/// A line with a few words below it that say who or what is to stand on it.
pub fn sign_here(body: &mut Vec<Block>) {
    let [Block::Rule, Block::Par(words)] = body.as_slice() else {
        return;
    };
    let few = super::figure::words_inline(words) <= 8;
    let sentence = super::inline::words(words)
        .trim_end()
        .ends_with(['.', ':', '?']);
    if !few || sentence {
        return;
    }
    let mut line = vec![LINE, Inline::Break];
    line.extend(words.iter().cloned());
    *body = vec![Block::Par(line)];
}

const LINE: Inline = Inline::Blank {
    width: None,
    dots: false,
};

/// Whether a thin black or grey line is dotted. `None` for others.
fn plain(line: &Stroke, styles: StyleChain) -> Option<bool> {
    let line = line.clone().resolve(styles);
    let thin = line.thickness.is_auto() || line.thickness.unwrap_or_default().to_pt() <= 1.6;
    let grey = match &line.paint {
        typst::foundations::Smart::Custom(Paint::Solid(color)) => {
            let c = super::rgb(color);
            let (low, high) = (c.r.min(c.g).min(c.b), c.r.max(c.g).max(c.b));
            high - low < 24 && low < 200
        }
        typst::foundations::Smart::Custom(_) => false,
        typst::foundations::Smart::Auto => true,
    };
    let dash = line.dash.clone().unwrap_or_default();
    let dots = dash.is_some_and(|d| {
        d.array.first().is_some_and(
            |first| !matches!(first, typst::visualize::DashLength::Length(l) if l.to_pt() > 0.0),
        )
    });
    (thin && grey).then_some(dots)
}

/// Whether what a `repeat` repeats is dots. `None` when it is neither dots nor
/// strokes.
fn repeated(body: &Content) -> Option<bool> {
    let text = body.plain_text();
    let text = text.trim();
    let of = |signs: &str| !text.is_empty() && text.chars().all(|c| signs.contains(c));
    if of(".·…") {
        Some(true)
    } else if of("_-–—") {
        Some(false)
    } else {
        None
    }
}

/// Whether nothing in it can be seen.
fn is_empty(body: &Content) -> bool {
    if let Some(all) = body.to_packed::<SequenceElem>() {
        return all.children.iter().all(is_empty);
    }
    if let Some(inner) = body.to_packed::<StyledElem>() {
        return is_empty(&inner.child);
    }
    let blank = |t: &str| t.chars().all(|c| c.is_whitespace() || c == '\u{200b}');
    body.is::<SpaceElem>()
        || body.is::<HElem>()
        || body.to_packed::<TextElem>().is_some_and(|t| blank(&t.text))
        || body
            .to_packed::<SymbolElem>()
            .is_some_and(|t| blank(&t.text))
}

/// The one thing in it that can be seen.
fn only(body: &Content) -> Option<&Content> {
    if let Some(all) = body.to_packed::<SequenceElem>() {
        let mut seen = all.children.iter().filter(|c| !is_empty(c));
        let one = seen.next()?;
        return seen.next().is_none().then(|| only(one)).flatten();
    }
    if let Some(inner) = body.to_packed::<StyledElem>() {
        return only(&inner.child);
    }
    Some(body)
}
