//! IEEEtran.

use super::{parts, word, Journal, Words, BASE};
use crate::ir::Author;
use crate::write::Writer;

const IEEE: Journal = Journal {
    publisher: "IEEE",
    class: "IEEEtran",
    columns: 2,
    bib_style: "IEEEtran",
    // IEEEtran sets captions itself; the caption package undoes that.
    clashes: &["caption", "subcaption", "natbib"],
    words: Words {
        figure: word("Fig.", "Fig."),
        table: word("Table", "Table"),
        section: word("Section", "Section"),
        equation: word("", "Equation"),
    },
    appendix: "\\appendices",
    ..BASE
};

pub static JOURNALS: &[Journal] = &[
    Journal {
        id: "ieee",
        name: "IEEE Transactions and journals",
        options: "journal",
        front: journal,
        ..IEEE
    },
    Journal {
        id: "ieee-conference",
        name: "IEEE conferences",
        options: "conference",
        front: conference,
        ..IEEE
    },
    Journal {
        id: "ieee-computer",
        name: "IEEE Computer Society journals",
        options: "10pt,journal,compsoc",
        front: computer,
        ..IEEE
    },
    Journal {
        id: "ieee-review",
        name: "IEEE journals, one column with wide spacing for review",
        options: "journal,12pt,onecolumn,draftclsnofoot",
        columns: 1,
        front: journal,
        ..IEEE
    },
];

/// `A and B are with X (e-mail: …)`, once per group of authors.
fn whereabouts(w: &mut Writer, authors: &[Author]) -> Vec<String> {
    let mut out = Vec::new();
    for group in parts::groups(authors) {
        let names: Vec<String> = group
            .iter()
            .map(|a| w.text(&parts::initials(&a.name)))
            .collect();
        let names = parts::enumerate(w, &names);
        let places: Vec<String> = group[0]
            .affiliations
            .iter()
            .map(|&i| with_article(w.affiliation(i)))
            .collect();
        let mails: Vec<String> = group
            .iter()
            .filter_map(|a| a.email.as_deref())
            .map(parts::email)
            .collect();
        let mails = match mails.as_slice() {
            [] => String::new(),
            mails => format!(" (e-mail: {})", mails.join("; ")),
        };
        if !places.is_empty() {
            let is = if group.len() > 1 { "are" } else { "is" };
            let places = places.join(", and also with ");
            out.push(format!(
                "{names} {is} with {}{mails}.",
                places.trim_end_matches('.')
            ));
        } else if !mails.is_empty() {
            out.push(format!("{names}{mails}."));
        }
        for author in group {
            let say = parts::Say {
                email: false,
                corresponding: false,
                ..parts::Say::ALL
            };
            let name = w.text(&parts::initials(&author.name));
            let rest = parts::remarks(w, author, say);
            if author.corresponding {
                out.push(format!("Corresponding author: {name}."));
            }
            if !rest.is_empty() {
                out.push(format!("{name}: {}", rest.join(" ")));
            }
        }
    }
    out
}

fn journal(w: &mut Writer) -> String {
    let paper = w.paper;
    let authors = &paper.front.authors;
    let mut out = format!("\\title{{{}}}\n", parts::title(w));
    let mut names: Vec<String> = authors.iter().map(|a| w.text(&a.name)).collect();
    let mut notes = parts::funding(w);
    let date = parts::date(w);
    if !date.is_empty() {
        notes.push(format!("Manuscript dated {}", parts::stop(&date)));
    }
    notes.extend(whereabouts(w, authors));
    let thanks: String = notes
        .iter()
        .map(|n| format!("%\n\\thanks{{{n}}}"))
        .collect();
    if names.is_empty() {
        names.push(String::new());
    }
    out.push_str(&format!(
        "\\author{{{}{thanks}}}\n\\maketitle\n\n",
        parts::enumerate(w, &names)
    ));
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_env(w, "IEEEkeywords", ", "));
    out.push_str(&parts::unplaced(w));
    out
}

fn computer(w: &mut Writer) -> String {
    let paper = w.paper;
    let authors = &paper.front.authors;
    let mut out = format!("\\title{{{}}}\n", parts::title(w));
    let names: Vec<String> = authors.iter().map(|a| w.text(&a.name)).collect();
    let items = whereabouts(w, authors);
    let mut thanks = String::new();
    if !items.is_empty() {
        let items: String = items
            .iter()
            .map(|n| format!("\\IEEEcompsocthanksitem {n}\n"))
            .collect();
        thanks = format!("%\n\\IEEEcompsocitemizethanks{{{items}}}");
    }
    let mut notes = parts::funding(w);
    let date = parts::date(w);
    if !date.is_empty() {
        notes.push(format!("Manuscript dated {}", parts::stop(&date)));
    }
    for note in notes {
        thanks.push_str(&format!("%\n\\thanks{{{note}}}"));
    }
    out.push_str(&format!(
        "\\author{{{}{thanks}}}\n",
        parts::enumerate(w, &names)
    ));
    let summary = format!(
        "{}{}",
        parts::abstract_env(w),
        parts::keywords_env(w, "IEEEkeywords", ", ")
    );
    if summary.is_empty() {
        out.push_str("\\maketitle\n\n");
    } else {
        out.push_str(&format!(
            "\\IEEEtitleabstractindextext{{%\n{}\n}}\n\\maketitle\n\
             \\IEEEdisplaynontitleabstractindextext\n\n",
            summary.trim()
        ));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn conference(w: &mut Writer) -> String {
    let paper = w.paper;
    let authors = &paper.front.authors;
    let mut title = parts::title(w);
    let mut notes = parts::funding(w);
    let mut blocks = Vec::new();
    let groups = parts::groups(authors);
    let places = |w: &mut Writer, i: usize| -> Vec<String> {
        paper
            .front
            .affiliations
            .get(i)
            .map(|a| parts::address_lines(w, a))
            .unwrap_or_default()
    };
    let say = parts::Say {
        email: false,
        ..parts::Say::ALL
    };
    for author in authors {
        let rest = parts::remarks(w, author, say);
        if !rest.is_empty() {
            let name = w.text(&parts::initials(&author.name));
            notes.push(format!("{name}: {}", rest.join(" ")));
        }
    }
    if parts::shares(authors) || groups.iter().any(|g| g[0].affiliations.len() > 1) {
        // One block with marks, so that a shared address is printed once.
        let names: Vec<String> = authors
            .iter()
            .map(|a| {
                let marks = parts::marks(a);
                let mark = if marks.is_empty() {
                    String::new()
                } else {
                    format!("\\IEEEauthorrefmark{{{marks}}}")
                };
                format!("{}{mark}", w.text(&a.name))
            })
            .collect();
        let mut lines = Vec::new();
        for i in 0..paper.front.affiliations.len() {
            lines.push(format!(
                "\\IEEEauthorrefmark{{{}}}{}",
                i + 1,
                places(w, i).join(", ")
            ));
        }
        let mails: Vec<String> = authors
            .iter()
            .filter_map(|a| a.email.as_deref())
            .map(|m| parts::email(m))
            .collect();
        if !mails.is_empty() {
            lines.push(format!("E-mail: {}", mails.join(", ")));
        }
        blocks.push(format!(
            "\\IEEEauthorblockN{{{}}}\n\\IEEEauthorblockA{{{}}}",
            parts::enumerate(w, &names),
            lines.join("\\\\\n")
        ));
    } else {
        for group in groups {
            let names: Vec<String> = group.iter().map(|a| w.text(&a.name)).collect();
            let mut lines: Vec<String> = group[0]
                .affiliations
                .iter()
                .flat_map(|&i| places(w, i))
                .collect();
            for author in &group {
                if let Some(mail) = &author.email {
                    lines.push(parts::email(mail));
                }
            }
            blocks.push(format!(
                "\\IEEEauthorblockN{{{}}}\n\\IEEEauthorblockA{{{}}}",
                parts::enumerate(w, &names),
                lines.join("\\\\\n")
            ));
        }
    }
    if !notes.is_empty() {
        w.define("\\IEEEoverridecommandlockouts % lets \\thanks work in a conference paper");
        title.push_str(&format!("\\thanks{{{}}}", notes.join(" ")));
    }
    let mut out = parts::date_comment(w);
    out.push_str(&format!(
        "\\title{{{title}}}\n\\author{{{}}}\n\\maketitle\n\n",
        blocks.join("\n\\and\n")
    ));
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_env(w, "IEEEkeywords", ", "));
    out.push_str(&parts::unplaced(w));
    out
}

/// "is with the Department of …", as IEEE writes it.
fn with_article(place: String) -> String {
    const NEEDS_ARTICLE: &[&str] = &[
        "Center for",
        "Centre for",
        "Chair of",
        "College of",
        "Department of",
        "Division of",
        "Faculty of",
        "Institute for",
        "Institute of",
        "Laboratory for",
        "Laboratory of",
        "School of",
        "University of",
    ];
    if NEEDS_ARTICLE.iter().any(|w| place.starts_with(w)) {
        format!("the {place}")
    } else {
        place
    }
}
