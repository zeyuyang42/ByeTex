//! How the paper itself shortens the names of its authors: in the running
//! head, where it says who did what, or where it cites itself.

use super::text::{fold, tokens};
use super::words;
use crate::ir::Author;
use crate::journals::parts::split_name;
use crate::net::{Part, Piece, Printed};

/// A word of the pages, folded, and whether a running head has it.
struct Word {
    text: String,
    edge: bool,
    list: bool,
    /// A comma follows, as in `Lens, T.`
    comma: bool,
}

fn all_words(print: &Printed) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    let mut last: Option<&Piece> = None;
    for piece in print.pieces.iter().filter(|p| p.part != Part::Code) {
        // Small capitals or a kerned letter cut a word in two.
        let joined = last.is_some_and(|l| {
            l.page == piece.page
                && (l.y - piece.y).abs() < 0.5
                && (piece.x.start - l.x.end).abs() < l.size * 0.1
                && l.text.ends_with(char::is_alphanumeric)
                && piece.text.starts_with(char::is_alphanumeric)
        });
        if let (true, Some(last)) = (piece.text.starts_with(','), out.last_mut()) {
            last.comma = true;
        }
        // `chau.doan@x.org` shortens nothing.
        let line = piece.text.split(' ').filter(|w| !w.contains(['@', '/']));
        let line = fold(&line.collect::<Vec<_>>().join(" "));
        let parts = line.split(|c: char| !c.is_alphanumeric() && c != ',');
        let mut words = parts.filter(|p| !p.is_empty()).flat_map(|part| {
            let ends = part.split(',').count();
            let one = part.split(',').enumerate();
            let one = one.map(move |(n, w)| (w.to_string(), n + 1 < ends));
            one.filter(|(w, _)| !w.is_empty())
        });
        if let (true, Some(open)) = (joined, out.last_mut()) {
            if let Some((text, comma)) = words.next() {
                open.text.push_str(&text);
                open.comma = comma;
            }
        }
        out.extend(words.map(|(text, comma)| Word {
            text,
            comma,
            edge: piece.part == Part::Edge,
            list: piece.part == Part::List,
        }));
        last = Some(piece);
    }
    out
}

fn letters(text: &str) -> String {
    fold(text).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// The letters of all running heads and feet.
pub fn heads(print: &Printed) -> String {
    let edge = print.pieces.iter().filter(|p| p.part == Part::Edge);
    edge.map(|p| letters(&p.text)).collect()
}

/// Whether the running heads have this short title.
pub fn shows(heads: &str, title: &str) -> bool {
    let title = letters(title);
    title.chars().count() > 4 && heads.contains(&title)
}

pub fn read(authors: &mut [Author], print: &Printed) {
    if authors
        .iter()
        .all(|a| a.name.split_whitespace().count() < 3)
    {
        return;
    }
    let words = all_words(print);
    for author in authors {
        author.short = short(&author.name, &words);
    }
}

fn short(name: &str, words: &[Word]) -> Option<String> {
    let (given, family) = split_name(name);
    let given: Vec<&str> = given.split_whitespace().collect();
    if given.len() < 2 || name.chars().any(words::is_east_asian) {
        return None;
    }
    let folded = |w: &str| tokens(&fold(w));
    // `*** † ‡`: signs are nothing to shorten or to look for.
    if given.iter().any(|w| folded(w).is_empty()) || folded(&family).is_empty() {
        return None;
    }
    let first = |w: &str| {
        let letters = folded(w).into_iter();
        letters.filter_map(|w| w.chars().next()).map(String::from)
    };
    let initials = |to: usize| {
        given[..to]
            .iter()
            .flat_map(|w| first(w))
            .collect::<Vec<_>>()
    };
    let surname = |from: usize| -> Vec<String> {
        let more = given[from..].iter().copied().chain([family.as_str()]);
        more.flat_map(folded).collect()
    };
    let at = |part: &[String], edge: bool| -> Vec<usize> {
        if part.is_empty() {
            return Vec::new();
        }
        let found = words.windows(part.len()).enumerate().filter(|(_, w)| {
            w.iter().zip(part).all(|(a, b)| a.text == *b)
                && w.iter().all(|w| w.edge == edge && !w.list)
        });
        found.map(|(i, _)| i).collect()
    };
    let is = |i: usize, text: &[String]| {
        text.iter()
            .any(|t| words.get(i).is_some_and(|w| w.text == *t))
    };
    let print = |to: usize, family: &str| {
        let short = given[..to].iter().map(|part| {
            let letters = part.split('-').filter_map(|p| p.chars().next());
            letters
                .map(|c| format!("{c}."))
                .collect::<Vec<_>>()
                .join("-")
        });
        let parts = short.chain([family.to_string()]).filter(|p| !p.is_empty());
        parts.collect::<Vec<_>>().join(" ")
    };
    let whole = |from: usize| {
        let more = given[from..].iter().copied().chain([family.as_str()]);
        more.collect::<Vec<_>>().join(" ")
    };
    for edge in [true, false] {
        for k in 1..=given.len() {
            let (short, last) = (initials(k), surname(k));
            // `T. Quiroga Lens`, `Quiroga Lens, T.`, `Quiroga Lens, Tomás`
            let ahead: Vec<String> = short.iter().chain(&last).cloned().collect();
            // `M. Elena Sotelo-Ruiz` in full is no short form.
            let in_full = k < given.len() && given[..k].iter().all(|w| letters(w).len() == 1);
            let mut found = !in_full && !at(&ahead, edge).is_empty();
            let mut full: Vec<String> = last.clone();
            full.extend(given[..k].iter().flat_map(|w| folded(w)));
            let comma = |i: &usize| words[i + last.len() - 1].comma;
            found |= at(&full, edge).iter().any(comma);
            let behind: Vec<String> = last.iter().chain(&short).cloned().collect();
            // `Lens, T. Q.` is no `Lens, T.`
            let next = given.get(k).map(|w| first(w).collect::<Vec<_>>());
            let next = next.unwrap_or_default();
            let ends = |&i: &usize| next.is_empty() || !is(i + last.len() + short.len(), &next);
            // What precedes the names of a pair is no part of one.
            let begins = |&i: &usize| k == 1 || i == 0 || !is(i - 1, &folded(given[k - 1]));
            let behind = at(&behind, edge);
            found |= behind.iter().any(|i| comma(i) && ends(i) && begins(i));
            // `Quiroga Lens` without anything before it
            let alone = |&i: &usize| {
                let before = folded(given[k - 1]);
                let letter: Vec<String> = first(given[k - 1]).collect();
                i == 0 || !is(i - 1, &before) && !is(i - 1, &letter)
            };
            let sure = edge || k < given.len() && !words::is_middle(given[k]);
            found |= sure && at(&last, edge).iter().any(alone);
            if found {
                return Some(print(k, &whole(k)));
            }
        }
        if edge {
            // `T. Lens`, `T. Quiroga`
            let start: Vec<String> = first(given[0]).collect();
            let last = surname(given.len());
            let ahead: Vec<String> = start.iter().chain(&last).cloned().collect();
            if !at(&ahead, true).is_empty() {
                return Some(print(1, &family));
            }
            for to in (2..=given.len()).rev() {
                let some = given[1..to].iter().flat_map(|w| folded(w));
                let ahead: Vec<String> = start.iter().cloned().chain(some).collect();
                if !at(&ahead, true).is_empty() && !words::is_middle(given[to - 1]) {
                    return Some(print(1, &given[1..to].join(" ")));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_signs_have_no_short_form() {
        let word = |text: &str| Word {
            text: text.to_string(),
            edge: false,
            list: false,
            comma: false,
        };
        let words = ["a", "bee", "wrote"].map(word);
        for name in ["† ‡ §", "* * *", "— — —", "A † ‡", "† A. ‡", "‡ § Bee"]
        {
            short(name, &words);
            short(name, &[]);
        }
        assert_eq!(short("† ‡ §", &words), None);
    }
}
