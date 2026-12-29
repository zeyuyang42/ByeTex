"""A second set, written after the first one passed. Run like cases.py."""
import cases
from cases import case, ALL

cases.C.clear()
L = "Wir haben die Ziegen auf der Alm gezählt, jeden Morgen und bei jedem Wetter, bis der Schnee kam. "
F = "Nous avons compté les chèvres de la montagne chaque matin et par tous les temps. "
E = "Goats were counted each morning in all weathers until the first snow closed the pass. "
T = '''#set page(paper: "a4", margin: 2.5cm)
#set text(font: "Libertinus Serif", size: 10.5pt)
#align(center, text(16pt, weight: "bold")[{t}])
#align(center)[{a}]
#v(1em)
'''
EN = T.format(t="Goats of the High Pass", a="Berta Kull")
DE = '#set text(lang: "de")\n' + T.format(t="Ziegen am hohen Pass", a="Berta Kull")
FR = '#set text(lang: "fr")\n' + T.format(t="Les chèvres du col", a="Berthe Colle")

# steps ---------------------------------------------------------------------
case("a-list-numbers", f'= Method\n{E}\n#figure(kind: "algo", supplement: "Algorithm", caption: [Goat walk])[\n#set align(left)\n#set text(9pt)\n#let l(n, d, b) = block(spacing: 0.5em, grid(columns: (1.5em, d * 1.2em, 1fr), align: (right, left, left), column-gutter: 0.4em, text(gray)[#n], [], b))\n#l(1, 0)[*while* goats remain *do*]\n#l(2, 1)[$g <- "next"()$]\n#l(3, 1)[*if* $g$ is white *then*]\n#l(4, 2)[$w <- w + 1$]\n#l(5, 0)[*return* $w$]\n]\n',
     [r"algorithmic\}\[1\]", r"\$w \\leftarrow w \+ 1\$", r"\\While|\\textbf\{while\}"], [r"\\Comment\{", r"textcolor"], head=EN)
case("a-two-tables", f'= Method\n{E}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Walk], table(columns: (auto, 1fr), stroke: none, align: (right, left), table.hline(), [1.], [*let* $w = 0$], [2.], [*for* goat $g$ *do*], [3.], [#h(12pt)*if* white *then* $w <- w + 1$], [4.], [*return* $w$], table.hline()))',
     [r"algorithmic\}\[1\]", r"white"], [r"\\Comment\{"], head=EN)
case("a-line-cited", f'= Method\n{E} Line 3 of @a does the work.\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Walk], grid(columns: (1.5em, 1fr), row-gutter: 0.5em, align: left, [1], [*input* goats $G$], [2], [*for* $g in G$ *do*], [3], [#h(1em)$w <- w + 1$], [4], [*return* $w$])) <a>',
     [r"algorithmic\}\[1\]", r"Line~?\s?3", r"\\State[^\n]*input"], [r"\\Require"], head=EN)
case("a-tuerkish", f'= Yöntem\nKeçileri saydık.\n#figure(kind: "algoritma", supplement: [Algoritma], caption: [Sayım], grid(columns: 2, column-gutter: 1em, align: left, [1:], [*girdi* $G$], [2:], [*her* $g in G$ *için*], [3:], [#h(2em)$w <- w + 1$], [4:], [*döndür* $w$]))',
     [r"algorithmic\}\[1\]", r"Algoritma", r"hspace\{[\d.]+em\}\$w"], [r"\\Comment\{"], head=EN)
# pictures ------------------------------------------------------------------
G1 = 'rect(width: 100%, height: 25mm, fill: gradient.linear(red, blue))'
G2 = 'ellipse(width: 100%, height: 25mm, fill: olive)'
case("p-spanish", f'= Datos\nContamos cabras.\n#figure(grid(columns: (1fr, 1fr), column-gutter: 8pt, {G1}, {G2}), caption: [Cabras (izquierda) y ovejas (derecha).])', [r"figure\*"], [r"\\\\\[1ex\]"], ("ieee", "acm-sigconf"), head=EN)
case("p-text-german", f'= Daten\n{L} Im linken Teil von @x sieht man die Alm, rechts das Tal.\n#figure(grid(columns: (1fr, 1fr), column-gutter: 8pt, {G1}, {G2}), caption: [Alm und Tal.]) <x>', [r"figure\*"], [r"\\\\\[1ex\]"], ("ieee",), head=DE)
case("p-align", f'= Data\n{E}\n#figure({{ box(width: 48%, {G1}); h(1fr); box(width: 48%, {G2}) }}, caption: [Left: goats. Right: sheep.])', [r"figure\*"], [r"\\\\\[1ex\]"], ("ieee",), head=EN)
case("p-three", f'= Data\n{E}\n#figure(grid(columns: 3, column-gutter: 6pt, {G1}, {G2}, {G1}), caption: [Goats (left), sheep (centre) and cows (right).])', [r"figure\*"], [r"\\\\\[1ex\]"], ("ieee",), head=EN)
case("p-turn-left", f'= Data\n{E}\n#figure(rect(width: 5cm, height: 3cm), caption: [Goats that turn left at the pass.])', [r"\\begin\{figure\}"], [r"figure\*"], ("ieee",), head=EN)
case("p-rows", f'= Data\n{E}\n#figure(grid(columns: 2, gutter: 6pt, {G1}, {G2}, {G2}, {G1}), caption: [Goats (top left) and sheep (bottom right).])', [r"includegraphics"], [], ("ieee", "lncs"), head=EN)
case("p-grid-head", f'= Data\n{E}\n#figure(grid(columns: (auto, 1fr, 1fr), align: horizon, [], [*May*], [*June*], [*North*], {G1}, {G2}, [*South*], {G2}, {G1}), caption: [Slopes.])', [r"includegraphics"], [], ("ieee", "lncs"), head=EN)
# notes ---------------------------------------------------------------------
case("n-ibid", f'= Law\n{E}#footnote[Kull, _Goats_ (1999), 3.] {E}#footnote[_Ibid._]\n\n{E}#footnote[Kull (footnote 1 above), 9.] {E}#footnote[See text accompanying notes 1–2.]', [r"footnote 1 above", r"notes 1--?2|notes 1–2"], [], ("elsevier", "lncs", "ieee"), head=EN)
case("n-start", f'#counter(footnote).update(4)\n= Law\n{E}#footnote[Kull, _Goats_, 3.] {E}#footnote[Kull, n. 5, 7.]', [r"\\setcounter\{footnote\}\{4\}"], [], ("lncs", "ieee"), head=EN)
case("n-author", f'= Recht\n{L}#footnote[Kull, _Ziegen_, S. 3.] {L}#footnote[Kull (Fn. 1), S. 9.]', [r"footnote\{Kull, \\emph\{Ziegen\}", r"Fn\.[~ ]1"], [], ("elsevier", "lncs"),
     head='#set text(lang: "de")\n#align(center)[#text(16pt)[*Ziegen am Pass*]\n\nBerta Kull#footnote(numbering: "*")[Lehrstuhl für Almrecht, Universität am See.]]\n#counter(footnote).update(0)\n')
case("n-table-star", f'= Data\n{E}\n#figure(table(columns: 2, [Goat], [Weight], [Lisi], [44#super[\\*]], [Resi], [41]), caption: [Weights.])\n#text(8pt)[\\* after shearing]\n\n{E}', [r"after shearing", r"Lisi"], [], ("ieee", "prl"), head=EN)
# statements ----------------------------------------------------------------
case("s-three", f'= Thesen\n{L}\n#block(inset: (left: 1.2em), stroke: (left: 1pt))[*These 1.* Ziegen klettern.\n\n*These 2.* Schafe nicht.\n\n*These 3.* Kühe selten.]\n\n{L}', [r"Ziegen klettern", r"Schafe nicht", r"Kühe selten"], [], head=DE)
case("s-french", f'= Énoncés\n{F}\n#block[*Proposition 1.* Les chèvres montent.\n\n*Proposition 2.* Les moutons descendent.]\n\n{F}', [r"(?s)montent\.\s*\\end\{", r"(?s)descendent\.\s*\\end\{"], [], head=FR)
case("s-again", '#let st(k, n, b) = block[#strong[#k #n] (goats). #emph(b)]\n= One\n' + E + '\n#st("Lemma", 1)[Goats climb.]\n#st("Lemma", 2)[Goats jump.]\n= Two\n' + E + ' We repeat the first one.\n#st("Lemma", 1)[Goats climb.]\n#st("Lemma", 3)[Goats eat.]',
     [r"(?s)Goats jump.*(setcounter\{\w+\}\{0\}|\{1\}).*Goats climb.*(setcounter\{\w+\}\{2\}|\{3\}).*Goats eat"], [], head=EN)
case("s-qed", f'= One\n*Lemma 1.* _Goats climb._\n\n*Proof.* We have seen it. #h(1fr) $square.stroked.small$\n\n*Lemma 2.* _Goats jump._\n\n_Proof:_ We have seen that as well. #align(right)[■]\n\n{E}', [r"(?s)seen it\.\s*\\(end|qed)", r"(?s)as well\.\s*\\(end|qed)"], [r"blacksquare", r"\\square"], head=EN)
case("s-ruse", f'= Un\n*Lemme 1.* _Les chèvres montent._\n\n_Démonstration._ Nous l’avons vu. #h(1fr) C.Q.F.D.\n\n{F}', [r"C\.Q\.F\.D\."], [r"square"], head=FR)
# quotations ----------------------------------------------------------------
QF = "Les chèvres montaient toujours les premières, et personne ne savait pourquoi elles étaient si pressées ce matin-là."
case("q-french", f'= Récit\n{F} Il écrit :\n\n#pad(left: 1.5em, right: 1.5em)[#set text(9.5pt)\n#QF]\n\n{F}'.replace("#QF", QF), [r"\\begin\{quot"], [], head=FR)
case("q-function", f'#let zitat(b, von) = block(width: 100%, inset: (left: 1.5em, right: 1.5em))[#set text(9pt); „#b“ #h(1fr) (#von)]\n= Rede\n{L}\n\n#zitat([Die Ziegen gingen immer voran, und keiner wusste, warum sie es an jenem Morgen so eilig hatten.], [Kull 1999])\n\n{L}', [r"\\begin\{quot", r"Kull 1999"], [], head=DE)
case("q-italic", f'= Talk\n{E}\n\n#block(inset: (left: 2em, right: 2em))[_"They always went first, and nobody knew why they were in such a hurry that morning." (farmer, 61)_]\n\n{E}', [r"\\begin\{quot"], [], head=EN)
case("q-two-pars", f'= Talk\n{E}\n\n#block(inset: (x: 3em))[The goats always went first, and nobody knew why.\n\nThey still do, whenever the weather lets them go up there.]\n\n{E}', [r"(?s)\\begin\{quot.*They still do.*\\end\{quot"], [], head=EN)
case("q-list-not", f'= Talk\n{E}\n\n#block(inset: (left: 2em))[- goats\n- sheep and other animals of the high mountain pastures in summer]\n\n{E}', [r"\\begin\{itemize\}"], [r"\\begin\{quot"], head=EN)
# headings ------------------------------------------------------------------
P = "\n\n" + E * 3 + "\n\n"
case("h-weight", f'#text(13pt, weight: "bold")[1. Introduction]{P}#text(13pt, weight: "bold")[2. Goats]{P}#text(style: "italic")[2.1. Weight]{P}#text(style: "italic")[2.2. Age]{P}#text(13pt, weight: "bold")[3. Conclusion]{P}', [r"\\subsection\*?\{Weight\}", r"\\subsection\*?\{Age\}"], [], head=EN)
case("h-runin", f'= Goats\n{E}\n\n_2.1 kilograms was the weight of the smallest kid._ {E}\n\n{E}', [r"2\.1 kilograms"], [r"\\subsection"], head=EN)
case("h-deep", f'#set heading(numbering: "1.")\n= Goats{P}= Sheep{P}*2.1 Weight*{P}_2.1.1 In May_{P}_2.1.2 In June_{P}*2.2 Age*{P}', [r"\\subsection\{Weight\}", r"\\subsubsection\{In May\}", r"\\subsubsection\{In June\}", r"\\subsection\{Age\}"], [], head=EN)
# examples ------------------------------------------------------------------
case("x-show", f'#show figure.where(kind: "example"): it => block(width: 100%, align(left)[(#it.counter.display("1")) #h(1em) #it.body])\n= Data\n{E}\n#figure(kind: "example", supplement: [])[Die Ziege klettert.] <z1>\n\n{E}\n#figure(kind: "example", supplement: [])[\\*Klettert Ziege die.] <z2>\n', [r"\\item.*Die Ziege klettert|\(1\)", r"Klettert Ziege die"], [r"\\begin\{example\}"], head=EN)
case("x-formula", f'#let bsp = counter("bsp")\n#let ex(b) = {{ bsp.step(); grid(columns: (2.5em, 1fr), context bsp.display("(1)"), b) }}\n= Data\n{E}\n#ex[Die Ziege klettert.]\n#ex[$ [| "Ziege" |] = lambda x. "ziege"(x) $]\n\n{E}', [r"Die Ziege klettert", r"\\lambda x"], [], head=EN)
# papers that ask about themselves ------------------------------------------
N = '#set heading(numbering: "1.1")\n'
B = f"= Goats <g>\n{E}\n== Weight <w>\n{E}\n= Sheep <s>\n{E}\n== Wool <o>\n{E}\n"
case("m-parent", N + '#show heading.where(level: 2): it => { let n = counter(heading).get(); assert(n.len() == 2); let up = query(heading.where(level: 1).before(here())).last(); block[#numbering("1.1", ..n) #it.body #text(8pt, gray)[in #up.body]] }\n' + B, [r"Weight", r"Wool", r"\\section\{Sheep\}"], [], head=EN)
case("m-short", N + '#let nr(l) = context { let e = query(l).first(); numbering(e.numbering, ..counter(heading).at(e.location())) }\n' + B + 'We go back to Section #nr(<w>) and Section #nr(<o>).', [r"Section~?\s?(1\.1|\\ref\{w\})", r"Section~?\s?(2\.1|\\ref\{o\})"], [], head=EN)
case("m-progress", N + B + '#context { let all = query(heading); let me = all.filter(h => h.location().page() <= here().page()); [So far #me.len() of #all.len() parts.] }', [r"So far 4 of 4 parts"], [], head=EN)
case("m-acro", N + '#let seen = state("seen", ())\n#let ac(k, long) = context { if k in seen.get() [#k] else [#long (#k)]; seen.update(s => if k in s { s } else { s + (k,) }) }\n' + B + 'The #ac("GPS", "global positioning system") and again #ac("GPS", "global positioning system").', [r"global positioning system \(GPS\) and again GPS\."], [], head=EN)
case("m-last", N + B + '#context { let p = counter(page).final().first(); assert(p >= 1); [The paper has #p page] }\n#pagebreak()\n#context [and this is page #here().page().]', [r"has 2 page", r"this is page 2"], [], head=EN)
case("m-title", '#show heading.where(level: 1): it => { counter(math.equation).update(0); let i = counter(heading).get().first(); block(above: 1em)[#text(teal)[#i | ] #it.body] }\n' + N + '#set math.equation(numbering: n => numbering("(1.1)", counter(heading).get().first(), n))\n' + B + '$ x = y $ <e1>\n\nSee @e1.', [r"\\section\{Goats\}", r"tag\{2\.1\}|numberwithin|theequation"], [], head=EN)
case("m-glossary", N + '#let terms = ("wether": [a gelded goat], "kid": [a young goat])\n#let gl(k) = [#k#label("use-" + k)]\n' + B + 'A #gl("kid") follows.\n\n= Terms\n#context for (k, v) in terms { if query(label("use-" + k)).len() > 0 [/ #k: #v (page #locate(label("use-" + k)).page())\n] }', [r"kid", r"a young goat \(page 1\)"], [r"gelded"], head=EN)
case("m-width", N + '#let fit(b) = layout(s => { let m = measure(b); if m.width > s.width { scale(x: s.width / m.width * 100%, reflow: true, b) } else { b } })\n' + B + '#figure(fit(table(columns: 3, [Goat], [Kilograms of weight], [Years of age], [Lisi], [44], [3])), caption: [Two.])', [r"Lisi", r"Kilograms"], [], head=EN)
case("m-toc", N + '#context { let hs = query(heading.where(level: 1)); if hs.len() > 0 { let last = hs.last(); assert(counter(heading).at(last.location()).first() == 2); [This paper has #hs.len() sections; the last one is #emph(last.body).] } }\n' + B, [r"has 2 sections; the last one is \\emph\{Sheep\}"], [], head=EN)

if __name__ == "__main__":
    cases.main()
