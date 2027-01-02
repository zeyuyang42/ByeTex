//! Passages that the finished LaTeX prints more often than the pages.

use std::collections::{HashMap, HashSet};

use super::compare::Text;
use super::{tex, Part, Printed};
use crate::ir::Paper;

/// Passages have at least so many words.
pub const PASSAGE: usize = 12;
/// Letters that are compared at a time. Where a page has a formula or a new
/// page in between, only so many are spoiled.
const LETTERS: usize = 24;

type Counts<'t> = HashMap<&'t [char], usize>;

fn plain(word: &str) -> String {
    let letters = word.chars().filter(|c| c.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

fn count<'t>(letters: &'t [char], counts: &mut Counts<'t>) {
    for part in letters.windows(LETTERS) {
        *counts.entry(part).or_default() += 1;
    }
}

/// What the pages print, apart by notes and figures, with formulas and
/// references or without.
fn printed(pages: &Printed, with_made: bool) -> Vec<Text> {
    let flows = pages.pieces.iter().map(|p| p.flow).max().unwrap_or(0);
    let mut by_flow = vec![Vec::new(); flows + 1];
    let kept = |p: &&super::Piece| p.part.is_text() || with_made && p.part == Part::Made;
    for piece in pages.pieces.iter().filter(kept) {
        by_flow[piece.flow].push(piece.clone());
    }
    let mut out: Vec<Text> = by_flow
        .into_iter()
        .filter(|p| !p.is_empty())
        .map(|pieces| {
            let flow = Printed {
                pieces,
                ..Default::default()
            };
            flow.text(|_| true)
        })
        .collect();
    // Running heads and lists say things again.
    for part in [Part::List, Part::Edge] {
        out.push(pages.text(|p| p.part == part));
    }
    out
}

/// Passages that stand in the LaTeX again although the pages print them once,
/// or as often as they stand before.
pub fn doubled(paper: &Paper, tex: &str) -> Vec<String> {
    if paper.printed.pieces.is_empty() {
        return Vec::new();
    }
    let mut own = Text::default();
    own.push(&tex::words(&without_heads(tex)).text, 0, false);
    let pages = [false, true].map(|made| printed(&paper.printed, made));
    let mut known = Counts::new();
    for texts in &pages {
        let mut counts = Counts::new();
        texts.iter().for_each(|t| count(&t.letters, &mut counts));
        for (part, n) in counts {
            let most = known.entry(part).or_default();
            *most = n.max(*most);
        }
    }
    // Classes give every author the address in full.
    let front = &paper.front;
    let mut shared = Text::default();
    let mut address: HashSet<String> = ["is", "are", "with", "the", "and", "also", "email"]
        .map(String::from)
        .into();
    for affiliation in &front.affiliations {
        let a = affiliation;
        let first = [a.department.as_deref(), Some(&a.institution)];
        let rest = [&a.address, &a.city, &a.region, &a.postcode, &a.country];
        let rest = rest.into_iter().map(|p| p.as_deref());
        for part in first.into_iter().chain(rest).flatten() {
            shared.push(part, 0, false);
            address.extend(part.split_whitespace().map(plain));
        }
    }
    for part in shared.letters.windows(LETTERS) {
        *known.entry(part).or_default() += front.authors.len();
    }
    let mut met = Counts::new();
    let mut again = vec![false; own.letters.len()];
    // Letters that the pages have, but fewer times. Others stand around a
    // reference or a formula: the pages say nothing about how often.
    let mut sure = vec![false; own.letters.len()];
    for (at, part) in own.letters.windows(LETTERS).enumerate() {
        let seen = met.entry(part).or_default();
        *seen += 1;
        let printed = known.get(part).copied();
        if *seen > printed.unwrap_or(1) {
            again[at..at + LETTERS].fill(true);
            if printed.is_some() {
                sure[at..at + LETTERS].fill(true);
            }
        }
    }
    let mut out: Vec<String> = Vec::new();
    let mut run: Vec<&str> = Vec::new();
    let mut known_again = false;
    let mut end = |run: &mut Vec<&str>, known_again: &mut bool| {
        let addresses = front.authors.len() > 1 && run.iter().all(|w| address.contains(&plain(w)));
        if run.len() >= PASSAGE && !addresses && *known_again {
            out.push(run.join(" "));
        }
        run.clear();
        *known_again = false;
    };
    for word in &own.words {
        let same = again[word.at.clone()].iter().filter(|a| **a).count();
        if word.at.is_empty() || same * 2 >= word.at.len() {
            run.push(&word.shown);
            known_again |= sure[word.at.clone()].contains(&true);
        } else {
            end(&mut run, &mut known_again);
        }
    }
    end(&mut run, &mut known_again);
    out
}

/// The LaTeX without what only running heads and the file's data print.
pub fn without_heads(tex: &str) -> String {
    const HEADS: &[&str] = &[
        "\\hypersetup",
        "\\markboth",
        "\\markright",
        "\\titlerunning",
        "\\authorrunning",
        "\\shorttitle",
        "\\shortauthors",
        "\\pdfbookmark",
    ];
    let mut out = String::with_capacity(tex.len());
    for line in tex.lines() {
        if !HEADS.iter().any(|h| line.trim_start().starts_with(h)) {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}
