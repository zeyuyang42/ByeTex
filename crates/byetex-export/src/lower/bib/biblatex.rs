//! BibLaTeX, and BibTeX as people write it → BibTeX.

use std::collections::HashMap;

use biblatex::{Field, RawBibliography, RawChunk};

use super::{edition, month, pages, value, Entry};

/// Reads a `.bib` file: its preamble and its entries.
pub fn read(text: &str) -> Option<(String, Vec<Entry>)> {
    let raw = RawBibliography::parse(text).ok()?;
    let strings: HashMap<String, &Field> = raw
        .abbreviations
        .iter()
        .map(|p| (p.key.v.to_lowercase(), &p.value.v))
        .collect();
    let mut entries: Vec<Entry> = raw
        .entries
        .iter()
        .map(|e| {
            let mut entry = Entry {
                kind: e.v.kind.v.to_lowercase(),
                key: e.v.key.v.to_string(),
                fields: Vec::new(),
            };
            for pair in &e.v.fields {
                let name = pair.key.v.to_lowercase();
                let value = join(&pair.value.v, &strings, 0);
                // The last one counts, as in Typst.
                entry.take(&name);
                entry.offer(&name, value.trim());
            }
            entry
        })
        .collect();
    // Data that an entry takes from another one.
    let all: HashMap<String, Entry> = entries.iter().map(|e| (e.key.clone(), e.clone())).collect();
    for entry in &mut entries {
        inherit(entry, &all, 0);
    }
    entries.retain(|e| e.kind != "xdata");
    entries.iter_mut().for_each(settle);
    Some((raw.preamble.trim().to_string(), entries))
}

/// `"May # 1994"`: puts a value's pieces together.
fn join(field: &Field, strings: &HashMap<String, &Field>, depth: usize) -> String {
    let mut out = String::new();
    for chunk in field {
        match chunk.v {
            RawChunk::Normal(text) => out.push_str(text),
            RawChunk::Abbreviation(name) => match strings.get(&name.to_lowercase()) {
                Some(value) if depth < 8 => out.push_str(&join(value, strings, depth + 1)),
                _ => out.push_str(name),
            },
        }
    }
    out
}

/// BibTeX's own `crossref` needs an order of entries and repeats the parent.
fn inherit(entry: &mut Entry, all: &HashMap<String, Entry>, depth: usize) {
    if depth > 8 {
        return;
    }
    let mut sources: Vec<String> = Vec::new();
    if let Some(keys) = entry.take("xdata") {
        sources.extend(keys.split(',').map(|k| k.trim().to_string()));
    }
    sources.extend(entry.take("crossref"));
    for key in sources {
        let Some(mut parent) = all.get(key.trim()).cloned() else {
            continue;
        };
        inherit(&mut parent, all, depth + 1);
        let same = parent.kind == "xdata" || parent.kind == entry.kind;
        for (name, value) in parent.fields {
            let name = match name.as_str() {
                _ if same => name.as_str(),
                "title" | "subtitle" | "titleaddon" if parent.kind == "periodical" => {
                    if name == "title" {
                        "journaltitle"
                    } else {
                        continue;
                    }
                }
                "title" => "booktitle",
                "subtitle" => "booksubtitle",
                // These are about the parent alone.
                "titleaddon" | "author" | "shorttitle" | "sortkey" | "label" | "pages"
                | "pagetotal" | "doi" | "url" | "urldate" | "note" | "abstract" | "keywords"
                | "file" | "ids" => continue,
                other => other,
            };
            if name == "booktitle" && entry.has("booktitle") {
                continue;
            }
            entry.offer(name, value);
        }
    }
}

/// What only a reference manager wants to know.
const PRIVATE: &[&str] = &[
    "file",
    // Physics styles hand it to babel, and it is nowhere printed in Typst.
    "language",
    "langid",
    "langidopts",
    "options",
    "ids",
    "timestamp",
    "owner",
    "date-added",
    "date-modified",
    "creationdate",
    "modificationdate",
    "groups",
    "sortkey",
    "presort",
    "sortname",
    "sorttitle",
    "sortyear",
    "shorthand",
    "hyphenation",
    "related",
    "relatedtype",
    "relatedstring",
    "entryset",
    "gender",
    "execute",
    "crossref",
    "xref",
    "bdsk-file-1",
];

fn settle(entry: &mut Entry) {
    entry.fields.retain(|(name, _)| {
        !PRIVATE.contains(&name.as_str())
            && !name.starts_with("bdsk-")
            && !name.starts_with("mendeley")
            && !name.starts_with("citeulike")
            && !name.starts_with("jabref")
    });

    let had_type = entry.kind.clone();
    let kind = match had_type.as_str() {
        "article" | "book" | "booklet" | "inbook" | "incollection" | "inproceedings" | "manual"
        | "mastersthesis" | "misc" | "phdthesis" | "proceedings" | "techreport" | "unpublished" => {
            had_type.as_str()
        }
        "conference" => "inproceedings",
        "mvbook" | "collection" | "mvcollection" | "reference" | "mvreference" => "book",
        "mvproceedings" => "proceedings",
        "bookinbook" | "suppbook" | "suppcollection" | "inreference" => "incollection",
        "suppperiodical" | "review" => "article",
        "report" => "techreport",
        "thesis" => {
            let degree = entry.get("type").unwrap_or_default().to_lowercase();
            if ["master", "ma", "msc", "bathesis", "bachelor", "diplom"]
                .iter()
                .any(|w| degree.starts_with(w))
            {
                "mastersthesis"
            } else {
                "phdthesis"
            }
        }
        "periodical" => "proceedings",
        _ => "misc",
    };
    entry.kind = kind.to_string();

    clean(entry);
    names(entry);
    dates(entry, &had_type);
    pieces(entry, &had_type);
    if let Some(title) = entry.fields.iter_mut().find(|(n, _)| n == "title") {
        title.1 = value::protect(&title.1);
    }
    order(entry);
}

/// Makes every value safe on its own.
fn clean(entry: &mut Entry) {
    for (name, text) in &mut entry.fields {
        *text = match name.as_str() {
            "url" => value::url(text),
            "doi" => doi(text),
            "eprint" => value::url(text),
            "author" | "editor" | "translator" | "editora" | "bookauthor" | "month" | "date"
            | "year" => std::mem::take(text),
            _ => value::latex(text),
        };
    }
    entry.fields.retain(|(_, v)| !v.trim().is_empty());
}

fn names(entry: &mut Entry) {
    for (name, text) in &mut entry.fields {
        if matches!(
            name.as_str(),
            "author" | "editor" | "translator" | "editora" | "bookauthor"
        ) {
            let all: Vec<String> = split_names(text)
                .iter()
                .map(|n| person(n))
                .filter(|n| !n.is_empty())
                .collect();
            *text = all.join(" and ");
        }
    }
}

/// Splits at `and` outside braces.
fn split_names(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut depth = 0usize;
    for word in text.split_whitespace() {
        if depth == 0 && word.eq_ignore_ascii_case("and") {
            out.push(String::new());
            continue;
        }
        let mut escaped = false;
        for c in word.chars() {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        let Some(last) = out.last_mut() else { continue };
        if !last.is_empty() {
            last.push(' ');
        }
        last.push_str(word);
    }
    out
}

fn person(name: &str) -> String {
    let name = value::latex(name);
    // BibLaTeX's long form: `family=Beethoven, given=Ludwig, prefix=van`.
    if name.contains("family=") {
        let part = |wanted: &str| {
            name.split(',')
                .filter_map(|p| p.split_once('='))
                .find(|(n, _)| n.trim() == wanted)
                .map(|(_, v)| v.trim().trim_matches('"').to_string())
        };
        let family = match (part("prefix"), part("family")) {
            (Some(p), Some(f)) => format!("{p} {f}"),
            (_, f) => f.unwrap_or_default(),
        };
        return [Some(family), part("suffix"), part("given")]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", ");
    }
    let parts = commas(&name);
    // BibTeX rejects more than two commas: `Roe, A., Doe, J., Poe, B.`
    if parts.len() > 3 {
        let pairs = parts.len().is_multiple_of(2)
            && parts
                .chunks(2)
                .all(|p| p[1].contains('.') || p[1].chars().count() <= 3);
        return if pairs {
            let all: Vec<String> = parts.chunks(2).map(|p| p.join(", ")).collect();
            all.join(" and ")
        } else {
            format!("{{{name}}}")
        };
    }
    name.trim_end_matches(',').to_string()
}

/// Splits at commas outside braces.
fn commas(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut depth = 0i32;
    for c in text.chars() {
        depth += i32::from(c == '{') - i32::from(c == '}');
        match out.last_mut() {
            Some(last) if c != ',' || depth > 0 => last.push(c),
            _ => out.push(String::new()),
        }
    }
    out.iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

fn dates(entry: &mut Entry, had_type: &str) {
    if let Some(text) = entry.take("date") {
        let old = (entry.take("year"), entry.take("month"));
        date(entry, &text);
        entry.offer("year", old.0.unwrap_or_default());
        entry.offer("month", old.1.unwrap_or_default());
    }
    for name in ["year", "month"] {
        if let Some(text) = entry.take(name) {
            let text = match month(&text) {
                Some(month) if name == "month" => month.to_string(),
                _ => value::latex(&text),
            };
            entry.offer(name, text);
        }
    }
    let seen = entry.take("urldate");
    if entry.kind == "misc" || had_type == "online" {
        visited(entry, seen.as_deref());
    }
}

/// Splits an ISO date, a range, or whatever was written instead.
pub fn date(entry: &mut Entry, text: &str) {
    let text = text.trim();
    let unsure = |s: &str| s.trim_end_matches(['~', '?', '%']).trim().to_string();
    let ends: Vec<String> = text.split('/').map(unsure).collect();
    let year = |s: &str| -> Option<String> {
        let (sign, digits) = match s.strip_prefix('-') {
            Some(rest) => ("-", rest),
            None => ("", s),
        };
        let digits = digits.split('-').next()?;
        let plain = digits.len() >= 3 && digits.chars().all(|c| c.is_ascii_digit());
        plain.then(|| format!("{sign}{digits}"))
    };
    let years: Vec<String> = ends.iter().filter_map(|e| year(e)).collect();
    match &years[..] {
        [from, to] if from != to => entry.offer("year", format!("{from}--{to}")),
        [one, ..] => {
            entry.offer("year", one.clone());
            let mut parts = ends[0].trim_start_matches('-').split('-').skip(1);
            if let Some(month) = parts.next().and_then(month) {
                entry.offer("month", month);
                if let Some(day) = parts.next().and_then(|d| d.parse::<u8>().ok()) {
                    entry.offer("day", day.to_string());
                }
            }
        }
        [] => entry.offer("year", value::latex(text)),
    }
}

/// When a web page was looked at.
pub fn visited(entry: &mut Entry, seen: Option<&str>) {
    let Some(seen) = seen.map(str::trim).filter(|s| !s.is_empty()) else {
        return;
    };
    if entry.has("url") && !entry.has("doi") && !entry.has("note") {
        entry.offer("note", format!("Accessed: {}", value::latex(seen)));
    }
}

/// The bare identifier.
pub fn doi(text: &str) -> String {
    let text = value::url(text);
    let bare = [
        "https://doi.org/",
        "http://doi.org/",
        "https://dx.doi.org/",
        "http://dx.doi.org/",
        "doi:",
    ]
    .iter()
    .find_map(|p| {
        text.get(..p.len())
            .filter(|start| start.eq_ignore_ascii_case(p))
            .map(|_| text[p.len()..].to_string())
    });
    bare.unwrap_or(text)
}

/// A preprint number. Styles that know no `eprint` still print the address.
pub fn preprint(entry: &mut Entry, number: &str, archive: &str, class: Option<String>) {
    let number = number.trim();
    let bare = number
        .get(..6)
        .filter(|p| p.eq_ignore_ascii_case("arxiv:"))
        .map_or(number, |_| number[6..].trim());
    let bare = bare.split_whitespace().next().unwrap_or(bare);
    entry.offer("eprint", bare);
    entry.offer("archiveprefix", archive);
    entry.offer("primaryclass", class.unwrap_or_default());
    if archive.eq_ignore_ascii_case("arxiv")
        && !entry.has("doi")
        && !entry.has("journal")
        && !entry.has("booktitle")
    {
        entry.offer("url", format!("https://arxiv.org/abs/{bare}"));
    }
}

/// Appends `extra` to a field, or starts it.
fn append(entry: &mut Entry, name: &str, extra: Option<String>, between: &str) {
    let Some(extra) = extra else { return };
    let value = match entry.take(name) {
        Some(old) => format!("{old}{between}{extra}"),
        None => extra,
    };
    entry.offer(name, value);
}

/// Fields that BibTeX calls by another name or keeps in one piece.
fn pieces(entry: &mut Entry, had_type: &str) {
    for (title, sub) in [
        ("title", "subtitle"),
        ("booktitle", "booksubtitle"),
        ("journaltitle", "journalsubtitle"),
        ("maintitle", "mainsubtitle"),
    ] {
        let sub = entry.take(sub);
        let ends = entry
            .get(title)
            .is_some_and(|t| t.trim_end().ends_with(['?', '!', ':', '.']));
        append(entry, title, sub, if ends { " " } else { ": " });
    }
    for (title, addition) in [("title", "titleaddon"), ("booktitle", "booktitleaddon")] {
        let addition = entry.take(addition);
        append(entry, title, addition, ". ");
    }
    let short = entry.take("shortjournal");
    for (old, new) in [
        ("journaltitle", "journal"),
        ("location", "address"),
        ("eventtitle", "eventtitle"),
        ("annotation", "annote"),
    ] {
        if let Some(value) = entry.take(old) {
            entry.offer(new, value);
        }
    }
    if entry.kind == "article" {
        entry.offer("journal", short.unwrap_or_default());
    }
    if let Some(main) = entry.take("maintitle") {
        // The set that the volume belongs to.
        entry.offer("series", main);
    }
    if let Some(issue) = entry.take("issue") {
        if entry.has("number") {
            // `issue = {Spring}` beside a number.
            if month(&issue).is_none() && !entry.has("month") {
                entry.offer("month", issue);
            }
        } else {
            entry.offer("number", issue);
        }
    }
    if entry.kind == "article" {
        if let Some(eid) = entry.get("eid").map(str::to_string) {
            entry.offer("pages", eid);
        }
    }
    if let Some(range) = entry.take("pages") {
        entry.offer("pages", pages(&range));
    }
    if let Some(text) = entry.take("edition") {
        entry.offer("edition", edition(&text));
    }
    if matches!(entry.kind.as_str(), "inproceedings" | "proceedings") {
        let event = entry.take("eventtitle");
        let place = entry.take("venue");
        let slot = if entry.kind == "proceedings" {
            "title"
        } else {
            "booktitle"
        };
        entry.offer(slot, event.unwrap_or_default());
        entry.offer("address", place.unwrap_or_default());
    }

    match entry.kind.as_str() {
        "phdthesis" | "mastersthesis" => {
            if let Some(house) = entry.take("institution") {
                entry.offer("school", house);
            }
            if let Some(degree) = entry.take("type") {
                let words = match degree.to_lowercase().as_str() {
                    "phdthesis" | "mathesis" | "masterthesis" | "mastersthesis" => String::new(),
                    "bathesis" => "Bachelor's thesis".into(),
                    "candthesis" => "Candidate thesis".into(),
                    _ => degree,
                };
                entry.offer("type", words);
            }
        }
        "techreport" => {
            let house = entry.get("publisher").or(entry.get("organization"));
            let house = house.map(str::to_string);
            entry.offer("institution", house.unwrap_or_default());
            if let Some(what) = entry.take("type") {
                let words = match what.to_lowercase().as_str() {
                    "techreport" => "Technical Report".into(),
                    "resreport" => "Research Report".into(),
                    _ => what,
                };
                entry.offer("type", words);
            }
        }
        "misc" => {
            // No style prints more than `howpublished` here.
            let version = entry.take("version").map(|v| {
                if v.starts_with(|c: char| c.is_ascii_digit()) {
                    format!("Version {v}")
                } else {
                    v
                }
            });
            let mut parts: Vec<String> = Vec::new();
            if had_type == "patent" {
                let what = entry.take("type").filter(|t| !t.starts_with("patent"));
                parts.push(what.unwrap_or_else(|| "Patent".into()));
                parts.extend(entry.take("number"));
            }
            for name in ["publisher", "organization", "institution"] {
                parts.extend(
                    entry
                        .take(name)
                        .filter(|p| Some(p.as_str()) != entry.get("author")),
                );
            }
            parts.extend(version);
            if had_type != "patent" {
                parts.extend(entry.get("journal").map(str::to_string));
            }
            parts.dedup();
            if !entry.has("howpublished") {
                entry.offer("howpublished", parts.join(", "));
            } else if !parts.is_empty() {
                append(entry, "howpublished", Some(parts.join(", ")), ", ");
            }
        }
        _ => {}
    }

    let archive = entry
        .take("eprinttype")
        .or_else(|| entry.take("archiveprefix"));
    let class = entry
        .take("eprintclass")
        .or_else(|| entry.take("primaryclass"));
    if let Some(number) = entry.take("eprint") {
        let digits = number.chars().filter(char::is_ascii_digit).count();
        match archive {
            Some(a) if a.eq_ignore_ascii_case("arxiv") => {
                preprint(entry, &number, "arXiv", class);
            }
            Some(a) => preprint(entry, &number, &a, class),
            // Plain BibTeX files give the number alone.
            None if digits >= 7 && number.contains(['.', '/']) && !number.contains("://") => {
                preprint(entry, &number, "arXiv", class);
            }
            None => entry.offer("eprint", number),
        }
    }
}

/// Author, title and place first, whatever came later at the end.
fn order(entry: &mut Entry) {
    const FIRST: &[&str] = &[
        "author",
        "title",
        "journal",
        "booktitle",
        "editor",
        "series",
        "school",
        "institution",
        "howpublished",
        "publisher",
        "organization",
        "address",
        "edition",
        "volume",
        "number",
        "chapter",
        "pages",
        "year",
        "month",
        "day",
    ];
    entry
        .fields
        .sort_by_key(|(n, _)| FIRST.iter().position(|f| f == n).unwrap_or(FIRST.len()));
}
