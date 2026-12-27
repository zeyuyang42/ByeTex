//! Mathematics and theoretical computer science.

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
    for (n, author) in front.authors.iter().enumerate() {
        out.push_str(&format!("\\author{{{}}}\n", w.name(&author.name)));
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
                    .map(|&k| w.text(&parts::initials(&front.authors[k].name)))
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
        let say = parts::Say {
            orcid: !orcid,
            corresponding: true,
            ..Default::default()
        };
        let notes = parts::remarks(w, author, say);
        if !notes.is_empty() {
            let name = w.text(&parts::initials(&author.name));
            out.push_str(&format!("\\thanks{{{name}: {}}}\n", notes.join(" ")));
        }
    }
    out
}

/// Keeps font commands whole where a class expands its argument.
fn protected(text: &str) -> String {
    let mut out = text.to_string();
    for command in [
        "emph",
        "textbf",
        "textit",
        "textsc",
        "texttt",
        "textsuperscript",
        "textsubscript",
        "underline",
        "href",
        "url",
        "cite",
        "ref",
        "foreignlanguage",
    ] {
        out = out.replace(
            &format!("\\{command}{{"),
            &format!("\\protect\\{command}{{"),
        );
    }
    out
}

fn ams_title(w: &mut Writer) -> String {
    let short = parts::short_title(w, 60).map_or(String::new(), |s| format!("[{s}]"));
    format!("\\title{short}{{{}}}\n", parts::title(w))
}

fn ams_end(w: &mut Writer) -> String {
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
    out.push_str(&parts::keywords_command(w, ", "));
    out.push('\n');
    out
}

fn ams(w: &mut Writer) -> String {
    let mut out = ams_title(w);
    out.push_str(&ams_authors(w, false));
    out.push_str(&ams_end(w));
    out.push_str(&parts::abstract_env(w));
    out.push_str("\\maketitle\n\n");
    if w.journal.class == "ijmart" {
        out.push_str(&parts::keywords_line(w));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn annals(w: &mut Writer) -> String {
    // The class takes authors only in the preamble.
    let mut top = ams_title(w);
    top.push_str(&ams_authors(w, true));
    top.push_str(&ams_end(w));
    w.title_block(top.trim_end());
    let mut out = parts::abstract_env(w);
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::unplaced(w));
    out
}

fn smf(w: &mut Writer) -> String {
    let french = w.lang() == "fr";
    if !french {
        w.option("english");
    }
    let mut out = ams_title(w);
    out.push_str(&ams_authors(w, false));
    out.push_str(&ams_end(w));
    out.push_str(&parts::abstract_env(w));
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::unplaced(w));
    out
}

fn jmlr(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let title = parts::title(w);
    let funding = protected(&parts::notes_thanks(w));
    let short = parts::short_title(w, 60).map_or(String::new(), |s| format!("[{s}]"));
    let tag = if funding.is_empty() {
        funding
    } else {
        format!("\\titletag{{{funding}}}")
    };
    let mut top = String::new();
    top.push_str("\\jmlrvolume{}\n\\jmlryear{}\n");
    top.push_str(&format!("\\title{short}{{{title}{tag}}}\n"));
    let mut blocks = Vec::new();
    for group in parts::groups(&front.authors) {
        let mut lines = Vec::new();
        for author in &group {
            let say = parts::Say {
                email: false,
                url: false,
                ..parts::Say::ALL
            };
            let mut notes = parts::remarks(w, author, say);
            // The class cannot take commands such as `\url` here.
            notes.extend(author.url.as_deref().map(|u| w.text(u) + "."));
            let note = match notes.join(" ") {
                note if note.is_empty() => note,
                note => format!("\\thanks{{{}}}", protected(&note)),
            };
            let note = if note.is_empty() {
                note
            } else {
                format!("\\nametag{{{note}}}")
            };
            let mail = author
                .email
                .as_deref()
                .map_or(String::new(), |m| format!(" \\Email{{{}}}", w.text(m)));
            // The class takes the first byte of a name for its initial.
            let mut name = w.name(&author.name);
            if let Some(first) = name.chars().next().filter(|c| !c.is_ascii()) {
                name.replace_range(..first.len_utf8(), &format!("{{{first}}}"));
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
