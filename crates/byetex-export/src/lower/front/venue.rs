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
    // These lines stay: they say more than fits into the fields.
    let codes: Vec<String> = front.unplaced.iter().map(|l| plain(l)).collect();
    for line in front.asides.iter().chain(&codes) {
        mention(&mut event, line);
    }
    if note(&mut event, &plain(&front.date)) {
        front.lines.push(squeeze(&plain(&front.date)));
        front.date.clear();
    }
    meeting(front, &mut event);
    if event != Event::default() {
        front.event = Some(event);
    }
    dropped.retain(|t| !t.is_empty());
    dropped
}

const MEETS: &[&str] = &[
    "conference",
    "workshop",
    "symposium",
    "congress",
    "meeting",
    "colloquium",
];

/// `XIV Congreso Hispano-Andino de Energías Renovables` alone on a line, and
/// `Ayacucho, octubre de 2024` as the date: where and when it is. Both lines
/// stay as they are.
fn meeting(front: &Front, event: &mut Event) {
    const WORDS: &[&str] = &[
        "conferen",
        "konferen",
        "conférence",
        "congres",
        "kongres",
        "congrès",
        "workshop",
        "symposi",
        "simposi",
        "tagung",
        "fachtagung",
        "jahrestagung",
        "colloqu",
        "coloqu",
        "colóqu",
        "kolloqu",
        "jornadas",
        "journées",
        "giornate",
        "convegno",
        "encuentro",
        "encontro",
        "zjazd",
        "sjezd",
        "конференц",
        "конгресс",
        "симпозиум",
        "съезд",
    ];
    const NOT: &[&str] = &[
        "submitted",
        "review",
        "presented",
        "accepted",
        "prepared",
        "paper",
        "under",
        "library",
        "center",
        "centre",
        "report",
        "proceedings",
        "prepublication",
    ];
    if !event.name.is_empty() || !event.short.is_empty() {
        return;
    }
    let names = |line: &str| {
        let list = super::text::tokens(line);
        let meets = |w: &String| {
            WORDS.iter().any(|m| w.starts_with(m)) || w.ends_with("tagung") || w == "congress"
        };
        let starts = line.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit());
        (3..=14).contains(&list.len())
            && starts
            && list.iter().any(meets)
            && !list.iter().any(|w| NOT.contains(&w.as_str()))
            && !line.contains(['@', ':', ';', '(', '/', '©', '.'])
            && !words::is_sentence(line)
            && line.matches(", ").count() == 0
    };
    let found: Vec<&String> = front.asides.iter().filter(|l| names(l.trim())).collect();
    let [name] = found.as_slice() else {
        // `9th Example Conference on Kites, Oslo, 2026`
        let year = |y: &str| y.len() == 4 && y.starts_with("20") && y.parse::<u16>().is_ok();
        let parts = front.asides.iter().filter_map(|line| {
            let (rest, last) = line.trim().rsplit_once(", ")?;
            let (name, place) = rest.split_once(", ")?;
            let town = place.starts_with(char::is_uppercase)
                && !place.contains(|c: char| c.is_ascii_digit())
                && place.matches(", ").count() < 2;
            (year(last) && town && names(name)).then_some((name, place, last))
        });
        let parts: Vec<(&str, &str, &str)> = parts.collect();
        if let ([], [(name, place, year)]) = (found.as_slice(), parts.as_slice()) {
            event.name = name.to_string();
            if event.place.is_empty() {
                event.place = place.to_string();
            }
            if event.year.is_empty() {
                event.year = year.to_string();
            }
        }
        return;
    };
    let date = squeeze(&plain(&front.date));
    let split = date.split_once(", ").filter(|(place, day)| {
        let town = |c: char| c.is_alphabetic() || " -’'".contains(c);
        place.starts_with(char::is_uppercase)
            && place.chars().all(town)
            && words::date(place).is_none()
            && words::date(day).is_some()
            && !words::is_date_without_year(&format!("{place} 1"))
    });
    event.name = name.trim().to_string();
    let Some((place, day)) = split else { return };
    if event.place.is_empty() && event.date.is_empty() {
        (event.place, event.date) = (place.to_string(), day.to_string());
        if let (Some(year), true) = (words::date(day), event.year.is_empty()) {
            event.year = year.to_string();
        }
    }
}

/// Reads the DOI and the conference in the middle of a line, such as
/// `Accepted at the 9th Example Conference (EX 2024), Oslo, 14 August 2024`.
fn mention(event: &mut Event, text: &str) {
    let text = squeeze(text).replace(['‘', '’'], "'");
    if let (true, Some(doi)) = (event.doi.is_empty(), own_doi(&text)) {
        event.doi = doi;
    }
    let lower = text.to_lowercase();
    let open = ["submitted", "under review", "in review", "acm reference"];
    if !(event.name.is_empty() && event.short.is_empty())
        || open.iter().any(|w| lower.starts_with(w))
    {
        return;
    }
    let found = text.match_indices(" (").find_map(|(at, _)| {
        let (short, rest) = text[at + 2..].split_once(')')?;
        let (word, year) = short.rsplit_once(' ')?;
        let year = match year.strip_prefix('\'') {
            Some(two) => format!("20{two}"),
            None => year.to_string(),
        };
        let fits = year.len() == 4
            && year.starts_with("20")
            && year.bytes().all(|b| b.is_ascii_digit())
            && word.len() <= 20
            && word.chars().filter(|c| c.is_uppercase()).count() >= 2;
        let name = name_before(&text[..at]).filter(|_| fits)?;
        Some((name, short.to_string(), year, rest.to_string()))
    });
    let Some((name, short, year, rest)) = found else {
        return;
    };
    (event.name, event.short) = (name, short);
    let rest = rest.split(". ").next().unwrap_or_default();
    let parts = rest.trim_matches([',', '.', ' ']).split(", ");
    let mut place = Vec::new();
    for part in parts.map(str::trim).filter(|p| !p.is_empty()) {
        if part.ends_with(&year) {
            if event.date.is_empty() && !place.is_empty() && part != year {
                event.date = part.to_string();
            }
            break;
        }
        if part.contains(|c: char| c.is_ascii_digit()) || part.split(' ').count() > 4 {
            place.clear();
            break;
        }
        place.push(part);
    }
    if event.place.is_empty() {
        event.place = place.join(", ");
    }
    if event.year.is_empty() {
        event.year = year;
    }
}

/// `9th Example Conference on Kites` at the end of some words.
fn name_before(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split(' ').collect();
    let meets = |w: &&str| MEETS.contains(&w.to_lowercase().as_str());
    let at = words.iter().rposition(meets)?;
    let first = |w: &&&str| {
        let count = ["st", "nd", "rd", "th"].iter().any(|e| w.ends_with(e));
        w.starts_with(char::is_uppercase)
            || w.starts_with(|c: char| c.is_ascii_digit()) && count
            || matches!(**w, "on" | "of" | "for" | "and" | "&" | "the")
    };
    let from = at - words[..at].iter().rev().take_while(first).count();
    let name = words[from..].join(" ");
    let mut name = name.as_str();
    for word in ["Accepted ", "Proceedings ", "of ", "the ", "The "] {
        name = name.strip_prefix(word).unwrap_or(name);
    }
    (!name.contains(". ")).then(|| name.to_string())
}

/// The paper's own DOI: behind the word, or in the publisher's line.
fn own_doi(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    // Of the data, or of another text
    const OTHERS: &[&str] = &[
        "data",
        "code",
        "software",
        "preprint",
        "supplement",
        "material",
        "version",
        "zenodo",
        "arxiv",
        "repository",
        "corrects",
        "correction",
        "original article",
        "translat",
        "companion",
        "related",
    ];
    if OTHERS.iter().any(|w| lower.contains(w)) {
        return None;
    }
    let words: Vec<&str> = text.split(' ').collect();
    words.iter().enumerate().find_map(|(at, word)| {
        let word = word.trim_matches([',', ';', '.', '(', ')']);
        let bare = word
            .strip_prefix("https://doi.org/")
            .or_else(|| word.strip_prefix("doi.org/"))
            .or_else(|| word.strip_prefix("DOI:"))
            .or_else(|| word.strip_prefix("doi:"));
        let before = at.checked_sub(1).and_then(|b| words.get(b));
        let named = before.is_some_and(|b| {
            let word = b.trim_end_matches(':').to_lowercase();
            word == "doi" || word == "identifier" && lower.contains("digital object identifier")
        });
        let doi = bare.or_else(|| named.then_some(word))?;
        let doi = doi.strip_prefix("https://doi.org/").unwrap_or(doi);
        (doi.starts_with("10.") && doi.contains('/')).then(|| doi.to_string())
    })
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
                if let Some((short, rest)) = rest.split_once(')').filter(|(s, _)| is_short(s)) {
                    set(&mut event.name, name);
                    set(&mut event.short, short);
                    // `, October 6–8, Trondheim, Norway. ACM, New York`
                    let rest = rest.split(". ").next().unwrap_or(rest);
                    when_and_where(event, short, rest);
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
    if !when_and_where(event, short, rest) {
        return false;
    }
    set(&mut event.short, short);
    true
}

/// `October 6–8, 2025, Trondheim, Norway`; the year may only be in `EX '25`.
fn when_and_where(event: &mut Event, short: &str, line: &str) -> bool {
    let line = line.trim_matches([',', ' ', '.']);
    let parts: Vec<&str> = line.split(", ").collect();
    let year = |p: &str| p.len() == 4 && p.starts_with("20") && p.parse::<u16>().is_ok();
    let full = parts
        .iter()
        .position(|p| p.split(' ').next_back().is_some_and(year));
    let day = |p: &&str| {
        let digit = p.contains(|c: char| c.is_ascii_digit());
        digit && p.split(' ').count() <= 6 && words::is_date_without_year(p)
    };
    let short_year = short.rsplit_once('\'').map(|(_, y)| format!("20{y}"));
    let (at, told) = match (full, parts.iter().rposition(day)) {
        (Some(at), _) => (at, parts[at].split(' ').next_back().map(str::to_string)),
        (None, Some(at)) => (at, short_year),
        _ => return false,
    };
    let mut set = |field: fn(&mut Event) -> &mut String, value: String| {
        let field = field(event);
        if field.is_empty() {
            *field = value;
        }
    };
    set(|e| &mut e.date, parts[..=at].join(", "));
    set(|e| &mut e.place, parts[at + 1..].join(", "));
    set(|e| &mut e.year, told.unwrap_or_default());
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
    let meets = MEETS.iter().any(|w| meets.contains(w));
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

/// `DataSys '25, June 2025, Porto, Portugal` where only the short name belongs,
/// and a line on the licence before the name.
pub fn apart(event: &mut Event) -> Option<String> {
    let line = event.short.replace(['‘', '’'], "'");
    if let Some((short, rest)) = line.split_once(", ").filter(|(s, _)| is_short(s)) {
        let parts: Vec<&str> = rest.split(", ").map(str::trim).collect();
        let dates = parts
            .iter()
            .take_while(|p| words::is_date_without_year(p) || words::date(p).is_some())
            .count();
        let place = parts[dates..].join(", ");
        let free = event.date.is_empty() && event.place.is_empty();
        if free && dates > 0 && !place.contains(|c: char| c.is_ascii_digit()) {
            event.date = parts[..dates].join(", ");
            event.place = place;
            event.short = short.to_string();
        }
    }
    let mut told = None;
    for name in [&mut event.name, &mut event.short] {
        let licence = name.contains('©') || name.to_lowercase().contains("licensed under");
        if !licence {
            continue;
        }
        let list = words::sentences(name);
        let meets = |s: &&&str| {
            let s = s.to_lowercase();
            MEETS.iter().any(|m| s.contains(m)) && !s.contains('©') && !s.contains("licensed")
        };
        let own = list.iter().find(meets);
        let other = list.iter().filter(|s| Some(*s) != own);
        let other: Vec<&str> = other.map(|s| s.trim()).collect();
        told = Some(other.join(" "));
        let own = own.map(|s| s.trim().trim_end_matches('.').to_string());
        *name = own.unwrap_or_default();
    }
    told
}

/// `CHI '25`
fn is_short(text: &str) -> bool {
    text.len() <= 30
        && text.rsplit_once('\'').is_some_and(|(name, year)| {
            !name.trim().is_empty() && year.len() == 2 && year.chars().all(|c| c.is_ascii_digit())
        })
}
