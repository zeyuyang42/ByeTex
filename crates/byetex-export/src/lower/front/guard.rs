//! Who has what, checked against the pages: a role, an address or an e-mail
//! belongs to those whose names carry its mark there, and to nobody else.

use std::ops::Range;

use super::layout::{letters, Layout, Print};
use super::text::{self, fold};
use super::{page, people, tokens, words};
use crate::ir;

/// What stands behind a mark at the beginning of a line.
#[derive(Debug)]
pub struct Said {
    pub mark: String,
    pub text: String,
}

pub fn check(front: &mut ir::Front, layout: &Layout, marks: &[Vec<String>]) {
    if front.anonymous || front.authors.len() < 2 {
        return;
    }
    let carried: Option<Vec<Vec<String>>> = front
        .authors
        .iter()
        .map(|a| behind(layout, &a.name))
        .collect();
    let Some(mut carried) = carried else { return };
    without_numbers_of_notes(&mut carried, marks);
    let (said, bare) = notes(layout);
    let mut said = parted(said, &carried);
    let bare = without_notes(bare, &carried, &mut said);
    roles(front, &carried, &said, &bare);
    mails(front, &carried, &said);
    places(front, &carried, &said);
    strangers(front, &carried, &said);
}

/// `Ann Bee²˒¹`, where the source has only the `2`: the other number is that of
/// a footnote, which counts on its own and leads to no address.
pub fn without_numbers_of_notes(carried: &mut [Vec<String>], marks: &[Vec<String>]) {
    if carried.len() != marks.len() {
        return;
    }
    let is_number = |m: &String| m.bytes().all(|b| b.is_ascii_digit());
    for (seen, typed) in carried.iter_mut().zip(marks) {
        let typed: Vec<String> = typed.iter().flat_map(|m| people::marks_of(m)).collect();
        if typed.iter().any(|m| seen.contains(m)) {
            seen.retain(|m| !is_number(m) || typed.contains(m));
        }
    }
}

/// `* Reader in Law, University of Tarn. ** Barrister, Quay Chambers.`: who
/// has a note of his own does not work where the note of another one says.
fn strangers(front: &mut ir::Front, carried: &[Vec<String>], said: &[Said]) {
    let of = |i: usize| said.iter().filter(move |s| carried[i].contains(&s.mark));
    for at in 0..front.affiliations.len() {
        let place = letters(&people::describe(&front.affiliations[at]));
        if place.len() < 5 {
            continue;
        }
        let role = |s: &Said| words::says_corresponding(&s.text) || words::says_equal(&s.text);
        let tells =
            |s: &Said| !role(s) && letters(&s.text).windows(place.len()).any(|w| w == place);
        let whose = |i: usize| of(i).any(tells);
        if !(0..carried.len()).any(whose) {
            continue;
        }
        for (i, author) in front.authors.iter_mut().enumerate() {
            let other = of(i)
                .next()
                .is_some_and(|s| !words::says_corresponding(&s.text));
            if other && !whose(i) && author.affiliations.len() == 1 {
                author.affiliations.retain(|a| *a != at);
            }
        }
    }
    // `Barrister, Quay Chambers, Lorne. This article grew out of a seminar.`
    for i in 0..carried.len() {
        if !front.authors[i].affiliations.is_empty() {
            continue;
        }
        let home = of(i).find_map(|s| {
            let first = words::sentences(&s.text).first().copied()?;
            let (post, rest) = first.split_once(", ")?;
            let rest = rest.trim_end_matches(['.', ' ']);
            let fits = words::is_post(post)
                && !words::is_place(post)
                && rest.starts_with(char::is_uppercase)
                && text::count(rest) <= 10
                && !rest.contains('@')
                && !words::is_post(rest.split(", ").next().unwrap_or(rest))
                && !words::is_sentence(rest);
            fits.then(|| words::affiliation(rest))
        });
        if let Some(home) = home {
            front.affiliations.push(home);
            let id = front.affiliations.len() - 1;
            front.authors[i].affiliations.push(id);
        }
    }
}

/// What an affiliation says: the place, and what is true of the author.
enum Home {
    Same,
    Is {
        place: Option<ir::Affiliation>,
        remark: Option<String>,
    },
}

impl Home {
    fn read(a: ir::Affiliation) -> Self {
        let line = people::describe(&a);
        let own = |text: &str| {
            // `(betreut von …)` without its brackets.
            let text = text.trim();
            let inner = text.strip_prefix('(').and_then(|s| s.strip_suffix(')'));
            Some(inner.unwrap_or(text).to_string())
        };
        let (place, remark) = match words::no_home(&line) {
            Some(words::NoHome::Same) => return Self::Same,
            Some(words::NoHome::Text) => (None, None),
            Some(words::NoHome::Remark) => match words::place_and_remark(&line) {
                (place, Some(remark)) if words::no_home(place).is_none() => {
                    (Some(words::affiliation(place)), own(remark))
                }
                _ => (None, own(&line)),
            },
            None => match words::place_and_remark(&line) {
                (_, None) => (Some(a), None),
                (place, Some(remark)) => (Some(words::affiliation(place)), own(remark)),
            },
        };
        Self::Is { place, remark }
    }

    fn remark(&self) -> Option<&String> {
        match self {
            Self::Same => None,
            Self::Is { remark, .. } => remark.as_ref(),
        }
    }
}

/// An affiliation is a place. `Supervised by Prof. E. Fox` below a name is a
/// remark on the author, and `Same` is the place of the author before.
pub fn homes(front: &mut ir::Front) {
    posts(front);
    apart(front);
    let old = std::mem::take(&mut front.affiliations);
    let has = |at: usize| (front.authors.iter()).any(|a| a.affiliations.contains(&at));
    let read = |(at, a): (usize, ir::Affiliation)| match has(at) {
        true => Home::read(a),
        // Lines that are nobody's are compared with others as they stand.
        false => Home::Is {
            place: Some(a),
            remark: None,
        },
    };
    let homes: Vec<Home> = old.into_iter().enumerate().map(read).collect();
    // `Lab partner: Hal Ives` below all the names is told once.
    let named = !front.authors.is_empty() && !front.anonymous;
    let all = |at: usize| named && front.authors.iter().all(|a| a.affiliations.contains(&at));
    // `PhD student` alone would not say who.
    let one = front.authors.len() == 1;
    let of_text = |at: usize| (homes[at].remark()).is_some_and(|r| !one || !words::is_of_person(r));
    let of_all: Vec<bool> = (0..homes.len()).map(|at| of_text(at) && all(at)).collect();
    for (home, _) in homes.iter().zip(&of_all).filter(|(_, all)| **all) {
        let said = home.remark().cloned().unwrap_or_default();
        if !front.thanks.iter().any(|t| text::plain(t).contains(&said)) {
            front.thanks.push(vec![ir::Inline::Text(said)]);
        }
    }
    // Those that are left close up; without its remark one may be there twice.
    let mut places: Vec<Option<usize>> = Vec::new();
    for home in &homes {
        let place = match home {
            Home::Is { place, .. } => place.as_ref(),
            Home::Same => None,
        };
        places.push(place.map(|place| {
            let cut = home.remark().is_some();
            let known = front.affiliations.iter().position(|a| cut && a == place);
            known.unwrap_or_else(|| {
                front.affiliations.push(place.clone());
                front.affiliations.len() - 1
            })
        }));
    }
    let mut before: Vec<usize> = Vec::new();
    for author in &mut front.authors {
        let mut own: Vec<usize> = Vec::new();
        for at in std::mem::take(&mut author.affiliations) {
            let Some(home) = homes.get(at) else { continue };
            let found = match home {
                Home::Same => before.clone(),
                Home::Is { .. } => places[at].into_iter().collect(),
            };
            for at in found {
                if !own.contains(&at) {
                    own.push(at);
                }
            }
            if let Some(said) = home.remark().filter(|_| !of_all[at]) {
                add_note(author, said);
            }
        }
        author.affiliations = own;
        if !author.affiliations.is_empty() {
            before.clone_from(&author.affiliations);
        }
    }
}

/// `Wiss. Mitarbeiterin Dr. Ann Bee`: her post is no part of her name.
/// `Ann Bee (Old Museum; North College)`: two places of one person. What
/// several share this way nobody can tell apart.
fn apart(front: &mut ir::Front) {
    for at in 0..front.affiliations.len() {
        let line = people::describe(&front.affiliations[at]);
        let parts: Vec<&str> = line.split("; ").map(str::trim).collect();
        let whole = |p: &&str| words::is_place(p) || words::is_firm(p);
        if parts.len() < 2 || !parts.iter().all(whole) {
            continue;
        }
        let has = |a: &&mut ir::Author| a.affiliations.contains(&at);
        let mut who = front.authors.iter_mut().filter(has);
        let (Some(one), None) = (who.next(), who.next()) else {
            continue;
        };
        let slot = one.affiliations.iter().position(|&i| i == at).unwrap_or(0);
        let mut ids = Vec::new();
        for part in &parts[1..] {
            let place = words::affiliation(part);
            let known = front.affiliations.iter().position(|a| *a == place);
            ids.push(known.unwrap_or_else(|| {
                front.affiliations.push(place);
                front.affiliations.len() - 1
            }));
        }
        one.affiliations.splice(slot + 1..slot + 1, ids);
        front.affiliations[at] = words::affiliation(parts[0]);
    }
}

fn posts(front: &mut ir::Front) {
    for author in &mut front.authors {
        let Some((post, name)) = words::post_before(&author.name) else {
            continue;
        };
        let (post, name) = (post.to_string(), name.to_string());
        author.name = name;
        let said = std::mem::take(author.note.get_or_insert_with(Vec::new));
        add_note(author, &post);
        if !text::is_blank(&said) {
            add_note(author, "");
            author.note.get_or_insert_with(Vec::new).extend(said);
        }
    }
}

/// One more sentence in the note on an author.
pub fn add_note(author: &mut ir::Author, said: &str) {
    let note = author.note.get_or_insert_with(Vec::new);
    let old = text::plain(note);
    let old = old.trim_end();
    if !said.is_empty() && old.contains(said) {
        return;
    }
    // `Mestranda em Educação`, of which the page says more
    if !old.is_empty() && said.starts_with(old.trim_end_matches('.')) {
        *note = vec![ir::Inline::Text(said.to_string())];
        return;
    }
    if !old.is_empty() {
        let ended = old.ends_with(['.', '!', '?']);
        let gap = if ended { " " } else { ". " };
        note.push(ir::Inline::Text(gap.into()));
    }
    note.push(ir::Inline::Text(said.to_string()));
}

fn roles(front: &mut ir::Front, carried: &[Vec<String>], said: &[Said], bare: &str) {
    type Role = (fn(&str) -> bool, fn(&mut ir::Author) -> &mut bool);
    const ROLES: [Role; 2] = [
        (words::says_corresponding, |a| &mut a.corresponding),
        (words::says_equal, |a| &mut a.equal_contribution),
    ];
    // What follows in other sentences may be about others.
    let first = |s: &Said| {
        let first = words::sentences(&s.text).first().copied();
        first.unwrap_or_default().to_string()
    };
    // `1 North College, Leith` tells a place; what else stands there may be a
    // note whose mark was not seen.
    let place = |s: &&Said| {
        let start = s.text.split([',', '.', ':']).next().unwrap_or_default();
        words::is_place(start)
            && !words::says_corresponding(start)
            && s.mark.chars().all(char::is_alphanumeric)
    };
    let heads: Vec<(&str, String)> = said
        .iter()
        .filter(|s| !place(s))
        .map(|s| (s.mark.as_str(), first(s)))
        .collect();
    for (says, slot) in ROLES {
        let told: Vec<&(&str, String)> = heads.iter().filter(|(_, t)| says(t)).collect();
        let who = |own: &Vec<String>| told.iter().any(|(mark, _)| own.iter().any(|m| m == mark));
        let marked: Vec<bool> = carried.iter().map(who).collect();
        if !marked.contains(&true) {
            continue;
        }
        // Another line may name more of them.
        let count = |text: &str| words::sentences(text).iter().filter(|p| says(p)).count();
        let all: usize = said.iter().map(|s| count(&s.text)).sum();
        let more = words::sentences(bare).into_iter().filter(|p| says(p));
        // `This corresponds to …` is the text.
        let more = more.into_iter().any(|p| {
            let name = |a: &ir::Author| words::mentions(p, &a.name);
            p.contains('@') || tokens(p).len() < 6 || front.authors.iter().any(name)
        });
        let more = more || all > told.len();
        for (author, &marked) in front.authors.iter_mut().zip(&marked) {
            let named = |(_, text): &&&(&str, String)| words::mentions(text, &author.name);
            let named = told.iter().any(|t| named(&t));
            let slot = slot(author);
            *slot = marked || *slot && (more || named);
        }
    }
}

/// A note that holds nothing but an address is his whose name it is made of.
pub fn loose_mails(front: &mut ir::Front) {
    let authors = &mut front.authors;
    for notes in [&mut front.thanks, &mut front.unplaced] {
        notes.retain(|note| {
            let text = text::plain(note);
            let (mut found, rest) = words::emails(&text);
            let [mail] = found.as_mut_slice() else {
                return true;
            };
            if rest.contains(char::is_alphanumeric) {
                return true;
            }
            let local = fold(mail.split('@').next().unwrap_or_default());
            let fits = |a: &&mut ir::Author| people::name_score(&a.name, &local) > 0;
            let mut whose = authors.iter_mut().filter(fits);
            match (whose.next(), whose.next()) {
                (Some(one), None) if one.email.is_none() => {
                    one.email = Some(std::mem::take(mail));
                    false
                }
                (Some(one), None) => one.email.as_ref() != Some(mail),
                _ => true,
            }
        });
    }
}

/// Every sentence of a note on the paper that the abstract, the keywords or the
/// fields of the authors have as well goes: whoever read it second did not know
/// that it was taken.
pub fn one_place_each(front: &mut ir::Front) {
    let notes = std::mem::take(&mut front.thanks);
    // A comment is not a place on the page.
    let asides = std::mem::take(&mut front.asides);
    let mut printed = super::front_texts(front);
    front.asides = asides;
    // `Associate Professor. I am grateful to …` has two of them.
    let own = front.authors.iter().filter_map(|a| a.note.as_ref());
    for note in own {
        let text = text::plain(note);
        printed.extend(words::sentences(&text).iter().map(|s| tokens(s)));
    }
    printed.push(front.keywords.iter().flat_map(|k| text::words(k)).collect());
    let mut kept: Vec<ir::Inlines> = Vec::new();
    for mut note in notes {
        let text = text::plain(&note);
        let parts = pieces(&text);
        let is_word = |p: &str| {
            let label = p.trim().trim_end_matches(['.', ':', ' ']);
            words::lead(label).is_some_and(|l| l == words::Lead::Keywords)
        };
        let known: Vec<bool> = parts
            .iter()
            .map(|p| {
                let words = tokens(p);
                words.is_empty() || super::coverage(&words, &printed) >= words.len()
            })
            .collect();
        // Single words are found in any text.
        let long = |n: usize| tokens(parts[n]).len() > 3;
        let all = (0..parts.len()).all(|n| known[n] || is_word(parts[n]));
        let some = (0..parts.len()).any(|n| known[n] && long(n));
        if all && some {
            continue;
        }
        // `2020 Mathematics Subject Classification. 35J70. Key words. Drift.`
        let mut end = parts.len();
        while end > 0 && known[end - 1] && long(end - 1) && !is_word(parts[end - 1]) {
            end -= 1;
        }
        if end < parts.len() && end > 0 && is_word(parts[end - 1]) {
            let len: usize = parts[..end - 1].iter().map(|p| p.len()).sum();
            keep(&mut note, text[..len].trim_end().len());
            // The class has a word of its own for them.
            for line in &mut front.page {
                *line = line.replace(parts[end - 1].trim(), "");
            }
        }
        kept.push(note);
    }
    front.thanks = kept;
}

/// `Ann Bee¹ (ORCID: 0000-…); Cid Dee²`: nothing but authors, their marks and
/// what their own fields hold.
fn only_people(authors: &[ir::Author], text: &str) -> bool {
    const LABELS: &[&str] = &["orcid", "id", "ids", "mail", "email", "e"];
    let (mails, rest) = words::emails(text);
    let mail = |m: &String| authors.iter().any(|a| a.email.as_ref() == Some(m));
    if !mails.iter().all(mail) {
        return false;
    }
    let mut kept = String::new();
    for word in rest.split_whitespace() {
        match words::orcid(word) {
            Some(id) if authors.iter().any(|a| a.orcid.as_ref() == Some(&id)) => {}
            Some(_) => return false,
            None => {
                kept.push_str(word);
                kept.push(' ');
            }
        }
    }
    // `Dee2`: the mark of a name
    let bare = |t: &String| fold(t.trim_end_matches(|c: char| c.is_ascii_digit()));
    let mut left: Vec<String> = tokens(&kept);
    let mut found = false;
    for author in authors {
        let name = author.name.split([',', '(']).next().unwrap_or_default();
        let name: Vec<String> = tokens(name).iter().map(bare).collect();
        // `2026` as a name has no letters, and would be found without end.
        let some = !name.is_empty() && name.iter().all(|w| !w.is_empty());
        while let Some(at) = some
            .then(|| {
                let own = |w: &[String]| w.iter().map(bare).eq(name.iter().cloned());
                left.windows(name.len()).position(own)
            })
            .flatten()
        {
            left.splice(at..at + name.len(), [String::new()]);
            found = true;
        }
    }
    // `© Ann Bee, 2025` says more.
    let number = |t: &String| t.len() < 3 && t.bytes().all(|b| b.is_ascii_digit());
    found
        && !text.contains('©')
        && left.iter().all(|t| {
            t.chars().count() < 2
                || number(t)
                || LABELS.contains(&t.as_str())
                || people::AND.contains(&t.as_str())
                || words::is_degree(t)
        })
}

/// A line that was read as names, marks and identifiers is no note as well,
/// whatever took it for one.
pub fn no_people(front: &mut ir::Front) {
    let authors = front.authors.clone();
    let only = |t: &str| only_people(&authors, t);
    // `Dee2`, `Bee-Holm1,*`
    let marked = |t: &str| {
        let list = tokens(t);
        authors.iter().any(|a| {
            let name = a.name.split([',', '(']).next().unwrap_or_default();
            let last = tokens(name).pop().unwrap_or_default();
            list.iter().any(|w| {
                let sign = w.strip_prefix(last.as_str()).unwrap_or_default();
                !last.is_empty() && !sign.is_empty() && sign.bytes().all(|b| b.is_ascii_digit())
            })
        })
    };
    let gone = |note: &mut ir::Inlines| -> bool {
        if only(&text::plain_no_marks(note)) || only(&text::plain(note)) {
            return true;
        }
        // Before or behind what somebody else has to say. Names without a mark
        // belong to it: `Ann Bee and Cid Dee. 2025. Moving Targets.`
        let only = |t: &str| only(t) && marked(t);
        let text = text::plain(note);
        let parts = pieces(&text);
        let size = |n: usize| parts[..n].iter().map(|p| p.len()).sum::<usize>();
        if let Some(n) = (1..parts.len()).rev().find(|&n| only(&text[size(n)..])) {
            keep(note, text[..size(n)].trim_end().len());
        } else if let Some(n) = (1..parts.len()).rev().find(|&n| only(&text[..size(n)])) {
            cut(note, size(n));
        }
        false
    };
    front.thanks.retain_mut(|n| !gone(n));
    front.unplaced.retain_mut(|n| !gone(n));
    front.asides.retain(|t| !only(t));
    for author in &mut front.authors {
        if author.note.as_mut().is_some_and(&gone) {
            author.note = None;
        }
    }
}

/// `† Corresponding author. This version: May 2024.` in a note on the paper,
/// while the author has the role: only the rest is new.
pub fn once(front: &mut ir::Front) {
    let titled = front.thanks.len();
    front.thanks.append(&mut front.unplaced);
    let gone = labelled(&mut front.thanks);
    let titled = titled - gone.iter().filter(|&&at| at < titled).count();
    front.unplaced = front.thanks.split_off(titled);
    // `Doctoral student. Doctoral student at North College.`
    for note in front.authors.iter_mut().filter_map(|a| a.note.as_mut()) {
        let text = text::plain(note);
        let Some((first, rest)) = text.split_once(". ") else {
            continue;
        };
        if first.len() > 6 && rest.trim_start().starts_with(first) {
            let from = text.len() - rest.trim_start().len();
            cut(note, from);
        }
    }
    let writes = front.authors.iter().any(|a| a.corresponding);
    let equal = front.authors.iter().any(|a| a.equal_contribution);
    let known: Vec<(String, String)> = front
        .authors
        .iter()
        .map(|a| (a.name.clone(), a.email.clone().unwrap_or_default()))
        .collect();
    // `E-mail: ann@x.org (A. Bee), cid@y.org (C. Dee)`, all of them known
    let mails = |part: &str| {
        let (found, rest) = words::emails(part);
        let named = |t: &str| known.iter().any(|(n, _)| people::refers(t, n));
        let mut rest = rest.split([',', ';', '(', ')', ':']).map(str::trim);
        !found.is_empty()
            && found.iter().all(|m| known.iter().any(|(_, k)| k == m))
            && rest.all(|t| people::only_filler(t) || words::head(t).is_some() || named(t))
    };
    // The part of a line that does not only say it again.
    let said = |text: &str| -> Option<(usize, usize)> {
        let mut roles = false;
        let mut kept: Option<(usize, usize)> = None;
        let mut at = 0;
        let mut before = false;
        for part in pieces(text) {
            let bare = without_sign(part);
            let role =
                writes && words::says_corresponding(bare) || equal && words::says_equal(bare);
            let short = tokens(bare).len() < 8 && !bare.contains('@');
            before = role && short || mails(bare) && (before || role) || bare.is_empty();
            roles |= role && before;
            if !before {
                let from = kept.map_or(at, |(from, _)| from);
                kept = Some((from, at + part.trim_end().len()));
            }
            at += part.len();
        }
        let kept = kept.unwrap_or((at, at));
        (roles && kept != (0, at)).then_some(kept)
    };
    let lines = front.thanks.iter_mut().chain(&mut front.unplaced);
    for note in lines.chain([&mut front.date]) {
        let text = text::plain(note);
        if let Some((from, to)) = said(&text) {
            keep(note, to);
            cut(note, from);
        }
    }
    front.thanks.retain(|n| !text::is_blank(n));
    front.unplaced.retain(|n| !text::is_blank(n));
    for line in front.lines.iter_mut().chain(&mut front.asides) {
        if let Some((from, to)) = said(line).filter(|(from, to)| from < to) {
            *line = line[from..to].to_string();
        }
    }
}

/// `Excerpt from the doctoral thesis of Ann Bee, North College`, where the
/// college is printed nowhere else: as the place of the author it would now
/// stand twice, so the note ends before it.
pub fn school_once(front: &mut ir::Front, layout: &Layout) {
    for note in &mut front.thanks {
        let text = text::plain(note);
        if !words::is_part_of_thesis(&text) {
            continue;
        }
        let line = text.trim_end().trim_end_matches('.');
        let head = front.affiliations.iter().find_map(|place| {
            let head = line.strip_suffix(place.institution.as_str())?;
            let head = head.trim_end().strip_suffix(',')?;
            (layout.times(&place.institution) == 1).then_some(head.len())
        });
        if let Some(len) = head.filter(|len| *len > 0) {
            keep(note, len);
        }
    }
}

/// `Related Version An early form of this work …` as printed, beside the text
/// alone as the template was given it: one note, with its label.
pub fn labelled(notes: &mut Vec<ir::Inlines>) -> Vec<usize> {
    let all: Vec<Vec<String>> = notes.iter().map(|n| tokens(&text::plain(n))).collect();
    let mut gone = vec![false; notes.len()];
    for (long, words) in all.iter().enumerate() {
        let short = (0..all.len()).find(|&i| {
            let head = words.len().saturating_sub(all[i].len());
            i != long && all[i].len() > 3 && (1..=3).contains(&head) && words.ends_with(&all[i])
        });
        let Some(short) = short.filter(|&s| !gone[s]) else {
            continue;
        };
        let line = text::plain(&notes[long]);
        let head: Vec<&str> = line.split_whitespace().collect();
        let head = head[..words.len() - all[short].len()].join(" ");
        if tokens(&head).len() + all[short].len() != words.len() {
            continue;
        }
        let label = ir::Inline::Strong(vec![ir::Inline::Text(head)]);
        let start = [label, ir::Inline::Text(" ".into())];
        notes[short].splice(0..0, start);
        gone[long] = true;
    }
    let mut at = 0;
    notes.retain(|_| {
        at += 1;
        !gone[at - 1]
    });
    (0..gone.len()).filter(|&i| gone[i]).collect()
}

/// The sentences of a note, each with its mark and the space behind it.
fn pieces(text: &str) -> Vec<&str> {
    let mut cuts = vec![0];
    for sentence in words::sentences(text) {
        let from = sentence.as_ptr() as usize - text.as_ptr() as usize;
        cuts.push(from);
        let mut before = ' ';
        for (at, c) in sentence.char_indices() {
            let sign = people::is_symbol_char(plain(c)) || matches!(c, '#' | '\\');
            if sign && before.is_whitespace() && at > 0 {
                cuts.push(from + at);
            }
            before = c;
        }
    }
    cuts.dedup();
    let ends = cuts.iter().skip(1).copied().chain([text.len()]);
    cuts.iter().zip(ends).map(|(&a, b)| &text[a..b]).collect()
}

/// Removes the first `len` bytes, with marks and formulas in them.
fn cut(note: &mut ir::Inlines, mut len: usize) {
    while len > 0 && !note.is_empty() {
        let size = text::plain(&note[..1]).len();
        if size > len {
            page::cut_start(note, len);
            return;
        }
        note.remove(0);
        len -= size;
    }
}

/// Keeps the first `len` bytes.
fn keep(note: &mut ir::Inlines, len: usize) {
    while let Some(last) = note.len().checked_sub(1) {
        let start = text::plain(&note[..last]).len();
        if start < len {
            match &mut note[last] {
                ir::Inline::Text(t) if t.is_char_boundary(len - start) => {
                    t.truncate(len - start);
                }
                ir::Inline::Strong(b)
                | ir::Inline::Emph(b)
                | ir::Inline::SmallCaps(b)
                | ir::Inline::Underline(b)
                | ir::Inline::Colored(_, b)
                | ir::Inline::Highlight(_, b) => keep(b, len - start),
                _ => {}
            }
            return;
        }
        note.pop();
    }
}

fn without_sign(text: &str) -> &str {
    let mut text = text.trim();
    // Formulas come with their names.
    const NAMES: &[&str] = &["\\ast", "\\dagger", "\\ddagger", "\\star"];
    while let Some(rest) = NAMES.iter().find_map(|n| text.strip_prefix(n)) {
        text = rest.trim_start();
    }
    let sign = |c: char| {
        people::is_symbol_char(plain(c)) || c.is_whitespace() || matches!(c, '#' | '\u{fe0e}')
    };
    text.trim_start_matches(sign).trim_end_matches(['.', ' '])
}

fn mails(front: &mut ir::Front, carried: &[Vec<String>], said: &[Said]) {
    for note in said {
        let (found, _) = words::emails(&note.text);
        let who: Vec<usize> = (0..carried.len())
            .filter(|&i| carried[i].contains(&note.mark))
            .collect();
        let ([mail], &[one]) = (found.as_slice(), who.as_slice()) else {
            continue;
        };
        let known = front
            .authors
            .iter()
            .position(|a| a.email.as_ref() == Some(mail));
        let local = fold(mail.split('@').next().unwrap_or_default());
        let fits = |i: usize| people::name_score(&front.authors[i].name, &local) > 0;
        if known.is_some_and(|at| at != one && (fits(one) || !fits(at))) {
            let own = front.authors[one].email.take();
            front.authors[known.unwrap_or(one)].email = own;
            front.authors[one].email = Some(mail.clone());
        }
    }
}

fn places(front: &mut ir::Front, carried: &[Vec<String>], said: &[Said]) {
    // The mark of each place, if all have one of their own.
    let mark = |a: &ir::Affiliation| {
        let line = letters(&people::describe(a));
        let start = &line[..line.len().min(14)];
        let mut found = said.iter().filter(|s| {
            let text = letters(&s.text);
            start.len() >= 5 && text.starts_with(start)
        });
        let one = found.next()?;
        found.next().is_none().then(|| one.mark.clone())
    };
    let marks: Option<Vec<String>> = front.affiliations.iter().map(mark).collect();
    let Some(marks) = marks else { return };
    let twice = marks
        .iter()
        .enumerate()
        .any(|(i, m)| marks[..i].contains(m));
    if twice || marks.is_empty() {
        return;
    }
    let who: Vec<Vec<usize>> = carried
        .iter()
        .map(|own| {
            let at = own.iter().map(|m| marks.iter().position(|n| n == m));
            let mut at: Vec<usize> = at.flatten().collect();
            let mut seen = Vec::new();
            at.retain(|i| {
                !seen.contains(i) && {
                    seen.push(*i);
                    true
                }
            });
            at
        })
        .collect();
    if who.iter().any(Vec::is_empty) {
        return;
    }
    for (author, own) in front.authors.iter_mut().zip(who) {
        let same = own.len() == author.affiliations.len()
            && own.iter().all(|i| author.affiliations.contains(i));
        if !same {
            author.affiliations = own;
        }
    }
}

/// The one author whose name carries the mark that the page has before a note.
pub fn owner_of(front: &ir::Front, note: &str, layout: &Layout) -> Option<usize> {
    let start: String = letters(note).into_iter().take(14).collect();
    let marks = layout.lines().iter().find_map(|line| {
        let (first, _) = line.char_indices().find(|&(at, c)| {
            let here = || {
                letters(&line[at..])
                    .into_iter()
                    .take(14)
                    .collect::<String>()
            };
            c.is_alphanumeric() && here() == start
        })?;
        let mark = line[..first].trim();
        let mut marks = Vec::new();
        split(mark, &mut marks);
        (mark.chars().count() <= 3 && !marks.is_empty()).then_some(marks)
    })?;
    let carries = |a: &ir::Author| {
        behind(layout, &a.name).is_some_and(|own| marks.iter().all(|m| own.contains(m)))
    };
    // The title may have the same star.
    let title = behind(layout, &text::plain(&front.title)).unwrap_or_default();
    if marks.iter().any(|m| title.contains(m)) {
        return None;
    }
    let mut whose = (0..front.authors.len()).filter(|&i| carries(&front.authors[i]));
    let one = whose.next().filter(|_| whose.next().is_none());
    one.filter(|_| start.chars().count() > 4)
}

/// Whether a line begins with a mark that stands behind the name, too.
pub fn is_marked_for(layout: &Layout, name: &str, line: &str) -> bool {
    let marks = behind(layout, name).unwrap_or_default();
    if marks.is_empty() {
        return false;
    }
    let line = letters(line.split(", ").next().unwrap_or(line));
    let found: Vec<_> = layout.all(&line).collect();
    found.into_iter().any(|at| {
        let own = layout.mark_before(at.start);
        marks.iter().any(|m| own.contains(m.as_str()))
    })
}

/// The marks behind a name on the first pages; nothing if it is not there.
pub fn behind(layout: &Layout, name: &str) -> Option<Vec<String>> {
    let name = letters(name.split(',').next().unwrap_or(name));
    let mut best: Option<Vec<String>> = None;
    for found in layout.all(&name) {
        let marks = follow(layout, found);
        // Further down he may stand in brackets behind an address.
        if best.as_ref().is_none_or(Vec::is_empty) {
            best = Some(marks);
        }
    }
    best
}

fn is_raised(print: &Print, beside: &Print) -> bool {
    let higher = beside.y - print.y > beside.size * 0.12;
    let smaller = print.size < beside.size * 0.86;
    higher && print.size < beside.size * 1.05 || smaller && is_mark(&print.text)
}

/// `1`, `a`, `1,2∗`: the glyphs of a font for marks have the size of the text.
fn is_mark(text: &str) -> bool {
    let signs =
        |c: char| people::is_symbol_char(plain(c)) || matches!(c, ',' | '\u{fe0e}' | '(' | ')');
    let mut words = text.split(signs).filter(|w| !w.is_empty()).peekable();
    let one = |w: &str| {
        let digits = w.len() <= 2 && w.bytes().all(|b| b.is_ascii_digit());
        // `2a)` are two.
        let letter = w.trim_start_matches(|c: char| c.is_ascii_digit());
        let letter = letter.len() == 1 && letter.bytes().all(|b| b.is_ascii_lowercase());
        digits || letter && (w.len() == 1 || w.len() <= 3 && text.contains(')'))
    };
    words.peek().is_some() && words.all(one)
}

fn follow(layout: &Layout, found: Range<usize>) -> Vec<String> {
    let (at, tail) = layout.rest_of_print(found.end);
    let name = &layout.prints[at];
    let mut marks = Vec::new();
    // Up to the first letter of ordinary size.
    let ends = |text: &str| -> (String, bool) {
        let end = text.find(char::is_alphanumeric);
        (text[..end.unwrap_or(text.len())].to_string(), end.is_some())
    };
    let (text, stop) = ends(&tail);
    split(&text, &mut marks);
    if stop {
        return marks;
    }
    let mut right = name.x.end;
    for print in &layout.prints[at + 1..] {
        let near = print.page == name.page
            && (print.y - name.y).abs() < name.size * 0.8
            && (-1.0..name.size * 1.2).contains(&(print.x.start - right));
        if !near {
            break;
        }
        right = print.x.end;
        if words::orcid(&print.text).is_some() {
            continue;
        }
        if is_raised(print, name) || is_mark(&print.text) {
            split(&print.text, &mut marks);
            continue;
        }
        let (text, stop) = ends(&print.text);
        split(&text, &mut marks);
        if stop {
            break;
        }
    }
    marks
}

/// `1,2∗†` are four marks, and so are `1–4`.
fn split(text: &str, marks: &mut Vec<String>) {
    let from = marks.len();
    let dash = |c: char| matches!(c, '–' | '-' | '—' | '‐' | '‑');
    if let Some((before, after)) = text.split_once(dash) {
        split(before, marks);
        let number = |m: &String| m.parse::<u32>().ok().filter(|_| m.len() < 3);
        let first = marks.last().and_then(number);
        let mut rest = Vec::new();
        split(after, &mut rest);
        let last = rest.first().and_then(number);
        if let (Some(first), Some(last)) = (first.filter(|_| marks.len() > from), last) {
            marks.extend((first + 1..last).map(|n| n.to_string()));
        }
        marks.append(&mut rest);
        return;
    }
    let mut last: Option<char> = None;
    let mut word = String::new();
    let mut end = |word: &mut String| {
        if !word.is_empty() {
            marks.push(std::mem::take(word));
        }
    };
    for c in text.chars() {
        let c = plain(c);
        let sign = people::is_symbol_char(c);
        let goes_on = last.is_some_and(|l| {
            // `2a` are two.
            let both = c.is_alphabetic() == l.is_alphabetic() && !sign && l.is_alphanumeric();
            l == c && sign || both
        });
        if !goes_on {
            end(&mut word);
        }
        if sign || c.is_alphanumeric() {
            word.push(c);
        }
        last = Some(c);
    }
    end(&mut word);
}

/// The same star in all fonts.
fn plain(c: char) -> char {
    match c {
        '∗' | '⁎' | '＊' | '﹡' => '*',
        c => c,
    }
}

/// Whether a mark is the first one of its kind, or the one after `last`.
/// `3 Independent, Greece ¶ Corresponding author`: a sign that somebody
/// carries begins a note of its own.
pub fn parted(said: Vec<Said>, carried: &[Vec<String>]) -> Vec<Said> {
    let marks: Vec<&String> = carried.iter().flatten().collect();
    // The mark that starts here and how long it is.
    let mark_at = |rest: &str| -> Option<(String, usize)> {
        let first = rest.chars().next()?;
        // `a) Corresponding author`
        if first.is_ascii_lowercase() && rest[1..].starts_with(')') {
            let own = first.to_string();
            return marks.contains(&&own).then_some((own, 2));
        }
        let run: String = rest.chars().take_while(|c| *c == first).collect();
        let own: String = run.chars().map(plain).collect();
        (people::is_symbol_char(plain(first)) && marks.contains(&&own)).then_some((own, run.len()))
    };
    let mut out: Vec<Said> = Vec::new();
    for note in said {
        let mut rest = note.text.as_str();
        let mut mark = note.mark.clone();
        let mut from = 0;
        while from < rest.len() {
            let size = rest[from..].chars().next().map_or(1, char::len_utf8);
            let fresh = rest[..from].ends_with(char::is_whitespace);
            match mark_at(&rest[from..]).filter(|_| fresh) {
                Some((own, len)) => {
                    out.push(Said {
                        mark: std::mem::replace(&mut mark, own),
                        text: rest[..from].to_string(),
                    });
                    rest = &rest[from + len..];
                    from = 0;
                }
                None => from += size,
            }
        }
        out.push(Said {
            mark,
            text: rest.to_string(),
        });
    }
    out
}

/// `ann@x.org, bob@x.org ¶ Corresponding author.`: the note at the end of a
/// line without a mark.
fn without_notes(bare: String, carried: &[Vec<String>], said: &mut Vec<Said>) -> String {
    let start = Said {
        mark: String::new(),
        text: bare,
    };
    let mut out = String::new();
    for part in parted(vec![start], carried) {
        let first = words::sentences(&part.text).first().copied();
        let first = first.unwrap_or_default();
        let short = tokens(first).len() < 12;
        let role = words::says_corresponding(first) || words::says_equal(first);
        if !part.mark.is_empty() && role && short {
            said.push(Said {
                mark: part.mark,
                text: first.to_string(),
            });
            out.push_str(&part.text[first.len()..]);
        } else {
            out.push_str(&part.text);
        }
        out.push(' ');
    }
    out
}

fn follows(last: Option<&str>, mark: &str) -> bool {
    let mark = mark.trim_matches(|c: char| !c.is_alphanumeric());
    match (last, mark) {
        (None, "1" | "a" | "A" | "i") => true,
        (None, _) => false,
        (Some(last), _) => match (last.parse::<u32>(), mark.parse::<u32>()) {
            (Ok(last), Ok(mark)) => mark == last + 1,
            _ => {
                let one = |s: &str| s.chars().next().filter(|_| s.chars().count() == 1);
                one(last)
                    .zip(one(mark))
                    .is_some_and(|(a, b)| b as u32 == a as u32 + 1)
            }
        },
    }
}

/// The text of a line from this print on.
fn row_of(layout: &Layout, at: usize) -> String {
    let first = &layout.prints[at];
    let same = |p: &&Print| p.page == first.page && (p.y - first.y).abs() < first.size * 0.5;
    let row = layout.prints[at..].iter().take_while(same);
    row.map(|p| p.text.as_str()).collect::<Vec<_>>().join(" ")
}

/// The lines of the first pages that begin with a mark, and all other words.
pub fn notes(layout: &Layout) -> (Vec<Said>, String) {
    let mut said: Vec<Said> = Vec::new();
    let mut bare = String::new();
    let mut open = false;
    let mut last: Option<&Print> = None;
    let mut fresh = false;
    for (at, print) in layout.prints.iter().enumerate() {
        let text = print.text.trim();
        if text.is_empty() {
            continue;
        }
        let row = last.is_none_or(|l| l.page != print.page || (l.y - print.y).abs() > l.size * 0.8);
        // Another block, further away or in another size.
        let away = last.is_none_or(|l| {
            let size = l.size.max(print.size);
            l.page != print.page || print.y - l.y > size * 1.75 || l.y - print.y > size
        });
        if away {
            open = false;
        }
        let next = layout.prints[at + 1..]
            .iter()
            .find(|p| !p.text.trim().is_empty());
        let first = text.chars().next().unwrap_or(' ');
        let sign = people::is_symbol_char(plain(first));
        let raised = next.is_some_and(|n| {
            n.page == print.page
                && (n.y - print.y).abs() < n.size * 0.8
                && n.x.start >= print.x.start
                && (is_raised(print, n) || is_mark(text))
        }) && text.chars().count() <= 3;
        // `1`, then `2`: a number that does not go on stands in a formula.
        let counts = raised && !sign && {
            let mut before = said.iter().rev().map(|s| s.mark.as_str());
            let last = before.find(|m| m.starts_with(char::is_alphanumeric));
            // `1`, `2`, and then `a)` for somebody's address
            let number = last.is_some_and(|l| l.parse::<u32>().is_ok());
            follows(last, text) || number && row && matches!(text, "a" | "a)")
        };
        let raised = raised && (sign || counts);
        let stop = said.last().filter(|_| open).map(|s| s.text.trim_end());
        let stop = stop.is_some_and(|t| t.ends_with(['.', ';', ',']));
        if sign && (row || stop || open && !fresh && raised) || counts && (row || open) {
            let mut marks = Vec::new();
            let end = match raised {
                true => text.len(),
                false => text
                    .find(|c: char| !people::is_symbol_char(plain(c)))
                    .unwrap_or(text.len()),
            };
            split(&text[..end], &mut marks);
            if let Some(mark) = marks.into_iter().next() {
                said.push(Said {
                    mark,
                    text: text[end..].to_string(),
                });
                open = true;
                fresh = true;
                last = Some(print);
                continue;
            }
        }
        // `Correspondence: …` below the last address is a line of its own.
        if row && open && !fresh {
            let head = words::head_prefix(text).map(|(what, _)| what);
            let line: String = row_of(layout, at);
            open = head != Some(words::Head::Contact)
                && !(line.contains(':') && words::says_corresponding(&line));
        }
        fresh = false;
        let line = match said.last_mut().filter(|_| open) {
            Some(note) => &mut note.text,
            None => &mut bare,
        };
        let gap = last.is_none_or(|l| row || print.x.start - l.x.end > l.size * 0.12);
        // `author. _E-mail:_ …`: the space may be in neither of the two.
        let gap = gap || line.ends_with(['.', ';']) && text.starts_with(char::is_uppercase);
        if row && line.ends_with(['-', '\u{ad}']) {
            line.pop();
        } else if gap || line.is_empty() {
            line.push(' ');
        }
        line.push_str(&print.text);
        last = Some(print);
    }
    // A note is short; a long one is the text that begins with a star.
    for note in &mut said {
        if tokens(&note.text).len() > 120 {
            bare.push_str(&note.text);
            note.text.clear();
        }
    }
    (said, bare)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(text: &str) -> ir::Inlines {
        vec![ir::Inline::Text(text.into())]
    }

    #[test]
    fn authors_read_as_such_are_no_note() {
        let ann = ir::Author {
            name: "Ann Bee-Holm".into(),
            orcid: Some("0000-0000-1234-5670".into()),
            email: Some("ann@x.org".into()),
            ..Default::default()
        };
        let cid = ir::Author {
            name: "Cid Dee, PhD".into(),
            ..Default::default()
        };
        let left = |text: &str| {
            let mut front = ir::Front {
                authors: vec![ann.clone(), cid.clone()],
                thanks: vec![note(text)],
                ..Default::default()
            };
            front.authors[0].note = Some(note(text));
            no_people(&mut front);
            let own = front.authors[0].note.as_ref().map(|n| text::plain(n));
            let paper = front.thanks.first().map(|n| text::plain(n));
            assert_eq!(own, paper);
            own.unwrap_or_default()
        };
        for line in [
            "Ann Bee-Holm1,* (ORCID: 0000-0000-1234-5670); Cid Dee2",
            "Ann Bee-Holm / Cid Dee",
            "Ann Bee-Holm a,b (ann@x.org) and Cid Dee, PhD b",
        ] {
            assert_eq!(left(line), "", "{line}");
        }
        assert_eq!(
            left("Ann Bee-Holm1; Cid Dee2. We thank the crew of the ferry."),
            "We thank the crew of the ferry."
        );
        // An identifier or a word that no field holds
        for line in [
            "Ann Bee-Holm (ORCID: 0000-0000-9999-5670); Cid Dee2",
            "Ann Bee-Holm and Cid Dee contributed equally.",
            "Cid Dee took the photographs.",
            "© Ann Bee-Holm",
            "Ann Bee-Holm, 2025",
            "Ann Bee-Holm (bee@y.org)",
            // A reference to the paper, and a note with its writer
            "Ann Bee-Holm and Cid Dee. 2025. Moving Targets to Thumbs. In Proceedings.",
            "Ann Bee-Holm 0000-0000-1234-5670. We have no conflict of interest.",
        ] {
            assert_eq!(left(line), line);
        }
    }
}
