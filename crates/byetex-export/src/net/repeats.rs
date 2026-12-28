//! Passages that the finished LaTeX prints more often than the pages.

use std::collections::HashMap;

use super::compare::Text;
use super::{tex, Part, Printed};
use crate::ir::Paper;

/// Passages have at least so many words.
pub const PASSAGE: usize = 12;
/// Letters that are compared at a time. Where a page has a formula or a new
/// page in between, only so many are spoiled.
const LETTERS: usize = 24;

type Counts<'t> = HashMap<&'t [char], usize>;

fn count<'t>(letters: &'t [char], counts: &mut Counts<'t>) {
    for part in letters.windows(LETTERS) {
        *counts.entry(part).or_default() += 1;
    }
}

/// What the pages print, apart by notes and figures, once with formulas and
/// references and once without.
fn printed(pages: &Printed) -> Vec<Text> {
    let flows = pages.pieces.iter().map(|p| p.flow).max().unwrap_or(0);
    let mut by_flow = vec![Vec::new(); flows + 1];
    for piece in pages.pieces.iter().filter(|p| p.part.is_text()) {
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
    let pages = printed(&paper.printed);
    let mut known = Counts::new();
    for text in &pages {
        count(&text.letters, &mut known);
    }
    let mut met = Counts::new();
    let mut again = vec![false; own.letters.len()];
    for (at, part) in own.letters.windows(LETTERS).enumerate() {
        let seen = met.entry(part).or_default();
        *seen += 1;
        if *seen > known.get(part).copied().unwrap_or(1) {
            again[at..at + LETTERS].fill(true);
        }
    }
    let mut out: Vec<String> = Vec::new();
    let mut run: Vec<&str> = Vec::new();
    let mut end = |run: &mut Vec<&str>| {
        if run.len() >= PASSAGE {
            out.push(run.join(" "));
        }
        run.clear();
    };
    for word in &own.words {
        let same = again[word.at.clone()].iter().filter(|a| **a).count();
        if word.at.is_empty() || same * 2 >= word.at.len() {
            run.push(&word.shown);
        } else {
            end(&mut run);
        }
    }
    end(&mut run);
    out
}

/// The LaTeX without what only running heads and the file's data print.
fn without_heads(tex: &str) -> String {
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
