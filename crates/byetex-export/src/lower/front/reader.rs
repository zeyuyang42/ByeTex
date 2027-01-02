//! Turns a title page whose pieces have their roles into the front matter:
//! which address belongs to whom, which note to which mark.

use std::ops::Range;

use super::block;
use super::data;
use super::guard;
use super::judge;
use super::kinds;
use super::layout::{Layout, Spot};
use super::page::{self, contact, lead, line_mails, Item, What};
use super::people::{self, People};
use super::proof;
use super::signs;
use super::tags::{self, Tag};
use super::text::{self, fold, plain, squeeze, tokens};
use super::words::{self, Lead};
use crate::ir::{self, Block, Inline, Inlines};

/// What we already know about the paper.
#[derive(Default)]
pub struct Known {
    /// What the template was told as the date.
    pub date: String,
    /// From `set document`.
    pub title: String,
    pub authors: Vec<String>,
    /// From the template.
    pub told: Vec<String>,
    /// The page says that it hides the authors.
    pub anonymous: bool,
    /// The first heading is the title.
    pub heading_title: Option<usize>,
    /// A template call gave the title, so it names a subtitle too.
    pub template: bool,
    /// A section follows, so the text above it is not the paper's own.
    pub closed: bool,
    /// Size of ordinary text.
    pub usual: f64,
    /// The paper is not in English.
    pub foreign: bool,
}

/// What the page says.
pub struct Reading {
    pub tags: Vec<Tag>,
    /// Where the paper's running text begins; nothing below is part of the
    /// title page.
    pub start: usize,
    /// The author block can be read in two ways.
    pub doubt: bool,
    /// The title in the language of a second abstract.
    pub other_title: Inlines,
    /// The marks behind each name; what they lead to may stand below the text.
    pub marks: Vec<Vec<String>>,
}

/// Gives every line its place on paper.
/// `text` is a paragraph that is part of the paper's text for certain.
pub fn locate(items: &mut [Item], layout: &Layout, text: Option<&str>) {
    // Most of a short paper may be its title page.
    let own = text.and_then(|t| layout.spot(t, &mut 0));
    let own = own.map_or(layout.usual, |s| s.size);
    let mut cursor = 0;
    for item in items.iter_mut() {
        item.flush = !item.centered && item.cell.is_none();
        let What::Line(line) = &mut item.what else {
            continue;
        };
        let Some(spot) = layout.spot(&plain(&line.body), &mut cursor) else {
            continue;
        };
        line.size = spot.size;
        line.bold |= spot.bold;
        let count = tokens(&plain(&line.body)).len();
        item.set_off = count >= 12
            && (spot.size < layout.usual * 0.98
                || spot.italic
                || line.bold
                || layout.is_inset(&spot));
        item.flush &=
            (spot.size - own).abs() < 0.05 && !spot.italic && !line.bold && !layout.is_inset(&spot);
        item.spot = Some(spot);
    }
    let first = items.first().map(|i| i.boxes.clone()).unwrap_or_default();
    for item in items {
        item.set_off |= item.boxes.iter().any(|b| !first.contains(b));
        item.flush &= !item.set_off;
    }
}

/// Puts a word and the text beside it on one line, and drops what the page
/// says twice, such as the title over the text.
pub fn tidy(items: &mut Vec<Item>) {
    signs::between(items);
    broken_places(items);
    behind_codes(items);
    helped(items);
    signing(items);
    letterheads(items);
    with_years(items);
    roles_below(items);
    two_by_slash(items);
    with_ids(items);
    then_house(items);
    in_columns(items);
    with_their_houses(items);
    bold_name(items);
    slashed(items);
    page::late_marks(items);
    page::signatures(items);
    // `= The title #footnote[…]`: a note behind a heading is its own.
    let mut at = 1;
    while at < items.len() {
        let note = |l: &page::Line| {
            let notes = l.body.iter().any(|i| matches!(i, Inline::Footnote { .. }));
            notes && plain(&l.body).trim().is_empty()
        };
        let heading = items[at - 1].line().is_some_and(|l| l.heading.is_some());
        if heading && items[at].line().is_some_and(note) {
            if let What::Line(note) = items.remove(at).what {
                if let What::Line(line) = &mut items[at - 1].what {
                    line.body.extend(note.body);
                }
            }
            continue;
        }
        at += 1;
    }
    let mut at = 0;
    while at + 1 < items.len() {
        let (a, b) = (&items[at], &items[at + 1]);
        let beside = match (&a.spot, &b.spot) {
            (Some(p), Some(q)) => p.page == q.page && (p.y.start - q.y.start).abs() < 2.0,
            _ => false,
        };
        let word = a.text();
        let named = words::head(&word).is_some()
            || words::lead(&word).is_some()
            || tokens(&word).len() <= 2 && word.ends_with(':')
            // `Data | https://…`
            || tokens(&word).len() == 1 && word.chars().all(char::is_alphabetic) && {
                let text = b.text();
                let person = words::is_place(&text) || words::is_post(&text);
                !person && !words::is_country(&text) && !text.contains('@')
            };
        let alone = at == 0 || items[at - 1].cell != a.cell;
        if beside && named && alone && a.cell.is_some() && a.cell != b.cell && b.cell.is_some() {
            if let (What::Line(head), What::Line(line)) = (&a.what, &b.what) {
                let mut body = head.body.clone();
                if !word.ends_with([':', '.']) {
                    body.push(Inline::Text(":".into()));
                }
                body.push(Inline::Text(" ".into()));
                body.extend(line.body.clone());
                let line = page::Line {
                    body,
                    ..line.clone()
                };
                items[at + 1].what = What::Line(line);
                items.remove(at);
                continue;
            }
        }
        at += 1;
    }
    // `Received` over its date, `How to cite` over what to cite.
    let mut at = 0;
    while at + 1 < items.len() {
        let (a, b) = (&items[at], &items[at + 1]);
        let (word, text) = (a.text(), b.text());
        let near = a.par == b.par || a.cell.is_some() && a.cell == b.cell || a.par + 1 == b.par;
        let stage = words::history(&format!("{word} {text}")).is_some() && words::is_stage(&word);
        // `Lecturer` below a name
        let post = words::is_post(&word) && !word.trim_end().ends_with(':');
        if near && (stage || words::is_about_text(&word) && !post) {
            if let (What::Line(head), What::Line(line)) = (&a.what, &b.what) {
                if line.size > head.size + 0.5 {
                    // `Original article` over the title.
                    at += 1;
                    continue;
                }
                let mut body = text::trim(text::unstyled(head.body.clone()), &[':', '：']);
                body.push(Inline::Text(": ".into()));
                body.extend(line.body.clone());
                // All that is said about it.
                let mut last = at + 1;
                while !stage
                    && items.get(last + 1).is_some_and(|n| {
                        n.par == items[at + 1].par && (n.line().map(|l| l.bold)) == Some(line.bold)
                    })
                {
                    last += 1;
                    if let Some(more) = items[last].line() {
                        body.push(Inline::Text(" ".into()));
                        body.extend(more.body.clone());
                    }
                }
                let line = page::Line {
                    body,
                    ..line.clone()
                };
                items[at + 1].what = What::Line(line);
                items.drain(at + 2..=last);
                items.remove(at);
                continue;
            }
        }
        at += 1;
    }
    // `–` in the cell of an address that somebody does not have.
    let empty = |i: &Item| {
        i.line().is_some() && i.cell.is_some() && i.text().chars().all(|c| "–—-/ ".contains(c))
    };
    for at in 1..items.len() {
        let dash = empty(&items[at]) && !items[at].text().trim().is_empty();
        if dash && items[at - 1].cell == items[at].cell {
            items[at - 1].homeless = words::is_name(&items[at - 1].text());
        }
    }
    items.retain(|i| !empty(i));
    let texts: Vec<String> = items.iter().map(|i| fold_words(&i.text())).collect();
    let size = |i: &Item| i.line().map_or(0.0, |l| l.size);
    // Two people may work at the same place.
    let apart = |a: &Item, b: &Item| {
        let beside =
            a.spot.as_ref().zip(b.spot.as_ref()).is_some_and(|(p, q)| {
                p.page == q.page && (p.x.end < q.x.start || q.x.end < p.x.start)
            });
        beside || a.cell.is_some() && b.cell.is_some() && a.cell != b.cell
    };
    // The name over an address says whose it is.
    let owns = |at: usize| {
        let next = items.get(at + 1).filter(|n| n.cell == items[at].cell);
        items[at].cell.is_some()
            && words::is_name(&items[at].text())
            && next.is_some_and(|n| words::is_place(&n.text()) || n.text().contains('@'))
    };
    // The same place under two names.
    let lodges = |at: usize, o: usize| {
        let named = |i: &Item| {
            let text = i.text();
            words::is_name(&text) && text.trim().contains(' ') || text.contains('@')
        };
        // `Suharto`, larger than what stands below
        let over = |i: usize| size(&items[i]) > size(&items[at]) + 0.5;
        for up in 1..=at.min(o).min(6) {
            let (a, b) = (&items[at - up], &items[o - up]);
            if texts[at - up] != texts[o - up] {
                return (named(a) || over(at - up)) && (named(b) || over(o - up));
            }
        }
        false
    };
    let again = |at: usize| {
        texts[at].chars().count() >= 12
            && !owns(at)
            && !(words::is_place(&items[at].text()) && words::lead(&items[at].text()).is_none())
            && (0..items.len()).any(|o| {
                let more = size(&items[o]) - size(&items[at]);
                o != at
                    && !apart(&items[o], &items[at])
                    && !(more.abs() < 0.05 && lodges(at, o))
                    && texts[o] == texts[at]
                    && (more > 0.05 || more > -0.05 && o < at)
            })
    };
    let mut twice: Vec<bool> = (0..items.len()).map(again).collect();
    if let Some(at) = title_again(items, &texts) {
        twice[at] = true;
        items[at + 1].begins = true;
    }
    let mut twice = twice.into_iter();
    items.retain(|_| !twice.next().unwrap_or(false));
    memo(items);
}

/// Manuscripts say their title once more on the page where the text begins,
/// some of them only the first half: `Letters Never Sent` for `Letters Never
/// Sent: Drafts of a Teacher`.
fn title_again(items: &[Item], texts: &[String]) -> Option<usize> {
    let kind = |i: &Item| i.line().and_then(lead).map(|(what, _)| what);
    let headed = |i: &Item| matches!(kind(i), Some(Lead::Abstract | Lead::Keywords));
    let first = items.iter().position(headed)?;
    let last = items.iter().rposition(headed)?;
    let size = |i: &Item| i.line().map_or(0.0, |l| l.size);
    let title = |o: usize, at: usize| {
        let (above, line) = (items[o].text(), &texts[at]);
        let half = above.split([':', '–', '—', '.', '?']).next();
        let half = half.map(fold_words).filter(|h| h.chars().count() >= 8);
        (texts[o] == *line || half.as_ref() == Some(line))
            && size(&items[at]) <= size(&items[o]) + 0.1
    };
    (last + 1..items.len().saturating_sub(1)).find(|&at| {
        let stands = items[at]
            .line()
            .is_some_and(|l| l.bold || l.heading.is_some());
        let set = stands || items[at].centered;
        let text = |i: &Item| {
            i.from_body && i.line().is_some_and(|l| l.heading.is_none()) && {
                let line = i.text();
                text::count(&line) >= 12 && !line.contains('@')
            }
        };
        set && texts[at].chars().count() >= 8
            && (0..first).any(|o| title(o, at))
            && text(&items[at + 1])
    })
}

/// `Max Bee Institute \\ for the Study of Speech`: one house on two lines,
/// where the second goes on with a small word or the first ends in one.
fn broken_places(items: &mut Vec<Item>) {
    const OF: &[&str] = &[
        "for", "of", "de", "du", "des", "di", "del", "della", "dell’", "delle", "degli", "dei",
        "do", "da", "dos", "das", "für", "der", "zur", "zu", "van", "voor", "för", "för", "til",
        "pour", "para", "per", "pro", "im", "am", "an", "in", "at", "the", "on", "la", "las",
        "los", "el", "nad", "na", "w", "ds", "dla", "для", "по",
    ];
    const AND: &[&str] = &[
        "and", "&", "und", "et", "y", "e", "og", "och", "en", "i", "a", "и",
    ];
    let mut at = 1;
    while at < items.len() {
        let (a, b) = (&items[at - 1], &items[at]);
        let near = a.par == b.par && a.cell == b.cell && a.boxes == b.boxes;
        let (Some(above), Some(line)) = (a.line(), b.line()) else {
            at += 1;
            continue;
        };
        let like = (above.size - line.size).abs() < 0.3
            && above.bold == line.bold
            && above.heading.is_none()
            && line.heading.is_none();
        let (one, two) = (a.text(), b.text());
        let short = text::count(&one) <= 9 && text::count(&two) <= 9;
        let free = |t: &str| !t.contains(['@', ':', ';']) && !words::is_talk(t);
        let ends = one.trim_end().ends_with([',', '.']);
        let first = two.split_whitespace().next().unwrap_or_default();
        let last = one.split_whitespace().last().unwrap_or_default();
        let small = |w: &str, list: &[&str]| w == w.to_lowercase() && list.contains(&w);
        let name = |t: &str| words::is_name(t) && t.trim().contains(' ') && !words::is_unit(t);
        let whole = format!("{one} {two}");
        let house = |t: &str| words::is_place(t) || words::is_unit(t) || words::is_house(t);
        // Whoever stands first in his block is a person.
        let opens = at < 2 || items[at - 2].par != a.par || items[at - 2].cell != a.cell;
        let person = name(&one) || opens && !house(&one);
        let goes_on = !ends
            && (small(first, OF)
                && !person
                && (house(&one) || house(&whole) || !one.contains(' '))
                || small(first, AND) && house(&one) && !name(two[first.len()..].trim())
                || (small(last, OF) || small(last, AND)) && house(&whole) && !name(&two));
        if near && like && short && free(&one) && free(&two) && goes_on {
            let more = line.body.clone();
            if let What::Line(line) = &mut items[at - 1].what {
                line.body.push(Inline::Text(" ".into()));
                line.body.extend(more);
            }
            items.remove(at);
            continue;
        }
        at += 1;
    }
}

/// Puts a title that shares its line with the names on a line of its own.
fn cut_title(front: &ir::Front, items: &mut Vec<Item>) {
    let wanted = fold_words(&text::plain_no_marks(&front.title));
    if wanted.is_empty() {
        return;
    }
    let Some(at) = items.iter().position(|i| {
        let have = fold_words(&i.text());
        have.starts_with(&wanted) && have != wanted
    }) else {
        return;
    };
    let What::Line(line) = &mut items[at].what else {
        return;
    };
    let all = plain(&line.body);
    let end = all
        .char_indices()
        .map(|(i, c)| i + c.len_utf8())
        .find(|&i| fold_words(&all[..i]) == wanted);
    // Names or an address follow; else it is a longer title.
    let Some(end) = end.filter(|&i| {
        let rest = squeeze(&all[i..]);
        let person = people::persons(&[Inline::Text(rest.clone())]);
        rest.contains('@')
            || person
                .first()
                .is_some_and(|p| words::is_name(&p.author.name))
    }) else {
        return;
    };
    let mut title = items[at].clone();
    if let What::Line(line) = &mut title.what {
        line.body = front.title.clone();
    }
    if let What::Line(line) = &mut items[at].what {
        text::trim_start(&mut line.body, &[]);
        page::cut_start(&mut line.body, end - (all.len() - all.trim_start().len()));
        text::trim_start(&mut line.body, &[',', ';', '·', '|']);
    }
    items.insert(at, title);
}

/// `†` in one cell and `These authors contributed equally` in the next.
fn beside_marks(items: &mut Vec<Item>) {
    let mut at = 0;
    while at + 1 < items.len() {
        let (a, b) = (&items[at], &items[at + 1]);
        let mark = squeeze(&a.text());
        let alone = at == 0 || items[at - 1].cell != a.cell;
        let row = match (&a.spot, &b.spot) {
            (Some(a), Some(b)) => a.page == b.page && a.y.start < b.y.end && b.y.start < a.y.end,
            _ => true,
        };
        let next = matches!((a.cell, b.cell), (Some(a), Some(b)) if a + 1 == b);
        if let (true, What::Line(line)) = (
            next && alone && row && people::is_symbol(&mark) && mark.chars().count() <= 3,
            &b.what,
        ) {
            let mut line = line.clone();
            line.body.insert(0, Inline::Super(vec![Inline::Text(mark)]));
            items[at + 1].what = What::Line(line);
            items.remove(at);
        }
        at += 1;
    }
}

/// `(1)` or `[a]` behind a name and before a place are marks, as if they
/// were raised.
fn raise_marks(items: &mut [Item]) {
    let end = items
        .iter()
        .position(|i| i.line().is_some_and(|l| lead(l).is_some()));
    let end = end.unwrap_or(items.len()).min(60);
    let mut behind = Vec::new();
    let mut before = Vec::new();
    // `(*) North College` may stand below the abstract.
    let last = items.len().min(60);
    for (i, item) in items[..last].iter().enumerate() {
        let text = item.text();
        if i >= end && !text.starts_with("(*") {
            continue;
        }
        let mut leads = false;
        for (at, len, marks) in brackets(&text) {
            let above = text[..at].trim_end().chars().last();
            let next = text[at + len..].trim_start().chars().next();
            let letter = |c: Option<char>| c.is_some_and(|c| c.is_alphabetic() || c == '.');
            // `(1) North College   (2) South College`
            leads |= above.is_none();
            let to = if leads && letter(next) {
                &mut before
            } else if letter(above) {
                &mut behind
            } else {
                continue;
            };
            to.extend(marks);
        }
    }
    // Everything that stands behind a name leads somewhere.
    if behind.is_empty() || !behind.iter().all(|m| before.contains(m)) {
        return;
    }
    for (i, item) in items[..last].iter_mut().enumerate() {
        if i >= end && !item.text().starts_with("(*") {
            continue;
        }
        if let What::Line(line) = &mut item.what {
            line.body = raised(std::mem::take(&mut line.body));
        }
    }
}

/// `†` and `‡` behind names, and below them two places: numbers say the same,
/// and nobody takes them for a remark.
fn number_marks(items: &mut [Item]) {
    let end = items
        .iter()
        .position(|i| i.line().is_some_and(|l| lead(l).is_some()));
    let end = end.unwrap_or(items.len()).min(60);
    let sign = |c: char| people::is_symbol_char(c) && !matches!(c, '#' | '✉' | '●' | '○');
    let mut behind: Vec<char> = Vec::new();
    let mut before: Vec<(char, String)> = Vec::new();
    for item in &items[..end] {
        let text = item.line().map(|l| plain(&l.body)).unwrap_or_default();
        let text = text.trim();
        if text.starts_with(sign) {
            let mut mark = None;
            for part in text.split_inclusive(sign) {
                let last = part.chars().last().filter(|c| sign(*c));
                let said = part.trim_end_matches(sign);
                if let (Some(m), false) = (mark, said.trim().is_empty()) {
                    before.push((m, squeeze(said)));
                }
                mark = last;
            }
            if let Some((_, rest)) = before.last_mut() {
                *rest = rest.trim_matches([' ', ';', ',']).to_string();
            }
            continue;
        }
        let chars: Vec<char> = text.chars().collect();
        for (at, c) in chars.iter().enumerate().skip(1).filter(|(_, c)| sign(**c)) {
            let own = chars[..at].iter().rev().find(|c| !sign(**c) && **c != ',');
            if own.is_some_and(|c| c.is_alphabetic() || *c == '.') {
                behind.push(*c);
            }
        }
        // The page counts already.
        let numbered = |p: &people::Person| p.marks.iter().any(|m| !people::is_symbol(m));
        // `3 May 2026`
        if text.starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        if item
            .line()
            .is_some_and(|l| people::persons(&l.body).iter().any(numbered))
        {
            return;
        }
    }
    let trimmed = |said: &String| said.trim_matches([' ', ';', ',']).to_string();
    let sure = before
        .iter()
        .any(|(_, said)| words::is_lodging(&trimmed(said)));
    let lodging = |said: &String| {
        let said = trimmed(said);
        words::is_lodging(&said) || sure && words::is_one_name(&said)
    };
    let mut marks: Vec<char> = Vec::new();
    for (mark, said) in &before {
        if lodging(said) && behind.contains(mark) && !marks.contains(mark) {
            marks.push(*mark);
        }
    }
    let twice = |m: &char| before.iter().filter(|(b, _)| b == m).count() > 1;
    // `Ann Bee†, Cid Dee†` and `† Red Kite`
    let common = before.len() == 1 && behind.len() > 1 && behind.iter().all(|m| marks.contains(m));
    // `Ann Bee†` and `† Fraud Desk, Oslo, Norway`
    let only = before.len() == 1
        && behind.len() == 1
        && before.iter().all(|(_, said)| {
            words::is_place(said) || words::is_firm(said) || tags::ends_in_country(said)
        });
    if marks.len() < 2 && !(common || only && marks == behind) || marks.iter().any(twice) {
        return;
    }
    let number = |c: char| marks.iter().position(|m| *m == c).map(|at| at + 1);
    for item in &mut items[..end] {
        if let What::Line(line) = &mut item.what {
            line.body = numbered(std::mem::take(&mut line.body), &number);
        }
    }
}

fn numbered(body: Inlines, number: &dyn Fn(char) -> Option<usize>) -> Inlines {
    let mut out = Inlines::new();
    for inline in body {
        match inline {
            Inline::Text(t) => {
                let mut text = String::new();
                for c in t.chars() {
                    let Some(n) = number(c) else {
                        text.push(c);
                        continue;
                    };
                    if !text.is_empty() {
                        out.push(Inline::Text(std::mem::take(&mut text)));
                    }
                    out.push(Inline::Super(vec![Inline::Text(n.to_string())]));
                }
                if !text.is_empty() {
                    out.push(Inline::Text(text));
                }
            }
            Inline::Super(b) => {
                // A line in italics has its marks in italics too.
                let b = text::unstyled(b);
                let sign = |c: char| number(c).map_or(c.to_string(), |n| n.to_string());
                let text = |i: &Inline| matches!(i, Inline::Text(_));
                let b = if b.iter().all(text) && b.iter().any(|_| true) {
                    let whole: Vec<String> = plain(&b).chars().map(sign).collect();
                    let comma = plain(&b).chars().filter(|c| number(*c).is_some()).count() > 1
                        && !plain(&b).contains(',');
                    let gap = if comma { "," } else { "" };
                    vec![Inline::Text(whole.join(gap))]
                } else {
                    b
                };
                out.push(Inline::Super(b));
            }
            Inline::Strong(b) => out.push(Inline::Strong(numbered(b, number))),
            Inline::Emph(b) => out.push(Inline::Emph(numbered(b, number))),
            Inline::SmallCaps(b) => out.push(Inline::SmallCaps(numbered(b, number))),
            other => out.push(other),
        }
    }
    out
}

/// Where `(1, 2)` stands in the text, and what is in it.
fn brackets(text: &str) -> Vec<(usize, usize, Vec<String>)> {
    let mut out = Vec::new();
    for (at, open) in text.match_indices(['(', '[']) {
        let close = if open == "(" { ')' } else { ']' };
        let Some(len) = text[at..].find(close).filter(|&len| len <= 14) else {
            continue;
        };
        let marks: Vec<String> = text[at + 1..at + len]
            .split([',', ' '])
            .filter(|m| !m.is_empty())
            .map(str::to_string)
            .collect();
        let mark = |m: &String| {
            m.len() <= 2 && m.chars().all(|c| c.is_ascii_digit())
                || m.len() == 1 && m.chars().all(|c| c.is_ascii_lowercase())
                || m.len() <= 4 && m.chars().all(|c| matches!(c, '*' | '∗' | '†' | '‡'))
        };
        // `Vol. 14(2), 2025`
        let issue = text[..at].ends_with(|c: char| c.is_ascii_digit());
        if !issue && !marks.is_empty() && marks.iter().all(mark) {
            out.push((at, len + 1, marks));
        }
    }
    // `Ann Bee¹`, `Ann Bee¹²`
    let sign = |c: char| people::small_digit(c);
    let mut from = 0;
    while let Some(at) = text[from..].find(|c| sign(c).is_some()).map(|at| from + at) {
        let run = text[at..].char_indices();
        let len = run
            .take_while(|(_, c)| sign(*c).is_some() || *c == ',')
            .filter(|(_, c)| *c != ',')
            .last()
            .map_or(0, |(n, c)| n + c.len_utf8());
        let marks = text[at..at + len].chars().filter_map(sign);
        out.push((at, len, marks.map(String::from).collect()));
        from = at + len;
    }
    out.sort();
    out
}

fn raised(body: Inlines) -> Inlines {
    let mut out = Inlines::new();
    for inline in body {
        match inline {
            Inline::Text(t) => {
                let mut from = 0;
                for (at, len, marks) in brackets(&t) {
                    // One space goes with the mark.
                    let text = t[from..at].trim_end_matches(' ');
                    if !text.is_empty() {
                        out.push(Inline::Text(text.to_string()));
                    }
                    out.push(Inline::Super(vec![Inline::Text(marks.join(","))]));
                    from = at + len;
                }
                if from < t.len() {
                    out.push(Inline::Text(t[from..].to_string()));
                }
            }
            Inline::Strong(b) => out.push(Inline::Strong(raised(b))),
            Inline::Emph(b) => out.push(Inline::Emph(raised(b))),
            other => out.push(other),
        }
    }
    out
}

/// A template may name only the English title and abstract in words that we
/// know. If the page prints others above them, in larger type, those are the
/// paper's own, and the page tells the rest.
fn in_order(front: &mut ir::Front, items: &[Item]) {
    let heads: Vec<usize> = (0..items.len()).filter(|&i| opens(&items[i])).collect();
    let wanted = fold_words(&text::plain_no_marks(&front.title));
    let line = |i: usize| items.get(i).and_then(Item::line);
    let own = |i: usize| line(i).map(|l| fold_words(&text::plain_no_marks(&l.body)));
    let Some(at) = (1..items.len()).find(|&i| own(i).as_deref() == Some(wanted.as_str())) else {
        return;
    };
    let (Some(above), Some(here)) = (line(at - 1), line(at)) else {
        return;
    };
    let text = plain(&above.body);
    let language = words::language(&text::plain_no_marks(&front.title));
    let fits = heads.len() > 1
        && above.size > here.size * 1.1
        && text::count(&text) >= 2
        && !words::is_kind_of_text(&text)
        && !words::is_place(&text)
        && language.is_some()
        && words::language(&text) != language;
    let first = heads.first().map(|&h| {
        let mut words = line(h).and_then(lead).map(|(_, rest)| text::words(&rest));
        if words.as_ref().is_none_or(Vec::is_empty) {
            words = line(h + 1).map(|l| text::words(&l.body));
        }
        words.unwrap_or_default()
    });
    let given: Vec<Vec<String>> = front.abstract_.iter().map(text::block_words).collect();
    let later = first.is_some_and(|w| super::coverage(&w, &given) * 2 < w.len());
    if !fits || !later {
        return;
    }
    front.title.clear();
    front.abstract_.clear();
    front.keywords.clear();
}

/// Reads the page into `front`; marks the items that it used. `linked` when
/// the template told for sure who works where.
pub fn read(front: &mut ir::Front, items: &mut Vec<Item>, known: &Known, linked: bool) -> Reading {
    cut_title(front, items);
    beside_marks(items);
    raise_marks(items);
    number_marks(items);
    in_order(front, items);
    let sure = known_title(front, items, known).or_else(|| labelled_title(front, items));
    if known.anonymous && front.authors.is_empty() {
        page::nobody(front, items);
    }
    let sure_title = sure.as_ref().is_some_and(|r| !r.is_empty());
    let mut looks = tags::looks(items, known);
    let mut tags = tags::read(items, &looks, known, sure.clone(), false);
    let untitled = sure.is_none() && front.title.is_empty() && !tags.contains(&Tag::Title);
    let above = (!tags.contains(&Tag::Names) || untitled) && front.authors.is_empty();
    if above {
        // Then they may stand over the title.
        tags = tags::read(items, &looks, known, sure.clone(), true);
    }
    // Whoever is named once helps to read what is said about him elsewhere.
    let named = names(items, &looks, &tags);
    if known.authors.is_empty() && known.told.is_empty() && !named.is_empty() {
        for (at, look) in looks.iter_mut().enumerate() {
            let text = fold_words(&look.text);
            look.known_names = tags[at] != Tag::Names && named.iter().any(|n| text.contains(n));
        }
        tags = tags::read(items, &looks, known, sure.clone(), above);
    }
    // One line far larger than all others is the title, whatever it says.
    if sure.is_none() && front.title.is_empty() && !tags.contains(&Tag::Title) {
        if let Some(at) = tags::by_far(items, &looks) {
            tags = tags::read(items, &looks, known, Some(at..at + 1), true);
        }
    }
    if front.authors.is_empty() && !known.anonymous {
        judge::read(items, &looks, known, sure.clone(), above, &mut tags);
    }
    let mut firm = false;
    for (tag, look) in tags.iter_mut().zip(&looks) {
        // `指導教授：張志強 博士`
        let helper = matches!(*tag, Tag::Place | Tag::Names | Tag::Note) && !look.mail;
        // (`Supervised by E. Fox` among the places is a remark on the author.)
        let labelled = look.text.contains([':', '：']);
        let about = || {
            (*tag != Tag::Place || labelled) && words::is_supervision(&look.text)
                || words::is_cover_line(&look.text)
        };
        if helper && !look.known_names && about() {
            *tag = Tag::Label;
        }
        // `Present address of Ann Bee: North College, Oslo` at the foot
        if *tag == Tag::Names && look.text.contains(':') && words::is_status(&look.text) {
            *tag = Tag::Note;
        }
        if *tag == Tag::Subtitle && words::is_kind_of_thesis(&tokens(&look.text)) {
            *tag = Tag::Label;
        }
        // `Training Company: Corp SE` and below it `Department: Sales`
        let unit = look.text.split_once(':').is_some_and(|(label, _)| {
            let label = tokens(label);
            label.len() == 1 && words::is_unit(&label[0])
        });
        let below = firm && unit && *tag == Tag::Place;
        if below || words::is_declaration(&look.text) && *tag != Tag::Title {
            *tag = Tag::Label;
        }
        firm = below || words::is_firm_label(&look.text);
        if *tag != Tag::Place {
            continue;
        }
        let quoted = look.text.trim().starts_with(['"', '“', '«', '„', '»', '”'])
            && look.text.trim().ends_with(['"', '“', '”', '»', '«']);
        // Neither the thesis nor a motto is where somebody works.
        if words::is_part_of_thesis(&look.text) {
            *tag = Tag::Note;
        } else if words::is_thesis(&look.text) || other_work(look) {
            *tag = Tag::Label;
        } else if quoted && !look.mail {
            *tag = Tag::Note;
        }
    }
    catalogue_card(&looks, &mut tags);
    named_like_a_subtitle(items, &looks, &mut tags);
    if proof::first(items, &looks, &mut tags, known) {
        looks = tags::looks(items, known);
    }
    proof::lines(items, &looks, &mut tags, known);
    if front.authors.is_empty() && !known.anonymous && !tags.contains(&Tag::Names) {
        only_names(items, &looks, &mut tags);
    }
    let certain = sure_title || !front.title.is_empty() || !front.authors.is_empty();
    if !tags::is_title_page(items, &looks, &tags, certain) {
        // The paper begins with its text.
        for (tag, item) in tags.iter_mut().zip(items.iter()) {
            if item.from_body {
                *tag = Tag::Body;
            }
        }
    }
    // What would be a summary is the text itself, if there is no other.
    let opening = |(tag, item): (&Tag, &Item)| {
        *tag == Tag::Abstract && item.from_body && item.line().is_some_and(|l| lead(l).is_none())
    };
    if !known.closed && !tags.contains(&Tag::Body) && front.abstract_.is_empty() {
        let first = tags.iter().zip(items.iter()).position(opening);
        let first = first.filter(|&i| !looks[i].summary);
        if let Some(first) = first.filter(|&i| !tags[..i].contains(&Tag::Abstract)) {
            for (tag, item) in tags[first..].iter_mut().zip(&items[first..]) {
                if item.from_body {
                    *tag = Tag::Body;
                }
            }
        }
    }
    let mut start = tags
        .iter()
        .position(|t| *t == Tag::Body)
        .unwrap_or(items.len());
    // The only names of the page, alone on a line below the abstract.
    let unsigned = front.authors.is_empty() && !known.anonymous && !tags.contains(&Tag::Names);
    let summary = tags[..start].iter().position(|t| *t == Tag::Abstract);
    if let Some(top) = summary.filter(|_| unsigned) {
        let end = (start..items.len()).find(|&i| items[i].line().is_some());
        for at in top + 1..end.map_or(start, |e| e + 1) {
            let (item, look) = (&items[at], &looks[at]);
            let small = item
                .line()
                .is_some_and(|l| l.size > 0.0 && l.size < known.usual - 0.3);
            // `Ann Bee, North College; Cid Dee, South College.`
            let bare = look.text.trim_end_matches(['.', ' ']);
            let who = look.names > 0.9 || look.place && people::byline(bare).is_some();
            let open = matches!(tags[at], Tag::Abstract | Tag::Body);
            if open && (item.centered || small) && who && !look.prose {
                tags[at] = if look.names > 0.9 {
                    Tag::Names
                } else {
                    Tag::Place
                };
                start = start.max(at + 1);
                let dot = bare.len() < look.text.len() && people::byline(&look.text).is_none();
                if let What::Line(line) = &mut items[at].what {
                    if dot && look.place {
                        text::trim_end(&mut line.body, &['.']);
                    }
                }
                break;
            }
        }
    }
    // The first line of a text without a heading, below all notes.
    while start > 1
        && looks[start - 1].ordinary
        && !looks[start - 1].old
        && matches!(
            tags[start - 1],
            Tag::Label | Tag::Note | Tag::Place | Tag::Names
        )
        && tags[..start - 1].contains(&Tag::Abstract)
    {
        start -= 1;
        tags[start] = Tag::Body;
    }
    // `Abstract: …` in small type, and the first words of the text below it.
    let head = |i: usize| {
        let rest = lead(items[i].line()?)
            .filter(|(what, _)| *what == Lead::Abstract)?
            .1;
        (tokens(&plain(&rest)).len() > 15).then_some(items[i].line()?.size)
    };
    let last = (0..start).rev().find(|&i| looks[i].lead.is_some());
    if let Some((last, size)) = last.and_then(|i| Some((i, head(i)?))) {
        let larger = |i: &usize| {
            let line = items[*i].line().filter(|_| items[*i].from_body);
            tags[*i] == Tag::Abstract
                && looks[*i].ordinary
                && size > 0.0
                && line.is_some_and(|l| l.size > size + 0.4)
        };
        let first = (last + 1..start).find(larger);
        let text = |t: &Tag| matches!(t, Tag::Abstract | Tag::Extra);
        if let Some(first) = first.filter(|&i| tags[i..start].iter().all(text)) {
            tags[first..start].fill(Tag::Body);
            start = first;
        }
    }
    let start = start;
    // No class takes a figure with a caption in its abstract.
    for (tag, item) in tags[..start].iter_mut().zip(items.iter()) {
        let floats = |f: &ir::Figure| f.caption.is_some() || f.label.is_some();
        if matches!(&item.what, What::Block(Block::Figure(f)) if floats(f)) {
            *tag = Tag::Label;
        }
    }

    // Above an abstract with its word, a line or two without one are none:
    // `Student paper for the course Statics II, supervised by Eve Fox`.
    if let Some(first) = tags[..start].iter().position(|t| *t == Tag::Abstract) {
        let headed = (first..start).find(|&i| tags[i] == Tag::Abstract && opens(&items[i]));
        let below = |i: &usize| tags[*i] == Tag::Abstract && !opens(&items[*i]);
        let end = first + (first..start).take_while(below).count();
        let run = headed.map_or(first..first, |_| first..end);
        let words: usize = run.clone().map(|i| looks[i].count).sum();
        let plain = run
            .clone()
            .all(|i| tags[i] == Tag::Abstract && !looks[i].part);
        let writes = run
            .clone()
            .any(|i| words::says_corresponding(&looks[i].text));
        if plain && writes {
            tags[run].fill(Tag::Note);
        } else if words < 40 && plain {
            tags[run].fill(Tag::Label);
        }
    }

    // A page without a summary, but with a few sentences below the names.
    if front.abstract_.is_empty() && !tags[..start].contains(&Tag::Abstract) {
        let names = tags[..start]
            .iter()
            .rposition(|t| *t == Tag::Names)
            .unwrap_or(start);
        let titled = tags[..start]
            .iter()
            .position(|t| *t == Tag::Title)
            .unwrap_or(start);
        let speaks = |i: usize| {
            let text = &looks[i].text;
            let marked =
                page::marked_parts(&items[i].line().map(|l| l.body.clone()).unwrap_or_default())
                    .iter()
                    .any(|(mark, _)| mark.is_some());
            tags[i] == Tag::Note
                && looks[i].count >= 20
                && text.matches(". ").count() >= 1
                && words::is_plain_talk(&text.replace(", ", " "))
                && !(marked
                    || looks[i].mail
                    || words::is_about_text(text.split(':').next().unwrap_or("")))
                && !(words::says_thanks(text)
                    || words::says_equal(text)
                    || words::says_corresponding(text))
        };
        let after = |i: &usize| *i > titled && (names == start || *i > names.min(titled));
        let all: Vec<usize> = (0..start).filter(after).filter(|&i| speaks(i)).collect();
        if let [only] = all.as_slice() {
            tags[*only] = Tag::Abstract;
        }
    }

    kinds::own_parts(items, &looks, &mut tags[..start]);
    one_title(items, &mut tags[..start]);
    small_print(items, &looks, &mut tags[..start]);
    remarks(items, &looks, &mut tags[..start]);
    // One line for those in a hurry is no abstract if there is a real one.
    let heads: Vec<usize> = (0..start)
        .filter(|&i| tags[i] == Tag::Abstract && opens(&items[i]))
        .collect();
    if heads.len() > 1 {
        for at in heads {
            let text = looks[at].text.to_lowercase();
            if text.starts_with("tl;dr") || text.starts_with("tldr") {
                tags[at] = Tag::Extra;
            }
        }
    }
    // The line below the title that speaks the language of the second abstract
    let below = tags[..start].iter().rposition(|t| *t == Tag::Title);
    let below = below.and_then(|t| (t + 1..start).find(|&i| items[i].line().is_some()));
    let below = below.filter(|&i| {
        let line = items[i].line().map(|l| text::unstyled(l.body.clone()));
        let (own, other) = in_abstracts(items, start, &line.unwrap_or_default());
        tags[i] == Tag::Label && own == 0 && other > 0 && !words::is_kind_of_text(&looks[i].text)
    });
    let mut second = below.is_some();
    if let Some(at) = below {
        tags[at] = Tag::Subtitle;
    }
    let above = titles_above(items, &mut tags, start);
    let mut other_title = Inlines::new();
    let title: Vec<usize> = first_run(&tags, items, Tag::Title);
    if joined(items, &title)
        .iter()
        .any(|i| matches!(i, Inline::Text(_)))
    {
        let given = fold_words(&text::plain_no_marks(&front.title));
        let printed = joined(items, &title);
        let line = fold_words(&text::plain_no_marks(&printed));
        if !given.is_empty() && line.len() > given.len() && line.ends_with(&given) {
            front.title = printed;
        } else if !given.is_empty() && line.starts_with(&given) && !has_note(&front.title) {
            // The template sets a note behind the title that it was given.
            let notes = printed
                .into_iter()
                .filter(|i| has_note(std::slice::from_ref(i)));
            front.title.extend(notes);
        }
    }
    let mut subtitle: Vec<usize> = first_run(&tags, items, Tag::Subtitle);
    let mut title = title;
    if subtitle.is_empty() && front.title.is_empty() && front.subtitle.is_empty() {
        let other = second_language(items, &title, start);
        second |= other.is_some();
        if let Some(from) = other.or_else(|| second_half(items, &title)) {
            subtitle = title.split_off(from);
        }
    }
    if front.title.is_empty() {
        front.title = joined(items, &title);
        // `Title: Cooking Rice` in a table of the paper's data.
        let line = plain(&front.title);
        let word = line.split(':').next().unwrap_or_default();
        if word.len() < line.len() && TITLE_WORDS.contains(&word.trim().to_lowercase().as_str()) {
            page::cut_start(&mut front.title, word.len() + 1);
            text::trim_start(&mut front.title, &[]);
        }
    }
    if front.subtitle.is_empty() && !title.is_empty() {
        let line = text::unstyled(joined(items, &subtitle));
        let language = |body: &Inlines| words::language(&text::plain_no_marks(body));
        let heads = (0..start).filter(|&i| opens(&items[i])).count();
        let english = |body: &Inlines| words::is_english(&text::plain_no_marks(body));
        // The document may not say its language, but its text does.
        let text = items.iter().map(Item::text);
        let mut text = text.filter(|t| tokens(t).len() > 14);
        let text = text.find_map(|t| words::language(&t));
        let foreign = known.foreign || text.is_some_and(|l| l != "en");
        let english = foreign && english(&line) && !english(&front.title) || second;
        let other = english
            || match (language(&front.title), language(&line)) {
                (Some(a), Some(b)) => a != b && heads > 1,
                // `Balıkçı Teknelerinin Renkleri`
                (None, Some("en")) => heads > 1,
                _ => heads > 1 && of_second(items, start, &line),
            };
        if other {
            other_title = page::upright(&line);
        } else {
            front.subtitle = line;
        }
        subtitle.iter().for_each(|&i| items[i].used = true);
    }
    title.iter().for_each(|&i| items[i].used = true);
    // `CHAPTER THREE` over the title
    if let Some(at) = title.first().and_then(|t| t.checked_sub(1)) {
        let line = items[at].text();
        if !items[at].used && words::is_chapter(&line) {
            let line = squeeze(line.trim_end_matches([':', '.', ' ']));
            let head = format!("{}: ", words::in_small_letters(&line));
            front.title.insert(0, Inline::Text(head));
            items[at].used = true;
        }
    }
    title_note(front, items, &tags, start);

    let (people, doubt) = authors(front, items, &looks, &tags, known);
    let marks: Vec<Vec<String>> = people.persons.iter().map(|p| p.marks.clone()).collect();
    merge(front, people, linked);
    if marks.iter().all(Vec::is_empty) {
        for item in items.iter().filter(|i| i.homeless) {
            let name = squeeze(&item.text());
            for author in front.authors.iter_mut().filter(|a| a.name == name) {
                author.affiliations.clear();
            }
        }
    }
    // `Oslo, 5 May 2026`: the town is told with the address.
    for at in 1..start {
        let town = items[at - 1].text();
        let near = items[at].par == items[at - 1].par && !items[at - 1].used;
        if tags[at] == Tag::Date && near && tokens(&town).len() <= 3 {
            let known = |a: &ir::Affiliation| people::describe(a).contains(squeeze(&town).as_str());
            items[at - 1].used = front.affiliations.iter().any(known);
        }
    }

    abstracts(front, items, &tags, start, &above);
    keywords(front, items, &tags, start);
    Reading {
        doubt,
        tags,
        start,
        other_title,
        marks,
    }
}

/// `Ideals on ω and their cardinal invariants` between a name and the
/// university is the thesis, and no department.
pub fn other_work(look: &tags::Look) -> bool {
    const SMALL: &[&str] = &[
        "their", "its", "how", "why", "between", "under", "from", "with", "without", "über",
        "ihre", "seine", "zwischen", "leurs", "leur", "entre", "sus", "loro", "tra", "towards",
        "through", "against", "after", "before", "beyond",
    ];
    let said = look.place || look.street || look.country || look.mail || look.date;
    let words: Vec<&str> = look.text.split_whitespace().collect();
    !said
        && look.mark.is_none()
        && (4..=20).contains(&words.len())
        && !look.text.contains([',', '@'])
        && words.iter().skip(1).any(|w| SMALL.contains(w))
        && !words::is_house(&look.text)
        && !words::is_post(&look.text)
}

/// `HEDDA LUNDE, SUKI ARAI` over the title of a page that names nobody else.
fn only_names(items: &[Item], looks: &[tags::Look], tags: &mut [Tag]) {
    let Some(title) = tags.iter().position(|t| *t == Tag::Title) else {
        return;
    };
    let place = |t: &Tag| matches!(t, Tag::Place | Tag::Contact | Tag::Body);
    if tags[..title].iter().any(place) {
        return;
    }
    let who = |i: &usize| {
        let text = &looks[*i].text;
        let line = vec![Inline::Text(text.clone())];
        let all = people::persons(&line);
        // One name alone may be that of a journal.
        let whole =
            |p: &people::Person| words::is_name(&p.author.name) && p.author.name.contains(' ');
        let several = all.len() > 1 && all.iter().all(whole);
        tags[*i] == Tag::Label
            && looks[*i].names > 0.9
            && several
            && !looks[*i].old
            && !looks[*i].place
            && items[*i].line().is_some()
    };
    let mut found = (0..title).filter(who);
    if let (Some(at), None) = (found.next(), found.next()) {
        tags[at] = Tag::Names;
    }
}

/// `Bir Demiryolu Beklemeyi Öğreniyor` right below the title, in capitals like
/// a name, over the abstract, while the one with a house comes further down.
fn named_like_a_subtitle(items: &[Item], looks: &[tags::Look], tags: &mut [Tag]) {
    let Some(at) = tags.iter().rposition(|t| *t == Tag::Title) else {
        return;
    };
    let at = at + 1;
    let line = tags.get(at) == Some(&Tag::Names)
        && looks[at].count > 2
        && looks[at].lead.is_none()
        && looks[at].head.is_none()
        && people::persons(&items[at].line().map(|l| l.body.clone()).unwrap_or_default())
            .iter()
            .map(|p| {
                (
                    p.marks.is_empty() && p.author.note.is_none(),
                    p.author.email.is_none(),
                )
            })
            .eq([(true, true)]);
    if !line || tags.get(at + 1) != Some(&Tag::Abstract) {
        return;
    }
    let housed = (at + 2..tags.len().saturating_sub(1))
        .any(|i| tags[i] == Tag::Names && matches!(tags[i + 1], Tag::Place | Tag::Contact));
    if housed {
        tags[at] = Tag::Subtitle;
    }
}

fn has_note(body: &[Inline]) -> bool {
    body.iter().any(|i| matches!(i, Inline::Footnote { .. }))
}

/// Whether a line speaks of the same as the second abstract, in its words,
/// and shares none with the first.
fn of_second(items: &[Item], start: usize, line: &Inlines) -> bool {
    let (first, second) = in_abstracts(items, start, line);
    second > 1 && first == 0
}

/// How many of the longer words of a line the first and the second abstract
/// have.
fn in_abstracts(items: &[Item], start: usize, line: &Inlines) -> (usize, usize) {
    let heads: Vec<usize> = (0..start).filter(|&i| opens(&items[i])).collect();
    let [first, second, ..] = heads.as_slice() else {
        return (0, 0);
    };
    let text = |from: usize, to: usize| -> Vec<String> {
        let lines = items[from..to].iter().map(Item::text);
        lines.flat_map(|l| tokens(&l)).collect()
    };
    let (first, second) = (text(*first, *second), text(*second, start));
    let words = tokens(&text::plain_no_marks(line));
    let words: Vec<&String> = words.iter().filter(|w| w.chars().count() > 4).collect();
    let shared = |all: &[String]| words.iter().filter(|w| all.contains(w)).count();
    (shared(&first), shared(&second))
}

/// The names on the lines that are nothing but names.
fn names(items: &[Item], looks: &[tags::Look], tags: &[Tag]) -> Vec<String> {
    let lines = (0..items.len()).filter(|&i| tags[i] == Tag::Names && looks[i].names > 0.9);
    lines
        .filter_map(|i| items[i].line())
        .flat_map(|l| people::persons(&l.body))
        .map(|p| fold_words(p.author.name.split([',', '(']).next().unwrap_or_default()))
        .filter(|n| n.chars().count() > 6)
        .collect()
}

/// Lines that belong to a word like `Correspondence` over them.
fn contact_lines(items: &[Item], looks: &[tags::Look], tags: &[Tag]) -> Vec<bool> {
    let mut out = vec![false; items.len()];
    for at in 0..items.len() {
        if !matches!(looks[at].head, Some((words::Head::Contact, true))) {
            continue;
        }
        let heading = items[at].line().is_some_and(|l| l.heading.is_some());
        let par = items[at].par;
        for next in at + 1..items.len() {
            // `Received: 2 May`, `Citation: …` in the same column.
            let other = matches!(
                tags[next],
                Tag::Date | Tag::Label | Tag::Codes | Tag::Keywords
            );
            let head = other
                || looks[next].head.is_some_and(|(_, bare)| bare)
                || looks[next].lead.is_some()
                || items[next].line().is_none_or(|l| l.heading.is_some());
            if head || !heading && items[next].par != par || next > at + 6 {
                break;
            }
            out[next] = true;
        }
    }
    out
}

/// Sentences in smaller type somewhere below the abstract are none of it.
fn small_print(items: &[Item], looks: &[tags::Look], tags: &mut [Tag]) {
    let size = |i: usize| items[i].line().map_or(0.0, |l| l.size);
    let Some(first) = tags.iter().position(|t| *t == Tag::Abstract) else {
        return;
    };
    let run = tags[first..].iter().take_while(|t| **t == Tag::Abstract);
    let end = first + run.count();
    let large = (first..end).map(size).fold(0.0, f64::max);
    let mut at = end;
    while at < tags.len() {
        let alone = tags[at] == Tag::Abstract && looks[at].lead.is_none() && !looks[at].part;
        let opened = tags[at - 1] == Tag::Abstract;
        if alone && !opened && size(at) > 0.0 && size(at) < large - 0.3 {
            tags[at] = Tag::Label;
        }
        at += 1;
    }
}

/// `The first author was supported by …` and `This paper is dedicated to …` in
/// the lines below the codes, as AMS journals have them.
fn remarks(items: &[Item], looks: &[tags::Look], tags: &mut [Tag]) {
    for at in 1..tags.len() {
        let look = &looks[at];
        let below = matches!(tags[at - 1], Tag::Codes | Tag::Keywords | Tag::Note)
            && items[at].par == items[at - 1].par;
        let says = (look.thanks || look.dedication) && look.lead.is_none();
        if below && says && matches!(tags[at], Tag::Codes | Tag::Extra | Tag::Label | Tag::Body) {
            tags[at] = Tag::Note;
        }
    }
}

/// The name of the journal over a page may look like a title until the real
/// one comes: the largest is it.
fn one_title(items: &[Item], tags: &mut [Tag]) {
    let mut runs: Vec<Vec<usize>> = Vec::new();
    let mut last = None;
    for at in (0..tags.len()).filter(|&i| tags[i] == Tag::Title && items[i].line().is_some()) {
        let on = last.is_some_and(|l: usize| tags[l..at].iter().all(|t| *t == Tag::Title));
        match runs.last_mut().filter(|_| on) {
            Some(run) => run.push(at),
            None => runs.push(vec![at]),
        }
        last = Some(at);
    }
    let size = |run: &Vec<usize>| items[run[0]].line().map_or(0.0, |l| l.size);
    let first = runs.first().map_or(0.0, size);
    let best = runs.iter().map(size).fold(0.0, f64::max);
    if best <= first * 1.15 {
        return;
    }
    for run in runs.iter().take_while(|r| size(r) < best) {
        run.iter().for_each(|&i| tags[i] = Tag::Label);
    }
}

/// `Behind the Pane`, and `The Window as a Device` below it in a smaller size:
/// where the subtitle begins, though the PDF has both as one title.
fn second_half(items: &[Item], title: &[usize]) -> Option<usize> {
    let line = |at: usize| items[title[at]].line();
    let size = |at: usize| line(at).map_or(0.0, |l| l.size);
    let from = (1..title.len()).find(|&n| size(n) < size(0) * 0.88)?;
    let same = (1..from).all(|n| (size(n) - size(0)).abs() < 0.05);
    let below = (from..title.len()).all(|n| size(n) < size(0) * 0.88);
    let above = items[title[from - 1]].text();
    let last = tokens(&above).pop().unwrap_or_default();
    let text = items[title[from]].text();
    let open = above.trim_end().ends_with([':', ',', '–', '—', '-']) || proof::is_small_word(&last);
    let new = text.starts_with(|c: char| c.is_uppercase() || !c.is_alphabetic());
    (same && below && !open && new && tokens(&text).len() > 1).then_some(from)
}

/// The title once more, in the language of the second abstract and in a
/// paragraph or a style of its own.
fn second_language(items: &[Item], title: &[usize], start: usize) -> Option<usize> {
    let apart = |n: &usize| {
        let (above, below) = (&items[title[*n - 1]], &items[title[*n]]);
        above.par != below.par || !set_alike(above, below)
    };
    let from = (1..title.len()).find(apart)?;
    let line = |all: &[usize]| text::unstyled(joined(items, all));
    let (first, second) = (line(&title[..from]), line(&title[from..]));
    let language = |body: &Inlines| words::language(&text::plain_no_marks(body));
    let other = matches!((language(&first), language(&second)), (Some(a), Some(b)) if a != b);
    let heads = (0..start).filter(|&i| opens(&items[i])).count() > 1;
    let (own, english) = in_abstracts(items, start, &second);
    let shared = own == 0 && english > 0 && in_abstracts(items, start, &first).1 == 0;
    (heads && (other || shared)).then_some(from)
}

/// Lines from the first with this role to the end of its run.
fn first_run(tags: &[Tag], items: &[Item], tag: Tag) -> Vec<usize> {
    let from = tags.iter().position(|t| *t == tag);
    let run = from.map(|from| {
        (from..tags.len())
            .take_while(|&i| tags[i] == tag || items[i].line().is_none() && tags[i] != Tag::Body)
            .filter(|&i| tags[i] == tag && items[i].line().is_some())
            .collect()
    });
    run.unwrap_or_default()
}

fn joined(items: &[Item], lines: &[usize]) -> Inlines {
    let mut out = Inlines::new();
    for line in lines.iter().filter_map(|&i| items[i].line()) {
        if !out.is_empty() {
            out.push(Inline::Text(" ".into()));
        }
        out.extend(line.body.clone());
    }
    text::one_line(out)
}

/// `*Title:* Cooking Rice` on the first page of a manuscript.
fn labelled_title(front: &ir::Front, items: &mut [Item]) -> Option<Range<usize>> {
    if !front.title.is_empty() {
        return None;
    }
    let label = |text: &str| {
        let (word, rest) = text.split_once([':', '：'])?;
        TITLE_WORDS
            .contains(&squeeze(word).to_lowercase().as_str())
            .then(|| squeeze(rest).is_empty())
    };
    let mut found = (0..items.len()).filter_map(|i| Some((i, label(&items[i].text())?)));
    let (at, bare) = found.next().filter(|_| found.next().is_none())?;
    if bare {
        let next = items.get(at + 1)?.line()?;
        let told = lead(next).is_some() || words::head(&plain(&next.body)).is_some();
        return (!told).then_some(at + 1..at + 2);
    }
    let What::Line(line) = &mut items[at].what else {
        return None;
    };
    text::trim_start(&mut line.body, &[]);
    let all = plain(&line.body);
    let colon = all.find([':', '：'])?;
    let len = all[colon..].chars().next().map_or(1, char::len_utf8);
    page::cut_start(&mut line.body, colon + len);
    text::trim_start(&mut line.body, &[]);
    Some(at..at + 1)
}

/// The star behind the title and what it leads to at the foot of the page.
fn title_note(front: &mut ir::Front, items: &mut [Item], tags: &[Tag], start: usize) {
    let all = plain(&front.title);
    let all = all.trim_end();
    let bare = all.trim_end_matches(people::is_symbol_char).len();
    let mark = all[bare..].to_string();
    if mark.is_empty() || bare == 0 {
        return;
    }
    let wanted = people::marks_of(&mark).join(",");
    let carried = (0..start.min(items.len())).any(|i| {
        let line = items[i].line().filter(|_| tags[i] == Tag::Names);
        line.is_some_and(|l| {
            people::persons(&l.body)
                .iter()
                .any(|p| p.marks.contains(&wanted))
        })
    });
    if carried {
        return;
    }
    let note = items.iter_mut().filter(|i| !i.used).find_map(|item| {
        let line = item.line()?;
        match page::marked_parts(&line.body).as_mut_slice() {
            [(Some(m), part)] if *m == wanted => {
                let part = std::mem::take(part);
                item.used = true;
                Some(part)
            }
            _ => None,
        }
    });
    let Some(note) = note else { return };
    let title = std::mem::take(&mut front.title);
    front.title = without_end(title, &mark);
    front.thanks.push(text::one_line(note));
}

/// What the page says in the paragraph of the abstract once the abstract that the
/// author gave has ended.
fn behind(blocks: &[Block], given: &[Vec<String>]) -> Option<String> {
    let (Some(Block::Par(body)), Some(given)) = (blocks.last(), given.last()) else {
        return None;
    };
    let text = squeeze(&plain(body));
    let words = tokens(&text);
    let size = given.len();
    if size < 5 || words.len() <= size {
        return None;
    }
    let from = words.windows(size).position(|w| w == given.as_slice())? + size;
    let left = words.len() - from;
    let starts = text.char_indices().map(|(at, _)| at);
    let mut tails = starts.map(|at| &text[at..]);
    let tail = tails.find(|t| tokens(t).len() <= left && t.starts_with(char::is_alphanumeric))?;
    (left > 0).then(|| tail.to_string())
}

/// A line without the mark at its end.
fn without_end(mut line: Inlines, mark: &str) -> Inlines {
    while let Some(last) = line.pop() {
        match last {
            Inline::Text(t) if t.trim().is_empty() => {}
            Inline::Text(t) => {
                let t = t.trim_end();
                let left = t.strip_suffix(mark).unwrap_or(t).trim_end();
                if !left.is_empty() {
                    line.push(Inline::Text(left.to_string()));
                }
                break;
            }
            Inline::Super(b) if squeeze(&plain(&b)) == mark => break,
            other => {
                line.push(other);
                break;
            }
        }
    }
    line
}

const TITLE_WORDS: &[&str] = &[
    "title",
    "article title",
    "paper title",
    "full title",
    "title of the paper",
    "title of paper",
    "title of the article",
    "manuscript title",
    "titel",
    "titre",
    "título",
    "titolo",
    "название",
    "tytuł",
    "tittel",
    "başlık",
    "název",
    "otsikko",
    "cím",
    "題目",
    "题目",
    "標題",
    "标题",
    "제목",
    "العنوان",
    "عنوان",
];

/// The lines that are the title word for word, as the template or the PDF
/// has it. With a title from the template, no other line is one.
fn known_title(front: &ir::Front, items: &[Item], known: &Known) -> Option<Range<usize>> {
    let wanted = if front.title.is_empty() {
        fold_words(&known.title)
    } else {
        fold_words(&text::plain_no_marks(&front.title))
    };
    if wanted.is_empty() {
        return None;
    }
    let of = |i: &Item| {
        i.line()
            .map(|l| fold_words(&text::plain_no_marks(&l.body)))
            .unwrap_or_default()
    };
    let mut found: Vec<(Range<usize>, f64)> = Vec::new();
    for at in 0..items.len() {
        let mut have = String::new();
        for len in 1..=8.min(items.len() - at) {
            have.push_str(&of(&items[at + len - 1]));
            if have == wanted {
                let size = items[at].line().map_or(0.0, |l| l.size);
                found.push((at..at + len, size));
            }
            if have.is_empty() || !wanted.starts_with(&have) {
                break;
            }
        }
    }
    if found.is_empty() {
        // `TIDE: The title`, with the short name that only the page has.
        let longer = |i: &usize| {
            let have = of(&items[*i]);
            have.ends_with(&wanted) && have.chars().count() * 2 < wanted.chars().count() * 3
        };
        let size = |i: usize| items[i].line().map_or(0.0, |l| l.size);
        let whole = (0..items.len()).filter(longer).map(|i| (i..i + 1, size(i)));
        found.extend(whole.filter(|(_, size)| *size > known.usual));
    }
    // The running head may say it first, in small type.
    let best = found
        .into_iter()
        .rev()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(range, _)| range);
    // The page may go on with it on the next line.
    let best = best.map(|range| {
        let on = |i: usize| match (items[i - 1].line(), items.get(i).and_then(Item::line)) {
            (Some(a), Some(b)) => {
                items[i].par == items[i - 1].par
                    && a.size > known.usual * 1.15
                    && (a.size - b.size).abs() < 0.05
                    && a.bold == b.bold
                    && name_free(&plain(&b.body))
            }
            _ => false,
        };
        let more = (range.end..range.end + 3).take_while(|&i| range.start < i && on(i));
        let count = if front.title.is_empty() {
            more.count()
        } else {
            0
        };
        range.start..range.end + count
    });
    best.or_else(|| (!front.title.is_empty()).then_some(0..0))
}

fn name_free(text: &str) -> bool {
    !text.contains('@') && !(words::is_name(text) && text.contains(' '))
}

pub fn fold_words(text: &str) -> String {
    super::layout::letters(text).into_iter().collect()
}

/// `Nets for two / Ola Falk. -- 2024`, `42 p.`, `1. Nets. I. Bee, Ann. II. North
/// College. III. Title.`: the card that a library wants in a thesis. It
/// names the people and the school again, and is no address.
fn catalogue_card(looks: &[tags::Look], tags: &mut [Tag]) {
    let numbered = |text: &str| {
        [" I. ", " II. ", " II ", " III. ", " III "]
            .iter()
            .filter(|n| text.contains(*n))
            .count()
            >= 2
    };
    let pages = |text: &str| {
        let words = tokens(text);
        words.len() <= 6
            && words.windows(2).any(|w| {
                w[0].parse::<u32>().is_ok() && ["p", "f", "s", "pp"].contains(&w[1].as_str())
            })
    };
    let card = |text: &str| numbered(text) || pages(text) || text.contains(" -- ");
    for at in 0..looks.len() {
        // The title, a slash, the author, and a dash
        let text = &looks[at].text;
        let form = text.split_once(" / ").is_some_and(|(title, rest)| {
            tokens(title).len() > 1
                && [" -- ", " – ", " — "].iter().any(|d| rest.contains(d))
                && rest.contains(|c: char| c.is_ascii_digit())
        });
        let end = looks.len().min(at + 8);
        let last = (at + 1..end).rfind(|&i| card(&looks[i].text));
        let (true, Some(last)) = (form, last) else {
            continue;
        };
        // The name alone stands above it.
        let name =
            at > 0 && text.contains(looks[at - 1].text.trim()) && looks[at - 1].text.len() > 4;
        for tag in &mut tags[at - usize::from(name)..=last] {
            *tag = Tag::Label;
        }
    }
}

/// The abstracts: the first, then others in further languages.
fn abstracts(
    front: &mut ir::Front,
    items: &mut [Item],
    tags: &[Tag],
    start: usize,
    above: &[usize],
) {
    let given = !front.abstract_.is_empty();
    let printed: Vec<Vec<String>> = front.abstract_.iter().map(text::block_words).collect();
    // The last line of an abstract is no title over the next one.
    let above: Vec<usize> = (above.iter().copied())
        .filter(|&i| !printed.contains(&tokens(&items[i].text())))
        .collect();
    let mut at = 0;
    while at < start {
        if tags[at] != Tag::Abstract || items[at].used || above.contains(&at) {
            at += 1;
            continue;
        }
        let head = items[at].line().and_then(lead);
        let head = head.filter(|(what, _)| *what == Lead::Abstract);
        let mut end = at + 1;
        while end < start
            && tags[end] == Tag::Abstract
            && !opens(&items[end])
            && !above.contains(&end)
        {
            end += 1;
        }
        let (word, rest, from) = match head {
            Some((_, rest)) => {
                let line = items[at].line();
                let word = line.map(|l| page::lead_word(l, &rest));
                (word.unwrap_or_default(), rest, at + 1)
            }
            None => (String::new(), Vec::new(), at),
        };
        let mut blocks = gather(&items[from..end], items[at].par, rest);
        for block in &mut blocks {
            if let Block::Par(body) = block {
                *body = text::trim(std::mem::take(body), &[]);
            }
        }
        let picture = picture_of(&mut blocks);
        let words: Vec<String> = blocks.iter().flat_map(text::block_words).collect();
        // Another abstract that the template was given, below a line that says
        // whose thesis it is, and the name of the language as a heading
        let inside = |p: &Vec<String>| {
            if p.len() < 9 {
                return false;
            }
            let whole = super::contains(&words, p) || super::contains(&words, &p[1..]);
            p.len() * 2 >= words.len() && whole
        };
        let language = words.len() < 3 && words.iter().all(|w| words::is_language(w));
        let told = given
            && (printed.iter().any(inside)
                || language && !words.is_empty()
                || super::coverage(&words, &printed) * 10 >= words.len() * 8
                || printed.iter().all(|p| super::contains(&words, p)));
        // The title over a second abstract
        let title: Vec<usize> = (0..at)
            .rev()
            .skip_while(|&i| items[i].line().is_none())
            .take_while(|i| above.contains(i))
            .collect();
        if !told && !blocks.is_empty() {
            // that has no word of its own
            if word.is_empty() && !front.abstract_.is_empty() && !title.is_empty() {
                let title: Vec<usize> = title.iter().rev().copied().collect();
                let line = text::trim(text::unstyled(joined(items, &title)), &[]);
                front.abstract_.push(Block::Par(vec![Inline::Strong(line)]));
                title.iter().for_each(|&i| items[i].used = true);
            }
            if !front.abstract_.is_empty() && !word.is_empty() {
                // The abstract in a second language keeps its word.
                let head = vec![
                    Inline::Strong(vec![Inline::Text(word)]),
                    Inline::Text(" ".into()),
                ];
                match blocks.first_mut() {
                    Some(Block::Par(body)) => {
                        body.splice(0..0, head);
                    }
                    _ => blocks.insert(0, Block::Par(head)),
                }
            }
            front.abstract_.append(&mut blocks);
        }
        if told {
            let first = title.last().map_or(from, |&i| i);
            if title_of_given(front, &items[first..end]) {
                title.iter().for_each(|&i| items[i].used = true);
            }
        }
        items[at..end].iter_mut().for_each(|i| i.used = true);
        // `*Abstract.* #abstract Parts: wicks and oil.` in a template
        if let (true, true, Some(tail)) = (told, title.is_empty(), behind(&blocks, &printed)) {
            let there = super::front_texts(front);
            let words = tokens(&tail);
            let new = words.len() > 1
                && super::coverage(&words, &there) < words.len()
                && words::lead(&tail).is_none();
            match front.abstract_.last_mut() {
                Some(Block::Par(body)) if new => {
                    body.push(Inline::Text(format!(" {tail}")));
                }
                _ => {}
            }
        }
        if told {
            // `Abstract / Lamps in the fog. We show …` came in with the rest.
            let printed = super::front_texts(front);
            let new = |i: &Item| {
                let words = tokens(&i.text());
                words.len() >= 8 && super::coverage(&words, &printed) * 2 < words.len()
            };
            let new: Vec<Item> = items[from..end]
                .iter()
                .filter(|i| new(i))
                .cloned()
                .collect();
            front.abstract_.extend(gather(&new, 0, Vec::new()));
            // Verses below it are none of it.
            for item in &mut items[from..end] {
                let words = tokens(&item.text());
                if (3..8).contains(&words.len())
                    && super::coverage(&words, &printed) * 4 < words.len()
                {
                    item.used = false;
                }
            }
        }
        if let Some(picture) = picture {
            items[end - 1].what = What::Block(picture);
            items[end - 1].used = false;
        }
        at = end;
    }
}

/// The title that the page prints over an abstract in a second language, which
/// itself came from the template.
fn title_of_given(front: &mut ir::Front, items: &[Item]) -> bool {
    for at in 1..front.abstract_.len() {
        let Block::Par(body) = &front.abstract_[at] else {
            continue;
        };
        let headed = matches!(body.first(), Some(Inline::Strong(_)));
        let own = text::words(body.get(usize::from(headed)..).unwrap_or_default());
        let start = own.get(..6).unwrap_or(&own);
        let begins = |i: &Item| !start.is_empty() && tokens(&i.text()).starts_with(start);
        let Some(below) = items.iter().position(begins).filter(|n| *n > 0) else {
            continue;
        };
        let printed = super::front_texts(front);
        let new = |l: &&page::Line| {
            let words = text::words(&l.body);
            super::coverage(&words, &printed) < words.len()
        };
        let above = items[..below].iter().rev().filter_map(Item::line);
        let mut title: Vec<&page::Line> = above.take_while(new).collect();
        title.reverse();
        let count: usize = title.iter().map(|l| text::words(&l.body).len()).sum();
        // `Methods` is the word over a part.
        if !(3..=40).contains(&count) {
            continue;
        }
        let mut line = Inlines::new();
        for part in title {
            if !line.is_empty() {
                line.push(Inline::Text(" ".into()));
            }
            line.extend(text::unstyled(part.body.clone()));
        }
        // The title stands in place of the word that nobody printed.
        if let Block::Par(body) = &mut front.abstract_[at] {
            if headed {
                body.remove(0);
                text::trim_start(body, &[]);
            }
        }
        let line = vec![Inline::Strong(text::trim(line, &[]))];
        front.abstract_.insert(at, Block::Par(line));
        return true;
    }
    false
}

/// The picture that sums the paper up, with the few words below it. It stands
/// beside the abstract, and no class takes it there.
fn picture_of(blocks: &mut Vec<Block>) -> Option<Block> {
    // On a line of its own, not a sign between the words of a sentence.
    let line_of = |line: &Inlines| {
        (0..line.len()).find(|&i| {
            matches!(line[i], Inline::Graphic(_))
                && (i == 0 || matches!(line[i - 1], Inline::Break))
                && matches!(line.get(i + 1), None | Some(Inline::Break))
                && text::words(&line[i..]).len() <= 25
        })
    };
    let at = blocks.iter().position(|b| match b {
        Block::Par(line) => line_of(line).is_some(),
        Block::Graphic(_) | Block::Figure(_) => true,
        _ => false,
    })?;
    let mut all = Vec::new();
    let mut from = at;
    if let Block::Par(line) = &mut blocks[at] {
        let below = line.split_off(line_of(line).unwrap_or_default());
        if matches!(line.last(), Some(Inline::Break)) {
            line.pop();
        }
        all.push(Block::Par(below));
        from += usize::from(!line.is_empty());
        if line.is_empty() {
            blocks.remove(at);
        }
    } else {
        all.push(blocks.remove(at));
    }
    // Words between two parts of the abstract are none of the picture.
    let rest = &blocks[from..];
    let words: usize = rest.iter().map(|b| text::block_words(b).len()).sum();
    if words <= 25 && rest.iter().all(|b| matches!(b, Block::Par(_))) {
        all.extend(blocks.drain(from..));
    }
    match all.as_slice() {
        [Block::Figure(_)] => all.pop(),
        _ => Some(Block::Align(ir::Align::Center, all)),
    }
}

/// Titles in further languages, each over its own abstract. They are no part
/// of the abstract before.
fn titles_above(items: &[Item], tags: &mut [Tag], start: usize) -> Vec<usize> {
    let mut heads: Vec<usize> = (0..start).filter(|&i| opens(&items[i])).collect();
    // Only its language and its title set a second one apart.
    if let Some(&first) = heads.first() {
        let text = |i: usize| {
            let rest = items[i].line().and_then(lead).map(|(_, rest)| plain(&rest));
            rest.unwrap_or_else(|| items[i].text())
        };
        let long = |i: &usize| tokens(&text(*i)).len() >= 15;
        let main = (first..start)
            .find(long)
            .and_then(|i| words::language(&text(i)));
        let other = |i: &usize| {
            let own = words::language(&text(*i));
            tags[*i] == Tag::Abstract
                && !opens(&items[*i])
                && own.is_some()
                && main.is_some()
                && own != main
        };
        let bare = (first + 1..start).find(|i| long(i) && other(i));
        heads.extend(bare.filter(|i| !opens(&items[i - 1])));
        heads.sort_unstable();
    }
    let mut out = Vec::new();
    for &at in heads.iter().skip(1) {
        if let Some(range) = page::title_above(items, at, tags) {
            tags[range.clone()].fill(Tag::Abstract);
            out.extend(range);
        }
    }
    out
}

fn opens(item: &Item) -> bool {
    item.line()
        .and_then(lead)
        .is_some_and(|(what, _)| what == Lead::Abstract)
}

fn keywords(front: &mut ir::Front, items: &mut [Item], tags: &[Tag], start: usize) {
    if !front.keywords.is_empty() {
        // The template gave them; the page prints them once more.
        let given: Vec<String> = front.keywords.iter().flat_map(|k| text::words(k)).collect();
        for item in items[..start].iter_mut().filter(|i| !i.used) {
            let head = item.line().and_then(lead);
            let told = head.filter(|(what, _)| *what == Lead::Keywords);
            let told = told.map(|(_, rest)| text::words(&rest));
            item.used = told.is_some_and(|w| !w.is_empty() && w.iter().all(|w| given.contains(w)));
        }
        return;
    }
    let is_head = |i: &Item| {
        i.line()
            .and_then(lead)
            .filter(|(what, _)| *what == Lead::Keywords)
    };
    let mut heads = (0..start).filter(|&i| !items[i].used && is_head(&items[i]).is_some());
    let mut first = heads.next();
    // `Subjects: Ecology` over `Keywords: crab, shell`
    let vague = |i: usize| {
        let word = tokens(&items[i].text()).into_iter().next();
        word.is_some_and(|w| ["subjects", "topics", "tags"].contains(&w.as_str()))
    };
    if let (Some(at), Some(better)) = (first.filter(|&i| vague(i)), heads.next()) {
        let one = run_end(items, tags, at) == better;
        if one && !vague(better) {
            front.asides.push(items[at].text());
            items[at].used = true;
            first = Some(better);
        }
    }
    let Some(at) = first else {
        // `plants | offices | random walk` without the word.
        let bare = (0..start).find(|&i| !items[i].used && tags[i] == Tag::Keywords);
        if let Some((at, line)) = bare.and_then(|i| Some((i, items[i].line()?.body.clone()))) {
            front.keywords = data::keyword_line(line);
            items[at].used = true;
        }
        return;
    };
    let rest = is_head(&items[at])
        .map(|(_, rest)| rest)
        .unwrap_or_default();
    let end = run_end(items, tags, at);
    let line = page::keyword_text(rest, &items[at + 1..end]);
    front.keywords = data::keyword_line(line);
    items[at..end].iter_mut().for_each(|i| i.used = true);
}

/// Where the text below a run-in heading ends.
pub fn run_end(items: &[Item], tags: &[Tag], at: usize) -> usize {
    let more = (at + 1..items.len())
        .take_while(|&i| tags[i] == tags[at] && items[i].line().and_then(lead).is_none());
    at + 1 + more.count()
}

/// Puts lines back together as paragraphs. `first` opens the one with
/// number `par`.
fn gather(items: &[Item], par: usize, first: Inlines) -> Vec<Block> {
    let mut out = Vec::new();
    let mut open = (!text::is_blank(&first)).then_some(par);
    let mut body = first;
    for item in items {
        match &item.what {
            What::Line(line) => {
                // `METHODS` in one cell, its text in the next.
                let headed = open.is_some()
                    && body.len() == 1
                    && matches!(&body[0], Inline::Strong(b) if words::is_part(&plain(b)));
                if headed {
                    body.push(Inline::Text(" ".into()));
                    open = Some(item.par);
                } else if open == Some(item.par) {
                    body.push(Inline::Break);
                } else {
                    page::flush(&mut body, &mut out);
                    open = Some(item.par);
                }
                let bare = body.is_empty() && words::is_part(&plain(&line.body));
                match bare {
                    true => {
                        let head = text::unstyled(line.body.clone());
                        body.push(Inline::Strong(text::trim(head, &[])));
                    }
                    false => body.extend(line.body.clone()),
                }
            }
            What::Block(Block::Rule) => {}
            What::Block(block) => {
                page::flush(&mut body, &mut out);
                open = None;
                out.push(block.clone());
            }
        }
    }
    page::flush(&mut body, &mut out);
    out
}

/// Authors that stand together, and where.
struct Group {
    who: Range<usize>,
    spot: Option<Spot>,
    par: usize,
    /// The last line with names of it.
    at: usize,
    cell: Option<usize>,
    /// How many names each part between wide gaps has.
    parts: Vec<usize>,
}

/// Addresses that wait for their authors.
pub struct Mails {
    who: Range<usize>,
    list: Vec<String>,
}

impl Mails {
    /// Whoever has a name that fits.
    pub fn anybody(list: Vec<String>) -> Self {
        Self { who: 0..0, list }
    }
}

/// An address that further lines may continue.
struct Open {
    /// Whose place it is: the next author's is another one.
    who: std::ops::Range<usize>,
    /// Whether a raised mark stands before it.
    raised: bool,
    place: usize,
    par: usize,
    cell: Option<usize>,
}

/// The authors read line by line, or by the block as a whole if that leaves
/// less to wonder about.
fn authors(
    front: &mut ir::Front,
    items: &mut [Item],
    looks: &[tags::Look],
    tags: &[Tag],
    known: &Known,
) -> (People, bool) {
    house_below(items, tags);
    let block = block::read(items, looks, tags, known).filter(|_| !places_over(items, tags));
    let Some(block) = block else {
        let people = crowd(front, items, looks, tags, known, None);
        notes_on_places(front, items, tags);
        return (people, false);
    };
    let hints = block::Hints::new(items, looks, known);
    let whole = &block;
    let read = |block: Option<&block::Block>| {
        let (mut front, mut items) = (front.clone(), items.to_vec());
        let people = crowd(&mut front, &mut items, looks, tags, known, block);
        let left = items
            .iter()
            .zip(tags)
            .filter(|(i, t)| !i.used && matches!(t, Tag::Names | Tag::Place | Tag::Contact));
        let mut left: Vec<String> = left.map(|(i, _)| i.text()).collect();
        let missed = |&&at: &&usize| {
            let own = matches!(tags[at], Tag::Names | Tag::Place | Tag::Contact);
            !items[at].used && !own
        };
        left.extend(whole.used.iter().filter(missed).map(|&at| items[at].text()));
        // Somebody's line that became a part of an address
        let homes: Vec<String> = people.affiliations.iter().map(people::describe).collect();
        let first = (0..tags.len()).find(|&i| tags[i] == Tag::Names);
        let told = homes.iter().any(|h| words::is_place(h));
        let eaten = |i: usize| -> f64 {
            let name = looks[i].text.trim();
            let housed = tags.get(i + 1) == Some(&Tag::Place) && items[i + 1].par == items[i].par;
            let housed = housed && items[i].cell == items[i + 1].cell;
            // Not everybody has a place: a line set like the first name, where
            // other lines say that they are places and this one does not.
            // Nor does anybody stand on the page twice.
            let again = looks.iter().filter(|l| l.text.trim() == name).count() > 1;
            // `Ann Bee`, `Harbour Forum`, `Quay Street 2, Lorne`: the street
            // goes on with something.
            let street = i > 0
                && tags[i - 1] == Tag::Names
                && tags.get(i + 1) == Some(&Tag::Place)
                && !words::is_house(&looks[i + 1].text);
            let alike = told
                && !again
                && !street
                && first.is_some_and(|f| f < i && set_alike(&items[f], &items[i]))
                && !words::is_place(name)
                && !words::is_firm(name)
                && !words::is_house(name);
            // `Ann Bee, Cid Dee and Eve Fox`: three persons, and none of them
            // is where the first one works.
            let row = names_in_row(name);
            let lodged = |n: &String| {
                let inside = |h: &String| h.split([',', ';']).any(|p| p.contains(n.as_str()));
                homes.iter().any(inside)
            };
            if tags[i] == Tag::Names && row.iter().skip(1).any(lodged) {
                return 6.0;
            }
            let named = tags[i] == Tag::Names && looks[i].names > 0.9 && name.contains(' ');
            let named = named && homes.iter().any(|h| h.split(", ").any(|p| p == name));
            match (alike, housed) {
                (true, _) if named => 6.0,
                (_, true) if named => 3.0,
                _ => 0.0,
            }
        };
        let faults =
            block::faults(&people, &left, &hints) + (0..tags.len()).map(eaten).sum::<f64>();
        (faults, front, items, people)
    };
    let (lines, whole) = (read(None), read(Some(&block)));
    let better = whole.0 + 0.01 < lines.0;
    // Two readings that are as good as each other
    let close = (whole.0 - lines.0).abs() < 0.5;
    let same = block::outcome(&lines.3) == block::outcome(&whole.3);
    let doubt = close && !same;
    let doubt = doubt || block.doubt && (better || same);
    let (_, front_, items_, people) = if better { whole } else { lines };
    *front = front_;
    items.clone_from_slice(&items_);
    notes_on_places(front, items, tags);
    (people, doubt)
}

/// Whether two lines have the same size, weight and slant.
fn set_alike(one: &Item, other: &Item) -> bool {
    let (Some(a), Some(b)) = (one.line(), other.line()) else {
        return false;
    };
    let style = |l: &page::Line| {
        let slanted = matches!(l.body.as_slice(), [Inline::Emph(_)]);
        (l.bold || text::is_bold(&l.body), slanted)
    };
    (a.size - b.size).abs() < 0.05
        && style(a) == style(b)
        && one.cell.is_some() == other.cell.is_some()
}

/// Makes two lines of one, the second from `from` on.
fn part_item(items: &mut Vec<Item>, at: usize, from: usize) {
    let mut below = items[at].clone();
    if let What::Line(line) = &mut below.what {
        page::cut_start(&mut line.body, from);
        text::trim_start(&mut line.body, &[]);
    }
    if let What::Line(line) = &mut items[at].what {
        let all = std::mem::take(&mut line.body);
        let mut left = from;
        for inline in all {
            let size = plain(std::slice::from_ref(&inline)).len();
            if size > left {
                let text = plain(std::slice::from_ref(&inline));
                line.body.push(Inline::Text(text[..left].to_string()));
                break;
            }
            left -= size;
            line.body.push(inline);
        }
    }
    items.insert(at + 1, below);
}

/// `Ann Bee for the Lorne Shore Collective`: a person, and whom she signs for.
fn signing(items: &mut Vec<Item>) {
    for at in 0..items.len().min(12) {
        let line = items[at].line().map(|l| plain(&l.body)).unwrap_or_default();
        let by = [
            " for the ",
            ", for the ",
            " on behalf of ",
            ", on behalf of ",
        ];
        let Some(cut) = by.iter().filter_map(|w| line.find(w)).min() else {
            continue;
        };
        let (names, group) = (&line[..cut], line[cut..].trim_start_matches([',', ' ']));
        let last = names.rsplit([',', '&']).next().unwrap_or_default();
        let last = last.rsplit(" and ").next().unwrap_or_default().trim();
        if words::is_name(last)
            && last.contains(' ')
            && !words::is_place(last)
            && signs_too(group).is_some()
        {
            part_item(items, at, line.len() - group.len());
            if let What::Line(line) = &mut items[at].what {
                text::trim_end(&mut line.body, &[',', ' ']);
            }
            return;
        }
    }
}

/// `Written by Ann Bee with the help of Cid Dee`: she wrote it.
fn helped(items: &mut Vec<Item>) {
    const BY: &[&str] = &[
        "Written by ",
        "By ",
        "by ",
        "Von ",
        "von ",
        "Par ",
        "par ",
        "Por ",
        "por ",
    ];
    const HELP: &[&str] = &[
        " with the help of ",
        " with help from ",
        " with assistance from ",
        " with the assistance of ",
        " mit Hilfe von ",
        " unter Mitarbeit von ",
        " unter Mitwirkung von ",
        " avec l’aide de ",
        " avec la collaboration de ",
        " con la colaboración de ",
        " con la collaborazione di ",
    ];
    for at in 0..items.len().min(12) {
        let text = items[at].text();
        let Some(open) = BY.iter().find(|b| text.starts_with(*b)) else {
            continue;
        };
        let help = HELP.iter().filter_map(|h| text.find(h)).min();
        if let Some(cut) = help.filter(|&h| words::is_name(text[open.len()..h].trim())) {
            // In the line as typed there may be more spaces than here.
            let line = items[at].line().map(|l| plain(&l.body)).unwrap_or_default();
            let from = line.find(text[cut..].trim_start()).unwrap_or(0);
            if from > 0 {
                part_item(items, at, from);
            }
            return;
        }
    }
}

/// `North College · Test report 7/2022` over the title: a house and a number.
fn letterheads(items: &mut Vec<Item>) {
    for at in 0..items.len().min(3) {
        let line = items[at].line().map(|l| plain(&l.body)).unwrap_or_default();
        let Some((before, last)) = [" · ", " | ", " — "]
            .iter()
            .find_map(|s| line.rsplit_once(s))
        else {
            continue;
        };
        let number = last.contains(|c: char| c.is_ascii_digit()) && !words::is_place(last);
        let house = |p: &str| words::is_place(p.trim()) && !words::is_kind_of_text(p.trim());
        let parts: Vec<&str> = before.split([',', '·', '|', '—']).collect();
        if number
            && house(parts[0])
            && parts.iter().filter(|p| !house(p)).count() * 2 <= parts.len()
            && !before.contains(|c: char| c.is_ascii_digit())
        {
            let from = line.len() - last.len();
            part_item(items, at, from);
            if let What::Line(line) = &mut items[at].what {
                text::trim_end(&mut line.body, &['·', '|', '—', ' ']);
            }
            return;
        }
    }
}

/// `Dr. Ann Bee / Cid Dee, Lindach*`: the stroke stands for `and`.
fn two_by_slash(items: &mut [Item]) {
    for item in items.iter_mut().take(24) {
        let What::Line(line) = &mut item.what else {
            continue;
        };
        let text = plain(&line.body);
        let Some((a, b)) = text.split_once(" / ") else {
            continue;
        };
        let b = b.split(", ").next().unwrap_or(b);
        let b = b.trim_end_matches(people::is_symbol_char);
        if !is_full_name(a.trim()) || !is_full_name(b.trim()) || b.contains(" / ") {
            continue;
        }
        for inline in &mut line.body {
            if let Inline::Text(t) = inline {
                if t.contains(" / ") {
                    *t = t.replacen(" / ", " and ", 1);
                    break;
                }
            }
        }
    }
}

/// `Ann Bee¹ ORCID: 0000-… / Cid Dee² (ID: 0000-…)`: names with their numbers
/// and nothing else. The labels go, and the stroke is a separator.
fn with_ids(items: &mut [Item]) {
    const LABELS: &[&str] = &["ORCID iD: ", "ORCID: ", "ID: ", "MAIL: ", "Mail: "];
    for item in items.iter_mut().take(24) {
        let What::Line(line) = &mut item.what else {
            continue;
        };
        let text = text::plain_no_marks(&line.body).replace(['(', ')'], " ");
        let marked = line.body.iter().any(|i| matches!(i, Inline::Super(_)));
        if !marked && words::orcid(&text).is_none() {
            continue;
        }
        let (_, rest) = words::emails(&text);
        let label = |w: &&str| LABELS.iter().any(|l| l.split(' ').any(|l| l == *w));
        let words = rest.split_whitespace();
        let words = words.filter(|w| words::orcid(w).is_none() && !label(w));
        let rest = words.collect::<Vec<_>>().join(" ");
        let rest = rest.replace(" / ", ", ").replace(" and ", ", ");
        let mut names = rest.split([',', ';']).map(str::trim);
        if !names.all(|n| n.is_empty() || n == "and" || is_full_name(n)) {
            continue;
        }
        let stroke = words::orcid(&text).is_some() || text.matches(" / ").count() > 1;
        for inline in &mut line.body {
            if let Inline::Text(t) = inline {
                for label in LABELS {
                    *t = t.replace(label, "");
                }
                // One alone may stand between two scripts of a name.
                if stroke {
                    *t = t.replace(" / ", "; ");
                }
            }
        }
    }
}

/// Two or more full names with one of these signs between them.
fn in_row(line: &str) -> Option<(&'static str, Vec<String>)> {
    let sign = [" | ", " · ", " • ", " / "]
        .into_iter()
        .find(|s| line.contains(s))?;
    let parts: Vec<String> = line.split(sign).map(|p| p.trim().to_string()).collect();
    (parts.len() > 1).then_some((sign, parts))
}

/// The names of `Ann Bee, Cid Dee and Eve Fox`, if every part is one.
fn names_in_row(line: &str) -> Vec<String> {
    let joint = people::AND
        .iter()
        .find_map(|w| line.rsplit_once(&format!(" {w} ")));
    let Some((before, last)) = joint else {
        return Vec::new();
    };
    let names = before
        .trim_end_matches([',', ' '])
        .split(", ")
        .chain([last]);
    let names: Vec<String> = names.map(|n| n.trim().to_string()).collect();
    let fits = names.len() > 2 && names.iter().all(|n| is_full_name(n));
    if fits {
        names
    } else {
        Vec::new()
    }
}

fn is_full_name(part: &str) -> bool {
    words::is_name(part) && part.contains(' ') && !words::is_place(part)
}

/// `Ann Bee · Cid Dee — North College`: one house for all of them.
fn then_house(items: &mut Vec<Item>) {
    let mut at = 0;
    while at < items.len().min(24) {
        let line = items[at].line().filter(|l| l.heading.is_none());
        let line = line.map(|l| plain(&l.body)).unwrap_or_default();
        at += 1;
        for sign in [" — ", " – "] {
            let Some((before, house)) = line.split_once(sign) else {
                continue;
            };
            let names = in_row(before).is_some_and(|(_, all)| all.iter().all(|p| is_full_name(p)));
            if !names || house.contains(sign) || is_full_name(house) || house.trim().is_empty() {
                continue;
            }
            part_item(items, at - 1, before.len() + sign.len());
            if let What::Line(line) = &mut items[at - 1].what {
                text::trim_end(&mut line.body, &['—', '–', ' ']);
            }
            break;
        }
    }
}

/// `Ann Bee | Cid Dee` over `Old Museum | North College`: one below the other.
/// Numbers say so to everything that reads on.
fn in_columns(items: &mut [Item]) {
    for at in 1..items.len().min(24) {
        let line = |i: &Item| {
            let line = i.line().filter(|l| l.heading.is_none())?;
            let bare = !line.body.iter().any(|i| {
                matches!(
                    i,
                    Inline::Super(_) | Inline::Footnote { .. } | Inline::Math(_)
                )
            });
            bare.then(|| in_row(&plain(&line.body))).flatten()
        };
        let (Some((_, names)), Some((sign, places))) = (line(&items[at - 1]), line(&items[at]))
        else {
            continue;
        };
        let fits = names.len() == places.len()
            && names.iter().all(|p| is_full_name(p))
            && !places
                .iter()
                .any(|p| is_full_name(p) || p.contains('@') || p.is_empty())
            && sign != " / ";
        if !fits {
            continue;
        }
        let who: Vec<Hosted> = names
            .iter()
            .zip(&places)
            .map(|(name, place)| (vec![name.clone()], place.clone(), Vec::new()))
            .collect();
        let (who, houses) = with_numbers(&who);
        for (i, body) in [(at - 1, who), (at, houses)] {
            if let What::Line(line) = &mut items[i].what {
                line.body = body;
            }
        }
    }
}

/// Who works in one house, the house, and their e-mails.
type Hosted = (Vec<String>, String, Vec<String>);

/// `Ann Bee¹, Cid Dee²` and `¹Old Museum; ²North College`
fn with_numbers(all: &[Hosted]) -> (Inlines, Inlines) {
    let mut houses: Vec<&String> = Vec::new();
    let mut who = Inlines::new();
    for (names, house, mails) in all {
        let number = houses.iter().position(|h| *h == house);
        let number = number.unwrap_or_else(|| {
            houses.push(house);
            houses.len() - 1
        });
        for (at, name) in names.iter().enumerate() {
            if !who.is_empty() {
                who.push(Inline::Text(", ".into()));
            }
            who.push(Inline::Text(name.clone()));
            who.push(Inline::Super(vec![Inline::Text((number + 1).to_string())]));
            if let Some(mail) = mails.get(at) {
                who.push(Inline::Text(format!(" ({mail})")));
            }
        }
    }
    let mut below = Inlines::new();
    for (number, house) in houses.iter().enumerate() {
        if number > 0 {
            below.push(Inline::Text("; ".into()));
        }
        below.push(Inline::Super(vec![Inline::Text((number + 1).to_string())]));
        below.push(Inline::Text(house.to_string()));
    }
    (who, below)
}

/// `Ann Bee, North College; Cid Dee and Eve Fay, Old Museum`
fn with_their_houses(items: &mut Vec<Item>) {
    let mut at = 0;
    while at < items.len().min(24) {
        at += 1;
        let Some(line) = items[at - 1].line().filter(|l| l.heading.is_none()) else {
            continue;
        };
        let bare = !line.body.iter().any(|i| {
            matches!(
                i,
                Inline::Super(_) | Inline::Footnote { .. } | Inline::Math(_) | Inline::Break
            )
        });
        let text = plain(&line.body);
        if !bare || !text.contains(';') || text.contains(':') || text.chars().count() > 600 {
            continue;
        }
        let text = squeeze(&text);
        let parts = text.trim_end_matches(['.', ';', ' ']).split("; ");
        let parts: Vec<&str> = parts
            .map(|p| p.trim().trim_start_matches("and ").trim_start_matches("& "))
            .collect();
        let Some(mut all) = parts.iter().map(|p| hosted(p)).collect::<Option<Vec<_>>>() else {
            continue;
        };
        let sure = |h: &Hosted| words::is_place(&h.1) || words::is_firm(&h.1) || is_same(&h.1);
        // `Ann Bee, Peregrine Data; Cid Dee, Kestrel Data`
        let given = |h: &Hosted| words::is_given(&h.0[0]) && !words::is_given(&h.1);
        if all.len() < 2 || !all.iter().any(sure) && !all.iter().all(given) {
            continue;
        }
        for i in 1..all.len() {
            if is_same(&all[i].1) {
                all[i].1 = all[i - 1].1.clone();
            }
        }
        let (who, houses) = with_numbers(&all);
        let mut below = items[at - 1].clone();
        for (item, body) in [(&mut items[at - 1], who), (&mut below, houses)] {
            if let What::Line(line) = &mut item.what {
                line.body = body;
            }
        }
        items.insert(at, below);
        at += 1;
    }
}

fn is_same(house: &str) -> bool {
    const SAME: &[&str] = &[
        "same",
        "ibid",
        "ibid.",
        "idem",
        "ebenda",
        "ebd.",
        "ditto",
        "same address",
        "dieselbe",
        "samma",
        "samme",
        "tamtéž",
        "tamże",
        "там же",
    ];
    SAME.contains(&house.to_lowercase().as_str())
}

/// The names in front, and the house behind them.
fn hosted(part: &str) -> Option<Hosted> {
    let (mails, rest) = words::emails(part);
    let rest = squeeze(&page::without_empty(&rest));
    let rest = rest.trim_end_matches([',', '.', ' ']);
    let parts: Vec<&str> = rest.split(", ").map(str::trim).collect();
    let (first, more) = parts.split_first()?;
    let names: Vec<String> = first
        .split(" and ")
        .flat_map(|p| p.split(" & "))
        .map(|p| p.trim().to_string())
        .collect();
    let mut names: Vec<String> = names;
    if !names.iter().all(|n| is_full_name(n)) || more.is_empty() {
        return None;
    }
    // `Ann Bee, PhD, North College`
    let degrees = more.iter().take_while(|p| words::is_degree(p)).count();
    if let (Some(name), true) = (names.last_mut(), degrees > 0) {
        *name = format!("{name}, {}", more[..degrees].join(", "));
    }
    let more = &more[degrees..];
    let house = more.join(", ");
    let known = |t: &str| words::is_place(t) || words::is_firm(t);
    // `Ann Bee, Cid Dee, North College` has a second name there, but not
    // `Ann Bee, Bee Boatyard, Scotland`.
    let named = more.len() > 1
        && more.first().is_some_and(|m| is_full_name(m) && !known(m))
        && !tags::ends_in_country(&house);
    let odd = house.is_empty()
        || !is_same(&house)
            && !words::is_independent(&house)
            && (words::is_role(more[0]) || words::is_plain_talk(&house));
    (!named && !odd).then_some((names, house, mails))
}

/// `*Ann Bee* _North College_ ann@x.org`: the type alone tells the name from
/// what follows it.
fn bold_name(items: &mut Vec<Item>) {
    let mut at = 0;
    while at < items.len().min(40) {
        at += 1;
        let Some(line) = items[at - 1].line().filter(|l| l.heading.is_none()) else {
            continue;
        };
        let Some((Inline::Strong(name), rest)) = line.body.split_first() else {
            continue;
        };
        let (name, rest) = (plain(name), plain(rest));
        let apart = rest.starts_with(|c: char| c.is_whitespace() || c == text::GAP);
        let rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == text::GAP);
        let styled = matches!(
            line.body
                .iter()
                .skip(1)
                .find(|i| !text::is_blank(std::slice::from_ref(i))),
            Some(Inline::Emph(_))
        );
        let house = words::emails(rest).1;
        let fits = apart
            && styled
            && is_full_name(name.trim())
            && rest.starts_with(char::is_alphanumeric)
            && (rest.contains('@') || !is_full_name(&house))
            && !words::is_plain_talk(&house);
        if fits {
            let len = plain(&line.body).len() - rest.len();
            part_item(items, at - 1, len);
            items[at - 1].row = Some(true);
            items[at].row = Some(false);
        }
    }
}

/// `Ann Bee / North College` in two rows or more
fn slashed(items: &mut Vec<Item>) {
    let halves = |i: &Item| {
        let text = i
            .line()
            .filter(|l| l.heading.is_none())
            .map(|l| plain(&l.body))?;
        let (name, house) = text.split_once(" / ")?;
        let house = house.trim();
        let fits = is_full_name(name.trim())
            && !house.contains(" / ")
            && (words::is_place(house) || words::is_firm(house) || words::is_own_house(house));
        fits.then_some(name.len() + 3)
    };
    let rows: Vec<(usize, usize)> = (0..items.len().min(40))
        .filter_map(|at| Some((at, halves(&items[at])?)))
        .collect();
    if rows.len() < 2 {
        return;
    }
    for (at, len) in rows.into_iter().rev() {
        part_item(items, at, len);
        items[at].row = Some(true);
        items[at + 1].row = Some(false);
        if let What::Line(line) = &mut items[at].what {
            text::trim_end(&mut line.body, &['/', ' ']);
        }
    }
}

/// `(corresponding author)` on a line of its own below somebody's name.
fn roles_below(items: &mut Vec<Item>) {
    let mut at = 1;
    while at < items.len() {
        let text = items[at].text();
        let bare = text.trim_matches(|c: char| !c.is_alphanumeric());
        let says = words::says_corresponding(bare)
            && text::count(bare) <= 2
            && !text.contains(['@', ':', '*', '†', '✉'])
            && items[at].line().is_some_and(|l| l.heading.is_none());
        let own = |i: &Item| i.par == items[at].par && i.cell == items[at].cell;
        let name = |i: &Item| {
            let line = i
                .line()
                .map(|l| people::persons(&l.body))
                .unwrap_or_default();
            matches!(line.as_slice(), [one] if one.author.name.contains(' ')
                && words::is_name(&one.author.name)
                && !words::is_place(&one.author.name))
        };
        let above = items[..at].iter().rposition(name).filter(|_| says);
        let Some(who) = above.filter(|&a| items[a..at].iter().all(own)) else {
            at += 1;
            continue;
        };
        let said = format!(" ({bare})");
        items.remove(at);
        if let What::Line(line) = &mut items[who].what {
            line.body.push(Inline::Text(said));
        }
    }
}

/// `Université de Mérac – Année 2020-2021`: a house, and when.
fn with_years(items: &mut Vec<Item>) {
    let mut at = 0;
    while at < items.len().min(24) {
        let line = items[at].line().filter(|l| l.heading.is_none());
        let line = line.map(|l| plain(&l.body)).unwrap_or_default();
        let found = [" – ", " — ", " - ", " · ", " | "]
            .iter()
            .find_map(|s| Some((line.rsplit_once(s)?.0.len(), line.rsplit_once(s)?)));
        // `Universiteit Oostwijk, 30 juni 2017`
        let found = found.or_else(|| {
            let (house, when) = line.rsplit_once(", ")?;
            if words::date(when).is_none() && !words::is_season(when) {
                return None;
            }
            let alone = tokens(when).len() > 1 || !house.contains(',');
            alone.then_some((house.len(), (house, when)))
        });
        at += 1;
        let Some((len, (house, when))) = found else {
            continue;
        };
        let year = when.contains(|c: char| c.is_ascii_digit())
            && tokens(when).len() <= 5
            && (words::date(when).is_some()
                || words::is_season(when)
                || words::beside_place(when) == Some(words::Beside::Paper));
        let bare = !house.contains(|c: char| c.is_ascii_digit() || matches!(c, ':' | '.'));
        if year && bare && words::is_place(house) && !words::is_kind_of_text(house) {
            let sign = line[len..].find(when).unwrap_or(1);
            part_item(items, at - 1, len + sign);
            if let What::Line(line) = &mut items[at - 1].what {
                text::trim_end(&mut line.body, &['·', '|', '—', '–', '-', ',', ' ']);
            }
            at += 1;
        }
    }
}

/// `12 March 2026, Ann Bee`, `Ann Bee – March 12, 2026`: who and when are two
/// lines. What the template was told as the date is one, whatever it says.
pub fn beside_a_date(items: &mut Vec<Item>, known: &Known) {
    const SIGNS: &[char] = &['·', '|', '—', '–', '-', ',', ' '];
    let when = |t: &str| {
        let t = t.trim();
        t == known.date && !t.is_empty()
            || tokens(t).len() > 1 && tokens(t).len() <= 5 && words::date(t).is_some()
    };
    let who = |t: &str| {
        let t = t.trim();
        let told = known.told.iter().chain(&known.authors).any(|n| n == t);
        told || t.contains(' ') && words::is_name(t) && !words::is_place(t)
    };
    let mut at = 0;
    while at < items.len().min(24) {
        let line = items[at].line().filter(|l| l.heading.is_none());
        let line = line.map(|l| plain(&l.body)).unwrap_or_default();
        at += 1;
        if line.chars().count() > 120 || !line.contains(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let cuts = [" – ", " — ", " - ", " · ", " | ", ", "];
        let mut cuts = cuts.iter().flat_map(|s| line.match_indices(s));
        let found = cuts.find(|(from, sign)| {
            let (first, second) = (&line[..*from], &line[from + sign.len()..]);
            when(first) && who(second) || who(first) && when(second)
        });
        let Some((from, sign)) = found else { continue };
        part_item(items, at - 1, from + sign.len());
        if let What::Line(line) = &mut items[at - 1].what {
            text::trim_end(&mut line.body, SIGNS);
        }
        at += 1;
    }
}

/// `УДК 582.29 О. П. Гнатюк`: the number and the name on one line.
fn behind_codes(items: &mut Vec<Item>) {
    let mut at = 0;
    while at < items.len().min(12) {
        let text = items[at].text();
        let mut words = text.split(' ');
        let sign = words.next().unwrap_or_default().trim_end_matches(':');
        let number = words.next().unwrap_or_default();
        let digits = number.starts_with(|c: char| c.is_ascii_digit());
        let from = text.find(number).map_or(0, |i| i + number.len());
        let rest = text[from..].trim_start();
        let name = rest.split(',').next().unwrap_or_default();
        if ["УДК", "UDC", "UDK", "ББК", "CDU", "UKD"].contains(&sign)
            && digits
            && !rest.is_empty()
            && words::is_name(name)
        {
            part_item(items, at, from);
            at += 1;
        }
        at += 1;
    }
}

/// `From: Ann Bee, North College` in a memorandum, which has a `To:`, too.
fn memo(items: &mut Vec<Item>) {
    let word = |i: &Item| {
        let text = i.text();
        let (word, rest) = text.split_once(':')?;
        (!rest.trim().is_empty()).then(|| word.trim().to_lowercase())
    };
    const TO: &[&str] = &["to", "an", "à", "para", "a"];
    const FROM: &[&str] = &["from", "von", "de", "da"];
    let has = |list: &[&str]| {
        items
            .iter()
            .position(|i| word(i).is_some_and(|w| list.contains(&w.as_str())))
    };
    let (Some(_), Some(from)) = (has(TO), has(FROM)) else {
        return;
    };
    if let What::Line(line) = &mut items[from].what {
        let len = plain(&line.body).find(':').map_or(0, |at| at + 1);
        page::cut_start(&mut line.body, len);
        text::trim_start(&mut line.body, &[':', ' ']);
        line.body.insert(0, Inline::Text("By: ".into()));
    }
    // `Ann Bee, P.E., Geotechnical Group`: one person and where she works.
    let line = items[from]
        .line()
        .map(|l| plain(&l.body))
        .unwrap_or_default();
    let mut at = "By: ".len();
    for (n, part) in line[at..].split(", ").enumerate() {
        let person = if n == 0 {
            words::is_name(words::without_title(part))
        } else {
            words::is_degree(part)
        };
        if !person {
            let house = words::is_group(part) || words::is_unit(part);
            if n > 0 && house && !part.contains(" and ") {
                part_item(items, from, at);
                if let What::Line(line) = &mut items[from].what {
                    text::trim_end(&mut line.body, &[',', ' ']);
                }
            }
            return;
        }
        at += part.len() + 2;
    }
}

/// The university in the middle below a row of authors, who each have a
/// department: it is that of all.
fn house_below(items: &mut [Item], tags: &[Tag]) {
    let house = |t: &str| {
        let t = t.to_lowercase();
        [
            "universi",
            "institute of technology",
            "polytech",
            "college",
            "hochschule",
        ]
        .iter()
        .any(|h| t.contains(h))
    };
    let place = |i: usize| tags[i] == Tag::Place && items[i].line().is_some();
    let Some(at) = (1..items.len()).find(|&i| {
        place(i) && items[i].cell.is_none() && house(&items[i].text()) && !items[i].used
    }) else {
        return;
    };
    // `Ann Bee \ Department of Rivets` in a paragraph each, one below another
    let row = items[..at].iter().rev().find(|i| i.line().is_some());
    let row = row.is_some_and(|i| i.cell.is_some());
    let people = |i: usize| matches!(tags[i], Tag::Names | Tag::Place | Tag::Contact);
    let above = |&i: &usize| match row {
        true => items[i].line().is_none() || items[i].cell.is_some(),
        false => people(i) && items[i].cell.is_none() && items[i].par != items[at].par,
    };
    let mut cells: Vec<(usize, Option<usize>)> = Vec::new();
    for i in (0..at).rev().take_while(above) {
        // Without cells each name begins a person.
        let person = || (0..=i).rev().find(|&n| tags[n] == Tag::Names);
        let Some(cell) = items[i].cell.or((!row).then(person).flatten()) else {
            continue;
        };
        if !cells.iter().any(|(c, _)| *c == cell) {
            cells.push((cell, None));
        }
        let slot = cells.iter_mut().find(|(c, _)| *c == cell);
        if let Some((_, slot)) = slot.filter(|_| place(i)) {
            slot.get_or_insert(i);
        }
    }
    let units: Option<Vec<usize>> = cells.iter().map(|(_, i)| *i).collect();
    let own = |i: &usize| {
        let text = items[*i].text();
        words::is_unit(&text) && !house(&text) && !text.contains(',')
    };
    let Some(units) = units.filter(|u| u.len() > 1 && u.iter().all(own)) else {
        return;
    };
    // Each of them stands right below a name.
    let named = |&i: &usize| i > 0 && tags[i - 1] == Tag::Names;
    if !row && !units.iter().all(named) {
        return;
    }
    let mut tail = vec![Inline::Text(", ".into())];
    tail.extend(items[at].line().map(|l| l.body.clone()).unwrap_or_default());
    for i in units {
        if let What::Line(line) = &mut items[i].what {
            line.body.extend(tail.iter().cloned());
        }
    }
    items[at].used = true;
}

/// `Kestrel Student Team, North College` over the title: whose house the paper
/// comes from, not what kind of paper it is.
fn is_house(look: &tags::Look) -> bool {
    let text = &look.text;
    look.place
        && look.lead.is_none()
        && (2..=12).contains(&look.count)
        && !text.contains([':', '(', '/'])
        && !text.contains(|c: char| c.is_ascii_digit())
        && !words::is_kind_of_text(text)
        && !words::is_about_text(text)
        && text
            .split([',', '·', '|'])
            .all(|p| !words::is_kind_of_text(p.trim()))
}

/// Footnotes on an address are thanks, and may hold an e-mail.
fn notes_on_places(front: &mut ir::Front, items: &[Item], tags: &[Tag]) {
    for (item, tag) in items.iter().zip(tags) {
        if !item.used || !matches!(tag, Tag::Place | Tag::Contact) {
            continue;
        }
        for inline in item.line().map(|l| l.body.as_slice()).unwrap_or_default() {
            if let Inline::Footnote { body, .. } = inline {
                front.thanks.push(text::footnote_text(body));
            }
        }
    }
}

/// Whether each house stands over its people: `North College`, `Ann Bee`,
/// `Lamp Institute`, `Cid Dee`.
fn places_over(items: &[Item], tags: &[Tag]) -> bool {
    let mut runs: Vec<Tag> = Vec::new();
    for (item, tag) in items.iter().zip(tags) {
        let marked = || item.line().is_some_and(|l| !text::is_blank(&l.body));
        if matches!(tag, Tag::Names | Tag::Place) && marked() {
            if item.cell.is_some() {
                return false;
            }
            let bare = item.line().map(|l| page::marked_parts(&l.body));
            if bare.is_some_and(|parts| parts.iter().any(|(mark, _)| mark.is_some())) {
                return false;
            }
            if runs.last() != Some(tag) {
                runs.push(*tag);
            }
        } else if matches!(tag, Tag::Contact | Tag::Note) {
            return false;
        }
    }
    runs.len() > 3 && runs[0] == Tag::Place && runs.last() == Some(&Tag::Names)
}

/// Everybody that the page names, with their addresses and notes.
fn crowd(
    front: &mut ir::Front,
    items: &mut [Item],
    looks: &[tags::Look],
    tags: &[Tag],
    known: &Known,
    block: Option<&block::Block>,
) -> People {
    let mut people = People::default();
    let mut groups: Vec<Group> = Vec::new();
    let mut mails: Vec<Mails> = Vec::new();
    let mut open: Option<Open> = None;
    let mut last: Option<usize> = None;

    let writes = contact_lines(items, looks, tags);
    if let Some(block) = block {
        for (unit, who) in block.units.iter().zip(block::ranges(block)) {
            people.persons.extend(unit.who.iter().cloned());
            let item = &items[unit.at];
            groups.push(Group {
                who: who.clone(),
                spot: item.spot.clone(),
                par: item.par,
                at: unit.at,
                cell: item.cell,
                parts: Vec::new(),
            });
            for post in &unit.posts {
                page::note(&mut people, &who, post);
            }
            if !unit.mails.is_empty() {
                mails.push(Mails {
                    who: who.clone(),
                    list: unit.mails.clone(),
                });
            }
        }
        let all = 0..people.persons.len();
        for (unit, who) in block.units.iter().zip(block::ranges(block)) {
            for line in unit.places.iter().flat_map(|p| words::places(p)) {
                people.affiliations.push(words::affiliation(&line));
                people.ids.push(Vec::new());
                let who = if block.shared {
                    all.clone()
                } else {
                    who.clone()
                };
                // `Huttenet (first and second author)`
                if let Some((place, nth)) = words::ordinals(&line) {
                    if nth.iter().all(|n| all.contains(n)) {
                        let at = people.affiliations.len() - 1;
                        people.affiliations[at] = words::affiliation(place);
                        for n in nth {
                            people.persons[n].author.affiliations.push(at);
                        }
                        continue;
                    }
                }
                people.groups.push((who, people.affiliations.len() - 1));
            }
        }
        block.used.iter().for_each(|&at| items[at].used = true);
    }
    // All names first: an address may stand above, or in another column.
    for at in 0..items.len() {
        if tags[at] != Tag::Names || items[at].used || writes[at] {
            continue;
        }
        let Some(line) = items[at].line() else {
            continue;
        };
        if looks[at].head.is_some_and(|(_, bare)| bare) {
            items[at].used = true;
            continue;
        }
        let from = people.persons.len();
        let towns = !tags.contains(&Tag::Place) && people::bracketed(&looks[at].text).is_some();
        if looks[at].names < 0.9 || towns {
            if let Some(found) = people::byline(&looks[at].text) {
                bylines(&mut people, found, &line.body);
                let item = &items[at];
                groups.push(Group {
                    who: from..people.persons.len(),
                    spot: item.spot.clone(),
                    par: item.par,
                    at,
                    cell: item.cell,
                    parts: Vec::new(),
                });
                items[at].used = true;
                last = Some(at);
                continue;
            }
        }
        let mut body = line.body.clone();
        page::without_head(&mut body);
        let line = page::Line::of(body);
        let split = text::split(&line.body, &|c| c == text::GAP, false);
        let split: Vec<Inlines> = split.into_iter().filter(|p| !text::is_blank(p)).collect();
        let mut parts = Vec::new();
        let whole = people::persons(&line.body);
        let each: Vec<usize> = split.iter().map(|p| people::persons(p).len()).collect();
        if each.iter().sum::<usize>() == whole.len() {
            parts = each;
        }
        // The page may list everybody twice, the second time with marks.
        let known: Vec<Option<usize>> = whole
            .iter()
            .map(|p| {
                let name = fold_words(&p.author.name);
                people
                    .persons
                    .iter()
                    .position(|o| fold_words(&o.author.name) == name)
                    .or_else(|| {
                        // `A. Bee` in a note, after Ann Bee over it.
                        let short = p.author.name.split_whitespace().next()?.ends_with('.');
                        let mut same = (0..people.persons.len()).filter(|&i| {
                            let full = &people.persons[i].author.name;
                            let first = |n: &str| fold(n).chars().next();
                            words::mentions(&p.author.name, full)
                                && first(full) == first(&p.author.name)
                                && !full
                                    .split_whitespace()
                                    .next()
                                    .is_some_and(|w| w.ends_with('.'))
                        });
                        let one = same.next().filter(|_| short)?;
                        same.next().is_none().then_some(one)
                    })
            })
            .collect();
        let again = !known.is_empty() && known.iter().all(Option::is_some);
        // The same people once more in Latin letters.
        let other = !again
            && whole.len() == people.persons.len()
            && whole.iter().zip(&people.persons).all(|(b, a)| {
                let plain = |c: char| c.is_ascii_alphabetic();
                people::is_latin(&b.author.name) && !a.author.name.contains(plain)
            });
        if other {
            for (new, old) in whole.iter().zip(&mut people.persons) {
                old.author.name = format!("{} ({})", old.author.name, new.author.name);
            }
            items[at].used = true;
            continue;
        }
        // `Rio MINASE` right below 水無瀬 理緒 is the same person.
        let below = |p: &people::Person| {
            let spot = items[at].spot.as_ref()?;
            let group = groups.iter().find(|g| {
                let above = g.spot.as_ref();
                g.who.len() == 1 && above.is_some_and(|s| spot.below(s) && spot.size < s.size)
            })?;
            let old = &people.persons.get(group.who.start)?.author.name;
            let foreign = !old.contains(|c: char| c.is_ascii_alphabetic());
            (foreign && people::is_latin(&p.author.name)).then_some(group.who.start)
        };
        if let ([one], false) = (whole.as_slice(), again) {
            if let Some(old) = below(one) {
                let name = &mut people.persons[old].author.name;
                *name = format!("{name} ({})", one.author.name);
                items[at].used = true;
                continue;
            }
        }
        if again {
            for (person, at) in whole.into_iter().zip(known.iter().flatten()) {
                let old = &mut people.persons[*at];
                old.marks.extend(person.marks);
                old.author.email = old.author.email.take().or(person.author.email);
                old.author.orcid = old.author.orcid.take().or(person.author.orcid);
                old.author.note = old.author.note.take().or(person.author.note);
            }
        } else {
            people.persons.extend(whole);
        }
        let mut to = people.persons.len();
        let from = match (again, known.first(), known.last()) {
            (true, Some(Some(a)), Some(Some(b))) if a <= b => {
                to = b + 1;
                *a
            }
            _ => from,
        };
        if from == to || again && known.len() != to - from {
            items[at].used = true;
            continue;
        }
        items[at].used = true;
        let item = &items[at];
        // A list that runs over several lines.
        let goes_on = last.is_some_and(|l| {
            let before = &items[l];
            let between = l + 1..at;
            before.cell == item.cell
                && between.clone().all(|i| {
                    let word = looks[i].text.trim().to_lowercase();
                    tags[i] == Tag::Names || ["and", "und", "et", "y", "&"].contains(&word.as_str())
                })
                && (before.par == item.par || near(before, item))
        });
        match groups.last_mut().filter(|_| goes_on) {
            Some(group) => {
                group.who.end = to;
                group.at = at;
                group.parts.clear();
                if let (Some(a), Some(b)) = (&mut group.spot, &item.spot) {
                    a.x.start = a.x.start.min(b.x.start);
                    a.x.end = a.x.end.max(b.x.end);
                }
            }
            None => groups.push(Group {
                who: from..to,
                spot: item.spot.clone(),
                par: item.par,
                at,
                cell: item.cell,
                parts,
            }),
        }
        last = Some(at);
    }
    if people.persons.is_empty() {
        if front.authors.is_empty() {
            return people;
        }
        // The template told who they are; the page may tell more.
        let authors = front.authors.iter().cloned();
        people.persons = authors
            .map(|mut author| {
                author.affiliations.clear();
                people::Person {
                    author,
                    ..Default::default()
                }
            })
            .collect();
        groups.push(Group {
            who: 0..people.persons.len(),
            spot: None,
            par: 0,
            at: 0,
            cell: None,
            parts: Vec::new(),
        });
    }

    let marked_names = people.persons.iter().any(|p| !p.marks.is_empty());
    let below = !marked_names && places_over(items, tags);
    let title = tags.iter().position(|t| *t == Tag::Title).unwrap_or(0);
    let mut letterhead: Vec<usize> = Vec::new();
    let mut house: Vec<usize> = Vec::new();
    for at in 0..items.len() {
        let tag = tags[at];
        let item = &items[at];
        let Some(line) = item.line().filter(|_| !item.used) else {
            if item.line().is_none() {
                open = None;
            }
            continue;
        };
        if writes[at] {
            items[at].used = write_to(&mut people, &line.body.clone(), &mut mails);
            open = None;
            continue;
        }
        // In a column beside the title the names come first.
        let named = groups.iter().any(|g| g.at < at);
        let own = marked_names
            && looks[at].mark.as_ref().is_some_and(|m| {
                let mut marks = people.persons.iter().flat_map(|p| &p.marks);
                marks.any(|o| o == m)
            });
        if tag == Tag::Place && at < title && !named && !own {
            // The head of the letter: whose place it is shows at the end.
            letterhead.push(at);
            continue;
        }
        if tag == Tag::Label && at < title && is_house(&looks[at]) {
            house.push(at);
            continue;
        }
        if !matches!(tag, Tag::Place | Tag::Contact | Tag::Note) {
            // At the foot of the page there may be more about them.
            let used = page::marked_contact(&mut people, line, &mut mails);
            items[at].used = used;
            continue;
        }
        if looks[at].head.is_some_and(|(_, bare)| bare) {
            // `* Corresponding author` and nothing else.
            let carried = looks[at]
                .mark
                .as_ref()
                .is_some_and(|m| people.persons.iter().any(|p| p.marks.contains(m)));
            if carried && words::says_corresponding(&looks[at].text) {
                for (mark, part) in page::marked_parts(&line.body.clone()) {
                    page::marked(&mut people, mark, part, &mut mails);
                }
            }
            items[at].used = true;
            open = None;
            continue;
        }
        let owner = match below {
            true => groups.iter().position(|g| g.at > at),
            false => None,
        };
        let owner = owner.unwrap_or_else(|| self::owner(&groups, item, at, items));
        let who = groups[owner].who.clone();
        let mut post = None;
        let used = match tag {
            Tag::Place
                if words::is_post(&looks[at].text)
                    && !looks[at].place
                    && (looks[at].mark.is_none()
                        || !words::is_own_house(text::plain_no_marks(&line.body).trim()))
                    && signs_too(&looks[at].text).is_none() =>
            {
                let text = looks[at].text.clone();
                page::note(&mut people, &who, &text)
            }
            // Below one person it is about that person.
            Tag::Note
                if groups[owner].cell == item.cell
                    && looks[at].count <= 8
                    && looks[at].mark.is_none()
                    && words::is_status(&looks[at].text) =>
            {
                let text = looks[at].text.clone();
                page::note(&mut people, &who, &text)
            }
            Tag::Place => place(
                &mut people,
                &groups[owner],
                item,
                &without_post(&mut post, &line.body),
                marked_names,
                &mut open,
                &mut mails,
            ),
            Tag::Contact => {
                open = None;
                reach(
                    &mut people,
                    &who,
                    &line.body.clone(),
                    &looks[at],
                    &mut mails,
                )
            }
            _ => {
                open = None;
                remark(
                    front,
                    &mut people,
                    &line.body.clone(),
                    &looks[at],
                    &mut mails,
                )
            }
        };
        if let Some(post) = post.filter(|_| used) {
            page::note(&mut people, &who, &post);
        }
        items[at].used = used;
    }

    let homeless = people.groups.is_empty()
        && people.ids.iter().all(Vec::is_empty)
        && people
            .persons
            .iter()
            .all(|p| p.author.affiliations.is_empty());
    // Nor does a collaboration work in one house.
    let group = |p: &people::Person| words::is_group(&p.author.name);
    let homeless = homeless && !people.persons.iter().all(group);
    if letterhead.is_empty() {
        letterhead = house;
    }
    if homeless && !letterhead.is_empty() && front.affiliations.is_empty() {
        // `NC-2026-031` is no part of the address.
        let number = |t: &str| !t.contains(' ') && t.contains(|c: char| c.is_ascii_digit());
        letterhead.retain(|&i| !number(&items[i].text()));
        let text: Vec<String> = letterhead.iter().map(|&i| items[i].text()).collect();
        let a = people.affiliation(words::affiliation(&text.join(", ")), Vec::new());
        people.groups.push((0..people.persons.len(), a));
        letterhead.iter().for_each(|&i| items[i].used = true);
    }

    for Mails { who, list } in mails {
        for mail in people.mails(list, None) {
            // `foldbench@x.org` of the paper about FOLDBENCH is nobody's own.
            let local = mail.split('@').next().unwrap_or_default().to_lowercase();
            if people.persons.len() > 1 && tokens(&plain(&front.title)).contains(&local) {
                people.asides.push(mail);
                continue;
            }
            let free: Vec<usize> = who
                .clone()
                .filter(|&i| {
                    let person = people.persons.get(i);
                    person.is_some_and(|p| p.author.email.is_none())
                })
                .collect();
            match free.as_slice() {
                [one] if who.len() == 1 || people.persons.len() == 1 => {
                    people.persons[*one].author.email = Some(mail);
                }
                _ => people.open.push(mail),
            }
        }
    }
    // `the second one (corresponding author), E-mail: …` in a longer note.
    for look in looks.iter().filter(|l| words::says_corresponding(&l.text)) {
        for part in look.text.split([';', '；', '。']) {
            let part = words::says_corresponding(part).then(|| fold_words(part));
            let Some(part) = part else { continue };
            let mut named = people.persons.iter_mut().filter(|p| {
                let name = p.author.name.split([',', '(']).next().unwrap_or_default();
                let name = fold_words(words::without_title(name));
                !name.is_empty() && part.contains(&name)
            });
            if let (Some(one), None) = (named.next(), named.next()) {
                one.author.corresponding = true;
            }
        }
    }
    // `∗` that no line explains, behind those who alone have an address.
    let star = |p: &people::Person| p.marks.iter().any(|m| m == "*");
    let alone = (people.persons.iter()).all(|p| star(p) == p.author.email.is_some());
    let told = |l: &tags::Look| l.text.starts_with(['*', '∗', '⁎']);
    let stars = people.persons.iter().filter(|p| star(p)).count();
    if (1..people.persons.len()).contains(&stars)
        && !people.persons.iter().any(|p| p.author.corresponding)
        && alone
        && !looks.iter().any(told)
    {
        for person in people.persons.iter_mut().filter(|p| star(p)) {
            person.author.corresponding = true;
            person.marks.retain(|m| m != "*");
        }
    }
    // `✉` behind every name is only a sign for the address.
    let says = |l: &tags::Look| words::says_corresponding(&l.text);
    if people.persons.len() > 1
        && people.persons.iter().all(|p| p.author.corresponding)
        && !looks.iter().any(says)
    {
        for person in &mut people.persons {
            person.author.corresponding = false;
        }
    }
    // Those who are left at the end go by the pattern.
    for domain in std::mem::take(&mut people.patterns) {
        for person in people
            .persons
            .iter_mut()
            .filter(|p| p.author.email.is_none())
        {
            let name = person
                .author
                .name
                .split([',', '('])
                .next()
                .unwrap_or_default();
            if name.contains(['\'', '’', '‘']) {
                // Nobody can say how this is spelt in an address.
                people.asides.push(format!("[first].[last]@{domain}"));
                continue;
            }
            let words = tokens(&fold(words::without_title(name)));
            if let (Some(first), Some(last)) = (words.first(), words.last()) {
                person.author.email = Some(format!("{first}.{last}@{domain}"));
            }
        }
    }
    page::merge_same(&mut people);
    data::notes(&mut people);
    // A second mark for the footnote of somebody before.
    people.share();
    for person in &mut people.persons {
        person.marks.retain(|m| !m.starts_with("note "));
    }
    // Spelling of names as the author gave them to the PDF.
    for person in &mut people.persons {
        let name = fold(&person.author.name);
        if let Some(same) = known.authors.iter().find(|n| fold(&squeeze(n)) == name) {
            person.author.name = squeeze(same);
        }
    }
    people.once();
    people
}

/// `Associate professor. Department of Economics, …`: the post goes to
/// `post`, the rest is the place.
fn without_post(post: &mut Option<String>, body: &Inlines) -> Inlines {
    let line = plain(body);
    let line = line.trim_start();
    let cut = line.match_indices(". ").map(|(at, _)| at).find(|&at| {
        let (before, after) = (&line[..at], &line[at + 2..]);
        words::is_post(before)
            && !words::is_place(before)
            && tokens(before).len() <= 6
            && words::is_place(after)
            && !words::is_post(after)
    });
    let mut body = body.clone();
    if let Some(at) = cut {
        *post = Some(line[..at].to_string());
        text::trim_start(&mut body, &[]);
        page::cut_start(&mut body, at + 2);
        text::trim_start(&mut body, &[]);
    }
    body
}

/// Text under `Correspondence`: who it is, and the address. Returns whether
/// nothing else is said.
pub fn write_to(people: &mut People, body: &Inlines, mails: &mut Vec<Mails>) -> bool {
    let (found, rest) = line_mails(body);
    let rest = squeeze(&rest);
    let who: Vec<usize> = (0..people.persons.len())
        .filter(|&i| people::refers(&rest, &people.persons[i].author.name))
        .collect();
    for &i in &who {
        let author = &mut people.persons[i].author;
        author.corresponding = true;
        if let ([mail], [_]) = (found.as_slice(), who.as_slice()) {
            author.email = Some(mail.clone());
        }
    }
    if found.is_empty() && who.is_empty() && words::is_street(&rest) {
        // `P.O. Box 7, Kisoro` under `Corresponding author`
        people.asides.push(rest);
        return true;
    }
    if who.is_empty() {
        page::corresponding(people, &found);
    }
    if who.len() != 1 || found.len() != 1 {
        mails.push(Mails::anybody(found));
    }
    let named: Vec<String> = who
        .iter()
        .flat_map(|&i| tokens(&people.persons[i].author.name))
        .collect();
    let more = tokens(&rest)
        .into_iter()
        .filter(|w| !named.contains(w) && w.chars().count() > 1);
    more.count() <= 4 * who.len().max(1)
}

/// `first.last@x.org`, where everybody has to put in his own name.
fn pattern(line: &str) -> Option<String> {
    let lower = line.to_lowercase();
    let word = |w: &str| ["first", "firstname", "given", "vorname", "prenom"].contains(&w);
    let (local, domain) = lower.split_once('@')?;
    let local = local.split_whitespace().last()?;
    let local: String = local.chars().filter(|c| !"[]{}<>()".contains(*c)).collect();
    let (first, last) = local.split_once('.')?;
    let fits =
        word(first) && ["last", "lastname", "family", "surname", "nachname", "nom"].contains(&last);
    let domain: String = domain
        .chars()
        .take_while(|c| c.is_alphanumeric() || ".-".contains(*c))
        .collect();
    (fits && domain.contains('.')).then(|| domain.trim_end_matches('.').to_string())
}

/// Takes in people whom a sentence names with their places. The names come
/// as plain text; their marks and notes are still in the line.
fn bylines(people: &mut People, found: Vec<(String, String)>, line: &Inlines) {
    let marked = people::persons(line);
    for (name, place) in found {
        let name = name.trim_end_matches(people::is_symbol_char).to_string();
        let name = name.trim_end().to_string();
        // The note of `Ann Bee, LL.M. (Oslo)*, Bonn` may stand with less of it.
        let of_name = |p: &&people::Person| {
            let (all, part) = (fold_words(&name), fold_words(&p.author.name));
            all == part || p.author.name.contains(' ') && all.starts_with(&part)
        };
        let seen = marked.iter().find(of_name).cloned();
        let (mails, place) = words::emails(&place);
        let place = page::without_empty(&place);
        let place = place.trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';'));
        // `Ann Bee (Matr.-Nr. 448812)`
        let role = words::is_role(place) && !words::is_place(place);
        let code = words::is_person_code(place) || role;
        let mut home = Vec::new();
        if !place.is_empty() && !code {
            home.push(people.affiliation(words::affiliation(place), Vec::new()));
        }
        // A list in the margin may say more about those named above.
        let same = |p: &people::Person| fold_words(&p.author.name) == fold_words(&name);
        let at = people.persons.iter().position(same).unwrap_or_else(|| {
            people.persons.push(people::Person::default());
            people.persons.len() - 1
        });
        let seen = seen.unwrap_or_default();
        people.persons[at].marks.extend(seen.marks);
        let author = &mut people.persons[at].author;
        author.note = author.note.take().or(seen.author.note);
        if role {
            guard::add_note(author, place);
        }
        author.orcid = author.orcid.take().or(seen.author.orcid);
        author.name = name;
        author.affiliations.extend(home);
        author.email = author.email.take().or(mails.into_iter().next());
    }
}

/// `North College (Bee, Dee); Old Museum (Fay)` or `A. Bee (a@x.org), North
/// College; C. Dee, Old Museum`: the names tell who works where.
fn by_name(people: &mut People, line: &str) -> bool {
    // `{ann.bee, cid.dee}@x.org`
    if line.contains('{') {
        return false;
    }
    // `Uzor: North College. van der Heijden: South College.`
    let keyed: Vec<usize> = people
        .persons
        .iter()
        .filter_map(|p| {
            let name = p.author.name.split([',', '(']).next()?.trim();
            let family = name.split_whitespace().last()?;
            let at = line.find(&format!("{family}: "))?;
            Some(line[..at].rfind(['.', ';']).map_or(0, |i| i + 1))
        })
        .collect();
    if keyed.len() > 1 {
        let mut cuts = keyed;
        cuts.sort_unstable();
        cuts.dedup();
        let ends = cuts.iter().skip(1).copied().chain([line.len()]);
        let parts: Vec<&str> = cuts.iter().zip(ends).map(|(&a, b)| &line[a..b]).collect();
        let mut found = Vec::new();
        for part in parts {
            let Some((who, place)) = part.split_once(": ") else {
                return false;
            };
            // `Bee, Dee: North College.`
            let who: Vec<usize> = (0..people.persons.len())
                .filter(|&i| words::mentions(who, &people.persons[i].author.name))
                .collect();
            let (mails, place) = words::emails(place);
            let place = place.trim().trim_end_matches(['.', ';', ',', ' ']);
            match !who.is_empty() && words::is_place(place) && mails.len() < 2 {
                true => found.push((who, place.to_string(), mails)),
                false => return false,
            }
        }
        for (who, place, mails) in found {
            let a = people.affiliation(words::affiliation(&place), Vec::new());
            for &one in &who {
                people.persons[one].author.affiliations.push(a);
            }
            let author = &mut people.persons[who[0]].author;
            author.email = author.email.take().or(mails.into_iter().next());
        }
        return true;
    }
    let head = words::head_prefix(line).filter(|_| line.contains(';'));
    let line = head.map_or(line, |(_, at)| &line[at..]);
    let parts: Vec<&str> = line
        .split(';')
        .map(|p| p.trim().trim_end_matches('.'))
        .filter(|p| !p.is_empty())
        .collect();
    let mut found: Vec<(Vec<usize>, String, Option<String>)> = Vec::new();
    for part in parts {
        let behind = part.strip_suffix(')').and_then(|p| p.rsplit_once('('));
        if let Some((place, names)) = behind {
            let who: Vec<usize> = (0..people.persons.len())
                .filter(|&i| people::refers(names, &people.persons[i].author.name))
                .collect();
            let count = names.split([',', '&']).count();
            if !who.is_empty() && who.len() >= count && !part.contains('@') {
                found.push((who, place.trim().to_string(), None));
                continue;
            }
        }
        let front = part.split([',', '(', ':']).next().unwrap_or(part);
        let who = people.persons.iter().position(|p| {
            let name = p.author.name.split([',', '(']).next().unwrap_or_default();
            fold_words(front) == fold_words(name)
        });
        let Some(who) = who else {
            return false;
        };
        let (mails, rest) = words::emails(&part[front.len()..]);
        let place = rest.replace("()", "").replace("( )", "");
        let place = place
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_string();
        if place.is_empty() || words::says_corresponding(&place) {
            return false;
        }
        found.push((vec![who], place, mails.into_iter().next()));
    }
    let any = !found.is_empty();
    for (who, place, mail) in found {
        let a = people.affiliation(words::affiliation(&place), Vec::new());
        for i in who {
            let person = &mut people.persons[i];
            if !person.author.affiliations.contains(&a) {
                person.author.affiliations.push(a);
            }
            if person.author.email.is_none() {
                person.author.email = mail.clone();
            }
        }
    }
    any
}

/// Whether one line stands right below another.
fn near(a: &Item, b: &Item) -> bool {
    match (&a.spot, &b.spot) {
        (Some(p), Some(q)) => {
            p.page == q.page
                && q.y.start > p.y.start
                && q.y.start - p.y.end < p.size * 2.2
                && (p.size - q.size).abs() < 0.05
        }
        _ => b.par == a.par + 1,
    }
}

/// The names that a line belongs to: those in its cell, or right above it.
fn owner(groups: &[Group], item: &Item, at: usize, items: &[Item]) -> usize {
    let cell = item.cell.and_then(|c| {
        let above = groups.iter().rposition(|g| g.cell == Some(c) && g.at < at);
        above.or_else(|| groups.iter().position(|g| g.cell == Some(c)))
    });
    if let Some(found) = cell {
        return found;
    }
    // The name in the cell to the left.
    if let (Some(cell), Some(spot)) = (item.cell, &item.spot) {
        let top = items
            .iter()
            .filter(|i| i.cell == Some(cell))
            .filter_map(|i| i.spot.as_ref())
            .map(|s| s.y.start)
            .fold(spot.y.start, f64::min);
        let beside = groups.iter().rposition(|g| {
            g.cell.is_some()
                && g.spot.as_ref().is_some_and(|s| {
                    s.page == spot.page && (s.y.start - top).abs() < 2.0 && s.x.end <= spot.x.start
                })
        });
        if let Some(found) = beside {
            return found;
        }
    }
    let same_par = groups
        .iter()
        .rposition(|g| g.par == item.par && g.at < at)
        .or_else(|| groups.iter().position(|g| g.par == item.par));
    if let Some(found) = same_par {
        return found;
    }
    let above = item.spot.as_ref().and_then(|spot| {
        groups
            .iter()
            .enumerate()
            .filter_map(|(i, g)| Some((i, g.spot.as_ref()?)))
            .filter(|(_, s)| spot.below(s))
            .max_by(|a, b| {
                let gap = |s: &Spot| {
                    let middle = |s: &Spot| (s.x.start + s.x.end) / 2.0;
                    (s.y.start, -(middle(s) - middle(spot)).abs())
                };
                gap(a.1)
                    .partial_cmp(&gap(b.1))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(i, _)| i)
    });
    above.unwrap_or_else(|| {
        // In the order of the text.
        let before = items[..at].iter().rev().find_map(|i| {
            let spot = i.spot.as_ref()?;
            groups.iter().position(|g| g.spot.as_ref() == Some(spot))
        });
        before.unwrap_or(groups.len() - 1)
    })
}

/// One or more affiliations on a line.
fn place(
    people: &mut People,
    group: &Group,
    item: &Item,
    body: &Inlines,
    marked_names: bool,
    open: &mut Option<Open>,
    mails: &mut Vec<Mails>,
) -> bool {
    let mut body = body.clone();
    page::without_head(&mut body);
    let body = &body;
    let whole = squeeze(&plain(body));
    if let Some(name) = signs_too(&whole) {
        let marks = whole.trim_end().chars().rev();
        let marks: String = marks.take_while(|c| people::is_symbol_char(*c)).collect();
        people.persons.push(people::Person {
            author: ir::Author {
                name: name.to_string(),
                ..Default::default()
            },
            marks: people::marks_of(&marks),
            joined: false,
        });
        *open = None;
        return true;
    }
    if from_the(people, &whole, mails) {
        *open = None;
        return true;
    }
    if !words::says_with(&whole) && by_name(people, &whole) {
        *open = None;
        return true;
    }
    let first = body
        .iter()
        .find(|i| !text::is_blank(std::slice::from_ref(i)));
    let raised = matches!(first, Some(Inline::Super(_)));
    let parts = page::marked_parts(body);
    // `1 Hedge Road` below `¹ North College,` begins with no mark.
    let street = open.as_ref().is_some_and(|o| o.raised && o.par == item.par)
        && !raised
        && parts.len() == 1
        && whole.starts_with(|c: char| c.is_ascii_digit());
    if parts.iter().any(|(mark, _)| mark.is_some()) && marked_names && !street {
        let mut all = true;
        for (mark, part) in parts {
            all &= match mark {
                Some(mark) => page::marked(people, Some(mark), part, mails),
                None => {
                    let text = squeeze(&plain(&part));
                    if words::is_place(&text) {
                        people.affiliation(words::affiliation(&text), Vec::new());
                    }
                    words::is_place(&text)
                }
            };
        }
        *open = people.affiliations.len().checked_sub(1).map(|place| Open {
            who: group.who.clone(),
            raised,
            place,
            par: item.par,
            cell: item.cell,
        });
        return all;
    }
    // As many addresses side by side as there are names above.
    let split: Vec<Inlines> = text::split(body, &|c| c == text::GAP, false)
        .into_iter()
        .filter(|p| !text::is_blank(p))
        .collect();
    if split.len() > 1 && split.len() == group.parts.len() {
        let mut from = group.who.start;
        for (part, count) in split.iter().zip(&group.parts) {
            let text = squeeze(&plain(part));
            let a = people.affiliation(words::affiliation(&text), Vec::new());
            for person in &mut people.persons[from..from + count] {
                person.author.affiliations.push(a);
            }
            from += count;
        }
        *open = None;
        return true;
    }
    let (found, rest) = line_mails(body);
    if !found.is_empty() {
        mails.push(Mails {
            who: group.who.clone(),
            list: found,
        });
    }
    let line = squeeze(&rest)
        .trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '·' | '✉' | '|'))
        .to_string();
    // `in` between the name and the faculty, as theses have it.
    // `and` between one author and the next
    let link = [
        "in", "at", "to", "an der", "à", "en", "of", "and", "und", "et", "y", "e", "&",
    ];
    if line.is_empty() || link.contains(&line.as_str()) {
        return true;
    }
    // `Assistant Professor, Department of Physics`
    let mut line = line;
    if let Some((post, rest)) = line.split_once(", ") {
        if group.who.len() == 1
            && words::is_post(post)
            && !words::is_place(post)
            && words::is_place(rest)
        {
            page::note(people, &group.who, post);
            line = rest.to_string();
        }
    }
    if group.who.len() == 1 && works_at(people, &group.who, &line) {
        return true;
    }
    // `J. Doe is with X University`, as IEEE authors write it.
    let parts: Vec<&str> = words::sentences(&line);
    let several = parts.len() > 1 && parts.iter().all(|p| words::says_with(p));
    let parts = if several { parts } else { vec![line.as_str()] };
    let mut any = false;
    for (names, place) in parts.into_iter().filter_map(words::is_with) {
        let a = people.affiliation(words::affiliation(place), Vec::new());
        for person in &mut people.persons {
            if words::mentions(names, &person.author.name) {
                person.author.affiliations.push(a);
                any = true;
            }
        }
    }
    if any {
        return true;
    }
    if words::is_phone(&line) && !words::is_place(&line) {
        people.asides.push(line);
        return true;
    }
    // A town or street below the organisation.
    // `Inverness, Scotland` in a paragraph of its own.
    let town = tags::ends_in_country(&line) && !words::is_place(&line) && group.who.len() == 1;
    let goes_on = open
        .as_ref()
        .filter(|o| o.who == group.who)
        .filter(|o| {
            o.par == item.par
                || o.cell.is_some() && o.cell == item.cell
                || town && o.par + 1 == item.par && o.cell == item.cell
        })
        .map(|o| o.place);
    if let Some(a) = goes_on {
        let whole = people::describe(&people.affiliations[a]);
        let ends = words::affiliation(&whole);
        // `Department of Rain, University of Oslo` lacks nothing above
        // `Dutch Bakery Association`.
        let house = tokens(&ends.institution);
        let housed = ends.department.is_some()
            && ["univ", "hochschule", "hogeschool", "polytech", "college"]
                .iter()
                .any(|w| house.iter().any(|t| t.contains(w)));
        let full = ends.city.is_some() || ends.country.is_some() || housed;
        let is_new = words::is_place(&line) && full;
        if !is_new && tokens(&line).len() <= 14 && !line.ends_with('.') {
            let whole = format!("{whole}, {line}");
            people.affiliations[a] = words::affiliation(&whole);
            return true;
        }
    }
    // `1` alone is a mark that has lost its address.
    if tokens(&line).concat().chars().count() < 2 {
        return false;
    }
    for line in words::places(&line) {
        // Changed later if more lines follow, so never shared yet.
        people.affiliations.push(words::affiliation(&line));
        people.ids.push(Vec::new());
        let a = people.affiliations.len() - 1;
        people.groups.push((group.who.clone(), a));
        *open = Some(Open {
            who: group.who.clone(),
            raised: false,
            place: a,
            par: item.par,
            cell: item.cell,
        });
    }
    true
}

/// A sentence about one author: his place out of it, the whole as a note.
fn works_at(people: &mut People, who: &Range<usize>, line: &str) -> bool {
    let Some(place) = words::works_at(line) else {
        return false;
    };
    let a = people.affiliation(words::affiliation(&place), Vec::new());
    people.groups.push((who.clone(), a));
    page::note(people, who, line)
}

/// A line with an e-mail, an ORCID or who to write to.
fn reach(
    people: &mut People,
    who: &Range<usize>,
    body: &Inlines,
    look: &tags::Look,
    mails: &mut Vec<Mails>,
) -> bool {
    if look.mark.is_some() {
        let mut all = true;
        for (mark, part) in page::marked_parts(body) {
            all &= mark.is_some() && page::marked(people, mark, part, mails);
        }
        return all;
    }
    let whole = squeeze(&plain(body));
    if let Some(domain) = pattern(&whole) {
        people.patterns.push(domain);
        return true;
    }
    // `ann@x.org · 0000-…` has more than the number.
    if !whole.contains('@') && people.ids_by_name(&whole) {
        return true;
    }
    if words::orcid(&whole).is_none() && by_name(people, &whole) {
        return true;
    }
    let (found, rest) = line_mails(body);
    let mut rest = squeeze(&rest);
    if let Some(id) = words::orcid(&rest) {
        let free = people.persons[who.clone()]
            .iter_mut()
            .find(|p| p.author.orcid.is_none());
        if let Some(person) = free {
            person.author.orcid = Some(id.clone());
            let more = rest.replace(&id, "").replace("https://orcid.org/", "");
            if found.is_empty() && people::only_filler(&more) {
                return true;
            }
            rest = squeeze(&more);
        }
    }
    let mut bare = rest.trim_matches(|c: char| !c.is_alphanumeric());
    // `Bee Precision K.K.` keeps its last dot.
    let from = rest.find(bare).unwrap_or(0);
    let short = bare.rsplit(' ').next().is_some_and(|w| w.contains('.'));
    if let Some(whole) = rest.get(from..from + bare.len() + 1) {
        if short && whole.ends_with('.') {
            bare = whole;
        }
    }
    // Whoever wrote alone needs no word on whom to write to.
    let contact = matches!(look.head, Some((words::Head::Contact, false)))
        && people.persons.len() > 1
        && !bare.to_lowercase().starts_with("e");
    let says = words::says_corresponding(&look.text) && look.count < 30;
    let corr = words::says_corresponding(bare) || (contact || says) && found.len() == 1;
    if corr {
        if found.is_empty() {
            let named = people
                .persons
                .iter_mut()
                .filter(|p| words::mentions(bare, &p.author.name));
            let mut any = false;
            for person in named {
                person.author.corresponding = true;
                any = true;
            }
            return any;
        }
        page::corresponding(people, &found);
    }
    // `a@x.org (A. Bee)` tells whose it is.
    if let ([mail], true) = (found.as_slice(), !bare.is_empty()) {
        let mut named = (0..people.persons.len())
            .filter(|&i| words::mentions(bare, &people.persons[i].author.name));
        if let (Some(one), None) = (named.next(), named.next()) {
            let author = &mut people.persons[one].author;
            author.email = Some(mail.clone());
            author.corresponding |= corr;
            return !corr || tokens(bare).len() <= 9;
        }
    }
    let mut bare = bare.to_string();
    let place = words::is_place(&bare) && !words::says_thanks(&bare);
    if who.len() == 1 && !corr && place {
        if works_at(people, who, &bare) {
            mails.push(Mails {
                who: who.clone(),
                list: found,
            });
            return true;
        }
        // `Assistant Professor, North College, Oslo, ORCID: 0000-…`
        if let Some(id) = words::orcid(&bare) {
            bare = bare.replace(&id, "").replace("https://orcid.org/", "");
        }
        let parts = bare.split(", ").map(str::trim);
        let mut parts: Vec<&str> = parts
            .filter(|p| p.contains(char::is_alphanumeric) && !people::only_filler(p))
            .collect();
        if parts.len() > 1 && words::is_post(parts[0]) && !words::is_place(parts[0]) {
            page::note(people, who, parts.remove(0));
        }
        bare = parts.join(", ");
    }
    let mut bare = bare.as_str();
    if let Some((word, more)) = bare.split_once(". ") {
        // `Contact: ann@x.org. I thank the archive.`
        if words::head(word) == Some(words::Head::Contact) {
            bare = more;
        }
    }
    let thanks = words::says_thanks(bare);
    let place = words::is_place(bare) && !thanks && !corr && who.len() == 1;
    mails.push(Mails {
        who: who.clone(),
        list: found,
    });
    if place {
        let a = people.affiliation(words::affiliation(bare), Vec::new());
        people.groups.push((who.clone(), a));
        return true;
    }
    // `Authors are listed alphabetically.` is about all of them.
    let first = tokens(bare).into_iter().find(|w| w != "the" && w != "all");
    if people.persons.len() > 1
        && first.is_some_and(|w| w == "authors")
        && !corr
        && words::head_prefix(&whole).is_none()
    {
        let said = bare.rsplit_once(". ");
        let said = said.filter(|(_, word)| words::head(word).is_some());
        people
            .asides
            .push(said.map_or(bare, |(said, _)| said).to_string());
        return true;
    }
    bare.is_empty()
        || people::only_filler(bare)
        || corr && text::count(bare) <= 12
        || tokens(bare).len() <= 6
            && people
                .persons
                .iter()
                .any(|p| words::mentions(bare, &p.author.name))
        || page::note(people, who, bare)
}

/// `From the Department of Botany, North College (A.B., C.D.); and the Old
/// Museum (E.F.). Address reprint requests to Dr. Bee at …`, as journals of
/// medicine have it.
fn from_the(people: &mut People, line: &str, mails: &mut Vec<Mails>) -> bool {
    let Some(rest) = line.strip_prefix("From ") else {
        return false;
    };
    let end = rest.match_indices(')').map(|(at, _)| at + 1);
    let mut end = end.filter(|&at| rest[at..].is_empty() || rest[at..].starts_with(". "));
    let Some(end) = end.next_back() else {
        return false;
    };
    let mut found = Vec::new();
    for part in rest[..end].split(';') {
        let part = part.trim();
        let part = part.strip_prefix("and ").unwrap_or(part);
        let part = part.strip_prefix("the ").unwrap_or(part);
        let Some((place, names)) = part.strip_suffix(')').and_then(|p| p.rsplit_once(" (")) else {
            return false;
        };
        let who: Vec<usize> = (0..people.persons.len())
            .filter(|&i| people::refers(names, &people.persons[i].author.name))
            .collect();
        if who.is_empty() || !words::is_place(place) || place.contains('@') {
            return false;
        }
        found.push((who, place.to_string()));
    }
    for (who, place) in found {
        let a = people.affiliation(words::affiliation(&place), Vec::new());
        for i in who {
            let list = &mut people.persons[i].author.affiliations;
            if !list.contains(&a) {
                list.push(a);
            }
        }
    }
    let more = rest[end..].trim_start_matches(['.', ' ']);
    if !more.is_empty() {
        let body = vec![Inline::Text(more.to_string())];
        write_to(people, &body, mails);
        // The street is told nowhere else.
        people.asides.push(more.to_string());
    }
    true
}

/// `for the WINTERLINE Investigators`, below the names.
pub fn signs_too(line: &str) -> Option<&str> {
    let bare = line.trim_end_matches(|c: char| people::is_symbol_char(c) || c == ' ');
    let group = [
        "on behalf of the ",
        "on behalf of ",
        "for the ",
        "and the ",
        "im Namen der ",
        "pour le ",
    ];
    let group = group.iter().find_map(|w| bare.strip_prefix(w))?;
    words::is_group(group).then_some(group)
}

/// A remark on some authors, or on the whole paper.
fn remark(
    front: &mut ir::Front,
    people: &mut People,
    body: &Inlines,
    look: &tags::Look,
    mails: &mut Vec<Mails>,
) -> bool {
    if look.mark.is_some() {
        let mut rest = Inlines::new();
        for (mark, part) in page::marked_parts(body) {
            if mark.is_none() || !page::marked(people, mark, part.clone(), mails) {
                if !rest.is_empty() {
                    rest.push(Inline::Text(" ".into()));
                }
                rest.extend(part);
            }
        }
        if rest.is_empty() {
            return true;
        }
        if !words::is_licence(&plain(&rest)) {
            front.thanks.push(text::one_line(rest));
            return true;
        }
        return false;
    }
    if words::says_equal(&look.text) && !look.thanks {
        let named: Vec<usize> = (0..people.persons.len())
            .filter(|&i| words::mentions(&look.text, &people.persons[i].author.name))
            .collect();
        for (i, person) in people.persons.iter_mut().enumerate() {
            person.author.equal_contribution |= named.is_empty() || named.contains(&i);
        }
        return true;
    }
    if look.licence && !look.thanks {
        return false;
    }
    if from_the(people, &squeeze(&plain(body)), mails) {
        return true;
    }
    // `Authors' Contact Information: Ann Bee, ann@x.org, North College; …`
    let whole = squeeze(&plain(body));
    if words::head_prefix(&whole).is_some() && by_name(people, &whole) {
        return true;
    }
    if let Some(mails) = contact(body) {
        page::corresponding(people, &mails);
    }
    // What the page says about one of the authors is a note on him.
    let whole_paper = look.thanks && {
        let start = look.text.trim_start().to_lowercase();
        let whole = ["this ", "the authors", "we ", "supported", "funding"];
        let first = ["manuscript received", "received"];
        whole.iter().chain(&first).any(|w| start.starts_with(w))
    };
    let whole_paper = whole_paper || {
        let words = tokens(&look.text);
        words.first().is_some_and(|w| w == "authors")
    };
    let mut about = (0..people.persons.len()).filter(|&i| {
        let name = &people.persons[i].author.name;
        fold_words(&look.text).contains(&fold_words(name)) && name.contains(' ')
    });
    if let (Some(one), None, true) = (about.next(), about.next(), look.prose && !whole_paper) {
        let slot = &mut people.persons[one].author.note;
        if slot.is_none() {
            *slot = Some(text::one_line(body.clone()));
            return true;
        }
    }
    if look.lead.is_some_and(|(_, bare)| bare) {
        // `Funding` over the text; both go on one line.
        return false;
    }
    front
        .thanks
        .push(text::one_line(text::trim(body.clone(), &[])));
    true
}

/// Lines below the text whose marks stand behind the names on the title
/// page, as in Nature. Returns whether they were nothing else.
pub fn marked_at_end(front: &mut ir::Front, lines: &[Inlines], marks: &[Vec<String>]) -> bool {
    if marks.len() != front.authors.len() {
        return false;
    }
    let mut people = People::default();
    for (author, marks) in front.authors.iter().zip(marks) {
        people.persons.push(people::Person {
            author: author.clone(),
            marks: marks.clone(),
            joined: false,
        });
    }
    let mut mails = Vec::new();
    let mut place = false;
    for line in lines {
        for (mark, part) in page::marked_parts(line) {
            let Some(mark) = mark else { return false };
            let carried = people.persons.iter().any(|p| p.marks.contains(&mark));
            place |= words::is_place(&plain(&part));
            if !carried || !page::marked(&mut people, Some(mark), part, &mut mails) {
                return false;
            }
        }
    }
    if !place {
        return false;
    }
    for Mails { list, .. } in mails {
        let open = people.mails(list, None);
        people.open.extend(open);
    }
    front.asides.extend(std::mem::take(&mut people.open));
    merge(front, people, false);
    true
}

/// Addresses without names, each with the e-mail that says whose it is, as
/// the AMS prints them. Returns whether all of them found somebody.
fn addressed(front: &mut ir::Front, items: &mut [Item]) -> bool {
    let mut blocks: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    for item in items.iter() {
        let Some(line) = item.line() else { continue };
        let (mails, rest) = page::line_mails(&line.body);
        let rest = squeeze(&rest);
        let rest =
            rest.trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '.'));
        let place = !rest.is_empty() && !people::only_filler(rest);
        if place
            && !words::is_place(rest)
            && !words::is_street(rest)
            && !tags::ends_in_country(rest)
        {
            return false;
        }
        // An address after an e-mail is the next one's.
        if place && blocks.last().is_none_or(|(_, m)| !m.is_empty()) {
            blocks.push((Vec::new(), Vec::new()));
        }
        let Some((places, list)) = blocks.last_mut() else {
            return false;
        };
        if place {
            // `A. Bee, North College`: the name says it already.
            let own = rest.split_once(", ").filter(|(name, _)| {
                let same = |a: &ir::Author| fold_words(&a.name) == fold_words(name);
                front.authors.iter().any(same)
            });
            places.push(own.map_or(rest, |(_, place)| place).to_string());
        }
        list.extend(mails);
    }
    let mut found = Vec::new();
    for (at, (_, mails)) in blocks.iter().enumerate() {
        let mut probe = People::default();
        for author in &front.authors {
            let author = ir::Author {
                email: None,
                ..author.clone()
            };
            probe.persons.push(people::Person {
                author,
                ..Default::default()
            });
        }
        if front.authors.len() > 1 {
            probe.mails(mails.clone(), None);
        }
        let who = probe
            .persons
            .into_iter()
            .map(|p| p.author.email)
            .enumerate();
        let mut who: Vec<(usize, Option<String>)> = who.filter(|(_, m)| m.is_some()).collect();
        if who.is_empty() && blocks.len() == front.authors.len() {
            who.push((at, mails.first().cloned()));
        }
        if who.is_empty() || who.len() < mails.len() {
            return false;
        }
        found.push(who);
    }
    if found.is_empty() {
        return false;
    }
    let mut people = People::default();
    for ((places, _), who) in blocks.into_iter().zip(found) {
        let a = people.affiliation(words::affiliation(&places.join(", ")), Vec::new());
        for (i, mail) in who {
            let author = &mut front.authors[i];
            author.email = author.email.take().or(mail);
            if !author.affiliations.contains(&a) {
                author.affiliations.push(a);
            }
        }
    }
    front.affiliations = people.affiliations;
    items.iter_mut().for_each(|i| i.used = true);
    true
}

/// Reads the lines below the text that tell who wrote it.
pub fn people_at_end(front: &mut ir::Front, items: &mut [Item], known: &Known) {
    if addressed(front, items) {
        return;
    }
    let looks = tags::looks(items, known);
    let tags: Vec<Tag> = looks
        .iter()
        .map(|look| match look {
            // `Ann Bee, North College`, and nobody is named above
            l if front.authors.is_empty() && people::byline(&l.text).is_some() => Tag::Names,
            l if l.mail && !l.place => Tag::Contact,
            l if l.place || l.street || l.country => Tag::Place,
            l if l.date => Tag::Date,
            l if l.names > 0.6 => Tag::Names,
            _ => Tag::Place,
        })
        .collect();
    let people = crowd(front, items, &looks, &tags, known, None);
    merge(front, people, false);
}

/// Brings together what the template was told and what the page says.
fn merge(front: &mut ir::Front, mut people: People, linked: bool) {
    if people.persons.is_empty() {
        return;
    }
    let sure = people.settle();
    people.fuller();
    if front.authors.is_empty() {
        people.finish(front);
        return;
    }
    for line in std::mem::take(&mut people.asides) {
        if !front.asides.contains(&line) {
            front.asides.push(line);
        }
    }
    front.thanks.append(&mut people.notes);
    let of = |name: &str| fold_words(name);
    // In the order of the template, without what only looked like a name.
    let place = |name: &str| {
        let name = of(name);
        let mut found = people.persons.iter().enumerate().filter(|(_, p)| {
            let other = of(&p.author.name);
            !name.is_empty() && (other.contains(&name) || name.contains(&other))
        });
        found
            .next()
            .map(|(at, _)| at)
            .filter(|_| found.next().is_none())
    };
    let order: Option<Vec<usize>> = front.authors.iter().map(|a| place(&a.name)).collect();
    // `Ann Bee (with Cid Dee)`, of whom the template tells elsewhere.
    let order = order.map(|mut order| {
        for (at, person) in people.persons.iter().enumerate() {
            if person.joined && !order.contains(&at) {
                order.push(at);
                front.authors.push(ir::Author {
                    name: person.author.name.clone(),
                    ..Default::default()
                });
            }
        }
        order
    });
    if let Some(order) = order.filter(|o| o.len() < people.persons.len()) {
        people.persons = order.iter().map(|&i| people.persons[i].clone()).collect();
    }
    let same = front.authors.len() == people.persons.len()
        && front.authors.iter().zip(&people.persons).all(|(a, p)| {
            let (a, p) = (of(&a.name), of(&p.author.name));
            !a.is_empty() && (p.contains(&a) || a.contains(&p))
        });
    if !same {
        return;
    }
    // As many addresses as authors, and the page numbers them: `田中 太郎1)`.
    let free = front.authors.iter().all(|a| a.affiliations.is_empty());
    let count = front.affiliations.len();
    let nth = |p: &people::Person| -> Vec<usize> {
        let marks = p
            .marks
            .iter()
            .filter_map(|m| m.trim_end_matches(')').parse().ok());
        marks
            .filter(|n| (1..=count).contains(n))
            .map(|n: usize| n - 1)
            .collect()
    };
    if free && count > 0 && people.persons.iter().all(|p| !nth(p).is_empty()) {
        for (author, person) in front.authors.iter_mut().zip(&people.persons) {
            author.affiliations = nth(person);
        }
        // One e-mail on each of the rows
        let only = |l: &Inlines| Some(plain(l)).filter(|t| words::emails(t).0 == [t.trim()]);
        let mails: Vec<String> = front.unplaced.iter().filter_map(only).collect();
        if mails.len() == count && front.authors.iter().all(|a| a.email.is_none()) {
            for (at, mail) in mails.iter().enumerate() {
                let mut all = front.authors.iter_mut().filter(|a| a.affiliations == [at]);
                if let (Some(one), None) = (all.next(), all.next()) {
                    one.email = Some(mail.clone());
                }
            }
            let known: Vec<String> = front
                .authors
                .iter()
                .filter_map(|a| a.email.clone())
                .collect();
            front.unplaced.retain(|l| !known.contains(&plain(l)));
        }
        people.affiliations.clear();
    }
    // Several fields for the lines of one address, as the page shows.
    let lines = |list: &[ir::Affiliation], ids: &[usize]| -> Vec<String> {
        let found = ids.iter().filter_map(|&i| list.get(i));
        found.map(people::describe).collect()
    };
    let one_address = || {
        let fewer = people.affiliations.len() < front.affiliations.len();
        fewer
            && front.authors.iter().zip(&people.persons).all(|(a, p)| {
                let told = lines(&front.affiliations, &a.affiliations);
                let page = lines(&people.affiliations, &p.author.affiliations);
                let whole = |l: &[String]| fold_words(&l.join(" "));
                let houses = told.iter().filter(|t| words::is_house(t)).count();
                whole(&told) == whole(&page) && page.len() <= told.len() && houses <= page.len()
            })
    };
    // The template's fields were read in part: a town without its house.
    let more_said = || {
        !front.affiliations.is_empty()
            && front.authors.iter().zip(&people.persons).all(|(a, p)| {
                let told = lines(&front.affiliations, &a.affiliations).join(", ");
                let page = lines(&people.affiliations, &p.author.affiliations).join(", ");
                fold_words(&page).contains(&fold_words(&told))
                    && (!words::is_place(&told)
                        || front.authors.len() == 1 && tokens(&page).len() > tokens(&told).len())
                    && words::is_place(&page)
            })
    };
    // `id: ("c", "b")` beside his own address: the marks on the page tell of the
    // second one, too.
    let more_marks = || {
        let whole = |l: Vec<String>| -> Vec<String> { l.iter().map(|p| fold_words(p)).collect() };
        let mut found = false;
        let all = front.authors.iter().zip(&people.persons).all(|(a, p)| {
            let told = whole(lines(&front.affiliations, &a.affiliations));
            let page = whole(lines(&people.affiliations, &p.author.affiliations));
            found |= page.len() > told.len();
            !told.is_empty() && !p.marks.is_empty() && told.iter().all(|t| page.contains(t))
        });
        all && found && people.affiliations.len() <= front.affiliations.len()
    };
    // Better all addresses for everybody than none at all.
    let take = (sure || front.affiliations.is_empty())
        && !people.affiliations.is_empty()
        && (!linked || one_address() || more_said() || more_marks());
    if take {
        front.affiliations = std::mem::take(&mut people.affiliations);
        front.unplaced.clear();
    }
    for (author, person) in front.authors.iter_mut().zip(people.persons) {
        let page = person.author;
        // The template may know only the family name, or no degrees.
        let more = !author.name.contains(' ')
            || page.name.starts_with(&author.name)
            || words::without_title(&page.name) == author.name;
        // `Ann Bee - 747`: her number is no name.
        let digit = |t: &str| t.contains(|c: char| c.is_ascii_digit());
        let more = more && (!digit(&page.name) || digit(&author.name));
        if more && of(&page.name).len() > of(&author.name).len() {
            author.name = page.name;
        }
        if take {
            author.affiliations = page.affiliations;
        }
        author.email = author.email.take().or(page.email);
        author.orcid = author.orcid.take().or(page.orcid);
        author.corresponding |= page.corresponding;
        author.equal_contribution |= page.equal_contribution;
        author.note = author.note.take().or(page.note);
    }
}
