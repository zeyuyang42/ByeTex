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
        id: "ejp",
        name: "Electronic Journal of Probability",
        options: "EJP",
        ..EJP
    },
    Journal {
        id: "ecp",
        name: "Electronic Communications in Probability",
        options: "ECP",
        ..EJP
    },
    Journal {
        id: "complexity",
        name: "computational complexity",
        publisher: "Birkhäuser",
        class: "cc",
        bib_style: "cc2",
        citations: Citations::Natbib { author_year: true },
        provides: &[
            "amsfonts", "amsmath", "amssymb", "babel", "fontenc", "multicol", "natbib", "url",
        ],
        clashes: &["amsthm", "cleveref", "hyperref"],
        babel: false,
        words: Words::KEEP,
        front: complexity,
        ..BASE
    },
    Journal {
        id: "jmlr",
        name: "Journal of Machine Learning Research",
        publisher: "JMLR",
        class: "jmlr",
        bib_style: "plainnat",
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

const EJP: Journal = Journal {
    publisher: "Institute of Mathematical Statistics",
    class: "ejpecp",
    bib_style: "amsplain",
    provides: &[
        "amsfonts",
        "amsmath",
        "amssymb",
        "amsthm",
        "geometry",
        "graphicx",
        "hyperref",
        "mathtools",
        "microtype",
    ],
    theorems: &[
        "theorem",
        "assumption",
        "claim",
        "condition",
        "conjecture",
        "corollary",
        "definition",
        "example",
        "exercise",
        "fact",
        "hypothesis",
        "lemma",
        "notation",
        "problem",
        "proposition",
        "question",
        "remark",
    ],
    words: AMS.words,
    front: ejp,
    ..BASE
};

/// `\author`, `\address`, `\email`, … as every amsart relative reads them.
fn ams_authors(w: &mut Writer, orcid: bool) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::new();
    for (n, author) in front.authors.iter().enumerate() {
        out.push_str(&format!("\\author{{{}}}\n", w.text(&author.name)));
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

fn ams_title(w: &mut Writer) -> String {
    let short = parts::short_title(w, 60).map_or(String::new(), |s| format!("[{s}]"));
    format!("\\title{short}{{{}}}\n", parts::title(w))
}

fn ams_end(w: &mut Writer) -> String {
    let mut out = String::new();
    let date = parts::date(w);
    if !date.is_empty() {
        out.push_str(&format!("\\date{{{date}}}\n"));
    }
    for note in parts::funding(w) {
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

fn ejp(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let title = parts::title(w);
    let funding: String = parts::funding(w)
        .iter()
        .map(|t| format!("\\support{{{t}}}"))
        .collect();
    let short = parts::short_title(w, 60).unwrap_or_else(|| title.clone());
    let mut top = parts::date_comment(w);
    top.push_str(&format!("\\SHORTTITLE{{{short}}}\n"));
    top.push_str(&format!("\\TITLE{{{title}{funding}}}\n"));
    let mut names = Vec::new();
    for author in &front.authors {
        let mut say: Vec<String> = author
            .affiliations
            .iter()
            .map(|&i| parts::stop(&w.affiliation(i)))
            .collect();
        if let Some(email) = &author.email {
            say.push(format!("\\EMAIL{{{}}}", w.text(email)));
        }
        let rest = parts::Say {
            email: false,
            ..parts::Say::ALL
        };
        say.extend(parts::remarks(w, author, rest));
        let note = if say.is_empty() {
            String::new()
        } else {
            format!("\\footnote{{{}}}", say.join(" "))
        };
        names.push(format!("{}{note}", w.text(&author.name).replace(' ', "~")));
    }
    top.push_str(&format!(
        "\\AUTHORS{{%\n  {}}}\n",
        names.join("\n  \\and\n  ")
    ));
    let keywords = parts::keywords(w, "; ").unwrap_or_default();
    top.push_str(&format!("\\KEYWORDS{{{keywords}}}\n"));
    top.push_str("\\AMSSUBJ{} % TODO: AMS 2020 subject classes\n");
    let body = parts::abstract_text(w).unwrap_or_default();
    top.push_str(&format!("\\ABSTRACT{{{body}}}"));
    w.title_block(&top);
    parts::unplaced(w)
}

fn complexity(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut top = parts::date_comment(w);
    let title = parts::title(w);
    top.push_str(&format!("\\title{{{title}}}\n"));
    let mut names = Vec::new();
    for author in &front.authors {
        let mut lines = vec![w.text(&author.name)];
        for &i in &author.affiliations {
            if let Some(a) = front.affiliations.get(i) {
                lines.extend(parts::address_lines(w, a));
            }
        }
        if let Some(email) = &author.email {
            lines.push(format!("\\email{{{}}}", w.text(email)));
        }
        if let Some(url) = &author.url {
            lines.push(format!("\\homepage{{{}}}", crate::tex::url(url)));
        }
        names.push(lines.join(" \\\\\n  "));
    }
    top.push_str(&format!(
        "\\author{{%\n  {}}}\n",
        names.join("\n  \\and\n  ")
    ));
    let contact = front
        .authors
        .iter()
        .find(|a| a.corresponding && a.email.is_some())
        .or_else(|| front.authors.iter().find(|a| a.email.is_some()))
        .and_then(|a| a.email.as_deref())
        .map(|m| w.text(m))
        .unwrap_or_default();
    top.push_str(&format!("\\contact{{{contact}}}\n"));
    top.push_str(&parts::abstract_env(w));
    top.push_str(&parts::keywords_env(w, "keywords", ", "));
    w.title_block(top.trim_end());
    let mut out = String::new();
    let mut notes = parts::funding(w);
    for author in &front.authors {
        let say = parts::Say {
            orcid: true,
            ..Default::default()
        };
        let rest = parts::remarks(w, author, say);
        if !rest.is_empty() {
            let name = w.text(&parts::initials(&author.name));
            notes.push(format!("{name}: {}", rest.join(" ")));
        }
    }
    for note in notes {
        out.push_str(&format!("\\noindent {note}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn jmlr(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let title = parts::title(w);
    let funding = parts::funding_thanks(w);
    let short = parts::short_title(w, 60).map_or(String::new(), |s| format!("[{s}]"));
    let tag = if funding.is_empty() {
        funding
    } else {
        format!("\\titletag{{{funding}}}")
    };
    let mut top = parts::date_comment(w);
    top.push_str("\\jmlrvolume{}\n\\jmlryear{}\n");
    top.push_str(&format!("\\title{short}{{{title}{tag}}}\n"));
    let mut blocks = Vec::new();
    for group in parts::groups(&front.authors) {
        let mut lines = Vec::new();
        for author in &group {
            let say = parts::Say {
                email: false,
                ..parts::Say::ALL
            };
            let note = parts::thanks(w, author, say);
            let note = if note.is_empty() {
                note
            } else {
                format!("\\nametag{{{note}}}")
            };
            let mail = author
                .email
                .as_deref()
                .map_or(String::new(), |m| format!(" \\Email{{{}}}", w.text(m)));
            lines.push(format!("\\Name{{{}{note}}}{mail}", w.text(&author.name)));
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
