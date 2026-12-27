//! Prints what was read from the title pages of papers, one JSON object per
//! line: `cargo run --example front -- paper.typ …`.

use std::fmt::Write;

use byetex_export::ir::{self, Block, Inlines};
use byetex_export::lower::front::text::{block_text, plain, squeeze};

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in squeeze(text).chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn list(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(","))
}

fn lines<'a>(items: impl IntoIterator<Item = &'a Inlines>) -> String {
    list(items.into_iter().map(|l| quoted(&plain(l))))
}

fn blocks<'a>(items: impl IntoIterator<Item = &'a Block>) -> String {
    list(items.into_iter().map(|b| quoted(&block_text(b))))
}

fn place(a: &ir::Affiliation) -> String {
    quoted(&byetex_export::lower::front::people::describe(a))
}

fn front(path: &str) -> String {
    let options = byetex_export::Options {
        journal: "ieee".into(),
        package_path: std::env::var_os("TYPST_PACKAGE_PATH").map(Into::into),
        ..Default::default()
    };
    let paper = match byetex_export::read(path.as_ref(), &options) {
        Ok(paper) => paper,
        Err(err) => {
            return format!(
                "{{\"path\":{},\"error\":{}}}",
                quoted(path),
                quoted(&err.to_string())
            )
        }
    };
    let f = &paper.front;
    let mut out = String::from("{");
    let mut field = |name: &str, value: String| {
        let comma = if out.len() > 1 { "," } else { "" };
        let _ = write!(out, "{comma}\"{name}\":{value}");
    };
    field("path", quoted(path));
    field("title", quoted(&plain(&f.title)));
    field("subtitle", quoted(&plain(&f.subtitle)));
    field("anonymous", f.anonymous.to_string());
    let authors = f.authors.iter().map(|a| {
        let places = a.affiliations.iter().filter_map(|&i| f.affiliations.get(i));
        let text = |s: &Option<String>| quoted(s.as_deref().unwrap_or_default());
        format!(
            "{{\"name\":{},\"email\":{},\"orcid\":{},\"corresponding\":{},\"equal\":{},\
             \"note\":{},\"affiliations\":{}}}",
            quoted(&a.name),
            text(&a.email),
            text(&a.orcid),
            a.corresponding,
            a.equal_contribution,
            quoted(&a.note.as_ref().map(|n| plain(n)).unwrap_or_default()),
            list(places.map(place)),
        )
    });
    field("authors", list(authors));
    field("affiliations", list(f.affiliations.iter().map(place)));
    field("abstract", blocks(&f.abstract_));
    field("keywords", lines(&f.keywords));
    field("date", quoted(&plain(&f.date)));
    field("thanks", lines(&f.thanks));
    field("unplaced", lines(&f.unplaced));
    field("asides", list(f.asides.iter().map(|a| quoted(a))));
    let steps = f.history.iter().map(|s| format!("{} {}", s.word, s.date));
    field("history", list(steps.map(|s| quoted(&s))));
    field("event", quoted(&format!("{:?}", f.event)));
    field("body", blocks(paper.body.iter().take(12)));
    field(
        "warnings",
        list(paper.warnings.iter().map(|w| quoted(w))),
    );
    out.push('}');
    out
}

fn main() {
    for path in std::env::args().skip(1) {
        println!("{}", front(&path));
    }
}
