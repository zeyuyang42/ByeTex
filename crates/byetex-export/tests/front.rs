//! Title pages: whatever way a paper carries its data, it lands in `Front`,
//! and nothing is lost or said twice.

use std::path::Path;

use byetex_export::ir::{Block, Front, Inline, Paper};
use byetex_export::journals::find;
use byetex_export::{read, Options};

fn paper(files: &[(&str, &str)]) -> Paper {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    read(&dir.path().join(files[0].0), &Options::default()).unwrap()
}

fn one(text: &str) -> Paper {
    paper(&[("paper.typ", text)])
}

fn with_template(template: &str, text: &str) -> Paper {
    paper(&[("paper.typ", text), ("template.typ", template)])
}

fn words(body: &[Inline]) -> String {
    let mut out = String::new();
    for inline in body {
        match inline {
            Inline::Text(t) => out.push_str(t),
            Inline::Break | Inline::NoBreakSpace => out.push(' '),
            Inline::Strong(b)
            | Inline::Emph(b)
            | Inline::SmallCaps(b)
            | Inline::Super(b)
            | Inline::Link { body: b, .. } => out.push_str(&words(b)),
            _ => {}
        }
    }
    out
}

fn said(blocks: &[Block]) -> String {
    let mut out = String::new();
    for block in blocks {
        match block {
            Block::Par(b) | Block::Heading { body: b, .. } => {
                out.push_str(&words(b));
                out.push('\n');
            }
            Block::Align(_, b) | Block::Boxed(b) => out.push_str(&said(b)),
            Block::Bibliography { .. } => out.push_str("<bibliography>\n"),
            _ => {}
        }
    }
    out
}

fn names(front: &Front) -> Vec<&str> {
    front.authors.iter().map(|a| a.name.as_str()).collect()
}

fn keywords(front: &Front) -> Vec<String> {
    front.keywords.iter().map(|k| words(k)).collect()
}

fn houses(front: &Front, author: usize) -> Vec<&str> {
    front.authors[author]
        .affiliations
        .iter()
        .map(|&i| front.affiliations[i].institution.as_str())
        .collect()
}

/// A template with the usual look; `head` prints the data.
fn template(params: &str, head: &str) -> String {
    format!("#let paper({params}, body) = {{\n  align(center)[{head}]\n  body\n}}\n")
}

#[test]
fn authors_with_their_own_fields() {
    let p = with_template(
        &template(
            "title: none, authors: (), abstract: none, index-terms: ()",
            "#text(20pt)[#title] #for a in authors [#a.name, #a.department, #a.organization, #a.location, #a.email \\ ] *Abstract* #abstract #index-terms.join([, ])",
        ),
        r#"#import "template.typ": paper
#show: paper.with(
  title: [On *Things*],
  abstract: [First part.

  Second part with $x$.],
  authors: (
    (name: "Ada One", department: [Dept. of A], organization: [Uni A], location: [Town, Norway], email: "ada@a.org"),
    (name: "Bo Two", department: [Dept. of B], organization: [Uni B], location: [City, Peru], email: "bo@b.org"),
  ),
  index-terms: ("one", "two words"),
)
= Introduction
Text here."#,
    );
    let f = &p.front;
    assert_eq!(words(&f.title), "On Things");
    assert_eq!(names(f), ["Ada One", "Bo Two"]);
    assert_eq!(f.authors[1].email.as_deref(), Some("bo@b.org"));
    assert_eq!(houses(f, 0), ["Uni A"]);
    let a = &f.affiliations[0];
    assert_eq!(a.department.as_deref(), Some("Dept. of A"));
    assert_eq!(a.city.as_deref(), Some("Town"));
    assert_eq!(a.country.as_deref(), Some("Norway"));
    assert_eq!(f.abstract_.len(), 2);
    assert_eq!(keywords(f), ["one", "two words"]);
    assert!(f.unplaced.is_empty(), "{:?}", f.unplaced);
    assert_eq!(said(&p.body), "Introduction\nText here.\n");
}

#[test]
fn affiliations_by_index_key_and_list() {
    let head = "#title #authors.map(a => a.name).join([, ]) Uni A, Uni B";
    for (table, first, both) in [
        (r#"([Uni A], [Uni B])"#, "1", "(1, 2)"),
        (r#"(a: [Uni A], b: [Uni B])"#, r#""a""#, r#""a,b""#),
        (
            r#"((id: 1, name: "Uni A"), (id: 2, name: "Uni B"))"#,
            "1",
            r#""1,2""#,
        ),
        (
            r#"((key: "x", institution: "Uni A"), (key: "y", institution: "Uni B"))"#,
            r#"("x",)"#,
            r#"("x", "y")"#,
        ),
    ] {
        let p = with_template(
            &template("title: none, authors: (), affiliations: ()", head),
            &format!(
                r#"#import "template.typ": *
#show: doc => paper(title: "T", authors: ((name: "Ada One", affiliation: {first}), (name: "Bo Two", affiliation: {both})), affiliations: {table}, doc)
= A
B"#
            ),
        );
        assert_eq!(houses(&p.front, 0), ["Uni A"], "{table}");
        assert_eq!(houses(&p.front, 1), ["Uni A", "Uni B"], "{table}");
    }
}

#[test]
fn a_call_with_a_content_block() {
    let p = with_template(
        &template("title: none, author: none", "#title #author"),
        "#import \"template.typ\": *\n#paper(title: [T T], author: \"Ada One and Bo Two\")[\n= A\nB\n]\n",
    );
    assert_eq!(words(&p.front.title), "T T");
    assert_eq!(names(&p.front), ["Ada One", "Bo Two"]);
    assert_eq!(said(&p.body), "A\nB\n");
}

#[test]
fn german_french_and_spanish_names() {
    for (params, args, word) in [
        (
            "titel: none, autoren: (), zusammenfassung: none, schlagworte: ()",
            r#"titel: "Titel", autoren: ("Ada Eins", "Bo Zwei"), zusammenfassung: [Kurz.], schlagworte: ("a", "b")"#,
            "Titel",
        ),
        (
            "titre: none, auteurs: (), résumé: none, mots-clés: ()",
            r#"titre: "Titre", auteurs: ("Ada Un", "Bo Deux"), résumé: [Court.], mots-clés: ("a", "b")"#,
            "Titre",
        ),
        (
            "título: none, autores: (), resumen: none, palabras-clave: ()",
            r#"título: "Título", autores: ("Ada Uno", "Bo Dos"), resumen: [Breve.], palabras-clave: ("a", "b")"#,
            "Título",
        ),
    ] {
        let p = with_template(
            &format!("#let paper({params}, body) = {{ [Ada Eins, Bo Zwei, Ada Un, Bo Deux, Ada Uno, Bo Dos]; parbreak(); body }}"),
            &format!("#import \"template.typ\": *\n#show: paper.with({args})\n= A\nB"),
        );
        assert_eq!(words(&p.front.title), word);
        assert_eq!(p.front.authors.len(), 2, "{word}");
        assert_eq!(p.front.abstract_.len(), 1, "{word}");
        assert_eq!(keywords(&p.front), ["a", "b"], "{word}");
    }
}

#[test]
fn what_the_template_adds_below_comes_last() {
    let p = paper(&[
        (
            "paper.typ",
            r#"#import "t.typ": *
#show: paper.with(title: [T], acknowledgements: [We thank Eve.], bib: bibliography("r.bib"))
= A
See @k."#,
        ),
        (
            "t.typ",
            "#let paper(title: none, acknowledgements: none, bib: none, body) = {\n [#title]\n body\n heading(numbering: none)[Acknowledgements]\n acknowledgements\n bib\n}",
        ),
        ("r.bib", "@misc{k, title={K}, year=2000}"),
    ]);
    assert_eq!(
        said(&p.body),
        "A\nSee .\nAcknowledgements\nWe thank Eve.\n<bibliography>\n"
    );
}

#[test]
fn text_without_a_role_is_kept_once() {
    let p = with_template(
        "#let paper(title: none, report-line: none, abstract: none, body) = { [#title]; parbreak(); report-line; parbreak(); [*Abstract* #abstract]; body }",
        "#import \"template.typ\": *\n#show: paper.with(title: [T], report-line: [Report of the Harbour Committee], abstract: [Short.])\n= A\nB",
    );
    assert_eq!(p.front.asides, ["Report of the Harbour Committee"]);
    assert!(p.front.unplaced.is_empty());
    assert_eq!(said(&p.body), "A\nB\n");
}

#[test]
fn a_title_page_made_by_hand() {
    let p = one(r#"#set page(columns: 1)
#align(center)[
  #text(18pt, weight: "bold")[A Study of Hand-Made Pages]

  Ada One#super[1,\*], Bo Two#super[1,2]

  #super[1] Department of Pages, University of Alba, Alba, Italy \
  #super[2] Institute of Paper, Oslo, Norway

  #super[\*] Corresponding author: ada\@alba.org
]
#align(center)[*Abstract*]
We study pages. They are white.

*Keywords:* pages, paper

= Introduction
Text."#);
    let f = &p.front;
    assert_eq!(words(&f.title), "A Study of Hand-Made Pages");
    assert_eq!(names(f), ["Ada One", "Bo Two"]);
    assert_eq!(f.authors[1].affiliations, [0, 1]);
    assert!(f.authors[0].corresponding);
    assert_eq!(f.authors[0].email.as_deref(), Some("ada@alba.org"));
    assert_eq!(f.affiliations[0].institution, "University of Alba");
    assert_eq!(said(&f.abstract_), "We study pages. They are white.\n");
    assert_eq!(keywords(f), ["pages", "paper"]);
    assert_eq!(said(&p.body), "Introduction\nText.\n");
}

#[test]
fn a_grid_of_authors() {
    let p = one(r#"#align(center, text(17pt)[*Grids and Their Authors*])
#grid(columns: (1fr, 1fr), align: center,
  [Ada One \ University of Alba \ #link("mailto:ada@alba.org")],
  [Bo Two \ Oslo Institute of Technology \ #link("mailto:bo@oslo.org")])
#align(center)[#set par(justify: false)
  *Abstract* \
  Short text of it.
]
= Introduction
Text."#);
    let f = &p.front;
    assert_eq!(names(f), ["Ada One", "Bo Two"]);
    assert_eq!(houses(f, 1), ["Oslo Institute of Technology"]);
    assert_eq!(f.authors[0].email.as_deref(), Some("ada@alba.org"));
    assert_eq!(said(&f.abstract_).trim(), "Short text of it.");
    assert_eq!(said(&p.body), "Introduction\nText.\n");
}

#[test]
fn the_shape_our_own_converter_writes() {
    let p = one(r#"#align(center)[
  #text(size: 1.728em)[Fast Widgets]
  #v(0.6em)
  Jane A. Doe#super[1], Björn Åkesson#super[2]
  #v(0.3em)
  #text(size: 0.9em)[
    #super[1] Northfield University #linebreak()
    #super[2] Eastlake Institute
  ]
  #v(0.3em)
  #text(size: 0.85em, style: "italic")[jane\@example.org]
  #v(0.4em)
  March 2025
]
#text(size: 0.9em, weight: "bold")[#emph[Abstract]—We build $n$ widgets.]
#v(0.3em)
#text(size: 0.9em)[*Keywords:* widgets, speed]
= Introduction
Old @a.
#figure(kind: "bibitem", supplement: none, [A. Author, 2001.]) <a>"#);
    let f = &p.front;
    assert_eq!(names(f), ["Jane A. Doe", "Björn Åkesson"]);
    assert_eq!(houses(f, 1), ["Eastlake Institute"]);
    assert_eq!(words(&f.date), "March 2025");
    assert_eq!(keywords(f), ["widgets", "speed"]);
    // The bold face was the class's.
    assert!(matches!(&f.abstract_[0], Block::Par(b) if matches!(b[0], Inline::Text(_))));
    assert!(matches!(p.body.last(), Some(Block::References(l)) if l.len() == 1));
}

#[test]
fn a_paper_without_a_title_page_stays_whole() {
    let p = one("Some opening words that nobody would call a title.\n\n= Introduction\nText.");
    assert!(p.front.title.is_empty());
    assert_eq!(
        said(&p.body),
        "Some opening words that nobody would call a title.\nIntroduction\nText.\n"
    );
}

#[test]
fn document_data_is_the_last_resort() {
    let p = one("#set document(title: \"Only Here\", author: (\"Ada One\", \"Bo Two\"), keywords: (\"k\",))\n= A\nB");
    assert_eq!(words(&p.front.title), "Only Here");
    // The page names nobody, and that may be on purpose.
    assert_eq!(names(&p.front), ["Anonymous Author(s)"]);
    assert_eq!(keywords(&p.front), ["k"]);
}

#[test]
fn show_rules_that_are_no_template() {
    let p = with_template(
        &template("title: none, abstract: none", "#title #abstract"),
        r#"#import "template.typ": *
#let plain(body) = { set text(lang: "en"); body }
#show: plain
#show: paper.with(title: [T], abstract: [Short.])
#show: columns.with(2)
= A
B
#show: plain
= C
D"#,
    );
    assert_eq!(words(&p.front.title), "T");
    assert_eq!(said(&p.body), "A\nB\nC\nD\n");
}

#[test]
fn a_text_in_other_files() {
    let p = paper(&[
        (
            "paper.typ",
            "#import \"t.typ\": *\n#show: paper.with(title: [T], abstract: [Short.])\n#include \"s/a.typ\"\n#include \"s/b.typ\"",
        ),
        ("t.typ", &template("title: none, abstract: none", "#title #abstract")),
        ("s/a.typ", "= A\nOne."),
        ("s/b.typ", "= B\nTwo."),
    ]);
    assert_eq!(said(&p.body), "A\nOne.\nB\nTwo.\n");
}

#[test]
fn dev_fixture_has_all_its_authors() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dev/paper.typ");
    let p = read(&path, &Options::default()).unwrap();
    assert!(!p.front.title.is_empty());
    assert!(!p.front.authors.is_empty());
    assert!(!p.front.abstract_.is_empty());
}

#[test]
fn addresses_below_the_paper_are_not_said_twice() {
    let p = with_template(
        r#"#let ams(title: none, authors: (), abstract: none, body) = {
  align(center, strong(title))
  align(center, authors.map(a => a.name).join([, ]))
  [Abstract. #abstract]
  body
  for a in authors { block[#a.department, #a.organization \ _Email address:_ #a.email] }
  [Typeset with care.]
}"#,
        r#"#import "template.typ": *
#show: ams.with(title: [T], abstract: [Short.], authors: ((name: "Ada One", department: [Department of Maths], organization: [University of Alba], email: "ada@alba.org"),))
= A
B"#,
    );
    assert_eq!(said(&p.body), "A\nB\nTypeset with care.\n");
}

#[test]
fn data_in_one_dictionary() {
    let p = with_template(
        "#let paper(metadata: (:), body) = { [#metadata.title \\ Ada One, University of Alba]; parbreak(); body }",
        r#"#import "template.typ": *
#show: paper.with(metadata: (title: "T", authors: ((name: "Ada One", affiliations: ("a",)),), affiliations: ((id: "a", name: "University of Alba"),), abstract: [Short.]))
= A
B"#,
    );
    assert_eq!(words(&p.front.title), "T");
    assert_eq!(houses(&p.front, 0), ["University of Alba"]);
}

#[test]
fn an_id_shared_with_another_author() {
    let p = with_template(
        &template(
            "title: none, authors: ()",
            "#title #authors.map(a => a.name).join([, ]) University of Alba",
        ),
        r#"#import "template.typ": *
#show: paper.with(title: "T", authors: ((name: "Ada One", affiliation: "University of Alba", id: "a"), (name: "Bo Two", id: "a")))
= A
B"#,
    );
    assert_eq!(houses(&p.front, 1), ["University of Alba"]);
}

#[test]
fn a_description_serves_as_the_abstract() {
    let long = "We study pages of paper. ".repeat(8);
    let p = one(&format!(
        "#set document(title: \"T\", description: \"{long}\")\n= A\nB"
    ));
    assert_eq!(p.front.abstract_.len(), 1);
    let p = one("#set document(title: \"T\", description: \"A paper on pages.\")\n= A\nB");
    assert!(p.front.abstract_.is_empty());
}

#[test]
fn the_papers_own_words_on_the_title_page() {
    let p = one(r#"#set text(lang: "fr")
#align(center)[
  #text(18pt)[*Une minoration*]

  Zoé Thiébaut#super[1,\*], Aurélie Morvan#super[2]

  #super[1] Université de Lyon, France \
  #super[2] Institut Le Goff, Brest, France

  #super[\*] Autrice correspondante : #link("mailto:zoe@lyon.example.org")
]
*Résumé.* Un texte.

*Mots-clés :* courbes, hauteurs.

= Introduction
Le texte."#);
    let w = &p.front.wording;
    assert_eq!(w.corresponding.as_deref(), Some("Autrice correspondante"));
    assert_eq!(w.keywords.as_deref(), Some("Mots-clés"));
    assert_eq!(w.equal, None);
}

#[test]
fn words_that_only_the_template_prints() {
    let p = with_template(
        r#"#let paper(title: none, authors: (), keys: (), body) = {
  align(center)[
    #text(20pt)[#title]

    #for a in authors [#a.name#if a.equal [#super[\*]] #a.email \ ]
  ]
  place(bottom, float: true)[#super[\*]Equal contribution.]
  [*Schlüsselwörter* #h(1em) #keys.join(" · ")]
  body
}
"#,
        r#"#import "template.typ": paper
#set text(lang: "de")
#show: paper.with(
  title: [Über Dinge],
  authors: (
    (name: "Ada One", email: "ada@a.org", equal: true),
    (name: "Bo Two", email: "bo@b.org", equal: true),
    (name: "Cy Three", email: "cy@b.org", equal: false),
  ),
  keys: ("Eins", "Zwei"),
)
= Einleitung
Text."#,
    );
    let w = &p.front.wording;
    assert_eq!(w.equal.as_deref(), Some("Equal contribution."));
    assert_eq!(w.keywords.as_deref(), Some("Schlüsselwörter"));
    assert_eq!(w.corresponding, None);
}

#[test]
fn a_name_is_no_wording() {
    let p = one(r#"#align(center)[
  #text(18pt)[*A bound*]

  Ada One#footnote[Corresponding author. Email: ada\@a.org], Bo Two#footnote[Corresponding author Bo Two.]
]
*Abstract.* The corresponding bound.

= Introduction
Text."#);
    let w = &p.front.wording;
    assert_eq!(w.corresponding.as_deref(), Some("Corresponding author"));
}

/// A template that hides or shows its authors, as for double-blind review.
const BLIND: &str = r#"#let conf(title: none, authors: (), anonymous: false, abstract: none, body) = {
  align(center)[#text(17pt, strong(title))

    #if anonymous [Anonymous Author(s) \ Submission \#142] else { authors.map(a => a.name).join(", ") }]
  [*Abstract.* #abstract]
  body
}
"#;

fn blind(anonymous: bool) -> Paper {
    with_template(
        BLIND,
        &format!(
            r#"#import "template.typ": conf
#set document(author: "Ann Secret-Name")
#show: conf.with(title: [A Title], anonymous: {anonymous}, abstract: [We show something short here.],
  authors: ((name: "Ann Secret-Name", affiliation: "Hidden University", email: "ann@hidden.example.org"),))
= Introduction
Text."#
        ),
    )
}

#[test]
fn hidden_authors_stay_hidden() {
    let mut p = blind(true);
    assert_eq!(names(&p.front), ["Anonymous Author(s)"]);
    assert!(p.front.anonymous);
    // Kept aside only to look for it in the finished LaTeX.
    let hidden = std::mem::take(&mut p.front.hidden);
    assert_eq!(hidden, ["Ann Secret-Name"]);
    let all = format!("{p:?}").to_lowercase();
    for word in ["secret", "hidden univ", "ann@"] {
        assert!(!all.contains(word), "{word}");
    }
    assert!(
        p.warnings.iter().any(|w| w.contains("anonymous")),
        "{:?}",
        p.warnings
    );
    assert_eq!(p.front.asides, ["Submission #142"]);
    assert!(p.front.unplaced.is_empty(), "{:?}", p.front.unplaced);
    p.front.hidden = hidden;
    for journal in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        let tex = byetex_export::write::write(&p, find(journal).unwrap()).tex;
        assert!(!tex.to_lowercase().contains("secret"), "{journal}: {tex}");
        assert!(tex.contains("Anonymous Author(s)"), "{journal}: {tex}");
        assert!(!tex.contains("Hidden University"), "{journal}: {tex}");
    }
}

#[test]
fn hidden_thanks_stay_hidden() {
    let p = with_template(
        r#"#let conf(title: none, authors: (), funding: none, acknowledgments: none, short-authors: none, anonymous: true, abstract: none, body) = {
  align(center)[#text(17pt, strong(title))

    #if anonymous [Anonymous Author(s)] else { authors.map(a => a.name).join(", ") }]
  [*Abstract.* #abstract]
  body
  if not anonymous [#heading(numbering: none)[Acknowledgments] #acknowledgments #funding]
}"#,
        r#"#import "template.typ": conf
#show: conf.with(title: [A Title], abstract: [We show something short here.], short-authors: "Secret-Name et al.",
  funding: [Funded by the Secret Trust, grant 12.], acknowledgments: [We thank our colleagues at Secret University for coffee.],
  authors: ((name: "Ann Secret-Name"),))
= Introduction
Text."#,
    );
    for journal in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        let tex = byetex_export::write::write(&p, find(journal).unwrap()).tex;
        assert!(!tex.contains("Secret"), "{journal}: {tex}");
    }
}

#[test]
fn only_what_the_page_prints_about_authors() {
    let p = blind(false);
    assert_eq!(names(&p.front), ["Ann Secret-Name"]);
    assert!(!p.front.anonymous);
    assert!(p.front.affiliations.is_empty(), "the page has no address");
    assert_eq!(p.front.authors[0].email, None);
    assert!(
        p.warnings
            .iter()
            .any(|w| w.contains("1 affiliation, 1 e-mail")),
        "{:?}",
        p.warnings
    );
}

#[test]
fn a_page_that_says_nothing_about_its_authors() {
    let p = with_template(
        "#let conf(title: none, authors: (), abstract: none, body) = { [#title]; [*Abstract.* #abstract]; body }",
        "#import \"template.typ\": conf\n#show: conf.with(title: [A Title], abstract: [Short.], authors: (\"Ann Secret-Name\",))\n= Introduction\nName and Secret are words.",
    );
    assert_eq!(names(&p.front), ["Anonymous Author(s)"]);
    let p = one("#set document(title: \"T\", author: \"Ann Secret-Name\")\n#align(center)[#text(17pt)[*T*]\n\nAnonymous Author(s)]\n*Abstract.* Short.\n= A\nB");
    assert_eq!(names(&p.front), ["Anonymous Author(s)"]);
    assert!(p.front.subtitle.is_empty());
}

#[test]
fn names_in_a_page_header_are_printed() {
    let p = with_template(
        "#let conf(title: none, authors: (), abstract: none, body) = { set page(header: [A. Bee]); [#title]; [*Abstract.* #abstract]; body }",
        "#import \"template.typ\": conf\n#show: conf.with(title: [A Title], abstract: [Short.], authors: (\"Ann Bee\",))\n= Introduction\nText.",
    );
    assert_eq!(names(&p.front), ["Ann Bee"]);
    assert!(!p.front.anonymous);
}

#[test]
fn symbols_in_an_address_survive_elsarticle() {
    let p = by_hand(
        "Ann Bee#super[1]",
        "#super[1] Institute № 5, University of Alba, Oslo, Norway",
    );
    let tex = byetex_export::write::write(&p, find("elsevier").unwrap()).tex;
    assert!(tex.contains("={\\unexpanded{Institute № 5"), "{tex}");
    assert!(tex.contains("city={Oslo}"), "{tex}");
}

fn by_hand(names: &str, rest: &str) -> Paper {
    one(&format!(
        "#align(center)[\n#text(16pt)[*A Title*]\n\n{names}\n\n{rest}\n]\n*Abstract.* We show something short here.\n\n= Introduction\nText."
    ))
}

#[test]
fn typed_superscripts_are_marks() {
    let p = by_hand(
        "Ann Bee¹\\*, Cid Dee², Eve Fay¹",
        "¹ North University, Oslo, Norway\n\n² South College, Rome, Italy\n\n\\*Corresponding author: ann\\@example.org",
    );
    let f = &p.front;
    assert_eq!(names(f), ["Ann Bee", "Cid Dee", "Eve Fay"]);
    assert_eq!(houses(f, 0), ["North University"]);
    assert_eq!(houses(f, 1), ["South College"]);
    assert_eq!(houses(f, 2), ["North University"]);
    assert_eq!(f.authors[0].email.as_deref(), Some("ann@example.org"));
}

#[test]
fn a_mark_behind_the_comma() {
    let p = one(r#"#align(center)[
  #text(13pt)[*A Title*]

  Ann Bee,#super[1,2,\*] Cid Dee,#super[1] and Eve Fay#super[2]

  #super[1]North University, Oslo, Norway \
  #super[2]South College, Rome, Italy
]
#pad(x: .6in)[We show something short here, in one abstract of moderate length without a label, so that nobody can take it for something else.]

Text.

= Introduction
More."#);
    let f = &p.front;
    assert_eq!(names(f), ["Ann Bee", "Cid Dee", "Eve Fay"]);
    assert_eq!(f.authors[0].affiliations, [0, 1]);
    assert_eq!(f.authors[1].affiliations, [0]);
    assert_eq!(f.authors[2].affiliations, [1]);
}

#[test]
fn an_author_with_the_letter_of_an_affiliation() {
    let p = with_template(
        r#"#let paper(title: none, authors: (), abstract: none, body) = {
  let insts = (); let names = ()
  for a in authors {
    if "affiliation" in a { insts.push(a.affiliation); a.insert("id", numbering("a", insts.len())) }
    names.push([#a.name#super(a.id)])
  }
  align(center)[#text(17pt, strong(title))

    #names.join(", ")

    #for (i, x) in insts.enumerate() [#super(numbering("a", i + 1))#x \ ]]
  [*Abstract.* #abstract]
  body
}"#,
        r#"#import "template.typ": paper
#show: paper.with(title: [A Title], abstract: [We show something short here.], authors: (
  (name: "Ann Bee", affiliation: [North University, Oslo, Norway]),
  (name: "Cid Dee", affiliation: [South College, Rome, Italy]),
  (name: "Eve Fay", id: "b")))
= Introduction
Text."#,
    );
    assert_eq!(houses(&p.front, 2), ["South College"]);
}

#[test]
fn the_word_between_two_names_is_nobody() {
    for word in ["and", "und", "y", "et"] {
        for data in [
            "#set document(title: \"A Title\", author: \"Ann Bee\")\n",
            "",
        ] {
            let p = one(&format!(
                "{data}#align(center)[\n#text(17pt)[*A Title*]\n\n#smallcaps[Ann Bee] #footnote(numbering: \"*\")[North University.] #h(1em) {word} #h(1em) #smallcaps[Cid Dee] #footnote(numbering: \"*\")[South College.]\n]\n\n*Abstract.* We show something.\n\n= Introduction\nText."
            ));
            assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"], "{word}");
            assert_eq!(words(&p.front.title), "A Title");
            assert_eq!(houses(&p.front, 1), ["South College"]);
        }
    }
}

#[test]
fn a_table_of_authors() {
    let p = one(
        r#"#set document(title: "A Title: The Rest", author: ("Ann Bee", "Cid Dee"))
#place(top + left, float: true, scope: "parent")[
  #text(20pt, weight: "bold", fill: navy)[A Title: The Rest]

  #table(columns: 2, stroke: none, [*Ann Bee* \ North University \ `ann@example.org`], [*Cid Dee* \ South College \ `cid@example.org`])
  #line(length: 100%)
  *Abstract* #h(.4em) We show something short here.
]
= Introduction
Text."#,
    );
    let f = &p.front;
    assert!(
        matches!(&f.title[..], [Inline::Text(t)] if t == "A Title: The Rest"),
        "{:?}",
        f.title
    );
    assert_eq!(names(f), ["Ann Bee", "Cid Dee"]);
    assert_eq!(houses(f, 1), ["South College"]);
    assert_eq!(f.authors[1].email.as_deref(), Some("cid@example.org"));
    assert_eq!(said(&p.body), "Introduction\nText.\n");
    assert_eq!(p.body.len(), 2, "{:?}", p.body);
}

#[test]
fn small_lines_of_a_title_page() {
    let p = one(r#"#align(center)[
  #text(17pt)[*A Title*]

  Ann Bee#super[1], Cid Dee#super[1]

  #super[1]North University, Oslo, Norway

  Doctoral thesis, extended chapter

  (Received 3 June 2025; accepted 14 August 2025)
]
*Abstract.* We show something short.

Contact: #link("mailto:cid@example.org")

#line(length: 100%)

= Introduction
Text."#);
    let f = &p.front;
    assert!(f.thanks.is_empty(), "{:?}", f.thanks);
    assert_eq!(f.asides, ["Doctoral thesis, extended chapter"]);
    let steps: Vec<&str> = f.history.iter().map(|s| s.date.as_str()).collect();
    assert_eq!(steps, ["3 June 2025", "14 August 2025"]);
    let tex = |journal: &str| byetex_export::write::write(&p, find(journal).unwrap()).tex;
    for id in ["prl", "aas"] {
        let tex = tex(id);
        assert!(
            tex.contains("\\received{3 June 2025}\n\\accepted{14 August 2025}\n"),
            "{tex}"
        );
    }
    assert!(tex("acm").contains("\\received[accepted]{14 August 2025}"));
    assert!(tex("ieee").contains("Manuscript received 3 June 2025; accepted 14 August 2025."));
    assert!(tex("mnras").contains("\\date{Accepted 14 August 2025. Received 3 June 2025}"));
    let out = byetex_export::write::write(&p, find("lncs").unwrap());
    let line = "\n% From the original title page: Doctoral thesis, extended chapter\n";
    assert!(out.tex.contains(line), "{}", out.tex);
    let line = "Received 3 June 2025; accepted 14 August 2025";
    assert!(noted(&out.tex, line), "{}", out.tex);
    assert!(
        out.warnings.iter().any(|w| w.contains("Doctoral thesis")),
        "{:?}",
        out.warnings
    );
    assert!(f.date.is_empty());
    assert_eq!(f.authors[1].email.as_deref(), Some("cid@example.org"));
    assert_eq!(said(&p.body), "Introduction\nText.\n");
    assert_eq!(p.body.len(), 2, "{:?}", p.body);
}

#[test]
fn a_contact_line_below_the_text_names_the_author() {
    let p = one("#align(center)[#text(16pt)[*A Fine Title*]\n\n\
         Ann Bee#super[1,\\*] and Cid Dee#super[1]\n\n#super[1]North University, Oslo, Norway]\n\n\
         *Abstract.* We show something short.\n\nThe text of the paper stands here.\n\n$ a = b $\n\n\
         #super[\\*]Contact author: #link(\"mailto:ann@example.org\")\n\nThe end.");
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@example.org"));
    assert!(p.front.authors[0].corresponding);
    assert!(
        !said(&p.body).contains("Contact author"),
        "{}",
        said(&p.body)
    );
    assert!(matches!(p.body[1], Block::Equation(_)), "{:?}", p.body);
}

/// Everything about a second language stands together, in this order.
#[track_caller]
fn second_language(p: &Paper) {
    assert!(p.front.unplaced.is_empty(), "{:?}", p.front.unplaced);
    assert_eq!(said(&p.body), "Einleitung\nText.\n");
    assert_eq!(p.front.keywords.len(), 2, "{:?}", p.front.keywords);
    for journal in byetex_export::journals::all() {
        let tex = byetex_export::write::write(p, journal).tex;
        let mut from = 0;
        for part in [
            "Wir zeigen",
            "\\textbf{A Second Title: the Rest}",
            "\\textbf{Abstract.}",
            "We show",
            "\\textbf{Keywords.}",
            "yaw",
        ] {
            let found = tex[from..].find(part);
            assert!(found.is_some(), "{}: {part} in\n{tex}", journal.id);
            from += found.unwrap_or(0);
        }
        assert_eq!(tex.matches("Second Title").count(), 1, "{}", journal.id);
    }
}

#[test]
fn a_second_language_from_a_template() {
    second_language(&with_template(
        r#"#let paper(titel: none, title-en: none, autoren: (), zusammenfassung: none, abstract-en: none, schlagworte: (), keywords-en: (), body) = {
  text(17pt, strong(titel)); parbreak()
  autoren.join(", "); parbreak()
  [*Zusammenfassung* #h(.5em) #zusammenfassung]; v(1em)
  text(weight: "bold", title-en); linebreak()
  [*Abstract* #h(.5em) #abstract-en]; v(1em)
  [*Schlüsselwörter:* #schlagworte.join(" · ")]; parbreak()
  [*Keywords:* #keywords-en.join(" · ")]; parbreak()
  body
}"#,
        r#"#import "template.typ": paper
#show: paper.with(titel: "Ein Titel", title-en: "A Second Title: the Rest", autoren: ("Ann Bee",),
  zusammenfassung: [Wir zeigen hier etwas sehr Kurzes für alle.], abstract-en: [We show something short here for everybody.],
  schlagworte: ("Windpark", "Gierwinkel"), keywords-en: ("wind farm", "yaw"))
= Einleitung
Text."#,
    ));
}

#[test]
fn a_second_language_by_hand() {
    for boxed in [true, false] {
        let (open, close) = if boxed { ("#block[", "]") } else { ("", "") };
        for title in [
            "*A Second Title: the Rest*",
            "#text(14pt)[A Second Title: the Rest]",
        ] {
            second_language(&one(&format!(
                "#align(center)[#text(17pt)[*Ein Titel*]\n\nAnn Bee]\n\n{open}\n*Zusammenfassung.* Wir zeigen hier etwas sehr Kurzes für alle.\n\n\
                 *Schlüsselwörter:* Windpark, Gierwinkel\n\n{title}\n\n*Abstract* We show something short here for everybody.\n\n\
                 *Keywords:* wind farm, yaw\n{close}\n\n= Einleitung\nText."
            )));
        }
    }
}

#[test]
fn a_title_alone() {
    for title in [
        "#align(center, text(18pt)[*Highlights in a Paper*])\n",
        "#text(18pt)[Highlights in a Paper]\n\n",
    ] {
        let p = one(&format!(
            "{title}= One\nSome text of the paper that is long enough.\n\n= Two\nMore."
        ));
        assert_eq!(words(&p.front.title), "Highlights in a Paper");
        assert!(said(&p.body).starts_with("One\n"), "{}", said(&p.body));
        assert!(
            p.warnings.iter().any(|w| w.contains("no authors")),
            "{:?}",
            p.warnings
        );
    }
    // Not much larger than the text, it may be anything.
    let p =
        one("#text(12pt)[Some words here]\n\n= One\nSome text of the paper that is long enough.");
    assert!(p.front.title.is_empty());
    assert!(said(&p.body).starts_with("Some words here\n"));
}

#[test]
fn a_title_that_is_also_a_word_of_the_text() {
    let p = one(
        "#align(center)[#text(17pt)[Theorems] \\ Ann Lee \\ Example University]\n\
         *Abstract.* We show something short here.\n\n= Theory\n\
         *Theorem.* Many theorems hold. The rest is for the order of T.\n\n\
         #align(center, line(length: 30%))\nWe thank Bob.",
    );
    assert_eq!(words(&p.front.title), "Theorems");
    assert_eq!(names(&p.front), ["Ann Lee"]);
    assert_eq!(houses(&p.front, 0), ["Example University"]);
    assert!(!format!("{:?}", p.body).contains("Rule"), "{:?}", p.body);
}

#[test]
fn an_accepted_date_beside_an_address() {
    let p = with_template(
        r#"#let paper(title: none, author: none, mail: none, date: none, abstract: none, body) = {
  text(17pt, strong(title)); parbreak()
  author; parbreak()
  [✉ #link("mailto:" + mail, mail) #h(1fr) #date]; parbreak()
  [*Abstract.* #abstract]; parbreak()
  body
}"#,
        "#import \"template.typ\": paper\n#show: paper.with(title: \"A Title\", author: \"Ann Bee\", mail: \"ann@example.org\",\n\
         date: \"Accepted 14 August 2025\", abstract: [We show something short here.])\n= Introduction\nText.",
    );
    assert_eq!(p.front.history.len(), 1, "{:?}", p.front.history);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@example.org"));
    assert!(p.front.unplaced.is_empty(), "{:?}", p.front.unplaced);
}

#[test]
fn a_missing_title_is_told() {
    let p = one("= One\nText.\n\n= Two\nText.");
    assert!(p.front.title.is_empty());
    let told = |p: &Paper| p.warnings.iter().any(|w| w.contains("No title"));
    assert!(told(&p), "{:?}", p.warnings);
    let p = one("#set document(title: [A Title])\n#title()\n\nAnn Lee\n\n= One\nText.");
    assert!(!told(&p), "{:?}", p.warnings);
}

#[test]
fn comments_keep_the_papers_own_words() {
    let p = one("#set document(title: [Ein Titel])\n#set text(lang: \"de\")\n#title()\n\nAnn Lee\n\n\
         ORIGINALARBEIT #h(1fr) Eingegangen: 3. Februar 2025\n\n*Zusammenfassung.* Kurz gesagt.\n\n= Eins\nText.");
    let tex = byetex_export::write::write(&p, find("lncs").unwrap()).tex;
    let line = "ORIGINALARBEIT Eingegangen: 3. Februar 2025";
    assert!(noted(&tex, line), "{tex}");
}

/// The addresses of one author.
fn homes(p: &Paper, author: usize) -> Vec<String> {
    let author = &p.front.authors[author];
    let home = |i: &usize| {
        let a = &p.front.affiliations[*i];
        let first = a.department.iter().chain([&a.institution]);
        let rest = [&a.address, &a.city, &a.region, &a.country];
        let parts = first.chain(rest.into_iter().flatten());
        parts.cloned().collect::<Vec<_>>().join(", ")
    };
    author.affiliations.iter().map(home).collect()
}

#[test]
fn authors_in_boxes_side_by_side() {
    let p = one("#align(center)[#text(17pt)[*A Fine Title for Boxes*]]\n\
         #align(center)[#box(width: 45%)[*Ann Bee*\\ North University\\ Oslo, Norway\\ #link(\"mailto:ann@north.example\")]\
         #h(1fr)#box(width: 45%)[*Cid Dee*\\ South University\\ Rome, Italy\\ #link(\"mailto:cid@south.example\")]]\n\n\
         *Abstract.* We show something short here.\n\n= Introduction\nText.");
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(homes(&p, 0), ["North University, Oslo, Norway"]);
    assert_eq!(homes(&p, 1), ["South University, Rome, Italy"]);
    assert_eq!(
        p.front.authors[1].email.as_deref(),
        Some("cid@south.example")
    );
}

#[test]
fn one_address_for_mails_with_the_same_end() {
    let p = by_hand(
        "Ann Bee, Cid Dee",
        "North University, Oslo, Norway\n\n#raw(\"{ann.bee,cid.dee}@north.example\")",
    );
    let mails: Vec<_> = p.front.authors.iter().map(|a| a.email.as_deref()).collect();
    assert_eq!(
        mails,
        [Some("ann.bee@north.example"), Some("cid.dee@north.example")]
    );
}

#[test]
fn addresses_of_nobody_in_particular_belong_to_all() {
    let p = by_hand(
        "Ann Bee, Cid Dee, Eva Foss",
        "North University, Oslo, Norway\n\nSouth University, Rome, Italy",
    );
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee", "Eva Foss"]);
    for at in 0..3 {
        let home = homes(&p, at).join("; ");
        assert_eq!(
            home,
            "North University, Oslo, Norway; South University, Rome, Italy"
        );
    }
}

#[test]
fn letters_are_signed_below_the_text() {
    let long = "In a recent article it was argued that toast lands on its buttered side because of the butter, and we disagree.";
    let p = one(&format!(
        "#text(16pt)[*Comment on the Fall of Toast*]\n\nSir, {long}\n\nFirst. {long}\n\nThen. {long}\n\n\
         #align(right)[Yours sincerely,\n\n*Ann Bee*\\ *Cid Dee*\n\n_Kitchen Group, North University, Oslo, Norway_\\ ann\\@north.example]"
    ));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(
        homes(&p, 1),
        ["Kitchen Group, North University, Oslo, Norway"]
    );
    assert!(p.front.abstract_.is_empty(), "{:?}", p.front.abstract_);
    let text = said(&p.body);
    assert_eq!(text.matches("In a recent article").count(), 3, "{text}");
    assert!(
        text.contains("Yours sincerely,") && !text.contains("Oslo"),
        "{text}"
    );
}

#[test]
fn headers_and_footers_are_told() {
    let p = one("#set page(header: [Bulletin of Toast 54 (2026) L17], footer: [Preprint of the Toast Society])\n\
         #align(center)[#text(17pt)[*A Fine Title*]\n\nAnn Bee\n\nNorth University, Oslo, Norway]\n\n\
         *Abstract.* We show something short here.\n\n= Introduction\nText.");
    let told = p.front.asides.join("\n");
    assert!(told.contains("Bulletin of Toast 54 (2026) L17"), "{told}");
    assert!(told.contains("Preprint of the Toast Society"), "{told}");
}

#[test]
fn ordinary_text_is_no_title_page() {
    for text in [
        "Some opening words that nobody would call a title.\n\nMore of the same follows.",
        "*Definition of terms.* These are words.\n\nOthers follow.",
        "We measure $x$ first.\n\nThen we stop.",
    ] {
        let p = one(text);
        assert!(p.front.title.is_empty(), "{:?}", p.front.title);
        assert!(
            p.front.abstract_.is_empty() && p.front.asides.is_empty(),
            "{:?}",
            p.front
        );
        assert_eq!(p.body.len(), 2, "{:?}", p.body);
    }
}

#[test]
fn the_largest_line_is_the_title() {
    // Bold names and a kind of paper stand in smaller type.
    let p = one("#text(9pt)[RESEARCH ARTICLE]\n\n#text(20pt)[Slow Bread]\n\n*Ann Bee*\n\n\
         _North University, Oslo, Norway_\n\n*Summary* We show something short here.\n\n= Introduction\nText.");
    assert_eq!(words(&p.front.title), "Slow Bread");
    assert_eq!(names(&p.front), ["Ann Bee"]);
    assert_eq!(p.front.asides, ["RESEARCH ARTICLE"]);
    assert_eq!(said(&p.front.abstract_), "We show something short here.\n");
}

#[test]
fn labels_of_a_structured_abstract_stay() {
    let p = one("#align(center)[#text(17pt)[*A Fine Title*]\n\nAnn Bee, MD\n\nNorth University, Oslo, Norway]\n\n\
         *Importance* Toast falls often.\n\n*Objective* To count how often it falls.\n\n\
         *Results* It fell 7 times.\n\n*Conclusion* Eat it at the table.\n\n= Introduction\nText.");
    let text = said(&p.front.abstract_);
    for label in ["Importance", "Objective", "Results", "Conclusion"] {
        assert!(text.contains(label), "{text}");
    }
    assert_eq!(p.front.authors.len(), 1, "{:?}", names(&p.front));
    assert_eq!(said(&p.body), "Introduction\nText.\n");
}

#[test]
fn grades_and_counts_are_told() {
    let p = by_hand(
        "Ann Bee, _Senior Member, IEEE_, and Cid Dee, _Fellow, IEEE_",
        "North University, Oslo, Norway",
    );
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    let grade = p.front.authors[0].membership.as_deref();
    assert_eq!(grade, Some("Senior Member, IEEE"));
    let told = "% From the original title page: Ann Bee, Senior Member, IEEE";
    for journal in ["lncs", "elsevier", "acm-sigconf", "prl"] {
        assert!(tex_of(&p, journal).contains(told), "{journal}");
    }
    let p = one("#align(center)[#text(16pt)[*A Title*]\n\nAnn Bee]\n*Abstract.* We show something short here. (Words: 6)\n\n= One\nText.");
    assert_eq!(said(&p.front.abstract_), "We show something short here.\n");
    assert_eq!(p.front.asides, ["Words: 6"]);
}

#[test]
fn a_figure_on_the_title_page_is_no_abstract() {
    let p = one("#set page(columns: 2)\n#place(top, scope: \"parent\", float: true)[#align(center)[#text(17pt)[*A Fine Title*]\n\n\
         Ann Bee\n\nNorth University, Oslo, Norway]\n#figure(rect(), caption: [A box.]) <box>]\n\
         *Abstract.* We show something short here.\n= Introduction\nSee @box.");
    assert_eq!(said(&p.front.abstract_), "We show something short here.\n");
    assert!(
        matches!(p.body.first(), Some(Block::Figure(_))),
        "{:?}",
        p.body
    );
    // Its place depends on the length of the page, which must not depend on it.
    byetex_export::write::write(&p, find("ieee").unwrap());
}

#[test]
fn summaries_in_many_languages() {
    for (word, keys) in [
        ("Resumen", "Palabras clave"),
        ("Zusammenfassung", "Schlüsselwörter"),
        ("Аннотация", "Ключевые слова"),
        ("Tóm tắt", "Từ khóa"),
        ("Streszczenie", "Słowa kluczowe"),
    ] {
        let p = one(&format!(
            "#align(center)[#text(17pt)[*A Fine Title*]\n\nĐặng Thị Ánh\n\nNorth University, Oslo, Norway]\n\n\
             *{word}* We show something short here.\n\n*{keys}:* toast, butter\n\n= Introduction\nText."
        ));
        assert_eq!(
            said(&p.front.abstract_),
            "We show something short here.\n",
            "{word}"
        );
        assert_eq!(p.front.keywords.len(), 2, "{keys}: {:?}", p.front.keywords);
        assert_eq!(names(&p.front), ["Đặng Thị Ánh"]);
    }
}

#[test]
fn a_town_on_its_own_line_is_no_second_address() {
    let template = "#let paper(title: none, authors: (), body) = {\n\
        align(center)[#text(17pt, strong(title))\n\n#grid(columns: authors.len(), column-gutter: 20pt,\n\
        ..authors.map(a => [*#a.name* \\ #a.house \\ #a.town \\ #a.mail]))]\n body }";
    let text = "#import \"template.typ\": paper\n#show: paper.with(title: [A Fine Title], authors: (\n\
        (name: \"Ann Bee\", house: \"North University\", town: \"Oslo, Norway\", mail: \"ann@north.org\"),\n\
        (name: \"Cid Dee\", house: \"South College\", town: \"Lyon, France\", mail: \"cid@south.org\")))\n= One\nText.";
    let p = with_template(template, text);
    assert_eq!(homes(&p, 0), ["North University, Oslo, Norway"]);
    assert_eq!(homes(&p, 1), ["South College, Lyon, France"]);
}

#[test]
fn a_sentence_says_who_works_where() {
    let p = one("#set page(columns: 2)\n#place(top, scope: \"parent\", float: true)[#align(center)[#text(20pt)[A Fine Title]\n\n\
         Ann Bee, Cid Dee, and Eve Fox]]\n#place(bottom, float: true)[#text(8pt)[\n\
         A. Bee and C. Dee are with the Department of Toast, North University, Oslo, Norway (e-mail: bee\\@north.org; dee\\@north.org).\n\n\
         E. Fox is with South College, Lyon, France.]]\n_Abstract_---We show something short here.\n= Introduction\nText.");
    let toast = "Department of Toast, North University, Oslo, Norway";
    assert_eq!(homes(&p, 0), [toast]);
    assert_eq!(homes(&p, 1), [toast]);
    assert_eq!(homes(&p, 2), ["South College, Lyon, France"]);
    assert_eq!(p.front.authors[1].email.as_deref(), Some("dee@north.org"));
}

#[test]
fn notes_that_are_never_printed_stay_out() {
    let template = "#let paper(title: none, authors: (), funding: none, body) = {\n\
        align(center)[#text(17pt, strong(title))\n\n#authors.join(\", \")]\n body }";
    let text = "#import \"template.typ\": paper\n#show: paper.with(title: [A Fine Title], authors: (\"Ann Bee\", \"Cid Dee\"),\n\
        funding: [Paid by the Secret Toast Fund under grant 7.])\n= One\nText.";
    let p = with_template(template, text);
    let tex = byetex_export::write::write(&p, find("ieee").unwrap());
    let tex = format!("{:?}{tex:?}", p.front);
    assert!(!tex.contains("Secret Toast"), "{tex}");
}

#[test]
fn a_history_in_the_words_of_the_journal() {
    use byetex_export::ir::Stage::{Accepted, Published, Received, Revised};
    let p = one("#align(center)[#text(17pt)[*A Fine Title*]\n\nAnn Bee]\n\n#text(8pt)[_Article history:_ \\\n\
         Received 14 October 2025 \\ Received in revised form 9 January 2026 \\ Accepted 2 February 2026 \\\n\
         Available online 11 February 2026]\n\n*Abstract.* We show something short here.\n\n= One\nText.");
    let steps: Vec<_> = p
        .front
        .history
        .iter()
        .map(|h| (h.stage, h.date.as_str()))
        .collect();
    assert_eq!(
        steps,
        [
            (Received, "14 October 2025"),
            (Revised, "9 January 2026"),
            (Accepted, "2 February 2026"),
            (Published, "11 February 2026"),
        ]
    );
    assert_eq!(said(&p.body), "One\nText.\n");
}

#[test]
fn authors_removed_for_review_are_no_thanks() {
    let p = one(
        "#align(center)[#text(17pt)[*A Fine Title*]\n\n[Author names removed for peer review]]\n\n\
         *Abstract.* We show something short here.\n\n= One\nText.",
    );
    assert!(p.front.thanks.is_empty(), "{:?}", p.front.thanks);
}

#[test]
fn addresses_below_the_text_by_their_marks() {
    let p = one("#text(17pt)[*A Fine Title*]\n\n*Ann Bee*#super[1✉] & *Cid Dee*#super[2]\n\n\
         *We show something short here, and it is quite true for all.*\n\n= One\nText.\n\n#line(length: 100%)\n\
         #text(8pt)[#super[1]North University, Oslo, Norway. #super[2]South College, Lyon, France. \
         #super[✉]e-mail: ann\\@north.org]");
    assert_eq!(homes(&p, 0), ["North University, Oslo, Norway"]);
    assert_eq!(homes(&p, 1), ["South College, Lyon, France"]);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@north.org"));
    assert!(p.front.authors[0].corresponding);
    assert_eq!(said(&p.body), "One\nText.\n");
}

#[test]
fn a_list_of_the_authors_in_the_margin() {
    let p = one("#grid(columns: (3fr, 1fr), [#text(20pt)[*A Fine Title*]\n\n_Ann Bee and Cid Dee_\n\n\
         #text(9pt)[We looked at toast for many days. We found that toast falls on the buttered side in most of our kitchens. Nobody knows why.]],\n\
         [#set text(8pt)\n*Authors*\\ Ann Bee, North University, Oslo, Norway, ann\\@north.org\\ Cid Dee, South College, Lyon, France\n\n\
         *Received*\\ 2 Feb 2025\n\n*Accepted*\\ 9 Jun 2025])\n= One\nText.");
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(homes(&p, 0), ["North University, Oslo, Norway"]);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@north.org"));
    let dates: Vec<_> = p.front.history.iter().map(|h| h.date.as_str()).collect();
    assert_eq!(dates, ["2 Feb 2025", "9 Jun 2025"]);
    assert!(said(&p.front.abstract_).starts_with("We looked at toast"));
}

#[test]
fn the_cover_of_a_thesis() {
    let p = one("#align(center)[#text(16pt)[*A Fine Title*]\n\nby\n\nAnn Bee\n\n\
         A THESIS SUBMITTED IN PARTIAL FULFILLMENT OF\\ THE REQUIREMENTS FOR THE DEGREE OF\\ MASTER OF ARTS\n\nin\n\n\
         The Faculty of Toast\n\nTHE UNIVERSITY OF THE NORTH\n\n© Ann Bee, 2025]\n#pagebreak()\n\
         #heading(numbering: none)[Abstract]\nWe show something short here.\n#pagebreak()\n= One\nText.");
    assert_eq!(names(&p.front), ["Ann Bee"]);
    let asides = p.front.asides.join(" ");
    assert!(
        asides.contains("MASTER OF ARTS") && asides.contains("© Ann Bee, 2025"),
        "{asides}"
    );
}

#[test]
fn title_and_names_in_one_paragraph() {
    let p = one(
        "#align(center)[#text(17pt)[*A Very Fine Title*]\n#text(11pt)[Ann Bee and Cid Dee]]\n\n\
         *Abstract.* We show something short here.\n\n= One\nText.",
    );
    assert_eq!(words(&p.front.title), "A Very Fine Title");
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
}

#[test]
fn people_in_rows_and_brackets() {
    for people in [
        "Ann Bee · North University · ann\\@north.org\\ Cid Dee · South College · cid\\@south.org",
        "Ann Bee (North University), Cid Dee (South College)",
    ] {
        let p = one(&format!(
            "#text(17pt)[*A Fine Title*]\n\n{people}\n\n*Abstract.* We show something short here.\n\n= One\nText."
        ));
        assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
        assert_eq!(homes(&p, 0), ["North University"]);
        assert_eq!(homes(&p, 1), ["South College"]);
    }
}

#[test]
fn marks_in_the_middle_of_a_note() {
    let p = one("#align(center)[#text(17pt)[*A Fine Title*]\n\nAnn Bee#super[\\*†] #h(1em) Cid Dee#super[\\*] #h(1em) Eve Fox#super[‡]\n\n\
         North University, Oslo, Norway]\n#place(bottom, float: true)[#text(8pt)[\\*Equal contribution. †Corresponding author. ‡Now at South College.]]\n\
         *Abstract.* We show something short here.\n\n= One\nText.");
    let of = |f: fn(&byetex_export::ir::Author) -> bool| -> Vec<bool> {
        p.front.authors.iter().map(f).collect()
    };
    assert_eq!(of(|a| a.equal_contribution), [true, true, false]);
    assert_eq!(
        p.front.authors[2].note.as_deref().map(words).as_deref(),
        Some("Now at South College.")
    );
    assert_eq!(of(|a| a.corresponding), [true, false, false]);
}

#[test]
fn a_doi_without_a_place_is_told() {
    let p = one(
        "#text(17pt)[*A Fine Title*]\n\nAnn Bee\n\n*Abstract.* We show something short here.\n\n\
         DOI: 10.5555/toast.2026.8\n\n= One\nText.",
    );
    let tex = byetex_export::write::write(&p, find("ieee").unwrap());
    assert!(
        format!("{tex:?}").contains("original title page: DOI: 10.5555/toast.2026.8"),
        "{tex:?}"
    );
}

#[test]
fn addresses_in_a_numbered_list() {
    let p = one("#text(17pt)[*A Fine Title*]\n\nAnn Bee#super[1], Cid Dee#super[2,\\*]\n\n\
         #enum(numbering: n => super[#n], [North University, Oslo, Norway], [South College, Lyon, France])\n\
         #super[\\*]Corresponding author. E-mail: cid\\@south.org\n\n\
         *We show something short here, and it is quite true for all of us, as nobody doubts any more in these days.*\n\n\
         #text(8pt)[toast | butter | falling bread]\n\n= One\nText.");
    assert_eq!(homes(&p, 0), ["North University, Oslo, Norway"]);
    assert_eq!(homes(&p, 1), ["South College, Lyon, France"]);
    assert_eq!(p.front.authors[1].email.as_deref(), Some("cid@south.org"));
    assert!(said(&p.front.abstract_).starts_with("We show something"));
    assert_eq!(keywords(&p.front), ["toast", "butter", "falling bread"]);
}

#[test]
fn title_and_subtitle_as_headings() {
    let p = one("#set heading(numbering: \"1.\")\n#heading(level: 1, numbering: none)[A Very Fine Title]\n\
         #heading(level: 3, numbering: none)[In Two Parts]\nWritten by *Ann Bee* and *Cid Dee* #h(1fr) Oslo, 2 October 2025\n\n\
         #heading(level: 2, numbering: none)[Abstract]\nWe show something short here.\n= The toast\nText.\n= The butter\nText.");
    assert_eq!(words(&p.front.title), "A Very Fine Title");
    assert_eq!(words(&p.front.subtitle), "In Two Parts");
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(said(&p.front.abstract_), "We show something short here.\n");
}

#[test]
fn a_chinese_title_page() {
    let p = one("#align(center)[#text(18pt)[*城市屋顶蜜蜂的飞行距离*]\n\n王小明#super[1]，李娜#super[2,\\*]\n\n\
         （1. 江城大学 生命科学学院，江城 430000；2. 南湖农业研究所，南湖 310000）]\n\n*摘　要：*本文跟踪了三百只蜜蜂。\n\n\
         *关键词：*蜜蜂；城市\n\n收稿日期：2025-03-02；基金项目：江城市科学基金；\\*通信作者：李娜，E-mail: lina\\@nanhu.org\n= 引言\n蜜蜂。");
    assert_eq!(names(&p.front), ["王小明", "李娜"]);
    assert_eq!(p.front.authors[1].email.as_deref(), Some("lina@nanhu.org"));
    assert_eq!(said(&p.front.abstract_), "本文跟踪了三百只蜜蜂。\n");
    assert_eq!(p.front.affiliations.len(), 2);
    assert_eq!(p.front.history.len(), 1, "{:?}", p.front.history);
}

#[test]
fn a_paper_without_sections() {
    let p = one("#text(17pt)[*A Fine Title*]\n\nAnn Bee and Cid Dee\n\n\
         *Toast falls in kitchens and in offices. Here we show that it falls on the buttered side. Nobody at our institute knows why it does so.*\n\n\
         Toast is thin. This text begins without a heading, as is usual in this journal. It goes on for some lines so that it looks like a text.\n\n\
         *Results*\n\nThe butter matters.");
    assert!(
        said(&p.front.abstract_).starts_with("Toast falls"),
        "{:?}",
        p.front
    );
    assert!(said(&p.body).starts_with("Toast is thin."));
    assert!(
        said(&p.body).ends_with("Results\nThe butter matters.\n"),
        "{}",
        said(&p.body)
    );
}

#[test]
fn a_letter_to_the_editor() {
    let p = one("#text(15pt)[*Letter to the Editor: Toast Falls on Mondays*]\n\nDear Editor,\n\n\
         We read the article by Knot and Bow with interest. In our clinic we counted 300 slices of toast.\n\n\
         Sincerely,\n\nAnn Bee \\\nNorth University, Oslo, Norway \\\nann\\@north.org");
    assert_eq!(names(&p.front), ["Ann Bee"]);
    assert_eq!(homes(&p, 0), ["North University, Oslo, Norway"]);
    assert!(
        said(&p.body).starts_with("Dear Editor,\nWe read the article"),
        "{}",
        said(&p.body)
    );
}

#[test]
fn headings_typed_into_the_text() {
    let p = one("#align(center)[*ON FINE TOAST*\n\n#smallcaps[A. Bee] AND #smallcaps[C. Dee]\n\n_Communicated by E. Fox_]\n\n\
         #text(9pt)[#smallcaps[Abstract]. We show something short here.]\n\n\
         *1. Introduction.* Let $C$ be a slice. We say that $C$ is _fine_ if it falls.\n\n*2. The proof.* Suppose not.\n\n#v(1cm)\n\
         #smallcaps[North University, Oslo, Norway]\\\n_Email address_: `bee@north.org`\n\n\
         #smallcaps[South College, Lyon, France]\\\n_Email address_: `dee@south.org`");
    assert_eq!(names(&p.front), ["A. Bee", "C. Dee"]);
    assert_eq!(homes(&p, 0), ["North University, Oslo, Norway"]);
    assert_eq!(homes(&p, 1), ["South College, Lyon, France"]);
    assert!(
        said(&p.body).starts_with("1. Introduction."),
        "{}",
        said(&p.body)
    );
    assert_eq!(p.front.asides, ["Communicated by E. Fox"]);
}

#[test]
fn a_manuscript_in_one_size() {
    let p = one("#align(right)[Running head: TOAST]\n#align(center)[*Fallen Toast and Exam Results in Secondary School*\n\n\
         Ann J. Bee¹ and Cid O. Dee²\n\n¹ Department of Toast, North University\n\n² South College, University of Lyon]\n\n\
         #align(center)[*Author Note*]\nCorrespondence concerning this article should be addressed to Ann J. Bee, Department of Toast, North University. Email: bee\\@north.org\n\
         #pagebreak()\n#align(center)[*Abstract*]\nWe show something short here.\n#pagebreak()\n\
         #align(center)[*Fallen Toast and Exam Results in Secondary School*]\nToast has fallen for years.\n\n#align(center)[*Method*]\nWe collected toast.");
    assert_eq!(
        words(&p.front.title),
        "Fallen Toast and Exam Results in Secondary School"
    );
    assert_eq!(names(&p.front), ["Ann J. Bee", "Cid O. Dee"]);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("bee@north.org"));
    assert_eq!(said(&p.front.abstract_), "We show something short here.\n");
}

#[test]
fn people_in_columns_and_what_they_are_called() {
    let p = one("#align(center)[#text(17pt)[A Fine Title]\n\n#table(columns: 2, stroke: none,\n\
         [Ann Bee], [Cid Dee (he/him)], [TU Split], [Univ. of Tartu], [Croatia], [Estonia], [`ann@tus.org`], [`cid@ut.org`])]\n\n\
         *Abstract.* We show something short here.\n\n= One\nText.");
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(homes(&p, 0), ["TU Split, Croatia"]);
    assert_eq!(homes(&p, 1), ["Univ. of Tartu, Estonia"]);
    assert_eq!(p.front.authors[1].email.as_deref(), Some("cid@ut.org"));
}

#[test]
fn two_names_above_the_title() {
    let p = one(
        "Ann Bee#footnote[North University, Oslo] \\\nCid Dee#footnote[South College, Lyon]\n\n\
         #text(15pt)[*FINE TOAST*]\n\n*Abstract:* We show something short here.\n\n= One\nText.",
    );
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(words(&p.front.title), "FINE TOAST");
}

#[test]
fn a_page_with_a_date_behind_the_name() {
    let p = one("#text(20pt)[*A Fine Title*]\n\n*DRAFT v0.3* — not for circulation\n\nAnn Bee, 12 Jan 2026\n\n\
         We show something short here. It is about toast, and toast falls on its buttered side.\n\n= One\nText.");
    assert_eq!(words(&p.front.title), "A Fine Title");
    assert_eq!(names(&p.front), ["Ann Bee"]);
    assert_eq!(homes(&p, 0), [""; 0]);
    assert!(p.front.asides.iter().any(|a| a.contains("DRAFT")));
}

#[test]
fn words_by_one_and_data_by_another() {
    let p = one("#text(28pt)[Fog.]\n#text(14pt)[What keepers wrote down]\n\nWords by Ann Bee\\\nData by Cid Dee and Lena Voss\n\n\
         = One\nText.");
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee", "Lena Voss"]);
}

#[test]
fn a_note_ends_with_whose_address_it_is() {
    let p = one("#align(center)[#text(16pt)[*A Fine Title*]\n\nAnn Bee#footnote[Corresponding author. E-mail address: ann\\@north.org (A. Bee).], Cid Dee]\n\n\
         *Abstract.* We show something short here.\n\n= One\nText.");
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@north.org"));
    assert!(p.front.authors[0].corresponding);
    assert!(p.front.authors[0].note.is_none());
}

#[test]
fn labels_in_front_of_everything() {
    let p = one("#set text(lang: \"de\")\n#text(20pt)[Wie laut ist es?]\n\n\
         *Verfasserinnen:* Dr. Ulrike Bee, Prof. Dr. Maren Dee\\\n*Einrichtung:* Hochschule Seeburg, Fachbereich Bauphysik\\\n\
         *Kontakt:* bee\\@hs.org\n\n*Kurzfassung.* Es ist laut.\n\n= Eins\nText.");
    assert_eq!(p.front.authors.len(), 2);
    assert_eq!(homes(&p, 1), ["Hochschule Seeburg, Fachbereich Bauphysik"]);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("bee@hs.org"));
}

#[test]
fn two_summaries_side_by_side() {
    let p = one("#align(center)[#text(16pt)[*A Fine Title*]\n\nAnn Bee]\n\n#table(columns: 2, stroke: none,\n\
         [*Resumen* \\ Algo corto. \\ *Palabras clave:* pan, té], [*Abstract* \\ Something short. \\ *Keywords:* toast, tea])\n\n= One\nText.");
    assert!(
        said(&p.front.abstract_).starts_with("Algo corto."),
        "{}",
        said(&p.front.abstract_)
    );
    assert_eq!(p.front.keywords.len(), 2);
}

#[test]
fn initials_can_only_be_people() {
    let p = one("#align(center)[*A. V. Krylova, P. S. Dorokhov*\n\n*CREAK DOORS AND WET AIR*\n\n_Northern Technical University_]\n\n\
         _Abstract._ Doors creak in winter.\n\n= One\nText.");
    assert_eq!(names(&p.front), ["A. V. Krylova", "P. S. Dorokhov"]);
    assert_eq!(words(&p.front.title), "CREAK DOORS AND WET AIR");
}

#[test]
fn symbols_from_maths_as_marks() {
    let p = one("#align(center)[#text(16pt)[*A Fine Title*]\n\n*Ann Bee*#super[$dagger$] #h(1cm) *Cid Dee*#super[$diamond$]\\\n\
         #super[$dagger$]North Labs #h(5mm) #super[$diamond$]South University]\n\n*Abstract.* Short.\n\n= One\nText.");
    assert_eq!(homes(&p, 0), ["North Labs"]);
    assert_eq!(homes(&p, 1), ["South University"]);
}

#[test]
fn a_report_under_the_name_of_its_house() {
    let p = one("#align(center)[UNIVERSITY OF NORTH HARBOUR\\\nDepartment of Economics\\\nWorking Paper Series\n\n\
         *THE PRICE OF WAITING*\n\nAnn Bee\\\nCid Dee\n\nJuly 2026\n\nAbstract]\n\nPatients pay with time.\n\n= One\nText.");
    assert_eq!(words(&p.front.title), "THE PRICE OF WAITING");
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
}

#[test]
fn marks_in_brackets_and_with_colons() {
    let p = one("#align(center)[#text(16pt)[*A Fine Title*]\n\n*Ann Bee*#super[(1)], *Cid Dee*#super[(2)]\n\n\
         (1) North University, Oslo\\\n(2) South College, Lyon]\n\n*Abstract.* Short.\n\n= One\nText.");
    assert_eq!(homes(&p, 0), ["North University, Oslo"]);
    assert_eq!(homes(&p, 1), ["South College, Lyon"]);
    let p = one(
        "#text(16pt)[*A Fine Title*]\n\n*Ann Bee* #super[1] \\@annbee, *Cid Dee* #super[2]\n\n\
         1: North University, 2: South College\n\n*Abstract.* Short.\n\n= One\nText.",
    );
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(homes(&p, 0), ["North University"]);
    assert_eq!(homes(&p, 1), ["South College"]);
}

#[test]
fn whose_address_it_is_in_brackets() {
    let p = one("#text(8pt)[_Article_] #text(18pt)[*Moss on Roofs in Two Countries*]\n\n*Ann Bee #super[1,\\*], Cid Dee #super[1]*\n\n\
         #super[1] North University, Oslo, Norway; ann\\@north.org (A.B.); cid\\@north.org (C.D.)\\\n\\* Correspondence: ann\\@north.org\n\n\
         *Abstract:* Short.\n\n= One\nText.");
    assert_eq!(words(&p.front.title), "Moss on Roofs in Two Countries");
    assert_eq!(homes(&p, 1), ["North University, Oslo, Norway"]);
    assert_eq!(p.front.authors[1].email.as_deref(), Some("cid@north.org"));
}

#[test]
fn a_name_and_a_place_on_every_line() {
    let p = one("#text(20pt)[*How High Do Kites Fly?*]\n\nMILENA BEE, Slovak Kite University, Slovakia\\\n\
         ROBERTO DE LA CRUZ, Universidad del Viento, Mexico\\\nA. J. PEMBERTON, Kite and String Ltd., United Kingdom\n\n\
         *Abstract.* Short.\n\n= One\nText.");
    assert_eq!(
        names(&p.front),
        ["MILENA BEE", "ROBERTO DE LA CRUZ", "A. J. PEMBERTON"]
    );
    assert_eq!(homes(&p, 2), ["Kite and String Ltd., United Kingdom"]);
}

#[test]
fn keywords_in_a_note_on_the_first_page() {
    let p = one("#align(center)[#text(16pt)[*A Fine Title*]\n\nAnn Bee]\n\n*Abstract.* Short.\n\n\
         #footnote(numbering: _ => [])[2020 _Mathematics Subject Classification_. 78A10. _Key words and phrases_. Snow, light.]\n\n= One\nText.");
    assert_eq!(p.front.keywords.len(), 2);
    assert!(p.front.thanks.is_empty(), "{:?}", p.front.thanks);
}

#[test]
fn a_turkish_title_page() {
    let p = one("#set text(lang: \"tr\")\nAkdeniz Balık Dergisi\n\nAraştırma Makalesi\n\n\
         #align(center)[#text(14pt)[*Balıkçı Teknelerinin Renkleri*]\n\nElif Karagöz, Mehmet Çınar]\n\n\
         *Öz:* Balıkçı tekneleri mavidir.\n\n*Anahtar Kelimeler:* tekne, renk\n\n= Giriş\nDeniz.");
    assert_eq!(names(&p.front), ["Elif Karagöz", "Mehmet Çınar"]);
    assert_eq!(said(&p.front.abstract_), "Balıkçı tekneleri mavidir.\n");
}

#[test]
fn authors_and_addresses_beside_the_title() {
    let p = one("#grid(columns: (4.5cm, 1fr), gutter: 6mm, [#text(8pt)[*Authors*\\ Ann Bee#super[1]\\ Cid Dee#super[2]\\\n#v(2mm)\n\
         *Affiliations*\\ #super[1] North University, Leeds, UK\\ #super[2] South Museum, Lyon, France\\\n#v(2mm)\n\
         *Corresponding author*\\ Cid Dee\\ cid\\@south.org]],\n[#text(19pt)[*Why Shirts Button on Different Sides*]\n\n*Abstract*\\ Something short is shown here.])\n\n= One\nText.");
    assert_eq!(
        words(&p.front.title),
        "Why Shirts Button on Different Sides"
    );
    assert_eq!(homes(&p, 0), ["North University, Leeds, UK"]);
    assert_eq!(homes(&p, 1), ["South Museum, Lyon, France"]);
    assert!(p.front.authors[1].corresponding);
}

#[test]
fn the_small_print_of_a_proceedings_paper() {
    let p = one("#align(center)[#text(16pt)[*A Fine Title*]\n\nAnn Bee]\n\n*Abstract---*Something short.\n\n= One\nText.\n\
         #place(bottom)[#text(7pt)[Permission to make digital or hard copies of all or part of this work is granted without fee.]]");
    // The converter says so in a note.
    let front = &p.front;
    let shown = format!("{:?}{:?}{:?}", p.body, front.abstract_, front.unplaced);
    assert!(!shown.contains("Permission"));
    assert!(tex_of(&p, "ieee").contains("page: Permission to make"));
    assert!(!tex_of(&p, "acm").contains("Permission to make"));
}

#[test]
fn notes_by_initials_under_a_bold_summary() {
    let p = one("#text(20pt)[*People smile less at self-checkout*]\n\n*Ann Bee#super[a,1] and Cid Dee#super[b,1,2]*\n\n\
         #text(8pt)[#super[a]Department of Psychology, Harbour University; and #super[b]Institute for Retail, Brno]\n\n\
         *Shoppers smile at cashiers. We filmed 1,900 shoppers in eight shops. At self-checkout they smiled a quarter as often as elsewhere.*\n\n\
         #text(7pt)[#super[1]A.B. and C.D. contributed equally to this work.\\ #super[2]To whom correspondence may be addressed. Email: cid\\@inst.org.]\n\n\
         Shops are changing.\n\n= Results\nText.");
    assert_eq!(
        homes(&p, 0),
        ["Department of Psychology, Harbour University"]
    );
    assert!(p.front.authors[0].equal_contribution && p.front.authors[1].equal_contribution);
    assert_eq!(p.front.authors[1].email.as_deref(), Some("cid@inst.org"));
    assert!(
        format!("{:?}", p.body).contains("Shops are changing"),
        "{:?}",
        p.front.asides
    );
}

#[test]
fn what_nobody_owns_is_told() {
    let p = one("#align(center)[#text(16pt)[*A Fine Title*]\n\nAnn Bee#super[1], Cid Dee#super[2]\n\n\
         #super[1] North University, Oslo\\ #super[2] South College, Lyon]\n\nQuux Institute of Blargh, Frobtown and more\n\n\
         #super[\\*] Correspondence: ann\\@north.org; Tel.: +1-555-0100\n\n*Abstract.* Short.\n\n= One\nText.");
    assert!(
        p.front.asides.iter().any(|a| a.contains("Quux")),
        "{:?}",
        p.front.asides
    );
    assert!(
        p.front.asides.iter().any(|a| a.contains("555-0100")),
        "{:?}",
        p.front.asides
    );
    assert!(!p.front.asides.iter().any(|a| a.contains("Ann Bee")));
}

#[test]
fn a_town_below_the_house_in_a_stack() {
    let person = |name: &str, house: &str, town: &str, mail: &str| {
        format!("stack(dir: ttb, spacing: 0.6em, [{name}], text(9pt)[{house}], text(9pt)[{town}], text(9pt, raw(\"{mail}\")))")
    };
    let p = one(&format!(
        "#align(center)[#text(16pt)[*A Fine Title*]\n\n#stack(dir: ltr, spacing: 2em, {}, {})\n\n#text(9pt)[\\* Corresponding author]]\n\n*Abstract.* Short.\n\n= One\nText.",
        person("Ann Bee#super[\\*]", "Institute of Cold", "Inverness, Scotland", "ann@ics.org"),
        person("Cid Dee", "Lapland College", "Rovaniemi, Finland", "cid@ltc.org"),
    ));
    assert_eq!(homes(&p, 0), ["Institute of Cold, Inverness, Scotland"]);
    assert_eq!(homes(&p, 1), ["Lapland College, Rovaniemi, Finland"]);
    assert!(p.front.authors[0].corresponding && !p.front.authors[1].corresponding);
}

const BELOW: &str = "\n\n*Abstract.* We looked at thirty bridges and found that most of them were red.\n\n= One\nText.";

#[test]
fn ids_in_brackets_behind_names() {
    let p = one(&format!(
        "#align(center)[#text(14pt)[*A Fine Title*]\n\nAnn Bee#super[1]#super[\\[0000-0000-2145-9930\\]], Cid Dee#super[1,2]#super[\\[0000-0000-7781-0042\\]], and \\\n Eva Fox#super[2]#super[\\[0000-0000-3310-556X\\]]\n\n#super[1] North University, Oslo\\ #super[2] South College, Lyon]{BELOW}"
    ));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee", "Eva Fox"]);
    assert_eq!(
        p.front.authors[2].orcid.as_deref(),
        Some("0000-0000-3310-556X")
    );
    assert_eq!(homes(&p, 1).len(), 2);
}

#[test]
fn the_title_is_larger_than_the_name_of_the_journal() {
    let p = one(&format!(
        "#grid(columns: (1fr, auto), text(12pt)[limits in Soil Science], text(7pt)[DOI 10.5555/x.2026.1])\n\n#text(20pt)[*Worms avoid loud ground*]\n\nAnn Bee#super[1], Cid Dee#super[1]\n\n#super[1] North University, Oslo{BELOW}"
    ));
    assert_eq!(words(&p.front.title), "Worms avoid loud ground");
    assert!(p.front.asides.iter().any(|a| a.contains("Soil Science")));
}

#[test]
fn the_running_head_is_not_the_title() {
    let p = one(&format!(
        "#set page(header: align(center, text(8pt)[*Bandits for Bus Drivers: Learning Routes*]))\n#place(top, scope: \"parent\", float: true, align(center)[#text(14pt)[*Bandits for Bus Drivers: \\ Learning Routes*]\n\n*Ann Bee*#super[1] #h(1.5em) *Cid Dee*#super[2]\n\n#super[1] North University, Oslo\\ #super[2] South College, Lyon]){BELOW}"
    ));
    assert_eq!(
        words(&p.front.title),
        "Bandits for Bus Drivers: Learning Routes"
    );
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
}

#[test]
fn addresses_joined_by_bars() {
    let p = one(&format!(
        "#align(center)[#text(16pt)[*Bread*]\n\nAnn Bee · Cid Dee\n\nNorth College, Oslo\n\n#text(7pt)[ann.bee | c.dee \\@ north.example.org]]{BELOW}"
    ));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(
        p.front.authors[0].email.as_deref(),
        Some("ann.bee@north.example.org")
    );
    assert_eq!(
        p.front.authors[1].email.as_deref(),
        Some("c.dee@north.example.org")
    );
}

#[test]
fn a_street_is_nobody() {
    let p = one(&format!(
        "#text(16pt)[*A Fine Title*]\n\n*Dr Ann Bee* \\ North College \\ Oslo \\ E-mail: ann\\@north.org\n\nMs Cid Dee \\ Violins Ltd \\ Unit 3, The Old Brewery \\ Kisumu Road \\ Port Callum PC1 1AA \\ Scotland \\ E-mail: shop\\@violins.org{BELOW}"
    ));
    assert_eq!(p.front.authors.len(), 2, "{:?}", names(&p.front));
    assert!(homes(&p, 1)[0].contains("Kisumu Road"));
    assert_eq!(
        p.front.authors[1].email.as_deref(),
        Some("shop@violins.org")
    );
}

#[test]
fn a_sentence_about_the_author() {
    let p = one(&format!(
        "#text(24pt)[*Moss Is Not a Problem*]\n\n#text(11pt)[*Ann Bee*] \\ #text(8pt)[is a botanist at the Nordic Wetland Trust and gardens badly.]{BELOW}"
    ));
    assert_eq!(homes(&p, 0), ["Nordic Wetland Trust"]);
    assert!(p.front.authors[0]
        .note
        .as_ref()
        .is_some_and(|n| words(n).contains("gardens badly")));
}

#[test]
fn two_scripts_for_one_person() {
    let p = one(&format!(
        "#text(20pt)[Honey and Thyme]\n#line(length: 40%)\n#stack(dir: ttb, spacing: 9pt, [Σπύρος Αγγελινάρας / _Spyros Angelinaras_ #super[α]], [Ann Bee #super[β]])\n\n#text(9pt)[#super[α] University of the Sea Islands, Nisaki \\ #super[β] North College, Oslo]{BELOW}"
    ));
    assert_eq!(
        names(&p.front),
        ["Σπύρος Αγγελινάρας (Spyros Angelinaras)", "Ann Bee"]
    );
    assert_eq!(homes(&p, 1), ["North College, Oslo"]);
}

#[test]
fn a_table_of_versions_is_no_part_of_the_text() {
    let p = one(&format!(
        "#text(17pt)[*A Report on Grass*]\n\nAnn Bee, North College, Oslo\n\n#table(columns: 2, [v1 2025-03-02], [first version], [v2 2025-10-19], [more data]){BELOW}"
    ));
    assert!(
        p.front.asides.iter().any(|a| a.contains("2025-10-19")),
        "{:?}",
        p.front.asides
    );
    assert!(!p
        .body
        .iter()
        .any(|b| matches!(b, byetex_export::ir::Block::Table(_))));
}

#[test]
fn addresses_in_a_table_of_marks() {
    let p = one(&format!(
        "#text(18pt)[*Why kettles whistle*]\n\n*Ann Bee* #super[1,†] , *Cid Dee* #super[2,†] and *Eva Fox* #super[2,\\*]\n\n#table(columns: 2, stroke: none, [#super[1]], [Acoustics Laboratory, North University, Oslo], [#super[2]], [South College, Lyon], [#super[\\*]], [Correspondence: eva\\@south.org], [#super[†]], [These authors contributed equally to this work.]){BELOW}"
    ));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee", "Eva Fox"]);
    assert_eq!(homes(&p, 2), ["South College, Lyon"]);
    assert!(p.front.authors[2].corresponding && p.front.authors[0].equal_contribution);
    assert_eq!(p.front.authors[2].email.as_deref(), Some("eva@south.org"));
}

#[test]
fn addresses_in_the_margin_before_the_names() {
    let p = one(&format!(
        "#set page(margin: (left: 6.5cm, right: 1.5cm, y: 2cm))\n#place(left, dx: -5.5cm, block(width: 4.8cm, text(7.5pt)[*Cite this:* \\ _Soft Things_, 2025, *3*, 12\n\n#super[a] Department of Foams, North University, UK. \\ #super[b] School of Bubbles, Cape Vincent, Canada.]))\n#text(16pt)[*The head on a beer*]\n\nAnn Bee,#super[a] and Cid Dee#super[a,b]{BELOW}"
    ));
    assert_eq!(homes(&p, 0), ["Department of Foams, North University, UK"]);
    assert_eq!(homes(&p, 1).len(), 2);
    assert!(p
        .front
        .asides
        .iter()
        .any(|a| a.contains("Soft Things") && a.contains("12")));
}

#[test]
fn a_name_an_address_and_a_place_on_each_line() {
    let p = one(&format!(
        "#text(20pt)[*Sleeping cats*]\n\nAnn Bee (`ann@feline.org`), _Feline Institute, Beirut_ \\\nCid Dee (`cid@okl.org`), _Independent researcher, Malmö_{BELOW}"
    ));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(homes(&p, 1), ["Independent researcher, Malmö"]);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@feline.org"));
}

#[test]
fn places_by_family_name() {
    let p = one(&format!(
        "#text(20pt)[*Shadows*]\n\nDr. Ann Bee, Prof. Lotte van der Dee, PhD\n\n#text(8pt)[Bee: Faculty of Optics, Enugu University, Nigeria. van der Dee: Cycling Lab, Water University, The Netherlands.]{BELOW}"
    ));
    assert_eq!(
        homes(&p, 0),
        ["Faculty of Optics, Enugu University, Nigeria"]
    );
    assert_eq!(
        homes(&p, 1),
        ["Cycling Lab, Water University, The Netherlands"]
    );
}

#[test]
fn towns_in_brackets() {
    let p = one("#align(center, text(16pt)[*Pigeons in a square*])\n#align(center)[_By_ Ann Bee (São Miguel), Cid Dee (Aarfluss) _and_ T. K. Raman (Madurai)]\n\n= One\nText.");
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee", "T. K. Raman"]);
    assert_eq!(homes(&p, 0), ["São Miguel"]);
}

#[test]
fn several_people_below_the_word_authors() {
    let p = one("#grid(columns: (2fr, 1fr), [#text(24pt)[*Lost Gloves*]\n\nGloves are lost one at a time. This paper asks what the owner should do with the other one, and shows that a market for single gloves cannot exist.], [#set text(8pt)\n*Authors* \\ Ann Bee \\ _Glove Institute, Oslo_ \\ Cid Dee-Fox \\ _University of Lyon_\n\n*Series* \\ Discussion Paper 2026-04])\n\n= One\nText.");
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee-Fox"]);
    assert_eq!(homes(&p, 0), ["Glove Institute, Oslo"]);
    assert_eq!(homes(&p, 1), ["University of Lyon"]);
    assert!(p
        .front
        .asides
        .iter()
        .any(|a| a.contains("Discussion Paper")));
}

#[test]
fn a_table_of_people_with_its_head() {
    let p = one(&format!(
        "#text(9pt)[SHORT PAPER · Open Access]\n\n#text(20pt)[*Phantom Jams*]\n#table(columns: 4, [*Name*], [*Affiliation*], [*E-mail*], [*Role*], [Ann Bee], [Crowd Lab, Oslo], [ann\\@crowd.org], [Lead], [Cid Dee], [Dept. of Physics, South College], [cid\\@south.org], [Theory]){BELOW}"
    ));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(homes(&p, 1), ["Dept. of Physics, South College"]);
    assert!(p.front.authors[1]
        .note
        .as_ref()
        .is_some_and(|n| words(n).contains("Theory")));
}

#[test]
fn short_names_in_a_note_are_the_same_people() {
    let p = one(&format!(
        "#text(17pt)[*Dogs*]\n\nAnneliese Bee · Kwabena Ofori-Dee{BELOW}\n#place(bottom, float: true)[#text(7.5pt)[✉ A. Bee \\ bee\\@dogs.org \\ K. Ofori-Dee \\ k.ofori\\@west.org]]"
    ));
    assert_eq!(names(&p.front), ["Anneliese Bee", "Kwabena Ofori-Dee"]);
}

#[test]
fn an_english_title_without_a_telling_word() {
    let p = one("#text(18pt)[Cisza w pociągach]\n\n#text(12pt)[Silence in Suburban Trains]\n\nAnn Bee, North College, Oslo\n\n*Streszczenie:* W pociągach pasażerowie rzadko rozmawiają, a artykuł opisuje, jak cisza powstaje.\n\n*Abstract:* Passengers of suburban trains seldom talk. The article describes how the silence comes about.\n\n= Wstęp\nTekst.");
    assert!(p.front.subtitle.is_empty(), "{:?}", p.front.subtitle);
    assert!(said(&p.front.abstract_).contains("Silence in Suburban Trains"));
}

#[test]
fn a_citation_in_a_line_that_becomes_a_comment() {
    let p = paper(&[
        ("paper.typ", "#align(center)[#text(16pt)[*A Fine Title*]\n\nAnn Bee]\n\n#text(8pt)[Preprint. A shorter version has appeared as @bee2020.]\n\n*Abstract.* We looked at thirty bridges.\n\n= One\nText.\n#bibliography(\"r.bib\")"),
        ("r.bib", "@article{bee2020, title={Short}, author={Bee, Ann}, journal={J}, year={2020}}"),
    ]);
    assert!(
        p.front.asides.iter().any(|a| a.contains("[bee2020]")),
        "{:?}",
        p.front.asides
    );
}

#[test]
fn several_notes_of_one_author_at_elsevier() {
    let mut p = one(&format!(
        "#align(center)[#text(16pt)[*A Fine Title*]\n\nAnn Bee#footnote[Deceased.]#footnote[Now at the Old Museum, Oslo.], Cid Dee\n\nNorth College, Oslo]{BELOW}"
    ));
    p.front.authors[0].orcid = Some("0000-0000-2145-9930".into());
    let tex = byetex_export::write::write(&p, find("elsevier").unwrap()).tex;
    // The class keeps only the last of several.
    assert!(tex.contains("\\fnref{fn1,fn2}"), "{tex}");
}

#[test]
fn submitted_to_a_journal_is_no_date() {
    let p = one(&format!(
        "#text(18pt)[*Firms and Fog*]\n\nMs Ann Bee, Cid Dee\n\nNorth College, Oslo\n\nSubmitted to Journal of Fog 11 August 2026{BELOW}"
    ));
    assert!(p.front.history.is_empty(), "{:?}", p.front.history);
    assert!(
        p.front.asides.iter().any(|a| a.contains("Journal of Fog")),
        "{:?}",
        p.front
    );
    let tex = byetex_export::write::write(&p, find("ieee").unwrap()).tex;
    assert!(!tex.contains("M. A. Bee"), "{tex}");
}

#[test]
fn dates_and_marks_as_russian_journals_have_them() {
    let p = one("#align(center)[*СНЕГ НА КРЫШАХ ТРАМВАЕВ*\n\n*© 2026 г. А. П. Лебяжьева#super[1], И. С. Громов#super[2]*\n\n_#super[1]Институт метеорологии, Верхнеозёрск, Россия_ \\\n_#super[2]Верхнеозёрский трамвайный парк, Верхнеозёрск, Россия_\n\nПоступила в редакцию 12.01.2026 г. \\ После доработки 03.03.2026 г. \\ Принята к публикации 15.03.2026 г.]\n\n*Аннотация.* Измерена скорость таяния снега на крышах 40 трамваев.\n\n= Введение\nСнег падает.");
    assert_eq!(names(&p.front), ["А. П. Лебяжьева", "И. С. Громов"]);
    assert_eq!(
        homes(&p, 0),
        ["Институт метеорологии, Верхнеозёрск, Россия"]
    );
    assert_eq!(
        homes(&p, 1),
        ["Верхнеозёрский трамвайный парк, Верхнеозёрск, Россия"]
    );
    assert_eq!(p.front.history.len(), 3, "{:?}", p.front.history);
}

#[test]
fn sections_that_run_into_their_text_are_the_paper() {
    let p = one("#align(center)[#text(16pt)[*Folding Umbrellas*]\n\nby\n\n#smallcaps[Ingeborg Bee] (Graz) and #smallcaps[Rashid Dee] (Kuwait City)]\n\n*Summary.* An umbrella with ribs can be folded in two ways, and the bound is sharp.\n\n*1. Introduction.* Umbrellas have ribs.\n\n*2. Proof.* By induction.\n\nIngeborg Bee \\\nInstitut für Geometrie, Technische Hochschule Graz, 8010 Graz, Austria \\\nbee\\@geo.org\n\nRashid Dee \\\nDepartment of Mathematics, Gulf College, Kuwait City, Kuwait \\\nrashid\\@gulf.org");
    assert_eq!(names(&p.front), ["Ingeborg Bee", "Rashid Dee"]);
    assert!(
        homes(&p, 1).iter().any(|a| a.contains("Gulf College")),
        "{:?}",
        p.front
    );
    assert_eq!(p.front.authors[0].email.as_deref(), Some("bee@geo.org"));
    let body: String = p.body.iter().map(|b| format!("{b:?}")).collect();
    assert!(
        body.contains("Umbrellas have ribs") && body.contains("By induction"),
        "{body}"
    );
}

#[test]
fn what_follows_the_contact_in_a_column() {
    let p = one(&format!(
        "#place(left, dx: -2cm)[#block(width: 3cm)[#text(7pt)[*\\*Correspondence:* \\ Ann Bee \\ ann\\@x.org \\ \\ *Received:* 2 May 2026 \\ \\ *Citation:* \\ Bee A and Dee C (2026) Blue buses. Front. Bus. 3:77.]]]\n#text(20pt)[*Blue buses*]\n\n*Ann Bee#super[1]\\* and Cid Dee#super[1]*\n\n#text(8pt)[#super[1] Department of Zoology, North College, Oslo, Norway]{BELOW}"
    ));
    assert!(p.front.authors[0].corresponding && !p.front.authors[1].corresponding);
    assert_eq!(p.front.history.len(), 1);
}

#[test]
fn a_heading_in_the_middle_is_the_title() {
    for page in [
        "#align(center)[\n= Slow Snails in Wet Gardens\n\nAnn Bee¹\\*, Cid Dee²\n\n¹North College, Oslo, Norway \\\n²South College, Lima, Peru\n\n\\*ann.bee\\@x.org\n]\n\n== Abstract\nSnails are slow, and in wet gardens they are slower.",
        "#heading(level: 1)[Slow Snails in Wet Gardens]\n(Version of 2 May 2026)\n\nAnn Bee, North College (Norway) \\\nCid Dee, South College (Peru)\n\n#quote(block: true)[Snails are slow, and in wet gardens they are slower. We measured the speed of forty snails.]",
    ] {
        let p = one(&format!(
            "{page}\n\n= Introduction\nSnails have a house.\n\n= Methods\nWe waited.\n\n= Results\nThey came."
        ));
        let f = &p.front;
        assert_eq!(words(&f.title), "Slow Snails in Wet Gardens");
        assert_eq!(names(f), ["Ann Bee", "Cid Dee"]);
        assert!(homes(&p, 1)[0].contains("South College"), "{f:?}");
        assert!(!words(&f.date).contains('('), "{:?}", f.date);
    }
}

#[test]
fn the_family_name_first_is_turned() {
    for (line, want) in [
        (
            "Bee-Moor, Ann; Dee, Cid; Fay, Eve",
            vec!["Ann Bee-Moor", "Cid Dee", "Eve Fay"],
        ),
        ("Bee, A., Dee, C. D.", vec!["A. Bee", "C. D. Dee"]),
        ("Ann Bee, Cid Dee", vec!["Ann Bee", "Cid Dee"]),
    ] {
        let p = one(&format!(
            "#text(18pt)[*Slow Snails in Wet Gardens*]\n\n{line}\n\nNorth College, Oslo{BELOW}"
        ));
        assert_eq!(names(&p.front), want);
    }
}

#[test]
fn stars_count() {
    let p = one("#align(center)[#text(15pt)[SLOW SNAILS IN WET GARDENS\\*]\n\n#smallcaps[Ann Bee]\\*\\* and #smallcaps[Cid Dee]\\*\\*\\*]\n\n#place(bottom)[#text(9pt)[\\* Supported by the Garden Foundation, grant 7. \\\n\\*\\* Department of Zoology, North College, Oslo, Norway; ann.bee\\@x.org \\\n\\*\\*\\* South College, Lima, Peru; cid.dee\\@y.org]]\n\n*Abstract:* Snails are slow, and in wet gardens they are slower.\n\n= Introduction\nSnails have a house.");
    let f = &p.front;
    assert_eq!(words(&f.title), "SLOW SNAILS IN WET GARDENS");
    assert_eq!(
        homes(&p, 0),
        ["Department of Zoology, North College, Oslo, Norway"]
    );
    assert_eq!(homes(&p, 1), ["South College, Lima, Peru"]);
    assert_eq!(f.authors[1].email.as_deref(), Some("cid.dee@y.org"));
    assert_eq!(f.thanks.len(), 1, "{:?}", f.thanks);
    assert!(words(&f.thanks[0]).starts_with("Supported by"));
}

#[test]
fn a_manuscript_page_with_a_word_for_everything() {
    let p = one("*Title:* Porridge at school: a randomised trial\n\n*Running head:* Porridge\n\n*Authors:* Ann Bee#super[1], Cid Dee#super[2]\n\n*Affiliations:* \\\n#super[1] North Hospital, Oslo, Norway \\\n#super[2] South College, Lima, Peru\n\n*Corresponding author:* \\\nAnn Bee \\\nP.O. Box 12, Oslo, Norway \\\nE-mail: ann\\@x.org\n\n#pagebreak()\n#align(center)[*Abstract*]\n\n*Objective.* To test porridge.\n\n*Results.* Children like it.\n\n= Introduction\nPorridge is warm.");
    let f = &p.front;
    assert_eq!(words(&f.title), "Porridge at school: a randomised trial");
    assert!(f.authors[0].corresponding);
    assert!(f.asides.iter().any(|a| a.contains("P.O. Box 12")), "{f:?}");
}

#[test]
fn one_argument_for_every_author() {
    let p = with_template(
        "#let author(name, aff, mail) = (name: name, affiliation: aff, email: mail)\n#let paper(title, ..authors, body) = {\n  text(17pt, strong(title))\n  parbreak()\n  for a in authors.pos() [*#a.name* #h(1fr) #emph(a.email) \\ #a.affiliation \\ ]\n  body\n}\n",
        "#import \"template.typ\": *\n#show: b => paper([Slow Snails], author(\"Ann Bee\", \"North College\", \"ann@x.org\"), author(\"Cid Dee\", \"South College\", \"cid@y.org\"), author(\"Eve Fay\", \"Old Museum\", \"eve@z.org\"), b)\n\n= Introduction\nSnails have a house.",
    );
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee", "Eve Fay"]);
    assert_eq!(homes(&p, 2), ["Old Museum"]);
    assert_eq!(p.front.authors[1].email.as_deref(), Some("cid@y.org"));
}

#[test]
fn authors_as_one_piece_of_text_with_marks() {
    let p = with_template(
        &template("title, authors, abstract", "#text(15pt)[#title] \\ #authors *Abstract* #abstract"),
        "#import \"template.typ\": *\n#show: b => paper([Slow Snails], [*Ann Bee*#super[1]#h(1em)*Cid Dee*#super[2]#h(1em)*Eve Fay*#super[1,2] \\ #super[1]School of Zoology, North College \\ #super[2]Institute for Garden Research, Lima \\ ann.bee\\@x.org], [Snails are slow, and we know why.], b)\n\n= Introduction\nSnails have a house.",
    );
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee", "Eve Fay"]);
    assert_eq!(homes(&p, 1), ["Institute for Garden Research, Lima"]);
    assert_eq!(homes(&p, 2).len(), 2);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann.bee@x.org"));
}

#[test]
fn a_contact_among_the_places_is_none() {
    let p = with_template(
        "#let paper(title: [], authors: (), affiliations: (), body) = {\n  text(17pt, title)\n  parbreak()\n  authors.map(a => [#a.name#super(a.at)]).join([, ])\n  parbreak()\n  for a in affiliations [#super(a.id) #a.name \\ ]\n  body\n}\n",
        "#import \"template.typ\": *\n#show: paper.with(title: [Slow Snails], authors: ((name: \"Ann Bee\", at: \"1,*\"), (name: \"Cid Dee\", at: \"2\")), affiliations: ((id: \"1\", name: \"North College\"), (id: \"2\", name: \"South College\"), (id: \"*\", name: \"Corresponding author: ann@x.org\")))\n\n= Introduction\nSnails have a house.",
    );
    assert_eq!(homes(&p, 0), ["North College"]);
    assert_eq!(p.front.affiliations.len(), 2, "{:?}", p.front.affiliations);
    assert!(p.front.authors[0].corresponding && !p.front.authors[1].corresponding);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@x.org"));
}

#[test]
fn the_fuller_address_wins() {
    let p = one("#align(center)[#text(17pt)[Slow Snails]\n\nAnn Bee \\ #text(9pt)[North College]]\n\n#text(9pt)[KEYWORDS snails; gardens; rain]\n\n#text(8pt)[Contact: Department of Zoology, North College, Oslo, Norway • ann\\@x.org]\n\n= Introduction\nSnails have a house.");
    assert_eq!(
        homes(&p, 0),
        ["Department of Zoology, North College, Oslo, Norway"]
    );
    assert_eq!(keywords(&p.front), ["snails", "gardens", "rain"]);
}

#[test]
fn a_post_before_the_place() {
    let p = one(&format!("#text(17pt)[*El caracol lento*]\n\n*Ana Quispe* \\ Profesora asociada. Departamento de Zoología, Universidad del Norte, Lima, Perú \\ ana\\@x.org{BELOW}"));
    assert_eq!(
        homes(&p, 0),
        ["Departamento de Zoología, Universidad del Norte, Lima, Perú"]
    );
    let note = p.front.authors[0].note.as_ref().map(|n| words(n));
    assert_eq!(note.as_deref(), Some("Profesora asociada"));
}

#[test]
fn an_arabic_title_page() {
    let p = one("#set text(lang: \"ar\")\n#align(center)[#text(17pt)[*سرعة الحلزون في الحدائق*]\n\nليلى الحمداني، سامي بوزيان\n\nقسم الأحياء، جامعة الواحة\n\nl.hamdani\\@x.org]\n\n*الملخص*\n\nالحلزون بطيء جدا في الحدائق الرطبة، وقد قسنا سرعته في أربعين حديقة.\n\n*الكلمات المفتاحية:* الحلزون، الحدائق، المطر\n\n= مقدمة\nللحلزون بيت.");
    let f = &p.front;
    assert_eq!(names(f), ["ليلى الحمداني", "سامي بوزيان"]);
    assert_eq!(homes(&p, 0), ["قسم الأحياء، جامعة الواحة"]);
    assert_eq!(f.authors[0].email.as_deref(), Some("l.hamdani@x.org"));
    assert_eq!(keywords(f).len(), 3);
    assert_eq!(f.abstract_.len(), 1, "{:?}", f.abstract_);
}

#[test]
fn a_collaboration_signs_alone() {
    let p = one("#align(center)[EXAMPLE LABORATORY \\ #text(18pt)[*Search for slow snails with the GARDEN detector*]\n\n#text(13pt)[The GARDEN Collaboration#footnote[Members are listed at the end.]]\n\n*Abstract*]\n\nWe report on a search for slow snails in forty gardens.\n\n= Introduction\nSnails have a house.\n\n= The GARDEN Collaboration\nA. Bee, C. Dee, E. Fay");
    assert_eq!(names(&p.front), ["The GARDEN Collaboration"]);
    assert!(p.front.affiliations.is_empty() && p.front.subtitle.is_empty());
    assert!(said(&p.body).contains("A. Bee, C. Dee, E. Fay"));
}

#[test]
fn an_abstract_in_a_table_under_its_word() {
    let p = one("#text(17pt)[*Slow Snails*]\n\nAnn Bee, North College\n\n#table(columns: 2, table.cell(colspan: 2)[*Abstract*], [*Question*], [Are snails slow?], [*Methods*], [We waited.], [*Conclusion*], [They are.], [*Search terms*], [snails; gardens])\n\n= Introduction\nSnails have a house.");
    let f = &p.front;
    let text = said(&f.abstract_);
    assert!(text.contains("Question: Are snails slow?"), "{text}");
    assert!(text.trim_end().ends_with("They are."), "{text}");
    assert_eq!(keywords(f), ["snails", "gardens"]);
}

#[test]
fn availability_is_part_of_the_abstract() {
    let p = one("#text(15pt)[*Slow Snails*]\n\nAnn Bee and Cid Dee\n\nNorth College, Oslo\n\n*Abstract* \\\n*Motivation:* Snails are slow and nobody knows why. \\\n*Results:* We give a program that counts them. \\\n*Availability and implementation:* The program is at https://snails.org under the MIT licence. \\\n*Contact:* ann.bee\\@x.org \\\n*Supplementary information:* More snails are online.\n\n= Introduction\nSnails have a house.");
    let text = said(&p.front.abstract_);
    assert!(text.contains("MIT licence"), "{text}");
    assert!(text.trim_end().ends_with("online."), "{text}");
    assert!(!text.contains('@'), "{text}");
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann.bee@x.org"));
}

#[test]
fn codes_go_where_the_class_wants_them() {
    let p = one("#align(center)[#text(17pt)[*Prices of slow snails*]\n\nAnn Bee\n\n#text(9pt)[North College, 0371 Oslo, Norway]]\n\n*Abstract.* Snails are slow, and in wet gardens they are slower.\n\n*Keywords:* snails, gardens\n\n*JEL codes:* C72, D44\n\nMathematics Subject Classification (2020): 91A05\n\n*UDC:* 519.83\n\n= Introduction\nSnails have a house.");
    let tex = |id: &str| byetex_export::write::write(&p, find(id).unwrap());
    let elsevier = tex("elsevier");
    assert!(elsevier
        .tex
        .contains("\\JEL C72 \\sep D44\n\\MSC[2020] 91A05\n\\end{keyword}"));
    assert!(elsevier.tex.contains("\\noindent \\textbf{UDC:} 519.83"));
    let ams = tex("ams").tex;
    assert!(ams.contains("\\subjclass[2020]{91A05}"), "{ams}");
    let ieee = tex("ieee");
    // The author wrote them: they stay, also where a class has no command.
    for line in [
        "\\noindent \\textbf{JEL codes:} C72, D44",
        "\\noindent \\textbf{UDC:} 519.83",
    ] {
        assert!(ieee.tex.contains(line), "{}", ieee.tex);
    }
    assert!(!ieee.warnings.iter().any(|w| w.contains("JEL codes")));
    assert!(!ieee.warnings.iter().any(|w| w.contains("..")));
    assert!(tex("arxiv")
        .tex
        .contains("\\noindent \\textbf{UDC:} 519.83"));
    assert!(tex("acm-sigconf")
        .tex
        .contains("\\city{Oslo}\n  \\postcode{0371}"));
}

#[test]
fn names_and_places_in_one_line() {
    for (names_line, want) in [
        (
            "Ann Bee, North College \\\nCid Dee, South College and Garden Institute \\\nEve Fay, Old Museum",
            ["North College", "South College and Garden Institute", "Old Museum"],
        ),
        (
            "*Ann Bee* #text(8pt)[(North College, Oslo)], *Cid Dee* #text(8pt)[(South College, Lima)] and *Eve Fay* #text(8pt)[(Old Museum, Turin)]",
            ["North College, Oslo", "South College, Lima", "Old Museum, Turin"],
        ),
        (
            "Ann Bee ^1, Cid Dee ^2, Eve Fay ^3\n\n(1) North College \\\n(2) South College \\\n(3) Old Museum",
            ["North College", "South College", "Old Museum"],
        ),
    ] {
        let p = one(&format!("#text(18pt)[*Slow Snails*]\n\n{names_line}{BELOW}"));
        assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee", "Eve Fay"]);
        for (i, place) in want.iter().enumerate() {
            assert_eq!(homes(&p, i), [*place]);
        }
    }
}

#[test]
fn a_note_that_hangs_on_nothing_tells_the_places() {
    let p = one(&format!("#align(center)[#text(16pt)[*Slow Snails*]\n\nAnn Bee, Cid Dee]\n#footnote[Ann Bee: North College, Oslo, ann\\@x.org. Cid Dee: South College, Lima, cid\\@y.org.]{BELOW}"));
    assert_eq!(homes(&p, 0), ["North College, Oslo"]);
    assert_eq!(homes(&p, 1), ["South College, Lima"]);
    assert_eq!(p.front.authors[1].email.as_deref(), Some("cid@y.org"));
}

#[test]
fn title_and_authors_in_one_table() {
    let p = one(&format!("#table(columns: (1fr, 1fr), stroke: none, table.cell(colspan: 2)[#text(18pt)[Slow Snails]], [*Ann Bee* \\ North College \\ ann\\@x.org], [*Cid Dee* \\ South College \\ cid\\@y.org]){BELOW}"));
    assert_eq!(words(&p.front.title), "Slow Snails");
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(homes(&p, 1), ["South College"]);
}

#[test]
fn initials_tell_whose_address_and_id_it_is() {
    let p = one(&format!("#text(18pt)[*Slow Snails*]\n\nBee A.#super[1], Dee C. D.#super[2], Fay E.#super[1]\n\n#super[1] North College \\\n#super[2] South College \\\ne-mail: ann\\@x.org{BELOW}"));
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@x.org"));
    assert!(p.front.authors[2].email.is_none());
    let p = one(&format!("#text(18pt)[*Slow Snails*]\n\nAnn Bee#super[1], Cid Dee#super[1]\n\n#super[1] North College\n\nORCID: 0000-0001-2345-6789 (A.B.), 0000-0002-3456-7890 (C.D.){BELOW}"));
    let ids: Vec<_> = (p.front.authors.iter())
        .map(|a| a.orcid.as_deref())
        .collect();
    assert_eq!(
        ids,
        [Some("0000-0001-2345-6789"), Some("0000-0002-3456-7890")]
    );
    assert_eq!(p.front.affiliations.len(), 1);
}

#[test]
fn a_place_of_nobody_is_no_affiliation() {
    let p = one(&format!("#text(18pt)[*Slow Snails*]\n\n#table(columns: 2, [Authors], [Ann Bee (North College), Cid Dee (South College)], [Performing organization], [Garden Administration, Research Center, 100 Hedge Road], [Contract number], [CWA-25-C-0117]){BELOW}"));
    assert_eq!(homes(&p, 1), ["South College"]);
    assert_eq!(p.front.affiliations.len(), 2);
    assert!(p.front.asides.iter().any(|a| a.contains("Hedge Road")));
}

#[test]
fn a_second_title_with_the_word_of_a_place() {
    let p = one("#set text(lang: \"ru\")\n#align(center)[#text(17pt)[*Медленные улитки в саду*]\n\nSlow Snails around Feeding Stations and Gardens\n\nИван Петров#super[1], Анна Орлова#super[2]\n\n#super[1]Северный университет, #super[2]Южный институт]\n\n*Аннотация.* Улитки медленно ползут по саду. Мы измерили их скорость за шесть лет.\n\n*Abstract.* Snails cross the garden slowly. We measured their speed over six long years.\n\n= Введение\nУлитки живут в саду.\n");
    assert_eq!(p.front.affiliations.len(), 2);
    let text: Vec<String> = p.front.abstract_.iter().map(|b| format!("{b:?}")).collect();
    assert!(text.concat().contains("Feeding Stations"));
}

const TOP: &str = "#text(18pt)[*Slow Snails*]\n\n";

#[test]
fn a_town_below_the_university_is_nobody() {
    let p = one(&format!("{TOP}#text(10pt)[*Ann Bee, Cid Dee & Eve Fay* \\\nSchool of Snails \\\nUniversity of Glenavon \\\nGlenavon, UK \\\nann\\@x.org]{BELOW}"));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee", "Eve Fay"]);
    assert_eq!(
        homes(&p, 0),
        ["School of Snails, University of Glenavon, Glenavon, UK"]
    );
}

#[test]
fn name_place_and_address_between_dashes() {
    let p = one(&format!("{TOP}Ann Bee – North College – ann\\@x.org\n\nCid Dee-Fay – South College – cid\\@y.org{BELOW}"));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee-Fay"]);
    assert_eq!(homes(&p, 1), ["South College"]);
    assert_eq!(p.front.authors[1].email.as_deref(), Some("cid@y.org"));
}

#[test]
fn marks_in_brackets() {
    let p = one(&format!("{TOP}Ann Bee (a), Cid Dee (a, b) and Eve Fay (b)\n\n#super[a]North College, Oslo \\\n#super[b]South College, Lima{BELOW}"));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee", "Eve Fay"]);
    assert_eq!(homes(&p, 1).len(), 2);
    assert_eq!(homes(&p, 2), ["South College, Lima"]);
}

#[test]
fn a_star_that_no_line_explains() {
    let p = one(&format!("{TOP}Ann Bee,#super[a] Cid Dee#super[\\*b]\n\n#super[a] North College, Oslo \\\n#super[b] South College, Lima. E-mail: cid\\@y.org{BELOW}"));
    assert!(p.front.authors[1].corresponding && !p.front.authors[0].corresponding);
    assert_eq!(homes(&p, 1), ["South College, Lima"]);
}

#[test]
fn and_alone_between_two_authors() {
    let p = one(&format!("{TOP}#align(center)[*Ann Bee* \\\nNorth College \\\nann\\@x.org\n\nand\n\n*Cid Dee* \\\nSouth College \\\ncid\\@y.org]{BELOW}"));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(homes(&p, 0), ["North College"]);
}

#[test]
fn a_journal_of_medicine() {
    let p = one("#align(center)[#text(16pt)[Slow Snails in Winter]\n\nAnn Bee, M.D.; Cid Dee, R.N.; and Eve Fay, Ph.D., \\\nfor the SNAIL Investigators\\*]\n\n#text(8pt)[From the Department of Snails, North College, Oslo (A.B., C.D.); and the School of Gardens, South College, Lima (E.F.). Address reprint requests to Dr. Bee at North College, 1 Hedge Road, Oslo, or at ann\\@x.org.\n\n\\*A list of the SNAIL Investigators is in the Appendix.]\n\n#align(center)[*Abstract*]\n== Background\nSnails cross the garden slowly, and nobody knows why.\n\n== Methods\nWe followed forty snails over six long years.\n\n== Results\nThey were slow.\n\n= Introduction\nSnails live in gardens.\n");
    let got = names(&p.front);
    assert_eq!(got.len(), 4, "{got:?}");
    assert_eq!(got[3], "SNAIL Investigators");
    assert_eq!(homes(&p, 1), ["Department of Snails, North College, Oslo"]);
    assert_eq!(homes(&p, 2), ["School of Gardens, South College, Lima"]);
    assert!(p.front.authors[0].corresponding);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@x.org"));
    assert!(p.front.asides.iter().any(|a| a.contains("1 Hedge Road")));
    assert_eq!(p.front.abstract_.len(), 3);
}

#[test]
fn keywords_without_commas() {
    for (line, want) in [
        (
            "*Palavras-chave*: Lesmas. Jardins velhos. Chuva.",
            ["Lesmas", "Jardins velhos", "Chuva"],
        ),
        (
            "#text(8pt)[\\#snails \\#gardens \\#rain]",
            ["snails", "gardens", "rain"],
        ),
    ] {
        let p = one(&format!("{TOP}Ann Bee\n\n*Abstract.* We measured how far forty snails walked in six long years of rain.\n\n{line}\n\n= Introduction\nSnails live in gardens.\n"));
        let got: Vec<String> = p.front.keywords.iter().map(|k| words(k)).collect();
        assert_eq!(got, want);
    }
}

#[test]
fn the_short_form_goes_when_the_footnote_has_all() {
    let p = one(&format!("#align(center)[#text(16pt)[Slow Snails]\n\n#grid(columns: 2, [Ann Bee#footnote[North College, Department of Snails, Oslo. E-mail: ann\\@x.org.] \\ North College], [Cid Dee#footnote[North College, Department of Rain. E-mail: cid\\@x.org.] \\ North College])]{BELOW}"));
    assert_eq!(homes(&p, 0), ["North College, Department of Snails, Oslo"]);
    assert_eq!(homes(&p, 1), ["North College, Department of Rain"]);
    assert_eq!(p.front.affiliations.len(), 2);
}

#[test]
fn a_footnote_that_tells_about_its_author() {
    let p = one(&format!("#align(center)[#text(16pt)[Slow Snails]\n\nAnn Bee#footnote[Ann Bee is a lecturer at the School of Snails, North College; ann\\@x.org.] #h(2em) Cid Dee#footnote[Professora da Universidade do Norte. E-mail: cid\\@y.org]]{BELOW}"));
    assert_eq!(homes(&p, 0), ["School of Snails, North College"]);
    assert_eq!(homes(&p, 1), ["Universidade do Norte"]);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@x.org"));
}

#[test]
fn an_address_of_the_project_is_nobodys() {
    let p = one(&format!("#align(center)[#text(16pt)[*SNAILBENCH: Slow Snails*]\n\nAnn Bee, Cid Dee\n\nNorth College\n\nContact: snailbench\\@x.org]{BELOW}"));
    assert!(p.front.authors.iter().all(|a| a.email.is_none()));
    assert!(p
        .front
        .asides
        .iter()
        .any(|a| a.contains("snailbench@x.org")));
}

#[test]
fn the_web_page_of_an_institute_is_told() {
    let p = one(&format!("{TOP}Ann Bee#super[1]\n\n#super[1] Institute of Snails, North College \\\nann\\@snails.org \\\n`https://snails.org/north`{BELOW}"));
    let all = p
        .front
        .asides
        .iter()
        .any(|a| a.contains("https://snails.org/north"));
    assert!(all, "{:?} {:?}", p.front.asides, p.front.unplaced);
}

#[test]
fn everybody_has_the_place_below_the_own_name() {
    let p = one(&format!(
        "{TOP}#align(center)[Ann Bee \\\nNorth College \\\nCid Dee \\\nSouth University]{BELOW}"
    ));
    assert_eq!(homes(&p, 0), ["North College"]);
    assert_eq!(homes(&p, 1), ["South University"]);
}

#[test]
fn one_place_behind_two_names_is_the_place_of_both() {
    for line in [
        "Ann Bee and Cid Dee, North College, Oslo",
        "Ann Bee \\\nand \\\nCid Dee \\\nNorth College, Oslo",
    ] {
        let p = one(&format!("{TOP}#align(center)[{line}]{BELOW}"));
        assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
        assert_eq!(homes(&p, 0), ["North College, Oslo"], "{line}");
        assert_eq!(homes(&p, 1), ["North College, Oslo"], "{line}");
    }
}

#[test]
fn what_stands_in_brackets_behind_a_name_is_hers() {
    let p = one(&format!("{TOP}Ann Bee (0000-0001-2345-6789)#super[1], Cid Dee (0000-0002-3456-7890)#super[2]\n\n#super[1] North College \\\n#super[2] South University{BELOW}"));
    let ids: Vec<_> = p
        .front
        .authors
        .iter()
        .map(|a| a.orcid.clone().unwrap_or_default())
        .collect();
    assert_eq!(ids, ["0000-0001-2345-6789", "0000-0002-3456-7890"]);
    let p = one(&format!("{TOP}Ann Bee#super[1] (x17\\@x.org), Cid Dee#super[2] (y23\\@y.org)\n\n#super[1] North College \\\n#super[2] South University{BELOW}"));
    let mails: Vec<_> = p
        .front
        .authors
        .iter()
        .map(|a| a.email.clone().unwrap_or_default())
        .collect();
    assert_eq!(mails, ["x17@x.org", "y23@y.org"]);
    let p = one(&format!("{TOP}Ann Bee (North College, ann\\@x.org), Cid Dee (South University, cid\\@y.org) and Eve Fay (Roof Institute){BELOW}"));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee", "Eve Fay"]);
    assert_eq!(homes(&p, 1), ["South University"]);
    assert_eq!(p.front.authors[1].email.as_deref(), Some("cid@y.org"));
    let p = one(&format!(
        "{TOP}Ann Bee _(corresponding author)_, Cid Dee \\\nNorth College{BELOW}"
    ));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert!(p.front.authors[0].corresponding);
}

#[test]
fn one_footnote_for_both() {
    let p = one(&format!("{TOP}Ann Bee and Cid Dee#footnote[Both authors: North College, Oslo. Email: ann\\@x.org (Bee), cid\\@x.org (Dee). We thank Eve Fay for the ladder.]{BELOW}"));
    assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@x.org"));
    assert_eq!(p.front.authors[1].email.as_deref(), Some("cid@x.org"));
    assert_eq!(homes(&p, 0), ["North College, Oslo"]);
    assert_eq!(homes(&p, 1), ["North College, Oslo"]);
}

#[test]
fn a_study_is_no_author() {
    let p = one(&format!("#text(20pt)[Slow Snails] \\\n#text(12pt)[A Six-Year Study]\n\n*Ann Bee* · *Cid Dee*\n\n#text(9pt)[North College, Oslo]{BELOW}"));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(words(&p.front.subtitle), "A Six-Year Study");
}

#[test]
fn a_telephone_number_is_no_place() {
    let p = one(&format!("{TOP}#align(center)[Ann Bee \\\nNorth College \\\nOslo, Norway \\\nann\\@x.org \\\n+47 555 0100]{BELOW}"));
    assert_eq!(homes(&p, 0), ["North College, Oslo, Norway"]);
}

#[test]
fn a_street_with_the_number_of_a_mark() {
    let p = one(&format!("{TOP}Ann Bee#super[1], Cid Dee#super[2]\n\n#super[1]Department of Snails, North College, \\\n2 Hedge Road, Oslo, Norway \\\n#super[2]Roof Institute, Turin, Italy{BELOW}"));
    assert_eq!(
        homes(&p, 0),
        ["Department of Snails, North College, 2 Hedge Road, Oslo, Norway"]
    );
    assert_eq!(homes(&p, 1), ["Roof Institute, Turin, Italy"]);
}

#[test]
fn an_address_that_nobody_owns_is_told() {
    let p = one(&format!("#let paper(authors: (), mail: \"\", body) = [{TOP}#align(center)[#authors.join(\", \") \\\n#super[]North College \\\nE-mail: #mail] #body]\n#show: paper.with(authors: (\"Ann Bee\", \"Cid Dee\", \"Eve Fay\"), mail: \"q17\\u{{40}}x.org\"){BELOW}"));
    assert!(p.front.authors.iter().all(|a| a.email.is_none()));
    assert!(
        p.front.asides.iter().any(|a| a.contains("q17@x.org")),
        "{:?}",
        p.front.asides
    );
}

#[test]
fn what_is_said_of_all_authors_is_no_note_on_the_last() {
    let p = one(&format!("{TOP}#grid(columns: 2, [Ann Bee \\ North College], [Cid Dee \\ South University])\n\n#align(center)[Authors are listed alphabetically by first name. Contact: snails\\@x.org]{BELOW}"));
    assert!(p.front.authors.iter().all(|a| a.note.is_none()));
    assert!(
        p.front.asides.iter().any(|a| a.contains("alphabetically")),
        "{:?}",
        p.front.asides
    );
}

#[test]
fn a_note_that_can_only_be_a_place() {
    let p = one(&format!(
        "{TOP}Ann Bee#footnote[Kestrel & Daughters], Cid Dee#footnote[Nordlys, Bodø]{BELOW}"
    ));
    assert_eq!(homes(&p, 0), ["Kestrel & Daughters"]);
    assert_eq!(homes(&p, 1), ["Nordlys, Bodø"]);
    assert!(p.front.authors.iter().all(|a| a.note.is_none()));
    // What a note says of somebody stays one.
    let p = one(&format!("{TOP}Ann Bee#footnote[Lead Contact], Cid Dee#footnote[Deceased] \\\nNorth College, Oslo{BELOW}"));
    assert_eq!(homes(&p, 0), ["North College, Oslo"]);
}

#[test]
fn symbols_that_lead_to_places_nobody_knows() {
    let p = one(&format!("{TOP}Ann Bee#super[†], Cid Dee#super[‡]\n\n#super[†] Kestrel & Daughters, Pine Hollow \\\n#super[‡] Nordlys, Bodø{BELOW}"));
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(homes(&p, 0), ["Kestrel & Daughters, Pine Hollow"]);
    assert_eq!(homes(&p, 1), ["Nordlys, Bodø"]);
}

#[test]
fn a_person_whose_name_is_a_word_for_faculty() {
    let p = one(&format!(
        "{TOP}#align(center)[Bui Van Khoa \\\nIndependent, Porto \\\nkhoa\\@x.org]{BELOW}"
    ));
    assert_eq!(names(&p.front), ["Bui Van Khoa"]);
    assert_eq!(homes(&p, 0), ["Independent, Porto"]);
}

#[test]
fn rows_whose_places_nobody_knows() {
    for by in ["|", "–", "·"] {
        let p = one(&format!("{TOP}#align(center)[Osric Vale {by} Red Kite \\\nXimena Ibarra {by} Pine Hollow Mill \\\nZofia Wrzos {by} Red Kite]{BELOW}"));
        assert_eq!(
            names(&p.front),
            ["Osric Vale", "Ximena Ibarra", "Zofia Wrzos"],
            "{by}"
        );
        assert_eq!(homes(&p, 1), ["Pine Hollow Mill"], "{by}");
    }
}

#[test]
fn two_ways_to_read_the_authors_are_told() {
    let p = one(&format!(
        "{TOP}#align(center)[Osric Vale \\\nQuiet Harbour \\\nMoor Edge Hall]{BELOW}"
    ));
    assert!(
        p.warnings.iter().any(|w| w.contains("read in two ways")),
        "{:?} {:?}",
        names(&p.front),
        p.warnings
    );
}

#[test]
fn a_line_of_the_old_layout_is_told_as_it_stood() {
    let page = |line: &str| {
        one(&format!(
            "{TOP}Ann Bee \\\nNorth College, Oslo, Norway\n\n{line}{BELOW}"
        ))
    };
    let tex = |line: &str, journal: &str| {
        byetex_export::write::write(&page(line), find(journal).unwrap()).tex
    };
    let told = |line: &str| format!("% From the original title page: {line}\n");
    let line = "Accepted 2025 March 3. Received 2025 February 21; in original form 2024 October 8";
    for journal in ["ieee", "acm", "lncs", "elsevier", "prl"] {
        let tex = tex(line, journal);
        let own = matches!(journal, "ieee" | "acm" | "prl");
        assert_eq!(tex.contains(&told(line)), own, "{journal}");
        assert_eq!(noted(&tex, line), !own, "{journal}");
    }
    // ACM's class says `Received`, but not `Recibido`.
    let line = "Received 3 June 2025";
    assert!(!tex(line, "acm").contains(&told(line)));
    assert!(noted(&tex(line, "lncs"), line));
    let line = "Recibido: 11 de marzo de 2024";
    assert!(tex(line, "acm").contains(&told(line)));
    assert!(tex(line, "acm").contains("\\received{11 de marzo de 2024}"));
}

#[test]
fn the_issue_of_a_journal_is_no_mark() {
    let p = one(
        "#text(8pt)[Rev. Paraguas 14(2), 2025, pp. 101--118]\n\n#text(15pt)[*A Fine Title*]\n\n\
         Ann Bee (1), Cid Dee (2)\n\n(1) North College, Oslo, Norway \\\n(2) South College, Bergen, Norway\n\n\
         *Abstract.* We show something short here.\n\n= One\nText.",
    );
    let tex = byetex_export::write::write(&p, find("lncs").unwrap()).tex;
    assert!(tex.contains("Rev. Paraguas 14(2), 2025"), "{tex}");
    assert_eq!(p.front.affiliations.len(), 2, "{tex}");
}

#[test]
fn proceedings_name_the_conference() {
    let p = one(&format!(
        "{TOP}Ann Bee \\\nNorth College, Oslo, Norway\n\n\
         Proceedings of the Workshop Series on Naps, 2025. Copyright 2025 by the author(s).{BELOW}"
    ));
    let tex = |journal: &str| byetex_export::write::write(&p, find(journal).unwrap()).tex;
    let line = "% From the original title page: Proceedings of the Workshop Series on Naps, 2025. \
                Copyright 2025 by the author(s).\n";
    for journal in ["ieee", "acm", "acm-sigconf"] {
        assert!(tex(journal).contains(line), "{journal}: {}", tex(journal));
    }
    let own = tex("acm-sigconf");
    assert!(own.contains("{the Workshop Series on Naps}"), "{own}");
    assert!(own.contains("\\acmYear{2025}"), "{own}");
    assert!(!tex("acm").contains("\\acmConference"));
    let p = one(&format!(
        "{TOP}Ann Bee \\\nNorth College, Oslo, Norway\n\nProceedings of the Quiet Society, 2025{BELOW}"
    ));
    assert_eq!(p.front.event, None);
}

#[test]
fn small_things_of_title_pages_in_other_words() {
    // The mark of the note stands in the names, the note below the abstract.
    let p = one(
        "#text(14pt)[*A Fine Title*]\n\nAnn Ferrante#super[a,∗], Cid Dee#super[b]\n\n\
         #super[a] North College, Oslo, Norway \\\n#super[b] South College, Bergen, Norway\n\n\
         #pad(x: 1cm)[We show something short here, and we say it in two lines so that it is read as an abstract of the paper.]\n\n\
         #footnote(numbering: _ => \"∗\")[Corresponding author: ferrante\\@north.example]\n\n= One\nText.",
    );
    assert!(p.front.authors[0].corresponding, "{:?}", p.front);
    assert_eq!(
        p.front.authors[0].email.as_deref(),
        Some("ferrante@north.example")
    );
    // `dan` is Indonesian for `and`, also in bold between commas.
    let p = one(&format!(
        "{TOP}*Suryaningrat*#super[1]*, Ni Luh Puspawati*#super[2]*, dan Maria Uskono*#super[1]\n\n\
         #super[1] North College, Oslo, Norway \\\n#super[2] South College, Bergen, Norway{BELOW}"
    ));
    assert_eq!(
        names(&p.front),
        ["Suryaningrat", "Ni Luh Puspawati", "Maria Uskono"]
    );
    // The address of all organisers
    let p = one(&format!(
        "{TOP}Ann Bee#super[1], Cid Dee#super[2]\n\n#super[1]North College, Oslo, Norway \\\n\
         #super[2]South College, Bergen, Norway\n\nlists-organisers\\@lists.example.org{BELOW}"
    ));
    assert!(p.front.authors.iter().all(|a| a.email.is_none()));
    assert_eq!(p.front.thanks.len(), 1, "{:?}", p.front);
    // Dashes around a subtitle
    let p = one(&format!(
        "#align(center)[#text(17pt)[駅のベンチに人はどう座るか]\n\n#text(12pt)[― 三つの地方駅における観察 ―]\n\n\
         瀬戸口 みなみ \\\n青葉浜大学]{BELOW}"
    ));
    assert_eq!(words(&p.front.subtitle), "三つの地方駅における観察");
}

#[test]
fn small_words_stand_inside_the_name_of_a_place() {
    let p = one(&format!(
        "{TOP}Ann Bee#footnote[Bre og Vann], Cid Dee#footnote[Tide & Timber Ltd., Cromarty]{BELOW}"
    ));
    assert_eq!(houses(&p.front, 0), ["Bre og Vann"], "{:?}", p.front);
}

/// The file, with every address in one piece.
fn tex_of(p: &Paper, journal: &str) -> String {
    raw_tex_of(p, journal).replace("\\allowbreak ", "")
}

fn raw_tex_of(p: &Paper, journal: &str) -> String {
    byetex_export::write::write(p, find(journal).unwrap()).tex
}

#[test]
fn authors_in_groups_that_share_a_place() {
    // Every template prints the names, then the place of the group.
    let head = "#text(17pt)[*#title*] \\ #let show-all(d) = if type(d) == array { d.map(show-all).join([ \\ ]) } else if type(d) == dictionary { d.values().map(show-all).join([ \\ ]) } else [#d]; #show-all(authors)";
    let template = template("title: none, authors: ()", head);
    let north = "\"Centre for Snails, North College, Oslo\"";
    let south = "\"South University, Lima\"";
    for authors in [
        format!("((\"Ann Bee\", \"Cid Dee\"), {north}), ((\"Eve Fay\",), {south})"),
        format!("((\"Ann Bee\", \"Cid Dee\"), [{}]), ((\"Eve Fay\",), [{}])", "Centre for Snails, North College, Oslo", "South University, Lima"),
        format!("((\"Ann Bee\", \"Cid Dee\"), ({north},)), ((\"Eve Fay\",), ({south},))"),
        format!("(names: (\"Ann Bee\", \"Cid Dee\"), affiliation: {north}), (names: (\"Eve Fay\",), affiliation: {south})"),
        format!("(name: (\"Ann Bee\", \"Cid Dee\"), institution: {north}), (name: \"Eve Fay\", institution: {south})"),
        format!("(authors: (\"Ann Bee\", \"Cid Dee\"), affiliation: {north}), (authors: (\"Eve Fay\",), affiliation: {south})"),
        format!("(members: (\"Ann Bee\", \"Cid Dee\"), affiliation: {north}), (members: (\"Eve Fay\",), affiliation: {south})"),
        format!("(\"Ann Bee\", {north}), (\"Cid Dee\", {north}), (\"Eve Fay\", {south})"),
    ] {
        let p = with_template(
            &template,
            &format!("#import \"template.typ\": *\n#show: paper.with(title: [Slow Snails], authors: ({authors}))\n\n= One\nText."),
        );
        assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee", "Eve Fay"], "{authors}");
        for (at, place) in [(0, "North"), (1, "North"), (2, "South")] {
            let homes = homes(&p, at);
            assert!(homes.len() == 1 && homes[0].contains(place), "{authors}: {homes:?}");
        }
    }
}

#[test]
fn marks_in_tuples_are_no_authors() {
    let template = "#let paper(title: none, authors: (), affiliations: (), body) = {\n  text(17pt, title)\n  parbreak()\n  authors.map(((n, m)) => [#n#super(if type(m) == array { m.map(str).join(\",\") } else { str(m) })]).join([, ])\n  parbreak()\n  affiliations.enumerate(start: 1).map(((i, a)) => [#super(str(i))#a]).join([ \\ ])\n  body\n}\n";
    for marks in [
        ["(1,)", "(1, 2)", "(3,)"],
        ["1", "(1, 2)", "3"],
        ["\"1\"", "(\"1\", \"2\")", "\"3\""],
        ["\"1\"", "\"1,2\"", "\"3\""],
    ] {
        let [a, b, c] = marks;
        let p = with_template(
            template,
            &format!("#import \"template.typ\": *\n#show: paper.with(title: [Slow Snails], authors: ((\"A. Bee\", {a}), (\"C. D. Dee\", {b}), (\"E. Fay\", {c})), affiliations: (\"Department of Snails, North College, Oslo\", \"Now at South College, Lima\", \"East University, Rome\"))\n\n= One\nText."),
        );
        assert_eq!(names(&p.front), ["A. Bee", "C. D. Dee", "E. Fay"]);
        assert_eq!(p.front.affiliations.len(), 2, "{:?}", p.front.affiliations);
        assert_eq!(homes(&p, 1), homes(&p, 0));
        assert!(homes(&p, 2)[0].contains("East University"), "{a}");
        let note = p.front.authors[1].note.as_ref().map(|n| words(n));
        assert_eq!(note.as_deref(), Some("Now at South College, Lima"), "{a}");
    }
}

#[test]
fn every_printed_word_is_written_or_told() {
    // Lines that no rule knows, in several places of the page.
    for line in [
        "vorgelegt von",
        "Received by the editors January 22, 2025.",
        "Zur Erlangung des Grades eines Bachelors",
        "In memory of Fay Gill, who loved snails",
        "Session B3 (Molluscs), chaired by Hal Ives",
        "Word count: 4123",
        "Handling editor: Hal Ives",
        "Trial registration NCT-00000017",
        "Preprint, not peer reviewed",
        "Klasse 9b, Stadtgymnasium",
    ] {
        for page in [
            format!("#text(9pt)[{line}]\n\n{TOP}Ann Bee \\\nNorth College, Oslo, Norway{BELOW}"),
            format!("{TOP}{line}\n\nAnn Bee \\\nNorth College, Oslo, Norway{BELOW}"),
            format!("{TOP}Ann Bee \\\nNorth College, Oslo, Norway\n\n{line}{BELOW}"),
            format!("{TOP}Ann Bee#footnote[{line}] \\\nNorth College, Oslo, Norway{BELOW}"),
        ] {
            let p = one(&page);
            for journal in ["ieee", "lncs", "prl", "acm-sigconf", "elsevier"] {
                let tex = tex_of(&p, journal)
                    .replace("~", " ")
                    .replace("\\ ", " ")
                    .to_lowercase();
                for word in line
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|w| w.len() > 2)
                {
                    let word = word.to_lowercase();
                    assert!(
                        tex.contains(&word),
                        "{word:?} of {line:?} ({journal}) in\n{page}\n{tex}"
                    );
                }
            }
        }
    }
}

#[test]
fn degrees_and_contacts_are_said_once() {
    let template = "#let paper(title: none, authors: (), places: (), body) = {\n  text(17pt, title)\n  parbreak()\n  authors.map(a => [#a.name #a.degrees#super(a.at)]).join([, ])\n  parbreak()\n  places.enumerate(start: 1).map(((i, a)) => [#super(str(i))#a]).join([ \\ ])\n  parbreak()\n  text(8pt)[Correspondence: #authors.at(1).mail]\n  body\n}\n";
    let p = with_template(template, "#import \"template.typ\": *\n#show: paper.with(title: [Slow Snails], authors: ((name: \"Ann Bee\", degrees: \"MD\", at: \"1\", mail: none), (name: \"Cid Dee\", degrees: \"MD PhD\", at: \"2\", mail: \"cid@x.org\")), places: (\"North College, Oslo\", \"South University, Lima\"))\n\n= One\nText.");
    for journal in [
        "ieee",
        "ieee-compsoc",
        "ieee-conference",
        "lncs",
        "prl",
        "acm-sigconf",
        "elsevier",
        "nature",
    ] {
        if find(journal).is_none() {
            continue;
        }
        let tex = tex_of(&p, journal);
        assert_eq!(tex.matches("PhD").count(), 1, "{journal}: {tex}");
        assert_eq!(tex.matches("cid@x.org").count(), 1, "{journal}: {tex}");
        assert!(
            !tex.contains("Dee.}") || !tex.contains("Correspondence: C. Dee.}"),
            "{journal}: {tex}"
        );
    }
}

#[test]
fn the_title_page_before_a_chapter_wins() {
    let template = "#let chapter(title: none, epigraph: none, body) = {\n  pagebreak(weak: true)\n  text(20pt)[*#title*]\n  parbreak()\n  align(right, emph(epigraph))\n  body\n}\n";
    let p = with_template(template, "#import \"template.typ\": *\n#set document(title: \"Slow Snails and Their Houses\")\n#page[#text(22pt)[*Slow Snails and Their Houses*]\n\nAnn Bee\n\nDepartment of Snails, North College, Oslo\n\n*Abstract* \\\nSnails are slow, and we know why they are.\n\n_This chapter is based on a manuscript._]\n#show: chapter.with(title: [Slow Snails], epigraph: [Everything crawls, my son.])\n\n== One\nText.");
    assert_eq!(words(&p.front.title), "Slow Snails and Their Houses");
    assert_eq!(names(&p.front), ["Ann Bee"]);
    let text = said(&p.body);
    assert!(
        text.contains("Slow Snails\n") && text.contains("Everything crawls"),
        "{text}"
    );
    assert!(tex_of(&p, "ieee").contains("based on a manuscript"));
}

#[test]
fn the_papers_word_above_the_abstract() {
    let page = |word: &str| {
        one(&format!("#set text(lang: \"de\")\n{TOP}Ann Bee \\\nInstitut für Schnecken, Hochschule Nord, Bonn\n\n*{word}* \\\nSchnecken sind langsam, und wir wissen nun auch warum.\n\n= Eins\nText."))
    };
    for word in ["Kurzfassung", "Kurzzusammenfassung"] {
        let tex = tex_of(&page(word), "lncs");
        assert!(
            tex.contains(&format!("\\renewcommand{{\\abstractname}}{{{word}}}")),
            "{tex}"
        );
    }
    assert!(!tex_of(&page("Zusammenfassung"), "lncs").contains("abstractname"));
}

#[test]
fn a_slanted_line_below_the_title_is_its_second_part() {
    for (title, line) in [
        (
            "The Bushel",
            "Corn Measures and Local Authority in Stoke, 1741--1768",
        ),
        ("The Bushel", "Measures, markets and the law of small towns"),
        (
            "Der dritte Weg",
            "Zur Rezeption von Kants Kritik der Urteilskraft",
        ),
        (
            "Le poids du pain",
            "Mesures et marchés dans les villes de province",
        ),
        (
            "El peso del pan",
            "Mercados y medidas en la ciudad de provincia",
        ),
        ("Why We Wait", "On the slowness of snails in wet gardens"),
    ] {
        let p = one(&format!("#set text(size: 10.5pt)\n#align(center)[\n  #text(16pt)[{title}]\n\n  #text(12pt, style: \"italic\")[{line}]\n\n  Cordelia Ashgrove\n\n  #text(9pt)[Department of History, North College]\n]\n\nThe first paragraph of an essay goes on for a while, and it says what the essay is about. It is longer than the lines above it, and it has some sentences.\n\n= One\nText of the paper that is as long as a line and goes on.\n\nAnother paragraph of the paper that is as long as a line and goes on."));
        assert_eq!(names(&p.front), ["Cordelia Ashgrove"], "{line}");
        assert_eq!(words(&p.front.title), title);
        assert!(
            !words(&p.front.subtitle).is_empty(),
            "{line}: {:?}",
            p.front
        );
        assert_eq!(
            homes(&p, 0),
            ["Department of History, North College"],
            "{line}"
        );
    }
}

#[test]
fn lines_of_coursework_are_no_places() {
    for line in [
        "PSY 301 Research Methods -- Final Report",
        "Lab Section 004, TA: Mr. Hensley",
        "Group B7, Tutor: L. Okonjo",
        "Instructor: Prof. Hal Ives",
        "PROSPERO registration CRD42023000417",
        "Trial registered as NCT01234567",
        "Checked by: Hal Ives",
        "Betreuung: Prof. Dr. Hal Ives",
    ] {
        let p = one(&format!(
            "{TOP}Ann Bee (4471102), Cid Dee (4471388)\n\nNorth College, Oslo\n\n{line}{BELOW}"
        ));
        assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"], "{line}");
        assert_eq!(
            p.front.affiliations.len(),
            1,
            "{line}: {:?}",
            p.front.affiliations
        );
        let tex = tex_of(&p, "ieee");
        assert!(tex.contains("4471388"), "{line}: {tex}");
        assert!(
            tex.contains("Ives") == line.contains("Ives"),
            "{line}: {tex}"
        );
    }
}

#[test]
fn places_under_any_name() {
    let template = "#let paper(title: none, authors: (), body, ..more) = {\n  let places = more.named().values().first()\n  text(17pt, title)\n  parbreak()\n  authors.map(a => [#a.name#super(a.at.join(\",\"))]).join([, ])\n  parbreak()\n  for (k, v) in places [#super(k)#v \\ ]\n  [#super[cor]Corresponding author]\n  body\n}\n";
    for key in ["address", "labs", "homes", "wo", "where"] {
        let p = with_template(template, &format!("#import \"template.typ\": *\n#show: paper.with(title: [Slow Snails], authors: ((name: \"Ann Bee\", at: (\"a\", \"b\")), (name: \"Cid Dee\", at: (\"b\", \"cor\"))), {key}: (a: \"North College, Oslo\", b: \"South University, Lima\"))\n\n= One\nText."));
        assert_eq!(homes(&p, 0).len(), 2, "{key}: {:?}", p.front);
        assert_eq!(homes(&p, 1), ["South University, Lima"], "{key}");
        assert!(p.front.authors[1].corresponding, "{key}");
    }
}

#[test]
fn an_abstract_in_parts_without_its_word() {
    let p = one(&format!("{TOP}Ann Bee \\\nNorth College, Oslo\n\n#block(stroke: 1pt, inset: 8pt)[\n=== Background\nSnails are slow.\n\n=== Methods\nWe looked at forty of them.\n\n=== Results\nThey were slow.\n]\n\n= Introduction\nText."));
    let text = said(&p.front.abstract_);
    assert!(
        text.contains("forty") && text.contains("Background"),
        "{:?}",
        p.front
    );
    // A paper without sections has an abstract all the same.
    let p = one(&format!("{TOP}Ann Bee \\\nNorth College, Oslo\n\n*Abstract*\n\nThis study looked at forty snails and at the way they cross a garden.\n\n*Introduction*\n\nSnails are slow, as everybody knows. But nobody knows why they are.\n\nI predicted that they would be late for dinner, too, as they are late for all.\n\n*Method*\n\nForty snails were put in a garden, and their way was measured every day.\n\n*Results*\n\nThey were slow, as we had thought. Dinner was cold when they came."));
    assert!(
        said(&p.front.abstract_).starts_with("This study"),
        "{:?}",
        p.front
    );
    assert!(said(&p.body).contains("Dinner was cold"));
}

#[test]
fn a_draft_is_no_conference() {
    for (event, meant) in [
        ("Draft version, 2 May 2025", false),
        ("Preprint", false),
        ("SNAILS '25, May 2--4, 2025, Oslo, Norway", true),
    ] {
        let p = with_template(
            "#let paper(title: none, event: none, body) = {\n  text(17pt, title)\n  parbreak()\n  [Ann Bee \\ North College, Oslo]\n  parbreak()\n  event\n  body\n}\n",
            &format!("#import \"template.typ\": *\n#show: paper.with(title: [Slow Snails], event: [{event}])\n\n*Abstract.* Snails are slow.\n\n= One\nText."),
        );
        let tex = tex_of(&p, "acm-sigconf");
        assert!(
            !tex.contains("[Draft") && !tex.contains("[Preprint"),
            "{tex}"
        );
        assert_eq!(
            p.front.event.is_some(),
            meant,
            "{event}: {:?}",
            p.front.event
        );
        assert!(tex.contains(event.split(' ').next().unwrap()), "{tex}");
    }
}

#[test]
fn covers_of_theses_and_reports() {
    let body =
        "\n\n= One\nSnails are slow, and this text says so at some length for a whole paragraph.";
    let tex = |cover: &str| tex_of(&paper(&[("main.typ", &format!("{cover}{body}"))]), "ieee");
    let german = tex("#align(center)[\n  #text(20pt)[*Schnecken im Winter*]\n  #v(1cm)\n  Masterarbeit \\ zur Erlangung des akademischen Grades \\ Master of Science\n  #v(1cm)\n  eingereicht von \\ *Jana Ohlsen* \\ geboren am 3. Mai 1998 in Husum\n  #v(1cm)\n  #grid(columns: 2, [Erstprüfer:], [Prof. Dr. Uwe Brandt], [Abgabedatum:], [12. März 2026])\n]\n#pagebreak()\n*Kurzfassung.* Schnecken ruhen im Winter, und wir haben sie dabei gezählt.");
    assert!(german.contains("\\author{Jana Ohlsen"), "{german}");
    assert!(noted(&german, "Abgabedatum: 12. März 2026"), "{german}");
    assert!(!german.contains("begin{enumerate}"), "{german}");
    let french = tex("#align(center)[\n *THÈSE* \\ présentée par\n #text(14pt)[*Claire Dubreuil*]\n #v(1em)\n #text(18pt)[*Les marées lentes*]\n #v(1em)\n Soutenue le 4 juin 2025 devant le jury composé de : \\\n M. Jean Lefort, rapporteur \\ Mme Anne Roux, présidente\n]\n*Résumé* --- Les marées sont lentes dans les ports, et nous montrons pourquoi elles le sont.");
    assert!(french.contains("\\author{Claire Dubreuil"), "{french}");
    assert!(french.contains("Jean Lefort, rapporteur"), "{french}");
    let report = tex("#align(center)[\n  #text(18pt, weight: \"bold\")[Slow Water in Fast Pipes]\n  #v(.5em)\n  Technical Report TR-2026-014\n  #v(.5em)\n  #table(columns: 2, [Author], [Mina Okafor], [Reviewer], [Jon Bakke], [Approved], [Dr. S. Lind])\n  Hydro Lab, Bergen College, Norway\n]\n*Summary.* Water in pipes is slow at the wall, and we measured how slow it is.");
    assert!(report.contains("\\author{Mina Okafor%"), "{report}");
    assert!(noted(&report, "Technical Report TR-2026-014"), "{report}");
    assert!(report.contains("Approved: Dr. S. Lind"), "{report}");
}

#[test]
fn a_society_reads_its_own_note() {
    let text = "#align(center)[#text(20pt)[Snail Radar in the Garden]\n\nAnn Bee, _Senior Member, IEEE_, Bo Ek, _Graduate Student Member, IEEE_, and Cy Fox, _Fellow, IEEE_]\n#footnote(numbering: _ => [])[Manuscript received 3 May 2025; revised 4 June 2025. This work was supported by the Garden Fund under Grant 12. _(Corresponding author: Bo Ek.)_ A. Bee and B. Ek are with North College, Oslo, Norway (e-mail: bee\\@north.example; ek\\@north.example). C. Fox is with the Garden Lab, Bath, UK.]\n\n*_Abstract_---Snails are seen by radar, and we show at which distance and in which rain.*\n\n= One\nSnails are slow, and this text says so at some length for a whole paragraph.";
    let p = one(text);
    let names: Vec<&str> = p.front.authors.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Ann Bee", "Bo Ek", "Cy Fox"]);
    assert_eq!(p.front.affiliations.len(), 2);
    assert_eq!(
        p.front.authors[1].email.as_deref(),
        Some("ek@north.example")
    );
    let ieee = tex_of(&p, "ieee");
    assert!(
        ieee.contains("Bo Ek,~\\IEEEmembership{Graduate Student Member,~IEEE}"),
        "{ieee}"
    );
    assert_eq!(ieee.matches("orresponding author").count(), 1, "{ieee}");
    assert_eq!(ieee.matches("From the original").count(), 0, "{ieee}");
    let lncs = tex_of(&p, "lncs");
    assert_eq!(lncs.matches("Senior Member, IEEE").count(), 1, "{lncs}");
}

#[test]
fn lines_below_the_abstract_are_none_of_it() {
    let text = "#text(17pt)[*A Note on Slow Sums*]\n\nAnn Bee and Bo Ek\n\n#smallcaps[Abstract.] We add numbers slowly, and we prove that the sum does not change at all.\n#place(bottom, float: true)[Received by the editors 3 May 2025 and, in revised form, 4 June 2025. \\\n 2020 _Mathematics Subject Classification._ Primary 11A25; Secondary 11N37. \\\n _Key words and phrases._ Sums, patience. \\\n The first author was partially supported by Garden Fund grant 12. \\\n This paper is dedicated to our snail.]\n\n= One\nSnails are slow, and this text says so at some length for a whole paragraph.";
    let p = one(text);
    assert_eq!(p.front.keywords.len(), 2, "{:?}", p.front.keywords);
    assert_eq!(p.front.history.len(), 2);
    let ieee = tex_of(&p, "ieee");
    let end = ieee.find("\\end{abstract}").unwrap();
    assert!(!ieee[ieee.find("\\begin{abstract}").unwrap()..end].contains("Received"));
    for said in ["Garden Fund grant 12", "dedicated to our snail"] {
        assert_eq!(ieee.matches(said).count(), 1, "{ieee}");
    }
    let group = one("#text(17pt)[*Gardens and Hearts*]\n\nAnn Bee,#super[1] Bo Ek,#super[2] on behalf of the GARDEN Study Group#super[†]\n\n#super[1] North College, Oslo, Norway; #super[2] Heart Clinic, Bath, UK\n\n† Members of the GARDEN Study Group are listed in the Supplement\n\n*Abstract.* People with gardens have calmer hearts, and we followed them for nine years.\n\n= One\nSnails are slow, and this text says so at some length for a whole paragraph.");
    assert_eq!(group.front.affiliations.len(), 2);
    let ieee = tex_of(&group, "ieee");
    assert!(ieee.contains("Bee and Bo Ek, on behalf of the"), "{ieee}");
}

#[test]
fn a_series_in_large_type_is_no_title() {
    let p = one("#text(20pt, weight: \"bold\")[Working Paper No. 77]\n#v(1em)\n#text(17pt)[The Price of a Quiet Street]\n#v(1em)\nAnn Bee and Bo Ek\n\nNorth College, Oslo, Norway\n\n*Abstract.* Quiet streets cost more, and we estimate how much more people pay for them.\n\n= One\nSnails are slow, and this text says so at some length for a whole paragraph.");
    assert_eq!(words(&p.front.title), "The Price of a Quiet Street");
    assert!(noted(&tex_of(&p, "ieee"), "Working Paper No. 77"));
    let p = one("#text(17pt)[*Os caracóis*]\n\nAna Lima\n\n*Resumo.* Os caracóis dormem muito, e contamos as horas do seu sono.\n\n#align(right)[Recebido em 3 maio 2025. Aprovado em 4 jun. 2025.]\n\n= Um\nOs caracóis são lentos, e este texto diz isso durante um parágrafo inteiro.");
    let tex = tex_of(&p, "lncs");
    assert_eq!(tex.matches("Recebido").count(), 1, "{tex}");
}

#[test]
fn a_line_is_told_once() {
    let body = "\n\n*Abstract.* Moss is green, and we measured how green it is in nine gardens.\n\n= One\nSnails are slow, and this text says so at some length for a whole paragraph.";
    let page = "#align(center)[#text(17pt)[*Moss*]\n\nAnn Bee#super[1$star$], Bo Ek#super[2]\n\n*1* Moss Lab, North College, 12 Mill Lane, Oslo, Norway \\\n *2* Light Lab, Bath, UK\n\n$star$ #link(\"mailto:bee@north.example\")[bee\\@north.example]]";
    let p = one(&format!("{page}{body}"));
    for journal in ["acm-sigconf", "prl", "ieee", "lncs", "elsevier"] {
        let tex = tex_of(&p, journal);
        assert!(!tex.contains("page: \\star"), "{tex}");
        assert!(tex.matches("12 Mill Lane").count() == 1, "{journal} {tex}");
    }
}

#[test]
fn the_licence_beside_the_abstract_is_told_alone() {
    let p = one("#text(17pt)[*Slow Light*]\n\nAnn Bee\n\nNorth College, Oslo, Norway\n\n*Abstract.* We show that light is slow in our new glass and we say why. The glass was made by hand for this paper. #h(1em) © 2026 The Authors\n\n= One\nSnails are slow, and this text says so at some length for a whole paragraph.");
    let tex = tex_of(&p, "ieee");
    assert_eq!(
        tex.matches("light is slow in our new glass").count(),
        1,
        "{tex}"
    );
    assert_eq!(tex.matches("The Authors").count(), 1, "{tex}");
}

#[test]
fn countries_in_their_own_language() {
    for (place, town, country) in [
        (
            "Кафедра общего языкознания, Университет Приморья, Батуми, Грузия",
            "Батуми",
            "Грузия",
        ),
        (
            "Institutt for biologi, Universitetet i Nordvik, Bergen, Norge",
            "Bergen",
            "Norge",
        ),
        (
            "Institut für Biologie, Universität Kleinstadt, Graz, Österreich",
            "Graz",
            "Österreich",
        ),
        (
            "Laboratoire de Physique, Université du Littoral, Lausanne, Suisse",
            "Lausanne",
            "Suisse",
        ),
        (
            "Wydział Fizyki, Uniwersytet Leśny, Lublin, Polska",
            "Lublin",
            "Polska",
        ),
    ] {
        let p = one(&format!("#align(center)[#text(17pt)[*A Fine Title*]\n\nAnn Bee\n\n{place}]\n\n*Abstract.* Moss is green, and we measured how green it is in nine gardens.\n\n= One\nSnails are slow, and this text says so at some length for a whole paragraph."));
        let a = &p.front.affiliations[0];
        assert_eq!(a.country.as_deref(), Some(country), "{a:?}");
        assert_eq!(a.city.as_deref(), Some(town), "{a:?}");
    }
}

#[test]
fn a_house_under_any_name() {
    for key in ["uni", "house", "établissement"] {
        let p = with_template(
            &format!("#let paper(title: none, authors: (), body) = {{\n  align(center)[#text(17pt, title)\n\n #grid(columns: authors.len(), ..authors.map(a => [#a.name \\ #a.dept \\ #a.at(\"{key}\") \\ #a.email]))]\n  body\n}}\n"),
            &format!("#import \"template.typ\": *\n#show: paper.with(title: [Pears in Autumn], authors: ((name: \"Ann Bee\", dept: \"Fruit Lab\", \"{key}\": \"North College\", email: \"bee@north.example\"), (name: \"Bo Ek\", dept: \"Dept. of Trees\", \"{key}\": \"Garden University\", email: \"ek@garden.example\")))\n\n*Abstract.* Pears fall in autumn, and we measured how fast.\n\n= One\nSnails are slow, and this text says so at some length for a whole paragraph."),
        );
        assert_eq!(names(&p.front), ["Ann Bee", "Bo Ek"]);
        let places: Vec<&str> = p
            .front
            .affiliations
            .iter()
            .map(|a| a.institution.as_str())
            .collect();
        assert_eq!(places, ["North College", "Garden University"], "{key}");
        assert_eq!(
            p.front.affiliations[0].department.as_deref(),
            Some("Fruit Lab")
        );
    }
}

#[test]
fn highlights_on_a_page_of_their_own() {
    let p = one("#text(14pt)[*Highlights*]\n\n*Gapped Ribs*\n\nAnn Bee, Bo Ek\n- Gaps remove the zone behind the rib.\n- Heat goes up by a half.\n#pagebreak()\n#align(center)[#text(15pt)[Gapped Ribs]\n\nAnn Bee, Bo Ek\n\nNorth College, Oslo, Norway]\n\n*Abstract*\n\nRibs help the heat, and we measured by how much they help in nine channels.\n\n= One\nSnails are slow, and this text says so at some length for a whole paragraph.");
    assert_eq!(names(&p.front), ["Ann Bee", "Bo Ek"]);
    for journal in ["ieee", "elsevier", "lncs"] {
        let tex = tex_of(&p, journal);
        let at = tex.rfind("ighlights}\n\\item").or(tex.find("Highlights"));
        let at = at.unwrap_or_else(|| panic!("{tex}"));
        let list = tex.find("Gaps remove").unwrap();
        assert!(at < list && list - at < 60, "{journal} {tex}");
        assert_eq!(tex.matches("Gaps remove").count(), 1);
    }
}

#[test]
fn the_title_of_the_contact_is_told() {
    let p = one("#text(15pt)[*Gapped Ribs*]\n\nAnn Bee, Bo Ek\n\nNorth College, Oslo, Norway\n\nCorrespondence to Dr A. Bee, #link(\"mailto:bee@north.example\")[bee\\@north.example]\n\n*Abstract.* Ribs help the heat, and we measured by how much they help.\n\n= One\nSnails are slow, and this text says so at some length for a whole paragraph.");
    let tex = tex_of(&p, "lncs");
    assert!(tex.contains("page: Correspondence to Dr A. Bee"), "{tex}");
}

/// Sentences that open a text, none of which says who wrote it.
const OPENINGS: &[(&str, &str)] = &[
    ("This note is about gates.", "This note is about gates."),
    ("Gates fail.", "Gates fail."),
    ("Why do gates fail at all?", "Why do gates fail at all?"),
    ("In 1998 Bern built a gate.", "Bern built a gate."),
    ("As @first says, gates fail.", "gates fail."),
    ("See $x$ and $y$.", "See "),
    ("“A gate is a door,” wrote an old smith.", "wrote an old smith."),
    ("London has more gates than any other town.", "London has more gates"),
    ("The University of Bern was founded in 1834 and has four gates.", "was founded in 1834"),
    ("Let $G$ be a finite group and let $H$ be a subgroup.", "be a finite group"),
    ("On 3 May 2021 the gate fell.", "On 3 May 2021 the gate fell."),
    ("The text goes on right here, with a sentence of a middling length that says little about the gate and more about the wall beside it.", "a middling length"),
];

#[test]
fn a_sentence_below_the_names_opens_the_text() {
    let head = "#text(17pt)[*Tags of Gates*]\n\nAnn Bee, North University";
    for head in [
        format!("#align(center)[{head}]"),
        head.to_string(),
        format!("#let top(body) = align(center, body)\n#top[{head}]"),
        format!("{head}, Bern, Switzerland\n\nMay 2026"),
    ] {
        for (opening, there) in OPENINGS {
            let p = one(&format!("#set heading(numbering: \"1.\")\n{head}\n\n{opening}\n\n= Intro <first>\nThe town lies on a river and has a market on every day but one."));
            let f = &p.front;
            assert_eq!(names(f), ["Ann Bee"], "{opening}");
            assert_eq!(f.affiliations.len(), 1, "{opening} {:?}", f.affiliations);
            assert_eq!(f.affiliations[0].institution, "North University");
            assert!(f.abstract_.is_empty(), "{opening}");
            assert_eq!(
                said(&p.body).matches(there).count(),
                1,
                "{opening} in {}",
                said(&p.body)
            );
            // The class prints no date, a note does.
            let tex = tex_of(&p, "ieee");
            assert!(!tex.contains("original title page"), "{tex}");
            let date = !f.date.is_empty();
            assert_eq!(noted(&tex, "thanks{May 2026"), date, "{opening}");
        }
    }
}

#[test]
fn a_page_with_a_title_alone_and_its_text() {
    let p = one("#text(17pt)[*Doors*]\n\n$ a = c $\n\nSee (1), (2) and (P).");
    assert_eq!(words(&p.front.title), "Doors");
    assert!(said(&p.body).contains("See (1)"));
    let tex = tex_of(&p, "prb");
    assert!(!tex.contains("original title page"), "{tex}");
}

#[test]
fn a_note_at_the_title_says_whom_to_write_to() {
    for (note, who) in [
        ("Corresponding author: zoe.lark\\@north.example.edu", 1),
        ("Contact: #link(\"mailto:abee@north.example.edu\")", 0),
        ("Correspondence: bo.ek\\@north.example.edu.", 2),
        ("Correspondence: yli\\@north.example.edu", 3),
        ("yli\\@north.example.edu", 3),
    ] {
        let p = one(&format!("#align(center)[#text(17pt)[*Tags of Gates*]#footnote[{note}]\n\nAnn Bee, Zoë Lark, Bo Ek, Ying Li\n\nNorth University, Bern]\n\n*Abstract.* Gates fail, and we measured how many of them fail.\n\n= Intro\nThe town lies on a river."));
        let found: Vec<bool> = p.front.authors.iter().map(|a| a.email.is_some()).collect();
        let want: Vec<bool> = (0..4).map(|i| i == who).collect();
        assert_eq!(found, want, "{note}");
        assert!(p.front.authors[who].corresponding, "{note}");
        let tex = tex_of(&p, "elsevier");
        assert_eq!(tex.matches("north.example.edu").count(), 1, "{tex}");
    }
    // Set behind a heading, and nobody's address
    let p = one("#set heading(numbering: \"1.\")\n#align(center)[#heading(numbering: none)[Tags of Gates]#footnote[Contact: office\\@north.example.edu]\n\nAnn Bee, Zoë Lark\n\nNorth University, Bern]\n\n*Abstract.* Gates fail, and we measured how many of them fail.\n\n= Intro\nThe town lies on a river.");
    assert!(p.front.authors.iter().all(|a| a.email.is_none()));
    assert!(tex_of(&p, "elsevier").contains("office@north.example.edu"));
}

#[test]
fn a_line_below_the_title_that_counts_is_a_subtitle() {
    let p = one("#align(center)[#text(17pt)[*Tags of Gates*]\n\n#text(13pt)[Part II]\n\nAnn Bee\n\nNorth University, Bern]\n\n*Abstract.* Gates fail, and we measured how many of them fail.\n\n= Intro\nThe town lies on a river.");
    assert_eq!(words(&p.front.title), "Tags of Gates");
    assert_eq!(words(&p.front.subtitle), "Part II");
}

#[test]
fn a_heading_apart_from_the_sections_is_the_title() {
    for (above, title, below) in [
        (
            "",
            "#heading(numbering: none)[Doors]",
            "Suharto\n\nNorth University, Bern",
        ),
        (
            "May 2026\n\n",
            "#heading(numbering: none)[Tags of Gates]",
            "Ann Bee and Bo Ek",
        ),
        (
            "May 2026\n\n",
            "= Tags of Gates",
            "North University, Bern\n\nAnn Bee and Bo Ek",
        ),
    ] {
        let p = one(&format!("#set heading(numbering: \"1.\")\n#align(center)[{above}{title}\n\n{below}]\n\nGates fail.\n\n= Methods\nThe town lies on a river.\n\n= Results\nThe river is long."));
        let f = &p.front;
        assert!(
            ["Doors", "Tags of Gates"].contains(&words(&f.title).as_str()),
            "{title} {:?}",
            f.title
        );
        assert!(!f.authors.is_empty());
        assert_eq!(f.date.is_empty(), above.is_empty());
        assert!(
            said(&p.body).starts_with("Gates fail."),
            "{}",
            said(&p.body)
        );
    }
    // A chapter of its own above the text is no title.
    let p = one("#set heading(numbering: \"1.\")\n#heading(numbering: none)[Preface]\nAnn Bee asked me for this text, and I wrote it.\n\n= Methods\nThe town lies on a river.");
    assert!(p.front.authors.is_empty());
    assert!(said(&p.body).contains("Preface"));
}

#[test]
fn one_line_for_each_person_in_many_forms() {
    let homes = ["North College, Bern", "Kepler Observatory, Graz"];
    for (by, end) in [
        ("\\; ", ""),
        (": ", ""),
        (" at ", ""),
        (" (", ")"),
        (" – ", ""),
        (", ", ""),
    ] {
        for between in [" \\\n", "\n\n"] {
            let rows = [("Ann Bee", homes[0]), ("Rosa del Mar", homes[1])];
            let rows = rows.map(|(who, home)| format!("#text(12pt)[{who}]{by}{home}{end}"));
            let p = one(&format!("#align(center)[#text(17pt)[*Tags of Gates*]\n\n{}]\n\nGates fail.\n\n= Intro\nThe town lies on a river.", rows.join(between)));
            assert_eq!(
                names(&p.front),
                ["Ann Bee", "Rosa del Mar"],
                "{by:?}{between:?}"
            );
            for (author, home) in p.front.authors.iter().zip(homes) {
                let [one] = author.affiliations[..] else {
                    panic!("{by:?} {:?}", p.front);
                };
                let a = &p.front.affiliations[one];
                assert!(home.starts_with(&a.institution), "{by:?} {a:?}");
            }
            assert!(p.front.subtitle.is_empty(), "{by:?}");
        }
    }
    // What a journal says about the paper is nobody.
    let p = one("#text(17pt)[*Tags of Gates*]\n\nAnn Bee\n\nNorth College, Bern\n\nEditor: Eve Fox, South College\n\nFunding: Ann Bee: supported by the Bern Science Foundation\n\n*Abstract.* Gates fail, and we measured how many of them fail.\n\n= Intro\nThe town lies on a river.");
    assert_eq!(names(&p.front), ["Ann Bee"]);
    assert_eq!(p.front.affiliations.len(), 1);
}

#[test]
fn a_person_with_one_name() {
    for who in [
        "Ann Bee, Suharto, and Cid Dee\n\nNorth College, Bern",
        "#grid(columns: 3, [Ann Bee \\ North College], [Suharto \\ North College], [Cid Dee \\ North College])",
        "Ann Bee#footnote[bee\\@x.example] · Suharto#footnote[suharto\\@x.example] · Cid Dee#footnote[dee\\@x.example] \\ North College, Bern",
        "Ann Bee: North College, Bern\n\nSuharto: North College, Bern\n\nCid Dee: North College, Bern",
    ] {
        let p = one(&format!("#align(center)[#text(17pt)[*Tags of Gates*]\n\n{who}]\n\n*Abstract.* Gates fail, and we measured how many of them fail.\n\n= Intro\nThe town lies on a river."));
        assert_eq!(names(&p.front), ["Ann Bee", "Suharto", "Cid Dee"], "{who}");
        assert_eq!(p.front.affiliations.len(), 1, "{who} {:?}", p.front.affiliations);
    }
    let p = one("#align(center)[#text(17pt)[*Tags of Gates*]\n\nBy Suharto]\n\nGates fail.\n\n= Intro\nThe town lies on a river.");
    assert_eq!(names(&p.front), ["Suharto"]);
}

#[test]
fn text_near_the_edge_of_the_page_is_no_line_of_the_title_page() {
    let p = one("#set page(margin: (x: 1cm, y: 1cm))\n#set text(9pt)\n#set heading(numbering: \"1.\")\n#set math.equation(numbering: \"(1)\")\n#text(12pt)[*Tags of Gates*]\n\nSee @first and @second for the towns that shut their gates, and @third for those that never did so in all of the years of which we know anything at all from their own books.\n\n= One <first>\n$ a = b $ <second>\n\n= Two <third>\nThe town lies on a river.");
    assert_eq!(words(&p.front.title), "Tags of Gates");
    assert!(p.front.asides.is_empty(), "{:?}", p.front.asides);
    let tex = tex_of(&p, "prb");
    assert!(!tex.contains("original title page"), "{tex}");
}

#[test]
fn an_address_over_the_title_is_that_of_the_authors() {
    let page = |over: &str| {
        one(&format!("#text(12pt)[{over}]\n\n#text(26pt)[*Balance Test of the KITE Satellite*]\n\nPrepared by: Ann Bee\n\n9 March 2026\n\n= Executive Summary\nThe satellite stays inside its limits in all of the cases that we have tested.\n\n= Intro\nThe town lies on a river."))
    };
    let p = page("Kestrel Student Team, North College");
    assert_eq!(p.front.affiliations.len(), 1, "{:?}", p.front);
    assert_eq!(p.front.authors[0].affiliations, [0]);
    let p = page("Universität Grünau \\\n#text(11pt)[Fachbereich Mathematik und Informatik]");
    let home = &p.front.affiliations[0];
    let all = format!("{home:?}");
    assert!(
        all.contains("Grünau") && all.contains("Fachbereich"),
        "{all}"
    );
    // What kind of paper it is, is no address.
    for over in ["RESEARCH ARTICLE", "Technical Report"] {
        let p = page(over);
        assert!(p.front.affiliations.is_empty(), "{over} {:?}", p.front);
    }
}

#[test]
fn a_note_of_the_authors_over_the_abstract_is_no_part_of_it() {
    let p = one("#align(center)[#text(17pt)[*Tags of Gates*]\n\nAnn Bee#super[1] and Cid Dee#super[2]\n\n#super[1]Department of Physics, North College\\\n#super[2]School of Music, South College\n\n*Author Note*]\n\nAll of the data are available from the archive of the college. Study 2 was registered before it began, and we have no interests to declare. Correspondence concerning this article should be addressed to Cid Dee, School of Music, South College. Email: c.dee\\@south.example.org\n\n#align(center)[*Abstract*]\n\nGates fail, and we measured how many of them fail in a year.\n\n*Keywords:* gates, tags\n\n= Intro\nThe town lies on a river.");
    assert_eq!(p.front.abstract_.len(), 1, "{:?}", p.front.abstract_);
    let dee = &p.front.authors[1];
    assert_eq!(dee.email.as_deref(), Some("c.dee@south.example.org"));
    assert!(dee.corresponding);
}

#[test]
fn a_title_in_a_box_and_as_a_heading() {
    let p = one("#set heading(numbering: \"1.\")\n#block(width: 100%, inset: 8pt, fill: luma(240))[#align(center)[3 May 2026\n\n#heading(numbering: none, outlined: false)[Gates: A Short History]\n\nAnn Bee – North College\n\nCid Dee – South College]]\n\nGates fail.\n\n= Intro\nThe town lies on a river.");
    assert_eq!(words(&p.front.title), "Gates: A Short History");
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(words(&p.front.date), "3 May 2026");
}

#[test]
fn a_sentence_with_the_name_of_a_house_is_text() {
    for text in [
        "The Royal Observatory kept a lamp on its roof.",
        "The Hospital of Saint Anne gave its lamps away in 1901.",
    ] {
        let p = one(&format!("#align(center)[#text(17pt)[*Tags of Gates*]\n\nAnn Bee\\\nNorth College, Bern]\n\n{text}\n\n= Intro\nThe town lies on a river and has a market on every day but one."));
        assert_eq!(p.front.affiliations.len(), 1, "{:?}", p.front.affiliations);
        assert!(p.front.abstract_.is_empty());
        assert!(p.front.asides.is_empty(), "{:?}", p.front.asides);
    }
}

#[test]
fn the_authors_over_a_title_that_is_a_heading() {
    let p = one("#set heading(numbering: \"1.\")\n#align(center)[#smallcaps[Ann Bee] \\\n_Vision Team_ \\\n_Red Kite GmbH_ \\\n_Graz_ \\\n_Austria_\n\n#heading(numbering: none, outlined: false)[Fog: An Inventory]]\n\nOslo was dark until the first lamps came.\n\n= Intro\nThe town lies on a river and has a market on every day but one.");
    assert_eq!(words(&p.front.title), "Fog: An Inventory");
    assert_eq!(names(&p.front), ["Ann Bee"]);
    let home = &p.front.affiliations[0];
    assert_eq!(home.country.as_deref(), Some("Austria"), "{home:?}");
    // A preface below a title of its own is no title.
    let p = one("#set heading(numbering: \"1.\")\n#align(center)[#text(17pt)[*Fog Lamps*]\n\nAnn Bee]\n\n#heading(numbering: none)[Preface]\nOslo was dark until the first lamps came.\n\n= Intro\nThe town lies on a river and has a market on every day but one.");
    assert_eq!(words(&p.front.title), "Fog Lamps");
}

#[test]
fn a_subtitle_that_goes_on_from_the_title() {
    for line in [
        "and Other Problems",
        "with an Appendix on Hinges",
        "A Pilot Study",
    ] {
        let p = one(&format!("#align(center)[#text(17pt)[*Tags of Gates*] \\\n#text(12pt)[{line}]\n\nAnn Bee \\\nNorth College, Bern]\n\n*Abstract.* Gates fail, and we measured how many of them fail in a year.\n\n= Intro\nThe town lies on a river."));
        assert_eq!(words(&p.front.subtitle), line);
        assert_eq!(names(&p.front), ["Ann Bee"], "{line}");
        assert_eq!(p.front.affiliations.len(), 1, "{line}");
    }
}

#[test]
fn authors_side_by_side_below_a_heading() {
    let p = one("#set heading(numbering: \"1.\")\n#heading(numbering: none, outlined: false)[Salt Without Taste]\n\n#stack(dir: ltr, spacing: 2em, [Ann Bee \\ #text(9pt)[North College, Bern]], [Cid Dee \\ #text(9pt)[Red Kite GmbH, Graz]])\n\n#pad(x: 1.5cm)[Fog hides more than it covers. We counted boats in a harbour on foggy and on clear days for two years.]\n\n= Intro\nThe town lies on a river and has a market on every day but one.");
    assert_eq!(words(&p.front.title), "Salt Without Taste");
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(p.front.affiliations.len(), 2);
}

const TEXT: &str = "= Intro\nThe town lies on a river and has a market on every day but one.";

#[test]
fn a_note_below_the_name_that_the_template_knows() {
    let template = "#let paper(title: none, authors: (), body) = {\n  align(center, text(17pt)[*#title*])\n  for a in authors { par[#a.name \\ #a.place]; if \"funding\" in a [#text(9pt)[_Funding_: #a.funding]] }\n  body\n}";
    let p = with_template(template, &format!("#import \"template.typ\": paper\n#show: paper.with(title: [Fog Lamps], authors: ((name: \"Ann Bee\", place: \"North College, Oslo\", funding: [Supported by the Kite Fund, grant 6.]), (name: \"Cid Dee\", place: \"South College, Bern\")))\n{TEXT}"));
    let tex = tex_of(&p, "ieee");
    assert_eq!(tex.matches("Kite Fund").count(), 1, "{tex}");
}

#[test]
fn keywords_between_dots_are_printed_once() {
    let template = "#let paper(title: none, authors: (), keywords: (), body) = {\n  align(center)[#text(17pt)[*#title*]\n\n#authors.join(\", \")]\n  [*Keywords:* #keywords.join($dot$)]\n  body\n}";
    let p = with_template(template, &format!("#import \"template.typ\": paper\n#show: paper.with(title: [Fog Lamps], authors: (\"Ann Bee\", \"Cid Dee\"), keywords: (\"Fog\", \"Oil lamps\", \"Wicks\"))\n{TEXT}"));
    assert_eq!(keywords(&p.front), ["Fog", "Oil lamps", "Wicks"]);
    assert!(p.front.unplaced.is_empty(), "{:?}", p.front.unplaced);
}

#[test]
fn the_number_of_pages() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps*]\n\nAnn Bee]\n\nThis paper has #context counter(page).final().first() pages in all, and no more.\n\n{TEXT}\n#pagebreak()\nTwo.\n#pagebreak()\nThree."));
    let all = said(&p.body) + &said(&p.front.abstract_);
    assert!(all.contains("has 3 pages"), "{all}");
}

#[test]
fn a_note_in_a_letter_without_references() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps*#footnote[Read in Oslo.]]\n\nAnn Bee\\\nNorth College, Bern]\n\n{TEXT}"));
    let tex = tex_of(&p, "prl");
    assert!(tex.contains("nobibnotes"), "{tex}");
    assert!(tex.contains("Read in Oslo."), "{tex}");
}

#[test]
fn a_word_to_the_reader_is_no_place() {
    for line in ["Comments welcome.", "Please do not cite without permission"] {
        let p = one(&format!("#block(width: 100%, inset: 14pt)[\n#text(18pt, weight: \"bold\")[Fog Lamps]\n\n#grid(columns: (1fr, 1fr), text(9pt)[*Ann Bee* \\ North College, Bern], text(9pt)[*Cid Dee* \\ South College, Oslo])]\n#grid(columns: (1fr, 2fr), gutter: 1cm, [#text(9pt)[*Abstract.* We light lamps in the fog and count the ships that come home in a year of rain and of long nights at sea.\n\n*This version:* 7 June 2024 \\\n*{line}*\n\n#line(length: 100%)\n#text(8pt)[We thank the crew of the kite and the town of Oslo.]]], [\n{TEXT}\n])"));
        assert_eq!(p.front.affiliations.len(), 2, "{:?}", p.front.affiliations);
        let told = &p.front.asides;
        assert!(told.iter().any(|a| a == line), "{told:?}");
    }
    // Set as the text is, it may be its first sentence.
    let p = one("#align(center)[#text(17pt)[*Fog Lamps*]\n\nAnn Bee]\n\nComments are welcome.\n\nThe town lies on a river and has a market on every day but one.\n\n= Lamps\nThey hang over the gates.");
    assert!(said(&p.body).starts_with("Comments are welcome."));
}

#[test]
fn the_conference_in_the_middle_of_a_line() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps*]\n\nAnn Bee\\\nNorth College, Bern\n\n#text(8pt)[Accepted at the 9th Conference on Lamps at Sea (LAS '24), Oslo, 14–16 August 2024]]\n\n{TEXT}"));
    let tex = tex_of(&p, "acm-sigconf");
    let line =
        "\\acmConference[LAS '24]{9th Conference on Lamps at Sea}{14--16 August 2024}{Oslo}\n";
    assert!(tex.contains(line), "{tex}");
    assert!(tex.contains("\\acmYear{2024}"));

    let foot = |line: &str| {
        one(&format!("#set page(footer: context if counter(page).get().first() == 1 [#text(7pt)[© Ann Bee; licensed under CC-BY 4.0 \\ {line}]])\n#align(center)[#text(17pt)[*Fog Lamps*]\n\nAnn Bee\\\nNorth College, Bern]\n\n{TEXT}"))
    };
    let p = foot("Workshop on Small Lamps (WSL 2026). Article No. 17");
    let event = p.front.event.unwrap();
    assert_eq!(event.name, "Workshop on Small Lamps");
    assert_eq!(event.short, "WSL 2026");
    let p = foot("Journal of Lamps · DOI 10.1000/lamps.2024.7");
    assert_eq!(p.front.event.unwrap().doi, "10.1000/lamps.2024.7");
    for other in ["Data", "This article corrects"] {
        let p = foot(&format!("{other}: https://doi.org/10.1000/lamps.2024.7"));
        assert!(p.front.event.is_none_or(|e| e.doi.is_empty()), "{other}");
    }
}

#[test]
fn a_chapter_and_its_title() {
    for (line, title) in [
        ("CHAPTER THREE", "Chapter Three: Methods"),
        ("Kapitel 4", "Kapitel 4: Methods"),
        ("CHAPTER IV", "Chapter IV: Methods"),
    ] {
        let p = one(&format!(
            "#align(center)[#text(9pt)[{line}]\n\n#text(22pt)[Methods]\n\nAnn Bee]\n\n{TEXT}"
        ));
        assert_eq!(words(&p.front.title), title);
        assert!(p.front.asides.is_empty(), "{:?}", p.front.asides);
    }
}

#[test]
fn a_picture_beside_the_abstract() {
    let template = "#let paper(title: none, authors: (), toc: none, abstract: none, body) = {\n  align(center)[#text(17pt)[*#title*]\n\n#authors.join(\", \")]\n  box(width: 100%, inset: 8pt)[#grid(columns: (1.6fr, 1fr))[*ABSTRACT:* #abstract][#toc]]\n  body\n}";
    let picture = "#box(width: 90pt, height: 50pt, { place(line(end: (20pt, 5pt))); place(dx: 60pt, text(8pt)[NMe]) })";
    for below in ["\\ #text(8pt)[λ = 401 nm]", ""] {
        let p = with_template(template, &format!("#import \"template.typ\": paper\n#show: paper.with(title: [Fog Lamps], authors: (\"Ann Bee\", \"Cid Dee\"), toc: align(center)[{picture}{below}], abstract: [Lamps fail, and we measured how many of them fail in a year of rain.])\n{TEXT}"));
        assert_eq!(p.front.abstract_.len(), 1);
        let tex = tex_of(&p, "ieee");
        let (before, after) = tex.split_once("\\end{abstract}").unwrap();
        assert!(!before.contains("\\includegraphics"), "{tex}");
        assert!(after.contains("\\includegraphics"), "{tex}");
        assert_eq!(after.contains("401~nm"), !below.is_empty(), "{tex}");
    }
}

#[test]
fn a_german_subtitle_with_a_small_word() {
    let p = one(&format!("#set text(lang: \"de\")\n#align(center, text(17pt, weight: \"bold\")[Lampen im Nebel])\n#align(center, text(12pt)[Ergebnisse einer kleinen Studie mit neuen Dochten])\n#align(center)[Ann Bee#super[1] und Cid Dee#super[2] \\\n#text(9pt)[#super[1] Hochschule Bern · #super[2] MIT]]\n\n{TEXT}"));
    assert_eq!(
        words(&p.front.subtitle),
        "Ergebnisse einer kleinen Studie mit neuen Dochten"
    );
    assert_eq!(names(&p.front), ["Ann Bee", "Cid Dee"]);
    assert_eq!(houses(&p.front, 1), ["MIT"]);
}

#[test]
fn somebody_who_works_for_himself() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps*]\n\nAnn Bee#super[1], Cid Dee#super[2]\n\n#super[1] Freelance writer, Accra, Ghana \\\n#super[2] North College, Oslo, Norway]\n\n{TEXT}"));
    let tex = tex_of(&p, "ieee");
    assert!(
        tex.contains("A. Bee is a freelance writer, Accra, Ghana."),
        "{tex}"
    );
    assert!(tex.contains("C. Dee is with North College"), "{tex}");
}

#[test]
fn a_link_that_shows_no_address() {
    let template = "#let paper(title: none, authors: (), repo: none, body) = {\n  align(center)[#text(17pt)[*#title*]\n\n#authors.join(\", \")]\n  align(center, link(repo)[Code])\n  body\n}";
    let p = with_template(template, &format!("#import \"template.typ\": paper\n#show: paper.with(title: [Fog Lamps], authors: (\"Ann Bee\", \"Cid Dee\"), repo: \"https://example.org/lamps\")\n{TEXT}"));
    let tex = tex_of(&p, "ieee");
    let head = tex.split("\\maketitle").next().unwrap();
    assert!(
        head.contains("Code: \\url{https://example.org/lamps}"),
        "{tex}"
    );
    // Below the abstract
    let below = template.replace(
        "  align(center, link",
        "  [*Abstract.* Lamps fail, and we measured how many of them fail in a year of rain.]\n  align(center, link",
    );
    let p = with_template(&below, &format!("#import \"template.typ\": paper\n#show: paper.with(title: [Fog Lamps], authors: (\"Ann Bee\", \"Cid Dee\"), repo: \"https://example.org/lamps\")\n{TEXT}"));
    assert!(p.front.thanks.is_empty(), "{:?}", p.front.thanks);
    assert!(
        said(&p.body).contains("Code: https://example.org/lamps"),
        "{}",
        said(&p.body)
    );
    // The number says where to look.
    let template = template.replace("[Code]", "[ePrint: 2503.01234]");
    let p = with_template(&template, &format!("#import \"template.typ\": paper\n#show: paper.with(title: [Fog Lamps], authors: (\"Ann Bee\", \"Cid Dee\"), repo: \"https://example.org/abs/2503.01234\")\n{TEXT}"));
    assert!(p.front.thanks.is_empty(), "{:?}", p.front.thanks);
}

#[test]
fn authors_who_all_work_at_one_place() {
    let p = one(&format!("#set text(lang: \"fr\")\n#align(center)[#text(17pt)[*Lampes et brouillard*]\n\nAnn Bee, Cid Dee\n\nUniversité de Lille, France]\n\n{TEXT}"));
    let tex = tex_of(&p, "ieee");
    assert!(
        tex.contains("\\thanks{Université de Lille, France.}"),
        "{tex}"
    );
}

const LONG: &str = "Lamps fail in the rain, and nobody has counted how many of them fail in one year. We counted them in nine streets of a harbour town and found that the wick is to blame and not the rain that falls on it.";

/// How often some words are printed, not told.
fn count(tex: &str, part: &str) -> usize {
    let lines = tex.lines().filter(|l| !l.trim_start().starts_with('%'));
    lines.map(|l| l.matches(part).count()).sum()
}

#[test]
fn a_text_given_in_square_brackets_is_shorter_than_its_abstract() {
    let template = "#let paper(title: [], authors: (), places: (), date: none, abstract: [], body) = {\n  text(20pt, title)\n  v(0.4em)\n  text(11pt, authors.map(((n, a)) => [#n#super[#a]]).join(\", \", last: \" and \"))\n  v(0.2em)\n  text(8.5pt, for (i, a) in places.enumerate() [#super[#(i + 1)]#a \\ ])\n  v(0.6em)\n  text(8.5pt, date)\n  v(0.6em)\n  strong(abstract)\n  v(0.8em)\n  body\n}";
    let text = format!("#import \"template.typ\": paper\n#paper(title: [Fog Lamps in the Rain], authors: ((\"Ann Bee\", 1), (\"Cid Dee\", 2)), places: ([North College, Oslo, Norway], [South College, Lima, Peru]), date: [23 January 2025], abstract: [{LONG}])[\n  #include \"one.typ\"\n  #include \"two.typ\"\n]");
    let p = paper(&[
        ("paper.typ", &text),
        ("template.typ", template),
        ("one.typ", "= Intro\nThe town lies by the sea."),
        ("two.typ", "= Results\nNine streets were lit."),
    ]);
    assert_eq!(
        said(&p.body),
        "Intro\nThe town lies by the sea.\nResults\nNine streets were lit.\n"
    );
    let tex = tex_of(&p, "ieee");
    assert_eq!(count(&tex, "nobody has counted"), 1, "{tex}");
}

#[test]
fn a_title_page_drawn_by_a_call_in_the_text() {
    let template = "#let front(title, authors, summary) = {\n  align(center)[#text(14pt, title)\n#for a in authors [#text(10pt)[By #upper(a.name)] \\\n#text(9pt, style: \"italic\")[#a.address] \\\n#text(9pt)[#a.email]\n#v(3pt)]]\n  pad(x: 1.5em)[#align(center, smallcaps[Summary])\n#summary]\n}\n#let look(doc) = { set text(10pt); doc }";
    let p = with_template(template, &format!("#import \"template.typ\": *\n#show: look\n#front([Fog Lamps in the Rain], ((name: \"Ann Bee\", address: \"Department of Lamps, North College, Oslo, Norway\", email: \"ann@x.org\"), (name: \"Cid Dee\", address: \"School of Fog, South College, Tobermory PA75, U.K.\", email: \"cid@x.org\")), [{LONG}])\n\n{TEXT}"));
    let tex = tex_of(&p, "ieee");
    for once in [
        "nobody has counted",
        "Fog Lamps in the Rain}",
        "North College",
    ] {
        assert_eq!(count(&tex, once), 1, "{once}: {tex}");
    }
    assert!(said(&p.body).starts_with("Intro\n"), "{}", said(&p.body));
    // `U.K.` keeps its dot.
    assert_eq!(p.front.affiliations[1].country.as_deref(), Some("U.K."));
}

#[test]
fn an_abstract_headed_with_the_title_in_another_language() {
    let p = one(&format!("#set text(lang: \"fr\", size: 11pt)\n#align(center)[#upper(text(13pt, weight: \"bold\")[Lampes et brouillard\\ dans un port])\n\n#smallcaps[Ann Bee]#footnote[Université de Lille, #raw(\"ann@x.org\").]]\n#v(1.5em)\n#[\n#set text(9.5pt)\n#set par(first-line-indent: 0pt)\n*Résumé.* Les lampes tombent en panne sous la pluie, et personne ne les a comptées. Nous les avons comptées dans neuf rues d'un port, pendant une année entière.\n\n*Abstract (Lamps in the fog of a town).* {LONG}\n]\n\n{TEXT}"));
    for name in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        let tex = tex_of(&p, name);
        assert_eq!(
            count(&tex, "Lamps in the fog of a town"),
            1,
            "{name}: {tex}"
        );
        assert_eq!(count(&tex, "nobody has counted"), 1, "{name}: {tex}");
        assert_eq!(count(&tex, "personne ne les a"), 1, "{name}: {tex}");
    }
}

#[test]
fn a_second_title_that_only_the_page_shows_over_its_abstract() {
    let template = "#let paper(title: none, title-en: none, authors: (), abstract: none, abstract-en: none, body) = {\n  align(center)[#text(17pt)[*#title*]\n\n#authors.join(\", \")]\n  [*Zusammenfassung* \\ #abstract]\n  v(1em)\n  [*#title-en*]\n  v(0.5em)\n  text(style: \"italic\", abstract-en)\n  v(1em)\n  body\n}";
    let close = template.replace(
        "  [*#title-en*]\n  v(0.5em)\n  text(style: \"italic\", abstract-en)",
        "  text(style: \"italic\")[*#title-en* \\ #abstract-en]",
    );
    assert_ne!(close, template);
    for template in [template, close.as_str()] {
        let p = with_template(template, &format!("#set text(lang: \"de\")\n#import \"template.typ\": paper\n#show: paper.with(title: [Lampen im Regen], title-en: [Lamps in the rain of a harbour town], authors: (\"Ann Bee\",), abstract: [Lampen fallen im Regen aus, und niemand hat bisher gezählt, wie viele es in einem Jahr sind.], abstract-en: [{LONG}])\n{TEXT}"));
        for name in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
            let tex = tex_of(&p, name);
            assert_eq!(
                count(&tex, "Lamps in the rain of a harbour town"),
                1,
                "{name}: {tex}"
            );
            assert_eq!(count(&tex, "nobody has counted"), 1, "{name}: {tex}");
            if name == "lncs" {
                assert!(tex.contains("\\textbf{Lamps in the rain"), "{tex}");
            }
            let at = |t: &str| tex.find(t).unwrap();
            assert!(
                at("Lamps in the rain of") < at("nobody has counted"),
                "{tex}"
            );
        }
    }
}

#[test]
fn degrees_written_with_a_space() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps*]\n\nDr.-Ing. Ann Bee, Jörg Dee, M. Sc.\n\nNorth College, Oslo, Norway]\n\n{TEXT}"));
    assert_eq!(names(&p.front), ["Dr.-Ing. Ann Bee", "Jörg Dee, M. Sc."]);
    let tex = tex_of(&p, "elsevier");
    assert!(tex.contains("Jörg Dee, M. Sc."), "{tex}");
    let tex = tex_of(&p, "lncs");
    assert!(!tex.contains("M. S. J."), "{tex}");
    assert!(tex.contains("J. Dee"), "{tex}");
}

#[test]
fn a_chapter_whose_summary_has_a_label() {
    let template = "#let chapter(title: none, author: none, summary: none, epigraph: none, body) = {\n  align(right, text(20pt, title))\n  align(right, block(width: 60%, text(9pt, epigraph)))\n  block(inset: (left: 1em), stroke: (left: 1pt), text(9pt)[*Chapter summary.* #summary])\n  v(1em)\n  body\n}";
    let p = with_template(template, &format!("#import \"template.typ\": chapter\n#set document(author: \"Ann Bee\")\n#show: chapter.with(title: [Fog Lamps in the Rain], author: \"Ann Bee\", epigraph: [_Light it again._ \\ --- A keeper], summary: [{LONG}])\n\n#align(right)[Ann Bee \\ #text(9pt)[Department of Sociology, North College]]\n\n{TEXT}"));
    let tex = tex_of(&p, "ieee");
    assert_eq!(count(&tex, "nobody has counted"), 1, "{tex}");
    assert_eq!(count(&tex, "Light it again"), 1, "{tex}");
    assert_eq!(count(&tex, "Department of Sociology"), 1, "{tex}");
    assert_eq!(names(&p.front), ["Ann Bee"]);
    assert_eq!(p.front.affiliations.len(), 1);
    assert!(!said(&p.body).contains("Ann Bee"), "{}", said(&p.body));
}

#[test]
fn a_funding_note_that_typst_does_not_print() {
    let template = "#let paper(title: [], authors: (), places: (), thanks: none, abstract: [], body) = {\n  set page(columns: 2)\n  place(top, float: true, scope: \"parent\")[#align(center)[#text(16pt)[*#title*]#footnote(numbering: \"*\", thanks)\n\n#authors.map(((n, k)) => [#n#super(k)]).join[, ]\n\n#for (k, a) in places [#text(9pt)[#super(k) #a] \\ ]]\n*Abstract:* #abstract]\n  body\n}";
    let text = |thanks: &str| {
        format!("#import \"template.typ\": paper\n#paper(title: [Fog Lamps in the Rain], authors: ((\"Ann Bee\", \"1\"), (\"Cid Dee\", \"2\")), places: ((\"1\", [North College, Oslo, Norway (e-mail: {{ann, eve}}\\@x.org)]), (\"2\", [South College, Lima, Peru (e-mail: cid\\@x.org)])), thanks: [{thanks}], abstract: [{LONG}])[\n{TEXT}\n]")
    };
    let p = with_template(
        template,
        &text("This work was supported by the Harbour Fund, project HF-77."),
    );
    let tex = tex_of(&p, "ieee");
    // The page has only its mark; `tests/net.rs` checks that the words are told.
    assert!(
        !tex.lines()
            .any(|l| l.contains("HF-77") && !l.starts_with('%')),
        "{tex}"
    );
    assert!(
        p.warnings.iter().any(|w| w.contains("1 note")),
        "{:?}",
        p.warnings
    );
    assert!(!tex.contains("(e-mail: )"), "{tex}");
    assert!(tex.contains("cid@x.org"), "{tex}");
    // What the page hides of a person stays hidden.
    let p = with_template(template, &text("Ann Bee, write to secret\\@y.org."));
    assert!(!tex_of(&p, "ieee").contains("secret"));
}

#[test]
fn two_mails_behind_one_name() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps*]\n\nAnn Bee#footnote[North College, Oslo, Norway (#link(\"mailto:ann@x.org\")[ann\\@x.org], #link(\"mailto:office@x.org\")[office\\@x.org]).] and Cid Dee#footnote[South College, Lima, Peru (cid\\@x.org).]]\n\n{TEXT}"));
    for name in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        let tex = tex_of(&p, name);
        for mail in ["ann@x.org", "office@x.org", "cid@x.org"] {
            let printed = tex
                .lines()
                .any(|l| l.contains(mail) && !l.trim_start().starts_with('%'));
            assert!(printed, "{name} {mail}: {tex}");
        }
    }
}

#[test]
fn the_text_starts_below_a_small_abstract() {
    let p = one(&format!("#set text(10.5pt)\n#align(center)[#text(19pt)[Fog Lamps]\n\n#smallcaps[Ann Bee]]\n\n#par[#text(9.5pt)[#smallcaps[Abstract:] {LONG}]]\n#v(0.8em)\n\nOn the night of 4 November the lamp on the pier went out, and the keeper had taken no oil with him. He had, he said, something better.\n\nThe joke has been repeated in every history since.\n\n= The keepers\nThere were never many of them."));
    assert_eq!(p.front.abstract_.len(), 1, "{:?}", p.front.abstract_);
    assert!(
        said(&p.body).starts_with("On the night of 4 November"),
        "{}",
        said(&p.body)
    );
}

#[test]
fn a_note_that_speaks_of_both_authors() {
    let p = one(&format!("#text(20pt)[*Silence of Lamps*]\n\nProf. Dr. Ann Bee, LL.M. #h(1em) and #h(1em) Cid Dee#footnote[Ann Bee holds the chair of lamps at the University of Oslo; Cid Dee is a keeper and a research fellow at the same university. We are grateful to Eve Fay for checking the wicks.]\n\n*Abstract.* {LONG}\n\n{TEXT}"));
    assert!(
        p.front.affiliations.is_empty(),
        "{:?}",
        p.front.affiliations
    );
    for name in ["ieee", "acm-sigconf", "lncs"] {
        let tex = tex_of(&p, name);
        assert_eq!(count(&tex, "holds the chair of lamps"), 1, "{name}: {tex}");
        assert!(!tex.contains("with Ann Bee holds"), "{tex}");
    }
}

#[test]
fn an_author_with_his_town() {
    let p = one(&format!("#set text(lang: \"de\")\n#align(center)[#text(17pt)[*Lampen im Regen*]\n\nvon\n\nFriederike Löwenhaupt in Gießhübel]\n\n{TEXT}"));
    assert_eq!(names(&p.front), ["Friederike Löwenhaupt"]);
    let tex = tex_of(&p, "ieee");
    assert_eq!(count(&tex, "Gießhübel"), 1, "{tex}");
}

#[test]
fn a_short_name_in_letters_of_its_reader() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps*]\n\nAnn Bee#super[1], Σοφία Καραμπέτσου (Sofia Karampetsou)#super[2]\n\n#super[1] North College, Oslo, Norway \\\n#super[2] Heraklion Technical Campus, Crete, Greece]\n\n{TEXT}"));
    let tex = tex_of(&p, "ieee");
    let note = tex
        .lines()
        .find(|l| l.contains("\\thanks") && l.contains("Heraklion"));
    assert!(
        note.is_some_and(|l| l.contains("Sofia Karampetsou")),
        "{tex}"
    );
}

#[test]
fn a_note_behind_a_title_that_the_text_itself_sets() {
    let template = "#let front(title, authors, summary, note: none) = {\n  align(center)[#text(16pt, title)#if note != none [#footnote(numbering: \"*\", note)]\n\n#for a in authors [#text(10pt)[#a.name] \\ #text(9pt, style: \"italic\")[#a.address] \\ ]]\n  pad(x: 1.5em)[*Abstract.* #summary]\n}";
    let p = with_template(template, &format!("#import \"template.typ\": *\n#front([Fog Lamps in the Rain], ((name: \"Ann Bee\", address: \"North College, Oslo, Norway\"), (name: \"Cid Dee\", address: \"South College, Lima, Peru\")), [{LONG}], note: [This work was supported by the Harbour Fund, project HF-77.])\n\n*Lampes sous la pluie*\n\n*Résumé.* Les lampes tombent en panne sous la pluie, et personne ne les a comptées.\n\n{TEXT}"));
    let tex = tex_of(&p, "ieee");
    assert_eq!(count(&tex, "project HF-77"), 1, "{tex}");
    assert_eq!(count(&tex, "Lampes sous la pluie"), 1, "{tex}");
    assert_eq!(count(&tex, "nobody has counted"), 1, "{tex}");
}

#[test]
fn an_abstract_in_parts_has_no_second_title() {
    let template = "#let paper(title: none, authors: (), abstract: (), body) = {\n  align(center)[#text(17pt)[*#title*]\n\n#authors.join(\", \")]\n  heading(numbering: none)[Abstract]\n  for (name, part) in abstract [#heading(level: 3, numbering: none, name) #part]\n  body\n}";
    let p = with_template(template, &format!("#import \"template.typ\": paper\n#show: paper.with(title: [Fog Lamps], authors: (\"Ann Bee\",), abstract: ((\"Background\", [Lamps fail in the rain, and nobody has counted them.]), (\"Methods\", [We walked through nine streets of a harbour town for a year.]), (\"Results\", [The wick is to blame and not the rain that falls on it.])))\n{TEXT}"));
    let tex = tex_of(&p, "ieee");
    for part in ["nobody has counted", "nine streets", "The wick is to blame"] {
        assert_eq!(count(&tex, part), 1, "{part}: {tex}");
    }
}

#[test]
fn a_title_with_a_town_is_nobody() {
    for title in ["Fast Lookup in Cold", "Old Bridges in Lisbon"] {
        let p = one(&format!("#align(center)[#text(17pt)[{title}]\n\nAnn Bee \\ North College, Oslo, Norway]\n\n{TEXT}"));
        assert_eq!(words(&p.front.title), title);
        assert_eq!(names(&p.front), ["Ann Bee"]);
    }
}

#[test]
fn a_heading_title_with_a_note_behind_it() {
    let p = one(&format!("#align(center)[\n#heading(numbering: none, outlined: false)[Fog Lamps in the Rain]#footnote(numbering: \"*\")[Corresponding author: bee\\@x.org]\n\n3 May 2026\n\nAnn Bee, North College, Oslo, Norway\n]\n\n{TEXT}"));
    assert_eq!(words(&p.front.title), "Fog Lamps in the Rain");
    assert_eq!(p.front.authors[0].email.as_deref(), Some("bee@x.org"));
}

#[test]
fn a_second_abstract_beside_one_that_the_template_took() {
    let template = "#let paper(title: none, authors: (), abstract: none, second: none, body) = {\n  align(center)[#text(17pt)[*#title*]\n\n#authors.join(\", \")]\n  [*Résumé.* #abstract]\n  parbreak()\n  second\n  body\n}";
    for second in [
        "*Abstract / Lamps in the fog.* ",
        "#align(center)[*Lamps in the fog*]\n\n",
        "*Lamps in the fog*\n\n*Abstract.* ",
        "*Lamps in the fog*\n\n",
    ] {
        let p = with_template(template, &format!("#set text(lang: \"fr\")\n#import \"template.typ\": paper\n#show: paper.with(title: [Lampes et brouillard], authors: (\"Ann Bee\",), abstract: [Les lampes tombent en panne sous la pluie, et personne ne les a comptées dans les rues de la ville.], second: [{second}{LONG}])\n{TEXT}"));
        for name in ["ieee", "lncs"] {
            let tex = tex_of(&p, name);
            assert_eq!(count(&tex, "nobody has counted"), 1, "{second}: {tex}");
            assert_eq!(count(&tex, "Lamps in the fog"), 1, "{second}: {tex}");
            assert_eq!(count(&tex, "personne ne les a"), 1, "{second}: {tex}");
            let head = tex.split("\\end{abstract}").next().unwrap();
            assert!(head.contains("nobody has counted"), "{second}: {tex}");
        }
    }
}

#[test]
fn a_title_over_a_second_abstract_without_a_word() {
    let p = one(&format!("#set text(lang: \"es\")\n#align(center)[#text(17pt)[*Lámparas y niebla*]\n\nAnn Bee \\ North College, Oslo, Norway]\n\n*Resumen.* Las lámparas fallan bajo la lluvia y nadie las ha contado en las calles de la ciudad.\n\nSupported by the Harbour Fund (award HF-77).\n\n#align(center)[*Lamps in the Fog*]\n\n_{LONG}_\n\n{TEXT}"));
    let tex = tex_of(&p, "ieee");
    assert_eq!(count(&tex, "Lamps in the Fog"), 1, "{tex}");
    let at = |t: &str| tex.find(t).unwrap_or(0);
    assert!(at("Lamps in the Fog") < at("nobody has counted"), "{tex}");
    assert!(at("nadie las ha contado") < at("Lamps in the Fog"), "{tex}");
}

#[test]
fn a_motto_by_nobody_known() {
    for by in ["Anonymous, 1911", "A keeper"] {
        let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps*]\n\nAnn Bee \\ North College, Oslo, Norway]\n\n#align(right)[_The lamp is there when the ship sees it._ \\ --- {by}]\n\n*Abstract.* {LONG}\n\n{TEXT}"));
        assert!(!p.front.anonymous);
        assert_eq!(names(&p.front), ["Ann Bee"]);
        let tex = tex_of(&p, "ieee");
        assert_eq!(count(&tex, "when the ship sees it"), 1, "{by}: {tex}");
        assert_eq!(count(&tex, by), 1, "{by}: {tex}");
    }
}

#[test]
fn a_group_in_a_house_without_a_telling_name() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps*]\n\nAnn Bee#super[1], Cid Dee#super[2]\n\n#super[1] Speech Group, Fernhill Audio, Leeds, UK \\\n#super[2] North College, Oslo, Norway]\n\n{TEXT}"));
    let tex = tex_of(&p, "acm-sigconf");
    assert_eq!(count(&tex, "Fernhill Audio"), 1, "{tex}");
}

#[test]
fn a_second_title_that_looks_like_a_name() {
    let p = one(&format!("#set text(lang: \"pt\")\n#align(center)[#text(17pt)[*Pão sem sal*]\n\nDipl.-Ing. Ann Bee#footnote[North College, Oslo, Norway (e-mail: {{a.bee, c.dee}}\\@x.org).], Cid Dee#footnote[North College, Oslo, Norway (e-mail: {{a.bee, c.dee}}\\@x.org).]]\n\n*Resumo.* O pão precisa de sal para crescer devagar, mas um vale dispensa-o há muitos anos.\n\n_Palavras-chave:_ pão, sal\n\n*Bread Baked Without Salt*\n\n*Abstract.* {LONG}\n\n_Keywords:_ bread, salt\n\n{TEXT}"));
    assert_eq!(names(&p.front), ["Dipl.-Ing. Ann Bee", "Cid Dee"]);
    let tex = tex_of(&p, "ieee");
    let at = |t: &str| tex.find(t).unwrap_or(0);
    assert_eq!(count(&tex, "Bread Baked Without Salt"), 1, "{tex}");
    assert!(
        at("precisa de sal") < at("Bread Baked") && at("Bread Baked") < at("nobody has counted"),
        "{tex}"
    );
    assert!(!tex.contains("D.-I."), "{tex}");
    assert_eq!(p.front.authors[1].email.as_deref(), Some("c.dee@x.org"));
}

#[test]
fn support_in_other_words() {
    for line in [
        "Financial support came from the Northern Roads Agency (contract 2023-118).",
        "With support from the Harbour Trust.",
        "Mit Unterstützung der Stiftung Nordlicht.",
        "Avec le soutien financier de la Fondation du Port.",
    ] {
        let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps*]\n\nAnn Bee \\ North College, Oslo, Norway]\n\n#text(9pt)[{line}]\n\n*Abstract.* {LONG}\n\n{TEXT}"));
        let tex = tex_of(&p, "ieee");
        assert_eq!(count(&tex, line.trim_end_matches('.')), 1, "{tex}");
        assert_eq!(p.front.affiliations.len(), 1, "{:?}", p.front.affiliations);
    }
}

#[test]
fn a_country_with_a_dot_of_its_own() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps*]\n\nAnn Bee#super[1], Cid Dee#super[2]\n\n#super[1] North College, Hove, U.K. (ann\\@x.org) \\\n#super[2] South College, Lima, Peru. (cid\\@x.org)]\n\n{TEXT}"));
    let tex = tex_of(&p, "ieee");
    assert!(tex.contains("Hove, U.K. (e-mail"), "{tex}");
    assert!(tex.contains("Peru (e-mail"), "{tex}");
}

#[test]
fn the_word_before_a_line_of_addresses_is_told() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps*]\n\nAnn Bee-Hill#super[1], Cid Dee#super[1]\n\n#super[1] North College, Hove, Denmark\n\nE-mails: ann.bee\\@north.example.org (A.B.-H.), cid.dee\\@north.example.org (C.D.)]\n\n{TEXT}"));
    for name in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        let tex = tex_of(&p, name);
        assert!(tex.contains("E-mails"), "{name}: {tex}");
    }
}

/// Notes in links and emphasis, wherever they stand on the title page.
#[test]
fn a_note_inside_a_link_or_emphasis_is_a_note_of_the_title_page() {
    let forms = [
        "@#footnote[Zebra note here.]",
        "#link(\"https://a.example.org/x\")[@#footnote[Zebra note here.]]",
        "_@#footnote[Zebra note here.]_",
        "_#link(\"https://a.example.org/x\")[@#footnote[Zebra note here.]]_",
    ];
    let plain = [
        "Fog Lamps in Harbour Towns",
        "A Survey of Nine Winters",
        "Ann Bee",
        "North College, Hove, Denmark",
        "winter lamps",
    ];
    for form in forms {
        for at in 0..plain.len() {
            let mut own = plain.map(String::from);
            own[at] = form.replace('@', plain[at]);
            let [title, subtitle, author, place, keyword] = own;
            let p = one(&format!("#align(center)[#text(17pt)[*{title}*]\n\n#text(13pt)[{subtitle}]\n\n{author}#super[1], Cid Dee#super[1]\n\n#super[1] {place}]\n\n*Abstract.* {LONG}\n\n*Keywords:* fog, {keyword}, harbour\n\n{TEXT}"));
            for name in [
                "ieee",
                "acm-sigconf",
                "acm-large",
                "prl",
                "elsevier",
                "lncs",
            ] {
                let tex = tex_of(&p, name);
                let printed: Vec<&str> = tex.lines().filter(|l| !l.starts_with('%')).collect();
                let printed = printed.join("\n");
                let why = format!("{form} at {at} in {name}: {tex}");
                assert_eq!(count(&printed, "Zebra note here"), 1, "{why}");
                for (start, end) in [
                    ("\\title{", "\n"),
                    ("\\subtitle{", "\n"),
                    ("\\keywords{", "\n"),
                ] {
                    let line = printed.split(start).nth(1).unwrap_or_default();
                    let line = line.split(end).next().unwrap_or_default();
                    // These two print it where it stands.
                    let own = name == "lncs" && start != "\\title{"
                        || name.starts_with("acm") && start == "\\keywords{";
                    assert!(own || !line.contains("\\footnote{"), "{why}");
                }
            }
        }
    }
}

#[test]
fn a_note_in_the_middle_of_a_linked_title() {
    let p = one(&format!("#align(center)[#text(17pt)[*#link(\"https://a.example.org\")[Fog Lamps#footnote[Zebra note here.] in Harbour Towns]*]\n\nAnn Bee]\n\n*Abstract.* {LONG}\n\n{TEXT}"));
    for name in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        let tex = tex_of(&p, name);
        assert_eq!(count(&tex, "Zebra note here"), 1, "{name}: {tex}");
        assert!(!tex.contains("\\footnote{"), "{name}: {tex}");
    }
}

#[test]
fn notes_with_lists_in_keywords_of_acm_stay_out_of_the_bookmarks() {
    let paper = "#align(center)[#text(17pt)[*A Fine Title*]\\ Ann Ferrante]\n\n\
        *Abstract.* We say what we did, and why it matters to all readers of it.\n\n\
        *Keywords:* birds, trees#footnote[- one\n - two\n\n More of it.]\n\n= One\nText.";
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("paper.typ");
    std::fs::write(&file, paper).unwrap();
    let options = byetex_export::Options {
        journal: "acm".into(),
        ..Default::default()
    };
    let tex = byetex_export::export(&file, &options).unwrap().tex;
    let at = tex
        .find("\\keywords{")
        .unwrap_or_else(|| panic!("no keywords\n{tex}"));
    let words = &tex[at..tex[at..].find("\\maketitle").unwrap() + at];
    assert!(words.contains("\\texorpdfstring{\\footnote{"), "{words}");
    assert!(!words.trim_end().contains("\n\n"), "{words}");
}

/// The .tex without its comments.
fn printed(tex: &str) -> String {
    let lines: Vec<&str> = tex.lines().filter(|l| !l.starts_with('%')).collect();
    lines.join("\n")
}

/// Whether a note on the first page has this line of the old one.
fn noted(tex: &str, line: &str) -> bool {
    !tex.contains(&format!("page: {line}")) && printed(tex).replace('~', " ").contains(line)
}

const FIVE: [&str; 5] = ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"];

#[test]
fn whoever_a_name_is_together_with_is_an_author() {
    let template = "#let paper(title: none, author: none, others: (), house: none, note: none, abstract: none, body) = {\n  text(20pt)[#title]\n  block(stroke: (y: 1pt))[#strong(author)#if others.len() > 0 [ (WITH #others.join(\", \", last: \" AND \"))] \\ #house#if note != none [\\ _#(note)_]]\n  [*Abstract.* ]; abstract\n  parbreak()\n  body\n}";
    for (with, and) in [
        ("gemeinsam mit", "und"),
        ("joint work with", "and"),
        ("with", "and"),
        ("en collaboration avec", "et"),
        ("con", "y"),
    ] {
        let template = template.replace("WITH", with).replace("AND", and);
        let p = with_template(&template, &format!("#import \"template.typ\": paper\n#show: paper.with(title: [Fog Lamps in Harbour Towns], author: \"Ann Bee\", others: (\"Cid Öztürk-Dee\", \"Eva Fox\"), house: [Institute of Lamps, North University \\ #link(\"mailto:ann@x.org\")], note: [A shorter version was submitted for publication.], abstract: [{LONG}])\n{TEXT}"));
        assert_eq!(
            names(&p.front),
            ["Ann Bee", "Cid Öztürk-Dee", "Eva Fox"],
            "{with}"
        );
        assert_eq!(p.front.authors[0].email.as_deref(), Some("ann@x.org"));
        for name in FIVE {
            let tex = printed(&tex_of(&p, name));
            assert_eq!(count(&tex, "ann@"), 1, "{with} {name}: {tex}");
            assert!(
                tex.contains("shorter version was submitted"),
                "{name}: {tex}"
            );
        }
        let line = p.front.asides.iter().find(|a| a.contains("Eva Fox"));
        assert_eq!(line, None, "{with}");
        // Set by hand
        let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps in Harbour Towns*]\n\nAnn Bee ({with} Cid Öztürk-Dee {and} Eva Fox)\n\nInstitute of Lamps, North University, Oslo, Norway]\n\n*Abstract.* {LONG}\n\n{TEXT}"));
        assert_eq!(
            names(&p.front),
            ["Ann Bee", "Cid Öztürk-Dee", "Eva Fox"],
            "{with}"
        );
    }
}

#[test]
fn electronic_mail_is_nobody() {
    for label in [
        "Electronic mail:",
        "Electronic address:",
        "Author to whom correspondence should be addressed. Electronic mail:",
    ] {
        let p = one(&format!("#align(center)[*Fog Lamps in Harbour Towns*\n\nAnn Bee-Hill,#super[1,a)] Cid Dee,#super[2] and Eva Fox#super[1]\n\n#super[1]_Division of Lamps, North Institute of Technology, Hove, New York 12099, USA_\n\n#super[2]_Department of Fog, South University, 60100 Lima, Peru_\n\n(Dated: 17 August 2026)]\n\n#v(2em)\nRunning title: Fog lamps\n\n#super[a)] {label} annbeehill\\@x.org\n#pagebreak()\n\n#heading(numbering: none)[ABSTRACT]\n\n{LONG}\n\n#pagebreak()\n{TEXT}"));
        assert_eq!(
            names(&p.front),
            ["Ann Bee-Hill", "Cid Dee", "Eva Fox"],
            "{label}"
        );
        assert_eq!(
            p.front.authors[0].email.as_deref(),
            Some("annbeehill@x.org"),
            "{label}"
        );
        assert_eq!(homes(&p, 0).len(), 1, "{label}: {:?}", homes(&p, 0));
        assert_eq!(homes(&p, 2).len(), 1, "{label}: {:?}", homes(&p, 2));
    }
}

#[test]
fn a_number_in_a_note_keeps_its_link() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps in Harbour Towns*]\n\nAnn Bee\n\nInstitute of Lamps, North University, Oslo, Norway\n\nArXiv ePrint: #link(\"https://example.org/abs/2311.99999\")[2311.99999]]\n\n*Abstract.* {LONG}\n\n{TEXT}"));
    for name in FIVE {
        let tex = tex_of(&p, name);
        let link = "\\href{https://example.org/abs/2311.99999}{2311.99999}";
        assert!(printed(&tex).contains(link), "{name}: {tex}");
    }
}

#[test]
fn a_note_on_who_wrote_what_is_nobodys_own() {
    let p = one(&format!("#align(right)[_Ada Malaguzzi Bee_#footnote[Università degli Studi di Montelupo. Il contributo è frutto di una riflessione comune; i paragrafi 1 e 2 si devono a A. Malaguzzi Bee, i paragrafi 3 e 4 e l’appendice a D. Scogna-Betti.] \\ _Dario Scogna-Betti_#footnote[Biblioteca Capitolare di Montelupo.]]\n\n#text(19pt)[Libri a credito]\n\n*Abstract.* {LONG}\n\n{TEXT}"));
    assert_eq!(names(&p.front), ["Ada Malaguzzi Bee", "Dario Scogna-Betti"]);
    assert!(p.front.authors.iter().all(|a| a.note.is_none()));
    for name in FIVE {
        let tex = printed(&tex_of(&p, name));
        assert_eq!(count(&tex, "riflessione comune"), 1, "{name}: {tex}");
        assert!(!tex.contains("Bee: Il contributo"), "{name}: {tex}");
    }
}

#[test]
fn a_reference_tells_when_and_where_the_conference_is() {
    let foot = |line: &str| {
        format!("Permission to make digital or hard copies of part or all of this work for personal use is granted without fee. \\\n{line}© 2026 Copyright held by the owner/author(s).")
    };
    for (date, tail) in [
        ("March 2--3", "March 2--3, Hove, Norway"),
        ("June 30–July 2, 2026", "June 30–July 2, 2026, Hove, Norway"),
        ("2–3 March", "2–3 March, Hove, Norway"),
    ] {
        for own in [String::new(), format!("_LAMP '26, {tail}_ \\\n")] {
            let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps in Harbour Towns*]\n\nAnn Bee\\ North University \\ Oslo, Norway \\ ann\\@x.org]\n\n*Abstract.* {LONG}\n\n#text(8pt)[*ACM Reference Format:* \\\nAnn Bee. 2026. Fog Lamps in Harbour Towns. In _Proceedings of the 4th Workshop on Lamps (LAMP '26), {tail}._ #link(\"https://doi.org/10.0000/example.4417\")]\n\n#place(bottom, float: true, text(7pt)[{}])\n\n{TEXT}", foot(&own)));
            let tex = tex_of(&p, "acm-sigconf");
            let date = date.replace('–', "--").replace(", 2026", "");
            let line = format!("\\acmConference[LAMP '26]{{the 4th Workshop on Lamps}}{{{date}, 2026}}{{Hove, Norway}}\n");
            assert!(tex.contains(&line), "{line}{tex}");
            assert!(
                tex.contains("\\acmDOI{10.0000/example.4417}") && tex.contains("Year{2026}"),
                "{tex}"
            );
            let ieee = tex_of(&p, "ieee");
            for said in [
                "Hove, Norway",
                "Permission to make",
                "10.0000/example.4417",
                "4th Workshop",
            ] {
                assert!(ieee.contains(said), "{said}: {ieee}");
            }
        }
    }
}

#[test]
fn a_running_title_stays_one() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps in Harbour Towns*]\n\nAnn Bee\n\nInstitute of Lamps, North University, Oslo, Norway]\n\nRunning title: Foggy lamps\n\n*Abstract.* {LONG}\n\n{TEXT}"));
    for (name, command) in [
        ("acm-sigconf", "\\title[Foggy lamps]{"),
        ("lncs", "\\titlerunning{Foggy lamps}"),
        ("ieee", "page: Running title: Foggy lamps"),
    ] {
        let tex = tex_of(&p, name);
        assert!(tex.contains(command), "{name}: {tex}");
        assert_eq!(tex.matches("Foggy lamps").count(), 1, "{name}: {tex}");
    }
}

#[test]
fn addresses_at_the_end_go_to_their_authors() {
    for (head, mail) in [
        ("*Anschriften der Verfasser*", "E-Mail:"),
        ("*Authors’ addresses*", "Email:"),
        ("= Authors' addresses", ""),
    ] {
        let p = one(&format!("#text(16pt)[*Fog Lamps in Harbour Towns*]\n\nAnn Bee-Hill, Jörn Uwe Dee and Milena Škoda\n\n*Abstract.* {LONG}\n\n{TEXT}\n\n#line(length: 30%)\n\n{head}\n\nDr. Ann Bee-Hill, Institut für Lampen, Am Speicher 4, 00001 Langwedde. {mail} beehill\\@x.org\n\nProf. Dr. Jörn Uwe Dee, Institut für Ur- und Frühgeschichte, Universität Holm. {mail} dee\\@x.org\n\nMilena Škoda, Kreisarchäologie Holm. {mail} skoda\\@x.org"));
        assert_eq!(
            names(&p.front),
            ["Ann Bee-Hill", "Jörn Uwe Dee", "Milena Škoda"]
        );
        assert_eq!(
            homes(&p, 0),
            ["Institut für Lampen, Am Speicher 4, 00001 Langwedde"],
            "{head}"
        );
        assert_eq!(
            homes(&p, 1),
            ["Institut für Ur- und Frühgeschichte, Universität Holm"]
        );
        assert_eq!(p.front.authors[2].email.as_deref(), Some("skoda@x.org"));
        for name in FIVE {
            let tex = tex_of(&p, name);
            assert!(tex.contains("Speicher"), "{name}: {tex}");
            assert_eq!(count(&tex, "skoda@"), 1, "{name}: {tex}");
            assert!(!printed(&tex).contains("Anschriften"), "{name}: {tex}");
        }
    }
    // Printed by a template
    let template = "#let report(title: none, authors: (), doc) = {\n  text(16pt, strong(title))\n  par(authors.map(a => a.name).join(\", \"))\n  doc\n  line(length: 30%)\n  [*Anschriften der Verfasser*]\n  for a in authors { parbreak(); [#a.degree #a.name, #a.home. E-Mail: #a.mail] }\n}";
    let p = with_template(template, &format!("#import \"template.typ\": report\n#show: report.with(title: [Fog Lamps in Harbour Towns], authors: ((name: \"Ann Bee-Hill\", degree: \"Dr.\", home: \"Institut für Lampen, Am Speicher 4, 00001 Langwedde\", mail: \"beehill@x.org\"), (name: \"Jörn Dee\", degree: \"\", home: \"Lampenlabor, Universität Holm\", mail: \"dee@x.org\")))\n\n*Abstract.* {LONG}\n\n{TEXT}"));
    assert_eq!(
        homes(&p, 0),
        ["Institut für Lampen, Am Speicher 4, 00001 Langwedde"]
    );
    assert_eq!(homes(&p, 1), ["Lampenlabor, Universität Holm"]);
}

/// Dates, versions, numbers and what became of the paper: what a class has no
/// command for stands in a note on its first page.
#[test]
fn lines_about_the_paper_are_printed_in_every_class() {
    for line in [
        "September 2, 2025",
        "October 2023",
        "This version: March 2025",
        "Version du 17 janvier 2024",
        "(Dated: 17 August 2026)",
        "Preprint, version 2 – September 2022",
        "Preprint ITSM-23-07",
        "Work in progress. Comments welcome!",
        "Report no. 2025-03",
        "Discussion Paper 2024/11",
        "SU-ICS-2025-07",
        "This version: 3 October. First draft: February of the previous year.",
        "This chapter is based on a manuscript submitted for publication.",
        "Registered at the national trial registry, NCT-00000000, 4 February 2021",
        "Una versión anterior fue presentada en un congreso.",
        "Accepted version, 11th Workshop on Lamps in Unstructured Fog",
        "Received 9 March 2026; accepted 30 June 2026",
    ] {
        let p = one(&format!("#align(center)[#text(17pt)[*Fog Lamps in Harbour Towns*]\n\nAnn Bee\n\nInstitute of Lamps, North University, Oslo, Norway\n\n{line}]\n\n*Abstract.* {LONG}\n\n{TEXT}"));
        for name in
            FIVE.into_iter()
                .chain(["acm-large", "pnas", "nature", "springer-nature", "ams"])
        {
            let Some(journal) = find(name) else { continue };
            let tex = byetex_export::write::write(&p, journal).tex;
            let own = printed(&tex).to_lowercase().replace('~', " ");
            let bare = line.trim_matches(['(', ')', '.']).replace("Dated: ", "");
            for word in bare
                .to_lowercase()
                .split([' ', ',', ';', ':'])
                .filter(|w| w.len() > 1)
            {
                assert!(
                    own.contains(word) || word == "–",
                    "{line} in {name}, {word}: {tex}"
                );
            }
            assert!(
                !tex.contains("% From the original"),
                "{line} in {name}: {tex}"
            );
            let first = bare.split(' ').next().unwrap_or_default().to_lowercase();
            let twice = own.matches(&format!("{first} ")).count();
            assert!(
                first.len() < 5 || twice <= 1,
                "{line} twice in {name}: {tex}"
            );
        }
    }
}

#[test]
fn a_motto_with_its_source_on_the_right_is_printed() {
    let template = "#let review(title: none, author: none, abstract: [], motto: none, body) = {\n  text(18pt, title)\n  parbreak()\n  author\n  block(stroke: (y: .4pt), width: 100%, text(9pt)[*Abstract* --- #abstract])\n  if motto != none { align(right, block(width: 58%, { set align(left); set text(9.5pt); motto })) }\n  body\n}\n";
    let p = with_template(template, &format!("#import \"template.typ\": *\n#show: review.with(title: [The White Comma], author: [Ann Bee], abstract: [{LONG}], motto: [I put no comma I breathe\\\n and they will see where.\n #align(right)[É. Vaucresson, notebook VII]])\n\n= One\n{TEXT}"));
    for journal in FIVE {
        let tex = printed(&tex_of(&p, journal));
        let head = tex.find("{One}").unwrap();
        assert!(tex[..head].contains("I put no comma I breathe"), "{tex}");
        assert!(tex[..head].contains("Vaucresson, notebook VII"), "{tex}");
        assert!(tex[..head].contains("\\begin{quote}"), "{tex}");
    }
}

#[test]
fn a_meeting_is_not_announced_in_another_journal() {
    let p = one(&format!("#align(center)[#text(16pt)[*A Fine Title*]\n\nAnn Bee\n\nNorth University, Leeds, UK]\n\n#text(8pt)[SPADE '26, September 7--10, 2026, Lofthus, Norway]\n\n*Abstract.* {LONG}\n\n= One\n{TEXT}"));
    for journal in ["ieee", "elsevier", "lncs", "prl"] {
        let tex = tex_of(&p, journal);
        assert!(!printed(&tex).contains("SPADE"), "{tex}");
        assert!(tex.contains("page: SPADE"), "{tex}");
    }
    let tex = printed(&tex_of(&p, "acm-sigconf"));
    assert!(tex.contains("\\acmConference[SPADE '26]"), "{tex}");
}

#[test]
fn a_motto_makes_nobody_an_author() {
    let top = "#align(center)[#text(16pt)[*Fog Lamps*]]";
    let who = "#align(center)[Ann Bee \\\n North University, Leeds]";
    let motto = "#align(right)[_I put no comma I breathe \\\n and they will see where._ \\\n Edith Moor, notebook VII]";
    for page in [
        format!("{top}\n\n{motto}\n\n{who}\n\n*Abstract.* {LONG}"),
        format!("{top}\n\n{who}\n\n{motto}\n\n*Abstract.* {LONG}"),
        format!("{top}\n\n{who}\n\n*Abstract.* {LONG}\n\n{motto}"),
        format!("{motto}\n\n{top}\n\n{who}\n\n*Abstract.* {LONG}"),
    ] {
        let p = one(&format!("{page}\n\n= One\n{TEXT}"));
        assert_eq!(p.front.authors.len(), 1, "{page}");
        for journal in FIVE {
            let tex = printed(&tex_of(&p, journal));
            for line in ["I put no comma", "see where", "Edith Moor, notebook VII"] {
                assert_eq!(tex.matches(line).count(), 1, "{line} in {tex}");
            }
        }
    }
}

#[test]
fn running_text_of_the_author_is_never_only_told() {
    let prose = "The town lies on a river and has a market on every day but one. We came there by chance and stayed for eleven winters, long enough to see each lamp fail twice.";
    for text in [
        prose,
        "Water runs down and nobody ever asked it why.",
        "O lamp that never saw the sea \\\n teach me to wait as you do",
    ] {
        for shape in [
            "#emph[?]",
            "#align(right, block(width: 55%, text(9pt)[?]))",
            "#quote(block: true)[?]",
        ] {
            let text = shape.replace('?', text);
            let above = one(&format!("#align(center)[#text(16pt)[*Fog Lamps*]\n\nAnn Bee]\n\n{text}\n\n*Abstract.* {LONG}\n\n= One\n{TEXT}"));
            let template = "#let paper(summary: none, motto: none, body) = [#align(center)[#text(16pt)[*Fog Lamps*]\n\nAnn Bee]\n\n*Abstract.* #summary\n\n#motto\n\n#body]";
            let below = with_template(template, &format!("#import \"template.typ\": *\n#show: paper.with(summary: [{LONG}], motto: [{text}])\n\n= One\n{TEXT}"));
            for p in [above, below] {
                for journal in FIVE {
                    let tex = tex_of(&p, journal);
                    assert!(!tex.contains("From the original title page"), "{tex}");
                    assert!(!tex.contains("not in this file"), "{tex}");
                }
            }
        }
    }
}

#[test]
fn a_date_is_noted_once_and_a_running_foot_is_told() {
    let p = one(&format!("#set page(footer: [draft 4, 2026-07-30 #h(1fr) #context counter(page).display()/3])\n#align(center)[#text(16pt)[*Fog Lamps*]\n\nAnn Bee\n\nMarch 9, 2026]\n\nDate: 09 March 2026\n\n*Abstract.* {LONG}\n\n= One\n{TEXT}"));
    for journal in ["ieee", "lncs", "acm-sigconf"] {
        let tex = tex_of(&p, journal);
        assert!(tex.contains("page: draft 4, 2026-07-30 1/3"), "{tex}");
        let tex = printed(&tex);
        assert_eq!(tex.matches("March").count(), 1, "{tex}");
        assert!(!tex.contains("2026-07-30"), "{tex}");
    }
}

#[test]
fn an_epigraph_whose_author_stands_at_the_right() {
    let template = "#let chapter(title: none, author: none, summary: none, epigraph: none, body) = {\n  text(20pt, title)\n  parbreak()\n  author\n  block(inset: (y: 1em), stroke: (y: 1pt), text(9pt)[*Abstract.* #summary])\n  align(right, block(width: 60%, { set align(left); text(9pt, epigraph) }))\n  v(1em)\n  body\n}";
    for source in ["A. Keeper, notebook II", "--- A. Keeper, notebook II"] {
        let p = with_template(template, &format!("#import \"template.typ\": chapter\n#show: chapter.with(title: [Fog Lamps in the Rain], author: \"Ann Bee\", epigraph: [Light it again and see \\ where the ships have gone. #align(right)[{source}]], summary: [{LONG}])\n\n= Introduction\n{TEXT}"));
        assert_eq!(names(&p.front), ["Ann Bee"]);
        for journal in ["ieee", "acm-sigconf", "elsevier"] {
            let tex = tex_of(&p, journal);
            let start = tex
                .find("\\maketitle")
                .or(tex.find("\\end{frontmatter}"))
                .unwrap();
            let end = tex.find("\\section").unwrap();
            for part in ["Light it again", "ships have gone", "Keeper, notebook II"] {
                assert_eq!(count(&tex, part), 1, "{tex}");
                assert!(tex[start..end].contains(part), "{part}\n{tex}");
            }
            assert!(
                tex.contains("\\begin{quote}\nLight it again and see \\\\\n"),
                "{tex}"
            );
        }
    }
}

#[test]
fn a_draft_for_another_journal_is_told() {
    let p = one(&format!("#set page(header: [Revista de Gravitación y Campos, borrador septiembre de 2024])\n#align(center)[#text(16pt)[*Fog Lamps*]\n\nAnn Bee]\n\n*Abstract.* {LONG}\n\n= One\n{TEXT}"));
    for journal in FIVE {
        let tex = tex_of(&p, journal);
        assert!(!printed(&tex).contains("Revista"), "{tex}");
        assert!(
            tex.contains("% From the original title page: Revista"),
            "{tex}"
        );
    }
}

#[test]
fn a_hand_made_proceedings_page_is_told_line_by_line() {
    let p = one(&format!("#align(center)[#text(16pt)[*Fog Lamps*]\n\nAnn Bee\n\nNorth University, Leeds, UK]\n\n*Abstract.* {LONG}\n\n#text(8pt)[*ACM Reference Format:* \\ Ann Bee. 2026. Fog Lamps. In _Proceedings of the 4th Workshop on Lamps (LAMP '26), March 2--3, Tromsø, Norway._ #link(\"https://doi.org/10.0000/example.4417\")]\n#place(bottom, float: true, text(7pt)[Permission to make digital or hard copies of part or all of this work for personal or classroom use is granted without fee. \\ _LAMP '26, March 2--3, Tromsø, Norway_ \\ © 2026 Copyright held by the owner/author(s). \\ ACM ISBN 978-0-0000-0000-0/26/06 \\ https://doi.org/10.0000/example.4417])\n\n= One\n{TEXT}"));
    for journal in ["ieee", "prl", "elsevier", "lncs"] {
        let tex = tex_of(&p, journal).replace('‘', "'");
        for line in [
            "ACM Reference Format: Ann Bee",
            "Permission to make",
            "LAMP '26, March 2",
            "© 2026",
        ] {
            assert!(tex.contains(&format!("page: {line}")), "{line}: {tex}");
        }
        assert!(
            tex.contains("https://doi.org/10.0000/example.4417"),
            "{tex}"
        );
    }
    let tex = tex_of(&p, "acm-sigconf");
    assert!(
        !tex.contains("% From") && !tex.contains("not in this file"),
        "{tex}"
    );
    assert!(tex.contains("\\acmDOI{10.0000/example.4417}"), "{tex}");
}

#[test]
fn a_structured_abstract_is_no_motto() {
    let p = one(&format!("#align(center)[#text(16pt)[*Fog Lamps*]\n\nAnn Bee]\n\n#table(columns: 2, [*Question*], [Does walking barefoot at home change the risk of falling?], [*Results*], [Fourteen studies were included, and most of them found more falls.], [*Registration*], [EXREG 420250417.])\n\n*Keywords:* falls, socks\n\n= One\n{TEXT}"));
    let tex = tex_of(&p, "ieee");
    let at = tex.find("\\begin{abstract}").expect(&tex);
    assert!(tex[at..].contains("EXREG"), "{tex}");
    assert!(!tex.contains("begin{quote}"), "{tex}");
}

#[test]
fn where_it_was_published_is_told_and_so_is_a_bare_year() {
    for line in [
        "Published in Letters on Lamps (05/2026)",
        "Published as a conference paper at LAMPS 2026",
        "2026",
    ] {
        let p = one(&format!("#align(center)[#text(16pt)[*Fog Lamps*]\n\nAnn Bee\n\n{line}]\n\n*Abstract.* {LONG}\n\n= One\n{TEXT}"));
        for journal in ["ieee", "lncs"] {
            let tex = tex_of(&p, journal);
            assert!(tex.contains(&format!("page: {line}")), "{tex}");
        }
    }
}

#[test]
fn a_running_head_like_the_title_is_told() {
    let p = one(&format!("#align(center)[#text(16pt)[*Peanut paste at school in five towns*]\n\nAnn Bee]\n\nRunning head: Peanut paste at school\n\n*Abstract.* {LONG}\n\n= One\n{TEXT}"));
    let tex = tex_of(&p, "ieee");
    assert!(
        tex.contains("page: Running head: Peanut paste at school"),
        "{tex}"
    );
    assert!(!tex.contains("not in this file"), "{tex}");
}

#[test]
fn another_holder_of_the_rights_is_told_in_acm_too() {
    let p = one(&format!("#align(center)[#text(16pt)[*Fog Lamps*]\n\nAnn Bee]\n\n*Abstract.* {LONG}\n\n#place(bottom, text(7pt)[LAMP '26, March 2--3, 2026, Tromsø. \\ © 2026 Copyright held by the authors.])\n\n= One\n{TEXT}"));
    let tex = tex_of(&p, "acm-sigconf");
    assert!(
        tex.contains("page: © 2026 Copyright held by the authors"),
        "{tex}"
    );
}

#[test]
fn what_a_note_tells_is_no_place() {
    for (note, place) in [
        ("Associate Professor, Tasman Bay Faculty of Law. For generous comments on earlier drafts I thank Ngaire Willoughby and the participants of the Property Colloquium at Tasman Bay. Isla Roxburgh provided excellent research assistance. All mistakes are mine and, if registered, are now binding on everyone.", "Tasman Bay Faculty of Law"),
        ("Institut für Rechtsgeschichte, Universität Lüttmoor. Isla Roxburgh vom Institut für Gezeiten gab wichtige Anregungen. Der Beitrag gibt allein die Meinung der Verfasserin und nicht die des Ministeriums wieder.", "Institut für Rechtsgeschichte"),
        ("Faculté de droit, Université de Brévannes. Isla Roxburgh a dessiné les cartes au Centre de cartographie. Les erreurs qui subsistent sont les miennes.", "Faculté de droit"),
        ("Istituto di studi giuridici, Lorgo. Isla Roxburgh fornì un aiuto prezioso presso l’Archivio di Stato. Ogni errore resta mio.", "Istituto di studi giuridici"),
    ] {
        let mark = format!("#align(center)[#text(17pt)[*Silent Registers*]\n\nCordelia Oost#super[\\*]]\n\n*Abstract.* {LONG}\n\n#place(bottom, float: true, text(8pt)[#super[\\*] {note}])\n\n= One\n{TEXT}");
        let foot = format!("#align(center)[#text(17pt)[*Silent Registers*]\n\nCordelia Oost#footnote[{note}]]\n\n*Abstract.* {LONG}\n\n= One\n{TEXT}");
        let (_, talk) = note.split_once(". ").unwrap();
        let talk = talk.replace('’', "'");
        for text in [foot, mark] {
            let p = one(&text);
            assert_eq!(p.front.affiliations.len(), 1, "{:?}", p.front.affiliations);
            for journal in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
                let tex = tex_of(&p, journal);
                let start: String = talk.chars().take(12).collect();
                assert_eq!(tex.matches(talk.trim_end_matches('.')).count(), 1, "{start}: {tex}");
                assert!(tex.contains(place), "{tex}");
            }
        }
    }
}

#[test]
fn no_surname_is_halved() {
    let page = |header: &str, name: &str, more: &str| {
        one(&format!("#set page(header: context if here().page() > 1 [{header}])\n#align(center)[#text(17pt)[*Silent Registers*]\n\nIlse Bee#footnote[North College.] and {name}#footnote[South College.]]\n\n*Abstract.* {LONG}\n\n= One\n{TEXT}\n\n{more}\n#pagebreak()\n{TEXT}"))
    };
    for (header, name, more, short, family) in [
        // As the paper has it.
        (
            "I. Bee and T. Quiroga Lens",
            "Tomás Quiroga Lens",
            "",
            "T. Quiroga Lens",
            "Quiroga Lens",
        ),
        (
            "I. Bee and T. Q. Lens",
            "Tomás Quiroga Lens",
            "",
            "T. Q. Lens",
            "Lens",
        ),
        (
            "I. Bee and T. Martin Lens",
            "Tomás Martin Lens",
            "",
            "T. Martin Lens",
            "Martin Lens",
        ),
        (
            "Bee and Lens",
            "Tomás Quiroga Lens",
            "",
            "T. Q. Lens",
            "Lens",
        ),
        (
            "",
            "Rosa Maria Lens",
            "Part 2 is by R. Maria Lens.",
            "R. Maria Lens",
            "Maria Lens",
        ),
        (
            "",
            "Rosa Quiroga Lens",
            "Lens, R. Q.: Fog. Harbour Press.",
            "R. Q. Lens",
            "Lens",
        ),
        // Nobody knows.
        (
            "",
            "Néstor Yáñez de la Hoz",
            "",
            "N. Yáñez de la Hoz",
            "Yáñez de la Hoz",
        ),
        (
            "",
            "Ana K. Quiroga Lens",
            "",
            "A. K. Quiroga Lens",
            "Quiroga Lens",
        ),
        // Given names for sure.
        ("", "Rosa Maria Lens", "", "R. M. Lens", "Lens"),
        ("", "Rosa Quiroga K. Lens", "", "R. Q. K. Lens", "Lens"),
        ("", "Anna Petrovna Lens", "", "A. P. Lens", "Lens"),
    ] {
        let p = page(header, name, more);
        let tex = tex_of(&p, "lncs");
        assert!(
            tex.contains(&format!("\\authorrunning{{I. Bee and {short}}}")),
            "{short}: {tex}"
        );
        let tex = tex_of(&p, "ieee");
        assert!(tex.contains(&format!("{short} is with")), "{short}: {tex}");
        let p = one(&format!("#set page(header: context if here().page() > 1 [{}])\n#align(center)[#text(17pt)[*Silent Registers*]\n\n{name}, Ilse Bee and Cid Dee\n\nNorth College]\n\n*Abstract.* {LONG}\n\n= One\n{TEXT}\n\n{more}\n#pagebreak()\n{TEXT}", header.replace("Bee and ", "Bee, ")));
        let tex = tex_of(&p, "acm-sigconf");
        assert!(
            tex.contains(&format!("shortauthors}}{{{family} et al.}}")),
            "{family}: {tex}"
        );
    }
}

#[test]
fn a_place_with_small_words_stays_a_place() {
    for place in [
        "Северный технический университет, г. Полярногорск",
        "Pusat Kajian Usaha Kecil dan Menengah, Politeknik Nusa Karang",
        "Facultad de las Artes y las Ciencias aplicadas, Universidad de la Costa",
        "Laboratoire de physique appliquée et de chimie marine",
        "Institut für angewandte und theoretische Physik",
    ] {
        let p = one(&format!("#align(center)[#text(17pt)[*Silent Registers*]\n\nCordelia Oost#footnote[{place}.]]\n\n*Abstract.* {LONG}\n\n= One\n{TEXT}"));
        assert_eq!(p.front.affiliations.len(), 1, "{place}");
    }
}

#[test]
fn marks_and_addresses_in_cells_of_their_own() {
    let oxen = "Institute of Oxen, Northern College";
    let yaks = "Department of Yaks, University of Lorne";
    for (a, b) in [
        ("1", "2"),
        ("a", "b"),
        ("\\*", "†"),
        ("①", "②"),
        ("1)", "2)"),
        ("A", "B"),
    ] {
        let [x, y] = [a, b].map(|m| m.trim_end_matches(')'));
        let link = |m: &str| format!("[#link(\"mailto:{m}@x.org\")[{m}\\@x.org]]");
        for cells in [
            format!("#grid(columns: 2, [{a}], [{oxen}], [{b}], [{yaks}])"),
            format!("#grid(columns: 4, [#super[{a}]], [{oxen}], [#super[{b}]], [{yaks}])"),
            format!(
                "#grid(columns: 3, [{a}], [{oxen}], {}, [{b}], [{yaks}], {})",
                link("dahl"),
                link("smith")
            ),
            format!("#table(columns: 2, [{a}], [{oxen}], [{b}], [{yaks}])"),
            format!("#stack(stack(dir: ltr, [{a}], [{oxen}]), stack(dir: ltr, [{b}], [{yaks}]))"),
        ] {
            // The second author stands at the first place.
            let p = one(&format!("#align(center)[#text(17pt)[*Fog and Lamps*]\n\nAda Smith#super[{y}], Bo Dahl#super[{x}]]\n\n{cells}\n\n*Abstract.* {LONG}\n\n= One\n{TEXT}"));
            let tex = tex_of(&p, "ieee");
            assert!(
                tex.contains("A. Smith is with the Department of Yaks, University of Lorne"),
                "{cells}: {tex}"
            );
            assert!(
                tex.contains("B. Dahl is with the Institute of Oxen, Northern College"),
                "{cells}: {tex}"
            );
            if cells.contains("mailto") {
                assert!(
                    tex.contains("Lorne (e-mail: \\texttt{smith@x.org})"),
                    "{cells}: {tex}"
                );
            }
        }
    }
}

#[test]
fn marks_set_as_maths_are_marks() {
    let oxen = "Institute of Oxen, Northern College";
    let yaks = "Department of Yaks, University of Lorne";
    for (names_, a, b) in [
        (
            "Ada Smith $\"\"^(\"a\",*)$, Bo Dahl $\"\"^\"b\"$",
            "$\"\"^\"a\"$",
            "$\"\"^\"b\"$",
        ),
        (
            "$\"Ada Smith\"^(1,*)$, $\"Bo Dahl\"^2$",
            "$zws^1$",
            "$zws^2$",
        ),
        (
            "Ada $\"Smith\"^(a,*)$, Bo $\"Dahl\"^b$",
            "#super[a]",
            "#super[b]",
        ),
        (
            "Ada Smith$\"\"^bold(1)$, Bo Dahl$\"\"^#text(red)[2]$",
            "$\"\"^bold(1)$",
            "$\"\"^#text(red)[2]$",
        ),
    ] {
        let p = one(&format!("#text(16pt, weight: \"bold\")[Fog and Lamps: a relaxed approach]\n#v(6pt)\n#text(11pt)[{names_}]\n#v(2pt)\n#text(8.5pt)[\n{a} {oxen} \\\n{b} {yaks} \\\n]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
        assert_eq!(
            words(&p.front.title),
            "Fog and Lamps: a relaxed approach",
            "{names_}"
        );
        assert_eq!(names(&p.front), ["Ada Smith", "Bo Dahl"], "{names_}");
        assert_eq!(
            homes(&p, 0),
            ["Institute of Oxen, Northern College"],
            "{names_}"
        );
        assert_eq!(
            homes(&p, 1),
            ["Department of Yaks, University of Lorne"],
            "{names_}"
        );
    }
}

#[test]
fn a_heading_is_the_title_whatever_the_document_is_called() {
    let info = |t: &str| {
        format!("#set document(title: \"{t}\", author: (\"Ada Smith\", \"Bo Dahl\"))\n#set heading(numbering: \"1.1\")\n")
    };
    let title = "The Borrowed Drill. How Neighbours Become Helpers";
    let people = "*Ada Smith* and *Bo Dahl*\n\n#text(9pt)[Dr. Ada Smith, Institute of Oxen, Northern College, #link(\"mailto:smith@x.org\") \\\nBo Dahl, M.A., Department of Yaks, University of Lorne, #link(\"mailto:dahl@x.org\")]";
    for named in ["The Borrowed Drill", title, "thesis-final"] {
        for centered in [false, true] {
            let mut heading = format!("#heading(level: 1, numbering: none)[{title}]");
            if centered {
                heading = format!("#align(center)[{heading}]");
            }
            let p = one(&format!("{}{heading}\n\n{people}\n\n#heading(level: 2, numbering: none)[Abstract]\n{LONG}\n\n= One\n{PROSE}\n\n= Two\n{PROSE}", info(named)));
            assert_eq!(words(&p.front.title), title, "{named}");
            assert_eq!(names(&p.front), ["Ada Smith", "Bo Dahl"], "{named}");
            assert_eq!(homes(&p, 0), ["Institute of Oxen, Northern College"]);
            assert_eq!(homes(&p, 1), ["Department of Yaks, University of Lorne"]);
            assert_eq!(p.front.authors[1].email.as_deref(), Some("dahl@x.org"));
            assert!(!p.front.abstract_.is_empty(), "{named}");
        }
    }
}

#[test]
fn a_chapter_with_its_title_as_a_heading() {
    let text = format!("#set document(title: \"Nothing to Remark: Logbooks, 1861–1880\", author: \"Ada Smith\")\n#counter(heading).update(2)\n#set heading(numbering: \"1.1\")\n#show heading.where(level: 1): it => {{ v(2cm); text(16pt)[Chapter #counter(heading).display()]; v(2mm); text(22pt, it.body) }}\n\n= Nothing to Remark: Logbooks, 1861–1880\n\n#text(9pt)[_{LONG}_\n\n#h(1fr) Ada Smith, University of Lorne]\n\n{PROSE}\n\n== The first years\n{PROSE}\n\n== The circular\n{PROSE}\n\n#set heading(numbering: none)\n= Abbreviations\nL.B. is a logbook.");
    let p = one(&text);
    assert_eq!(
        words(&p.front.title),
        "Nothing to Remark: Logbooks, 1861–1880"
    );
    assert_eq!(names(&p.front), ["Ada Smith"]);
    assert_eq!(homes(&p, 0), ["University of Lorne"]);
    assert!(!p.front.abstract_.is_empty());
    let tex = tex_of(&p, "ieee");
    assert!(tex.contains("\\section{The first years}"), "{tex}");
    assert!(!tex.contains("Anonymous"), "{tex}");
}

#[test]
fn an_abstract_at_the_end_of_the_paper() {
    for word in ["*Summary.* ", "*Abstract:* ", "_Zusammenfassung._ "] {
        let p = one(&format!("#align(center)[#text(16pt)[A Lament Without Words]\n\n#smallcaps[Ada Smith]]\n\n{PROSE}\n\n= One\n{PROSE}\n\n= Conclusion\n{PROSE}\n\n#align(center)[\\* #h(1em) \\* #h(1em) \\*]\n\n#text(9pt)[{word}{LONG}]\n\n*Keywords:* lamps, fog"));
        assert!(
            words_of(&p.front.abstract_).starts_with(&LONG[..20]),
            "{word}"
        );
        assert_eq!(keywords(&p.front), ["lamps", "fog"], "{word}");
        assert!(!said(&p.body).contains(&LONG[..20]), "{word}");
    }
    // The last section of a paper is not its abstract.
    let p = one(&format!("#align(center)[#text(16pt)[A Lament Without Words]\n\n#smallcaps[Ada Smith]]\n\n= One\n{PROSE}\n\n= Summary\n{LONG}"));
    assert!(p.front.abstract_.is_empty());
    assert!(said(&p.body).contains("Summary"));
}

fn words_of(blocks: &[Block]) -> String {
    said(blocks)
}

const PROSE: &str = "The town lies on a river and has a market on every day but one. We came there by chance and stayed for eleven winters.";

#[test]
fn a_signature_below_the_paper_names_the_authors() {
    let place = "Institute of Oxen, Northern College, Norway";
    for (line, who) in [
        ("Ada Smith", vec!["Ada Smith"]),
        ("Ada Smith and Bo Dahl", vec!["Ada Smith", "Bo Dahl"]),
        ("Ada Smith e Bo Dahl", vec!["Ada Smith", "Bo Dahl"]),
        (
            "Ada Smith, Bo Dahl och Eva Fox",
            vec!["Ada Smith", "Bo Dahl", "Eva Fox"],
        ),
    ] {
        let known: Vec<String> = who.iter().map(|w| format!("\"{w}\",")).collect();
        for told in [
            "",
            &format!("#set document(author: ({}))\n", known.concat()),
        ] {
            // Below the abstract, and at the end
            for above in [true, false] {
                let signed = format!("#h(1fr) {line}, {place}");
                let (a, b) = match above {
                    true => (signed.as_str(), ""),
                    false => ("", signed.as_str()),
                };
                if told.is_empty() && !above {
                    continue; // Nobody says that these are the authors.
                }
                let p = one(&format!("{told}#text(17pt)[*Fog and Lamps*]\n\n*Abstract.* {LONG}\n\n{a}\n\n= One\n{PROSE}\n\n= Two\n{PROSE}\n\n{b}"));
                assert_eq!(names(&p.front), who, "{line} {told} {above}");
                for at in 0..who.len() {
                    assert_eq!(homes(&p, at), [place], "{line} {told} {above}");
                }
            }
        }
    }
}

#[test]
fn authors_and_subtitle_as_headings() {
    let sections = format!("= One\n{PROSE}\n\n= Two\n{PROSE}");
    let head = "#heading(level: 1, numbering: none)[Fog and Lamps]\n#heading(level: 2, numbering: none)[How a Town Learns to See]";
    let person = |n: &str| format!("#heading(level: 3, numbering: none)[{n}]\n");
    let (a, b) = (person("Ada Smith"), person("Bo Dahl"));
    let bio = "#heading(level: 1, numbering: none)[About the authors]\nAda Smith, PhD, Institute of Oxen, Northern College\n\nBo Dahl, Department of Yaks, University of Lorne, #link(\"mailto:dahl@x.org\")";
    let p = one(&format!(
        "{head}\n{a}{b}\n#block(fill: luma(240))[*Abstract* \\\n{LONG}]\n\n{sections}\n\n{bio}"
    ));
    assert_eq!(words(&p.front.title), "Fog and Lamps");
    assert_eq!(words(&p.front.subtitle), "How a Town Learns to See");
    assert_eq!(names(&p.front), ["Ada Smith", "Bo Dahl"]);
    assert_eq!(homes(&p, 0), ["Institute of Oxen, Northern College"]);
    assert_eq!(homes(&p, 1), ["Department of Yaks, University of Lorne"]);
    assert!(!said(&p.body).contains("About the authors"));
    // One name, and an abstract without its word
    let p = one(&format!("{head}\n{a}\n#pad(x: 1cm)[#text(9pt)[{LONG}]]\n\n*Keywords:* fog, lamps\n\n{sections}\n\nAda Smith, Institute of Oxen, Northern College"));
    assert_eq!(names(&p.front), ["Ada Smith"]);
    assert!(!p.front.abstract_.is_empty());
    // Two sections without numbers are no title and subtitle.
    let p = one(&format!("#text(17pt)[*Fog and Lamps*]\n\nAda Smith\n\n*Abstract.* {LONG}\n\n= Worms\n{PROSE}\n\n== Snails\n{PROSE}\n\n== Slugs\n{PROSE}"));
    assert_eq!(words(&p.front.title), "Fog and Lamps");
    assert!(said(&p.body).contains("Snails"));
}

#[test]
fn one_author_with_the_family_name_first() {
    for line in [
        "Aamodt-Reyes, Solveig#footnote[Institute of Oxen, Northern College]",
        "Aamodt-Reyes, Solveig#super[1]\n\n#super[1] Institute of Oxen, Northern College",
    ] {
        let p = one(&format!(
            "#text(17pt)[*Fog and Lamps*]\n\n{line}\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"
        ));
        assert_eq!(names(&p.front), ["Solveig Aamodt-Reyes"], "{line}");
        assert_eq!(homes(&p, 0), ["Institute of Oxen, Northern College"]);
    }
}

#[test]
fn a_chapter_below_a_cover_page_stays_a_section() {
    let p = one(&format!("#set document(title: \"Fog and Lamps with a Borrowed Drill\", author: \"Ada Smith\")\n#page[#text(22pt)[*Fog and Lamps with a Borrowed Drill*]\n\n#text(14pt)[Ada Smith]\n\nInstitute of Oxen, Northern College\n\n*Abstract*\\\n{LONG}]\n\n#set heading(numbering: \"1.1\")\n#counter(heading).update(3)\n= Fog and Lamps\n\n== Introduction\n{PROSE}\n\n== Methods\n{PROSE}"));
    let tex = tex_of(&p, "ieee");
    assert!(tex.contains("\\subsection{Introduction}"), "{tex}");
}

#[test]
fn a_mark_in_the_template_and_its_note_in_the_text() {
    let template = "#let paper(title: none, authors: (), abstract: none, body) = {\n  align(center)[#text(17pt)[*#title*]\\\n#grid(columns: (1fr,) * authors.len(), ..authors.map(a => [#a.name#if \"mark\" in a { super(a.mark) } \\ #a.place]))]\n  [*Abstract.* #abstract]\n  body\n}\n";
    let show = |note: &str| {
        format!("#import \"template.typ\": paper\n#show: paper.with(title: \"Fog and Lamps\", authors: ((name: \"Ada Smith\", place: \"Northern College\", mark: \"∗\"), (name: \"Bo Dahl\", place: \"University of Lorne\"), (name: \"Eva Fox\", place: \"University of Lorne\", mark: \"∗\")), abstract: [{LONG}])\n\n#footnote(numbering: \"*\")[{note}]\n#counter(footnote).update(0)\n\n= One\n{PROSE}")
    };
    let p = with_template(
        template,
        &show("Both authors contributed equally to this research."),
    );
    let equal: Vec<bool> = p
        .front
        .authors
        .iter()
        .map(|a| a.equal_contribution)
        .collect();
    assert_eq!(equal, [true, false, true]);
    for journal in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        let tex = tex_of(&p, journal);
        // REVTeX prints the same words once.
        let times = if journal == "prl" { 2 } else { 1 };
        assert_eq!(tex.matches("contributed equally").count(), times, "{tex}");
        assert!(!tex.contains("\\footnote{Both"), "{tex}");
    }
    let p = with_template(template, &show("We thank the town of Lorne for its lamps."));
    assert!(!tex_of(&p, "ieee").contains("\\footnote{We"));
}

#[test]
fn a_line_that_tells_of_each_author_in_turn() {
    let mail = |m: &str| format!("#link(\"mailto:{m}\")[{}]", m.replace('@', "\\@"));
    let (a, b) = (mail("ada@x.org"), mail("bo@y.org"));
    for (line, full) in [
        (format!("Smith: Institute of Oxen, Northern College, {a}. Dahl (corresponding author): {b}."), true),
        (format!("Smith: {a}. Dahl (corresponding author): University of Lorne, {b}."), false),
        (format!("A. Smith: Institute of Oxen, Northern College, {a} \\\n Dahl (corresponding author): {b}"), true),
        (format!("Smith: {a}; Dahl (Corresponding author): {b}"), false),
    ] {
        let p = one(&format!("#page[#align(center)[#text(18pt)[*Fog and Lamps*]\n#grid(columns: (1fr, 1fr), [Ada Smith \\ _Northern College_], [Bo Dahl \\ _University of Lorne for\\ the Study of Yaks_])\nMarch 2025\n\n*Abstract*]\n{LONG}\n#v(1fr)\n#line(length: 30%)\n#text(9pt)[{line}]]\n= One\n{PROSE}"));
        let home = match full {
            true => "Institute of Oxen, Northern College",
            false => "Northern College",
        };
        assert_eq!(names(&p.front), ["Ada Smith", "Bo Dahl"], "{line}");
        assert_eq!(homes(&p, 0), [home], "{line}");
        assert_eq!(homes(&p, 1).len(), 1, "{line}");
        assert!(homes(&p, 1)[0].contains("for the Study"), "{line}: {:?}", homes(&p, 1));
        assert_eq!(p.front.authors[0].email.as_deref(), Some("ada@x.org"));
        assert_eq!(p.front.authors[1].email.as_deref(), Some("bo@y.org"));
        assert!(p.front.authors[1].corresponding && !p.front.authors[0].corresponding, "{line}");
    }
}

#[test]
fn dates_of_a_paper_in_the_call_are_printed_once() {
    let p = with_template(
        "#let paper(title: none, date: (:), abstract: none, body) = {\n  text(17pt)[*#title*]\n  [\\ Ada Smith\\ ]\n  text(9pt)[Received: #date.received / Accepted: #date.accepted]\n  [\n\n*Abstract.* #abstract]\n  body\n}\n",
        &format!("#import \"template.typ\": paper\n#show: paper.with(title: \"Fog and Lamps\", date: (received: \"4 June 2024\", accepted: \"19 January 2025\"), abstract: [{LONG}])\n= One\n{PROSE}"),
    );
    for journal in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        let tex = tex_of(&p, journal);
        assert!(!tex.contains("4 June 2024, 19"), "{tex}");
        assert!(tex.contains("4 June 2024"), "{tex}");
    }
}

#[test]
fn a_note_on_the_author_does_not_count() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog and Lamps*]\n\nAda Smith#footnote(numbering: \"*\")[Associate Professor of Law. I am indebted to the town.]\n\nNorthern College]\n\n*Abstract.* {LONG}\n#counter(footnote).update(0)\n\n= One\nThe town.#footnote[First.] The lamps.#footnote[See note 1.]"));
    for journal in ["elsevier", "elsevier-3p"] {
        let tex = tex_of(&p, journal);
        assert!(tex.contains("reversenotenum"), "{tex}");
        assert!(
            tex.contains("\\end{frontmatter}\n\\setcounter{footnote}{0}"),
            "{tex}"
        );
    }
    let tex = tex_of(&p, "tufte");
    assert!(tex.contains("\\setcounter{footnote}{0}"), "{tex}");
}

#[test]
fn the_thesis_that_a_chapter_is_from_is_no_affiliation() {
    for line in [
        "Local Lamps and Global Fog, PhD thesis, University of Lorne (supervisor: Prof. E. Fox)",
        "#emph[Lampes locales], thèse de doctorat, Université de Lorne",
        "_Lampen im Nebel_, Dissertation, Universität Dornbach, 2024",
    ] {
        let p = one(&format!("#text(9pt)[Ada Smith \\ {line}]\n#v(1cm)\n#text(24pt)[*Fog and Lamps*]\n\n#text(9pt)[*Abstract.* {LONG}]\n\n= One\n{PROSE}"));
        assert_eq!(names(&p.front), ["Ada Smith"], "{line}");
        assert!(homes(&p, 0).is_empty(), "{line}: {:?}", homes(&p, 0));
        let tex = tex_of(&p, "ieee");
        assert_eq!(tex.matches("original title page: L").count(), 1, "{tex}");
    }
}

#[test]
fn authors_as_terms_and_a_title_in_a_table() {
    let terms = "/ Ada Smith#super[\\*]: Institute of Oxen, Northern College, smith\\@x.org\n/ Bo Dahl: Department of Yaks, University of Lorne\n\n#text(8pt)[#super[\\*] Autore corrispondente]";
    for title in [
        "#table(columns: 1fr, stroke: none, align: center, text(17pt)[*Fog and Lamps*])",
        "#align(center, text(17pt)[Fog and Lamps])",
    ] {
        let p = one(&format!(
            "{title}\n\n{terms}\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"
        ));
        assert_eq!(words(&p.front.title), "Fog and Lamps");
        assert_eq!(names(&p.front), ["Ada Smith", "Bo Dahl"]);
        assert_eq!(homes(&p, 0), ["Institute of Oxen, Northern College"]);
        assert_eq!(homes(&p, 1), ["Department of Yaks, University of Lorne"]);
        assert_eq!(p.front.authors[0].email.as_deref(), Some("smith@x.org"));
        assert!(p.front.authors[0].corresponding && !p.front.authors[1].corresponding);
    }
}

#[test]
fn a_date_in_any_language_is_no_part_of_an_address() {
    for date in [
        "12. marts 2025",
        "12 martie 2025",
        "12. ožujka 2025",
        "12 kovo 2025",
    ] {
        let p = one(&format!("#align(center)[#text(17pt)[*Fog and Lamps*]\n\nAda Smith#super[1], Bo Dahl#super[1]\n\n#text(9pt)[#super[1] Institute of Oxen, Northern College]]\n\n#align(center)[{date}]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
        assert_eq!(
            homes(&p, 0),
            ["Institute of Oxen, Northern College"],
            "{date}"
        );
        assert_eq!(words(&p.front.date), date);
    }
}

#[test]
fn a_mark_behind_a_name_with_its_place_on_one_line() {
    for line in [
        "- Ada Smith#super[\\*], Institute of Oxen, Northern College, smith\\@x.org",
        "Ada Smith#super[\\*], Institute of Oxen, Northern College",
        "Ada Smith#footnote(numbering: \"*\")[Corresponding author.], Institute of Oxen, Northern College",
    ] {
        let p = one(&format!("#align(center, text(17pt)[Fog and Lamps])\n\n{line}\n\n#text(8pt)[#super[\\*] Corresponding author]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
        assert_eq!(names(&p.front), ["Ada Smith"], "{line}");
        assert!(p.front.authors[0].corresponding, "{line}");
        assert_eq!(homes(&p, 0), ["Institute of Oxen, Northern College"]);
    }
}

#[test]
fn a_bare_summary_below_a_word_count() {
    let p = one(&format!("#align(center, text(17pt)[Fog and Lamps])\n\n#align(center)[Ada Smith, Bo Dahl]\n\n#align(center)[#text(9pt)[Word count: 5,210]]\n\n#pad(x: 1cm, emph[{LONG}])\n\n= One\n{PROSE}"));
    assert!(!p.front.abstract_.is_empty());
}

#[test]
fn a_motto_is_no_place_to_work_at() {
    let p = one(&format!("#align(center, text(17pt)[Fog and Lamps])\n\n#align(center)[Northern College, Oslo]\n\n#align(center)[Ada Smith and Bo Dahl]\n\n#align(right)[#text(9pt, style: \"italic\")[\"Nothing is late that is expected.\"]]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    assert_eq!(homes(&p, 0), ["Northern College, Oslo"]);
}

#[test]
fn a_subtitle_that_looks_like_a_name() {
    let p = one(&format!("#grid(columns: 1, row-gutter: 6pt, align: center, text(19pt)[*Fog and Lamps*], text(12pt)[Harbour Towns Awake])\n\n*Abstract:* {LONG}\n\n#align(center)[*Ada Smith* \\\nInstitute of Oxen, Northern College]\n\n= One\n{PROSE}"));
    assert_eq!(names(&p.front), ["Ada Smith"]);
    assert_eq!(words(&p.front.subtitle), "Harbour Towns Awake");
}

#[test]
fn a_row_of_names_over_a_row_of_addresses() {
    let (a, b) = (
        "Faculdade de Ciências, Universidade do Alto Rio, Portugal",
        "Vakgroep Deegkunde, Universiteit Oosterdam, The Netherlands",
    );
    for form in ["grid", "table"] {
        let p = one(&format!("#align(center, text(17pt)[Fog and Lamps])\n\n#{form}(columns: 3, align: center, [*Ada Smith*], strong[Bo Dahl], [Eva Fox], [{a}], [{b}], [{a}])\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
        assert_eq!(names(&p.front), ["Ada Smith", "Bo Dahl", "Eva Fox"]);
        for (at, home) in [a, b, a].into_iter().enumerate() {
            assert_eq!(homes(&p, at), [home], "{form} {at}");
        }
        // Four people in two such bands
        let p = one(&format!("#align(center, text(17pt)[Fog and Lamps])\n\n#{form}(columns: 2, stroke: none, [Ada Smith], [Bo Dahl], [{a}], [{b}], [Eva Fox], [Gil Hume], [{b}], [Northern College, Oslo])\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
        assert_eq!(
            names(&p.front),
            ["Ada Smith", "Bo Dahl", "Eva Fox", "Gil Hume"]
        );
        assert_eq!(homes(&p, 2), [b], "{form}");
        assert_eq!(homes(&p, 3), ["Northern College, Oslo"], "{form}");
    }
}

#[test]
fn who_answers_letters_in_one_word_is_nobody() {
    let p = one(&format!("#align(center, text(17pt)[Fog and Lamps])\n\n*Ada Smith*#super[\\*] --- Northern College, Oslo --- smith\\@x.org\n\n#text(8pt)[#super[\\*] Korrespondenzautorin]\n\n#text(12pt, weight: \"bold\")[Kurzfassung]\n\n{LONG}\n\n= One\n{PROSE}"));
    assert_eq!(names(&p.front), ["Ada Smith"]);
    assert!(p.front.authors[0].corresponding);
}

#[test]
fn by_alone_on_its_line_in_other_languages() {
    for word in ["door", "di", "av", "przez", "by"] {
        let p = one(&format!("#align(center, text(17pt)[FOG AND LAMPS])\n\n#align(center)[_{word}_ \\\nAda Smith, Bo Dahl \\\n#text(9pt)[Institute of Oxen, Northern College]]\n\n#text(8.5pt)[Dit werk werd gesteund door het Meelfonds.]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
        assert!(p.front.subtitle.is_empty(), "{word}");
        assert_eq!(names(&p.front), ["Ada Smith", "Bo Dahl"], "{word}");
        assert_eq!(
            homes(&p, 0),
            ["Institute of Oxen, Northern College"],
            "{word}"
        );
    }
}

#[test]
fn a_subtitle_with_an_article_is_nobody() {
    let p = one(&format!("#text(19pt, weight: \"bold\")[Makas Kulübesinde Kar]\n\n#text(12pt, style: \"italic\")[Bir Demiryolu Beklemeyi Öğreniyor]\n\n#align(center)[Mouse Laboratory, Lakeside Polytechnic, Canada]\n\n#align(center)[Ada Smith#super[\\*], Bo Dahl ve Eva Fox]\n\n#text(8.5pt)[#super[\\*] Sorumlu yazar]\n\n*Özet.* {LONG}\n\n= One\n{PROSE}"));
    assert_eq!(names(&p.front), ["Ada Smith", "Bo Dahl", "Eva Fox"]);
    assert!(p.front.authors[0].corresponding);
    assert_eq!(
        words(&p.front.subtitle),
        "Bir Demiryolu Beklemeyi Öğreniyor"
    );
}

#[test]
fn a_line_on_each_author_below_a_rule_is_not_printed_twice() {
    let p = one(&format!("#align(center, text(17pt)[*Fog and Lamps*])\n\n#align(center)[Ada Smith, Bo Dahl]\n\n*Abstract.* {LONG}\n\n*Keywords:* fog, lamps\n\n#line(length: 30%)\n#text(size: 10pt)[Smith: Institute of Oxen, Northern College, #link(\"mailto:smith@x.org\")[smith\\@x.org]. Dahl (corresponding author): Department of Yaks, University of Lorne.]\n\n= One\n{PROSE}"));
    assert_eq!(homes(&p, 0), ["Institute of Oxen, Northern College"]);
    assert_eq!(homes(&p, 1), ["Department of Yaks, University of Lorne"]);
    assert!(!said(&p.body).contains("Oxen"));
}

#[test]
fn a_name_with_the_family_name_first_is_no_subtitle() {
    let p = one(&format!("#align(center)[#text(16pt)[#upper[Lamps on the Old Quay]]]\n\n#align(center)[Smith, Ada]\n\n#align(center)[#text(9pt)[Dr. Ada Smith, PhD, Institute of Oxen, Northern College]]\n\n= One\n{PROSE}\n\n= Two\n{PROSE}\n\n= Abstract\n{LONG}"));
    assert!(p.front.subtitle.is_empty());
    assert!(names(&p.front)[0].ends_with("Ada Smith"));
}

#[test]
fn an_overview_with_a_colon_is_the_abstract() {
    let p = one(&format!("#align(center)[#text(16pt)[*Fog and Lamps*]]\n\n#align(center)[Ada Smith#super[\\*] (Institute of Oxen, Northern College)]\n\n#text(8pt)[#super[\\*] Korrespondierende Autorin]\n\nÜberblick: {LONG}\n\n*Stichwörter*: Wind; Rost\n\n= One\n{PROSE}"));
    assert!(!p.front.abstract_.is_empty());
    assert!(p.front.authors[0].corresponding);
}

#[test]
fn a_firm_that_somebody_is_with() {
    let p = one(&format!("#place(top, scope: \"parent\", float: true)[#align(center)[#text(20pt)[Fog and Lamps]\n\nAda Smith, _Student Member_, and Soo-Min Ryu]]\n\n#place(bottom, float: true)[#set text(8pt)\n#line(length: 35%)\nA. Smith is with the Institute of Oxen, Northern College (e-mail: smith\\@x.org).\n\nS.-M. Ryu is with Daehan Automation, Seoul.]\n\n*_Abstract_---{LONG}*\n\n= One\n{PROSE}"));
    assert_eq!(homes(&p, 1), ["Daehan Automation, Seoul"]);
}

#[test]
fn the_number_of_the_page_is_no_part_of_a_date() {
    let p = one(&format!("#set page(header: text(7pt, upper[Lamp Letters. Preprint version. Accepted May, 2024] + h(1fr) + context counter(page).display()))\n#align(center)[#text(20pt)[Fog and Lamps]\n\nAda Smith]\n\n#place(bottom, float: true)[#set text(8pt)\nManuscript received February 9, 2024; accepted May 21, 2024.]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    let tex = tex_of(&p, "ieee");
    assert!(
        tex.contains("MAY, 2024") && !tex.contains("2024 1"),
        "{tex}"
    );
}

#[test]
fn bold_lines_over_their_text_are_sections() {
    let head = "#align(center)[#text(17pt)[*Fog and Lamps*]]";
    let names_line = "#align(center)[Ada Smith, Bo Dahl \\ Northern College, Oslo]";
    let sections = [
        "*Early Lamps*\n\nThe town lies on a river.\n\n*Late Fog*\n\nThe town lies on a lake.",
        "*Early Lamps* \\\nThe town lies on a river.\n\n*Late Fog* \\\nThe town lies on a lake.",
    ];
    for text in sections {
        for summary in ["".to_string(), format!("*Abstract.* {LONG}")] {
            let p = one(&format!("{head}\n\n{names_line}\n\n{summary}\n\n{text}"));
            assert_eq!(names(&p.front), ["Ada Smith", "Bo Dahl"], "{text}");
            assert_eq!(homes(&p, 0), ["Northern College, Oslo"], "{text}");
            assert!(said(&p.body).contains("Early Lamps"), "{text}");
        }
        let p = one(&format!("{head}\n\n{text}"));
        assert!(names(&p.front).is_empty(), "{text}");
    }
    // People over a line on each of them are none.
    let p = one(&format!("{head}\n\n*Ada Smith* \\\nNorthern College, Oslo\n\n*Bo Dahl* \\\nSouthern College, Bergen\n\n*Abstract.* {LONG}\n\n{PROSE}"));
    assert_eq!(names(&p.front), ["Ada Smith", "Bo Dahl"]);
}

#[test]
fn a_line_behind_the_abstract_that_the_template_adds() {
    let template = "#let paper(title: none, authors: (), abstract: [], doc) = {\n  align(center)[#text(17pt, title) \\ #authors.join(\", \")]\n  [*Abstract.* #abstract]\n  context [Parts: #query(heading).map(h => h.body).join(\" and \"), all of them short.]\n  doc\n}\n";
    let p = one(&format!("{template}#show: paper.with(title: [Fog and Lamps], authors: (\"Ada Smith\",), abstract: [{LONG}])\n= One\n{PROSE}"));
    assert!(
        said(&p.front.abstract_).contains("Parts: One, all of them short."),
        "{:?}",
        p.front.abstract_
    );
}

#[test]
fn sentences_on_who_is_with_whom() {
    let head = "#place(top, scope: \"parent\", float: true)[#align(center)[#text(20pt)[Fog and Lamps]\n\nAda Smith, Bo Dahl and Soo-Min Ryu]]";
    let foot = |text: &str| {
        one(&format!("{head}\n\n#place(bottom, float: true)[#set text(8pt)\n{text}]\n\n*_Abstract_---{LONG}*\n\n= One\n{PROSE}"))
    };
    let first =
        "A. Smith and B. Dahl are with Lampworks, Oslo (e-mail: smith\\@x.org; dahl\\@x.org).";
    let second = "S.-M. Ryu is with Daehan Automation, Seoul (e-mail: ryu\\@d.kr).";
    let paid = "The work was paid by the town of Oslo.";
    let texts = [
        format!("{first}\n\n{second}"),
        format!("{first} \\\n{second}"),
        format!("{first} {second}"),
        format!("{first} \\\n{second} \\\n{paid}"),
        format!("{paid} {first} {second}"),
        format!("Received 3 May 2024. {first} {second}"),
    ];
    for text in texts {
        let p = foot(&text);
        assert_eq!(homes(&p, 0), ["Lampworks, Oslo"], "{text}");
        assert_eq!(homes(&p, 1), ["Lampworks, Oslo"], "{text}");
        assert_eq!(homes(&p, 2), ["Daehan Automation, Seoul"], "{text}");
        assert_eq!(
            p.front.authors[2].email.as_deref(),
            Some("ryu@d.kr"),
            "{text}"
        );
        for journal in ["ieee", "elsevier"] {
            let tex = tex_of(&p, journal);
            assert_eq!(tex.matches("Daehan").count(), 1, "{text}: {tex}");
        }
    }
}

#[test]
fn addresses_in_a_grid_find_their_authors() {
    let homes_of = |source: &str| {
        let p = one(&format!("#align(center)[#text(17pt)[*Fog and Lamps*]]\n\n{source}\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
        let front = &p.front;
        let all: Vec<String> = (0..front.authors.len())
            .map(|i| format!("{}: {}", front.authors[i].name, homes(&p, i).join("; ")))
            .collect();
        all.join(" | ")
    };
    let three = "[Ada Smith], [Bo Dahl], [Cleo Marsh]";
    let cases = [
        // One address under several names
        (format!("#grid(columns: 3, {three}, grid.cell(colspan: 3)[Northern College, Oslo])"),
         "Ada Smith: Northern College, Oslo | Bo Dahl: Northern College, Oslo | Cleo Marsh: Northern College, Oslo"),
        (format!("#grid(columns: 3, {three}, grid.cell(colspan: 2)[Northern College, Oslo], [University of Leeds])"),
         "Ada Smith: Northern College, Oslo | Bo Dahl: Northern College, Oslo | Cleo Marsh: University of Leeds"),
        (format!("#grid(columns: 3, {three}, [], [Northern College], [])"),
         "Ada Smith: Northern College | Bo Dahl: Northern College | Cleo Marsh: Northern College"),
        // Somebody without one
        (format!("#grid(columns: 3, {three}, [Northern College], [], [University of Leeds])"),
         "Ada Smith: Northern College | Bo Dahl:  | Cleo Marsh: University of Leeds"),
        // A house whose name could be somebody's
        (format!("#grid(columns: 3, {three}, [Northern College], [Lampworks], [University of Leeds])"),
         "Ada Smith: Northern College | Bo Dahl: Lampworks | Cleo Marsh: University of Leeds"),
        ("#table(columns: 2, stroke: none, [Ada Smith], [Northern College], [Bo Dahl], [Lampworks], [Cleo Marsh], [University of Leeds])".to_string(),
         "Ada Smith: Northern College | Bo Dahl: Lampworks | Cleo Marsh: University of Leeds"),
        ("#grid(columns: 2, [Ada Smith \\ smith\\@x.org], [Bo Dahl \\ dahl\\@y.org], [Northern College, Oslo], [Lampworks, Ghent])".to_string(),
         "Ada Smith: Northern College, Oslo | Bo Dahl: Lampworks, Ghent"),
        ("#table(columns: 2, stroke: none, [Ada Smith], table.cell(rowspan: 2)[Northern College], [Bo Dahl], [Cleo Marsh], [Lampworks, Ghent])".to_string(),
         "Ada Smith: Northern College | Bo Dahl: Northern College | Cleo Marsh: Lampworks, Ghent"),
        // Without a grid
        ("Ada Smith #h(1fr) Bo Dahl \\ Northern College #h(1fr) University of Leeds \\ Oslo #h(1fr) Leeds".to_string(),
         "Ada Smith: Northern College, Oslo | Bo Dahl: University of Leeds, Leeds"),
    ];
    for (source, want) in cases {
        assert_eq!(homes_of(&source), want, "{source}");
        assert_eq!(
            homes_of(&format!("#align(center)[{source}]")),
            want,
            "centred {source}"
        );
    }
}

#[test]
fn long_lists_of_who_is_with_whom() {
    let who = "Ada Smith, _Fellow, IEEE_, Bo Dahl, Soo-min Ryu, Eve Fox, and Cleo Marsh";
    let all = "Ada Smith, Bo Dahl, Soo-min Ryu, Eve Fox, and Cleo Marsh are with Lampworks, Oslo, Norway (e-mail: smith\\@x.org, dahl\\@x.org, ryu\\@x.org, fox\\@x.org, marsh\\@x.org).";
    let title = "#text(20pt)[Fog and Lamps";
    let rest = format!("*Abstract.* {LONG}\n\n= One\n{PROSE}");
    for source in [
        format!("#align(center)[{title}]\n\n{who}]\n\n#place(bottom, float: true)[#set text(8pt)\n{all}]"),
        format!("#align(center)[{title}]\n\n{who}]\n\n#place(bottom, float: true)[#set text(8pt)\nThe work was paid by the town. {all}]"),
        format!("#align(center)[{title}#footnote(numbering: \"*\")[{all}]]\n\n{who}]"),
        format!("#align(center)[{title}]\n\n{who}#footnote(numbering: \"*\")[{all}]]"),
    ] {
        let p = one(&format!("{source}\n\n{rest}"));
        assert_eq!(names(&p.front).len(), 5, "{source}");
        for at in 0..5 {
            assert_eq!(homes(&p, at), ["Lampworks, Oslo, Norway"], "{source}");
            assert!(p.front.authors[at].email.is_some(), "{source}");
        }
        let tex = tex_of(&p, "ieee");
        assert!(tex.contains("S.-M. Ryu"), "{tex}");
        assert_eq!(tex.matches("Lampworks").count(), 1, "{tex}");
    }
}

#[test]
fn houses_over_their_people() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog and Lamps*]]\n\nNorthern College \\ Ada Smith, Bo Dahl \\ Quay Institute \\ Cleo Marsh\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    assert_eq!(names(&p.front), ["Ada Smith", "Bo Dahl", "Cleo Marsh"]);
    assert_eq!(homes(&p, 0), ["Northern College"]);
    assert_eq!(homes(&p, 1), ["Northern College"]);
    assert_eq!(homes(&p, 2), ["Quay Institute"]);
    let p = one(&format!("#align(center)[#text(17pt)[*Fog and Lamps*] \\ by Ada Smith and Bo Dahl \\ from the University of Oslo]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    assert_eq!(homes(&p, 1), ["University of Oslo"]);
}

#[test]
fn names_alone_below_the_abstract() {
    for line in [
        "Pilar Echegaray, Ximena Ruvalcaba",
        "*Pilar Echegaray, Ximena Ruvalcaba*",
    ] {
        let p = one(&format!("#align(center)[#text(17pt)[*Snow on the Signal Box*]]\n\n*Abstract.* {LONG}\n\n#align(center)[{line}]\n\n= One\n{PROSE}"));
        assert_eq!(names(&p.front), ["Pilar Echegaray", "Ximena Ruvalcaba"]);
    }
    let p = one(&format!("#align(center)[#text(17pt)[*Snow on the Signal Box*]]\n\n*Abstract.* {LONG}\n\n#line(length: 30%)\n#text(8pt)[Hedda Lunde, Orchard University; Marek Zelny, Tidal Institute.]\n\n= One\n{PROSE}"));
    assert_eq!(names(&p.front), ["Hedda Lunde", "Marek Zelny"]);
    assert_eq!(homes(&p, 1), ["Tidal Institute"]);
}

#[test]
fn initials_tell_who_works_where() {
    for who in [
        "Hedda Lunde (HL), Marek Zelny (MZ), Suki Arai (SA)\n\nHL, SA: Orchard University; MZ: Tidal Institute",
        "Hedda Lunde, Marek Zelny, Suki Arai\n\n_Affiliations:_ (HL, SA) Orchard University \\ (MZ) Tidal Institute",
        "Hedda Lunde, Marek Zelny, Suki Arai\n\nH.L., S.A.: Orchard University. M.Z.: Tidal Institute.",
    ] {
        let p = one(&format!("#align(center)[#text(17pt)[*Fog and Lamps*]]\n\n{who}\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
        assert_eq!(names(&p.front), ["Hedda Lunde", "Marek Zelny", "Suki Arai"]);
        assert_eq!(homes(&p, 0), ["Orchard University"]);
        assert_eq!(homes(&p, 1), ["Tidal Institute"]);
        assert_eq!(homes(&p, 2), ["Orchard University"]);
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    }
}

#[test]
fn marks_may_be_a_range_and_dots_part_the_houses() {
    let p = one(&format!("#align(center)[#text(17pt)[*Fog and Lamps*]]\n\n#align(center)[Hedda Lunde#super[1–3] • Marek Zelny#super[2]\n\n#super[1]Orchard University • #super[2]Tidal Institute • #super[3]Quay College]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    assert_eq!(
        homes(&p, 0),
        ["Orchard University", "Tidal Institute", "Quay College"]
    );
    assert_eq!(homes(&p, 1), ["Tidal Institute"]);
}

#[test]
fn the_title_of_an_event_is_not_the_title_of_the_paper() {
    let p = with_template(
        "#let conf(title: [], authors: (), abstract: [], event: (:), body) = {\n  text(17pt, strong(title))\n  for a in authors [\\ #a.name, #a.affiliation]\n  [\\ #event.title (#event.short) \\ *Abstract.* #abstract]\n  body\n}\n",
        &format!("#import \"template.typ\": *\n#show: conf.with(title: [Fog and Lamps], authors: ((name: \"Hedda Lunde\", affiliation: [Orchard University]),), abstract: [{LONG}], event: (title: \"14th Workshop on Lamps\", short: \"WL\", year: 2025))\n\n= One\n{PROSE}"),
    );
    assert_eq!(words(&p.front.title), "Fog and Lamps");
}

#[test]
fn names_in_capitals_over_the_title() {
    let p = one(&format!("#text(10pt)[HEDDA LUNDE-ZELNY, SUKI ARAI]\n#v(.3em)\n#text(17pt)[La ruota che non gira]\n#v(-.4em)\n#text(12pt, style: \"italic\")[Acqua e tempo nei mulini di Valbrenta di Sotto]\n\n#block(inset: (left: 1.5cm))[*Sommario* -- {LONG}]\n\n= One\n{PROSE}"));
    assert_eq!(names(&p.front), ["HEDDA LUNDE-ZELNY", "SUKI ARAI"]);
    // One line that could be the name of a journal is nobody.
    let p = one(&format!("#text(10pt)[QUARTERLY LAMPS]\n#v(.3em)\n#text(17pt)[La ruota che non gira]\n\n#block(inset: (left: 1.5cm))[*Sommario* -- {LONG}]\n\n= One\n{PROSE}"));
    assert!(p.front.authors.is_empty(), "{:?}", names(&p.front));
}

#[test]
fn the_note_of_one_tells_where_all_of_them_work() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]]\n\n#align(center)[Hedda Lunde & Marek Zelny#footnote(numbering: \"*\")[We are grateful to Katerina Doe, who fed the ducks. Authors: Hedda Lunde, Orchard University (hl\\@example.org) & Marek Zelny, Tidal Institute (mz\\@example.org).]]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    assert_eq!(homes(&p, 0), ["Orchard University"]);
    assert_eq!(homes(&p, 1), ["Tidal Institute"]);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("hl@example.org"));
    assert_eq!(p.front.authors[1].email.as_deref(), Some("mz@example.org"));
    let note = words(p.front.authors[1].note.as_ref().unwrap());
    assert_eq!(note, "We are grateful to Katerina Doe, who fed the ducks.");
}

#[test]
fn a_note_behind_the_comma_belongs_to_the_name_before_it() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]]\n\nHedda Lunde,#super[1,2,]#footnote(numbering: \"*\")[Corresponding author: hl\\@example.org] Marek Zelny,#super[1] and Suki Arai#super[2]\n\n#super[1]Orchard University \\\n#super[2]Tidal Institute\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    let who: Vec<bool> = p.front.authors.iter().map(|a| a.corresponding).collect();
    assert_eq!(who, [true, false, false]);
    assert_eq!(p.front.authors[0].email.as_deref(), Some("hl@example.org"));
}

#[test]
fn a_sign_as_a_formula_is_a_mark() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]]\n\nHedda Lunde#super[1$dagger$], Marek Zelny#super[1$dagger$], Suki Arai#super[2]\n\n#super[1]Orchard University \\\n#super[2]Tidal Institute\n\n$dagger$ Equal contribution.\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    let who: Vec<bool> = p
        .front
        .authors
        .iter()
        .map(|a| a.equal_contribution)
        .collect();
    assert_eq!(who, [true, true, false]);
    assert!(!tex_of(&p, "acm-sigconf").contains("dagger"));
}

#[test]
fn a_second_id_is_a_second_place() {
    let p = with_template(
        "#let conf(title: [], authors: (), abstract: [], body) = {\n  text(17pt, strong(title))\n  parbreak()\n  authors.map(a => [#a.name#super(a.id.join(\",\"))]).join([, ])\n  parbreak()\n  for a in authors [#super(a.id.first())#a.affiliation \\ ]\n  [*Abstract.* #abstract]\n  body\n}\n",
        &format!("#import \"template.typ\": *\n#show: conf.with(title: [Fog and Lamps], authors: ((name: \"H. Lunde\", affiliation: [Orchard University, Oslo], id: (\"a\",)), (name: \"M. Zelny\", affiliation: [Tidal Institute, Leith], id: (\"b\",)), (name: \"V. Arai\", affiliation: [Arai & Partners Engineers, Cluj], id: (\"c\", \"b\"))), abstract: [{LONG}])\n\n= One\n{PROSE}"),
    );
    assert_eq!(homes(&p, 0), ["Orchard University, Oslo"]);
    assert_eq!(homes(&p, 2).len(), 2, "{:?}", homes(&p, 2));
    assert!(homes(&p, 2)[1].starts_with("Tidal Institute"));
}

#[test]
fn the_word_for_an_address_goes_with_it() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]]\n\n*Hedda Lunde*#footnote[Institut für Lampen, Universität Hallstedt, E-Mail: hl\\@example.org (Korrespondenz)] \\\n*Marek Zelny*#footnote[Forschungsstelle Nebel, Hochschule Neukirch, E-Mail: mz\\@example.org]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    assert!(p.front.authors[0].corresponding);
    assert!(!p.front.authors[1].corresponding);
    for at in 0..2 {
        assert!(!homes(&p, at)[0].contains("Mail"), "{:?}", homes(&p, at));
    }
}

#[test]
fn addresses_below_the_paper_in_the_order_of_the_names() {
    let paper = |who: &str| {
        one(&format!("#align(center)[#text(14pt)[FOG AND LAMPS]\n\n{who}]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}\n\n= Two\n{PROSE}\n\n#text(9pt)[\n  _Department of Lamps, Orchard University, Oslo, Norway_\n\n  _Dipartimento di Nebbia, Università di Montecavallo, Italy_\n\n  Email: `hedda.lunde@example.org`, `m.zelny@example.org`\n]"))
    };
    let p = paper("HEDDA LUNDE AND MAREK ZELNY");
    assert_eq!(
        homes(&p, 0),
        ["Department of Lamps, Orchard University, Oslo, Norway"]
    );
    assert_eq!(
        homes(&p, 1),
        ["Dipartimento di Nebbia, Università di Montecavallo, Italy"]
    );
    assert_eq!(
        p.front.authors[1].email.as_deref(),
        Some("m.zelny@example.org")
    );
    // Two places for three: nobody can tell, so the lines stay.
    let p = paper("HEDDA LUNDE, SUKI ARAI AND MAREK ZELNY");
    assert!(p.front.authors.iter().all(|a| a.affiliations.is_empty()));
    let tex = tex_of(&p, "ieee");
    assert_eq!(count(&tex, "Montecavallo"), 1, "{tex}");
}

#[test]
fn a_thesis_is_no_place_to_work_at() {
    let p = one(&format!("#align(right)[#text(9pt)[Hedda Lunde \\ _Lamps in the fog and their keepers_ \\ Universität Altenfurt]]\n\n#text(20pt)[*Bounding the Wick*]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    assert_eq!(homes(&p, 0), ["Universität Altenfurt"]);
    assert!(tex_of(&p, "ieee").contains("Lamps in the fog and their keepers"));
}

#[test]
fn only_the_one_with_the_star_is_to_be_written_to() {
    for note in [
        "#super[\\*] Corresponding author. \\\n_Email addresses:_ hl\\@example.org (H. Lunde), mz\\@example.org (M. Zelny)",
        "\\* Corresponding author. E-mail: hl\\@example.org (H. Lunde), mz\\@example.org (M. Zelny). This version: May 2024.",
    ] {
        let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]]\n\n#align(center)[Hedda Lunde#super[a], Marek Zelny#super[a,b,\\*], Suki Arai#super[c]\n\n#super[a]Orchard University \\\n#super[b]Tidal Institute \\\n#super[c]Quay College]\n\n*Abstract.* {LONG}\n\n#place(bottom, float: true)[#text(8pt)[{note}]]\n\n= One\n{PROSE}"));
        let who: Vec<bool> = p.front.authors.iter().map(|a| a.corresponding).collect();
        assert_eq!(who, [false, true, false], "{note}");
        assert_eq!(p.front.authors[0].email.as_deref(), Some("hl@example.org"));
        for journal in ["ieee", "prl", "lncs", "elsevier", "acm-sigconf"] {
            let tex = tex_of(&p, journal);
            assert!(count(&tex, "orresponding") < 2, "{journal}: {tex}");
        }
    }
}

#[test]
fn arguments_without_the_signs_over_their_letters() {
    let p = with_template(
        "#let vorlage(titel: [], autoren: (), zusammenfassung: [], schluesselwoerter: [], keywords-en: [], body) = {\n  text(17pt, strong(titel))\n  parbreak()\n  autoren.join([, ])\n  [\\ *Zusammenfassung:* #zusammenfassung \\ *Schlüsselwörter:* #schluesselwoerter \\ *Keywords:* #keywords-en]\n  body\n}\n",
        &format!("#import \"template.typ\": *\n#set text(lang: \"de\")\n#show: vorlage.with(titel: [Nebel und Lampen], autoren: (\"Hedda Lunde\",), zusammenfassung: [{LONG}], schluesselwoerter: [Nebel, Lampe], keywords-en: [fog, lamp])\n\n= Eins\n{PROSE}"),
    );
    assert_eq!(keywords(&p.front), ["Nebel", "Lampe"]);
}

#[test]
fn acm_prints_the_dates_and_the_colon_once() {
    let p = one(&format!("#align(center)[#text(15pt)[*FOG AND LAMPS:*] \\\n#text(12pt)[*A STUDY OF NINE STREETS*]\n\nHedda Lunde \\\nOrchard University]\n\n#text(8pt)[Received: 14 January 2025 \\ Accepted: 3 March 2025 \\ Published: 11 March 2025]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    let tex = tex_of(&p, "acm-sigconf");
    assert_eq!(count(&tex, "14 January 2025"), 1, "{tex}");
    assert_eq!(count(&tex, "11 March 2025"), 1, "{tex}");
    assert!(!tex.contains("LAMPS:"), "{tex}");
}

#[test]
fn the_dictionary_with_the_authors_has_the_title() {
    for args in [
        "meta: (title: [Fog and Lamps], authors: ((name: \"Hedda Lunde\", affiliation: [Orchard University]),)), venue: (title: \"14th Workshop on Lamps\", short: \"WL\"), abstract: [ABS]",
        "venue: (short: \"WL\", title: \"14th Workshop on Lamps\"), abstract: [ABS], meta: (title: [Fog and Lamps], authors: ((name: \"Hedda Lunde\", affiliation: [Orchard University]),))",
    ] {
        let args = args.replace("ABS", LONG);
        let p = with_template(
            "#let paper(meta: (:), abstract: [], venue: (:), body) = {\n  text(8pt)[#venue.title, #venue.short]\n  parbreak()\n  text(17pt, strong(meta.title))\n  parbreak()\n  for a in meta.authors [*#a.name* \\ #a.affiliation \\ ]\n  [*Abstract.* #abstract]\n  body\n}\n",
            &format!("#import \"template.typ\": *\n#show: paper.with({args})\n\n= One\n{PROSE}"),
        );
        assert_eq!(words(&p.front.title), "Fog and Lamps");
        assert_eq!(homes(&p, 0), ["Orchard University"]);
    }
}

#[test]
fn the_word_for_an_address_behind_a_full_stop() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde, Marek Zelny]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}\n\n#text(9pt)[\nHedda Lunde, Orchard University, Oslo, Norway. _E-mail address:_ hl\\@example.org\n\nMarek Zelny, Tidal Institute, Leith, UK. _E-mail address:_ mz\\@example.org\n]"));
    for (at, mail) in ["hl@example.org", "mz@example.org"].iter().enumerate() {
        assert!(!homes(&p, at)[0].contains("mail"), "{:?}", homes(&p, at));
        assert_eq!(p.front.authors[at].email.as_deref(), Some(*mail));
    }
}

#[test]
fn lines_of_an_address_are_parted_by_commas() {
    let p = with_template(
        "#let paper(title: [], authors: (), affiliations: (:), abstract: [], body) = {\n  text(17pt, strong(title))\n  parbreak()\n  for a in authors [#a.at(0) \\ #affiliations.at(a.at(1)) \\ ]\n  [*Abstract.* #abstract]\n  body\n}\n",
        &format!("#import \"template.typ\": *\n#show: paper.with(title: [Fog and Lamps], authors: ((\"Hedda Lunde\", \"no\"),), affiliations: (no: [Department of \\ Oxen \\ Northern College \\ Norway]), abstract: [{LONG}])\n\n= One\n{PROSE}"),
    );
    assert_eq!(
        homes(&p, 0),
        ["Department of Oxen, Northern College, Norway"]
    );
}

#[test]
fn an_orcid_behind_a_name_is_no_mark() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]]\n\n#align(center)[Hedda Lunde#super[1]#super[\\[0000-0001-2345-6789\\]], Marek Zelny#super[1,2]#super[\\[0000-0002-1825-0097\\]], Suki Arai#super[3]\n\n#super[1]Orchard University \\\n#super[2]Tidal Institute \\\n#super[3]Quay College]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    assert_eq!(homes(&p, 0), ["Orchard University"]);
    assert_eq!(homes(&p, 1), ["Orchard University", "Tidal Institute"]);
}

#[test]
fn one_address_for_three_goes_by_the_name() {
    let p = one(&format!("#place(top + center, scope: \"parent\", float: true)[#text(18pt)[Fog and Lamps]\n\nHedda B. Lunde, Marek Zelny, and Suki Arai]\n\n#place(bottom, float: true)[#set text(8pt)\nManuscript received February 2, 2023. _(Corresponding author: Hedda B. Lunde.)_\n\nH. B. Lunde and M. Zelny are with the Orchard University, Oslo, Norway (e-mail: hbl\\@example.org).\n\nS. Arai is with the Tidal Institute, Leith, UK.]\n\n*_Abstract_*--- *{LONG}*\n\n= One\n{PROSE}"));
    assert_eq!(p.front.authors[0].email.as_deref(), Some("hbl@example.org"));
    assert_eq!(count(&tex_of(&p, "prl"), "hbl@example.org"), 1);
}

const PLACES: &str = "#super[1]Orchard University \\\n#super[2]Tidal Institute, Leith, UK";

fn who_writes(p: &Paper) -> Vec<bool> {
    p.front.authors.iter().map(|a| a.corresponding).collect()
}

#[test]
fn a_letter_with_a_bracket_is_a_mark() {
    // As in the journals of the AIP, behind addresses with numbers.
    for (marks, note) in [
        (
            ["1,2", "1,a)"],
            "#super[a)]Author to whom correspondence should be addressed: mz\\@example.org",
        ),
        (
            ["1,2", "2a)"],
            "a) Author to whom correspondence should be addressed: mz\\@example.org",
        ),
    ] {
        let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde,#super[{}] and Marek Zelny#super[{}]\n\n{PLACES}\n\n#text(9pt)[(Dated: 11 November 2024) \\ {note}]]\n\n{LONG}\n\n= One\n{PROSE}", marks[0], marks[1]));
        assert_eq!(who_writes(&p), [false, true], "{note}");
        assert_eq!(homes(&p, 0).len(), 2, "{note}");
        assert_eq!(homes(&p, 1).len(), 1, "{note}");
        assert!(!tex_of(&p, "prl").contains("a)"), "{note}");
    }
}

#[test]
fn a_note_in_the_line_of_an_address() {
    for note in [
        "¶ Corresponding author",
        "#super[¶]Corresponding author",
        "¶Corresponding author",
    ] {
        let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde#super[1,¶], Marek Zelny#super[1,2]\n\n{PLACES} {note}]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
        assert_eq!(who_writes(&p), [true, false], "{note}");
        assert_eq!(
            homes(&p, 1),
            ["Orchard University", "Tidal Institute, Leith, UK"],
            "{note}"
        );
    }
}

#[test]
fn a_role_is_nobodys_whose_mark_the_page_does_not_show() {
    let p = with_template(
        "#let conf(title: [], authors: (), abstract: [], body) = {\n  align(center)[#text(17pt, strong(title))\n\n  #authors.map(a => [#a.name#super(a.mark)]).join([, ])\n\n  #super[1]Orchard University, Leith, UK \\ #super[2]Independent Researcher, Greece \\ ¶ Corresponding author]\n  [*Abstract.* #abstract]\n  body\n}\n",
        &format!("#import \"template.typ\": *\n#show: conf.with(title: [Fog and Lamps], authors: ((name: \"Hedda Lunde\", mark: [1,¶]), (name: \"Marek Zelny\", mark: [1,2]), (name: \"Suki Arai\", mark: [2])), abstract: [{LONG}])\n\n= One\n{PROSE}"),
    );
    assert_eq!(who_writes(&p), [true, false, false]);
}

#[test]
fn a_star_in_a_sentence_stays_a_formula() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde]\n\n*Abstract.* {LONG}\n\n*Notation.* The symbol $star$ in matrices stands for blocks.\n\n= One\n{PROSE}"));
    assert!(tex_of(&p, "prl").contains("symbol $\\star$ in"));
}

#[test]
fn llncs_marks_who_has_no_place_too() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde#super[1], Marek Zelny#super[2]\n\n#super[1]Orchard University, hl\\@example.org \\\n#super[2]mz\\@example.org]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    assert_eq!(homes(&p, 0), ["Orchard University"]);
    assert!(p.front.authors[1].affiliations.is_empty());
    let tex = tex_of(&p, "lncs");
    assert!(tex.contains("Hedda Lunde\\inst{1}"), "{tex}");
    assert!(tex.contains("Marek Zelny\\inst{2}"), "{tex}");
}

#[test]
fn where_the_full_version_is_stands_in_a_note() {
    let p = with_template(
        "#let lipics(title: [], authors: (), related: none, abstract: [], body) = {\n  text(17pt, strong(title))\n  parbreak()\n  for a in authors [*#a.name* \\ #a.affiliation \\ \\ ]\n  [*Abstract* #abstract]\n  parbreak()\n  [*Related Version* #related]\n  body\n}\n",
        &format!("#import \"template.typ\": *\n#show: lipics.with(title: [Fog and Lamps], authors: ((name: \"Hedda Lunde\", affiliation: [Orchard University]),), related: [A full version with all proofs is available at #link(\"https://example.org/full\")[`https://example.org/full`].], abstract: [{LONG}])\n\n= One\n{PROSE}"),
    );
    let tex = tex_of(&p, "lncs");
    let printed: Vec<&str> = tex.lines().filter(|l| !l.starts_with('%')).collect();
    let printed = printed.join("\n");
    assert_eq!(count(&printed, "with all proofs"), 1, "{tex}");
}

#[test]
fn small_initials_do_not_end_a_sentence() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde#super[1], María del Carmen Ruiz#super[2,\\*]\n\n#super[1]Orchard University \\\n#super[2]Tidal Institute\n\n#super[\\*]Corresponding author: ruiz\\@example.org (M. d. C. Ruiz)]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    assert_eq!(who_writes(&p), [false, true]);
    assert_eq!(count(&tex_of(&p, "prl"), "orresponding"), 1);
}

#[test]
fn an_institution_is_not_cut_at_a_conjunction() {
    for (place, parts) in [
        (
            "Laboratoire Paroles et Territoires, Université de Valmoncel",
            1,
        ),
        (
            "Institute for Law and School Reform, University of Leith",
            1,
        ),
        ("Department of Physics and Astronomy, Quay University", 1),
        ("Institut für Nebel und Lampen, Universität Hallstedt", 1),
        (
            "Instituto de Lengua y Escuela, Universidad de Sierra Alta",
            1,
        ),
        ("Centre for Schools and Colleges, University of Leith", 1),
        ("Museum and Archive of Fog, Leith", 1),
        (
            "School of Tides, Quay University and Institute of Fog, Orchard University",
            2,
        ),
    ] {
        let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde\n\n_{place}_]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
        let found = homes(&p, 0);
        assert_eq!(found.len(), parts, "{found:?}");
        if parts == 1 {
            assert_eq!(found, [place]);
        }
        let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde#footnote(numbering: \"*\")[Corresponding author: hl\\@example.org]#h(2em) Marek Zelny\n\n_{place}_]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
        if parts == 1 {
            assert_eq!(homes(&p, 0), [place]);
        }
    }
}

#[test]
fn a_surname_keeps_what_belongs_to_it() {
    for (name, short) in [
        ("Mehdi Ben Ayed", "M. Ben Ayed"),
        ("Salma Abu Nasser", "S. Abu Nasser"),
        ("Rachid Aït Ouali", "R. Aït Ouali"),
        ("Fatima Al-Zahra", "F. Al-Zahra"),
        ("Paolo Dalla Costa", "P. Dalla Costa"),
        ("Carmen de la Cruz", "C. de la Cruz"),
        ("Jan van der Meer", "J. van der Meer"),
        ("Gabriel García Márquez", "G. García Márquez"),
        ("Mary Beth Smith", "M. B. Smith"),
    ] {
        let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde#super[1], {name}#super[2]\n\n#super[1]Orchard University \\\n#super[2]Tidal Institute]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
        let tex = tex_of(&p, "ieee");
        assert!(tex.contains(&format!("{short} is with")), "{short}: {tex}");
    }
}

#[test]
fn elsevier_ends_no_address_with_a_comma() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde#super[1], Marek Zelny#super[2], Suki Arai#super[3]\n\n#super[1]Orchard University \\\n#super[2]Tidal Institute, 4021 Leith \\\n#super[3]Quay College, Oslo, Norway]\n\n*Abstract.* {LONG}\n\n*MSC codes.* 65N30, 76D07\n\n= One\n{PROSE}"));
    let tex = tex_of(&p, "elsevier");
    assert!(
        tex.contains("{op={}, organization={Orchard University}}"),
        "{tex}"
    );
    assert!(tex.contains("cp={}, city={4021 Leith}}"), "{tex}");
    assert_eq!(count(&tex, "={}"), 2, "{tex}");
    // The class would say `2000 MSC`.
    assert!(tex.contains("\\MSC[] 65N30"), "{tex}");
}

#[test]
fn notes_joined_by_the_class_have_no_full_stop_before_the_semicolon() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde#super[1,†], Marek Zelny#super[2,†], Suki Arai#super[2]\n\n#super[1]Orchard University \\\n#super[2]Tidal Institute\n\n#super[†]Equal contribution. \\\nhl\\@example.org]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    let tex = tex_of(&p, "prl");
    assert!(
        tex.contains("\\altaffiliation{Equal contribution}\n\\email{hl@"),
        "{tex}"
    );
    // The class prints the note once if it reads alike for both.
    assert_eq!(
        count(&tex, "\\altaffiliation{Equal contribution}"),
        2,
        "{tex}"
    );
}

#[test]
fn a_running_head_is_not_cut_before_and() {
    let p = one(&format!("#set text(lang: \"fr\")\n#align(center)[#text(17pt, weight: \"bold\")[La liaison facultative après « est » et « pas » chez des locuteurs de Franche-Comté]\n\nHedda Lunde\n\n_Laboratoire Paroles et Territoires, Université de Valmoncel_]\n\n*Résumé.* {LONG}\n\n= Un\n{PROSE}"));
    let tex = tex_of(&p, "lncs");
    let head = tex
        .lines()
        .find(|l| l.starts_with("\\titlerunning"))
        .unwrap();
    assert!(head.contains("pas"), "{head}");
}

#[test]
fn the_parts_of_a_series_stay_in_one_line() {
    let p = one(&format!("#block(fill: luma(240), inset: 14pt, width: 100%)[\n  #text(9pt)[WORKING PAPER · MIGRATION AND HOUSEHOLDS · No. 2024/17]\n  #v(.4em)\n  #text(18pt, weight: \"bold\")[What remittances buy]\n  #v(.8em)\n  #grid(columns: (1fr, 1fr), [*Hedda Lunde* \\ Orchard University], [*Marek Zelny* \\ Tidal Institute])\n]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    let tex = tex_of(&p, "ieee");
    assert!(
        tex.contains("WORKING PAPER · MIGRATION AND HOUSEHOLDS · No. 2024/17"),
        "{tex}"
    );
}

#[test]
fn people_with_their_places_between_semicolons() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]]\n\n#align(center)[Hedda Lunde, Orchard University; Marek Zelny, Tidal Institute]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    assert_eq!(names(&p.front), ["Hedda Lunde", "Marek Zelny"]);
    assert_eq!(homes(&p, 0), ["Orchard University"]);
    assert_eq!(homes(&p, 1), ["Tidal Institute"]);
}

#[test]
fn notes_about_the_paper_do_not_hang_on_the_first_author() {
    let page = |more: &str| {
        one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde#super[1], Marek Zelny#super[2]\n\n#super[1]Orchard University \\\n#super[2]Tidal Institute\n\n{more}]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"))
    };
    let tex = tex_of(&page("_Dedicated to the keepers of the lamps_"), "prl");
    assert!(
        tex.contains("\\date[\\emph{Dedicated to the keepers of the lamps}]{}"),
        "{tex}"
    );
    assert_eq!(count(&tex, "Dedicated"), 1, "{tex}");
    // The date has the line.
    let tex = tex_of(
        &page("_Dedicated to the keepers of the lamps_\n\n7 June 2024"),
        "prl",
    );
    assert_eq!(count(&tex, "Dedicated"), 1, "{tex}");
    assert!(tex.contains("\\date{7 June 2024}"), "{tex}");
}

#[test]
fn a_grant_goes_to_whom_it_names() {
    let mut p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde#super[1], Marek Zelny#super[2]\n\n#super[1]Orchard University \\\n#super[2]Tidal Institute]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    let text = |t: &str| vec![byetex_export::ir::Inline::Text(t.to_string())];
    p.front.thanks = vec![text(
        "Funding Marek Zelny: supported by grant 7 of the Fog Fund.",
    )];
    let tex = tex_of(&p, "prl");
    let (first, second) = tex.split_once("\\author{Marek Zelny}").unwrap();
    assert!(!first.contains("grant 7"), "{tex}");
    assert!(
        second.contains("\\thanks{Funding Marek Zelny: supported"),
        "{tex}"
    );
    p.front.thanks = vec![text("Hedda Lunde and Marek Zelny: supported by grant 7.")];
    let tex = tex_of(&p, "prl");
    assert_eq!(count(&tex, "grant 7"), 1, "{tex}");
}

#[test]
fn two_addresses_of_one_author_stay_in_one_note() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde#footnote[Orchard University, Leith, Scotland (#link(\"mailto:hl@example.org\"), #link(\"mailto:tbk@example.org\")).], Marek Zelny#footnote[Tidal Institute, Oslo, Norway (#link(\"mailto:mz@example.org\")).]]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    let tex = tex_of(&p, "ieee");
    assert_eq!(count(&tex, "tbk@example.org"), 1, "{tex}");
    assert!(
        tex.contains("(e-mail: \\texttt{hl@example.org}; \\texttt{tbk@example.org})"),
        "{tex}"
    );
}

#[test]
fn the_short_title_of_the_running_head_is_the_papers_own() {
    let paper = |head: &str| {
        one(&format!("#let conf(info, body) = {{\n  set page(header: context if here().page() > 1 [{head}])\n  align(center)[#text(18pt)[*#info.title*] \\\n #info.authors.map(a => a.name).join(\", \") \\\n #info.authors.at(0).place]\n  [*Abstract.* #info.abstract]\n  body\n}}\n#show: doc => conf((\n  title: [Fog and lamps slow down the ferries of the western islands in winter],\n  short: [Ferries and fog],\n  authors: ((name: \"Hedda Lunde\", place: \"Orchard University\"),),\n  abstract: [{LONG}],\n), doc)\n\n= One\n{PROSE}\n#pagebreak()\n{PROSE}"))
    };
    let tex = tex_of(&paper("#upper(info.short) #h(1fr) Lunde"), "lncs");
    assert!(tex.contains("\\titlerunning{Ferries and fog}"), "{tex}");
    let tex = tex_of(&paper("#info.short"), "acm-sigconf");
    assert!(tex.contains("\\title[Ferries and fog]{Fog"), "{tex}");
    // No page shows it.
    let tex = tex_of(&paper("Lunde"), "lncs");
    assert!(!tex.contains("Ferries and fog"), "{tex}");
}

#[test]
fn lncs_joins_the_authors_in_the_language_of_the_paper() {
    let paper = |lang: &str| {
        one(&format!("#set text(lang: \"{lang}\")\n#align(center)[#text(18pt)[*Niebla y faros*]\n\nHedda Lunde#super[1], Marek Zelny#super[2]\n\n#super[1]Orchard University \\\n#super[2]Tidal Institute]\n\n= Uno\n{PROSE}"))
    };
    let tex = tex_of(&paper("es"), "lncs");
    assert!(
        tex.contains("\\def\\andname{y}\\def\\lastandname{\\unskip{} y}"),
        "{tex}"
    );
    let tex = tex_of(&paper("en"), "lncs");
    assert!(!tex.contains("andname"), "{tex}");
}

#[test]
fn addresses_in_ieee_notes_may_break() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde\n\nOrchard University\n\nhl\\@nlab.example.org]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    let tex = raw_tex_of(&p, "ieee");
    assert!(
        tex.contains("\\texttt{hl@\\allowbreak nlab.\\allowbreak example.\\allowbreak org}"),
        "{tex}"
    );
    // The text of the paper is set as before.
    assert!(!tex.contains("emergencystretch"), "{tex}");
}

#[test]
fn supervisors_are_no_institution() {
    let p = one(&format!("#set text(lang: \"fr\")\n#align(center)[#text(9pt)[UNIVERSITÉ DE SAINTE-HÉLÈNE · UFR DES SCIENCES]\n\n#text(16pt)[*Brume et phares*]\n\n#text(11pt)[Chapitre 3 du mémoire de master 2]\n\n#text(12pt)[Hedda Lunde]\n\n#text(9.5pt)[Encadrement : Pr. Marek Zelny (UFR Agro) et Dr. Suki Arai (UMR SolVie)]\n\n#text(9.5pt)[Soutenu le 12 septembre 2024]]\n\n*Résumé.* {LONG}\n\n= Un\n{PROSE}"));
    assert_eq!(names(&p.front), ["Hedda Lunde"]);
    let homes = homes(&p, 0);
    assert!(homes.iter().all(|h| !h.contains("Zelny")), "{homes:?}");
    assert_eq!(homes, ["UNIVERSITÉ DE SAINTE-HÉLÈNE · UFR DES SCIENCES"]);
    let tex = tex_of(&p, "acm-sigconf");
    assert!(
        tex.contains("title page: Encadrement : Pr. Marek Zelny"),
        "{tex}"
    );
}

#[test]
fn a_line_about_the_version_is_not_of_the_first_author() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde#super[1], Marek Zelny#super[2]\n\n#super[1]Orchard University \\\n#super[2]Tidal Institute\n\nPreprint. This version posted 14 November.]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    let tex = tex_of(&p, "prl");
    assert!(
        tex.contains("\\date[Preprint. This version posted 14 November]{}"),
        "{tex}"
    );
    assert_eq!(count(&tex, "14 November"), 1, "{tex}");
}

#[test]
fn a_dateline_without_years_is_printed() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\nHedda Lunde#super[1], Marek Zelny#super[2]\n\n#super[1]Orchard University \\\n#super[2]Tidal Institute\n\nReceived 12 March; accepted 8 August]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    let tex = tex_of(&p, "prl");
    assert!(
        tex.contains("\\received{12 March}\n\\accepted{8 August}"),
        "{tex}"
    );
}

/// One author with a line under the name, and nothing else.
fn under_the_name(line: &str) -> Paper {
    one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\n#text(12pt)[Hedda Lunde]\n\n#text(10pt)[{line}]]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"))
}

const AFFILIATIONS: [(&str, &str); 5] = [
    ("ieee", " with "),
    ("prl", "\\affiliation{"),
    ("acm-sigconf", "\\institution{"),
    ("elsevier", "organization={"),
    ("lncs", "\\institute{"),
];

#[test]
fn a_line_that_is_no_place_is_no_affiliation() {
    for line in [
        "Supervised by Prof. Osric Vandeleur",
        "Supervised by Prof. Osric Vandeleur, Orchard University",
        "Supervisor: Osric Vandeleur",
        "Thesis advisor: Prof. Osric Vandeleur",
        "Advisor: Osric Vandeleur",
        "Advised by Osric Vandeleur",
        "Under the supervision of Osric Vandeleur",
        "Betreuer: Prof. Dr. Osric Vandeleur",
        "(betreut von Prof. Dr. Osric Vandeleur)",
        "Directeur de thèse : Osric Vandeleur",
        "Sous la direction de Osric Vandeleur",
        "Dirigido por Osric Vandeleur",
        "Relatore: Prof. Osric Vandeleur",
        "Lab partner: Osric Vandeleur",
        "Candidate number: 40172",
        "Candidate number 40172",
        "Student ID 40172",
        "Matr.-Nr. 40 17 22",
        "Submitted to the Faculty of Fog",
        "Submitted to Fog Letters",
        "PhD student",
        "Professor of Lamps",
        "Retired",
        "12 November 2024",
        "Member of the Fog Society",
        "Based in Lima",
        "Written during a stay at Orchard University",
        "Under review at Fog Letters",
        "Group 4",
        "Group QX-301",
        "Version 2",
        "Data Scientist",
        "Teacher",
        "Fog Letters 12 (2024)",
        "\\@hlunde",
    ] {
        let p = under_the_name(line);
        assert_eq!(names(&p.front), ["Hedda Lunde"], "{line}");
        assert!(homes(&p, 0).is_empty(), "{line}: {:?}", homes(&p, 0));
        // It is not lost either, be it only in a comment.
        let bare = line.trim_matches(['(', ')']);
        let bare = bare.split([' ', '@']).next_back().unwrap();
        for (journal, start) in AFFILIATIONS {
            let tex = tex_of(&p, journal);
            let head = tex.split("\\section").next().unwrap();
            assert!(head.contains(bare), "{line} in {journal}: {head}");
            for at in head.match_indices(start).map(|(at, _)| at) {
                let row = head[at..].lines().next().unwrap();
                assert!(!row.contains(bare), "{line} in {journal}: {row}");
            }
        }
    }
}

#[test]
fn a_supervisor_is_printed_as_a_sentence() {
    let p = under_the_name("Supervised by Prof. Osric Vandeleur");
    for journal in ["ieee", "prl", "acm-sigconf", "elsevier", "lncs"] {
        let tex = tex_of(&p, journal);
        assert_eq!(count(&tex, "Supervised by Prof."), 1, "{journal}: {tex}");
        assert!(!tex.contains(" is with "), "{journal}: {tex}");
    }
}

#[test]
fn places_without_a_word_for_it_stay_affiliations() {
    for line in [
        "Orchard University",
        "Kestrel Software",
        "Stellar Robotics, Lima",
        "Freelance",
        "Independent researcher",
        "Independent researcher, Utrecht",
        "Ingenieurbüro Aydın & Partner",
        "Advisory Board on Fog, Lima",
        "Student Observatory, Lima",
        "Retirement Research Institute, Oslo",
        "Data Systems, Lima",
        "Master Lock, Lima",
        "Principal Finance Group",
    ] {
        let p = under_the_name(line);
        assert_eq!(homes(&p, 0), [line], "{line}");
    }
}

#[test]
fn the_same_place_as_the_author_before() {
    let block = |name: &str, home: &str| format!("[{name} \\ {home}]");
    let first = block("Hedda Lunde", "Tidal Institute, University of Lorne");
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]]\n#grid(columns: (1fr, 1fr), {first}, {})\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}", block("Marek Zelny", "Same")));
    assert_eq!(names(&p.front), ["Hedda Lunde", "Marek Zelny"]);
    assert_eq!(homes(&p, 1), homes(&p, 0));
    let tex = tex_of(&p, "ieee");
    assert_eq!(count(&tex, "Same"), 0, "{tex}");
    let p = with_template(
        "#let conf(title: none, authors: (), body) = { align(center)[#text(17pt)[*#title*] \\ #for a in authors [#a.name \\ #a.affiliation \\ ]]; body }",
        &format!("#import \"template.typ\": conf\n#show: conf.with(title: [Fog and Lamps], authors: ((name: \"Hedda Lunde\", affiliation: \"Tidal Institute, Oslo\"), (name: \"Marek Zelny\", affiliation: \"Same as above\")))\n= One\n{PROSE}"),
    );
    assert_eq!(homes(&p, 1), homes(&p, 0));
    assert_eq!(homes(&p, 0), ["Tidal Institute, Oslo"]);
}

#[test]
fn the_parts_of_an_address() {
    use byetex_export::lower::front::words::affiliation;
    let read = |line: &str| {
        let a = affiliation(line);
        let get = |o: &Option<String>| o.clone().unwrap_or_default();
        format!(
            "{}|{}|{}|{}|{}|{}|{}",
            get(&a.department),
            a.institution,
            get(&a.address),
            get(&a.city),
            get(&a.region),
            get(&a.postcode),
            get(&a.country)
        )
    };
    for (line, want) in [
        // The year is that of the thesis.
        ("University of Lorne, 2024", "|University of Lorne|||||"),
        (
            "the Institute for Fog, University of Lorne, Oslo",
            "Institute for Fog|University of Lorne||Oslo|||",
        ),
        // A house and what it is called by law, or a house without a word for it
        (
            "Canal del Alto Sil, S. A.",
            "|Canal del Alto Sil, S. A.|||||",
        ),
        (
            "Quantitative Research, Kerkstede Capital",
            "|Quantitative Research, Kerkstede Capital|||||",
        ),
        (
            "Behavioral Insights Lab, Fundação Moura",
            "Behavioral Insights Lab|Fundação Moura|||||",
        ),
        (
            "Universidad de Lorne, Dpto. de Faros",
            "|Universidad de Lorne, Dpto. de Faros|||||",
        ),
        // Streets
        (
            "School of Fog, University of Lorne, 12 Observatory Lane, Lorne",
            "School of Fog|University of Lorne|12 Observatory Lane|Lorne|||",
        ),
        (
            "Institute of Fog, University of Lorne, Str. Observatorului 9, Romania",
            "Institute of Fog|University of Lorne|Str. Observatorului 9||||Romania",
        ),
        (
            "University of Lorne, 3 quai des Marées, France",
            "|University of Lorne|3 quai des Marées||||France",
        ),
        (
            "Uniwersytet Lorne, ul. Łąkowa 4, Poland",
            "|Uniwersytet Lorne|ul. Łąkowa 4||||Poland",
        ),
        // Codes and states
        (
            "University of Lorne, 1 Weir Lane, Tarnbrook, TB1 4QX, United Kingdom",
            "|University of Lorne|1 Weir Lane|Tarnbrook||TB1 4QX|United Kingdom",
        ),
        (
            "Lakeshore College, Marquette Bay, Michigan 49801, USA",
            "|Lakeshore College||Marquette Bay|Michigan 49801||USA",
        ),
        (
            "Universidade de Lorne, BA, Brasil",
            "|Universidade de Lorne|||BA||Brasil",
        ),
        (
            "Tidal Institute, Co. Sligo, Ireland",
            "|Tidal Institute|||Co. Sligo||Ireland",
        ),
        (
            "University of Lorne, Aotearoa New Zealand",
            "|University of Lorne|||||Aotearoa New Zealand",
        ),
        (
            "Ashgrove College, Ashgrove, VT 05000",
            "|Ashgrove College||Ashgrove|VT 05000||",
        ),
        // As before
        (
            "University of Lorne, 600 Northfell, Iceland",
            "|University of Lorne||600 Northfell|||Iceland",
        ),
        (
            "University of Lorne, 0371 Oslo",
            "|University of Lorne||0371 Oslo|||",
        ),
        (
            "Kestrel Institute, New York",
            "|Kestrel Institute||New York|||",
        ),
    ] {
        assert_eq!(read(line), want, "{line}");
    }
}

#[test]
fn a_french_post_stands_before_the_place() {
    let p = under_the_name("Maîtresse de conférences en histoire moderne, Université de Lorne");
    assert_eq!(homes(&p, 0), ["Université de Lorne"]);
    let tex = tex_of(&p, "prl");
    assert!(
        tex.contains("Maîtresse de conférences en histoire moderne"),
        "{tex}"
    );
    assert!(!tex.contains("\\affiliation{Maîtresse"), "{tex}");
}

#[test]
fn a_remark_below_all_names_is_told_once() {
    let p = one(&format!("#align(center)[#text(18pt)[*Fog and Lamps*]\n\n#text(12pt)[Hedda Lunde and Marek Zelny]\n\n#text(10pt)[Lab partner: Suki Arai]]\n\n*Abstract.* {LONG}\n\n= One\n{PROSE}"));
    assert_eq!(names(&p.front), ["Hedda Lunde", "Marek Zelny"]);
    for (journal, _) in AFFILIATIONS {
        let tex = tex_of(&p, journal);
        assert_eq!(count(&tex, "Lab partner: Suki Arai"), 1, "{journal}: {tex}");
        assert_eq!(count(&tex, ": Lab partner"), 0, "{journal}: {tex}");
    }
}

#[test]
fn a_postcode_in_an_address_field_is_kept() {
    let p = with_template(
        "#let conf(title: none, authors: (), places: (), body) = { align(center)[#text(17pt)[*#title*] \\ #authors.join[, ] \\ #for p in places [#p.dept, #p.org, #p.address \\ ]]; body }",
        &format!("#import \"template.typ\": conf\n#show: conf.with(title: [Fog and Lamps], authors: (\"Hedda Lunde\",), places: ((dept: \"Department of Fog\", org: \"University of Lorne\", address: \"1 Weir Lane, Tarnbrook, TB1 4QX, United Kingdom\"),))\n= One\n{PROSE}"),
    );
    for journal in ["ieee", "prl", "elsevier", "lncs", "acm-sigconf"] {
        let tex = tex_of(&p, journal);
        assert_eq!(count(&tex, "TB1 4QX"), 1, "{journal}: {tex}");
    }
}

#[test]
fn a_remark_beside_a_place_is_apart_from_it() {
    for (line, home, remark) in [
        (
            "Orchard University \\ Supervised by Osric Vandeleur",
            "Orchard University",
            "Supervised by Osric Vandeleur",
        ),
        (
            "Orchard University, supervised by Osric Vandeleur",
            "Orchard University",
            "supervised by Osric Vandeleur",
        ),
        (
            "Orchard University, PhD student",
            "Orchard University",
            "Hedda Lunde: PhD student",
        ),
        (
            "PhD student, Kestrel Software",
            "Kestrel Software",
            "Hedda Lunde: PhD student",
        ),
        (
            "Senior Engineer, Kestrel",
            "Kestrel",
            "Hedda Lunde: Senior Engineer",
        ),
        (
            "Head of Research, Kestrel Software",
            "Kestrel Software",
            "Hedda Lunde: Head of Research",
        ),
        (
            "Orchard University \\ Retired",
            "Orchard University",
            "Hedda Lunde: Retired",
        ),
        (
            "Orchard University (now at Stellar Robotics)",
            "Orchard University",
            "Hedda Lunde: now at Stellar Robotics",
        ),
        (
            "Student at Orchard University",
            "Orchard University",
            "Hedda Lunde: Student",
        ),
        (
            "MSc student in Fog, Orchard University",
            "Orchard University",
            "Hedda Lunde: MSc student in Fog",
        ),
        (
            "Wissenschaftlicher Mitarbeiter, Universität Lorne",
            "Universität Lorne",
            "Hedda Lunde: Wissenschaftlicher Mitarbeiter",
        ),
    ] {
        let p = under_the_name(line);
        assert_eq!(homes(&p, 0), [home], "{line}");
        let tex = tex_of(&p, "ieee");
        assert!(tex.contains(&format!("is with {home}.")), "{line}: {tex}");
        let remark = remark.replace("Hedda Lunde", "H. Lunde");
        assert_eq!(count(&tex, &remark), 1, "{line}: {tex}");
    }
}

#[test]
fn a_state_with_the_letters_of_a_degree_stays_with_its_town() {
    let line = "Secretaria de Saúde, Serra Verde, MA, Brasil";
    let p = under_the_name(line);
    assert_eq!(homes(&p, 0), [line]);
}
