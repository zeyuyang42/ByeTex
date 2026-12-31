//! One line for each person, `Ann Bee; North College, Oslo`: the page shows
//! by the form of the lines what their parts are, whatever the words say.

use std::cell::Cell;

use super::page::{self, Item, What};
use super::text::{self, plain, squeeze};
use super::words;
use super::{kinds, people};
use crate::ir::{Inline, Inlines};

/// What stands between somebody's name and the rest of the line.
const BY: &[&str] = &["; ", ": ", " at ", " (", " – ", " — ", ", "];

/// A line in two, and whether its second part is an address for certain.
struct Row {
    name: Inlines,
    rest: Vec<Inlines>,
    full: bool,
    sure: bool,
    /// Its second part could be somebody, too: `(Section Geodesy, …)`. The
    /// lines around it have to tell.
    weak: bool,
}

/// Turns such lines into cells with the name in one and the address in the
/// other line. `usual` is the size of ordinary text.
pub fn split(items: &mut Vec<Item>, usual: f64) {
    let mut found: Vec<(usize, Row)> = Vec::new();
    for by in BY {
        let mut at = 0;
        while at < items.len() {
            let first = at;
            let mut rows: Vec<Row> = Vec::new();
            let line = |i: &&Item| !kinds::is_legend(&i.text());
            while let Some(row) = items.get(at).filter(line).and_then(|i| row(i, by, usual)) {
                if at > first && !alike(&items[first], &items[at]) {
                    break;
                }
                rows.push(row);
                at += 1;
            }
            // `Unsent Letters: Drafts in a School Archive` on top is the title.
            let title = rows.len() == 1 && !items[..first].iter().any(|i| i.line().is_some());
            if fits(&rows, by) && !title && !found.iter().any(|(i, _)| (first..at).contains(i)) {
                found.extend((first..at).zip(rows));
            }
            at = at.max(first + 1);
        }
    }
    if found.is_empty() {
        return;
    }
    found.sort_by_key(|(at, _)| *at);
    let mut cell = items.iter().filter_map(|i| i.cell).max().unwrap_or(0);
    let mut found = found.into_iter().peekable();
    let mut out: Vec<Item> = Vec::with_capacity(items.len());
    let mut more = 0;
    for (at, mut item) in std::mem::take(items).into_iter().enumerate() {
        item.par += more;
        let Some((_, row)) = found.next_if(|(i, _)| *i == at) else {
            out.push(item);
            continue;
        };
        cell += 1;
        item.par += 1;
        more += 2;
        item.cell = Some(cell);
        item.glued = false;
        for (n, body) in std::iter::once(row.name).chain(row.rest).enumerate() {
            let mut part = item.clone();
            part.row = Some(n == 0);
            if let What::Line(line) = &mut part.what {
                line.body = body;
            }
            out.push(part);
        }
    }
    *items = out;
}

/// `Ann Bee #h(1fr) Cid Dee` over a line with their colleges and one with their
/// towns, spaced alike: a cell for each of them.
pub fn columns(items: &mut Vec<Item>) {
    let parts = |item: &Item| -> Vec<Inlines> {
        let line = item.line().filter(|l| l.heading.is_none());
        let line = line.filter(|_| item.cell.is_none());
        let parts = line.map(|l| text::split(&l.body, &|c| c == text::GAP, false));
        let parts = parts.unwrap_or_default().into_iter();
        parts.map(|p| text::trim(p, &[])).collect()
    };
    let person = |p: &Inlines| {
        let people = people::persons(p);
        matches!(people.as_slice(), [one] if one.marks.is_empty() && words::is_name(&one.author.name))
            && !words::is_place(&plain(p))
    };
    let mut cell = items.iter().filter_map(|i| i.cell).max().unwrap_or(0);
    let mut at = 0;
    while at < items.len() {
        let names = parts(&items[at]);
        if names.len() < 2 || !names.iter().all(person) {
            at += 1;
            continue;
        }
        let places = |row: &Vec<Inlines>| {
            let places = row.iter().filter(|p| words::is_place(&plain(p))).count();
            places * 2 >= row.len()
        };
        let mut rows = vec![names];
        while let Some(next) = items.get(at + rows.len()).map(parts) {
            // `Oslo` and `New York` are towns, unless a row of places follows.
            let more = items.get(at + rows.len() + 1).map(parts);
            let more = more.is_some_and(|r| r.len() == next.len() && places(&r));
            if next.len() != rows[0].len() || more && next.iter().all(person) {
                break;
            }
            rows.push(next);
        }
        let height = rows.len();
        if !rows[1..].iter().any(places) {
            at += height;
            continue;
        }
        let mut out = Vec::new();
        for column in 0..rows[0].len() {
            cell += 1;
            for (n, row) in rows.iter().enumerate() {
                if text::is_blank(&row[column]) {
                    continue;
                }
                let mut item = items[at + n].clone();
                item.cell = Some(cell);
                item.par += column;
                item.glued = false;
                if let What::Line(line) = &mut item.what {
                    line.body = row[column].clone();
                }
                out.push(item);
            }
        }
        let size = out.len();
        for item in &mut items[at + height..] {
            item.par += rows[0].len();
        }
        items.splice(at..at + height, out);
        at += size;
    }
}

/// The name may be larger than the rest, and that tells the size of a line.
fn alike(a: &Item, b: &Item) -> bool {
    let size = |i: &Item| i.line().map_or(1.0, |l| l.size.max(1.0));
    let ratio = size(a) / size(b);
    a.centered == b.centered && a.boxes == b.boxes && (0.75..1.34).contains(&ratio)
}

/// Whether so many lines of this form can only be people.
fn fits(rows: &[Row], by: &str) -> bool {
    let sure = rows.iter().any(|r| r.sure);
    if rows.iter().filter(|r| r.weak).count() * 2 >= rows.len() {
        return false;
    }
    match by {
        // Not `Editor: Eve Fox, North College`
        ": " => {
            let full = rows.iter().filter(|r| r.full).count();
            sure && full * 2 > rows.len() && rows.iter().all(|r| r.full || r.sure)
        }
        // Brackets alone are read well elsewhere.
        " (" => sure && rows.len() > 1,
        // Otherwise the words have to tell.
        " – " | " — " => rows.len() > 1 && sure && rows.iter().any(|r| !r.full),
        ", " => rows.len() > 1 && rows.iter().all(|r| r.sure),
        _ => sure && (rows.len() > 1 || rows.iter().all(|r| r.full)),
    }
}

fn row(item: &Item, by: &str, usual: f64) -> Option<Row> {
    let line = item.line().filter(|l| l.heading.is_none())?;
    if item.cell.is_some() || line.size > usual * 1.25 || page::lead(line).is_some() {
        return None;
    }
    let all = plain(&line.body);
    if words::head_prefix(&all).is_some() || words::is_sentence(&all) || words::says_with(&all) {
        return None;
    }
    let (name, rest) = all.split_once(by)?;
    let (bare, about) = (squeeze(name), squeeze(rest));
    let person = |t: &str| words::is_name(t) && !words::is_group(t) && !words::is_firm(t);
    // `Ann Bee: North College. Cid Dee: …`
    if by == ": " && (rest.contains([':', ';']) || rest.matches('@').count() > 1) {
        return None;
    }
    let bracket = by == " (";
    if bracket && (!about.ends_with(')') || about.contains('(')) {
        return None;
    }
    let about = about.trim_end_matches(')').to_string();
    let last = about.rsplit([',', ' ']).next().unwrap_or_default();
    // `Ann Bee, independent scholar`
    let own = words::is_own_house(&about);
    let sure = words::is_place(&about)
        || words::is_firm(&about)
        || words::is_country(last)
        || own
        || super::tags::ends_in_country(&about);
    let start = about.split([',', ';']).next().unwrap_or_default().trim();
    let home = words::is_place(start) || words::is_firm(start);
    let told = if by == ": " { !home } else { !sure };
    let two = person(start) && start.contains(' ') && told;
    // `Ann Bee, lecturer in geography, North College`
    let post = by == ", " && sure && words::is_post(start);
    let small = about.starts_with(char::is_lowercase) && !own && !post;
    if !person(&bare)
        || two && !bracket
        || small
        || about.is_empty()
        || about.split(' ').count() > 30
    {
        return None;
    }
    let full = bare.contains(' ');
    let (name, rest) = match by.trim().chars().next().filter(|c| !c.is_alphabetic()) {
        Some(mark) => {
            let done = Cell::new(false);
            let cut = |c: char| c == mark && !done.replace(true);
            let mut parts = text::split(&line.body, &cut, false).into_iter();
            (parts.next()?, parts.next()?)
        }
        None => {
            let simple = |i: &Inline| {
                matches!(
                    i,
                    Inline::Text(_)
                        | Inline::Strong(_)
                        | Inline::Emph(_)
                        | Inline::SmallCaps(_)
                        | Inline::Link { .. }
                        | Inline::Code(_)
                )
            };
            if !line.body.iter().all(simple) {
                return None;
            }
            let mut rest = line.body.clone();
            page::cut_start(&mut rest, name.len() + by.len());
            (vec![Inline::Text(bare.clone())], rest)
        }
    };
    // The address of the person apart from that of the house
    let rest = match by {
        "; " => text::split(&rest, &|c| c == ';', false),
        " (" => text::split(&rest, &|c| matches!(c, ';' | ')'), false),
        _ => vec![rest],
    };
    let rest = rest.into_iter().map(|p| text::trim(p, &[]));
    Some(Row {
        name: text::trim(name, &[]),
        rest: rest.filter(|p| !text::is_blank(p)).collect(),
        full,
        sure,
        weak: two,
    })
}
