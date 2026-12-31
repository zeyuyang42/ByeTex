//! Theorem-like constructs, however the author made them.

use byetex_export::{export, Export, Options};

fn run(source: &str) -> Export {
    let dir = tempfile::tempdir().unwrap();
    let paper = dir.path().join("paper.typ");
    std::fs::write(&paper, source).unwrap();
    export(&paper, &Options::default()).unwrap()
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

const SHARED: &str = r##"#set heading(numbering: "1.1")
#let env(kind, italic: true) = (..args, body) => figure(
  kind: "theorem", supplement: kind,
  numbering: n => numbering("1.1", counter(heading).get().first(), n),
  block(width: 100%, {
    set align(left)
    strong[#kind #context [#counter(heading).get().first().#counter(figure.where(kind: "theorem")).get().first()]]
    if args.pos().len() > 0 [ (#args.pos().first())]
    [*.* ]
    if italic { emph(body) } else { body }
  }))
#let theorem = env("Theorem")
#let lemma = env("Lemma")
#let definition = env("Definition", italic: false)
#let proof(of: none, body) = block(width: 100%, {
  if of == none [_Proof._ ] else [_Proof of #of._ ]
  body
  h(1fr)
  $square$
})
#show heading.where(level: 1): it => { counter(figure.where(kind: "theorem")).update(0); it }
"##;

#[test]
fn shared_counter_within_sections() {
    let out = run(&format!(
        "{SHARED}= One\n#lemma[First.] <a>\n#theorem[Safety][Second _here_.] <b>\n= Two\n#definition[Third.]\n\
         #proof[Trivial.]\n#proof(of: [@b])[Also.]\nBy @a and @b."
    ));
    has(
        &out,
        &[
            "\\newtheorem{theorem}{Theorem}[section]",
            "\\newtheorem{lemma}[theorem]{Lemma}",
            "\\theoremstyle{definition}\n\\newtheorem{definition}[theorem]{Definition}",
            "\\begin{lemma}\\label{a}\nFirst.\n\\end{lemma}",
            "\\begin{theorem}[Safety]\\label{b}\nSecond",
            "\\begin{proof}\nTrivial.\n\\end{proof}",
            "\\begin{proof}[Proof of Theorem~\\ref{b}]\nAlso.\n\\end{proof}",
            "Lemma~\\ref{a}",
        ],
    );
    lacks(&out, &["square", "Lemma 1", "setcounter"]);
}

#[test]
fn separate_counters() {
    let out = run(
        "#let env(name, id) = (body, title: none) => figure(kind: id, supplement: name, [\n\
         *#name #context counter(figure.where(kind: id)).display()#if title != none [ (#title)].* #emph(body)])\n\
         #let theorem = env(\"Theorem\", \"x-thm\")\n#let lemma = env(\"Lemma\", \"x-lem\")\n\
         #lemma[A.]\n#theorem[B.]\n#lemma[C.]\n#theorem(title: \"Main\")[D.]",
    );
    has(
        &out,
        &[
            "\\newtheorem{lemma}{Lemma}\n",
            "\\newtheorem{theorem}{Theorem}\n",
            "\\begin{theorem}[Main]\nD.\n\\end{theorem}",
        ],
    );
    lacks(&out, &["setcounter"]);
}

#[test]
fn plain_blocks_with_a_user_counter() {
    let out = run(
        "#set heading(numbering: \"1.\")\n#let c = counter(\"e\")\n\
         #let e(n, body, t: none) = block[#c.step()*#n #context c.display()#if t != none [ (#t)].* — #emph(body)]\n\
         #let demo(body) = [_Démonstration._ — #body #h(1fr) $square.filled$ #parbreak()]\n\
         = Un\n#e(\"Théorème\", t: \"principal\")[On a\n$ x = 1 $\npour tout $x$.]\n#demo[Clair.\n\n$ y = 2 $\nFin.]\nSuite.\n#e(\"Lemme\")[Bon.]",
    );
    has(
        &out,
        &[
            "\\begin{theorem}[principal]\nOn a",
            "\\newtheorem{theorem}{Théorème}",
            "\\newtheorem{lemma}[theorem]{Lemme}",
            "\\begin{proof}[Démonstration]\nClair.",
            "Fin.\n\\end{proof}\n\nSuite.",
        ],
    );
    lacks(&out, &["blacksquare", "■"]);
}

#[test]
fn headings_in_bold_are_no_theorems() {
    let out = run("*Example selection.* We chose ten.\n\n#block[*Definition of terms.* These are words.]\n\n*Proof of concept.* It ran.");
    lacks(&out, &["newtheorem", "\\begin{proof}"]);
    has(&out, &["\\textbf{Example selection.}"]);
}

#[test]
fn theorem_from_a_show_rule() {
    let out = run(
        "#let thm(t: none, body) = figure(kind: \"thm\", supplement: [Satz], [#if t != none [*(#t).* ]#emph(body)])\n\
         #show figure.where(kind: \"thm\"): it => block[*#it.supplement #context it.counter.display(it.numbering).* #it.body]\n\
         #thm(t: [Gauß])[Es gilt.] <s>\nNach @s.",
    );
    has(
        &out,
        &[
            "\\newtheorem{theorem}{Satz}",
            "[Gau",
            "\\label{s}\nEs gilt.",
            "Satz~\\ref{s}",
        ],
    );
}

#[test]
fn odd_numbers_are_kept() {
    let out =
        run("#let t(n, body) = block[*Theorem #n.* #emph(body)]\n#t(1)[A.]\n#t(4)[B.]\n#t[A][C.]");
    has(
        &out,
        &[
            "\\setcounter{theorem}{3}",
            "\\renewcommand{\\thetheorem}{A}",
        ],
    );
}

#[test]
fn unnumbered_remarks() {
    let out = run("#let r(body) = block[_Remark._ #body]\n#r[Short.]\n#r[Shorter.]");
    has(
        &out,
        &["\\newtheorem*{remark}{Remark}", "\\begin{remark}\nShort."],
    );
}

#[test]
fn a_proof_after_a_displayed_claim() {
    let out = run(
        "*Lemma 1.* _Let $a = 1$. Then_\n$ b = 2 $\n\n_Proof._ By hand. $square$\n\nMore text.",
    );
    has(
        &out,
        &[
            "Let $a = 1$. Then\n",
            "\\end{lemma}\n\n\\begin{proof}\nBy hand.\n\\end{proof}",
        ],
    );
}

#[test]
fn a_display_inside_emphasis_stays_a_display() {
    let out = run("#let thm(n, body) = block[*#n.* #emph(body)]\n#set math.equation(numbering: \"(1)\")\n#thm[Theorem 1][Let $a = 1$. Then $ b = 2 $ <bb> as claimed.]\n\nBy @bb we are done.");
    has(
        &out,
        &[
            "\\begin{theorem}\nLet $a = 1$. Then\n\\begin{equation}\\label{bb}",
            "as claimed.\n\\end{theorem}",
            "\\eqref{bb}",
        ],
    );
}

#[test]
fn a_show_rule_that_prints_only_the_body() {
    let out = run(&format!(
        "{SHARED}#show figure.where(kind: \"theorem\"): it => [ #it.body #\"\" ]\n\
         = One\n#theorem[Growth][Let $a = 1$. Then $ b = 2 $ ends.] <t>\n#lemma[Two.]\nSee @t."
    ));
    has(&out, &["\\begin{theorem}[Growth]\\label{t}"]);
    assert_eq!(
        out.tex.matches("\\begin{theorem}").count(),
        1,
        "{}",
        out.tex
    );
}

#[test]
fn a_drawn_square_ends_a_proof() {
    let out = run(
        "#block[_Proof._ Trivial. #h(1fr) #box(baseline: 1pt, square(size: 6pt, stroke: 0.5pt))]",
    );
    has(&out, &["\\begin{proof}\nTrivial.\n\\end{proof}"]);
    lacks(&out, &["\\includegraphics", "square"]);
}

#[test]
fn terms_keep_clear_of_their_text() {
    let short = run("/ Apples: a fruit\n/ Figs: also");
    has(
        &short,
        &["\\begin{description}[\\IEEEsetlabelwidth{Apples}]"],
    );
    let long = run("/ A very long term indeed: one\n/ B: two");
    has(
        &long,
        &["\\begin{LaTeXdescription}", "\\end{LaTeXdescription}"],
    );
}

#[test]
fn names_that_latex_uses_itself() {
    let out = run(
        "#let rule(b) = figure(kind: \"rule\", supplement: [Rule], b)\n\
         #show figure.where(kind: \"rule\"): it => block[*Rule #context it.counter.display().* #it.body]\n\
         #rule[Never look back.] <r>\n\nSee @r.",
    );
    has(&out, &["\\newtheorem{ruleenv}{Rule}", "\\begin{ruleenv}"]);
}

#[test]
fn a_sign_that_latex_lacks_ends_a_proof() {
    let out = run("#block[_Proof._ Trivial. #h(1fr) $ballot$]");
    has(&out, &["\\begin{proof}\nTrivial.\n\\end{proof}"]);
    lacks(&out, &["\\includegraphics"]);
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

const FRENCH: &str = "#set text(lang: \"fr\")\n#set heading(numbering: \"1.\")\n= Un\n\
     *Théorème 1.1.* _Soit $x$._\n\n*Lemme 1.2.* _Soit $y$._\n";

#[test]
fn words_of_the_class_give_way_to_the_authors() {
    let acm = run_for(FRENCH, "acm-sigconf");
    has(
        &acm,
        &[
            "\\newtheorem{theorem}{Théorème}[section]",
            "\\newtheorem{lemma}[theorem]{Lemme}",
            "\\begin{theorem}",
        ],
    );
    // The names are taken here.
    let jmlr = run_for(FRENCH, "jmlr");
    has(&jmlr, &["\\newtheorem{theoreme}", "\\begin{theoreme}"]);
    let english = run_for(
        "#set heading(numbering: \"1.\")\n= One\n*Theorem 1.1.* _Let $x$._",
        "acm-sigconf",
    );
    lacks(&english, &["\\newtheorem"]);
}

#[test]
fn sections_keep_numbers_that_the_author_set() {
    let out = run(
        "#set heading(numbering: \"1.1\")\n#counter(heading).update(2)\n= Methods\n== Data\n\
         *Theorem 3.1.* _Let $x$._\n\n= Results\nText.",
    );
    has(
        &out,
        &[
            "\\setcounter{section}{2}\n\\section{Methods}",
            "\n\\subsection{Data}",
            "\\newtheorem{theorem}{Theorem}[section]",
        ],
    );
    assert_eq!(out.tex.matches("\\setcounter").count(), 1, "{}", out.tex);
    let plain = run("#set heading(numbering: \"1.1\")\n= A\n== B\n= C\n== D\nText.");
    lacks(&plain, &["\\setcounter"]);
    // Counts on, and only prints letters.
    let appendix = run("#set heading(numbering: \"1.1\")\n= A\n= B\n\
         #set heading(numbering: (..n) => numbering(\"A.1\", n.pos().first() - 2, ..n.pos().slice(1)))\n\
         = C\n== D\nText.");
    has(&appendix, &["\\append"]);
    lacks(&appendix, &["\\setcounter{section}"]);
}

#[test]
fn a_theorem_is_not_the_papers_template() {
    let out = run(
        "#let theorem(body) = block[*Theorem 1.* _#body _]\n\
         #align(center)[#text(17pt)[*On sums*]\n\nAnna Berg]\n\n\
         #theorem[Every even number that is greater than two is the sum of two primes, and every odd \
         number that is greater than five is the sum of three primes, as far as anyone has looked.]",
    );
    has(&out, &["\\title{On sums}", "\\begin{theorem}"]);
}

#[test]
fn springer_counts_as_the_author_does() {
    let source = "#set heading(numbering: \"1.\")\n= One\n*Theorem 1.1.* _Let $x$._\n\n\
         *Assumption 1.2.* _Let $y$._\n\n= Two\n*Lemma 2.1.* _Let $z$._\n\n#block[*Remark.* Fine.]";
    let out = run_for(source, "lncs");
    has(
        &out,
        &[
            "envcountsect,envcountsame",
            "\\spnewtheorem{assumption}[theorem]{Assumption}{\\bfseries}{\\itshape}",
        ],
    );
    lacks(&out, &["\\setcounter", "\\renewcommand{\\the"]);
    let own = run_for(
        "#set heading(numbering: \"1.\")\n= One\n*Theorem 1.* _Let $x$._\n\n*Lemma 1.* _Let $z$._\n\n*Lemma 2.* _Let $z$._",
        "lncs",
    );
    lacks(&own, &["envcount", "\\spnewtheorem"]);
    // This class counts by section, unless told otherwise.
    let acm = run_for(
        "#set heading(numbering: \"1.\")\n= One\n*Theorem 1.* _Let $x$._\n\n*Lemma 1.* _Let $z$._\n\n*Lemma 2.* _Let $z$._",
        "acm-sigconf",
    );
    has(
        &acm,
        &[
            "\\newtheorem{theorem}{Theorem}\n",
            "\\newtheorem{lemma}{Lemma}\n",
        ],
    );
}

const BAR: &str = "#set heading(numbering: \"1\")\n\
    #let theorem(title: none, body) = figure(kind: \"theorem\", supplement: [Theorem], numbering: \"1\",\n\
      block(width: 100%, stroke: (left: 2pt + red), inset: 1em, {\n\
        block(below: .8em, text(fill: red, weight: \"bold\")[Theorem #context counter(figure.where(kind: \"theorem\")).display()#if title != none [ (#title)]])\n\
        body\n\
      }))\n\
    #show figure.where(kind: \"theorem\"): it => it.body\n= One\n";

#[test]
fn a_heading_in_its_own_block_makes_one_theorem() {
    let out = run_for(
        &format!("{BAR}#theorem(title: \"Main\")[Even is even.] <thm>\n#theorem[Odd is odd.]"),
        "elsevier",
    );
    has(
        &out,
        &[
            "\\begin{theorem}[Main]\\label{thm}\nEven is even.\n\\end{theorem}",
            "\\begin{theorem}\nOdd is odd.\n\\end{theorem}",
        ],
    );
    lacks(&out, &["\\setcounter", "textcolor"]);
    let flow = run_for(
        "= One\n#block(text(blue)[*Definition 1.*])\n#block(inset: 1em)[A monitor is a machine.]",
        "elsevier",
    );
    has(
        &flow,
        &["\\begin{definition}\nA monitor is a machine.\n\\end{definition}"],
    );
}

#[test]
fn a_title_bar_is_the_heading() {
    let bar = |title: &str, text: &str| {
        format!(
            "= One\n#block(width: 100%, stroke: 1pt, {{\n\
             block(width: 100%, fill: navy, text(fill: white, weight: \"bold\")[{title}])\n\
             block(width: 100%, fill: silver, inset: 1em)[{text}]\n}})"
        )
    };
    let out = run_for(&bar("Lemma 1 (Small)", "The set is small."), "elsevier");
    has(
        &out,
        &["\\begin{lemma}[Small]\nThe set is small.\n\\end{lemma}"],
    );
    // Not white on white, and one frame.
    let out = run_for(&bar("Convention", "Never wrong."), "elsevier");
    has(
        &out,
        &["\\begin{framed}\n\\noindent \\textbf{Convention}\n\nNever wrong.\n\\end{framed}"],
    );
    lacks(&out, &["white", "\\fbox"]);
}

#[test]
fn the_printed_number_counts() {
    // Packages keep one state for all, and a figure kind for all.
    let source = "#let n = state(\"n\", (:))\n\
        #let thm(id, word, body) = figure(kind: \"thmenv\", supplement: word, numbering: \"1\",\n\
          context { let at = here(); n.update(d => { d.insert(id, d.at(id, default: 0) + 1); d }) }\n\
          + block[*#word #context n.get().at(id, default: 0).* #body])\n\
        #show figure.where(kind: \"thmenv\"): it => it.body\n= One\n\
        #thm(\"d\", \"Definition\")[A.]\n#thm(\"t\", \"Theorem\")[B.]\n#thm(\"t\", \"Theorem\")[C.]\n#thm(\"d\", \"Definition\")[D.]";
    let out = run_for(source, "elsevier");
    has(
        &out,
        &[
            "\\newtheorem{theorem}{Theorem}\n",
            "\\newtheorem{definition}{Definition}\n",
        ],
    );
    lacks(&out, &["\\setcounter", "\\renewcommand{\\the"]);
}

#[test]
fn counters_reset_inside_the_block_of_a_heading() {
    let source = "#set heading(numbering: \"1\")\n#let c = counter(\"x\")\n\
        #show heading.where(level: 1): it => block({ c.update(0); it })\n\
        #let thm(body) = block[#c.step()*Theorem #context counter(heading).get().first().#context c.display().* #body]\n\
        = One\n#thm[A.]\n#thm[B.]\n= Two\n#thm[C.]";
    let out = run_for(source, "elsevier");
    has(&out, &["\\newtheorem{theorem}{Theorem}[section]"]);
    lacks(&out, &["\\setcounter"]);
}

#[test]
fn a_number_of_another_form_is_printed_for_the_shared_counter() {
    let source = "#set heading(numbering: \"1.1\")\n= Zero\n= One\n== Sub\n\
        *Theorem 2.1.1.* _A._\n\n*Lemma 2.1.2.* _B._\n\n*Lemma 7b.* _C._";
    let out = run_for(source, "elsevier");
    has(
        &out,
        &[
            "\\newtheorem{lemma}[theorem]{Lemma}",
            "{\\renewcommand{\\thetheorem}{7b}%\n\\begin{lemma}",
        ],
    );
}

#[test]
fn springer_prints_the_word_proof_itself() {
    let source = "= One\n#block[_Proof (sketch)._ Easy. #h(1fr) $square$]\n\
        #block[_Proof sketch._ Easy. #h(1fr) $square$]\n#block[_Proof of Lemma 2._ Easy. #h(1fr) $square$]";
    let out = run_for(source, "lncs");
    has(
        &out,
        &[
            "\\begin{proofof}{Proof (sketch)}",
            "\\begin{proofof}{Proof sketch}",
            "\\begin{proofof}{Proof of Lemma 2}",
        ],
    );
    has(
        &run_for(source, "ieee"),
        &[
            "\\begin{proof}[Proof (sketch)]",
            "\\begin{proof}[Proof of Lemma 2]",
        ],
    );
}

const HEADED: &str = "#let thm(name, it: true) = body => figure(kind: \"thm\", supplement: name, numbering: \"1\", outlined: false, \
     [*#name.* #if it { emph(body) } else { body }])\n\
     #show figure.where(kind: \"thm\"): it => align(left, it.body)\n\
     #let theorem = thm(\"Theorem\")\n#let loose = thm(\"Theorem\", it: false)\n\
     #let hypothesis = thm(\"Hypothesis\", it: false)\n";

#[test]
fn a_kind_that_the_author_sets_upright_is_a_definition() {
    let out = run_for(
        &format!(
            "{HEADED}#hypothesis[The measure is tempered.]\n\n\
             #theorem[All is well.]\n"
        ),
        "ams",
    );
    let (plain, definitions) = out.tex.split_once("\\theoremstyle{definition}").unwrap();
    assert!(plain.contains("{theorem}"), "{}", out.tex);
    assert!(definitions.contains("{hypothesis}"), "{}", out.tex);
}

#[test]
fn where_all_statements_are_upright_the_journal_decides() {
    let out = run_for(&format!("{HEADED}#loose[All is well.]\n"), "ams");
    assert!(
        !out.tex.contains("\\theoremstyle{definition}"),
        "{}",
        out.tex
    );
}

#[test]
fn jmlr_proofs_have_their_own_heading() {
    let out = run_for(
        &format!(
            "{HEADED}#theorem[All is well.] <t>\n\n\
             #block[_Proof of #ref(<t>)._ Trivial. #h(1fr) $square$]\n"
        ),
        "jmlr",
    );
    assert!(
        out.tex
            .contains("\\begin{proofof}{Proof of Theorem~\\ref{t}}\nTrivial.\n\\end{proofof}"),
        "{}",
        out.tex
    );
}

#[test]
fn an_end_mark_without_a_proof_stands_at_the_margin() {
    let out = run_for("Finite moments follow. #h(1fr) $square$\n\nNext.", "ieee");
    assert!(
        out.tex.contains("follow.\\hspace*{\\fill}$\\square$\n"),
        "{}",
        out.tex
    );
}

#[test]
fn claims_are_counted_within_their_theorem() {
    let source = "*Theorem 1.* _All is well._\n\n*Claim 1.1.* _One._\n\n*Claim 1.2.* _Two._\n\n\
                  *Theorem 2.* _More._\n\n*Claim 2.1.* _Three._\n";
    let out = run_for(source, "lncs");
    assert!(
        out.tex.contains("\\spnewtheorem{claimenv}{Claim}[theorem]"),
        "{}",
        out.tex
    );
    assert!(!out.tex.contains("\\renewcommand{\\the"), "{}", out.tex);
    let out = run_for(source, "ams");
    assert!(
        out.tex.contains("\\newtheorem{claim}{Claim}[theorem]"),
        "{}",
        out.tex
    );
    assert!(
        !out.tex.contains("\\renewcommand{\\theclaim"),
        "{}",
        out.tex
    );
}

/// A theorem in the way of many home-made templates.
const STATEMENT: &str = "#let s(kind, body, name: none) = figure(kind: \"r\", supplement: kind, numbering: \"1\", \
    block(align(left, [*#kind #context counter(figure.where(kind: \"r\")).display(\"1\").* #if name != none [(#name) ]#emph(body)])))\n";

#[test]
fn acm_keeps_out_of_the_papers_counters() {
    // The class would define `lemma` to count by our `theorem`.
    let source = format!(
        "{STATEMENT}#s([Corollary])[A is small.]\n#s([Theorem])[B is small.]\n#s([Lemma])[C.]"
    );
    let out = run_for(&source, "acm-sigconf");
    has(&out, &["acmthm=false", "\\newtheorem{theorem}"]);
}

#[test]
fn a_name_behind_the_full_stop() {
    let source = format!(
        "{STATEMENT}#s([Theorem], name: [Existence and uniqueness])[A solution exists.]\n\
         #block[*Definition 2.* (Parameters) The game has one.]\n\
         #block[*Definition 3.* (We write $x$ for it.) The game has one.]"
    );
    let out = run(&source);
    has(
        &out,
        &[
            "\\begin{theorem}[Existence and uniqueness]\nA solution",
            "\\begin{definition}[Parameters]\nThe game",
            "(We write $x$ for it.) The game",
        ],
    );
    lacks(&out, &["\\emph{A solution"]);
}

#[test]
fn springer_takes_the_words_of_the_paper() {
    let source = "#set text(lang: \"de\")\n#block[*Satz 1.* _A ist klein._]\n#block[*Folgerung 1.* _B ist klein._]\n\
                  #block[_Beweisskizze._ Klar. #h(1fr) $square$]";
    has(
        &run_for(source, "lncs"),
        &[
            "\\AtBeginDocument{\\renewcommand{\\theoremname}{Satz}}",
            "\\AtBeginDocument{\\renewcommand{\\corollaryname}{Folgerung}}",
            "\\begin{proofof}{Beweisskizze}",
        ],
    );
    let english = "#block[*Theorem 1.* _A is small._]";
    lacks(&run_for(english, "lncs"), &["\\theoremname"]);
}

#[test]
fn theorems_by_section_need_numbered_sections() {
    let source = "#set heading(numbering: \"1\")\n= One\n#block[*Theorem 1.1.* _A._]\n= Two\n#block[*Theorem 2.1.* _B._]";
    has(&run_for(source, "prl"), &["\\setcounter{secnumdepth}{3}"]);
}

#[test]
fn sketches_in_other_languages() {
    for word in ["Esquisse de la preuve", "Beweisidee", "Idea of the proof"] {
        let source = format!("#block[_{word}._ Clear. #h(1fr) $square$]");
        has(&run(&source), &[&format!("\\begin{{proof}}[{word}]")]);
    }
}

#[test]
fn a_drawn_end_mark_is_the_mark_of_the_proof() {
    for sign in [
        "square.filled.small",
        "square.stroked.small",
        "square.filled",
        "lozenge.filled",
    ] {
        let source = format!("#let beweis(x) = [_Beweis._ #x #h(1fr) ${sign}$ \\ ]\n#set text(lang: \"de\")\n#beweis[Klar.]\n\nText.");
        let out = run(&source);
        has(&out, &["\\begin{proof}"]);
        lacks(&out, &["includegraphics", "square"]);
    }
}

#[test]
fn a_number_before_the_word_belongs_to_the_heading() {
    let out = run(
        "#set heading(numbering: \"1.\")\n= One\n*1.1. Definition.* A set is small.\n\n\
         *1.2. Theorem* (Main)*.* _Sets are big._\n\n(1.3) *Corollary.* _Four._\n\n\
         *Theorem 1.2* says something, and this is no statement.",
    );
    has(
        &out,
        &[
            "\\begin{definition}\nA set is small.",
            "\\begin{theorem}[Main]\nSets are big.",
            "\\begin{corollary}\nFour.",
            "\\textbf{Theorem 1.2} says something",
        ],
    );
}

#[test]
fn a_name_that_only_the_rule_knows() {
    let out = run(
        "#let thm(k, name, b) = figure(kind: \"thm\", supplement: k, numbering: \"1\", [#metadata(name)#b])\n\
         #show figure.where(kind: \"thm\"): it => block(width: 100%, align(left)[*#it.supplement \
         #context it.counter.display(\"1\")* (#it.body.children.first().value)*.* #it.body])\n\
         = One\n#thm(\"Lemma\", \"Lindström\")[Sets are big.] <a>\nSee @a.",
    );
    has(&out, &["\\begin{lemma}[Lindström]\\label{a}"]);
}

#[test]
fn a_statement_may_begin_with_another() {
    let out = run(&format!(
        "{SHARED}= One\n#theorem[Sets.] <a>\n#definition[Theorem 1 says that sets are big.]"
    ));
    has(&out, &["Theorem 1 says that sets are big."]);
}

#[test]
fn ornaments_around_statements_go() {
    // The triangles of LIPIcs, written in several ways.
    for (left, right) in [
        (
            "#text(7pt, gray, sym.triangle.filled.r)",
            "#text(gray, sym.triangle.filled.l)",
        ),
        ("$triangle.filled.r$", "$triangle.filled.l$"),
        ("#text(gray)[▶\u{fe0e}]", "◀\u{fe0e}"),
        ("▸", "◂"),
    ] {
        let source = format!(
            r##"
#let thm(body) = figure(kind: "thm", supplement: [Theorem], block(width: 100%)[{left} *Theorem #context counter(figure.where(kind: "thm")).display()*#[*.*] #emph(body)])
#show figure.where(kind: "thm"): it => it.body
#let proof(body) = block(width: 100%)[*Proof.* #body #h(1fr) {right}]
= One
#thm[Every group is small.] <t>
By @t it is.
#proof[Count the elements.]
"##
        );
        let out = run(&source);
        has(
            &out,
            &[
                "\\label{t}\nEvery group is small.",
                "\\begin{proof}\nCount the elements.\n\\end{proof}",
            ],
        );
    }
}

#[test]
fn proofs_of_a_live_reference() {
    let out = run(r#"
#set heading(numbering: "1.")
#show figure.where(kind: "thm"): it => it.body
#let proof(title, body) = block[*#title.* #body #h(1fr) $square$]
= One
#figure(kind: "thm", supplement: [Theorem], block[*Theorem 1.* _All is well._]) <t>
#proof[Proof of @t][Look.]
"#);
    has(
        &out,
        &["\\begin{proof}[Proof of Theorem~\\ref{t}]\nLook.\n\\end{proof}"],
    );
}

#[test]
fn a_name_that_only_the_show_rule_prints() {
    let out = run(r##"#show figure.where(kind: "thm-group"): fig => {
  let (style, name) = fig.caption.body.value
  block(width: 100%)[*#fig.supplement #fig.counter.display(fig.numbering)#if name != none [ (#name)].* #emph(fig.body)]
}
#let lemma(name: none, body) = figure(
  body, kind: "thm-group", supplement: "Lemma", numbering: "1", caption: metadata(("plain", name)),
)
= Introduction
Some text.
#lemma(name: "Gessel–Viennot")[$ a = b, $ where all is well.]
#lemma[It has no name (Smith).]
"##);
    has(
        &out,
        &[
            "\\begin{lemma}[Gessel--Viennot]",
            "\\begin{lemma}\nIt has no name",
        ],
    );
}

#[test]
fn the_number_that_a_show_rule_prints_counts() {
    let source = r##"#set heading(numbering: "1.1")
#show heading.where(level: 1): it => { counter(figure.where(kind: "satz")).update(0); it }
#show figure.where(kind: "satz"): it => block({
  set align(left)
  strong[#it.supplement #context counter(heading).get().first().#context it.counter.display()]
  if it.caption != none [ (#it.caption.body)]
  [.]
  parbreak()
  it.body
})
#let satz(word, title, body) = figure(kind: "satz", supplement: word, caption: title, numbering: "1", { set align(left); body })
#align(center)[#text(17pt)[*A title*]\ Ada Smith]
= One
#satz("Definition", none)[A word means this.]
#satz("Lemma", [Birkhoff])[It holds.] <l>
= Two
#satz("Definition", none)[Another word means that.]
#satz("Lemma", none)[It holds too.] <m>
See @l and @m.
"##;
    let out = run_for(source, "ieee").tex;
    assert!(out.contains("[section]"), "{out}");
    assert!(!out.contains("\\setcounter"), "{out}");
}

#[test]
fn a_note_below_a_table_is_no_statement() {
    let out = run("#align(center)[#text(17pt)[*A title*]\\ Ada Smith]\n= One\nText.\n\
         #figure({ table(columns: 2)[a][b]; align(left, block(text(size: 9pt)[_Note._ Means of five runs.])) }, \
         caption: [Scores.])\nMore text.");
    has(&out, &["Means of five runs."]);
    lacks(&out, &["\\begin{note}", "\\newtheorem"]);
    assert!(out.tex.contains("Note."), "{}", out.tex);
}

#[test]
fn statements_in_floats_and_grids_are_defined() {
    let out = run(
        "#align(center)[#text(17pt)[*A title*]\\ Ada Smith]\n= One\nText.\n\
         #figure(block[*Definition 4.* A tree is a graph.], caption: [What we need.])\n\
         #grid(columns: 2, block[*Lemma 2.* Left.], block[*Remark.* Right.])\n",
    );
    for kind in ["definition", "lemma", "remark"] {
        assert_eq!(
            out.tex.contains(&format!("\\begin{{{kind}}}")),
            out.tex.contains(&format!("{{{kind}}}{{")) || out.tex.contains(&format!("{{{kind}}}[")),
            "{kind}\n{}",
            out.tex
        );
    }
    has(&out, &["A tree is a graph.", "Left.", "Right."]);
}

#[test]
fn statements_in_cells_and_notes_are_text() {
    let out = run(
        "#align(center)[#text(17pt)[*A title*]\\ Ada Smith]\n= One\n\
         *Lemma 1.* In the text.\n\n\
         #figure(table(columns: 2)[#block[*Lemma 2 (Small).* In a cell.]][b], caption: [T.])\n\
         Words#footnote[#block[*Lemma 3.* In a note.]] and more.\n\n\
         *Lemma 4.* Again.",
    );
    has(
        &out,
        &[
            "\\textbf{Lemma 2 (Small).} In a cell.",
            "\\textbf{Lemma 3.} In a note.",
            "\\setcounter{lemma}{3}",
        ],
    );
    assert_eq!(out.tex.matches("\\begin{lemma}").count(), 2, "{}", out.tex);
}

#[test]
fn a_picture_first_in_a_statement_stands_below_its_heading() {
    let paper = |part: &str| {
        "#let ejemplo = figure.with(kind: \"example\", supplement: [Example])\n\
         #show figure.where(kind: \"example\"): it => block[*#it.supplement #it.counter.display().* #it.caption.body #it.body]\n\
         = Zero\n= One\n#ejemplo(caption: [A long name of the example.], PART)\n\nText.\n\n\
         #ejemplo(caption: [Code.], ```py\nx = 1\n```)"
            .replace("PART", part)
    };
    let pictures = [
        "line(length: 50%, angle: 10deg)",
        "box(width: 90pt, height: 20pt, place(line(length: 50pt, angle: 10deg)))",
    ];
    for journal in ["ieee", "lncs", "acm-sigconf"] {
        for picture in pictures {
            let tex = run_for(&paper(picture), journal);
            has(
                &tex,
                &[
                    "[A long name of the example]\\leavevmode\n\\begin{center}\n\\includegraphics",
                    "[Code]\\leavevmode\n",
                ],
            );
        }
    }
}

#[test]
fn any_sign_alone_after_the_last_sentence_ends_the_proof() {
    for sign in ["square.filled.tiny", "star.op", "diamond.filled"] {
        let source = format!("_Proof._ By induction on $n$. #h(1fr) ${sign}$\n\nText.");
        let out = run(&source);
        has(&out, &["\\begin{proof}", "on $n$.\n\\end{proof}"]);
        lacks(&out, &["includegraphics", "blacksquare", "star", "ding"]);
    }
    // The class has nothing like this one.
    has(
        &run("_Proof._ By induction on $n$. #h(1fr) $tack.l$\n\nText."),
        &["$\\dashv$"],
    );
    has(
        &run("_Proof._ By induction on $n$. #h(1fr) $triangle.stroked.t$\n\nText."),
        &["$\\triangle$"],
    );
    // A result is no end mark.
    has(
        &run("_Proof._ We show $A$. So $A = infinity$.\n\nText."),
        &["\\infty"],
    );
}

#[test]
fn a_statement_with_a_typed_number_keeps_it() {
    let out = run(
        "#let thm(body, num: auto) = figure(kind: \"thm\", supplement: \"Theorem\",\n\
         numbering: if num == auto { \"1\" } else { none }, block(width: 100%, align(left)[*Theorem\n\
         #if num == auto { context counter(figure.where(kind: \"thm\")).display() } else { num }*. #body]))\n\
         = One\n#thm[All oxen stand.] <a>\n\n#thm[No ox walks.]\n\n= Two\nWe say it again.\n\n\
         #thm(num: [1])[All oxen stand.]\n\n#thm[Some oxen sing.]\n\nSee @a.",
    );
    let again = out.tex.split("We say it again").nth(1).unwrap();
    assert!(
        again.contains("thetheorem}{1}") || again.contains("\\ref{a}"),
        "{}",
        out.tex
    );
    assert!(!out.tex.contains("theorem*"), "{}", out.tex);
}

#[test]
fn statements_in_one_block_stay_apart() {
    let out = run(
        "= One\nWe tested three:\n\n#block(inset: (left: 0.5in))[\n#set par(first-line-indent: 0pt)\n\
         *Hypothesis 1.* Oxen eat grass in the evening.\n\nThey also drink.\n\n*Hypothesis 2.* Yaks do so in the morning.\n\n\
         *Hypothesis 3.* Goats never stop.\n]\n\nWe go on.",
    );
    assert_eq!(
        out.tex.matches("\\begin{hypothesis}").count(),
        3,
        "{}",
        out.tex
    );
    assert!(
        out.tex.contains("They also drink.\n\\end{hypothesis}"),
        "{}",
        out.tex
    );
}

#[test]
fn a_corollary_counted_under_its_theorem_stays_there_in_acmart() {
    let tex = run_for(
        "#set heading(numbering: \"1.\")\n#let c = counter(\"t\")\n#let k = counter(\"k\")\n\
         #show heading.where(level: 1): it => { c.update(0); it }\n\
         #let thm(w, b) = { c.step(); k.update(0); block[*#w #context [#counter(heading).get().at(0).#c.get().at(0)].* _#b _] }\n\
         #let cor(b) = { k.step(); block[*Corollary #context [#counter(heading).get().at(0).#c.get().at(0).#k.get().at(0)].* _#b _] }\n\
         = One\n#thm[Lemma][Oxen eat.]\n#thm[Theorem][Oxen stand.]\n#cor[Some oxen stand.]\n#cor[One ox stands.]\n= Two\n#thm[Theorem][Oxen go.]\n#cor[One goes.]",
        "acm-sigconf",
    )
    .tex;
    assert!(
        tex.contains("\\newtheorem{corollary}{Corollary}[theorem]"),
        "{tex}"
    );
}

#[test]
fn an_end_mark_of_any_size_is_printed_once() {
    for mark in [
        "$square.filled.tiny$",
        "$square.filled.small$",
        "text(8pt, $square.stroked$)",
        "text(fill: gray, $square.filled$)",
        "$script(square.filled)$",
        "$ballot$",
    ] {
        let mark = mark.replace("text(", "#text(");
        let out = run(&format!(
            "= One\n#let Proof(body) = block[#emph[Proof.] #body #h(1fr) {mark}]\n#Proof[By counting the oxen.]\nNext."
        ));
        assert!(
            out.tex.contains("By counting the oxen.\n\\end"),
            "{mark}\n{}",
            out.tex
        );
    }
}

#[test]
fn a_list_right_behind_the_number_is_no_name() {
    for mark in ["(a)", "(i)", "(1)"] {
        let out = run(&format!(
            "= Hills\nText.\n\n*Theorem 1.* _{mark} Oxen stand. (b) Cows lie._\n\nMore."
        ));
        has(&out, &[&format!("{mark} Oxen stand. (b)")]);
        lacks(&out, &["\\begin{theorem}["]);
    }
    let out = run("= Hills\nText.\n\n*Theorem 1* (Oxen). _They stand._\n\nMore.");
    has(&out, &["\\begin{theorem}[Oxen]"]);
}

#[test]
fn lists_in_a_statement_in_italics_are_part_of_it() {
    let out = run("= Hills\nText.\n\n#let thm(b) = block[*Theorem 1.* #emph(b)]\n#thm[Oxen stand:\n+ $a$ and $b$;\n+ all is well.\n]\n\nMore.");
    has(&out, &["\\item $a$ and $b$;", "\\item all is well."]);
    let out = run("= Hills\nText.\n\n#let thm(b) = block[*Theorem 1.* #emph(b)]\n#thm[Oxen stand:\n+ we $a$ #emph[and] $b$;\n]\n\nMore.");
    has(&out, &["\\item we $a$ \\emph{and} $b$;"]);
}

#[test]
fn a_statement_that_is_talked_about_is_no_statement() {
    let shown = run(
        "= Hills\nWe count.\n\n*Hypothesis 1* is confirmed, as the oxen stood.\n\n*Hypothesis 2*: with the hill taken away, nothing is left.",
    )
    .tex;
    assert!(!shown.contains("begin{hypothesis}"), "{shown}");
}

#[test]
fn an_end_mark_behind_a_formula_is_the_only_one() {
    let shown = run(
        "= Hills\nWe count.\n\n#block[_Proof._ Count them, and let $o = n_1$.#h(1fr)⊣]\n\nMore oxen.",
    )
    .tex;
    assert!(
        shown.contains("\\renewcommand{\\qedsymbol}{$\\dashv$}"),
        "{shown}"
    );
    assert!(!shown.contains("$. $\\dashv$"), "{shown}");
}

#[test]
fn statements_made_by_hand_take_the_label_beside_them() {
    let source = r#"#let thm = counter("t")
#show ref: it => { let e = it.element; if e != none and e.func() in (metadata, block, strong) { link(it.target)[Item #thm.at(it.target).first()] } else { it } }
#let before(k, lab, b) = [#thm.step()#metadata(k)#lab*#k #context thm.display().* #emph(b)]
#let behind(k, lab, b) = [#thm.step()#block[*#k #context thm.display().* #emph(b)]#lab]
#let within(k, lab, b) = [#thm.step()#strong[#k #context thm.display().]#lab #emph(b)]
= One
#before("Lemma", <a>)[Every group is a group.]

#behind("Corollary", <b>)[Every field is a field.]

#within("Proposition", <c>)[Every set is a set.]

By @a, @b, @c. A word #metadata(1)<w> in text, see #link(<w>)[there].
"#;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.typ");
    std::fs::write(&path, source).unwrap();
    let tex = byetex_export::export(&path, &byetex_export::Options::default())
        .unwrap()
        .tex;
    for label in [
        "\\begin{lemma}\\label{a}",
        "\\begin{corollary}\\label{b}",
        "\\begin{proposition}\\label{c}",
        "A word \\phantomsection\\label{w}in text",
    ] {
        assert!(tex.contains(label), "missing {label}\n{tex}");
    }
}
