//! Astronomy, chemistry, biology, physics outside APS and AIP.

use super::{parts, word, Citations, Journal, Words, BASE};
use crate::ir::Block;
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
        // The class has a `proof` of its own.
        clashes: &["amsthm"],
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
        id: "quantum",
        name: "Quantum",
        publisher: "Verein zur Förderung des Open Access Publizierens in den Quantenwissenschaften",
        class: "quantumarticle",
        options: "a4paper,twocolumn,11pt",
        // The class stops without this line.
        first: "\\pdfoutput=1",
        columns: 2,
        // `quantum.bst` stops LaTeX at every entry without a DOI or address.
        bib_style: "unsrtnat",
        citations: Citations::Natbib { author_year: false },
        natbib: "numbers,sort&compress",
        // It loads hyperref too, but so late that other packages complain.
        provides: &["caption", "etoolbox", "geometry"],
        words: FIG_ALWAYS,
        front: quantum,
        ..BASE
    },
];

fn aas(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::new();
    if let Some(short) = parts::short_title(w, 60) {
        out.push_str(&format!("\\shorttitle{{{short}}}\n"));
    }
    let short = parts::short_authors(w);
    out.push_str(&format!("\\shortauthors{{{short}}}\n\n"));
    let title = parts::title(w);
    // Text after the title would land above it.
    let mut notes = parts::notes(w);
    notes.extend(front.unplaced.iter().map(|t| w.inlines(t)));
    let funding: String = notes.iter().map(|t| format!("\\footnote{{{t}}}")).collect();
    out.push_str(&format!("\\title{{{title}{funding}}}\n\n"));
    for author in &front.authors {
        let orcid = author
            .orcid
            .as_ref()
            .map_or(String::new(), |o| format!("[{}]", w.text(o)));
        out.push_str(&format!("\\author{orcid}{{{}}}\n", w.name(&author.name)));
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
    out.push_str(&parts::history(w));
    // The class prints the addresses in one footnote and wants the
    // corresponding author named on its own.
    for author in front.authors.iter().filter(|a| a.corresponding) {
        out.push_str(&format!(
            "\\correspondingauthor{{{}}}\n",
            w.name(&author.name)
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
    } else {
        out.push_str("% TODO: \\keywords{} from https://astrothesaurus.org\n\n");
    }
    // The class prints all this when it meets the first section.
    if !matches!(paper.body.first(), Some(Block::Heading { level: 1, .. })) {
        out.push_str(
            "% What the class does at the first section, which is not here.\n\
             \\makeatletter\\let\\doauthor\\olddoauthor\\let\\allauthors\\oldallauthors\n\
             \\maketitle\\twocolumngrid\\global\\@firstsectionfalse\\makeatother\n\n",
        );
    }
    out
}

/// Ends a line behind a comma or semicolon before it gets longer than `most`.
fn in_lines(text: &str, most: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for part in text.split_inclusive([',', ';']) {
        let long = part.chars().count();
        if used > 0 && used + long > most {
            out.push_str("\\\\\n");
            out.push_str(part.trim_start());
            used = 0;
        } else {
            out.push_str(part);
        }
        used += long;
    }
    out
}

fn mnras(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let title = parts::title(w);
    let funding = parts::funding_thanks(w);
    // Without a short title the running head repeats the notes too.
    let short = parts::short_title(w, 45).or_else(|| {
        let clear = !funding.is_empty() && !title.contains([']', '\\']);
        clear.then(|| title.clone())
    });
    let short = short.map_or(String::new(), |s| format!("[{s}]"));
    let mut out = format!("\\title{short}{{{title}{funding}}}\n");
    let count = front.authors.len();
    let mut names: Vec<String> = Vec::new();
    // The class ends no line of this block by itself.
    let mut used = 0;
    let before = front.thanks.len();
    let notes = parts::thanks_behind(w, parts::Say::ALL, before, "$^{,}$");
    for (i, (author, note)) in front.authors.iter().zip(notes).enumerate() {
        let mut name = w.name(&author.name);
        if i + 1 < count && count > 2 {
            name.push(',');
        }
        let marks = parts::marks(author);
        if !marks.is_empty() && front.affiliations.len() > 1 {
            name.push_str(&format!("$^{{{marks}}}$"));
        }
        name.push_str(&note);
        if i + 1 == count && count > 1 {
            name = format!("{} {name}", parts::and(w));
        }
        let long = author.name.chars().count() + marks.chars().count() + 2;
        if used > 0 && used + long > 80 {
            name = format!("\\newauthor\n{name}");
            used = 0;
        }
        used += long;
        names.push(name);
    }
    let places: Vec<String> = (0..front.affiliations.len())
        .map(|i| {
            let place = in_lines(&w.affiliation(i), 110);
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
    if block.is_empty() {
        block.push('~');
    }
    let short = parts::short_authors(w);
    out.push_str(&format!("\\author[{short}]{{\n{block}\n}}\n"));
    let mut date = parts::date(w);
    if !front.history.is_empty() {
        // `Accepted XXX. Received YYY`, as the class asks for it.
        let mut steps = front.history.clone();
        steps.reverse();
        let steps = steps.iter().map(|s| format!("{:?} {}", s.stage, s.date));
        date = w.text(&steps.collect::<Vec<_>>().join(". "));
    }
    let todo = if date.trim().is_empty() {
        " % TODO: Accepted \\ldots. Received \\ldots"
    } else {
        ""
    };
    out.push_str(&format!("\\date{{{date}}}{todo}\n\\maketitle\n\n"));
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_env(w, "keywords", " -- "));
    out.push_str(&parts::unplaced(w));
    out
}

fn acs(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    // The class reads the title page from the preamble.
    let mut out = String::new();
    for author in &front.authors {
        out.push_str(&format!("\\author{{{}}}\n", w.name(&author.name)));
        let say = parts::Say {
            orcid: true,
            url: true,
            ..Default::default()
        };
        // The class has room for one note per author.
        let notes = parts::remarks(w, author, say);
        if !notes.is_empty() {
            out.push_str(&format!("\\altaffiliation{{{}}}\n", notes.join(" ")));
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
    let funding: String = parts::notes(w)
        .iter()
        .map(|t| format!("\\footnote{{{t}}}"))
        .collect();
    let short = parts::short_title(w, 60).map_or(String::new(), |s| format!("[{s}]"));
    out.push_str(&format!("\\title{short}{{{title}{funding}}}\n"));
    let keywords = parts::keywords_command(w, ", ");
    if !keywords.is_empty() {
        w.setup.push("\\setkeys{acs}{keywords=true}".into());
        out.push_str(&keywords);
    }
    if front.authors.iter().all(|a| a.email.is_none()) {
        out.push_str(
            "% TODO: ACS asks for the corresponding author's \\email{} after \\author{}\n",
        );
    }
    w.title_block(out.trim_end());
    let mut out = parts::abstract_env(w);
    out.push_str("% TODO: ACS asks for a graphic here: \\begin{tocentry}...\\end{tocentry}\n\n");
    out.push_str(&parts::unplaced(w));
    out
}

fn nature(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::new();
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
            format!("{}{mark}", w.name(&a.name))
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
    for note in parts::all_named_notes(w, parts::Say::ALL) {
        places.push(format!("[] {note}"));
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
    out.push_str(&parts::keywords_line(w));
    for note in parts::notes(w) {
        out.push_str(&format!("\\noindent {note}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn quantum(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    // The class loads it so late that other packages complain.
    w.need("hyperref");
    let title = parts::title(w);
    if !title.is_ascii() || title.contains(['\\', '$']) {
        w.option("allowfontchangeintitle");
    }
    let mut out = format!("\\title{{{title}}}\n");
    let mut funding = parts::funding_thanks(w);
    for author in &front.authors {
        out.push_str(&format!("\\author{{{}}}\n", w.name(&author.name)));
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
        // The class prints each author's notes behind the name, in one place.
        let notes = parts::remarks(w, author, say);
        if !notes.is_empty() {
            out.push_str(&format!("\\thanks{{{}}}", notes.join(" ")));
        }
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
    out.push_str(&parts::keywords_line(w));
    out.push_str(&parts::unplaced(w));
    out
}
