//! A line of a title page gets a role only where the page gives evidence for
//! it: somebody's name, or the place where somebody works. All other lines are
//! printed as a subtitle or a note, or told.

use byetex_export::ir::{Inline, Paper};
use byetex_export::journals::find;
use byetex_export::{read, Options};

const TEXT: &str = "*Abstract.* We looked at thirty bridges and found that most of them were red. The method is simple.\n\n= Introduction\nThe town lies by the sea, and nine of its streets were lit when we came.\n";

fn whole(text: &str) -> Paper {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    std::fs::write(&path, text).unwrap();
    read(&path, &Options::default()).unwrap()
}

/// A page with these lines below the title.
fn page(lines: &str) -> Paper {
    whole(&format!(
        "#align(center)[#text(17pt)[*Slow Snails*]\n\n{lines}\n]\n\n{TEXT}"
    ))
}

fn plain(body: &[Inline]) -> String {
    let mut out = String::new();
    for inline in body {
        match inline {
            Inline::Text(t) => out.push_str(t),
            Inline::Break | Inline::NoBreakSpace => out.push(' '),
            Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b) | Inline::Super(b) => {
                out.push_str(&plain(b));
            }
            Inline::Link { body, .. } => out.push_str(&plain(body)),
            _ => {}
        }
    }
    out
}

/// Every author with the places, as `Ann Bee @ North College | Old Museum`.
fn people(p: &Paper) -> Vec<String> {
    let place = |i: &usize| {
        let a = &p.front.affiliations[*i];
        let first = a.department.iter().chain([&a.institution]);
        let rest = [&a.address, &a.city, &a.region, &a.country];
        let parts: Vec<String> = first.chain(rest.into_iter().flatten()).cloned().collect();
        parts.join(", ")
    };
    let line = |a: &byetex_export::ir::Author| {
        let places: Vec<String> = a.affiliations.iter().map(place).collect();
        format!("{} @ {}", a.name, places.join(" | "))
    };
    p.front.authors.iter().map(line).collect()
}

fn tex(p: &Paper, journal: &str) -> String {
    byetex_export::write::write(p, find(journal).unwrap()).tex
}

fn note(p: &Paper, author: usize) -> String {
    plain(p.front.authors[author].note.as_deref().unwrap_or_default())
}

#[test]
fn a_subtitle_is_nobody_and_no_place() {
    for line in [
        "Ports, Silence, Money",
        "#text(13pt)[A Second Look]",
        "_Masonry Before the Machine_",
        "#text(12pt)[Pflichten der Verleiher von Rollern]",
        "#text(13pt)[Which snails are glued together from their shells?]",
    ] {
        let p = page(&format!("{line}\n\nAnn Bee\n\nNorth College, Oslo"));
        assert_eq!(people(&p), ["Ann Bee @ North College, Oslo"], "{line}");
        let bare = line.trim_matches(|c: char| !c.is_alphabetic() && c != '?');
        let bare = bare.rsplit('[').next().unwrap();
        for journal in ["ieee", "prl", "acm-sigconf", "elsevier", "lncs"] {
            assert!(tex(&p, journal).contains(bare), "{journal}: {line}");
        }
    }
}

#[test]
fn what_the_paper_was_made_for_has_no_role() {
    for line in [
        "for _Snail Science_",
        "Draft for the Spring Meeting",
        "Talk Given at the Winter School",
        "Comments Welcome",
        "In Partial Fulfilment of the Degree",
        "Chapter Three of the Dissertation",
        "Version 3",
        "Class of 2025",
    ] {
        let p = page(&format!("Ann Bee\n\n{line}\n\nNorth College"));
        assert_eq!(people(&p), ["Ann Bee @ North College"], "{line}");
        let bare = line.replace('_', "");
        let last = bare.rsplit(' ').next().unwrap();
        assert!(tex(&p, "prl").contains(last), "{line}");
    }
}

#[test]
fn a_remark_on_a_case_is_a_subtitle() {
    let p = whole(&format!(
        "#text(15pt)[*Kein Recht auf Stille*]\n\n#text(11pt)[Anmerkung zu OLG Oberau, Urteil vom 3.4.2023 – 7 U 118/22]\n\nDr. Ann Bee, LL.M. (Oslo), Universität Lorne\n\n{TEXT}"
    ));
    assert_eq!(p.front.authors.len(), 1);
    assert!(p.front.authors[0].name.contains("Ann Bee"));
    assert!(plain(&p.front.subtitle).contains("Anmerkung zu OLG Oberau"));
}

#[test]
fn a_post_goes_to_the_note_of_its_author() {
    for post in [
        "Research Associate",
        "Lecturer",
        "Visiting Scholar",
        "Dean of the Faculty of Law",
        "Head of the Hydraulics Laboratory",
        "Editor-in-Chief",
        "Akademische Rätin",
        "Wissenschaftliche Hilfskraft",
        "Professeure des universités",
        "Bolseira de investigação",
        "Universitair docent",
        "Universitetslektor",
        "Odborný asistent",
        "Ph.D. Candidate",
    ] {
        let p = page(&format!("Ann Bee \\\n{post} \\\nNorth College, Oslo"));
        assert_eq!(people(&p), ["Ann Bee @ North College, Oslo"], "{post}");
        assert!(note(&p, 0).contains(post), "{post}: {}", note(&p, 0));
    }
}

#[test]
fn an_office_or_a_firm_is_a_place() {
    for place in [
        "Office of the Dean, North College",
        "Bee & Partners Structural Engineers, Oslo",
        "Ingenieurbüro Bee & Partner, Oslo",
        "Seminar for Snails, North College",
        "Head Office, Bank of Lorne",
        "Secretaria de Saúde, Serra Verde, BA, Brasil",
    ] {
        let p = page(&format!("Ann Bee\n\n{place}"));
        assert_eq!(people(&p), [format!("Ann Bee @ {place}")]);
        assert_eq!(note(&p, 0), "", "{place}");
    }
}

#[test]
fn posts_between_names() {
    for line in [
        "Ann Bee \\\nLecturer \\\nCid Dee \\\nPhD student \\\nNorth College",
        "Ann Bee, Lecturer, and Cid Dee, PhD student, North College",
        "Ann Bee (Lecturer), Cid Dee (PhD student) \\\nNorth College",
    ] {
        let p = page(line);
        let want = ["Ann Bee @ North College", "Cid Dee @ North College"];
        assert_eq!(people(&p), want, "{line}");
        assert!(note(&p, 0).starts_with("Lecturer"), "{line}");
        assert!(note(&p, 1).starts_with("PhD student"), "{line}");
    }
    let p = page("Ann Bee (Curator), Cid Dee (Senior Editor), Eve Fay (Technician)");
    assert_eq!(people(&p), ["Ann Bee @ ", "Cid Dee @ ", "Eve Fay @ "]);
    assert_eq!(note(&p, 2), "Technician");
}

#[test]
fn numbers_of_people_are_no_part_of_an_address() {
    let p = page("Ann Bee \\\ns1948372 \\\nNorth College");
    assert_eq!(people(&p), ["Ann Bee @ North College"]);
    assert!(tex(&p, "prl").contains("s1948372"));
    let p = page("Ann Bee (Matr.-Nr. 448812), Cid Dee (Matr.-Nr. 449003) \\\nNorth College");
    assert_eq!(
        people(&p),
        ["Ann Bee @ North College", "Cid Dee @ North College"]
    );
    let p = page(
        "Ann Bee#super[1] 0000-0002-1825-0097\n\n#super[1] North College, 0000-0002-1825-0097",
    );
    assert_eq!(people(&p), ["Ann Bee @ North College"]);
    assert_eq!(
        p.front.authors[0].orcid.as_deref(),
        Some("0000-0002-1825-0097")
    );
}

#[test]
fn a_cell_below_several_names_is_the_place_of_all() {
    let p = page("#grid(columns: 4, gutter: 8pt, [Ann Bee], [Cid Dee], [Eve Fay], [Gus Hay], grid.cell(colspan: 2)[North College], grid.cell(colspan: 2)[Old Museum])");
    assert_eq!(
        people(&p),
        [
            "Ann Bee @ North College",
            "Cid Dee @ North College",
            "Eve Fay @ Old Museum",
            "Gus Hay @ Old Museum"
        ]
    );
}

#[test]
fn family_names_alone() {
    let p = page("Haugen, Tamm and Dufour\n\nNorth Maritime Institute");
    let want = ["Haugen", "Tamm", "Dufour"].map(|n| format!("{n} @ North Maritime Institute"));
    assert_eq!(people(&p), want);
}

#[test]
fn names_in_parts_are_no_places() {
    let p = whole(&format!("#let paper(title: none, authors: (), body) = {{\n  align(center)[#text(17pt)[*#title*]\n\n  #for a in authors [#a.given #a.family \\ #a.house \\ ]]\n  body\n}}\n#show: paper.with(title: [Slow Snails], authors: ((given: \"Ann\", family: \"Bee-Loft\", house: \"North College\"), (given: \"Cid\", family: \"Dee\", house: \"Old Museum\")))\n{TEXT}"));
    assert_eq!(
        people(&p),
        ["Ann Bee-Loft @ North College", "Cid Dee @ Old Museum"]
    );
}

#[test]
fn people_named_twice_are_no_subtitle() {
    let p = whole(&format!("#text(18pt)[*Slow Snails*]\n\n#text(11pt)[Nikola Astrup and Ben Folkerts]\n\n#text(9pt)[#grid(columns: 2, gutter: 9pt, [N. Astrup \\ Institute for Logic, Oslo \\ astrup\\@x.org], [B. Folkerts \\ Universität Lorne \\ folkerts\\@x.org])]\n\n{TEXT}"));
    assert_eq!(
        people(&p),
        [
            "Nikola Astrup @ Institute for Logic, Oslo",
            "Ben Folkerts @ Universität Lorne"
        ]
    );
    assert!(p.front.subtitle.is_empty());
}

#[test]
fn a_firm_below_the_names_is_nobody() {
    let p = page("Nora Hart and George Lomas \\\nWaterReach International, Regional Office Lorne");
    let home = "WaterReach International, Regional Office Lorne";
    assert_eq!(
        people(&p),
        [
            format!("Nora Hart @ {home}"),
            format!("George Lomas @ {home}")
        ]
    );
}

#[test]
fn marks_in_brackets_with_stars() {
    let p = whole(&format!("#text(15pt)[*Slow Snails*]\n\nANN BEE (\\*) - CID DEE (\\*\\*)\n\n*Abstract.* We looked at thirty bridges and found that most were red.\n\n#text(8pt)[(\\*) North College, Oslo. \\\n(\\*\\*) Old Museum, Lorne. E-mail: cid\\@x.org]\n\n= Introduction\nThe town lies by the sea."));
    assert_eq!(p.front.authors.len(), 2);
    assert!(people(&p)[0].ends_with("@ North College, Oslo"));
    assert!(people(&p)[1].ends_with("@ Old Museum, Lorne"));
    assert_eq!(p.front.authors[1].email.as_deref(), Some("cid@x.org"));
}

#[test]
fn a_memorandum_says_who_it_is_from() {
    let p = whole(&format!("#text(16pt)[*Slow Snails in the Quay*]\n\n#grid(columns: (auto, 1fr), row-gutter: 5pt, column-gutter: 9pt, [To:], [Port Authority of Lorne], [From:], [Ann Bee, P.E., Geotechnical Group], [Date:], [2 March 2022], [Subject:], [Measured snails])\n\n{TEXT}"));
    assert_eq!(people(&p), ["Ann Bee, P.E. @ Geotechnical Group"]);
}

#[test]
fn who_helped_is_told_but_no_author() {
    let p = page("Written by Ann Bee with the help of Cid Dee and the pupils of North School\n\nNorth School, Oslo");
    assert_eq!(people(&p), ["Ann Bee @ North School, Oslo"]);
    assert!(tex(&p, "prl").contains("and the pupils of North School"));
}

#[test]
fn the_word_for_a_mail_goes_with_the_mail() {
    let p = page("Ann Bee#super[1]\n\n#super[1] Universidad de Lorne, España. Correo: #link(\"mailto:ann@x.org\")");
    assert_eq!(people(&p), ["Ann Bee @ Universidad de Lorne, España"]);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@x.org"));
}

#[test]
fn the_short_name_of_a_conference_stands_once() {
    let mut p = page("Ann Bee\n\nNorth College");
    p.front.event = Some(byetex_export::ir::Event {
        name: "4th Symposium on Snails (SNAIL ’25)".into(),
        short: "SNAIL '25".into(),
        date: "June 2–4, 2025".into(),
        place: "Oslo".into(),
        ..Default::default()
    });
    let tex = tex(&p, "acm-sigconf");
    assert!(
        tex.contains("\\acmConference[SNAIL '25]{4th Symposium on Snails}"),
        "{tex}"
    );
}

#[test]
fn a_long_mail_address_gets_half_the_page_in_acm() {
    let page = |mail: &str| {
        page(&format!("#grid(columns: 3, gutter: 9pt, [Ann Bee \\ North College \\ {mail}\\@x.org], [Cid Dee \\ Old Museum], [Eve Fay \\ Old Museum])"))
    };
    let long = page("ann.margaret.bee-of-the-northern-meadow");
    assert!(tex(&long, "acm-sigconf").contains("\\settopmatter{authorsperrow=2}"));
    assert!(!tex(&page("ann"), "acm-sigconf").contains("authorsperrow"));
    assert!(!tex(&long, "acm").contains("authorsperrow"));
}

#[test]
fn whose_the_rights_are_is_told() {
    let p = page("Ann Bee\n\nNorth College\n\n#text(9pt)[Submitted: Aug 14, 2023; Accepted: Mar 2, 2024 \\\n© The authors.]");
    assert!(tex(&p, "prl").contains("% From the original title page: © The authors."));
}
