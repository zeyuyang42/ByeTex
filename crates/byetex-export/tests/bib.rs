//! Bibliography data: BibTeX has to take it, in any style.

use byetex_export::ir::{Block, Inline, Paper};
use byetex_export::{export, journals, read, write, Options};

fn dir(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

fn paper(files: &[(&str, &str)]) -> Paper {
    let dir = dir(files);
    read(&dir.path().join(files[0].0), &Options::default()).unwrap()
}

/// The one file that `entries` become.
fn bib(entries: &str) -> String {
    let p = paper(&[("p.typ", "#bibliography(\"r.bib\")"), ("r.bib", entries)]);
    p.bib[0].text.clone()
}

fn yaml(entries: &str) -> String {
    let p = paper(&[("p.typ", "#bibliography(\"r.yml\")"), ("r.yml", entries)]);
    assert_eq!(p.bib[0].name, "r.bib");
    p.bib[0].text.clone()
}

fn cites(paper: &Paper) -> Vec<String> {
    let mut out = Vec::new();
    for block in &paper.body {
        if let Block::Par(body) = block {
            for inline in body {
                if let Inline::Cite(c) = inline {
                    out.extend(c.items.iter().map(|i| i.key.clone()));
                }
            }
        }
    }
    out
}

#[track_caller]
fn has(text: &str, needles: &[&str]) {
    for needle in needles {
        assert!(text.contains(needle), "no {needle} in\n{text}");
    }
}

#[test]
fn biblatex_becomes_bibtex() {
    let out = bib(r"
@article{a, author={Roe, A.}, title={T}, journaltitle={J}, date={2006-05-02}, pages={1-9}, langid={english}, file={/home/x.pdf}}
@thesis{t, author={Roe, A.}, title={T}, type={mathesis}, institution={U}, date={1999}, location={Bonn}}
@report{r, author={Roe, A.}, title={T}, institution={I}, date={2001/2003}}
@online{o, author={Roe, A.}, title={T}, url={https://x.org/a\_b%20c}, urldate={2024-01-02}, date={2020}}
@inproceedings{c, author={Roe, A.}, title={T}, crossref={p}}
@proceedings{p, title={Proc. of X}, date={2015}, publisher={P}, location={Paris}}
");
    has(
        &out,
        &[
            "journal = {J}",
            "year = {2006}",
            "month = may",
            "pages = {1--9}",
            "@mastersthesis{t",
            "school = {U}",
            "address = {Bonn}",
            "@techreport{r",
            "year = {2001--2003}",
            "@misc{o",
            "url = {https://x.org/a_b%20c}",
            "note = {Accessed: 2024-01-02}",
            "booktitle = {Proc. of X}",
        ],
    );
    for gone in ["langid", "file", "crossref", "journaltitle", "date ="] {
        assert!(!out.contains(gone), "{gone} in\n{out}");
    }
}

#[test]
fn characters_that_latex_trips_over() {
    let out = bib(
        "@article{a, author={Müller, Jörg and Çelik, Şule}, title={R&D at 50% – a_b of ²³⁵U and α}, journal={A \\& B}, year={2000}}
@article{b, author={O\\'Brien, S\\\"oren}, title={A set \\{x\\} and $\\alpha_{1}$}, journal={J}, year={2000}}",
    );
    has(
        &out,
        &[
            "{M{\\\"u}ller, J{\\\"o}rg and {\\c C}elik, {\\c S}ule}",
            "50\\% -- a\\_b of {$^{235}$}{U} and {$\\alpha$}",
            "R\\&D",
            "journal = {A \\& B}",
            "O{\\'{B}}rien, S{\\\"{o}}ren",
            "{\\textbraceleft}x{\\textbraceright} and $\\alpha_{1}$",
        ],
    );
}

#[test]
fn names_keep_their_capitals_in_titles() {
    let out = bib("@article{a, title={Spin waves in the disordered Ising model with DeepSeek}, journal={J}, year={2000}}
@article{b, title={{Own} choice of the Author}, journal={J}, year={2000}}
@article{d, title={Über das Gedächtnis}, journal={J}, year={2000}}
@article{c, title={Optimal Auctions with Ambiguity}, journal={J}, year={2000}}");
    has(
        &out,
        &[
            "Spin waves in the disordered {Ising} model with {DeepSeek}",
            "title = {{Own} choice of the Author}",
            "title = {Optimal Auctions with Ambiguity}",
            "das {Ged{\\\"a}chtnis}",
        ],
    );
}

#[test]
fn too_many_commas() {
    let out = bib("@article{a, author={Roe, A., Doe, J., Poe, B., Low, C.}, title={T}, journal={J}, year={2000}}");
    has(&out, &["{Roe, A. and Doe, J. and Poe, B. and Low, C.}"]);
}

#[test]
fn keys_that_bibtex_cannot_take() {
    let p = paper(&[
        (
            "p.typ",
            "@müller:2020 and @Smith08 and @smith08.\n#bibliography(\"r.bib\")",
        ),
        (
            "r.bib",
            "@misc{müller:2020, title={A}}\n@misc{Smith08, title={B}}\n@misc{smith08, title={C}}",
        ),
    ]);
    assert_eq!(cites(&p), ["muller:2020", "Smith08", "smith08-2"]);
    has(
        &p.bib[0].text,
        &["@misc{muller:2020,", "@misc{Smith08,", "@misc{smith08-2,"],
    );
}

#[test]
fn yaml_becomes_bibtex() {
    let out = yaml(
        r#"
stokes:
  type: article
  title: On the Motion of Pendulums
  author: Stokes, George Gabriel
  date: 1851-03
  page-range: 8-106
  serial-number: {doi: 10.1/x}
  parent: {type: periodical, title: Trans. & Proc., volume: 9, issue: 2}
incropera:
  type: book
  title: Heat
  author: ["Incropera, Frank P.", {name: Berg, given-name: Ann, prefix: van den}]
  date: 2007
  edition: 6
  publisher: {name: John Wiley & Sons, location: Hoboken}
walsh:
  type: chapter
  title: An introduction
  author: Walsh, John B.
  date: 1986
  parent: {type: book, title: École d'Été, publisher: Springer}
gum:
  type: report
  title: Guide
  author: Joint Committee for Guides
  date: 2008
talk:
  type: article
  title: Talk
  parent: {type: proceedings, title: Proc. of X}
"#,
    );
    has(
        &out,
        &[
            "@article{stokes",
            "journal = {Trans. \\& Proc.}",
            "volume = {9}",
            "number = {2}",
            "pages = {8--106}",
            "month = mar",
            "doi = {10.1/x}",
            "edition = {6th}",
            "publisher = {John Wiley \\& Sons}",
            "address = {Hoboken}",
            "Incropera, Frank P. and van den Berg, Ann",
            "@incollection{walsh",
            "booktitle = {{\\'E}cole d'{\\'E}t{\\'e}}",
            "author = {{Joint Committee for Guides}}",
            "@inproceedings{talk",
        ],
    );
}

#[test]
fn several_files_bytes_and_all_entries() {
    let files = [
        (
            "p.typ",
            "#bibliography((\"sub/one two.bib\", \"b.yaml\", bytes(\"@misc{c, title={C}}\")), full: true)",
        ),
        ("sub/one two.bib", "@misc{a, title={A}}"),
        ("b.yaml", "b: {type: misc, title: B}"),
    ];
    let p = paper(&files);
    let names: Vec<_> = p.bib.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["one-two.bib", "b.bib", "refs.bib"]);
    let dir = dir(&files);
    let out = export(&dir.path().join("p.typ"), &Options::default()).unwrap();
    has(&out.tex, &["\\nocite{*}", "\\bibliography{one-two,b,refs}"]);
}

fn references(paper: &Paper) -> Vec<(String, Option<String>)> {
    paper
        .body
        .iter()
        .flat_map(|b| match b {
            Block::References(list) => list.clone(),
            _ => Vec::new(),
        })
        .map(|r| (r.key, r.label))
        .collect()
}

#[test]
fn typed_lists_with_labels_are_live() {
    let entries = [
        "[1] A. Author, 2001.\n\n[2] B. Author, 2002.\n\n[3] C. Author, 2003.",
        "#set enum(numbering: \"[1]\")\n+ A. Author, 2001.\n+ B. Author, 2002.\n+ C. Author, 2003.",
        "+ A. Author, 2001.\n+ B. Author, 2002.\n+ C. Author, 2003.",
        "#grid(columns: 2, [[1]], [A. Author, 2001.], [[2]], [B. Author, 2002.], [[3]], [C. Author, 2003.])",
    ];
    for list in entries {
        let p = paper(&[(
            "p.typ",
            &format!(
                "= A\nSee [1] and [1–3], in [0, 1].\n\n= References\n{list}\n\n= Appendix\nEnd."
            ),
        )]);
        assert_eq!(cites(&p), ["ref1", "ref1", "ref2", "ref3"], "{list}");
        assert_eq!(references(&p).len(), 3, "{list}");
        assert!(matches!(p.body.last(), Some(Block::Par(_))));
        let headings = p.body.iter().filter(|b| matches!(b, Block::Heading { .. }));
        assert_eq!(headings.count(), 2, "{list}");
    }
}

#[test]
fn typed_lists_in_other_forms() {
    let lists = [
        "#table(columns: 2, stroke: none, [[1]], [A. Author, 2001.], [[2]], [B. Author, 2002.], [[3]], [C. Author, 2003.])",
        "[1] A. Author, 2001.\\\n[2] B. Author, 2002.\\\n[3] C. Author,\\\n2003.",
        "#let e(k, b) = [#figure(kind: \"reference\", supplement: none, numbering: \"[1]\", b) #label(k)]\n#e(\"a\")[A. Author, 2001.]\n#e(\"b\")[B. Author, 2002.]\n#e(\"c\")[C. Author, 2003.]",
        "/ [1]: A. Author, 2001.\n/ [2]: B. Author, 2002.\n/ [3]: C. Author, 2003.",
    ];
    for list in lists {
        let p = paper(&[(
            "p.typ",
            &format!("= A\nSee [1].\n\n*References*\n\n{list}\n\n= Appendix\nEnd."),
        )]);
        let list_ = references(&p);
        assert_eq!(list_.len(), 3, "{list}");
    }
}

#[test]
fn raised_numbers_cite_a_typed_list() {
    let read = |body: &str| {
        let p = paper(&[(
            "p.typ",
            &format!("= A\n{body}\n= References\n+ A. Author, 2001.\n+ B. Author, 2002."),
        )]);
        (cites(&p), references(&p).len())
    };
    let (keys, entries) = read("As shown#super[1,2] and again.#super[2]");
    assert_eq!(keys, ["ref1", "ref2", "ref2"]);
    assert_eq!(entries, 2);
    // Powers.
    assert_eq!(read("An area of 5 m#super[2] is small."), (vec![], 0));
}

#[test]
fn a_page_in_a_typed_citation() {
    let p = paper(&[(
        "p.typ",
        "= A\nSee [1, p. 12] and [2, Theorem 3].\n= References\n[1] A. Author, 2001.\n\n[2] B. Author, 2002.",
    )]);
    assert_eq!(cites(&p), ["ref1", "ref2"]);
}

#[test]
fn typed_lists_without_labels_stay_text() {
    let p = paper(&[(
        "p.typ",
        "= A\nAs Author (2001) says.\n= References\n- A. Author, 2001.\n- B. Author, 2002.",
    )]);
    assert!(references(&p).is_empty());
    assert!(p.body.iter().any(|b| matches!(b, Block::List(_))));
}

#[test]
fn one_heading_over_the_list() {
    let p = paper(&[
        (
            "p.typ",
            "= A\n@a\n= Bibliography\n#bibliography(\"r.bib\", title: none)",
        ),
        ("r.bib", "@misc{a, title={A}}"),
    ]);
    let headings = p.body.iter().filter(|b| matches!(b, Block::Heading { .. }));
    assert_eq!(headings.count(), 1);
    assert!(matches!(
        p.body.last(),
        Some(Block::Bibliography { title: Some(_) })
    ));
}

#[test]
fn undated_entries_of_the_same_authors_in_acm() {
    let text = |entries: &str, journal: &str| {
        let p = paper(&[
            ("p.typ", "@a @b\n#bibliography(\"r.bib\")"),
            ("r.bib", entries),
        ]);
        let journal = byetex_export::journals::find(journal).unwrap();
        let out = byetex_export::write::write(&p, journal);
        let bib = out.assets.iter().find(|a| a.path == "r.bib").unwrap();
        String::from_utf8(bib.data.clone()).unwrap()
    };
    let two = "@misc{a, author = {Ann Bee}, title = {One}}\n@misc{b, author = {Ann Bee}, title = {Two}}\n@misc{c, author = {Ann Bee}, title = {Three}, year = {2020}}";
    assert_eq!(text(two, "acm").matches("year = {[n. d.]}").count(), 2);
    assert_eq!(text(two, "acm").matches("year = ").count(), 3);
    assert_eq!(text(two, "ieee").matches("year = ").count(), 1);
    let one = two.replacen("Ann Bee}", "Ann Bee}, year = {2001}", 1);
    assert_eq!(text(&one, "acm").matches("year = ").count(), 2);
}

#[test]
fn typed_lists_by_chapter() {
    let body = "= One\nAs in [1, 2].\n== References for Chapter 1\n[1] A. Author, _One_ (2001).\n\n[2] B. Author, _Two_ (2002).\n= Two\nAs in [1].\n== References for Chapter 2\n[1] C. Author, _Three_ (2003).";
    let dir = dir(&[("p.typ", body)]);
    let options = Options {
        journal: "ieee".into(),
        ..Default::default()
    };
    let tex = export(&dir.path().join("p.typ"), &options).unwrap().tex;
    for needle in [
        "As in~\\cite{ref1,ref2}",
        "As in~\\cite{ref2-1}",
        "\\bibitem{ref2-1}",
        "\\renewcommand{\\refname}{References for Chapter 2}",
    ] {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
}

#[test]
fn typed_entries_show_the_number_they_are_cited_by() {
    let dir = dir(&[(
        "p.typ",
        "As in [1].\n= References\n[1] A. Author, _One_ (2001).",
    )]);
    let run = |journal: &str| {
        let options = Options {
            journal: journal.into(),
            ..Default::default()
        };
        export(&dir.path().join("p.typ"), &options).unwrap().tex
    };
    assert!(run("mnras").contains("\\bibitem{ref1} {}[1]~A. Author"));
    assert!(run("ieee").contains("\\bibitem{ref1} A. Author"));
    assert!(run("oup").contains("\\@numbibtrue"));
}

#[test]
fn round_brackets_cite_a_typed_list() {
    let read = |text: &str, one: &str| {
        let label = |n: &str| one.replace('1', n);
        let body = format!(
            "{text}\n\n= References\n{} A. Author, One, 2001.\n\n{} B. Author, Two, 2002.\n\n{} C. Author, Three, 2003.",
            label("1"),
            label("2"),
            label("3")
        );
        cites(&paper(&[("p.typ", &body)]))
    };
    // The labels are round themselves.
    let manual = "$ x = y $\nThe manual (3) and the book (1, 2) say so. We ask: (1) whether it is.";
    assert_eq!(read(manual, "(1)"), ["ref3", "ref1", "ref2"]);
    // As in Science, in the order of the text.
    let science = "Rates fall (1), as others found (2, 3), and more (1).";
    assert_eq!(read(science, "1."), ["ref1", "ref2", "ref3", "ref1"]);
    // Not in that order, or numbers of equations.
    assert!(read("Rates fall (2), as others found (1).", "1.").is_empty());
    let numbered = "#set math.equation(numbering: \"(1)\")\n$ a = b $\nThe law (1) holds, the others (2) also, thus (3).";
    assert!(read(numbered, "1.").is_empty());
}

#[test]
fn typed_brackets_around_a_citation_are_its_own() {
    let bib = "@article{a, author={A. Ay}, title={One}, journal={J}, year=2001}\n@article{b, author={B. Bee}, title={Two}, journal={J}, year=2002}";
    let source = "= One\nCombs [@a] and [@a, @b], also [@b, p. 3], in $[0, 1]$ and [0, 1], see [as in @a]. (@a)\n#bibliography(\"refs.bib\", style: \"nature\")";
    let p = paper(&[("p.typ", source), ("refs.bib", bib)]);
    let tex = write::write(&p, journals::find("ieee").unwrap()).tex;
    has(
        &tex,
        &[
            "Combs~\\cite{a} and~\\cite{a,b}, also~\\cite[p.~3]{b}, in $[0, 1]$ and [0, 1], see [as in~\\cite{a}].",
        ],
    );
}

#[test]
fn a_work_cited_behind_the_word_formula_is_no_equation() {
    let body = "= One\nIt follows from Kramers' formula [2] and the wave equation [1].\n\n\
        $ x = 1 #h(1fr) (1) $\n\n$ y = 2 #h(1fr) (2) $\n\nBy (2) and formula (1) and Eq. [2] it holds.\n\n";
    let list = "= References\n[1] L. D. Landau, _Mechanics_ (Pergamon, 1976)\n\n[2] H. A. Kramers, Physica *7*, 284 (1940)\n";
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    let print = |text: &str| {
        std::fs::write(&paper, text).unwrap();
        export(&paper, &Options::default()).unwrap().tex
    };
    let tex = print(&format!("{body}{list}"));
    for needle in [
        "formula~\\cite{ref2}",
        "equation~\\cite{ref1}",
        "By \\eqref{eq:2}",
        "formula~\\eqref{eq:1}",
        "Eq.~\\eqref{eq:2}",
    ] {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
    // Without such a list they stay: the equations have round brackets.
    let tex = print(body);
    for needle in ["formula [2] and the wave equation [1]", "Eq. [2] it holds"] {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
    // Unless the author has typed square ones beside the equations.
    let tex = print(&body.replace("(1) $", "[1] $").replace("(2) $", "[2] $"));
    for needle in [
        "formula~\\eqref{eq:2}",
        "equation~\\eqref{eq:1}",
        "Eq.~\\eqref{eq:2}",
    ] {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
}

#[test]
fn the_translator_of_a_book_is_named() {
    let entries = "@book{b, title={Hungarian Folk Music}, author={Bartók, Béla}, translator={Calvocoressi, M. D.}, year={1931}}\n\
                   @book{c, title={Two}, author={Bee, A.}, translator={Lee, Ann and {The Group}}, note={Reprint}, year={1931}}";
    let out = bib(entries);
    has(
        &out,
        &[
            "note = {Translated by M. D. Calvocoressi}",
            "note = {Reprint. Translated by Ann Lee and {The Group}}",
        ],
    );
    assert!(!out.contains("translator"), "{out}");
    let p = paper(&[
        ("p.typ", "#set text(lang: \"de\")\n#bibliography(\"r.bib\")"),
        ("r.bib", entries),
    ]);
    has(&p.bib[0].text, &["bersetzt von M. D. Calvocoressi}"]);
    let out = yaml("a:\n  type: book\n  title: One\n  author: Bee, Ann\n  affiliated:\n    - role: translator\n      names: Lee, Bo\n");
    has(&out, &["note = {Translated by Bo Lee}"]);
}

#[test]
fn formulas_in_titles_have_their_packages() {
    let d = dir(&[
        ("p.typ", "= Introduction\nSee @a.\n#bibliography(\"r.bib\")"),
        ("r.bib", "@book{a, title={Groups over {$\\mathbb{Q}$} and {$\\mathfrak{g}$}}, author={Bee, A.}, year={1931}}"),
    ]);
    let options = byetex_export::Options {
        journal: "ieee".into(),
        ..Default::default()
    };
    let tex = byetex_export::export(&d.path().join("p.typ"), &options)
        .unwrap()
        .tex;
    has(&tex, &["\\usepackage{amsmath}", "amssymb}"]);
}

/// Styles such as `splncs04` print titles in lower case, but for what is in braces.
#[test]
fn no_style_lowers_names_and_formulas_in_titles() {
    let out = bib("@article{a, title={Special surfaces in {R}3; e.g., surfaces satisfying aH + bK = 1, where a and b are positive}, year={2000}}
@article{b, title={Semi-Markov Conditional Random Fields for Schrödinger Operators}, year={2000}}
@article{c, title={Coloring $K_4$-free Graphs over $\\Gamma$ and $x$}, year={2000}}
@article{d, title={{Own} words and DNA in the Ising model}, year={2000}}
@article{e, title={Who Helps? Pain Points and Needs}, year={2000}}
@article{h, title={Who Helps? {Pain} Points and Needs}, year={2000}}
@article{f, title={{All of This Is Kept as DNA}}, year={2000}}
@article{g, title={Optimal Auctions with Ambiguity? A Survey}, year={2000}}");
    has(
        &out,
        &[
            "in {R}3; e.g., surfaces satisfying {aH} + {bK} = 1, where a and b",
            "Semi-{Markov} Conditional Random Fields for {Schr{\\\"o}dinger} Operators",
            "Coloring {$K_4$}-free Graphs over {$\\Gamma$} and $x$",
            "{{Own} words and {DNA} in the {Ising} model}",
            "{{All of This Is Kept as DNA}}",
            "Optimal Auctions with Ambiguity? {A} Survey",
        ],
    );
    assert_eq!(
        out.matches("Who Helps? {Pain} Points and Needs").count(),
        2,
        "{out}"
    );
}

#[test]
fn languages_stay_out_of_the_file() {
    // Physics styles would hand it to babel, which stops at `French`.
    let text = bib("@article{a, author = {A. Un}, title = {Une idée}, language = {French}, journal = {J}, year = {2001}}");
    assert!(!text.contains("language"), "{text}");
    assert!(text.contains("id{\\'e}e"), "{text}");
}

#[test]
fn letters_with_marks_are_drawn_in_references() {
    let dir = dir(&[
        ("p.typ", "= One\nSee @a.\n#bibliography(\"r.bib\")"),
        ("r.bib", "@article{a, author = {Ṣó\u{323}lá, Ọ\u{300}ṣun and शर्मा, राम}, title = {On n\u{329}}, journal = {J}, year = {2001}}"),
    ]);
    let out = export(&dir.path().join("p.typ"), &Options::default()).unwrap();
    let text = String::from_utf8(
        out.assets
            .iter()
            .find(|a| a.path.ends_with(".bib"))
            .unwrap()
            .data
            .clone(),
    )
    .unwrap();
    // The accent stands on the letter, not on the letter with its dot.
    assert!(text.contains("{\\d{\\'o}}l"), "{text}");
    assert!(
        text.contains("{\\drawnword{") && text.contains("{शर्मा}}"),
        "{text}"
    );
    assert!(text.contains("{n\u{329}}}"), "{text}");
}

/// The LaTeX of a paper with one work in its file.
fn latex(journal: &str, source: &str) -> String {
    let dir = dir(&[
        ("p.typ", source),
        (
            "r.bib",
            "@misc{a, title={Oxen}, author={Roe, Ann}, year={2001}}",
        ),
    ]);
    let options = Options {
        journal: journal.into(),
        ..Options::default()
    };
    export(&dir.path().join("p.typ"), &options).unwrap().tex
}

#[test]
fn a_list_without_works_waits_for_the_first() {
    let list = "#bibliography(\"r.bib\")";
    for journal in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        let text = latex(journal, &format!("= Hills\nOxen stand.\n\n{list}"));
        assert!(!text.contains("\n\\bibliography"), "{text}");
        has(&text, &["% No work is cited", "% \\bibliography{r}"]);
        for body in [
            "Oxen stand @a.",
            "Oxen stand. #cite(<a>, form: none)",
            "Oxen #footnote[See #cite(<a>, form: \"prose\").] stand.",
        ] {
            has(
                &latex(journal, &format!("= Hills\n{body}\n\n{list}")),
                &["\n\\bibliography{r}"],
            );
        }
        let full = latex(
            journal,
            "= Hills\nOxen.\n\n#bibliography(\"r.bib\", full: true)",
        );
        has(&full, &["\n\\bibliography{r}"]);
    }
}

#[test]
fn the_heading_of_a_list_keeps_chinese_characters_from_capitals() {
    let text = latex(
        "prl",
        "#set text(lang: \"zh\")\n= Hills\nOxen @a.\n\n#bibliography(\"r.bib\", title: [参#h(1em)考 Works])",
    );
    has(
        &text,
        &["\\section*{\\NoCaseChange{参}", "\\NoCaseChange{考}"],
    );
}

#[test]
fn an_article_without_a_journal_says_so() {
    let out = bib("@article{a, author={Roe, A.}, title={T}, volume={3}, year={2001}}");
    has(&out, &["@article{a", "journal = {}"]);
    let out = bib("@article{a, author={Roe, A.}, title={T}, journal={J}, year={2001}}");
    assert!(!out.contains("journal = {}"), "{out}");
}

#[test]
fn one_list_is_left_of_several_in_boxes() {
    let part = "#block(stroke: 1pt, inset: 4pt)[= Hills\nOxen @a.\n\n#bibliography(\"r.bib\", title: none)]";
    let text = latex("lncs", &format!("{part}\n\n{part}"));
    assert_eq!(text.matches("\\bibliography{").count(), 1, "{text}");
}

#[test]
fn a_list_with_an_empty_title_takes_the_heading_before_it() {
    let source = "= Hills\nOxen @a.\n\n= References\n#bibliography(\"r.bib\", title: \"\")";
    let text = latex("lncs", source);
    assert!(!text.contains("section*{References}"), "{text}");
}

/// Packages with a BibTeX of their own set each work as a grid with a label.
#[test]
fn works_in_grids_of_their_own_become_one_list() {
    let source = "#let num = (ox: 1, hay: 2)\n\
        #show ref: it => if it.element == none { context { let k = str(it.target); [[#link(label(\"w:\" + k))[#num.at(k)]]] } } else { it }\n\
        = Hills\nOxen @ox eat hay @hay. Both [#link(label(\"w:ox\"))[1], #link(label(\"w:hay\"))[2]] do.\n\
        #heading(numbering: none)[References]\n\
        #for (i, k) in num.keys().enumerate() [#grid(columns: (1em, 1fr), [[#(i + 1)]], [A. Roe. 1962. Oxen and #k on the hill. Hill Press.])#label(\"w:\" + k)]";
    let text = latex("lncs", source);
    has(
        &text,
        &[
            "\\bibitem{ref1}",
            "\\bibitem{ref2}",
            "Oxen~\\cite{ref1} eat hay~\\cite{ref2}. Both~\\cite{ref1,ref2} do.",
        ],
    );
    assert_eq!(
        text.matches("\\begin{thebibliography}").count(),
        1,
        "{text}"
    );
}
