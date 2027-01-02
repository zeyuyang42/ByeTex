//! What a paper calls things on its title page. A class prints fixed phrases
//! in English; an author who wrote `Autrice correspondante` said more.

use super::text::{self, plain, squeeze};
use super::{data, page, people, words};
use crate::ir::{Block, Front, Wording};

/// Every line of the title page with its footnotes, inside out.
pub fn lines(blocks: &[Block]) -> Vec<String> {
    let mut out = Vec::new();
    text::visit(&mut blocks.to_vec(), &mut |body| {
        for line in text::split(body, &|c| c == text::GAP, true) {
            // `* Equal contribution ¹ North University` says two things.
            let mut parts = vec![line.clone()];
            if matches!(line.first(), Some(crate::ir::Inline::Super(_))) {
                let marked = page::marked_parts(&line);
                parts.splice(0..0, marked.into_iter().map(|(_, part)| part));
            }
            for line in parts {
                let line = squeeze(&plain(&line));
                if !line.is_empty() && !out.contains(&line) {
                    out.push(line);
                }
            }
        }
    });
    out
}

/// Picks the phrases out of the printed `lines`.
pub fn read(front: &Front, lines: &[String]) -> Wording {
    let mut found = Wording::default();
    for line in lines {
        if found.abstract_.is_none() {
            found.abstract_ = abstract_word(line);
        }
        if found.keywords.is_none() {
            found.keywords = keywords(line);
        }
        if found.corresponding.is_none() {
            found.corresponding = corresponding(front, line);
        }
        if found.equal.is_none() {
            found.equal = equal(line);
        }
    }
    if !front.authors.iter().any(|a| a.equal_contribution) {
        found.equal = None;
    }
    found
}

/// `Kurzfassung`, where babel would say `Zusammenfassung`.
fn abstract_word(line: &str) -> Option<String> {
    let word = match words::lead(line) {
        Some(words::Lead::Abstract) => line,
        _ => {
            let (lead, len) = words::lead_prefix(line)?;
            line.get(..len).filter(|_| lead == words::Lead::Abstract)?
        }
    };
    let word = trimmed(word);
    let loud = word.chars().all(|c| !c.is_lowercase());
    (word.chars().count() < 25).then(|| match loud {
        true => data::capital(&word.to_lowercase()),
        false => word.to_string(),
    })
}

fn keywords(line: &str) -> Option<String> {
    if words::lead(line) == Some(words::Lead::Keywords) {
        return Some(trimmed(line).to_string());
    }
    let (lead, len) = words::lead_prefix(line)?;
    (lead == words::Lead::Keywords).then(|| trimmed(&line[..len]).to_string())
}

/// `Autrice correspondante` out of `* Autrice correspondante : a@b.org`.
fn corresponding(front: &Front, line: &str) -> Option<String> {
    if !words::says_corresponding(line) {
        return None;
    }
    let (_, rest) = words::emails(line);
    // `a) Author to whom correspondence should be addressed`
    let rest = page::leading_mark(&rest).1;
    let phrase = rest
        .split(|c| {
            matches!(c, ':' | '：' | ';' | '；' | ',' | '，' | '.' | '。' | '(')
                || people::is_symbol_char(c)
        })
        .map(trimmed)
        .find(|p| words::says_corresponding(p))?;
    let named = front
        .authors
        .iter()
        .any(|a| words::mentions(phrase, &a.name));
    // `e.g. to mark corresponding authors` is no heading for a name.
    let what = phrase.to_lowercase().starts_with("to ");
    let short = phrase.split_whitespace().count() <= 4 && !what;
    // `Correspondence to` waits for a name.
    let open = [" to", " an", " à", " a"]
        .iter()
        .any(|w| phrase.ends_with(w));
    // `Address correspondence to M. O'Dowd` is cut within the name.
    let open = open
        || phrase
            .split_whitespace()
            .last()
            .is_some_and(|w| w.chars().count() == 1);
    (short && !named && !open).then(|| data::capital(phrase))
}

/// The whole sentence, because it may name what was equal.
fn equal(line: &str) -> Option<String> {
    let line = page::leading_mark(line).1;
    let sentence = words::sentences(&line)
        .into_iter()
        .find(|s| words::says_equal(s))?
        .trim();
    let sentence = sentence.trim_start_matches(|c: char| !c.is_alphanumeric());
    let short = sentence.split_whitespace().count() <= 20;
    short.then(|| match sentence.ends_with(['.', '!']) {
        true => sentence.to_string(),
        false => format!("{sentence}."),
    })
}

fn trimmed(text: &str) -> &str {
    text.trim_matches(|c: char| !c.is_alphanumeric() || people::is_symbol_char(c))
}
