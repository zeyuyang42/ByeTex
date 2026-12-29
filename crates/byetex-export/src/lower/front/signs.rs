//! Initials that tell who works where: `AB, CD: North College; EF: South
//! College`. They become numbers, which everything else reads.

use super::page::{cut_start, Item, What};
use super::people;
use super::text::{self, plain, squeeze, tokens};
use super::words::{self, Head};
use crate::ir::{Inline, Inlines};

/// Those that a place is said to belong to, and the place.
type Signed = (Vec<String>, Inlines);

/// What the page no longer needs is given back.
pub fn read(items: &mut [Item]) -> Vec<String> {
    let mut places: Vec<(usize, Vec<Signed>)> = Vec::new();
    for (at, item) in items.iter().enumerate() {
        if let Some(found) = item.line().and_then(|l| signed(&l.body)) {
            places.push((at, found));
        }
    }
    let Some(first) = places.first().map(|p| p.0) else {
        return Vec::new();
    };
    let codes = || places.iter().flat_map(|p| &p.1).flat_map(|p| &p.0);
    let mut lines: Vec<(usize, Inlines, Vec<String>)> = Vec::new();
    for (at, item) in items[..first].iter().enumerate() {
        let Some(line) = item.line().filter(|l| l.heading.is_none()) else {
            continue;
        };
        let mut body = text::unstyled(line.body.clone());
        if let Some((Head::Names, to)) = words::head_prefix(&plain(&body)) {
            cut_start(&mut body, to);
        }
        without_codes(&mut body);
        let names = people::persons(&body).into_iter().map(|p| p.author.name);
        let names: Vec<String> = names.map(|n| squeeze(&n)).collect();
        let fits = |n: &String| words::is_name(n) && codes().any(|c| people::refers(c, n));
        if !names.is_empty() && names.iter().all(fits) {
            let raised = |i: &Inline| match i {
                Inline::Super(b) => plain(b).contains(|c: char| c.is_alphanumeric()),
                _ => false,
            };
            if body.iter().any(raised) {
                return Vec::new();
            }
            lines.push((at, body, names));
        }
    }
    let all: Vec<&String> = lines.iter().flat_map(|l| &l.2).collect();
    let one = |code: &String| all.iter().filter(|n| people::refers(code, n)).count() == 1;
    if all.is_empty() || !codes().all(one) {
        return Vec::new();
    }
    let mut gone: Vec<String> = codes().cloned().collect();
    for (at, _) in &places {
        let line = items[*at].text();
        if let Some((_, to)) = words::head_prefix(&line).filter(|(h, _)| *h == Head::Place) {
            gone.push(line[..to].to_string());
        }
    }
    let mut marks: Vec<Vec<String>> = vec![Vec::new(); all.len()];
    let mut count = 0;
    let mut told: Vec<(usize, Inlines)> = Vec::new();
    for (at, parts) in &places {
        let mut body = Inlines::new();
        for (who, place) in parts {
            count += 1;
            for (name, marks) in all.iter().zip(&mut marks) {
                if who.iter().any(|w| people::refers(w, name)) {
                    marks.push(count.to_string());
                }
            }
            if !body.is_empty() {
                body.push(Inline::Text("; ".into()));
            }
            body.push(Inline::Super(vec![Inline::Text(count.to_string())]));
            body.extend(place.clone());
        }
        told.push((*at, body));
    }
    let mut marks = marks.into_iter();
    for (_, body, names) in &mut lines {
        for (name, marks) in names.iter().zip(marks.by_ref()) {
            if !raise(body, name, &marks.join(",")) {
                return Vec::new();
            }
        }
    }
    let lines = lines.into_iter().map(|(at, body, _)| (at, body));
    for (at, body) in lines.chain(told) {
        if let What::Line(line) = &mut items[at].what {
            line.body = body;
        }
    }
    gone
}

/// `AB: North College; CD: South College`, `(AB) North College`
fn signed(body: &Inlines) -> Option<Vec<Signed>> {
    let mut body = text::unstyled(body.clone());
    if let Some((Head::Place, to)) = words::head_prefix(&plain(&body)) {
        cut_start(&mut body, to);
    }
    for inline in &mut body {
        if let Inline::Text(t) = inline {
            *t = full_stops(t);
        }
    }
    let mut out: Vec<Signed> = Vec::new();
    for part in text::split(&body, &|c| c == ';', false) {
        let mut part = text::trim(part, &['.']);
        let all = plain(&part);
        let (who, to) = match all.strip_prefix('(') {
            Some(rest) => {
                let end = rest.find(')')?;
                (&rest[..end], end + 2)
            }
            None => {
                let end = all.find(':')?;
                (&all[..end], end + 1)
            }
        };
        let who: Vec<String> = who
            .split([',', '&', '/'])
            .flat_map(|w| w.split(" and "))
            .map(|w| w.trim().to_string())
            .collect();
        cut_start(&mut part, to);
        let part = text::trim(part, &[]);
        let place = plain(&part);
        if !who.iter().all(|w| is_code(w)) || !words::is_place(&place) || tokens(&place).len() > 40
        {
            return None;
        }
        out.push((who, part));
    }
    (!out.is_empty()).then_some(out)
}

/// `AB: North College. CD: South College.` with a semicolon between them
fn full_stops(text: &str) -> String {
    let mut out = String::new();
    let mut parts = text.split(". ").peekable();
    while let Some(part) = parts.next() {
        out.push_str(part);
        let Some(next) = parts.peek() else { break };
        let code = next.split_once(':').is_some_and(|(who, _)| is_code(who));
        let place = part
            .split_once(':')
            .is_some_and(|(_, p)| words::is_place(p));
        out.push_str(if code && place { "; " } else { ". " });
    }
    out
}

/// `AB`, `A.B.`, `A.-B. C.`
fn is_code(word: &str) -> bool {
    let letters = word.chars().filter(|c| c.is_alphabetic());
    (2..=5).contains(&letters.clone().count())
        && letters.clone().all(char::is_uppercase)
        && word
            .chars()
            .all(|c| c.is_alphabetic() || matches!(c, '.' | '-' | ' '))
}

/// `Ann Bee (AB)` is `Ann Bee`.
fn without_codes(body: &mut Inlines) {
    for inline in body {
        let Inline::Text(t) = inline else { continue };
        let mut from = 0;
        while let Some(open) = t[from..].find(" (").map(|a| a + from) {
            let Some(close) = t[open..].find(')').map(|a| a + open) else {
                break;
            };
            if is_code(&t[open + 2..close]) {
                t.replace_range(open..=close, "");
                from = open;
            } else {
                from = close;
            }
        }
    }
}

/// Puts marks behind a name.
fn raise(body: &mut Inlines, name: &str, marks: &str) -> bool {
    if marks.is_empty() {
        return true;
    }
    for at in 0..body.len() {
        let Inline::Text(t) = &body[at] else { continue };
        let Some(found) = t.find(name) else { continue };
        let end = found + name.len();
        let (before, after) = (t[..end].to_string(), t[end..].to_string());
        let mark = Inline::Super(vec![Inline::Text(marks.to_string())]);
        let mut new = vec![Inline::Text(before), mark];
        if !after.is_empty() {
            new.push(Inline::Text(after));
        }
        body.splice(at..=at, new);
        return true;
    }
    false
}
