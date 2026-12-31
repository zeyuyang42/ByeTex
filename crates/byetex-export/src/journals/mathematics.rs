//! Mathematics and theoretical computer science.

use super::parts::Note;
use super::{parts, word, Citations, Journal, Words, BASE};
use crate::write::Writer;

const AMS_PACKAGES: &[&str] = &["amsfonts", "amsmath", "amsthm"];

const AMS: Journal = Journal {
    publisher: "AMS",
    bib_style: "amsplain",
    provides: AMS_PACKAGES,
    words: Words {
        figure: word("Figure", "Figure"),
        table: word("Table", "Table"),
        section: word("Section", "Section"),
        // AMS journals write a bare `(3)`.
        equation: word("", "Equation"),
    },
    front: ams,
    ..BASE
};

pub static JOURNALS: &[Journal] = &[
    Journal {
        id: "ams",
        name: "AMS journals (Proceedings, Transactions, …) and many others",
        class: "amsart",
        ..AMS
    },
    Journal {
        id: "ams-proceedings",
        name: "AMS proceedings volumes",
        class: "amsproc",
        ..AMS
    },
    Journal {
        id: "annals",
        name: "Annals of Mathematics",
        publisher: "Princeton University",
        class: "aomart",
        bib_style: "aomplain",
        provides: &["amsfonts", "amsmath", "amsthm", "fancyhdr", "hyperref"],
        front: annals,
        ..AMS
    },
    Journal {
        id: "israel",
        name: "Israel Journal of Mathematics",
        publisher: "Hebrew University Magnes Press",
        class: "ijmart",
        bib_style: "ijmart",
        provides: &["amsfonts", "amsmath", "amsthm", "fancyhdr"],
        ..AMS
    },
    Journal {
        id: "smf",
        name: "Société mathématique de France (Bulletin, Astérisque, …)",
        publisher: "SMF",
        class: "smfart",
        bib_style: "smfplain",
        provides: &["amsfonts", "amsmath", "amsthm", "multicol"],
        front: smf,
        ..AMS
    },
    Journal {
        id: "jmlr",
        name: "Journal of Machine Learning Research",
        publisher: "JMLR",
        class: "jmlr",
        // The class names its style itself.
        bib_style: "",
        citations: Citations::Natbib { author_year: true },
        provides: &[
            "algorithm2e",
            "amsmath",
            "amssymb",
            "graphicx",
            "hyperref",
            "natbib",
            "url",
            "xcolor",
        ],
        clashes: &["algorithm", "amsthm", "subcaption", "subfig", "caption"],
        theorems: &[
            "theorem",
            "axiom",
            "conjecture",
            "corollary",
            "definition",
            "example",
            "lemma",
            "proof",
            "proposition",
            "remark",
        ],
        words: Words {
            figure: word("Figure", "Figure"),
            table: word("Table", "Table"),
            section: word("Section", "Section"),
            equation: word("Equation", "Equation"),
        },
        front: jmlr,
        ..BASE
    },
];

/// `\author`, `\address`, `\email`, … as every amsart relative reads them.
fn ams_authors(w: &mut Writer, orcid: bool) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::new();
    // The names share one line above the left pages.
    let room = 60;
    let width = |names: Vec<String>| -> usize { names.iter().map(|n| n.chars().count() + 2).sum() };
    let full = width(front.authors.iter().map(|a| a.name.clone()).collect());
    let short = width(front.authors.iter().map(parts::initials).collect());
    for (n, author) in front.authors.iter().enumerate() {
        let name = w.name(&author.name);
        out.push_str(&if full > room && short <= room {
            format!("\\author[{}]{{{name}}}\n", parts::short_name(w, author))
        } else {
            format!("\\author{{{name}}}\n")
        });
        for &i in &author.affiliations {
            // A shared address is printed once, with the names it belongs to.
            let owners: Vec<usize> = front
                .authors
                .iter()
                .enumerate()
                .filter(|(_, a)| a.affiliations.contains(&i))
                .map(|(k, _)| k)
                .collect();
            if owners.first() != Some(&n) {
                continue;
            }
            let place = w.affiliation(i);
            if owners.len() > 1 {
                let names: Vec<String> = owners
                    .iter()
                    .map(|&k| parts::short_name(w, &front.authors[k]))
                    .collect();
                out.push_str(&format!("\\address[{}]{{{place}}}\n", names.join(", ")));
            } else {
                out.push_str(&format!("\\address{{{place}}}\n"));
            }
        }
        if let Some(email) = &author.email {
            out.push_str(&format!("\\email{{{}}}\n", w.text(email)));
        }
        if let Some(url) = &author.url {
            out.push_str(&format!("\\urladdr{{{}}}\n", crate::tex::url(url)));
        }
        if let (Some(id), true) = (&author.orcid, orcid) {
            out.push_str(&format!("\\orcid{{{}}}\n", w.text(id)));
        }
    }
    if full > room && short > room {
        let short = parts::short_authors(w);
        out.push_str(&format!("\\renewcommand{{\\shortauthors}}{{{short}}}\n"));
    }
    let say = parts::Say {
        orcid: !orcid,
        corresponding: true,
        ..Default::default()
    };
    for note in parts::all_named_notes(w, say) {
        out.push_str(&format!("\\thanks{{{note}}}\n"));
    }
    out
}

/// `\thanks{…}` for a class that expands the note.
fn whole_thanks(note: &str) -> String {
    if note.contains('\\') || !note.is_ascii() {
        format!("\\thanks{{\\unexpanded{{{note}}}}}")
    } else {
        format!("\\thanks{{{note}}}")
    }
}

fn ams_title(w: &mut Writer) -> String {
    let short = parts::short_title(w, 60).map_or(String::new(), |s| format!("[{s}]"));
    format!("\\title{short}{{{}}}\n", parts::title(w))
}

/// The end of the title page, and what the class has no place for.
fn ams_end(w: &mut Writer) -> (String, String) {
    let mut out = String::new();
    let date = parts::date(w);
    let notes = if w.journal.class == "amsproc" {
        // The class prints no date.
        parts::notes(w)
    } else {
        if !date.is_empty() {
            out.push_str(&format!("\\date{{{date}}}\n"));
        }
        parts::funding(w)
    };
    for note in notes {
        out.push_str(&format!("\\thanks{{{note}}}\n"));
    }
    let (codes, rest) = parts::codes(w, parts::MSC);
    out.push_str(&match codes {
        Some(codes) => format!("\\subjclass[2020]{{{codes}}}\n"),
        None => "% \\subjclass[2020]{} % TODO: AMS subject codes, https://msc2020.org\n".into(),
    });
    out.push_str(&parts::keywords_command(w, ", "));
    out.push('\n');
    (out, rest)
}

fn ams(w: &mut Writer) -> String {
    let mut out = ams_title(w);
    out.push_str(&ams_authors(w, false));
    let (end, rest) = ams_end(w);
    out.push_str(&end);
    out.push_str(&parts::abstract_env(w));
    out.push_str("\\maketitle\n\n");
    if w.journal.class == "ijmart" {
        let first = w.paper.front.authors.first();
        if first.is_some_and(|a| !a.name.starts_with(|c: char| c.is_ascii())) {
            w.need("etoolbox");
            w.define(
                "\\makeatletter\\patchcmd{\\@setauthors}{\\if\\authors}{\\ifx\\authors}{}{}\\makeatother \
                 % else no address is printed where the first name begins with an accent",
            );
        }
        out.push_str(&parts::keywords_line(w));
    }
    out.push_str(&rest);
    out
}

fn annals(w: &mut Writer) -> String {
    // The class takes authors only in the preamble.
    let mut top = ams_title(w);
    top.push_str(&ams_authors(w, true));
    let (end, rest) = ams_end(w);
    top.push_str(&end);
    w.title_block(top.trim_end());
    let mut out = parts::abstract_env(w);
    out.push_str("\\maketitle\n\n");
    out.push_str(&rest);
    out
}

fn smf(w: &mut Writer) -> String {
    let french = w.lang() == "fr";
    if !french {
        w.option("english");
    }
    let mut out = ams_title(w);
    out.push_str(&ams_authors(w, false));
    let (end, rest) = ams_end(w);
    out.push_str(&end);
    out.push_str(&parts::abstract_env(w));
    out.push_str("\\maketitle\n\n");
    out.push_str(&rest);
    out
}

fn jmlr(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let title = parts::title(w);
    let funding: String = parts::notes(w).iter().map(|n| whole_thanks(n)).collect();
    let short = parts::short_title(w, 60).map_or(String::new(), |s| format!("[{s}]"));
    let tag = if funding.is_empty() {
        funding
    } else {
        format!("\\titletag{{{funding}}}")
    };
    let mut top = String::new();
    if front.authors.iter().any(|a| !a.name.trim().contains(' ')) {
        // The class trips over a name that is one word.
        top.push_str("\\makeatletter\\def\\@initials{}\\makeatother % names of one word\n");
    }
    top.push_str("\\jmlrvolume{} % TODO: set by the editors\n\\jmlryear{}\n");
    top.push_str(&format!("\\title{short}{{{title}{tag}}}\n"));
    let mut blocks = Vec::new();
    // The journal prints no ORCID; it stays as a comment.
    let say = parts::Say {
        email: false,
        orcid: false,
        ..parts::Say::ALL
    };
    let before = parts::notes(w).len();
    let mut behind = parts::notes_behind(w, say, before, true).into_iter();
    for group in parts::groups(&front.authors) {
        let mut lines = Vec::new();
        for author in &group {
            let notes = behind.next().unwrap_or_default();
            let note: String = notes
                .iter()
                .map(|note| match note {
                    Note::New(_, text) => whole_thanks(text),
                    Note::Again(n) => format!("\\protect\\footnotemark[{n}]"),
                })
                .collect();
            let note = if note.is_empty() {
                note
            } else {
                format!("\\nametag{{{note}}}")
            };
            let mail = author
                .email
                .as_deref()
                .map_or(String::new(), |m| format!(" \\Email{{{}}}", w.text(m)));
            let name = parts::whole_initials(&w.name(&author.name));
            // The class makes initials of all words but the last.
            let mut depth = 0i32;
            let words = name.chars().any(|c| {
                depth += i32::from(c == '{') - i32::from(c == '}');
                depth == 0 && c == ' '
            });
            if !words {
                w.define("\\makeatletter\\AddToHook{cmd/Name/before}{\\def\\@initials{}}\\makeatother % for names of one word");
            }
            lines.push(format!("\\Name{{{name}{note}}}{mail}"));
        }
        for &i in &group[0].affiliations {
            lines.push(format!("\\addr {}", w.affiliation(i)));
        }
        blocks.push(lines.join("\\\\\n  "));
    }
    let short = parts::short_authors(w);
    top.push_str(&format!(
        "\\author[{short}]{{%\n  {}}}",
        blocks.join("\n  \\AND\n  ")
    ));
    w.title_block(&top);
    let mut out = String::from("\\maketitle\n\n");
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_env(w, "keywords", ", "));
    out.push_str(&parts::unplaced(w));
    out
}
