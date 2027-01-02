//! Notes beside the text: `box(place(dx: 9cm)[…])`, as packages for margin
//! notes set them.

use typst::diag::SourceResult;
use typst::foundations::{Content, SequenceElem, Smart, StyleChain, StyledElem};
use typst::introspection::{MetadataElem, SplitLocator};
use typst::layout::{BoxElem, HElem, PlaceElem, Sizing};
use typst::model::{CiteElem, FigureElem, OutlineElem, ParbreakElem, RefElem, TableElem};
use typst::text::{RawElem, SpaceElem};
use typst::visualize::ImageElem;

use super::front::text::plain;
use super::Ctx;
use crate::ir::{Block, Inline, Inlines};

/// Nearer things stand over the text or under it.
const BEYOND: f64 = 12.0;

/// The placed parts of a box that holds nothing else, or `false`.
fn placed(body: &Content, styles: StyleChain, out: &mut Vec<Content>) -> bool {
    if let Some(all) = body.to_packed::<SequenceElem>() {
        return all.children.iter().all(|c| placed(c, styles, out));
    }
    if let Some(inner) = body.to_packed::<StyledElem>() {
        let from = out.len();
        let all = placed(&inner.child, styles.chain(&inner.styles), out);
        for part in &mut out[from..] {
            *part = std::mem::take(part).styled_with_map(inner.styles.clone());
        }
        return all;
    }
    if let Some(elem) = body.to_packed::<BoxElem>() {
        return is_bare(elem, styles)
            && (elem.body.get_ref(styles).as_ref()).is_none_or(|b| placed(b, styles, out));
    }
    if let Some(elem) = body.to_packed::<PlaceElem>() {
        let dx = elem.dx.resolve(styles);
        let far = dx.abs.to_pt().abs() + dx.rel.get().abs() * 100.0 > BEYOND;
        let words =
            elem.body.plain_text().chars().any(char::is_alphabetic) || is_made_words(&elem.body);
        if words && far {
            out.push(elem.body.clone());
        }
        return !elem.float.get(styles) && (far || !words);
    }
    body.is::<SpaceElem>()
        || body.is::<HElem>()
        || body.is::<ParbreakElem>()
        || body.is::<MetadataElem>()
}

fn is_bare(elem: &BoxElem, styles: StyleChain) -> bool {
    let sides = elem.stroke.get_cloned(styles);
    // With a size of its own it is a canvas.
    let sized = !matches!(elem.width.get(styles), Sizing::Auto)
        && !matches!(elem.height.get(styles), Smart::Auto);
    !sized
        && elem.fill.get_ref(styles).is_none()
        && !sides.iter().any(|s| matches!(s, Some(Some(_))))
}

/// Whether the compiler makes words of it: a work, a table of contents.
fn is_made_words(body: &Content) -> bool {
    body.traverse(&mut |c: Content| match c.is::<CiteElem>()
        || c.is::<RefElem>()
        || c.is::<OutlineElem>()
    {
        true => std::ops::ControlFlow::Break(()),
        false => std::ops::ControlFlow::Continue(()),
    })
    .is_break()
}

/// Whether it is all words, which a note at the foot of the page can hold.
fn is_words(body: &Content) -> bool {
    body.traverse(&mut |c: Content| {
        let other = c.is::<FigureElem>()
            || c.is::<ImageElem>()
            || c.is::<TableElem>()
            || c.to_packed::<RawElem>()
                .is_some_and(|r| r.block.get(StyleChain::default()));
        match other {
            true => std::ops::ControlFlow::Break(()),
            false => std::ops::ControlFlow::Continue(()),
        }
    })
    .is_continue()
}

/// Reads such a box, and puts its words into `out` as a note.
pub fn read(
    ctx: &mut Ctx,
    child: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Inlines,
) -> SourceResult<bool> {
    let mut parts = Vec::new();
    let fits = ctx.figures == 0 && child.is::<BoxElem>() && placed(child, styles, &mut parts);
    if !fits || parts.is_empty() || !parts.iter().all(is_words) {
        return Ok(false);
    }
    for part in parts {
        let mut body: Vec<Block> = Vec::new();
        for block in ctx.blocks(&part, locator, styles)? {
            match block {
                Block::Boxed(inner) => body.extend(inner),
                other => body.push(other),
            }
        }
        if body.is_empty() {
            continue;
        }
        let number = take_mark(&mut body, out);
        out.push(Inline::Footnote {
            body,
            label: None,
            bare: number.is_none(),
            number: number.and_then(|n| n.parse().ok()),
        });
    }
    Ok(true)
}

/// Takes the mark off the note and out of the text, if it is in both.
fn take_mark(body: &mut [Block], out: &mut Inlines) -> Option<String> {
    let seen = |i: &Inline| !plain(std::slice::from_ref(i)).trim().is_empty();
    let Some(Block::Par(line)) = body.first_mut() else {
        return None;
    };
    let (here, there) = (line.iter().position(seen)?, out.iter().rposition(seen)?);
    let (Inline::Super(a), Inline::Super(b)) = (&line[here], &out[there]) else {
        return None;
    };
    let mark = plain(a).trim().to_string();
    if mark != plain(b).trim() {
        return None;
    }
    line.drain(..=here);
    out.truncate(there);
    Some(mark)
}
