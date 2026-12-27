//! acmart. Without a conference in the paper, the `nonacm` option leaves out
//! everything only ACM can fill in (rights, DOI, conference).

use super::parts::Note;
use super::{parts, word, Citations, Journal, Words, BASE};
use crate::ir::{Event, Inlines};
use crate::lower::front::words;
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
        options: "acmsmall",
        ..ACM
    },
    Journal {
        id: "acm-large",
        name: "ACM journals, large format (PACMHCI, POMACS, …)",
        options: "acmlarge",
        ..ACM
    },
    Journal {
        id: "acm-tog",
        name: "ACM Transactions on Graphics",
        options: "acmtog,pbalance",
        columns: 2,
        ..ACM
    },
    Journal {
        id: "acm-sigconf",
        name: "ACM conferences (SIGCONF)",
        options: "sigconf,pbalance",
        columns: 2,
        ..ACM
    },
    Journal {
        id: "acm-sigplan",
        name: "ACM SIGPLAN conferences",
        options: "sigplan,pbalance",
        columns: 2,
        ..ACM
    },
    Journal {
        id: "acm-review",
        name: "ACM manuscript for review, one column with line numbers",
        options: "manuscript,review",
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
            // ACM insists on an affiliation for every author.
            no_country(w);
            out.push_str("\\affiliation{\\nocountry} % TODO: institution, city and country\n");
        }
        if let Some(email) = &author.email {
            out.push_str(&format!("\\email{{{}}}\n", w.text(email)));
        }
        out.push('\n');
    }
    if front.authors.len() > 2 {
        let short = parts::surnames(w);
        out.push_str(&format!("\\renewcommand{{\\shortauthors}}{{{short}}}\n\n"));
    }
    for note in parts::notes(w) {
        // The class adds the full stop.
        out.push_str(&format!("\\thanks{{{}}}\n", note.trim_end_matches('.')));
    }
    if front.anonymous {
        w.option("anonymous");
    }
    out.push_str(&parts::history(w));
    if let Some(number) = front.asides.iter().find_map(|l| words::submission(l)) {
        out.push_str(&format!("\\acmSubmissionID{{{number}}}\n"));
    }
    let (concepts, mut rest) = concepts(&front.unplaced);
    // The journals' own formats print no conference.
    let conference = ["sigconf", "sigplan", "manuscript"];
    let conference = conference.iter().any(|o| w.journal.options.contains(o));
    let event = front.event.as_ref();
    // A paper that was in this class before brings such lines along.
    let own = w.paper.own.as_ref();
    let brings = |command: &str| {
        own.is_some_and(|own| own.lines(w.journal).any(|line| line.contains(command)))
    };
    let has_event = brings("\\acmConference") || brings("\\acmJournal");
    let has_concepts = brings("\\ccsdesc");
    match event.filter(|e| conference && !e.name.is_empty()) {
        Some(event) => {
            out.push_str(&rights(w, event));
            // The class prints these lines itself.
            rest.retain(|line| {
                let line = parts::text_of(line);
                ![&event.name, &event.short, &event.doi]
                    .iter()
                    .any(|e| !e.is_empty() && line.contains(e.as_str()))
                    && !line.starts_with("ACM Reference Format")
                    && !line.starts_with("Permission to make digital")
            });
        }
        None if has_event => {}
        None => {
            w.option("nonacm");
            if has_concepts || !concepts.is_empty() {
                out.push_str("\\settopmatter{printccs=true}\n");
            }
        }
    }
    out.push_str(&parts::abstract_env(w));
    if concepts.is_empty() && !has_concepts {
        out.push_str(
            "% TODO: ACM asks for concepts from https://dl.acm.org/ccs, for example\n\
             % \\ccsdesc[500]{Software and its engineering~Compilers}\n",
        );
    }
    for (weight, general, special) in concepts {
        let concept = [general, special].map(|c| w.text(&c));
        let concept = concept.join("~");
        let concept = concept.trim_end_matches('~');
        out.push_str(&format!("\\ccsdesc[{weight}]{{{concept}}}\n"));
    }
    out.push_str(&parts::keywords_command(w, ", "));
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::spelled(w, &rest));
    out
}

/// The class stops where a country is missing, and prints a comma for an empty
/// one.
fn no_country(w: &mut Writer) {
    w.define(
        "\\newcommand{\\nocountry}\
         {\\expandafter\\global\\csname @ACM@countrypresenttrue\\endcsname}",
    );
}

/// What ACM prints below the first column about rights and the conference.
fn rights(w: &mut Writer, event: &Event) -> String {
    let mut out =
        String::from("\\setcopyright{acmlicensed} % TODO: ACM's rights form says which\n");
    if !event.year.is_empty() {
        let year = w.text(&event.year);
        out.push_str(&format!("\\copyrightyear{{{year}}}\n\\acmYear{{{year}}}\n"));
    }
    let mut date = event.date.clone();
    if !date.contains(&event.year) {
        date = format!("{date}, {}", event.year);
    }
    // The class says `In Proceedings of` itself.
    let name = event.name.trim_start_matches("Proceedings of ").to_string();
    let [name, short, date, place, isbn] =
        [&name, &event.short, &date, &event.place, &event.isbn].map(|f| w.text(f));
    let short = if short.is_empty() {
        name.clone()
    } else {
        short
    };
    out.push_str(&format!(
        "\\acmConference[{short}]{{{name}}}{{{date}}}{{{place}}}\n\\acmISBN{{{isbn}}}\n"
    ));
    let doi = event.doi.trim_start_matches("https://doi.org/");
    out.push_str(&format!("\\acmDOI{{{}}}\n\n", w.text(doi)));
    out
}

/// ACM's concepts with their weight, and the lines that are none.
fn concepts(lines: &[Inlines]) -> (Vec<(u16, String, String)>, Vec<Inlines>) {
    let mut found = Vec::new();
    let mut rest = Vec::new();
    for line in lines {
        let text = parts::text_of(line);
        let bare = text.trim();
        // `[500]Computer systems~Widgets`, as given to the template.
        if bare.starts_with("[500]") || bare.starts_with("[300]") || bare.starts_with("[100]") {
            for part in bare.split('[').filter(|p| !p.is_empty()) {
                let (weight, concept) = part.split_once(']').unwrap_or(("500", part));
                let (general, special) = concept.split_once('~').unwrap_or((concept, ""));
                let special = special.trim_matches([' ', ';', '.']);
                let weight = weight.parse().unwrap_or(500);
                found.push((weight, general.trim().into(), special.into()));
            }
            continue;
        }
        let head = bare.to_lowercase();
        let Some(list) = head
            .starts_with("ccs concepts")
            .then(|| bare.get("ccs concepts".len()..))
            .flatten()
            .map(|l| l.trim_start_matches([' ', ':', '.', '—']))
            .filter(|l| !l.is_empty())
        else {
            rest.push(line.clone());
            continue;
        };
        let mut emph = String::new();
        parts::emphasised(line, &mut emph);
        for part in list.split('•').filter(|p| !p.trim().is_empty()) {
            let part = part.trim_matches([' ', ';', '.']);
            let (general, specials) = part.split_once('→').unwrap_or((part, ""));
            for special in specials.split(';') {
                let special = special.trim();
                let weight = if !special.is_empty() && emph.contains(special) {
                    300
                } else {
                    500
                };
                found.push((weight, general.trim().into(), special.into()));
            }
        }
    }
    (found, rest)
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
        None => {
            no_country(w);
            format!("\\affiliation{{%\n{out}  \\nocountry % TODO: \\country{{}}\n}}\n")
        }
    }
}
