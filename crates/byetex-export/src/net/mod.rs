//! A safety net: compares what the author's pages print with what came out of
//! reading the paper, so that no words are lost without anyone noticing.
//!
//! [`mend`] puts lost passages back into the model where their place is clear.
//! [`missing`] looks at the finished LaTeX and lists what still is not there.

mod compare;
mod copies;
mod model;
mod page;
mod place;
mod repeats;
mod tex;

use std::collections::{HashMap, HashSet};
use std::ops::Range;

pub use page::{Part, Piece, Printed, Translated};
pub use place::mend;
pub use repeats::doubled;

use crate::ir::{Inline, Paper};
use compare::{Match, Text};

/// Words of the page that the export lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lost {
    /// Words of the page, by number.
    words: Range<usize>,
    pub text: String,
    /// The last words before it.
    pub after: String,
    /// Counted from 1.
    pub page: usize,
}

/// What became of a word of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// It has a place of its own in the other text; the first letter's.
    At(usize),
    /// It is there, but somewhere else.
    Found,
    /// Its sentence is there fewer times than on the page.
    Again,
    /// Only the word by itself is there, and other sentences have it.
    Elsewhere,
    Lost,
    /// Not a word.
    Blank,
}

/// The page, word by word, beside the words of another text.
struct Compared {
    text: Text,
    states: Vec<State>,
    /// Words whose sentence another part of the page has claimed.
    claimed: Vec<bool>,
    /// Letters of the other text that the page has.
    used: Vec<bool>,
    other: Vec<char>,
    /// The same without numbers.
    unnumbered: Vec<char>,
}

/// The letters of a text, by their places, but those of numbers: `(2)`, `2a` and
/// `[7]` on the page may be references in the LaTeX.
fn unnumbered(text: &Text) -> Vec<usize> {
    let words = text.words.iter().map(|w| w.at.clone());
    words
        .flat_map(|at| {
            let digit = |i: &usize| text.letters[*i].is_numeric();
            let digits = at.clone().filter(digit).count();
            let number = digits > 0 && at.len() <= digits + 1;
            at.filter(move |i| !number && !digit(i))
        })
        .collect()
}

fn letters_at(text: &Text, places: &[usize]) -> Vec<char> {
    places.iter().map(|i| text.letters[*i]).collect()
}

/// Passages with fewer lost words than this are not told, unless nothing else
/// stands in their line or cell.
const PASSAGE: usize = 3;
/// So many words without a place of their own are a passage, if so many of them
/// tell something.
const GAP: (usize, usize) = (5, 3);
/// The longest passage that a class may tear apart on the title page.
const TORN: usize = 12;
/// Numbers can be anything; only a row of them is a loss.
const NUMBERS: usize = 4;
/// A heading of so many letters and telling words would have been found.
const HEADING: (usize, usize) = (16, 2);

/// Words that classes and templates print by themselves.
const MADE: &[&str] = &[
    // Heads of parts
    "abstract",
    "summary",
    "executive",
    "zusammenfassung",
    "kurzfassung",
    "résumé",
    "resumen",
    "resumo",
    "riassunto",
    "sommario",
    "abstrakt",
    "sammanfattning",
    "streszczenie",
    "аннотация",
    "özet",
    "öz",
    "摘要",
    "keywords",
    "keyword",
    "key",
    "words",
    "schlüsselwörter",
    "schlagwörter",
    "mots",
    "clés",
    "clefs",
    "palabras",
    "clave",
    "parole",
    "chiave",
    "references",
    "literatur",
    "literaturverzeichnis",
    "bibliographie",
    "références",
    "bibliography",
    "referencias",
    "bibliografía",
    "bibliografia",
    "литература",
    "contents",
    "inhaltsverzeichnis",
    "appendix",
    "anhang",
    "annexe",
    "apéndice",
    "appendice",
    "chapter",
    "kapitel",
    "chapitre",
    "capítulo",
    "section",
    "part",
    "index",
    "terms",
    "acknowledgments",
    "acknowledgements",
    "acknowledgment",
    "acknowledgement",
    "danksagung",
    "remerciements",
    "agradecimientos",
    "ringraziamenti",
    "mathematics",
    "subject",
    "classification",
    "msc",
    "jel",
    // Floats and statements
    "figure",
    "fig",
    "table",
    "tab",
    "tabelle",
    "abbildung",
    "abb",
    "tableau",
    "figura",
    "tabla",
    "tabella",
    "algorithm",
    "algorithmus",
    "algorithme",
    "algoritmo",
    "listing",
    "equation",
    "eq",
    "theorem",
    "lemma",
    "proof",
    "definition",
    "continued",
    // Title pages
    "email",
    "mail",
    "address",
    "adresse",
    "correo",
    "electrónico",
    "courriel",
    "orcid",
    "doi",
    "highlights",
    "correspondence",
    "corresponding",
    "author",
    "authors",
    "autor",
    "autoren",
    "dated",
    "date",
    "telephone",
    "phone",
    "tel",
    "url",
    "https",
    "http",
    "www",
    "org",
    "com",
    // Pseudocode
    "if",
    "then",
    "else",
    "end",
    "for",
    "do",
    "while",
    "return",
    "repeat",
    "until",
    "input",
    "output",
    "require",
    "ensure",
    "procedure",
    "function",
    "and",
    "or",
    "in",
    "to",
    // Before names
    "by",
    "von",
    "vorgelegt",
    "eingereicht",
    "submitted",
    "prepared",
    "presented",
    "présenté",
    "présentée",
    "presentado",
    "presentada",
    "par",
    "por",
    "und",
    "et",
    "y",
    "di",
    "da",
];

/// How many words of a stretch tell something.
fn weight(shown: &str) -> usize {
    let mut out = 0;
    for word in shown.split(|c: char| !c.is_alphanumeric()) {
        let word = word.to_lowercase();
        let letters = word.chars().filter(|c| c.is_alphabetic()).count();
        // `III` counts something.
        let roman = word.len() <= 5 && word.chars().all(|c| "ivxlc".contains(c));
        if letters >= 2 && !roman && !is_chapter_number(&word) && !MADE.contains(&word.as_str()) {
            // Chinese has no spaces between words.
            let signs = word.chars().filter(|c| *c >= '\u{3040}').count();
            out += 1.max(signs / 2);
        }
    }
    out
}

/// `第二章`, `附录a`: the class counts in its own way.
fn is_chapter_number(word: &str) -> bool {
    let appendix = ["附录", "附錄", "付録"];
    if let Some(rest) = appendix.iter().find_map(|w| word.strip_prefix(w)) {
        return rest.chars().count() <= 1;
    }
    let number = word
        .strip_prefix('第')
        .and_then(|w| w.strip_suffix(['章', '節', '节', '部', '编', '編', '篇', '回']));
    let counts = |c: char| c.is_ascii_digit() || "〇零一二三四五六七八九十百".contains(c);
    number.is_some_and(|n| !n.is_empty() && n.chars().all(counts))
}

/// Whether this is a number as tables have them, not one that counts something
/// such as `(3)`, `2.` or `4:`.
fn is_number(shown: &str) -> bool {
    shown.chars().any(char::is_numeric)
        && !shown.chars().any(char::is_alphabetic)
        && shown.ends_with(|c: char| c.is_numeric() || c == '%')
        && !shown.starts_with('(')
}

fn is_greek(c: char) -> bool {
    ('\u{370}'..'\u{400}').contains(&c)
}

/// A word and the next one, as far as there is one.
fn pair(text: &Text, word: usize) -> &[char] {
    let next = text.words.get(word + 1).map(|w| w.at.end);
    let next = next.filter(|end| *end > text.words[word].at.end);
    &text.letters[text.words[word].at.start..next.unwrap_or(text.words[word].at.start)]
}

impl Printed {
    /// All the words, in one line.
    pub fn words(&self) -> String {
        let text = self.text(|_| true);
        let shown: Vec<&str> = text.words.iter().map(|w| w.shown.as_str()).collect();
        shown.join(" ")
    }

    fn text(&self, keep: impl Fn(&Piece) -> bool) -> Text {
        let mut out = Text::default();
        let mut last: Option<&Piece> = None;
        for (at, piece) in self.pieces.iter().enumerate() {
            if !keep(piece) {
                // A formula ends a word.
                last = None;
                continue;
            }
            let joined = last.is_some_and(|l| {
                let level = l.page == piece.page && (l.y - piece.y).abs() < l.size * 0.6;
                let gap = piece.x.start - l.x.end;
                let near = level && (-l.size..l.size * 0.12).contains(&gap);
                // A word broken at the end of the line.
                (near || l.text.ends_with('\u{ad}'))
                    && l.unit == piece.unit
                    && !l.text.ends_with(char::is_whitespace)
            });
            out.push(&piece.text.replace('\u{ad}', ""), at, joined);
            last = Some(piece);
        }
        out
    }

    fn unit(&self, text: &Text, word: usize) -> Option<usize> {
        text.words.get(word).map(|w| self.pieces[w.piece].unit)
    }

    /// Whether a line, a cell or a wide gap ends behind a word.
    fn apart(&self, text: &Text, word: usize) -> bool {
        let Some(next) = text.words.get(word + 1) else {
            return true;
        };
        let (a, b) = (
            &self.pieces[text.words[word].piece],
            &self.pieces[next.piece],
        );
        let level = a.page == b.page && (a.y - b.y).abs() < a.size * 0.6;
        a.unit != b.unit || !level || b.x.start - a.x.end > a.size
    }

    fn compare(&self, other: &Text) -> Compared {
        let text = self.text(|p| p.part.is_text());
        let found = compare::matches(&text, other, &|piece| self.pieces[piece].unit);

        // Words that stand somewhere else or by themselves.
        let mut rest: HashMap<&[char], usize> = HashMap::new();
        for word in &other.words {
            let used = word.at.clone().filter(|i| found.model[*i]).count();
            if used * 2 < word.at.len() {
                *rest.entry(&other.letters[word.at.clone()]).or_default() += 1;
            }
        }
        let known: HashSet<&[char]> = other
            .words
            .iter()
            .map(|w| &other.letters[w.at.clone()])
            .collect();
        let pairs: HashSet<&[char]> = (0..other.words.len()).map(|i| pair(other, i)).collect();
        let states = text.words.iter().enumerate().map(|(i, word)| {
            let all = word.at.len();
            if all == 0 {
                return State::Blank;
            }
            let matches = &found.page[word.at.clone()];
            let at = matches.iter().filter(|m| matches!(m, Match::At(_)));
            if at.count() * 2 >= all {
                return matches
                    .iter()
                    .find_map(|m| match m {
                        Match::At(place) => Some(State::At(*place)),
                        _ => None,
                    })
                    .unwrap_or(State::Found);
            }
            let letters = &text.letters[word.at.clone()];
            // With the mark of a note before or behind it.
            let from = letters.iter().take_while(|c| c.is_numeric()).count();
            let to = letters.iter().rev().take_while(|c| c.is_numeric()).count();
            let bare = &letters[from.min(all)..all.max(from + to) - to];
            // A Greek letter may have become a formula.
            let latin: Vec<char> = letters.iter().copied().filter(|c| !is_greek(*c)).collect();
            for part in [letters, bare, &latin] {
                if let Some(n) = rest.get_mut(part).filter(|n| **n > 0) {
                    *n -= 1;
                    return State::Found;
                }
            }
            if matches.iter().filter(|m| **m != Match::None).count() * 2 >= all {
                return State::Again;
            }
            if pairs.contains(&pair(&text, i)) || i > 0 && pairs.contains(&pair(&text, i - 1)) {
                return State::Again;
            }
            if known.contains(letters) || known.contains(bare) {
                return State::Elsewhere;
            }
            State::Lost
        });
        let states: Vec<State> = states.collect();
        let claimed = text.words.iter().map(|w| {
            let again = found.page[w.at.clone()].iter();
            again.filter(|m| **m == Match::Again).count() * 2 >= w.at.len().max(1)
        });
        Compared {
            claimed: claimed.collect(),
            text,
            states,
            used: found.model,
            other: other.letters.clone(),
            unnumbered: letters_at(other, &unnumbered(other)),
        }
    }

    /// The passages of the page that have no counterpart. `by_lines` when the
    /// other text comes line by line and not in one piece.
    fn lost(&self, compared: &Compared, by_lines: bool) -> Vec<Lost> {
        let Compared { text, states, .. } = compared;
        let mut out: Vec<Range<usize>> = Vec::new();
        let gone = |i: usize| matches!(states[i], State::Lost | State::Elsewhere | State::Again);
        let mut at = 0;
        while at < states.len() {
            if !gone(at) {
                at += 1;
                continue;
            }
            // Common words between lost ones are found somewhere else.
            let mut end = at + 1;
            let mut look = end;
            while look < states.len() && look < end + PASSAGE {
                match states[look] {
                    State::At(_) if look > end => break,
                    _ if gone(look) => end = look + 1,
                    _ => {}
                }
                look += 1;
            }
            let range = at..end;
            at = end;
            let (mut lost, mut elsewhere, mut again) = (0, 0, 0);
            let (mut numbers, mut figures) = (0, 0);
            for i in range.clone() {
                let shown = &text.words[i].shown;
                match states[i] {
                    State::Lost => {
                        lost += weight(shown);
                        numbers += usize::from(is_number(shown));
                        let digits = shown.chars().filter(char::is_ascii_digit).count();
                        figures += usize::from(digits >= 3);
                    }
                    State::Elsewhere => elsewhere += weight(shown),
                    State::Again => again += weight(shown),
                    _ => {}
                }
            }
            let first = &self.pieces[text.words[range.start].piece];
            let whole = (range.start == 0 || self.apart(text, range.start - 1))
                && self.apart(text, range.end - 1);
            // What is said twice may well be printed once, and a few words
            // that others use, too, may have been put another way.
            let passage =
                lost > 1 && lost + elsewhere + again >= PASSAGE || lost + elsewhere > PASSAGE;
            let row = lost + elsewhere + again == 0 && numbers >= NUMBERS;
            // `Word count: 1,050` has common words, too.
            let line =
                lost > 0 || elsewhere + again > 0 && (first.part == Part::Heading || figures > 0);
            let line = whole && line;
            if !passage && !line && !(row && first.part == Part::Text) {
                continue;
            }
            out.push(range);
        }
        for unit in self.gone_units(compared, by_lines) {
            out.retain(|r| r.end <= unit.start || unit.end <= r.start);
            out.push(unit);
        }
        // Only the finished file has every passage in its last form.
        let unsaid = match by_lines {
            true => Vec::new(),
            false => self.unsaid(compared),
        };
        for gap in self.gaps(compared).into_iter().chain(unsaid) {
            // Of two views of one loss, the longer one is told.
            out.retain(|r| r.start < gap.start || gap.end < r.end || *r == gap);
            if out.iter().any(|r| r.start <= gap.start && gap.end <= r.end) {
                continue;
            }
            // The two may overlap.
            let mut gap = gap;
            out.retain(|r| {
                let apart = r.end <= gap.start || gap.end <= r.start;
                if !apart {
                    gap = gap.start.min(r.start)..gap.end.max(r.end);
                }
                apart
            });
            out.push(gap);
        }
        out.sort_by_key(|r| r.start);
        let shown = |range: Range<usize>| {
            let shown: Vec<&str> = text.words[range].iter().map(|w| w.shown.as_str()).collect();
            shown.join(" ")
        };
        out.into_iter()
            .map(|range| Lost {
                text: self.told(text, range.clone()),
                after: shown(range.start.saturating_sub(4)..range.start),
                page: self.pieces[text.words[range.start].piece].page + 1,
                words: range,
            })
            .collect()
    }

    /// A passage with its formulas, for the author.
    fn told(&self, text: &Text, range: Range<usize>) -> String {
        fn plain(inlines: &[Inline], out: &mut String) {
            for inline in inlines {
                match inline {
                    Inline::Text(t) => out.push_str(t),
                    Inline::Strong(b) | Inline::Emph(b) => plain(b, out),
                    Inline::Math(t) => out.push_str(&format!("${t}$")),
                    _ => {}
                }
            }
        }
        let mut out = String::new();
        plain(&place::styled(self, text, range), &mut out);
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Passages without a place of their own, however common their words are:
    /// what stands on both sides of them is one text in the other, or they are
    /// a line by themselves.
    fn gaps(&self, compared: &Compared) -> Vec<Range<usize>> {
        let Compared {
            text,
            states,
            claimed,
            other,
            used,
            ..
        } = compared;
        let stray = strays(text, states, |word| self.unit(text, word));
        // Letters that strays have taken from where they are missed.
        let mut used = used.clone();
        for i in (0..states.len()).filter(|i| stray[*i]) {
            if let State::At(place) = states[i] {
                let end = (place + text.words[i].at.len()).min(used.len());
                used[place.min(end)..end].fill(false);
            }
        }
        let is_at = |i: &usize| matches!(states[*i], State::At(_)) && !stray[*i];
        let own = unnumbered(text);
        let mut out = Vec::new();
        let mut last: Option<usize> = None;
        let mut at = 0;
        while at < states.len() {
            if is_at(&at) {
                last = Some(at);
            }
            if is_at(&at) || states[at] == State::Blank {
                at += 1;
                continue;
            }
            let next = (at..states.len()).find(is_at);
            let end = next.unwrap_or(states.len());
            let end = (at..end)
                .rfind(|i| states[*i] != State::Blank)
                .map_or(end, |i| i + 1);
            let range = at..end;
            at = next.unwrap_or(states.len());
            let count = |state: State| range.clone().filter(|i| states[*i] == state).count();
            // `A. Bee is with the`: the class has its own way to say so.
            let mut said = range.clone();
            for by_class in ["the", "with", "are", "is"] {
                let last = said.end - 1;
                if said.len() > 1 && text.words[last].shown == by_class {
                    said.end = last;
                }
            }
            let words = said.clone().filter(|i| states[*i] != State::Blank).count();
            let shown: Vec<&str> = text.words[said].iter().map(|w| w.shown.as_str()).collect();
            if words < GAP.0 || weight(&shown.join(" ")) < GAP.1 {
                continue;
            }
            // Nothing that others have no use for stands where it should be.
            let room = range
                .clone()
                .map(|i| text.words[i].at.len())
                .sum::<usize>()
                .min(12);
            let behind = last.map_or(0, |a| match states[a] {
                State::At(from) => from + text.words[a].at.len(),
                _ => 0,
            });
            let before = next.map_or(used.len(), |b| match states[b] {
                State::At(to) => to,
                _ => used.len(),
            });
            let taken = |at: Range<usize>| {
                let free = used[at.start.min(at.end)..at.end].iter().filter(|u| !**u);
                free.count() <= 3
            };
            let end = (behind + room).min(used.len());
            let gap = taken(behind.min(end)..end) && taken(before.saturating_sub(room)..before);
            let letters = text.words[range.start].at.start..text.words[range.end - 1].at.end;
            let said = &text.letters[letters];
            let times = |all: &[char]| all.windows(said.len()).filter(|w| *w == said).count();
            // The head of a table comes again on every page.
            let again = times(&text.letters) > 1 && (times(other) > 0 || count(State::Lost) == 0);
            let alone = |range: &Range<usize>| {
                (range.start == 0 || self.apart(text, range.start - 1))
                    && self.apart(text, range.end - 1)
                    && count(State::Found) * 2 <= words
            };
            // The address of two authors stands once.
            let known = range.clone().filter(|i| claimed[*i]).count();
            let unit = self.unit(text, range.start);
            let inside = |i: Option<usize>| i.is_some_and(|i| self.unit(text, i) == unit);
            let prose = range
                .clone()
                .filter(|i| text.words[*i].shown.starts_with(char::is_lowercase))
                .count();
            let sentence = inside(last) && inside(next) && prose * 2 >= words;
            let gap = gap && (sentence || count(State::Found).max(known) * 2 <= words);
            if again {
                continue;
            }
            let whole = |range: &Range<usize>| {
                // `Figure 2:` and the number of the next heading are no words
                // of the sentence.
                let label = |i: &usize| {
                    let word = &text.words[*i].shown;
                    word.chars().all(|c| !c.is_alphabetic()) || states[*i] == State::Blank
                };
                let start = match (range.start..range.end).nth(1) {
                    Some(second) if label(&second) && !label(&range.start) => second,
                    _ => range.start,
                };
                let from = (start..range.end).find(|i| !label(i)).unwrap_or(range.end);
                let to = (from..range.end)
                    .rfind(|i| !label(i))
                    .map_or(from, |i| i + 1);
                let stops = |i: usize| text.words[i].shown.ends_with(['.', '?', '!', ':']);
                let opens =
                    from == 0 || from > start || self.apart(text, from - 1) || stops(from - 1);
                let words = &text.words[from..to];
                let new = (from..to).filter(|i| {
                    !claimed[*i]
                        && matches!(states[*i], State::Lost | State::Elsewhere | State::Again)
                });
                let shown: Vec<&str> = words.iter().map(|w| w.shown.as_str()).collect();
                words.len() >= GAP.0
                    && weight(&shown.join(" ")) >= GAP.1
                    && new.count() * 2 >= words.len()
                    && opens
                    && (stops(to - 1) || self.apart(text, to - 1))
                    && {
                        let all = words[0].at.start..words[words.len() - 1].at.end;
                        let own: Vec<usize> =
                            own.iter().copied().filter(|i| all.contains(i)).collect();
                        let bare = letters_at(text, &own);
                        let is_in = |said: &[char], other: &[char]| {
                            !said.is_empty() && other.windows(said.len()).any(|w| w == said)
                        };
                        !is_in(&text.letters[all], other) && !is_in(&bare, &compared.unnumbered)
                    }
            };
            if gap || words - known.min(words) >= GAP.0 && alone(&range) || whole(&range) {
                out.push(range);
            }
        }
        out
    }

    /// Passages of which the other text has no stretch of letters, though it may
    /// have all of their words.
    fn unsaid(&self, compared: &Compared) -> Vec<Range<usize>> {
        const STRETCH: usize = 12;
        // Algorithm packages print them.
        const STEPS: &[&str] = &["if", "then", "else", "for", "while", "do", "return", "end"];
        let text = &compared.text;
        let own = unnumbered(text);
        let letters = letters_at(text, &own);
        let said: HashSet<&[char]> = compared.unnumbered.windows(STRETCH).collect();
        let mut numbers = vec![true; text.letters.len()];
        own.iter().for_each(|i| numbers[*i] = false);
        let mut there = vec![false; text.letters.len()];
        for (at, part) in letters.windows(STRETCH).enumerate() {
            if said.contains(part) {
                own[at..at + STRETCH].iter().for_each(|i| there[*i] = true);
            }
        }
        let is_new = |i: usize| {
            let at = text.words[i].at.clone();
            let new = there[at.clone()].iter().filter(|t| !**t).count();
            // Numbers belong to what is around them.
            numbers[at.clone()].iter().all(|n| *n) || new * 2 > at.len()
        };
        // Behind a formula, whose neighbours are often short.
        let made = |i: usize| {
            let (a, b) = (text.words[i - 1].piece, text.words[i].piece);
            self.pieces[a..b].iter().any(|p| p.part == Part::Made)
        };
        let mut out = Vec::new();
        let mut at = 0;
        while at < text.words.len() {
            let unit = self.unit(text, at);
            let end = (at..text.words.len())
                .find(|i| !is_new(*i) || self.unit(text, *i) != unit || *i > at && made(*i))
                .unwrap_or(text.words.len());
            let range = at..end;
            at = end.max(at + 1);
            let shown: Vec<&str> = text.words[range.clone()]
                .iter()
                .filter(|w| w.shown.chars().any(char::is_alphabetic))
                .map(|w| w.shown.as_str())
                .filter(|w| !STEPS.contains(&w.to_lowercase().as_str()))
                .collect();
            // Pages have these from the left to the right.
            let hebrew = |c: char| matches!(c, '\u{590}'..='\u{8ff}');
            let leftwards = shown.iter().any(|w| w.contains(hebrew));
            // Classes and tables have their own order for names and heads, and
            // their own `A. Bee is with the`.
            let small = shown.iter().filter(|w| w.starts_with(char::is_lowercase));
            let sentence = small.count() + 1 >= GAP.0 && !shown.join(" ").ends_with(" with the");
            let part = |i: usize| self.pieces[text.words[i].piece].part;
            let prose = range.clone().all(|i| part(i) != Part::Code);
            if prose
                && sentence
                && !leftwards
                && shown.len() >= GAP.0
                && weight(&shown.join(" ")) >= GAP.1
            {
                out.push(range);
            }
        }
        out
    }

    /// Paragraphs and headings that are lost as a whole although most of their
    /// words are used by others, too.
    fn gone_units(&self, compared: &Compared, by_lines: bool) -> Vec<Range<usize>> {
        let Compared { text, states, .. } = compared;
        let mut out = Vec::new();
        let mut start = 0;
        while start < states.len() {
            let unit = self.unit(text, start);
            let end = (start..states.len())
                .find(|i| self.unit(text, *i) != unit)
                .unwrap_or(states.len());
            let (mut lost, mut gone, mut all, mut placed) = (0, 0, 0, false);
            for i in start..end {
                let weight = weight(&text.words[i].shown);
                all += weight;
                placed |= matches!(states[i], State::At(_));
                lost += if states[i] == State::Lost { weight } else { 0 };
                let there = matches!(states[i], State::At(_) | State::Found | State::Blank);
                gone += if there { 0 } else { weight };
            }
            let letters = &text.letters[text.words[start].at.start..text.words[end - 1].at.end];
            let letters = letters.iter().filter(|c| c.is_alphabetic()).count();
            // The model has its headings one by one, so that short ones count.
            let least = if by_lines { (4, 1) } else { HEADING };
            let heading = self.pieces[text.words[start].piece].part == Part::Heading;
            let new = lost > 1 || by_lines && lost > 0;
            if new && gone >= PASSAGE && gone * 2 > all
                || heading && !placed && letters >= least.0 && all >= least.1
            {
                out.push(start..end);
            }
            start = end;
        }
        out
    }
}

/// A passage of the model that the pages do not have, or have only once while
/// the model has it twice.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Extra {
    text: String,
    /// Letters of the model.
    letters: Range<usize>,
    repeated: bool,
}

/// A passage in the model that nobody asked for has at least so many words.
const EXTRA: usize = 6;

fn extras(
    printed: &Printed,
    lines: &[model::Line],
    other: &Text,
    compared: &Compared,
) -> Vec<Extra> {
    let mut out: Vec<Extra> = Vec::new();
    // Heads and feet of pages, too.
    let page = printed.text(|_| true);
    let known: HashSet<&[char]> = page
        .words
        .iter()
        .map(|w| &page.letters[w.at.clone()])
        .collect();
    let free = |i: usize| {
        let at = &other.words[i].at;
        !compared.used[at.clone()].contains(&true)
    };
    let mut at = 0;
    while at < other.words.len() {
        let line = other.words[at].piece;
        if lines[line].soft || !free(at) || other.words[at].at.is_empty() {
            at += 1;
            continue;
        }
        let same = |i: &usize| *i < other.words.len() && other.words[*i].piece == line && free(*i);
        let end = (at..).take_while(same).last().map_or(at + 1, |i| i + 1);
        let shown: Vec<&str> = other.words[at..end]
            .iter()
            .map(|w| w.shown.as_str())
            .collect();
        let text = shown.join(" ");
        let part = &other.letters[other.words[at].at.start..other.words[end - 1].at.end];
        // What is told in a comment may have been taken for it.
        let told = |(i, l): (usize, &model::Line)| {
            l.soft && {
                let from = other.words.partition_point(|w| w.piece < i);
                let to = other.words.partition_point(|w| w.piece <= i);
                to > from && {
                    let all =
                        &other.letters[other.words[from].at.start..other.words[to - 1].at.end];
                    all.len() >= part.len() && all.windows(part.len()).any(|w| w == part)
                }
            }
        };
        if weight(&text) >= EXTRA && !lines.iter().enumerate().any(told) {
            let times = |all: &[char]| match part.len() <= all.len() {
                true => all.windows(part.len()).filter(|w| *w == part).count(),
                false => 0,
            };
            // With the formulas and references, or without them.
            let whole = times(&page.letters);
            if whole > 0 && whole >= times(&other.letters) {
                at = end;
                continue;
            }
            let repeated = whole > 0 || times(&compared.text.letters) > 0;
            let new = |w: &&compare::Word| !known.contains(&other.letters[w.at.clone()]);
            let new = other.words[at..end].iter().filter(new).count();
            // In between, it is on the page in another form.
            if repeated || new * 2 > end - at {
                out.push(Extra {
                    text,
                    letters: other.words[at].at.start..other.words[end - 1].at.end,
                    repeated,
                });
            }
        }
        at = end;
    }
    out
}

/// Notes that Typst has not printed and the LaTeX has not either.
pub fn lost_notes(paper: &Paper, tex: &str) -> Vec<String> {
    if paper.printed.swallowed.is_empty() {
        return Vec::new();
    }
    let tex = tex::words(tex);
    let mut there = Text::default();
    there.push(&tex.text, 0, false);
    let is_there = |note: &&String| {
        let mut own = Text::default();
        own.push(note, 0, false);
        let own = &own.letters;
        own.is_empty()
            || there
                .letters
                .windows(own.len())
                .any(|w| w == own.as_slice())
    };
    let notes = paper.printed.swallowed.iter();
    notes.filter(|n| !is_there(n)).cloned().collect()
}

/// The first line of the LaTeX that has a name which the pages do not print.
pub fn line_with(paper: &Paper, tex: &str, name: &str) -> Option<String> {
    let letters = |text: &str| -> String {
        let text = crate::lower::front::text::fold(text);
        text.chars().filter(|c| c.is_alphanumeric()).collect()
    };
    let part = letters(name);
    // A single short word may be a part of any other.
    if part.chars().count() < 6 || !name.trim().contains(' ') {
        return None;
    }
    if letters(&paper.printed.words()).contains(&part) {
        return None;
    }
    let line = tex.lines().find(|line| letters(line).contains(&part))?;
    let words: Vec<&str> = line.split_whitespace().collect();
    let more = if words.len() > 12 { " …" } else { "" };
    Some(format!("{}{more}", words[..words.len().min(12)].join(" ")))
}

/// What the heads, feet and backgrounds of the pages say and the LaTeX does not.
pub fn lost_edges(paper: &Paper, tex: &str) -> Vec<String> {
    // Around the number of a page, and behind the first author's name.
    const SMALL: &[&str] = &[
        "page", "pages", "of", "seite", "von", "sur", "página", "pagina", "et", "al",
    ];
    let all = tex::words(tex);
    let mut there = Text::default();
    there.push(&format!("{} {}", all.text, all.aside), 0, false);
    let known: HashSet<&[char]> = there
        .words
        .iter()
        .map(|w| &there.letters[w.at.clone()])
        .collect();
    let text = paper.printed.text(|p| p.part == Part::Edge);
    let place = |word: &compare::Word| {
        let piece = &paper.printed.pieces[word.piece];
        (piece.page, piece.unit)
    };
    let mut out: Vec<String> = Vec::new();
    let mut met: HashSet<Vec<char>> = HashSet::new();
    for line in text.words.chunk_by(|a, b| place(a) == place(b)) {
        let letters = line.iter().flat_map(|w| &text.letters[w.at.clone()]);
        // The same line with another number is on every page.
        let letters: Vec<char> = letters.copied().filter(|c| !c.is_numeric()).collect();
        let lost = line.iter().any(|word| {
            let shown = word.shown.to_lowercase();
            let bare = shown.trim_matches(|c: char| !c.is_alphanumeric());
            weight(&shown) > 0
                && !SMALL.contains(&bare)
                && !known.contains(&text.letters[word.at.clone()])
        });
        if lost && met.insert(letters) {
            let words: Vec<&str> = line.iter().map(|w| w.shown.as_str()).collect();
            out.push(words.join(" "));
        }
    }
    out
}

/// E-mail addresses of the pages that are at most in a comment of the LaTeX.
pub fn lost_mails(paper: &Paper, tex: &str) -> Vec<String> {
    if paper.front.anonymous {
        return Vec::new();
    }
    let live: String = tex
        .lines()
        .filter(|l| !l.trim_start().starts_with('%'))
        .chain(paper.bib.iter().map(|b| b.text.as_str()))
        .collect::<Vec<_>>()
        .join("\n")
        .replace("\\allowbreak{}", "")
        .replace("\\allowbreak ", "")
        .replace("\\_", "_")
        .to_lowercase();
    let mut out: Vec<String> = Vec::new();
    for word in paper.printed.text(|p| p.part.is_text()).words {
        for part in word.shown.split([',', ';', '(', ')', '<', '>', ':']) {
            let mail = part.trim_matches(|c: char| !c.is_alphanumeric());
            let Some((name, host)) = mail.split_once('@') else {
                continue;
            };
            let plain = |s: &str| {
                let sign = |c: char| c.is_ascii_alphanumeric() || "._-+".contains(c);
                !s.is_empty() && s.chars().all(sign)
            };
            let is_mail = plain(name) && plain(host) && host.contains('.');
            // `{ann,bob}@example.org` may have been written out.
            let there = live.contains(&mail.to_lowercase());
            let shown = mail.to_string();
            if is_mail && !part.starts_with(['{', '}']) && !there && !out.contains(&shown) {
                out.push(shown);
            }
        }
    }
    out
}

/// Few words in the middle of a paragraph that have been found far from their
/// neighbours: those of another sentence.
fn strays(text: &Text, states: &[State], unit: impl Fn(usize) -> Option<usize>) -> Vec<bool> {
    const FEW: usize = 4;
    const NEAR: usize = 200;
    // Runs of words that stand together in both texts: words, places.
    let mut runs: Vec<(Range<usize>, Range<usize>)> = Vec::new();
    for (i, state) in states.iter().enumerate() {
        let State::At(place) = *state else { continue };
        let end = place + text.words[i].at.len();
        match runs.last_mut() {
            Some((words, places)) if places.end.abs_diff(place) <= 4 => {
                words.end = i + 1;
                places.end = end;
            }
            _ => runs.push((i..i + 1, place..end)),
        }
    }
    let mut out = vec![false; states.len()];
    let long = |r: &(Range<usize>, Range<usize>)| r.0.len() > FEW;
    for (n, (words, places)) in runs.iter().enumerate() {
        if words.len() > FEW {
            continue;
        }
        // Headings and cells may stand anywhere.
        let own = unit(words.start);
        let mut around = (0..words.start).rev().take_while(|i| unit(*i) == own);
        let first = around.by_ref().last().unwrap_or(words.start);
        let end = (words.end..states.len()).find(|i| unit(*i) != own);
        let end = end.unwrap_or(states.len());
        let (mut there, mut gone) = (0, 0);
        for i in first..end {
            match states[i] {
                State::At(_) | State::Found => there += text.words[i].at.len(),
                _ => gone += text.words[i].at.len(),
            }
        }
        let inside = |r: &&(Range<usize>, Range<usize>)| first <= r.0.start && r.0.end <= end;
        if gone <= there && !runs.iter().filter(inside).any(long) {
            continue;
        }
        let before = runs[..n].iter().rev().find(|r| long(r));
        let after = runs[n + 1..].iter().find(|r| long(r));
        let near = |from: usize, to: usize| (from.saturating_sub(4)..from + NEAR).contains(&to);
        let fits = before.is_some_and(|b| near(b.1.end, places.start))
            || after.is_some_and(|a| near(places.end, a.1.start));
        if !fits && before.or(after).is_some() {
            out[words.clone()].fill(true);
        }
    }
    out
}

/// Links of the pages whose address is nowhere in the finished LaTeX.
pub fn lost_links(paper: &Paper, tex: &str) -> Vec<(String, String)> {
    if paper.printed.links.is_empty() {
        return Vec::new();
    }
    let bare = |text: &str| -> String {
        let text = text
            .replace("\\textasciitilde", "")
            .replace("\\allowbreak", "");
        text.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    };
    let mut all = bare(tex);
    for text in paper.bib.iter().map(|b| &b.text).chain(&paper.warnings) {
        all.push('\n');
        all.push_str(&bare(text));
    }
    let is_there = |url: &str| {
        let place = url.split_once(':').map_or(url, |(_, rest)| rest);
        let place = place.trim_start_matches('/').trim_start_matches("www.");
        // Classes want the identifier alone.
        let place = ["orcid.org/", "doi.org/", "dx.doi.org/", "arxiv.org/abs/"]
            .iter()
            .find_map(|host| place.strip_prefix(host))
            .unwrap_or(place);
        let place = place.split('?').next().unwrap_or(place);
        // An ORCID or arXiv number says it all.
        let last = place.trim_end_matches('/').rsplit('/').next();
        let last = last.filter(|l| l.chars().filter(char::is_ascii_digit).count() >= 8);
        let place = bare(last.unwrap_or(place));
        place.is_empty() || all.contains(&place)
    };
    let mut lost = paper.printed.links.clone();
    lost.retain(|(_, url)| !is_there(url));
    lost
}

/// What the paper's pages print and the finished LaTeX lacks, comments
/// included.
pub fn missing(paper: &Paper, tex: &str) -> Vec<Lost> {
    if paper.printed.pieces.is_empty() {
        return Vec::new();
    }
    // The author's own running title is printed over the pages.
    let told = |l: &&String| {
        let own = crate::lower::front::words::running(l);
        own.is_some_and(|t| {
            [format!("{{{t}}}"), format!("[{t}]")]
                .iter()
                .any(|t| tex.contains(t))
        })
    };
    // Nor ACM's texts on rights and on how to cite, which its class prints.
    let acm = tex.contains("{acmart}");
    let rights = |l: &&String| {
        use crate::lower::front::words;
        acm && (words::is_acm_text(l) || words::is_citation(l))
    };
    let asides = paper.front.asides.iter();
    let heads: Vec<&String> = asides.filter(|l| told(l) || rights(l)).collect();
    // What only the file's data say is not printed.
    let tex = tex::words(&repeats::without_heads(tex));
    let mut other = Text::default();
    for head in heads {
        other.push(head, 0, false);
    }
    // `A. Bee is with North College.`, which only some classes say in words.
    for line in &paper.front.page {
        if crate::lower::front::says_where(&paper.front, line) {
            other.push(line, 0, false);
        }
    }
    // The title once more, over the text on a later page
    let part = crate::lower::front::text::plain;
    let titles = [&paper.front.title, &paper.front.subtitle].map(|t| part(t));
    other.push(&titles.join(" "), 0, false);
    other.push(&tex.text, 0, false);
    other.push(&tex.aside, 0, false);
    // Numbers, statements' names and what is drawn: no words of the author's in
    // the LaTeX, but in what it prints.
    for line in model::lines(paper) {
        if line.soft && line.place == model::Where::Body {
            other.push(&line.text, 0, false);
        }
    }
    for file in &paper.bib {
        other.push(&file.text, 0, false);
    }
    for warning in &paper.warnings {
        other.push(warning, 0, false);
    }
    // In the words of the class.
    if tex.text.contains("Equal contribution") {
        other.push("Both authors contributed equally.", 0, false);
    }
    let mut lost = paper.printed.lost(&paper.printed.compare(&other), false);
    // Classes tear the lines about the authors apart; whether each word of them
    // is there has been looked at while writing the title page.
    let front = &paper.front;
    let labels = front
        .page
        .iter()
        .filter(|l| l.split_whitespace().count() <= 3);
    let mut known: HashSet<String> = labels.flat_map(|l| words_of(l)).collect();
    let labels = front.page.iter().filter_map(|l| l.split_once(':'));
    let labels = labels.filter(|(l, _)| l.split_whitespace().count() <= 3);
    known.extend(labels.flat_map(|(l, _)| words_of(l)));
    for author in &front.authors {
        known.extend(words_of(&author.name));
        known.extend(author.email.iter().flat_map(|m| words_of(m)));
        known.extend(
            author
                .note
                .iter()
                .flat_map(|n| words_of(&crate::lower::front::text::plain(n))),
        );
    }
    for a in &front.affiliations {
        let rest = [
            &a.department,
            &a.address,
            &a.city,
            &a.region,
            &a.postcode,
            &a.country,
        ];
        known.extend(words_of(&a.institution));
        known.extend(rest.into_iter().flatten().flat_map(|p| words_of(p)));
    }
    let there = words_of(&format!("{} {}", tex.text, tex.aside));
    // `Affiliations: AB: North College` tells where Ann Bee works; her address
    // stands under her name now.
    let signs: HashSet<String> = front.signs.iter().flat_map(|s| words_of(s)).collect();
    lost.retain(|l| {
        let words = words_of(&l.text);
        let first = l.text.split(|c: char| !c.is_alphanumeric()).next();
        // Numbers of notes, and an `of the` that has nothing to join any more.
        let small = |w: &str| w.chars().count() <= 2;
        let torn = |w: &String| {
            // `2University`
            let w = w.trim_start_matches(|c: char| c.is_ascii_digit());
            // `Engineer-ing`
            let half = first == Some(w) && known.iter().any(|k| k.ends_with(w));
            // `Authors' Contact Information: …`, all of it under the names now
            let heads = ["contact", "information", "addresses"];
            MADE.contains(&w)
                || heads.contains(&w)
                || signs.contains(w)
                || small(w)
                || half
                || known.contains(w) && there.contains(w)
        };
        l.page > 1 || words.len() > TORN || !words.iter().all(torn)
    });
    lost
}

fn words_of(text: &str) -> HashSet<String> {
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words = words.filter(|w| !w.is_empty()).map(str::to_lowercase);
    words.collect()
}
