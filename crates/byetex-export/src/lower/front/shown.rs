//! What the page prints wins: a name or an address that an author gave to the
//! template or the PDF, but that the page keeps to itself, is kept back here
//! as well. Reviewers of an anonymous paper read our output, too.

use super::layout::Pages;
use super::text::{self, fold, plain, tokens};
use super::{people, words};
use crate::ir::{self, Block, Inline, Inlines};

/// Named by `byetex-core`, which reads a LaTeX title page by the same rule.
pub const ALL_SHOWN: &str = "byetex-shown";

/// What stands for the names when the page has no words of its own.
const NOBODY: &str = "Anonymous Author(s)";

/// Every line of some blocks with its footnotes and links.
fn block_lines(blocks: &[Block]) -> Vec<String> {
    let mut out = Vec::new();
    let mut blocks: Vec<Block> = blocks
        .iter()
        // A reference list names everybody.
        .filter(|b| !matches!(b, Block::References(_) | Block::Bibliography { .. }))
        .cloned()
        .collect();
    text::visit(&mut blocks, &mut |body| {
        out.push(plain(body));
        for inline in body {
            if let Inline::Link { url, .. } = inline {
                out.push(url.clone());
            }
        }
    });
    out
}

/// The lines of the paragraphs that have several.
fn rows(blocks: &[Block]) -> Vec<String> {
    let mut out = Vec::new();
    text::visit(&mut blocks.to_vec(), &mut |body| {
        let lines = text::split(body, &|_| false, true);
        out.extend(lines.iter().map(|l| plain(l)));
    });
    out
}

/// What can be read on the title page.
pub struct Shown<'a> {
    lines: Vec<String>,
    rows: Vec<String>,
    /// The paper's own text, where a name is no author's line.
    body: Vec<String>,
    /// The page says that it hides somebody.
    pub anonymous: bool,
    pages: &'a Pages<'a>,
}

impl<'a> Shown<'a> {
    /// `page` holds the title page and what the template adds below the paper.
    pub fn new(page: &[&[Block]], body: &[Block], pages: &'a Pages<'a>) -> Self {
        let lines: Vec<String> = page.iter().flat_map(|b| block_lines(b)).collect();
        Self {
            anonymous: lines.iter().any(|l| says_anonymous(l)),
            lines,
            rows: page.iter().flat_map(|b| rows(b)).collect(),
            body: block_lines(body),
            pages,
        }
    }

    fn name(&self, name: &str) -> bool {
        // `Bee & Dee` in one line: family names alone
        let family = tokens(name).pop().unwrap_or_default();
        let only = |line: &str| {
            let parts = line
                .split([',', '&', '·', '/'])
                .flat_map(|p| p.split(" and "));
            let parts: Vec<&str> = parts.map(str::trim).filter(|p| !p.is_empty()).collect();
            let one = |p: &&str| !p.contains(' ') && words::is_name(p);
            parts.len() > 1
                && parts.iter().all(one)
                && parts.iter().any(|p| tokens(p) == [family.clone()])
        };
        let there = self.lines.iter().any(|l| has_name(l, name))
            || !self.anonymous && self.rows.iter().any(|l| only(l));
        if there || self.signed(name) {
            return true;
        }
        !self.anonymous
            && !self.body.iter().any(|l| has_name(l, name))
            && self.pages.lines().iter().any(|l| has_name(l, name))
    }

    /// `Ann Bee, North College` on a line of its own below the text
    fn signed(&self, name: &str) -> bool {
        !self.anonymous
            && self.body.iter().any(|line| {
                let line = text::squeeze(line);
                let mut own = line.as_str();
                for by in ["By ", "by ", "Von ", "Par ", "Por ", "Di ", "Door ", "Av "] {
                    own = own.strip_prefix(by).unwrap_or(own);
                }
                let own = words::without_title(own);
                let named = tokens(name).len() > 1
                    && letters(own).starts_with(&letters(name))
                    && tokens(own).starts_with(&tokens(name));
                let rest = own.chars().count().saturating_sub(name.chars().count());
                // `Bee, Ann (2019). The Art of Toast.` is a reference.
                named
                    && tokens(own).len() <= 30
                    && !words::is_sentence(own)
                    && (rest <= 1
                        || words::is_place(own)
                        || own.contains('@')
                        || people::byline(own).is_some())
            })
    }

    /// Whether some other text is there, apart from commas and line breaks.
    fn text(&self, text: &str) -> bool {
        let found = |lines: &[String]| {
            let part = letters(text);
            let whole: String = lines.iter().map(|l| letters(l)).collect();
            if part.is_empty() || whole.contains(&part) {
                return true;
            }
            let words = tokens(&fold(text));
            lines.iter().any(|line| {
                let line = tokens(&fold(line));
                let hits = words.iter().filter(|w| line.contains(w)).count();
                hits * 5 >= words.len() * 4
            })
        };
        found(&self.lines) || !self.anonymous && found(self.pages.lines())
    }

    /// Whether some line fits. In the text below it has to be a short one.
    fn any(&self, fits: &dyn Fn(&str) -> bool) -> bool {
        let short = |l: &&String| l.contains('@') || l.split_whitespace().count() <= 12;
        self.lines.iter().any(|l| fits(l))
            || !self.anonymous && self.pages.lines().iter().filter(short).any(|l| fits(l))
    }

    /// `{ann, bob}@x.org` shows both.
    fn mail(&self, mail: &str) -> bool {
        let found = |lines: &[String]| {
            lines.iter().any(|line| {
                let same = |m: &String| m.eq_ignore_ascii_case(mail);
                words::emails(line).0.iter().any(same)
            })
        };
        self.text(mail) || found(&self.lines) || !self.anonymous && found(self.pages.lines())
    }
}

fn letters(text: &str) -> String {
    fold(text).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Whether a line has a person's name, in full or as `A. Name`.
fn has_name(line: &str, name: &str) -> bool {
    let (whole, part) = (letters(line), letters(name));
    if part.is_empty() {
        return false;
    }
    let split = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    };
    let words = split(name);
    if words.len() > 1 && whole.contains(&part) {
        return true;
    }
    let line = split(line);
    let same = |a: &str, b: &str| fold(a) == fold(b);
    let [first, .., family] = words.as_slice() else {
        // One word: not as a part of another.
        return line.iter().any(|w| same(w, name.trim())) || words.is_empty() && whole == part;
    };
    let capital = |w: &str| w.chars().next().is_some_and(|c| !c.is_lowercase());
    line.iter().enumerate().any(|(at, word)| {
        // `A name` is no `A. Name`.
        let near = at.saturating_sub(4)..(at + 4).min(line.len());
        same(word, family)
            && capital(word) == capital(family)
            && line[near].iter().any(|w| {
                same(w, first)
                    || w.chars().count() == 1 && capital(w) && fold(first).starts_with(&fold(w))
            })
    })
}

/// A line that stands where the names would be.
pub fn says_anonymous(line: &str) -> bool {
    let words = tokens(&fold(line));
    const HIDDEN: &[&str] = &["anonym", "anonim", "blinded", "withheld", "redacted"];
    words.len() <= 14
        && words
            .iter()
            .any(|w| HIDDEN.iter().any(|h| w.starts_with(h)))
        // `Anonymous communication with X` is a title.
        && (words.len() <= 3
            || words.iter().any(|w| {
                ["author", "autor", "auteur", "submi", "review", "paper"]
                    .iter()
                    .any(|a| w.starts_with(a))
            }))
}

/// How much was kept back.
#[derive(Debug, Default)]
pub struct Hidden {
    authors: usize,
    places: usize,
    addresses: usize,
    pub notes: usize,
    pub names: Vec<String>,
}

impl Hidden {
    pub fn any_author(&self) -> bool {
        self.authors > 0
    }

    /// What the user has to know. `anonymous` when no name is left.
    pub fn warning(&self, anonymous: bool) -> Option<String> {
        if anonymous && self.authors > 0 {
            return Some(
                "The page does not print the authors' names, so this paper is exported as \
                 anonymous: names, addresses and e-mails that only the template or `set document` \
                 knows are left out. Picture files are passed on as they are; look into their \
                 metadata yourself."
                    .into(),
            );
        }
        let parts: Vec<String> = [
            (self.authors, "author", "authors"),
            (self.places, "affiliation", "affiliations"),
            (self.addresses, "e-mail or link", "e-mails or links"),
            (self.notes, "note", "notes"),
        ]
        .into_iter()
        .filter(|(count, ..)| *count > 0)
        .map(|(count, one, many)| format!("{count} {}", if count == 1 { one } else { many }))
        .collect();
        (!parts.is_empty()).then(|| {
            format!(
                "The template was given more about the authors than the page prints; left out: {}.",
                parts.join(", ")
            )
        })
    }
}

/// Takes everything about people out of `front` that the page does not print.
pub fn keep_back(front: &mut ir::Front, shown: &Shown, hidden: &mut Hidden) {
    // Thanks to a funder or a colleague tell as much as a name.
    let before = front.thanks.len();
    front.thanks.retain(|t| shown.text(&plain(t)));
    hidden.notes += before - front.thanks.len();
    let before = front.authors.len();
    let kept = |a: &ir::Author| shown.name(&a.name);
    let gone = front.authors.iter().filter(|a| !kept(a));
    hidden.names.extend(gone.map(|a| a.name.clone()));
    front.authors.retain(kept);
    hidden.authors += before - front.authors.len();
    if before > 0 && front.authors.is_empty() {
        front.affiliations.clear();
        front.unplaced.clear();
        return;
    }
    let (writes, equal) = (
        shown.any(&words::says_corresponding),
        shown.any(&words::says_equal),
    );
    for author in &mut front.authors {
        let marked = |l: &str| {
            l.contains(|c| c == '✉' || people::is_symbol_char(c)) && has_name(l, &author.name)
        };
        let writes = writes || shown.any(&marked);
        if author.corresponding && !writes && !author.email.as_ref().is_some_and(|m| shown.mail(m))
        {
            author.corresponding = false;
            hidden.notes += 1;
        }
        if author.equal_contribution && !equal {
            author.equal_contribution = false;
            hidden.notes += 1;
        }
        let mut check = |slot: &mut Option<String>, there: &dyn Fn(&str) -> bool| {
            if slot.as_deref().is_some_and(|v| !there(v)) {
                *slot = None;
                hidden.addresses += 1;
            }
        };
        check(&mut author.email, &|m| shown.mail(m));
        check(&mut author.orcid, &|m| shown.text(m));
        check(&mut author.url, &|m| shown.text(m));
        if author.note.as_ref().is_some_and(|n| !shown.text(&plain(n))) {
            author.note = None;
            hidden.notes += 1;
        }
    }
    let mut map = Vec::new();
    let mut kept = Vec::new();
    for mut place in std::mem::take(&mut front.affiliations) {
        for slot in [
            &mut place.department,
            &mut place.address,
            &mut place.city,
            &mut place.region,
            &mut place.postcode,
            &mut place.country,
        ] {
            if slot.as_deref().is_some_and(|v| !shown.text(v)) {
                *slot = None;
            }
        }
        if !shown.text(&place.institution) {
            place.institution = place.department.take().unwrap_or_default();
        }
        if people::describe(&place).is_empty() || place.institution.is_empty() {
            hidden.places += 1;
            map.push(None);
            continue;
        }
        map.push(Some(kept.len()));
        kept.push(place);
    }
    front.affiliations = kept;
    for author in &mut front.authors {
        let list = author.affiliations.iter();
        author.affiliations = list.filter_map(|&i| *map.get(i)?).collect();
    }
    let before = front.unplaced.len();
    front.unplaced.retain(|line| {
        let line = plain(line);
        shown.mail(line.trim())
    });
    hidden.addresses += before - front.unplaced.len();
}

/// Of two titles in two languages, those that the page prints.
pub fn titles(front: &mut ir::Front, shown: &Shown) {
    let there = |line: &Inlines| !line.is_empty() && shown.text(&text::plain_no_marks(line));
    if front.translated.is_empty() {
        return;
    }
    if !there(&front.translated) {
        front.translated.clear();
    } else if !there(&front.title) {
        front.title = std::mem::take(&mut front.translated);
    }
}

/// Names from the PDF's data that the page prints as well.
pub fn names(all: Vec<String>, shown: &Shown, hidden: &mut Hidden) -> Vec<String> {
    let before = all.len();
    let (kept, gone): (Vec<String>, Vec<String>) = all.into_iter().partition(|n| shown.name(n));
    if hidden.authors == 0 {
        hidden.authors = before - kept.len();
        hidden.names.extend(gone);
    }
    kept
}

/// The one author of a paper that names nobody.
pub fn nobody(line: Option<Inlines>) -> ir::Author {
    let line = line.map(|l| text::squeeze(&plain(&l)));
    ir::Author {
        name: line.unwrap_or_else(|| NOBODY.to_string()),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_in_a_line() {
        for line in [
            "Ann Secret-Name, Bo Two",
            "A. Secret-Name and B. Two",
            "SECRET-NAME, ANN",
            "Ann S. Name",
        ] {
            assert!(has_name(line, "Ann Secret-Name"), "{line}");
        }
        for line in ["Anonymous", "a name", "A name is secret", "Bob Name", ""] {
            assert!(!has_name(line, "Ann Secret-Name"), "{line}");
        }
        assert!(has_name("李雷, 韩梅梅", "李雷"));
        assert!(has_name("José Núñez", "Jose Nunez"));
    }

    #[test]
    fn lines_that_hide_somebody() {
        for line in [
            "Anonymous Author(s)",
            "Anonymous",
            "Autores anónimos",
            "Anonymous submission to CONF, paper 42",
            "Author names withheld for review",
        ] {
            assert!(says_anonymous(line), "{line}");
        }
        for line in ["Anonymous Credentials from Lattice Assumptions", "Ann Bee"] {
            assert!(!says_anonymous(line), "{line}");
        }
    }
}
