//! Who has what, checked against the pages: a role, an address or an e-mail
//! belongs to those whose names carry its mark there, and to nobody else.

use std::ops::Range;

use super::layout::{letters, Layout, Print};
use super::text::{self, fold};
use super::{page, people, tokens, words};
use crate::ir;

/// What stands behind a mark at the beginning of a line.
#[derive(Debug)]
struct Said {
    mark: String,
    text: String,
}

pub fn check(front: &mut ir::Front, layout: &Layout) {
    if front.anonymous || front.authors.len() < 2 {
        return;
    }
    let carried: Option<Vec<Vec<String>>> = front
        .authors
        .iter()
        .map(|a| behind(layout, &a.name))
        .collect();
    let Some(carried) = carried else { return };
    let (said, bare) = notes(layout);
    let mut said = parted(said, &carried);
    let bare = without_notes(bare, &carried, &mut said);
    roles(front, &carried, &said, &bare);
    mails(front, &carried, &said);
    places(front, &carried, &said);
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

/// `† Corresponding author. This version: May 2024.` in a note on the paper,
/// while the author has the role: only the rest is new.
pub fn once(front: &mut ir::Front) {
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
            if let ir::Inline::Text(t) = &mut note[last] {
                if t.is_char_boundary(len - start) {
                    t.truncate(len - start);
                }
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

/// The marks behind a name on the first pages; nothing if it is not there.
fn behind(layout: &Layout, name: &str) -> Option<Vec<String>> {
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
fn parted(said: Vec<Said>, carried: &[Vec<String>]) -> Vec<Said> {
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
fn notes(layout: &Layout) -> (Vec<Said>, String) {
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
