//! Astronomy, chemistry, biology, physics outside APS and AIP.

use super::{parts, word, Citations, Journal, Words, BASE};
use crate::write::Writer;

const FIG_ALWAYS: Words = Words {
    figure: word("Fig.", "Figure"),
    table: word("Table", "Table"),
    section: word("Section", "Section"),
    equation: word("Eq.", "Equation"),
};

const FIGURE: Words = Words {
    figure: word("Figure", "Figure"),
    table: word("Table", "Table"),
    section: word("Section", "Section"),
    equation: word("Equation", "Equation"),
};

const ACS: Journal = Journal {
    publisher: "ACS",
    class: "achemso",
    // The class picks the journal's own style.
    bib_style: "",
    citations: Citations::Natbib { author_year: false },
    provides: &["geometry", "mciteplus", "natbib", "natmove"],
    clashes: &["cite"],
    words: FIGURE,
    section_numbers: Some("\\SectionNumbersOn"),
    front: acs,
    ..BASE
};

pub static JOURNALS: &[Journal] = &[
    Journal {
        id: "aas",
        name: "AAS journals (ApJ, ApJL, ApJS, AJ, PSJ)",
        publisher: "AAS",
        class: "aastex631",
        options: "twocolumn",
        columns: 2,
        bib_style: "aasjournal",
        citations: Citations::Natbib { author_year: true },
        provides: &[
            "amssymb",
            "epsf",
            "graphicx",
            "hyperref",
            "natbib",
            "url",
            "longtable",
            "xcolor",
            "ulem",
        ],
        clashes: &["caption", "subcaption"],
        words: FIGURE,
        front: aas,
        ..BASE
    },
    Journal {
        id: "mnras",
        name: "Monthly Notices of the Royal Astronomical Society",
        publisher: "Oxford University Press",
        class: "mnras",
        options: "fleqn,usenatbib",
        columns: 2,
        bib_style: "mnras",
        citations: Citations::Natbib { author_year: true },
        provides: &["hyperref", "natbib"],
        words: Words {
            figure: word("Fig.", "Figure"),
            table: word("Table", "Table"),
            section: word("Section", "Section"),
            equation: word("equation", "Equation"),
        },
        front: mnras,
        ..BASE
    },
    Journal {
        id: "jacs",
        name: "Journal of the American Chemical Society",
        options: "journal=jacsat,manuscript=article",
        ..ACS
    },
    Journal {
        id: "acs-nano",
        name: "ACS Nano",
        options: "journal=ancac3,manuscript=article",
        ..ACS
    },
    Journal {
        id: "jctc",
        name: "Journal of Chemical Theory and Computation",
        options: "journal=jctcce,manuscript=article",
        ..ACS
    },
    Journal {
        id: "jpcc",
        name: "The Journal of Physical Chemistry C",
        options: "journal=jpccck,manuscript=article",
        ..ACS
    },
    Journal {
        id: "langmuir",
        name: "Langmuir",
        options: "journal=langd5,manuscript=article",
        ..ACS
    },
    Journal {
        id: "rsc",
        name: "Royal Society of Chemistry journals",
        publisher: "RSC",
        options: "",
        bib_style: "rsc",
        citations: Citations::Natbib { author_year: false },
        provides: &["mciteplus", "natbib", "natmove"],
        clashes: &["cite"],
        setup: &["\\usepackage{rsc}"],
        words: FIG_ALWAYS,
        front: super::general::article,
        ..BASE
    },
    Journal {
        id: "nature",
        name: "Nature journals, manuscript",
        publisher: "Springer Nature",
        class: "nature",
        bib_style: "naturemag",
        provides: &["cite", "fullpage", "ifthen", "times"],
        clashes: &["natbib", "caption", "subcaption"],
        words: Words {
            figure: word("Fig.", "Figure"),
            table: word("Table", "Table"),
            section: word("Section", "Section"),
            equation: word("equation", "Equation"),
        },
        front: nature,
        ..BASE
    },
    Journal {
        id: "beilstein",
        name: "Beilstein journals of organic chemistry and of nanotechnology",
        publisher: "Beilstein-Institut",
        class: "beilstein",
        bib_style: "bjnano",
        citations: Citations::Natbib { author_year: false },
        provides: &[
            "amsmath",
            "amssymb",
            "array",
            "babel",
            "cleveref",
            "fontenc",
            "graphicx",
            "longtable",
            "multicol",
            "natbib",
            "tabularx",
            "url",
        ],
        babel: false,
        words: FIGURE,
        front: beilstein,
        ..BASE
    },
    Journal {
        id: "quantum",
        name: "Quantum",
        publisher: "Verein zur Förderung des Open Access Publizierens in den Quantenwissenschaften",
        class: "quantumarticle",
        options: "a4paper,twocolumn,11pt",
        columns: 2,
        bib_style: "quantum",
        citations: Citations::Natbib { author_year: false },
        natbib: "numbers,sort&compress",
        provides: &[
            "amsfonts", "amsmath", "amssymb", "caption", "etoolbox", "geometry", "hyperref",
            "xcolor",
        ],
        words: FIG_ALWAYS,
        front: quantum,
        ..BASE
    },
    Journal {
        id: "cmp",
        name: "Condensed Matter Physics (Ukraine)",
        publisher: "ICMP",
        options: "intlimits,twoside,a4paper",
        bib_style: "cmpj",
        setup: &["\\usepackage{cmpj3}"],
        words: FIGURE,
        front: cmp,
        ..BASE
    },
    Journal {
        id: "jacow",
        name: "JACoW accelerator conference proceedings",
        publisher: "JACoW",
        class: "jacow",
        options: "a4paper",
        columns: 2,
        bib_style: "unsrt",
        provides: &[
            "amsmath",
            "booktabs",
            "caption",
            "cite",
            "csquotes",
            "enumitem",
            "fontenc",
            "graphicx",
            "microtype",
            "siunitx",
            "url",
            "xcolor",
        ],
        clashes: &["natbib"],
        words: Words {
            figure: word("Fig.", "Figure"),
            table: word("Table", "Table"),
            section: word("Section", "Section"),
            equation: word("Eq.", "Equation"),
        },
        section_numbers: Some("\\setcounter{secnumdepth}{3}"),
        front: jacow,
        ..BASE
    },
];

fn aas(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = parts::date_comment(w);
    if let Some(short) = parts::short_title(w, 60) {
        out.push_str(&format!("\\shorttitle{{{short}}}\n"));
    }
    let short = parts::short_authors(w);
    out.push_str(&format!("\\shortauthors{{{short}}}\n\n"));
    let title = parts::title(w);
    let funding: String = parts::funding(w)
        .iter()
        .map(|t| format!("\\footnote{{{t}}}"))
        .collect();
    out.push_str(&format!("\\title{{{title}{funding}}}\n\n"));
    for author in &front.authors {
        let orcid = author
            .orcid
            .as_ref()
            .map_or(String::new(), |o| format!("[{}]", w.text(o)));
        out.push_str(&format!("\\author{orcid}{{{}}}\n", w.text(&author.name)));
        let say = parts::Say {
            url: true,
            ..Default::default()
        };
        for note in parts::remarks(w, author, say) {
            out.push_str(&format!("\\altaffiliation{{{note}}}\n"));
        }
        for &i in &author.affiliations {
            let place = w.affiliation(i);
            out.push_str(&format!("\\affiliation{{{place}}}\n"));
        }
        if author.affiliations.is_empty() {
            out.push_str("\\noaffiliation\n");
        }
        out.push('\n');
    }
    // The class prints the addresses in one footnote and wants the
    // corresponding author named on its own.
    for author in front.authors.iter().filter(|a| a.corresponding) {
        out.push_str(&format!(
            "\\correspondingauthor{{{}}}\n",
            w.text(&author.name)
        ));
    }
    let mails: Vec<String> = front
        .authors
        .iter()
        .filter_map(|a| a.email.as_deref())
        .map(|m| w.text(m))
        .collect();
    if !mails.is_empty() {
        out.push_str(&format!("\\email{{{}}}\n", mails.join(", ")));
    }
    out.push('\n');
    out.push_str(&parts::abstract_env(w));
    let keywords = parts::keywords_command(w, " --- ");
    if !keywords.is_empty() {
        out.push_str(&format!("{keywords}\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn mnras(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let short = parts::short_title(w, 45).map_or(String::new(), |s| format!("[{s}]"));
    let title = parts::title(w);
    let funding = parts::funding_thanks(w);
    let mut out = format!("\\title{short}{{{title}{funding}}}\n");
    let count = front.authors.len();
    let mut names = Vec::new();
    for (i, author) in front.authors.iter().enumerate() {
        let mut name = w.text(&author.name);
        if i + 1 < count && count > 2 {
            name.push(',');
        }
        let marks = parts::marks(author);
        if !marks.is_empty() && front.affiliations.len() > 1 {
            name.push_str(&format!("$^{{{marks}}}$"));
        }
        name.push_str(&parts::thanks(w, author, parts::Say::ALL));
        if i + 1 == count && count > 1 {
            name = format!("{} {name}", parts::and(w));
        }
        names.push(name);
    }
    let places: Vec<String> = (0..front.affiliations.len())
        .map(|i| {
            let place = w.affiliation(i);
            if front.affiliations.len() > 1 {
                format!("$^{{{}}}${place}", i + 1)
            } else {
                place
            }
        })
        .collect();
    let mut block = names.join("\n");
    if !places.is_empty() {
        block.push_str(&format!("\n\\\\\n{}", places.join("\\\\\n")));
    }
    let short = parts::short_authors(w);
    out.push_str(&format!("\\author[{short}]{{\n{block}\n}}\n"));
    let date = parts::date(w);
    out.push_str(&format!("\\date{{{date}}}\n\\maketitle\n\n"));
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_env(w, "keywords", " -- "));
    out.push_str(&parts::unplaced(w));
    out
}

fn acs(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    // The class reads the title page from the preamble.
    let mut out = parts::date_comment(w);
    for author in &front.authors {
        out.push_str(&format!("\\author{{{}}}\n", w.text(&author.name)));
        let say = parts::Say {
            orcid: true,
            url: true,
            ..Default::default()
        };
        for note in parts::remarks(w, author, say) {
            out.push_str(&format!("\\altaffiliation{{{note}}}\n"));
        }
        // The class marks everyone with an address as a corresponding author.
        if let Some(email) = &author.email {
            out.push_str(&format!("\\email{{{}}}\n", w.text(email)));
        }
        for (n, &i) in author.affiliations.iter().enumerate() {
            let place = w.affiliation(i);
            let command = if n == 0 {
                "affiliation"
            } else {
                "alsoaffiliation"
            };
            out.push_str(&format!("\\{command}{{{place}}}\n"));
        }
    }
    let title = parts::title(w);
    let funding: String = parts::funding(w)
        .iter()
        .map(|t| format!("\\footnote{{{t}}}"))
        .collect();
    let short = parts::short_title(w, 60).map_or(String::new(), |s| format!("[{s}]"));
    out.push_str(&format!("\\title{short}{{{title}{funding}}}\n"));
    out.push_str(&parts::keywords_command(w, ", "));
    w.title_block(out.trim_end());
    let mut out = parts::abstract_env(w);
    out.push_str(&parts::unplaced(w));
    out
}

fn nature(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = parts::date_comment(w);
    out.push_str(&format!("\\title{{{}}}\n", parts::title(w)));
    let names: Vec<String> = front
        .authors
        .iter()
        .map(|a| {
            let marks = parts::marks(a);
            let mark = if marks.is_empty() {
                marks
            } else {
                format!("$^{{{marks}}}$")
            };
            format!("{}{mark}", w.text(&a.name))
        })
        .collect();
    let names = match names.as_slice() {
        [first @ .., last] if !first.is_empty() => format!("{} \\& {last}", first.join(", ")),
        names => names.concat(),
    };
    out.push_str(&format!("\\author{{{names}}}\n\\maketitle\n\n"));
    let mut places: Vec<String> = (0..front.affiliations.len())
        .map(|i| w.affiliation(i))
        .collect();
    for author in &front.authors {
        let notes = parts::remarks(w, author, parts::Say::ALL);
        if !notes.is_empty() {
            places.push(format!(
                "[] {}: {}",
                w.text(&parts::initials(&author.name)),
                notes.join(" ")
            ));
        }
    }
    if !places.is_empty() {
        let items: String = places
            .iter()
            .map(|p| match p.strip_prefix("[] ") {
                Some(p) => format!(" \\item[] {p}\n"),
                None => format!(" \\item {p}\n"),
            })
            .collect();
        out.push_str(&format!(
            "\\begin{{affiliations}}\n{items}\\end{{affiliations}}\n\n"
        ));
    }
    out.push_str(&parts::abstract_env(w));
    if let Some(keywords) = parts::keywords(w, ", ") {
        out.push_str(&format!("\\noindent\\textbf{{Keywords:}} {keywords}\n\n"));
    }
    for note in parts::funding(w) {
        out.push_str(&format!("\\noindent {note}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn beilstein(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = parts::date_comment(w);
    let title = parts::title(w);
    out.push_str(&format!("\\title{{{title}}}\n"));
    // Starred authors carry the address for letters; the class wants one.
    let starred = front.authors.iter().any(|a| a.corresponding);
    let mut notes = parts::funding(w);
    for author in &front.authors {
        let name = w.text(&author.name);
        let star = author.corresponding || !starred;
        match (&author.email, star) {
            (Some(email), true) => {
                let email = w.text(email);
                out.push_str(&format!("\\author*{{{name}}}{{{email}}}\n"));
            }
            _ => out.push_str(&format!("\\author{{{name}}}\n")),
        }
        for &i in &author.affiliations {
            let place = w.affiliation(i);
            out.push_str(&format!("\\affiliation{{{place}}}\n"));
        }
        let say = parts::Say {
            orcid: true,
            url: true,
            email: !star,
            corresponding: false,
        };
        let rest = parts::remarks(w, author, say);
        if !rest.is_empty() {
            notes.push(format!(
                "{}: {}",
                w.text(&parts::initials(&author.name)),
                rest.join(" ")
            ));
        }
    }
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_command(w, "; "));
    for note in notes {
        out.push_str(&format!("\n\\noindent {note}\n"));
    }
    out.push('\n');
    out.push_str(&parts::unplaced(w));
    out
}

fn quantum(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = format!("\\title{{{}}}\n", parts::title(w));
    let mut funding = parts::funding_thanks(w);
    for author in &front.authors {
        out.push_str(&format!("\\author{{{}}}\n", w.text(&author.name)));
        for &i in &author.affiliations {
            let place = w.affiliation(i);
            out.push_str(&format!("\\affiliation{{{place}}}\n"));
        }
        if let Some(email) = &author.email {
            out.push_str(&format!("\\email{{{}}}\n", w.text(email)));
        }
        if let Some(url) = &author.url {
            out.push_str(&format!("\\homepage{{{}}}\n", crate::tex::url(url)));
        }
        if let Some(orcid) = &author.orcid {
            out.push_str(&format!("\\orcid{{{}}}\n", w.text(orcid)));
        }
        let say = parts::Say {
            corresponding: true,
            ..Default::default()
        };
        let notes = parts::thanks(w, author, say);
        out.push_str(&notes);
        out.push_str(&std::mem::take(&mut funding));
        if !out.ends_with('\n') {
            out.push('\n');
        }
    }
    let date = parts::date(w);
    if !date.is_empty() {
        out.push_str(&format!("\\date{{{date}}}\n"));
    }
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::abstract_env(w));
    if let Some(keywords) = parts::keywords(w, ", ") {
        out.push_str(&format!("\\noindent\\textbf{{Keywords:}} {keywords}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn cmp(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = parts::date_comment(w);
    let title = parts::title(w);
    let funding = parts::funding_thanks(w);
    let short = parts::short_title(w, 60).map_or(String::new(), |s| format!("[{s}]"));
    out.push_str(&format!("\\title{short}{{{title}{funding}}}\n"));
    let names: Vec<String> = front
        .authors
        .iter()
        .map(|a| {
            let mut name = w.text(&a.name);
            if let Some(orcid) = &a.orcid {
                name.push_str(&format!("\\orcid{{{}}}", w.text(orcid)));
            }
            if !a.affiliations.is_empty() {
                let labels: Vec<String> = a
                    .affiliations
                    .iter()
                    .map(|i| format!("label{}", i + 1))
                    .collect();
                name.push_str(&format!("\\refaddr{{{}}}", labels.join(",")));
            }
            let say = parts::Say {
                orcid: false,
                ..parts::Say::ALL
            };
            name + &parts::thanks(w, a, say)
        })
        .collect();
    let short = parts::short_authors(w);
    out.push_str(&format!("\\author[{short}]{{{}}}\n", names.join(",\n  ")));
    let places: String = (0..front.affiliations.len())
        .map(|i| format!("\\addr{{label{}}} {}\n", i + 1, w.affiliation(i)))
        .collect();
    out.push_str(&format!("\\addresses{{%\n{places}}}\n"));
    let keywords = parts::keywords(w, ", ");
    if let Some(keywords) = &keywords {
        out.push_str(&format!("\\Keywords{{{keywords}}}\n"));
    }
    out.push_str("\\maketitle\n\n");
    if let Some(body) = parts::abstract_text(w) {
        let print = if keywords.is_some() {
            "\n\\printkeywords\n"
        } else {
            "\n"
        };
        out.push_str(&format!(
            "\\begin{{abstract}}\n{body}{print}\\end{{abstract}}\n\n"
        ));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn jacow(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = parts::date_comment(w);
    let title = parts::title(w);
    let funding = parts::funding_thanks(w);
    out.push_str(&format!("\\title{{{title}{funding}}}\n"));
    let mut lines = Vec::new();
    for group in parts::groups(&front.authors) {
        let names: Vec<String> = group
            .iter()
            .map(|a| {
                let name = w.text(&parts::initials(&a.name));
                name + &parts::thanks(w, a, parts::Say::ALL)
            })
            .collect();
        let places: Vec<String> = group[0]
            .affiliations
            .iter()
            .map(|&i| w.affiliation(i))
            .collect();
        let mut line = names.join(", ");
        if !places.is_empty() {
            line.push_str(&format!(", {}", places.join("; ")));
        }
        lines.push(line);
    }
    out.push_str(&format!(
        "\\author{{{}}}\n\\maketitle\n\n",
        lines.join(" \\\\\n")
    ));
    out.push_str(&parts::abstract_env(w));
    if let Some(keywords) = parts::keywords(w, ", ") {
        out.push_str(&format!("\\noindent\\textbf{{Keywords:}} {keywords}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}
