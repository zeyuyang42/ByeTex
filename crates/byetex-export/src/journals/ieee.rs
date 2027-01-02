//! IEEEtran.

use super::{parts, word, Journal, Words, BASE};
use crate::ir::Author;
use crate::lower::front::words;
use crate::write::Writer;

const IEEE: Journal = Journal {
    publisher: "IEEE",
    class: "IEEEtran",
    columns: 2,
    bib_style: "IEEEtran",
    // IEEEtran sets captions itself; the caption package undoes that.
    clashes: &["caption", "subcaption", "natbib"],
    words: Words {
        figure: word("Fig.", "Fig."),
        table: word("Table", "Table"),
        section: word("Section", "Section"),
        equation: word("", "Equation"),
    },
    appendix: "\\appendices",
    references_last: true,
    ..BASE
};

pub static JOURNALS: &[Journal] = &[
    Journal {
        id: "ieee",
        name: "IEEE Transactions and journals",
        options: "journal",
        front: journal,
        ..IEEE
    },
    Journal {
        id: "ieee-conference",
        name: "IEEE conferences",
        options: "conference",
        front: conference,
        ..IEEE
    },
    Journal {
        id: "ieee-computer",
        name: "IEEE Computer Society journals",
        options: "10pt,journal,compsoc",
        front: computer,
        ..IEEE
    },
    Journal {
        id: "ieee-review",
        name: "IEEE journals, one column with wide spacing for review",
        options: "journal,12pt,onecolumn,draftclsnofoot",
        columns: 1,
        front: journal,
        ..IEEE
    },
];

/// The sentence brings its own full stop, but `Hove, U.K. (e-mail: …)` keeps
/// its dot.
fn without_stop<'a>(places: &'a str, mails: &str) -> &'a str {
    let bare = places.trim_end_matches('.');
    let last = bare.rsplit(' ').next().unwrap_or_default();
    // `Kestrel S.A.`, `Kestrel, S. A.`
    let short = last.contains('.') || last.len() == 1 && last.chars().all(char::is_uppercase);
    match short && !mails.is_empty() {
        true => places,
        false => bare,
    }
}

/// An address that may break, or the narrow note around it is stretched.
fn loose_email(address: &str) -> String {
    let whole = parts::email(address);
    match whole.split_once('@') {
        // Without braces: those loosen the lines of the whole paper.
        Some((name, host)) if !whole.contains("\\allowbreak") => {
            let host = host.replace('.', ".\\allowbreak ");
            format!("{name}@\\allowbreak {host}")
        }
        _ => whole,
    }
}

/// The further addresses of somebody whose note holds nothing else.
fn more_mails(a: &Author) -> Vec<String> {
    let said = a.note.as_ref().map(parts::text_of).unwrap_or_default();
    let (mails, rest) = words::emails(&said);
    match a.email.is_some() && !rest.contains(char::is_alphanumeric) {
        true => mails,
        false => Vec::new(),
    }
}

/// `A and B are with X (e-mail: …)`, once per group of authors.
fn whereabouts(w: &mut Writer, authors: &[Author]) -> Vec<String> {
    let mut out = Vec::new();
    // The only address belongs to the sentence that says whom to write to.
    let mut open = authors
        .iter()
        .filter(|a| a.corresponding || a.email.is_some());
    let one = match (open.next(), open.next()) {
        (Some(a), None) if a.corresponding => a.email.as_deref().map(loose_email),
        _ => None,
    };
    // Who works at the same place is told once, wherever the names stand.
    let mut groups: Vec<Vec<&Author>> = Vec::new();
    for group in parts::groups(authors) {
        let own = &group[0].affiliations;
        let same = |g: &&mut Vec<&Author>| !own.is_empty() && g[0].affiliations == *own;
        match groups.iter_mut().find(same) {
            Some(other) => other.extend(group),
            None => groups.push(group),
        }
    }
    let all = groups.len() == 1;
    for group in groups {
        let names: Vec<String> = group.iter().map(|a| parts::short_name(w, a)).collect();
        let names = parts::enumerate(w, &names);
        let places: Vec<String> = group[0]
            .affiliations
            .iter()
            .map(|&i| w.affiliation(i))
            .collect();
        let mails: Vec<String> = group
            .iter()
            .flat_map(|a| a.email.iter().cloned().chain(more_mails(a)))
            .map(|m| loose_email(&m))
            .filter(|_| one.is_none())
            .collect();
        let mails = match mails.as_slice() {
            [] => String::new(),
            mails => format!(
                " ({}{})",
                parts::mail_word(w).to_lowercase(),
                mails.join("; ")
            ),
        };
        // `Freelance writer, Accra` is no house that one is with.
        let own = |&i: &usize| {
            let house = w.paper.front.affiliations.get(i);
            house.is_some_and(|a| {
                let line = [a.department.as_deref(), Some(&a.institution)];
                line.into_iter().flatten().any(words::is_independent)
            })
        };
        let alone = group[0].affiliations.iter().any(own);
        if let ([place], [_], true, "en") = (&places[..], &group[..], alone, w.lang()) {
            if let Some(role) = role(place) {
                out.push(format!("{names} is {role}{mails}."));
                continue;
            }
        }
        if !places.is_empty() {
            out.push(if w.lang() == "en" && !alone {
                let is = if group.len() > 1 { "are" } else { "is" };
                let places: Vec<String> = places.into_iter().map(with_article).collect();
                let places = places.join(", and also with ");
                let places = without_stop(&places, &mails);
                format!("{names} {is} with {places}{mails}.")
            } else {
                let places = places.join("; ");
                let places = without_stop(&places, &mails);
                match all && group.len() > 1 {
                    // Everybody works there.
                    true => format!("{places}{mails}."),
                    false => format!("{names}{} {places}{mails}.", parts::colon(w)),
                }
            });
        } else if !mails.is_empty() {
            out.push(format!("{names}{mails}."));
        }
    }
    let to: Vec<String> = authors
        .iter()
        .filter(|a| a.corresponding)
        .map(|a| parts::short_name(w, a))
        .collect();
    if !to.is_empty() {
        let word = parts::corresponding(w);
        let names = parts::enumerate(w, &to);
        let names = names.trim_end_matches('.');
        let mail = match &one {
            Some(mail) => format!(" ({}{mail})", parts::mail_word(w).to_lowercase()),
            None => String::new(),
        };
        out.push(format!("{word}{} {names}{mail}.", parts::colon(w)));
    }
    let say = parts::Say {
        email: false,
        corresponding: false,
        ..parts::Say::ALL
    };
    let mut rest = authors.to_vec();
    for a in rest.iter_mut().filter(|_| one.is_none()) {
        if !more_mails(a).is_empty() {
            a.note = None;
        }
    }
    let rest: Vec<&Author> = rest.iter().collect();
    out.extend(parts::named_notes(w, &rest, say));
    out
}

/// `Manuscript received April 19, 2005; revised August 26, 2015.` is how IEEE's
/// journals begin their notes.
fn received(w: &mut Writer) -> Vec<String> {
    let steps = &w.paper.front.history;
    if steps.is_empty() || w.lang() != "en" {
        return Vec::new();
    }
    let steps: Vec<String> = steps
        .iter()
        .map(|s| format!("{} {}", format!("{:?}", s.stage).to_lowercase(), s.date))
        .collect();
    vec![w.text(&format!("Manuscript {}.", steps.join("; ")))]
}

/// `Ann Bee,~\IEEEmembership{Senior Member,~IEEE}`
fn members(w: &mut Writer, authors: &[Author]) -> Vec<String> {
    let name = |a: &Author| {
        let grade = a.membership.as_ref().map(|m| w.text(m));
        let grade = grade.map(|m| {
            let m = m.replace(", IEEE", ",~IEEE");
            format!(",~\\IEEEmembership{{{m}}}")
        });
        format!("{}{}", w.name(&a.name), grade.unwrap_or_default())
    };
    authors.iter().map(name).collect()
}

fn journal(w: &mut Writer) -> String {
    let paper = w.paper;
    let authors = &paper.front.authors;
    let mut out = format!("\\title{{{}}}\n", parts::title(w));
    let mut names = members(w, authors);
    let mut notes = received(w);
    notes.extend(parts::notes(w));
    notes.extend(whereabouts(w, authors));
    let thanks: String = notes
        .iter()
        .map(|n| format!("%\n\\thanks{{{n}}}"))
        .collect();
    if names.is_empty() {
        names.push(String::new());
    }
    out.push_str(&format!(
        "\\author{{{}{thanks}}}\n\\maketitle\n\n",
        parts::enumerate(w, &names)
    ));
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_env(w, "IEEEkeywords", ", "));
    out.push_str(&parts::unplaced(w));
    out
}

fn computer(w: &mut Writer) -> String {
    let paper = w.paper;
    let authors = &paper.front.authors;
    let mut out = format!("\\title{{{}}}\n", parts::title(w));
    let names = members(w, authors);
    let items = whereabouts(w, authors);
    let mut thanks = String::new();
    if !items.is_empty() {
        let items: String = items
            .iter()
            .map(|n| format!("\\IEEEcompsocthanksitem {n}\n"))
            .collect();
        thanks = format!("%\n\\IEEEcompsocitemizethanks{{{items}}}");
    }
    let mut notes = received(w);
    notes.extend(parts::notes(w));
    for note in notes {
        thanks.push_str(&format!("%\n\\thanks{{{note}}}"));
    }
    out.push_str(&format!(
        "\\author{{{}{thanks}}}\n",
        parts::enumerate(w, &names)
    ));
    let summary = format!(
        "{}{}",
        parts::abstract_env(w),
        parts::keywords_env(w, "IEEEkeywords", ", ")
    );
    if summary.is_empty() {
        out.push_str("\\maketitle\n\n");
    } else {
        out.push_str(&format!(
            "\\IEEEtitleabstractindextext{{%\n{}\n}}\n\\maketitle\n\
             \\IEEEdisplaynontitleabstractindextext\n\n",
            summary.trim()
        ));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn conference(w: &mut Writer) -> String {
    let paper = w.paper;
    let authors = &paper.front.authors;
    let mut title = parts::title(w);
    let mut notes = parts::notes(w);
    let mut blocks = Vec::new();
    let groups = parts::groups(authors);
    let places = |w: &mut Writer, i: usize| -> Vec<String> {
        paper
            .front
            .affiliations
            .get(i)
            .map(|a| parts::address_lines(w, a))
            .unwrap_or_default()
    };
    let say = parts::Say {
        email: false,
        ..parts::Say::ALL
    };
    notes.extend(parts::all_named_notes(w, say));
    if parts::shares(authors) || groups.iter().any(|g| g[0].affiliations.len() > 1) {
        // One block with marks, so that a shared address is printed once.
        let names: Vec<String> = authors
            .iter()
            .zip(parts::name_breaks(authors, 85))
            .map(|(a, next)| {
                let gap = if next { "\\\\\n" } else { "" };
                let marks = parts::marks(a);
                let mark = if marks.is_empty() {
                    String::new()
                } else {
                    format!("\\IEEEauthorrefmark{{{marks}}}")
                };
                format!("{gap}{}{mark}", w.name(&a.name))
            })
            .collect();
        let mut lines = Vec::new();
        for i in 0..paper.front.affiliations.len() {
            lines.push(format!(
                "\\IEEEauthorrefmark{{{}}}{}",
                i + 1,
                parts::in_lines(&places(w, i).join(", "), 105).join("\\\\\n")
            ));
        }
        let mails: Vec<String> = authors
            .iter()
            .filter_map(|a| a.email.as_deref())
            .map(parts::email)
            .collect();
        if !mails.is_empty() {
            let mails = parts::in_lines(&mails.join(", "), 105).join("\\\\\n");
            lines.push(format!("{}{mails}", parts::mail_word(w)));
        }
        blocks.push(format!(
            "\\IEEEauthorblockN{{{}}}\n\\IEEEauthorblockA{{{}}}",
            parts::enumerate(w, &names),
            lines.join("\\\\\n")
        ));
    } else {
        let most = if groups.len() > 1 { 70 } else { 105 };
        for group in groups {
            let names: Vec<String> = group
                .iter()
                .zip(parts::name_breaks(group.iter().copied(), most - 15))
                .map(|(a, next)| {
                    let gap = if next { "\\\\\n" } else { "" };
                    format!("{gap}{}", w.name(&a.name))
                })
                .collect();
            let mut lines: Vec<String> = group[0]
                .affiliations
                .iter()
                .flat_map(|&i| places(w, i))
                .flat_map(|line| parts::in_lines(&line, most))
                .collect();
            for author in &group {
                if let Some(mail) = &author.email {
                    lines.push(parts::email(mail));
                }
            }
            blocks.push(format!(
                "\\IEEEauthorblockN{{{}}}\n\\IEEEauthorblockA{{{}}}",
                parts::enumerate(w, &names),
                lines.join("\\\\\n")
            ));
        }
    }
    if !notes.is_empty() {
        w.define("\\IEEEoverridecommandlockouts % lets \\thanks work in a conference paper");
        title.push_str(&format!("\\thanks{{{}}}", notes.join(" ")));
    }
    let mut out = String::new();
    out.push_str(&format!(
        "\\title{{{title}}}\n\\author{{{}}}\n\\maketitle\n\n",
        blocks.join("\n\\and\n")
    ));
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_env(w, "IEEEkeywords", ", "));
    out.push_str(&parts::unplaced(w));
    out
}

/// `a freelance writer, Accra` for `Freelance writer, Accra`; nothing for
/// `Independent, Accra`.
fn role(place: &str) -> Option<String> {
    let first = place.split(',').next()?;
    let (word, what) = first.split_once(' ')?;
    let article = if word.to_lowercase().starts_with(['a', 'e', 'i', 'o']) {
        "an"
    } else {
        "a"
    };
    let rest = place.trim_end_matches('.').strip_prefix(first)?;
    let line = format!("{word} {what}").to_lowercase();
    Some(format!("{article} {line}{rest}"))
}

/// "is with the Department of …", as IEEE writes it.
fn with_article(place: String) -> String {
    const NEEDS_ARTICLE: &[&str] = &[
        "Center for",
        "Centre for",
        "Chair of",
        "College of",
        "Department of",
        "Division of",
        "Faculty of",
        "Institute for",
        "Institute of",
        "Laboratory for",
        "Laboratory of",
        "School of",
        "University of",
    ];
    // `Machine Learning Group`, `Paul Scherrer Institute`.
    const ENDS: &[&str] = &[
        "Centre",
        "Center",
        "Department",
        "Division",
        "Group",
        "Institute",
        "Lab",
        "Laboratory",
        "Unit",
    ];
    let first = place.split(',').next().unwrap_or_default();
    let last = first.rsplit(' ').next().unwrap_or_default();
    if NEEDS_ARTICLE.iter().any(|w| place.starts_with(w)) || ENDS.contains(&last) && first != last {
        format!("the {place}")
    } else {
        place
    }
}
