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
    /// Letters of the other text that the page has.
    used: Vec<bool>,
}

/// Passages with fewer lost words than this are not told, unless nothing else
/// stands in their line or cell.
const PASSAGE: usize = 3;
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
        if letters >= 2 && !roman && !MADE.contains(&word.as_str()) {
            // Chinese has no spaces between words.
            let signs = word.chars().filter(|c| *c >= '\u{3040}').count();
            out += 1.max(signs / 2);
        }
    }
    out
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
        let states = states.collect();
        Compared {
            text,
            states,
            used: found.model,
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
            let has = |all: &[char]| all.windows(part.len()).any(|w| w == part);
            // With the formulas, or without them.
            let has = |all: &[char]| part.len() <= all.len() && has(all);
            let repeated = has(&page.letters) || has(&compared.text.letters);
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
    let tex = tex::words(tex);
    let mut other = Text::default();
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
    paper.printed.lost(&paper.printed.compare(&other), false)
}
