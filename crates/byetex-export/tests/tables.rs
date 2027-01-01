//! Tables.

use byetex_export::{export, Export, Options};

fn run(source: &str) -> Export {
    run_for(source, &Options::default().journal)
}

fn run_for(source: &str, journal: &str) -> Export {
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    std::fs::write(&paper, source).unwrap();
    let options = Options {
        journal: journal.into(),
        ..Options::default()
    };
    export(&paper, &options).unwrap()
}

#[track_caller]
fn has(out: &Export, needles: &[&str]) {
    for needle in needles {
        assert!(out.tex.contains(needle), "missing {needle}\n{}", out.tex);
    }
}

#[track_caller]
fn lacks(out: &Export, needles: &[&str]) {
    for needle in needles {
        assert!(!out.tex.contains(needle), "unwanted {needle}\n{}", out.tex);
    }
}

#[test]
fn booktabs_rules_come_from_the_lines() {
    let out = run(
        "#figure(table(columns: 3, align: (left, center, right), stroke: none, \
         table.hline(), [A], [B], [C], table.hline(stroke: .5pt), [1], [2], [3], [4], [5], [6], table.hline()), \
         caption: [T.]) <t>",
    );
    has(
        &out,
        &[
            "\\begin{tabular}{lcr}\n\\toprule\nA & B & C \\\\\n\\midrule\n1 & 2 & 3 \\\\\n4 & 5 & 6 \\\\\n\\bottomrule\n\\end{tabular}",
            "\\caption{T.}\n\\label{t}",
        ],
    );
}

#[test]
fn a_grid_stays_a_grid() {
    let out = run("#table(columns: 2, [a], [b], [c], [d])");
    has(
        &out,
        &["{|l|l|}\n\\hline\na & b \\\\\n\\hline\nc & d \\\\\n\\hline"],
    );
    lacks(&out, &["toprule", "booktabs"]);
}

#[test]
fn no_lines_means_none() {
    let out = run("#table(columns: 2, stroke: none, [a], [b], [c], [d])");
    lacks(&out, &["rule", "hline", "|"]);
}

#[test]
fn merged_cells() {
    let out = run(
        "#table(columns: 4, stroke: none, align: (left, center, center, center),\n\
         table.header(table.cell(rowspan: 2)[Method], table.cell(colspan: 3)[Bridge], \
         table.hline(start: 1, end: 4, stroke: .4pt), [x], [y], [z]),\n\
         table.hline(), [M], [1], [2], [3])",
    );
    has(
        &out,
        &[
            "\\multirow{2}{*}{Method} & \\multicolumn{3}{c}{Bridge} \\\\\n\\cmidrule(lr){2-4}\n & x & y & z \\\\\n\\midrule",
        ],
    );
}

#[test]
fn partial_lines_stay_apart() {
    let out = run(
        "#table(columns: 5, stroke: none, [], table.cell(colspan: 2)[P], table.cell(colspan: 2)[Q], \
         table.hline(start: 1, end: 3), table.hline(start: 3, end: 5), [a], [b], [c], [d], [e])",
    );
    has(&out, &["\\cmidrule(lr){2-3}\\cmidrule(lr){4-5}"]);
}

#[test]
fn strokes_by_function() {
    let out = run(
        "#table(columns: 2, stroke: (x, y) => if y == 0 { (top: 1pt, bottom: .5pt) } else if y == 2 { (bottom: 1pt) }, \
         [h], [k], [a], [b], [c], [d])",
    );
    has(
        &out,
        &["\\toprule\nh & k \\\\\n\\midrule\na & b \\\\\nc & d \\\\\n\\bottomrule"],
    );
}

#[test]
fn cell_alignment_and_fill() {
    let out = run(
        "#table(columns: 2, stroke: none, align: right, table.cell(align: center)[h], [k], [1], [2], [3], [4], \
         table.cell(fill: luma(200))[5], [6], table.cell(fill: luma(200))[7], table.cell(fill: luma(200))[8])",
    );
    has(
        &out,
        &[
            "\\multicolumn{1}{c}{h} & k",
            "\\cellcolor[HTML]{C8C8C8}5 & 6",
            "\\rowcolor[HTML]{C8C8C8}\n7 & 8",
        ],
    );
}

#[test]
fn long_text_wraps() {
    let words = "many words that go on for quite a while in this cell ".repeat(3);
    let out = run(&format!(
        "#table(columns: (auto, 1fr), [a], [{words}], [b], [short])"
    ));
    has(
        &out,
        &["\\raggedright\\arraybackslash}p{0.", "\\linewidth}"],
    );
}

#[test]
fn paragraphs_and_lists_in_cells() {
    let out = run("#table(columns: 2, [One.\n\nTwo.], [- x\n- y], [c], [d])");
    has(&out, &["One.\\par", "\\makecell[l]{•~x \\\\ •~y}"]);
    lacks(&out, &["{|l|l|}"]);
}

#[test]
fn line_breaks_in_cells() {
    let out = run("#table(columns: 2, [One \\ Two], [b], [c], [d])");
    has(&out, &["\\makecell[l]{One \\\\ Two}"]);
}

#[test]
fn wide_tables_take_both_columns() {
    let cells = "[1.2345 (0.12)], ".repeat(18);
    let out = run(&format!(
        "#figure(table(columns: 9, {cells}), caption: [Wide.])"
    ));
    has(&out, &["\\begin{table*}"]);
}

#[test]
fn footnotes_in_tables_are_kept() {
    let out = run("#figure(table(columns: 2, [a#footnote[First note.]], [b#footnote[Second note.]]), caption: [T.])");
    has(
        &out,
        &[
            "\\footnotemark",
            "\\footnotetext",
            "First note.",
            "Second note.",
        ],
    );
    let table = out.tex.find("\\end{table}").unwrap();
    assert!(out.tex.find("First note.").unwrap() > table);
}

#[test]
fn notes_under_a_table() {
    let out = run(
        "#figure({table(columns: 2, [a], [b]); text(8pt)[_Note:_ all invented.]}, caption: [T.])",
    );
    has(&out, &["\\end{tabular}", "\\emph{Note:} all invented."]);
}

#[test]
fn a_small_grid_of_words_is_a_table() {
    let out = run("= Data\n#grid(columns: 3, [Elle], [est], [là], [3SG], [be], [there])");
    has(&out, &["Elle & est & là \\\\\n3SG & be & there"]);
}

#[test]
fn long_headings_break_before_a_table_takes_the_page() {
    let out = run(
        "#figure(table(columns: 5, stroke: none, table.header([*Threshold value*], \
         [*Annual yield (GWh)*], [*Relative gain (%)*], [*Largest extra damage (%)*], [*Hours of downtime*]), \
         [0], [89.2], [0.93], [0.0], [12], [3], [89.6], [1.41], [3.0], [14]), caption: [Yield.])",
    );
    has(
        &out,
        &[
            "\\begin{table}[htbp]",
            "\\makecell[c]{\\textbf{Threshold} \\\\ \\textbf{value}}",
        ],
    );
    lacks(&out, &["{table*}", "adjustbox"]);
}

#[test]
fn any_block_can_stand_in_a_cell() {
    let out = run("#figure(table(columns: 3, [#table(columns: 2, [n], [m])], \
         [#figure(rect[in cell], caption: [Inner.])], [#table(columns: 1, [k])], \
         [- a\n- b], [/ T: term], [#block(stroke: 1pt)[boxed]], \
         [#quote(block: true)[said]], [```\ncode\n```], [$ x = y $]), caption: [Odd.])");
    has(&out, &["n & m", "Inner.", "term", "boxed", "said", "x = y"]);
}

#[test]
fn a_very_long_table_in_two_columns_goes_on_in_a_second_float() {
    let out = run("#figure(table(columns: 2, table.header([Name], [Value]), \
         ..range(200).map(i => [v#i])), caption: [Long.]) <long>");
    has(
        &out,
        &[
            "\\caption{Long.}",
            "\\tablename~\\thetable{} (continued)",
            "v0 & v1",
            "v198 & v199",
        ],
    );
    assert!(out.tex.matches("Name & Value").count() > 1);
    lacks(&out, &["adjustbox"]);
}

#[test]
fn rows_set_in_stay_set_in() {
    let out = run(
        "#table(columns: 2, [Job], [n], [#h(1em)Nurse], [82], [ #h(0.5em) Cook], [3], pad(left: 2em)[Clerk], [9])",
    );
    has(
        &out,
        &[
            "\\quad{}Nurse &",
            "\\enspace{}Cook &",
            "\\quad{}\\quad{}Clerk &",
        ],
    );
}

#[test]
fn a_note_across_the_table_wraps() {
    let out = run(
        "#table(columns: 3, stroke: none, [], [(1)], [(2)], [Age], [0.1], [0.2], \
         table.cell(colspan: 3, align: left)[_Notes._ Standard errors in parentheses, clustered by firm, with stars for significance at the usual levels.])",
    );
    has(
        &out,
        &["\\multicolumn{3}{>{\\raggedright\\arraybackslash}p{"],
    );
}

#[test]
fn upright_names_stay_upright() {
    let out = run(
        "#table(columns: 2, [Name], rotate(-90deg, reflow: true)[Dropout], table.cell(rowspan: 2, rotate(-90deg, reflow: true)[*Seen*]), [1], [2])",
    );
    has(
        &out,
        &[
            "\\rotatebox{90}{Dropout}",
            "\\multirow{2}{*}{\\rotatebox[origin=c]{90}{\\textbf{Seen}}}",
        ],
    );
}

#[test]
fn cells_stand_where_a_figure_puts_them() {
    let cells = "[Site], [n], [A], [1], [B], [3]";
    let one = |text: &str| run(text);
    has(
        &one(&format!(
            "#figure(table(columns: 2, stroke: none, {cells}), caption: [T.])"
        )),
        &["\\begin{tabular}{cc}"],
    );
    has(
        &one(&format!(
            "#show figure: set align(left)\n#figure(table(columns: 2, stroke: none, {cells}), caption: [T.])"
        )),
        &["\\begin{tabular}{ll}"],
    );
    has(
        &one(&format!(
            "#figure(table(columns: 2, align: (left, auto), stroke: none, {cells}), caption: [T.])"
        )),
        &["\\begin{tabular}{lc}"],
    );
    has(
        &one(&format!("#table(columns: 2, stroke: none, {cells})")),
        &["\\begin{tabular}{ll}"],
    );
}

#[test]
fn empty_cells_of_a_figure_stay() {
    let out = run(
        "#figure(grid(columns: 3, align: (left, center, right), [*Voter*], [], [*Booth*], \
         [picks $v$], [to], [], [], [], [draws $r$], [checks], [], []), caption: [A protocol.])",
    );
    has(&out, &["\\begin{tabular}{lcr}", " &  & draws $r$ \\\\"]);
}

#[test]
fn a_border_of_no_width_hides_the_one_above_it() {
    let out = run("#figure(caption: [T.], table(columns: 2, \
         stroke: (x, y) => (top: if y <= 1 { 0.6pt } else { 0pt }, bottom: 0.6pt), \
         [A], [B], [1], [2], [3], [4], [5], [6]))");
    assert_eq!(out.tex.matches("\\midrule").count(), 1, "{}", out.tex);
    has(
        &out,
        &["\\toprule\nA & B", "3 & 4 \\\\\n5 & 6 \\\\\n\\bottomrule"],
    );
}

#[test]
fn the_last_line_goes_under_merged_cells() {
    let out = run(
        "#table(columns: 3, stroke: (x, y) => if y == 0 { (top: 1pt, bottom: .5pt) } else if y == 2 { (bottom: 1pt) }, \
         table.header([A], [B], [C]), table.cell(rowspan: 2)[P], [1], [2], [3], [4])",
    );
    has(&out, &["\\bottomrule\n\\end{tabular}"]);
    lacks(&out, &["cmidrule"]);
}

#[test]
fn names_in_a_table_take_their_room() {
    let dir = tempfile::tempdir().unwrap();
    let source = "#figure(table(columns: 5, table.header([*Method*], [*Rotation error (deg)*], [*Translation error (mm)*], [*Success*], [*Time (s)*]), \
                  [Three projections @b], [1.9], [2.8], [93%], [31.4]), caption: [T.])\n#bibliography(\"r.bib\")";
    let bib = "@article{b,\n author = {Benamou, Jean and Carlier, Guillaume and Cuturi, Marco},\n title = {A}, year = 2015, journal = {J}}";
    let paper = dir.path().join("paper.typ");
    std::fs::write(&paper, source).unwrap();
    std::fs::write(dir.path().join("r.bib"), bib).unwrap();
    let run = |journal: &str| {
        let options = Options {
            journal: journal.into(),
            ..Options::default()
        };
        export(&paper, &options).unwrap()
    };
    lacks(&run("elsevier"), &["footnotesize"]);
    has(&run("mnras"), &["\\begin{table*}"]);
    has(&run("jmlr"), &["\\makecell"]);
}

#[test]
fn tall_tables_of_nature_are_set_closer() {
    let table = |n: usize| {
        format!("#figure(table(columns: 2, ..range({n}).map(i => ([a], [b])).flatten()), caption: [T.])")
    };
    has(
        &run_for(&table(24), "nature"),
        &["\\spacing{1}\n\\begin{tabular}"],
    );
    lacks(&run_for(&table(6), "nature"), &["\\spacing"]);
}

#[test]
fn tall_formulas_in_rows_keep_their_distance() {
    let out = run("#table(columns: 2, stroke: none,\n\
         [$ (a + b) / c $], [text],\n\
         [$ (d + e) / f $], [$x_1$])");
    has(
        &out,
        &[
            "\\roomy{$\\displaystyle \\frac{a + b}{c}$} & text",
            "\\newcommand{\\roomy}",
        ],
    );
    assert_eq!(out.tex.matches("\\roomy{$").count(), 2, "{}", out.tex);
}

#[test]
fn colours_in_a_formula_take_no_room() {
    let tex = run_for("#figure(caption: [C], table(columns: 4, table.header(..([Specimen], [$Delta sigma$ (MPa)], [Cycles to failure], [implied FAT]).map(c => text(fill: white, strong(c)))), fill: (_, y) => if y == 0 { red }, [A], [220], [98 000], [80.5]))", "ieee").tex;
    assert!(!tex.contains("table*"), "{tex}");
}

#[test]
fn a_number_before_the_words_of_a_cell_is_no_list() {
    let source = "#figure(caption: [C], table(columns: 2, [Variable], [M], [1. Donation], [4.45], [2. Guilt], [3.92]))";
    let out = run_for(source, "lncs");
    has(
        &out,
        &[
            "1. Donation & 4.45",
            "2. Guilt & 3.92",
            "\\setlength{\\tabcolsep}{4pt}",
        ],
    );
    lacks(&out, &["enumerate"]);
}

#[test]
fn lists_and_centred_things_in_cells_have_a_box() {
    let out = run(
        &"#figure(table(columns: 3, table.cell(colspan: 2)[- one#L\n- two], [z], table.cell(rowspan: 2)[+ a#L\n+ b], [b], [c], [d], [e]), caption: [T.])\n\
         #table(columns: 2, [x], table(columns: 2)[- l#L][b])\n"
            .replace("#L", " item of them, so long that it stays a list"),
    );
    for list in ["\\item one", "\\item a", "\\item l"] {
        let at = out
            .tex
            .find(list)
            .unwrap_or_else(|| panic!("{list}\n{}", out.tex));
        let before = &out.tex[..at];
        let open =
            before.matches("\\begin{minipage}").count() - before.matches("\\end{minipage}").count();
        let column = before
            .rfind("\\multirow{2}{=}")
            .is_some_and(|m| !before[m..].contains("\\\\"));
        assert!(open == 1 || column, "{list}\n{}", out.tex);
    }
}

#[test]
fn an_address_in_a_merged_cell_keeps_its_ampersand() {
    let out = run(
        "#figure(table(columns: 2, table.cell(colspan: 2)[#link(\"https://x.org/?a=b&c=d\")[here]], [a], [b]), caption: [T.])\n\
         #link(\"https://x.org/?a=b&c=d\")[there]",
    );
    has(&out, &["\\href{https://x.org/?a=b\\&c=d}{here}"]);
}

#[test]
fn an_algorithm_in_a_cell_is_no_float() {
    let out = run(
        "#figure(table(columns: 2)[#figure(kind: \"algorithm\", supplement: [Algorithm], caption: [Sort _x_], \
         [+ *while* $x$ *do*\n  + step\n+ *end*])][b], caption: [T.])\n",
    );
    has(
        &out,
        &[
            "\\refstepcounter{algorithm}",
            "Sort \\emph{x}",
            "\\begin{algorithmic}",
        ],
    );
    lacks(&out, &["\\captionof", "\\begin{algorithm}"]);
}

#[test]
fn a_mark_beside_a_sentence_stays_on_its_line() {
    let body = "#let premise(n, body) = block(inset: (left: 2em), grid(columns: (2.6em, 1fr), [(#n)], body))\n\
        = One\nThe argument is this.\n\n#premise[P1][To trust _x_ is to rely on _x_.]\n#premise[C\\*][Betrayal is fitting only to agents.]\n\n\
        So it goes.\n\n#grid(columns: 2, [Q1.], [The first question that the study asked its readers.], [Q2.], [The second question that it asked them later.])\n\nThe end.";
    for journal in ["ieee", "lncs"] {
        let tex = run_for(body, journal).tex;
        for needle in [
            "\\item[{(P1)}] To trust \\emph{x} is",
            "\\item[{(C*)}] Betrayal",
            "\n\nQ1. The first question that the study asked its readers.\n\nQ2. The second",
        ] {
            assert!(tex.contains(needle), "missing {needle}\n{tex}");
        }
    }
}

#[test]
fn notes_in_a_table_of_revtex_stand_below_it_with_the_same_mark() {
    let tex = run_for(
        "= One\nText.#footnote[First.]\n#figure(table(columns: 2, [Hill], [Error#footnote[Largest one.]], [North#footnote[Cold.]], [2]), caption: [All.])\nMore.#footnote[Last.]",
        "prl",
    )
    .tex;
    for part in [
        "Error\\footnotemark[1]",
        "North\\footnotemark[2]",
        "\\footnotetext[1]{Largest one.}\n\\footnotetext[2]{Cold.}\n\\end{table}",
    ] {
        assert!(tex.contains(part), "{part}\n{tex}");
    }
}

#[test]
fn a_minus_between_terms_takes_room() {
    let cell = "[$0.3737 - 0.0890 i$]";
    let row = format!("[$0.25$], {cell}, {cell}, {cell}, {cell},").repeat(3);
    let out = run_for(
        &format!("#figure(table(columns: 5, stroke: none, table.hline(), {row} table.hline()), caption: [Modes.])"),
        "elsevier",
    );
    has(&out, &["\\small"]);
}
