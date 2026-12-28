//! Second copies of what the pages print once.

use std::collections::HashSet;

use super::compare::{letters, Text};
use super::{model, weight, Extra};
use crate::ir::{Block, Inline, Inlines, Paper};
use crate::lower::front::text::plain;

/// A copy that can go, as the other one says it all.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Twin {
    /// The way to a paragraph of the body, and whether it repeats the title
    /// page.
    Body(Vec<(usize, usize)>, bool),
    /// A note to the title or an author.
    Note(Vec<char>),
}

/// Which copy of a passage may go: one of the text rather than the abstract,
/// a note rather than either, and the second of two like ones.
pub(super) fn find(
    paper: &Paper,
    lines: &[model::Line],
    other: &Text,
    extra: &Extra,
) -> Option<Twin> {
    let part = other.letters.get(extra.letters.clone())?;
    let said = |line: usize| {
        let from = other.words.partition_point(|w| w.piece < line);
        let to = other.words.partition_point(|w| w.piece <= line);
        match to > from {
            true => &other.letters[other.words[from].at.start..other.words[to - 1].at.end],
            false => &[],
        }
    };
    let holders: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].place != model::Where::Told)
        .filter(|&i| said(i).len() >= part.len())
        .filter(|&i| said(i).windows(part.len()).any(|w| w == part))
        .collect();
    let heading = paper
        .body
        .iter()
        .position(|b| matches!(b, Block::Heading { .. }));
    let is_abstract = |i: usize| lines[i].place == model::Where::Front && !lines[i].path.is_empty();
    // Nothing but the passage is in it, or a word such as `Abstract`.
    let whole = |i: usize| said(i).len() * 9 <= part.len() * 10;
    let kept = |but: usize| holders.iter().any(|&i| i != but);
    let in_front = holders.iter().any(|&i| is_abstract(i));
    let mut copies = holders
        .iter()
        .rev()
        .copied()
        .filter(|&i| whole(i) && kept(i));
    copies.find_map(|i| {
        let line = &lines[i];
        match line.place {
            model::Where::Body => {
                let mut blocks = &paper.body;
                for pair in line.path.windows(2) {
                    // Out of a list or a table, nothing goes.
                    blocks = match blocks.get(pair[0].1)? {
                        Block::Align(_, body) | Block::Boxed(body) => body,
                        Block::Quote { body, .. } if pair[1].0 != model::NOTE => body,
                        _ => return None,
                    };
                }
                let at = line.path.last()?.1;
                let before = line.path.first()?.1 < heading.unwrap_or(usize::MAX);
                matches!(blocks.get(at)?, Block::Par(_))
                    .then(|| Twin::Body(line.path.clone(), before && in_front))
            }
            // The title of the paper may say what its abstract begins with.
            model::Where::Front if line.path.is_empty() => {
                let is = |body: &Inlines| bare(body) == said(i);
                let front = &paper.front;
                let notes = front.authors.iter().filter_map(|a| a.note.as_ref());
                let mut notes = front.thanks.iter().chain(&front.unplaced).chain(notes);
                notes.any(is).then(|| Twin::Note(said(i).to_vec()))
            }
            _ => None,
        }
    })
}

impl Twin {
    /// Whether the title page may stand twice as a whole.
    pub fn is_title(&self) -> bool {
        matches!(self, Self::Body(_, true))
    }

    /// Takes it out and returns what it said.
    pub fn drop(self, paper: &mut Paper) -> String {
        match self {
            Self::Body(path, _) => {
                let mut blocks = &mut paper.body;
                for pair in path.windows(2) {
                    blocks = match blocks.get_mut(pair[0].1) {
                        Some(
                            Block::Align(_, body) | Block::Boxed(body) | Block::Quote { body, .. },
                        ) => body,
                        _ => return String::new(),
                    };
                }
                match path.last() {
                    Some((_, at)) if *at < blocks.len() => match blocks.remove(*at) {
                        Block::Par(body) => plain(&body),
                        _ => String::new(),
                    },
                    _ => String::new(),
                }
            }
            Self::Note(said) => {
                let front = &mut paper.front;
                let mut dropped = String::new();
                let mut other = |body: &Inlines| {
                    let text = plain(body);
                    let same = bare(body) == said;
                    if same {
                        dropped = text;
                    }
                    !same
                };
                front.thanks.retain(&mut other);
                front.unplaced.retain(&mut other);
                for author in &mut front.authors {
                    if author.note.as_ref().is_some_and(|n| !other(n)) {
                        author.note = None;
                    }
                }
                dropped
            }
        }
    }
}

/// Drops what is left of a title page above the first heading once its
/// abstract has gone: lines of which the class sets every word.
pub(super) fn drop_title(paper: &mut Paper) {
    let mut known: HashSet<Vec<char>> = HashSet::new();
    for line in model::lines(paper) {
        if line.place == model::Where::Front || line.place == model::Where::Told {
            known.extend(words(&line.text));
        }
    }
    let end = paper
        .body
        .iter()
        .position(|b| matches!(b, Block::Heading { .. }))
        .unwrap_or(0);
    let said = |block: &Block| -> bool {
        let all = crate::lower::front::text::block_words(block);
        let all: Vec<Vec<char>> = all.iter().flat_map(|w| words(w)).collect();
        let new = all.iter().filter(|w| {
            // With the mark of an address before it.
            let marks = w.iter().take_while(|c| c.is_numeric()).count();
            let word: String = w.iter().collect();
            !known.contains(*w) && !known.contains(&w[marks..]) && weight(&word) > 0
        });
        // `Contact:` is a word of the layout.
        new.count() * 8 <= all.len()
    };
    let prose = |block: &Block| {
        matches!(
            block,
            Block::Par(_) | Block::Align(..) | Block::Rule | Block::Heading { .. }
        )
    };
    let gone: Vec<bool> = paper.body[..end]
        .iter()
        .map(|b| prose(b) && said(b))
        .collect();
    let mut at = 0;
    paper.body.retain(|_| {
        at += 1;
        !gone.get(at - 1).copied().unwrap_or(false)
    });
}

/// The letters of a note without its formulas, as lines of the model have them.
fn bare(body: &Inlines) -> Vec<char> {
    let mut body = body.clone();
    body.retain(|i| !matches!(i, Inline::Math(_)));
    letters(&plain(&body)).collect()
}

fn words(text: &str) -> Vec<Vec<char>> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(|w| letters(w).collect::<Vec<char>>())
        .filter(|w| !w.is_empty())
        .collect()
}
