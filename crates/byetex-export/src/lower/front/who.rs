//! Sentences that say of authors where they work, wherever the page has them:
//! `Bee: North College (email: bee@x.org). Dee: …`, `A. Bee arbeitet am
//! Institut für Wasserbau`. No such sentence is itself an address.

use super::layout::letters;
use super::text::{self, plain, squeeze, tokens};
use super::{guard, people, words};
use crate::ir::{self, Inline};

/// What a sentence says of the authors it begins with.
struct Says {
    who: Vec<usize>,
    place: Option<String>,
    mails: Vec<String>,
    /// The fields hold all that it says.
    whole: bool,
}

const VERBS: &[&str] = &[
    "is",
    "are",
    "was",
    "were",
    "works",
    "work",
    "teaches",
    "teach",
    "ist",
    "sind",
    "arbeitet",
    "arbeiten",
    "lehrt",
    "lehren",
    "forscht",
    "forschen",
    "est",
    "sont",
    "travaille",
    "travaillent",
    "enseigne",
    "es",
    "son",
    "trabaja",
    "trabajan",
    "é",
    "são",
    "trabalha",
    "trabalham",
    "è",
    "sono",
    "lavora",
    "lavorano",
    "zijn",
    "werkt",
    "werken",
    "är",
    "er",
    "arbetar",
    "arbejder",
    "arbeider",
    "jest",
    "są",
    "pracuje",
    "pracują",
    "je",
    "jsou",
    "působí",
];

/// Between the verb and the house, where nothing else is said.
const AT: &[&str] = &[
    "with the", "with", "at the", "at", "for the", "for", "an der", "am", "bei der", "bei dem",
    "bei", "beim", "im", "in der", "à l’", "à l'", "à la", "à", "au", "en el", "en la", "en", "na",
    "no", "presso", "alla", "all’", "bij de", "bij het", "bij", "aan de", "aan het", "vid", "ved",
    "på", "w", "na", "v",
];

/// Stands behind the house or before `with` and adds nothing.
const EMPTY: &[&str] = &[
    "also",
    "both",
    "now",
    "currently",
    "all",
    "tätig",
    "beschäftigt",
    "auch",
    "beide",
    "employed",
    "aussi",
    "également",
    "también",
    "anche",
    "ook",
    "även",
];

/// The authors that a sentence begins with, and whether it is about nobody else.
fn people_in(front: &ir::Front, names: &str) -> Option<Vec<usize>> {
    let names = names.trim().trim_end_matches(',');
    let bare = names.split(" (").next().unwrap_or(names);
    let count = tokens(bare).len();
    if bare.is_empty() || bare.chars().count() > 160 {
        return None;
    }
    let lower = bare.to_lowercase();
    if count <= 4 && lower.contains("authors") {
        return Some((0..front.authors.len()).collect());
    }
    let mut list = bare.to_string();
    for word in [
        "and", "&", "und", "et", "y", "e", "en", "og", "och", "i", "a", "sowie",
    ] {
        list = list.replace(&format!(" {word} "), ", ");
        list = list.replace(&format!(", {word} "), ", ");
    }
    let mut who = Vec::new();
    for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        let name = words::without_title(name);
        let near = |a: &ir::Author| {
            // `Quill`, `A. Quill`, `Ada Quill`, but not `the Quill`
            let own = tokens(&a.name);
            let said = tokens(name);
            name.starts_with(char::is_uppercase)
                && words::mentions(name, &a.name)
                && said.iter().all(|w| own.iter().any(|o| o.starts_with(w)))
        };
        let mut found = (0..front.authors.len()).filter(|&i| near(&front.authors[i]));
        match (found.next(), found.next()) {
            (Some(one), None) => who.push(one),
            _ => return None,
        }
    }
    (!who.is_empty()).then_some(who)
}

/// Takes the e-mails and the brackets around them out of a text. The second
/// value says whether nothing else was in the brackets.
pub fn without_mails(text: &str) -> (Vec<String>, String, bool) {
    let mut mails = Vec::new();
    let mut out = String::new();
    let mut rest = text;
    let mut clean = true;
    while let Some(open) = rest.find('(') {
        let Some(close) = rest[open..].find(')').map(|c| c + open) else {
            break;
        };
        let inside = &rest[open + 1..close];
        out.push_str(&rest[..open]);
        if inside.contains('@') {
            let (found, more) = words::emails(inside);
            clean &= people::only_filler(&more);
            mails.extend(found);
        } else {
            out.push_str(&rest[open..=close]);
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    let (found, bare) = words::emails(&out);
    // `…, Lorne, E-Mail: ann@x.org`
    let mut bare = squeeze(&bare);
    if !found.is_empty() {
        loop {
            let cut = bare.trim_end_matches([' ', ',', ';', ':', '.']).len();
            bare.truncate(cut);
            let last = bare.rfind([' ', ',']).map_or(0, |i| i + 1);
            let word = bare[last..].to_lowercase();
            if !["email", "e-mail", "mail", "emails", "e-mails"].contains(&word.as_str()) {
                break;
            }
            bare.truncate(last);
        }
    }
    mails.extend(found);
    let bare = squeeze(&bare).replace(" ,", ",").replace(" .", ".");
    (mails, bare, clean)
}

fn is_place(text: &str) -> bool {
    words::is_place(text) || words::is_firm(text) || words::is_house(text)
}

/// `the Tide Laboratory, Lorne, tätig` → `Tide Laboratory, Lorne`
fn bare_place(text: &str) -> String {
    let mut parts: Vec<&str> = text.split(", ").map(str::trim).collect();
    let empty = |p: &str| tokens(p).iter().all(|w| EMPTY.contains(&w.as_str()));
    while parts.last().is_some_and(|p| empty(p)) {
        parts.pop();
    }
    let mut text = parts.join(", ");
    while let Some((before, last)) = text.rsplit_once(' ') {
        if !empty(last) {
            break;
        }
        text = before.to_string();
    }
    let text = text.trim_start_matches("the ");
    text.trim_matches([' ', ',', '.', ';', ':']).to_string()
}

fn reads(front: &ir::Front, sentence: &str) -> Option<Says> {
    let line = sentence.trim_start_matches(|c: char| !c.is_alphabetic());
    // `Bee: North College (email: bee@x.org)`
    let labelled = line.find(':').filter(|at| !line[..*at].contains('@'));
    if let Some((who, at)) = labelled.and_then(|at| Some((people_in(front, &line[..at])?, at))) {
        let (mails, rest, clean) = without_mails(&line[at + 1..]);
        let place = bare_place(&rest);
        let one_place = is_place(&place) && !words::is_sentence(&place);
        if one_place || place.is_empty() && !mails.is_empty() {
            let role = line[..at].contains('(');
            return Some(Says {
                who,
                place: one_place.then_some(place),
                mails,
                whole: clean && !role,
            });
        }
        return None;
    }
    let mut from = 0;
    let (who, rest) = line.split(' ').find_map(|word| {
        let at = from;
        from += word.len() + 1;
        let verb = at > 0 && VERBS.contains(&word);
        let who = people_in(front, &line[..at]).filter(|_| verb)?;
        Some((who, &line[from.min(line.len())..]))
    })?;
    let (mails, rest, clean) = without_mails(rest);
    let mut rest = rest.trim();
    while let Some((word, more)) = rest.split_once(' ') {
        if !EMPTY.contains(&word) {
            break;
        }
        rest = more;
    }
    let long = |p: &&&str| std::cmp::Reverse(p.len());
    let at = AT.iter().filter(|p| {
        let apart = |r: &str| p.ends_with(['’', '\'']) || r.starts_with(' ');
        rest.strip_prefix(**p).is_some_and(apart)
    });
    if let Some(at) = at.min_by_key(long) {
        let place = bare_place(&rest[at.len()..]);
        let house =
            is_place(&place) || at.starts_with("with") && place.starts_with(char::is_uppercase);
        let fits = house && tokens(&place).len() <= 30 && !words::is_sentence(&place);
        if fits || !mails.is_empty() {
            return Some(Says {
                who,
                whole: clean && fits,
                place: fits.then_some(place),
                mails,
            });
        }
        return None;
    }
    // `is Professor of Economics, Lakeside College, Lakeside`
    let mut place = None;
    let parts: Vec<&str> = rest.split(", ").map(str::trim).collect();
    let house = |p: &&str| is_place(p) && !words::is_post(p) && !words::is_sentence(p);
    if let Some(at) = parts.iter().skip(1).position(house) {
        let line = bare_place(&parts[at + 1..].join(", "));
        place = Some(line).filter(|l| tokens(l).len() <= 14 && !words::is_sentence(l));
    }
    let place = place.or_else(|| words::works_at(&format!("is {rest}")).map(|p| bare_place(&p)));
    let place = place.filter(|p| is_place(p));
    (place.is_some() || !mails.is_empty()).then_some(Says {
        who,
        place,
        mails,
        whole: false,
    })
}

/// The sentences of a text, those with a semicolon between them as well.
fn sentences<'a>(front: &ir::Front, text: &'a str) -> Vec<&'a str> {
    let mut out = Vec::new();
    for sentence in words::sentences(text) {
        let mut from = 0;
        for (at, _) in sentence.match_indices("; ") {
            if reads(front, &sentence[at + 2..]).is_some() {
                out.push(&sentence[from..at]);
                from = at + 2;
            }
        }
        out.push(&sentence[from..]);
    }
    out.retain(|s| s.contains(char::is_alphanumeric));
    out
}

/// Puts the place and the e-mails of a sentence where they belong. Returns
/// whether the fields now hold all of it.
fn give(front: &mut ir::Front, says: Says) -> bool {
    let mut all = says.whole;
    if let Some(place) = &says.place {
        let words = tokens(place);
        let known = |a: &ir::Affiliation| {
            let there = tokens(&people::describe(a));
            !there.is_empty() && words.iter().all(|w| there.contains(w))
        };
        // `North College` where the page has `School of Law, North College`
        let id = front.affiliations.iter().position(known);
        let id = id.unwrap_or_else(|| {
            front.affiliations.push(words::affiliation(place));
            front.affiliations.len() - 1
        });
        for &who in &says.who {
            let own = &front.authors[who].affiliations;
            let had = own.iter().any(|&i| known(&front.affiliations[i]));
            if !had {
                front.authors[who].affiliations.push(id);
            }
        }
    }
    let mut mails = says.mails;
    if mails.len() == says.who.len() {
        for (who, mail) in says.who.iter().zip(mails.drain(..)) {
            let email = &mut front.authors[*who].email;
            all &= email.get_or_insert_with(|| mail.clone()) == &mail;
        }
    } else if let [mail] = mails.as_slice() {
        // One address for several: whose it is, its own words may say.
        let fold = text::fold(mail.split('@').next().unwrap_or_default());
        let score = |i: &usize| people::name_score(&front.authors[*i].name, &fold);
        let best = says.who.iter().copied().max_by_key(|i| score(i));
        match best.filter(|i| score(i) > 0) {
            Some(i) if front.authors[i].email.is_none() => {
                front.authors[i].email = Some(mail.clone());
            }
            Some(i) => all &= front.authors[i].email.as_ref() == Some(mail),
            None => all = false,
        }
    } else {
        all &= mails.is_empty();
    }
    all
}

/// Whether a line is made of sentences about authors, at least one of which
/// says where somebody works.
pub fn tells(front: &ir::Front, line: &str) -> bool {
    let all = sentences(front, line);
    all.iter()
        .any(|s| reads(front, s).is_some_and(|s| s.place.is_some()))
}

/// `Cid Dee is with Dee Widgets, Inc.` of an author who has that address.
fn said_before(front: &ir::Front, part: &str) -> bool {
    let Some((names, place)) = words::is_with(part) else {
        return false;
    };
    let place = place.trim();
    let bare = letters(place.strip_prefix("the ").unwrap_or(place));
    let same = |&i: &usize| letters(&people::describe(&front.affiliations[i])) == bare;
    let has = |a: &&ir::Author| a.affiliations.iter().any(same);
    let mut named = (front.authors.iter())
        .filter(|a| words::mentions(names, &a.name))
        .peekable();
    !bare.is_empty() && named.peek().is_some() && named.all(|a| has(&a))
}

/// Gives the authors what the sentences of one text say, and returns those
/// that hold more than that.
fn take(front: &mut ir::Front, line: &str) -> String {
    let parts: Vec<String> = sentences(front, line)
        .into_iter()
        .map(str::to_string)
        .collect();
    let count = parts.len();
    let mut left: Vec<String> = Vec::new();
    for part in parts {
        let done = match reads(front, &part) {
            Some(says) => give(front, says),
            None => said_before(front, &part),
        };
        if !done {
            left.push(part.trim().trim_end_matches('.').to_string());
        }
    }
    if left.len() == count {
        return line.to_string();
    }
    let mut left = left.join(". ");
    if !left.is_empty() && !left.ends_with(['.', '!', '?', ')']) {
        left.push('.');
    }
    left
}

/// Reads all such sentences: in what was taken for an address, in the notes on
/// the paper and in those on one author.
pub fn read(front: &mut ir::Front) {
    if front.anonymous || front.authors.is_empty() {
        return;
    }
    for at in 0..front.affiliations.len() {
        let line = people::describe(&front.affiliations[at]);
        if !tells(front, &line) {
            continue;
        }
        let had: Vec<usize> = (0..front.authors.len())
            .filter(|&i| front.authors[i].affiliations.contains(&at))
            .collect();
        for &i in &had {
            front.authors[i].affiliations.retain(|a| *a != at);
        }
        let several = sentences(front, &line).len() > 1;
        front.affiliations[at] = ir::Affiliation::default();
        let first = front.affiliations.len();
        let left = take(front, &line);
        // `T. Bee, A. Dee and C. Eck are with …`, of which the first is lost
        if !several && front.affiliations.len() == first + 1 {
            for i in had {
                if !front.authors[i].affiliations.contains(&first) {
                    front.authors[i].affiliations.push(first);
                }
            }
        }
        if !left.is_empty() {
            let own = match reads(front, &left).map(|s| s.who).as_deref() {
                Some(&[one]) if front.authors[one].note.is_none() => Some(one),
                _ => None,
            };
            let left = vec![Inline::Text(left)];
            match own {
                Some(one) => front.authors[one].note = Some(left),
                None => front.thanks.push(left),
            }
        }
    }
    let empty: Vec<bool> = (front.affiliations.iter())
        .map(|a| people::describe(a).trim().is_empty())
        .collect();
    super::proof::remove(front, &empty);
    let homeless = |front: &ir::Front| {
        let bare = |a: &ir::Author| a.affiliations.is_empty() || a.email.is_none();
        front.authors.iter().any(bare)
    };
    for note in std::mem::take(&mut front.thanks) {
        let line = squeeze(&plain(&text::one_line(note.clone())));
        if !homeless(front) || !tells(front, &line) {
            front.thanks.push(note);
            continue;
        }
        let left = take(front, &line);
        if !left.is_empty() {
            front.thanks.push(vec![Inline::Text(left)]);
        }
    }
    // `Kontakt: ann@x.org` in the only note on the only author
    if let [author] = front.authors.as_mut_slice() {
        let notes = author.note.iter().chain(&front.thanks);
        let mut mails: Vec<String> = notes.flat_map(|n| words::emails(&plain(n)).0).collect();
        mails.dedup();
        if let ([mail], None) = (mails.as_slice(), &author.email) {
            author.email = Some(mail.clone());
        }
    }
    for at in 0..front.authors.len() {
        let Some(mut note) = front.authors[at].note.take() else {
            continue;
        };
        let mut line = squeeze(&plain(&text::one_line(note.clone())));
        let all = sentences(front, &line);
        let (old, new): (Vec<&str>, Vec<&str>) =
            all.into_iter().partition(|s| said_before(front, s));
        if !old.is_empty() {
            line = squeeze(&new.join(" "));
            if line.is_empty() {
                continue;
            }
            note = vec![Inline::Text(line.clone())];
        }
        if !homeless(front) || !tells(front, &line) {
            front.authors[at].note = Some(note);
            continue;
        }
        let left = take(front, &line);
        if !left.is_empty() {
            guard::add_note(&mut front.authors[at], &left);
        }
    }
}

/// Whatever else became of a line of the page, it says where those work who
/// have no address yet.
pub fn from_page(front: &mut ir::Front) {
    for line in front.page.clone() {
        for part in sentences(front, &line) {
            let Some(says) = reads(front, part) else {
                continue;
            };
            let bare = |&i: &usize| front.authors[i].affiliations.is_empty();
            if says.place.is_some() && says.who.iter().all(bare) {
                give(front, says);
            }
        }
    }
}
