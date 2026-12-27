//! acmart. The `nonacm` option leaves out everything only ACM can fill in
//! (rights, DOI, conference), so the paper compiles before acceptance.

use super::parts::Note;
use super::{parts, word, Citations, Journal, Words, BASE};
use crate::write::Writer;

const ACM: Journal = Journal {
    publisher: "ACM",
    class: "acmart",
    bib_style: "ACM-Reference-Format",
    citations: Citations::Natbib { author_year: false },
    provides: &[
        "amsmath",
        "amsthm",
        "booktabs",
        "caption",
        "float",
        "geometry",
        "graphicx",
        "hyperref",
        "microtype",
        "natbib",
        "setspace",
        "textcase",
        "xcolor",
    ],
    // newtxmath defines these symbols itself.
    clashes: &["amssymb", "amsfonts", "times"],
    theorems: &[
        "theorem",
        "conjecture",
        "proposition",
        "lemma",
        "corollary",
        "example",
        "definition",
    ],
    words: Words {
        figure: word("Figure", "Figure"),
        table: word("Table", "Table"),
        section: word("Section", "Section"),
        equation: word("Equation", "Equation"),
    },
    front,
    ..BASE
};

/// `pbalance` instead of the default way to even out the last two columns,
/// which loses floats that are still waiting at the end of the paper.
pub static JOURNALS: &[Journal] = &[
    Journal {
        id: "acm",
        name: "ACM journals, small format (JACM, TODS, TOPLAS, PACMPL, …)",
        options: "acmsmall,nonacm",
        ..ACM
    },
    Journal {
        id: "acm-large",
        name: "ACM journals, large format (PACMHCI, POMACS, …)",
        options: "acmlarge,nonacm",
        ..ACM
    },
    Journal {
        id: "acm-tog",
        name: "ACM Transactions on Graphics",
        options: "acmtog,pbalance,nonacm",
        columns: 2,
        ..ACM
    },
    Journal {
        id: "acm-sigconf",
        name: "ACM conferences (SIGCONF)",
        options: "sigconf,pbalance,nonacm",
        columns: 2,
        ..ACM
    },
    Journal {
        id: "acm-sigplan",
        name: "ACM SIGPLAN conferences",
        options: "sigplan,pbalance,nonacm",
        columns: 2,
        ..ACM
    },
    Journal {
        id: "acm-review",
        name: "ACM manuscript for review, one column with line numbers",
        options: "manuscript,review,nonacm",
        ..ACM
    },
];

fn front(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::new();
    let short = parts::short_title(w, 60).map_or(String::new(), |s| format!("[{s}]"));
    let title = w.inlines(&parts::plain(&front.title));
    let title = w.keep_case(title);
    out.push_str(&format!("\\title{short}{{{title}}}\n"));
    let subtitle = w.inlines(&parts::plain(&front.subtitle));
    if !subtitle.is_empty() {
        out.push_str(&format!("\\subtitle{{{subtitle}}}\n"));
    }
    out.push('\n');
    let say = parts::Say {
        corresponding: true,
        url: true,
        ..Default::default()
    };
    let notes = parts::notes_behind(w, say, 0, false);
    for (author, notes) in front.authors.iter().zip(notes) {
        let name = w.name(&author.name);
        out.push_str(&format!("\\author{{{}}}\n", name));
        for note in notes {
            out.push_str(&match note {
                Note::New(_, text) => format!("\\authornote{{{text}}}\n"),
                Note::Again(n) => format!("\\authornotemark[{n}]\n"),
            });
        }
        if let Some(orcid) = &author.orcid {
            out.push_str(&format!("\\orcid{{{}}}\n", w.text(orcid)));
        }
        for &i in &author.affiliations {
            if let Some(a) = front.affiliations.get(i) {
                out.push_str(&affiliation(w, a));
            }
        }
        if author.affiliations.is_empty() {
            // ACM insists on a country for every author.
            out.push_str("\\affiliation{\\institution{}\\country{\\relax}}\n");
        }
        if let Some(email) = &author.email {
            out.push_str(&format!("\\email{{{}}}\n", w.text(email)));
        }
        out.push('\n');
    }
    if front.authors.len() > 2 {
        let short = parts::short_authors(w);
        out.push_str(&format!("\\renewcommand{{\\shortauthors}}{{{short}}}\n\n"));
    }
    for note in parts::notes(w) {
        // The class adds the full stop.
        out.push_str(&format!("\\thanks{{{}}}\n", note.trim_end_matches('.')));
    }
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_command(w, ", "));
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::unplaced(w));
    out
}

fn affiliation(w: &mut Writer, a: &crate::ir::Affiliation) -> String {
    let mut out = String::new();
    let mut institution = a.institution.as_str();
    let mut country = a.country.as_deref();
    if country.is_none() && a.city.is_none() {
        // `ETH Zurich, Zurich, Switzerland` in one string.
        if let Some((rest, last)) = institution.rsplit_once(", ") {
            institution = rest;
            country = Some(last);
        }
    }
    let mut field = |w: &mut Writer, name: &str, value: Option<&str>| {
        if let Some(value) = value.filter(|v| !v.is_empty()) {
            out.push_str(&format!("  \\{name}{{{}}}\n", w.text(value)));
        }
    };
    field(w, "department", a.department.as_deref());
    field(w, "institution", Some(institution));
    field(w, "streetaddress", a.address.as_deref());
    field(w, "city", a.city.as_deref());
    field(w, "state", a.region.as_deref());
    field(w, "postcode", a.postcode.as_deref());
    match country {
        Some(country) => {
            field(w, "country", Some(country));
            format!("\\affiliation{{%\n{out}}}\n")
        }
        // The class stops without one; this prints nothing.
        None => format!(
            "\\affiliation[obeypunctuation=true]{{%\n{out}  \\country{{\\relax}} % TODO: country\n}}\n"
        ),
    }
}
