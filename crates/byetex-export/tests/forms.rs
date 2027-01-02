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
        // A list in a list counts from one again.
        let inner = match steps.contains("\n  + ") {
            true => "\\While{oxen}\n  \\Statex \\hspace{1.5em}1. $n",
            false => "\\While{oxen}\n  \\State $n",
        };
        has(&shown, &["\\caption{", inner, "\\Return"]);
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

fn lacks(tex: &str, parts: &[&str]) {
    for part in parts {
        assert!(!tex.contains(part), "has {part}\n{tex}");
    }
}

const FIGURES: &str = "#let thm(kind, word) = (body, name: none) => figure(body, caption: name, kind: kind, supplement: word, numbering: none)\n#let proof = thm(\"proof\", [Proof])\n#show figure.where(kind: \"proof\"): it => block[_#it.supplement#if it.caption != none [ #it.caption.body]._ #it.body #h(1fr) $square$]\n";

#[test]
fn a_proof_of_something_is_still_called_a_proof() {
    let body = format!("{FIGURES}*Theorem 1.* _Oxen stand._ <t>\n\n#proof(name: [of Theorem 1 (i)])[They do.]\n\n#proof(name: [sketch])[They do so.]");
    has(
        &tex("lncs", &body),
        &[
            "\\begin{proofof}{Proof of Theorem 1 (i)}",
            "{Proof (sketch)}",
        ],
    );
    has(
        &tex("ieee", &body),
        &["\\begin{proof}[Proof of Theorem 1 (i)]"],
    );
}

#[test]
fn a_statement_goes_on_below_its_formulas() {
    let body = format!("*Definition 1.* A _herd_ is a map\n$ h : A -> B $ <h>\nthat satisfies\n$ h(a) = a, \\\n h(b) = b $\nand is not empty.\n\n{SAID}");
    let shown = tex("prl", &body);
    let end = shown.find("\\end{definition}").unwrap();
    assert!(shown.find("and is not empty").unwrap() < end, "{shown}");
    assert!(shown.find("standing on the hill").unwrap() > end, "{shown}");
}

#[test]
fn a_proof_below_the_formula_of_a_statement_is_its_own() {
    let body = "#let mk(w) = b => [#emph[#w 1:] #b#parbreak()]\n#let lemma = mk(\"Lemma\")\n#let proof(b) = [_Proof:_ #b #h(1fr) $square.filled$ #parbreak()]\n#lemma[An ox is\n$ a = b. $]\n#proof[It stands.]\n\nWe go.";
    has(
        &tex("ieee", body),
        &["\\end{lemma}\n\n\\begin{proof}\nIt stands.\n\\end{proof}"],
    );
}

#[test]
fn two_pictures_side_by_side_stay_so() {
    let long = "= Hills\n#lorem(900)\n\n".repeat(4);
    let body = format!("#set page(width: 21cm, margin: 2cm)\n{long}#figure(grid(columns: 2, rect(width: 8cm, height: 3cm), rect(width: 8cm, height: 3cm)), caption: [Two.])\n\n{long}");
    for journal in ["ieee", "acm-sigconf", "prl"] {
        let shown = bare(journal, &body);
        has(&shown, &["\\begin{figure*}", "\\hfill"]);
    }
}

#[test]
fn statements_look_as_the_author_set_them() {
    let body = "#let th(word, body) = block[*#word 1.* #emph(body)]\n#th[Assumption][The oxen stand.]\n\n#th[Remark][The oxen lie.]\n\n#th[Claim][$Pr(a) = b$.]\n\n#th[Definition][An _ox_ is an ox.]\n\n#block[*Example 1.* An ox that stands.]";
    let shown = tex("ieee", body);
    let (plain, rest) = shown.split_once("\\theoremstyle{definition}").unwrap();
    has(plain, &["{Assumption}", "{Remark}", "{Definition}"]);
    has(rest, &["{Example}"]);
    // Formulas alone do not tell.
    has(rest, &["\\theoremstyle{remark}\n\\newtheorem{claim}"]);
}

#[test]
fn a_sentence_goes_on_below_a_formula_with_an_empty_line() {
    let shown = tex(
        "prl",
        "We take\n\n$ a = b $\n\nwith ten oxen.\n\n$ b = c $\n\nThen we go.",
    );
    has(
        &shown,
        &["\\end{equation*}\nwith ten", "\\end{equation*}\n\nThen we"],
    );
}

#[test]
fn boxes_and_bold_heads_start_at_the_margin() {
    let shown = tex("lncs", &format!("#block(stroke: 1pt, inset: 8pt)[*Finding 1.* {SAID}]\n\n{SAID}\n\n*Names of oxen*\n\n{SAID}\n\n*end for*\n\n{SAID}"));
    has(
        &shown,
        &[
            "\\begin{framed}\n\\noindent",
            "\n\\noindent \\textbf{Names of oxen}",
        ],
    );
    has(&shown, &["\n\n\\textbf{end for}"]);
}

#[test]
fn entries_hang() {
    let shown = tex("elsevier", &format!("#[#set par(hanging-indent: 1.5em)\n*c. 12* Ada Smith has to give for an ox: £ 16 \\\n_has_: for grain: £ 9\n\n*c. 13* Bo Lee.]\n\n{SAID}"));
    has(&shown, &["\\hangindent=1.5em\\noindent \\textbf{c. 12}"]);
    has(&shown, &["\\hangindent=1.5em\\noindent \\textbf{c. 13}"]);
    assert_eq!(shown.matches("\\hangindent").count(), 2, "{shown}");
}

#[test]
fn proofs_end_with_one_sign() {
    let own = "_Proof._ The oxen stand. #h(1fr) $qed$\n\n== Proof of the rest\n\nThe oxen lie down as well. #h(1fr) $qed$";
    let shown = tex("ieee", &format!("*Theorem 1.* _Oxen stand._\n\n{own}"));
    has(&shown, &["as well.\\qed"]);
    lacks(&shown, &["blacksquare"]);
    let shown = tex("lncs", &format!("*Theorem 1.* _Oxen stand._\n\n{own}"));
    has(&shown, &["as well.\\qed"]);
    // No proof has another sign.
    let shown = tex("ieee", "The oxen lie down as well. #h(1fr) $qed$");
    has(&shown, &["\\hspace*{\\fill}$\\blacksquare$"]);
}

const BOOKS: &str = "\n\n#bibliography(bytes(\"@book{lee, author={Ann Lee}, title={Oxen}, year={1984}}\\n@book{kim, author={Bo Kim}, title={Hills}, year={1990}}\"))";

#[test]
fn citations_in_brackets_stand_free() {
    let body = format!("Hills are old#super[@lee]. Since then,@kim oxen stand@lee and _walk_@lee. The end is structural.@kim Oxen agree, see Fig.@lee there. Both et al.@kim say so.@lee{BOOKS}");
    has(
        &tex("ieee", &body),
        &[
            "are old~\\cite{lee}.",
            "Since then~\\cite{kim}, oxen",
            "stand~\\cite{lee} and",
            "\\emph{walk}~\\cite{lee}. The",
            "structural~\\cite{kim}. Oxen",
            "al.~\\cite{kim} say so~\\cite{lee}.",
        ],
    );
    // These raise the numbers themselves.
    let shown = tex("jacs", &body);
    has(
        &shown,
        &[
            "old\\cite{lee}.",
            "then,\\cite{kim} oxen",
            "structural.\\cite{kim} Oxen",
        ],
    );
}

#[test]
fn a_row_is_named_at_its_first_line() {
    let body = "#figure(table(columns: 3, [], [(1) \\ All], [(2) \\ Few], table.hline(), [Oxen], [0.13 \\ (0.02)], [0.15 \\ (0.03)], [Cows], [0.23 \\ (0.02)], [0.25 \\ (0.03)]), caption: [Oxen.])";
    has(
        &tex("lncs", body),
        &[
            "\\makecell[c]{(1)",
            "\\makecell[tc]{0.13",
            "\\makecell[tc]{0.25",
        ],
    );
}

#[test]
fn numbers_of_items_are_bold_where_the_author_has_them_so() {
    let list = "#enum(numbering: n => strong[RQ#n], [Do they stand?], [Do they lie?])";
    has(
        &tex("ieee", list),
        &["\\labelenumi}{\\textbf{RQ\\arabic{enumi}}}"],
    );
    has(&tex("elsevier", list), &["label=\\textbf{RQ\\arabic*}"]);
}

#[test]
fn keys_keep_their_boxes_and_quotations_their_marks() {
    let key = |k: &str| format!("#box(stroke: .5pt, inset: 3pt)[`{k}`]");
    let shown = tex("ieee", &format!("Pressing {}+{} opens it.\n\n#quote(block: true, quotes: true)[{SAID}]\n\n#quote(block: true)[{SAID} Then they went.]", key("Alt"), key("O")));
    has(
        &shown,
        &[
            "$\\fbox{\\texttt{Alt}}$+$\\fbox{\\texttt{O}}$",
            "\\begin{quote}\n``The oxen",
            "every morning.''",
            "\\begin{quote}\nThe oxen",
        ],
    );
}

#[test]
fn letters_number_the_sections_that_statements_count_by() {
    let body = "#set heading(numbering: \"3.1.1\")\n#counter(heading).update((3,))\n== Herds\n*Definition 3.1.1.* An ox stands.\n\nThen *Theorem 3.1.2.* _Oxen stand._\n\n== Hills\n*Theorem 3.2.1.* _Hills stand._";
    has(&tex("prl", body), &["\\setcounter{secnumdepth}"]);
}

#[test]
fn a_note_to_a_wide_table_stays_with_it() {
    let row = "[Ox and cow and calf], [stands on the hill], [lies in the grass below], [walks along the road to town], [24.4], ";
    let body = format!("#figure(table(columns: 5, {} [Ox], [stands], [lies], [walks], [24.4#footnote[Seen at night.]]), caption: [Oxen.])\n\nMore.#footnote[Later.]", row.repeat(4));
    let shown = tex("ieee", &body);
    let end = shown.find("\\end{table*}").unwrap();
    assert!(shown.find("Seen at night").unwrap() < end, "{shown}");
    lacks(&shown, &["footnotetext"]);
}

#[test]
fn italics_from_the_authors_rule_count_too() {
    let body = "#let mk(word, it, name, body) = figure(body, caption: name, kind: \"thm\", supplement: word, outlined: it, numbering: \"1\")\n#show figure.where(kind: \"thm\"): it => block[*#it.supplement #it.counter.display(it.numbering)* (#it.caption.body) #if it.outlined [#emph(it.body)] else [#it.body]]\n#mk(\"Theorem\", true)[Oxen][Oxen stand on hills.]\n\n#mk(\"Definition\", true)[Calf][A _calf_ is a small ox with\n$ a = b $\nlegs.]\n\n#mk(\"Example\", false)[Yaks][Yaks stand as well.]";
    let shown = tex("ieee", body);
    let (plain, rest) = shown.split_once("\\theoremstyle{definition}").unwrap();
    has(plain, &["{Theorem}", "{Definition}"]);
    has(rest, &["{Example}"]);
}

#[test]
fn a_statement_ends_where_its_block_does() {
    let body = format!("#let c = counter(\"x\")\n#let defn(body) = {{ c.step(); v(1em); [*Definition #context c.display().* ]; body; v(1em) }}\n#defn[A _herd_ is a map\n$ h : A -> B $\nthat satisfies\n$ h(a) = a $\n]\n\n{SAID}");
    let shown = tex("prl", &body);
    let end = shown.find("\\end{definition}").unwrap();
    assert!(shown.find("h(a) = a").unwrap() < end, "{shown}");
    assert!(shown.find("standing on the hill").unwrap() > end, "{shown}");
}

#[test]
fn lists_and_pictures_on_one_line_stay_together() {
    let shown = tex(
        "ieee",
        &format!("*Theorem 1.* _An ox has_\n+ _legs, and_\n+ _horns._\n\n{SAID}"),
    );
    has(&shown, &["\\item horns.\n\\end{enumerate}\n\\end{theorem}"]);
    let dot = "image(bytes(\"<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'><circle cx='4' cy='4' r='3'/></svg>\"), width: 48%)";
    let long = "#lorem(900)\n\n".repeat(3);
    let shown = tex(
        "ieee",
        &format!("{long}#figure([#{dot} #{dot}], caption: [Two.])\n\n{long}"),
    );
    has(&shown, &["\\begin{figure*}", "\\hfill"]);
}

#[test]
fn merged_cells_have_room_for_all_their_lines() {
    let table = "#figure(table(columns: 3, stroke: none, table.hline(), \
        table.cell(rowspan: 2)[Time \\ to \\ turn \\ (s)], table.cell(colspan: 2)[Ox], [red], [grey], \
        table.hline(), table.cell(rowspan: 2)[Noon], [1], [2], [3], [4], table.hline()), caption: [Oxen.])";
    for journal in ["ieee", "lncs"] {
        has(
            &tex(journal, table),
            &[
                "\\multirow{4}{*}{\\makecell",
                "\\\\[2\\normalbaselineskip]\n\\midrule",
                "\\multirow[t]{2}{*}{Noon}",
            ],
        );
    }
}

#[test]
fn dashed_lines_of_a_table_stay_dashed() {
    let dash = "(thickness: 0.5pt, dash: \"dashed\")";
    let down = format!(
        "#table(columns: 3, stroke: (x, y) => (top: .5pt, bottom: .5pt, right: .5pt, \
         left: if x == 2 {{ {dash} }} else {{ .5pt }}), [Ox], [A], [B], [red], [1], [2])"
    );
    has(&tex("lncs", &down), &["{|l|l!{\\dashbar}l|}"]);
    let across = format!(
        "#table(columns: 2, stroke: none, table.hline(), [Ox], [A], table.hline(), [red], [1], \
         table.hline(stroke: {dash}), [all], [2], table.hline())"
    );
    has(
        &tex("ieee", &across),
        &["\\dashrule{2}", "\\midrule", "\\bottomrule"],
    );
}

#[test]
fn columns_of_a_listing_are_not_broken() {
    let row = |a: &str, b: &str| format!("{a:<36}{b}\n");
    let text = row("OX 1", "OX 2")
        + &row("red, on the hill", "grey, by the river at noon")
        + &row("sold", "kept, for now, by A. Smith")
        + &row("1987", "[1987?]");
    let shown = tex("prl", &format!("```\n{text}```"));
    assert!(!shown.contains("breaklines"), "{shown}");
    has(&shown, &["\\selectfont]\nOX 1"]);
}

#[test]
fn wide_marks_of_a_list_stay_in_the_text_block() {
    let list = |p: &str| format!("#enum(numbering: \"{p}\")[Oxen stand.][Oxen lie.]");
    for (journal, set) in [
        ("ieee", "\\begin{enumerate}[\\IEEEsetlabelwidth{Model A.}]"),
        ("prl", "{\\setlength{\\leftmargini}{"),
        ("lncs", "{\\setlength{\\leftmargini}{"),
        ("elsevier", ",leftmargin=*]"),
    ] {
        has(&tex(journal, &list("Model A.")), &[set]);
        assert!(!tex(journal, &list("(a)")).contains(set));
    }
}

#[test]
fn numbers_keep_their_units() {
    let shown = tex(
        "ieee",
        "Oxen: 40 000 of 3 m at 20 °C, 5 %, in 2020 100 more.",
    );
    has(&shown, &["40~000 of 3~m at 20~", "5~\\%, in 2020 100"]);
}

#[test]
fn a_typed_caption_stays_with_its_table() {
    let table = "#table(columns: 2, [Ox], [Age], [red], [4])";
    let above = format!("#align(center)[\nTable 2: Ages of the oxen\n{table}\n]");
    let below = format!("#align(center)[\n{table}\n\nTable 2: Ages of the oxen\n]");
    for journal in ["lncs", "elsevier", "ieee"] {
        has(
            &tex(journal, &above),
            &["oxen\n\n{\\nobreakat{begin}\\begin{center}"],
        );
        has(
            &tex(journal, &below),
            &[
                "{\\nobreakat{end}\\begin{center}",
                "\\end{center}}\n\nTable 2",
            ],
        );
    }
    let long = "#show figure: set block(breakable: true)\n#figure(table(columns: 2, ..range(150).map(i => [ox #i])), caption: [All.])";
    has(
        &tex("lncs", long),
        &["\\roomfor{8\\baselineskip}\n{", "\\begin{longtable}"],
    );
}

#[test]
fn a_picture_in_a_narrow_box_stays_small() {
    let picture = "#figure(image(bytes(\"<svg xmlns='http://www.w3.org/2000/svg' width='30' height='20'><rect width='20' height='14'/></svg>\"), width: 100%), caption: [An ox.])";
    let page = "#set page(width: 595pt, margin: 72pt)\n";
    for place in [
        format!("#box(width: 5.6cm)[{picture}]"),
        format!("#place(top, float: true, box(width: 5.6cm)[{picture}])"),
        format!("#grid(columns: (1fr, 5.6cm), [{SAID} It was], box(width: 5.6cm)[{picture}])\nmuch the same."),
    ] {
        let source = format!("{page}{HEAD}{place}");
        has(&bare("elsevier", &source), &["width=0.41\\linewidth"]);
    }
}

#[test]
fn a_drawing_built_from_layout_parts_is_one_picture() {
    let boxes = "#let b(t) = box(stroke: 0.5pt, inset: 5pt, t)\n#let c(t) = circle(radius: 9pt, align(center + horizon, text(7pt, t)))\n";
    let drawings = [
        "#grid(columns: 2, column-gutter: 12pt, align: center, grid.cell(colspan: 2)[Herd], line(start: (20pt, 0pt), end: (0pt, 12pt)), line(end: (20pt, 12pt)), [Bulls], [Cows])",
        "#stack(dir: ttb, spacing: 5pt, b[Herd], $arrow.b$, b[Bulls], $arrow.b$, b[Cows])",
        "#stack(dir: ltr, spacing: 4pt, b[Herd], align(horizon, line(length: 18pt)), b[Bulls], align(horizon, line(length: 18pt)), b[Cows])",
        "#grid(columns: 2, gutter: 8pt, c[Herd], c[Bulls], c[Cows], c[Calf])",
        "#grid(columns: (14pt,) * 4, rows: 14pt, fill: (x, y) => if calc.odd(x + y) { gray }, [H], [], [], [], [], [], [], [K])",
    ];
    for drawing in drawings {
        let tex = tex("ieee", &format!("{boxes}#align(center)[{drawing}]"));
        let pictures = tex.matches("includegraphics").count();
        let torn = ["Herd", "Bulls", "Cows"].iter().any(|w| tex.contains(w));
        assert!(pictures == 1 && !torn, "{drawing}\n{tex}");
    }
}

#[test]
fn a_layout_of_text_is_no_drawing() {
    let layouts = [
        format!("#grid(columns: 2, gutter: 8pt, ..(\"Bulls\", \"Cows\", \"Calves\", \"Herds\").map(t => block(stroke: 0.5pt, inset: 6pt)[*#t* {SAID}]))"),
        format!("#stack(dir: ttb, spacing: 5pt, [*Bulls*], line(length: 100%), [{SAID} Cows.], line(length: 100%))"),
        "#table(columns: (24pt,) * 3, rows: 24pt, fill: (x, y) => if x == y { green }, [51], [3], [2], [4], [47], [6], [1], [Bulls], [Cows])".into(),
        "#grid(columns: 3, stroke: 0.5pt, inset: 5pt, [Bulls], [Cows], [Year], [red], [white], [1710])".into(),
    ];
    for layout in &layouts {
        let tex = tex("ieee", layout);
        has(&tex, &["Bulls", "Cows"]);
        assert!(!tex.contains("includegraphics"), "{layout}\n{tex}");
    }
}

#[test]
fn a_tall_table_is_set_with_single_spacing() {
    let table = |rows: usize| {
        format!("#figure(table(columns: 3, [Day], [Cows], [Bulls], ..range({rows}).map(i => ([#i], [#(i * 7)], [no])).flatten()), caption: [The herd.])")
    };
    has(
        &tex("elsevier", &table(32)),
        &["\\linespread{1}\\selectfont"],
    );
    assert!(!tex("elsevier", &table(6)).contains("\\linespread{1}"));
}

#[test]
fn a_number_in_the_margin_stands_before_its_paragraph() {
    let count = "#let n = counter(\"n\")\n#let no = { n.step(); place(dx: -1.3cm, text(8.5pt)[*#context n.display()*]) }\n";
    for body in [
        format!("{count}#no {SAID}\n\n#no Cows do not. {SAID}"),
        format!("#place(dx: -1.3cm)[*1*] {SAID}\n\n#place(dx: -1.3cm)[*2*] Cows do not. {SAID}"),
    ] {
        let tex = tex("ieee", &body);
        let line = tex.lines().find(|l| l.contains("Cows do not")).unwrap();
        assert!(line.contains("\\textbf{2}"), "{tex}");
    }
}

#[test]
fn typed_letters_of_panels_are_not_printed_twice() {
    let picture = "rect(width: 100%, height: 2cm, fill: gradient.linear(red, blue))";
    for (a, b) in [
        ("(*a*)", "(*b*)"),
        ("(_a_)", "(_b_)"),
        ("($a$)", "($b$)"),
        ("*(a)*", "*(b)*"),
    ] {
        let body = format!("#figure(grid(columns: 2, gutter: 6pt, {picture}, {picture}, [{a} Cows], [{b} Bulls]), caption: [The herd.])");
        has(
            &tex("ieee", &body),
            &["\\subfloat[Cows]", "\\subfloat[Bulls]"],
        );
    }
}

#[test]
fn a_marked_or_small_note_stays_with_its_table() {
    let table = |mark: &str| {
        format!("#figure(table(columns: 2, [Day], [Cows{mark}], [1], [31]), caption: [The herd.])")
    };
    let inside = |tex: &str| {
        let float = tex.split("\\begin{table").nth(1).unwrap();
        float.split("\\end{table").next().unwrap().contains(SAID)
    };
    for (mark, note) in [
        ("#super[1]", format!("#super[1] {SAID}")),
        ("†", format!("† {SAID}")),
        ("", format!("#text(8pt)[{SAID}]")),
    ] {
        let tex = tex("ieee", &format!("{}\n\n{note}\n\nMore.", table(mark)));
        assert!(inside(&tex), "{note}\n{tex}");
    }
    let tex = tex("ieee", &format!("{}\n\n{SAID}\n\nMore.", table("")));
    assert!(!inside(&tex), "{tex}");
}

#[test]
fn long_addresses_get_wider_columns_in_acm() {
    let with = |mail: &str| {
        bare("acm-sigconf", &format!("#align(center)[#text(17pt)[*On Oxen*]\n#grid(columns: 3, [Ada Smith \\ Hill College \\ a\\@example.org], [Bo Cole \\ Hill College \\ {mail}\\@example.org], [Cy Ford \\ Hill College \\ c\\@example.org])]\n\n= Hills\n{SAID}"))
    };
    has(
        &with("boniface.cole-featherstonehaugh.agriculture"),
        &["authorsperrow=2"],
    );
    assert!(!with("bo").contains("authorsperrow"));
}

#[test]
fn stanzas_stay_apart() {
    let verse = "The oxen came \\\nover the hill";
    for (open, close) in [("#pad(left: 2cm)[", "]"), ("#quote(block: true)[", "]")] {
        let body = format!("{open}{verse}\n\n_{verse}_{close}");
        has(
            &tex("lncs", &body),
            &["over the hill\n\n\\medskip\n\\emph{The oxen"],
        );
    }
    let prose = tex("lncs", &format!("#quote(block: true)[{SAID}\n\n{SAID}]"));
    assert!(!prose.contains("medskip"), "{prose}");
}

#[test]
fn drawings_side_by_side_shrink_together() {
    let bee = |w: usize| {
        format!("box(width: {w}pt, height: 60pt)[#place(rect(width: 100%, height: 100%))#place(line(end: (100%, 100%)))]")
    };
    let body = format!(
        "#figure(grid(columns: (1fr, 1fr), {}, {}, [(a) Cows], [(b) Bulls]), caption: [The herd.])",
        bee(140),
        bee(210)
    );
    let tex = tex("ieee", &body);
    let widths: Vec<f64> = tex
        .split("[width=")
        .skip(1)
        .filter_map(|t| t.split("\\linewidth").next()?.parse().ok())
        .collect();
    assert!(
        widths.len() == 2 && (widths[1] / widths[0] - 1.5).abs() < 0.1,
        "{widths:?}\n{tex}"
    );
}

/// A paper in two columns, with a figure over both.
#[test]
fn pictures_over_both_columns_keep_their_share() {
    let dot = "image(bytes(\"<svg xmlns='http://www.w3.org/2000/svg' width='90' height='30'><rect width='90' height='30'/></svg>\"), width: 82%)";
    for figure in [
        format!("#figure({dot}, placement: top, scope: \"parent\", caption: [The herd.])"),
        format!("#place(top, scope: \"parent\", float: true, figure({dot}, caption: [The herd.]))"),
    ] {
        let source = format!("#set page(margin: 2cm, columns: 2)\n{HEAD}{figure}\n{SAID}");
        for journal in ["ieee", "lncs", "elsevier"] {
            let tex = bare(journal, &source);
            let width = tex.split("[width=").nth(1).unwrap_or_default();
            let share: f64 = match width.split_once("\\linewidth") {
                Some((n, _)) => n.parse().unwrap_or(1.0),
                None => 0.0,
            };
            assert!(share >= 0.76, "{share} {journal}\n{tex}");
        }
    }
}

#[test]
fn lines_to_write_on_are_lines() {
    for (blank, line) in [
        (
            "#box(width: 2cm, stroke: (bottom: 0.5pt))[]",
            "\\rule{57bp}{0.4pt}",
        ),
        (
            "#box(width: 1fr, stroke: (bottom: 0.5pt))[]",
            "\\hrulefill{}",
        ),
        ("#box(width: 1fr, line(length: 100%))", "\\hrulefill{}"),
        ("#box(width: 1fr, repeat[.])", "\\dotfill{}"),
    ] {
        let tex = tex(
            "lncs",
            &format!("How many oxen do you keep? {blank}\n\n{SAID}"),
        );
        has(&tex, &[&format!("How many oxen do you keep? {line}")]);
        assert!(!tex.contains("\\includegraphics"), "{tex}");
    }
    let signed = "#grid(columns: (1fr, 1fr), [#line(length: 100%) Place and date], [#line(length: 100%) Signature])";
    has(
        &tex("lncs", signed),
        &[
            "\\hrulefill{} \\\\\nPlace and date",
            "\\hrulefill{} \\\\\nSignature",
        ],
    );
    has(
        &tex("lncs", "Name: #underline[#h(3cm)] and hill."),
        &["Name: \\rule{85bp}{0.4pt} and hill."],
    );
    let lines = "Why oxen?\n\n#line(length: 100%)\n#line(length: 100%)\n\nThank you.";
    let lines = tex("lncs", lines);
    assert_eq!(lines.matches("\\hrulefill").count(), 2, "{lines}");
    // One line sets two passages apart, as the class does by itself.
    let apart = tex("lncs", &format!("{SAID}\n\n#line(length: 100%)\n{SAID}"));
    assert!(!apart.contains("\\hrulefill"), "{apart}");
    // A box to tick is no line.
    let tick = tex(
        "lncs",
        "#box(width: 8pt, height: 8pt, stroke: 0.5pt)[] yes, we do.",
    );
    assert!(!tick.contains("\\rule"), "{tick}");
}

#[test]
fn a_wide_picture_has_its_line_for_itself() {
    let drawing = "#box(width: 100%, height: 40pt)[#place(line(end: (100%, 100%)))#place(rect(width: 100%, height: 100%))]";
    has(
        &tex("lncs", &format!("{SAID}\n\n{drawing}\n\n{SAID}")),
        &["\\noindent \\includegraphics[width=\\linewidth]"],
    );
    has(
        &tex(
            "lncs",
            &format!("- The oxen stand like this: {drawing}\n- They go."),
        ),
        &["like this:\\newline\n\\includegraphics[width=\\linewidth]"],
    );
}

#[test]
fn long_addresses_may_end_a_line() {
    has(
        &tex(
            "elsevier",
            "Write to anna.featherstonehaugh\\@oxen.agriculture.example.org today.",
        ),
        &["anna.\\allowbreak{}featherstonehaugh@\\allowbreak{}oxen.\\allowbreak{}agri"],
    );
    let source = "#align(center)[#text(17pt)[*On Oxen*]\n\nAda Smith \\ Hill College \\ anna.featherstonehaugh\\@oxen.agriculture.example.org]\n\n= Hills\nWe count.";
    has(
        &bare("acm-sigconf", source),
        &["\\email{anna.featherstonehaugh@oxen.agriculture.example.org}"],
    );
    let short = tex("elsevier", "Write to ada\\@oxen.example.org, see 3.14159.");
    has(&short, &["ada@oxen.example.org", "3.14159"]);
}

#[test]
fn the_name_of_a_proof_ends_without_a_stop() {
    for head in ["_Démonstration._~", "_Démonstration_.", "_Démonstration:_"] {
        let body = format!("#block[{head} {SAID} #h(1fr) $square$]");
        let tex = tex("ieee", &body);
        if let Some(rest) = tex.split("\\begin{proof}[").nth(1) {
            assert!(rest.starts_with("Démonstration]"), "{tex}");
        }
    }
}

#[test]
fn a_formula_breaks_at_the_points_of_its_author() {
    let hom = "op(\"Hom\")(eta X times eta A, Y)";
    let body = format!("$ F(X) &= {hom} times {hom} &<= {hom} times {hom} $");
    has(
        &tex("ieee", &body),
        &["\\begin{split}\nF(X) &= ", " \\\\\n&\\leq "],
    );
}

#[test]
fn rules_with_a_condition_stand_as_far_apart_as_others() {
    let rule = |note: &str| format!("$display((a tack b)/(c tack d)) \"Ox\"$ {note}");
    let body = format!(
        "#figure(block(stroke: 1pt, inset: 8pt, width: 100%)[{}\n\n{}\n\n{}], caption: [The rules.])",
        rule(""),
        rule("#h(0.4em) ($y$ is a fresh ox)"),
        rule("#h(0.4em) ($y$ is an old ox)")
    );
    let tex = tex("elsevier", &body);
    assert!(tex.matches("\\lineskiplimit=8pt").count() >= 2, "{tex}");
}

/// An algorithm with this body.
fn steps(journal: &str, body: &str) -> String {
    tex(
        journal,
        &format!(
            "#figure(kind: \"algorithm\", supplement: [Algorithm], caption: [A day.], align(left)[\n{body}\n])"
        ),
    )
}

#[test]
fn steps_keep_the_numbers_of_the_author() {
    let sub = "+ Read the ox.\n+ Feed it:\n  - with hay,\n  - with oats.\n+ Go home.";
    let tex = steps("ieee", sub);
    has(
        &tex,
        &[
            "\\State Read the ox.\n\\State Feed it:\n\\Statex \\hspace{1.5em}• with hay,",
            "\\State Go home.",
        ],
    );
    let letters = format!(
        "#set enum(numbering: \"1.a.\")\n{}",
        sub.replace("  -", "  +")
    );
    has(
        &steps("ieee", &letters),
        &["\\Statex \\hspace{1.5em}a. with hay,", "\\State Go home."],
    );
    let later = "#set enum(start: 5)\n+ Read the ox.\n+ Feed it.\n+ Go home.";
    has(
        &steps("ieee", later),
        &["\\setcounter{ALG@line}{4}\n\\State Read the ox.\n\\State Feed it."],
    );
    let roman = "#set enum(numbering: \"(i)\")\n+ Read the ox.\n+ Feed it.\n+ Go home.";
    has(
        &steps("ieee", roman),
        &[
            "\\begin{algorithmic}\n",
            "\\State (i) Read the ox.",
            "\\State (iii) Go home.",
        ],
    );
}

#[test]
fn a_step_has_one_number_however_long_it_is() {
    let body =
        "+ Read the ox.\n\n  It knows you.\n+ Feed it. \\\n  Wait.\n+ Pay $ a = b $\n+ Go home.";
    has(
        &steps("ieee", body),
        &[
            "\\State Read the ox.\n\\Statex It knows you.\n\\State Feed it.\n\\Statex Wait.\n\\State Pay\n\\Statex ",
            "\\State Go home.",
        ],
    );
}

#[test]
fn what_goes_in_keeps_its_number() {
    let body = "+ *Input:* an ox.\n+ *Output:* a fed ox.\n+ Feed it.\n+ Go home.";
    let tex = steps("ieee", body);
    assert!(!tex.contains("\\Require"), "{tex}");
    has(&tex, &["\\State \\textbf{Input:} an ox."]);
}

#[test]
fn a_row_of_short_cells_is_a_line() {
    let body = format!(
        "{SAID}\n\n#line(length: 60%)\n#grid(columns: (2em, 1fr), [∴], [The ox stays in.])\n\n{SAID}"
    );
    let argument = tex("elsevier", &body);
    has(
        &argument,
        &["\\hrulefill", "$\\therefore$\\quad{}The ox stays in."],
    );
    let body = format!("{SAID}\n\n#grid(columns: 3, gutter: 1em, [barley], $arrow$, [beer])");
    has(
        &tex("elsevier", &body),
        &["barley\\quad{}$\\to$\\quad{}beer"],
    );
}

#[test]
fn a_sign_between_a_word_and_its_meaning_is_no_word() {
    let long = "the weight of the oldest ox of the barn on the first day of the year";
    let body = format!(
        "{SAID}\n\n#grid(columns: (auto, auto, 1fr), gutter: 6pt, $a$, [=], [{long}], $b$, [=], [age], $c$, [=], [{long}], $d$, [=], [{long}])"
    );
    let tex = tex("elsevier", &body);
    assert!(!tex.contains("\n=\n"), "{tex}");
    has(&tex, &["$b$ & = & age"]);
}

#[test]
fn a_gap_of_nothing_is_no_space() {
    let body = "#text(20pt)[T]#h(-0.15em)he ox is H#h(-1pt)I#h(0.03em)V and 12#h(0.15em)kg heavy, honey #h(-1pt)comb, a#h(1em)b.";
    has(
        &tex("elsevier", body),
        &["he ox is HIV and 12~kg heavy, honey comb, a b."],
    );
    let whole = tex("elsevier", body);
    assert!(!whole.contains("} he ox"), "{whole}");
    let unit = "#set heading(numbering: \"1\")\n= Oxen\n#let u(v, u) = [#v#h(0.16em)#u]\nIn #u[60%][] of cases, 5#h(1pt)kg and #u[7][m].";
    has(
        &tex("elsevier", unit),
        &["In 60\\% of cases, 5\\,kg and 7\\,m."],
    );
}

#[test]
fn a_note_in_a_caption_has_the_mark_of_its_text() {
    let table = "#figure(table(columns: 2, [Ox], [Hay], [Bo], [12#footnote[In spring.]]), caption: [What oxen eat.#footnote[Counted by hand.]])";
    let revtex = tex("prl", table);
    has(
        &revtex,
        &[
            "eat.\\protect\\footnotemark[1]",
            "12\\footnotemark[2]",
            "\\footnotetext[1]{Counted by hand.}",
            "\\footnotetext[2]{In spring.}",
        ],
    );
    let picture = "#figure(rect(width: 3cm)[An ox], caption: [The ox.#footnote[Drawn by hand.]])";
    let revtex = tex("prl", picture);
    let at = revtex
        .find("\\footnotetext[1]{Drawn by hand.}")
        .expect(&revtex);
    assert!(at < revtex.find("\\end{figure}").unwrap(), "{revtex}");
}

#[test]
fn numbers_that_run_through_inner_lists_are_the_numbers_of_the_class() {
    let body = "#let c = counter(\"l\")\n#set enum(numbering: (..n) => { c.step(); context c.display(\"1:\") })\n+ *for* each ox *do*\n  + feed it\n  + wash it\n+ *end for*\n+ Go home.";
    has(
        &steps("ieee", body),
        &["\\For{each ox}\n  \\State feed it\n  \\State wash it\n\\EndFor\n\\State Go home."],
    );
}

#[test]
fn a_long_name_of_a_proof_leaves_room_for_the_words_after_it() {
    let proof = |name: &str| {
        let body = format!("_{name}._ {SAID} #h(1fr) $square$");
        tex("acm-sigconf", &body)
    };
    has(
        &proof("Démonstration du théorème 1"),
        &["\\begin{proof}[", "\\emergencystretch"],
    );
    assert!(!proof("Démonstration").contains("\\emergencystretch"));
}

#[test]
fn a_long_step_further_in_stays_there() {
    let body = format!("+ Read the ox.\n+ Feed it:\n  - {SAID}\n  - with oats.\n+ Go home.");
    has(
        &steps("ieee", &body),
        &[
            "\\Statex {\\advance\\leftskip1.5em\\relax • ",
            "\\Statex \\hspace{1.5em}• with oats.",
        ],
    );
}

#[test]
fn numbered_code_in_an_algorithm_keeps_its_numbers() {
    let body = "#show raw.line: l => box(width: 100%)[#l.number#h(1em)#l.body]\n```\nox = read()\nhay = feed(ox)\nhome()\n```";
    has(
        &steps("ieee", body),
        &["[1]\n\\State \\texttt{ox", "\n\\State \\texttt{home"],
    );
}

#[test]
fn notes_beside_the_text_go_to_the_foot() {
    let beside = "#box(place(dx: 9cm, text(7pt)[Ask the farmer]))";
    let out = tex("ieee", &format!("The oxen{beside} stood there."));
    has(&out, &["The oxen\\asidenote{Ask the farmer} stood there."]);
    // With a mark of its own it is a footnote.
    let mark = "#super[1]#box(place(dx: 9cm, text(7pt)[#super[1] Ask the farmer]))";
    let out = tex("ieee", &format!("The oxen{mark} stood there."));
    has(&out, &["The oxen\\footnote{Ask the farmer} stood there."]);
    // Over the text it is something else.
    let over = "#box(place(dx: 2pt, text(7pt)[Ask]))";
    assert!(!tex("ieee", &format!("The oxen{over} stood.")).contains("asidenote"));
}

#[test]
fn the_colour_of_all_text_is_no_colour() {
    let gray = |body: &str| format!("#set text(fill: luma(40%))\n{HEAD}{body}");
    let long = format!("{SAID} {SAID} #text(red)[Red ox.] {SAID}");
    let out = bare("ieee", &gray(&long));
    assert_eq!(out.matches("\\textcolor").count(), 1, "{out}");
}

#[test]
fn a_framed_text_with_its_title_on_the_frame_stays_text() {
    let body = format!("#block(stroke: 1pt, inset: 8pt, width: 100%)[#place(top + left, dy: -14pt, box(fill: white)[*Rule*])\n{SAID} {SAID}]");
    let out = tex("ieee", &body);
    has(&out, &["The oxen were standing", "Rule"]);
    assert!(!out.contains("\\includegraphics"), "{out}");
}

#[test]
fn rows_that_only_make_room_are_no_rows() {
    let body = "#table(columns: 2, stroke: none, table.hline(), table.cell(colspan: 2)[], table.hline(), [Ox], [Hay], table.hline(), [1], [2], table.hline())";
    let out = tex("ieee", body);
    assert!(!out.contains("\\multicolumn"), "{out}");
}

#[test]
fn a_list_of_figures_takes_its_heading_along() {
    let body = "#heading(numbering: none)[Pictures]\n#outline(title: none, target: figure)\n\n= Hay\nMore.";
    let out = tex("ieee", body);
    assert!(!out.contains("Pictures}"), "{out}");
}

#[test]
fn proofs_with_a_gap_or_a_name_lose_their_typed_head() {
    let proof = |fmt: &str, args: &str| {
        format!(
            "#let proof(name: none, body) = figure(kind: \"thmenv\", supplement: [Proof], numbering: none, block(width: 100%, {fmt}))\n\
             #show figure.where(kind: \"thmenv\"): it => align(left, it.body)\n#proof{args}[They stand there.]\n\nMore."
        )
    };
    let gap = "[*Proof* #h(0.9em) #body #h(1fr) $square$]";
    for journal in ["ieee", "lncs", "acm-sigconf"] {
        let out = tex(journal, &proof(gap, ""));
        has(&out, &["\\begin{proof}\nThey stand there."]);
    }
    let named = "[_Proof_ #emph(name): #body #h(1fr) $square$]";
    let out = tex("ieee", &proof(named, "(name: [the main claim])"));
    has(&out, &["Proof (the main claim)", "]\nThey stand there."]);
    let out = tex("ieee", &proof(named, "(name: [定理 1 の証明])"));
    assert_eq!(out.matches("の証明").count(), 1, "{out}");
}

#[test]
fn a_sign_from_a_font_for_code_is_no_code() {
    let mono = "text(font: \"DejaVu Sans Mono\")";
    let body =
        format!("#block[#{mono}[▶] *Theorem 1.* _{SAID}_]\n\n#block[_Proof._ We look. #{mono}[◀]]");
    let out = tex("ieee", &body);
    has(&out, &["\\begin{theorem}"]);
    assert!(!out.contains("triangle"), "{out}");
}

#[test]
fn code_in_a_line_keeps_its_line_breaks() {
    let body = "Say #raw(\"do f(x)\\n    hay\") now.";
    has(
        &tex("ieee", body),
        &["\\texttt{do f(x)} \\\\\n\\hspace*{2.1em}\\texttt{hay} now."],
    );
}

#[test]
fn references_keep_the_signs_around_the_number() {
    let body = "#set heading(numbering: \"1.\")\n\
        #show ref: it => link(it.target)[第#counter(heading).at(it.target).first()章]\n\
        = Hay <hay>\n@hay に書く。";
    has(
        &tex("lncs", body),
        &["第\\end{CJK}\\ref{hay}\\begin{CJK}{UTF8}{min}章"],
    );
}

#[test]
fn a_word_for_sections_in_another_language_stays() {
    let body = "#set heading(numbering: \"1.\", supplement: [Sekcia])\n= Hay <hay>\nSee @hay.";
    has(&tex("ieee", body), &["Sekcia~\\ref{hay}"]);
}

#[test]
fn citations_made_by_a_rule_keep_their_text() {
    let body = "#show ref: it => if it.element == none [(Smith 1999)] else { it }\nSee @smith.";
    has(&tex("ieee", body), &["See (Smith 1999)."]);
}

#[test]
fn a_reference_to_a_page_says_page() {
    let body = "#set page(numbering: \"1\")\n#set heading(numbering: \"1.\")\n= Hay <hay>\nSee #ref(<hay>, form: \"page\").";
    has(&tex("lncs", body), &["See page~\\pageref{hay}."]);
}

#[test]
fn a_quotation_in_a_line_keeps_its_work() {
    let body = "He said #quote(attribution: <a>)[oxen stand] so.\n#bibliography(bytes(\"@book{a, title={T}, author={B, C}, year=2001}\"))";
    has(&tex("ieee", body), &["``oxen stand''~\\cite{a} so."]);
}

#[test]
fn inner_numbers_leave_the_other_steps_where_they_are() {
    let body = "- *fun* hay *is*\n  - Look\n  - *if* $x$ *then*\n    + Go\n  - *else if* $y$ *then*\n    + Stay\n  - *return* hay";
    has(
        &steps("ieee", body),
        &["{1.5em}Look", "{1.5em}\\textbf{if}", "\\hspace{3em}Go"],
    );
}

#[test]
fn a_numbering_that_places_its_numbers_draws_nothing() {
    let body = "#set enum(numbering: n => place(dx: -3mm)[#n.])\n#block(stroke: 1pt, inset: 4pt)[\n+ Look at the ox.\n+ Go home.]";
    let out = steps("ieee", body);
    has(&out, &["\\State Look at the ox.\n\\State Go home."]);
}

#[test]
fn a_table_of_contents_beside_the_text_goes_with_all_others() {
    let body = "#box(place(dx: 9cm, block(width: 4cm, outline())))\n\n= Hay\nMore.";
    let out = tex("ieee", body);
    assert!(!out.contains("includegraphics"), "{out}");
}

#[test]
fn a_word_joiner_before_the_end_mark_goes_with_it() {
    let body = "*Theorem 1.* _Oxen stand._\n\n_Proof._ We look.#h(1fr)#sym.wj#sym.space.nobreak$square.stroked$\n\nMore.";
    has(&tex("ieee", body), &["We look.\n\\end{"]);
}

#[test]
fn a_rule_that_cites_in_its_own_words_keeps_them() {
    let bib = "#bibliography(bytes(\"@book{a, title={T}, author={Roe, Ann}, year=2001}\"))";
    let own =
        format!("#show ref: it => [Source: #cite(it.target, form: \"prose\")]\nOxen. @a\n\n{bib}");
    has(&tex("ieee", &own), &["Oxen. Source: A. Roe~\\cite{a}"]);
    let plain = format!("#show ref: set text(blue)\nOxen @a.\n\n{bib}");
    has(&tex("ieee", &plain), &["Oxen~\\cite{a}."]);
}

/// A rule like `smallcaps` makes us read a heading twice; the first look
/// must not already start the appendix.
#[test]
fn an_appendix_under_a_rule_for_headings_starts_once() {
    let source = "#show heading.where(level: 1): smallcaps\n\
        #let appendix(body) = { set heading(numbering: \"A\", supplement: [Appendix]); counter(heading).update(0); body }\n\
        = Hills\nx\n= Rivers\ny\n#appendix[\n= Maps\nz\n= Lists\nz\n]";
    let text = tex(
        "ieee",
        &format!("#set heading(numbering: \"1.1\")\n{source}"),
    );
    has(&text, &["\\appendices", "\\section{Maps}"]);
    assert_eq!(text.matches("\\appendices").count(), 1, "{text}");
    lacks(&text, &["\\setcounter{section}"]);
}

#[test]
fn a_chinese_number_before_a_heading_is_its_number() {
    let source = "#set text(lang: \"zh\")\n\
        #let top(..n) = { let n = n.pos(); if n.len() == 1 [第#numbering(\"一\", n.first())章] else { numbering(\"1.1\", ..n) } }\n\
        #set heading(numbering: top)\n\
        #show heading.where(level: 1): it => align(center)[#if it.numbering != none { counter(heading).display(it.numbering) } #it.body]\n\
        = 山丘\nx\n= 河流\ny\n\
        #counter(heading).update(0)\n\
        #set heading(numbering: (..n) => context [附錄#numbering(\"A.1\", ..n)])\n\
        = 地圖\nz\n= 清單\nz";
    let text = tex("lncs", source);
    has(
        &text,
        &[
            "\\section{山丘}",
            "\\section{河流}",
            "\\appendix",
            "\\section{地圖}",
            "\\section{清單}",
        ],
    );
}

/// Packages keep their own name for a statement in the supplement.
#[test]
fn a_statement_is_called_what_its_rule_prints() {
    let source = "#set text(lang: \"fr\")\n\
        #let say = (theorem: \"Théorème\", lemma: \"Lemme\", proof: \"Preuve\")\n\
        #let make(kind, body, ..n) = figure(body, kind: \"group\", supplement: [#kind], numbering: \"1\", caption: none)\n\
        #show figure.where(kind: \"group\"): it => block(width: 100%)[#{ set align(left); strong[#say.at(it.supplement.text) #if it.supplement != [proof] { it.counter.display() }] + \". \" + it.body }]\n\
        = Collines\n#make(\"theorem\")[Les bœufs paissent.]\n#make(\"lemma\")[Le foin sèche.]\n#make(\"proof\")[On le voit.]";
    let text = tex("ieee", source);
    has(&text, &["{Théorème}", "{Lemme}", "\\begin{proof}[Preuve]"]);
}

#[test]
fn a_statement_without_a_number_on_the_page_has_none() {
    let source = "#show figure.where(kind: \"remark\"): it => block(width: 100%, align(left)[*Remark.* #it.body])\n\
        #show figure.where(kind: \"theorem\"): it => block(width: 100%, align(left)[*Theorem #it.counter.display().* #it.body])\n\
        #let remark(body) = figure(body, kind: \"remark\", supplement: [Remark], numbering: \"1\")\n\
        #let theorem(body) = figure(body, kind: \"theorem\", supplement: [Theorem], numbering: \"1\")\n\
        = Hills\n#theorem[Oxen graze.]\n#remark[Hay dries.]\n#theorem[Cows graze.]";
    let text = tex("ieee", source);
    has(
        &text,
        &[
            "\\newtheorem{theorem}{Theorem}",
            "\\newtheorem*{remark}{Remark}",
        ],
    );
}

/// A show rule may print more than the figure: a source, a note.
#[test]
fn lines_that_a_rule_sets_under_a_figure_stay() {
    let source = "#show figure: it => block[#it.caption #it.body #block[Source: own work.]]\n\
        = Hills\n#figure(caption: [The hill.], rect(width: 2cm, height: 1cm, fill: red))\n\
        #figure(caption: [The barn.], table(columns: 2, [a], [b]))";
    let text = tex("ieee", source);
    assert_eq!(text.matches("Source: own work.").count(), 2, "{text}");
    let source = "#show figure: it => block[#it.body #block[*#it.supplement #it.counter.display()*: #it.caption.body]]\n\
        = Hills\n#figure(caption: [The hill.], rect(width: 2cm, height: 1cm, fill: red))";
    let text = tex("ieee", source);
    assert_eq!(text.matches("The hill.").count(), 1, "{text}");
}

/// `Anexo A` comes after `Apêndice A`: two lists of letters.
#[test]
fn annexes_behind_appendices_keep_their_word() {
    let source = "#set text(lang: \"pt\")\n#set heading(numbering: \"1\")\n\
        #let more(word, body) = { set heading(numbering: \"A\", supplement: word); counter(heading).update(0); body }\n\
        = Colinas\nVer @b e @c.\n#more([Apêndice])[= Mapas <b>\nz\n]\n#more([Anexo])[= Regras <c>\nz\n]";
    let text = tex("ieee", source);
    has(
        &text,
        &["\\renewcommand{\\appendixname}{Anexo}", "Anexo~\\ref{c}"],
    );
    let text = tex("elsevier", source);
    has(&text, &["Ver \\ref{b} e \\ref{c}."]);
}

#[test]
fn rules_for_what_is_in_a_figure_count_there() {
    let source = "#show figure: it => { show ref: r => [(from #cite(r.target))]; it }\n= Hills\n\
        #figure(rect[x], caption: [Oxen. @a])\n\n\
        #bibliography(bytes(\"@book{a, title={T}, author={Roe, Ann}, year=2001}\"))";
    has(&tex("ieee", source), &["Oxen. (from~\\cite{a})"]);
}

#[test]
fn a_chapter_number_in_chinese_is_not_put_back() {
    let source =
        "#set text(lang: \"zh\")\n#set heading(numbering: n => [第#numbering(\"一\", n)章])\n\
        #show heading: it => align(center)[#counter(heading).display(it.numbering) #it.body]\n\
        = 山\nx\n= 田\ny";
    lacks(&tex("ieee", source), &["第一章", "第二章"]);
}

#[test]
fn a_word_that_begins_like_the_number_stays_whole() {
    let source = "#set heading(numbering: \"1\")\n\
        #show heading: it => block[#if it.supplement == [Appendix] [Appendix #counter(heading).display() ] #it.body]\n\
        = Hills\nx\n#counter(heading).update(0)\n#set heading(numbering: \"A\", supplement: [Appendix])\n= Maps\ny";
    has(&tex("ieee", source), &["\\section{Maps}"]);
}

#[test]
fn the_caption_of_a_long_table_stands_once() {
    let source = "#show figure: set block(breakable: true)\n= Hills\nSee @t.\n\
        #figure(caption: [Weights.], table(columns: 2, table.header([No], [Weight]), ..range(90).map(i => ([#i], [#(i * 3)])).flatten())) <t>";
    let text = tex("elsevier", source);
    let head = text.split("\\endhead").next().unwrap();
    assert_eq!(head.matches("Weight").count(), 3, "{text}");
    has(&text, &["\\endfirsthead"]);
    assert_eq!(text.matches("\\caption").count(), 1, "{text}");
}

#[test]
fn a_styled_word_that_goes_on_is_no_name_of_its_own() {
    let source = "= Hills\n#figure(kind: \"algorithm\", supplement: [Algorithm], block[\n*Algorithm 1* #smallcaps[Graze]$(e)$\n+ Take an ox.\n+ Feed it hay.\n+ Return the ox.\n])";
    has(&tex("ieee", source), &["\\textsc{Graze}$(e)$"]);
}

#[test]
fn the_colour_of_the_running_text_is_none() {
    let words = "The weight of the grain grows with the rain. ".repeat(8);
    let source = format!("#set text(fill: rgb(\"#102030\"))\n= Hills\n{words} #text(red)[Hay.]");
    let text = tex("ieee", &source);
    has(&text, &["\\textcolor{textred}{Hay.}"]);
    assert_eq!(text.matches("\\textcolor").count(), 1, "{text}");
}

#[test]
fn code_about_latex_ends_where_its_own_environment_ends() {
    let code = "#raw(\"a\\n\\\\end{Verbatim}\\n漢 é\\n\\\\begin{odd}\\nfour words of more code\", block: true, lang: \"python\")";
    let text = tex("ieee", &format!("= Hills\nWe read.\n{code}\nWe wrote."));
    has(
        &text,
        &["\\end{Verbatim}\n漢 é\n\\begin{odd}", "\\CJK{UTF8}"],
    );
    lacks(&text, &["\\begin{CJK}", "\\ifcsname odd"]);
    assert_eq!(text.matches("four words of more code").count(), 1, "{text}");
}
