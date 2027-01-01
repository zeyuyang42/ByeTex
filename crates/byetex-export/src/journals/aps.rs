//! REVTeX 4.2: American Physical Society and AIP Publishing.

use super::{parts, word, Citations, Journal, Words, BASE};
use crate::lower::front::words;
use crate::write::Writer;

/// The letter journals and most of AIP print section headings without numbers,
/// and then `\ref` prints nothing at all.
const NUMBERS: Option<&str> = Some("\\setcounter{secnumdepth}{3}");

/// `nofootinbib` in the options below keeps footnotes on their page. Otherwise
/// they go through BibTeX, which takes an extra run and breaks displays.
const REVTEX: Journal = Journal {
    class: "revtex4-2",
    columns: 2,
    citations: Citations::Natbib { author_year: false },
    // The class picks the style for the journal.
    bib_style: "",
    provides: &["natbib", "url"],
    clashes: &["caption", "subcaption", "cite"],
    references_last: true,
    front,
    ..BASE
};

const APS: Journal = Journal {
    publisher: "APS",
    words: Words {
        figure: word("Fig.", "Figure"),
        table: word("Table", "Table"),
        section: word("Sec.", "Section"),
        equation: word("Eq.", "Equation"),
    },
    ..REVTEX
};

const AIP: Journal = Journal {
    publisher: "AIP",
    words: Words {
        figure: word("Fig.", "Figure"),
        table: word("Table", "Table"),
        section: word("Sec.", "Section"),
        equation: word("Eq.", "Equation"),
    },
    section_numbers: NUMBERS,
    ..REVTEX
};

pub static JOURNALS: &[Journal] = &[
    Journal {
        id: "prl",
        name: "Physical Review Letters",
        options: "aps,prl,reprint,nofootinbib",
        section_numbers: NUMBERS,
        ..APS
    },
    Journal {
        id: "pra",
        name: "Physical Review A",
        options: "aps,pra,reprint,nofootinbib",
        ..APS
    },
    Journal {
        id: "prb",
        name: "Physical Review B",
        options: "aps,prb,reprint,nofootinbib",
        ..APS
    },
    Journal {
        id: "prc",
        name: "Physical Review C",
        options: "aps,prc,reprint,nofootinbib",
        ..APS
    },
    Journal {
        id: "prd",
        name: "Physical Review D",
        options: "aps,prd,reprint,nofootinbib",
        ..APS
    },
    Journal {
        id: "pre",
        name: "Physical Review E",
        options: "aps,pre,reprint,nofootinbib",
        ..APS
    },
    Journal {
        id: "prx",
        name: "Physical Review X",
        options: "aps,prx,reprint,nofootinbib",
        ..APS
    },
    Journal {
        id: "prapplied",
        name: "Physical Review Applied",
        options: "aps,prapplied,reprint,nofootinbib",
        ..APS
    },
    Journal {
        id: "prmaterials",
        name: "Physical Review Materials",
        options: "aps,prmaterials,reprint,nofootinbib",
        ..APS
    },
    Journal {
        id: "prfluids",
        name: "Physical Review Fluids",
        options: "aps,prfluids,reprint,nofootinbib",
        ..APS
    },
    Journal {
        id: "rmp",
        name: "Reviews of Modern Physics",
        options: "aps,rmp,reprint,nofootinbib",
        citations: Citations::Natbib { author_year: true },
        ..APS
    },
    Journal {
        id: "apl",
        name: "Applied Physics Letters",
        options: "aip,apl,reprint,nofootinbib",
        ..AIP
    },
    Journal {
        id: "jap",
        name: "Journal of Applied Physics",
        options: "aip,jap,reprint,nofootinbib",
        ..AIP
    },
    Journal {
        id: "jcp",
        name: "The Journal of Chemical Physics",
        options: "aip,jcp,reprint,nofootinbib",
        ..AIP
    },
    Journal {
        id: "rsi",
        name: "Review of Scientific Instruments",
        options: "aip,rsi,reprint,nofootinbib",
        ..AIP
    },
    Journal {
        id: "pof",
        name: "Physics of Fluids",
        options: "aip,pof,reprint,nofootinbib",
        ..AIP
    },
    Journal {
        id: "pop",
        name: "Physics of Plasmas",
        options: "aip,pop,reprint,nofootinbib",
        ..AIP
    },
];

/// Whether a note is a short line about the paper that names no person's part.
fn alone(line: &str) -> bool {
    line.chars().count() < 100
        && (words::is_dedication(line) || words::is_about_version(line) || words::is_version(line))
}

/// The notes about the paper: those that name one author, for that author;
/// the others as `\thanks`; and a dedication or a line about the version, which
/// the class prints on a line of its own in place of a missing date.
fn shared_notes(w: &mut Writer) -> (Vec<(String, String)>, String, Option<String>) {
    let front = &w.paper.front;
    let mut own = Vec::new();
    let mut funding = String::new();
    let mut dedication = None;
    for line in &front.thanks {
        let said = parts::text_of(line);
        let note = parts::note(w, line);
        if note.is_empty() {
            continue;
        }
        // `Funding Ann Bee: supported by …`
        let head = said.split_once(':').map_or("", |(head, _)| head);
        let mut named = front.authors.iter().filter(|a| said.contains(&a.name));
        let named = match (named.next(), named.next()) {
            (Some(a), None) if head.trim_end().ends_with(&a.name) => Some(a),
            _ => None,
        };
        if let Some(author) = named {
            own.push((author.name.clone(), note));
        } else if front.date.is_empty() && dedication.is_none() && alone(&said) {
            dedication = Some(note.trim_end_matches('.').to_string());
        } else {
            funding.push_str(&format!("\\thanks{{{note}}}"));
        }
    }
    (own, funding, dedication)
}

fn front(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    if parts::shares(&front.authors) {
        // Otherwise a shared address is printed again under every group.
        w.option("superscriptaddress");
    }
    if paper.bib.is_empty() {
        // The class would set the notes behind the references.
        w.option("nobibnotes");
    }
    let mut out = format!("\\title{{{}}}\n\n", parts::title(w));
    let (own, mut funding, dedication) = shared_notes(w);
    // The words of the journals themselves, where the paper has none.
    let contact = match (w.lang(), &front.wording.corresponding) {
        ("en", None) => "Contact author".to_string(),
        _ => parts::corresponding(w),
    };
    let colon = parts::colon(w);
    // Written alike for all, or the class prints it twice.
    let bare = |n: &str| {
        words::says_equal(n) && !n.trim_end_matches('.').contains(". ") && !n.ends_with("..")
    };
    let notes = |a: &crate::ir::Author| a.note.as_ref().map(parts::text_of).unwrap_or_default();
    let equal = |a: &crate::ir::Author| a.equal_contribution || bare(&notes(a));
    let mailed = front.authors.iter().any(|a| a.email.is_some() && equal(a));
    for author in &front.authors {
        out.push_str(&format!("\\author{{{}}}\n", w.name(&author.name)));
        // The class prints a note that two authors share once, with one mark.
        let say = parts::Say::default();
        let notes = parts::remarks(w, author, say);
        let last = notes.len().saturating_sub(1);
        for (i, note) in notes.iter().enumerate() {
            // The class goes on with a semicolon.
            let more = i < last || author.email.is_some();
            let short = bare(note);
            let note = match note
                .strip_suffix('.')
                .filter(|n| (more || mailed) && short && !n.ends_with('.'))
            {
                Some(bare) => bare,
                None => note,
            };
            out.push_str(&format!("\\altaffiliation{{{note}}}\n"));
        }
        if let Some(email) = &author.email {
            let word = if author.corresponding {
                format!("[{contact}{colon} ]")
            } else {
                String::new()
            };
            out.push_str(&format!("\\email{word}{{{}}}\n", w.text(email)));
        } else if author.corresponding {
            out.push_str(&format!("\\altaffiliation{{{contact}.}}\n"));
        }
        if let Some(url) = &author.url {
            out.push_str(&format!("\\homepage{{{}}}\n", crate::tex::url(url)));
        }
        if let Some(orcid) = &author.orcid {
            out.push_str(&format!(
                "\\homepage[ORCID: ]{{https://orcid.org/{}}}\n",
                w.text(orcid)
            ));
        }
        if !funding.is_empty() {
            out.push_str(&std::mem::take(&mut funding));
            out.push('\n');
        }
        for (_, note) in own.iter().filter(|(name, _)| *name == author.name) {
            out.push_str(&format!("\\thanks{{{note}}}\n"));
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
    let date = parts::date(w);
    // An empty date would print "(Dated:)".
    let none = match date.is_empty() {
        true => format!("[{}]", dedication.unwrap_or_default()),
        false => String::new(),
    };
    out.push_str(&format!("\\date{none}{{{date}}}\n"));
    out.push_str(&parts::history(w));
    out.push('\n');
    out.push_str(&parts::abstract_env(w));
    let keywords = parts::keywords_command(w, ", ");
    if !keywords.is_empty() {
        w.option("showkeys");
        out.push_str(&keywords);
    }
    let (pacs, rest) = parts::codes(w, parts::PACS);
    if let Some(pacs) = pacs {
        w.option("showpacs");
        out.push_str(&format!("\\pacs{{{pacs}}}\n"));
    }
    out.push_str("\\maketitle\n\n");
    out.push_str(&rest);
    out
}
