//! Springer: LNCS proceedings and the older Kluwer journals.

use super::{parts, word, Journal, Words, BASE};
use crate::write::Writer;

pub static JOURNALS: &[Journal] = &[
    Journal {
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
    },
    Journal {
        id: "kluwer",
        name: "Kluwer (now Springer) journals",
        publisher: "Springer",
        class: "kluwer",
        bib_style: "klunum",
        close: "\\end{article}\n",
        front: kluwer,
        ..BASE
    },
];

fn llncs(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = parts::date_comment(w);
    let title = w.inlines(&front.title);
    let funding = parts::funding_thanks(w);
    out.push_str(&format!("\\title{{{title}{funding}}}\n"));
    let subtitle = w.inlines(&front.subtitle);
    if !subtitle.is_empty() {
        out.push_str(&format!("\\subtitle{{{subtitle}}}\n"));
    }
    if let Some(short) = parts::short_title(w, 62) {
        out.push_str(&format!("\\titlerunning{{{short}}}\n"));
    }
    let one_place = front.affiliations.len() < 2;
    let mut names = Vec::new();
    for author in &front.authors {
        let mut name = w.text(&author.name);
        let marks = parts::marks(author);
        if !marks.is_empty() && !one_place {
            name.push_str(&format!("\\inst{{{marks}}}"));
        }
        if let Some(orcid) = &author.orcid {
            name.push_str(&format!("\\orcidID{{{}}}", w.text(orcid)));
        }
        let say = parts::Say {
            url: true,
            corresponding: true,
            ..Default::default()
        };
        name.push_str(&parts::thanks(w, author, say));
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
    let homeless: Vec<String> = front
        .authors
        .iter()
        .filter(|a| a.affiliations.is_empty())
        .filter_map(|a| a.email.as_deref())
        .map(|m| w.text(m))
        .collect();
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

fn kluwer(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::from("\\begin{article}\n\\begin{opening}\n");
    let title = parts::title(w);
    let funding = parts::funding_thanks(w);
    out.push_str(&format!("\\title{{{title}{funding}}}\n"));
    for group in parts::groups(&front.authors) {
        for author in &group {
            let (given, family) = parts::split_name(&author.name);
            let thanks = parts::thanks(w, author, parts::Say::ALL);
            out.push_str(&format!(
                "\\author{{{} \\surname{{{}}}{thanks}}}\n",
                w.text(&given),
                w.text(&family)
            ));
        }
        let places: Vec<String> = group[0]
            .affiliations
            .iter()
            .map(|&i| w.affiliation(i))
            .collect();
        if !places.is_empty() {
            out.push_str(&format!("\\institute{{{}}}\n", places.join("; ")));
        }
    }
    let short = parts::short_authors(w);
    out.push_str(&format!("\\runningauthor{{{short}}}\n"));
    if let Some(short) = parts::short_title(w, 50) {
        out.push_str(&format!("\\runningtitle{{{short}}}\n"));
    }
    let date = parts::date(w);
    if !date.is_empty() {
        out.push_str(&format!("\\date{{{date}}}\n"));
    }
    out.push_str(parts::abstract_env(w).trim_end());
    out.push('\n');
    out.push_str(&parts::keywords_command(w, ", "));
    out.push_str("\\end{opening}\n\n");
    out.push_str(&parts::unplaced(w));
    out
}
