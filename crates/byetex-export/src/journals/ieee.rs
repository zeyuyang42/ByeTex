//! IEEEtran.

use super::{Citations, Journal, Words};
use crate::write::Writer;

pub static JOURNALS: &[Journal] = &[Journal {
    id: "ieee",
    name: "IEEE Transactions and journals",
    publisher: "IEEE",
    class: "IEEEtran",
    options: "journal",
    columns: 2,
    bib_style: "IEEEtran",
    citations: Citations::Numeric,
    provides: &[],
    theorems: &[],
    words: Words {
        figure: Some("Fig."),
        table: Some("Table"),
        section: Some("Section"),
        equation: Some(""),
    },
    caption_above_table: true,
    front: journal,
}];

fn journal(w: &mut Writer) -> String {
    let front = &w.paper.front;
    let mut out = String::new();
    out.push_str(&format!("\\title{{{}}}\n", w.inlines(&front.title)));
    let mut authors = Vec::new();
    for author in &front.authors {
        let mut text = w.text(&author.name);
        let places: Vec<String> = author
            .affiliations
            .iter()
            .map(|&i| w.affiliation(i))
            .collect();
        if !places.is_empty() || author.email.is_some() {
            let mail = author
                .email
                .as_deref()
                .map(|m| format!(" (e-mail: {})", w.text(m)));
            text.push_str(&format!(
                "%\n\\thanks{{{} is with {}{}.}}",
                w.text(&author.name),
                places.join(" and "),
                mail.unwrap_or_default()
            ));
        }
        authors.push(text);
    }
    out.push_str(&format!(
        "\\author{{{}}}\n\\maketitle\n\n",
        authors.join(",\n")
    ));
    if !front.abstract_.is_empty() {
        let body = w.blocks(&front.abstract_);
        out.push_str(&format!(
            "\\begin{{abstract}}\n{}\n\\end{{abstract}}\n\n",
            body.trim()
        ));
    }
    if !front.keywords.is_empty() {
        let words: Vec<_> = front.keywords.iter().map(|k| w.inlines(k)).collect();
        out.push_str(&format!(
            "\\begin{{IEEEkeywords}}\n{}\n\\end{{IEEEkeywords}}\n\n",
            words.join(", ")
        ));
    }
    out
}
