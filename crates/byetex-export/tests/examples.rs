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
    // Rules that only set something.
    let set = "#let ex(body, label: none) = { show figure: set align(left); show figure: set block(breakable: false)\n\
               [#figure(kind: \"ex\", supplement: none, numbering: \"(1)\", outlined: false, \
               grid(columns: (2.4em, 1fr), context counter(figure.where(kind: \"ex\")).display(\"(1)\"), body)) #label] }\n";
    for head in [ex, shown, set] {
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
    // Behind a heading that could still be the title.
    let prose = "Words that make a paragraph of the text and no line of a title page. ".repeat(4);
    let source = format!("= Un malentendu\n{prose}\n\n{prose}\n\n#pad(left: 2em)[{lines}]\n\n{prose}\n\n= Deux\n{prose}");
    has(&run("ieee", &source).tex, &["\\begin{quote}\nla barque"]);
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

#[test]
fn works_listed_by_hand_at_the_end_are_no_addresses() {
    let source = "#align(center)[#text(17pt)[*A Paper on Herds*]\\ Ada Smith]\n\n*Abstract.* We count them.\n\n= Introduction\nAs in Berg.\n\n= Primary Sources\n\nBerg, A. _Quiet herds_. Oslo, 1999.\n\n\
                  = Secondary Works\n\nDahl, B. _Old herds_. Oslo, 2004.\n\nEk, C. _New herds_. Oslo, 2005.";
    for journal in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
        has(
            &run(journal, source).tex,
            &["\\section*{Secondary Works}\n\nDahl, B. \\emph{Old herds}. Oslo, 2004.\n\nEk, C. \\emph{New herds}. Oslo, 2005."],
        );
    }
    for last in [
        "Ek, C. New herds. Paris, France.",
        "Ek, C.-J. New herds. London: Oxen House.",
        "Carl Ek, _New herds_ (Paris 1999).",
    ] {
        let source = source.replace("Ek, C. _New herds_. Oslo, 2005.", last);
        let tex = run("lncs", &source).tex;
        let end = tex.split("Old herds").nth(1).unwrap();
        assert!(end.contains("New herds"), "{tex}");
    }
}

#[test]
fn a_caption_word_that_is_no_figure_or_table_stays() {
    let source = "= Introduction\nSee @a, @b, @c and @d.\n\
        #figure(rect(), supplement: [Plate], caption: [One.]) <a>\n\
        #figure(table(columns: 2)[a][b][c][d], supplement: [Chart], caption: [Two.]) <b>\n\
        #figure(rect(), caption: [Three.]) <c>\n#figure(table(columns: 2)[a][b][c][d], caption: [Four.]) <d>";
    for (journal, set) in [
        (
            "ieee",
            "\\begin{figure}[htbp]\n\\renewcommand{\\figurename}{Plate}",
        ),
        (
            "lncs",
            "\\begin{figure}[htbp]\n\\renewcommand{\\figurename}{Plate}",
        ),
        (
            "acm-sigconf",
            "\\begin{figure}[htbp]\n\\captionsetup{name={Plate}}",
        ),
    ] {
        let tex = run(journal, source).tex;
        has(&tex, &[set, "Plate~\\ref{a}", "Chart~\\ref{b}"]);
        assert_eq!(tex.matches("Plate").count(), 2, "{tex}");
    }
    // All of them: said once.
    let source =
        "= Introduction\nSee @a.\n#figure(rect(), supplement: [Map], caption: [One.]) <a>\n\
                  #figure(rect(), supplement: [Map], caption: [Two.])";
    has(
        &run("lncs", source).tex,
        &["\\def\\figurename{Map}", "Map~\\ref{a}"],
    );
    // The same word, written otherwise.
    let source = source.replace("Map", "Fig.");
    assert!(!run("lncs", &source).tex.contains("figurename"));
}

#[test]
fn accents_on_letters_that_are_pictures_stand_over_them() {
    let tex = run(
        "lncs",
        "= Introduction\nThe words mɛ̃ and ɔ̃́ and ọ̃ and ɔ̣ here.",
    )
    .tex;
    has(
        &tex,
        &[
            "m\\accentover{\\~}{ɛ} and \\accentover{\\'}{\\accentover{\\~}{ɔ}} and \\d{\\~{o}} and \\d{ɔ} here",
            "\\DeclareRobustCommand{\\accentover}",
        ],
    );
    missing(
        &run("lncs", "= Introduction\nThe words mẽ here.").tex,
        &["accentover"],
    );
}

#[test]
fn eng_comes_from_a_font_that_has_it() {
    for journal in ["ieee", "lncs"] {
        let tex = run(journal, "= Introduction\nThe word ŋa here.").tex;
        has(&tex, &["\\DeclareUnicodeCharacter{014B}{{\\fontencoding{T1}\\fontfamily{lmr}\\selectfont\\ng}}", "word ŋa"]);
        missing(&tex, &["{014A}"]);
    }
}

#[test]
fn line_breaks_work_in_every_kind_of_cell() {
    let cells = "[#link(\"https://a.org\")[Link one \\ two]], [#strike[Strike one \\ two]], [#highlight[High one \\ two]],\n\
                 [#super[Up one \\ two]], [#quote[Said one \\ two]], [*Str #emph[in one \\ two] end*]";
    let tex = run(
        "lncs",
        &format!("= Introduction\n#table(columns: 3, align: center, {cells})"),
    )
    .tex;
    has(
        &tex,
        &[
            "\\makecell[c]{\\href{https://a.org}{Link one} \\\\ \\href{https://a.org}{two}}",
            "\\makecell[c]{\\sout{Strike one} \\\\ \\sout{two}}",
            "High one} \\\\ \\",
            "\\makecell[tc]{\\textsuperscript{Up one} \\\\ \\textsuperscript{two}}",
            "\\makecell[tc]{``Said one \\\\ two''}",
        ],
    );
    missing(&tex, &["\\newline"]);
    // In a column with a width of its own, `\newline` is not centred.
    let long = "Many words that need a column of their own because they are far too long for a line of the page";
    let tex = run(
        "ieee",
        &format!("= Introduction\n#table(columns: (1fr, 1fr), align: (center, left), [{long} \\ end], [{long} \\ end])"),
    )
    .tex;
    has(&tex, &["page \\linebreak{} end &", "page \\newline end"]);
}

#[test]
fn a_note_below_panels_goes_with_them() {
    let source = "= Introduction\nSee @a.\n#figure(grid(columns: 2, [#image(\"a.svg\") (a) Entry rate], [#image(\"a.svg\") (b) Exit rate]), caption: [Effects.]) <a>\n\
                  #block(width: 100%, text(9pt)[_Notes:_ Each panel plots the effects.])\n\nMore words.";
    let tex = run("ieee", source).tex;
    let note = tex.find("Each panel plots").unwrap();
    assert!(note < tex.find("\\end{figure}").unwrap(), "{tex}");
    assert!(note > tex.find("Exit rate").unwrap(), "{tex}");
}

#[test]
fn the_plain_word_in_small_capitals_is_still_the_plain_word() {
    let source = "= Introduction\nWe see it in @a.\n#show ref: smallcaps\n\
                  #figure(rect(), supplement: smallcaps[Fig.], caption: [One.]) <a>";
    has(&run("ieee", source).tex, &["We see it in Fig.~\\ref{a}"]);
}

#[test]
fn labels_keep_their_text_beside_them() {
    let grid =
        "grid(columns: (3em, 1fr), $A$, [the area of all the fins together, in square metres], \
                $c_p$, [specific heat], [_Greek_], [], $rho$, [density], $mu$, [viscosity])";
    let wanted = [
        "\\begin{pairlist}{$c_p$}\n",
        "\\item[{$A$}] the area of all",
        "\\item[{\\makebox[0pt][l]{\\emph{Greek}}}] \\leavevmode",
        "\\item[{$\\mu$}] viscosity\n\\end{pairlist}",
    ];
    let text = format!("= Introduction\nWords.\n\n#{grid}\n\nMore.");
    has(&run("ieee", &text).tex, &wanted);
    // Before the first heading, too, and in columns.
    let front = format!("#align(center)[#text(17pt)[*A Paper*]\\ Ada Smith]\n\n*Abstract.* We do it.\n\n*Notation*\n\n#columns(2, {grid})\n\n= Introduction\nWords.");
    has(&run("acm-sigconf", &front).tex, &wanted);
}

#[test]
fn two_lists_of_symbols_side_by_side_follow_each_other() {
    let long = "a text of many words that would never fit in a narrow column of a table, whatever its size, and that goes on and on";
    let grid = |a: [&str; 4]| {
        let cells: Vec<String> = a.iter().map(|l| format!("[{l}], [{long} {l}]")).collect();
        let source = format!(
            "= Introduction\nWords.\n\n#grid(columns: (2em, 1fr, 2em, 1fr), {})\n\nMore.",
            cells.join(", ")
        );
        let tex = run("lncs", &source).tex;
        let at = |l: &str| {
            tex.find(&format!("\\item[{{{l}}}]"))
                .unwrap_or_else(|| panic!("{tex}"))
        };
        assert!(["Aa", "Bb", "Cc", "Dd"].map(at).is_sorted(), "{tex}");
    };
    grid(["Aa", "Cc", "Bb", "Dd"]);
    grid(["Aa", "Bb", "Cc", "Dd"]);
}

#[test]
fn columns_of_prose_are_no_list_of_labels() {
    let long = "Words that go on for a while and fill a column. ".repeat(4);
    let source = format!("= Introduction\nWords.\n\n#grid(columns: (1fr, 1fr), [*Strengths*], [*Weaknesses*], [{long}], [{long}])\n\nMore.");
    missing(&run("ieee", &source).tex, &["pairlist", "tabular"]);
}

#[test]
fn a_comment_has_one_sign() {
    for sign in [
        "$triangle.r$",
        "▷",
        "⊳",
        "\\/\\/",
        "\\#",
        "%",
        "#text(gray)[$triangle.r$]",
    ] {
        let source = format!(
            "#let cmt(x) = h(1fr) + text(gray.darken(30%), 0.9em)[{sign} _#x _]\n= Introduction\nWords.\n\n\
             #figure(kind: \"algorithm\", supplement: [Algorithm], caption: [One.], align(left)[+ Take $x$. #cmt[half a period]\n+ Return $y$.])"
        );
        let tex = run("ieee", &source).tex;
        let line = tex.lines().find(|l| l.contains("half a period")).unwrap();
        assert!(line.contains("\\Comment"), "{sign}: {line}");
        for gone in ["triangle", "▷", "⊳", "//", "\\#", "\\%"] {
            assert!(!line.contains(gone), "{sign}: {line}");
        }
    }
}

#[test]
fn line_numbers_that_a_rule_puts_in_a_box_are_kept() {
    let rule = "#show raw.where(block: true): it => {\n  set text(7pt)\n  \
        show raw.line: l => { box(width: 1.6em, align(right, text(fill: gray, str(l.number)))); h(.7em); l.body }\n  \
        block(width: 100%, inset: 5pt, stroke: .3pt + gray, it)\n}\n";
    let source = format!(
        "{rule}= Introduction\nWords.\n\n#figure(\n```c\nint x;\nint y;\n```,\n  caption: [Code.])"
    );
    has(&run("ieee", &source).tex, &["numbers=left"]);
}

#[test]
fn numbers_in_boxes_keep_their_side_of_the_cell() {
    let source = "= Introduction\nWords.\n\n#figure(table(columns: 3, align: center, [A], [B], [C],\n\
                  [#box(width: 2em, align(right)[7])], [x], [#align(right)[1]],\n\
                  [#box(width: 2em, align(right)[12])], [yy], [#align(right)[22]],\n\
                  [#box(width: 2em, align(right)[128])], [z], [#align(right)[3]]), caption: [One.])";
    has(&run("ieee", source).tex, &["{|r|c|r|}"]);
}

#[test]
fn a_note_on_a_label_keeps_its_text() {
    let source =
        "= Introduction\nWords.\n\n#grid(columns: (4em, 1fr), [One#footnote[The first.]], \
                  [a text of more than six words in all, and so on], [Two], [another text])";
    has(
        &run("ieee", source).tex,
        &["\\item[{One\\footnotemark{}}] \\footnotetext{The first.}"],
    );
}

#[test]
fn the_parts_of_an_abstract_are_no_list_of_symbols() {
    let source = "#align(center)[#text(17pt)[*A Paper*]\\ Ada Smith]\n\n#grid(columns: (8em, 1fr), row-gutter: 1em, \
                  [*OBJECTIVE*], [To see how many oxen there are in a year.], [*DESIGN*], [A study of the oxen of one farm.], \
                  [*PARTICIPANTS*], [All the oxen that wanted to take part.], [*RESULTS*], [There are more oxen than we thought.], \
                  [*CONCLUSIONS*], [We need a larger barn for them.])\n\n= Introduction\nWords.";
    missing(&run("ieee", source).tex, &["pairlist"]);
}

#[test]
fn an_example_that_is_a_formula_is_a_numbered_formula() {
    let source = "#let ex(body, label: none) = [#figure(kind: \"example\", supplement: none, numbering: \"(1)\", \
                  grid(columns: (2em, 1fr), context counter(figure.where(kind: \"example\")).display(\"(1)\"), body))#label]\n\
                  #show ref: it => if it.element != none { link(it.element.location(), numbering(\"(1)\", ..counter(figure.where(kind: \"example\")).at(it.element.location()))) }\n\
                  = Introduction\nWords.\n\n#ex(label: <a>)[The ox stands.]\n\nMore of @b here.\n\n#ex(label: <b>)[$ f(x) = lambda p. p $]\n\nWords.";
    let tex = run("ieee", source).tex;
    missing(&tex, &["{example}"]);
    has(&tex, &["\\label{b}", "\\tag{2}", "\\eqref{b}"]);
}
