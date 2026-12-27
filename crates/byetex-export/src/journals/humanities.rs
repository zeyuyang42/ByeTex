//! Psychology, economics, philosophy.

use super::{parts, word, Citations, Journal, Words, BASE};
use crate::write::Writer;

const FIGURE: Words = Words {
    figure: word("Figure", "Figure"),
    table: word("Table", "Table"),
    section: word("Section", "Section"),
    equation: word("Equation", "Equation"),
};

/// The economtex family: KOMA-Script classes with the same commands.
const ECON: Journal = Journal {
    citations: Citations::Natbib { author_year: true },
    provides: &[
        "amsmath", "babel", "endfloat", "endnotes", "geometry", "ifthen", "natbib", "setspace",
        "titlesec", "url",
    ],
    clashes: &["caption"],
    babel: false,
    words: FIGURE,
    front: econ,
    ..BASE
};

pub static JOURNALS: &[Journal] = &[
    Journal {
        id: "apa",
        name: "APA journals (7th edition), manuscript",
        publisher: "APA",
        class: "apa7",
        options: "man,natbib",
        bib_style: "",
        citations: Citations::Natbib { author_year: true },
        provides: &[
            "apacite",
            "array",
            "booktabs",
            "caption",
            "endfloat",
            "etoolbox",
            "fancyhdr",
            "geometry",
            "graphicx",
            "hyperref",
            "longtable",
            "natbib",
            "threeparttable",
            "tikz",
        ],
        words: FIGURE,
        section_numbers: Some("\\setcounter{secnumdepth}{3}"),
        front: apa,
        ..BASE
    },
    Journal {
        id: "erae",
        name: "European Review of Agricultural Economics",
        publisher: "Oxford University Press",
        class: "erae",
        bib_style: "erae",
        ..ECON
    },
    Journal {
        id: "itax",
        name: "International Tax and Public Finance",
        publisher: "Springer",
        class: "itaxpf",
        bib_style: "itaxpf",
        ..ECON
    },
    Journal {
        id: "rural-studies",
        name: "Journal of Rural Studies",
        publisher: "Elsevier",
        class: "jrurstud",
        bib_style: "jrurstud",
        ..ECON
    },
    Journal {
        id: "worlddev",
        name: "World Development",
        publisher: "Elsevier",
        class: "worlddev",
        bib_style: "worlddev",
        ..ECON
    },
    Journal {
        id: "economica",
        name: "Economica",
        publisher: "Wiley",
        class: "ecca",
        bib_style: "ecca",
        ..ECON
    },
    Journal {
        id: "philosophers-imprint",
        name: "Philosophers' Imprint",
        publisher: "University of Michigan",
        class: "philosophersimprint",
        columns: 2,
        bib_style: "plainnat",
        citations: Citations::Natbib { author_year: true },
        provides: &[
            "color",
            "courier",
            "fancyhdr",
            "flushend",
            "fontenc",
            "graphicx",
            "helvet",
            "mathpazo",
            "microtype",
            "textcomp",
        ],
        words: Words::KEEP,
        front: imprint,
        ..BASE
    },
];

fn apa(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut top = parts::date_comment(w);
    let title = parts::title(w);
    let short = parts::short_title(w, 50).unwrap_or_else(|| title.clone());
    top.push_str(&format!("\\title{{{title}}}\n\\shorttitle{{{short}}}\n"));
    let names: Vec<String> = front
        .authors
        .iter()
        .map(|a| format!("{{{}}}", w.text(&a.name)))
        .collect();
    match names.as_slice() {
        [] => top.push_str("\\authorsnames{}\n"),
        names if front.affiliations.len() > 1 => {
            // `[1,{1,2}]{…}`: which address belongs to whom.
            let marks: Vec<String> = front
                .authors
                .iter()
                .map(|a| {
                    let marks = parts::marks(a);
                    if marks.contains(',') || marks.is_empty() {
                        format!("{{{marks}}}")
                    } else {
                        marks
                    }
                })
                .collect();
            top.push_str(&format!(
                "\\authorsnames[{}]{{{}}}\n",
                marks.join(","),
                names.join(",")
            ));
        }
        names => top.push_str(&format!("\\authorsnames{{{}}}\n", names.join(","))),
    }
    let places: Vec<String> = (0..front.affiliations.len())
        .map(|i| format!("{{{}}}", w.affiliation(i)))
        .collect();
    let places = if places.is_empty() {
        "{}".to_string()
    } else {
        places.join(",")
    };
    top.push_str(&format!("\\authorsaffiliations{{{places}}}\n"));
    let left = front
        .authors
        .first()
        .map(|a| parts::split_name(&a.name).1)
        .unwrap_or_default();
    top.push_str(&format!("\\leftheader{{{}}}\n", w.text(&left)));
    if let Some(body) = parts::abstract_text(w) {
        top.push_str(&format!("\\abstract{{{body}}}\n"));
    }
    top.push_str(&parts::keywords_command(w, ", "));
    let mut notes = Vec::new();
    for author in &front.authors {
        let name = w.text(&author.name);
        if let Some(orcid) = &author.orcid {
            notes.push(format!("\\addORCIDlink{{{name}}}{{{}}}", w.text(orcid)));
        }
        if author.corresponding && author.note.is_none() {
            let mail = author.email.as_deref();
            let mail = mail.map_or(String::new(), |m| format!(" E-mail: {}", w.text(m)));
            notes.push(format!(
                "Correspondence concerning this article should be addressed to {name}.{mail}"
            ));
        } else {
            let say = parts::Say {
                orcid: false,
                ..parts::Say::ALL
            };
            let rest = parts::remarks(w, author, say);
            if !rest.is_empty() {
                notes.push(format!("{name}: {}", rest.join(" ")));
            }
        }
    }
    notes.extend(parts::funding(w));
    if !notes.is_empty() {
        top.push_str(&format!("\\authornote{{{}}}\n", notes.join("\n\n")));
    }
    w.title_block(top.trim_end());
    let mut out = String::from("\\maketitle\n\n");
    out.push_str(&parts::unplaced(w));
    out
}

fn econ(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let title = parts::title(w);
    let funding = parts::funding_thanks(w);
    let mut out = format!("\\title{{{title}{funding}}}\n");
    let several = front.affiliations.len() > 1;
    let names: Vec<String> = front
        .authors
        .iter()
        .map(|a| {
            let mut name = w.text(&a.name);
            let marks = parts::marks(a);
            if several && !marks.is_empty() {
                name.push_str(&format!("\\textsuperscript{{{marks}}}"));
            }
            name + &parts::thanks(w, a, parts::Say::ALL)
        })
        .collect();
    out.push_str(&format!("\\author{{{}}}\n", parts::enumerate(w, &names)));
    if !front.affiliations.is_empty() {
        let places: Vec<String> = (0..front.affiliations.len())
            .map(|i| {
                let mark = if several {
                    format!("\\textsuperscript{{{}}}", i + 1)
                } else {
                    String::new()
                };
                format!("{mark}{}", w.affiliation(i))
            })
            .collect();
        out.push_str(&format!("\\affiliation{{{}}}\n", places.join("\\\\\n")));
    }
    let date = parts::date(w);
    // An empty date leaves the class with a `\\` after nothing.
    let date = if date.is_empty() { "~" } else { &date };
    out.push_str(&format!("\\date{{{date}}}\n"));
    out.push_str(&parts::keywords_command(w, ", "));
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::unplaced(w));
    out
}

fn imprint(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let short = parts::short_title(w, 50).map_or(String::new(), |s| format!("[{s}]"));
    let mut out = format!("\\title{short}{{{}}}\n", parts::title(w));
    let names: Vec<String> = front.authors.iter().map(|a| w.text(&a.name)).collect();
    let short = parts::short_authors(w);
    out.push_str(&format!(
        "\\author[{short}]{{{}}}\n",
        parts::enumerate(w, &names)
    ));
    let places: Vec<String> = (0..front.affiliations.len())
        .map(|i| w.affiliation(i))
        .collect();
    out.push_str(&format!("\\affiliation{{{}}}\n", places.join("; ")));
    out.push_str(&parts::keywords_command(w, ", "));
    let date = parts::date(w);
    out.push_str(&format!("\\date{{{date}}}\n\\maketitle\n\n"));
    if let Some(body) = parts::abstract_text(w) {
        out.push_str(&format!("\\begin{{quote}}\n{body}\n\\end{{quote}}\n\n"));
    }
    let mut notes = parts::funding(w);
    for author in &front.authors {
        let rest = parts::remarks(w, author, parts::Say::ALL);
        if !rest.is_empty() {
            let name = w.text(&author.name);
            notes.push(format!("{name}: {}", rest.join(" ")));
        }
    }
    for note in notes {
        out.push_str(&format!("\\noindent {note}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}
