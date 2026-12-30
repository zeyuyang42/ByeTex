//! Papers that ask Typst about themselves: counters, queries, places. What
//! Typst prints has to come out here, too.

use byetex_export::{export, Export, Options};

fn run(source: &str) -> Export {
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    std::fs::write(&paper, source).unwrap();
    export(&paper, &Options::default()).unwrap()
}

const BODY: &str = "= Hills <a>\nText of hills.\n== Rivers <b>\nText of rivers.\n=== Banks\n\
                    Text of banks.\n= Methods <c>\nMore.\n== Counting <d>\nWe count.\n";
const NUMBERS: &str = "#set heading(numbering: \"1.1\")\n";

#[test]
fn rules_that_look_into_the_number_of_their_heading() {
    for rule in [
        "#show heading.where(level: 2): it => block[#context numbering(\"A.\", counter(heading).get().at(1)) #it.body]",
        "#show heading.where(level: 3): it => block[#context numbering(\"1)\", counter(heading).get().at(2)) #it.body]",
        "#show heading.where(level: 2): it => context { let (a, b) = counter(heading).get(); block[#a:#b #it.body] }",
        "#show heading.where(level: 2): it => context { assert(counter(heading).get().len() == 2); it }",
        "#show heading.where(level: 2): it => block[#context counter(heading).at(here()).slice(1).at(0)/ #it.body]",
        "#show heading.where(level: 1): it => { it; context { let next = query(selector(heading.where(level: 2)).after(here())).first(); assert(next.level == 2) } }",
    ] {
        let out = run(&format!("{NUMBERS}{rule}\n{BODY}"));
        for title in ["\\section{Hills}", "\\subsection{Rivers}", "\\subsubsection{Banks}", "\\subsection{Counting}"] {
            assert!(out.tex.contains(title), "{rule}\n{}", out.tex);
        }
        assert!(!out.warnings.iter().any(|w| w.contains("asks Typst")), "{:?}", out.warnings);
    }
}

#[test]
fn pages_and_places_are_those_of_the_paper() {
    let out = run(&format!(
        "{NUMBERS}{BODY}\n#pagebreak()\n= Late <e>\n\
         On page #context here().page() we name page #context locate(<a>).page().\n\n\
         It is #context (\"none\", \"alpha\", \"beta\").at(here().page()).\n\n\
         That is #context {{ let y = locate(<c>).position().y - locate(<a>).position().y; assert(y > 0pt); [below] }}.\n"
    ));
    for part in [
        "On page 2 we name page \\pageref{a}",
        "It is beta",
        "That is below",
    ] {
        assert!(out.tex.contains(part), "{part}\n{}", out.tex);
    }
}

#[test]
fn one_part_that_cannot_be_read_does_not_cost_the_paper() {
    // It fails wherever there is no page behind the text.
    let out = run(&format!(
        "{NUMBERS}{BODY}\n#context if target() == \"paged\" and page.width != 595.28pt and here().position().x == 0pt {{ panic(\"no\") }}\n\nThe end.\n"
    ));
    assert!(out.tex.contains("The end."), "{}", out.tex);
    // What Typst itself refuses is still an error.
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    std::fs::write(&paper, "= One\n#context query(heading).at(3)").unwrap();
    assert!(export(&paper, &Options::default()).is_err());
}

#[test]
fn layout_tells_the_room_there_is() {
    let out = run(
        "#set page(width: 400pt, margin: 50pt)\n= One\n\
         #layout(s => { assert(s.width == 300pt); [Wide.] })\n\n\
         #block(width: 5cm, layout(s => { assert(s.width < 150pt); [Narrow.] }))\n\n\
         #grid(columns: (1fr, 1fr), layout(s => { assert(s.width < 160pt); [Half.] }), [Other.])\n",
    );
    for part in ["Wide.", "Narrow.", "Half."] {
        assert!(out.tex.contains(part), "{part}\n{}", out.tex);
    }
    assert!(
        !out.warnings.iter().any(|w| w.contains("asks Typst")),
        "{:?}",
        out.warnings
    );
}

#[test]
fn a_figure_asks_for_its_number_where_it_stands() {
    let paper = r##"
#let late = state("late", false)
#let by(n) = context {
  let h = counter(heading).get().first()
  numbering(if late.get() { "A.1" } else { "1.1" }, h, n)
}
#set heading(numbering: "1.1")
#show heading.where(level: 1): it => { counter(figure.where(kind: image)).update(0); it }
#set figure(numbering: n => by(n))
#set math.equation(numbering: n => [(#by(n))])
= Hills
#figure(rect(), caption: [One.])
#figure(rect(), caption: [Two.])
= Oxen
#figure(rect(), caption: [Three.])
See @more.
#late.update(true)
#counter(heading).update(0)
#set heading(numbering: "A.1")
= More
#figure(rect(), caption: [Four.])
$ x = 1 $ <more>
"##;
    let shown = run(paper).tex;
    let at = |s: &str| {
        shown
            .find(s)
            .unwrap_or_else(|| panic!("missing {s}\n{shown}"))
    };
    assert!(
        at("\\arabic{section}.\\arabic{figure}") < at("One."),
        "{shown}"
    );
    let four = at("\\Alph{section}.\\arabic{figure}");
    assert!(at("Three.") < four && four < at("Four."), "{shown}");
    assert_eq!(
        shown.matches("\\renewcommand{\\thefigure}").count(),
        2,
        "{shown}"
    );
}
