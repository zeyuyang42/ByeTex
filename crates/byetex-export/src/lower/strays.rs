//! Places that are asked about but are not in the document.
//!
//! Some content is realized twice, once only to look at it. What `context`
//! finds there depends on where it stands, and a place that the compiler does
//! not know counts as the end of the paper: `counter(heading).get()` has the
//! last number, `query(…).first()` finds nothing and fails. So each such place
//! stands for the one before it that stays.

use std::collections::HashMap;

use typst::foundations::Selector;
use typst::introspection::{Location, Tag};
use typst::layout::{Frame, FrameItem};
use typst_html::HtmlNode;

use super::Ctx;

#[derive(Debug, Default)]
pub struct Strays(HashMap<Location, Location>);

impl Strays {
    pub fn add(&mut self, place: Location, stands_at: Location) {
        if place != stands_at {
            self.0.entry(place).or_insert(stands_at);
        }
    }

    /// The place in the document that `place` stands for.
    pub fn home(&self, place: Location, known: impl Fn(Location) -> bool) -> Location {
        let mut at = place;
        // What it stands at may have been dropped later.
        for _ in 0..16 {
            if known(at) {
                return at;
            }
            match self.0.get(&at) {
                Some(next) => at = *next,
                None => break,
            }
        }
        place
    }

    /// `selector.before(here())` and the like, with places that exist.
    pub fn settle(&self, selector: &Selector, known: &dyn Fn(Location) -> bool) -> Selector {
        let inner = |s: &Selector| self.settle(s, known).into();
        let bound = |s: &Selector| match s {
            Selector::Location(at) => Selector::Location(self.home(*at, known)).into(),
            other => self.settle(other, known).into(),
        };
        match selector {
            Selector::Or(all) => Selector::Or(all.iter().map(|s| self.settle(s, known)).collect()),
            Selector::And(all) => {
                Selector::And(all.iter().map(|s| self.settle(s, known)).collect())
            }
            Selector::Before {
                selector,
                end,
                inclusive,
            } => Selector::Before {
                selector: inner(selector),
                end: bound(end),
                inclusive: *inclusive || is_other(end, &bound(end)),
            },
            Selector::After {
                selector,
                start,
                inclusive,
            } => Selector::After {
                selector: inner(selector),
                start: bound(start),
                inclusive: *inclusive && !is_other(start, &bound(start)),
            },
            Selector::Within { selector, ancestor } => Selector::Within {
                selector: inner(selector),
                ancestor: bound(ancestor),
            },
            other => other.clone(),
        }
    }
}

/// The place before a stray one is on its near side.
fn is_other(a: &Selector, b: &Selector) -> bool {
    matches!((a, b), (Selector::Location(a), Selector::Location(b)) if a != b)
}

/// The selector with other places in it.
pub fn moved(selector: &Selector, to: &dyn Fn(Location) -> Location) -> Selector {
    let inner = |s: &Selector| moved(s, to).into();
    match selector {
        Selector::Location(at) => Selector::Location(to(*at)),
        Selector::Or(all) => Selector::Or(all.iter().map(|s| moved(s, to)).collect()),
        Selector::And(all) => Selector::And(all.iter().map(|s| moved(s, to)).collect()),
        Selector::Before {
            selector,
            end,
            inclusive,
        } => Selector::Before {
            selector: inner(selector),
            end: inner(end),
            inclusive: *inclusive,
        },
        Selector::After {
            selector,
            start,
            inclusive,
        } => Selector::After {
            selector: inner(selector),
            start: inner(start),
            inclusive: *inclusive,
        },
        Selector::Within { selector, ancestor } => Selector::Within {
            selector: inner(selector),
            ancestor: inner(ancestor),
        },
        other => other.clone(),
    }
}

impl Ctx<'_, '_> {
    /// Takes back what was recorded since `from`: it was only looked at.
    pub fn forget(&mut self, from: usize) {
        if self.nodes.len() <= from {
            return;
        }
        let dropped = self.nodes.split_off(from);
        self.strand(&dropped);
    }

    /// Lets the places in `dropped` stand for the end of what is recorded.
    pub fn strand(&mut self, dropped: &[HtmlNode]) {
        let mut last = None;
        for node in self.nodes.iter().rev() {
            tags(std::slice::from_ref(node), &mut |tag| {
                if let Tag::Start(elem, _) = tag {
                    last = elem.location();
                }
            });
            if last.is_some() {
                break;
            }
        }
        let Some(last) = last else { return };
        tags(dropped, &mut |tag| {
            if let Tag::Start(elem, _) = tag {
                if let Some(place) = elem.location() {
                    self.strays.add(place, last);
                }
            }
        });
    }
}

fn tags(nodes: &[HtmlNode], f: &mut dyn FnMut(&Tag)) {
    for node in nodes {
        match node {
            HtmlNode::Tag(tag) => f(tag),
            HtmlNode::Element(elem) => tags(&elem.children, f),
            HtmlNode::Frame(frame) => in_frame(&frame.inner, f),
            HtmlNode::Text(..) => {}
        }
    }
}

fn in_frame(frame: &Frame, f: &mut dyn FnMut(&Tag)) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Tag(tag) => f(tag),
            FrameItem::Group(group) => in_frame(&group.frame, f),
            _ => {}
        }
    }
}
