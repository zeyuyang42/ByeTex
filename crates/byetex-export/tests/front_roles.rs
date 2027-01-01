//! One piece of text fills one role on the title page, and a line is an address
//! only if something in it says so.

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

fn note(text: &str) -> String {
    format!("#footnote(numbering: \"*\")[{text}]")
}

#[test]
fn a_unit_in_a_note_belongs_to_the_house_below() {
    let p = below(&format!(
        "Ann Bee{} and Cid Dee{} \\ _Harbour University, Tarn, 26001_\n\nEve Fox{} \\ _Kestrel Research Centre, Lorne_",
        note("Associate Professor, Department of Riveting, Senior Member."),
        note("Doctoral Student, Department of Riveting."),
        note("Head, Fatigue Branch."),
    ));
    let own = "Department of Riveting, Harbour University, Tarn";
    let all = people(&p);
    assert_eq!(all[0], format!("Ann Bee @ {own}"));
    assert_eq!(all[1], format!("Cid Dee @ {own}"));
    assert!(all[2].contains("Kestrel Research Centre, Lorne"), "{all:?}");
    for journal in JOURNALS {
        let tex = tex(&p, journal);
        assert!(tex.contains("Fatigue Branch"), "{tex}");
    }
}

#[test]
fn a_whole_address_in_a_note_stays_alone() {
    let p = below(&format!(
        "Ann Bee{} and Cid Dee{}",
        note("Department of Riveting, Harbour University."),
        note("Museum of Nets, Lorne."),
    ));
    assert_eq!(
        people(&p),
        [
            "Ann Bee @ Department of Riveting, Harbour University",
            "Cid Dee @ Museum of Nets, Lorne"
        ]
    );
}

#[test]
fn a_line_of_the_title_is_no_address() {
    let head = "THE LONG CORRIDOR: \\ Waiting and Talking in a University Hospital";
    let p = whole(&format!(
        "#align(center)[#text(14pt)[*{head}*]\n\nAnn Bee \\ _Harbour University_\n\nCid Dee \\ _Museum of Nets_]\n#pagebreak()\n#align(center)[*{head}*]\n\n{TEXT}"
    ));
    assert_eq!(
        people(&p),
        ["Ann Bee @ Harbour University", "Cid Dee @ Museum of Nets"]
    );
    for journal in JOURNALS {
        let tex = tex(&p, journal);
        assert_eq!(tex.matches("in a University Hospital").count(), 1, "{tex}");
    }
}

#[test]
fn the_number_of_a_footnote_is_no_mark_of_an_address() {
    let p = below(
        "Ann Bee#super[1] and Cid Dee#super[2,]#footnote[Corresponding author: cd\\@x.org]\n\n#super[1]Institute of Logic, Harbour University \\ #super[2]Museum of Nets",
    );
    assert_eq!(
        people(&p),
        [
            "Ann Bee @ Institute of Logic, Harbour University",
            "Cid Dee @ Museum of Nets"
        ]
    );
}

#[test]
fn a_list_of_short_forms_is_no_address() {
    for line in [
        "_Abbreviations_: HCA = Harbour City Archive; LM = Lorne Museum; f./ff. = folio/folios.",
        "Sigla: HCA = Harbour City Archive, LM = Museum of Lorne.",
        "#text(9pt)[HCA: Harbour City Archive. LM: Lorne Museum.]",
        "Manuscripts in the Harbour City Archive are cited by folio.",
    ] {
        let p = below(&format!("Ann Bee\n\n{line}"));
        assert_eq!(people(&p), ["Ann Bee @ "], "{line}");
        assert!(tex(&p, "prl").contains("Harbour City Archive"), "{line}");
    }
}

#[test]
fn a_signature_below_a_list_of_short_forms_is_read() {
    let p = whole(&format!(
        "#smallcaps[Ann Bee]\n\n#text(14pt)[*Rags and Paper*]\n\n*Abstract.* The dearest thing in a book was its paper, and this essay follows the trade in the registers.\n\n_Abbreviations_: HCA = Harbour City Archive; LM = Lorne Museum.\n\n= Rags\n{}\n\n#align(right)[Ann Bee \\ Harbour University \\ ab\\@x.org]\n",
        "The town lies by the sea, and nine of its streets were lit when we came. ".repeat(5)
    ));
    assert_eq!(people(&p), ["Ann Bee @ Harbour University"]);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ab@x.org"));
}

#[test]
fn a_firm_is_not_torn_from_its_town() {
    for firm in [
        "Dee Structural Consultants, Donostia, Spain",
        "Dee Marine Surveyors, Tarn, Norway",
        "Ingenieurbüro Dee, Lindach, Deutschland",
        "Dee & Daughters, Lorne, Spain",
    ] {
        let p = below(&format!(
            "Ann Bee#super[a], Cid Dee#super[a,b]\n\n#super[a]Harbour University, Tarn \\ #super[b]{firm}"
        ));
        assert_eq!(
            people(&p)[1],
            format!("Cid Dee @ Harbour University, Tarn | {firm}")
        );
        assert!(p.front.authors[1].note.is_none(), "{firm}");
    }
}

#[test]
fn a_note_is_printed_once() {
    let said = "I am grateful to Dita Roubal for her patience";
    let p = below(&format!(
        "Ann Bee{}",
        note(&format!(
            "Associate Professor, Faculty of Law, Harbour University. {said}. ab\\@x.org."
        ))
    ));
    assert_eq!(people(&p), ["Ann Bee @ Faculty of Law, Harbour University"]);
    for journal in JOURNALS {
        let tex = tex(&p, journal);
        assert_eq!(tex.matches(said).count(), 1, "{tex}");
        assert_eq!(tex.matches("Faculty of Law").count(), 1, "{tex}");
    }
}

#[test]
fn keywords_leave_the_note_that_had_them() {
    let p = page(
        "#text(17pt)[*Slow Snails*]",
        "Ann Bee\n\nHarbour University\n#footnote(numbering: _ => \"\")[_2020 Mathematics Subject Classification._ 35J70. _Key words and phrases._ Degenerate equations, drift terms.]",
    );
    for journal in JOURNALS {
        let tex = tex(&p, journal);
        assert_eq!(tex.matches("drift terms").count(), 1, "{tex}");
        assert!(tex.contains("35J70"), "{tex}");
    }
}

#[test]
fn a_second_abstract_is_printed_once() {
    let said =
        "We compute the natural frequencies of a red bridge and find them lower than expected";
    let p = whole(&format!(
        "#set text(lang: \"es\")\n#place(top + center, float: true, scope: \"parent\")[#text(17pt)[*Puentes rojos*]\n\nWara Choque \\ Instituto del Altiplano\n\nCalculamos las frecuencias propias de un puente rojo y encontramos que son más bajas de lo esperado.\n\n_Descriptores:_ puentes; frecuencias.\n\n{said}.\n\n_Keywords:_ bridges; frequencies]\n\n= Introducción\nEl pueblo está junto al mar, y nueve de sus calles tenían luz cuando llegamos.\n"
    ));
    for journal in JOURNALS {
        let tex = tex(&p, journal);
        assert_eq!(tex.matches(said).count(), 1, "{tex}");
    }
}

#[test]
fn the_title_in_another_language_is_no_subtitle() {
    for (lang, own, other) in [
        (
            "fr",
            "Mesure en ligne d’un pont",
            "Online measurement of a bridge",
        ),
        ("pl", "Mosty na rzece", "Bridges over the River"),
        (
            "de",
            "Unter der Brücke",
            "Under the bridge: the river as a witness",
        ),
    ] {
        let p = whole(&format!(
            "#set text(lang: \"{lang}\")\n#align(center)[#text(17pt)[*{own}*]\n\n#text(11pt, style: \"italic\")[{other}]\n\nAnn Bee\n\nHarbour University]\n\n{TEXT}"
        ));
        assert_eq!(title(&p), own);
        assert_eq!(people(&p), ["Ann Bee @ Harbour University"], "{own}");
        for journal in JOURNALS {
            assert!(tex(&p, journal).contains(other), "{journal} {other}");
        }
    }
}

#[test]
fn where_a_chapter_comes_from_is_no_subtitle() {
    let p = below(
        "Ann Bee \\ from _The Organ Works of Casimir Holm (1811–1869)_ \\ PhD thesis, Harbour University, 2021",
    );
    assert_eq!(title(&p), "Slow Snails");
    assert!(tex(&p, "prl").contains("Organ Works of Casimir Holm"));
    let p = page(
        "#text(17pt)[*Slow Snails*]\n\n#text(11pt)[From the Notebooks of a Toll Keeper]",
        "Ann Bee\n\nHarbour University",
    );
    assert_eq!(title(&p), "Slow Snails From the Notebooks of a Toll Keeper");
}

#[test]
fn a_smaller_second_half_is_a_subtitle() {
    let p = whole(&format!(
        "#set document(title: \"Behind the Pane: The Window as a Device in Odile Morvan\")\n#align(right)[Ann BEE \\ _Harbour University_]\n\n#align(center)[\n#text(18pt)[Behind the Pane] \\\n#v(0.2em)\n#text(13pt)[_The Window as a Device \\ in Odile Morvan_]\n]\n\n{TEXT}"
    ));
    assert_eq!(plain(&p.front.title), "Behind the Pane");
    for journal in JOURNALS {
        assert!(
            !tex(&p, journal).contains("Behind the Pane \\emph"),
            "{journal}"
        );
        assert!(
            !tex(&p, journal).contains("Behind the Pane The"),
            "{journal}"
        );
    }
}

/// Pages that a template sets, which also tells what they say.
fn told_and_shown() -> Vec<(String, &'static str)> {
    let head = "#show: paper.with(title: [Slow Snails], author: \"Ann Bee\",";
    let text = "= Introduction\nThe town lies by the sea, and nine of its streets were lit when we came.\n";
    let thanks = "Associate Professor, Faculty of Law, Harbour University. I am grateful to the Tarn Colloquium, and to Dita Roubal for excellent research assistance. ab\\@x.org.";
    let law = format!(
        "#let paper(body, title: none, author: none, note: none, abstract: none) = {{\n  set document(title: title, author: author)\n  align(center)[#text(17pt, title)\n\n  #author#footnote(numbering: \"*\", note)]\n  align(center)[_Abstract_]\n  abstract\n  body\n}}\n{head} note: [{thanks}], abstract: [We looked at thirty bridges and found that most of them were red.])\n\n{text}"
    );
    let words = "Degenerate elliptic equations, Muckenhoupt weights, drift terms";
    let ams = format!(
        "#let paper(body, title: none, author: none, msc: none, keywords: none, abstract: none) = {{\n  set document(title: title, author: author)\n  align(center)[#text(17pt, title)\n\n  #author]\n  footnote(numbering: _ => \"\", [_2020 Mathematics Subject Classification._ #msc. _Key words and phrases._ #keywords.])\n  counter(footnote).update(0)\n  [*Abstract.* #abstract]\n  body\n}}\n{head} msc: [35J70, 35B65], keywords: [{words}], abstract: [We looked at thirty bridges and found that most of them were red.])\n\n{text}"
    );
    let english = "We compute the natural frequencies of a red bridge with the method of the old masters and find them lower than expected";
    let two = format!(
        "#let paper(titulo: none, autores: (), afiliaciones: (:), recibido: none, resumen: none, abstract: none, palabras: (), keywords: (), cuerpo) = {{\n  set document(title: titulo, author: autores.map(a => a.at(0)))\n  set text(lang: \"es\")\n  place(top, scope: \"parent\", float: true, {{\n    align(center)[#text(14pt, weight: \"bold\", titulo)\n\n    #autores.map(a => [#a.at(0)#super(a.at(1))]).join(\", \", last: \" y \")\n    #v(0.4em)\n    #for (k, v) in afiliaciones [ #super(k)#v \\ ]\n    #recibido]\n    v(0.5em)\n    pad(x: 1.2cm, {{ resumen; v(0.2em); [_Descriptores:_ #palabras.join(\"; \").]; v(0.5em); abstract; v(0.2em); [_Keywords:_ #keywords.join(\"; \").] }})\n  }})\n  cuerpo\n}}\n#show: paper.with(titulo: [Frecuencias de un puente rojo], autores: ((\"Wara Choque\", \"a\"), (\"Íñigo Lasarte\", \"b\")), afiliaciones: (\"a\": [Instituto del Altiplano], \"b\": [Universidad de Valdemorra]), recibido: [Recibido el 3 de febrero de 2026], resumen: [Calculamos las frecuencias propias de un puente rojo con el método de los viejos maestros y encontramos que son más bajas de lo esperado.], abstract: [{english}.], palabras: (\"puentes\", \"frecuencias\"), keywords: (\"bridges\", \"frequencies\"))\n\n= Introducción\nEl pueblo está junto al mar, y nueve de sus calles tenían luz cuando llegamos.\n"
    );
    vec![
        (law, "I am grateful to the Tarn Colloquium"),
        (ams, "Muckenhoupt weights"),
        (two, "natural frequencies of a red bridge"),
    ]
}

#[test]
fn what_a_template_tells_and_shows_is_printed_once() {
    for (text, said) in told_and_shown() {
        let p = whole(&text);
        for journal in JOURNALS {
            let tex = tex(&p, journal);
            assert_eq!(tex.matches(said).count(), 1, "{journal}: {tex}");
        }
    }
}

#[test]
fn a_signature_below_the_references_is_read() {
    let p = whole(
        "#let paper(body, title: none, author: none, home: none) = {\n  smallcaps(author)\n  parbreak()\n  text(14pt, title)\n  parbreak()\n  [_Sommario._ Dei costi di un libro la carta era il maggiore, e questo saggio ne segue la filiera nei registri della cartiera.]\n  parbreak()\n  [_Abbreviazioni_: ASC = Archivio Storico Comunale; FB = Fondo Balducchi.]\n  body\n  align(right)[#author \\ #text(8.5pt, home)]\n}\n#show: paper.with(title: [Stracci e carta], author: \"Ann Bee\", home: [Università di Valchiara \\ ab\\@x.org])\n\n= Gli stracci\nLa cartiera stava sul fiume, e nove delle sue donne raccoglievano stracci nelle ville.\n",
    );
    assert_eq!(people(&p), ["Ann Bee @ Università di Valchiara"]);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ab@x.org"));
}

#[test]
fn a_unit_below_each_and_one_house_for_all() {
    let p = below(
        "Ann Bee \\ Department of Riveting\n\nCid Dee \\ Department of Welding\n\nHarbour University, Tarn",
    );
    assert_eq!(
        people(&p),
        [
            "Ann Bee @ Department of Riveting, Harbour University, Tarn",
            "Cid Dee @ Department of Welding, Harbour University, Tarn"
        ]
    );
}

#[test]
fn a_second_house_below_a_note_with_one_is_kept() {
    let p = below(&format!(
        "Ann Bee{} \\ _Harbour University_",
        note("Museum of Nets.")
    ));
    assert_eq!(
        people(&p),
        ["Ann Bee @ Museum of Nets | Harbour University"]
    );
}

#[test]
fn a_street_named_after_a_university_is_a_street() {
    let p = below("Ann Bee\n\nDepartment of Rivets, University of Tarn, Universitetsparken 5, 2100 Lorne, Denmark");
    let home = &p.front.affiliations[0];
    assert_eq!(home.institution, "University of Tarn");
    assert_eq!(home.department.as_deref(), Some("Department of Rivets"));
    assert_eq!(home.address.as_deref(), Some("Universitetsparken 5"));
    assert_eq!(home.city.as_deref(), Some("2100 Lorne"));
}

#[test]
fn a_unit_per_line_and_one_house_for_all() {
    let p = below("Ann Bee\n\nDepartment of Riveting\n\nCid Dee\n\nDepartment of Welding\n\nHarbour University, Tarn");
    assert_eq!(
        people(&p),
        [
            "Ann Bee @ Department of Riveting, Harbour University, Tarn",
            "Cid Dee @ Department of Welding, Harbour University, Tarn"
        ]
    );
}

#[test]
fn a_unit_in_an_italian_note_belongs_to_the_house_below() {
    let p = below(&format!(
        "Ann Bee{} \\ _Università di Tarn_",
        note("Ricercatrice, Dipartimento di Biologia.")
    ));
    assert_eq!(
        people(&p),
        ["Ann Bee @ Dipartimento di Biologia, Università di Tarn"]
    );
}

#[test]
fn a_mexican_state_is_no_town_and_a_second_given_name_no_family() {
    let p = below("M. Elena Sotelo-Ruiz\n\nInstituto de Remaches, Universidad de Tarn, Morelia, Michoacán, México\n\nAnn Bee\n\nCid Dee");
    let home = &p.front.affiliations[0];
    assert_eq!(home.city.as_deref(), Some("Morelia"));
    assert_eq!(home.region.as_deref(), Some("Michoacán"));
    let tex = tex(&p, "acm-sigconf");
    assert!(tex.contains("{Sotelo-Ruiz et al.}"), "{tex}");
}

#[test]
fn an_author_without_an_address_is_no_address() {
    let college = "Lorne College, Lorne, Norway";
    for (lines, all) in [
        (
            format!("Ingrid Solbakken\n\n{college}\n\nBaltasar Quiroga\n\nMaëlle Troadec"),
            vec!["Ingrid Solbakken", "Baltasar Quiroga", "Maëlle Troadec"],
        ),
        (
            format!("Ingrid Solbakken\n\n{college}\n\nBaltasar Quiroga\n\nTarn Marine Station, Tarn, Norway\n\nMaëlle Troadec"),
            vec!["Ingrid Solbakken", "Baltasar Quiroga", "Maëlle Troadec"],
        ),
        (
            format!("Ingrid Solbakken \\ {college}\n\nBaltasar Quiroga\n\nMaëlle Troadec"),
            vec!["Ingrid Solbakken", "Baltasar Quiroga", "Maëlle Troadec"],
        ),
        (
            format!("Ingrid Solbakken\n\n{college}\n\nBaltasar Quiroga\n\nRoyal Dunmarrow Infirmary"),
            vec!["Ingrid Solbakken", "Baltasar Quiroga"],
        ),
    ] {
        let p = below(&lines);
        let names: Vec<&str> = p.front.authors.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, all, "{:?}", people(&p));
        assert!(!p.front.affiliations.iter().any(|a| all.contains(&a.institution.as_str())));
    }
}

#[test]
fn what_a_headed_line_names_is_no_address() {
    for line in [
        "Discussant: Cid Dee, Tarn Marine Station",
        "Data and code: Tarn University Archive, box 12",
        "Winner of the Tarn University Essay Prize",
        "Version for the Tarn Museum reading group",
        "Being the Sixth Tarn College Lecture",
    ] {
        let p = below(&format!("Ann Bee\n\nHarbour University\n\n{line}"));
        assert_eq!(people(&p), ["Ann Bee @ Harbour University"], "{line}");
        for journal in JOURNALS {
            let tex = tex(&p, journal);
            assert_eq!(tex.matches(line).count(), 1, "{journal}: {tex}");
        }
    }
}

#[test]
fn an_empty_cell_has_no_place() {
    let cells = "#grid(columns: 3, gutter: 2em, [*Ingrid Solbakken* \\ Lorne College], [*Baltasar Quiroga*], [*Maëlle Troadec* \\ Tarn Marine Station])";
    let p = below(cells);
    assert_eq!(
        people(&p),
        [
            "Ingrid Solbakken @ Lorne College",
            "Baltasar Quiroga @ ",
            "Maëlle Troadec @ Tarn Marine Station"
        ]
    );
}

#[test]
fn a_comma_or_an_and_is_no_part_of_a_name() {
    let p = below("Ingrid Solbakken (Lorne College), Baltasar Quiroga, and Maëlle Troadec (Tarn Marine Station)");
    assert_eq!(p.front.authors[1].name, "Baltasar Quiroga");
    let p = below(
        "Ingrid Solbakken \\ Lorne College \\ and \\ Baltasar Quiroga \\ Tarn Marine Station",
    );
    assert_eq!(people(&p)[0], "Ingrid Solbakken @ Lorne College");
    let p = below("Ingrid Solbakken (Lorne) und Baltasar Quiroga (Tarn)");
    assert_eq!(p.front.authors[1].name, "Baltasar Quiroga");
    let p = below("Ingrid Solbakken for the Lorne Shore Collective\n\nLorne College");
    assert_eq!(p.front.authors[0].name, "Ingrid Solbakken");
}

#[test]
fn the_title_in_two_parts_is_not_lost_on_the_next_page() {
    let title = "THE SOCIAL LIFE OF STAIRS: Shared Space and Everyday Trust among Neighbors";
    let p = whole(&format!(
        "#align(center)[#text(16pt)[*THE SOCIAL LIFE OF STAIRS*]\n\n#text(16pt)[Shared Space and Everyday Trust among Neighbors]\n\nAnn Bee \\ Harbour University]\n#pagebreak()\n#align(center)[*{title}*]\n\n{TEXT}"
    ));
    assert_eq!(people(&p), ["Ann Bee @ Harbour University"]);
    let paper = tex(&p, "acm-sigconf");
    assert!(!paper.contains("On the paper's pages"), "{paper}");
}

/// A line that has been read as authors, marks and identifiers is no note.
#[test]
fn a_line_of_authors_is_no_note_as_well() {
    let id = |n: u32| format!("0000-0000-1234-567{n}");
    let link = |n: u32| format!("#link(\"https://orcid.org/{0}\")[{0}]", id(n));
    let icon = |n: u32| {
        format!(
            "#link(\"https://orcid.org/{}\")[#box(circle(radius: 3pt, fill: green))]",
            id(n)
        )
    };
    let (a, b, c) = (
        "Bohuslava Trnková-Leitner",
        "Iestyn Prydderch",
        "Agnieszka Wrzos-Malik",
    );
    let lines = [
        format!("{a}#super[1,\\*]; {b}#super[2]; {c}#super[1,3]"),
        format!("{a}#super[1,\\*] (ORCID: {}); {b}#super[2]; {c}#super[1,3] (ORCID: {})", link(0), link(1)),
        format!("{a}#super[1,\\*] (ORCID: {}); {b}#super[2] (ORCID: {}); {c}#super[1,3] (ORCID: {})", id(0), id(2), id(1)),
        format!("{a}#super[1,\\*] ORCID: {} / {b}#super[2] / {c}#super[1,3] ORCID: {}", id(0), id(1)),
        format!("{a}#super[1,\\*] {}, {b}#super[2] and {c}#super[1,3] {}", icon(0), icon(1)),
        format!("{a}#super[1,\\*] (ID: {}), {b}#super[2], and {c}#super[1,3] (ID: {})", link(0), link(1)),
        format!("{a}#super[1,\\*] (b\\@x.org); {b}#super[2] (i\\@x.org); {c}#super[1,3] (w\\@x.org)"),
        format!("{a}#super[1,\\*] (MAIL: b\\@x.org); {b}#super[2] (MAIL: i\\@x.org); {c}#super[1,3] (MAIL: w\\@x.org)"),
        format!("{a}#super[1,\\*] (ORCID: {}); {b}#super[2] (ORCID: {}) \\ {c}#super[1,3] (ORCID: {})", id(0), id(2), id(1)),
        format!("{a}#super[1,\\*] (ORCID: {}); {b}#super[2] (ORCID: {});\n\n{c}#super[1,3] (ORCID: {})", id(0), id(2), id(1)),
    ];
    let homes = "#super[1]Harbour University, Lorne \\ #super[2]Museum of Nets, Tarn \\ #super[3]Old College, Lorne";
    let mut wrong = Vec::new();
    for line in &lines {
        let typed = below(&format!("{line}\n\n{homes}"));
        // The same lines under a template that knows the names
        let told = whole(&format!(
            "#let paper(authors: (), body) = [#align(center)[#text(17pt)[*Slow Snails*]\n\n{line}\n\n{homes}]\n\n#body]\n#show: paper.with(authors: ((\"{a}\", \"1\"), (\"{b}\", \"2\"), (\"{c}\", \"3\")))\n\n{TEXT}"
        ));
        for p in [typed, told] {
            let names: Vec<&str> = p.front.authors.iter().map(|a| a.name.as_str()).collect();
            let notes: Vec<String> = (p.front.authors.iter().filter_map(|a| a.note.as_ref()))
                .chain(&p.front.thanks)
                .chain(&p.front.unplaced)
                .map(|n| plain(n))
                .collect();
            let again = |t: &String| [a, b, c].iter().any(|n| t.contains(n));
            if names != [a, b, c] || notes.iter().chain(&p.front.asides).any(again) {
                wrong.push(format!(
                    "{line}\n  {names:?} {notes:?} {:?}",
                    p.front.asides
                ));
            }
            for journal in ["ieee", "prl", "lncs", "elsevier", "acm-sigconf"] {
                let tex = tex(&p, journal);
                let most = if journal == "ieee" { 2 } else { 1 };
                if tex.matches(c).count() > most {
                    wrong.push(format!("{journal}: {line}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn two_houses_on_one_line_with_marks_in_italics() {
    let p = below(
        "Ann Bee#super[†] #h(1.2em) Cid Dee#super[‡] #h(1.2em) Eve Fox#super[†‡]\n\n#text(style: \"italic\")[#super[†]Harbour University #h(1.5em) #super[‡]Kestrel Systems AS]",
    );
    assert_eq!(
        people(&p),
        [
            "Ann Bee @ Harbour University",
            "Cid Dee @ Kestrel Systems AS",
            "Eve Fox @ Harbour University | Kestrel Systems AS"
        ]
    );
}

#[test]
fn a_letter_and_the_number_of_a_note_in_one_mark() {
    let conf = "#let conf(title: none, authors: (), places: (:), body) = {\n  text(17pt, title)\n  parbreak()\n  authors.map(((n, a)) => [#n#super[#a]]).join([, ])\n  parbreak()\n  for (k, a) in places [#super(k)#a \\ ]\n  body\n}\n#show: conf.with(title: [Slow Snails], authors: ((\"Ann Bee\", \"a,1\"), (\"Cid Dee\", \"b\")), places: (a: [Harbour University], b: [Museum of Nets]))\n#footnote(numbering: _ => \"1\")[Corresponding author.]\n\n";
    let p = whole(&format!("{conf}{TEXT}"));
    assert_eq!(
        people(&p),
        ["Ann Bee @ Harbour University", "Cid Dee @ Museum of Nets"]
    );
    assert!(p.front.authors[0].corresponding);
}

#[test]
fn a_row_of_three_names_is_three_authors() {
    let p = below(
        "Oluwaseun Brightwater, Katarzyna Nowicka-Felt and Jin Ho Mendoza\n\nFaculty of Business, Polder University, Westzijde 4, Polder\n\noluwaseun.brightwater\\@example.org",
    );
    let names: Vec<&str> = p.front.authors.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Oluwaseun Brightwater",
            "Katarzyna Nowicka-Felt",
            "Jin Ho Mendoza"
        ]
    );
    assert!(people(&p).iter().all(|l| l.contains("Polder University")));
}

#[test]
fn the_last_entry_of_a_list_is_no_signature() {
    let list = "*Merrow Archive*\n\nC/9 #h(1em) Borough court, files of pleas, 1680--1735\n\nS/2/1--46 #h(1em) Salt office, quarterly ledgers, 1684--1731";
    let p = whole(&format!(
        "#align(center)[#text(17pt)[*Slow Snails*]\n\nAnn Bee-Holm]\n\n{TEXT}\n\n= Sources\n{list}\n"
    ));
    for journal in JOURNALS {
        let tex = tex(&p, journal);
        let (front, body) = tex.split_once("Introduction").unwrap();
        assert!(!front.contains("Salt office"), "{front}");
        assert!(body.contains("Salt office"), "{body}");
    }
}

#[test]
fn a_star_below_the_text_belongs_to_the_name_with_the_star() {
    for (star, sign) in [("\\*", "#super[\\*]"), ("∗", "$ast$")] {
        let p = whole(&format!(
            "#align(center)[#text(17pt)[*Slow Snails*]\n\nAnn Bee#super[1], Cid Dee#super[2,{star}]\n\n#super[1]Harbour University \\ #super[2]Museum of Nets]\n\n{TEXT}\n\nWe thank the crew of the ferry, who were patient with us on every day of the work.\n\n{sign} #link(\"mailto:cd@x.org\")\n"
        ));
        assert_eq!(p.front.authors[1].email.as_deref(), Some("cd@x.org"));
        assert_eq!(p.front.authors[0].email, None);
        assert!(p.front.authors[1].corresponding);
        assert_eq!(tex(&p, "prl").matches("cd@x.org").count(), 1);
    }
}

#[test]
fn a_title_in_a_second_language_has_a_line_of_its_own() {
    let p = whole(&format!("#set text(lang: \"de\")\n#align(center)[\n#text(17pt)[*Die Farbe alter Brücken und ihrer Nieten*]\n\n#text(12pt)[_The colour of old bridges and of their rivets_]\n\nAnn Bee\n\nHochschule Lindach\n]\n\n{TEXT}"));
    for journal in ["prl", "ieee", "elsevier"] {
        let tex = tex(&p, journal);
        let line = "Nieten \\\\ {\\large The colour of old bridges and of their rivets}";
        assert!(tex.contains(line), "{tex}");
    }
    for journal in ["acm-sigconf", "lncs"] {
        let tex = tex(&p, journal);
        assert!(
            tex.contains("\\subtitle{The colour of old bridges"),
            "{tex}"
        );
    }
    let lncs = tex(&p, "lncs");
    for line in lncs.lines().filter(|l| l.contains("running")) {
        assert!(!line.contains("colour"), "{line}");
    }
}

#[test]
fn a_contact_word_says_who() {
    let p = below(
        "Ann Bee#super[1,\\*], Cid Dee#super[2]\n\n#super[1]Harbour University \\ #super[2]Museum of Nets\n\n#super[\\*]Correspondence: ab\\@x.org",
    );
    let tex = |j| tex(&p, j);
    // Nobody is a `Correspondence`.
    assert!(tex("acm-sigconf").contains("\\authornote{Corresponding author.}"));
    assert!(tex("elsevier").contains("\\cortext[cor1]{Corresponding author}"));
    let p = whole(&format!(
        "#set text(lang: \"de\")\n#align(center)[#text(17pt)[*Alte Brücken*]\n\nAnn Bee#super[1,\\*], Cid Dee#super[2]\n\n#super[1]Hochschule Lindach \\ #super[2]Museum der Netze\n\n#super[\\*]Korrespondenz: ab\\@x.org]\n\n{TEXT}"
    ));
    for journal in ["acm-sigconf", "elsevier", "lncs"] {
        let tex = self::tex(&p, journal);
        assert!(tex.contains("Korrespondenz: A. Bee"), "{tex}");
    }
}

#[test]
fn codes_below_the_address_at_the_end() {
    let p = whole(&format!(
        "#align(center)[#text(17pt)[*Slow Snails*]\n\nAnn Bee-Holm]\n\n{TEXT}\n\n_Instituut voor Netten, Hogeschool Zandwijk, Postbus 118, Zandwijk_\n\n_E-mail:_ bee\\@x.org\n\n_2020 Mathematics Subject Classification:_ 18C15, 68Q55\n"
    ));
    let tex = tex(&p, "ieee");
    assert_eq!(tex.matches("Hogeschool Zandwijk").count(), 1, "{tex}");
    assert_eq!(p.front.affiliations.len(), 1, "{:?}", people(&p));
    assert!(people(&p)[0].contains("Hogeschool Zandwijk"));
    assert!(tex.contains("68Q55"));
}

#[test]
fn the_note_on_the_manuscript_behind_the_keywords() {
    let p = whole("#align(center)[#text(17pt)[Slow Snails]\n\nAnn Bee and Cid Dee]\n\n#[\n#set text(9pt, weight: \"bold\")\n_Abstract_—We looked at thirty bridges and found that most of them were red. The method is simple.\n\n_Index Terms_—Snails, bridges.\n]\n#footnote(numbering: _ => [])[Manuscript submitted January 9, 2025. A. Bee is with Harbour University, Tarn (e-mail: ab\\@x.org). C. Dee is with the Museum of Nets, Lorne. This work was supported by the Net Fund.]\n\n= Introduction\nThe town lies by the sea, and nine of its streets were lit when we came.\n");
    let tex = tex(&p, "ieee");
    assert_eq!(tex.matches("Harbour University").count(), 1, "{tex}");
    assert_eq!(tex.matches("Net Fund").count(), 1, "{tex}");
}

#[test]
fn a_running_head_in_capitals_or_with_a_formula() {
    let p = page(
        "#text(17pt)[*EFFECT OF COARSE RECYCLED AGGREGATE ON STRENGTH AND SHRINKAGE OF CONCRETE*]",
        "Ann Bee",
    );
    let lncs = tex(&p, "lncs");
    let line = lncs.lines().find(|l| l.contains("\\titlerunning")).unwrap();
    assert!(line.len() < 70, "{line}");
    let p = page(
        "#text(17pt)[*Cross-plane thermal conductivity of sputtered Ta#sub[2]O#sub[5] multilayers from 80 to 400 kelvin*]",
        "Ann Bee",
    );
    let lncs = tex(&p, "lncs");
    let line = lncs.lines().find(|l| l.contains("\\titlerunning")).unwrap();
    assert!(
        line.contains("Ta\\textsubscript{2}O\\textsubscript{5}"),
        "{line}"
    );
}

#[test]
fn a_reading_that_does_not_fit_the_page_is_told_once() {
    let told = |p: &Paper| {
        let all = p.warnings.iter();
        let own = all.filter(|w| w.starts_with("Check the authors: could not tell"));
        own.cloned().collect::<Vec<_>>()
    };
    // Nothing on the page says who works where.
    let p = below("Ann Bee, Cid Dee, Eve Fox\n\nHarbour University, Museum of Nets");
    let all = told(&p);
    assert_eq!(all.len(), 1, "{all:?} {:?}", people(&p));
    assert!(all[0].contains("Museum of Nets"), "{all:?}");
    // One of three has no place.
    let p = below("Ann Bee#super[1], Cid Dee#super[3], Eve Fox#super[2]\n\n#super[1]Harbour University \\ #super[2]Museum of Nets");
    let all = told(&p);
    assert_eq!(all.len(), 1, "{all:?} {:?}", people(&p));
    assert!(all[0].contains("Cid Dee"), "{all:?}");
    for right in [
        "Ann Bee#super[1], Cid Dee#super[1,2]\n\n#super[1]Harbour University \\ #super[2]Museum of Nets",
        "Ann Bee and Cid Dee\n\nDepartment of Riveting, Harbour University",
        "Ann Bee \\ _Harbour University_\n\nCid Dee \\ _Museum of Nets_",
        "Ann Bee",
    ] {
        let p = below(right);
        assert_eq!(told(&p), Vec::<String>::new(), "{:?}", people(&p));
    }
}

#[test]
fn the_conference_in_parts() {
    let conf = |given: &str| {
        whole(&format!("#let acm(title: none, authors: (), conference: none, event: none, body) = {{\n  text(17pt, title)\n  parbreak()\n  authors.join([, ])\n  parbreak()\n  body\n}}\n#show: acm.with(title: [Slow Snails], authors: (\"Ann Bee\",), {given})\n\n{TEXT}"))
    };
    let p = conf("conference: (short: \"DataSys ’25, June 2025, Porto, Portugal\", full: \"Proceedings of the 2025 Conference on Data Systems\", year: \"2025\")");
    let one = tex(&p, "acm-sigconf");
    assert!(one.contains("\\acmConference[DataSys '25]"), "{one}");
    assert!(one.contains("{June 2025}{Porto, Portugal}"), "{one}");
    let p = conf("event: [© Ann Bee; licensed under Creative Commons License CC-BY 4.0. 19th Workshop on Scheduling (WAS 2025).]");
    let two = tex(&p, "acm-sigconf");
    let line = "\\acmConference[WAS 2025]{19th Workshop on Scheduling}";
    assert!(two.contains(line), "{two}");
    // The licence is not lost, whether the class has a conference or not.
    for journal in ["acm-sigconf", "prl", "ieee"] {
        let out = tex(&p, journal);
        assert!(
            out.contains("CC-BY 4.0") || out.contains("\\setcctype"),
            "{journal}: {out}"
        );
    }
}
