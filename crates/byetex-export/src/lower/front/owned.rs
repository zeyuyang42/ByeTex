//! One line at the foot of the page that tells of each author in turn:
//! `Bee: North College, bee@x.org. Dee (corresponding author): dee@x.org.`

use super::page::{Item, What};
use super::text::{self, plain, squeeze, tokens, GAP};
use super::{people, who, words};
use crate::ir::{self, Block, Inline};

pub struct Own {
    /// What stood on the page, to tell it if nobody has this name
    line: String,
    name: String,
    /// `corresponding author`
    role: String,
    about: String,
    /// The others in this line have their places there.
    of_all: bool,
}

/// Where the next `Bee:` or `Bee (corresponding author):` starts, its name and
/// role, and where its text begins.
fn label(text: &str, family: &dyn Fn(&str) -> bool) -> Option<(String, String, usize)> {
    let at = text.find(':').filter(|&at| at < 90)?;
    let head = text[..at].trim();
    let (name, role) = match head.split_once(" (") {
        Some((name, role)) => (name, role.strip_suffix(')')?),
        None => (head, ""),
    };
    let last = name.split_whitespace().last()?;
    let fits = name.split_whitespace().count() <= 4
        && name.starts_with(char::is_uppercase)
        && words::lead(name).is_none()
        && words::head(name).is_none()
        && !words::is_place(name)
        && family(last);
    fits.then(|| (name.to_string(), role.to_string(), at + 1))
}

/// All parts of a line, if each of them starts with a name.
fn parts(line: &str, family: &dyn Fn(&str) -> bool) -> Vec<Own> {
    let mut out: Vec<Own> = Vec::new();
    let mut from = 0;
    let mut starts = vec![0];
    for (at, mark) in line.char_indices() {
        if matches!(mark, '.' | ';' | '|' | '·') {
            starts.push(at + mark.len_utf8());
        }
    }
    // `ann@x.org Dee: …`
    for (at, _) in line.match_indices('@') {
        if let Some(end) = line[at..].find(' ') {
            starts.push(at + end);
        }
    }
    starts.sort_unstable();
    starts.dedup();
    for start in starts {
        let rest = &line[start..];
        if start < from {
            continue;
        }
        let Some((name, role, text)) = label(rest, family) else {
            if start == 0 {
                return Vec::new();
            }
            continue;
        };
        if let Some(last) = out.last_mut() {
            last.about = line[from..start].to_string();
        }
        from = start + text;
        out.push(Own {
            line: line.to_string(),
            name,
            role,
            about: line[from..].to_string(),
            of_all: false,
        });
    }
    for own in &mut out {
        own.about = own
            .about
            .trim_matches(|c: char| c.is_whitespace() || matches!(c, ';' | '|' | '·' | '.'))
            .to_string();
    }
    out
}

/// Takes such lines off the page, before the others are read, and out of the
/// text, which may begin with them.
pub fn take(items: &mut Vec<Item>, body: &mut [Block]) -> Vec<Own> {
    let texts: Vec<String> = items
        .iter()
        .map(|i| match i.line() {
            // A gap or a line break parts as well as a semicolon.
            Some(line) => {
                let parts = text::split(&line.body, &|c| c == GAP, true);
                let parts = parts.iter().map(|p| squeeze(&plain(p)));
                parts.collect::<Vec<_>>().join(" ; ")
            }
            None => String::new(),
        })
        .collect();
    let mut found = Vec::new();
    let mut all: Vec<Own> = Vec::new();
    for (at, line) in texts.iter().enumerate() {
        if !line.contains(':') || items[at].line().is_none() || tokens(line).len() > 120 {
            continue;
        }
        if words::sentences(line).iter().any(|s| words::says_with(s)) {
            continue;
        }
        let family = |word: &str| {
            word.chars().count() > 2
                && texts[..at].iter().any(|t| {
                    tokens(t).len() < 40
                        && t.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '\''))
                            .any(|w| w == word)
                })
        };
        let own = parts(line, &family);
        // `… We thank Mina Orr.` behind the last of them
        let more = own.last().is_some_and(|o| {
            let small = |s: &str| {
                let small = |w: &&str| w.starts_with(char::is_lowercase) && !w.contains('@');
                s.split_whitespace().filter(small).count() > 1 && !words::is_place(s)
            };
            let talk = |s: &str| words::is_sentence(s) || words::says_thanks(s) || small(s);
            o.about.split(". ").skip(1).any(talk)
        });
        if more {
            continue;
        }
        let says = |o: &Own| {
            words::is_place(&o.about) || o.about.contains('@') || words::says_corresponding(&o.role)
        };
        if !own.is_empty() && own.iter().all(says) {
            found.push(at);
            // `Bee, Dee: North College.`
            for own in own {
                let list = own.name.replace(" and ", ", ").replace(" & ", ", ");
                let list: Vec<&str> = list.split(", ").filter(|n| !n.is_empty()).collect();
                let last = |n: &&str| n.split(' ').next_back().is_some_and(family);
                if list.len() < 2 || !list.iter().all(last) {
                    all.push(own);
                    continue;
                }
                all.extend(list.iter().map(|name| Own {
                    line: own.line.clone(),
                    name: name.to_string(),
                    role: own.role.clone(),
                    about: own.about.clone(),
                    of_all: false,
                }));
            }
        }
    }
    // One name with a colon may be anything.
    let bare = |o: &Own| !o.name.contains(' ');
    if all.len() < 2 || !all.iter().any(bare) {
        return Vec::new();
    }
    for at in found.into_iter().rev() {
        let item = items.remove(at);
        if item.from_body && !items.iter().any(|i| i.from_body && i.top == item.top) {
            if let Some(block) = body.get_mut(item.top) {
                *block = Block::Par(Vec::new());
            }
        }
    }
    all
}

/// The same in a footnote behind the names: `Bee: North College. Dee: Old
/// Museum. Both authors contributed equally.`
pub fn notes(items: &mut [Item]) -> Vec<Own> {
    let mut out = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for item in items.iter_mut() {
        let What::Line(line) = &mut item.what else {
            continue;
        };
        let text = plain(&line.body);
        if tokens(&text).len() < 40 {
            let words = text.split(|c: char| c.is_whitespace() || c == ',');
            names.extend(words.filter(|w| !w.is_empty()).map(str::to_string));
        }
        let family = |word: &str| names.iter().any(|n| n == word);
        for inline in &mut line.body {
            let Inline::Footnote { body, .. } = inline else {
                continue;
            };
            if let Some((mut own, rest)) =
                each(&squeeze(&plain(&text::footnote_text(body))), &family)
            {
                own.iter_mut().for_each(|o| o.of_all = true);
                out.extend(own);
                if rest.is_empty() {
                    *inline = Inline::Text(String::new());
                } else {
                    *body = vec![Block::Par(vec![Inline::Text(rest)])];
                }
            }
        }
    }
    out
}

/// Each with a name in front, and what follows the last address.
fn each(line: &str, family: &dyn Fn(&str) -> bool) -> Option<(Vec<Own>, String)> {
    let mut own = parts(line, family);
    if own.len() < 2 {
        return None;
    }
    let end = own.last_mut()?;
    let about = end.about.clone();
    let more = words::sentences(&about);
    let mut rest = String::new();
    if let [first, next, ..] = more.as_slice() {
        rest = about[next.as_ptr() as usize - about.as_ptr() as usize..].to_string();
        if !rest.ends_with(['.', '!', '?']) {
            rest.push('.');
        }
        end.about = first.trim_end_matches('.').to_string();
    }
    let place = |o: &Own| words::is_place(&o.about) || words::is_firm(&o.about);
    let short = |o: &Own| place(o) || o.about.contains('@') || !words::is_sentence(&o.about);
    (own.iter().any(place) && own.iter().all(short)).then_some((own, rest))
}

/// Gives every author what the line says of him.
pub fn give(front: &mut ir::Front, all: Vec<Own>) {
    for own in all {
        let last = tokens(&own.name).pop().unwrap_or_default();
        let mut who = front.authors.iter().enumerate().filter(|(_, a)| {
            // `Percival Bee (ret.)`
            let name = a.name.split([',', '(']).next().unwrap_or_default();
            tokens(name).last() == Some(&last)
        });
        let (Some((at, _)), None) = (who.next(), who.next()) else {
            if !front.page.contains(&own.line) {
                front.page.push(own.line);
            }
            continue;
        };
        let (mut mails, rest, _) = who::without_mails(&own.about);
        mails.truncate(1);
        let author = &mut front.authors[at];
        author.email = author.email.take().or(mails.pop());
        author.corresponding |=
            words::says_corresponding(&own.role) || words::says_corresponding(&rest);
        let rest = rest.trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '.'));
        if rest.is_empty() || people::only_filler(rest) || words::says_corresponding(rest) {
            continue;
        }
        if words::is_place(rest) || own.of_all {
            home(front, at, rest);
        } else if author.note.is_none() {
            author.note = Some(vec![ir::Inline::Text(rest.to_string())]);
        } else {
            front.page.push(own.line);
        }
    }
}

/// `Department of Tides, North College`, where only `North College` stood
/// below the name.
fn home(front: &mut ir::Front, at: usize, place: &str) {
    let full = tokens(place);
    let known = |a: &ir::Affiliation| {
        let words = tokens(&people::describe(a));
        !words.is_empty() && words.iter().all(|w| full.contains(w))
    };
    let same = |a: &ir::Affiliation| tokens(&people::describe(a)).len() == full.len() && known(a);
    let id = front.affiliations.iter().position(same).unwrap_or_else(|| {
        front.affiliations.push(words::affiliation(place));
        front.affiliations.len() - 1
    });
    let places = &front.affiliations;
    let ids = &mut front.authors[at].affiliations;
    match ids.iter().position(|&i| known(&places[i])) {
        Some(slot) => ids[slot] = id,
        None => ids.push(id),
    }
    // A shorter form that nobody has any more
    let mut old = 0;
    while old < front.affiliations.len() {
        let used = front.authors.iter().any(|a| a.affiliations.contains(&old));
        if used || !known(&front.affiliations[old]) {
            old += 1;
            continue;
        }
        front.affiliations.remove(old);
        for author in &mut front.authors {
            for id in &mut author.affiliations {
                *id -= usize::from(*id > old);
            }
        }
    }
}
