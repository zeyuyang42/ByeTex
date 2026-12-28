//! `Equation 3.2`, typed in the text, where the author's numbers hold the
//! chapter or section and the class counts through.

use std::collections::{HashMap, HashSet};

use super::bib::everywhere;
use super::headings::in_other_work;
use super::math::typed::each_equation;
use crate::ir::{self, Inline, Inlines, Ref, RefTarget};

/// What stands before the number of an equation, without its full stop.
const WORDS: &[&str] = &[
    "equation",
    "equations",
    "eq",
    "eqs",
    "eqn",
    "eqns",
    "gleichung",
    "gleichungen",
    "gl",
    "équation",
    "équations",
    "éq",
    "ecuación",
    "ecuaciones",
    "ec",
    "ecs",
    "equazione",
    "equazioni",
];

pub fn finish(paper: &mut ir::Paper) {
    // Each number and the label of its equation, if it has one.
    let mut places: HashMap<String, Option<String>> = HashMap::new();
    let mut twice = HashSet::new();
    let mut taken = HashSet::new();
    each_equation(&mut paper.body, &mut |eq| {
        taken.extend(eq.label.clone());
        taken.extend(eq.rows.iter().filter_map(|r| r.label.clone()));
        if let (Some(number), true, false) = (&eq.number, eq.numbered, eq.per_row) {
            let number = number.trim_matches(|c| "()[]".contains(c)).to_string();
            if is_dotted(&number) && places.insert(number.clone(), eq.label.clone()).is_some() {
                twice.insert(number);
            }
        }
    });
    places.retain(|number, _| !twice.contains(number));
    if places.is_empty() {
        return;
    }
    let mut made: HashMap<String, String> = HashMap::new();
    everywhere(paper, &mut |line| {
        let mut out: Inlines = Vec::with_capacity(line.len());
        for i in 0..line.len() {
            let Inline::Text(t) = &line[i] else {
                out.push(line[i].clone());
                continue;
            };
            let after_cite = i > 0 && matches!(line[i - 1], Inline::Cite(_));
            // `Eq.~3.2`: the space is a piece of its own.
            let word = match (i.checked_sub(2).map(|j| &line[j]), i.checked_sub(1)) {
                (Some(Inline::Text(w)), Some(j)) if matches!(line[j], Inline::NoBreakSpace) => {
                    !in_other_work(&format!("{w} ")) && ends_with_word(w)
                }
                _ => false,
            };
            named_in(t, after_cite, word, &mut out, &mut |number| {
                let label = places.get(number)?.clone().or_else(|| {
                    let label = format!("eq-{}", number.replace('.', "-"));
                    if taken.contains(&label) {
                        return None;
                    }
                    made.insert(number.to_string(), label.clone());
                    Some(label)
                })?;
                Some(Inline::Ref(Ref {
                    label,
                    target: RefTarget::Equation,
                    supplement: Vec::new(),
                    custom: false,
                    page: false,
                    part: false,
                }))
            });
        }
        *line = out;
    });
    each_equation(&mut paper.body, &mut |eq| {
        let number = eq.number.as_deref().unwrap_or_default();
        let number = number.trim_matches(|c| "()[]".contains(c));
        if let (Some(label), None, true) = (made.get(number), &eq.label, eq.numbered) {
            eq.label = Some(label.clone());
        }
    });
}

/// `3.2` or `A.1`.
fn is_dotted(number: &str) -> bool {
    let mut parts = number.split('.');
    let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    let first = parts.next().unwrap_or_default();
    let first = digits(first) || matches!(first.as_bytes(), [b] if b.is_ascii_uppercase());
    let rest: Vec<&str> = parts.collect();
    first && !rest.is_empty() && rest.into_iter().all(digits)
}

fn ends_with_word(text: &str) -> bool {
    let word = text.trim_end().rsplit([' ', '\u{a0}', '(']).next();
    let word = word.unwrap_or_default().trim_end_matches('.');
    WORDS.contains(&word.to_lowercase().as_str())
}

/// Where the next number begins and ends, with its brackets, and the number.
fn next_number(text: &str) -> Option<(usize, usize, &str)> {
    let start = text.find(|c: char| !(c.is_whitespace() || c == '\u{a0}'))?;
    let (inner, brackets) = match text[start..].strip_prefix('(') {
        Some(inner) => (inner, 1),
        None => (&text[start..], 0),
    };
    let len = inner
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
        .unwrap_or(inner.len());
    let number = inner[..len].trim_end_matches('.');
    if brackets == 1 && !inner[number.len()..].starts_with(')') {
        return None;
    }
    Some((start, start + number.len() + 2 * brackets, number))
}

/// Cuts `Eqs. (3.1) and (3.2)` at its numbers.
fn named_in(
    text: &str,
    after_cite: bool,
    word_before: bool,
    out: &mut Inlines,
    named: &mut dyn FnMut(&str) -> Option<Inline>,
) {
    let mut done = 0;
    let mut gaps: Vec<usize> = text
        .char_indices()
        .filter(|(at, c)| (*c == ' ' || *c == '\u{a0}') && ends_with_word(&text[..*at]))
        .map(|(at, _)| at)
        .collect();
    if word_before {
        gaps.insert(0, 0);
    }
    for gap in gaps {
        if gap < done || in_other_work(&text[..gap]) || after_cite && gap < 16 {
            continue;
        }
        let mut from = gap;
        while let Some((start, end, number)) = next_number(&text[from..]) {
            let (start, end) = (from + start, from + end);
            let rest = text[end..].trim_start();
            let foreign = ["of ", "in ", "from ", "von ", "aus ", "de "]
                .iter()
                .any(|w| rest.starts_with(w));
            let Some(place) = (!foreign).then(|| named(number)).flatten() else {
                break;
            };
            if done < start {
                out.push(Inline::Text(text[done..start].to_string()));
            }
            out.push(place);
            done = end;
            let more = [", and ", " and ", ", ", " und ", " et ", " y ", " e ", "–"];
            match more.iter().find(|w| text[done..].starts_with(**w)) {
                Some(w) => from = done + w.len(),
                None => break,
            }
        }
    }
    if done < text.len() {
        out.push(Inline::Text(text[done..].to_string()));
    }
}
