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
