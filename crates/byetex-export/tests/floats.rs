//! Figures, drawings, code, algorithms, lists and boxes.

use byetex_export::{export, Export, Options};

const PIXEL: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, b'I', b'H', b'D', b'R', 0, 0, 0,
    1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0d, b'I', b'D', b'A', b'T',
    0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0, 5, 0, 1, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0, 0,
    0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82,
];
const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40" fill="#336699"/></svg>"##;

fn run(source: &str) -> Export {
    run_for(source, "ieee")
}

fn run_for(source: &str, journal: &str) -> Export {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.png"), PIXEL).unwrap();
    std::fs::write(dir.path().join("b.png"), [PIXEL, b"x"].concat()).unwrap();
    std::fs::write(dir.path().join("c.png"), [PIXEL, b"y"].concat()).unwrap();
    std::fs::write(dir.path().join("plot.svg"), SVG).unwrap();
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

fn pdfs(out: &Export) -> usize {
    let pdf = out.assets.iter().filter(|a| a.path.ends_with(".pdf"));
    pdf.inspect(|a| assert!(a.data.starts_with(b"%PDF")))
        .count()
}

#[test]
fn image_files_ship_and_svg_becomes_pdf() {
    let out = run(
        "#figure(image(\"a.png\", width: 100%), caption: [Dot.]) <dot>\n\
         #figure(image(\"plot.svg\", width: 80%), caption: [Plot.])\nSee @dot.",
    );
    has(
        &out,
        &[
            "{figures/a.png}",
            "{figures/plot.pdf}",
            "\\caption{Dot.}\n\\label{dot}",
            "\\ref{dot}",
        ],
    );
    assert_eq!(pdfs(&out), 1);
}

#[test]
fn a_drawing_is_one_picture() {
    let out = run("#figure(block(width: 6cm, height: 2cm, {\n\
           place(rect(width: 2cm, height: 1cm)[Encoder])\n\
           place(dx: 4cm, rect(width: 2cm, height: 1cm)[Decoder])\n\
           place(dx: 2cm, dy: .5cm, line(length: 2cm))\n\
           place(dx: 2.5cm, dy: .1cm)[latent]\n\
         }), caption: [The model.])");
    assert_eq!(pdfs(&out), 1);
    lacks(&out, &["Encoder", "latent"]);
    has(&out, &["\\caption{The model.}"]);
}

#[test]
fn flowchart_of_boxes_is_one_picture() {
    let out = run(
        "#figure(stack(dir: ltr, spacing: 1em, box(stroke: 1pt, inset: 4pt)[Read], $->$, \
         box(stroke: 1pt, inset: 4pt)[Write]), caption: [Flow.])",
    );
    assert_eq!(pdfs(&out), 1);
    lacks(&out, &["Read"]);
}

#[test]
fn drawings_outside_figures_stay_whole() {
    let out = run(
        "Before.\n\n#box(width: 3cm, height: 2cm, {\n place(circle(radius: 5mm))\n \
         place(dx: 1cm)[node]\n})\n\nAfter.",
    );
    assert_eq!(pdfs(&out), 1);
    lacks(&out, &["node"]);
    has(&out, &["Before.", "After."]);
}

#[test]
fn a_framed_text_stays_text() {
    let out = run(
        "#rect(width: 100%, inset: 8pt)[We found that the method works well for all of the \
         cases that were tried in this study, and list them.]\n\n\
         #block(fill: luma(240), inset: 6pt)[*Key point.* Shaded words stay words.]",
    );
    has(
        &out,
        &[
            "We found that the method",
            "Shaded words",
            "\\begin{framed}",
        ],
    );
    assert_eq!(pdfs(&out), 0);
}

#[test]
fn nested_figures_are_panels_with_labels() {
    let out = run(
        "#figure(grid(columns: 2, gutter: 1em,\n\
           [#figure(image(\"a.png\"), caption: [Left], kind: \"sub\", supplement: none, numbering: \"(a)\") <fig-l>],\n\
           [#figure(image(\"b.png\"), caption: [Right], kind: \"sub\", supplement: none, numbering: \"(a)\") <fig-r>],\n\
         ), caption: [Both.]) <fig-both>\n\nSee @fig-l and @fig-both.",
    );
    has(
        &out,
        &[
            "\\subfloat[Left\\label{fig-l}]",
            "\\subfloat[Right\\label{fig-r}]",
            "\\caption{Both.}\n\\label{fig-both}",
            "caption=false",
        ],
    );
    assert_eq!(out.tex.matches("\\begin{figure}").count(), 1);
}

#[test]
fn lettered_grid_cells_are_panels() {
    for grid in [
        "columns: 2, [#image(\"a.png\") (a) Maximum load], [#image(\"b.png\") (b) Sensitivity]",
        "columns: 2, image(\"a.png\"), image(\"b.png\"), [(a) Maximum load], [(b) Sensitivity]",
        "columns: 1, image(\"a.png\"), [(a) Maximum load], image(\"b.png\"), [(b) Sensitivity]",
    ] {
        let out = run(&format!("#figure(grid({grid}), caption: [Both.])"));
        has(
            &out,
            &["\\subfloat[Maximum load]", "\\subfloat[Sensitivity]"],
        );
        lacks(&out, &["(a)", "(b)"]);
    }
}

#[test]
fn custom_kinds_get_their_own_float() {
    let out = run(
        "#figure(image(\"a.png\"), kind: \"scheme\", supplement: [Scheme], caption: [Route.]) <s>\n\
         See @s.",
    );
    has(
        &out,
        &[
            "\\begin{scheme}",
            "name=Scheme",
            "{scheme}",
            "Scheme~\\ref{s}",
        ],
    );
}

#[test]
fn wide_figures_span_columns() {
    let out = run(
        "#set page(columns: 2)\n#figure(image(\"a.png\"), scope: \"parent\", placement: top, caption: [W.])",
    );
    has(&out, &["\\begin{figure*}[tp]", "\\end{figure*}"]);
}

#[test]
fn code_survives_exactly() {
    let out = run("```rust\nfn main() {\n\tlet x = '\\n'; // 100% & #1 → ok\n}\n```");
    has(
        &out,
        &["fn main() {\n\tlet x = '\\n'; // 100% & #1 → ok\n}\n\\end{Verbatim}"],
    );
}

#[test]
fn long_code_lines_break_between_characters() {
    let line = "x".repeat(120);
    has(
        &run(&format!("```\n{line}\n```")),
        &["breaklines,breakanywhere]", &line],
    );
    let greek = run(&format!("```\nβ = {line}\n```"));
    has(&greek, &["breaklines,breakafter="]);
    lacks(&greek, &["breaklines,breakanywhere"]);
}

#[test]
fn code_in_a_footnote_has_no_verbatim() {
    let out = run("Text#footnote[Run\n```sh\nmake a_b\n  make c\n```\nfirst.] here.");
    lacks(&out, &["erbatim"]);
    has(&out, &["\\texttt{make a\\_b}", "make"]);
}

#[test]
fn listings_are_floats() {
    let out = run(
        "#show figure.where(kind: raw): set figure(supplement: [Listing])\n\
         #figure(```py\nprint(1)\n```, caption: [One line.]) <l>\nSee @l.",
    );
    has(
        &out,
        &[
            "\\begin{listing}",
            "print(1)",
            "\\caption{One line.}",
            "Listing~\\ref{l}",
        ],
    );
}

#[test]
fn algorithm_from_numbered_lines() {
    let out = run(
        "#figure(kind: \"algorithm\", supplement: [Algorithm], caption: [Main loop], \
         block(stroke: (top: 1pt, bottom: 1pt), inset: 4pt)[\n\
         #set align(left)\n\
         *Input:* threshold $h$ \\\n\
         1: #h(0.5em) *loop* \\\n\
         2: #h(1.5em) send \\\n\
         3: #h(0.5em) stop\n\
         ]) <alg>\nSee @alg.",
    );
    has(
        &out,
        &[
            "\\begin{algorithm}",
            "\\caption{Main loop}\n\\label{alg}",
            "\\begin{algorithmic}[1]",
            "\\renewcommand{\\algorithmicrequire}{\\textbf{Input:}}",
            "\\Require threshold $h$\n\\Loop\n  \\State send\n\\EndLoop\n\\State stop\n",
            "\\usepackage[noend]{algpseudocode}",
            "Algorithm~\\ref{alg}",
        ],
    );
    lacks(&out, &["1:", "2:"]);
}

#[test]
fn algorithm_from_a_grid_with_printed_title() {
    let out = run(
        "#let ind(n, body) = pad(left: n * 1.2em, body)\n\
         #let algorithm(title, ..lines) = figure(kind: \"algorithm\", supplement: [Algorithm], \
           align(left, block(width: 100%, {\n\
             [*Algorithm #context counter(figure.where(kind: \"algorithm\")).display()* #title]\n\
             line(length: 100%)\n\
             grid(columns: (1.5em, 1fr), ..lines.pos().enumerate().map(((i, l)) => (text(8pt)[#(i + 1):], l)).flatten())\n\
           })))\n\
         #algorithm([Routing step], [*for* all $e$ *do*], ind(1)[send #h(1fr) _note_], [*end for*]) <r>",
    );
    has(
        &out,
        &[
            "\\caption{Routing step}\n\\label{r}",
            "\\begin{algorithmic}[1]",
            "\\For{all $e$}\n  \\State send \\Comment{note}\n\\EndFor\n",
            "\\usepackage{algpseudocode}",
        ],
    );
    lacks(&out, &["Algorithm 1", "1:"]);
}

#[test]
fn algorithm_from_a_nested_list() {
    let out = run(
        "#figure(kind: \"algorithm\", supplement: [Algorithm], caption: [Sum], align(left)[\n\
         + *for* each item *do*\n  + add it\n+ return])",
    );
    has(
        &out,
        &["[1]\n\\For{each item}\n  \\State add it\n\\EndFor\n\\State \\Return\n"],
    );
}

#[test]
fn list_patterns_and_starts() {
    let out = run(
        "#set enum(numbering: \"(a)\")\n+ one\n+ two\n\nText.\n\n#enum(start: 4, numbering: \"i.\")[four][five]\n\n\
         #set enum(numbering: \"1.a)\")\n+ outer\n  + inner",
    );
    has(
        &out,
        &[
            "\\alph{enumi}",
            "\\roman{enumi}",
            "\\setcounter{enumi}{3}",
            "\\alph{enumii}",
        ],
    );
}

#[test]
fn plain_lists_stay_plain() {
    let out = run("+ one\n+ two\n  - deep\n\n- a\n- b\n\n/ Term: what it is");
    has(
        &out,
        &[
            "\\begin{enumerate}\n\\item one",
            "\\begin{itemize}\n\\item deep",
            "\\item[Term] what it is",
        ],
    );
    lacks(&out, &["enumi", "setcounter"]);
}

#[test]
fn numbered_grid_rows_are_a_list() {
    let out = run("#grid(columns: (2em, 1fr), [(1)], [Elle est partie.], [(2)], [Il est venu.])");
    has(
        &out,
        &[
            "\\begin{enumerate}",
            "(\\arabic{enumi})",
            "\\item Elle est partie.",
        ],
    );
}

#[test]
fn centred_things_do_not_nest_floats() {
    let out =
        run("#align(center)[#figure(image(\"a.png\"), caption: [X.])]\n\n#align(center)[Words.]");
    has(&out, &["\\begin{center}\nWords.\n\\end{center}"]);
    lacks(&out, &["\\begin{center}\n\\begin{figure}"]);
}

#[test]
fn a_figure_in_a_box_does_not_float() {
    let out = run("Lead-in text that is longer than the box, so that the box is not taken for the paper itself, as a call with one big block at the end would be.\n\n#block(stroke: 1pt, inset: 4pt)[Some words. #figure(image(\"a.png\"), caption: [X.]) <x>]");
    has(
        &out,
        &["\\begin{framed}", "\\captionof{figure}{X.}", "\\label{x}"],
    );
    lacks(&out, &["\\begin{figure}"]);
}

#[test]
fn appendix_starts_once_with_letters() {
    let out = run(
        "#set heading(numbering: \"1.\")\n= One\nText.\n\
         #counter(heading).update(0)\n#set heading(numbering: (..n) => numbering(\"A.1\", ..n), supplement: [Appendix])\n\
         = Proofs\n= Data",
    );
    assert_eq!(out.tex.matches("\\append").count(), 1, "{}", out.tex);
    assert!(out.tex.find("\\append") < out.tex.find("\\section{Proofs}"));
}

#[test]
fn letters_from_the_start_are_no_appendix() {
    let out = run("#set heading(numbering: \"A.1\")\n= One\n= Two");
    lacks(&out, &["\\append"]);
}

#[test]
fn block_quotes() {
    let out = run("Before.\n\n#quote(block: true, attribution: [A. Writer])[To be.]\n\nAfter.");
    has(&out, &["\\begin{quote}\nTo be.", "A. Writer"]);
}

#[test]
fn run_in_headings_are_headings() {
    let out = run("#set heading(numbering: \"1.\")\n#show heading: it => strong[#counter(heading).display() #it.body.]\n#show heading: box\n\n= First\nWords after it.\n\n= Second <s>\nMore, see @s.");
    has(
        &out,
        &[
            "\\section{First}\n\nWords after it.",
            "\\section{Second}\n\\label{s}",
        ],
    );
}

#[test]
fn a_caption_alone_belongs_to_the_pictures_above_it() {
    let out = run(r##"
#let part(c) = figure(rect(width: 2cm, height: 1cm), caption: c, kind: "teaser", supplement: none, numbering: "(a)")
#grid(columns: 3, part[One], part[Two], part[Three])
#figure(none, caption: [All three.], kind: image) <t>
See @t."##);
    has(
        &out,
        &[
            "\\subfloat[One]",
            "\\subfloat[Three]",
            "\\caption{All three.}\n\\label{t}",
        ],
    );
    lacks(&out, &["{teaser}"]);
}

#[test]
fn floats_inside_other_things_stay_there() {
    let out = run(
        "Words#footnote[Look: #figure(image(\"a.png\"), caption: [In a note.])] here.\n\n\
         #figure(table(columns: 2, [#figure(image(\"b.png\"), caption: [In a cell.])], [x]), caption: [T.])",
    );
    has(
        &out,
        &[
            "\\captionof{figure}{In a note.}",
            "\\cellcaption{figure}{In a cell.}",
        ],
    );
    lacks(&out, &["\\begin{figure}"]);
}

#[test]
fn pictures_in_a_row_stay_in_a_row() {
    for row in ["grid(columns: 2, ", "stack(dir: ltr, "] {
        let out = run(&format!(
            "= One\n#{row}image(\"a.png\", width: 2cm), image(\"b.png\", width: 2cm))"
        ));
        has(&out, &["\\hfill"]);
        assert_eq!(out.tex.matches("\\begin{center}").count(), 1, "{}", out.tex);
    }
}

#[test]
fn bars_in_the_text_are_drawn() {
    let out = run("Red #box(width: 1cm, height: 4pt, fill: red) here.");
    has(&out, &["Red \\includegraphics"]);
}

#[test]
fn full_numbers_in_nested_lists() {
    let out = run("#set enum(numbering: \"1.a)\", full: true)\n+ o\n  + p");
    has(&out, &["1.\\alph{enumii})"]);
}

#[test]
fn long_words_can_break() {
    let out = run(
        "Call `corpus/_out/paper/figures/first_picture.pdf` or `short_name` and \
         Cs#sub[0.05]\\(FA#sub[0.83]MA#sub[0.17])#sub[0.95]Pb\\(I#sub[0.83]Br#sub[0.17])#sub[3].",
    );
    has(&out, &["\\allowbreak Pb(I"]);
}

#[test]
fn line_numbers_of_code() {
    let code = "```c\nint a;\nint b;\n```";
    let out = run(&format!(
        "#show raw.line: it => [#text(gray)[#it.number] #it.body]\n{code}"
    ));
    has(&out, &["numbers=left", "\nint a;\nint b;\n"]);
    let out = run(&format!("#show raw.line: it => [#it.body]\n{code}"));
    lacks(&out, &["numbers=left"]);
}

#[test]
fn code_with_the_end_of_its_own_environment() {
    let out = run("#raw(block: true, \"\\\\end{Verbatim}\\nmore\")");
    has(&out, &["\\begin{VerbatimX}", "more\n\\end{VerbatimX}"]);
}

#[test]
fn a_figure_placed_across_the_page_is_wide() {
    let out = run("#set page(columns: 2)\n= One\nWords.\n#place(top, scope: \"parent\", float: true)[#figure(image(\"a.png\"), caption: [Teaser.])]");
    has(&out, &["\\begin{figure*}"]);
}

#[test]
fn long_formulas_in_the_text_get_looser_lines() {
    let out = run("Then $alpha + beta (x_1 + x_2 + x_3 + x_4 + x_5 + x_6 + x_7)$ holds.");
    has(&out, &["\\setlength{\\emergencystretch}"]);
    let out = run("Then $x$ holds.");
    lacks(&out, &["emergencystretch"]);
}

#[test]
fn pictures_fill_their_boxes() {
    let out = run("An icon #box(height: 10pt, image(\"a.png\")) here.\n\n\
         #figure(box(width: 40%, image(\"b.png\", width: 100%)), caption: [B])");
    has(&out, &["\\includegraphics[width=10.0bp]{figures/a.png}"]);
    lacks(&out, &["\\includegraphics[width=\\linewidth]"]);
}

#[test]
fn numbers_in_a_column_of_their_own_go() {
    let out = run(
        "#figure(kind: \"algorithm\", supplement: [Algorithm], caption: [Search],\n\
         grid(columns: 2, align(right, text(0.8em)[1]), align(left)[*while* $b != 0$ *do*],\n\
         align(right, text(0.8em)[2]), pad(left: 1em, align(left)[halve $b$])))",
    );
    has(
        &out,
        &[
            "\\begin{algorithmic}[1]\n\\While{$b \\neq 0$}\n  \\State halve $b$\n\\EndWhile\n\\end{algorithmic}",
        ],
    );
}

#[test]
fn parts_keep_their_labels_in_tufte_floats() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.png"), PIXEL).unwrap();
    let paper = dir.path().join("paper.typ");
    std::fs::write(
        &paper,
        "#figure(grid(columns: 2, [#figure(image(\"a.png\"), caption: [L], kind: \"sub\", supplement: none) <l>],\n\
         [#figure(image(\"a.png\"), caption: [R], kind: \"sub\", supplement: none) <r>]), caption: [Both]) <b>\n@l",
    )
    .unwrap();
    let options = Options {
        journal: "tufte".into(),
        ..Options::default()
    };
    let out = export(&paper, &options).unwrap();
    has(
        &out,
        &[
            "\\figurepart{L}\\label{l}",
            "\\csname @tufte@orig@label\\endcsname}",
        ],
    );
    let line = out.tex.split("\\newcommand{\\figurepart}").nth(1).unwrap();
    let line = line.split("endcsname}").next().unwrap();
    assert_eq!(line.matches('{').count(), line.matches('}').count() + 1);
}

#[test]
fn pseudocode_in_a_table_with_line_numbers() {
    let source = "#figure(kind: \"algorithm\", supplement: [Algorithm], caption: [Search],\n\
        table(columns: (auto, 1fr), stroke: none, align: (right, left),\n\
        [1:], [*while* $a$ *do*], [2:], pad(left: 1em)[$b$ #h(1fr) #text(red)[\\/\\/ in] #text(red)[$S$]],\n\
        [3:], pad(left: 2em)[c], [4:], [*return* $m$]))";
    let out = run(source);
    has(
        &out,
        &[
            "\\begin{algorithmic}[1]",
            "\\While{$a$}\n  \\State $b$ \\Comment{\\textcolor{textred}{in} $\\textcolor[HTML]{FF4136}{S}$}\n  \\State \\hspace{1.5em}c\n\\EndWhile\n",
            "\\State \\Return $m$",
        ],
    );
    lacks(&out, &["tabular", "1:"]);
}

#[test]
fn text_goes_on_around_a_figure() {
    // What a package does that lets text flow around a figure.
    let source = "= One\n#layout(size => {\n\
        grid(columns: 2, [The words beside it break off in the], figure(image(\"a.png\"), caption: [A.]))\n\
        [middle of a sentence. More.]\n})\n\nNext.\n\n\
        #grid(columns: 2, [A sentence that ends.], figure(image(\"a.png\"), caption: [B.]))\n\nLast.";
    let tex = run(source).tex;
    let at = |s: &str| tex.find(s).unwrap_or_else(|| panic!("missing {s}\n{tex}"));
    at("break off in the middle of a sentence. More.\n\nNext.");
    assert!(at("\\caption{A.}") < at("The words"), "{tex}");
    assert!(at("sentence that ends.\n") < at("\\caption{B.}"), "{tex}");
    assert!(!tex.contains("goes-on"), "{tex}");
}

#[test]
fn light_text_needs_a_dark_background() {
    let out = run(
        "#rect(fill: navy, text(white)[Note well.])\n#table(columns: 2, fill: (_, y) => if y == 0 { navy }, \
         text(white)[Head], text(white)[Row], [1], [2])",
    );
    has(&out, &["Note well.", "\\textcolor{white}{Head}"]);
    lacks(&out, &["\\textcolor{white}{Note"]);
}

#[test]
fn numbers_beside_the_code() {
    let numbered = "#show raw.where(block: true): it => block(grid(columns: 2, ..it.lines.map(l => (str(l.number), l.body)).flatten()))\n\
         ```py\ndef f(x):\n    return x\n```";
    has(&run(numbered), &["numbers=left"]);
    let plain = "#show raw.where(block: true): it => block(fill: silver, it)\n```py\ndef f(x):\n    return x\n```";
    lacks(&run(plain), &["numbers=left"]);
}

#[test]
fn a_figure_in_a_cell_keeps_its_caption_in_the_cell() {
    let out = run("#figure(table(columns: 2, [#figure(image(\"a.png\"), caption: [In.])], [b]), caption: [Out.])");
    has(
        &out,
        &[
            "\\begin{minipage}{\\linewidth}\n\\centering\n",
            "\\cellcaption{figure}{In.}",
        ],
    );
}

#[test]
fn pseudocode_with_columns_for_indents() {
    let source = "#let ln(y, d, b) = (grid.cell(x: 0, y: y, align: right, [#(y + 1)]), grid.cell(x: d + 1, y: y, colspan: 3 - d, b))\n\
        #figure(kind: \"algorithm\", supplement: [Algorithm], caption: [Search], grid(columns: 4,\n\
        ..ln(0, 0)[*while* $a$], ..ln(1, 1)[*if* $b$], ..ln(2, 2)[stop], ..ln(3, 0)[*return* $m$],\n\
        grid.cell(x: 1, y: 1, rowspan: 2, stroke: (left: 1pt), [])))";
    has(
        &run(source),
        &[
            "\\begin{algorithmic}[1]\n\\While{$a$}\n  \\If{$b$}\n    \\State stop\n  \\EndIf\n\\EndWhile\n\\State \\Return $m$",
        ],
    );
}

fn pseudocode(lines: &str) -> String {
    format!(
        "#figure(kind: \"algorithm\", supplement: [Algorithm], caption: [Cast], align(left)[\n{lines}\n])\n"
    )
}

#[test]
fn keywords_become_commands() {
    let out = run(&pseudocode(
        "+ *input* $v$\n+ *procedure* #smallcaps[Cast]\\($v$, $k$)\n  + *for* $k = 1$ *to* 3 *do* #h(1fr) $triangle.r$ thrice\n\
         \u{20}   + *if* $v > k$ *then*\n      + $v <- v - k$ #h(1fr) $triangle.r$ shrink\n\
         \u{20}   + *else if* $v = k$ *then*\n      + stop\n    + *else*\n      + go on\n  + *return* $v$",
    ));
    has(
        &out,
        &[
            "\\renewcommand{\\algorithmicrequire}{\\textbf{Input:}}\n",
            "\\Require $v$\n\
             \\Procedure{Cast}{$v$, $k$}\n  \
               \\For{$k = 1$ \\textbf{to} 3} \\Comment{thrice}\n    \
                 \\If{$v > k$}\n      \
                   \\State $v \\leftarrow v - k$ \\Comment{shrink}\n    \
                 \\ElsIf{$v = k$}\n      \
                   \\State stop\n    \
                 \\Else\n      \
                   \\State go on\n    \
                 \\EndIf\n  \
               \\EndFor\n  \
               \\State \\Return $v$\n\
             \\EndProcedure\n",
        ],
    );
}

#[test]
fn jmlr_gives_up_the_commands_of_algorithm2e() {
    let out = run_for(&pseudocode("+ *while* $a$ *do*\n  + go\n+ stop"), "jmlr");
    has(
        &out,
        &[
            "\\let\\While\\relax",
            "\n\\usepackage[noend]{algpseudocode}",
        ],
    );
    assert_eq!(out.tex.matches("{algpseudocode}").count(), 1);
}

#[test]
fn keywords_that_do_not_fit_stay_text() {
    // One `end` for two loops, and a step on one line.
    let out = run(&pseudocode(
        "+ *for* $k$ *do*\n  + *while* $a$ *do*\n    + go\n+ *end*\n+ *if* $a$ *then* stop",
    ));
    has(
        &out,
        &[
            "\\State \\textbf{for} $k$ \\textbf{do}\n\\State \\hspace{1.5em}\\textbf{while}",
            "\\State \\textbf{if} $a$ \\textbf{then} stop",
        ],
    );
    let out = run(&pseudocode("+ If this is so, wait.\n+ For now, go on."));
    has(
        &out,
        &["\\State If this is so, wait.\n\\State For now, go on."],
    );
}

#[test]
fn cited_line_numbers_stay() {
    let lines = "+ *input* $v$\n+ *repeat*\n  + go\n+ *until* $v = 0$";
    let out = run(&pseudocode(lines));
    has(
        &out,
        &["\\Require $v$\n\\Repeat\n  \\State go\n\\Until{$v = 0$}\n"],
    );
    let out = run(&(pseudocode(lines) + "\nSee line 3."));
    has(&out, &["\\State \\textbf{input} $v$\n\\Repeat"]);
}

#[test]
fn parts_go_by_their_letters_in_the_caption() {
    let source = "#let part(body, label: none) = [#figure(body, caption: [], numbering: \"(a)\", kind: \"sub\", supplement: none) #label]\n\
        #figure(grid(columns: 2, part(image(\"a.png\"), label: <a>), part(image(\"a.png\"), label: <b>)),\n\
        caption: [@a: load. Panel (@b): mean.]) <ab>\n\nIt is small (@b).";
    let out = run(source);
    has(
        &out,
        &[
            "\\MakeRobust\\subref",
            "\\caption{\\subref{a}: load. Panel~\\subref{b}: mean.}",
            "small (Fig.~\\ref{b})",
        ],
    );
    // Prints the letter without brackets.
    has(
        &run_for(source, "acm-sigconf"),
        &["Panel (\\subref{b}): mean."],
    );
    // Neither package works here.
    has(&run_for(source, "jmlr"), &["\\caption{\\ref{a}: load."]);
}

fn two_columns(body: &str) -> String {
    format!("#set page(columns: 2)\n{body}")
}

fn at(out: &Export, needle: &str) -> usize {
    let found = out.tex.find(needle);
    found.unwrap_or_else(|| panic!("missing {needle}\n{}", out.tex))
}

const WIDE: &str = "#figure(placement: top, scope: \"parent\", caption: [All.], table(columns: 6, ..range(24).map(str))) <t>\n\n";

#[test]
fn a_float_across_the_page_comes_a_page_early() {
    let text = "#for i in range(12) [Start #i. #lorem(150)\n\n]\n\n";
    let source = format!("= Introduction\n{text}= Results\nSee @t.\n\n{WIDE}= End\nBye.");
    let out = run(&two_columns(&source));
    let table = at(&out, "\\begin{table*}");
    assert!(table > at(&out, "Start 2."), "{}", out.tex);
    assert!(table < at(&out, "Start 9."), "{}", out.tex);
    // One column: it stays.
    let out = run_for(&source, "lncs");
    assert!(
        at(&out, "\\begin{table}") > at(&out, "Results"),
        "{}",
        out.tex
    );
}

#[test]
fn tables_keep_their_order() {
    let text = "#for i in range(6) [Start #i. #lorem(150)\n\n]\n\n";
    let small = "#figure(caption: [Few.], table(columns: 2, [a], [b]))\n\n";
    let out = run(&two_columns(&format!(
        "= Introduction\n{text}{small}{text}See @t.\n\n{WIDE}"
    )));
    assert!(at(&out, "Few.") < at(&out, "All."), "{}", out.tex);
}

#[test]
fn no_figure_above_the_title() {
    let source = two_columns(
        "= Introduction\n#lorem(60)\n#figure(image(\"a.png\"), placement: top, caption: [O.])\n#lorem(90)",
    );
    has(&run(&source), &["\\suppressfloats[t]"]);
    lacks(&run_for(&source, "prl"), &["suppressfloats"]);
    lacks(&run("= Introduction\n#lorem(60)"), &["suppressfloats"]);
}

#[test]
fn panels_stay_large_enough_to_read() {
    let source = "#set page(width: 21cm, margin: 2cm)\nWords.\n\n\
        #figure(grid(columns: 2, image(\"a.png\", width: 100%), image(\"b.png\", width: 100%)), caption: [Two.])";
    let out = run_for(source, "mnras");
    has(&out, &["\\begin{figure*}", "\\hfill"]);
    has(&run_for(source, "lncs"), &["\\hfill"]);
    let three = source.replace("columns: 2", "columns: 3").replace(
        "image(\"a.png\", width: 100%)",
        "image(\"a.png\", width: 100%), image(\"c.png\", width: 100%)",
    );
    has(&run_for(&three, "mnras"), &["\\begin{figure*}"]);
}

#[test]
fn small_pictures_fit_one_column_of_a_letter() {
    let source = two_columns(
        "#figure(placement: top, scope: \"parent\", caption: [Two.],\n\
         grid(columns: (1fr, 1fr), rect(width: 5cm, height: 2cm), rect(width: 5cm, height: 2cm)))",
    );
    has(&run_for(&source, "prl"), &["\\begin{figure}["]);
}

#[test]
fn the_name_on_a_listing_is_printed() {
    let show = "#show raw.where(block: true): it => block(stroke: 1pt, clip: true, {\n\
        grid(columns: 2, ..it.lines.map(l => (str(l.number), l.body)).flatten())\n\
        place(top + right, box(fill: aqua, stroke: 1pt, inset: 3pt, text(.8em)[Rust]))\n})\n";
    let code = "```rust\nfn a() { b(1); }\nfn b() {}\n```";
    let name = "{\\raggedleft\\footnotesize Rust\\par\\nobreak}\n";
    let figure = format!("#figure([{code}], caption: [C.])");
    for body in [code, figure.as_str()] {
        let out = run(&format!("{show}{body}"));
        assert_eq!(out.tex.matches("Rust").count(), 1, "{}", out.tex);
        has(&out, &[name, "numbers=left"]);
    }
    lacks(&run(code), &["raggedleft"]);
}

#[test]
fn pictures_without_letters_share_the_line_in_every_class() {
    let source = "#figure(grid(columns: 2, image(\"a.png\", width: 100%), \
                  image(\"a.png\", width: 100%)), caption: [Left and right.])";
    for journal in ["elsevier", "jmlr", "nature", "acm"] {
        let out = run_for(source, journal);
        has(&out, &["\\hfill"]);
        lacks(&out, &["[width=\\linewidth]", "minipage"]);
    }
}

#[test]
fn letters_of_panels_are_printed_once() {
    let grid = |a: &str, b: &str, c: &str| {
        format!(
            "#figure(grid(columns: 2, image(\"a.png\"), image(\"a.png\"), {a}, {b}), caption: [{c}]) <f>\n\nSee @f."
        )
    };
    let out = run(&grid("[*a* Growth]", "[*b* Cells]", "*a* One. *b* Two."));
    has(&out, &["\\subfloat[Growth]", "\\subfloat[Cells]"]);
    lacks(&out, &["\\thesubfigure"]);
    let out = run(&grid("[A) Growth]", "[B) Cells]", "A) One. B) Two."));
    has(
        &out,
        &[
            "\\renewcommand{\\thesubfigure}{\\Alph{subfigure}}",
            "\\subfloat[Growth]",
        ],
    );
    let russian = grid("[а) кривые]", "[б) прямые]", "а) Кривые. б) Прямые.");
    let out = run_for(&russian, "acm");
    has(
        &out,
        &[
            "\\renewcommand{\\thesubfigure}{\\ifcase\\value{subfigure}\\or а\\or б\\fi}",
            "selectfont кривые}}",
        ],
    );
    has(
        &run_for(&russian, "jmlr"),
        &["\\renewcommand{\\figurepartletter}"],
    );
    let out = run(&grid("[(i) Growth]", "[(ii) Cells]", "Two."));
    has(&out, &["{\\roman{subfigure}}", "\\subfloat[Cells]"]);
    // A name, not a letter.
    let out = run(&grid("[A. thaliana]", "[E. coli]", "Two."));
    has(&out, &["\\subfloat[A. thaliana]"]);
}

#[test]
fn a_figure_is_no_taller_than_the_page() {
    let image = "image(\"a.png\", width: 100%)";
    let source = format!("#figure(stack({image}, {image}), caption: [Two.])");
    for journal in ["elsevier", "lncs"] {
        let out = run_for(&source, journal);
        lacks(&out, &["[width=\\linewidth]"]);
        has(&out, &["\\par\\smallskip\n\\includegraphics[width=0."]);
    }
    let one = format!("#figure({image}, caption: [One.])");
    has(&run_for(&one, "lncs"), &["[width=\\linewidth]"]);
}

#[test]
fn schemes_count_through_the_paper() {
    let source = "#figure(rect(), kind: \"scheme\", supplement: [Scheme], caption: [One.])";
    // The package would take chapters for llncs.
    has(&run_for(source, "lncs"), &["within=none]{scheme}"]);
}

#[test]
fn pictures_that_nature_leaves_out_need_no_line() {
    let image = "image(\"a.png\", width: 100%)";
    let source = format!("#figure(grid(columns: 1, {image}, {image}), caption: [Two.])");
    lacks(&run_for(&source, "nature"), &["\\\\[1ex]"]);
}

#[test]
fn wide_floats_stay_out_of_the_abstract_and_near_their_neighbours() {
    let text = "#par[This is a paragraph with some words in it. ]\n\n".repeat(3);
    let long = format!(
        "{}\n\n",
        "Some words that fill the lines of a column. ".repeat(60)
    );
    let image = "image(\"a.png\", width: 90%)";
    let source = format!(
        "#set page(columns: 2)\n*Background.* {text}\n= Introduction\n\n{text}\n= Methods\n\n{long}\n= Results\n\n\
         Growth is in @one.\n\n#figure({image}, caption: [First.]) <one>\n\nMore is in @two.\n\n\
         #figure({image}, scope: \"parent\", placement: top, caption: [Second.]) <two>\n\n{long}{long}"
    );
    let tex = run(&source).tex;
    let at = |s: &str| tex.find(s).unwrap_or_else(|| panic!("no {s}\n{tex}"));
    assert!(at("caption{First") > at("Methods}"), "{tex}");
    assert!(at("caption{First") < at("caption{Second"), "{tex}");
}

#[test]
fn a_share_of_the_line_in_a_row() {
    let part =
        |c: &str| format!("figure(image(\"a.png\", width: 45%), numbering: none, caption: [{c}])");
    let source = format!(
        "#figure(stack(dir: ltr, spacing: 1em, {}, {}), caption: [Two.])",
        part("(a) Left"),
        part("(b) Right")
    );
    has(
        &run_for(&source, "elsevier"),
        &["\\subfloat[Left]{\\includegraphics[width=0.44"],
    );
}

#[test]
fn many_figures_share_pages_with_text() {
    let one = "#figure(rect[A], caption: [One.])\n\n";
    has(
        &run_for(&one.repeat(3), "elsevier"),
        &["{\\topfraction}{0.9}"],
    );
    lacks(&run_for(one, "elsevier"), &["topfraction"]);
}

#[test]
fn the_last_page_of_revtex_with_floats_is_not_balanced() {
    let sw = "\\@booleanfalse\\balancelastpage@sw";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.typ");
    let tex = |body: &str| {
        std::fs::write(&path, body).unwrap();
        let options = Options {
            journal: "prl".into(),
            ..Options::default()
        };
        export(&path, &options).unwrap().tex
    };
    assert!(tex("#figure(table(columns: 2)[a][b], caption: [T.])").contains(sw));
    assert!(!tex("Text.").contains(sw));
}

#[test]
fn a_framed_protocol_is_live() {
    let out = run("#set math.equation(numbering: \"(1)\")\n$ a = b $ <eq>\n\
         #figure(rect(stroke: .5pt, grid(columns: 3, gutter: 6pt,\n\
           [*Server* $(s, r)$], [], [*Client* $(p, x)$],\n\
           grid.cell(colspan: 3, line(length: 100%)),\n\
           $h <- H(x)$, [], $h <- H(x)$,\n\
           $y <- h^s$, $-->$, $Y <- y^2$,\n\
           [], [], [check @eq])), caption: [A protocol.])");
    has(
        &out,
        &[
            "\\toprule\n\\textbf{Server}",
            "\\midrule\n$h",
            "check \\eqref{eq} \\\\\n\\bottomrule",
        ],
    );
}

#[test]
fn a_prompt_in_a_box_keeps_its_frame() {
    let out = run(
        "#figure(box(stroke: 1pt, inset: 6pt, fill: luma(240))[*System:* You are a judge of answers. \\ *User:* Which one is better, A or B?], caption: [A prompt.])",
    );
    has(&out, &["\\fbox{\\parbox", "\\textbf{System:} You are"]);
}

#[test]
fn captions_keep_clear_of_the_table_under_them() {
    let table = "#figure(table(columns: 2)[a][b], caption: [T.])";
    has(
        &run_for(table, "elsevier"),
        &["\\setlength{\\belowcaptionskip}{6pt}"],
    );
    lacks(&run_for(table, "ieee"), &["belowcaptionskip"]);
}

#[test]
fn typing_rules_set_by_hand_stay_in_place() {
    let paper = |around: &str| {
        run_for(
            &format!(
                "#let infer(name, c, p) = box(baseline: 40%, stack(dir: ltr, spacing: 4pt, math.equation(math.frac(p, c)), align(horizon, smallcaps(name))))\n\
                 #figure({around}{{\nset align(center)\ninfer(\"Var\", $Gamma tack x$, $x in Gamma$)\nh(1em)\ninfer(\"App\", $Gamma tack e e'$, $Gamma tack e$)\nv(8pt)\ninfer(\"Abs\", $Gamma tack lambda x$, $x tack e$)\n}}), caption: [Rules.])"
            ),
            "ieee",
        )
    };
    for around in ["block(stroke: .5pt, inset: 10pt, width: 100%, ", "block("] {
        let out = paper(around);
        has(
            &out,
            &[
                "\\vdash x} \\; \\textsc{Var}$\\qquad\n",
                "\\vdash e e'} \\; \\textsc{App}$ \\\\\n",
                "\\vdash \\lambda x} \\; \\textsc{Abs}$",
            ],
        );
        assert_eq!(
            out.tex.contains("\\fbox{\\parbox"),
            around.contains("stroke"),
            "{}",
            out.tex
        );
    }
}

#[test]
fn typed_captions_become_captions() {
    let table = "#table(columns: 2)[a][b]";
    let box_ = "#rect(width: 3cm)[A]";
    let above = format!("Table 1 has it, and Figures 1 and 2 show more.\n\n*Table 1.* Results of the tests.\n\n{table}\n\n#align(center)[{box_}\n\nFig. 1: The setup.]\n\n{box_}\n\n_Figure 2. The result._\n\nMore in Table 1, in Fig. 2a and in Supplementary Figure 1.");
    let tex = run_for(&above, "ieee");
    has(
        &tex,
        &[
            "\\caption{Results of the tests.}\n\\label{tab-1}",
            "\\caption{The setup.}\n\\label{fig-1}",
            "\\caption{The result.}\n\\label{fig-2}",
            "Table~\\ref{tab-1} has it, and Figures~\\ref{fig-1} and \\ref{fig-2} show",
            "in Fig.~\\ref{fig-2}a and in Supplementary Figure 1",
        ],
    );
    // Below the table, in another language, inside a figure without a number.
    let tex = run_for(
        &format!("#set text(lang: \"de\")\nTabelle 1 zeigt es.\n\n{table}\n\n#align(center)[Tabelle 1: Ergebnisse.]\n\n#figure({}, numbering: none, supplement: none, caption: [Abb. 1: Aufbau.])", &box_[1..]),
        "elsevier",
    );
    has(
        &tex,
        &[
            "Tabelle~\\ref{tab-1} zeigt",
            "\\caption{Ergebnisse.}",
            "\\caption{Aufbau.}",
        ],
    );
    lacks(&tex, &["setlocalecaption"]);
}

#[test]
fn typed_captions_with_other_numbers_stay() {
    let tex = run_for(
        "Table 3 has it.\n\n*Table 3.* From the first paper.\n\n#table(columns: 2)[a][b]",
        "ieee",
    );
    has(
        &tex,
        &["Table 3 has it", "\\textbf{Table 3.} From the first paper."],
    );
    let tex = run_for(
        "Table 1. shows nothing, there is none.\n\nTable 2 neither.",
        "ieee",
    );
    lacks(&tex, &["\\ref", "\\caption"]);
}

#[test]
fn a_number_typed_in_a_numbered_caption_is_not_doubled() {
    let tex = run_for(
        "Figure 1 is it, as is Fig. 2 of the first paper.\n#figure(rect[A], caption: [Figure 1. The setup.])\n#figure(rect[B], caption: [Figure 1 of the last paper, redrawn.])",
        "prl",
    );
    has(
        &tex,
        &[
            "\\caption{The setup.}",
            "\\caption{Figure 1 of the last paper",
            "Figure~\\ref{fig-1} is it, as is Fig. 2 of",
        ],
    );
}

#[test]
fn a_note_typed_below_a_float_goes_with_it() {
    let table = "#figure(caption: [Results], table(columns: 2, [a], [0.1#super[\\*]]))\n";
    for note in [
        "#text(8pt)[_Notes._ Errors in brackets.]",
        "Source: Errors in brackets.",
        "#align(center)[*Note:* Errors in brackets.]",
        "#super[\\*] Errors in brackets.",
    ] {
        let out = run(&format!("= One\n{table}{note}\n\nThe text goes on."));
        let tex = &out.tex;
        let (at, end) = (tex.find("Errors in"), tex.find("\\end{table"));
        assert!(at < end && at.is_some(), "{note}: {tex}");
    }
    let out = run(&format!(
        "= One\n{table}\nNote that errors are in brackets.\n"
    ));
    assert!(out.tex.find("Note that") > out.tex.find("\\end{table"));
}

#[test]
fn letters_below_stacked_pictures_stand_in_the_middle() {
    let out = run_for(
        "#figure(stack(dir: ttb, image(\"a.png\", width: 88%), [(a)], image(\"b.png\", width: 88%), [(b)]), caption: [(a) One. (b) Two.])",
        "lncs",
    );
    has(
        &out,
        &[
            "\\centering\\footnotesize\n(a)\n",
            "\\centering\\footnotesize\n(b)\n",
        ],
    );
}

#[test]
fn code_in_a_lettered_panel_is_no_verbatim_text() {
    let out = run(
        "#figure(grid(columns: 2,\n\
         figure(```\na_b%\n```, caption: [Code], numbering: \"(a)\", kind: \"sub\", supplement: none),\n\
         figure(image(\"a.png\", width: 20pt), caption: [Dot], numbering: \"(a)\", kind: \"sub\", supplement: none)),\n\
         caption: [Both.])",
    );
    has(&out, &["\\subfloat[Code]", "\\texttt{a\\_b\\%}"]);
    lacks(&out, &["Verbatim}"]);
}

#[test]
fn an_algorithm_inside_a_figure_is_no_float() {
    let out = run(
        "#figure([Words.\n#figure(kind: \"algorithm\", supplement: [Algorithm], caption: [Sort], \
         [+ *while* $x$ *do*\n  + step\n+ *end*])], kind: image, supplement: [Figure], caption: [F.])",
    );
    has(&out, &["\\begin{algorithmic}", "\\begin{figure}", "Sort"]);
    lacks(&out, &["\\begin{algorithm}"]);
}

#[test]
fn physical_review_with_many_floats() {
    let figure = "#figure(image(\"a.png\", width: 20pt), caption: [Dot.])\nText.\n\n";
    let out = run_for(&figure.repeat(20), "prl");
    has(&out, &["floatfix"]);
    lacks(&run_for(&figure.repeat(3), "prl"), &["floatfix"]);
}

#[test]
fn roman_numbers_typed_in_the_text_lead_to_the_table() {
    let out = run_for(
        "= One\nTable I shows it, and so does Table II.\n\
         #figure(table(columns: 2)[a][b], caption: [First.], supplement: [Table], numbering: \"I\")\n\
         #figure(table(columns: 2)[a][b], caption: [Second.], supplement: [Table], numbering: \"I\")\n",
        "elsevier",
    );
    has(&out, &["\\ref{tab-1} shows", "\\ref{tab-2}"]);
    lacks(&out, &["Table I"]);
}

#[test]
fn a_formula_in_a_figure_has_no_number_when_a_rule_says_so() {
    let paper = |rule: &str| {
        run_for(
            &format!(
                "#set math.equation(numbering: \"(1)\")\n{rule}\n= One\n\
                 #figure($ a &::= b \\ c &::= d $, caption: [Syntax.], kind: image)\n\
                 Then $ x = 1 $ <x> as @x says."
            ),
            "lncs",
        )
    };
    let without = paper("#show figure.where(kind: image): set math.equation(numbering: none)");
    has(&without, &["\\begin{equation}\\label{x}"]);
    assert_eq!(
        without.tex.matches("\\begin{equation}").count(),
        1,
        "{}",
        without.tex
    );
    assert_eq!(paper("").tex.matches("\\begin{equation}").count(), 2);
}

#[test]
fn a_figure_too_tall_for_the_top_of_a_page_gets_one_of_its_own() {
    // With `[t]` alone it would wait for the end of the paper, and so would
    // all figures behind it.
    for (place, out) in [("top", "[tp]"), ("bottom", "[!bp]"), ("auto", "[tbp]")] {
        let paper = format!("= One\n#figure(image(\"a.png\"), caption: [A.], placement: {place})");
        has(&run(&paper), &[&format!("\\begin{{figure}}{out}")]);
    }
}

#[test]
fn numbers_of_lines_may_look_any_way() {
    let steps = "([*while* $a$ *do*], 0), ([*if* $b$ *then*], 1), ([stop], 2), ([*return* $m$], 0)";
    let algo = |body: &str| {
        run(&format!(
            "#let steps = ({steps})\n#let n(i) = text(7pt, fill: gray)[#(i + 1)]\n\
             #figure(kind: \"algorithm\", supplement: [Algorithm], caption: [Go.], align(left, {body}))"
        ))
    };
    let nested =
        "\\While{$a$}\n  \\If{$b$}\n    \\State stop\n  \\EndIf\n\\EndWhile\n\\State \\Return $m$";
    for body in [
        // A gray number in a column of its own, indents by padding.
        "grid(columns: (1.5em, 1fr), ..steps.enumerate().map(((i, l)) => (n(i), pad(left: l.at(1) * 1.2em, l.at(0)))).flatten())",
        // The number at the right margin.
        "grid(columns: (1fr, 1.5em), ..steps.enumerate().map(((i, l)) => (pad(left: l.at(1) * 1.2em, l.at(0)), emph[#(i + 1)])).flatten())",
        // In the line itself.
        "stack(spacing: 5pt, ..steps.enumerate().map(((i, l)) => [#n(i)#h(1em + l.at(1) * 1em)#l.at(0)]))",
        "stack(spacing: 5pt, ..steps.enumerate().map(((i, l)) => [#box(width: 1.5em, n(i))#h(l.at(1) * 1em)#l.at(0)]))",
        "stack(spacing: 5pt, ..steps.enumerate().map(((i, l)) => [#text(fill: gray, str(i + 1) + \":\") #h(l.at(1) * 1em)#l.at(0)]))",
        // With a mark and zeros.
        "grid(columns: 2, ..steps.enumerate().map(((i, l)) => (raw(\"L0\" + str(i + 1)), [#h(l.at(1) * 1em)#l.at(0)])).flatten())",
    ] {
        let out = algo(body);
        assert!(out.tex.contains(nested), "{body}\n{}", out.tex);
        assert!(out.tex.contains("\\begin{algorithmic}[1]"), "{body}\n{}", out.tex);
    }
}

#[test]
fn a_table_that_only_holds_pictures_side_by_side_is_no_table() {
    let out = run(
        "#set page(columns: 1)\n#figure(table(columns: (1fr, 1fr), stroke: none, inset: 2pt,\n\
         image(\"a.png\", width: 100%), image(\"b.png\", width: 100%), [*a*], [*b*]), kind: image,\n\
         caption: [Two maps. *a* North. *b* South.]) <maps>\n\
         #figure(table(columns: 2, stroke: none, image(\"plot.svg\"), image(\"plot.svg\", width: 3cm)), kind: image, caption: [Dots.])",
    );
    lacks(&out, &["tabular"]);
    has(
        &out,
        &["\\hfill\n\\includegraphics", "figures/a.png}}\n\\hfill"],
    );
}

#[test]
fn pictures_in_a_real_table_fit_their_columns() {
    let out = run(
        "#figure(table(columns: (1fr, 1fr, 1fr), table.header([Kind], [Before], [After]),\n\
         [Oxen], image(\"a.png\", width: 100%), image(\"b.png\", width: 100%),\n\
         [Yaks], image(\"c.png\", width: 100%), image(\"plot.svg\", width: 100%)), caption: [All.])\n\
         #figure(table(columns: 3, table.header([Kind], [Before], [After]),\n\
         [Goats], image(\"a.png\", width: 9cm), image(\"b.png\", width: 9cm)), caption: [Large.])",
    );
    has(&out, &["begin{tabular}"]);
    for part in out.tex.split("\\includegraphics[width=").skip(1) {
        let size = part.split(']').next().unwrap();
        let share = match size.strip_suffix("bp") {
            Some(pt) => pt.parse::<f64>().unwrap() / 252.0,
            // The line of a column that wraps.
            None => 0.38,
        };
        assert!(share < 0.5, "{size}\n{}", out.tex);
    }
}

#[test]
fn left_and_right_stay_left_and_right() {
    let pair = |caption: &str| {
        format!("#figure(grid(columns: 2, image(\"a.png\", width: 7.5cm), image(\"b.png\", width: 7.5cm)), caption: [{caption}]) <f>\n\n")
    };
    let long = "#lorem(400)\n\n#lorem(400)\n\n#lorem(400)\n\n#lorem(400)\n\n#lorem(400)\n\n";
    let journal = |text: String| run_for(&format!("= One\n{long}{text}{long}{long}"), "ieee");
    for text in [
        pair("Left: the error. Right: the count."),
        pair("Links der Fehler, rechts die Zahl."),
        pair("Erreur (à gauche) et nombre (à droite)."),
        format!("We see it on the left of @f.\n\n{}", pair("Two views.")),
        format!("It falls (@f, right).\n\n{}", pair("Two views.")),
    ] {
        let out = journal(text);
        has(&out, &["\\begin{figure*}", "\\hfill"]);
    }
    let out = journal(pair("What is left of the error."));
    has(&out, &["\\begin{figure*}", "\\hfill"]);
    // A paper this short may have no page for it.
    let out = run_for(&format!("= One\n#lorem(700)\n\n{}", pair("Two.")), "ieee");
    has(&out, &["\\begin{figure}", "\\\\[1ex]"]);
}

#[test]
fn notes_that_the_text_counts_keep_their_numbers() {
    let paper = |cited: &str| {
        format!(
            "#align(center)[#text(17pt)[*On Lost Oxen*]\n\n Ada Smith#footnote(numbering: \"*\")[Associate Professor of Law. I am indebted to many friends for their help.]\n\n University of Hill]\n\
             #counter(footnote).update(0)\n\n= One\nAn ox is lost.#footnote[A. Miller, _Oxen_ 12 (1990).] It is found.#footnote[B. Baker, _Yaks_ 5 (1991).]\n\n\
             It goes.#footnote[Miller, {cited}, at 14.]"
        )
    };
    let out = run_for(&paper("_supra_ note 1"), "elsevier");
    assert!(
        out.tex
            .contains("\\setcounter{footnote}{0}\\footnote{A. Miller"),
        "{}",
        out.tex
    );
    assert!(out.tex.contains("found.\\footnote{B. Baker"), "{}", out.tex);
    assert!(out.tex.contains("reversenotenum"), "{}", out.tex);
    let out = run_for(&paper("_ibid._"), "elsevier");
    let set = "\\setcounter{footnote}{0}\\footnote";
    assert!(!out.tex.contains(set), "{}", out.tex);

    // The first note of the text is not number 1.
    let out = run_for(
        "= One\n#counter(footnote).update(4)\nAn ox.#footnote[Miller.] A yak.#footnote[Baker, siehe Fn. 5.]",
        "ieee",
    );
    assert!(
        out.tex
            .contains("ox.\\setcounter{footnote}{4}\\footnote{Miller.}"),
        "{}",
        out.tex
    );
}

#[test]
fn text_set_far_in_from_the_left_is_a_quotation() {
    let said = "The calendar comes from town, nice and in colour, and I look at October and know that there will be no child here.";
    let head = "#set heading(numbering: \"1.\")\n= One\nWe asked the people who teach there and this is what one of them had to say about it.\n\n";
    for block in [
        format!("#let cite-long(body) = block(inset: (left: 4cm), above: 1.6em)[\n#set text(9.5pt)\n#set par(leading: 0.5em)\n#body\n]\n#cite-long[{said} (Head of school)]"),
        format!("#pad(left: 4cm, text(9pt)[{said}])"),
    ] {
        let out = run(&format!("{head}{block}\n\nWe go on."));
        assert!(
            out.tex.contains("\\begin{quote}") || out.tex.contains("\\begin{quotation}"),
            "{}",
            out.tex
        );
    }
}

#[test]
fn figures_side_by_side_keep_their_size() {
    let row = "#grid(columns: (1fr, 1fr), gutter: 10pt, [#figure(image(\"wide.svg\"), caption: [Hills]) <h>], [#figure(image(\"wide.svg\", width: 100%), caption: [Oxen]) <o>])";
    let wide = SVG.replace("\"80\" height=\"40\"", "\"800\" height=\"400\"");
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("wide.svg"), wide).unwrap();
    let paper = dir.path().join("paper.typ");
    let source = format!("#set page(columns: 2)\n= Hills\nWe see @h and @o.\n\n#place(bottom, scope: \"parent\", float: true)[{row}]\n\nMore.");
    std::fs::write(&paper, source).unwrap();
    let out = export(&paper, &Options::default()).unwrap();
    // Half a page each: one column.
    has(&out, &["\\caption{Hills}", "\\caption{Oxen}"]);
    lacks(&out, &["figure*", "width=0.4", "width=0.2"]);
}

#[test]
fn a_title_above_numbered_steps_is_no_step() {
    let rows = "table.hline(), table.cell(colspan: 2)[*Algorithm* Look], table.hline(), [1:], [*while* oxen *do*], [2:], [#h(1em) $n <- n + 1$], [3:], [#h(1em) look], [4:], [*return* $n$], table.hline()";
    for table in ["table", "grid"] {
        let rows = rows.replace("table.", &format!("{table}."));
        let out = run(&format!("#figure(kind: \"algorithm\", supplement: [Algorithm], caption: [Looking.], {table}(columns: (auto, 1fr), stroke: none, {rows}))"));
        has(
            &out,
            &[
                "\\caption{Looking.}",
                "\\While{oxen}\n",
                "Look\n",
                "\\Return $n$",
            ],
        );
        lacks(&out, &["tabular"]);
    }
}

#[test]
fn an_example_that_is_a_picture_is_a_float() {
    let own = |body: &str| {
        format!("= Hills\nWe see @e.\n\n#figure({body}, caption: [Three oxen, seen from the hill], kind: \"example\", supplement: [Example]) <e>\n\nMore.")
    };
    let out = run(&own("rect(width: 4cm, height: 2cm, fill: blue)"));
    has(
        &out,
        &[
            "\\caption{Three oxen, seen from the hill}",
            "\\includegraphics",
        ],
    );
    lacks(&out, &["newtheorem"]);
    let out = run(&own("[We take three oxen and count them from the hill.]"));
    has(&out, &["\\begin{example}[Three oxen"]);
}
