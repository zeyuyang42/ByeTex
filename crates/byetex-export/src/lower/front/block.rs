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
use super::reader::Known;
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
    /// Size, weight and style: names look alike.
    look: (i64, bool, bool, bool),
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

/// What is known of the names before the block is read.
pub struct Hints {
    names: Vec<String>,
    /// What stands before the `@`.
    locals: Vec<String>,
}

impl Hints {
    pub fn new(items: &[Item], known: &Known) -> Self {
        let names = known.authors.iter().chain(&known.told);
        let mails = items
            .iter()
            .filter(|i| i.line().is_some())
            .flat_map(|i| words::emails(&i.text()).0);
        Self {
            names: names.map(|n| tokens(n).join(" ")).collect(),
            locals: mails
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
        cost -= 1.5 * self.mailed(bare);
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
        if text.contains(" – ") || text.contains(" — ") {
            cost += 1.0;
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
    1.5 * f64::from(u8::from(before) + u8::from(joined))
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
    let title = tags[..end]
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
            let own = sure(at) || near;
            let says = look.date
                || look.old
                || look.licence
                || look.thanks
                || look.status
                || look.prose && !look.byline && look.count > 24
                || look.web
                || look.orcid
                || look.dedication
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
        let line = items[item].line()?;
        let parts = match cut(&line.body, how) {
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
            let kind = if !named {
                Kind::Mail
            } else if words::is_post(rest) && !words::is_place(rest) {
                Kind::Post
            } else if how == Cut::Brackets && any && n % 2 == 1 {
                Kind::Place
            } else if how == Cut::Brackets && split && who.iter().any(|p| full(p)) {
                Kind::Name
            } else {
                Kind::Open
            };
            let name = match who.is_empty() {
                true => 9.0,
                false => who.iter().map(|p| hints.name(&p.author.name)).sum(),
            };
            let first = who.first().map(|p| p.author.name.clone());
            let small = matches!(part.first(), Some(Inline::SmallCaps(_)));
            let slanted = matches!(part.as_slice(), [Inline::Emph(_)]);
            let place = hints.place(rest);
            mails.dedup();
            out.push(Piece {
                item,
                apart: std::mem::take(&mut link_above),
                inside,
                text: rest.to_string(),
                mails,
                kind,
                name: if first.is_some() { name } else { 9.0 },
                place,
                look: (
                    (line.size * 10.0) as i64,
                    line.bold || text::is_bold(&part),
                    small,
                    slanted,
                ),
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
fn cost(pieces: &[Piece], items: &[Item], heads: &[bool], hints: &Hints) -> f64 {
    let mut out = 0.0;
    let first = pieces.iter().position(|p| p.kind != Kind::Mail);
    if first.is_none_or(|at| !heads[at]) {
        return 1000.0;
    }
    let named: Vec<usize> = (0..pieces.len()).filter(|&i| heads[i]).collect();
    let others: Vec<usize> = (0..pieces.len())
        .filter(|&i| !heads[i] && pieces[i].kind != Kind::Mail)
        .collect();
    let same = |a: usize, b: usize| tokens(&pieces[a].text) == tokens(&pieces[b].text);
    for &at in &named {
        out += pieces[at].name;
        // Nobody signs twice.
        if named.iter().any(|&o| o != at && same(o, at)) {
            out += 2.0;
        }
    }
    let look = pieces[named[0]].look;
    let apart = others.iter().all(|&i| pieces[i].look != look);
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
        if above.is_some_and(|a| pieces[a].kind == Kind::Place || words::is_place(&pieces[a].text))
        {
            own -= 0.5;
        }
        out += own.max(0.0);
        if piece.look == look && others.iter().any(|&o| pieces[o].look != look) {
            out += 0.7;
        }
    }
    let odd = named.iter().filter(|&&i| pieces[i].look != look).count();
    out += odd as f64;
    if apart && !others.is_empty() {
        out -= 1.0;
    }
    // In a cell the name comes first, and only once.
    for (at, piece) in pieces.iter().enumerate() {
        let item = &items[piece.item];
        let Some(cell) = item.cell else { continue };
        let opens = at == 0 || items[pieces[at - 1].item].cell != Some(cell);
        if opens != heads[at] && !(heads[at] && heads[at - 1]) {
            out += if opens { 1.0 } else { 1.5 };
        }
    }
    let block = units(pieces, heads);
    let count = |f: &dyn Fn(&Unit) -> bool| block.units.iter().filter(|u| f(u)).count();
    let all = block.units.len();
    let homes = count(&|u| !u.places.is_empty());
    let mailed = count(&|u| !u.mails.is_empty() || u.who.iter().all(|p| p.author.email.is_some()));
    if block.shared {
        out += 0.2;
    } else if homes > 0 {
        out += 1.5 * (all - homes) as f64;
    }
    if mailed * 2 > all {
        out += 0.8 * (all - mailed) as f64;
    }
    if homes == all && !block.shared {
        let numbers = counts(pieces, heads);
        let usual = numbers
            .iter()
            .max_by_key(|n| numbers.iter().filter(|m| m == n).count());
        let odd = numbers.iter().filter(|n| Some(*n) != usual).count();
        out += 0.25 * odd as f64;
    }
    for unit in &block.units {
        if unit.mails.len() > unit.who.len() {
            out += 1.5 * (unit.mails.len() - unit.who.len()) as f64;
        }
        if let ([one], [mail]) = (unit.who.as_slice(), unit.mails.as_slice()) {
            out += stranger(&one.author.name, mail, &block, hints);
        }
        if unit.places.len() > 1 && unit.who.len() > 1 {
            out += 0.8;
        }
    }
    out
}

/// Whether an address below one name fits another one better.
fn stranger(name: &str, mail: &str, block: &Block, _hints: &Hints) -> f64 {
    let local = fold(mail.split('@').next().unwrap_or_default());
    if people::fits_mail(name, &local) > 0.0 {
        return 0.0;
    }
    let others = block.units.iter().flat_map(|u| &u.who);
    let other = others
        .filter(|p| p.author.name != name)
        .any(|p| people::fits_mail(&p.author.name, &local) >= 0.5);
    if other {
        2.0
    } else {
        0.3
    }
}

/// How many lines each unit has below its name.
fn counts(pieces: &[Piece], heads: &[bool]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for (at, piece) in pieces.iter().enumerate() {
        if heads[at] {
            if at == 0 || !heads[at - 1] {
                out.push(0);
            }
        } else if let Some(last) = out.last_mut().filter(|_| piece.kind != Kind::Post) {
            *last += 1;
        }
    }
    out
}

fn units(pieces: &[Piece], heads: &[bool]) -> Block {
    let mut block = Block::default();
    let mut before = false;
    let mut waiting: Vec<String> = Vec::new();
    // The house of the last place, and what followed it.
    let (mut housed, mut full) = (false, false);
    for (piece, &head) in pieces.iter().zip(heads) {
        block.used.push(piece.item);
        if head {
            if !before {
                block.units.push(Unit {
                    at: piece.item,
                    ..Default::default()
                });
                (housed, full) = (false, false);
            }
            if let Some(unit) = block.units.last_mut() {
                unit.who.extend(piece.who.iter().cloned());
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
                let mut line = piece.text.clone();
                if let Some((post, place)) = words::post_at(&line) {
                    unit.posts.push(post.to_string());
                    line = place.to_string();
                }
                let place = words::is_place(&line);
                let two = line.contains(", ");
                let house = words::is_house(&line) || place && (two || !words::is_unit(&line));
                // `North College, Oslo` over `South University, Lima`
                let whole = full || two && words::is_unit(&line);
                let new = unit.places.is_empty() || housed && whole && place || piece.apart;
                if new {
                    unit.places.push(line.clone());
                    (housed, full) = (house || line.contains(", "), false);
                } else if let Some(last) = unit.places.last_mut() {
                    let gap = if last.ends_with(',') { " " } else { ", " };
                    last.push_str(gap);
                    last.push_str(&line);
                }
                let town = line.contains(", ") && place || housed && !place;
                housed |= house;
                full |= town;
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
fn best(pieces: &[Piece], items: &[Item], tags: &[Tag], hints: &Hints) -> Option<(f64, Vec<bool>)> {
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
        let mut now = cost(pieces, items, &heads, hints);
        // Every round makes it cheaper, so it ends.
        for _ in 0..n {
            let mut better = None;
            for at in (0..n).filter(|&i| free(i)) {
                heads[at] = !heads[at];
                let new = cost(pieces, items, &heads, hints);
                heads[at] = !heads[at];
                if new + 1e-6 < better.map_or(now, |(c, _)| c) {
                    better = Some((new, at));
                }
            }
            let Some((new, at)) = better else { break };
            heads[at] = !heads[at];
            now = new;
        }
        if out.as_ref().is_none_or(|(c, _)| now + 1e-6 < *c) {
            out = Some((now, heads));
        }
    }
    out
}

/// The reading of the author block that fits best, if it can be read by
/// where the lines stand.
pub fn read(items: &[Item], looks: &[Look], tags: &[Tag], known: &Known) -> Option<Block> {
    let lines = lines_of(items, looks, tags);
    if lines.is_empty() || lines.len() > 60 {
        return None;
    }
    let hints = Hints::new(items, known);
    let mut out: Option<(f64, Vec<Piece>, Vec<bool>)> = None;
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
        let Some((mut cost, heads)) = best(&pieces, items, tags, &hints) else {
            continue;
        };
        if how != Cut::Whole {
            cost += 0.2;
        }
        if out.as_ref().is_none_or(|(c, ..)| cost + 1e-6 < *c) {
            out = Some((cost, pieces, heads));
        }
    }
    let (cost, pieces, heads) = out?;
    let mut block = units(&pieces, &heads);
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
    out += people.open.len() as f64;
    out += 1.2 * left.len() as f64;
    out
}

/// The names of one reading and where everybody works, to tell two apart.
pub fn outcome(people: &People) -> Vec<(String, Vec<String>, String)> {
    let mut people = people.clone();
    people.settle();
    let home = |i: &usize| {
        people
            .affiliations
            .get(*i)
            .map(|a| fold(&people::describe(a)))
    };
    let persons = people.persons.iter().map(|p| {
        let mut homes: Vec<String> = p.author.affiliations.iter().filter_map(home).collect();
        homes.sort();
        let mail = p.author.email.clone().unwrap_or_default();
        (fold(&p.author.name), homes, mail)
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
