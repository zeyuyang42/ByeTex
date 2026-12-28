//! Hayagriva's YAML → BibTeX.

use serde_yaml::{Mapping, Value};

use super::{edition, pages, value, Entry};

pub fn read(text: &str) -> Option<Vec<Entry>> {
    let Value::Mapping(library) = serde_yaml::from_str(text).ok()? else {
        return None;
    };
    let entries: Vec<Entry> = library
        .iter()
        .filter_map(|(key, work)| Some(entry(scalar(key)?, work.as_mapping()?)))
        .collect();
    (!entries.is_empty()).then_some(entries)
}

/// A string, or a number or truth value that YAML made of one.
fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Mapping(map) => map
            .get("value")
            .or_else(|| map.get("name"))
            .and_then(scalar),
        _ => None,
    }
}

fn field(map: &Mapping, name: &str) -> Option<String> {
    map.get(name)
        .and_then(scalar)
        .map(|s| value::plain(&s))
        .filter(|s| !s.is_empty())
}

fn parents(map: &Mapping) -> Vec<&Mapping> {
    match map.get("parent") {
        Some(Value::Mapping(parent)) => vec![parent],
        Some(Value::Sequence(all)) => all.iter().filter_map(Value::as_mapping).collect(),
        _ => Vec::new(),
    }
}

fn kind(map: &Mapping) -> String {
    map.get("type")
        .and_then(scalar)
        .unwrap_or_else(|| "misc".into())
        .to_lowercase()
}

fn entry(key: String, work: &Mapping) -> Entry {
    // All levels, from the work itself to what it appeared in.
    let mut levels = vec![work];
    let mut at = 0;
    while at < levels.len() && levels.len() < 16 {
        let more = parents(levels[at]);
        levels.extend(more);
        at += 1;
    }
    let holder = levels.get(1).copied();
    let holder_kind = holder.map(kind).unwrap_or_default();
    let own = kind(work);
    let genre = field(work, "genre").unwrap_or_default();

    let bib_kind = match (own.as_str(), holder_kind.as_str()) {
        ("article" | "chapter" | "entry" | "anthos", "proceedings" | "conference") => {
            "inproceedings"
        }
        (_, "periodical" | "newspaper" | "blog") if own != "web" => "article",
        ("chapter" | "anthos" | "entry" | "article", "book" | "anthology" | "reference") => {
            "incollection"
        }
        ("book" | "anthology", _) => "book",
        ("reference", _) => "manual",
        ("proceedings", _) => "proceedings",
        ("report", _) => "techreport",
        ("thesis", _) if genre.to_lowercase().contains("master") => "mastersthesis",
        ("thesis", _) => "phdthesis",
        ("manuscript", _) => "unpublished",
        _ => "misc",
    };
    let mut out = Entry {
        kind: bib_kind.into(),
        key,
        fields: Vec::new(),
    };
    let anywhere = |name: &str| levels.iter().find_map(|l| field(l, name));

    out.offer("author", people(work.get("author")));
    let editors = levels
        .iter()
        .find_map(|l| l.get("editor").or_else(|| affiliated(l, "editor")));
    if let Some(title) = field(work, "title") {
        out.offer("title", value::protect(&title));
    }
    if let Some(title) = holder.and_then(|h| field(h, "title")) {
        let name = match bib_kind {
            "article" => "journal",
            "inproceedings" | "incollection" => "booktitle",
            "misc" => "howpublished",
            _ => "series",
        };
        out.offer(name, title);
    }
    // A book series around the proceedings.
    if let Some(series) = levels.get(2).and_then(|l| field(l, "title")) {
        out.offer("series", series);
    }
    out.offer("editor", people(editors));
    out.offer(
        "translator",
        people(levels.iter().find_map(|l| affiliated(l, "translator"))),
    );

    let publisher = levels.iter().find_map(|l| l.get("publisher"));
    let publisher_place = publisher
        .and_then(Value::as_mapping)
        .and_then(|p| field(p, "location"));
    let publisher = publisher.and_then(scalar).map(|p| value::plain(&p));
    let organization = anywhere("organization");
    match bib_kind {
        "phdthesis" | "mastersthesis" => {
            out.offer("school", organization.or(publisher).unwrap_or_default());
            if !["phd", "doctoral", "master"]
                .iter()
                .any(|w| genre.to_lowercase().starts_with(w))
            {
                out.offer("type", genre);
            }
        }
        "techreport" => {
            // The style asks for an institution; the author may be one.
            out.offer(
                "institution",
                organization.or(publisher).unwrap_or_default(),
            );
            out.offer("type", genre);
        }
        "misc" => {
            let who: Vec<String> = [
                Some(genre).filter(|g| !g.is_empty()),
                publisher,
                organization,
            ]
            .into_iter()
            .flatten()
            .collect();
            out.offer("howpublished", who.join(", "));
        }
        "article" => {}
        _ => {
            out.offer("publisher", publisher.unwrap_or_default());
            out.offer("organization", organization.unwrap_or_default());
        }
    }
    if bib_kind != "article" {
        out.offer(
            "address",
            publisher_place
                .or_else(|| anywhere("location"))
                .unwrap_or_default(),
        );
    }
    if let Some(e) = anywhere("edition") {
        out.offer("edition", edition(&e));
    }
    out.offer("chapter", field(work, "chapter").unwrap_or_default());
    out.offer("volume", anywhere("volume").unwrap_or_default());
    out.offer("number", anywhere("issue").unwrap_or_default());
    if let Some(range) = anywhere("page-range") {
        out.offer("pages", pages(&range));
    }
    if let Some(date) = levels.iter().find_map(|l| l.get("date").and_then(scalar)) {
        super::biblatex::date(&mut out, &date);
    }
    for level in &levels {
        numbers(
            &mut out,
            level.get("serial-number").or_else(|| level.get("serial")),
        );
        for name in ["doi", "isbn", "issn"] {
            out.offer(name, level.get(name).and_then(scalar).unwrap_or_default());
        }
    }
    if bib_kind == "misc" {
        // Few styles print the number of a loose entry.
        if let Some(number) = out.take("number") {
            let before = out.take("howpublished").map(|h| h + ", ");
            out.offer("howpublished", before.unwrap_or_default() + &number);
        }
    }
    if let Some(address) = levels.iter().find_map(|l| l.get("url")) {
        out.offer("url", value::url(&scalar(address).unwrap_or_default()));
        let seen = address
            .as_mapping()
            .and_then(|m| m.get("date"))
            .and_then(scalar);
        super::biblatex::visited(&mut out, seen.as_deref());
    }
    out.offer("note", field(work, "note").unwrap_or_default());
    out.offer("abstract", field(work, "abstract").unwrap_or_default());
    out
}

fn numbers(out: &mut Entry, serial: Option<&Value>) {
    match serial {
        Some(Value::Mapping(map)) => {
            for (name, number) in map {
                let (Some(name), Some(number)) = (scalar(name), scalar(number)) else {
                    continue;
                };
                match name.to_lowercase().as_str() {
                    "doi" => out.offer("doi", super::biblatex::doi(&number)),
                    "arxiv" => super::biblatex::preprint(out, &number, "arXiv", None),
                    "isbn" | "issn" => out.offer(&name.to_lowercase(), value::plain(&number)),
                    "serial" => out.offer("number", value::plain(&number)),
                    other => out.offer(other, value::plain(&number)),
                }
            }
        }
        Some(number) => {
            let number = scalar(number).unwrap_or_default();
            out.offer("number", value::plain(&number));
        }
        None => {}
    }
}

/// Persons in another role, such as `affiliated: [{role: editor, names: …}]`.
fn affiliated<'a>(map: &'a Mapping, wanted: &str) -> Option<&'a Value> {
    map.get("affiliated")?
        .as_sequence()?
        .iter()
        .filter_map(Value::as_mapping)
        .find(|m| m.get("role").and_then(scalar).as_deref() == Some(wanted))?
        .get("names")
}

fn people(names: Option<&Value>) -> String {
    let all: Vec<String> = match names {
        Some(Value::Sequence(all)) => all.iter().filter_map(person).collect(),
        Some(one) => person(one).into_iter().collect(),
        None => Vec::new(),
    };
    all.join(" and ")
}

fn person(who: &Value) -> Option<String> {
    let Value::Mapping(map) = who else {
        let name = value::plain(&scalar(who)?);
        // Without a comma it is an organisation or a single name.
        return Some(if name.contains(' ') && !name.contains(',') {
            format!("{{{name}}}")
        } else {
            name
        });
    };
    let family = field(map, "name")?;
    let family = match field(map, "prefix") {
        Some(prefix) => format!("{prefix} {family}"),
        None => family,
    };
    let given = field(map, "given-name");
    Some(match (field(map, "suffix"), given) {
        (Some(suffix), Some(given)) => format!("{family}, {suffix}, {given}"),
        (None, Some(given)) => format!("{family}, {given}"),
        _ if family.contains(' ') => format!("{{{family}}}"),
        _ => family,
    })
}
