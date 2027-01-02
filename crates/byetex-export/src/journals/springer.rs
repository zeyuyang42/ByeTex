//! Springer: LNCS proceedings and the older Kluwer journals.

use super::{parts, word, Journal, Words, BASE};
use crate::write::Writer;

pub static JOURNALS: &[Journal] = &[Journal {
    id: "lncs",
    name: "Springer LNCS, LNAI, LNBI and CCIS proceedings",
    publisher: "Springer",
    class: "llncs",
    options: "runningheads",
    bib_style: "splncs04",
    // amsthm redefines the class's proof; caption undoes its captions.
    clashes: &["amsthm", "caption", "subcaption", "natbib"],
    theorems: &[
        "theorem",
        "case",
        "claim",
        "conjecture",
        "corollary",
        "definition",
        "example",
        "exercise",
        "lemma",
        "note",
        "problem",
        "proof",
        "property",
        "proposition",
        "question",
        "remark",
        "solution",
    ],
    words: Words {
        figure: word("Fig.", "Figure"),
        table: word("Table", "Table"),
        section: word("Sect.", "Section"),
        equation: word("Eq.", "Equation"),
    },
    front: llncs,
    ..BASE
}];

fn llncs(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::new();
    let title = w.inlines(&parts::plain(&front.title));
    let funding: Vec<String> = parts::notes(w)
        .iter()
        .map(|t| format!("\\thanks{{{t}}}"))
        .collect();
    // The stars of two notes would run together.
    let between = "\\fnmsep";
    let before = funding.len();
    let funding = funding.join(between);
    out.push_str(&format!("\\title{{{title}{funding}}}\n"));
    let subtitle = w.inlines(&parts::plain(&front.subtitle));
    let subtitle = parts::below_title(w, subtitle);
    if !subtitle.is_empty() {
        out.push_str(&format!("\\subtitle{{{subtitle}}}\n"));
    }
    if let Some(short) = parts::short_title(w, 62) {
        out.push_str(&format!("\\titlerunning{{{short}}}\n"));
    }
    // Addresses of people without a place are an entry of their own.
    let homeless: Vec<String> = front
        .authors
        .iter()
        .filter(|a| a.affiliations.is_empty())
        .filter_map(|a| a.email.as_deref())
        .map(|m| w.text(m))
        .collect();
    let one_place = front.affiliations.len() + usize::from(!homeless.is_empty()) < 2;
    let mut names = Vec::new();
    let say = parts::Say {
        url: true,
        corresponding: true,
        ..Default::default()
    };
    let notes = parts::thanks_behind(w, say, before, between);
    for (author, note) in front.authors.iter().zip(notes) {
        let mut name = w.name(&author.name);
        let mut marks = parts::marks(author);
        if marks.is_empty() && author.email.is_some() {
            marks = (front.affiliations.len() + 1).to_string();
        }
        if !marks.is_empty() && !one_place {
            name.push_str(&format!("\\inst{{{marks}}}"));
        }
        if let Some(orcid) = &author.orcid {
            name.push_str(&format!("\\orcidID{{{}}}", w.text(orcid)));
        }
        let sep = if name.ends_with('}') && !note.is_empty() {
            // Or the star touches the number of the address.
            between
        } else {
            ""
        };
        name.push_str(sep);
        name.push_str(&note);
        names.push(name);
    }
    out.push_str(&format!("\\author{{{}}}\n", names.join(" \\and\n")));
    if names.len() > 1 {
        let short = parts::short_authors(w);
        out.push_str(&format!("\\authorrunning{{{short}}}\n"));
    }
    let mut places = Vec::new();
    for i in 0..front.affiliations.len() {
        let mails: Vec<String> = front
            .authors
            .iter()
            .filter(|a| a.affiliations.first() == Some(&i))
            .filter_map(|a| a.email.as_deref())
            .map(|m| w.text(m))
            .collect();
        let mut place = w.affiliation(i);
        if !mails.is_empty() {
            place.push_str(&format!("\\\\\n\\email{{{}}}", mails.join(", ")));
        }
        places.push(place);
    }
    if !homeless.is_empty() {
        places.push(format!("\\email{{{}}}", homeless.join(", ")));
    }
    // Without the command the class prints `No Institute Given`.
    out.push_str(&format!("\\institute{{{}}}\n", places.join(" \\and\n")));
    out.push_str("\\maketitle\n\n");
    let keywords = parts::keywords_command(w, " \\and ");
    match (parts::abstract_text(w), keywords.is_empty()) {
        (None, true) => {}
        (body, _) => {
            let body = body.unwrap_or_default();
            out.push_str(&parts::abstract_word(w));
            out.push_str(&format!(
                "\\begin{{abstract}}\n{body}\n{}\\end{{abstract}}\n\n",
                if keywords.is_empty() {
                    String::new()
                } else {
                    format!("\n{keywords}")
                }
            ));
        }
    }
    out.push_str(&parts::unplaced(w));
    out
}
