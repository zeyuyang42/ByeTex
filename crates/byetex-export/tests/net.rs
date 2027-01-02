//! The safety net: words that the pages print and the export lacks are put
//! back or told, and papers that came through whole are left alone.

use byetex_export::ir::{Block, Inline, Paper};
use byetex_export::{export, journals, net, read, write, Options};

fn paper(source: &str) -> Paper {
    paper_with(source, &Options::default())
}

fn paper_with(source: &str, options: &Options) -> Paper {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    std::fs::write(&path, source).unwrap();
    read(&path, options).unwrap()
}

fn tex(paper: &Paper) -> String {
    write::write(paper, journals::find("ieee").unwrap()).tex
}

/// What the net says about a paper as it was read.
fn alarms(source: &str) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    std::fs::write(&path, source).unwrap();
    let export = export(&path, &Options::default()).unwrap();
    let ours = |w: &String| {
        [
            "did not get into",
            "put back",
            "came out twice",
            "stand twice",
            "does not print",
            "stands twice",
        ]
        .iter()
        .any(|part| w.contains(part))
    };
    export.warnings.into_iter().filter(ours).collect()
}

const HEAD: &str = "#set heading(numbering: \"1.\")
#align(center)[#text(17pt)[*Tidal gates in shallow harbours*]

Ann Bee, North University]

*Abstract.* We watched forty gates over two winters and count the failures.

";

const BODY: &str = "= Introduction
Harbour gates fail more often than their builders expected. Nobody has counted them.

The oldest gate was built by monks who needed calm water for their eels.
It still opens twice a day. Local children bet on the exact minute.

= How we measured
A pressure sensor sat behind every gate and wrote its readings to a card.

$ p = rho g h $

Later the cards were read by two students who did not know each other's results.

- Mud covered three sensors in the first week.
- Otters removed another one before Christmas.

Nothing else went wrong during the second winter, which was unusually mild.

== Weather
Storm days were left out, because the harbour master closed every gate by hand.
";

/// Where the paragraph with these words stands.
fn at(paper: &Paper, words: &str) -> usize {
    let has = |b: &Block| match b {
        Block::Par(body) | Block::Heading { body, .. } => format!("{body:?}").contains(words),
        Block::List(_) => format!("{b:?}").contains(words),
        _ => false,
    };
    paper.body.iter().position(has).unwrap_or(usize::MAX)
}

fn whole() -> Paper {
    let paper = paper(&format!("{HEAD}{BODY}"));
    assert!(!paper.printed.pieces.is_empty());
    paper
}

/// Takes the block with these words out and lets the net look.
fn without(words: &str) -> Paper {
    let mut paper = whole();
    let place = at(&paper, words);
    paper.body.remove(place);
    net::mend(&mut paper);
    paper
}

#[test]
fn a_lost_paragraph_returns_to_its_place() {
    for words in [
        "Harbour gates fail",
        "oldest gate",
        "A pressure sensor",
        "Later the cards",
        "Nothing else",
        "Storm days",
    ] {
        let paper = without(words);
        assert_eq!(at(&paper, words), at(&whole(), words), "{words}");
        assert_eq!(paper.body.len(), whole().body.len(), "{words}");
        let back = |w: &&String| w.contains("put back as plain text") && w.contains(words);
        assert_eq!(paper.warnings.iter().filter(back).count(), 1, "{words}");
        assert!(!tex(&paper).contains("On the paper's pages"), "{words}");
    }
}

#[test]
fn a_lost_heading_returns_as_a_heading() {
    let paper = without("How we measured");
    let place = at(&paper, "How we measured");
    assert_eq!(place, at(&whole(), "How we measured"));
    assert!(matches!(
        paper.body[place],
        Block::Heading {
            level: 1,
            numbered: true,
            ..
        }
    ));
    assert!(tex(&paper).contains("\\section{How we measured}"));
}

#[test]
fn a_lost_sentence_returns_to_its_paragraph() {
    let first =
        "Harbour gates fail more often than their builders expected. Nobody has counted them.";
    let second =
        "for their eels. It still opens twice a day. Local children bet on the exact minute.";
    for (words, with, whole) in [
        ("Nobody has counted them.", "Harbour gates", first),
        ("It still opens twice a day.", "oldest gate", second),
        (
            "Local children bet on the exact minute.",
            "oldest gate",
            second,
        ),
    ] {
        let mut paper = paper(&format!("{HEAD}{BODY}"));
        let blocks = paper.body.len();
        let place = at(&paper, with);
        let Block::Par(body) = &mut paper.body[place] else {
            panic!();
        };
        for inline in body.iter_mut() {
            if let Inline::Text(text) = inline {
                *text = text.replace(words, "");
            }
        }
        net::mend(&mut paper);
        let text = tex(&paper).split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(text.contains(whole), "{words}: {text}");
        assert_eq!(paper.body.len(), blocks, "{words}");
    }
}

#[test]
fn a_second_copy_is_dropped() {
    let mut paper = whole();
    let place = at(&paper, "A pressure sensor");
    let copy = paper.body[place].clone();
    paper.body.push(copy);
    net::mend(&mut paper);
    assert_eq!(paper.body.len(), whole().body.len());
    assert_eq!(tex(&paper).matches("A pressure sensor").count(), 1);
    assert!(paper.warnings.iter().any(|w| w.contains("came out twice")));
}

#[test]
fn words_the_pages_do_not_print_are_told() {
    let mut paper = whole();
    paper.body.push(Block::Par(vec![Inline::Text(
        "Seventeen purple elephants quietly juggled porcelain teapots yesterday.".into(),
    )]));
    net::mend(&mut paper);
    assert!(paper
        .warnings
        .iter()
        .any(|w| w.contains("does not print them")));
    assert!(tex(&paper).contains("purple elephants"));
}

#[test]
fn what_has_no_clear_place_is_told() {
    let mut paper = whole();
    // The net has not looked at the model here, as if the writer had lost it.
    let place = at(&paper, "oldest gate");
    paper.body.remove(place);
    let export = write::write(&paper, journals::find("ieee").unwrap());
    let head: Vec<&str> = export.tex.lines().take(2).collect();
    assert_eq!(head[0], "% On the paper's pages, but not in this file:");
    assert!(head[1].starts_with("% Page 1: The oldest gate was built by monks"));
    assert!(export
        .warnings
        .iter()
        .any(|w| w.contains("did not get into the LaTeX") && w.contains("page 1, after")));
}

#[test]
fn whole_papers_are_left_alone() {
    let long = "#lorem(400)\n\n#lorem(180)\n\n";
    let papers: &[(&str, String)] = &[
        ("plain", format!("{HEAD}{BODY}")),
        (
            "running heads and line numbers",
            format!(
                "#set page(header: [Bee and others: tidal gates again], footer: context [Harbour letters #counter(page).display()], numbering: \"1\")\n#set par.line(numbering: \"1\")\n{HEAD}{BODY}{long}"
            ),
        ),
        (
            "narrow columns with hyphens",
            format!("#set page(columns: 3, width: 14cm)\n#set par(justify: true)\n#set text(hyphenate: true)\n{HEAD}{BODY}{long}"),
        ),
        (
            "contents",
            format!("{HEAD}#outline()\n{BODY}#outline(target: figure, title: [Figures])\n"),
        ),
        (
            "a drawing with words",
            format!("{HEAD}{BODY}#figure(box(width: 6cm, height: 3cm, stroke: 1pt)[#place(top + left)[upstream water level]#place(bottom + right)[downstream silt deposit]], caption: [Both sides of one gate in winter.])\n"),
        ),
        (
            "notes over a page break",
            format!("#set page(height: 9cm)\n{HEAD}{BODY}#lorem(60)#footnote[Eels were later counted by hand. #lorem(50)] #lorem(120)#footnote[The otter came back in March.]\n"),
        ),
        (
            "tables with spans",
            format!("{HEAD}{BODY}#figure(table(columns: 3, table.cell(rowspan: 2)[Gate name], table.cell(colspan: 2)[Failures in winter], [first year], [second year], [Eel gate north], [12.5], [13.75], [Monk gate south], [4.25], [8.125]), caption: [Failures of all the gates.])\n"),
        ),
        (
            "formulas in the words",
            format!("{HEAD}{BODY}The H#sub[2]SO#sub[4] bath and the CO#sub[2]-rich air gave $Delta$AIC values of $10^(-3)$ for $n$-fold covers and $\"mean pressure\"$.\n"),
        ),
        (
            "pseudocode",
            format!("{HEAD}{BODY}#figure(kind: \"algorithm\", supplement: [Algorithm], caption: [Opening one gate])[\n#set align(left)\n+ *if* water is high *then*\n  + lift the heavy wooden bar\n+ *else* wait for the evening tide\n]\n```py\ndef open_gate(level):\n    return level > 3  # metres above mud\n```\n"),
        ),
        (
            "Chinese",
            format!("{HEAD}{BODY}= 引言\n港口的闸门比建造者预期的更经常失效。没有人统计过它们。\n\n最古老的闸门由僧侣建造。\n"),
        ),
        (
            "boxes and columns",
            format!("{HEAD}#columns(2)[{BODY}]\n#rect[Keep the children away from every gate in stormy weather.]\n#grid(columns: 2, gutter: 9pt, [Left half of a grid with words.], [Right half that has others.])\n#place(bottom, float: true)[A floating remark about eels and monks.]\n"),
        ),
        (
            "right to left",
            format!("{HEAD}{BODY}#text(dir: rtl, lang: \"he\")[השערים נכשלים לעתים קרובות יותר ממה שציפו הבונים.]\n"),
        ),
        (
            "typed references",
            format!("{HEAD}{BODY}#heading(numbering: none)[References]\n+ A. Bee. _On gates_. Harbour Letters 12, 34--56, 2019.\n+ C. Dee and E. Eff. _On eels_. Monk Press, 1987.\n"),
        ),
    ];
    let mut wrong = Vec::new();
    for (name, source) in papers {
        for alarm in alarms(source) {
            wrong.push(format!("{name}: {alarm}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_paper_without_pages_still_comes_out() {
    // Typst cannot lay this out for pages, which only a paper that was LaTeX
    // is forgiven.
    let forgiving = Options {
        forgiving: true,
        ..Default::default()
    };
    let source = format!("{HEAD}{BODY}#context if target() == \"paged\" {{ panic(\"no\") }}\n");
    let paper = paper_with(&source, &forgiving);
    assert!(paper.printed.pieces.is_empty());
    let mut other = paper.clone();
    net::mend(&mut other);
    assert_eq!(paper.warnings, other.warnings);
    assert!(tex(&paper).contains("Harbour gates fail"));
}

#[test]
fn a_paragraph_of_well_known_words_is_missed_too() {
    let words = "The mild winter closed every sensor behind the gates";
    let source = format!("{HEAD}{BODY}{words}, unexpectedly.\n\n= The mild winter\nIt ended.\n");
    for gone in [words, "The mild winter\")"] {
        let mut paper = paper(&source);
        let blocks = paper.body.len();
        let place = at(&paper, gone);
        paper.body.remove(place);
        net::mend(&mut paper);
        assert_eq!(paper.body.len(), blocks, "{gone}: {:?}", paper.warnings);
        assert!(at(&paper, gone.trim_end_matches("\")")) <= place, "{gone}");
    }
}

#[test]
fn the_class_prints_its_own_word_above_the_abstract() {
    let head = "#align(center)[#text(17pt)[*Tidal gates in shallow harbours*]

Ann Bee, North University]

#heading(numbering: none)[Executive Summary]
We watched forty gates over two winters and count the failures.

#set heading(numbering: \"1.\")
";
    assert_eq!(alarms(&format!("{head}{BODY}")), Vec::<String>::new());
}

#[test]
fn addresses_of_links_are_kept_or_told() {
    let p = paper(
        "#align(center)[#text(17pt)[*Tidal gates in shallow harbours*]\\ Ada Smith\\ #link(\"https://example.org/tidal_gates\")[Code] #h(1em) #link(\"https://orcid.org/0000-0001-2345-6789\")[ORCID 0000-0001-2345-6789]]\n\n= One\nSee #link(\"https://example.net/a~b_c/?x=1&y=2\")[the data] and #link(\"https://example.com/100%25\").",
    );
    let out = write::write(&p, journals::find("ieee").unwrap());
    assert!(
        out.tex
            .contains("% A link of the original: Code: https://example.org/tidal_gates\n"),
        "{}",
        out.tex
    );
    assert_eq!(
        out.tex.matches("% A link of the original").count(),
        1,
        "{}",
        out.tex
    );
    assert!(out
        .warnings
        .iter()
        .any(|w| w.contains("Code: https://example.org/tidal_gates")));
}

const LONG: &str = "We watched forty gates of $n$ harbours over two long winters and count \
     the failures by hand, because no harbour master kept a list that others could read.";

/// A paper whose abstract has a formula, with a sentence after every section.
fn with_formula() -> Paper {
    let paper = paper(&format!(
        "#align(center)[#text(17pt)[*Tidal gates in shallow harbours*]\n\nAnn Bee, North University]\n\n\
         *Abstract.* {LONG}\n\n{BODY}"
    ));
    assert!(!paper.front.abstract_.is_empty());
    paper
}

fn count(tex: &str, words: &str) -> usize {
    let tex = tex.split_whitespace().collect::<Vec<_>>().join(" ");
    tex.matches(words).count()
}

#[test]
fn an_abstract_that_stands_in_the_text_too_goes_with_its_title() {
    let mut paper = with_formula();
    let copy = paper.front.abstract_.clone();
    let title = Block::Align(
        byetex_export::ir::Align::Center,
        vec![Block::Par(vec![Inline::Text(
            "Tidal gates in shallow harbours".into(),
        )])],
    );
    paper.body.splice(0..0, std::iter::once(title).chain(copy));
    net::mend(&mut paper);
    let tex = tex(&paper);
    assert_eq!(count(&tex, "no harbour master kept"), 1, "{tex}");
    assert_eq!(count(&tex, "Tidal gates in shallow harbours"), 1, "{tex}");
    assert!(paper.warnings.iter().any(|w| w.contains("came out twice")));
}

#[test]
fn a_note_that_repeats_the_abstract_goes() {
    let mut paper = with_formula();
    let Block::Par(body) = paper.front.abstract_[0].clone() else {
        panic!()
    };
    paper.front.thanks.push(body);
    net::mend(&mut paper);
    assert!(paper.front.thanks.is_empty(), "{:?}", paper.front.thanks);
    assert_eq!(count(&tex(&paper), "no harbour master kept"), 1);
}

#[test]
fn a_copy_that_cannot_go_is_told() {
    let mut paper = with_formula();
    let Block::Par(body) = paper.front.abstract_[0].clone() else {
        panic!()
    };
    let at = paper
        .body
        .iter()
        .position(|b| matches!(b, Block::Par(_)))
        .unwrap();
    let Block::Par(first) = &mut paper.body[at] else {
        panic!()
    };
    first.push(Inline::Text(" ".into()));
    first.extend(body);
    net::mend(&mut paper);
    let export = write::write(&paper, journals::find("ieee").unwrap());
    assert!(
        export.warnings.iter().any(|w| w.contains("stands twice")),
        "{:?}",
        export.warnings
    );
}

#[test]
fn what_the_pages_say_twice_may_stand_twice() {
    let words =
        "The keeper of the gate wrote down the hour, the wind, the height of the water and \
         the name of every ship that passed.";
    let source = format!("{HEAD}{BODY}\n\n{words}\n\nLater he did so again. {words}\n");
    assert_eq!(alarms(&source), Vec::<String>::new());
}

#[test]
fn a_lost_passage_returns_with_its_formulas() {
    let source = format!(
        "{HEAD}{BODY}\n\nThe pressure $p_0^2$ behind the gate was read twice by both of the students.\n\n\
         The end of the story is short.\n"
    );
    let mut paper = paper(&source);
    let at = at(&paper, "The pressure");
    paper.body.remove(at);
    net::mend(&mut paper);
    assert!(
        tex(&paper).contains("The pressure $p_0^2$ behind the gate"),
        "{}",
        tex(&paper)
    );
}

#[test]
fn a_second_abstract_returns_to_the_first() {
    let mut paper = with_formula();
    let lost = paper.front.abstract_.clone();
    paper.front.abstract_.clear();
    // The page has both: one in English, one in another language.
    let source = format!(
        "#align(center)[#text(17pt)[*Tidal gates in shallow harbours*]\n\nAnn Bee, North University]\n\n\
         *Abstract.* {LONG}\n\nNous avons compté pendant deux longs hivers les pannes de quarante \
         portes dans $n$ ports, faute de liste que chacun puisse lire.\n\n{BODY}"
    );
    let mut both = self::paper(&source);
    both.front.abstract_ = lost;
    both.body
        .retain(|b| !matches!(b, Block::Par(p) if format!("{p:?}").contains("quarante")));
    net::mend(&mut both);
    assert!(
        tex(&both)
            .split("\\end{abstract}")
            .next()
            .unwrap_or_default()
            .contains("portes dans $n$ ports"),
        "{}",
        tex(&both)
    );
}

#[test]
fn a_note_that_typst_swallows_is_told() {
    let source = format!(
        "#set page(columns: 2)\n#place(top, float: true, scope: \"parent\")[#align(center)[\n\
         #text(17pt)[*Tidal gates in shallow harbours*]#footnote(numbering: \"*\")[This work was \
         paid for by the Harbour Trust of the North, project LAI-77.]\n\nAnn Bee, North University]\n\n\
         *Abstract.* We watched forty gates over two winters.]\n\n{BODY}"
    );
    let paper = paper(&source);
    let tex = write::write(&paper, journals::find("ieee").unwrap()).tex;
    assert_eq!(tex.matches("Harbour Trust").count(), 1, "{tex}");
    assert!(net::lost_notes(&paper, &tex).is_empty());
    let tex = "\\begin{document}\nText.\n% the Harbour Trust\n\\end{document}\n";
    let lost = net::lost_notes(&paper, tex);
    assert!(lost[0].starts_with("This work was paid for"), "{lost:?}");
    // The pages have no such words.
    let missing = net::missing(&paper, tex);
    assert!(!missing.iter().any(|l| l.text.contains("Trust")));
}

#[test]
fn five_common_words_are_missed_in_the_model_and_in_the_file() {
    let paper = whole();
    let tex = tex(&paper);
    let words = "because the harbour master closed every gate";
    let short = tex.replace(words, "");
    assert_ne!(tex, short);
    let missing = net::missing(&paper, &short);
    assert!(
        missing
            .iter()
            .any(|l| l.text.contains("master closed every")),
        "{missing:?}"
    );
}

#[test]
fn an_address_that_the_class_prints_for_every_author_is_no_repeat() {
    let source = "#align(center)[#text(17pt)[*Tidal gates in shallow harbours*]\n\n\
        Ann Bee#super[1], Cleo Dee#super[1], and Eve Fox#super[1]\n\n\
        #super[1]Institute for the Study of Coastal Engineering and Tides, North University, Port Lister, United Kingdom]\n\n\
        *Abstract.* We watched forty gates over two winters and counted the failures by hand.\n\n";
    let paper = paper(&format!("{source}{BODY}"));
    let export = write::write(&paper, journals::find("ieee").unwrap());
    assert!(
        !export.warnings.iter().any(|w| w.contains("twice")),
        "{:?}",
        export.warnings
    );
}

#[test]
fn a_mail_in_a_note_that_typst_swallows_is_not_published() {
    let mut paper = whole();
    paper.printed.swallowed = vec!["Contact author: ann@north.example.org".into()];
    let export = write::write(&paper, journals::find("ieee").unwrap());
    let told = "% A footnote that Typst does not print: Contact author: [an e-mail address]\n";
    assert!(export.tex.starts_with(told), "{}", export.tex);
    let all = format!("{}{:?}", export.tex, export.warnings);
    assert!(!all.contains("ann@"), "{all}");
}

#[test]
fn a_mail_that_is_only_in_a_comment_is_told() {
    let source = format!(
        "#align(center)[#text(17pt)[*Tidal gates in shallow harbours*]\n\n\
         Ann Bee (ann\\@north.example.org)]\n\n{BODY}"
    );
    let paper = paper(&source);
    let tex = "\\begin{document}\n% ann@north.example.org\nText.\n\\end{document}\n";
    assert_eq!(net::lost_mails(&paper, tex), ["ann@north.example.org"]);
    for tex in [
        "\\email{ann@north.example.org}",
        "\\texttt{ann@\\allowbreak{}north.\\allowbreak{}example.org}",
    ] {
        assert!(net::lost_mails(&paper, tex).is_empty(), "{tex}");
    }
}

#[test]
fn a_line_of_the_title_page_may_be_torn_apart() {
    let source = format!(
        "#align(center)[#text(17pt)[*Tidal gates in shallow harbours*]\n\n\
         Ann Bee and Cleo Dee\n\nUniversity of the North Shore, UK\n\n\
         {{ann, cleo}}\\@example.org]\n\n{BODY}"
    );
    let paper = paper(&source);
    for id in ["lncs", "ieee", "acm-sigconf"] {
        let export = write::write(&paper, journals::find(id).unwrap());
        let told = export.warnings.iter().find(|w| w.contains("did not get"));
        assert_eq!(told, None, "{id}");
    }
}

#[test]
fn a_lost_caption_of_well_known_words_is_missed() {
    let paper = paper(
        "= Gates\nThe parameters of the gates are given by the model, and the model of the harbour \
         is adopted from the experiment with the old gates in winter.\n\n\
         #figure(table(columns: 2, [Gate], [Width], [A], [4 m]), caption: [Adopted parameters of \
         the harbour gates])\n\nThe gates close at night.",
    );
    let tex = "\\begin{document}\n\\section{Gates}\nThe parameters of the gates are given by the \
        model, and the model of the harbour is adopted from the experiment with the old gates in \
        winter.\n\n\\begin{table}\\begin{tabular}{ll}Gate & Width\\\\A & 4 m\\end{tabular}\\end{table}\
        \n\nThe gates close at night.\n\\end{document}\n";
    let lost = net::missing(&paper, tex);
    assert!(
        lost.iter()
            .any(|l| l.text.contains("Adopted parameters of the harbour gates")),
        "{lost:?}"
    );
}

#[test]
fn keywords_of_the_file_alone_are_not_printed() {
    let source = "#align(center)[#text(17pt)[*Tidal gates in shallow harbours*]\n\nAnn Bee]\n\n\
        *Abstract.* We watched forty gates over two winters and counted the failures by hand.\n\n\
        *Keywords:* tidal gates, corrosion, seals, inspection, storm surge\n\n";
    let paper = paper(&format!("{source}{BODY}"));
    let tex = write::write(&paper, journals::find("lncs").unwrap()).tex;
    assert!(net::missing(&paper, &tex).is_empty());
    let head = "\\hypersetup{pdfkeywords={tidal gates, corrosion, seals, inspection, storm surge}}";
    let body = tex.lines().filter(|l| !l.contains("corrosion"));
    let tex = format!("{head}\n{}", body.collect::<Vec<_>>().join("\n"));
    assert!(!net::missing(&paper, &tex).is_empty());
}

#[test]
fn what_acm_reads_aloud_is_no_second_copy() {
    let paper = paper(
        "= Gates\nThe gates close at night.\n\n#figure(rect(width: 3cm, height: 1cm), caption: \
         [Measured height of the water behind the old gates in the first winter after the storm])",
    );
    let export = write::write(&paper, journals::find("acm-sigconf").unwrap());
    assert!(export.tex.contains("\\Description{"));
    assert!(
        !export.warnings.iter().any(|w| w.contains("twice")),
        "{:?}",
        export.warnings
    );
}

#[test]
fn addresses_below_the_text_may_be_torn_apart() {
    let source = format!(
        "#align(center)[#text(17pt)[*Tidal gates in shallow harbours*]\n\n\
         Ann Bee#super[1] and Cleo Dee#super[2]\n\n\
         #super[1]North Institute for Tides, 8820 Port Lister, Norway\n\n\
         #super[2]South Institute for Gates, 2900 Port Ellen, Norway]\n\n{BODY}"
    );
    let paper = paper(&source);
    let export = write::write(&paper, journals::find("acm-sigconf").unwrap());
    let told = export.warnings.iter().find(|w| w.contains("did not get"));
    assert_eq!(told, None);
}

#[test]
fn a_sentence_whose_words_all_stand_elsewhere_is_missed() {
    let source = "= Gates\nThe monks open the old gates at night, and the harbour is calm by day. \
        Calm water is good for the eels that the monks keep behind the harbour wall.\n\n\
        The eels keep the monks calm at night behind the old wall.\n\n\
        We watched the harbour for a year.";
    let paper = paper(source);
    let tex = write::write(&paper, journals::find("lncs").unwrap()).tex;
    assert!(net::missing(&paper, &tex).is_empty());
    let tex = tex.replace("keep the monks calm at night behind the old", "");
    let lost = net::missing(&paper, &tex);
    assert!(
        lost.iter()
            .any(|l| l.text.contains("monks calm at night behind")),
        "{lost:?}"
    );
}

/// Sentences that are little more than references.
const REFERRING: &[&str] = &[
    // Equations, typed and automatic
    "By (2) and formula (1) and Eq. (2) it holds.",
    "(1) and (2) give the bound.",
    "From (1) it follows.",
    "This is (2).",
    "Now use (1), (2) and (1) again.",
    "Equations (1) and (2) are what we need here.",
    "Both hold by Eq. (1) and by Eq. (2).",
    "By @eq-a and formula @eq-b and @eq-a it holds.",
    "@eq-a and @eq-b give the bound.",
    "It then follows from @eq-b.",
    "We put @eq-a into @eq-b and are done.",
    "See @eq-a, @eq-b and (1) for it.",
    "Then (1) is the same as @eq-b.",
    // Figures and tables
    "See @fig-a and @tab-a for this.",
    "@fig-a and @fig-b show the same.",
    "As @tab-a and @fig-b show, it is so.",
    "Figure 1 and Table 1 show it.",
    "This is shown in Fig. 1 and Fig. 2.",
    "Compare Figs. 1 and 2 with Table 1.",
    "In @tab-a it is less than in @fig-a.",
    "It is so (see @fig-a, @fig-b and @tab-a).",
    // Sections and statements
    "See @sec-a and @sec-b for this.",
    "@sec-b is about the same as @sec-a.",
    "In Section 1 and Section 2 we do so.",
    "Sections 1 and 2 do the rest of it.",
    "As in Sec. 1, see also Sec. 2 here.",
    "By @thm-a and @thm-b it holds.",
    "@thm-a is the same as @thm-b.",
    "By Theorem 1 and by Theorem 2 it is so.",
    "Then use @thm-a with (1) and @sec-b.",
    // Works, in numbers and by names
    "See @bee and @dee for this.",
    "@bee and @dee and @fox do the same.",
    "This is as in @bee @dee.",
    "It was done by @dee[p. 3] and is in @fox.",
    "#cite(<bee>, form: \"prose\") and #cite(<dee>, form: \"prose\") say so.",
    "It is so (see @bee, @dee and @fox).",
    "As in #cite(<fox>, form: \"prose\"), we use @bee here.",
    // Notes
    "It is so.#footnote[See (1) and (2).]",
    "This #footnote[By @eq-a.] and that #footnote[By @eq-b.] is so.",
    "Then so is it, by (1).#footnote[And by @thm-a.]",
    // All together
    "By @eq-a, @fig-a, @sec-a and @bee it is so.",
    "@thm-a, @tab-a and (2) give it.",
    "It is in Fig. 1, Table 1, Eq. (1) and @dee.",
    "See (1) and [2] or @fox for it.",
];

/// The same with a list of works that the author has typed.
const TYPED: &[&str] = &[
    "See [1] and [2] for this.",
    "[1], [2] and [3] do the same.",
    "It is so [1, 2], but see [3].",
    "By [2] and formula (1) and [1, 3] it holds.",
    "This is as in [1]–[3].",
    "It is so.#super[1,2] It is not.#super[3]",
    "Bee (2001) and Dee (2005) say so.",
    "It is so (Bee, 2001; Fox and Dee, 2011).",
    "We do as Dee (2005) and as in Eq. (2).",
    "As in Ref. [2], (1) and Fig. 1 do.",
];

const REFERRED: &str = "#set heading(numbering: \"1.\")
#set math.equation(numbering: \"(1)\")
#let theorem = figure.with(kind: \"theorem\", supplement: [Theorem])
#show figure.where(kind: \"theorem\"): it => block[#strong[#it.supplement #context it.counter.display(it.numbering).] #emph(it.body)]
= Gates <sec-a>
Harbour gates fail more often than their builders expected.
$ p = rho g h $ <eq-a>
$ q = rho v $ <eq-b>
#figure(rect(width: 2cm), caption: [Old gate]) <fig-a>
#figure(rect(width: 3cm), caption: [New gate]) <fig-b>
#figure(table(columns: 2, [Gate], [Width], [A], [4 m]), caption: [Gate widths]) <tab-a>
= Bounds <sec-b>
#theorem[Every gate closes.] <thm-a>
#theorem[No gate opens.] <thm-b>
";

const WORKS: &str = "@article{bee, author={Bee, Ann}, title={On Gates}, journal={Tides}, year={2001}}
@article{dee, author={Dee, Cleo and Bee, Ann}, title={On Seals}, journal={Tides}, year={2005}}
@article{fox, author={Fox, Eve and Dee, Cleo and Bee, Ann}, title={On Eels}, journal={Tides}, year={2011}}
";

#[test]
fn sentences_made_of_references_are_no_loss() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    std::fs::write(dir.path().join("works.bib"), WORKS).unwrap();
    let mut wrong = Vec::new();
    let mut look = |what: &str, body: &str, style: &str| {
        let list = format!("#bibliography(\"works.bib\", style: \"{style}\")");
        std::fs::write(&path, format!("{REFERRED}\n{body}\n\n{list}\n")).unwrap();
        let paper = read(&path, &Options::default()).unwrap();
        for id in ["ieee", "acm-sigconf", "elsevier", "lncs", "prl"] {
            let export = write::write(&paper, journals::find(id).unwrap());
            let ours = |w: &&String| {
                w.contains("did not get into") || w.contains("put back") || w.contains("twice")
            };
            wrong.extend(
                export
                    .warnings
                    .iter()
                    .filter(ours)
                    .map(|w| format!("{style} {id} {what}: {w}")),
            );
        }
    };
    for sentence in REFERRING {
        look(sentence, sentence, "ieee");
        look(sentence, sentence, "apa");
    }
    let typed = "#show bibliography: none\n= References\n[1] A. Bee, On Gates, Tides, 2001.\n\n[2] C. Dee, On Seals, Tides, 2005.\n\n[3] E. Fox and C. Dee, On Eels, Tides, 2011.\n\n";
    for sentence in TYPED {
        look(sentence, &format!("{sentence}\n\n{typed}"), "ieee");
    }
    look(
        "all typed",
        &format!("{}\n\n{typed}", TYPED.join("\n\n")),
        "ieee",
    );
    for style in ["ieee", "apa", "chicago-notes"] {
        look("all", &REFERRING.join("\n\n"), style);
        look("one paragraph", &REFERRING.join(" "), style);
    }
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_short_sentence_with_typed_numbers_is_no_loss() {
    let source = "= One\nIt follows from Kramers' formula and the wave equation.\n\n\
        $ x = 1 #h(1fr) (1) $\n\n$ y = 2 #h(1fr) (2) $\n\n\
        By (2) and formula (1) and Eq. (2) it holds.\n";
    for id in ["ieee", "acm-sigconf", "elsevier", "lncs", "prl"] {
        let export = write::write(&paper(source), journals::find(id).unwrap());
        let told: Vec<_> = export
            .warnings
            .iter()
            .filter(|w| w.contains("did not get"))
            .collect();
        assert!(told.is_empty(), "{id}: {told:?}");
    }
}

/// What makes room for references hides no real loss.
#[test]
fn passages_beside_references_are_still_missed() {
    let sentence = "Every sluice keeper in (2) and [3] knows these numbers by heart.";
    let source = format!(
        "= One\nHarbour gates fail more often than their builders expected.\n\n\
         {sentence}\n\n\
         The pumps are switched off at night. $ x = 1 $\n\n\
         Seals wear out $y #footnote[Divers measured this seal thickness under water.]$ in spring.\n"
    );
    let paper = paper(&source);
    let whole = tex(&paper);
    let told = |tex: &str| -> Vec<String> {
        let lost = net::missing(&paper, tex);
        lost.into_iter().map(|l| l.text).collect()
    };
    assert_eq!(told(&whole), Vec::<String>::new(), "{whole}");
    for part in ["Every sluice keeper", "Divers measured this seal"] {
        let line = whole.lines().find(|l| l.contains(part)).unwrap();
        let from = line.find(part).unwrap();
        let end = from + line[from..].find('.').unwrap();
        let told = told(&whole.replace(&line[from..end], ""));
        assert!(told.iter().any(|t| t.contains(part)), "{part}: {told:?}");
    }
}

#[test]
fn marks_that_the_font_sets_on_their_own_are_no_second_letters() {
    let words = "The words ọmọ and ẹ̀kọ́ stand in it, with ẹ̀kọ́ once more at the end, and ọmọ too.";
    let source = format!("{HEAD}{BODY}\n\n{words}#footnote[The note says ẹ̀kọ́ and ọmọ ẹ̀kọ́ again.]");
    assert_eq!(alarms(&source), Vec::<String>::new());
}

#[test]
fn letters_that_latex_writes_as_commands_are_not_missed() {
    let source = format!(
        "{HEAD}{BODY}\n#table(columns: 2, [*qʼalmaʁ-li-s=qʼa*], [two], [siːnuː tʰapʼa kʷʼi], [three])\n"
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    std::fs::write(&path, source).unwrap();
    let export = export(&path, &Options::default()).unwrap();
    assert!(
        !export.tex.contains("On the paper's pages"),
        "{}",
        &export.tex[..300]
    );
}

#[test]
fn words_that_references_print_are_no_second_copy() {
    let law = |name: &str| {
        format!("#[#set math.equation(numbering: _ => [({name})])\n$ a b = c $ <{name}>]\n")
    };
    let source = format!(
        "{HEAD}#show ref: it => link(it.element.location(), smallcaps(str(it.target)))\n{BODY}\n{}{}\n\
         The law of @associativity and the other law of @commutativity are known; so is all of @associativity.\n",
        law("associativity"),
        law("commutativity")
    );
    assert_eq!(alarms(&source), Vec::<String>::new());
}
