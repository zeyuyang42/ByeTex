//! What a reviewer found when trying to break the exporter: papers that came
//! out damaged, notes that were wrong, and losses that nobody was told about.

use std::path::Path;

use byetex_export::{export, Error, Export, Options};

const TITLE: &str = "#set heading(numbering: \"1.\")
#align(center)[#text(17pt)[*A Good Title About Things*]

Ann Author, Bob Beta \\ University of X \\ ann\\@x.org]

";

const BIB: &str =
    "@article{k, author={Alma Kay}, title={On Keys}, journal={J. Locks}, year={2020}}\n";

/// A picture of one white point.
const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" height=\"10\">\
                   <rect width=\"20\" height=\"10\" fill=\"blue\"/></svg>";

fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

fn run(dir: &Path, journal: &str) -> Result<Export, Error> {
    let options = Options {
        journal: journal.into(),
        ..Default::default()
    };
    export(&dir.join("paper.typ"), &options)
}

fn done(source: &str, journal: &str) -> Export {
    let dir = folder(&[("paper.typ", source), ("refs.bib", BIB), ("fig.svg", SVG)]);
    run(dir.path(), journal).unwrap_or_else(|e| panic!("{e}"))
}

fn rejected(source: &str) -> String {
    let dir = folder(&[("paper.typ", source), ("refs.bib", BIB), ("fig.svg", SVG)]);
    match run(dir.path(), "ieee") {
        Ok(export) => panic!("exported:\n{}", export.tex),
        Err(e) => e.to_string(),
    }
}

/// The text between `\begin{document}` and the end.
fn body(export: &Export) -> &str {
    export.tex.split_once("\\begin{document}").unwrap().1
}

fn has(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "{part} is missing:\n{text}");
    }
}

fn lacks(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(!text.contains(part), "{part} is there:\n{text}");
    }
}

// A page set rule right behind a paragraph

#[test]
fn a_page_rule_right_behind_a_paragraph_ends_it() {
    let source = format!(
        "{TITLE}*Abstract.* We cite @k and $z^2$ here in the abstract.
#set page(columns: 2)
Start of text cites @k and $y^2$.
= First <a>
Text @a and #footnote[my note] and *bold* and $x^2/(y+1)$ and `code`.
#set page(columns: 1)
This is the appendix with $alpha$ and @a.
#bibliography(\"refs.bib\")"
    );
    let out = done(&source, "ieee");
    let text = body(&out);
    has(
        text,
        &[
            "We cite~\\cite{k} and $z^2$ here in the abstract.",
            "Start of text cites~\\cite{k} and $y^2$.",
            "\\footnote{my note}",
            "\\textbf{bold}",
            "\\texttt{code}",
            "with $\\alpha$ and",
        ],
    );
    assert_eq!(text.matches("\\ref{a}").count(), 2, "{text}");
    assert_eq!(text.matches("code").count(), 1, "{text}");
    lacks(&out.warnings.join("\n"), &["only known on its own pages"]);
}

#[test]
fn a_page_rule_in_a_function_or_another_file_ends_the_paragraph_too() {
    let dir = folder(&[
        (
            "paper.typ",
            "#set heading(numbering: \"1.\")
#let wide(body) = { set page(columns: 1); body }
= First <a>
Before it we see @a and $x^2$.
#wide[Inside it we see @a and $y^2$.]
#include \"more.typ\"
",
        ),
        (
            "more.typ",
            "Then @a.\n#set page(margin: 1cm)\nLast @a and $z^2$.",
        ),
    ]);
    let out = run(dir.path(), "ieee").unwrap();
    let text = body(&out);
    assert_eq!(text.matches("\\ref{a}").count(), 4, "{text}");
    has(text, &["$x^2$", "$y^2$", "$z^2$"]);
    lacks(&out.warnings.join("\n"), &["only known on its own pages"]);
}

#[test]
fn what_surrounds_a_part_that_fails_keeps_its_formulas_and_references() {
    // The rule only appears when the paragraph is read.
    let source = format!(
        "{TITLE}= First <a>
We cite @k, see @a and have $z^2$ here#footnote[my note]. #context {{ set page(columns: 2); [Then *bold* words with @k and `code`.] }}
#bibliography(\"refs.bib\")"
    );
    let out = done(&source, "ieee");
    let text = body(&out);
    has(
        text,
        &[
            "We cite~\\cite{k}",
            "\\ref{a}",
            "$z^2$",
            "\\footnote{my note}",
            "Then \\textbf{bold} words with~\\cite{k} and \\texttt{code}.",
        ],
    );
    let said: Vec<&String> = out
        .warnings
        .iter()
        .filter(|w| w.contains("only known on its own pages"))
        .collect();
    assert_eq!(said.len(), 1, "{:?}", out.warnings);
    has(said[0], &["paper.typ:", "“We cite"]);
}

// Papers that Typst rejects

#[test]
fn a_paper_that_typst_rejects_on_its_pages_is_rejected() {
    let said = rejected("= A\nSee @gone and $x$.\n\nAnd #link(<lost>)[this].\n");
    has(
        &said,
        &[
            "paper.typ:2:",
            "label `<gone>` does not exist",
            "paper.typ:4:",
            "label `<lost>` does not exist",
        ],
    );
    let said = rejected("= A\nSee #cite(<nokey>).\n#bibliography(\"refs.bib\")\n");
    has(&said, &["paper.typ:2:", "`nokey`"]);
}

#[test]
fn a_rejection_has_typst_s_hints() {
    let said = rejected("= A <a>\nSee @a.\n");
    has(
        &said,
        &[
            "paper.typ:2:",
            "cannot reference heading without numbering",
            "hint: you can enable heading numbering",
        ],
    );
}

#[test]
fn a_picture_that_typst_cannot_read_is_an_error() {
    let dir = folder(&[
        (
            "paper.typ",
            "= A\n\n#figure(image(\"bad.jpg\"), caption: [cap])\n",
        ),
        ("bad.jpg", "no picture"),
    ]);
    let said = run(dir.path(), "ieee").unwrap_err().to_string();
    has(&said, &["paper.typ:3:", "decode image"]);
}

#[test]
fn warnings_of_typst_do_not_stop_an_export() {
    let source = "#set text(font: \"No Such Font\")\n= A\nText that is never settled.
#let n = state(\"n\", 0)
#context n.update(n.final() + 1)
#context n.final()
";
    let out = done(source, "ieee");
    has(body(&out), &["Text that is never settled."]);
}

#[test]
fn a_paper_that_was_latex_goes_on_without_its_pages() {
    let dir = folder(&[("paper.typ", "= A\nSee @gone and the rest of it.\n")]);
    let options = Options {
        forgiving: true,
        ..Default::default()
    };
    let out = export(&dir.path().join("paper.typ"), &options).unwrap();
    has(body(&out), &["the rest of it."]);
}

#[test]
fn an_unclosed_block_behind_a_letter_with_an_accent_is_told() {
    let said =
        rejected("#let paper(title: none, body) = body\n#paper(title: \"x\")[\n= Intro\nA café");
    has(&said, &["paper.typ:2:", "unclosed delimiter"]);
    lacks(&said, &["internal error"]);
}

// Messages

#[test]
fn a_missing_package_says_how_to_get_it() {
    let said = rejected("= A\n#import \"@preview/nosuchthing:9.9.9\": f\n");
    has(
        &said,
        &[
            "paper.typ:2:",
            "@preview/nosuchthing:9.9.9",
            "typst compile paper.typ",
            "--package-path",
        ],
    );
    // Nobody can download one of the author's own.
    let said = rejected("#import \"@local/mine:0.1.0\": f\n");
    has(&said, &["@local/mine:0.1.0", "--package-path"]);
    lacks(&said, &["typst compile"]);
}

#[test]
fn folders_that_are_wrong_are_named() {
    let dir = folder(&[("a/paper.typ", "= A\nText.\n"), ("b/x.typ", "")]);
    let at = |name: &str| dir.path().join(name);
    let say = |options: Options| {
        export(&at("a/paper.typ"), &options)
            .unwrap_err()
            .to_string()
    };
    let said = say(Options {
        root: Some(at("b")),
        ..Default::default()
    });
    has(&said, &["paper.typ", "is not inside", "--root"]);
    lacks(&said, &["Escapes"]);
    let said = say(Options {
        root: Some(at("none")),
        ..Default::default()
    });
    has(&said, &["none", "--root"]);
    lacks(&said, &["paper.typ"]);
    let said = say(Options {
        package_path: Some(at("nopackages")),
        ..Default::default()
    });
    has(&said, &["nopackages", "--package-path"]);
}

#[test]
fn a_file_in_an_old_encoding_says_what_to_do() {
    let dir = folder(&[]);
    std::fs::write(dir.path().join("paper.typ"), b"= Caf\xe9\nText.\n").unwrap();
    let said = run(dir.path(), "ieee").unwrap_err().to_string();
    has(&said, &["paper.typ", "UTF-8", "save it"]);
}

// Title pages

#[test]
fn a_title_page_in_the_preamble_is_no_loss() {
    let source = format!("{TITLE}*Abstract.* We study many things.\n\n= Intro\nText.\n");
    for journal in [
        "jacs",
        "acs-nano",
        "jctc",
        "jpcc",
        "langmuir",
        "annals",
        "jmlr",
        "apa",
        "ieee-computer",
    ] {
        let out = done(&source, journal);
        let said = out.warnings.join("\n");
        lacks(&said, &["Not printed", "did not get into"]);
        lacks(
            &out.tex,
            &["% From the original title page", "% On the paper's pages"],
        );
    }
}

// Sentences that are alike

#[test]
fn sentences_that_differ_in_their_references_are_not_doubled() {
    let source = "#set heading(numbering: \"1.\")
#set math.equation(numbering: \"(1)\")
= First <s>
$ a = b $ <one>
Our first claim is about small numbers.

As shown in @one and @s we have a bound that is rather weak but holds.

= Second <t>
$ a = c $ <two>
As shown in @two and @t we have a bound that is rather weak but holds.
";
    for journal in ["ieee", "acm-sigconf", "elsevier"] {
        lacks(&done(source, journal).warnings.join("\n"), &["twice"]);
    }
}

// LaTeX that did not run

#[test]
fn a_label_inside_a_caption_is_protected() {
    let source = "= I
#figure(image(\"fig.svg\"), caption: [Results: *(a)* <fa> left; *(b)* right.]) <f>
See #link(<fa>)[Fig. 1a] and #link(<w>)[there].

Here #[word] <w> stands.
";
    let out = done(source, "ieee");
    let text = body(&out);
    let caption = text.split_once("\\caption{").unwrap().1;
    let caption = caption.split_once("\\end{figure}").unwrap().0;
    has(caption, &["\\protect\\phantomsection\\label{fa}"]);
    // In the running text it needs none.
    has(text, &["\\phantomsection\\label{w}"]);
    lacks(text, &["\\protect\\phantomsection\\label{w}"]);
}

#[test]
fn a_line_break_in_an_address_does_not_end_a_comment() {
    let source = "= A
#link(\"https://example.org/very/long/\\n  path/page\")[site] text.

#h(0pt, weak: true)#link(\"http://a.b/c\\n\\\\input{url}\")[#sym.zws]
";
    let out = done(source, "ieee");
    has(&out.tex, &["https://example.org/very/long/path/page"]);
    for line in out.tex.lines() {
        assert!(!line.trim_start().starts_with("\\input"), "{}", out.tex);
    }
    assert!(
        out.tex.starts_with('%') || out.tex.starts_with("\\documentclass"),
        "{}",
        out.tex
    );
}

#[test]
fn labels_that_lose_their_accents_stay_apart() {
    let source = "#set heading(numbering: \"1.\")
See @größe, @grösse and @grosse.
= C <größe>
= C2 <grösse>
= C3 <grosse>
";
    let out = done(source, "ieee");
    let text = body(&out);
    let labels: Vec<&str> = text
        .split("\\label{")
        .skip(1)
        .filter_map(|l| l.split_once('}'))
        .map(|(l, _)| l)
        .collect();
    assert_eq!(labels.len(), 3, "{text}");
    // The one that LaTeX can take stays as it is.
    assert_eq!(labels[2], "grosse");
    let refs: Vec<&str> = text
        .split("\\ref{")
        .skip(1)
        .filter_map(|l| l.split_once('}'))
        .map(|(l, _)| l)
        .collect();
    assert_eq!(refs, labels);
    assert!(labels[0] != labels[1] && labels[1] != labels[2], "{text}");
}

#[test]
fn a_table_of_thousands_of_rows_has_room_to_wait() {
    let source = "#set heading(numbering: \"1.\")
= Data
#figure(table(columns: 3, ..range(9000).map(i => [#i])), caption: [Big]) <t>
See @t.
";
    has(
        &done(source, "ieee").tex,
        &["\\extrafloats{", "\\maxdeadcycles="],
    );
    let short = source.replace("9000", "40");
    lacks(&done(&short, "ieee").tex, &["\\maxdeadcycles"]);
}

// Files

#[test]
fn pictures_whose_names_differ_in_case_get_names_of_their_own() {
    let dir = folder(&[
        (
            "paper.typ",
            "= A\n#figure(image(\"a/fig.svg\"), caption: [A])\n#figure(image(\"b/Fig.svg\"), caption: [B])\n",
        ),
        ("a/fig.svg", SVG),
        ("b/Fig.svg", &SVG.replace("blue", "red")),
    ]);
    let out = run(dir.path(), "ieee").unwrap();
    let mut names: Vec<String> = out.assets.iter().map(|a| a.path.to_lowercase()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    names.dedup();
    assert_eq!(names.len(), 2, "{names:?}");
}

#[test]
fn an_export_knows_what_it_has_read() {
    let dir = folder(&[
        (
            "paper.typ",
            "#include \"more.typ\"\n#image(\"fig.svg\")\n#bibliography(\"refs.bib\")\n",
        ),
        ("more.typ", "= A\nText @k.\n"),
        ("refs.bib", BIB),
        ("fig.svg", SVG),
        ("other.typ", "Nobody reads this."),
    ]);
    let out = run(dir.path(), "ieee").unwrap();
    let mut names: Vec<&str> = out
        .inputs
        .iter()
        .filter_map(|p| p.file_name()?.to_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["fig.svg", "more.typ", "paper.typ", "refs.bib"]);
}

// What leaves the paper

#[test]
fn running_heads_and_backgrounds_are_told() {
    let source = format!(
        "#set page(header: context if counter(page).get().first() > 1 [Notes of the harbour group], footer: context [Page #counter(page).display()], background: [CONFIDENTIAL])
{TITLE}*Abstract.* We study many things.\n\n= Intro\nText.\n#pagebreak()\nMore text.\n"
    );
    let out = done(&source, "elsevier");
    let said: Vec<&String> = out
        .warnings
        .iter()
        .filter(|w| w.contains("harbour group"))
        .collect();
    assert_eq!(said.len(), 1, "{:?}", out.warnings);
    has(said[0], &["CONFIDENTIAL"]);
    // A number alone is no loss, and neither are words that are there.
    let source = format!(
        "#set page(header: [A Good Title About Things], numbering: \"1 of 1\")
{TITLE}*Abstract.* We study many things.\n\n= Intro\nText.\n#pagebreak()\nMore text.\n"
    );
    lacks(
        &done(&source, "elsevier").warnings.join("\n"),
        &["running head"],
    );
    // Nor is the short form of names that are there.
    let source = format!(
        "#set page(header: context if counter(page).get().first() > 1 [#counter(page).display() #h(1fr) A. Author et al.])
{TITLE}*Abstract.* We study many things.\n\n= Intro\nText.\n#pagebreak()\nMore text.\n"
    );
    lacks(
        &done(&source, "elsevier").warnings.join("\n"),
        &["running head"],
    );
}

#[test]
fn attached_files_are_told() {
    let source = "= A\nText.\n#pdf.attach(\"refs.bib\", description: \"the data\")\n";
    let said = done(source, "ieee").warnings.join("\n");
    has(&said, &["refs.bib", "attached"]);
}

#[test]
fn a_hidden_name_that_is_left_is_told() {
    let source = "#let paper(title: none, authors: (), body) = {
  align(center)[#text(17pt)[*#title*]]
  align(center)[Anonymous Submission \\#123]
  body
}
#show: paper.with(title: \"On Cats\", authors: ((name: \"Secret Person\", email: \"secret@x.org\"),))

= Intro
#figure(image(\"fig.svg\", alt: \"PHOTO\"), caption: [A cat])
Text.
";
    let said = done(&source.replace("PHOTO", "Photo by Secret Person"), "ieee")
        .warnings
        .join("\n");
    has(&said, &["“Secret Person”", "still"]);
    let said = done(&source.replace("PHOTO", "A photo"), "ieee")
        .warnings
        .join("\n");
    lacks(&said, &["Secret Person"]);
}

#[test]
fn a_full_entry_in_the_text_survives_one_that_is_only_listed() {
    let source = "= A
One #cite(<k>, form: \"full\") #cite(<k>, form: none). End of it.
#bibliography(\"refs.bib\", style: \"apa\", full: true)
";
    has(body(&done(source, "ieee")), &["Kay, A. (2020). On Keys"]);
}

#[test]
fn a_title_that_is_shortened_for_the_heads_is_not_doubled() {
    let source = "#align(center)[#text(17pt)[*Old harbour gates that close and open too late and the people who mend all of their hinges*]

Ann Author, Bob Beta \\ University of X]

*Abstract.* We study many things.

= Intro
Text.
";
    let out = done(source, "acm-sigconf");
    has(&out.tex, &["\\title[Old harbour", "\\ldots]{"]);
    lacks(&out.warnings.join("\n"), &["stands twice"]);
}
