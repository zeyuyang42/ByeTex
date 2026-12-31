//! A title page is read as a whole: the reading that explains all of its lines
//! together wins, not the best guess for each line.

use byetex_export::ir::{Inline, Paper};
use byetex_export::journals::find;
use byetex_export::{read, Options};

const TEXT: &str = "*Abstract.* We looked at thirty bridges and found that most of them were red. The method is simple.\n\n= Introduction\nThe town lies by the sea, and nine of its streets were lit when we came.\n";
const JOURNALS: &[&str] = &["prl", "ieee", "acm-sigconf", "elsevier", "lncs"];

fn whole(text: &str) -> Paper {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    std::fs::write(&path, text).unwrap();
    read(&path, &Options::default()).unwrap()
}

fn page(head: &str, lines: &str) -> Paper {
    whole(&format!("#align(center)[{head}\n\n{lines}\n]\n\n{TEXT}"))
}

fn below(lines: &str) -> Paper {
    page("#text(17pt)[*Slow Snails*]", lines)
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

fn title(p: &Paper) -> String {
    let sub = plain(&p.front.subtitle);
    format!("{} {sub}", plain(&p.front.title))
        .trim()
        .to_string()
}

#[test]
fn a_title_that_ends_open_goes_on() {
    let bee = "Ann Bee\n\nNorth College";
    for (first, second) in [
        ("BREAD AND BALLOTS:", "GRAIN PRICES, TURNOUT, AND TRUST"),
        (
            "Bread, Beer, and Barley:",
            "Grain Markets, Mills, and Municipal Power",
        ),
        ("Of Salt, Snow,", "Winter Roads and Towns"),
    ] {
        for head in [
            format!("*{first} \\ {second}*"),
            format!("#text(14pt)[*{first}*\\ *{second}*]"),
        ] {
            let p = page(&head, bee);
            assert_eq!(people(&p), ["Ann Bee @ North College"], "{head}");
            assert_eq!(title(&p), format!("{first} {second}"), "{head}");
        }
    }
}

#[test]
fn towns_in_a_subtitle_are_no_authors() {
    let p = below("#text(13pt)[_Ann Arbor, Oxford and Kyoto Compared_]\n\nPhilippa Rook");
    assert_eq!(people(&p), ["Philippa Rook @ "]);
    assert!(tex(&p, "prl").contains("Ann Arbor, Oxford and Kyoto Compared"));
}

#[test]
fn signs_stand_between_names() {
    for sign in ["·", "⋄", "$dot.c$", "•", "$bullet$", "◦", "|"] {
        let p = below(&format!(
            "Íñigo Lasarte Oca {sign} Wara Choque {sign} Belén Sanz-Prieto\n\nGrupo de Óptica, Universidad de Valdemorra"
        ));
        let names: Vec<&str> = p.front.authors.iter().map(|a| a.name.as_str()).collect();
        let want = ["Íñigo Lasarte Oca", "Wara Choque", "Belén Sanz-Prieto"];
        assert_eq!(names, want, "{sign}");
        assert_eq!(title(&p), "Slow Snails", "{sign}");
    }
}

#[test]
fn a_sentence_on_where_people_work_gives_only_the_place() {
    let p = below("Ann Bee#super[1] and Cid Dee#super[2]\n\n#text(8pt)[#super[1] A. Bee is with the Tide Laboratory, North College, Oslo. \\ #super[2] C. Dee is with the Ice Office, Lorne.]");
    let want = [
        "Ann Bee @ Tide Laboratory, North College, Oslo",
        "Cid Dee @ Ice Office, Lorne",
    ];
    assert_eq!(people(&p), want);
    assert!(!tex(&p, "prl").contains("are with"));
}

#[test]
fn labelled_sentences_give_places_and_mails() {
    let p = below("Ann Bee and Cid Dee\n\n#place(bottom, float: true)[#text(8pt)[Bee: North College (email: bee\\@example.org). Dee: Harbour Institute of Technology (email: dee\\@example.org). We thank Mina Orr.]]");
    let want = [
        "Ann Bee @ North College",
        "Cid Dee @ Harbour Institute of Technology",
    ];
    assert_eq!(people(&p), want);
    let mails: Vec<_> = p.front.authors.iter().map(|a| a.email.as_deref()).collect();
    assert_eq!(mails, [Some("bee@example.org"), Some("dee@example.org")]);
    assert_eq!(tex(&p, "prl").matches("bee@example.org").count(), 1);
    assert!(tex(&p, "prl").contains("We thank Mina Orr"));
}

#[test]
fn the_publisher_of_a_cover_is_nobodys_address() {
    let p = whole(&format!("#align(center)[HARBOUR INSTITUTE OF LABOUR\n\n#text(17pt)[*Slow Snails*]\n\nAnn Bee\\ Cid Dee\n\nWorking Paper 212\n\nHARBOUR INSTITUTE OF LABOUR \\ 3 Quay Street, Lorne \\ May 2021]\n#pagebreak()\n#align(center)[*Slow Snails* \\ Ann Bee and Cid Dee]\n\nAnn Bee \\ Department of Law \\ North College\n\nCid Dee \\ Old Museum of Lorne\n\n{TEXT}"));
    assert_eq!(
        people(&p),
        [
            "Ann Bee @ Department of Law, North College",
            "Cid Dee @ Old Museum of Lorne"
        ]
    );
    for journal in JOURNALS {
        assert!(tex(&p, journal).contains("212"), "{journal}");
    }
}

#[test]
fn the_title_in_a_second_language_is_no_address() {
    let p = whole(&format!("#set text(lang: \"de\")\n#align(center)[#text(17pt)[*Gesang der Heizkörper*]\n\nAnn Bee\n\nHochschule Lindach]\n\n*Zusammenfassung.* Der Beitrag behandelt eine kleine Frage und gibt eine unerwartete Antwort darauf.\n\n#align(center)[*The Song of the Radiators in University Buildings*]\n\n{TEXT}"));
    assert_eq!(people(&p), ["Ann Bee @ Hochschule Lindach"]);
    for journal in JOURNALS {
        assert!(
            tex(&p, journal).contains("The Song of the Radiators"),
            "{journal}"
        );
    }
}

#[test]
fn a_chair_of_something_belongs_to_its_university() {
    let p =
        below("Ann Bee\n\nChair of Energy Finance \\ North College \\ Hafenallee 12, 26001 Lorne");
    let [author] = people(&p).try_into().unwrap();
    assert!(
        author.starts_with("Ann Bee @ Chair of Energy Finance, North College"),
        "{author}"
    );
    let p = below("Ann Bee \\ Chair of the Board \\ North College");
    assert_eq!(people(&p), ["Ann Bee @ North College"]);
}

#[test]
fn what_helpers_did_makes_no_author() {
    for line in [
        "With contributions by Bram Eck and Cid Dee",
        "with drawings by Minna Aalto",
        "Translated by Bram Eck",
    ] {
        let p = below(&format!("Ann Bee\n\nNorth College\n\n{line}"));
        assert_eq!(people(&p), ["Ann Bee @ North College"], "{line}");
        for journal in JOURNALS {
            assert!(tex(&p, journal).contains(line), "{line} in {journal}");
        }
    }
}

#[test]
fn a_heading_of_the_template_is_a_part_of_the_paper() {
    let p = whole("#let chapter(title: \"\", author: \"\", summary: [], doc) = {\n  align(center)[#text(17pt)[*#title*] \\ #author]\n  heading(level: 1, numbering: none, outlined: false)[Abstract]\n  summary\n  heading(level: 1, numbering: none, outlined: false)[Notation]\n  grid(columns: 2, [$x$], [the number of snails], [$y$], [the number of lamps])\n  doc\n}\n#show: chapter.with(title: \"Slow Snails\", author: \"Ann Bee\", summary: [We looked at thirty bridges and found that most of them were red. The method is simple.])\n\n= Introduction\nThe town lies by the sea, and nine of its streets were lit when we came.\n");
    for journal in JOURNALS {
        let tex = tex(&p, journal);
        let head = tex
            .find("\\section*{Notation}")
            .unwrap_or_else(|| panic!("{journal}: {tex}"));
        let end = tex.find("\\end{abstract}").unwrap();
        assert!(
            end < head && tex[head..].contains("number of snails"),
            "{journal}"
        );
    }
}

#[test]
fn a_date_is_printed_as_the_page_has_it() {
    let p = whole(&format!("#let report(title: \"\", author: \"\", date: none, doc) = {{\n  align(center)[#text(17pt)[*#title*] \\ #author \\ #date.display(\"[month repr:long] [year]\")]\n  doc\n}}\n#show: report.with(title: \"Slow Snails\", author: \"Ann Bee\", date: datetime(year: 2023, month: 9, day: 1))\n\n{TEXT}"));
    assert_eq!(plain(&p.front.date), "September 2023");
}

#[test]
fn a_contact_word_does_not_stay_without_its_address() {
    let p = whole(&format!("#set text(lang: \"de\")\n#align(center)[#text(17pt)[*Slow Snails*]\n\nAnn Bee#super[1,\\*], Cid Dee#super[2]\n\n#super[1] North College \\ #super[2] Old Museum of Lorne \\ #super[\\*] Kontakt: bee\\@example.org]\n\n{TEXT}"));
    assert!(p.front.authors[0].corresponding);
    for journal in JOURNALS {
        let tex = tex(&p, journal);
        assert!(
            !tex.contains("{Kontakt.}") && tex.contains("bee@"),
            "{journal}: {tex}"
        );
        // The paper's own word, and the address with it
        let line = tex.lines().find(|l| l.contains("Kontakt"));
        let line = line.unwrap_or_else(|| panic!("{journal}: {tex}"));
        let whose = line.contains("bee@") || line.contains("Bee}");
        assert!(whose, "{journal}: {line}");
    }
}

#[test]
fn brackets_come_in_pairs() {
    let p = whole(&format!("#align(center)[#text(17pt)[*Slow Snails*] \\ Ann Bee]\n\n{} \\\n(_JEL_ J23, J31)\n\n= Introduction\nNine lamps, and the proof below.\n$ x = 1 $ <one>\n\n#set math.equation(numbering: \"(1)\", supplement: none)\n$ x = 2 $ <two>\n\n#heading(numbering: none)[Appendix: Proof of (@two)]\nIt is clear.\n", "*Abstract.* We looked at thirty bridges and found that most of them were red."));
    for journal in JOURNALS {
        let tex = tex(&p, journal);
        let line = tex.lines().find(|l| l.contains("J31")).unwrap();
        assert_eq!(
            line.contains("J31)"),
            line.contains('('),
            "{journal}: {line}"
        );
        assert!(!tex.contains("(("), "{journal}");
    }
}

#[test]
fn a_congress_is_read_in_any_language() {
    let p = whole(&format!("#set text(lang: \"es\")\n#place(top)[XIV Congreso Andino de Energías Renovables #h(1fr) Ayacucho, octubre de 2024]\n#v(2em)\n#align(center)[#text(17pt)[*Caracoles lentos*]\n\nAnn Bee\n\nUniversidad del Río Verde]\n\n{TEXT}"));
    let tex = tex(&p, "acm-sigconf");
    assert!(!tex.contains("Conference title"), "{tex}");
    assert!(tex.contains("XIV Congreso Andino de Energías Renovables"));
    assert_eq!(people(&p), ["Ann Bee @ Universidad del Río Verde"]);
}

#[test]
fn titles_in_a_list_of_addresses_are_told() {
    let p = whole(&format!("#align(center)[#text(17pt)[*Slow Snails*] \\ Ann Bee and Cid Dee]\n\n{TEXT}\n\n*Authors' addresses*\n\nProf. Dr. Ann Bee, North College, Oslo. E-Mail: bee\\@example.org\n\nCid Dee, Old Museum, Lorne. E-Mail: dee\\@example.org\n"));
    for journal in JOURNALS {
        assert!(tex(&p, journal).contains("Prof. Dr. Ann Bee"), "{journal}");
    }
}

#[test]
fn unlike_title_pages() {
    let foot = |t: &str| format!("#place(bottom, float: true)[#text(8pt)[{t}]]\n");
    let read = |lang: &str, head: &str, title: &str, lines: &str, foot: &str| {
        let head = format!("#align(center)[{head}\n\n#text(17pt)[*{title}*]\n\n{lines}\n]");
        whole(&format!(
            "#set text(lang: \"{lang}\")\n{head}\n\n{foot}\n{TEXT}"
        ))
    };
    let told = |p: &Paper, words: &str| {
        for journal in JOURNALS {
            let tex = tex(p, journal);
            let line = tex.lines().find(|l| l.contains(words));
            assert!(line.is_some(), "{journal}: {words}\n{tex}");
        }
    };
    // A series above, its editor below
    let editor = "Ann Bee\n\nHarbour University\n\nSeries editor: Dita Roubal";
    let p = read(
        "en",
        "Tarn Occasional Papers in Hydrology · No. 6",
        "Slow Snails",
        editor,
        "",
    );
    assert_eq!(people(&p), ["Ann Bee @ Harbour University"]);
    told(&p, "Tarn Occasional Papers");
    told(&p, "Dita Roubal");
    let p = read(
        "de",
        "Schriften des Deichamts Lindach, Heft 9",
        "Deichbruch",
        "Hedda Lorenzen\n\nHochschule Lindach",
        "",
    );
    assert_eq!(people(&p), ["Hedda Lorenzen @ Hochschule Lindach"]);
    told(&p, "Heft 9");
    // The title in a second language at the end
    let p = read(
        "nl",
        "",
        "Riet en huur",
        "Fenna Oudekerk\n\nRijn Academie\n\nReeds and rent",
        "",
    );
    assert_eq!(people(&p), ["Fenna Oudekerk @ Rijn Academie"]);
    told(&p, "Reeds and rent");
    // What somebody did is no address.
    let done = "Ann Bee (text) and Cid Dee (photographs)\n\nHarbour University";
    let p = read("en", "", "Rain on Tin", done, "");
    assert_eq!(
        people(&p),
        [
            "Ann Bee @ Harbour University",
            "Cid Dee @ Harbour University"
        ]
    );
    told(&p, "photographs");
    let p = read(
        "en",
        "",
        "Sluice Keys",
        "The Eelmouth Sluice Collective\n\nFen College",
        "",
    );
    assert_eq!(people(&p), ["The Eelmouth Sluice Collective @ Fen College"]);
    // One sentence on two people, next to one on letters
    let both = "A. Bee and C. Dee are both at Fen College, Eelmouth. Correspondence should be sent to A. Bee (bee\\@example.org).";
    let p = read("en", "", "Low Tide", "Ann Bee and Cid Dee", &foot(both));
    assert_eq!(
        people(&p),
        [
            "Ann Bee @ Fen College, Eelmouth",
            "Cid Dee @ Fen College, Eelmouth"
        ]
    );
    let each = "Bee: School of Law, Harbour University (bee\\@example.org); Dee: Tax Office, Lorne (dee\\@example.org). The usual disclaimer applies.";
    let p = read("en", "", "Loud Hinges", "Ann Bee and Cid Dee", &foot(each));
    assert_eq!(
        people(&p),
        [
            "Ann Bee @ School of Law, Harbour University",
            "Cid Dee @ Tax Office, Lorne"
        ]
    );
    told(&p, "The usual disclaimer applies");
}

#[test]
fn a_sentence_behind_the_dates_is_kept() {
    let line = "Manuscript received 2 September 2023; accepted 20 February 2024. The associate editor who looked after this article was E. Marchetti.";
    let foot = format!("#place(bottom, float: true)[#text(8pt)[{line}]]");
    let p = below(&format!("Ann Bee\n\nNorth College\n\n{foot}"));
    let tex = tex(&p, "ieee");
    let printed = |w: &str| tex.lines().any(|l| !l.starts_with('%') && l.contains(w));
    assert!(printed("associate editor who looked"), "{tex}");
    assert!(printed("2 September 2023"), "{tex}");
}

#[test]
fn what_follows_the_address_is_printed() {
    let forms = [
        ("en", "Author Note", "Correspondence concerning this article should be addressed to Ann Bee, North College. Email: bee\\@example.org. The authors declare no conflicts of interest. The study was funded by the Snail Trust (grant 12).", "The study was funded by"),
        ("es", "Nota de los autores", "La correspondencia relativa a este artículo debe dirigirse a Ann Bee, North College. Correo electrónico: bee\\@example.org. Los autores declaran no tener conflictos de interés.", "Los autores declaran no tener"),
        ("de", "", "Korrespondenz an: Ann Bee, bee\\@example.org. Die Studie wurde vom Schneckenfonds gefördert.", "Die Studie wurde vom"),
    ];
    for (lang, label, line, said) in forms {
        let p = whole(&format!("#set text(lang: \"{lang}\")\n#align(center)[#text(17pt)[*Slow Snails*]\n\nAnn Bee and Cid Dee\n\nNorth College\n\n*{label}*]\n\n{line}\n\n{TEXT}"));
        assert_eq!(
            people(&p),
            ["Ann Bee @ North College", "Cid Dee @ North College"]
        );
        for journal in JOURNALS {
            let tex = tex(&p, journal);
            let printed = |l: &str| !l.starts_with('%') && l.contains(said);
            assert!(tex.lines().any(printed), "{journal}: {tex}");
        }
    }
}
