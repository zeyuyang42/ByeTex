//! Running text: characters, markup, links, references and citations.

use std::fs;

use byetex_export::{export, Export, Options};

const BIB: &str = r#"
@article{knuth, author = {Donald E. Knuth}, title = {Literate programming}, journal = {Comput. J.}, year = {1984}, volume = {27}, pages = {97--111}}
@book{lamport, author = {Leslie Lamport}, title = {LaTeX}, publisher = {Addison-Wesley}, year = {1994}}
"#;

fn run(journal: &str, body: &str) -> Export {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    fs::write(dir.path().join("refs.bib"), BIB).unwrap();
    fs::write(&path, body).unwrap();
    let options = Options {
        journal: journal.into(),
        ..Default::default()
    };
    export(&path, &options).unwrap()
}

/// The text of the document environment.
fn text(journal: &str, body: &str) -> String {
    let tex = run(journal, body).tex;
    let start = tex.find("\\begin{document}").unwrap();
    tex[start..].to_string()
}

#[track_caller]
fn has(tex: &str, needles: &[&str]) {
    for needle in needles {
        assert!(tex.contains(needle), "missing {needle}\n{tex}");
    }
}

#[test]
fn special_characters_are_escaped() {
    let tex = text("arxiv", "100% of A&B \\#1 \\$5 a\\_b {x} \\~ ^ \\\\ end");
    has(
        &tex,
        &["100\\% of A\\&B \\#1 \\$5 a\\_b \\{x\\}", "\\textbackslash"],
    );
}

#[test]
fn unicode_stays_readable() {
    let tex = run(
        "arxiv",
        "= A\nCafé naïve Łódź, 25 °C, 3 × 4 → ok, π and Ελλάδα.",
    )
    .tex;
    has(
        &tex,
        &[
            "Café naïve Łódź",
            "{\\fontencoding{LGR}\\selectfont Ελλάδα}",
        ],
    );
}

#[test]
fn letters_without_a_font_become_pictures() {
    let out = run("arxiv", "= A\nThe word 한글.");
    has(&out.tex, &["한글", "\\DeclareUnicodeCharacter{D55C}"]);
    assert!(out.assets.iter().any(|a| a.path == "figures/letters.pdf"));
    assert!(out.warnings.iter().any(|w| w.contains("pictures")));
}

#[test]
fn quotes_follow_the_language() {
    has(
        &text("arxiv", "She said \"no 'really' no\"."),
        &["``no `really' no''"],
    );
    let german = run("arxiv", "#set text(lang: \"de\")\nEr sagte \"nein\".").tex;
    has(&german, &["„nein“", "[ngerman,provide=*]{babel}"]);
}

#[test]
fn code_and_long_names_can_break() {
    let tex = text(
        "arxiv",
        "Use `--no-ff` and `a_very_long_function_name_here`.",
    );
    has(&tex, &["-{}-no-ff", "\\allowbreak"]);
}

#[test]
fn spaces_inside_markup_are_kept() {
    let tex = text("arxiv", "a #strong[ b ]c #emph[d].");
    has(&tex, &["a \\textbf{b} c \\emph{d}."]);
}

#[test]
fn addresses_break_and_titles_have_plain_twins() {
    let tex = text(
        "arxiv",
        "= Bounds on $x$\nSee https://example.org/a_long/path?q=1%20x&b=2#frag and #link(\"https://a.org\")[this page].",
    );
    has(
        &tex,
        &[
            "\\section*{Bounds on \\texorpdfstring{$x$}{x}}",
            "\\url{https://example.org/a_long/path?q=1\\%20x&b=2\\#frag}",
            "\\href{https://a.org}{this page}",
        ],
    );
}

const FLOATS: &str = "#set heading(numbering: \"1.\")
#set math.equation(numbering: \"(1)\")
= Intro <intro>
#figure(rect(), caption: [One]) <one>
#figure(table(columns: 2, [a], [b]), caption: [Two]) <two>
$ x = 1 $ <eq>

";

fn refs(journal: &str, body: &str) -> String {
    text(journal, &format!("{FLOATS}{body}"))
}

#[test]
fn references_use_the_house_words() {
    let tex = refs(
        "ieee",
        "In @one and @two, see @intro and @eq. @one shows it. @eq holds.",
    );
    has(
        &tex,
        &[
            "In Fig.~\\ref{one} and Table~\\ref{two}, see Section~\\ref{intro} and",
            "\\eqref{eq}. Fig.~\\ref{one} shows it. Equation~\\eqref{eq} holds.",
        ],
    );
    let tex = refs("lncs", "In @one. @one shows it, e.g. @one.");
    has(
        &tex,
        &["In Fig.~\\ref{one}. Figure~\\ref{one} shows it, e.g. Fig.~\\ref{one}"],
    );
}

#[test]
fn typed_words_are_not_doubled() {
    let tex = refs(
        "elsevier",
        "In Figure @one, Fig. @one[], Eq. @eq, Eqs. @eq and Table #ref(<two>, supplement: none).",
    );
    has(
        &tex,
        &["In Figure~\\ref{one}, Fig.~\\ref{one}, Eq.~\\eqref{eq}, Eqs.~\\eqref{eq} and Table~\\ref{two}."],
    );
}

#[test]
fn parentheses_around_equation_numbers_are_not_doubled() {
    let tex = refs(
        "ieee",
        "By (@eq[]), Eqs. (@eq[], @eq[]) and Eqs. (@eq[])--(@eq[]) (see @one[]).",
    );
    has(
        &tex,
        &["By \\eqref{eq}, Eqs. (\\ref{eq}, \\ref{eq}) and Eqs. \\eqref{eq}--\\eqref{eq} (see \\ref{one})."],
    );
}

#[test]
fn the_authors_own_supplement_stays() {
    let tex = refs("ieee", "In @one[Panel] and @two[Tables].");
    has(&tex, &["In Panel~\\ref{one} and Tables~\\ref{two}."]);
}

#[test]
fn show_rules_do_not_break_references() {
    let tex = text(
        "arxiv",
        &format!(
            "#show ref: it => {{ let el = it.element
              if el != none and el.func() == math.equation {{
                link(el.location(), numbering(el.numbering, ..counter(math.equation).at(el.location())))
              }} else if el != none and el.func() == heading {{ link(el.location(), el.body) }} else {{ text(blue, it) }} }}
            #show link: set text(blue)\n#show cite: set text(blue)\n{FLOATS}By @eq, in @intro and @one, see @knuth.\n#bibliography(\"refs.bib\")"
        ),
    );
    has(
        &tex,
        &["By \\eqref{eq}, in \\hyperref[intro]{Intro} and Figure~\\ref{one}, see~\\cite{knuth}."],
    );
}

#[test]
fn links_to_places_are_live() {
    let tex = text(
        "arxiv",
        "#link(<here>)[there]\n\nSome #[marked words]<here> and #link(<there>)[x].\n\n#[a] <there>",
    );
    has(
        &tex,
        &["\\hyperref[here]{there}", "\\label{here}", "marked words"],
    );
}

fn cites(journal: &str, body: &str) -> String {
    text(journal, &format!("{body}\n\n#bibliography(\"refs.bib\")"))
}

#[test]
fn numeric_citations() {
    let tex = cites(
        "ieee",
        "As shown @knuth @lamport and @lamport[p. 5]. #cite(<knuth>, form: \"prose\") says so in #cite(<knuth>, form: \"year\"), as #cite(<knuth>, form: \"author\") did.",
    );
    has(
        &tex,
        &[
            "As shown~\\cite{knuth,lamport} and~\\cite[p.~5]{lamport}. D. E. Knuth~\\cite{knuth} says so in 1984\\nocite{knuth}, as D. E. Knuth~\\cite{knuth}",
        ],
    );
}

#[test]
fn author_year_citations() {
    let tex = cites(
        "elsevier-harvard",
        "As shown @knuth @lamport. #cite(<knuth>, form: \"prose\") says so in #cite(<knuth>, form: \"year\"), as #cite(<knuth>, form: \"author\") did; following @lamport.",
    );
    has(
        &tex,
        &[
            "As shown \\citep{knuth,lamport}. \\citet{knuth} says so in \\citeyear{knuth}, as \\citeauthor{knuth} did; following \\citet{lamport}.",
        ],
    );
}

#[test]
fn supplements_in_a_row() {
    let tex = cites("elsevier-harvard", "Known @knuth[p. 5] @lamport[ch. 2].");
    has(
        &tex,
        &["Known \\citetext{\\citealp[p.~5]{knuth}; \\citealp[ch.~2]{lamport}}."],
    );
    let tex = cites("ieee", "Known @knuth[p. 5] @lamport.");
    has(&tex, &["Known~\\cite[p.~5]{knuth}, \\cite{lamport}."]);
}

#[test]
fn unnumbered_sections_get_numbers_only_when_needed() {
    let tex = run("prl", &format!("{FLOATS}See @intro.")).tex;
    has(&tex, &["\\setcounter{secnumdepth}{3}"]);
    let tex = run("prl", &format!("{FLOATS}See @one.")).tex;
    assert!(!tex.contains("secnumdepth"), "{tex}");
}

#[test]
fn brackets_after_a_line_break_are_text() {
    let tex = text("arxiv", "one \\ [two] \\ \\*three");
    has(&tex, &["one \\\\\n{}[two] \\\\\n{}*three"]);
}

#[test]
fn notes_can_be_referred_to() {
    let tex = text("arxiv", "First#footnote[Note.] <n> and again @n.");
    has(&tex, &["First\\footnote{\\label{n}Note.}", "\\ref{n}"]);
}

#[test]
fn labels_keep_their_names() {
    let tex = text(
        "arxiv",
        "#set heading(numbering: \"1.\")\n= A <sec:my_größe>\nIn @sec:my_größe[Part].",
    );
    has(&tex, &["\\label{sec:my_grosse}", "\\ref{sec:my_grosse}"]);
}

#[test]
fn words_in_other_scripts_have_their_language() {
    let out = run(
        "arxiv",
        "The city of Москва-Сити, the word λόγος and `Код`.",
    )
    .tex;
    has(
        &out,
        &[
            "\\usepackage[LGR,T2A,T1]{fontenc}",
            "of {\\fontencoding{T2A}\\selectfont Москва-Сити}, the",
            "word {\\fontencoding{LGR}\\selectfont λόγος} and",
            // Code has no language, so its letters find the encoding alone.
            "\\@tfor\\letter:=\\CYRD\\CYRK\\CYRO\\cyrd\\cyro\\do",
        ],
    );
    let plain = run("arxiv", "Nothing foreign, only an $alpha$ and a β.").tex;
    assert!(
        !plain.contains("babel") && !plain.contains("LGR"),
        "{plain}"
    );
}

#[test]
fn whole_papers_in_other_scripts() {
    let russian = run(
        "arxiv",
        "#set text(lang: \"ru\")\n= Введение\nТекст и word.",
    )
    .tex;
    has(
        &russian,
        &[
            "[T1,T2A]{fontenc}",
            "[russian]{babel}",
            "section*{Введение}",
        ],
    );
    assert!(!russian.contains("\\foreignlanguage"), "{russian}");
    let greek = run("arxiv", "#set text(lang: \"el\")\nΟ λόγος.").tex;
    has(
        &greek,
        &[
            "[LGR,T1]{fontenc}",
            "[greek]{babel}",
            "\\latintext",
            "Ο λόγος.",
        ],
    );
}

#[test]
fn chinese_and_japanese_words_use_the_font_that_has_them() {
    has(
        &run("arxiv", "The city of 北京.").tex,
        &["{CJKutf8}", "of \\begin{CJK}{UTF8}{gbsn}北京\\end{CJK}."],
    );
    has(&run("arxiv", "In 臺灣 and 香港.").tex, &["{UTF8}{bsmi}"]);
    has(&run("arxiv", "The word 日本語の.").tex, &["{UTF8}{min}"]);
}

#[test]
fn class_words_follow_the_language() {
    let paper = "#set page(numbering: \"1\")\n#set text(lang: \"fr\")\n\
        #align(center)[#text(17pt)[*Un titre assez long*]\n\nAnne Dupont]\n\n\
        *Résumé.* Un texte court.\n\n*Mots clés:* analyse, mesure\n\n= Un\nTexte.\n";
    has(
        &run("ieee", paper).tex,
        &[
            "\\def\\IEEEkeywordsname{Mots clés}",
            "\\title{Un titre assez long}",
        ],
    );
    has(
        &run("lncs", paper).tex,
        &["\\addto\\extrasfrench{\\switcht@francais}"],
    );
    has(&run("elsevier", paper).tex, &["\\keywordtitle{Mots clés~}"]);
}

#[test]
fn deep_headings_have_a_number_when_the_text_refers_to_one() {
    let paper = "#set heading(numbering: \"1.1\")\n= Z\nOne.\n= A\n== B\n=== C <c>\nSee @c.\n";
    has(&run("lncs", paper).tex, &["\\setcounter{secnumdepth}{3}"]);
    assert!(!run("elsevier", paper).tex.contains("secnumdepth"));
}

#[test]
fn words_after_an_apostrophe_count_as_typed() {
    let body = "#set text(lang: \"fr\")\n#set math.equation(numbering: \"(1)\")\n$ x $ <e>\nPar l'équation @e, on a.\n\n@e montre.";
    let tex = text("arxiv", body);
    has(
        &tex,
        &["quation~\\eqref{e}, on", "Équation~\\eqref{e} montre"],
    );
    assert!(!tex.contains("quation Équation"), "{tex}");
}

#[test]
fn french_marks_stay_with_their_word() {
    let tex = text(
        "arxiv",
        "#set text(lang: \"fr\")\nIl dit « oui » ; et $x$ : non !",
    );
    has(&tex, &["Il dit «~oui~»~; et $x$~: non~!"]);
}

#[test]
fn an_equation_number_has_one_pair_of_parentheses() {
    let body = "As the model (@eq) says (@eq, @two), see (by @eq).";
    has(
        &refs("ieee", body),
        &["model \\eqref{eq} says (Equation~\\eqref{eq}, Table~\\ref{two}), see (by \\eqref{eq})."],
    );
    has(&refs("elsevier", body), &["model (Eq.~\\eqref{eq}) says"]);
}

#[test]
fn author_year_styles_need_no_reference_word() {
    let body = "See Ref. @knuth for this, and Ref. @knuth.\n#bibliography(\"refs.bib\")";
    let tex = text("jmlr", body);
    has(&tex, &["See \\citet{knuth} for this, and \\citet{knuth}."]);
    has(&text("prl", body), &["See Ref.~\\cite{knuth} for"]);
}

#[test]
fn colours_have_names() {
    let body =
        "#text(fill: rgb(\"#1a7f37\"))[a] #text(fill: rgb(\"#1a7f37\"))[b] #text(fill: red)[c]";
    let tex = text("ieee", body);
    has(
        &tex,
        &[
            "\\textcolor{textgreen}{a} \\textcolor{textgreen}{b}",
            "\\textcolor{textred}{c}",
        ],
    );
    let whole = run("ieee", body).tex;
    assert_eq!(
        whole
            .matches("\\definecolor{textgreen}{HTML}{1A7F37}")
            .count(),
        1
    );
}

#[test]
fn acknowledgements_in_the_class_environment() {
    let body = "= One\nText.\n#heading(numbering: none)[Acknowledgements]\nThanks to all.\n\nAnd more.\n= Two\nEnd.";
    let tex = text("acm-sigconf", body);
    has(
        &tex,
        &["\\begin{acks}\nThanks to all.\n\nAnd more.\n\\end{acks}\n\n\\section*{Two}"],
    );
    has(
        &run("acm-sigconf", body).tex,
        &["\\renewcommand{\\acksname}{Acknowledgements}"],
    );
    has(&text("ieee", body), &["\\section*{Acknowledgements}"]);
}

#[test]
fn words_from_right_to_left_are_drawn_whole() {
    let export = run(
        "ieee",
        "The word שלום, and שלום עולם here, see @knuth.\n#bibliography(\"refs.bib\")",
    );
    let tex = &export.tex;
    let word = tex.split("The word \\rtlword{").nth(1).unwrap();
    assert!(word.contains("{שלום}, and \\rtltext{\\rtlword{"), "{tex}");
    has(tex, &["{עולם}} here", "\\TeXXeTstate=1"]);
    // No letter on its own is needed.
    assert!(!tex.contains("\\DeclareUnicodeCharacter{05"), "{tex}");
    assert!(export
        .assets
        .iter()
        .any(|a| a.path == "figures/letters.pdf"));
    assert!(export.warnings.iter().any(|w| w.contains("XeLaTeX")));
}

#[test]
fn numbered_claims_keep_their_number_in_lncs() {
    let body =
        "#let t(n, body) = block[*Claim #n.* #emph(body)]\n#t(1)[A is small.]\n#t(2)[B is not.]";
    let tex = run("lncs", body).tex;
    has(
        &tex,
        &[
            "\\spnewtheorem{claimenv}{Claim}",
            "\\begin{claimenv}\nA is small.",
        ],
    );
}

#[test]
fn no_joint_numbers_where_lncs_counts_lemmas_alone() {
    let body = "#let t(k, n, body) = block[*#k #n.* #emph(body)]\n\
                #t([Lemma], 1)[A is small.]\n#t([Claim], 2)[B is not.]";
    let tex = run("lncs", body).tex;
    has(&tex, &["\\begin{lemma}", "\\begin{claimenv}"]);
    assert!(!tex.contains("\\setcounter"), "{tex}");
}

#[test]
fn lncs_proofs_say_their_word_once() {
    let body = "#let p(name, body) = block[_#name._ #body #h(1fr) $square$]\n\
                #p([Proof (sketch)])[Clear.]\n#p([Proof of Theorem 1])[Clear too.]";
    has(
        &text("lncs", body),
        &[
            "\\begin{proofof}{Proof (sketch)}",
            "\\begin{proofof}{Proof of Theorem",
        ],
    );
}

#[test]
fn captions_use_the_word_of_the_text() {
    let body = "#set text(lang: \"es\")\nVéase @t.\n#figure(table([a]), caption: [Uno.]) <t>\n#figure(rect(), caption: [Dos.])";
    let tex = run("elsevier", body).tex;
    has(
        &tex,
        &[
            "Tabla~\\ref{t}",
            "\\setlocalecaption{spanish}{table}{Tabla}",
        ],
    );
    assert!(!tex.contains("{spanish}{figure}"), "{tex}");
}

#[test]
fn a_line_over_text_stays() {
    let out = run("ieee", "The mean #overline[AB] of both.");
    has(&out.tex, &["$\\overline{\\mbox{AB}}$"]);
}

#[test]
fn apa_in_spanish_has_what_its_bibliography_words_need() {
    let tex = run("apa", "#set text(lang: \"es\")\nHola.").tex;
    has(
        &tex,
        &["\\providecommand{\\sptext}[1]{\\textsuperscript{#1}}"],
    );
}

#[test]
fn titles_and_headings_leave_colours_to_the_class() {
    let body = "#align(center, text(20pt, weight: \"bold\", fill: navy)[A Title: The Rest])\n\
                *Abstract.* Short.\n#show heading: set text(fill: navy)\n= Start #text(fill: red)[here]\nText.";
    let tex = run("ams", body).tex;
    has(&tex, &["{A Title: The Rest}", "\\section*{Start here}"]);
}

const PLAIN_FLOATS: &str = "#set heading(numbering: \"1\")\n= Intro <s>\n\
     #figure(rect[a], caption: [F.]) <f>\n#figure(table[a], caption: [T.]) <t>\n";

#[test]
fn a_word_of_the_sentence_before_is_not_the_references() {
    let tex = text(
        "elsevier",
        &format!(
            "{PLAIN_FLOATS}See the figure. @f shows. Is it a table? @t is, in Fig. @f, in the \
             following table @t.\n\nThis is about a figure\n\n@f shows."
        ),
    );
    has(
        &tex,
        &[
            "See the figure. Fig.~\\ref{f} shows. Is it a table? Table~\\ref{t} is, in \
             Fig.~\\ref{f}, in the following table~\\ref{t}.",
            "Fig.~\\ref{f} shows.\n",
        ],
    );
}

#[test]
fn glossary_entries_are_text() {
    // The way packages carry their labels.
    let entry = |key: &str, text: &str| {
        format!(
            "#figure(kind: \"glossary_entry\", supplement: \"\", numbering: none, \
             par(hanging-indent: 1em)[{text}])#label(\"{key}\")\n"
        )
    };
    let tex = text(
        "ieee",
        &format!(
            "#show figure.where(kind: \"glossary_entry\"): it => it.body\n= Intro\n\
             A #link(<dag>)[DAG].\n= Abbreviations\n{}{}#figure(kind: \"glossary_entry\", \
             supplement: \"\", numbering: none, caption: [*GPU* -- a chip])[]\n\nEnd.",
            entry("dag", "*DAG* -- a graph"),
            entry("cpu", "*CPU* -- a unit"),
        ),
    );
    has(
        &tex,
        &[
            "\\hyperref[dag]{DAG}",
            "\\label{dag}\\textbf{DAG} -- a graph\n\n\\textbf{CPU} -- a unit\n\n\\textbf{GPU} -- a chip\n",
        ],
    );
    assert!(!tex.contains("\\centering"), "{tex}");
}

#[test]
fn an_appendix_numbered_by_a_function() {
    for word in ["APPENDIX ", "Appendix ", "Anhang ", ""] {
        let source = format!(
                "#set heading(numbering: \"1.1\")\n= Intro\nSee @a, @b and @c.\n\
                 #counter(heading).update(0)\n\
                 #set heading(numbering: (..n) => {{ let v = n.pos(); \
                 if v.len() == 1 {{ \"{word}\" + numbering(\"A.\", ..v) }} else {{ numbering(\"A.1\", ..v) }} }})\n\
                 = Proof <a>\n== Part <b>\n= Second <c>\n"
        );
        let tex = text("elsevier", &source);
        has(&tex, &["\\appendix\n\n\\section{Proof}"]);
        assert_eq!(tex.matches("\\appendix").count(), 1, "{tex}");
        has(&tex, &["See \\ref{a}, \\ref{b} and \\ref{c}."]);
        let tex = text("lncs", &source);
        let first = match word {
            "" => "Sect.",
            "Anhang " => "Anhang",
            _ => "Appendix",
        };
        has(
            &tex,
            &[&format!("See {first}~\\ref{{a}}, Sect.~\\ref{{b}} and")],
        );
    }
}

#[test]
fn a_heading_shown_without_its_number() {
    let tex = text(
        "elsevier",
        "#set heading(numbering: \"1.\")\n\
         #show heading: it => if it.body == [Acknowledgment] { align(center, smallcaps(it.body)) } else { align(center, it) }\n\
         #show heading.where(level: 3): it => [#counter(heading).display() #it.body]\n\
         = Intro\n= Results\n=== Deep\n= Acknowledgment\nThanks.",
    );
    has(
        &tex,
        &[
            "\\section{Intro}",
            "\\section{Results}",
            "\\section*{Acknowledgment}",
            "section{Deep}",
        ],
    );
}

#[test]
fn page_numbers_are_live() {
    let tex = text(
        "arxiv",
        &format!(
            "{PLAIN_FLOATS}See page #context counter(page).at(<t>).first(), \
             #context locate(<f>).page() and #context calc.pow(2, 3)."
        ),
    );
    has(&tex, &["See page \\pageref{t}, \\pageref{f} and 8."]);
}

#[test]
fn highlights_and_typewriter_text() {
    let out = run(
        "ieee",
        "Some #highlight(fill: rgb(\"#aaffaa\"))[marked words] and \
         #text(font: \"DejaVu Sans Mono\")[HOLD_ON] here.\n\n\
         #text(font: \"DejaVu Sans Mono\")[A paragraph all in one font.]\n\n\
         #highlight[A long passage that is marked from its first word to its very last word, as reviewers do]",
    );
    has(
        &out.tex,
        &[
            "\\highlight{AAFFAA}{marked words}",
            "\\texttt{HOLD\\_ON}",
            "\nA paragraph all in one font.",
            "\\definecolor{marker}{HTML}{FFFE69}\n\\sethlcolor{marker}",
            "\n\\hl{A long passage",
        ],
    );
    assert!(!out.warnings.iter().any(|w| w.contains("Highlighting")));
}

#[test]
fn long_highlights_break_over_lines() {
    let out = run(
        "ieee",
        "#highlight[A long passage that is marked from its first word to its very last: 5% of it, é too.]\n\n\
         #highlight(fill: aqua)[Another long passage that is marked from its first word to its very last word.]\n\n\
         #highlight[A long passage with $x + y$ in it that is marked from its first word to its very last word.]",
    );
    has(
        &out.tex,
        &[
            "\\IfFileExists{soulutf8.sty}{\\usepackage{soulutf8}}{}",
            "\\hl{A long passage that is marked from its first word to its very last: 5\\% of it, é too.}",
            "{\\sethlcolor{marker7FDBFF}\\hl{Another long",
            "\nA long passage with $x + y$ in it",
        ],
    );
    assert_eq!(out.tex.matches("providecommand{\\hl}").count(), 1);
    assert!(out.warnings.iter().any(|w| w.contains("Highlighting")));
}

#[test]
fn hyphens_without_a_break_let_words_be_divided() {
    let out = run("ieee", "The drop\u{2011}out rate.");
    has(
        &out.tex,
        &[
            "drop\u{2011}out",
            "\\DeclareUnicodeCharacter{2011}{\\nobreak",
        ],
    );
}

#[test]
fn very_long_words_can_break() {
    let tex = text(
        "ieee",
        "Cells of glass/ITO/SnO/perovskite/Au, and/or a cluster\u{2011}randomised trial, non\u{2011}zero.",
    );
    has(
        &tex,
        &[
            "glass/\\allowbreak ITO/\\allowbreak SnO/\\allowbreak perovskite/\\allowbreak Au, and/or",
            "cluster\u{2011}\\nobreak\\hspace{0pt}randomised trial, non\u{2011}zero",
        ],
    );
    let tex = text(
        "ieee",
        "The 2-phenylcyclopropanecarboxylic acid, a well-known one--this. A stack Ta(5)/Ru(0.8)/MgO(1.1)/W(2), as on example.org/a/b/c/d/e/f.",
    );
    has(
        &tex,
        &[
            "2-\\hspace{0pt}phenylcyclopropanecarboxylic acid, a well-known one--this",
            "Ta(5)/\\allowbreak Ru(0.8)/\\allowbreak MgO(1.1)/",
            "example.org/a/b/c",
        ],
    );
}

#[test]
fn mnras_keeps_notes_out_of_the_running_head() {
    let source = "#align(center)[#text(17pt)[*A Short Title*#footnote[Supported by grant 7.]]\n\nAnn Bee]\n\n*Abstract.* We show it.\n\n= One\nText.";
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    std::fs::write(&paper, source).unwrap();
    let options = Options {
        journal: "mnras".into(),
        ..Options::default()
    };
    let tex = export(&paper, &options).unwrap().tex;
    has(&tex, &["\\title[A Short Title]{A Short Title"]);
}

#[test]
fn one_line_for_looser_lines_and_colours_in_quantum() {
    let tex = run(
        "quantum",
        "#text(red.darken(20%))[a] Then $alpha + beta (x_1 + x_2 + x_3 + x_4 + x_5 + x_6 + x_7 + x_8 + x_9)$ holds.",
    )
    .tex;
    assert_eq!(tex.matches("\\emergencystretch").count(), 1, "{tex}");
    has(&tex, &["\\usepackage{xcolor}"]);
}

#[test]
fn numbers_in_indices_are_maths() {
    let source = "Cs#sub[0.05]PbI#sub[3] at 18 µm#super[−2], 5 cm², SO#sub[4]#super[2−], \
         Ca#super[2+], $delta$#super[2], 10#super[3]. A note#super[1] and *PbI#sub[2]*.\n\n\
         #figure(caption: [On PbI#sub[2], m#super[−1].], table(columns: 1, [m#super[2]]))\n\n\
         = On PbI#sub[2]\n\nText.";
    let out = run("elsevier", source);
    has(
        &out.tex,
        &[
            "Cs$_{0.05}$PbI$_3$ at 18~µm$^{-2}$, 5~cm$^2$, SO$_4{}^{2-}$",
            "Ca$^{2+}$, $\\delta^2$, 10$^3$. A note\\textsuperscript{1}",
            "\\textbf{PbI\\textsubscript{2}}",
            "\\caption{On PbI\\textsubscript{2}, m$^{-1}$.}",
            "\nm$^2$",
            "\\section*{On PbI\\textsubscript{2}}",
        ],
    );
    // The text font has other digits than the formulas.
    let out = run("ieee", source);
    has(&out.tex, &["PbI\\textsubscript{3}", "µm$^{-2}$"]);
}

const PAGE: &str = "#align(center)[#text(17pt)[*A Title of Some Length*] \\ Ann Lee \\ Example University, Canada]\n";

#[test]
fn acm_reads_the_conference_from_the_page() {
    let source = format!(
        "{PAGE}= Abstract\nWe cache.\n\n\
         [∗Corresponding author.]\n\nPermission to make digital or hard copies of this work is granted. \\ \
         _SSMS '25, October 6–8, 2025, Trondheim, Norway_ \\ #link(\"https://doi.org/10.5555/1.2\")\n\
         = Introduction\nText."
    );
    let tex = run("acm-sigconf", &source).tex;
    has(
        &tex,
        &[
            "\\acmConference[SSMS '25]",
            "{October 6--8, 2025}{Trondheim, Norway}",
            "\\acmDOI{10.5555/1.2}",
            "We cache.",
        ],
    );
    assert!(!tex.contains("Permission"), "{tex}");
    assert_eq!(tex.matches("Trondheim").count(), 1, "{tex}");
}

#[test]
fn acm_figures_have_descriptions_and_teasers_their_place() {
    let source = format!(
        "#set page(columns: 2)\n#place(top, scope: \"parent\", float: true)[{PAGE}\
         #figure(rect(width: 100%, height: 1cm), caption: [The three layouts. They differ.], kind: image) <teaser>]\n\
         *Abstract.* Phones have outgrown thumbs.\n= Introduction\nSee @teaser.\n\
         #figure(rect(), kind: image)"
    );
    let tex = run("acm-sigconf", &source).tex;
    has(
        &tex,
        &[
            "\\Description{The three layouts.} % TODO",
            "\\label{teaser}\n\\end{teaserfigure}\n\\maketitle",
            "\\Description{} % TODO",
        ],
    );
}

#[test]
fn ieee_has_appendices_before_acknowledgment_and_references() {
    let source = "#set heading(numbering: \"1.\")\n= Introduction\nText.\n#heading(numbering: none)[Acknowledgment]\nThanks.\n\
                  #bibliography(bytes(\"@book{a, title={T}, author={A B}, year=2000}\"), full: true)\n\
                  #counter(heading).update(0)\n#set heading(numbering: \"A.1\", supplement: [Appendix])\n= Proof\nLong.";
    let tex = run("ieee-conference", source).tex;
    let at = |what: &str| {
        tex.find(what)
            .unwrap_or_else(|| panic!("no {what} in {tex}"))
    };
    assert!(at("\\appendices") < at("{Acknowledgment}"), "{tex}");
    assert!(at("{Acknowledgment}") < at("\\bibliography{"), "{tex}");
    let tex = run("lncs", source).tex;
    assert!(
        tex.find("\\bibliography{") < tex.find("\\appendix"),
        "{tex}"
    );
}

#[test]
fn appendices_of_a_paper_without_section_numbers() {
    let source = "= Introduction\nText.\n#set heading(numbering: \"A.1\", supplement: [Appendix])\n= Proof\nLong.";
    has(&run("ams", source).tex, &["\\appendix\n\n\\section{Proof}"]);
}

#[test]
fn elsevier_numbers_appendix_equations_itself() {
    let source = "#set heading(numbering: \"1.\")\n#set math.equation(numbering: \"(1)\")\n= Introduction\nText.\n\
                  #counter(heading).update(0)\n#set heading(numbering: \"A.1\", supplement: [Appendix])\n\
                  #counter(math.equation).update(0)\n#set math.equation(numbering: n => \"(A.\" + str(n) + \")\")\n\
                  = Proof\n$ a = b $";
    assert!(!run("elsevier", source).tex.contains("numberwithin"));
    assert!(run("ams", source).tex.contains("numberwithin"));
}

#[test]
fn a_few_greek_words_leave_the_class_alone() {
    let tex = run("prb", "We thank Ελένη Παππά.").tex;
    has(&tex, &["{\\fontencoding{LGR}\\selectfont Ελένη Παππά}"]);
    assert!(!tex.contains("{babel}"), "{tex}");
    let tex = run("elsevier-cas", "We thank Ελένη Παππά.").tex;
    has(&tex, &["\\usepackage[LGR,T1]{fontenc}"]);
    let long = "Много слов. ".repeat(20);
    has(
        &run("prb", &long).tex,
        &["{babel}", "\\def\\captionsenglish{}"],
    );
}

#[test]
fn chinese_words_stand_in_an_environment() {
    has(
        &run("ams", "Paid by *北見の* and others.").tex,
        &["\\textbf{\\begin{CJK}{UTF8}{min}北見の\\end{CJK}} and"],
    );
    let tex = run("ams", "= On 北見の\nText.").tex;
    has(
        &tex,
        &[
            "\\begin{document}\n\n\\CJK{UTF8}{min}",
            "{enddocument/afterlastpage}{\\endCJK}",
        ],
    );
}

#[test]
fn mnras_keeps_its_captions_and_capitals() {
    let tex = run(
        "mnras",
        "= Method\nBy Adétò.\n#figure(rect(), caption: [One.])",
    )
    .tex;
    assert!(
        !tex.contains("\\makeatletter") && !tex.contains("textcase"),
        "{tex}"
    );
}

/// Marks that no letter of the font carries are set as maths, or reported.
#[test]
fn loose_marks_are_kept() {
    let tex = text("arxiv", "= A\nThe mean ψ̄, the vector v⃗ and 𝑥̄ here.");
    has(
        &tex,
        &["$\\bar{\\psi}$", "$\\vec{\\mathrm{v}}$", "$\\bar{x}$"],
    );
    let out = run("arxiv", "= A\nA letter with a rare mark: x᷄.");
    assert!(out.warnings.iter().any(|w| w.contains("missing")));
}

/// The CJK package would look for an emoji in its own fonts, and fail.
#[test]
fn emoji_beside_chinese() {
    let tex = run("arxiv", "= A\n中文 and 😀 here.").tex;
    has(&tex, &["\\def\\CJK@XXXX#1#2#3#4"]);
    let tex = run("arxiv", "= A\n中文 alone.").tex;
    assert!(!tex.contains("CJK@XXXX"));
}

/// Signs that only the maths font has, and Greek ones that no text font has.
#[test]
fn rare_signs_in_text_are_drawn() {
    let out = run("arxiv", "= A\nHere ⨝ and ⤈ stand, also ϴ and ϶.");
    assert!(out.tex.contains("$\\Theta$"), "{}", out.tex);
    assert!(out.tex.contains("$\\backepsilon$"), "{}", out.tex);
    // A Coptic letter is not in the Greek fonts.
    let coptic = run("arxiv", "= A\nThe letter Ϣ here.").tex;
    has(
        &coptic,
        &[
            "The letter Ϣ here",
            "\\DeclareUnicodeCharacter{03E2}{\\glyph",
        ],
    );
    assert!(
        !out.warnings.iter().any(|w| w.contains("No font")),
        "{:?}",
        out.warnings
    );
}

#[test]
fn a_section_sign_stays_with_its_number() {
    let body = "#set heading(numbering: \"1.1\")\n\
        #show ref: it => link(it.element.location())[§#numbering(it.element.numbering, ..counter(heading).at(it.element.location()))]\n\
        = One <a>\nSee @a and @b.\n\
        #counter(heading).update(0)\n#set heading(numbering: \"A.1\")\n= More <b>\nText.";
    let tex = text("elsevier", body);
    has(&tex, &["See Section~\\ref{a} and \\ref{b}."]);
    let tex = text("prl", body);
    has(&tex, &["§\\ref{b}"]);
    assert!(!tex.contains("hyperref["), "{tex}");
}

#[test]
fn the_title_of_the_reference_list_stays() {
    let list = |lang: &str, title: &str| {
        format!("#set text(lang: \"{lang}\")\nAs @knuth.\n#bibliography(\"refs.bib\", title: [{title}])")
    };
    let own = list("en", "References for Chapter 3");
    for journal in ["ieee", "elsevier", "rmp", "oup"] {
        has(
            &run(journal, &own).tex,
            &["\\def\\refname{References for Chapter 3}"],
        );
    }
    let ru = list("ru", "Источники");
    has(&run("ieee", &ru).tex, &["\\def\\refname{Источники}"]);
    // Where the journal prints a rule and no word, a title that says which
    // works these are stays as a heading.
    for title in ["References for Chapter 3", "Secondary Works Cited"] {
        has(
            &run("prl", &list("en", title)).tex,
            &[&format!("\\section*{{{title}}}\n\\bibliography{{")],
        );
    }
    // These say what the class says.
    for (journal, body) in [
        ("prl", list("en", "Works Cited")),
        ("prl", list("fr", "Références")),
        ("ieee", list("en", "Bibliography")),
        ("ieee", list("ru", "Список литературы")),
    ] {
        let tex = run(journal, &body).tex;
        assert!(!tex.contains("\\refname"), "{tex}");
        assert!(!tex.contains("\\section*{"), "{tex}");
    }
}

#[test]
fn section_signs_stay_where_the_look_is_the_authors() {
    let body = "#set heading(numbering: \"§ 1\")\n= One <one>\nSee @one[].";
    has(&run("arxiv", body).tex, &["#1{§\\,", "See §\\ref{one}"]);
    let tex = run("ieee", body).tex;
    has(&tex, &["See §\\ref{one}"]);
    assert!(!tex.contains("seccntformat"), "{tex}");
}

#[test]
fn a_number_that_a_rule_links_is_live() {
    let body = "#set heading(numbering: \"1\")\n\
                #show ref: it => link(it.element.location())[§#context counter(heading).at(it.element.location()).first()]\n\
                = One <one>\nSee @one.";
    let tex = run("prl", body).tex;
    has(&tex, &["~\\ref{one}", "{secnumdepth}"]);
}

const STATEMENTS: &str = "#let t(k, n, body) = block[*#k #n.* #emph(body)]\n";

#[test]
fn acm_keeps_a_counter_named_theorem() {
    let body = format!(
        "{STATEMENTS}#t([Corollary], 1)[A.]\n#t([Assumption], 2)[B.]\n#t([Theorem], 3)[C.]"
    );
    let tex = run("acm-sigconf", &body).tex;
    has(
        &tex,
        &[
            "\\newtheorem{theorem}{Theorem}",
            "\\newtheorem{corollary}[theorem]",
        ],
    );
    assert!(
        tex.find("{theorem}{Theorem}") < tex.find("[theorem]"),
        "{tex}"
    );
}

#[test]
fn lncs_theorems_take_the_papers_words() {
    let body =
        format!("#set text(lang: \"de\")\n{STATEMENTS}#t([Satz], 1)[A.]\n#t([Hilfssatz], 2)[B.]");
    has(
        &run("lncs", &body).tex,
        &["\\def\\theoremname{Satz}", "\\def\\lemmaname{Hilfssatz}"],
    );
}

#[test]
fn a_sketch_of_proof_is_named_so_in_lncs() {
    let body = "#block[_Sketch of proof._ Clear. #h(1fr) $square$]";
    let tex = run("lncs", body).tex;
    has(&tex, &["\\begin{proofof}{Sketch of proof}"]);
}

#[test]
fn aastex_tables_have_no_stray_space_and_keep_their_notes() {
    let tex = run(
        "aas",
        "#table(columns: 2, [A#footnote[Here.]], [B], [1], [2])",
    )
    .tex;
    has(
        &tex,
        &[
            "\\pretocmd\\@array@array@new",
            "\\let\\old@foot@note@mark\\footnotemark",
        ],
    );
    assert!(!run("aas", "No table.").tex.contains("@array@"));
}

#[test]
fn acm_columns_are_evened_out_in_the_first_go() {
    let body = "Text.\n#figure(rect(), caption: [One.])";
    let tex = run("acm-sigconf", body).tex;
    has(&tex, &["\\ifx\\@deferlist\\@empty\\plainbalance\\fi"]);
    assert!(!tex.contains("pbalance"), "{tex}");
    assert!(!run("acm-sigconf", "Text.").tex.contains("balance"));
    assert!(!run("acm", body).tex.contains("balance"));
}

#[test]
fn lines_with_long_compounds_may_stretch() {
    let tex = run("ieee", "A dispersion-threshold rule.").tex;
    has(&tex, &["\\setlength{\\emergencystretch}{3em}"]);
    assert!(!run("ieee", "A well-known rule, 1--2.")
        .tex
        .contains("emergencystretch"));
}

#[test]
fn vietnamese_letters_are_letters() {
    let export = run(
        "ieee",
        "#set text(lang: \"vi\")\n*Tóm tắt.* Mô tả nước.\n\n= Phương pháp\nThủy văn.",
    );
    has(
        &export.tex,
        &[
            "\\DeclareFontEncoding{T5}",
            "\\vnletter}[1]{{\\let\\MT@setupfont\\relax",
            "\\DeclareUnicodeCharacter{01B0}{\\vnletter{",
            // For headings in capitals.
            "\\DeclareUnicodeCharacter{01AF}",
            "\\def\\figurename{Hình}",
        ],
    );
    assert!(export.warnings.iter().all(|w| !w.contains("pictures")));
}

#[test]
fn classes_with_a_babel_of_their_own_change_language() {
    let body = "#set text(lang: \"ru\")\n= Введение\nТекст.\n#set heading(numbering: \"A\", supplement: [Приложение])\n";
    let tex = run("worlddev", body).tex;
    has(
        &tex,
        &[
            "\\babelprovide[import,main]{russian}",
            "\\csname captionsrussian\\endcsname",
        ],
    );
    assert!(!tex.contains("{babel}"), "{tex}");
    assert!(!run("worlddev", "Text.").tex.contains("babelprovide"));
}

#[test]
fn the_word_between_two_authors_is_in_the_language() {
    let body = "#set document(title: \"T\", author: (\"Ana Ruiz\", \"Eva Gil\"))\n#set text(lang: \"es\")\n= Uno\nTexto.\n";
    has(&run("ams", body).tex, &["\\def\\@@and{y}"]);
    has(
        &run("annals", body).tex,
        &["\\def\\@aom@and{y}", "\\def\\@aom@by{Por}"],
    );
    has(&run("jacs", body).tex, &["{\\acs@author@list@and}{and}{y}"]);
    has(&run("smf", body).tex, &["\\selectlanguage{spanish}"]);
    assert!(!run("ams", "Text.").tex.contains("@@and"));
}

#[test]
fn oup_divides_words() {
    assert!(run("oup", "Text.").tex.contains("\\language=0"));
}

#[test]
fn accents_and_chinese_in_jmlr_names() {
    let body = "#align(center)[#text(20pt)[*A title*]\n\nLin Yu (林宇) \\\n Pat Ó Conaill]\n= One\nText.\n";
    let tex = run("jmlr", body).tex;
    has(&tex, &["Pat {{Ó}} Conaill", "\\CJK{UTF8}{gbsn}"]);
}

#[test]
fn headings_that_a_rule_counts() {
    let tex = text(
        "elsevier",
        "#let sec = counter(\"sec\")\n\
         #show heading.where(level: 1): it => { sec.step(); block[§#context sec.display() #h(.5em) #smallcaps(it.body)] }\n\
         = First\nText.\n= Second\nEnd.",
    );
    has(&tex, &["\\section{First}", "\\section{Second}"]);
}

#[test]
fn a_number_printed_twice_is_not_counted() {
    let tex = text(
        "elsevier",
        "#set heading(numbering: \"1.\")\n\
         #show heading: it => block[#counter(heading).display() #it.body]\n\
         = Intro\n= Results\n#heading(numbering: none)[Thanks]\nEnd.",
    );
    has(
        &tex,
        &[
            "\\section{Intro}",
            "\\section{Results}",
            "\\section*{Thanks}",
        ],
    );
}

#[test]
fn a_year_far_from_its_work_has_a_number() {
    let tex = cites(
        "ieee",
        "Knuth wrote in #cite(<knuth>, form: \"year\") about programs that people read, and it stayed so @knuth.",
    );
    has(&tex, &["1984~\\cite{knuth}", "so~\\cite{knuth}"]);
}

#[test]
fn a_picture_made_of_placed_things_is_one_picture() {
    let tex = text(
        "arxiv",
        "$ #box(width: 4cm, height: 2cm, { place(dx: 1cm)[$A$]; place(line(length: 2cm)); place(dx: 3cm)[$B$] }) $",
    );
    assert_eq!(tex.matches("\\includegraphics").count(), 1, "{tex}");
    assert!(!tex.contains("A"), "{tex}");
}

#[test]
fn numbers_typed_in_headings_are_real() {
    let tex = text(
        "ieee",
        "= 1. Introduction\nSee Section 2.1, Sections 2 and 3, and Appendix A. Section 2 of @knuth is old; so is @knuth, Section 3.\n\
         = 2. Methods\n== 2.1 Data\nA.\n= 3. Results\nIn Section 2, 30 samples.\n= Appendix A: Proofs\nB.\n= Funding\nNone.\n#bibliography(\"refs.bib\")",
    );
    has(
        &tex,
        &[
            "\\section{Introduction}",
            "See Section~\\ref{sec-2-1}, Sections~\\ref{sec-2} and \\ref{sec-3}, and Appendix~\\ref{app-1}. Section 2 of~\\cite{knuth}",
            "\\cite{knuth}, Section 3.",
            "\\subsection{Data}\n\\label{sec-2-1}",
            "In Section~\\ref{sec-2}, 30 samples",
            "\\appendices\n\n\\section{Proofs}",
            "\\section*{Funding}",
        ],
    );
}

#[test]
fn numbers_that_do_not_count_stay_in_the_heading() {
    let tex = text(
        "elsevier",
        "= 1907 and after\nA.\n= 3 ways to go\nB.\n= Results\nC.",
    );
    has(
        &tex,
        &["\\section*{1907 and after}", "\\section*{3 ways to go}"],
    );
}

#[test]
fn bold_lines_as_headings() {
    let tex = text(
        "elsevier",
        "*Introduction*\n\nWe do it.\n\n*Methods*\n\n*Note.* One.\n\n*This is a line that is strong and says something.*\n\n*Results*\n\nIt works.",
    );
    has(
        &tex,
        &[
            "\\section*{Introduction}",
            "\\section*{Methods}",
            "\\textbf{Note.} One.",
            "\\textbf{This is a line",
        ],
    );
    // A paper with headings uses bold lines for something else.
    let tex = text(
        "elsevier",
        "= A\n*Introduction*\n\n*Methods*\n\n*Results*\n\nIt works.",
    );
    has(&tex, &["\\textbf{Methods}"]);
}

#[test]
fn sections_below_a_title_in_a_heading() {
    let tex = text(
        "elsevier",
        "= A long title of a paper\nAda Smith\n\n== First\nA.\n=== Deep\nB.\n== Second\nC.",
    );
    has(&tex, &["\\section*{First}", "\\subsection*{Deep}"]);
}

#[test]
fn an_equation_in_a_heading_has_its_word() {
    let tex = text(
        "ieee",
        "#set math.equation(numbering: \"(1)\")\n= One\n$ a = b $ <e>\nBy @e it is.\n== Proof of @e\nA. It gives 0.41(25.1/(1·230000·0.167)) for it.",
    );
    has(
        &tex,
        &[
            "By \\eqref{e}",
            "{Proof of Equation~\\eqref{e}}",
            "(25.1/(1·\\allowbreak 230000·\\allowbreak 0.167))",
        ],
    );
}

#[test]
fn a_paragraph_that_a_link_leads_to() {
    let tex = text(
        "ieee",
        "= One\nWe follow Knuth #link(<k68>)[(1968)].\n= References\n#par[Knuth, D. (1968). _The Art_.] <k68>\n\n#par[Unused.] <x>",
    );
    has(
        &tex,
        &[
            "\\hyperref[k68]{(1968)}",
            "\\label{k68}Knuth, D. (1968)",
            "\nUnused.",
        ],
    );
}

#[test]
fn numbers_of_other_kinds_in_headings() {
    let tex = text(
        "elsevier",
        "= I. Introduction\nIn this section I show it; see Section II-A and Section III.\n= II. Methods\n== A. Data\nA.\n== B. Model\nB.\n=== 1) Deep\nC.\n= III. Results\nD.",
    );
    has(
        &tex,
        &[
            "\\section{Introduction}",
            "In this section I show it; see Section~\\ref{sec-2-1} and Section~\\ref{sec-3}.",
            "\\subsection{Model}",
            "\\subsubsection{Deep}",
        ],
    );
    let tex = text(
        "elsevier",
        "= Chapter 1. Beginnings\nIn Chapter 2 we go on.\n== 1.1. First\nA.\n= Chapter 2. Ends\nB.",
    );
    has(
        &tex,
        &[
            "\\section{Beginnings}",
            "In Chapter~\\ref{sec-2} we",
            "\\subsection{First}",
        ],
    );
}

#[test]
fn a_section_sign_may_be_the_law() {
    let paper = |text: &str| format!("#set heading(numbering: \"1.\")\n= One\n{text}\n= Two\nB.");
    let tex = text("elsevier", &paper("By § 2 it is so, and § 1 too."));
    has(&tex, &["§~\\ref{sec-2}", "§~\\ref{sec-1}"]);
    let tex = text("elsevier", &paper("By § 2 it is so, and § 1 BGB too."));
    has(&tex, &["By § 2 it is so, and § 1 BGB"]);
    for work in ["Guidelines of a large district, § 1", "see BGB § 1"] {
        let tex = text("elsevier", &paper(&format!("It is so ({work}).")));
        has(&tex, &["§ 1)."]);
    }
}

#[test]
fn a_typed_list_ends_the_acknowledgements() {
    let tex = text(
        "prl",
        "= One\nBy [1].\n= Acknowledgments\nThanks.\n= References\n[1] A. Author, 2001.\n\n[2] B. Author, 2002.",
    );
    has(
        &tex,
        &["\\end{acknowledgments}\n\n\\begin{thebibliography}"],
    );
}

#[test]
fn text_set_in_from_both_sides_is_a_quotation() {
    let said = "We look for the unconditioned everywhere, and only ever find things.";
    let paper = |block: &str| {
        text(
            "ieee",
            &format!("= One\nText.\n= Two\nNovalis notes:\n\n{block}\n\nThe second sentence."),
        )
    };
    for block in [
        format!("#pad(x: 2em)[{said}]"),
        format!("#pad(left: 1.4em, right: .6em, block(above: .8em, text(9pt)[{said}]))"),
        format!("#block(inset: (x: 1cm))[_{said}_]"),
        format!("#block(inset: (left: 2em, right: 2em), width: 100%)[{said}\n\n--- Novalis]"),
        format!("#block(inset: (x: 2em))[{said}\n\n#align(right)[--- Novalis]]"),
    ] {
        has(&paper(&block), &["\\begin{quote}", "\\end{quote}"]);
    }
    for block in [
        format!("#pad(left: 2em)[{said}]"),
        format!("#pad(x: 2em)[*Assumption 1.* {said}]"),
        format!("#pad(x: 2em)[_Proof_ : {said}]"),
        "#pad(x: 2em)[A few words.]".to_string(),
    ] {
        assert!(!paper(&block).contains("\\begin{quote}"), "{block}");
    }
    let first = text(
        "ieee",
        &format!("= Introduction\nText.\n#pad(x: 2em)[{said}]"),
    );
    has(&first, &["\\begin{quote}"]);
    let front = format!("#align(center)[*A Title*]\n#pad(x: 2em)[{said}]\n= One\nText.");
    assert!(!text("ieee", &front).contains("\\begin{quote}"));
}

#[test]
fn a_chapter_of_a_thesis_keeps_the_numbers_of_the_others() {
    let paper = run(
        "elsevier",
        "#set heading(numbering: \"1.1\")\n#counter(heading).update(3)\nChapter 2 had the theory, and Section 3.2 has the tests.\n== Theory\nA @knuth.\n== Tests\nB. See Kapitel 1 and Section 2 there.\n== More\nC.\n#bibliography(\"refs.bib\", title: [References for Chapter 3])",
    )
    .tex;
    has(
        &paper,
        &[
            "Chapter 2 had",
            "Section~\\ref{sec-3-2} has",
            "Kapitel 1 and Section 2 there",
            "References for Chapter 3}",
        ],
    );
    // The rule counts on for the heading that has no number.
    let rule = "#set heading(numbering: (..n) => \"3.\" + n.pos().map(str).join(\".\"))\n#show heading: it => block[#counter(heading).display() #it.body]\n= Design\nA.\n== Sites\nB.\n#heading(numbering: none)[Chapter 3 references]\nC.";
    has(
        &text("elsevier", rule),
        &["\\section*{Chapter 3 references}"],
    );
}

#[test]
fn words_with_a_gloss_below_stay_side_by_side() {
    let words = "((\"Mariya\", \"M.\"), (\"ri\", \"go\"))";
    for one in [
        "box(baseline: 1em, stack(dir: ttb, spacing: .5em, emph(a), b))",
        "box[#emph(a) \\ #b]",
        "box(grid(columns: 1, emph(a), b))",
    ] {
        let tex = text(
            "ieee",
            &format!("= Introduction\nText.\n\n#{words}.map(((a, b)) => {one}).join(h(.8em)) \\\n'She \"really\" goes.'"),
        );
        has(
            &tex,
            &[
                "\\emph{Mariya}\\\\ M.\\end{tabular} \\begin{tabular}[t]{@{}l@{}}\\emph{ri}\\\\ go\\end{tabular} \\\\\n`She ``really'' goes.'",
            ],
        );
    }
}

#[test]
fn quotes_in_styled_text_close() {
    let tex = text(
        "ieee",
        "#text(weight: \"bold\")[After \"liver tonic\": a \"case\".] #text(red)[An 'odd' one]",
    );
    has(&tex, &["``liver tonic'':", "``case''.", "`odd'"]);
}

#[test]
fn places_in_other_works_are_not_linked() {
    let body = "= 1. One\nAs in Jones (2001, Section 2), (Kant 1781b, Sec. 2), ISO 9001, Section 2 and Smith’s Section 2 with their Section 2 — é1é, Section 2 – but see Section 2.\n= 2. Two\nEnd.";
    let tex = text("elsevier", body);
    assert_eq!(tex.matches("\\ref{sec-2}").count(), 2, "{tex}");
    has(&tex, &["but see Section~\\ref{sec-2}."]);
}

#[test]
fn titles_and_abstracts_have_no_break_commands() {
    let body = "#align(center)[#text(17pt)[*Esters of N-hydroxyphthalimidecarboxylate*]\\ Ada Smith]\n\n*Abstract.* The salt N-hydroxyphthalimidecarboxylate is stable for a week in air and light.\n\n= Introduction\nThe salt N-hydroxyphthalimidecarboxylate is old.";
    for journal in ["ieee", "elsevier", "acm-sigconf"] {
        let tex = run(journal, body).tex;
        has(
            &tex,
            &[
                "Esters of N-hydroxy",
                "salt N-hydroxyphthalimidecarboxylate is stable",
                "salt N-\\hspace{0pt}hydroxyphthalimidecarboxylate is old",
            ],
        );
    }
}

#[test]
fn a_chapter_number_before_the_sections() {
    // The numbering has it.
    let tex = text("ieee", "#set heading(numbering: (..n) => \"3.\" + n.pos().map(str).join(\".\"))\n= One\nSee §3.2 and Section 3.2.1.\n= Two\n== Sub\nText.");
    has(&tex, &["§\\ref{sec-3-2}", "Section~\\ref{sec-3-2-1}"]);
    // Only the text has it.
    let own = "#set heading(numbering: \"1.1\")\n= One\nSee §3.2, the data in Section 3.3, and all else in §3.1.\n= Two\n= Three\nText.";
    has(
        &text("ieee", own),
        &[
            "§\\ref{sec-3-2}",
            "Section~\\ref{sec-3-3}",
            "§\\ref{sec-3-1}",
        ],
    );
    // The text counts in another way.
    let out = run("ieee", "#align(center)[#text(17pt)[*A title*]\\ Ada Smith]\n#set heading(numbering: (..n) => \"3.\" + n.pos().map(str).join(\".\"))\n= One\nSee §3.1 and §3.2--3.3.\n== Sub\n== Sub\nText.");
    has(&out.tex, &["§3.1 and §3.2--3.3"]);
    assert!(
        out.warnings.iter().any(|w| w.contains("(3.1, 3.2)")),
        "{:?}",
        out.warnings
    );
}

#[test]
fn long_words_of_code_may_break() {
    let hash = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
    let tex = text(
        "acm-sigconf",
        &format!(
            "= One\nThe sum is `{hash}`, as `lstsq(query,key,value)` and `experimentalis` say."
        ),
    );
    has(
        &tex,
        &[
            "\\texttt{9f86d081\\allowbreak{}884c\\allowbreak{}",
            "lstsq(\\allowbreak{}query",
            "\\texttt{experimentalis}",
        ],
    );
    assert!(run("acm-sigconf", &format!("= One\n`{hash}`"))
        .tex
        .contains("\\emergencystretch"));
}

#[test]
fn sums_typed_as_text_may_break_at_their_dots() {
    let tex = text(
        "elsevier",
        "= One\nIt is 0.41·√(25.1/(1·230000·0.167)) = 0.0105.",
    );
    has(
        &tex,
        &["0.41·\\allowbreak $\\surd$(25.1/(1·\\allowbreak 230000·\\allowbreak 0.167))"],
    );
}

#[test]
fn equations_named_by_the_authors_number_are_linked() {
    let head = "#set heading(numbering: \"1.1\")\n#set math.equation(numbering: n => numbering(\"(1.1)\", counter(heading).get().first(), n))\n#align(center)[#text(17pt)[*A title*]\\ Ada Smith]\n";
    let body = "= One\n$ a = b $ <eq:a>\n$ c = d $\nEquation 1.2 is as (1.1), by Eqs. (1.1) and (1.2), not Equation 1.3 nor Eq. (1.1) of the book, nor version 1.2.\n";
    let tex = text("ieee", &format!("{head}{body}"));
    has(
        &tex,
        &[
            "Equation~\\eqref{eq-1-2} is as (1.1), by Eqs.~\\eqref{eq:a} and \\eqref{eq-1-2}, not Equation 1.3 nor Eq. (1.1) of the book, nor version 1.2.",
            "\\label{eq-1-2}",
        ],
    );
}

#[test]
fn no_space_before_the_mark_of_a_footnote() {
    let tex = text(
        "lncs",
        "= One\nThere is time.\n#footnote[Hours.] It is *so* #footnote[Two.], and more.",
    );
    has(
        &tex,
        &["time.\\footnote{Hours.} It is \\textbf{so}\\footnote{Two.}, and"],
    );
}

#[test]
fn a_wide_gap_before_the_heading_of_a_statement() {
    let env = "#let env(name) = body => figure(kind: \"thm\", supplement: name, caption: none, numbering: \"1\", align(left, { h(1.5em); smallcaps[#name 1.1]; [. ]; body }))\n#let remark = env(\"Remark\")\n";
    let tex = text("ieee", &format!("{env}#align(center)[#text(17pt)[*A title*]\\ Ada Smith]\n= One\n#remark[The order matters.] <r>\nSee @r."));
    assert!(!tex.contains("Remark 1.1"), "{tex}");
}

#[test]
fn a_typed_appendix_is_not_doubled_by_the_class() {
    let body = "#set ref(supplement: none)\n#set heading(numbering: \"1.\")\n= One\nIt is in appendix @app and in section @one.\n= Two <one>\n#counter(heading).update(0)\n#set heading(numbering: \"A.\")\n= Conventions <app>\nText.";
    has(
        &text("elsevier", body),
        &["It is in \\ref{app} and in section~\\ref{one}"],
    );
    has(
        &text("ieee", body),
        &["It is in appendix~\\ref{app} and in section~\\ref{one}"],
    );
}

#[test]
fn accents_stay_inside_the_words_of_another_script() {
    let few = text("arxiv", "The word ня́ня, а́ and го́ра, with d́ after it.");
    has(
        &few,
        &[
            "{\\fontencoding{T2A}\\selectfont н\\'{я}ня, \\'{а}}",
            "{\\fontencoding{T2A}\\selectfont г\\'{о}ра}",
        ],
    );
    let cell = text(
        "ieee",
        "#figure(table(columns: 2)[я́][ӣ́], caption: [Го́ра.])\n",
    );
    has(
        &cell,
        &[
            "{\\fontencoding{T2A}\\selectfont \\'{я}}",
            "{\\fontencoding{T2A}\\selectfont Г\\'{о}ра}",
        ],
    );
    assert!(!cell.contains("\\'{{"), "{cell}");
    let german = text("arxiv", "#set text(lang: \"de\")\nDas Wort ня́ня (і́).");
    has(
        &german,
        &[
            "\\foreignlanguage{russian}{н\\'{я}ня}",
            "\\foreignlanguage{ukrainian}{\\'{і}}",
        ],
    );
}

/// Where the author's text brings a command, its package comes along.
#[test]
fn marks_across_a_letter_load_their_package() {
    let out = run("ieee", "A b̸ and = 1̸ too.").tex;
    has(&out, &["$\\slashed{\\mathrm{b}}$", "\\usepackage{slashed}"]);
}

#[test]
fn titles_of_bookmarks_are_plain_letters() {
    let out = text(
        "ieee",
        "#set heading(numbering: \"1.\")\n= One\n== On $sum_(i=1)^n a_i$ and $chevron.l x chevron.r ∂ alpha$ of $\"100%\" {y}$\n@x\n= Two <x>",
    );
    has(&out, &["{∑i=1n ai}", "{⟨x ⟩∂α}", "{100\\%  \\{y\\}}"]);
    assert!(!out.contains("alphabeta"), "{out}");
}

#[test]
fn notes_deep_inside_a_heading_stay_out_of_the_running_head() {
    let out = text(
        "ieee",
        "#set heading(numbering: \"1.1\")\n= Zero\n= One\n== A #link(\"https://x.org\")[place#footnote[Here.]] and\n\
         == B#footnote[First.\n\n Second.]\n== C #super[_b_#footnote[Q.]]",
    );
    has(
        &out,
        &[
            "\\subsection[{A \\href{https://x.org}{place} and}]{A",
            "\\subsection[{B}]{B\\protect\\footnote{First.",
            "\\endgraf",
            "\\subsection[{C \\textsuperscript{\\emph{b}}}]{C",
        ],
    );
    assert!(!out.contains("First.\n\n"), "{out}");
}

#[test]
fn full_references_in_headings_and_captions() {
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    std::fs::write(
        dir.path().join("r.bib"),
        "@article{a, title={One}, author={Smith, Ada}, journal={J}, year={2001}}",
    )
    .unwrap();
    std::fs::write(
        &paper,
        "= One\n== After #cite(<a>, form: \"full\")\nAs in @a[see [2] in it].\n#bibliography(\"r.bib\")",
    )
    .unwrap();
    let out = export(&paper, &Options::default()).unwrap().tex;
    has(
        &out,
        &[
            "}\n\\nocite{a}\n",
            "\\cite[see \\lbrack{}2\\rbrack{} in it]{a}",
        ],
    );
}

#[test]
fn letters_that_the_usual_maths_fonts_lack() {
    let out = run(
        "ieee",
        "The 𝕒 and 𝓫 but 𝔸 and 𝓑, `𝕓`, and words with ϕ: λϕγ and ϰλ.",
    )
    .tex;
    has(
        &out,
        &[
            "$\\mathbb{A}$",
            "$\\mathcal{B}$",
            "$\\mathbbm{a}$",
            "\\providecommand{\\mathbbm}",
            "\\DeclareMathAlphabet{\\mathpzc}",
        ],
    );
    assert!(
        !out.contains("\\mathbb{a}") && !out.contains("\\mathcal{b}") && !out.contains("λϕ"),
        "{out}"
    );
}

#[test]
fn lists_deeper_than_latex_allows() {
    let out = text(
        "ieee",
        "- a\n  - b\n    - c\n      - d\n        - e\n          - f\n            - g\n",
    );
    assert_eq!(out.matches("\\begin{itemize}").count(), 4, "{out}");
    has(&out, &["e", "f", "g"]);
    let out = text(
        "ieee",
        "+ a\n  - b\n    + c\n      - d\n        + e\n          - f\n            + g\n              - h\n",
    );
    let lists = out.matches("\\begin{itemize}").count() + out.matches("\\begin{enumerate}").count();
    assert_eq!(lists, 6, "{out}");
}

#[test]
fn addresses_in_headings_are_plain_code() {
    let out = text(
        "ieee",
        "= One\n== At #link(\"https://x.org/a_b%20#c\") and #link(\"mailto:a_b@x.org\")\nWords ę̈́.\n== On ё̄́ and = 𝟘𝟙\n",
    );
    has(
        &out,
        &[
            "\\href{https://x.org/a_b\\%20\\#c}{\\texttt{https:",
            "\\href{mailto:a_b@x.org}{\\texttt{a\\_b@x.org}}",
            "\\texorpdfstring{On ",
        ],
    );
    assert!(
        !out.contains("\\url{") && !out.contains("\\mathbbm{0}"),
        "{out}"
    );
}

#[test]
fn rare_signs_in_code_and_bibliography() {
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    fs::write(
        dir.path().join("r.bib"),
        "@article{a, title={On ⩽ and ↝ and ϖ}, author={Smith, Ada}, journal={J}, year={2001}}",
    )
    .unwrap();
    fs::write(
        &paper,
        "= One\nIn @a.\n```\nfoʼo\n```\n[ˈtata]\n#bibliography(\"r.bib\")",
    )
    .unwrap();
    let out = export(&paper, &Options::default()).unwrap().tex;
    has(
        &out,
        &[
            "\\usepackage{amssymb}",
            "{2A7D}{\\ensuremath{\\leqslant}}",
            "{219D}{\\ensuremath{\\rightsquigarrow}}",
            "{03D6}{\\ensuremath{\\varpi}}",
            "{02BC}{\\textquoteright{}}",
            "{02C8}{\\nobreak\\glyphpicture",
        ],
    );
}

#[test]
fn notes_of_several_paragraphs_inside_markup() {
    let out = text("ieee", "= One\n*So _it_#footnote[First.\n\n Second.]* is.");
    has(&out, &["\\endgraf"]);
    assert!(!out.contains("First.\n\n"), "{out}");
}

#[test]
fn signs_that_packages_or_verbatim_text_redefine() {
    let out = run("ieee", "= One\nIn `ϖ λ` and\n```\nʹ ′ ″ ϖ λ\n```\n").tex;
    has(
        &out,
        &[
            "{02B9}{$^{\\prime}$}",
            "{2032}{\\ensuremath{^{\\prime}}}",
            "{2033}{\\ensuremath{^{\\prime\\prime}}}",
            "\\AtBeginDocument{\\DeclareUnicodeCharacter{03D6}",
        ],
    );
    let russian = run("ieee", "#set text(lang: \"ru\")\n= Один\nЗвук ŋ и đ.").tex;
    has(
        &russian,
        &[
            "\\DH\\dh\\TH\\th\\DJ\\dj\\NG\\ng",
            "\\DeclareTextSymbolDefault\\expandafter{\\letter}{T1}",
        ],
    );
}

#[test]
fn signs_in_code_are_declared_once() {
    let out = run("lncs", "= One\n```\n➀ ′ ϑ\n```\n").tex;
    has(
        &out,
        &["\\usepackage{pifont}", "{2032}{\\ensuremath{^{\\prime}}}"],
    );
    assert_eq!(
        out.matches("\\DeclareUnicodeCharacter{2032}").count(),
        1,
        "{out}"
    );
}

#[test]
fn a_run_in_heading_printed_without_its_number_has_none() {
    let paper = |rule: &str, label: &str| {
        text(
            "ieee",
            &format!(
                "#set heading(numbering: \"1.1\")\n#show heading.where(level: 3): it => {rule}\n\
                 = Zero\n= One\nText.\n=== Why it stalls {label}\nBecause it does.\n\n=== Then what\nNothing. {}",
                if label.is_empty() { "" } else { "See @why." }
            ),
        )
    };
    let bare = paper("text(style: \"italic\", it.body + [.] + h(.5em))", "");
    has(&bare, &["section*{Why it stalls", "section*{Then what"]);
    let numbered = paper(
        "text(style: \"italic\", counter(heading).display() + [ ] + it.body + [.] + h(.5em))",
        "",
    );
    has(&numbered, &["section{Why it stalls", "section{Then what"]);
    // A reference to it needs the number.
    let named = paper("text(style: \"italic\", it.body + [.] + h(.5em))", "<why>");
    has(&named, &["section{Why it stalls"]);
}

#[test]
fn the_authors_title_of_the_references_stays() {
    let paper = |title: &str| {
        let dir = tempfile::tempdir().unwrap();
        let paper = dir.path().join("paper.typ");
        fs::write(dir.path().join("refs.bib"), BIB).unwrap();
        fs::write(
            &paper,
            format!("= One\nSee @knuth.\n#bibliography(\"refs.bib\", title: [{title}])"),
        )
        .unwrap();
        export(&paper, &Options::default()).unwrap().tex
    };
    has(&paper("Literature"), &["\\def\\refname{Literature}"]);
    has(&paper("Works Cited"), &["\\def\\refname{Works Cited}"]);
    for plain in ["References", "Bibliography", "REFERENCES"] {
        assert!(!paper(plain).contains("refname"), "{plain}");
    }
}

#[test]
fn a_heading_ends_with_one_sign() {
    let paper = "#set heading(numbering: \"1.1\")\n= Zero\n= One.\n== Two.\n=== Three.\nText.\n\
                 #heading(level: 4, numbering: none)[Four.] More.\n#heading(level: 4, numbering: none)[Why?] More.";
    let ieee = text("ieee", paper);
    has(
        &ieee,
        &[
            "section{Two.}",
            "\\subsubsection{Three}",
            "\\paragraph*{Four}",
            "\\paragraph*{Why?}",
        ],
    );
    let elsevier = text("elsevier", paper);
    has(
        &elsevier,
        &["\\subsubsection{Three.}", "\\paragraph*{Four}"],
    );
    has(&text("lncs", paper), &["\\paragraph*{Four.}"]);
}

#[test]
fn a_note_with_a_list_leaves_only_its_mark_in_the_heading() {
    let out = text(
        "ams",
        "#set heading(numbering: \"1.1\")\n= Zero\n= One\n== A#footnote[- one\n - two] b#footnote[Two.]\nText.\n\n\
         == B#footnote[Three.]\nText.",
    );
    has(
        &out,
        &[
            "{A\\protect\\footnotemark{} b\\protect\\footnotemark{}}",
            "\\addtocounter{footnote}{-1}\n\\footnotetext{\\begin{itemize}",
            "\\stepcounter{footnote}\\footnotetext{Two.}",
            "{B\\protect\\footnote{Three.}}",
        ],
    );
}

#[test]
fn formulas_deep_inside_a_heading_have_a_plain_twin() {
    let out = text(
        "jmlr",
        "#set heading(numbering: \"1.1\")\n= Zero\n= One\n== A _big $x_1$_ jump\nText.\n\n== About ⅔ of it\nText.",
    );
    has(
        &out,
        &[
            "\\emph{big \\texorpdfstring{$x_1$}{x1}}",
            "\\subsection{\\texorpdfstring{About $\\tfrac{2}{3}$ of it}{About ⅔ of it}}",
        ],
    );
}

#[test]
fn what_no_capital_letter_can_stand_for_stays_out_of_their_way() {
    let body = "#set heading(numbering: \"1.1\")\n= Zero\n= Films of 5 µm and #box(image(\"a.svg\", width: 9pt))\nOf 5 µm.";
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("paper.typ");
    fs::write(&file, body).unwrap();
    fs::write(
        dir.path().join("a.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"><rect width=\"9\" height=\"9\"/></svg>",
    )
    .unwrap();
    for (journal, shouts) in [
        ("prl", true),
        ("aas", true),
        ("mnras", true),
        ("ieee", false),
    ] {
        let options = Options {
            journal: journal.into(),
            ..Options::default()
        };
        let tex = export(&file, &options).unwrap().tex;
        let heading = tex.lines().find(|l| l.contains("Films of")).unwrap();
        assert_eq!(
            heading.contains("5~\\caselessa{} and \\caselessb{}}"),
            shouts,
            "{journal}: {heading}"
        );
        assert_eq!(
            heading.contains("includegraphics"),
            !shouts,
            "{journal}: {heading}"
        );
        assert_eq!(
            tex.contains("\\DeclareRobustCommand{\\caselessa}{µm}"),
            shouts,
            "{journal}"
        );
        has(&tex, &["Of 5~µm."]);
    }
}

#[test]
fn rare_letters_stay_small_in_headings_in_capitals() {
    let out = text(
        "prl",
        "#set heading(numbering: \"1.1\")\n= Zero\n= The vowel ɛ of Muḥammad and ⓐ in Straße\nText.",
    );
    has(
        &out,
        &["{The vowel \\caselessa{} of Muḥammad and \\caselessb{} in Straße}"],
    );
    let out = run("prl", "= Zero\n= The vowel ɛ of Muḥammad\nText.").tex;
    has(
        &out,
        &[
            "\\DeclareRobustCommand{\\caselessa}{ɛ}",
            "\\DeclareUnicodeCharacter{1E24}{\\d{H}}",
        ],
    );
}

#[test]
fn more_notes_than_the_class_has_signs_for() {
    let notes = |n: usize| {
        (0..n)
            .map(|i| format!("Word {i}.#footnote[Note {i}.]\n"))
            .collect::<String>()
    };
    let line = "\\renewcommand{\\thefootnote}{\\arabic{footnote}}";
    let tex = |n| run("spie", &format!("= Zero\n= One\n{}", notes(n))).tex;
    assert!(!tex(9).contains(line) && tex(10).contains(line));
}

#[test]
fn a_matrix_in_a_heading_in_capitals() {
    let out = text("aas", "= Zero\n= On $mat(1, 0; 0, 1)$ and $x$\nText.");
    has(&out, &["{\\caselessa{}}", "$x$"]);
    assert!(!out.contains("\\begin{pmatrix}"), "{out}");
}

#[test]
fn a_lunate_epsilon_in_code_is_declared() {
    let tex = run("ieee", "= Zero\n= One\n```\nα = ϵ\n```\nIn the text ϵ.").tex;
    has(
        &tex,
        &["\\AtBeginDocument{\\DeclareUnicodeCharacter{03F5}{\\ensuremath{\\epsilon}}}"],
    );
}

#[test]
fn greek_capitals_in_a_paper_with_chinese_words() {
    for journal in ["mnras", "spie", "aas", "asce"] {
        let tex = run(journal, "= Zero\nText 中文.\n= Über Ἀῃ 中文\nText.").tex;
        has(&tex, &["{\\let\\uppercase\\headcaps}", "\\NoCaseChange{"]);
    }
}

#[test]
fn links_in_headings_in_capitals_keep_their_names() {
    let paper = "#set heading(numbering: \"1\")\n= Zero <a>\nText.\n= On @a and #link(\"https://a.b/cd\")[a site]\nText.";
    for journal in ["mnras", "spie", "aas", "asce"] {
        let tex = run(journal, paper).tex;
        let heading = tex.lines().find(|l| l.starts_with("\\section{On")).unwrap();
        assert!(
            !heading.contains("\\ref{") && !heading.contains("https"),
            "{heading}"
        );
        has(&tex, &["{\\ref{a}}", "\\href{https://a.b/cd}{"]);
    }
}

#[test]
fn references_to_sections_at_the_asce() {
    let on = "\\setboolean{SectionNumbers}{true}\\setcounter{secnumdepth}{2}";
    let body = "#set heading(numbering: \"1\")\n= Zero\nText.\n= One <a>\n";
    let plain = run("asce", body).tex;
    assert!(!plain.contains(on), "{plain}");
    let linked = run("asce", &format!("{body}See @a.")).tex;
    // The class counts the abstract as a section.
    assert!(
        linked.contains(on) && linked.contains("\\setcounter{section}{0}"),
        "{linked}"
    );
    let linked = run("asce", &format!("*Abstract.* We do.\n{body}See @a.")).tex;
    assert!(
        linked.contains(on) && !linked.contains("\\setcounter{section}{0}"),
        "{linked}"
    );
}

#[test]
fn rare_signs_keep_their_shape() {
    let tex = run(
        "ieee",
        "= One\nThe note 𝅘𝅥 and ♥ or ♦, but ♡ or ♢.\nA ‽ and a ȷ.",
    )
    .tex;
    has(
        &tex,
        &[
            "\\ding{170}",
            "\\ding{169}",
            "$\\heartsuit$",
            "$\\diamondsuit$",
            "$\\jmath$",
        ],
    );
    // As one sign, for which a picture is drawn.
    has(&tex, &["𝅘𝅥"]);
    assert!(tex.contains("DeclareUnicodeCharacter{203D}"), "{tex}");
}

#[test]
fn an_accent_on_a_letter_with_an_accent() {
    let tex = run(
        "ieee",
        "= One\nThe words *h\u{1e53}* and l\u{1d8} and \u{1ebf}.\n",
    )
    .tex;
    has(
        &tex,
        &[
            "\\accentover{\\'}{\\={o}}",
            "\\'{\\\"{u}}",
            "\\'{\\^{e}}",
            "\\DeclareRobustCommand{\\accentover}",
        ],
    );
}

#[test]
fn letters_of_maths_fonts_in_running_text() {
    let tex = text("ieee", "= One\nHere 𝕜 and ℊ, 𝜙 or 𝜑, 𝜖 or 𝜀, 𝜚 and 𝐱.\n");
    has(
        &tex,
        &["$\\Bbbk$ and $\\mathpzc{g}$, $\\phi$ or $\\varphi$, $\\epsilon$ or $\\varepsilon$, $\\varrho$ and $\\mathbf{x}$"],
    );
}

#[test]
fn a_greek_word_of_one_letter_is_no_formula() {
    let shown = text(
        "ieee",
        "= Hills\nShe said “η Μαρία το διάβασε” and the angle η was small, η α.",
    );
    has(&shown, &["η Μαρία το", "angle $\\eta$ was"]);
}

#[test]
fn marks_that_latex_lacks_are_drawn_with_their_letter() {
    let export = run(
        "ieee",
        "= Sounds\nThe words ˈɛsn\u{329} and ˈɪə\u{32f}tə, t\u{361}s, *l\u{329}*, `m\u{329} = 1`, हिन्दी and e\u{301}.",
    );
    let tex = &export.tex;
    has(
        tex,
        &[
            "ɛs\\drawnword{",
            "{n\u{329}}",
            "{ə\u{32f}}",
            "{t\u{361}s}",
            "{हिन्दी}",
        ],
    );
    has(
        tex,
        &["\\textbf{\\drawnword{", "\\texttt{\\drawnword{", "é"],
    );
    // No mark is silently nothing.
    assert!(!tex.contains("}{}\n\\Declare"), "{tex}");
    for code in ["0329", "032F", "0361"] {
        assert!(
            !tex.contains(&format!("\\DeclareUnicodeCharacter{{{code}}}")),
            "{tex}"
        );
    }
    assert!(!export.warnings.iter().any(|w| w.contains("missing")));
}

#[test]
fn letters_of_t1_go_with_cyrillic_words() {
    let tex = run("acm-sigconf", "= One\nĐorđe wrote «мысль» and Þór, ŋ.").tex;
    has(&tex, &["\\DJ", "{\\letter}{T1}", "T2A"]);
}

#[test]
fn a_name_beside_a_sentence_begins_it() {
    let body = r#"= One
#let premise(tag, body) = grid(columns: (4em, 1fr), align(right)[(#tag)#h(.7em)], body)
#premise("P1")[There is no $i$ such that it holds.]
#stack(dir: ltr, spacing: 1em, [(V1)], [The stacked premise says so.])
#grid(columns: (4em, 1fr, auto), [(X1)], [The premise says so.], [Smith])
#grid(columns: (1fr, 1fr), [Left column of text stands here.], [Right column of text stands here.])
"#;
    let tex = text("ieee", body);
    has(
        &tex,
        &[
            "(P1) There is no $i$ such",
            "(V1) The stacked premise",
            "(X1) The premise says so.\\quad{}Smith",
            "Left column of text stands here.\n\nRight column",
        ],
    );
    assert!(!tex.contains("flushright"), "{tex}");
}

#[test]
fn letters_with_two_accents_may_begin_an_item() {
    let tex = run("acm-sigconf", "= One\n- o\u{323}\u{300} na\n- b").tex;
    has(&tex, &["nopatch=item"]);
}

#[test]
fn cyrillic_references_load_their_letters_beside_chinese() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    let bib =
        "@article{a, author = {Иванов, Иван}, title = {Мысль}, journal = {测量}, year = {2001}}";
    fs::write(dir.path().join("refs.bib"), bib).unwrap();
    fs::write(&path, "= One\nSee @a.\n#bibliography(\"refs.bib\")").unwrap();
    let options = Options {
        journal: "elsevier-cas".into(),
        ..Default::default()
    };
    let tex = export(&path, &options).unwrap().tex;
    has(&tex, &["\\usepackage[T2A,T1]{fontenc}"]);
}

#[test]
fn chinese_text_waits_for_the_heading_that_runs_into_it() {
    let body = "= 引言\n测量很困难。\n== A Đ\n测量很困难。\n=== B ŋ\n测量很困难。";
    let tex = text("nature", body);
    let begins = "\\leavevmode \\begin{CJK}{UTF8}{gbsn}测量";
    has(&tex, &[&format!("section*{{A Đ}}\n\n{begins}")]);
    let tex = text("ieee", body);
    has(&tex, &[&format!("section*{{B ŋ}}\n\n{begins}")]);
    assert_eq!(tex.matches("\\leavevmode").count(), 1, "{tex}");
}

#[test]
fn chinese_words_between_authors_keep_their_bytes_in_capitals() {
    let body = "#set text(lang: \"zh\")\n#align(center)[#text(17pt)[*测量*]\n\nAnn Bee, Bo Cee\n\nUniversity of Northfield]\n\n= 引言\n文字。";
    has(
        &run("worlddev", body).tex,
        &["Ann Bee", "\\NoCaseChange{和}"],
    );
}

#[test]
fn latin_letters_stay_latin_in_greek_papers_of_every_class() {
    let body = "#set text(lang: \"el\")\n= Εισαγωγή\nThe words are Latin, οι λέξεις όχι.";
    for journal in ["ieee", "worlddev", "itax"] {
        has(
            &run(journal, body).tex,
            &["\\addto\\extrasgreek{\\latintext}"],
        );
    }
}
