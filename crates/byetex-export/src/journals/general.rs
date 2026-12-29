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
        first: OUP_DESCRIPTION,
        // The class has an environment for appendices instead of the command.
        appendix: "\\setcounter{section}{0}\\renewcommand{\\thesection}{\\Alph{section}}",
        words: FIGURE,
        front: oup,
        ..BASE
    },
    Journal {
        id: "tugboat",
        name: "TUGboat",
        publisher: "TeX Users Group",
        class: "ltugboat",
        columns: 2,
        bib_style: "tugboat",
        // Prints the addresses.
        setup: &["\\AtEndDocument{\\makesignature}"],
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
    // Its own copy for the PDF's data chokes on commands.
    let bare = if w.journal.class == "tufte-handout" && title.contains(['\\', '$']) {
        let words = w.text(&parts::text_of(&front.title));
        format!("[{{{}}}]", w.keep_case(words))
    } else {
        String::new()
    };
    let mut out = format!("\\title{bare}{{{title}{funding}}}\n");
    let before = front.thanks.len();
    let notes = parts::thanks_behind(w, parts::Say::ALL, before, "\\textsuperscript{,}");
    if front.affiliations.is_empty() {
        let names: Vec<String> = front
            .authors
            .iter()
            .zip(notes)
            .map(|(a, note)| w.name(&a.name) + &note)
            .collect();
        out.push_str(&format!("\\author{{{}}}\n", {
            // Its sidenotes do not work in the table that `\and` starts.
            if w.journal.class == "tufte-handout" {
                parts::enumerate(w, &names)
            } else {
                names.join(" \\and\n")
            }
        }));
    } else {
        w.need("authblk");
        let several = front.affiliations.len() > 1;
        for (author, note) in front.authors.iter().zip(notes) {
            let marks = parts::marks(author);
            let marks = if marks.is_empty() || !several {
                String::new()
            } else {
                format!("[{marks}]")
            };
            let name = w.name(&author.name);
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
    out.push_str(&format!("\\date{{{date}}}\n"));
    // Its sidenotes would count these notes together with those of the text.
    out.push_str(match w.journal.class == "tufte-handout" && out.contains("\\thanks{") {
        true => "{\\renewcommand{\\thefootnote}{\\fnsymbol{footnote}}\\maketitle}\n\\setcounter{footnote}{0}\n\n",
        false => "\\maketitle\n\n",
    });
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_line(w));
    out.push_str(&parts::unplaced(w));
    out
}

fn oup(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::from(
        "\\journaltitle{} % TODO: name of the journal\n\\copyrightyear{} % TODO\n\\appnotes{Paper}\n",
    );
    let short = parts::short_title(w, 50).map_or(String::new(), |s| format!("[{s}]"));
    out.push_str(&format!("\\title{short}{{{}}}\n", parts::title(w)));
    let mut notes = parts::notes(w);
    let say = parts::Say {
        email: false,
        corresponding: false,
        ..parts::Say::ALL
    };
    notes.extend(parts::all_named_notes(w, say));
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
        let name = w.name(&author.name);
        out.push_str(&format!("\\author{marks}{{{name}}}\n"));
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
            ("street", a.address.as_ref()),
            ("", a.city.as_ref()),
            ("postcode", a.postcode.as_ref()),
            ("state", a.region.as_ref()),
            ("country", a.country.as_ref()),
        ]
        .into_iter()
        .filter_map(|(k, v)| {
            let v = w.text(v?);
            // The class has no command for a city.
            Some(if k.is_empty() {
                v
            } else {
                format!("\\{k}{{{v}}}")
            })
        })
        .collect();
        if !place.is_empty() {
            fields.push(format!("\\orgaddress{{{}}}", place.join(", ")));
        }
        out.push_str(&format!("\\address[{}]{{{}}}\n", i + 1, fields.join(", ")));
    }
    let mails = |w: &mut Writer, to: bool| -> Vec<String> {
        let authors = front.authors.iter().filter(|a| a.corresponding == to);
        authors
            .filter_map(|a| a.email.as_deref())
            .map(|m| format!("\\href{{mailto:{}}}{{{}}}", crate::tex::url(m), w.text(m)))
            .collect()
    };
    if front.authors.iter().any(|a| a.corresponding) {
        let word = parts::corresponding(w);
        let mails = mails(w, true).join(", ");
        out.push_str(&format!("\\corresp[$\\ast$]{{{word}. {mails}}}\n"));
    }
    let others = mails(w, false).join(", ");
    if !others.is_empty() {
        let word = parts::mail_word(w);
        out.push_str(&format!("\\corresp{{{word}{others}}}\n"));
    }
    // The class wants one, even an empty one.
    let body = parts::abstract_text(w).unwrap_or_default();
    // The command takes no `\par`.
    let body = body.replace("\n\n", "\n\\endgraf\n");
    out.push_str(&format!("\\abstract{{{body}}}\n"));
    out.push_str(&parts::keywords_command(w, ", "));
    out.push_str("\\maketitle\n\n");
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
    let mut out = String::new();
    out.push_str(&format!("\\title{short}{{{}}}\n", parts::title(w)));
    let mut notes = parts::notes(w);
    let say = parts::Say {
        corresponding: true,
        ..Default::default()
    };
    notes.extend(parts::all_named_notes(w, say));
    for author in &front.authors {
        out.push_str(&format!("\\author{{{}}}\n", w.name(&author.name)));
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
            out.push_str(&format!("\\netaddress{{{}}}\n", crate::tex::url(email)));
        }
        if let Some(url) = &author.url {
            out.push_str(&format!("\\personalURL{{{}}}\n", crate::tex::url(url)));
        }
        if let Some(orcid) = &author.orcid {
            out.push_str(&format!("\\ORCID{{{}}}\n", w.text(orcid)));
        }
    }
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_line(w));
    for note in notes {
        out.push_str(&format!("\\noindent {note}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

/// The class forgets the list that every LaTeX class has.
const OUP_DESCRIPTION: &str = "\\newenvironment{description}{\\list{}{\\labelsep.5em\\labelwidth0pt \\itemindent-\\leftmargin\\def\\makelabel##1{\\hspace\\labelsep\\normalfont\\bfseries ##1}}}{\\endlist}";
