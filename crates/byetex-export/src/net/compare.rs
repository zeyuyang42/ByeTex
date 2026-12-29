//! Which words two texts share, wherever they stand in them.
//!
//! Letters are compared, not words: a page breaks words at line ends and a
//! formula leaves no trace in either text.

use std::collections::HashMap;
use std::ops::Range;

use unicode_normalization::UnicodeNormalization;

/// A text as a row of letters and digits.
#[derive(Debug, Default)]
pub struct Text {
    pub letters: Vec<char>,
    pub words: Vec<Word>,
    /// The word each letter is in.
    pub of: Vec<usize>,
}

#[derive(Debug, Clone)]
pub struct Word {
    /// Letters of the text.
    pub at: Range<usize>,
    /// As it is written, with the signs around it.
    pub shown: String,
    /// Number of the piece or line it begins in.
    pub piece: usize,
}

impl Text {
    /// Letters by lines: words that have the same number, as `line` says.
    fn lines(&self, line: &dyn Fn(usize) -> usize) -> Vec<Range<usize>> {
        let mut out: Vec<Range<usize>> = Vec::new();
        for word in self.words.iter().filter(|w| !w.at.is_empty()) {
            match out.last_mut() {
                Some(last) if line(self.words[self.of[last.start]].piece) == line(word.piece) => {
                    last.end = word.at.end;
                }
                _ => out.push(word.at.clone()),
            }
        }
        out
    }

    /// Adds a piece. `joined` when its first word may go on with the last
    /// word of the piece before.
    pub fn push(&mut self, text: &str, piece: usize, mut joined: bool) {
        for shown in text.split_inclusive(char::is_whitespace) {
            let blank = shown.ends_with(char::is_whitespace);
            let shown = shown.trim();
            let from = self.letters.len();
            self.letters.extend(letters(shown));
            let to = self.letters.len();
            match self.words.last_mut() {
                Some(word) if joined => {
                    word.at.end = to;
                    word.shown.push_str(shown);
                    self.of.resize(to, self.words.len() - 1);
                }
                _ if !shown.is_empty() => {
                    self.of.resize(to, self.words.len());
                    self.words.push(Word {
                        at: from..to,
                        shown: shown.to_string(),
                        piece,
                    });
                }
                _ => {}
            }
            joined = !blank && (joined || !shown.is_empty());
        }
    }
}

/// Letters and digits, however they are written.
pub fn letters(text: &str) -> impl Iterator<Item = char> {
    let plain: String = text.nfkd().collect();
    let folded = crate::lower::front::text::fold(&plain);
    // `ʼ` and `ː` count as letters, but LaTeX has commands for them.
    let modifier = |c: &char| matches!(c, '\u{2b0}'..='\u{2ff}');
    let letter = |c: &char| c.is_alphanumeric() && !modifier(c);
    let letters: Vec<char> = folded.chars().filter(letter).collect();
    letters.into_iter()
}

/// What a letter of the page has in the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Match {
    None,
    /// The place of the same letter.
    At(usize),
    /// The model has it, but another part of the page has claimed it.
    Again,
}

pub struct Matches {
    pub page: Vec<Match>,
    /// Letters of the model that the page has, too.
    pub model: Vec<bool>,
}

/// Lengths of what is looked for, the longest first, so that a chance match of
/// a few letters does not take them from the sentence they belong to; and
/// whether it has to stand between what its neighbours on the page have.
const PASSES: [(usize, bool); 4] = [(40, false), (20, false), (11, true), (11, false)];
/// Places that are tried for one stretch of letters.
const TRIES: usize = 48;

/// `unit` tells which pieces of the page are one line, heading or paragraph.
pub fn matches(page: &Text, model: &Text, unit: &dyn Fn(usize) -> usize) -> Matches {
    let mut out = Matches {
        page: vec![Match::None; page.letters.len()],
        model: vec![false; model.letters.len()],
    };
    for (length, in_order) in PASSES {
        if model.letters.len() >= length && page.letters.len() >= length {
            pass(&page.letters, &model.letters, length, in_order, &mut out);
        }
        if in_order {
            short_lines(page, model, unit, &mut out);
        }
    }
    out
}

/// For each letter of the page, the place of the next one that is matched.
fn following(out: &Matches) -> Vec<usize> {
    let mut next = out.model.len();
    let mut following = vec![next; out.page.len()];
    for (at, slot) in following.iter_mut().enumerate().rev() {
        if let Match::At(place) = out.page[at] {
            next = place;
        }
        *slot = next;
    }
    following
}

/// Headings and the like that are too short to be looked for by themselves:
/// the same line between the same neighbours, but for a number before it.
fn short_lines(page: &Text, model: &Text, unit: &dyn Fn(usize) -> usize, out: &mut Matches) {
    let following = following(out);
    let mut places: HashMap<&[char], Vec<usize>> = HashMap::new();
    for line in model.lines(&|piece| piece) {
        if !out.model[line.clone()].contains(&true) {
            let list = places.entry(&model.letters[line.clone()]).or_default();
            list.push(line.start);
        }
    }
    let mut next = 0;
    for line in page.lines(unit) {
        let matched = out.page[line.clone()].iter().rev().find_map(|m| match m {
            Match::At(place) => Some(*place),
            _ => None,
        });
        if let Some(place) = matched {
            next = place + 1;
            continue;
        }
        let first = page.of[line.start];
        let starts = (first..page.words.len().min(first + 3)).map(|w| page.words[w].at.start);
        let found = starts.filter(|s| s + 3 <= line.end).find_map(|start| {
            let list = places.get(&page.letters[start..line.end])?;
            let fits = |p: &&usize| (next..following[line.start]).contains(*p);
            // Figures and notes on the page have other neighbours.
            let only = list.first().filter(|_| list.len() == 1);
            Some((start, *list.iter().find(fits).or(only)?))
        });
        if let Some((start, place)) = found {
            for i in 0..line.end - start {
                out.page[start + i] = Match::At(place + i);
                out.model[place + i] = true;
            }
            next = place + line.end - start;
        }
    }
}

fn pass(page: &[char], model: &[char], length: usize, in_order: bool, out: &mut Matches) {
    let mut places: HashMap<&[char], Vec<usize>> = HashMap::with_capacity(model.len());
    for (at, letters) in model.windows(length).enumerate() {
        // What is taken stays so.
        if !in_order || !out.model[at] {
            let list = places.entry(letters).or_default();
            if list.len() < TRIES {
                list.push(at);
            }
        }
    }
    let following = following(out);
    let mut at = 0;
    let mut next = 0;
    while at + length <= page.len() {
        if let Match::At(place) = out.page[at] {
            next = place + 1;
            at += 1;
            continue;
        }
        let Some(list) = places.get(&page[at..at + length]) else {
            at += 1;
            continue;
        };
        let run = |place: usize| {
            (0..)
                .take_while(|i| {
                    at + i < page.len()
                        && place + i < model.len()
                        && page[at + i] == model[place + i]
                        && !out.model[place + i]
                        && !matches!(out.page[at + i], Match::At(_))
                })
                .count()
        };
        let best = list
            .iter()
            .filter(|place| !in_order || (next..following[at]).contains(*place))
            .map(|place| (run(*place), std::cmp::Reverse(place.abs_diff(next)), *place))
            .max()
            .filter(|(len, ..)| *len >= length);
        let Some((len, _, place)) = best else {
            for i in 0..length {
                if out.page[at + i] == Match::None && !in_order {
                    out.page[at + i] = Match::Again;
                }
            }
            at += 1;
            continue;
        };
        for i in 0..len {
            out.page[at + i] = Match::At(place + i);
            out.model[place + i] = true;
        }
        // What stands before may be the same, too.
        let mut back = 1;
        while back <= at.min(place)
            && page[at - back] == model[place - back]
            && !out.model[place - back]
            && !matches!(out.page[at - back], Match::At(_))
        {
            out.page[at - back] = Match::At(place - back);
            out.model[place - back] = true;
            back += 1;
        }
        at += len;
        next = place + len;
    }
}
