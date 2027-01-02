//! elsarticle and the CAS classes.

use super::parts::Note;
use super::{parts, word, Citations, Journal, Words, BASE};
use crate::ir::Affiliation;
use crate::write::Writer;

const WORDS: Words = Words {
    figure: word("Fig.", "Fig."),
    table: word("Table", "Table"),
    section: word("Section", "Section"),
    equation: word("Eq.", "Eq."),
};

const ELSARTICLE: Journal = Journal {
    publisher: "Elsevier",
    class: "elsarticle",
    bib_style: "elsarticle-num",
    citations: Citations::Natbib { author_year: false },
    // elsarticle-num tells natbib no names.
    cites_names: false,
    provides: &["geometry", "graphicx", "natbib"],
    words: WORDS,
    // Its \thesection reads `Appendix A` after \appendix.
    appendix_word: true,
    references_last: true,
    front: elsarticle,
    ..BASE
};

const CAS: Journal = Journal {
    publisher: "Elsevier",
    citations: Citations::Natbib { author_year: true },
    natbib: "authoryear,longnamesfirst",
    bib_style: "cas-model2-names",
    provides: &[
        "amsfonts", "amsmath", "amssymb", "array", "booktabs", "colortbl", "dcolumn", "fontenc",
        "footmisc", "graphicx", "hyperref", "makecell", "multirow", "stfloats", "wrapfig",
        "xcolor", "xspace",
    ],
    words: WORDS,
    references_last: true,
    front: cas,
    ..BASE
};

pub static JOURNALS: &[Journal] = &[
    Journal {
        id: "elsevier",
        name: "Elsevier journals, manuscript for review",
        options: "review,12pt",
        ..ELSARTICLE
    },
    Journal {
        id: "elsevier-1p",
        name: "Elsevier journals, small one-column layout",
        options: "final,1p,times",
        ..ELSARTICLE
    },
    Journal {
        id: "elsevier-3p",
        name: "Elsevier journals, wide one-column layout",
        options: "final,3p,times",
        ..ELSARTICLE
    },
    Journal {
        id: "elsevier-5p",
        name: "Elsevier journals, two-column layout",
        options: "final,5p,times,twocolumn",
        columns: 2,
        ..ELSARTICLE
    },
    Journal {
        id: "elsevier-harvard",
        name: "Elsevier journals that cite by author and year",
        options: "review,12pt,authoryear",
        bib_style: "elsarticle-harv",
        citations: Citations::Natbib { author_year: true },
        ..ELSARTICLE
    },
    Journal {
        id: "elsevier-cas",
        name: "Elsevier Complex Article Service, one column",
        class: "cas-sc",
        options: "a4paper,fleqn",
        ..CAS
    },
    Journal {
        id: "elsevier-cas-2",
        name: "Elsevier Complex Article Service, two columns",
        class: "cas-dc",
        options: "a4paper,fleqn",
        columns: 2,
        ..CAS
    },
];

/// `organization={…}, city={…}, …`
fn address(w: &mut Writer, a: &Affiliation) -> String {
    let organization = match &a.department {
        Some(d) if !d.is_empty() => format!("{d}, {}", a.institution),
        _ => a.institution.clone(),
    };
    let mut parts: Vec<String> = [
        ("organization", Some(&organization)),
        ("addressline", a.address.as_ref()),
        ("city", a.city.as_ref()),
        ("postcode", a.postcode.as_ref()),
        ("state", a.region.as_ref()),
        ("country", a.country.as_ref()),
    ]
    .into_iter()
    .filter_map(|(key, value)| {
        let value = value.filter(|v| !v.is_empty())?;
        let mut text = w.text(value);
        // elsarticle expands the value; most symbols do not survive that.
        let plain = |c: char| c.is_ascii() || c.is_alphabetic() && c < '\u{250}';
        if text.contains('\\') || !text.chars().all(plain) {
            text = format!("\\unexpanded{{{text}}}");
        }
        Some(format!("{key}={{{text}}}"))
    })
    .collect();
    // The class puts a comma behind everything but the country.
    const COMMAS: &[(&str, &str)] = &[
        ("organization=", "op"),
        ("addressline=", "ap"),
        ("city=", "cp"),
        ("postcode=", "pp"),
        ("state=", "sp"),
    ];
    if let Some(last) = parts.last_mut() {
        if let Some((_, key)) = COMMAS.iter().find(|(k, _)| last.starts_with(k)) {
            *last = format!("{key}={{}}, {last}");
        }
    }
    parts.join(",\n  ")
}

fn elsarticle(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let event = front.event.as_ref();
    let mut out = match event.map(|e| e.journal.as_str()).filter(|j| !j.is_empty()) {
        Some(journal) => {
            // `TRANSACTIONS ON KITES, VOL. 4, NO. 2`: the name only.
            let lower = journal.to_ascii_lowercase();
            let end = [", vol", ", no.", " vol. "]
                .iter()
                .filter_map(|w| lower.find(w));
            let name = &journal[..end.min().unwrap_or(journal.len())];
            format!("\\journal{{{}}}\n", w.text(name))
        }
        None => "% \\journal{} % TODO: name of the journal\n".to_string(),
    };
    out.push_str("\n\\begin{frontmatter}\n\n");
    let funding = parts::funding(w);
    let marks: Vec<String> = (1..=funding.len()).map(|i| format!("t{i}")).collect();
    let mut title = parts::title(w);
    if !marks.is_empty() {
        title.push_str(&format!("\\tnoteref{{{}}}", marks.join(",")));
    }
    out.push_str(&format!("\\title{{{title}}}\n"));
    for (mark, text) in marks.iter().zip(&funding) {
        out.push_str(&format!("\\tnotetext[{mark}]{{{text}}}\n"));
    }
    out.push('\n');
    let mut notes = String::new();
    let say = parts::Say {
        orcid: true,
        ..Default::default()
    };
    let behind = parts::notes_behind(w, say, 0, false);
    for (author, behind) in front.authors.iter().zip(behind) {
        let mut name = w.name(&author.name);
        if author.corresponding {
            name.push_str("\\corref{cor1}");
        }
        // Of several `\fnref` the class prints only the last.
        let mut signs = Vec::new();
        for note in behind {
            let n = match note {
                Note::New(n, text) => {
                    notes.push_str(&format!("\\fntext[fn{n}]{{{text}}}\n"));
                    n
                }
                Note::Again(n) => n,
            };
            signs.push(format!("fn{n}"));
        }
        if !signs.is_empty() {
            name.push_str(&format!("\\fnref{{{}}}", signs.join(",")));
        }
        let marks = parts::marks(author);
        let marks = if marks.is_empty() {
            marks
        } else {
            format!("[{marks}]")
        };
        out.push_str(&format!("\\author{marks}{{{name}}}\n"));
        if let Some(email) = &author.email {
            out.push_str(&format!("\\ead{{{}}}\n", crate::tex::url(email)));
        }
        if let Some(url) = &author.url {
            out.push_str(&format!("\\ead[url]{{{}}}\n", crate::tex::url(url)));
        }
    }
    if front.authors.iter().any(|a| a.corresponding) {
        let all: Vec<&crate::ir::Author> =
            front.authors.iter().filter(|a| a.corresponding).collect();
        // The class prints the address itself, with the name.
        let word = match all.as_slice() {
            [one] => parts::contact(w, one, false),
            _ => parts::corresponding(w),
        };
        out.push_str(&format!("\\cortext[cor1]{{{word}}}\n"));
    }
    if !notes.is_empty() {
        // Letters for these, as the numbers belong to the text.
        w.option("reversenotenum");
    }
    out.push_str(&notes);
    out.push('\n');
    for (i, a) in front.affiliations.iter().enumerate() {
        let address = address(w, a);
        out.push_str(&format!("\\affiliation[{}]{{{address}}}\n", i + 1));
    }
    let date = parts::date(w);
    if !date.is_empty() {
        out.push_str(&format!("\n\\date{{{date}}}\n"));
    }
    out.push('\n');
    out.push_str(&parts::abstract_env(w));
    let (highlights, rest) = parts::elsevier_highlights(w);
    out.push_str(&highlights);
    let (codes, rest) = parts::elsevier_codes(w, rest, false);
    let keywords = parts::keywords_env(w, "keyword", " \\sep ");
    out.push_str(&with_codes(keywords, "keyword", &codes));
    out.push_str("\\end{frontmatter}\n");
    if !notes.is_empty() {
        out.push_str("\\setcounter{footnote}{0} % the notes on the authors do not count\n");
    }
    out.push_str("\\suppressfloats[t] % no figure above the title\n\n");
    out.push_str(&parts::spelled(w, &rest));
    out
}

/// `\MSC` and the like stand at the end of the keywords.
fn with_codes(keywords: String, env: &str, codes: &str) -> String {
    if codes.is_empty() {
        return keywords;
    }
    let end = format!("\\end{{{env}}}");
    match keywords.is_empty() {
        true => format!("\\begin{{{env}}}\n{codes}{end}\n\n"),
        false => keywords.replacen(&end, &format!("{codes}{end}"), 1),
    }
}

fn cas(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    // The class sets natbib up without loading it.
    w.need_with("natbib", w.journal.natbib);
    let mut out = String::from("\\let\\WriteBookmarks\\relax\n");
    if let Some(short) = parts::short_title(w, 60) {
        out.push_str(&format!("\\shorttitle{{{short}}}\n"));
    }
    let short = parts::short_authors(w);
    out.push_str(&format!("\\shortauthors{{{short}}}\n\n"));
    out.push_str(&format!("\\title[mode=title]{{{}}}\n", parts::title(w)));
    for (i, text) in parts::notes(w).iter().enumerate() {
        let i = i + 1;
        out.push_str(&format!("\\tnotemark[{i}]\n\\tnotetext[{i}]{{{text}}}\n"));
    }
    out.push('\n');
    let mut notes = String::new();
    let mut placed = Vec::new();
    let behind = parts::notes_behind(w, parts::Say::default(), 0, false);
    for (author, behind) in front.authors.iter().zip(behind) {
        let marks = parts::marks(author);
        let marks = if marks.is_empty() {
            marks
        } else {
            format!("[{marks}]")
        };
        let mut options = Vec::new();
        if let Some(orcid) = &author.orcid {
            options.push(format!("orcid={}", w.text(orcid)));
        }
        let options = if options.is_empty() {
            String::new()
        } else {
            format!("[{}]", options.join(","))
        };
        out.push_str(&format!(
            "\\author{marks}{{{}}}{options}\n",
            parts::whole_initials(&w.name(&author.name))
        ));
        if author.corresponding {
            out.push_str("\\cormark[1]\n");
        }
        for note in behind {
            let n = match note {
                Note::New(n, text) => {
                    notes.push_str(&format!("\\fntext[{n}]{{{text}}}\n"));
                    n
                }
                Note::Again(n) => n,
            };
            out.push_str(&format!("\\fnmark[{n}]\n"));
        }
        if let Some(email) = &author.email {
            out.push_str(&format!("\\ead{{{}}}\n", crate::tex::url(email)));
        }
        if let Some(url) = &author.url {
            out.push_str(&format!("\\ead[url]{{{}}}\n", crate::tex::url(url)));
        }
        for &i in &author.affiliations {
            if placed.contains(&i) {
                continue;
            }
            placed.push(i);
            if let Some(a) = front.affiliations.get(i) {
                let address = address(w, a);
                out.push_str(&format!("\\affiliation[{}]{{{address}}}\n", i + 1));
            }
        }
        out.push('\n');
    }
    if front.authors.iter().all(|a| a.orcid.is_none()) {
        // Or the class prints "ORCID(s):" with nothing after it.
        out.push_str("\\let\\printorcid\\relax\n");
    }
    if front.authors.iter().any(|a| a.corresponding) {
        let all: Vec<&crate::ir::Author> =
            front.authors.iter().filter(|a| a.corresponding).collect();
        // The class prints the address itself, with the name.
        let word = match all.as_slice() {
            [one] => parts::contact(w, one, false),
            _ => parts::corresponding(w),
        };
        out.push_str(&format!("\\cortext[1]{{{word}}}\n"));
    }
    out.push_str(&notes);
    out.push('\n');
    out.push_str(&parts::abstract_env(w));
    let (highlights, rest) = parts::elsevier_highlights(w);
    out.push_str(&highlights);
    let mut keywords = parts::keywords_env(w, "keywords", " \\sep ");
    if w.lang() != "en" {
        let mut word = crate::tex::escape(&w.keywords_word());
        word.push_str(parts::colon(w).trim_end_matches(':'));
        let begin = "\\begin{keywords}";
        keywords = keywords.replacen(begin, &format!("{begin}[{word}]"), 1);
    }
    let (codes, rest) = parts::elsevier_codes(w, rest, true);
    out.push_str(&with_codes(keywords, "keywords", &codes));
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::spelled(w, &rest));
    out
}
