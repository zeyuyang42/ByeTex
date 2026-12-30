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
    let p = whole("#text(15pt)[*Slow Snails*]\n\nANN BEE (\\*) - CID DEE (\\*\\*)\n\n*Abstract.* We looked at thirty bridges and found that most were red.\n\n#text(8pt)[(\\*) North College, Oslo. \\\n(\\*\\*) Old Museum, Lorne. E-mail: cid\\@x.org]\n\n= Introduction\nThe town lies by the sea.");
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

#[test]
fn what_a_paper_is_is_nobody() {
    for kind in [
        "An Essay",
        "Final Report, Project FP-2231",
        "Experimental Evidence",
        "Field Notes",
        "Estudo de caso",
        "Eine Fallstudie",
        "Version 3, 12 pages",
        "Commissioned by the North Trust",
    ] {
        let p = page(&format!("{kind}\n\nAnn Bee\n\nCid Dee\n\nNorth College"));
        let want = ["Ann Bee @ North College", "Cid Dee @ North College"];
        assert_eq!(people(&p), want, "{kind}");
        let p = page(&format!("Ann Bee\n\n{kind}"));
        assert_eq!(people(&p), ["Ann Bee @ "], "{kind}");
        assert!(tex(&p, "prl").contains(kind), "{kind}");
    }
}

#[test]
fn a_star_behind_the_town_is_for_the_person() {
    let law = |line: &str, note: &str| {
        whole(&format!("#text(15pt)[*Slow Snails*]\n\n{line}#super[\\*]\n\n#text(8pt)[#super[\\*] {note}]\n\n{TEXT}"))
    };
    let said = "Die Autorin lehrt an der Universität Lorne.";
    for (line, who) in [
        ("Prof. Dr. Ann Bee, Lorne", "Prof. Dr. Ann Bee @ Lorne"),
        ("Rechtsanwältin Ann Bee, Lorne", "Ann Bee @ Lorne"),
        (
            "Dr. Ann Bee, LL.M., Bad Lorne",
            "Dr. Ann Bee, LL.M. @ Bad Lorne",
        ),
        (
            "Ann Bee, Richterin am Landgericht, Lorne",
            "Ann Bee @ Lorne",
        ),
    ] {
        let p = law(line, said);
        assert_eq!(people(&p), [who], "{line}");
        assert!(note(&p, 0).contains(said), "{line}: {}", note(&p, 0));
    }
    let p = law(
        "Dr. Ann Bee, Notarin, und Dr. Cid Dee, Rechtsanwalt, beide Lorne",
        "Die Verfasser danken Herrn Uhl.",
    );
    assert_eq!(people(&p), ["Dr. Ann Bee @ Lorne", "Dr. Cid Dee @ Lorne"]);
}

#[test]
fn one_mark_leads_to_the_house_and_to_the_mail() {
    for (a, b) in [("1", "2"), ("a", "b"), ("†", "‡")] {
        let house = format!("#super[{a}]North College, #super[{b}]Old Museum");
        let mail = format!("#super[{a}]ann\\@x.org, #super[{b}]cid\\@y.org");
        for below in [format!("{house}\n\n{mail}"), format!("{mail}\n\n{house}")] {
            let p = page(&format!(
                "Ann Bee#super[{a}], Cid Dee#super[{b}]\n\n{below}"
            ));
            assert_eq!(
                people(&p),
                ["Ann Bee @ North College", "Cid Dee @ Old Museum"]
            );
            assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@x.org"));
            assert_eq!(p.front.authors[1].email.as_deref(), Some("cid@y.org"));
            assert!(!tex(&p, "prl").contains("From the original"), "{below}");
        }
    }
}

#[test]
fn a_footnote_that_tells_of_each_in_turn() {
    let p =
        page("Ann Bee and Cid Dee#footnote[Bee: North College. Dee: Zorn, Oslo. We thank nobody.]");
    assert_eq!(
        people(&p),
        ["Ann Bee @ North College", "Cid Dee @ Zorn, Oslo"]
    );
    assert!(tex(&p, "prl").contains("We thank nobody."));
    let p = page("Ann Bee#footnote[J.D. 2022, North Law School; B.A. 2018, Old College.]");
    assert_eq!(people(&p), ["Ann Bee @ "]);
    assert!(note(&p, 0).contains("J.D. 2022, North Law School"));
}

#[test]
fn a_role_below_the_name_is_no_line_of_the_address() {
    let p = page("Ann Bee \\\nOld Museum\n\nCid Dee \\\n(corresponding author) \\\nNorth College \\\ncid\\@x.org");
    assert_eq!(
        people(&p),
        ["Ann Bee @ Old Museum", "Cid Dee @ North College"]
    );
    assert!(p.front.authors[1].corresponding && !p.front.authors[0].corresponding);
}

#[test]
fn a_house_and_when() {
    for line in [
        "North College – Année 2020-2021",
        "North College\n\nLorne 2018",
    ] {
        let p = page(&format!("Ann Bee\n\n{line}"));
        assert_eq!(people(&p), ["Ann Bee @ North College"], "{line}");
    }
}

#[test]
fn the_teacher_of_a_course_is_no_author() {
    let p = whole(&format!("#align(right)[Ann Bee \\\nHIST 304: Snails \\\nDr. Calder \\\n9 December 2021]\n\n#align(center)[#text(15pt)[*Slow Snails*]]\n\n{TEXT}"));
    assert_eq!(people(&p), ["Ann Bee @ "]);
    assert!(tex(&p, "prl").contains("Dr. Calder"));
}

#[test]
fn who_made_it_in_other_words() {
    for (line, who) in [
        ("Interviewed and edited by Ann Bee", "Ann Bee"),
        ("Compiled by Ann Bee", "Ann Bee"),
        ("Rapport udarbejdet af Ann Bee", "Ann Bee"),
        ("Írta: Bee Anna", "Bee Anna"),
        ("Coordinator: Ann Bee, North College", "Ann Bee"),
    ] {
        let p = page(&format!("{line}\n\nNorth College"));
        assert_eq!(people(&p), [format!("{who} @ North College")], "{line}");
    }
}

#[test]
fn a_title_before_the_name_is_enough() {
    let p = page("Lect. univ. dr. Ann Bee\n\nmgr Cid Dee\n\nUniversitatea Lorne");
    assert_eq!(
        people(&p),
        [
            "Lect. univ. dr. Ann Bee @ Universitatea Lorne",
            "mgr Cid Dee @ Universitatea Lorne"
        ]
    );
}

#[test]
fn one_house_behind_a_dash_and_houses_in_columns() {
    let p = page("Ann Bee · Cid Dee — North College");
    let want = ["Ann Bee @ North College", "Cid Dee @ North College"];
    assert_eq!(people(&p), want);
    let p = page("Ann Bee | Cid Dee | Eve Fay\n\nOld Museum | North College | Old Museum");
    assert_eq!(
        people(&p),
        [
            "Ann Bee @ Old Museum",
            "Cid Dee @ North College",
            "Eve Fay @ Old Museum"
        ]
    );
    let p = page("Ann Bee (Old Museum; North College) and Cid Dee (Old Museum)");
    assert_eq!(
        people(&p),
        [
            "Ann Bee @ Old Museum | North College",
            "Cid Dee @ Old Museum"
        ]
    );
}

#[test]
fn a_form_with_the_title_over_it() {
    let p = whole(&format!("#table(columns: 2, table.cell(colspan: 2)[#text(16pt)[*Slow Snails*]], [*Author*], [Ann Bee], [*Affiliation*], [North College], [*Date*], [12 August 2017])\n\n{TEXT}"));
    assert_eq!(plain(&p.front.title), "Slow Snails");
    assert_eq!(people(&p), ["Ann Bee @ North College"]);
}

#[test]
fn a_client_is_no_author() {
    let p = page("#grid(columns: 2, column-gutter: 20pt, [*Prepared for:* \\ Lorne County Roads \\ 14 Mill Lane], [*Prepared by:* \\ Ann Bee, P.Eng. \\ Bee Structural Ltd])");
    assert_eq!(people(&p), ["Ann Bee, P.Eng. @ Bee Structural Ltd"]);
    assert!(tex(&p, "prl").contains("Lorne County Roads"));
}

#[test]
fn family_names_that_the_data_has_in_full_are_shown() {
    let p = whole(&format!("#set document(author: (\"Ann Bee\", \"Cid Dee\"))\n#align(center)[#text(16pt)[*Slow Snails*] \\ _Wind, Leisure, Law_ \\ Bee & Dee \\ North College]\n\n{TEXT}"));
    assert!(!p.front.anonymous);
    let want = ["Bee @ North College", "Dee @ North College"];
    assert_eq!(people(&p), want);
}

#[test]
fn the_text_of_a_section_at_the_end_is_no_address() {
    let p = whole(&format!("#align(center)[#text(17pt)[*Slow Snails*] \\ Ann Bee]\n\n{TEXT}\n\n= Archival Sources\n\nCity Archive, box 7.\n"));
    assert_eq!(people(&p), ["Ann Bee @ "]);
    assert!(tex(&p, "acm-sigconf").contains("City Archive, box 7."));
}

#[test]
fn each_name_with_a_house_on_one_line() {
    for (line, want) in [
        (
            "Ann Bee, North College; Cid Dee, Old Museum",
            ["Ann Bee @ North College", "Cid Dee @ Old Museum"],
        ),
        (
            "A. Bee, Bee Boatyard, Scotland; C. Dee, North College, Norway",
            ["A. Bee @ Bee Boatyard, Scotland", "C. Dee @ North College, Norway"],
        ),
        (
            "Ann Bee, Peregrine Data; Cid Dee, same",
            ["Ann Bee @ Peregrine Data", "Cid Dee @ Peregrine Data"],
        ),
        (
            "Ann Bee / North College\n\nCid Dee / independent scholar",
            ["Ann Bee @ North College", "Cid Dee @ "],
        ),
        (
            "*Ann Bee* #h(6pt) _North College_ #h(6pt) `ann@x.org` \\\n*Cid Dee* #h(6pt) _Old Museum_ #h(6pt) `cid@x.org`",
            ["Ann Bee @ North College", "Cid Dee @ Old Museum"],
        ),
    ] {
        assert_eq!(people(&page(line)), want, "{line}");
    }
    let p = page("Ann Bee, Cid Dee; Eve Fay, Gil Hay");
    let want = ["Ann Bee @ ", "Cid Dee @ ", "Eve Fay @ ", "Gil Hay @ "];
    assert_eq!(people(&p), want);
}

#[test]
fn a_row_of_things_is_no_row_of_people() {
    for row in [
        "Provenance, Damage, Repair",
        "Local Knowledge, Law, and Liability on the Lorne",
    ] {
        let p = page(&format!("{row}\n\nAnn Bee\n\nNorth College"));
        assert_eq!(people(&p), ["Ann Bee @ North College"], "{row}");
        assert_eq!(plain(&p.front.subtitle), row);
    }
}

#[test]
fn words_that_say_name_in_a_form() {
    for word in ["Naam", "Jméno", "Nimi", "Nombre", "Imię i nazwisko"] {
        let p = page(&format!(
            "Masterscriptie Geschiedenis\n\n{word}: Ann Bee\n\nNorth College, 30 juni 2017"
        ));
        assert_eq!(people(&p), ["Ann Bee @ North College"], "{word}");
    }
}

#[test]
fn an_independent_scholar_with_a_mark() {
    let p = page("Ann Bee#super[a], Cid Dee#super[b]\n\n#super[a] North College \\\n#super[b] Independent scholar");
    let want = ["Ann Bee @ North College", "Cid Dee @ Independent scholar"];
    assert_eq!(people(&p), want);
}

#[test]
fn two_people_over_one_house() {
    for (names, house) in [
        ("Ann Bee, Cid Dee", "Kestrel Water, North College"),
        (
            "Ann Bee and Cid Dee",
            "Kestrel Water, North College, Norway",
        ),
        (
            "Ann Bee, Cid Dee",
            "Kenniscentrum Water, Hogeschool Oostwijk",
        ),
    ] {
        let p = page(&format!("{names}\n\n{house}"));
        let want = [format!("Ann Bee @ {house}"), format!("Cid Dee @ {house}")];
        assert_eq!(people(&p), want);
    }
    let p = page("Ann Bee, Old Museum\n\nCid Dee, North College");
    assert_eq!(
        people(&p),
        ["Ann Bee @ Old Museum", "Cid Dee @ North College"]
    );
}

#[test]
fn somebody_without_a_house_among_others() {
    let p = page("Ann Bee, North College \\\nCid Dee, independent scholar \\\nEve Fay, Old Museum");
    let want = [
        "Ann Bee @ North College",
        "Cid Dee @ ",
        "Eve Fay @ Old Museum",
    ];
    assert_eq!(people(&p), want);
    assert!(note(&p, 1).contains("independent scholar"));
}

#[test]
fn a_name_no_list_knows_is_still_an_author() {
    let p = page("Henrike Vollbrecht\n\nSamuel Bee\n\nNorth College");
    let want = [
        "Henrike Vollbrecht @ North College",
        "Samuel Bee @ North College",
    ];
    assert_eq!(people(&p), want);
}

#[test]
fn the_last_words_of_a_derivation_are_no_address() {
    let p = whole(&format!("#align(center)[#text(17pt)[*Slow Snails*] \\ Ann Bee]\n\n{TEXT}\n\nInserting this gives\n$ x = v , $\nwhich, solved for $v$, is up to the sign convention for $x$.\n"));
    assert_eq!(people(&p), ["Ann Bee @ "]);
    assert!(tex(&p, "prl").contains("sign convention"));
}

#[test]
fn a_sentence_about_the_author_gives_the_place() {
    let p = page("Ann Bee\n\nAnn Bee is a curator at the Old Museum of Lorne.");
    assert_eq!(people(&p), ["Ann Bee @ Old Museum of Lorne"]);
    assert!(note(&p, 0).contains("is a curator"));
}

#[test]
fn a_school_the_page_prints_once_is_not_printed_twice() {
    let chapter = |below: &str| {
        whole(&format!("#let chapter(title: \"\", candidate: \"\", school: \"\", body) = {{\n  set document(title: title, author: candidate)\n  align(center, text(9pt, gray)[Excerpt from the doctoral thesis of #candidate, #school])\n  heading(level: 1, title)\n  {below}\n  body\n}}\n#show: chapter.with(title: \"Slow Snails of the North\", candidate: \"Ann Bee\", school: \"Harbour Technical University\")\n\n{TEXT}"))
    };
    let once = chapter("");
    assert_eq!(people(&once), ["Ann Bee @ Harbour Technical University"]);
    let out = tex(&once, "prl");
    assert_eq!(
        out.matches("Harbour Technical University").count(),
        1,
        "{out}"
    );
    assert!(
        out.contains("Excerpt from the doctoral thesis of Ann Bee}"),
        "{out}"
    );
    // Printed under the name as well: the note stays whole.
    let twice = chapter("align(center)[#candidate \\ #school]");
    let out = tex(&twice, "prl");
    assert_eq!(
        out.matches("Harbour Technical University").count(),
        2,
        "{out}"
    );
}
