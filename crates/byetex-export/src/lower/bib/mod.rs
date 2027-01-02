//! Bibliographies: whatever Typst reads becomes BibTeX that every style takes.

mod biblatex;
mod list;
pub use list::is_reference_word;
mod value;
mod yaml;

use std::collections::{HashMap, HashSet};

use typst::diag::SourceResult;
use typst::foundations::{Bytes, Packed, Smart, StyleChain};
use typst::introspection::SplitLocator;
use typst::loading::DataSource;
use typst::model::BibliographyElem;
use typst::World;
use unicode_normalization::char::is_combining_mark;

use super::front::text;
use super::Ctx;
use crate::ir::{self, Block, Inline};

/// Collects the bibliography's files as they are; [`finish`] converts them.
pub fn bibliography(
    ctx: &mut Ctx,
    elem: &Packed<BibliographyElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Vec<Block>> {
    for source in &elem.sources.source.0 {
        let (name, data) = match source {
            DataSource::Path(path) => {
                let name = super::file_name(path).unwrap_or_else(|| "refs.bib".into());
                let data: Option<Bytes> = path
                    .resolve_if_some(elem.span().id())
                    .ok()
                    .and_then(|p| ctx.engine.world.file(p.intern()).ok());
                (name, data)
            }
            DataSource::Bytes(bytes) => ("refs".to_string(), Some(bytes.clone())),
        };
        let Some(data) = data else {
            ctx.warn(format!("Could not read the bibliography file {name}."));
            continue;
        };
        let text = String::from_utf8_lossy(&data).into_owned();
        let file = ir::BibFile { name, text };
        // Several bibliographies, or one that is looked at twice.
        if !ctx.bib.contains(&file) {
            ctx.bib.push(file);
        }
    }
    let title = match elem.title.get_ref(styles) {
        Smart::Custom(Some(title)) => Some(ctx.plain_inlines(title, locator, styles)?),
        _ => None,
    };
    // `title: ""`
    let title = title.filter(|t| !t.is_empty());
    let mut out = Vec::new();
    if elem.full.get(styles) {
        out.push(Block::Par(vec![Inline::Cite(ir::Cite {
            items: vec![ir::CiteItem {
                key: "*".into(),
                supplement: None,
                shown: Vec::new(),
            }],
            form: ir::CiteForm::Hidden,
        })]));
    }
    out.push(Block::Bibliography { title });
    Ok(out)
}

/// One work, with its fields as LaTeX.
#[derive(Debug, Clone, Default)]
struct Entry {
    kind: String,
    key: String,
    fields: Vec<(String, String)>,
}

impl Entry {
    fn get(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Sets a field that is not there yet.
    fn offer(&mut self, name: &str, value: impl Into<String>) {
        let value = value.into();
        if !value.trim().is_empty() && !self.has(name) {
            self.fields.push((name.to_string(), value));
        }
    }

    fn take(&mut self, name: &str) -> Option<String> {
        let at = self.fields.iter().position(|(n, _)| n == name)?;
        Some(self.fields.remove(at).1)
    }

    fn print(&self) -> String {
        let mut out = format!("@{}{{{},\n", self.kind, self.key);
        for (name, value) in &self.fields {
            // BibTeX knows the months by these names.
            if name == "month" && MONTHS.contains(&value.as_str()) {
                out.push_str(&format!("  month = {value},\n"));
            } else if ["author", "editor"].contains(&name.as_str()) {
                out.push_str(&format!("  {name} = {{{}}},\n", initials(value)));
            } else {
                out.push_str(&format!("  {name} = {{{value}}},\n"));
            }
        }
        if self.kind == "article" && !self.has("journal") {
            // REVTeX's style stops where the field is missing.
            out.push_str("  journal = {},\n");
        }
        out.push_str("}\n");
        out
    }
}

/// BibTeX shortens a name to its first byte. In front of letters that take
/// several bytes, `\relax` makes it take the whole group.
fn initials(names: &str) -> String {
    let mut out = String::with_capacity(names.len());
    let mut before = ' ';
    let mut depth = 0i32;
    let mut rest = names.chars().peekable();
    while let Some(c) = rest.next() {
        depth += i32::from(c == '{') - i32::from(c == '}');
        // Words and letters that are drawn become groups of their own later.
        let marked = rest.peek().is_some_and(|c| is_combining_mark(*c));
        let drawn = crate::rtl::is_rtl(c) || crate::rtl::is_shaped(c) || marked;
        let inside = before.is_alphanumeric() || is_combining_mark(before);
        let first = c.is_alphabetic() && !inside && !drawn;
        if depth == 0 && !c.is_ascii() && first {
            out.push_str(&format!("{{\\relax {c}}}"));
        } else if depth == 0 && matches!(c, '[' | ']') {
            // Labels with names stand in brackets.
            out.push_str(&format!("{{{c}}}"));
        } else {
            out.push(c);
        }
        before = c;
    }
    out
}

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// The month that a number or a name stands for.
fn month(text: &str) -> Option<&'static str> {
    let text = text.trim().to_lowercase();
    if let Ok(n) = text.parse::<usize>() {
        return MONTHS.get(n.checked_sub(1)?).copied();
    }
    let start: String = text.chars().take(3).collect();
    let full = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
        "sept",
    ];
    let whole = text.trim_end_matches('.');
    (whole.len() == 3 || full.contains(&whole))
        .then(|| MONTHS.iter().find(|m| **m == start).copied())
        .flatten()
}

/// `2` → `2nd`: styles add `edition` or `ed.` behind it.
fn edition(text: &str) -> String {
    let text = text.trim();
    let Ok(n) = text.parse::<u32>() else {
        return text.to_string();
    };
    let ending = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{ending}")
}

/// `318-345` → `318--345`.
fn pages(text: &str) -> String {
    let ends: Vec<&str> = text.split(['-', '–']).map(str::trim).collect();
    match ends[..] {
        [from, to]
            if from.ends_with(|c: char| c.is_ascii_alphanumeric())
                && to.contains(|c: char| c.is_ascii_digit()) =>
        {
            format!("{from}--{to}")
        }
        _ => text.to_string(),
    }
}

/// Turns the collected files into BibTeX, names the keys so that BibTeX takes
/// them, and recognises reference lists that were typed by hand.
pub fn finish(paper: &mut ir::Paper) {
    list::references(paper);
    everywhere(paper, &mut list::join_cites);

    let lang = paper.lang.clone();
    let mut names: HashMap<String, String> = HashMap::new();
    let mut keys: HashSet<String> = HashSet::new();
    let mut files: HashSet<String> = HashSet::new();
    let mut warnings = Vec::new();
    for file in &mut paper.bib {
        let parsed = read(file);
        file.name = file_name(&file.name, &mut files);
        let (preamble, entries) = match parsed {
            Some(parsed) => parsed,
            None => {
                warnings.push(format!(
                    "{} could not be converted to BibTeX and is shipped as it is.",
                    file.name
                ));
                continue;
            }
        };
        let mut out = String::new();
        if !preamble.is_empty() {
            out.push_str(&format!("@preamble{{{preamble}}}\n\n"));
        }
        let mut first = true;
        for mut entry in entries {
            // BibTeX stops at a key that it has seen; Typst keeps the first.
            if names.contains_key(&entry.key) {
                continue;
            }
            let key = safe_key(&entry.key, &mut keys);
            names.insert(std::mem::replace(&mut entry.key, key.clone()), key);
            translated(&mut entry, &lang);
            if !std::mem::take(&mut first) {
                out.push('\n');
            }
            out.push_str(&entry.print());
        }
        file.text = out;
    }
    for block in &mut paper.body {
        if let Block::References(items) = block {
            for item in items {
                let key = safe_key(&item.key, &mut keys);
                names.insert(std::mem::replace(&mut item.key, key.clone()), key);
            }
        }
    }
    names.retain(|old, new| old != new);
    if !names.is_empty() {
        rename(paper, &names);
    }
    // LaTeX has one list per paper.
    let is_list = |b: &Block| matches!(b, Block::Bibliography { .. });
    let count = paper.body.iter().filter(|b| is_list(b)).count();
    if count > 1 {
        warnings.push("The paper has several bibliographies; they are joined into one.".into());
        let mut left = count;
        for block in &mut paper.body {
            if let Block::Bibliography { title } = block {
                // That of one chapter does not fit all.
                *title = None;
            }
        }
        paper.body.retain(|b| {
            left -= usize::from(is_list(b));
            !is_list(b) || left == 0
        });
    }
    paper.warnings.extend(warnings);
}

/// Says in a note who translated the work: BibTeX's styles know no such role.
fn translated(entry: &mut Entry, lang: &str) {
    let Some(names) = entry.take("translator") else {
        return;
    };
    let names: Vec<String> = names
        .split(" and ")
        .map(|name| match name.split_once(", ") {
            Some((last, first)) if !name.starts_with('{') => format!("{first} {last}"),
            _ => name.to_string(),
        })
        .collect();
    let (by, and) = match lang {
        "de" => ("Übersetzt von", "und"),
        "fr" => ("Traduit par", "et"),
        "es" => ("Traducido por", "y"),
        "it" => ("Traduzione di", "e"),
        "pt" => ("Tradução de", "e"),
        "ru" => ("Перевод:", "и"),
        _ => ("Translated by", "and"),
    };
    let names = match names.split_last() {
        Some((last, before)) if !before.is_empty() => {
            format!("{} {and} {last}", before.join(", "))
        }
        _ => names.concat(),
    };
    let note = match entry.take("note") {
        Some(old) => format!("{}. {by} {names}", old.trim_end_matches('.')),
        None => format!("{by} {names}"),
    };
    entry.offer("note", note);
}

/// Reads a file the way Typst does: by its ending, else by what it looks like.
fn read(file: &ir::BibFile) -> Option<(String, Vec<Entry>)> {
    let ending = file.name.rsplit_once('.').map(|(_, e)| e.to_lowercase());
    let from_yaml = || yaml::read(&file.text).map(|e| (String::new(), e));
    match ending.as_deref() {
        Some("yml" | "yaml") => from_yaml(),
        Some("bib") => biblatex::read(&file.text),
        _ => from_yaml().or_else(|| biblatex::read(&file.text)),
    }
}

/// `\bibliography` takes neither blanks nor commas in a name.
fn file_name(name: &str, taken: &mut HashSet<String>) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let stem = ascii(stem, "-_.+");
    let stem = if stem.is_empty() { "refs".into() } else { stem };
    format!("{}.bib", unique(&stem, taken))
}

fn safe_key(key: &str, taken: &mut HashSet<String>) -> String {
    let safe = ascii(key, "-_.:+/*!;<>@");
    unique(if safe.is_empty() { "ref" } else { &safe }, taken)
}

/// Letters lose their accents; everything not in `keep` becomes a hyphen.
fn ascii(text: &str, keep: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let mut out = String::new();
    for c in text.nfkd() {
        match c {
            'ß' => out.push_str("ss"),
            'ø' => out.push('o'),
            'Ø' => out.push('O'),
            'ł' => out.push('l'),
            'Ł' => out.push('L'),
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            c if c.is_ascii_alphanumeric() || keep.contains(c) => out.push(c),
            c if is_combining_mark(c) => {}
            _ if out.ends_with('-') => {}
            _ => out.push('-'),
        }
    }
    out.trim_matches('-').to_string()
}

/// BibTeX does not tell `Knuth84` from `knuth84`.
fn unique(name: &str, taken: &mut HashSet<String>) -> String {
    let mut out = name.to_string();
    let mut n = 2;
    while !taken.insert(out.to_lowercase()) {
        out = format!("{name}-{n}");
        n += 1;
    }
    out
}

/// Everywhere in the paper that text can stand.
pub(super) fn everywhere(paper: &mut ir::Paper, f: &mut dyn FnMut(&mut ir::Inlines)) {
    let front = &mut paper.front;
    for line in [
        &mut front.title,
        &mut front.subtitle,
        &mut front.translated,
        &mut front.date,
    ] {
        text::visit_inlines(line, f);
    }
    for author in &mut front.authors {
        if let Some(note) = &mut author.note {
            text::visit_inlines(note, f);
        }
    }
    for line in front
        .keywords
        .iter_mut()
        .chain(&mut front.thanks)
        .chain(&mut front.unplaced)
    {
        text::visit_inlines(line, f);
    }
    text::visit(&mut front.abstract_, f);
    text::visit(&mut paper.body, f);
}

fn rename(paper: &mut ir::Paper, names: &HashMap<String, String>) {
    everywhere(paper, &mut |body| {
        for inline in body {
            if let Inline::Cite(cite) = inline {
                for item in &mut cite.items {
                    if let Some(new) = names.get(&item.key) {
                        item.key.clone_from(new);
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn brackets_in_names() {
        assert_eq!(
            super::initials("Data Group [EU] and {A [b]}"),
            "Data Group {[}EU{]} and {A [b]}"
        );
    }
}
