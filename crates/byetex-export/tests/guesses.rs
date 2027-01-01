//! Places where one sign, one box or one typed number was taken for more than
//! it says.

fn run(journal: &str, source: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.typ");
    std::fs::write(&path, source).unwrap();
    let options = byetex_export::Options {
        journal: journal.into(),
        ..Default::default()
    };
    byetex_export::export(&path, &options).unwrap().tex
}

#[track_caller]
fn has(tex: &str, parts: &[&str]) {
    for part in parts {
        assert!(tex.contains(part), "no {part:?} in\n{tex}");
    }
}

#[track_caller]
fn lacks(tex: &str, parts: &[&str]) {
    for part in parts {
        assert!(!tex.contains(part), "{part:?} in\n{tex}");
    }
}

const BOX: &str = r#"#let bx(kind, title, body, sep: [: ]) = figure(kind: "nb", supplement: kind, numbering: "1", block(width: 100%, stroke: 1pt, {
  block(width: 100%, fill: blue, inset: 5pt, below: 0pt, text(white, weight: "bold")[#kind #context counter(figure.where(kind: "nb")).display()#if title != [] [#sep#title]])
  block(width: 100%, inset: 8pt, above: 0pt, body)}))
#show figure.where(kind: "nb"): it => it.body
"#;

#[test]
fn the_bar_of_a_box_is_the_head_of_its_statement() {
    let tex = run(
        "ieee",
        &format!(
            "{BOX}= One\n#bx([Definition], [Quantifier rank])[The _rank_ is a number.]\n\n#bx([Definition], [Game], sep: [ --- ])[The _game_ has rounds.]\n\n#bx([Theorem], [Main])[All is well.\n\n*Claim 1.* _Every set is small._\n\nThis proves it.]"
        ),
    );
    has(
        &tex,
        &[
            "\\begin{definition}[Quantifier rank]\nThe \\emph{rank}",
            "\\begin{definition}[Game]\nThe \\emph{game}",
            "\\begin{theorem}[Main]\nAll is well",
            "\n\n\\textbf{Claim 1.}",
            "Every set is small",
        ],
    );
    let tex = run("ieee", "= One\n#block(width: 100%, stroke: 1pt, { block(width: 100%, fill: luma(200), inset: 5pt, below: 0pt)[*Definition 1: Quantifier rank*]; block(inset: 12pt, above: 0pt)[The rank is a number, as we have seen.] })\n\nText goes on.");
    has(&tex, &["\\begin{definition}[Quantifier rank]\nThe rank"]);
}

#[test]
fn figures_of_one_kind_are_all_floats() {
    let head = "#let ex(b, c) = figure(b, caption: c, kind: \"example\", supplement: \"Example\")\n#let draw(t) = box(width: 200pt, height: 40pt, { place(box(width: 90pt, height: 20pt, stroke: 1pt, t)); place(dx: 90pt, box(width: 90pt, height: 20pt, stroke: 1pt, t)) })\n= One\n";
    let tex = run(
        "ieee",
        &format!("{head}#ex(draw[A], [First one.])\n\nText.\n\n#ex([_Kim saw the man_ with the telescope.], [Second one.])\n\n#ex(table(columns: 2, [a], [b], [c], [d]), [Third one.])"),
    );
    has(
        &tex,
        &[
            "\\caption{First one.}",
            "\\caption{Second one.}",
            "\\caption{Third one.}",
        ],
    );
    lacks(&tex, &["\\begin{example}"]);
    // A rule that prints the head makes it a statement.
    let tex = run("ieee", "#let ex(n, b) = figure(b, caption: n, kind: \"example\", supplement: \"Example\")\n#show figure.where(kind: \"example\"): it => block[*Example #it.counter.display()* (#it.caption.body). #it.body]\n= One\n#ex([Trees], [A tree is a graph.])");
    has(&tex, &["\\begin{example}[Trees]\nA tree"]);
}

const APPENDIX: &str =
    "#counter(heading).update(0)\n#set heading(numbering: \"A.1\", supplement: [Appendix])\n";

#[test]
fn c_after_a_and_b_is_a_letter() {
    let parts =
        |n: usize| -> String { (1..=n).map(|k| format!("= Topic{k}\nText.\n\n")).collect() };
    for journal in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        for start in ["1.", "I."] {
            let tex = run(
                journal,
                &format!("#set heading(numbering: \"{start}\")\n= One\nText.\n= Two\nText.\n{APPENDIX}{}", parts(13)),
            );
            let back = tex.split("Topic1}").nth(1).unwrap();
            lacks(back, &["\\setcounter{section}", "\\Roman"]);
        }
    }
}

#[test]
fn typed_letters_go_on_behind_h() {
    let names = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L"];
    let body: String = names
        .iter()
        .map(|n| format!("= {n}. Topic{n}\nText of it.\n\n"))
        .collect();
    let tex = run("ieee", &body);
    has(
        &tex,
        &[
            "\\section{TopicC}",
            "\\section{TopicI}",
            "\\section{TopicL}",
        ],
    );
}

#[test]
fn a_list_in_a_cell_is_lines_of_text() {
    let table = |cell: &str| {
        run("ieee", &format!("= One\n#figure(table(columns: 2, [Step], [Count], [All], [10], {cell}, [-3]), caption: [S.])"))
    };
    let tex = table("[- firms]");
    has(&tex, &["firms & $-3$"]);
    lacks(&tex, &["itemize", "p{"]);
    let tex = table("[Without:\n- firms\n- prices]");
    has(&tex, &["Without:", "firms", "prices"]);
    lacks(&tex, &["itemize"]);
    let tex = table("[+ firms\n+ prices]");
    has(&tex, &["1.~firms", "2.~prices"]);
    lacks(&tex, &["enumerate"]);
    let wide = "$sum_(k=1)^n a_k b_k + integral_0^1 f(t) dif t + product_(k=1)^n c_k d_k + x_1 + x_2 + x_3$";
    has(
        &table(&format!("[+ {wide}\n+ {wide}]")),
        &["\\begin{enumerate}"],
    );
    let long = "a long item that says very much about the firms in this sample and goes on over more than one line";
    has(
        &table(&format!("[- {long}\n- {long}]")),
        &["\\begin{itemize}"],
    );
}

#[test]
fn a_text_that_names_its_parts_gets_their_numbers() {
    let paper = |n: &str, text: &str| {
        run("prl", &format!("#set heading(numbering: \"{n}\")\n= Intro\n{text}\n\n= Middle\nText.\n\n= End\nText."))
    };
    for (n, text) in [
        (
            "I.",
            "Part II recovers the reasons. Part III shows the rest.",
        ),
        (
            "I.",
            "First (II.) the corpus is shown. Then (III.) we read.",
        ),
        ("I.", "Im Teil II geht es weiter."),
        ("I.", "Parts II and III say more."),
        ("I.", "As II and III will show, all is well (see III)."),
    ] {
        has(&paper(n, text), &["\\setcounter{secnumdepth}"]);
    }
    for (n, text) in [
        (
            "1",
            "The part 2 of the sample is small. Iron (II) is here, as in iron(II).",
        ),
        (
            "1",
            "The second part (2) is long and the third (3) is short.",
        ),
        (
            "1",
            "G. Plett, \"Battery packs: Part 2. Modeling\", J. Power Sources, 2004.",
        ),
        ("I.", "I and my friends went home. Type II errors are rare."),
    ] {
        lacks(&paper(n, text), &["secnumdepth"]);
    }
}

#[test]
fn a_formula_in_a_list_has_the_room_of_the_list() {
    let wide = "(Q_j)_(s t) = cases(sigma_j^(-2) x_(j t) x_(j t)^top + Lambda_(j t)^(-1) + Lambda_(j,t+1)^(-1) &\"if\" s = t, -Lambda_(j,max(s,t))^(-1) &\"if\" |s-t| = 1, 0 &\"otherwise.\")";
    let text = |before: &str| run("ieee", &format!("= One\n{before} $ {wide} $\nMore."));
    lacks(&text("We have"), &["\\adjustbox"]);
    has(
        &text("- One\n  - Two"),
        &["\\adjustbox{max width=", "\\linewidth"],
    );
}

#[test]
fn a_table_whose_width_is_in_doubt_may_shrink() {
    let law = "[$[(a_1, e_1), ..., (a_n, e_n)] |-> ([a_1, ..., a_n], e_1 dots.c e_n)$]";
    let tex = run("lncs", &format!("= One\n#figure(table(columns: 3, [*Monad $T$*], [*Structure on $E$*], [*The law $lambda_A$*], [lists $A^*$], [monoid], {law}, [powerset $cal(P) A$], [complete join-semilattice], [$S |-> S$]), caption: [Laws.])"));
    has(&tex, &["\\begin{adjustbox}{max width=\\linewidth}"]);
    let tex = run(
        "lncs",
        "= One\n#figure(table(columns: 2, [A], [B], [$x$], [$y$]), caption: [Laws.])",
    );
    lacks(&tex, &["adjustbox"]);
}

#[test]
fn an_appendix_may_begin_with_c() {
    for journal in ["ieee", "lncs", "acm-sigconf"] {
        let tex = run(journal, "#set heading(numbering: \"1.\")\n= One\nText.\n#counter(heading).update(2)\n#set heading(numbering: \"A.1\")\n= Data\nText.\n= More\nText.");
        has(&tex, &["\\setcounter{section}{2}"]);
        // Counts on, but prints letters from A.
        let tex = run(journal, "#set heading(numbering: \"1.\")\n= One\nText.\n= Two\nText.\n#set heading(numbering: n => numbering(\"A\", n - 2))\n= Data\nText.\n= More\nText.");
        lacks(&tex, &["\\setcounter{section}"]);
    }
}

#[test]
fn white_letters_of_a_bar_are_printed_in_ink() {
    let tex = run(
        "ieee",
        &format!("{BOX}= One\n#bx([Theorem], [The $n$ bodies])[All is well.]"),
    );
    has(&tex, &["\\begin{theorem}[The ${n}$ bodies]\nAll is well"]);
    lacks(&tex, &["FFFFFF"]);
}
