//! The author block read as a whole.
//!
//! One line alone seldom tells whether `Three Rivers` is a person or a town.
//! The block does: every author has a place if one has, the same line under
//! two names is no name, names look alike, an address fits its owner. So
//! several readings of the whole block are made, and the one that fits best
//! wins.

use std::ops::Range;

use super::page::{self, Item};
use super::people::{self, People, Person};
use super::reader::{signs_too, Known};
use super::tags::{self, Look, Tag};
use super::text::{self, fold, plain, squeeze, tokens};
use super::words;
use crate::ir::{Inline, Inlines};

/// Somebody, or several who stand together, and what the page says of them.
#[derive(Debug, Clone, Default)]
pub struct Unit {
    pub who: Vec<Person>,
    pub places: Vec<String>,
    pub mails: Vec<String>,
    pub posts: Vec<String>,
    /// The line with the first name.
    pub at: usize,
}

/// One reading of the block.
#[derive(Debug, Clone, Default)]
pub struct Block {
    pub units: Vec<Unit>,
    /// The places of the last unit are those of all.
    pub shared: bool,
    /// The lines it has read.
    pub used: Vec<usize>,
    /// One line could as well be a name, or none.
    pub doubt: bool,
}

/// Stands for a separator while a line is cut.
const CUT: char = '\u{e0f2}';

/// A line of the block, or a part of one.
#[derive(Debug, Clone)]
struct Piece {
    item: usize,
    /// A lone `and` stood above it.
    apart: bool,
    /// Follows another one in the same line.
    inside: bool,
    who: Vec<Person>,
    /// Without addresses.
    text: String,
    mails: Vec<String>,
    kind: Kind,
    name: f64,
    place: f64,
    /// Its words, folded.
    words: Vec<String>,
    /// `Lecturer` before the place, and the place without it.
    post: Option<String>,
    line: String,
    placed: bool,
    house: bool,
    unit: bool,
    two: bool,
    country: bool,
    /// `20011 Oslo`
    code: bool,
    /// Size, weight and style: names look alike.
    look: Option<(i64, bool, bool, bool)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// A name or a place.
    Open,
    /// Somebody for sure.
    Name,
    Place,
    Mail,
    Post,
}

/// Parts of addresses that say nothing.
const COMMON: &[&str] = &[
    "example",
    "mail",
    "email",
    "gmail",
    "yahoo",
    "hotmail",
    "outlook",
    "proton",
    "protonmail",
    "posteo",
    "icloud",
    "univ",
    "students",
    "student",
    "math",
    "phys",
    "chem",
    "info",
];

/// What is known of the names before the block is read.
pub struct Hints {
    names: Vec<String>,
    /// What stands before the `@`.
    locals: Vec<String>,
    /// What stands behind it: `redkite`.
    hosts: Vec<String>,
}

impl Hints {
    pub fn new(items: &[Item], looks: &[Look], known: &Known) -> Self {
        let names = known.authors.iter().chain(&known.told);
        // `Suharto`, where the lines around it say that this is somebody
        let single = items.iter().zip(looks).filter(|(_, l)| l.names > 0.95);
        let single = single.filter_map(|(i, _)| i.line());
        let single: Vec<String> = single
            .flat_map(|l| {
                let mut body = l.body.clone();
                page::without_head(&mut body);
                people::persons(&body)
            })
            .map(|p| p.author.name)
            .filter(|n| !n.trim().contains(' '))
            .collect();
        let names = names.chain(&single);
        let mails = items
            .iter()
            .filter(|i| i.line().is_some())
            .flat_map(|i| words::emails(&i.text()).0);
        let mails: Vec<String> = mails.collect();
        let hosts = mails.iter().filter_map(|m| m.split_once('@'));
        let hosts = hosts.flat_map(|(_, host)| host.split('.').rev().skip(1));
        Self {
            names: names.map(|n| tokens(n).join(" ")).collect(),
            hosts: hosts
                .flat_map(|h| h.split('-').map(fold).collect::<Vec<_>>())
                .filter(|h| h.len() > 3 && !COMMON.contains(&h.as_str()))
                .collect(),
            locals: mails
                .iter()
                .filter_map(|m| m.split('@').next().map(fold))
                .collect(),
        }
    }

    fn knows(&self, text: &str) -> bool {
        let text = tokens(text).join(" ");
        self.names.iter().any(|n| !n.is_empty() && *n == text)
    }

    /// How well an address fits, from 0 to 1.
    fn mailed(&self, name: &str) -> f64 {
        let fits = self.locals.iter().map(|l| people::fits_mail(name, l));
        fits.fold(0.0, f64::max)
    }

    /// `Red Kite Engineering` and `ann@redkite.org`
    fn hosts(&self, text: &str) -> bool {
        let whole = fold(text);
        let part = |h: &String| {
            tokens(text)
                .iter()
                .any(|t| t.chars().count() > 4 && h.contains(&fold(t)))
        };
        self.hosts.iter().any(|h| whole.contains(h) || part(h))
    }

    /// What it costs to call this a person.
    pub fn name(&self, name: &str) -> f64 {
        let short = name.split([',', '(']).next().unwrap_or(name).trim();
        let bare = words::without_title(short);
        if self.knows(bare) || self.knows(name) {
            return 0.0;
        }
        if words::is_group(name) && name.split_whitespace().count() > 1 {
            return 0.6;
        }
        let mut cost: f64 = 0.4;
        if name.starts_with("By ") {
            cost += 1.0;
        }
        if !words::is_name(bare) {
            cost += 3.5;
        } else if bare.split_whitespace().count() < 2 && people::is_latin(bare) {
            cost += 1.6;
        }
        if tags::ends_in_country(name) || words::is_place(bare) {
            cost += 2.5;
        }
        if is_region(name) {
            cost += 2.5;
        }
        if words::is_firm(bare) {
            cost += 2.0;
        }
        if bare.split_whitespace().count() > 5 {
            cost += 1.0;
        }
        let mailed = self.mailed(bare);
        cost -= 1.5 * mailed;
        if mailed == 0.0 && self.hosts(bare) {
            cost += 1.5;
        }
        if words::is_given(bare) || initials(bare) {
            cost -= 0.8;
        }
        // `Ann Bee (Roof Systems)`
        let inside = name.split_once(" (").map(|(_, i)| i.trim_end_matches(')'));
        if inside.is_some_and(|i| people::is_latin(i) && people::is_latin(bare)) {
            return cost.max(0.0) + 1.5;
        }
        cost.max(0.0)
    }

    /// What it costs to call this a place.
    pub fn place(&self, text: &str) -> f64 {
        let bare = words::without_title(text.trim());
        let mut cost: f64 = if words::is_place(text)
            || tags::ends_in_country(text)
            || is_region(text)
            || words::is_street(text)
            || words::is_firm(text)
        {
            0.0
        } else if self.hosts(text) && self.mailed(bare) == 0.0 {
            0.1
        } else if text.chars().any(|c| c.is_ascii_digit()) {
            0.4
        } else {
            0.9
        };
        if text.contains(['@', '{', '=']) || text.contains("://") {
            cost += 2.0;
        }
        if words::is_name(bare) {
            if self.knows(bare) {
                cost += 3.0;
            }
            if cost > 0.0 {
                cost += 2.0 * self.mailed(bare);
                if words::is_given(bare) || initials(bare) {
                    cost += 0.9;
                }
            }
            if bare != text.trim() {
                cost += 1.0;
            }
        }
        if tokens(text).len() > 16 {
            cost += 1.5;
        }
        // `Ann Bee, PhD, Cid Dee`
        let parts: Vec<&str> = text.split([',', ';']).map(str::trim).collect();
        // `Ann Bee, Cid Dee, Eve Fox`
        let full = |p: &&str| words::is_name(p) && p.contains(' ') && !words::is_place(p);
        if parts.len() > 2 && parts.iter().all(full) {
            cost += 1.5;
        }
        if parts.last().is_some_and(|p| p.starts_with("and ")) {
            cost += 1.5;
        }
        if parts.len() > 1 {
            for part in parts {
                let bare = words::without_title(part);
                let person = words::is_name(bare)
                    && (words::is_given(bare) || initials(bare) || self.knows(bare))
                    && bare.contains(' ')
                    && !words::is_place(bare);
                if person || words::is_degree(part) && !is_region(text) {
                    cost += 1.5;
                }
            }
        }
        if text.contains(": ") || text.contains('|') {
            cost += 1.5;
        }
        // `Ann Bee – North College`
        let dash = text.split_once(" – ").or_else(|| text.split_once(" — "));
        if let Some((before, _)) = dash {
            let person = words::is_name(before) && before.contains(' ') && !words::is_place(before);
            cost += if person { 2.0 } else { 1.0 };
        }
        if text.contains('(') {
            cost += 0.6 * text.matches('(').count() as f64;
        }
        cost += holds_person(text);
        if text.starts_with(people::is_symbol_char) {
            cost += 2.0;
        }
        cost
    }
}

/// `Fatima al-Hassan (School of Law)`, `North College, and Cid Dee, Oslo`:
/// what it costs that somebody stands in an address.
fn holds_person(text: &str) -> f64 {
    let person = |p: &str| {
        let p = words::without_title(p.trim());
        words::is_name(p) && p.contains(' ') && !words::is_place(p) && !words::is_firm(p)
    };
    let before = text.split_once(" (").is_some_and(|(a, _)| person(a));
    let joined = text
        .split_once(", and ")
        .is_some_and(|(_, b)| b.split_once(',').is_some_and(|(b, _)| person(b)));
    // `A. Bee is with the Grid Institute`, `(A.B., C.D.)`
    let told = [" is ", " are ", " were "].iter().any(|w| text.contains(w));
    let initials = text.split('(').skip(1).any(|p| {
        let inside = p.split(')').next().unwrap_or_default();
        inside.len() > 3
            && inside.contains('.')
            && inside
                .chars()
                .all(|c| c.is_uppercase() || matches!(c, '.' | '-' | ',' | ' '))
    });
    let all = [before, joined, told, initials];
    1.5 * all.iter().filter(|x| **x).count() as f64
}

/// `Three Rivers, MI`, but not `Ann Bee, MD`
fn is_region(text: &str) -> bool {
    let town = text.rsplit_once(", ").map_or(text, |(town, _)| town);
    let last = text.rsplit(", ").next().unwrap_or_default();
    let person = words::is_degree(last) && words::is_name(town) && town.contains(' ');
    words::is_region_end(text) && !person
}

/// `J. R. Whitcombe`
fn initials(name: &str) -> bool {
    name.split_whitespace().any(|w| {
        w.ends_with('.') && w.chars().filter(|c| c.is_alphabetic()).count() <= 2 && w.len() > 1
    })
}

/// How a line is cut into name and place.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cut {
    Whole,
    At(&'static str),
    Brackets,
}

const CUTS: &[Cut] = &[
    Cut::Whole,
    Cut::At(", "),
    Cut::Brackets,
    Cut::At(" | "),
    Cut::At(" – "),
    Cut::At(" — "),
    Cut::At(" - "),
    Cut::At(" / "),
    Cut::At(" · "),
    Cut::At(" • "),
    Cut::At(": "),
    Cut::At("; "),
];

/// The lines between title and abstract that tell who and where.
fn lines_of(items: &[Item], looks: &[Look], tags: &[Tag]) -> Vec<usize> {
    let end = tags.iter().position(|t| {
        matches!(
            t,
            Tag::Abstract | Tag::Keywords | Tag::Body | Tag::Extra | Tag::Codes
        )
    });
    let end = end.unwrap_or(tags.len());
    // What is tagged so among the authors is none.
    let first = tags[..end].iter().position(|t| *t == Tag::Names);
    let title = tags[..first.unwrap_or(end)]
        .iter()
        .rposition(|t| matches!(t, Tag::Title | Tag::Subtitle));
    let from = title.map_or(0, |t| t + 1);
    let sure = |at: usize| matches!(tags[at], Tag::Names | Tag::Place | Tag::Contact);
    (from..end)
        .filter(|&at| {
            let look = &looks[at];
            // `Omar Lake (Huttenet)` among others of its kind.
            let near = (from..end).any(|o| {
                let close = at.abs_diff(o) == 1 && items[o].par == items[at].par;
                sure(o) && close && tags::alike(&items[o], &items[at])
            });
            // Whatever stands inside the block belongs to it.
            let within = look.count <= 14
                && !(look.text.trim_end().ends_with('.') && look.count > 5)
                && !look.text.contains(": ")
                && tags[from..at].contains(&Tag::Names)
                && (at + 1..end).any(|o| sure(o) && items[o].par <= items[at].par + 3);
            let last = at > from
                && look.count <= 8
                && tags[at - 1] == Tag::Names
                && items[at - 1].par == items[at].par;
            let own = sure(at) || near || within || last;
            let says = look.date
                || look.old
                || look.licence
                || look.thanks
                || look.status
                || super::reader::other_work(look)
                || look.prose && !look.byline && look.count > 24
                || look.web
                || look.orcid
                || look.dedication
                || tags[at] == Tag::Label
                    && !look.mail
                    && (words::is_supervision(&look.text) || words::is_cover_line(&look.text))
                || signs_too(&look.text).is_some()
                // `Supervision: Dr. Eve Fox`
                || look.text.split_once(": ").is_some_and(|(word, _)| {
                    !(words::is_name(word) && word.contains(' ')) && !look.mail
                })
                || super::kinds::is_note_label(&look.text)
                || super::kinds::is_legend(&look.text)
                || super::kinds::is_source(&look.text)
                || words::says_equal(&look.text)
                || words::says_corresponding(&look.text)
                || look.lead.is_some()
                || look.head.is_some();
            own && !says && !items[at].used && items[at].line().is_some()
        })
        .collect()
}

/// Puts [`CUT`] for the separators, but not in notes, and counts them.
fn mark(body: &mut Inlines, open: &str, close: &str) -> usize {
    let mut found = 0;
    for inline in body {
        match inline {
            Inline::Text(t) => {
                found += t.matches(open).count();
                let cut = CUT.to_string();
                *t = t.replace(open, &cut).replace(close, &cut);
            }
            Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b) | Inline::Colored(_, b) => {
                found += mark(b, open, close)
            }
            _ => {}
        }
    }
    found
}

fn cut(body: &Inlines, how: Cut) -> Option<Vec<Inlines>> {
    let (open, close) = match how {
        Cut::Whole => return Some(vec![body.clone()]),
        Cut::At(word) => (word, word),
        Cut::Brackets => ("(", ")"),
    };
    // `Moe, Lind and Aas`: family names alone.
    if how == Cut::At(", ") && people::is_family_list(&plain(body)) {
        return None;
    }
    let mut body = body.clone();
    let found = mark(&mut body, open, close);
    if found == 0 {
        return None;
    }
    let parts = text::split(&body, &|c| c == CUT, false);
    match how {
        Cut::Brackets => (parts.len() == 2 * found + 1).then_some(parts),
        Cut::At(", ") => {
            // `Ann Bee, PhD, North College`
            let mut parts = parts.into_iter();
            let mut head = parts.next()?;
            let mut rest: Vec<Inlines> = Vec::new();
            for part in parts {
                if rest.is_empty() && words::is_degree(squeeze(&plain(&part)).trim()) {
                    head.push(Inline::Text(", ".into()));
                    head.extend(part);
                } else {
                    rest.push(part);
                }
            }
            let mut whole = Inlines::new();
            for part in rest {
                if !whole.is_empty() {
                    whole.push(Inline::Text(", ".into()));
                }
                whole.extend(part);
            }
            (!whole.is_empty()).then(|| vec![head, whole])
        }
        _ => Some(parts),
    }
}

fn pieces(items: &[Item], lines: &[usize], how: Cut, hints: &Hints) -> Option<Vec<Piece>> {
    let mut out: Vec<Piece> = Vec::new();
    let mut any = false;
    let mut link_above = false;
    for &item in lines {
        let mut line = items[item].line()?.clone();
        if !words::is_place(&plain(&line.body)) {
            // `By Ann Bee`
            page::without_head(&mut line.body);
        }
        let (mails, rest) = page::line_mails(&line.body);
        // `{ann, cid}@x.org` is not cut.
        let only = !mails.is_empty() && people::only_filler(&rest);
        // Nor is `Ann Bee (with Cid Dee)`.
        let joined = people::persons(&line.body).iter().any(|p| p.joined);
        let parts = match cut(&line.body, how).filter(|_| !only && !joined) {
            Some(parts) => {
                any = true;
                parts
            }
            None => vec![line.body.clone()],
        };
        let mut inside = false;
        let split = parts.len() > 1;
        let full = |p: &Person| words::is_name(&p.author.name) && p.author.name.contains(' ');
        for (n, part) in parts.into_iter().enumerate() {
            let part = text::trim(part, &[',', ';', '|', '·', '•', '/']);
            if text::is_blank(&part) {
                continue;
            }
            let (mut mails, rest) = page::line_mails(&part);
            let who = people::persons(&part);
            let rest = page::without_empty(&squeeze(&rest));
            let rest = rest.trim_matches(|c: char| {
                c.is_whitespace() || matches!(c, ',' | ';' | '·' | '|' | '<' | '>' | '•')
            });
            // `and` between two authors
            let link = matches!(rest, "and" | "und" | "et" | "y" | "e" | "&" | "by");
            let rest = if link { "" } else { rest };
            if link && mails.is_empty() {
                link_above = true;
                continue;
            }
            let named = mails.is_empty() || !people::only_filler(rest);
            if !named && rest.is_empty() && mails.is_empty() {
                continue;
            }
            // In brackets there is no name.
            let row = items[item].row;
            let kind = if !named {
                Kind::Mail
            } else if joined || row == Some(true) && !split && !who.is_empty() {
                Kind::Name
            } else if row == Some(false) && !split {
                Kind::Place
            } else if words::is_post(rest)
                && !words::is_place(rest)
                && words::post_at(rest).is_none()
            {
                Kind::Post
            } else if how == Cut::Brackets && any && n % 2 == 1 {
                Kind::Place
            } else if how == Cut::Brackets && split && who.iter().any(full) {
                Kind::Name
            } else {
                Kind::Open
            };
            let mut name: f64 = match who.is_empty() {
                true => 9.0,
                false => who.iter().map(|p| hints.name(&p.author.name)).sum(),
            };
            // The line should have been cut there.
            if [" | ", " – ", " — "].iter().any(|by| rest.contains(by)) {
                name += 1.5;
            }
            let first = who.first().map(|p| p.author.name.clone());
            let small = matches!(part.first(), Some(Inline::SmallCaps(_)));
            let slanted = matches!(part.as_slice(), [Inline::Emph(_)]);
            let place = hints.place(rest);
            mails.dedup();
            let at = words::post_at(rest);
            let place_line = at.map_or(rest, |(_, place)| place);
            out.push(Piece {
                item,
                apart: std::mem::take(&mut link_above) || words::ordinals(rest).is_some(),
                inside,
                words: tokens(rest),
                placed: words::is_place(place_line),
                house: words::is_house(place_line),
                unit: words::is_unit(place_line),
                two: place_line.contains(", "),
                country: words::is_country(place_line),
                code: !words::is_street(place_line)
                    && !place_line.contains(',')
                    && place_line
                        .split_whitespace()
                        .any(|w| w.len() > 2 && w.chars().all(|c| c.is_ascii_digit() || c == '-')),
                line: place_line.to_string(),
                post: at.map(|(post, _)| post.to_string()),
                text: rest.to_string(),
                mails,
                kind,
                name: if first.is_some() { name } else { 9.0 },
                place,
                look: (!split).then(|| {
                    let size = (line.size * 10.0) as i64;
                    (size, line.bold || text::is_bold(&part), small, slanted)
                }),
                who,
            });
            inside = true;
        }
    }
    (any || how == Cut::Whole).then_some(out)
}

/// Marks behind names lead to their places in another way.
fn is_marked(pieces: &[Piece]) -> bool {
    let named = |p: &&Piece| {
        matches!(p.kind, Kind::Open | Kind::Name)
            // `4 Quay Street`
            && !p.text.starts_with(|c: char| c.is_ascii_digit())
            && !p.who.is_empty()
            && p.name / (p.who.len() as f64) < 1.5
    };
    let opens = |m: &String| pieces.iter().any(|p| p.text.starts_with(m.as_str()));
    let leads = |m: &String| !people::is_symbol(m) || opens(m);
    pieces
        .iter()
        .filter(named)
        .any(|p| p.who.iter().any(|p| p.marks.iter().any(leads)))
}

/// What it costs to read these pieces as names and the others as places.
fn cost(sheet: &Sheet, heads: &[bool]) -> f64 {
    let (pieces, items) = (sheet.pieces, sheet.items);
    let mut out = 0.0;
    let first = pieces.iter().position(|p| p.kind != Kind::Mail);
    if first.is_none_or(|at| !heads[at]) {
        return 1000.0;
    }
    let named: Vec<usize> = (0..pieces.len()).filter(|&i| heads[i]).collect();
    let others: Vec<usize> = (0..pieces.len())
        .filter(|&i| !heads[i] && pieces[i].kind != Kind::Mail)
        .collect();
    let same = |a: usize, b: usize| pieces[a].words == pieces[b].words;
    for &at in &named {
        out += pieces[at].name;
        // Nobody signs twice.
        if named.iter().any(|&o| o != at && same(o, at)) {
            out += 2.0;
        }
        // Nor is anybody a place of work.
        if others.iter().any(|&o| same(o, at)) {
            out += 1.5;
        }
    }
    // Parts of a line do not show how they look.
    let look = named.iter().find_map(|&i| pieces[i].look);
    let other = |i: usize| pieces[i].look.is_some() && look.is_some() && pieces[i].look != look;
    let apart = others.iter().all(|&i| other(i));
    let mixed = others.iter().any(|&i| other(i));
    for &at in &others {
        let piece = &pieces[at];
        if piece.kind == Kind::Post {
            continue;
        }
        let mut own = piece.place;
        if others.iter().any(|&o| o != at && same(o, at)) {
            own -= 0.6;
        }
        // `Tierra Alta` below the observatory.
        let above = at.checked_sub(1).filter(|&a| !heads[a]);
        if above.is_some_and(|a| pieces[a].kind == Kind::Place || pieces[a].placed) {
            own -= 0.5;
        }
        out += own.max(0.0);
        if look.is_some() && piece.look == look && mixed {
            out += 0.7;
        }
    }
    let odd = named.iter().filter(|&&i| other(i)).count();
    out += odd as f64;
    if apart && !others.is_empty() {
        out -= 1.0;
    }
    // `Ann Bee, Cid Dee` and nobody alone below them
    for pair in named.windows(2) {
        let (a, b) = (&pieces[pair[0]], &pieces[pair[1]]);
        let below = pair[0] + 1 == pair[1] && !b.inside;
        let more = pieces.get(pair[1] + 1).is_some_and(|p| p.inside);
        if below && (a.who.len() > 1 || a.inside) && b.who.len() == 1 && !more {
            out += 0.8;
        }
        // `Ann Bee` and below her `Red Kite, Oslo`
        if below && more && !a.inside && a.who.len() == 1 && !heads[pair[1] + 1] {
            out += 0.6;
        }
    }
    out -= sheet.openers(heads);
    out -= sheet.lines(heads);
    // In a cell the name comes first, and only once.
    for (at, piece) in pieces.iter().enumerate() {
        let item = &items[piece.item];
        let Some(cell) = item.cell else { continue };
        let opens = at == 0 || items[pieces[at - 1].item].cell != Some(cell);
        if opens != heads[at] && !(heads[at] && heads[at - 1]) {
            out += if opens { 1.0 } else { 1.5 };
        }
    }
    out + sizes(sheet, heads)
}

/// What only the units as wholes tell: whether each has its place, and
/// whether the addresses fit.
fn sizes(sheet: &Sheet, heads: &[bool]) -> f64 {
    /// A [`Unit`] in numbers, since thousands are weighed.
    #[derive(Default)]
    struct Size {
        who: usize,
        name: usize,
        served: bool,
        places: usize,
        lines: usize,
        country: bool,
        mails: usize,
        mail: usize,
        code: bool,
    }
    let mut all: Vec<Size> = Vec::new();
    let mut state = State::default();
    let mut before = false;
    let mut waiting = (0, 0);
    let mut pool: usize = 0;
    for (at, piece) in sheet.pieces.iter().enumerate() {
        if heads[at] {
            if !before {
                all.push(Size {
                    name: at,
                    served: true,
                    ..Default::default()
                });
                state = State::default();
            }
            if let Some(unit) = all.last_mut() {
                unit.who += piece.who.len();
                unit.served &= piece.who.iter().all(|p| p.author.email.is_some());
                if waiting.0 > 0 {
                    unit.mails += waiting.0;
                    unit.mail = waiting.1;
                    waiting.0 = 0;
                }
            }
            before = true;
            continue;
        }
        before = false;
        let several = all.len() > 1;
        let Some(unit) = all.last_mut() else {
            waiting = (waiting.0 + piece.mails.len(), at);
            continue;
        };
        if piece.kind == Kind::Mail && piece.mails.len() > unit.who.max(1) && several {
            // One line for all
            pool += piece.mails.len();
        } else if !piece.mails.is_empty() {
            unit.mails += piece.mails.len();
            unit.mail = at;
        }

        unit.lines += usize::from(piece.kind != Kind::Post);
        if matches!(piece.kind, Kind::Mail | Kind::Post) {
            continue;
        }
        if state.opens(piece, unit.places == 0) {
            unit.places += 1;
            unit.country = piece.country;
            unit.code = piece.code;
        } else {
            unit.country = false;
            unit.code = false;
        }
    }
    let mut out = 0.0;
    let count = |f: &dyn Fn(&Size) -> bool| all.iter().filter(|u| f(u)).count();
    let homes = count(&|u| u.places > 0);
    let mailed = count(&|u| u.mails > 0 || u.served);
    let shared = all.len() > 1 && homes == 1 && all.last().is_some_and(|u| u.places > 0);
    if shared {
        out += 0.2;
        // `Ann Bee \\ ann@x.org \\ Tidal Studies \\ Oslo`
        let (last, first) = (all.len() - 1, all[0].mails + usize::from(all[0].served));
        if first > 0 && all[last].mails == 0 && !all[last].served {
            out += 0.9;
        }
    } else if homes > 0 {
        out += 1.5 * (all.len() - homes) as f64;
    }
    let people: usize = all.iter().map(|u| u.who).sum();
    if pool > 0 {
        out += 0.8 * pool.abs_diff(people) as f64;
    } else if mailed * 2 > all.len() {
        out += 0.8 * (all.len() - mailed) as f64;
    }
    if homes == all.len() && !shared {
        let alike = |n: usize| all.iter().filter(|u| u.lines == n).count();
        let usual = all.iter().map(|u| alike(u.lines)).max().unwrap_or(0);
        out += 0.25 * (all.len() - usual) as f64;
        // One like the other
        if usual == all.len() && usual > 1 {
            out -= 0.4 * (usual - 1) as f64;
        }
    }
    for unit in &all {
        if unit.mails > unit.who {
            out += 1.5 * (unit.mails - unit.who) as f64;
        }
        if unit.mails > 0 && unit.mails < unit.who {
            out += 0.4 * (unit.who - unit.mails) as f64;
            // `Ann Bee \\ Tidal Studies \\ ann@x.org`
            let fits = sheet.fits[unit.mail].get(unit.name);
            let stacked = heads.get(unit.name + 1) == Some(&true)
                && !sheet.pieces[unit.name + 1].inside
                && sheet.pieces[unit.name].who.len() == 1;
            if unit.mails == 1 && stacked && fits.is_some_and(|f| *f >= 0.5) {
                out += 0.4;
            }
        }
        if unit.who == 1 && unit.mails == 1 {
            out += sheet.stranger(unit.name, unit.mail, heads);
        }
        if unit.places == 1 && (unit.country || unit.code) {
            out += 1.0;
        }
        if unit.places > 1 && unit.who > 1 {
            out += 0.8;
        }
    }
    out
}

/// The pieces, and how well each name fits each address.
struct Sheet<'a> {
    pieces: &'a [Piece],
    items: &'a [Item],
    fits: Vec<Vec<f64>>,
    /// Cut at `; `
    list: bool,
}

impl<'a> Sheet<'a> {
    fn new(pieces: &'a [Piece], items: &'a [Item], how: Cut) -> Self {
        let local = |p: &Piece| {
            let mail = p.mails.first()?;
            mail.split('@').next().map(fold)
        };
        let fit = |piece: &Piece, local: &str| {
            let all = piece.who.iter();
            all.map(|p| people::fits_mail(&p.author.name, local))
                .fold(0.0, f64::max)
        };
        let row = |mail: &Piece| match local(mail) {
            Some(local) => pieces.iter().map(|p| fit(p, &local)).collect(),
            None => Vec::new(),
        };
        Self {
            pieces,
            items,
            fits: pieces.iter().map(row).collect(),
            list: how == Cut::At("; "),
        }
    }

    /// `Ann Bee | Oslo`, and the next line like it. A list, such as `Ann Bee;
    /// Cid Dee`, has only names or none.
    fn lines(&self, heads: &[bool]) -> f64 {
        let mut rows = 0;
        let mut from = 0;
        let mut out = 0.0;
        while from < heads.len() {
            let to = (from + 1..heads.len()).find(|&at| !self.pieces[at].inside);
            let to = to.unwrap_or(heads.len());
            let mixed = heads[from..to].contains(&true) && heads[from..to].contains(&false);
            if self.list {
                out -= if mixed { 1.0 } else { 0.0 };
            } else if to - from > 1 {
                let one = heads[from] && !heads[from + 1..to].contains(&true);
                rows = if one { rows + 1 } else { -80 };
            }
            from = to;
        }
        out + 0.3 * f64::from((rows - 1).clamp(0, 3))
    }

    /// Where every paragraph opens with one name, all is in order.
    fn openers(&self, heads: &[bool]) -> f64 {
        let par = |at: usize| self.items[self.pieces[at].item].par;
        let mut pars = 0;
        let mut from = 0;
        while from < heads.len() {
            let to = (from..heads.len())
                .find(|&at| par(at) != par(from))
                .unwrap_or(heads.len());
            let mail = self.pieces[from..to].iter().all(|p| p.kind == Kind::Mail);
            if !mail {
                let one = heads[from] && !heads[from + 1..to].contains(&true);
                if !one || to - from < 2 {
                    return 0.0;
                }
                pars += 1;
            }
            from = to;
        }
        0.5 * (pars as f64 - 1.0).max(0.0)
    }

    /// Whether an address below one name fits another one better.
    fn stranger(&self, name: usize, mail: usize, heads: &[bool]) -> f64 {
        let fits = &self.fits[mail];
        if fits.get(name).is_none_or(|f| *f > 0.0) {
            return 0.0;
        }
        let mut others = fits.iter().zip(heads);
        if others.any(|(fit, head)| *head && *fit >= 0.5) {
            2.0
        } else {
            0.3
        }
    }
}

/// The house of the last place, and what followed it.
#[derive(Default)]
struct State {
    housed: bool,
    full: bool,
}

impl State {
    /// Whether a line begins a place of its own, such as `North College,
    /// Oslo` below `South University, Lima`.
    fn opens(&mut self, line: &Piece, first: bool) -> bool {
        let house = line.house || line.placed && (line.two || !line.unit);
        let whole = self.full || line.two && line.unit;
        let new = first || self.housed && whole && line.placed || line.apart;
        if new {
            (self.housed, self.full) = (house || line.two, false);
        }
        self.full |= line.two && line.placed || self.housed && !line.placed;
        self.housed |= house;
        new
    }
}

fn units(pieces: &[Piece], heads: &[bool], items: &[Item]) -> Block {
    let mut block = Block::default();
    let mut before = false;
    let mut waiting: Vec<String> = Vec::new();
    let mut state = State::default();
    // The cells of the people of the last unit
    let mut cells: Vec<(usize, Option<usize>)> = Vec::new();
    for (piece, &head) in pieces.iter().zip(heads) {
        block.used.push(piece.item);
        let cell = items[piece.item].cell;
        // `Ann Bee | Cid Dee \\ North College`: she has no place in her cell.
        let own = |c: &(usize, Option<usize>)| c.1 == cell;
        if let Some(from) = cells
            .iter()
            .position(own)
            .filter(|&n| !head && cell.is_some() && n > 0)
        {
            let who = block.units.last_mut().map(|u| u.who.split_off(from));
            block.units.push(Unit {
                at: cells[from].0,
                who: who.unwrap_or_default(),
                ..Default::default()
            });
            cells.drain(..from);
        }
        if head {
            if !before {
                cells.clear();
                block.units.push(Unit {
                    at: piece.item,
                    ..Default::default()
                });
                state = State::default();
            }
            if let Some(unit) = block.units.last_mut() {
                unit.who.extend(piece.who.iter().cloned());
                cells.extend(piece.who.iter().map(|_| (piece.item, cell)));
                unit.mails.append(&mut waiting);
            }
            before = true;
            continue;
        }
        before = false;
        let Some(unit) = block.units.last_mut() else {
            waiting.extend(piece.mails.iter().cloned());
            continue;
        };
        unit.mails.extend(piece.mails.iter().cloned());
        match piece.kind {
            Kind::Mail => {}
            Kind::Post => unit.posts.push(piece.text.clone()),
            _ => {
                unit.posts.extend(piece.post.clone());
                if state.opens(piece, unit.places.is_empty()) {
                    unit.places.push(piece.line.clone());
                } else if let Some(last) = unit.places.last_mut() {
                    let gap = if last.ends_with(',') { " " } else { ", " };
                    last.push_str(gap);
                    last.push_str(&piece.line);
                }
            }
        }
    }
    let homes = block.units.iter().filter(|u| !u.places.is_empty()).count();
    let last = block.units.last().is_some_and(|u| !u.places.is_empty());
    block.shared = block.units.len() > 1 && homes == 1 && last;
    block.used.dedup();
    block
}

/// Tries every way to begin, and betters each one line by line.
fn best(pieces: &[Piece], items: &[Item], tags: &[Tag], how: Cut) -> Option<(f64, Vec<bool>)> {
    let sheet = Sheet::new(pieces, items, how);
    let free = |i: usize| pieces[i].kind == Kind::Open && !pieces[i].who.is_empty();
    let sure = |i: usize| pieces[i].kind == Kind::Name;
    let n = pieces.len();
    let mut starts: Vec<Vec<bool>> = Vec::new();
    let mut add = |f: &dyn Fn(usize) -> bool| {
        let heads: Vec<bool> = (0..n).map(|i| sure(i) || free(i) && f(i)).collect();
        if !starts.contains(&heads) {
            starts.push(heads);
        }
    };
    add(&|i| tags[pieces[i].item] == Tag::Names && !pieces[i].inside);
    add(&|i| pieces[i].name < pieces[i].place);
    add(&|i| i == 0 || items[pieces[i].item].cell != items[pieces[i - 1].item].cell);
    add(&|i| i == 0 || items[pieces[i].item].par != items[pieces[i - 1].item].par);
    add(&|i| !pieces[i].inside);
    add(&|i| pieces[i].look == pieces[0].look);
    add(&|i| i == 0 || pieces[i - 1].kind == Kind::Mail);
    add(&|i| pieces.get(i + 1).is_some_and(|p| p.kind == Kind::Mail));
    for step in 2..=6.min(n) {
        add(&|i| i % step == 0);
    }
    for lines in 1..=6.min(n) {
        add(&|i| i < lines);
    }
    let mut out: Option<(f64, Vec<bool>)> = None;
    for mut heads in starts {
        let mut now = cost(&sheet, &heads);
        // Every round makes it cheaper, so it ends.
        for _ in 0..n {
            let mut better = None;
            for at in (0..n).filter(|&i| free(i)) {
                heads[at] = !heads[at];
                let new = cost(&sheet, &heads);
                heads[at] = !heads[at];
                if new + 1e-6 < better.map_or(now, |(c, _)| c) {
                    better = Some((new, at));
                }
            }
            if let Some((new, at)) = better {
                heads[at] = !heads[at];
                now = new;
                continue;
            }
            // Equal lines change together.
            let equal =
                |at: usize| (0..n).filter(move |&o| free(o) && pieces[o].words == pieces[at].words);
            let mut found = false;
            for at in (0..n).filter(|&i| free(i) && equal(i).count() > 1) {
                let mut other = heads.clone();
                for o in equal(at) {
                    other[o] = !heads[at];
                }
                let new = cost(&sheet, &other);
                if new + 1e-6 < now {
                    (heads, now, found) = (other, new, true);
                    break;
                }
            }
            if !found {
                break;
            }
        }
        if out.as_ref().is_none_or(|(c, _)| now + 1e-6 < *c) {
            out = Some((now, heads));
        }
    }
    out
}

/// Whether some line, and those equal to it, would do as well the other way.
fn in_doubt(pieces: &[Piece], items: &[Item], how: Cut, heads: &[bool]) -> bool {
    let sheet = Sheet::new(pieces, items, how);
    let now = cost(&sheet, heads);
    let free = |i: &usize| pieces[*i].kind == Kind::Open && !pieces[*i].who.is_empty();
    (0..pieces.len()).filter(free).any(|at| {
        let mut other = heads.to_vec();
        for o in (0..pieces.len()).filter(free) {
            if pieces[o].words == pieces[at].words {
                other[o] = !heads[at];
            }
        }
        cost(&sheet, &other) < now + 0.6
    })
}

/// The reading of the author block that fits best, if it can be read by
/// where the lines stand.
pub fn read(items: &[Item], looks: &[Look], tags: &[Tag], known: &Known) -> Option<Block> {
    let lines = lines_of(items, looks, tags);
    if lines.is_empty() || lines.len() > 60 {
        return None;
    }
    // `A. Bee is with the Grid Institute` says itself whose place it is.
    if lines.iter().any(|&at| words::says_with(&items[at].text())) {
        return None;
    }
    // `Ann Bee* & Cid Dee**` over `* Reader …`, `** Barrister …`: the marks say
    // who is who, wherever the lines stand.
    let carried: Vec<String> = (lines.iter().filter(|&&at| tags[at] == Tag::Names))
        .filter_map(|&at| items[at].line())
        .flat_map(|l| people::persons(&l.body))
        .flat_map(|p| p.marks)
        .collect();
    let mut led: Vec<&String> = (0..looks.len())
        .filter_map(|at| looks[at].mark.as_ref())
        .filter(|m| people::marks_of(m).iter().any(|m| carried.contains(m)))
        .collect();
    led.sort_unstable();
    led.dedup();
    if led.len() > 1 && led.iter().all(|m| people::is_symbol(m)) {
        return None;
    }
    // `Ann Bee, Fellow, IEEE, Cid Dee`: a rank, but no place.
    let ranked = |&at: &usize| {
        let text = items[at].text();
        let text = text.replace(", and ", ", ").replace(" and ", ", ");
        let mut parts = text.split(", ").map(str::trim);
        !words::is_place(&text)
            && !text.contains('@')
            && parts.clone().any(words::is_membership)
            && parts.all(|p| words::is_membership(p) || p == "IEEE" || words::is_name(p))
    };
    if lines.iter().any(ranked) {
        return None;
    }
    let hints = Hints::new(items, looks, known);
    let mut out: Option<(f64, Vec<Piece>, Vec<bool>, Cut)> = None;
    for &how in CUTS {
        let Some(pieces) = pieces(items, &lines, how, &hints) else {
            continue;
        };
        if is_marked(&pieces) {
            return None;
        }
        if pieces.is_empty() || pieces.len() > 80 {
            continue;
        }
        let Some((mut cost, heads)) = best(&pieces, items, tags, how) else {
            continue;
        };
        if how != Cut::Whole {
            cost += 0.2;
        }
        if out.as_ref().is_none_or(|(c, ..)| cost + 1e-6 < *c) {
            out = Some((cost, pieces, heads, how));
        }
    }
    let (cost, pieces, heads, how) = out?;
    let mut block = units(&pieces, &heads, items);
    block.doubt = in_doubt(&pieces, items, how, &heads);
    // `Report of the Harbour Committee` alone names nobody.
    let told = |u: &Unit| !u.places.is_empty() || !u.mails.is_empty();
    let own = |u: &Unit| {
        u.who
            .iter()
            .any(|p| p.author.email.is_some() || p.author.note.is_some())
    };
    if lines.len() == 1
        && tags[lines[0]] != Tag::Names
        && !block.units.iter().any(|u| told(u) || own(u))
    {
        return None;
    }
    block.used = lines;
    (cost < 900.0 && !block.units.is_empty()).then_some(block)
}

/// What is wrong with the authors that a reading gave, whichever it was.
pub fn faults(people: &People, left: &[String], hints: &Hints) -> f64 {
    let mut people = people.clone();
    people.settle();
    let mut out = 0.0;
    let persons = &people.persons;
    let homes = persons
        .iter()
        .filter(|p| !p.author.affiliations.is_empty())
        .count();
    let mailed = persons.iter().filter(|p| p.author.email.is_some()).count();
    for person in persons {
        let author = &person.author;
        out += hints.name(&author.name);
        if author.affiliations.is_empty() && homes > 0 {
            out += 1.5;
        }
        match &author.email {
            Some(mail) => {
                let local = fold(mail.split('@').next().unwrap_or_default());
                let own = people::fits_mail(&author.name, &local);
                let other = persons
                    .iter()
                    .filter(|p| p.author.name != author.name)
                    .any(|p| people::fits_mail(&p.author.name, &local) >= 0.5);
                out += if own <= 0.0 && other { 2.0 } else { 0.0 };
            }
            None if mailed * 2 > persons.len() => out += 0.8,
            None => {}
        }
    }
    if persons.is_empty() {
        out += 5.0;
    }
    for (at, a) in people.affiliations.iter().enumerate() {
        let line = people::describe(a);
        if !persons.iter().any(|p| p.author.affiliations.contains(&at)) {
            out += 1.5;
        }
        // A person among the places.
        for part in line.split([',', ';']).map(str::trim) {
            let bare = words::without_title(part);
            let person = words::is_name(bare) && hints.place(part) > 1.5;
            if person || words::is_degree(part) && !is_region(&line) {
                out += 2.0;
            }
        }
        out += holds_person(&line);
        // `Lecturer. North College`, `North College, phone 12 34`, and three
        // colleges as one
        let parts: Vec<&str> = line.split([',', ';', '.']).map(str::trim).collect();
        let houses = parts.iter().filter(|p| words::is_house(p)).count();
        let more = |p: &&str| words::is_phone(p) || words::is_post(p) && !words::is_place(p);
        if parts.iter().any(more) {
            out += 0.6;
        }
        if houses > 2 {
            out += 0.6;
        }
        // `School of Law` is a part of the college that stands beside it.
        let whole = words::is_place(&line) || words::is_firm(&line) || line.contains(", ");
        let small = words::is_unit(&line) && !words::is_house(&line) || !whole;
        if small
            && persons
                .iter()
                .any(|p| p.author.affiliations.contains(&at) && p.author.affiliations.len() > 1)
        {
            out += 0.6;
        }
        if line.contains(" – ") {
            out += 1.0;
        }
        // Marks that nobody took off.
        let bare = !line.chars().any(char::is_alphabetic);
        if bare || line.starts_with(people::is_symbol_char) || line.contains("; (") {
            out += 2.0;
        }
        if line.contains(['@', '|']) || line.contains(": ") || line.matches('(').count() > 1 {
            out += 1.5;
        }
    }
    // Nobody works at `Chile`.
    let alone = |p: &&Person| match p.author.affiliations.as_slice() {
        [one] => people
            .affiliations
            .get(*one)
            .is_some_and(|a| words::is_country(&people::describe(a))),
        _ => false,
    };
    out += persons.iter().filter(alone).count() as f64;
    out += people.open.len() as f64;
    out += 1.2 * left.len() as f64;
    out
}

/// The names of one reading and where everybody works, to tell two apart.
pub fn outcome(people: &People) -> Vec<(String, Vec<String>, String)> {
    let mut people = people.clone();
    people.settle();
    // `North College (Peru)` and `North College, Peru` say the same.
    let bare = |s: &str| {
        let words = tokens(&fold(s));
        words
            .strip_prefix(&["by".to_string()])
            .unwrap_or(&words)
            .join(" ")
    };
    let home = |i: &usize| {
        let a = people.affiliations.get(*i)?;
        Some(bare(&people::describe(a)))
    };
    let persons = people.persons.iter().map(|p| {
        let mut homes: Vec<String> = p.author.affiliations.iter().filter_map(home).collect();
        homes.sort();
        let mail = p.author.email.clone().unwrap_or_default();
        (bare(&p.author.name), homes, mail)
    });
    persons.collect()
}

/// Everybody of a unit, by their places among all persons.
pub fn ranges(block: &Block) -> Vec<Range<usize>> {
    let mut from = 0;
    let all = block.units.iter().map(|u| {
        let range = from..from + u.who.len();
        from = range.end;
        range
    });
    all.collect()
}
