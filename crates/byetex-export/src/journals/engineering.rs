//! Mechanical, aerospace, civil and optical engineering.

use super::{parts, word, Citations, Journal, Words, BASE};
use crate::write::Writer;

const WORDS: Words = Words {
    figure: word("Fig.", "Figure"),
    table: word("Table", "Table"),
    section: word("Section", "Section"),
    equation: word("Eq.", "Equation"),
};

/// What both ASME classes load.
const ASME_PACKAGES: &[&str] = &[
    "amsmath",
    "array",
    "babel",
    "bm",
    "booktabs",
    "caption",
    "dcolumn",
    "fontenc",
    "geometry",
    "graphicx",
    "hyperref",
    "mathtools",
    "natbib",
    "subcaption",
    "titlesec",
    "xcolor",
];

pub static JOURNALS: &[Journal] = &[
    Journal {
        id: "asme",
        name: "ASME journals",
        publisher: "ASME",
        class: "asmejour",
        columns: 2,
        bib_style: "asmejour",
        citations: Citations::Natbib { author_year: false },
        provides: ASME_PACKAGES,
        // newtxmath defines these symbols itself.
        clashes: &["amssymb", "amsfonts"],
        babel: false,
        words: WORDS,
        front: asme_journal,
        ..BASE
    },
    Journal {
        id: "asme-conference",
        name: "ASME conferences",
        publisher: "ASME",
        class: "asmeconf",
        columns: 2,
        bib_style: "asmeconf",
        citations: Citations::Natbib { author_year: false },
        provides: ASME_PACKAGES,
        clashes: &["amssymb", "amsfonts"],
        babel: false,
        words: WORDS,
        front: asme_conference,
        ..BASE
    },
    Journal {
        id: "aiaa",
        name: "AIAA conference papers",
        publisher: "AIAA",
        class: "aiaa-tc",
        bib_style: "aiaa",
        provides: &[
            "array", "fancyhdr", "graphicx", "ifthen", "lastpage", "overcite", "setspace",
        ],
        clashes: &["cite", "natbib"],
        words: WORDS,
        front: aiaa,
        ..BASE
    },
    Journal {
        id: "asce",
        name: "ASCE journals (civil engineering), manuscript",
        publisher: "ASCE",
        class: "ascelike",
        options: "Journal",
        bib_style: "ascelike",
        citations: Citations::Natbib { author_year: true },
        natbib: "round",
        provides: &["lineno", "setspace"],
        words: WORDS,
        front: asce,
        ..BASE
    },
    Journal {
        id: "spie",
        name: "SPIE proceedings",
        publisher: "SPIE",
        class: "spie",
        bib_style: "spiebib",
        provides: &["cite", "ifthen"],
        clashes: &["natbib"],
        theorems: &["theorem", "lemma", "definition"],
        words: WORDS,
        front: spie,
        ..BASE
    },
];

fn asme_journal(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::new();
    // The class prints one block per author and drops repeated addresses only
    // when told to, so authors who share an address share a block.
    for group in parts::groups(&front.authors) {
        let names: Vec<String> = group
            .iter()
            .map(|a| {
                let mark = if a.corresponding {
                    "\\CorrespondingAuthor"
                } else {
                    ""
                };
                format!("{}{mark}", w.text(&a.name))
            })
            .collect();
        let names = parts::enumerate(w, &names);
        let mut lines: Vec<String> = Vec::new();
        for &i in &group[0].affiliations {
            if let Some(a) = front.affiliations.get(i) {
                lines.extend(parts::address_lines(w, a));
            }
        }
        for author in &group {
            let say = parts::Say {
                corresponding: false,
                email: false,
                ..parts::Say::ALL
            };
            if let Some(email) = &author.email {
                lines.push(format!("email: {}", w.text(email)));
            }
            lines.extend(parts::remarks(w, author, say));
        }
        out.push_str(&format!(
            "\\SetAuthorBlock{{{names}}}{{%\n  {}}}\n",
            lines.join("\\\\\n  ")
        ));
    }
    out.push_str(&format!("\\title{{{}}}\n", parts::title(w)));
    out.push_str(&parts::keywords_command(w, ", "));
    out.push_str(&parts::abstract_env(w));
    let date = parts::date(w);
    out.push_str(&format!("\\date{{{date}}}\n\\maketitle\n\n"));
    for note in parts::funding(w) {
        out.push_str(&format!("\\noindent {note}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn asme_conference(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = parts::date_comment(w);
    out.push_str("\\ConfName{} % TODO: name of the conference\n\\ConfAcronym{}\n\\ConfDate{}\n\\ConfCity{}\n\\PaperNo{}\n\n");
    out.push_str(&format!("\\title{{{}}}\n", parts::title(w)));
    let mut notes = parts::funding(w);
    let names: Vec<String> = front
        .authors
        .iter()
        .map(|a| {
            let mut name = w.text(&a.name);
            let marks = parts::marks(a);
            if !marks.is_empty() {
                name.push_str(&format!("\\affil{{{marks}}}"));
            }
            // The class puts addresses into its corresponding-author footnote.
            if a.corresponding || a.email.is_some() {
                let mail = a.email.as_deref().map(|m| w.text(m)).unwrap_or_default();
                name.push_str(&format!("\\CorrespondingAuthor{{{mail}}}"));
            }
            let say = parts::Say {
                orcid: true,
                url: true,
                ..Default::default()
            };
            let rest = parts::remarks(w, a, say);
            if !rest.is_empty() {
                notes.push(format!(
                    "{}: {}",
                    w.text(&parts::initials(&a.name)),
                    rest.join(" ")
                ));
            }
            name
        })
        .collect();
    out.push_str(&format!("\\SetAuthors{{%\n  {}}}\n", names.join(",\n  ")));
    for i in 0..front.affiliations.len() {
        let place = w.affiliation(i);
        out.push_str(&format!("\\SetAffiliation{{{}}}{{{place}}}\n", i + 1));
    }
    out.push_str("\\maketitle\n\n");
    if !notes.is_empty() {
        out.push_str(&format!("\\versionfootnote{{{}}}\n", notes.join(" ")));
    }
    let keywords = parts::keywords_command(w, ", ");
    out.push_str(&keywords);
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::unplaced(w));
    out
}

fn aiaa(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = parts::date_comment(w);
    let title = parts::title(w);
    let funding = parts::funding_thanks(w);
    out.push_str(&format!("\\title{{{title}{funding}}}\n"));
    let mut blocks = Vec::new();
    for group in parts::groups(&front.authors) {
        let names: Vec<String> = group
            .iter()
            .map(|a| w.text(&a.name) + &parts::thanks(w, a, parts::Say::ALL))
            .collect();
        let mut block = parts::enumerate(w, &names);
        let places: Vec<String> = group[0]
            .affiliations
            .iter()
            .map(|&i| w.affiliation(i))
            .collect();
        if !places.is_empty() {
            block.push_str(&format!(
                "\\\\\n  {{\\normalsize\\itshape {}}}",
                places.join("; ")
            ));
        }
        blocks.push(block);
    }
    out.push_str(&format!(
        "\\author{{%\n  {}}}\n",
        blocks.join("\n  \\and\n  ")
    ));
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::abstract_env(w));
    if let Some(keywords) = parts::keywords(w, ", ") {
        out.push_str(&format!("\\noindent\\textbf{{Keywords:}} {keywords}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn asce(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = parts::date_comment(w);
    let short = parts::short_authors(w);
    out.push_str(&format!("\\NameTag{{{short}}}\n"));
    let title = parts::title(w);
    out.push_str(&format!("\\title{{{title}}}\n"));
    let mut names = Vec::new();
    let funding = parts::funding_thanks(w);
    for author in &front.authors {
        let mut say: Vec<String> = author
            .affiliations
            .iter()
            .map(|&i| parts::stop(&w.affiliation(i)))
            .collect();
        say.extend(parts::remarks(w, author, parts::Say::ALL));
        let note = if say.is_empty() {
            String::new()
        } else {
            format!("\\thanks{{{}}}", say.join(" "))
        };
        names.push(format!("{}{note}", w.text(&author.name)));
    }
    out.push_str(&format!(
        "\\author{{{}{funding}}}\n\\maketitle\n\n",
        names.join(" \\and\n")
    ));
    out.push_str(&parts::abstract_env(w));
    if let Some(keywords) = parts::keywords(w, ", ") {
        out.push_str(&format!("\\KeyWords{{{keywords}}}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn spie(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = parts::date_comment(w);
    out.push_str(&format!("\\title{{{}}}\n", parts::title(w)));
    let names: Vec<String> = front
        .authors
        .iter()
        .map(|a| {
            let marks = parts::letters(a);
            let mark = if marks.is_empty() {
                marks
            } else {
                format!("\\supit{{{marks}}}")
            };
            format!("{}{mark}", w.text(&a.name))
        })
        .collect();
    let mut block = parts::enumerate(w, &names);
    if !front.affiliations.is_empty() {
        let places: Vec<String> = (0..front.affiliations.len())
            .map(|i| format!("\\supit{{{}}}{}", parts::letter(i), w.affiliation(i)))
            .collect();
        block.push_str(&format!("\n\\skiplinehalf\n{}", places.join("; \\\\\n")));
    }
    out.push_str(&format!("\\author{{{block}}}\n"));
    let mut info = Vec::new();
    for author in &front.authors {
        let notes = parts::remarks(w, author, parts::Say::ALL);
        if !notes.is_empty() {
            let name = w.text(&parts::initials(&author.name));
            info.push(format!("{name}: {}", notes.join(" ")));
        }
    }
    info.extend(parts::funding(w));
    if !info.is_empty() {
        out.push_str(&format!("\\authorinfo{{{}}}\n", info.join("\\\\\n")));
    }
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_command(w, ", "));
    out.push('\n');
    out.push_str(&parts::unplaced(w));
    out
}
