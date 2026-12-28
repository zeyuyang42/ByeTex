//! Numbered examples, glosses, panels and caption words as authors make them.

use byetex_export::{export, Export, Options};

fn run(journal: &str, source: &str) -> Export {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("a.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40" fill="#336699"/></svg>"##,
    )
    .unwrap();
    let paper = dir.path().join("paper.typ");
    std::fs::write(&paper, source).unwrap();
    let options = Options {
        journal: journal.into(),
        ..Options::default()
    };
    export(&paper, &options).unwrap()
}

#[track_caller]
fn has(tex: &str, needles: &[&str]) {
    for needle in needles {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
}

#[track_caller]
fn missing(tex: &str, needles: &[&str]) {
    for needle in needles {
        assert!(!tex.contains(needle), "unwanted {needle}\n{tex}");
    }
}

const GLOSS: &str = "#let gloss(src, gl, judge: none) = block({\n\
  if judge != none { place(dx: -0.8em, judge) }\n\
  for (w, g) in src.split(\" \").zip(gl) { box(stack(dir: ttb, spacing: 0.4em, emph(w), g)); h(0.7em) }\n\
  linebreak(); [‘They went.’] })\n\
  #show ref: it => { let el = it.element\n  if el != none and el.func() == figure { link(el.location(), numbering(\"(1)\", ..counter(figure.where(kind: \"ex\")).at(el.location()))) } else { it } }\n";

#[test]
fn an_example_that_prints_its_number_stays_in_the_text() {
    let ex = "#let c = counter(\"ling\")\n\
              #let ex(body, label: none) = { c.step(); [#figure(kind: \"ex\", supplement: none, numbering: \"(1)\", \
              grid(columns: (2.6em, 1fr), align: left, context c.display(\"(1)\"), body)) #label] }\n\
              #show figure.where(kind: \"ex\"): it => { set align(left); block(width: 100%, it.body) }\n";
    // The rule of the paper prints the number.
    let shown = "#let ex(body, label: none) = [#figure(kind: \"ex\", supplement: none, numbering: \"(1)\", body) #label]\n\
                 #show figure.where(kind: \"ex\"): it => block(width: 100%, align(left, grid(columns: (2.6em, 1fr), \
                 context it.counter.display(\"(1)\"), it.body)))\n";
    for head in [ex, shown] {
        let source = format!(
            "{GLOSS}{head}= Introduction\nAs @a and @b show.\n\
             #ex(label: <a>, gloss(\"qʼa arsi\", ([friend], [money])))\nBetween.\n\
             #ex(label: <b>, enum(numbering: \"a.\", gloss(\"mi arsi\", ([I], [money]), judge: [\\*]), gloss(\"mi b\", ([I], [two]))))\nAfter.\n"
        );
        for journal in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
            let tex = run(journal, &source).tex;
            missing(
                &tex,
                &[
                    "{ex}",
                    "\\caption",
                    "includegraphics",
                    "exfloat",
                    "\\begin{example}",
                ],
            );
            has(
                &tex,
                &["\\label{a}", "\\label{b}", "\\ref{a} and \\ref{b}", "*"],
            );
            // `\ref` prints what the list prints.
            assert!(
                tex.contains("\\renewcommand{\\theenumi}{(\\arabic{enumi})}")
                    || tex.contains("label=(\\arabic*)"),
                "{tex}"
            );
            let mark = tex.find("*\\begin{tabular}").is_some();
            assert!(mark, "the mark stands before the words it judges\n{tex}");
        }
    }
}

#[test]
fn a_letter_alone_under_a_panel_is_not_printed_twice() {
    for (cells, command) in [
        ("[a], [b]", ""),
        ("[A], [B]", "Alph"),
        ("[*a*], [*b*]", ""),
        ("[(a)], [(b)]", ""),
        ("[_i_], [_ii_]", "roman"),
        ("text(8pt)[a], text(8pt)[b]", ""),
    ] {
        let source = format!(
            "= One\n#figure(grid(columns: 2, image(\"a.svg\"), image(\"a.svg\"), {cells}), caption: [Two views.]) <f>\n@f"
        );
        for journal in ["ieee", "acm-sigconf", "elsevier"] {
            let tex = run(journal, &source).tex;
            missing(
                &tex,
                &[
                    "\\subfloat[a",
                    "\\subfloat[A",
                    "\\subfloat[i",
                    "\\subfloat[(",
                    "\\subfloat[\\",
                    "\\caption{a}",
                    "\\caption{A}",
                    "\\caption{\\textbf",
                    "\\caption{(",
                    "\\caption{\\emph",
                ],
            );
            has(&tex, &[command]);
        }
    }
}

#[test]
fn algorithms_keep_the_word_of_the_paper() {
    let steps = "enum([read $x$], [*repeat* for $k$], [write $y$])";
    let algorithm = |word: &str, name: &str| {
        format!("#figure({steps}, kind: \"algorithm\", supplement: [{word}], caption: [{name}]) <{name}>\n")
    };
    let own = format!("= Uno\n{}@one", algorithm("Algoritmo", "one"));
    let two = format!(
        "= Uno\n{}{}@one and @two",
        algorithm("Algorithm", "one"),
        algorithm("Protocol", "two")
    );
    for journal in ["ieee", "acm-sigconf", "elsevier", "lncs"] {
        has(
            &run(journal, &own).tex,
            &[
                "\\floatname{algorithm}{Algoritmo}\n",
                "Algoritmo~\\ref{one}",
            ],
        );
        let tex = run(journal, &two).tex;
        has(
            &tex,
            &["\\floatname{algorithm}{Protocol}\n\\begin{algorithm}"],
        );
        assert_eq!(tex.matches("\\floatname").count(), 1, "{tex}");
    }
    has(&run("prl", &own).tex, &["name=Algoritmo,"]);
    has(
        &run("prl", &two).tex,
        &[
            "name=Algorithm,",
            "\\SetupFloatingEnvironment{algorithm}{name=Protocol}\n",
        ],
    );
}

#[test]
fn a_line_break_in_bold_breaks_the_line_of_a_cell() {
    let source = "= One\n#figure(table(columns: (auto, auto, auto), align: center, stroke: .5pt, \
                  [*Manual \\ (2023--24)*], [_a \\ b_], [#text(red)[c \\ d]], [1], [2], [3]), \
                  caption: [*Bold \\ words*])";
    for journal in ["ieee", "acm-sigconf", "elsevier"] {
        let tex = run(journal, source).tex;
        has(
            &tex,
            &[
                "\\makecell[c]{\\textbf{Manual} \\\\ \\textbf{(2023--24)}}",
                "\\makecell[c]{\\emph{a} \\\\ \\emph{b}}",
                "\\caption{\\textbf{Bold words}}",
            ],
        );
        missing(&tex, &["\\newline"]);
    }
}

#[test]
fn verse_set_in_from_the_margin_keeps_its_lines_and_gaps() {
    let lines = "la barque #h(2em) on ne l’attend plus \\ elle vient #h(.9em) de plus loin";
    for set in ["pad(left: 2em)", "block(inset: (left: 2em))", "pad(x: 2em)"] {
        let source = format!(
            "= Introduction\nVoici un exemple :\n\n#{set}[{lines}]\n\nLe blanc #h(2em) seul."
        );
        for journal in ["ieee", "lncs"] {
            has(
                &run(journal, &source).tex,
                &["\\begin{quote}\nla barque \\quad{}\\quad{}on ne l'attend plus \\\\\nelle vient \\quad{}de plus loin\n\\end{quote}", "Le blanc  seul"],
            );
        }
    }
}

#[test]
fn a_rule_that_shows_the_figure_itself_ends() {
    let source = "= Introduction\n#show figure.where(kind: \"ex\"): it => block(inset: 3pt, [#it])\n\
                  #figure(kind: \"ex\", supplement: [Ex.], numbering: \"(1)\", [Some words here.]) <a>\nSee @a.";
    has(&run("ieee", source).tex, &["Some words here"]);
}

#[test]
fn a_formula_after_words_in_a_numbered_statement_ends() {
    let source = "#show figure.where(kind: \"env\"): it => it.body\n\
        #figure(kind: \"env\", supplement: [Definition], align(left, block(width: 100%)[\n\
        #text(fill: gray)[▶] #text(weight: \"bold\")[Definition #context {}].\nWe have $ x = y $ here.\n]))";
    let tex = run("ieee", source).tex;
    has(
        &tex,
        &["We have\n\\begin{equation*}\nx = y\n\\end{equation*}\nhere."],
    );
}
