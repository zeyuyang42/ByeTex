//! Plain `article` for arXiv, and classes that serve many fields.

use super::{parts, word, Citations, Journal, Words, BASE};
use crate::write::Writer;

const FIGURE: Words = Words {
    figure: word("Figure", "Figure"),
    table: word("Table", "Table"),
    section: word("Section", "Section"),
    equation: word("Equation", "Equation"),
};

pub static JOURNALS: &[Journal] = &[
    Journal {
        id: "arxiv",
        name: "arXiv preprint, plain article",
        publisher: "arXiv",
        class: "article",
        options: "11pt",
        bib_style: "unsrtnat",
        citations: Citations::Natbib { author_year: false },
        natbib: "numbers,sort&compress",
        setup: &["\\usepackage[margin=1in]{geometry}"],
        ..BASE
    },
    Journal {
        id: "arxiv-2",
        name: "arXiv preprint, article with two columns",
        publisher: "arXiv",
        class: "article",
        options: "10pt,twocolumn",
        columns: 2,
        bib_style: "unsrtnat",
        citations: Citations::Natbib { author_year: false },
        natbib: "numbers,sort&compress",
        setup: &["\\usepackage[margin=0.8in]{geometry}"],
        ..BASE
    },
    Journal {
        id: "arxiv-harvard",
        name: "arXiv preprint that cites by author and year",
        publisher: "arXiv",
        class: "article",
        options: "11pt",
        bib_style: "plainnat",
        citations: Citations::Natbib { author_year: true },
        natbib: "round",
        setup: &["\\usepackage[margin=1in]{geometry}"],
        ..BASE
    },
    Journal {
        id: "oup",
        name: "Oxford University Press journals",
        publisher: "Oxford University Press",
        class: "oup-authoring-template",
        options: "webpdf,contemporary,large,namedate",
        columns: 2,
        bib_style: "plainnat",
        citations: Citations::Natbib { author_year: true },
        provides: &[
            "algorithm",
            "algorithmicx",
            "algpseudocode",
            "amsmath",
            "amssymb",
            "amsthm",
            "array",
            "caption",
            "color",
            "graphicx",
            "hyperref",
            "listings",
            "mathrsfs",
            "multirow",
            "natbib",
            "rotating",
            "url",
            "wrapfig",
            "xcolor",
        ],
        words: FIGURE,
        front: oup,
        ..BASE
    },
    Journal {
        id: "lni",
        name: "GI Lecture Notes in Informatics",
        publisher: "Gesellschaft für Informatik",
        class: "lni",
        bib_style: "lnig",
        citations: Citations::Natbib { author_year: false },
        natbib: "numbers",
        provides: &[
            "amsmath",
            "authblk",
            "babel",
            "caption",
            "cleveref",
            "csquotes",
            "enumitem",
            "etoolbox",
            "fancyhdr",
            "fontenc",
            "footmisc",
            "graphicx",
            "hyperref",
            "listings",
            "orcidlink",
            "url",
            "verbatim",
            "xspace",
        ],
        clashes: &["amssymb", "amsfonts"],
        babel: false,
        words: Words {
            figure: word("Fig.", "Figure"),
            table: word("Tab.", "Table"),
            section: word("Sect.", "Section"),
            equation: word("Eq.", "Equation"),
        },
        front: lni,
        ..BASE
    },
    Journal {
        id: "tugboat",
        name: "TUGboat",
        publisher: "TeX Users Group",
        class: "ltugboat",
        columns: 2,
        bib_style: "tugboat",
        words: Words::KEEP,
        front: tugboat,
        ..BASE
    },
    Journal {
        id: "tufte",
        name: "Tufte handout",
        publisher: "",
        class: "tufte-handout",
        options: "nobib",
        bib_style: "plainnat",
        citations: Citations::Natbib { author_year: true },
        natbib: "round",
        provides: &[
            "geometry", "hyperref", "placeins", "ragged2e", "textcase", "xcolor",
        ],
        clashes: &["caption", "subcaption"],
        section_numbers: Some("\\setcounter{secnumdepth}{2}"),
        ..BASE
    },
];

pub fn article(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let title = parts::title(w);
    let funding = parts::funding_thanks(w);
    let mut out = format!("\\title{{{title}{funding}}}\n");
    if front.affiliations.is_empty() {
        let names: Vec<String> = front
            .authors
            .iter()
            .map(|a| w.text(&a.name) + &parts::thanks(w, a, parts::Say::ALL))
            .collect();
        out.push_str(&format!("\\author{{{}}}\n", names.join(" \\and\n")));
    } else {
        w.need("authblk");
        let several = front.affiliations.len() > 1;
        for author in &front.authors {
            let marks = parts::marks(author);
            let marks = if marks.is_empty() || !several {
                String::new()
            } else {
                format!("[{marks}]")
            };
            let name = w.text(&author.name);
            let note = parts::thanks(w, author, parts::Say::ALL);
            out.push_str(&format!("\\author{marks}{{{name}{note}}}\n"));
        }
        for i in 0..front.affiliations.len() {
            let mark = if several {
                format!("[{}]", i + 1)
            } else {
                String::new()
            };
            out.push_str(&format!("\\affil{mark}{{{}}}\n", w.affiliation(i)));
        }
    }
    let date = parts::date(w);
    out.push_str(&format!("\\date{{{date}}}\n\\maketitle\n\n"));
    out.push_str(&parts::abstract_env(w));
    if let Some(keywords) = parts::keywords(w, ", ") {
        out.push_str(&format!("\\noindent\\textbf{{Keywords:}} {keywords}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn oup(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::from("\\journaltitle{} % TODO: name of the journal\n");
    out.push_str(&parts::date_comment(w));
    let short = parts::short_title(w, 50).map_or(String::new(), |s| format!("[{s}]"));
    out.push_str(&format!("\\title{short}{{{}}}\n", parts::title(w)));
    let mut notes = parts::funding(w);
    for author in &front.authors {
        let mut marks = parts::marks(author);
        if author.corresponding {
            if !marks.is_empty() {
                marks.push(',');
            }
            marks.push_str("$\\ast$");
        }
        let marks = if marks.is_empty() {
            marks
        } else {
            format!("[{marks}]")
        };
        let name = w.text(&author.name);
        out.push_str(&format!("\\author{marks}{{{name}}}\n"));
        let say = parts::Say {
            orcid: true,
            url: true,
            email: !author.corresponding,
            corresponding: false,
        };
        let rest = parts::remarks(w, author, say);
        if !rest.is_empty() {
            let name = w.text(&parts::initials(&author.name));
            notes.push(format!("{name}: {}", rest.join(" ")));
        }
    }
    let short = parts::short_authors(w);
    out.push_str(&format!("\\authormark{{{short}}}\n"));
    for (i, a) in front.affiliations.iter().enumerate() {
        let mut fields = Vec::new();
        if let Some(d) = &a.department {
            fields.push(format!("\\orgdiv{{{}}}", w.text(d)));
        }
        fields.push(format!("\\orgname{{{}}}", w.text(&a.institution)));
        let place: Vec<String> = [
            ("street", a.address.as_ref().or(a.city.as_ref())),
            ("postcode", a.postcode.as_ref()),
            ("state", a.region.as_ref()),
            ("country", a.country.as_ref()),
        ]
        .into_iter()
        .filter_map(|(k, v)| Some(format!("\\{k}{{{}}}", w.text(v?))))
        .collect();
        if !place.is_empty() {
            fields.push(format!("\\orgaddress{{{}}}", place.join(", ")));
        }
        out.push_str(&format!("\\address[{}]{{{}}}\n", i + 1, fields.join(", ")));
    }
    let mails: Vec<String> = front
        .authors
        .iter()
        .filter(|a| a.corresponding)
        .filter_map(|a| a.email.as_deref())
        .map(|m| format!("\\href{{mailto:{}}}{{{}}}", crate::tex::url(m), w.text(m)))
        .collect();
    if front.authors.iter().any(|a| a.corresponding) {
        out.push_str(&format!(
            "\\corresp[$\\ast$]{{Corresponding author. {}}}\n",
            mails.join(", ")
        ));
    }
    if let Some(body) = parts::abstract_text(w) {
        out.push_str(&format!("\\abstract{{{body}}}\n"));
    }
    out.push_str(&parts::keywords_command(w, ", "));
    out.push_str("\\maketitle\n\n");
    for note in notes {
        out.push_str(&format!("\\noindent {note}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn lni(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    // The class writes German unless told otherwise.
    if w.lang() != "de" {
        w.option("english");
    }
    let short = parts::short_title(w, 60).map_or(String::new(), |s| format!("[{s}]"));
    let mut out = parts::date_comment(w);
    out.push_str(&format!("\\title{short}{{{}}}\n", parts::title(w)));
    let mut notes = parts::funding(w);
    for author in &front.authors {
        let marks = parts::marks(author);
        let marks = if marks.is_empty() {
            "1".to_string()
        } else {
            marks
        };
        let email = author.email.as_deref().map(|m| w.text(m));
        let orcid = author.orcid.as_deref().map(|m| w.text(m));
        out.push_str(&format!(
            "\\author[{marks}]{{{}}}{{{}}}{{{}}}\n",
            w.text(&author.name),
            email.unwrap_or_default(),
            orcid.unwrap_or_default()
        ));
        let say = parts::Say {
            url: true,
            corresponding: true,
            ..Default::default()
        };
        let rest = parts::remarks(w, author, say);
        if !rest.is_empty() {
            let name = w.text(&parts::initials(&author.name));
            notes.push(format!("{name}: {}", rest.join(" ")));
        }
    }
    for (i, a) in front.affiliations.iter().enumerate() {
        let lines = parts::address_lines(w, a);
        out.push_str(&format!("\\affil[{}]{{{}}}\n", i + 1, lines.join("\\\\")));
    }
    if front.affiliations.is_empty() && !front.authors.is_empty() {
        out.push_str("\\affil[1]{}\n");
    }
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_env(w, "keywords", " \\and "));
    for note in notes {
        out.push_str(&format!("\\noindent {note}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn tugboat(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let short = parts::short_title(w, 50).map_or(String::new(), |s| format!("[{s}]"));
    let mut out = parts::date_comment(w);
    out.push_str(&format!("\\title{short}{{{}}}\n", parts::title(w)));
    let mut notes = parts::funding(w);
    for author in &front.authors {
        out.push_str(&format!("\\author{{{}}}\n", w.text(&author.name)));
        let mut lines = Vec::new();
        for &i in &author.affiliations {
            if let Some(a) = front.affiliations.get(i) {
                lines.extend(parts::address_lines(w, a));
            }
        }
        if !lines.is_empty() {
            out.push_str(&format!("\\address{{{}}}\n", lines.join("\\\\ ")));
        }
        if let Some(email) = &author.email {
            out.push_str(&format!("\\netaddress{{{}}}\n", w.text(email)));
        }
        if let Some(url) = &author.url {
            out.push_str(&format!("\\personalURL{{{}}}\n", crate::tex::url(url)));
        }
        if let Some(orcid) = &author.orcid {
            out.push_str(&format!("\\ORCID{{{}}}\n", w.text(orcid)));
        }
        let say = parts::Say {
            corresponding: true,
            ..Default::default()
        };
        let rest = parts::remarks(w, author, say);
        if !rest.is_empty() {
            let name = w.text(&parts::initials(&author.name));
            notes.push(format!("{name}: {}", rest.join(" ")));
        }
    }
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::abstract_env(w));
    if let Some(keywords) = parts::keywords(w, ", ") {
        out.push_str(&format!("\\noindent\\textbf{{Keywords:}} {keywords}\n\n"));
    }
    for note in notes {
        out.push_str(&format!("\\noindent {note}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}
