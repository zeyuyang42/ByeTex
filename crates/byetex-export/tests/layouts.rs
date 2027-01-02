//! The same authors, set in every usual way, are read the same.
//!
//! The names and places are made up and mostly without a word such as
//! `University`, so that only the layout tells which is which.

use byetex_export::ir::{Affiliation, Paper};
use byetex_export::{read, Options};

struct Who {
    name: &'static str,
    /// Lines of the address.
    home: &'static [&'static str],
    mail: &'static str,
}

const NORTH: &[&str] = &["Tidal Studies", "Havsforum Lund", "Lund, Sweden"];
const EAST: &[&str] = &["Red Kite Engineering", "Tenby SA70 7BN, UK"];
const SOUTH: &[&str] = &["Colegio del Sur", "Talca, Chile"];

const TEAMS: &[&[Who]] = &[
    &[who("Tindra Moberly", NORTH, "tindra@havsforum.example.org")],
    &[
        who("Osric Vale", EAST, "osric@redkite.example"),
        who("Ximena Ibarra Cruz", SOUTH, "ximena@delsur.example.org"),
    ],
    &[
        who("E. M. Sallow", NORTH, "sallow@havsforum.example.org"),
        who("Nnamdi Okwuosa", EAST, "okwuosa@redkite.example"),
        who("Zofia Wrzesień", NORTH, "wrzesien@havsforum.example.org"),
        who("Mei-Ling Zhao", SOUTH, "zhao@delsur.example.org"),
    ],
];

const fn who(name: &'static str, home: &'static [&'static str], mail: &'static str) -> Who {
    Who { name, home, mail }
}

fn at(mail: &str) -> String {
    mail.replace('@', "\\@")
}

/// Each author's lines, in this order.
fn lines(team: &[Who], name: &dyn Fn(&str) -> String, mail_first: bool) -> Vec<Vec<String>> {
    let one = |w: &Who| {
        let place = w.home.iter().map(|l| l.to_string());
        let mut all = vec![name(w.name)];
        if mail_first {
            all.push(at(w.mail));
            all.extend(place);
        } else {
            all.extend(place);
            all.push(at(w.mail));
        }
        all
    };
    team.iter().map(one).collect()
}

/// Names with marks, and what the marks lead to.
fn marked(
    team: &[Who],
    name: &dyn Fn(&str) -> String,
    marks: &[&str],
    by: &str,
    below: &str,
) -> String {
    let mut homes: Vec<&[&str]> = Vec::new();
    let mut names = Vec::new();
    for w in team {
        let known = homes.iter().position(|h| *h == w.home);
        let n = known.unwrap_or(homes.len());
        if known.is_none() {
            homes.push(w.home);
        }
        names.push(format!("{}{} ({})", name(w.name), marks[n], at(w.mail)));
    }
    let homes = homes.iter().zip(marks);
    let homes: Vec<String> = homes
        .map(|(h, mark)| format!("{mark}{}", h.join(", ")))
        .collect();
    format!("{}\n\n{}", names.join(by), homes.join(below))
}

/// How a name is set.
type Style<'a> = (&'a str, &'a dyn Fn(&str) -> String);

/// Every layout with its name.
fn layouts(team: &[Who]) -> Vec<(String, String)> {
    let styles: [Style; 3] = [
        ("plain", &|n| n.to_string()),
        ("strong", &|n| format!("#strong[{n}]")),
        ("large", &|n| format!("#text(12pt)[{n}]")),
    ];
    let mut out: Vec<(String, String)> = Vec::new();
    for (style, name) in styles {
        let mut add = |what: String, text: String| out.push((format!("{what}, {style}"), text));
        for mail_first in [false, true] {
            let all = lines(team, name, mail_first);
            let order = if mail_first {
                "mail first"
            } else {
                "mail last"
            };
            let cells = |gap: &str| -> Vec<String> {
                all.iter().map(|l| format!("[{}]", l.join(gap))).collect()
            };
            let cells = cells(" \\ ").join(", ");
            let wide = team.len().min(3);
            add(
                format!("grid, {order}"),
                format!("#grid(columns: {wide}, gutter: 9pt, {cells})"),
            );
            add(
                format!("table, {order}"),
                format!("#table(columns: {wide}, stroke: none, {cells})"),
            );
            let blocks: Vec<String> = all.iter().map(|l| l.join(" \\\n")).collect();
            add(format!("paragraphs, {order}"), blocks.join("\n\n"));
            add(format!("gaps, {order}"), blocks.join("\n#v(.6em)\n"));
            let boxes = all.iter().map(|l| {
                let text = l.join(" \\ ");
                format!("#box(width: 30%)[#align(center)[{text}]]")
            });
            add(
                format!("boxes, {order}"),
                boxes.collect::<Vec<_>>().join(" #h(1fr) "),
            );
        }
        for by in [" | ", " – ", ", "] {
            let row = |w: &Who| {
                let home = w.home.join(", ");
                [name(w.name), home, at(w.mail)].join(by)
            };
            let rows: Vec<String> = team.iter().map(row).collect();
            add(format!("rows with `{by}`"), rows.join(" \\\n"));
        }
        let row = |w: &Who| {
            let home = w.home.join(", ");
            format!("{} ({home}; {})", name(w.name), at(w.mail))
        };
        let rows: Vec<String> = team.iter().map(row).collect();
        add("brackets".into(), rows.join(" \\\n"));
        let note = |w: &Who| {
            let home = w.home.join(", ");
            format!("{}#footnote[{home}. Email: {}.]", name(w.name), at(w.mail))
        };
        let notes: Vec<String> = team.iter().map(note).collect();
        for by in [", ", " · ", " \\\n"] {
            add(format!("footnotes with `{}`", by.trim()), notes.join(by));
        }
        let marks: [(&str, [&str; 3]); 4] = [
            ("digits", ["#super[1]", "#super[2]", "#super[3]"]),
            ("letters", ["#super[a]", "#super[b]", "#super[c]"]),
            ("symbols", ["#super[†]", "#super[‡]", "#super[§]"]),
            ("brackets", [" (1) ", " (2) ", " (3) "]),
        ];
        for (kind, marks) in marks {
            for (by, below) in [(", ", " \\\n"), ("\\; ", "\\; "), (" \\\n", "\n\n")] {
                add(
                    format!("marks, {kind}, `{}`", by.trim()),
                    marked(team, name, &marks, by, below),
                );
            }
        }
    }
    out
}

fn page(authors: &str) -> String {
    format!(
        "#set text(10.5pt)\n#align(center)[\n#text(17pt)[*Slow Water in Old Pipes*]\n\n{authors}\n]\n\n\
         #heading(numbering: none)[Abstract]\nMoss covers old roofs in many towns. We measured its \
         growth on forty roofs over six years and found that shade matters more than rain.\n\n\
         = Introduction\nMoss is a small plant that likes water.\n"
    )
}

fn home(a: &Affiliation) -> String {
    let first = a.department.iter().chain([&a.institution]);
    let rest = [&a.address, &a.postcode, &a.city, &a.region, &a.country];
    let all: String = first
        .chain(rest.into_iter().flatten())
        .flat_map(|p| p.chars())
        .collect();
    letters(&all)
}

/// The order of the parts is the class's business.
fn letters(text: &str) -> String {
    let mut all: Vec<char> = text.chars().filter(|c| c.is_alphanumeric()).collect();
    all.sort_unstable();
    all.into_iter().collect()
}

fn wrong(team: &[Who], paper: &Paper) -> Option<String> {
    let front = &paper.front;
    let names: Vec<&str> = front.authors.iter().map(|a| a.name.as_str()).collect();
    if names != team.iter().map(|w| w.name).collect::<Vec<_>>() {
        return Some(format!("names {names:?}"));
    }
    for (author, w) in front.authors.iter().zip(team) {
        let homes: Vec<String> = author
            .affiliations
            .iter()
            .map(|&i| home(&front.affiliations[i]))
            .collect();
        if homes != [letters(&w.home.concat())] {
            return Some(format!("{}: {:?}", w.name, front.affiliations));
        }
        if author.email.as_deref() != Some(w.mail) {
            return Some(format!("{}: {:?}", w.name, author.email));
        }
    }
    None
}

#[test]
fn every_layout_gives_the_same_authors() {
    let mut pages = Vec::new();
    for team in TEAMS {
        for (what, text) in layouts(team) {
            pages.push((*team, what, page(&text)));
        }
    }
    assert!(pages.len() > 200, "{}", pages.len());
    let dir = tempfile::tempdir().unwrap();
    let faults: Vec<String> = std::thread::scope(|scope| {
        let work = pages.chunks(pages.len().div_ceil(4)).enumerate();
        let work: Vec<_> = work
            .map(|(n, pages)| {
                let path = dir.path().join(format!("{n}.typ"));
                scope.spawn(move || {
                    let fault = |(team, what, text): &(&[Who], String, String)| {
                        std::fs::write(&path, text).unwrap();
                        let paper = read(&path, &Options::default()).unwrap();
                        wrong(team, &paper).map(|w| format!("{} authors, {what}: {w}", team.len()))
                    };
                    pages.iter().filter_map(fault).collect::<Vec<_>>()
                })
            })
            .collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    assert!(
        faults.is_empty(),
        "{} of {}:\n{}",
        faults.len(),
        pages.len(),
        faults.join("\n")
    );
}
