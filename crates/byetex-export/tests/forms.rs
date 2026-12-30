//! What authors set by hand keeps its form.

use byetex_export::{export, Options};

const HEAD: &str =
    "#align(center)[#text(17pt)[*On Oxen*]\n\nAda Smith]\n\n= Hills\nWe count the oxen.\n\n";
const SAID: &str = "The oxen were standing on the hill as they had stood there every morning.";

fn tex(journal: &str, body: &str) -> String {
    bare(journal, &format!("{HEAD}{body}"))
}

fn bare(journal: &str, source: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    std::fs::write(&paper, source).unwrap();
    let options = Options {
        journal: journal.into(),
        ..Options::default()
    };
    export(&paper, &options).unwrap().tex
}

fn has(tex: &str, parts: &[&str]) {
    for part in parts {
        assert!(tex.contains(part), "missing {part}\n{tex}");
    }
}

#[test]
fn text_set_in_is_a_quotation_right_from_the_start() {
    for set_in in [
        format!("#pad(x: 2em)[{SAID}]"),
        format!("#block(inset: (x: 2em))[{SAID}]"),
        format!("#block(inset: (x: 2em))[_{SAID}_ \\ — Woman, 77]"),
        format!("#block(width: 100%, inset: (left: 1.5cm, right: 1.5cm), text(9pt)[{SAID}])"),
        format!("#align(center, block(width: 80%, align(left)[{SAID}]))"),
        format!("#block(inset: (left: 1cm))[#set text(9pt)\n{SAID}]"),
        format!("#block(inset: (left: 1em), stroke: (left: 2pt + luma(180)))[{SAID}]"),
        format!("#block(inset: (x: 0.4in))[{SAID} They bind if\n#set enum(numbering: \"(a)\")\n+ they stand; or\n+ they were asked.]"),
    ] {
        has(
            &tex("ieee", &format!("{set_in}\n\nMore.")),
            &["\\begin{quote}"],
        );
    }
    // A box of a kind of its own.
    let clue = format!(
        "#block(inset: (left: 1em), stroke: (left: 2pt + blue))[#text(blue)[*Note*] \\ {SAID}]"
    );
    assert!(!tex("ieee", &clue).contains("{quote}"));
    // In the middle it is something else.
    let shown = tex(
        "ieee",
        &format!("#align(center, block(width: 80%)[{SAID}])"),
    );
    has(&shown, &["\\begin{center}"]);
}

#[test]
fn end_marks_in_words_end_the_proof() {
    for mark in ["Q.E.D.", "q. e. d.", "QED", "c.q.d.", "CQFD", "w.z.b.w."] {
        let proof = format!("*Theorem 1.* _Oxen stand._\n\n_Proof._ We look, and they stand. #h(1fr) {mark}\n\nMore.");
        let symbol = format!("\\qedsymbol}}{{{mark}}}");
        has(&tex("ieee", &proof), &["and they stand.\n\\end{", &symbol]);
        has(
            &tex("lncs", &proof),
            &[&format!("and they stand.\\hfill {mark}\n\\end{{")],
        );
    }
    // A sign of logicians, too, also with a word below it.
    for (mark, shown) in [
        ("⊣", "$\\dashv$"),
        ("$tack.l$", "$\\dashv$"),
        ("⊣#sub[Claim]", "$\\dashv$\\textsubscript{Claim}"),
    ] {
        let proof = format!("*Theorem 1.* _Oxen stand._\n\n_Proof._ We look, and they stand. #h(1fr) {mark}\n\nMore.");
        let symbol = format!("\\qedsymbol}}{{{shown}}}");
        has(&tex("ieee", &proof), &["and they stand.\n\\end{", &symbol]);
    }
    let not = "*Theorem 1.* _Oxen stand._\n\n_Proof._ We look at them and at the aqed.\n\nMore.";
    has(&tex("ieee", not), &["aqed"]);
}

#[test]
fn numbered_lines_of_any_look_are_headings() {
    for [a, b] in [
        ["#text(12pt)[2.1 Sample]", "#text(12pt)[2.2 Method]"],
        ["_2.1_ #h(0.5em) _Sample_", "_2.2_ #h(0.5em) _Method_"],
        ["*_2.1 Sample_*", "*_2.2 Method_*"],
        ["*2.1 — Sample*", "*2.2 — Method*"],
        ["*2.1* #h(1em) *Sample*", "*2.2* #h(1em) *Method*"],
    ] {
        let body = format!(
            "#align(center)[#text(17pt)[*On Oxen*]\n\nAda Smith]\n\n*1 Introduction*\n\n{SAID}\n\n*2 The study*\n\n\
             {SAID}\n\n{a}\n\n{SAID}\n\n{b}\n\n{SAID}\n\n*3 Results*\n\n{SAID}"
        );
        let dir = tempfile::tempdir().unwrap();
        let paper = dir.path().join("paper.typ");
        std::fs::write(&paper, body).unwrap();
        let out = export(&paper, &Options::default()).unwrap();
        has(&out.tex, &["\\subsection{Sample}", "\\subsection{Method}"]);
    }
}

#[test]
fn steps_set_line_by_line_are_steps() {
    let source = "#figure(kind: \"algo\", supplement: \"Algorithm\", caption: [Walk])[\n#set align(left)\n\
                  #let l(n, d, b) = block(grid(columns: (1.5em, d * 1.2em, 1fr), text(gray)[#n], [], b))\n\
                  #l(1, 0)[*input* oxen $O$]\n#l(2, 0)[*for* $o in O$ *do*]\n#l(3, 1)[$g <- \"next\"()$]\n#l(4, 0)[*return* $w$]\n]";
    let shown = tex("ieee", source);
    has(
        &shown,
        &["\\begin{algorithmic}[1]", "\\For{$o \\in O$}\n  \\State $g"],
    );
    assert!(!shown.contains("\\Comment"), "{shown}");
}

#[test]
fn bold_items_that_count_through_the_paper_are_headings() {
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    let mut source = String::from("#align(center)[#text(17pt)[*On Oxen*]\n\nAda Smith]\n\n");
    for name in ["1. Hills", "2. Rivers", "_2.1. Fords_", "3. Ends"] {
        source += &format!("#text(13pt, weight: \"bold\")[{name}]\n\n{SAID} {SAID}\n\n");
    }
    std::fs::write(
        &paper,
        source.replace("\"bold\")[_2.1. Fords_]", "\"regular\")[_2.1. Fords_]"),
    )
    .unwrap();
    let out = export(&paper, &Options::default()).unwrap();
    has(
        &out.tex,
        &[
            "\\section{Hills}",
            "\\section{Rivers}",
            "\\subsection{Fords}",
            "\\section{Ends}",
        ],
    );
}

#[test]
fn a_gap_beside_the_number_of_a_step_does_not_matter() {
    let source = "#let step = counter(\"step\")\n#let line(b, i: 0) = { step.step(); grid(columns: (2em, 1fr), \
                  align(right, text(8pt, fill: gray, context step.display())) + h(4pt), pad(left: i * 1em, b)) }\n\
                  #figure(kind: \"algorithm\", supplement: [Algorithm], caption: [Counting], block(align(left)[\n\
                  #line[*for* $s in S$ *do*]\n#line(i: 1)[$n <- n + 1$]\n#line[*return* $n$]\n]))";
    has(
        &tex("ieee", source),
        &["\\begin{algorithmic}[1]\n\\For{$s \\in S$}\n  \\State $n"],
    );
}

#[test]
fn a_block_alone_in_a_paragraph_is_a_block() {
    let source =
        format!("#par(first-line-indent: 0pt)[#pad(x: 1cm, emph[{SAID} (Man, 81)])]\n\nMore.");
    has(&tex("ieee", &source), &["\\begin{quote}"]);
}

#[test]
fn a_list_in_bold_stays_bold() {
    let shown = tex("ieee", "#strong[- one\n- two]");
    has(&shown, &["\\item \\textbf{one}"]);
    // A heading function may get its number and title like this.
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    let mut source = String::from(
        "#let h1(t) = block(text(13pt, strong(t)))\n#align(center)[#text(17pt)[*On Oxen*]\n\nAda Smith]\n\n",
    );
    for name in ["1. Introduction", "2. Hills", "3. Ends"] {
        source += &format!("#h1[{name}]\n\n{SAID} {SAID}\n\n");
    }
    std::fs::write(&paper, source).unwrap();
    let out = export(&paper, &Options::default()).unwrap();
    has(&out.tex, &["\\section{Hills}"]);
}

#[test]
fn letters_count_below_sections() {
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    let mut source = String::from("#align(center)[#text(17pt)[*On Oxen*]\n\nAda Smith]\n\n");
    for name in [
        "*I. Introduction*",
        "*II. Hills*",
        "_A. Fords_",
        "_B. Mills_",
        "*III. Results*",
    ] {
        source += &format!("{name}\n\n{SAID} {SAID}\n\n");
    }
    std::fs::write(&paper, source).unwrap();
    let out = export(&paper, &Options::default()).unwrap();
    has(
        &out.tex,
        &[
            "\\section{Hills}",
            "\\subsection{Fords}",
            "\\subsection{Mills}",
        ],
    );
}

#[test]
fn acknowledgements_typed_like_the_subheadings_are_a_heading() {
    let body = "= Oxen\n\nWe count.\n\n*1.1 Fords*\n\nWe wade.\n\n*Acknowledgements*\n\nWe thank the oxen.";
    let shown = tex("ieee", &format!("#set heading(numbering: \"1.\")\n{body}"));
    has(
        &shown,
        &["\\subsection{Fords}", "\\section*{Acknowledgements}"],
    );
}

#[test]
fn long_lines_of_code_in_a_float_are_not_centred() {
    let code = "```c\nfor (i = 0; i < number_of_oxen; i++) {\n    if (stands_on_the_hill(oxen[i]) && !is_asleep(oxen[i])) count++;\n}\n```";
    let shown = tex("prl", &format!("#figure({code}, caption: [Oxen.])"));
    has(&shown, &["formatcom=\\leftlines"]);
    let shown = tex("prl", code);
    assert!(!shown.contains("formatcom"), "{shown}");
}

#[test]
fn a_label_and_a_title_on_two_lines_are_a_caption() {
    let table = "#table(columns: 2, [a], [b], [1], [2])";
    for typed in [
        "*Table 1*\n\n_Oxen and Their Hills_\n",
        "#block(breakable: false)[*Table 1*\n\n_Oxen and Their Hills_\n#table(columns: 2, [a], [b], [1], [2])\n_Note._ All large.]\n\n*Table 2*\n\nMore Oxen\n",
        "Table 1.\n\nOxen and Their Hills\n",
    ] {
        let shown = tex("ieee", &format!("We see Table 1.\n\n{typed}\n{table}\n\nMore."));
        has(&shown, &["\\caption{Oxen and Their Hills}", "Table~\\ref{tab-1}"]);
        assert!(!shown.contains("textbf{Table"), "{shown}");
    }
}

#[test]
fn an_algorithm_typed_in_a_block_keeps_its_steps() {
    let head = "Before.\n\n#block(stroke: (y: .6pt), inset: 4pt, width: 100%)[";
    for steps in [
        "*Algorithm 1* (count) \\\n1: $n <- 0$ \\\n2: *while* oxen *do* \\\n3: #h(1.5em) $n <- n + 1$ \\\n4: *end while* \\\n5: *return* $n$",
        "*Algorithm 1.* count\n#line(length: 100%)\n+ $n <- 0$\n+ *while* oxen *do*\n  + $n <- n + 1$\n+ *end while*\n+ *return* $n$",
        "*Algorithm 1: count* \\ $n <- 0$ \\ *while* oxen *do* \\ #h(1em) $n <- n + 1$ \\ *end while* \\ *return* $n$",
    ] {
        let shown = tex("ieee", &format!("{head}{steps}]\n\nAfter Algorithm 1."));
        has(&shown, &["\\caption{", "\\While{oxen}\n  \\State $n", "\\Return"]);
        assert!(!shown.contains("textbf{Algorithm"), "{shown}");
    }
    // The class would print another number.
    let shown = tex(
        "ieee",
        &format!("{head}*Algorithm 4* (count) \\\n1: one \\\n2: two \\\n3: three]"),
    );
    has(&shown, &["Algorithm 4"]);
}

#[test]
fn headings_of_the_authors_own_making_are_headings() {
    let parts = ["Introduction", "Hills", "Results"];
    for (sec, sub) in [
        ("#let c = counter(\"s\")\n#let sec(b) = { c.step(); v(1em); align(center, smallcaps[#context c.display(\"I\"). #b]); v(.5em) }\n#let sub(b) = [_#(b)_]", true),
        ("#let sec(b) = align(center, text(weight: \"bold\", upper(b)))", false),
        ("#let sec(b) = block(above: 2em, underline(b))", false),
    ] {
        let title = "#align(center)[#text(17pt)[*On Oxen*]\n\nAda Smith]";
        let mut body = format!("{sec}\n{title}\n");
        for part in parts {
            body += &format!("\n#sec[{part}]\n\nWe count the oxen of the hills.\n");
            if sub {
                body += "\n#sub[A. Sites]\n\nMany sites.\n\n#sub[B. Oxen]\n\nMany oxen.\n";
            }
        }
        if sub {
            body += "\n#align(center, smallcaps[Acknowledgment])\n\nWe thank the oxen.";
        }
        let shown = bare("ieee", &body);
        let count = shown.matches("\\section{").count() + shown.matches("\\section*{").count();
        assert_eq!(count, if sub { 4 } else { 3 }, "{shown}");
        if sub {
            has(&shown, &["\\section{Introduction}", "\\subsection{Sites}", "\\subsection{Oxen}"]);
        }
        assert!(!shown.contains("begin{center}\n\\textsc{I"), "{shown}");
    }
}

#[test]
fn boxes_in_lists_of_revtex_keep_to_the_line() {
    let long = "Hottentottententoonstelling";
    let list = format!("+ We see:\n  #table(columns: 4, stroke: 1pt, [{long}], [{long}], [{long}], [{long}], [a], [b], [c], [d])\n+ More.\n\nEnd.");
    has(
        &tex("prl", &list),
        &["max width=\\listwidth", "\\newdimen\\listwidth"],
    );
    assert!(!tex("ieee", &list).contains("listwidth"));
}

#[test]
fn a_sentence_behind_a_citation_speaks_of_the_papers_own_table() {
    let rest = "#figure(table(columns: 2, [a], [b]), caption: [Oxen.]) <t>\n\n#bibliography(bytes(\"@book{k, author={Ann Lee}, title={Oxen}, year={1984}}\"))";
    let shown = tex(
        "ieee",
        &format!("We count as in @k. Table 1 lists them.\n\n{rest}"),
    );
    has(&shown, &["Table~\\ref{t} lists"]);
    let shown = tex(
        "ieee",
        &format!("We count as in @k, Table 1, and so on.\n\n{rest}"),
    );
    has(&shown, &["Table 1, and"]);
}

#[test]
fn acm_prints_the_dates_of_a_paper_once() {
    let head = "#align(center)[#text(17pt)[*On Oxen*]\n\nAda Smith#super[1]\n\n#super[1]Hill University, Hillton, Norway]\n\n#place(bottom, float: true)[Received: 2 February 2023 \\ Revised: 17 April 2023 \\ Accepted: 3 May 2023 \\ Published: 9 May 2023]\n\n*Abstract:* We count the oxen of the hills.\n\n= Hills\nWe count.";
    let shown = bare("acm", head);
    has(&shown, &["\\received{2 February 2023}"]);
    assert_eq!(shown.matches("2 February 2023").count(), 1, "{shown}");
}

#[test]
fn acm_writes_the_colon_before_a_subtitle() {
    let shown = bare("acm", "#align(center)[#text(17pt)[*Counting Oxen Twice:*] \\ #text(13pt)[Hills and Their Beasts]\n\nAda Smith]\n\n= Hills\nWe count.");
    has(&shown, &["\\title{Counting Oxen Twice}\n\\subtitle{Hills"]);
}

#[test]
fn acm_keeps_dates_that_stand_only_in_a_note() {
    let shown = bare("acm-sigconf", "#let trans(title: none, authors: (), thanks: (), body) = {\n  align(center)[#text(20pt, title)\n\n  #authors.map(a => a.name).join(\", \")]\n  place(bottom, float: true, for t in thanks { t; parbreak() })\n  body\n}\n#show: trans.with(title: [Counting Oxen on the Hills], authors: ((name: \"Ada Smith\"), (name: \"Bo Hill\")), thanks: ([Manuscript received January 9, 2025; revised April 22, 2025.], [A. Smith and B. Hill are with the Hill University, Hillton, Norway.]))\n\n= Hills\nWe count.");
    let printed: Vec<&str> = shown.lines().filter(|l| !l.starts_with('%')).collect();
    has(&printed.join("\n"), &["January 9, 2025", "April 22, 2025"]);
}
