//! What a publisher's template prints about the conference and the rights.

use crate::ir::{Block, Event, Front, Inline, Inlines};

use super::text::{plain, squeeze};
use super::words;

const DOI: &str = "https://doi.org/";

/// Reads the conference, DOI and ISBN where they are printed, takes the
/// permission text and what stands around it out of the abstract, and returns
/// what the paper does without.
pub fn read(front: &mut Front) -> Vec<String> {
    let mut dropped = Vec::new();
    let mut event = front.event.take().unwrap_or_default();
    let par = |b: &Block| match b {
        Block::Par(line) => Some(line.clone()),
        _ => None,
    };
    let rights = front
        .abstract_
        .iter()
        .position(|b| par(b).is_some_and(|line| is_permission(&plain(&line))));
    if let Some(mut at) = rights.filter(|at| *at > 0) {
        let before = par(&front.abstract_[at - 1]).map(|line| plain(&line));
        if let (true, Some(before)) = (at > 1, before) {
            let words = before.split_whitespace().count();
            if words <= 8 && words::says_corresponding(&before) {
                at -= 1;
                if let [author] = front.authors.as_mut_slice() {
                    author.corresponding = true;
                }
            }
        }
        for block in front.abstract_.split_off(at) {
            let Some(line) = par(&block) else { continue };
            for line in lines(&line) {
                let text = plain(&line);
                if note(&mut event, &text) {
                    front.lines.push(squeeze(&text));
                } else {
                    dropped.push(squeeze(&text));
                }
            }
        }
    }
    for line in front.unplaced.iter().flat_map(lines) {
        if note(&mut event, &plain(&line)) {
            front.lines.push(squeeze(&plain(&line)));
        }
    }
    front.asides.retain(|line| {
        let rights = is_permission(line);
        if rights {
            dropped.push(line.clone());
        }
        let told = !rights && note(&mut event, line);
        if told {
            front.lines.push(line.clone());
        }
        !rights && !told
    });
    if note(&mut event, &plain(&front.date)) {
        front.lines.push(squeeze(&plain(&front.date)));
        front.date.clear();
    }
    if event != Event::default() {
        front.event = Some(event);
    }
    dropped.retain(|t| !t.is_empty());
    dropped
}

fn is_permission(text: &str) -> bool {
    text.trim_start()
        .starts_with("Permission to make digital or hard copies")
}

fn lines(line: &Inlines) -> Vec<Inlines> {
    line.split(|i| matches!(i, Inline::Break))
        .map(<[Inline]>::to_vec)
        .collect()
}

/// Fills in what a line says, unless it is known. False when it says nothing.
fn note(event: &mut Event, text: &str) -> bool {
    let text = squeeze(text).replace(['‘', '’'], "'");
    let text = text.trim_end_matches('.');
    let set = |field: &mut String, value: &str| {
        if field.is_empty() {
            *field = value.trim().to_string();
        }
    };
    let doi = text
        .strip_prefix(DOI)
        .or_else(|| text.strip_prefix("DOI:").or(text.strip_prefix("doi:")));
    if let Some(doi) = doi.map(str::trim) {
        let doi = doi.strip_prefix(DOI).unwrap_or(doi);
        if doi.starts_with("10.") && !doi.contains(' ') {
            set(&mut event.doi, doi);
            return true;
        }
    }
    if let Some(isbn) = text.strip_prefix("ACM ISBN ") {
        set(&mut event.isbn, isbn);
        return true;
    }
    if let Some(rest) = text.strip_prefix("ACM Reference Format") {
        // `… In Proceedings of the Example Conference (EX '25). ACM, …`
        if let Some((_, rest)) = rest.split_once(" In Proceedings of ") {
            if let Some((name, rest)) = rest.split_once(" (") {
                if let Some((short, _)) = rest.split_once(')').filter(|(s, _)| is_short(s)) {
                    set(&mut event.name, name);
                    set(&mut event.short, short);
                }
            }
        }
        return false;
    }
    if text.starts_with("Proceedings of ") {
        return proceedings(event, text);
    }
    // `EX '25, October 6–8, 2025, Trondheim, Norway`
    let Some((short, rest)) = text.split_once(", ").filter(|(s, _)| is_short(s)) else {
        return false;
    };
    let parts: Vec<&str> = rest.split(", ").collect();
    let year = |p: &str| p.len() == 4 && p.starts_with("20") && p.parse::<u16>().is_ok();
    let Some(at) = parts
        .iter()
        .position(|p| p.split(' ').next_back().is_some_and(year))
    else {
        return false;
    };
    set(&mut event.short, short);
    set(&mut event.date, &parts[..=at].join(", "));
    set(&mut event.place, &parts[at + 1..].join(", "));
    let last = parts[at].split(' ').next_back().unwrap_or_default();
    set(&mut event.year, last);
    true
}

/// `Proceedings of the 4th Example Conference, Oslo, Norway. PMLR 9, 2025.`
fn proceedings(event: &mut Event, text: &str) -> bool {
    let (first, rest) = text.split_once(". ").unwrap_or((text, ""));
    let year = |p: &&str| p.len() == 4 && p.starts_with("20") && p.parse::<u16>().is_ok();
    let mut parts = first.split(", ");
    let name = parts.next().unwrap_or_default();
    let place: Vec<&str> = parts.filter(|p| !year(p)).collect();
    let told = first.split(", ").skip(1).find(year);
    let told = told.or_else(|| rest.split([' ', ',', '.']).find(year));
    let place = place.join(", ");
    let known = event.name.is_empty() && event.short.is_empty();
    // `Proceedings of the Royal Society` is a journal.
    let meets = name.to_lowercase();
    let meets = [
        "conference",
        "workshop",
        "symposium",
        "congress",
        "meeting",
        "colloquium",
    ]
    .iter()
    .any(|w| meets.contains(w));
    if !known || !meets || told.is_none() || !(place.is_empty() || words::is_place(&place)) {
        return false;
    }
    event.name = name.to_string();
    event.place = place;
    if let (Some(year), true) = (told, event.year.is_empty()) {
        event.year = year.to_string();
    }
    true
}

/// `EX '25, 4th Example Conference, Trondheim`, or only the name.
pub fn named(event: &mut Event, text: &str) {
    let line = squeeze(text).replace(['‘', '’'], "'");
    let Some((short, rest)) = line.split_once(", ").filter(|(s, _)| is_short(s)) else {
        event.name = text.to_string();
        return;
    };
    event.short = short.to_string();
    let place = rest.rsplit_once(", ").filter(|(name, place)| {
        name.split(' ').count() > 2 && !place.contains(|c: char| c.is_ascii_digit())
    });
    event.name = place.map_or(rest, |(name, _)| name).to_string();
    if let Some((_, place)) = place.filter(|_| event.place.is_empty()) {
        event.place = place.to_string();
    }
}

/// `CHI '25`
fn is_short(text: &str) -> bool {
    text.len() <= 30
        && text.rsplit_once('\'').is_some_and(|(name, year)| {
            !name.trim().is_empty() && year.len() == 2 && year.chars().all(|c| c.is_ascii_digit())
        })
}
