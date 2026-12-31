//! Numbers of headings, statements, figures and tables are the ones that the
//! author's PDF prints, however the author counts.

use std::fs;

use byetex_export::{export, Export, Options};

fn run(journal: &str, body: &str) -> Export {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    fs::write(&path, body).unwrap();
    let options = Options {
        journal: journal.into(),
        ..Default::default()
    };
    export(&path, &options).unwrap()
}

#[track_caller]
fn has(tex: &str, needles: &[&str]) {
    for needle in needles {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
}

const APPENDIX: &str = "#set heading(numbering: \"1.\")\n= One <one>\nText.\n= Two\nText.\n\
                        #counter(heading).update(0)\n";

#[track_caller]
fn missing(tex: &str, unwanted: &[&str]) {
    for text in unwanted {
        assert!(!tex.contains(text), "unwanted {text}\n{tex}");
    }
}

#[test]
fn an_appendix_may_count_s1_s2() {
    let source = format!(
        "{APPENDIX}#set heading(numbering: \"S1\", supplement: [Appendix])\n= Data <data>\nText.\n\
         = Proofs <proofs>\nSee @one, @data and Appendix S2."
    );
    for journal in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        let tex = run(journal, &source).tex;
        has(
            &tex,
            &[
                "\\setcounter{section}{0}\n\\renewcommand{\\thesection}{S\\arabic{section}}",
                "Appendix~\\ref{data}",
            ],
        );
        missing(&tex, &["\\appendix", "\\appendices"]);
        assert_eq!(tex.matches("\\setcounter{section}").count(), 1, "{tex}");
    }
}

#[test]
fn a_second_appendix_counts_its_own_way() {
    let source = format!(
        "{APPENDIX}#set heading(numbering: \"A.1\", supplement: [Appendix])\n= Data\nText.\n\
         #counter(heading).update(0)\n#set heading(numbering: \"S1\", supplement: [Supplement])\n\
         = Proofs <proofs>\nSee @proofs."
    );
    let tex = run("ieee", &source).tex;
    has(
        &tex,
        &[
            "\\appendices",
            "\\let\\section\\@IEEEappendixsavesection",
            "{S\\arabic{section}}",
            "Supplement~\\ref{proofs}",
        ],
    );
    let tex = run("elsevier", &source).tex;
    has(&tex, &["\\appendix", "Supplement~\\ref{proofs}"]);
}

#[test]
fn sections_go_on_after_the_appendix() {
    let source = "#set heading(numbering: \"1.\")\n= One\nText.\n= Two\nText.\n\
                  #counter(heading).update(0)\n#set heading(numbering: \"A.\", supplement: [Appendix])\n= Data\nText.\n\
                  #counter(heading).update(2)\n#set heading(numbering: \"1.\", supplement: [Section])\n= Three <three>\nSee @three.";
    let tex = run("acm-sigconf", source).tex;
    has(
        &tex,
        &[
            "\\let\\mainsection\\thesection",
            "\\setcounter{section}{2}\n\\let\\thesection\\mainsection",
            "Section~\\ref{three}",
        ],
    );
}

#[test]
fn the_number_may_bring_the_word() {
    let source = format!(
        "{APPENDIX}#set heading(numbering: n => \"Appendix \" + numbering(\"A\", n), supplement: none)\n\
         = Data <data>\nSee @data."
    );
    has(&run("ieee", &source).tex, &["See Appendix~\\ref{data}"]);
    // The class prints it there.
    has(&run("elsevier", &source).tex, &["See \\ref{data}"]);
}

#[test]
fn letters_from_the_start_are_sections() {
    let source = "#set heading(numbering: \"A.1\")\n= One <one>\nText.\n= Two\nSee @one.";
    has(&run("elsevier", source).tex, &["See Section~\\ref{one}"]);
}

#[test]
fn figures_of_the_supplement_count_s1() {
    let source = "#figure(rect(), caption: [One]) <a>\n#figure(rect(), caption: [Two])\n\
                  #counter(figure.where(kind: image)).update(0)\n#set figure(numbering: n => \"S\" + str(n))\n\
                  #figure(rect(), caption: [Three]) <c>\nSee @c.";
    for journal in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        let tex = run(journal, source).tex;
        has(
            &tex,
            &["\\renewcommand{\\thefigure}{S\\arabic{figure}}\n\\setcounter{figure}{0}\n"],
        );
    }
}

#[test]
fn figures_may_count_by_section() {
    let source = "#set heading(numbering: \"1.\")\n#show heading.where(level: 1): it => { counter(figure.where(kind: image)).update(0); it }\n\
                  #set figure(numbering: n => numbering(\"1.1\", counter(heading).get().first(), n))\n\
                  = One\n#figure(rect(), caption: [A])\n= Two\n#figure(rect(), caption: [B])";
    let tex = run("elsevier", source).tex;
    has(
        &tex,
        &[
            "\\counterwithin{figure}{section}",
            "\\renewcommand{\\thefigure}{\\arabic{section}.\\arabic{figure}}",
        ],
    );
    missing(&tex, &["\\setcounter"]);
}

#[test]
fn elsevier_figures_count_on_in_the_appendix() {
    let source = format!(
        "#figure(rect(), caption: [A])\n{APPENDIX}#set heading(numbering: \"A.1\")\n= Data\n#figure(rect(), caption: [B])"
    );
    let tex = run("elsevier", &source).tex;
    has(&tex, &["\\renewcommand{\\thefigure}{\\arabic{figure}}"]);
    let tex = run("ieee", &source).tex;
    missing(&tex, &["\\thefigure"]);
}

#[test]
fn numbers_that_skip_and_words_that_change() {
    let source = "#figure(rect(), caption: [A])\n#counter(figure.where(kind: image)).update(4)\n\
                  #figure(rect(), caption: [B])\n#counter(figure.where(kind: image)).update(0)\n\
                  #figure(rect(), caption: [C], supplement: [Extended Data Fig.]) <c>\nSee @c.";
    let tex = run("acm-sigconf", source).tex;
    has(
        &tex,
        &[
            "\\setcounter{figure}{4}",
            "\\renewcommand{\\figurename}{Extended Data Fig.}",
            "\\setcounter{figure}{0}",
            "See Extended Data Fig.~\\ref{c}",
        ],
    );
}

#[test]
fn a_restated_theorem_keeps_its_number() {
    let make = "#let th(n: context counter(\"t\").display(), body) = { counter(\"t\").step(); block[*Theorem #n.* #emph(body)] }\n\
                #show figure.where(kind: \"thm\"): it => it.body\n\
                #let main = figure(kind: \"thm\", supplement: \"Theorem\", numbering: \"1\", align(left)[*Theorem 1.* _All is well._])\n";
    let rest = "#main <main>\n\nText.\n\n*Theorem 2.* _More is well._\n\nWe restate it.\n\n";
    for again in [
        "*Theorem #ref(<main>, supplement: none).* _All is well._",
        "*@main (restated).* _All is well._",
    ] {
        let tex = run("lncs", &format!("{make}{rest}{again}\n\nText. See @main.")).tex;
        missing(&tex, &["\\textbf{\\ref", "\\textbf{Theorem"]);
        assert_eq!(tex.matches("\\begin{theorem}").count(), 3, "{tex}");
        has(
            &tex,
            &["{\\renewcommand{\\thetheorem}{\\ref{main}}%\n\\begin{theorem}"],
        );
    }
}

#[test]
fn equations_count_on_in_the_appendix() {
    let source = format!(
        "#set math.equation(numbering: \"(1)\")\n$ a $\n{APPENDIX}#set heading(numbering: \"A.1\")\n= Data\n$ b $ <b>\nSee @b."
    );
    let on = ["\\setcounter{equation}{1}\n\\counterwithout{equation}{section}"];
    has(&run("elsevier", &source).tex, &on);
    missing(&run("ieee", &source).tex, &["\\counterwithout"]);
}

#[test]
fn a_number_may_ask_for_the_chapter() {
    let source = "#let chapter = state(\"c\", 4)\n#set figure(numbering: n => [#context chapter.get().#n])\n\
                  #figure(rect(), caption: [A])\nText.";
    for journal in ["ieee", "lncs"] {
        has(
            &run(journal, source).tex,
            &["\\renewcommand{\\thefigure}{4.\\arabic{figure}}"],
        );
    }
}

#[test]
fn springer_counts_statements_of_the_author_by_section() {
    let source = "#set heading(numbering: \"1\")\n= One\n*Claim 1.1.* _It is so._\n\n*Claim 1.2.* _It is so._\n\n\
                  = Two\n*Claim 2.1.* _It is so._\n\nText.";
    let tex = run("lncs", source).tex;
    missing(&tex, &["{arabic"]);
    has(&tex, &["{\\thesection.\\arabic{claimenv}}"]);
}

#[test]
fn classes_that_print_figures_in_their_own_way() {
    let source = "#set heading(numbering: \"1.\")\n= One\n#figure(rect(), caption: [One]) <a>\n\
                  #counter(figure.where(kind: image)).update(0)\n#set figure(numbering: n => \"S\" + str(n))\n\
                  #figure(rect(), caption: [Two]) <b>\nSee @a and @b.";
    // Figures of these stand at the end, and so must what changes their numbers.
    for journal in ["apa", "asce", "worlddev"] {
        let tex = run(journal, source).tex;
        has(
            &tex,
            &["\\gdef\\thefigure{S\\arabic{figure}}\n\\setcounter{figure}{0}\n"],
        );
        let start = tex.rfind("\\begin{figure}").unwrap();
        assert!(tex[start..].contains("\\gdef\\thefigure"), "{tex}");
    }
    let tex = run("nature", source).tex;
    has(
        &tex,
        &["\\caption{\\label{a}One}", "\\caption{\\label{b}Two}"],
    );
    missing(&tex, &["\\thefigure"]);
    let words = "#figure(rect(), caption: [One])\n\
                 #figure(rect(), caption: [Two], supplement: [Supplementary Figure])";
    has(
        &run("mnras", words).tex,
        &["\\def\\fnum@figure{Supplementary Figure \\thefigure}"],
    );
}

#[test]
fn equations_follow_sections_of_any_kind() {
    let eq = "#set math.equation(numbering: n => numbering(\"(1.1)\", counter(heading).get().first(), n))\n";
    let own = "#set math.equation(numbering: n => \"(S\" + str(counter(heading).get().first()) + \".\" + str(n) + \")\")\n";
    let source = format!(
        "{eq}{APPENDIX}$ a $\n#counter(math.equation).update(0)\n{own}\
         #set heading(numbering: \"S1\", supplement: [Appendix])\n= Data\n$ b $ <b>\n$ c $\nSee @b."
    );
    for journal in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        let tex = run(journal, &source).tex;
        missing(&tex, &["\\tag{"]);
        assert_eq!(tex.matches("\\setcounter{section}").count(), 1, "{tex}");
    }
}

#[test]
fn numbered_lines_in_italics_are_headings_too() {
    let text = "We look at the oxen for a long time and write down what they do.";
    let typed = format!(
        "*1. Introduction*\n\n{text}\n\n*2. Data and Method*\n\n_2.1 Sample_\n\n{text}\n\n_2.2 Event study_\n\n{text}\n\n\
         *3. Results*\n\n_3.1. First look_\n\n{text}\n\n*4. Conclusion*\n\n{text}\n"
    );
    let marked = format!(
        "#set heading(numbering: \"1.\")\n= Introduction\n{text}\n\n= Data and Method\n\n*_2.1 Sample_*\n\n{text}\n\n*_2.2 Event study_*\n\n{text}\n\n\
         = Results\n\n*3.1. First look*\n\n{text}\n\n= Conclusion\n{text}\n"
    );
    for source in [typed, marked] {
        let tex = run("ieee", &source).tex;
        for title in ["Sample", "Event study", "First look"] {
            assert!(
                tex.contains(&format!("\\subsection{{{title}}}")),
                "{title}\n{tex}"
            );
        }
    }
    // Not the next number.
    let source = format!(
        "#set heading(numbering: \"1.\")\n= One\n{text}\n\n_1.5 metres_\n\n{text}\n\n= Two\n{text}"
    );
    let tex = run("ieee", &source).tex;
    assert!(!tex.contains("subsection"), "{tex}");
}

#[test]
fn words_that_a_rule_adds_to_a_title_are_kept() {
    let body = "#align(center)[#text(17pt)[*On Oxen*]\n\nAda Smith]\n\n#set heading(numbering: \"1.1\")\n#show heading.where(level: 2): it => RULE\n= Hills\nWords.\n== Oxen\nWords.\n== Cows\nWords.\n";
    let parent = "query(heading.where(level: 1).before(here())).last().body";
    for (rule, title) in [
        ("block(context [#parent: #it.body])".replace("#parent", &format!("#{parent}")), "\\subsection{Hills: Oxen}"),
        (format!("block[#context counter(heading).display() #it.body #text(8pt, context [in #{parent}])]"), "\\subsection{Oxen in Hills}"),
        ("block[Part #counter(heading).display(): #it.body]".into(), "\\subsection{Oxen}"),
        ("block[#counter(heading).display() | #upper(it.body)]".into(), "\\subsection{Oxen}"),
    ] {
        let source = body.replace("RULE", &rule);
        let dir = tempfile::tempdir().unwrap();
        let paper = dir.path().join("paper.typ");
        std::fs::write(&paper, source).unwrap();
        let out = byetex_export::export(&paper, &byetex_export::Options::default()).unwrap();
        assert!(out.tex.contains(title), "{rule}\n{}", out.tex);
    }
}

#[test]
fn an_appendix_of_a_chapter_has_letters() {
    for (sections, appendix, word) in [
        (
            "\"4.\" + numbering(\"1.1\", ..n.pos())",
            "\"4.\" + numbering(\"A.1\", ..n.pos())",
            "Appendix",
        ),
        (
            "\"3-\" + numbering(\"1.1\", ..n.pos())",
            "\"3-\" + numbering(\"A.1\", ..n.pos())",
            "Appendix",
        ),
        (
            "\"II.\" + numbering(\"1.1\", ..n.pos())",
            "\"II.\" + numbering(\"A.1\", ..n.pos())",
            "Appendix",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p.typ");
        let source = format!(
            "#set heading(numbering: (..n) => {sections})\nSee @ap.\n= First\nText.\n= Second\nText.\n\
             #counter(heading).update(0)\n#set heading(numbering: (..n) => {appendix}, supplement: [{word}])\n\
             = Tables <ap>\nText.\n= Proofs\nText.\n"
        );
        std::fs::write(&path, source).unwrap();
        let tex = byetex_export::export(&path, &byetex_export::Options::default())
            .unwrap()
            .tex;
        assert!(
            tex.contains("\\appendix\n") || tex.contains("\\appendices\n"),
            "{tex}"
        );
        assert!(tex.contains("See Appendix~\\ref{ap}"), "{tex}");
    }
}
