//! Headings that the author numbered by hand, or made of bold lines, and the
//! places in the text that name them.

use std::collections::{HashMap, HashSet};

use super::bib::everywhere;
use super::block::count_of;
use super::front::text;
use crate::ir::{self, Block, Inline, Inlines, Ref, RefTarget};

pub fn finish(paper: &mut ir::Paper) {
    bold_items(paper);
    bold_lines(paper);
    set_off_lines(paper);
    numbered_lines(paper);
    let chapters = paper.body.iter().any(|b| {
        matches!(b, Block::Heading { body, .. } if front(body).is_some()
            && text::plain(body).split_whitespace().next().is_some_and(is_chapter))
    });
    typed_numbers(paper);
    let mut above = raise(paper);
    if above.is_empty() {
        above.extend(paper.chapter);
    }
    if let (true, Some(chapter)) = (above.is_empty(), chapter_of(paper, chapters)) {
        above.push(chapter);
    }
    link(paper, chapters, &above);
    if !above.is_empty() {
        tell_unknown(paper, chapters, &above);
    }
    paper.names_sections = names_parts(paper);
}

/// Whether the text speaks of its parts by number, as in "Part II", "(II.)" or
/// "see III". Nothing is linked for that; but the headings have to show their
/// numbers, also where the class would leave them out.
fn names_parts(paper: &mut ir::Paper) -> bool {
    let tops: HashSet<u64> = paper
        .body
        .iter()
        .filter_map(|b| match b {
            Block::Heading {
                numbered: true,
                count,
                ..
            } if count.len() == 1 => Some(count[0]),
            _ => None,
        })
        .collect();
    if tops.len() < 2 {
        return false;
    }
    let roman = paper.roman_sections;
    // Roman numbers that no word explains: more than one, or it is a name.
    let mut bare: HashSet<u64> = HashSet::new();
    let mut named = false;
    text::visit_lines(&mut paper.body, &mut |line| {
        let words = text::plain(line);
        let tokens: Vec<&str> = words.split_whitespace().collect();
        for (at, token) in tokens.iter().enumerate() {
            let core = token.trim_matches(|c: char| !c.is_alphanumeric());
            let number = match core.parse::<u64>() {
                Ok(n) => n,
                Err(_) if roman && !core.is_empty() && core.chars().all(|c| "IVX".contains(c)) => {
                    count_of(core).first().copied().unwrap_or(0)
                }
                Err(_) => continue,
            };
            let is_digit = core.starts_with(|c: char| c.is_ascii_digit());
            if !tops.contains(&number) {
                continue;
            }
            let before = at.checked_sub(1).map_or("", |b| tokens[b]);
            let word = before.trim_start_matches(['(', '[', '„', '"']);
            let part = PART_WORDS.contains(&word.to_lowercase().as_str())
                && (!is_digit || word.starts_with(char::is_uppercase));
            let ahead = tokens[..at].join(" ");
            // "Part II of the book": a part of something else.
            let next = |n: usize| tokens.get(at + n).copied().unwrap_or_default();
            let of = core.len() == token.len()
                && ["of", "von", "de", "der"].contains(&next(1))
                && !["this", "our", "dieser", "dieses", "este", "cet"].contains(&next(2));
            // `Batteries: Part 2. Models` is the title of a book or paper.
            let title = at > 1 && tokens[at - 2].ends_with(':');
            if part && !of && !title && !in_other_work(&ahead) {
                named = true;
            } else if !is_digit && number > 1 {
                // `Type II errors`, `iron (II)`: a word takes the number.
                let bracket = token.starts_with('(') && token.contains(".)");
                let joined = [
                    "see", "and", "in", "As", "as", "siehe", "und", "s.", "cf.", "vgl.",
                ];
                if bracket || joined.contains(&before) {
                    bare.insert(number);
                }
            }
        }
    });
    named || bare.len() > 1
}

/// Words for a part of the paper that [`WORDS`] does not link.
const PART_WORDS: &[&str] = &[
    "part",
    "parts",
    "teil",
    "teile",
    "teilen",
    "partie",
    "parties",
    "parte",
    "partes",
    "parti",
    "часть",
    "части",
    "section",
    "sections",
    "abschnitt",
    "kapitel",
];

/// The numbers of sections that the text names and that are left as typed.
fn typed_places(paper: &mut ir::Paper, chapters: bool) -> Vec<Vec<u64>> {
    let mut found: Vec<Vec<u64>> = Vec::new();
    visit_named(paper, true, chapters, &mut |count| {
        if !found.iter().any(|f| f == count) {
            found.push(count.to_vec());
        }
        None
    });
    found
}

/// `Section 3.2` in a paper whose sections are 1, 2 and 3 only: this was
/// chapter 3 of something.
fn chapter_of(paper: &mut ir::Paper, chapters: bool) -> Option<u64> {
    let typed = typed_places(paper, chapters);
    let chapter = *typed.first()?.first()?;
    let own: Vec<&Vec<u64>> = paper
        .body
        .iter()
        .filter_map(|b| match b {
            Block::Heading {
                numbered: true,
                count,
                ..
            } => Some(count),
            _ => None,
        })
        .collect();
    let says_so = paper.front.page.iter().any(|line| {
        let first = line.split_whitespace().next().unwrap_or_default();
        is_chapter(first)
    });
    let fits = typed.len() >= if says_so { 1 } else { 3 }
        && chapter > 0
        && typed.iter().all(|t| {
            t.len() > 1 && t[0] == chapter && !own.contains(&t) && own.iter().any(|o| **o == t[1..])
        });
    fits.then_some(chapter)
}

fn tell_unknown(paper: &mut ir::Paper, chapters: bool, above: &[u64]) {
    let mut left = typed_places(paper, chapters);
    left.retain(|t| t.len() > above.len() && t.starts_with(above));
    if left.is_empty() {
        return;
    }
    let names: Vec<String> = left
        .iter()
        .map(|t| t.iter().map(u64::to_string).collect::<Vec<_>>().join("."))
        .collect();
    paper.warnings.push(format!(
        "The text names sections by numbers that not all belong to a heading of the paper ({}). They \
         stay as they were typed, while the class counts the sections anew; please check them.",
        names.join(", ")
    ));
}

/// Words over the parts of nearly every paper.
const PARTS: &[&str] = &[
    "introduction",
    "background",
    "methods",
    "method",
    "materials and methods",
    "methodology",
    "results",
    "results and discussion",
    "discussion",
    "conclusion",
    "conclusions",
    "references",
    "acknowledgements",
    "acknowledgments",
    "acknowledgement",
    "acknowledgment",
    "einleitung",
    "methoden",
    "ergebnisse",
    "diskussion",
    "fazit",
    "literatur",
    "méthodes",
    "résultats",
    "références",
    "introducción",
    "métodos",
    "resultados",
    "conclusiones",
    "referencias",
    "introdução",
    "conclusão",
    "referências",
    "introduzione",
    "metodi",
    "risultati",
    "conclusioni",
    "bibliografia",
    "введение",
    "методы",
    "результаты",
    "заключение",
    "литература",
];

/// The words of a paragraph that is one bold line, as word processors leave
/// headings behind.
pub fn bold_line(block: &Block) -> Option<Inlines> {
    let Block::Par(line) = block else {
        return None;
    };
    // The number may be bold on its own.
    let mut body = Vec::new();
    for part in line {
        match part {
            Inline::Strong(b) => body.extend(b.iter().cloned()),
            Inline::Text(t) if t.trim().is_empty() && !body.is_empty() => body.push(part.clone()),
            _ => return None,
        }
    }
    let words = text::plain(&body);
    let words = words.trim();
    let short = words.chars().count() <= 90 && words.split_whitespace().count() <= 14;
    (short && !words.is_empty() && !words.ends_with(['.', ':', ',', ';', '?', '!'])).then_some(body)
}

fn bold_lines(paper: &mut ir::Paper) {
    if paper
        .body
        .iter()
        .any(|b| matches!(b, Block::Heading { level: 1.., .. }))
    {
        return;
    }
    let lines: Vec<Inlines> = paper.body.iter().filter_map(bold_line).collect();
    let known = lines
        .iter()
        .filter(|l| PARTS.contains(&unnumbered(l).to_lowercase().as_str()))
        .count();
    if lines.len() < 3 || known < 2 {
        return;
    }
    for block in &mut paper.body {
        if let Some(mut body) = bold_line(block) {
            while let [Inline::Emph(b) | Inline::SmallCaps(b) | Inline::Colored(_, b)] =
                body.as_mut_slice()
            {
                body = std::mem::take(b);
            }
            let level = front(&body).map_or(1, |(count, _)| count.len());
            *block = Block::Heading {
                level,
                body,
                label: None,
                numbered: false,
                count: Vec::new(),
            };
        }
    }
}

/// How a line stands out from the text: in the middle, and its styles.
#[derive(Clone, PartialEq)]
struct Look {
    middle: bool,
    styles: Vec<&'static str>,
}

fn set_off(block: &Block) -> Option<(Look, Inlines)> {
    let (middle, line) = match block {
        Block::Par(line) => (false, line),
        Block::Align(ir::Align::Center, inner) => match inner.as_slice() {
            [Block::Par(line)] => (true, line),
            _ => return None,
        },
        _ => return None,
    };
    let body = styled_line(line)?;
    let mut styles = Vec::new();
    let mut part = line.iter().find(|i| match i {
        Inline::Text(t) => !t.trim().is_empty(),
        _ => true,
    });
    while let Some(outer) = part {
        let (name, inner) = match outer {
            Inline::Emph(b) => ("emph", b),
            Inline::SmallCaps(b) => ("small caps", b),
            Inline::Strong(b) => ("strong", b),
            Inline::Underline(b) => ("underline", b),
            Inline::Colored(_, b) => ("colour", b),
            _ => break,
        };
        styles.push(name);
        part = inner.first();
    }
    let bare = |i: &Inline| matches!(i, Inline::Text(t) if !t.trim().is_empty());
    let whole = styles.is_empty() || !line.iter().any(bare);
    let words = text::plain(&body);
    (whole && (middle || !styles.is_empty()) && words.chars().any(char::is_alphabetic))
        .then_some((Look { middle, styles }, body))
}

/// Headings of the author's own making: lines that all look the same and count
/// through the paper, or have the names that sections have.
fn set_off_lines(paper: &mut ir::Paper) {
    if paper
        .body
        .iter()
        .any(|b| matches!(b, Block::Heading { level: 1.., .. }))
    {
        return;
    }
    let lines: Vec<_> = paper.body.iter().map(set_off).collect();
    let mut looks: Vec<&Look> = Vec::new();
    for (look, _) in lines.iter().flatten() {
        if !looks.contains(&look) {
            looks.push(look);
        }
    }
    let part = |b: &Inlines| PARTS.contains(&unnumbered(b).to_lowercase().as_str());
    let count = |b: &Inlines| front(b).map(|(count, _)| count).filter(|c| c.len() == 1);
    let mut found = None;
    for look in looks {
        let same = lines.iter().flatten().filter(|(l, _)| l == look);
        let bodies: Vec<&Inlines> = same.map(|(_, b)| b).collect();
        let numbers: Vec<u64> = bodies.iter().filter_map(|b| count(b)).flatten().collect();
        let counts = numbers.len() > 2 && numbers.iter().zip(1..).all(|(n, due)| *n == due);
        let strong = look.styles.iter().any(|s| *s != "emph");
        let named = numbers.is_empty()
            && strong
            && bodies.len() > 2
            && bodies.iter().filter(|b| part(b)).count() > 1;
        if counts || named {
            found = Some((look.clone(), counts));
            break;
        }
    }
    let Some((look, counts)) = found else { return };
    for (block, line) in paper.body.iter_mut().zip(lines) {
        let Some((_, body)) =
            line.filter(|(l, b)| *l == look && (!counts || count(b).is_some() || part(b)))
        else {
            continue;
        };
        *block = Block::Heading {
            level: 1,
            body,
            label: None,
            numbered: false,
            count: Vec::new(),
        };
    }
}

/// `#text(weight: "bold")[1. Hills]` is a list for Typst. Lists of one bold line
/// that count through the paper are its headings.
fn bold_items(paper: &mut ir::Paper) {
    let line = |block: &Block| {
        let Block::List(list) = block else {
            return None;
        };
        let [item] = list.items.as_slice() else {
            return None;
        };
        let [only] = item.body.as_slice() else {
            return None;
        };
        let start = item.number.unwrap_or(list.start);
        (list.ordered && item.label.is_none())
            .then(|| bold_line(only).map(|b| (start, b)))
            .flatten()
    };
    let body = &paper.body;
    if body
        .iter()
        .any(|b| matches!(b, Block::Heading { level: 1.., .. }))
    {
        return;
    }
    let found: Vec<_> = body.iter().map(line).collect();
    let numbers: Vec<u64> = found.iter().flatten().map(|(n, _)| *n).collect();
    let apart = !found.windows(2).any(|w| w[0].is_some() && w[1].is_some());
    if numbers.len() < 3 || !apart || !numbers.iter().zip(1..).all(|(n, due)| *n == due) {
        return;
    }
    for (block, line) in paper.body.iter_mut().zip(found) {
        if let Some((number, body)) = line {
            let mut words = vec![Inline::Text(format!("{number}. "))];
            words.extend(body);
            *block = Block::Heading {
                level: 1,
                body: words,
                label: None,
                numbered: false,
                count: Vec::new(),
            };
        }
    }
}

/// `_2.1 Sample_` on a line of its own below section 2: a heading, if the
/// number is the next one.
fn numbered_lines(paper: &mut ir::Paper) {
    let top = paper.body.iter().filter_map(|b| match b {
        Block::Heading { level: l @ 1.., .. } => Some(*l),
        _ => None,
    });
    let Some(top) = top.min() else { return };
    // The section we are in, and what counts in it.
    let mut now: Vec<u64> = Vec::new();
    let mut counted = 0;
    let mut found = Vec::new();
    for (at, block) in paper.body.iter().enumerate() {
        match block {
            Block::AppendixStart => break,
            Block::Heading {
                level,
                body,
                numbered,
                ..
            } if *level == top => {
                counted += u64::from(*numbered);
                now = match (front(body), numbered) {
                    (_, true) => vec![counted],
                    (Some((count, _)), _) if count.len() == 1 => count,
                    _ => Vec::new(),
                };
            }
            // The author has headings for these.
            Block::Heading { level: 1.., .. } => now.clear(),
            Block::Par(line) => {
                let Some(body) = styled_line(line) else {
                    continue;
                };
                let Some((mut count, _)) = front(&body) else {
                    continue;
                };
                // `A. Sites` below `II. The moor`.
                let styled = !line
                    .iter()
                    .any(|i| matches!(i, Inline::Text(t) if !t.trim().is_empty()));
                if let ([n], [section, ..], true) = (count.as_slice(), now.as_slice(), styled) {
                    let letter = text::plain(&body).trim_start().chars().next();
                    if letter.map(|c| c as u64) == Some(u64::from(b'A') + n - 1) {
                        count = vec![*section, *n];
                    }
                }
                let size = count.len();
                let due = now.get(size - 1).map_or(1, |n| n + 1);
                let goes_on = !now.is_empty()
                    && (2..=4).contains(&size)
                    && size <= now.len() + 1
                    && count[..size - 1] == now[..size - 1]
                    && count[size - 1] == due;
                if goes_on {
                    now.clone_from(&count);
                    found.push((at, body, count));
                }
            }
            _ => {}
        }
    }
    // Who types these by hand has typed `*Acknowledgements*`, too.
    if !found.is_empty() {
        for block in &mut paper.body {
            let known = bold_line(block)
                .filter(|l| PARTS.contains(&text::plain(l).trim().to_lowercase().as_str()));
            if let Some(body) = known {
                *block = Block::Heading {
                    level: top,
                    body,
                    label: None,
                    numbered: false,
                    count: Vec::new(),
                };
            }
        }
    }
    for (at, mut body, count) in found {
        let len = front(&body).map_or(0, |(_, len)| len);
        // Where the class counts the sections, it counts these as well.
        let numbered = counted > 0 && strip(&mut body, len);
        paper.body[at] = Block::Heading {
            level: top + count.len() - 1,
            body,
            label: None,
            numbered,
            count: match numbered {
                true => count,
                false => Vec::new(),
            },
        };
    }
}

/// The words of a short paragraph, out of the style it has as a whole.
fn styled_line(line: &Inlines) -> Option<Inlines> {
    let mut body = line.clone();
    let blank = |i: &Inline| matches!(i, Inline::Text(t) if t.trim().is_empty());
    let styled = |i: &Inline| {
        use Inline::{Colored, Emph, SmallCaps, Strong, Underline};
        let set = matches!(i, Emph(_) | SmallCaps(_) | Strong(_) | Underline(_));
        blank(i) || set || matches!(i, Colored(..))
    };
    while !body.iter().all(blank) && body.iter().all(styled) {
        let parts = body.into_iter().flat_map(|part| match part {
            Inline::Emph(b) | Inline::SmallCaps(b) => b,
            Inline::Strong(b) | Inline::Underline(b) | Inline::Colored(_, b) => b,
            space => vec![space],
        });
        body = parts.collect();
    }
    let words = text::plain(&body);
    let words = words.trim();
    let short = words.chars().count() <= 90 && words.split_whitespace().count() <= 14;
    (short && !words.ends_with(['.', ':', ',', ';', '!'])).then_some(body)
}

fn unnumbered(body: &Inlines) -> String {
    let words = text::plain(body);
    match front(body) {
        Some((_, len)) => words[len..].trim().to_string(),
        None => words.trim().to_string(),
    }
}

pub(super) const APPENDIX: &[&str] = &[
    "appendi",
    "app.",
    "anhang",
    "annexe",
    "annex",
    "apéndice",
    "appendice",
    "apêndice",
    "anexo",
    "allegat",
    "bijlage",
    "приложение",
    "додаток",
    "附錄",
    "附录",
    "付録",
    "부록",
];

/// `Appendix B: Proofs` or, after the last section, `B. Proofs`: which one it
/// is, and the bytes before the title.
fn appendix(body: &Inlines) -> Option<(u64, usize)> {
    let words = text::plain(body);
    let mut rest = words.trim_start();
    let word = rest.split([' ', '\u{a0}']).next()?;
    // `附录A 数据`
    let word = word.trim_end_matches(|c: char| !word.is_ascii() && c.is_ascii_uppercase());
    let small = word.to_lowercase();
    let named = APPENDIX.iter().any(|w| small.starts_with(w));
    if named {
        rest = rest[word.len()..].trim_start();
    }
    let letter = rest.chars().next().filter(char::is_ascii_uppercase)?;
    let after = &rest[1..];
    let title = after.trim_start_matches([' ', '\u{a0}', '.', ':', '—', '–', '-', ')']);
    let closed = after.starts_with(['.', ':', ')']) || named && after.len() > title.len();
    (closed && title.starts_with(char::is_alphabetic))
        .then(|| (u64::from(letter) - 64, words.len() - title.len()))
}

/// Words between which and the title a number may stand.
const NUMBERED: &[&str] = &[
    "chapter",
    "section",
    "part",
    "kapitel",
    "abschnitt",
    "teil",
    "chapitre",
    "partie",
    "capítulo",
    "sección",
    "parte",
    "capitolo",
    "sezione",
    "глава",
    "раздел",
    "§",
];

/// The number typed before a title, and how many bytes it takes with the
/// space behind it.
fn front(body: &Inlines) -> Option<(Vec<u64>, usize)> {
    let words = text::plain(body);
    let start = words.len() - words.trim_start().len();
    let mut rest = &words[start..];
    let word = rest.split([' ', '\u{a0}']).next().unwrap_or_default();
    if NUMBERED.contains(&word.to_lowercase().as_str()) {
        rest = rest[word.len()..].trim_start();
    }
    let number = rest
        .split([' ', '\u{a0}', '\t', '\u{2003}', '\u{2002}'])
        .next()?;
    let after = &rest[number.len()..];
    // `1 — Hills`, `2 | Rivers`
    let title = after.trim_start_matches(|c: char| c.is_whitespace() || "—–|:·".contains(c));
    let digits = number.trim_start_matches('§');
    let digits = digits.chars().all(|c| c.is_ascii_digit() || c == '.');
    // `I think` and `A model` are words.
    let closed = number.ends_with(['.', ')', ':']) || digits;
    if !closed
        || title.is_empty()
        || !title.starts_with(|c: char| c.is_alphabetic() || !c.is_ascii())
    {
        return None;
    }
    let count = count_of(number.trim_start_matches('§'));
    (!count.is_empty() && !count.contains(&0)).then_some((count, words.len() - title.len()))
}

/// Takes the number away where it is plain text at the front.
fn strip(body: &mut Inlines, mut len: usize) -> bool {
    let mut left = body.clone();
    while len > 0 {
        match left.first_mut() {
            Some(Inline::Text(t)) if t.len() > len => {
                if !t.is_char_boundary(len) {
                    return false;
                }
                t.drain(..len);
                len = 0;
            }
            Some(Inline::Text(t)) => {
                len -= t.len();
                left.remove(0);
            }
            Some(Inline::NoBreakSpace) => {
                len = len.saturating_sub('\u{a0}'.len_utf8());
                left.remove(0);
            }
            Some(
                Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b) | Inline::Colored(_, b),
            ) => {
                // The number may have the style for itself.
                let whole = text::plain(b).len();
                if whole <= len {
                    len -= whole;
                    left.remove(0);
                    continue;
                }
                return strip(b, len) && {
                    *body = left;
                    true
                };
            }
            _ => return false,
        }
    }
    *body = left;
    true
}

/// `= 2. Methods`, `== 2.1 Data`: where the numbers count without a gap, the
/// class prints them.
fn typed_numbers(paper: &mut ir::Paper) {
    let mut now: Vec<u64> = Vec::new();
    // Block, depth below the top and the number of each.
    let mut found: Vec<(usize, Vec<u64>)> = Vec::new();
    let mut top = None;
    let mut letters = false;
    let mut appendices = None;
    let mut lettered_top = false;
    for (at, block) in paper.body.iter().enumerate() {
        let Block::Heading {
            level: level @ 1..,
            body,
            numbered,
            ..
        } = block
        else {
            continue;
        };
        if *numbered {
            return;
        }
        let first = appendices.is_none();
        match appendix(body) {
            Some((n, _)) if top == Some(*level) && now.len() + found.len() > 1 => {
                let due = if first {
                    1
                } else {
                    now.first().map_or(1, |n| n + 1)
                };
                if n == due {
                    appendices.get_or_insert(at);
                    now = vec![n];
                    found.push((at, now.clone()));
                    continue;
                }
            }
            _ => {}
        }
        let Some((mut count, _)) = front(body) else {
            continue;
        };
        let top = *top.get_or_insert(*level);
        let depth = level.saturating_sub(top) + 1;
        // `A.` below `II.` counts within it.
        if count.len() == 1 && (2..=now.len() + 1).contains(&depth) {
            count.splice(0..0, now[..depth - 1].to_vec());
            letters = true;
        }
        // `I.` behind `H.` is the ninth letter.
        if let ([_], Some(last)) = (count.as_slice(), now.first().filter(|_| now.len() == 1)) {
            let letter = text::plain(body).trim_start().chars().next();
            let letter = letter.filter(|c| c.is_ascii_uppercase() && depth == 1);
            let nth = letter.map(|c| u64::from(c) - 64).filter(|n| *n == last + 1);
            if let (Some(n), true) = (nth, lettered_top) {
                count = vec![n];
            }
        }
        let size = count.len();
        if found.is_empty() {
            lettered_top = text::plain(body).trim_start().starts_with("A.");
        }
        let goes_on = size > 0
            && size <= now.len() + 1
            && count[..size - 1] == now[..size - 1]
            && count[size - 1] == now.get(size - 1).copied().unwrap_or(0) + 1;
        if !goes_on || size > 4 {
            return;
        }
        now.clone_from(&count);
        found.push((at, count));
    }
    let is_section = |(at, count): &&(usize, Vec<u64>)| {
        count.len() == 1 && appendices.is_none_or(|first| *at < first)
    };
    let sections = found.iter().filter(is_section).count();
    if sections < 2 || (letters && sections < 3) {
        return;
    }
    let top = top.unwrap_or(1);
    paper.roman_sections |= found.iter().any(|(at, count)| {
        let Block::Heading { body, .. } = &paper.body[*at] else {
            return false;
        };
        let words = text::plain(body);
        let number = words.split_whitespace().next().unwrap_or_default();
        count.len() == 1
            && count[0] > 1
            && number.trim_end_matches('.') == crate::write::roman(count[0])
    });
    let mut stripped = paper.body.clone();
    for (at, own) in found {
        if let Block::Heading {
            level,
            body,
            numbered,
            count,
            ..
        } = &mut stripped[at]
        {
            let lettered = appendix(body).filter(|_| appendices.is_some_and(|first| at >= first));
            let len = match lettered {
                Some((_, len)) if own.len() == 1 => len,
                _ => front(body).map_or(0, |(_, len)| len),
            };
            if !strip(body, len) {
                return;
            }
            while let [Inline::Colored(_, inner)] = body.as_mut_slice() {
                *body = std::mem::take(inner);
            }
            *level = top + own.len() - 1;
            *numbered = true;
            *count = own;
        }
    }
    paper.body = stripped;
    if let Some(at) = appendices {
        paper.body.insert(at, Block::AppendixStart);
    }
}

/// Whether this word names a chapter, which a paper seldom has: `Chapter 2` is
/// another part of the author's thesis.
fn is_chapter(word: &str) -> bool {
    ["chap", "ch.", "kapitel", "capítulo", "capitol", "глав"]
        .iter()
        .any(|w| word.to_lowercase().starts_with(w))
}

/// Papers with their title in `=` begin their sections with `==`. Returns the
/// number of the chapter that all of them stood in.
fn raise(paper: &mut ir::Paper) -> Vec<u64> {
    let levels = paper.body.iter().filter_map(|b| match b {
        Block::Heading { level, .. } if *level > 0 => Some(*level),
        _ => None,
    });
    let by = levels.min().unwrap_or(1) - 1;
    if by == 0 {
        return Vec::new();
    }
    let mut above: Option<Vec<u64>> = None;
    for block in &mut paper.body {
        if let Block::Heading { level, count, .. } = block {
            *level = level.saturating_sub(by);
            if count.len() > by {
                let own: Vec<u64> = count.drain(..by).collect();
                if *above.get_or_insert_with(|| own.clone()) != own {
                    above = Some(Vec::new());
                }
            }
        }
    }
    everywhere(paper, &mut |line| {
        for inline in line {
            if let Inline::Ref(Ref {
                target: RefTarget::Heading { level } | RefTarget::Appendix { level },
                ..
            }) = inline
            {
                *level = level.saturating_sub(by).max(1);
            }
        }
    });
    above.filter(|own| !own.contains(&0)).unwrap_or_default()
}

const WORDS: &[&str] = &[
    "section",
    "sections",
    "sec.",
    "secs.",
    "sect.",
    "sects.",
    "subsection",
    "subsections",
    "chapter",
    "chapters",
    "ch.",
    "chapitre",
    "capítulo",
    "глава",
    "главе",
    "abschnitt",
    "abschnitte",
    "abschnitten",
    "abschn.",
    "kapitel",
    "sección",
    "secciones",
    "seção",
    "seções",
    "sezione",
    "sezioni",
    "раздел",
    "разделе",
    "разделах",
    "paragraphe",
];

/// Section numbers typed in the text follow the number that the class prints.
fn link(paper: &mut ir::Paper, chapters: bool, above: &[u64]) {
    let mut places: HashMap<Vec<u64>, (usize, usize)> = HashMap::new();
    let mut twice = false;
    let mut in_appendix = false;
    for (at, block) in paper.body.iter().enumerate() {
        match block {
            Block::Heading {
                level,
                numbered: true,
                count,
                ..
            } if count.len() == *level && *level <= 3 => {
                let mut count = count.clone();
                if in_appendix {
                    count.insert(0, 0);
                } else {
                    count.splice(0..0, above.iter().copied());
                }
                twice |= places.insert(count, (at, *level)).is_some();
            }
            Block::AppendixStart => in_appendix = true,
            // Their numbers are typed as they are printed.
            Block::Series(_) => break,
            _ => {}
        }
    }
    if places.is_empty() || twice {
        return;
    }
    let mut signs = true;
    everywhere(paper, &mut |line| {
        for inline in line {
            if let Inline::Text(t) = inline {
                signs &= own_signs(t, &|count| places.contains_key(count));
            }
        }
    });
    let mut used: HashMap<usize, String> = HashMap::new();
    for (at, block) in paper.body.iter().enumerate() {
        if let Block::Heading {
            label: Some(label), ..
        } = block
        {
            used.insert(at, label.clone());
        }
    }
    let labels = used.clone();
    let mut named = |count: &[u64]| -> Option<Inline> {
        let (at, level) = *places.get(count)?;
        let label = used.entry(at).or_insert_with(|| {
            let (kind, count) = match count {
                [0, rest @ ..] => ("app", rest),
                _ => ("sec", count),
            };
            let numbers: Vec<String> = count.iter().map(u64::to_string).collect();
            format!("{kind}-{}", numbers.join("-"))
        });
        let target = match count {
            [0, ..] => RefTarget::Appendix { level },
            _ => RefTarget::Heading { level },
        };
        Some(Inline::Ref(Ref {
            label: label.clone(),
            target,
            supplement: Vec::new(),
            custom: false,
            page: false,
            part: false,
        }))
    };
    visit_named(paper, signs, chapters, &mut named);
    for (at, label) in used {
        if let (Block::Heading { label: own, .. }, false) =
            (&mut paper.body[at], labels.contains_key(&at))
        {
            *own = Some(label);
        }
    }
}

/// Puts what `named` gives for them in the place of typed section numbers.
fn visit_named(
    paper: &mut ir::Paper,
    signs: bool,
    chapters: bool,
    named: &mut dyn FnMut(&[u64]) -> Option<Inline>,
) {
    everywhere(paper, &mut |line| {
        let mut out: Inlines = Vec::with_capacity(line.len());
        for i in 0..line.len() {
            let Inline::Text(t) = &line[i] else {
                out.push(line[i].clone());
                continue;
            };
            // `[5], Section 2` and `Section 2 of [5]` are about another work.
            let after_cite = i > 0 && matches!(line[i - 1], Inline::Cite(_));
            let before_cite = matches!(line.get(i + 1), Some(Inline::Cite(_)));
            out.extend(named_in(
                t,
                [after_cite, before_cite],
                signs,
                chapters,
                named,
            ));
        }
        *line = out;
    });
}

/// What a word like `Section` leads to.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Section,
    Appendix,
    /// `§ 2`, which may be the law.
    Sign,
}

/// `Kant 1781, Section `, `Smith's Section ` and `ISO 9001, Table `: the
/// number behind that belongs to the other work.
pub fn in_other_work(text: &str) -> bool {
    let mut words = text.split_whitespace().rev();
    words.next();
    let before = words.next().unwrap_or_default();
    let digits = before
        .trim_end_matches([',', ')', ']'])
        .trim_end_matches(|c: char| c.is_ascii_lowercase());
    let year =
        before.ends_with(',') && digits.bytes().rev().take_while(u8::is_ascii_digit).count() >= 4;
    let whose = ["their", "his", "her", "ihrem", "ihrer", "leur"];
    year || before.ends_with("'s")
        || before.ends_with("’s")
        || whose.contains(&before.to_lowercase().as_str())
}

/// `[5]. Table 1 lists` speaks of another table than `[5], Table 1`.
pub fn new_sentence(text: &str) -> bool {
    text.trim_start_matches([')', ' '])
        .starts_with(['.', '?', '!'])
}

/// Cuts `Sections 2 and 3.1` at its numbers.
fn named_in(
    text: &str,
    [after_cite, before_cite]: [bool; 2],
    signs: bool,
    chapters: bool,
    named: &mut dyn FnMut(&[u64]) -> Option<Inline>,
) -> Inlines {
    let mut out: Inlines = Vec::new();
    // Where the text begins that is not in `out` yet.
    let mut done = 0;
    let mut from = 0;
    while let Some((start, kind)) = next_number(&text[from..]) {
        let mut start = from + start;
        let Some((mut len, mut count)) = number(&text[start..], kind) else {
            from = start + 1;
            continue;
        };
        let word = text[..start].split_whitespace().next_back();
        let chapter = !chapters && word.is_some_and(is_chapter);
        let foreign = chapter
            || in_other_work(&text[..start])
            || (after_cite && start < 16 && !new_sentence(text))
            || kind == Kind::Sign && !signs
            || {
                let rest = text[start + len..].trim_start();
                let other = ["of ", "in ", "von ", "de ", "der ", "des "]
                    .iter()
                    .find_map(|w| rest.strip_prefix(w));
                other.is_some_and(|r| {
                    !["this", "the present", "the paper", "our"]
                        .iter()
                        .any(|w| r.starts_with(w))
                }) || (before_cite && rest.chars().count() < 4)
            };
        from = start + len;
        if foreign {
            continue;
        }
        while let Some(place) = named(&count) {
            out.push(Inline::Text(text[done..start].to_string()));
            out.push(place);
            done = start + len;
            from = done;
            let Some((gap, more, next)) = another(&text[done..], kind) else {
                break;
            };
            (start, len, count) = (done + gap, more, next);
        }
    }
    if done < text.len() {
        out.push(Inline::Text(text[done..].to_string()));
    }
    out
}

/// The number that `text` begins with, and its length.
fn number(text: &str, kind: Kind) -> Option<(usize, Vec<u64>)> {
    let len = text
        .find(|c: char| !c.is_ascii_digit() && !c.is_ascii_uppercase() && !matches!(c, '.' | '-'))
        .unwrap_or(text.len());
    let typed = text[..len].trim_end_matches(['.', '-']);
    // `2a`, `2-fold` and `2(b)` are something else.
    let next = text[typed.len()..].chars().next();
    if next.is_some_and(|c| c.is_alphanumeric() || matches!(c, '-' | '(' | '/' | '%')) {
        return None;
    }
    let first = typed.chars().next()?;
    let count = match kind {
        Kind::Appendix if first.is_ascii_uppercase() => {
            let rest = typed[1..].trim_start_matches(['.', '-']);
            let rest: Option<Vec<u64>> = rest
                .split('.')
                .filter(|n| !n.is_empty())
                .map(|n| n.parse().ok())
                .collect();
            let mut count = vec![0, u64::from(first) - 64];
            count.extend(rest?);
            count
        }
        Kind::Appendix => return None,
        _ if first.is_ascii_digit() => {
            let count: Option<Vec<u64>> = typed.split('.').map(|n| n.parse().ok()).collect();
            count?
        }
        _ if "IVX".contains(first) => count_of(&typed.replace('-', ".")),
        _ => return None,
    };
    (!count.is_empty()).then_some((typed.len(), count))
}

/// The first number behind a word for a section.
fn next_number(text: &str) -> Option<(usize, Kind)> {
    for (at, c) in text.char_indices() {
        let digit = c.is_ascii_digit();
        if !digit && !c.is_ascii_uppercase() {
            continue;
        }
        let before = &text[..at];
        let bare = before.trim_end_matches([' ', '\u{a0}', '\u{202f}']);
        let own = bare
            .rsplit(|c: char| c.is_whitespace() || matches!(c, '(' | '[' | '—' | '–' | '\u{a0}'))
            .next()
            .unwrap_or_default();
        let word = own.to_lowercase();
        if digit && word.ends_with('§') {
            return Some((at, Kind::Sign));
        }
        if bare.len() == before.len() {
            continue;
        }
        // `in this section I show`
        let roman = "IVX".contains(c) && own.starts_with(char::is_uppercase);
        if (digit || roman) && WORDS.contains(&word.as_str()) {
            return Some((at, Kind::Section));
        }
        if !digit && APPENDIX.iter().any(|w| word.starts_with(w)) {
            return Some((at, Kind::Appendix));
        }
    }
    None
}

/// Whether all `§ 2` in the text are sections of this paper, not of a law.
fn own_signs(text: &str, named: &dyn Fn(&[u64]) -> bool) -> bool {
    text.match_indices('§').all(|(at, sign)| {
        let rest = text[at + sign.len()..].trim_start_matches(['§', ' ', '\u{a0}', '\u{202f}']);
        // "Guidelines of a district, § 4", "BGB § 2": a place in another work.
        let before = text[..at].trim_end();
        let word = before.split_whitespace().next_back().unwrap_or_default();
        let law = word.chars().filter(|c| c.is_uppercase()).count() > 1;
        let work = before
            .strip_suffix(',')
            .is_some_and(|b| !b.ends_with(|c: char| c.is_ascii_digit() || c == ')'));
        if law || work {
            return false;
        }
        match number(rest, Kind::Sign) {
            Some((len, count)) => {
                let word = rest[len..].trim_start().chars().next();
                let mut after = &rest[len..];
                while let Some((gap, len, count)) = another(after, Kind::Sign) {
                    if !named(&count) {
                        return false;
                    }
                    after = &after[gap + len..];
                }
                named(&count) && !word.is_some_and(char::is_uppercase)
            }
            None => rest.is_empty(),
        }
    })
}

/// A further number behind `, ` or ` and `.
/// The same for the numbers of other things.
pub fn next_in_list(text: &str) -> Option<(usize, usize, Vec<u64>)> {
    another(text, Kind::Section)
}

fn another(text: &str, kind: Kind) -> Option<(usize, usize, Vec<u64>)> {
    const BETWEEN: &[&str] = &[
        ", and ", " and ", " und ", " y ", " et ", " e ", " и ", ", ", "–", " to ", " bis ",
        " or ", " oder ", " & ",
    ];
    let gap = BETWEEN.iter().find(|w| text.starts_with(**w))?.len();
    let (len, count) = number(&text[gap..], kind)?;
    // `in Section 2, 30 samples` goes on with something else.
    let rest = &text[gap + len..];
    let list = rest.is_empty()
        || rest.starts_with(['.', ',', ';', ')', ':', '–'])
        || text.starts_with(" and ") && !rest.starts_with(" of");
    list.then_some((gap, len, count))
}
