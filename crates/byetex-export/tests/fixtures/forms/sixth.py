"""A sixth set, written after the fifth one passed. Run like cases.py."""
import cases
from cases import case

cases.C.clear()
E = "Bees were kept behind the school, and every pupil had to know the queen of at least one hive. "
G = "Hinter der Schule standen Bienen, und jeder Schüler musste die Königin wenigstens eines Stocks kennen. "
F = "On élevait des abeilles derrière l'école, et chaque élève devait connaître la reine d'une ruche. "
I = "Dietro la scuola si tenevano le api, e ogni alunno doveva conoscere la regina di almeno un'arnia. "


def top(title, name, lang="en", numbers='"1.1"'):
    return f'''#let conf(title, authors, doc) = {{
  set text(lang: "{lang}", 10.5pt)
  set heading(numbering: {numbers})
  show heading: set text(fill: rgb("#223344"))
  align(center, {{
    text(17pt, strong(title)); v(6pt)
    authors.map(a => a.name + " (" + a.at + ")").join(", ")
  }})
  doc
}}
#show: doc => conf([{title}], ((name: "{name}", at: "School of Bees"),), doc)
'''


EN, DE, FR, IT = top("Bees behind the School", "Nora Finch"), top("Bienen hinter der Schule", "Nora Fink", "de"), top("Les abeilles de l'école", "Nora Pinson", "fr"), top("Le api della scuola", "Nora Fringuelli", "it")
PLAIN = top("Bees behind the School", "Nora Finch", numbers="none")
P1, P2 = "square(size: 32mm, fill: yellow)", "rect(width: 42mm, height: 32mm, fill: black)"

case("w-steps-tight", f'= Work\n{E}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Find the queen], table(columns: 2, stroke: none, inset: 2pt, align: (right, left), table.header([*\\#*], [*Step*]), [1], [open hive $h$], [2], [*while* queen not seen *do*], [3], [#h(1em)turn a frame], [4], [close hive $h$]))', [r"turn a frame", r"close hive"], [r"\\Comment\{"], head=EN)
case("w-steps-italian", f'= Lavoro\n{I}\n#figure(kind: "algorithm", supplement: [Algoritmo], caption: [Cercare la regina], grid(columns: (1.5em, 1fr), align: left, row-gutter: 4pt, [1.], [*ingresso:* arnia $h$], [2.], [*finché* la regina manca *fai*], [3.], [#h(1em)gira un telaio], [4.], [*restituisci* regina]))', [r"algorithmic\}\[1\]", r"gira un telaio"], [r"\\Comment\{"], head=IT)
case("w-steps-lines", f'#show raw.where(lang: "pseudo"): it => {{ set text(font: "Libertinus Serif"); it }}\n= Work\n{E}\n```pseudo\n1  open hive\n2  while queen not seen\n3    turn a frame\n4  close hive\n```', [r"turn a frame"], [r"\\Comment"], head=EN)
case("w-pics", f'= Data\n{E}\n#figure(stack(dir: ltr, spacing: 8mm, {P1}, {P2}), caption: [Hive from the front (left) and from the side (right).])', [r"includegraphics"], [r"\\\\\[1ex\]"], ("ieee", "acm-sigconf", "lncs"), head=EN)
case("w-pics-four", f'= Données\n{F}\n#figure(grid(columns: 4, gutter: 3mm, {", ".join(["circle(radius: 9mm, fill: yellow)"] * 4)}, [(a)], [(b)], [(c)], [(d)]), caption: [Quatre ruches, (a) à (d).])', [r"includegraphics"], [], ("ieee", "elsevier"), head=FR)
case("w-notes-sup", f'= Law\n{E}#super[1] {E}#super[2]\n\n= Notes\n1. Finch, _Bees_, 4.\n2. Finch, note 1, 9.', [r"\\textsuperscript\{1\}|\$\^\{?1", r"note[~ ]1, 9"], [], head=EN)
case("w-notes-it", f'= Diritto\n{I}#footnote[Fringuelli, _Le api_, p. 3.] {I}#footnote[Ivi, p. 5.] {I}#footnote[Fringuelli, op. cit. (nota 1), p. 9.]', [r"nota[~ ]1"], [], ("elsevier", "prl"), head=IT)
case("w-ass", f'= Annahmen\n{G}\n\n#block(width: 100%, inset: 6pt, fill: luma(240))[*Annahme 1.* Bienen fliegen.\n\n*Annahme 2.* Königinnen selten.]\n\n{G}', [r"Bienen fliegen", r"Königinnen selten"], [r"fliegen\. *\\textbf"], head=DE)
case("w-def-ex", f'= Notions\n{E}\n\n*Definition 1.* A hive is a box with bees.\n\n*Example 1.* This one.\n\n*Definition 2.* A queen is a bee with a hive.\n\n{E}', [r"(?s)box with bees\.\s*\\end\{", r"(?s)bee with a hive\.\s*\\end\{"], [], head=EN)
case("w-qed-text", f'= Main\n#block[*Lemma 1.* _Bees fly._]\n#block[_Proof._ Look up. #h(1fr) $qed$]\n#block[*Lemma 2.* _Queens do not._]\n#block[_Proof._ Look down. #h(1fr) $qed$]', [r"(?s)Look up\.\s*\\(end|qed)", r"(?s)Look down\.\s*\\(end|qed)"], [r"square"], head=EN)
Q = "I was more afraid of the teacher than of the bees, and he was more afraid of the queen than of all of us."
case("w-quote-bar", f'= Voices\n{E}\n\n#block(inset: (left: 1.2em, right: 1.2em))[#set par(justify: false)\n#{{"“"}}{Q}#{{"”"}} #text(gray)[P07]]\n\n{E}', [r"(?s)\\begin\{quot.*P07"], [], head=EN)
case("w-quote-fn", f'#let verbatim(who, body) = pad(left: 2.5em, right: 1em, {{ set text(0.95em); body; [ (#who)] }})\n= Voix\n{F}\n\n#verbatim("E3")[J’avais plus peur du maître que des abeilles, et il avait plus peur de la reine que de nous tous.]\n\n{F}', [r"(?s)\\begin\{quot.*E3"], [], head=FR)
case("w-quote-none", f'= Data\n{E}\n\n#pad(left: 1em)[$ x = y + z $]\n\n#pad(left: 1em)[Short line.]\n\n{E}', [r"Short line"], [r"\\begin\{quot"], head=EN)
P = "\n\n" + E * 3 + "\n\n"
case("w-head-mixed", f'= Bees{P}*Frames.* {E}\n\n_1.1 Frames_{P}_1.2 Smoke_{P}= Results{P}', [r"\\subsection\{Frames\}", r"\\subsection\{Smoke\}"], [], head=EN)
case("w-head-size", f'#text(14pt)[*1 Introduction*]{P}#text(14pt)[*2 Bees*]{P}#text(12pt)[*2.1 Frames*]{P}#text(12pt)[*2.2 Smoke*]{P}#text(11pt)[*2.2.1 Cold smoke*]{P}#text(14pt)[*3 Results*]{P}', [r"\\subsection\*?\{Frames\}", r"\\subsubsection\*?\{Cold smoke\}"], [], head=PLAIN)
case("w-head-block", f'#let h1(t) = block(sticky: true, above: 1.4em, text(13pt, strong(t)))\n#h1[1. Introduction]{P}#h1[2. Bees]{P}#h1[3. Conclusion]{P}', [r"\\section\*?\{Bees\}"], [r"enumerate"], head=PLAIN)
case("w-list-not-head", f'= Rules\n{E}\n\n1. *Open the hive.*\n2. *Find the queen.*\n3. *Close the hive.*\n\n{E}', [r"\\item"], [r"\\(sub)?section\*?\{Open"], head=EN)
case("w-ex", f'#let n = counter("ling")\n#let ex(b) = {{ n.step(); pad(left: 1em, grid(columns: (2em, 1fr), context [(#n.display())], b)) }}\n= Daten\n{G}\n#ex[Die Biene fliegt.]\n#ex[\\*Die fliegt Biene.]\n\n{G}', [r"Die Biene fliegt", r"Die fliegt Biene"], [], head=DE)
B = f"= Hive <m>\n{E}\n== Frames <s>\n{E}\n== Smoke <t>\n{E}\n= Results <r>\n{E}\n"
case("w-ask-chain", '#let path(l) = context { let me = query(l).first(); let ups = query(selector(heading.where(level: 1)).before(me.location())); [#ups.last().body → #me.body] }\n' + B + 'See #path(<t>).', [r"See Hive .{1,30} Smoke"], [], head=EN)
case("w-ask-bump", '#let c = counter("claim")\n#let claim(b) = { c.step(level: 2); block[*Claim #context { let v = c.get(); assert(v.len() == 2, message: repr(v)); numbering("1.1", counter(heading).get().first(), v.last()) }.* #b] }\n' + B + '#claim[Bees fly.]\n#claim[Queens walk.]', [r"Bees fly", r"Queens walk"], [], head=EN)
case("w-ask-here", B + '#context { let before = query(selector(heading).before(here())); let after = query(selector(heading).after(here())); [#before.len() headings are above and #after.len() below.] }\n= End\nDone.', [r"4 headings are above and 1 below"], [], head=EN)
case("w-ask-try", '#show heading.where(level: 2): it => { let t = it.body.text; assert(t.len() > 2); let nums = context { let c = counter(heading).get(); if c.at(1) == 1 [first] else [later] }; it }\n' + B, [r"\\subsection\{Smoke\}"], [], head=EN)
case("w-ask-pos", B + '#context { let a = locate(<m>).position(); let b = locate(<r>).position(); if a.page == b.page and a.y < b.y [The hive is above the results.] else [Somewhere else.] }', [r"The hive is above the results"], [r"Somewhere else"], head=EN)
case("w-ask-footer", '#set page(footer: context { let hs = query(selector(heading).before(here())); if hs.len() == 0 { return }; let l = hs.last(); [#numbering("1.1", ..counter(heading).at(l.location())) #l.body] })\n' + B, [r"\\subsection\{Frames\}"], [], head=EN)
case("w-ask-math", '#let eqn(l) = context { let e = query(l).first(); numbering(e.numbering, ..counter(math.equation).at(e.location())) }\n#set math.equation(numbering: "[1]")\n' + B + '$ a = b $ <e1>\n$ b = c $ <e2>\nFrom #eqn(<e1>) and #eqn(<e2>).', [r"From .{1,24} and .{1,24}\."], [], head=EN)

if __name__ == "__main__":
    cases.main()
