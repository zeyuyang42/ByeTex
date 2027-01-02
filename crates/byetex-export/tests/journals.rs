//! Title pages, packages and house style per journal.

use std::fs;

use byetex_export::ir::{Affiliation, Author, Front, Inline, Paper};
use byetex_export::journals::{all, find};
use byetex_export::{export, Options};

fn paper() -> Paper {
    let text = |t: &str| vec![Inline::Text(t.into())];
    let place = |name: &str, city: &str| Affiliation {
        institution: name.into(),
        city: Some(city.into()),
        country: Some("Norway".into()),
        ..Default::default()
    };
    Paper {
        front: Front {
            title: text("A title"),
            authors: vec![
                Author {
                    short: None,
                    name: "Ada B. Lovelace".into(),
                    email: Some("ada_l@example.org".into()),
                    orcid: Some("0000-0002-1825-0097".into()),
                    affiliations: vec![0, 1],
                    corresponding: true,
                    equal_contribution: true,
                    url: Some("https://ada.example.org".into()),
                    membership: Some("Member, IEEE".into()),
                    note: Some(text("Now at home.")),
                },
                Author {
                    name: "Charles Babbage".into(),
                    equal_contribution: true,
                    note: Some(text("On leave.")),
                    affiliations: vec![0],
                    ..Default::default()
                },
            ],
            affiliations: vec![
                place("First University", "Oslo"),
                place("Second Lab", "Bergen"),
            ],
            abstract_: vec![byetex_export::ir::Block::Par(text("What we did."))],
            keywords: vec![text("engines"), text("notes")],
            subtitle: text("Beneath the title"),
            date: text("3 May 1843"),
            thanks: vec![text("Paid by the Crown.")],
            unplaced: vec![text("MSC codes: 11A05"), text("Draft of a memoir")],
            ..Default::default()
        },
        ..Default::default()
    }
}

fn print(journal: &str, paper: &Paper) -> String {
    byetex_export::write::write(paper, find(journal).unwrap()).tex
}

#[track_caller]
fn has(tex: &str, needles: &[&str]) {
    for needle in needles {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
}

#[test]
fn jmlr_keeps_the_orcid_as_a_comment() {
    let out = byetex_export::write::write(&paper(), find("jmlr").unwrap());
    has(
        &out.tex,
        &["% From the original title page: Ada B. Lovelace, ORCID 0000-0002-1825-0097\n"],
    );
    assert!(!out.tex.contains("ORCID: "), "{}", out.tex);
    assert!(out.warnings.iter().any(|w| w.contains("0000-0002-1825")));
}

#[test]
fn ids_are_unique_and_many() {
    let mut ids: Vec<_> = all().map(|j| j.id).collect();
    let count = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), count);
    assert!(count >= 50, "{count}");
}

#[test]
fn every_journal_prints_everything_the_title_page_has() {
    let paper = paper();
    let mut lost = Vec::new();
    for journal in all() {
        let out = byetex_export::write::write(&paper, journal);
        let tex = out.tex;
        // A class without a place for the date keeps it as a comment.
        let comment = tex.contains("% From the original title page: 3 May 1843\n");
        let told = out.warnings.iter().any(|w| w.contains("3 May 1843"));
        if comment != told || !tex.contains("3 May 1843") {
            lost.push(format!("{}: the date", journal.id));
        }
        if !tex.contains("0000-0002-1825-0097") {
            lost.push(format!("{}: the ORCID", journal.id));
        }
        let printed = |l: &&str| !l.trim_start().starts_with('%');
        let tex: Vec<&str> = tex.lines().filter(printed).collect();
        let tex = tex.join("\n");
        for needle in [
            "A title",
            "Lovelace",
            "Babbage",
            "First University",
            "Second Lab",
            "What we did.",
            "engines",
            "notes",
            "eneath the title",
            "Paid by the Crown",
            "11A05",
            "Draft of a memoir",
            "Now at home.",
            "On leave.",
            "ada.example.org",
            "Equal contribution",
        ] {
            if !tex.contains(needle) {
                lost.push(format!("{}: {needle}", journal.id));
            }
        }
        assert!(
            tex.contains("ada_l@example.org")
                || tex.contains("ada\\_l@")
                || tex.contains("ada\\_\\allowbreak{}l@"),
            "{}: no address\n{tex}",
            journal.id
        );
    }
    assert!(lost.is_empty(), "{}", lost.join("\n"));
}

#[test]
fn every_journal_survives_an_empty_title_page() {
    for journal in all() {
        let tex = print(journal.id, &Paper::default());
        assert!(tex.contains("\\end{document}"), "{}", journal.id);
    }
}

#[test]
fn front_matter_follows_the_class() {
    let paper = paper();
    let before = |tex: &str, a: &str, b: &str| {
        let (i, j) = (tex.find(a), tex.find(b));
        assert!(i.is_some() && j.is_some() && i < j, "{a} before {b}\n{tex}");
    };
    let acm = print("acm-sigconf", &paper);
    before(&acm, "\\begin{abstract}", "\\maketitle");
    has(
        &acm,
        &[
            "\\institution{First University}",
            "\\orcid{0000-0002-1825-0097}",
        ],
    );
    let ieee = print("ieee", &paper);
    before(&ieee, "\\maketitle", "\\begin{abstract}");
    has(&ieee, &["\\begin{IEEEkeywords}"]);
    let elsevier = print("elsevier", &paper);
    has(
        &elsevier,
        &[
            "\\begin{frontmatter}",
            "\\affiliation[1]",
            "\\cortext[cor1]",
        ],
    );
    let prl = print("prl", &paper);
    has(
        &prl,
        &[
            "\\affiliation{First University, Oslo, Norway}",
            "ada\\_l@example.org}",
        ],
    );
    let lncs = print("lncs", &paper);
    has(
        &lncs,
        &[
            "\\inst{1,2}",
            "\\orcidID{0000-0002-1825-0097}",
            "\\institute{",
        ],
    );
    let ams = print("ams", &paper);
    before(&ams, "\\begin{abstract}", "\\maketitle");
}

#[test]
fn an_address_shared_by_authors_is_printed_once() {
    let paper = paper();
    for id in [
        "elsevier",
        "lncs",
        "arxiv",
        "mnras",
        "spie",
        "nature",
        "ams",
        "ieee-conference",
    ] {
        let tex = print(id, &paper);
        assert_eq!(tex.matches("First University").count(), 1, "{id}\n{tex}");
    }
}

#[test]
fn packages_the_class_loads_are_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    fs::write(&path, "= One\n$x$ and #link(\"https://a.org\")[a].").unwrap();
    let tex = |id: &str| {
        let options = Options {
            journal: id.into(),
            ..Default::default()
        };
        export(&path, &options).unwrap().tex
    };
    assert!(!tex("acm").contains("{hyperref}"));
    assert!(tex("ieee").contains("[hidelinks]{hyperref}"));
}

#[test]
fn asce_theses_have_an_address() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    let bib = "@book{a, title={A}, year={1}}\n@phdthesis{b, title={B}, author={C D}, school={E}, year={2000}}\n";
    std::fs::write(dir.path().join("refs.bib"), bib).unwrap();
    std::fs::write(&path, "See @a and @b.\n#bibliography(\"refs.bib\")").unwrap();
    let options = byetex_export::Options {
        journal: "asce".into(),
        ..Default::default()
    };
    let export = byetex_export::export(&path, &options).unwrap();
    let bib = export.assets.iter().find(|a| a.path == "refs.bib").unwrap();
    let bib = String::from_utf8_lossy(&bib.data);
    assert_eq!(bib.matches("address = {}").count(), 1, "{bib}");
}

#[test]
fn ams_titles_can_have_accents() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    let run = |journal: &str, title: &str| {
        std::fs::write(
            &path,
            format!("#set document(title: [{title}])\n#title()\n= One\nText."),
        )
        .unwrap();
        let options = byetex_export::Options {
            journal: journal.into(),
            ..Default::default()
        };
        byetex_export::export(&path, &options).unwrap().tex
    };
    assert!(run("ams", "Le « corps »").contains("\\usepackage{textcase}"));
    assert!(run("asce", "Le « corps »").contains("MakeTextUppercase"));
    assert!(!run("mnras", "The body").contains("textcase"));
    assert!(!run("ams", "The body").contains("textcase"));
}

/// The paper of [`paper`] in French, with its own words.
fn french() -> Paper {
    let mut paper = paper();
    paper.lang = "fr".into();
    paper.front.wording = byetex_export::ir::Wording {
        abstract_: None,
        keywords: Some("Mots-clefs".into()),
        corresponding: Some("Autrice correspondante".into()),
        equal: Some("Contribution égale des deux.".into()),
    };
    paper
}

#[test]
fn fixed_phrases_are_the_papers_own() {
    let paper = french();
    for journal in all() {
        let tex = print(journal.id, &paper);
        let head = tex.split("\\section").next().unwrap();
        assert!(tex.contains("Mots-clefs"), "{}", journal.id);
        for english in [
            "is with",
            "are with",
            "Equal contribution",
            "Manuscript dated",
            "Correspondence",
        ] {
            assert!(!head.contains(english), "{}: {english}\n{head}", journal.id);
        }
        // These classes print equal notes once, or with each name in one list.
        let own_way = ["revtex4-2", "aastex631", "achemso", "quantumarticle"];
        let times = if own_way.contains(&journal.class) {
            2
        } else {
            1
        };
        assert_eq!(
            head.matches("Contribution égale").count(),
            times,
            "{}:\n{head}",
            journal.id
        );
        if head.contains("orresponding author") || head.contains("Contact author") {
            panic!("{}: English\n{head}", journal.id);
        }
    }
    for id in ["ieee", "acm-sigconf", "prb", "elsevier", "lncs"] {
        let tex = print(id, &paper);
        has(&tex, &["Autrice correspondante"]);
    }
}

#[test]
fn mnras_floats_take_no_placement() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    let body =
        "= One\n#figure(rect(), caption: [A]) <a>\n#figure(table([b]), caption: [B]) <b>\n@a @b";
    std::fs::write(&path, body).unwrap();
    let options = Options {
        journal: "mnras".into(),
        ..Default::default()
    };
    let tex = export(&path, &options).unwrap().tex;
    has(&tex, &["\\begin{figure}\n", "\\begin{table}\n"]);
}

#[test]
fn acm_prints_its_own_conference_data() {
    let mut paper = paper();
    let line = |t: &str| vec![Inline::Text(t.into())];
    paper.front.unplaced = vec![
        vec![
            Inline::Text("CCS Concepts: • ".into()),
            Inline::Strong(line("Human-centered computing")),
            Inline::Text(" → ".into()),
            Inline::Emph(line("Touch screens")),
            Inline::Text("; Field studies.".into()),
        ],
        line("Ada B. Lovelace. 1843. A title. In Proceedings of Engines (ENG '43)."),
        line("Draft of a memoir"),
    ];
    let tex = print("acm-sigconf", &paper);
    has(
        &tex,
        &[
            "[sigconf]",
            "% TODO: ACM also wants the CCSXML block",
            "\\ccsdesc[300]{Human-centered computing~Touch screens}",
            "\\ccsdesc[500]{Human-centered computing~Field studies}",
        ],
    );
    paper.front.event = Some(byetex_export::ir::Event {
        name: "Proceedings of Engines".into(),
        short: "ENG '43".into(),
        date: "June 2–5".into(),
        place: "London".into(),
        year: "1843".into(),
        doi: "10.1/x".into(),
        ..Default::default()
    });
    let tex = print("acm-sigconf", &paper);
    has(
        &tex,
        &[
            "[sigconf]",
            "\\acmConference[ENG '43]{Engines}{June 2--5, 1843}{London}",
            "\\acmDOI{10.1/x}",
            "Draft of a memoir",
        ],
    );
    assert!(!tex.contains("1843. A title"), "{tex}");
    // Elsewhere all of it stays text.
    has(&print("ieee", &paper), &["1843. A title"]);
}

#[test]
fn codes_go_into_their_command() {
    let paper = paper();
    has(
        &print("ams", &paper),
        &["\\subjclass[2020]{11A05}", "\\noindent Draft of a memoir"],
    );
    has(&print("ieee", &paper), &["\\noindent MSC codes: 11A05"]);
}

#[test]
fn a_running_title_ends_before_a_preposition() {
    let mut paper = paper();
    let title = "Clustered horseshoe priors for treatment effects in multi-site trials";
    paper.front.title = vec![Inline::Text(title.into())];
    has(
        &print("mnras", &paper),
        &["\\title[Clustered horseshoe priors]{Clustered"],
    );
}

#[test]
fn running_heads_of_ams_classes_fit() {
    let mut paper = paper();
    paper.front.title = vec![Inline::Text("Moving Targets to Thumbs".into())];
    let sub = "Comparing Shifted and Fan-Shaped Home Screens for One-Handed Use";
    paper.front.subtitle = vec![Inline::Text(sub.into())];
    let first = paper.front.authors[0].clone();
    let named = |name: &str| byetex_export::ir::Author {
        name: name.into(),
        ..first.clone()
    };
    paper.front.authors = ["Radoslava Minkova", "Haruto Blackwood", "Tensaye Lindqvist"]
        .map(named)
        .to_vec();
    let short = print("ams", &paper);
    has(
        &short,
        &[
            "\\title[Moving Targets to Thumbs]{Moving",
            "\\author{Haruto Blackwood}",
        ],
    );
    paper.front.authors.push(named("Marguerite Osei-Tutu"));
    has(
        &print("ams", &paper),
        &["\\author[H. Blackwood]{Haruto Blackwood}"],
    );
    for name in ["Ann Alphabetical", "Bea Alphabetical"] {
        paper.front.authors.push(named(name));
    }
    has(
        &print("annals", &paper),
        &["\\renewcommand{\\shortauthors}{R. Minkova et al.}"],
    );
}

#[test]
fn apa_counts_an_author_without_an_address() {
    let mut paper = paper();
    paper.front.authors[1].affiliations.clear();
    has(&print("apa", &paper), &["\\authorsnames[{1,2},~]"]);
}

#[test]
fn acm_marks_what_only_acm_knows() {
    for id in ["acm", "acm-sigconf", "acm-review", "acm-tog"] {
        let tex = print(id, &paper());
        assert!(!tex.contains("nonacm"), "{tex}");
        has(
            &tex,
            &[
                "\\setcopyright{acmlicensed} % TODO",
                "\\acmDOI{10.1145/nnnnnnn.nnnnnnn} % TODO",
                "% TODO: ACM asks for concepts",
                "% \\begin{CCSXML}",
            ],
        );
    }
    has(
        &print("acm-sigconf", &paper()),
        &["\\acmConference[", "} % TODO"],
    );
    has(&print("acm", &paper()), &["% \\acmJournal{TODS} % TODO"]);
}

#[test]
fn tufte_and_asce_take_commands_and_addresses() {
    let mut paper = paper();
    paper.front.title = vec![
        Inline::Text("The gene ".into()),
        Inline::Emph(vec![Inline::Text("MYB9".into())]),
    ];
    has(
        &print("tufte", &paper),
        &["\\title[{The gene MYB9}]{The gene \\emph{MYB9}"],
    );
    paper.bib = vec![byetex_export::ir::BibFile {
        name: "r.bib".into(),
        text: "@misc{a,\n  title = {A},\n  url = {https://a.org/#b%20c},\n}\n".into(),
    }];
    let out = byetex_export::write::write(&paper, find("asce").unwrap());
    let bib = String::from_utf8(out.assets[0].data.clone()).unwrap();
    assert!(
        bib.contains("url = {\\url{https://a.org/#b%20c}},"),
        "{bib}"
    );
}

#[test]
fn notes_of_an_acm_subtitle_stand_behind_it() {
    let paper = r#"#set document(title: "T")
#align(center)[#text(20pt)[*A title*] \ #text(14pt)[A subtitle#footnote[Read in May.]]]
= One
Text."#;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.typ");
    std::fs::write(&path, paper).unwrap();
    let options = byetex_export::Options {
        journal: "acm-tog".into(),
        ..Default::default()
    };
    let tex = byetex_export::export(&path, &options).unwrap().tex;
    let inside = tex.split("\\begin{abstract}").next().unwrap();
    assert!(inside.contains("\\subtitlenote{Read in May.}"), "{tex}");
}

fn exported(journal: &str, files: &[(&str, &str)]) -> String {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    let options = byetex_export::Options {
        journal: journal.into(),
        ..Default::default()
    };
    let path = dir.path().join(files[0].0);
    byetex_export::export(&path, &options).unwrap().tex
}

#[test]
fn a_licence_of_the_template_reaches_acm() {
    let template = "#let paper(title: none, conference: none, doc) = {\n\
        align(center)[#text(18pt)[*#title*] \\ #emph(conference)]\n\
        place(bottom + left, float: true, text(7pt)[This work is licensed under a Creative Commons Attribution-NonCommercial 4.0 License.])\n\
        doc\n}";
    let paper = "#import \"t.typ\": paper\n#show: paper.with(title: \"A title\", conference: [EMPIR '25, Workshop on Programs, Brattholm])\n= One\nText.";
    let tex = exported("acm-sigconf", &[("p.typ", paper), ("t.typ", template)]);
    assert!(tex.contains("\\setcctype{by-nc}"), "{tex}");
    assert!(tex.contains("\\def\\@ACM@copyright@check@cc{}"), "{tex}");
    assert!(
        tex.contains("\\acmConference[EMPIR '25]{Workshop on Programs}"),
        "{tex}"
    );
}

#[test]
fn long_lines_of_authors_end_in_mnras() {
    let paper = "#align(center)[#text(18pt)[*A title*]\n\n\
        Alexandra Montgomery#super[1], Bartholomew Featherstone#super[1], Clementine Harrington#super[1], Demetrius Papadopoulos#super[1]\n\n\
        #super[1]Department of Physics and Astronomy, University of Somewhere Far Away, 12 Long Street Name, Some Large City 12345, A Large Country]\n= One\nText.";
    let tex = exported("mnras", &[("p.typ", paper)]);
    assert!(tex.contains("\\newauthor\nand Demetrius"), "{tex}");
    let long = tex.lines().find(|l| l.contains("Department of Physics"));
    assert!(long.unwrap().ends_with("\\\\"), "{tex}");
}

#[test]
fn asce_name_tag_fits_the_foot() {
    let paper = "#align(center)[#text(18pt)[*A title*]\n\n\
        Alexandra Montgomery-Featherstone and Demetrius Papadopoulos-Lindqvist]\n= One\nText.";
    let tex = exported("asce", &[("p.typ", paper)]);
    assert!(
        tex.contains("\\NameTag{A. Montgomery-Featherstone et al.}"),
        "{tex}"
    );
}

#[test]
fn tufte_running_head_keeps_chinese_whole() {
    let paper =
        "#align(center)[#text(18pt)[*Beetles in 里山 (_satoyama_) woods*]\n\nJane Roe]\n= One\nText.";
    let tex = exported("tufte", &[("p.typ", paper)]);
    assert!(tex.contains("[{Beetles in \\NoCaseChange{里山}"), "{tex}");
}

#[test]
fn letters_that_are_pictures_survive_a_class_without_pictures() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.typ");
    std::fs::write(&path, "= One\nThe letter ə and n\u{329} here.").unwrap();
    let run = |journal: &str| {
        let options = byetex_export::Options {
            journal: journal.into(),
            ..Default::default()
        };
        byetex_export::export(&path, &options).unwrap().tex
    };
    let tex = run("nature");
    assert!(
        tex.contains("\\let\\letterpicture\\includegraphics"),
        "{tex}"
    );
    assert_eq!(tex.matches("{\\letterpicture[page=").count(), 2, "{tex}");
    assert!(!tex.contains("\\includegraphics["), "{tex}");
    assert!(!run("ieee").contains("letterpicture"));
}

#[test]
fn addresses_are_printed_where_the_first_author_has_an_accent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.typ");
    let paper = |name: &str| {
        let source = format!("#align(center)[#text(17pt)[*On rings*]\n\n{name}\n\nUniversity of Northfield]\n\n= One\nText.");
        std::fs::write(&path, source).unwrap();
        let options = byetex_export::Options {
            journal: "israel".into(),
            ..Default::default()
        };
        byetex_export::export(&path, &options).unwrap().tex
    };
    assert!(paper("Émile Bee").contains("\\patchcmd{\\@setauthors}{\\if\\authors}"));
    assert!(!paper("Emil Bee").contains("patchcmd"));
}
