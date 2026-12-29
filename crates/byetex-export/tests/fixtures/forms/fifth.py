"""A fifth set, written after the fourth one passed. Run like cases.py."""
import cases
from cases import case

cases.C.clear()
E = "Wool was washed in the brook below the mill, and children turned it on the fences until it was dry. "
G = "Die Wolle wurde im Bach unter der Mühle gewaschen, und Kinder wendeten sie auf den Zäunen. "
F = "La laine était lavée dans le ruisseau sous le moulin, et les enfants la retournaient sur les haies. "
S = "La lana se lavaba en el arroyo bajo el molino, y los niños la volteaban sobre las cercas. "


def top(title, name, lang="en"):
    return f'''#set page(paper: "us-letter", margin: 1in)
#set text(lang: "{lang}", size: 11pt)
#set heading(numbering: "1.")
#text(size: 20pt, weight: "bold")[{title}]

#text(size: 12pt)[{name}] \\
#emph[Institute of Wool, Millbrook]

#line(length: 100%)
'''


EN, DE, FR, ES = top("Wool at the Brook", "Ida Fell"), top("Wolle am Bach", "Ida Feld", "de"), top("La laine du ruisseau", "Ida Champ", "fr"), top("La lana del arroyo", "Ida Campo", "es")
R1, R2 = "rect(width: 100%, height: 30mm, fill: orange)", "rect(width: 100%, height: 30mm, fill: teal)"

case("v-steps-prefix", f'= Work\n{E}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Washing], grid(columns: (2.2em, 1fr), align: (left, left), row-gutter: 5pt, [L1], [*for each* fleece $f$ *do*], [L2], [#h(1em) wash $f$], [L3], [*end for*], [L4], [*return* wool]))', [r"\\begin\{algorithmic\}", r"wash \$f\$"], [r"\\Comment\{"], head=EN)
case("v-steps-stack", f'#let ln(n, d, b) = [#box(width: 1.5em, text(gray, str(n)))#h(d * 1em)#b]\n= Work\n{E}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Washing], align(left, stack(spacing: 6pt, ln(1, 0)[*input* fleeces $F$], ln(2, 0)[*for* $f in F$ *do*], ln(3, 1)[wash $f$], ln(4, 0)[*return* $F$])))', [r"algorithmic\}\[1\]", r"wash \$f\$"], [r"\\Comment\{", r"textcolor"], head=EN)
case("v-steps-german", f'= Arbeit\n{G}\n#figure(kind: "algorithm", supplement: [Algorithmus], caption: [Waschen], table(columns: (auto, 1fr), stroke: none, inset: (y: 2pt), align: left, [01], [*für jedes* Vlies $f$ *tue*], [02], [#h(1.5em)*falls* $f$ schmutzig *dann* wasche $f$], [03], [*Ende*]))', [r"algorithmic\}\[1\]", r"wasche \$f\$"], [r"\\Comment\{"], head=DE)
case("v-pics-de", f'= Daten\n{G}\n#figure(grid(columns: (1fr, 1fr), column-gutter: 5mm, {R1}, {R2}), caption: [Links der Bach, rechts die Mühle.])', [r"figure\*"], [r"\\\\\[1ex\]"], ("ieee", "acm-sigconf"), head=DE)
case("v-pics-fr-text", f'= Données\n{F} Sur la partie gauche de la @w, on voit le ruisseau, et à droite le moulin.\n#figure(grid(columns: (1fr, 1fr), column-gutter: 5mm, {R1}, {R2}), caption: [Deux lieux.]) <w>', [r"figure\*"], [r"\\\\\[1ex\]"], ("ieee",), head=FR)
case("v-pics-lncs", f'= Data\n{E}\n#figure(grid(columns: (2fr, 1fr), column-gutter: 5mm, {R1}, {R2}), caption: [Left: brook. Right: mill.])', [r"includegraphics"], [r"\\\\\[1ex\]"], ("lncs", "elsevier", "prl"), head=EN)
case("v-pic-turned", f'= Data\n{E}\n#figure(rotate(90deg, reflow: true, rect(width: 6cm, height: 3cm, fill: orange)), caption: [The brook.])', [r"includegraphics"], [r"figure\*"], ("ieee", "lncs"), head=EN)
case("v-notes-es", f'= Derecho\n{S}#footnote[Campo, _La lana_, p. 3.] {S}#footnote[Ibíd.] {S}#footnote[Campo, nota 1 _supra_, p. 9.]', [r"nota[~ ]1"], [], ("elsevier", "lncs"), head=ES)
case("v-notes-fr", f'= Droit\n{F}#footnote[Champ, _La laine_, p. 3.] {F}#footnote[Champ, _op. cit._ (note 1), p. 9.]', [r"note[~ ]1"], [], ("elsevier", "ieee"), head=FR)
case("v-notes-many", f'= Law\n' + "".join(f"{E}#footnote[Fell, vol. {i}.] " for i in range(1, 7)) + "#footnote[See notes 2 and 5 above.]", [r"notes 2 and 5 above"], [], ("prl", "acm-sigconf"), head=EN)
case("v-props", f'= Ideas\n{E}\n\n#rect(inset: 8pt)[*Property 1.* Wool dries.\n\n*Property 2.* Stones do not.\n\n*Property 3.* Neither do frogs.]\n\n{E}', [r"(?s)Wool dries\.\s*\\end\{", r"(?s)Stones do not\.\s*\\end\{"], [], head=EN)
case("v-hyp-list", f'= Ideas\n{E}\n\n/ H1: Wool dries.\n/ H2: Stones do not.\n\n{E}', [r"H1", r"H2", r"Stones do not"], [], head=EN)
case("v-restated", f'#let theo(n, b) = [*Theorem #n.* #emph(b)\n]\n= Main\n{E}\n\n#theo(1)[Wool dries.]\n\n#theo(2)[Stones do not.]\n\n= Proof of Theorem 1\n{E}\n\n#theo(1)[Wool dries.]\n\n_Proof._ We waited. $qed$', [r"(?s)We waited\.\s*\\(end|qed)", r"(?s)Proof of .*(setcounter\{\w+\}\{0\}|\{1\}).*Wool dries"], [], head=EN)
case("v-qed-grid", f'= Main\n*Theorem 1.* _Wool dries._\n\n#grid(columns: (1fr, auto), align: (left, right + bottom), [_Proof._ We waited a day and then it was dry.], [$square$])\n\n{E}', [r"We waited a day"], [r"\\begin\{tabular"], head=EN)
Q = "We stood in the water up to our knees, from the first light on, and sang so that we would not feel the cold."
case("v-quote-size", f'= Voices\n{E}\n\n#block(inset: (left: 20pt, right: 20pt, top: 4pt, bottom: 4pt))[#text(size: 0.92em, style: "italic")[{Q}] \\ — Worker 12]\n\n{E}', [r"(?s)\\begin\{quot.*Worker 12"], [], head=EN)
case("v-quote-de", f'= Stimmen\n{G}\n\n#pad(left: 8mm, right: 8mm)[»Wir standen bis zu den Knien im Wasser, vom ersten Licht an, und sangen, damit wir die Kälte nicht spürten.« (B4, Z. 31–33)]\n\n{G}\n\n#pad(left: 8mm, right: 8mm)[»Und abends taten uns die Hände weh, aber es war doch eine gute Zeit, denke ich heute.« (B2, Z. 7)]\n\n{G}', [r"(?s)\\begin\{quot.*B4.*\\begin\{quot.*B2"], [], head=DE)
case("v-verse", f'= Songs\n{E}\n\n#pad(left: 2em)[Turn the wool, my dear, \\ turn it to the sun, \\ winter will be here \\ long before we are done.]\n\n{E}', [r"\\begin\{(verse|quote)\}", r"turn it to the sun,? *\\\\"], [], head=EN)
P = "\n\n" + E * 3 + "\n\n"
PLAIN = EN.replace('#set heading(numbering: "1.")\n', "")
case("v-head-caps", f'*1. INTRODUCTION*{P}*2. THE BROOK*{P}_2.1 Water_{P}_2.2 Fences_{P}*3. RESULTS*{P}', [r"\\subsection\*?\{Water\}", r"\\subsection\*?\{Fences\}", r"(?i)\\section\*?\{the brook\}"], [], head=PLAIN)
case("v-head-under", f'= The brook{P}#underline[1.1 Water]{P}#underline[1.2 Fences]{P}= Results{P}#underline[2.1 Wool]{P}', [r"\\subsection\{Water\}", r"\\subsection\{Fences\}", r"\\subsection\{Wool\}"], [], head=EN)
case("v-head-not", f'= The brook{P}_1.2 metres deep_ is what they say. {E}\n\n_Note_{P}', [r"1\.2 metres deep"], [r"\\subsection"], head=EN)
case("v-ex-block", f'#show figure.where(kind: "bsp"): it => block(width: 100%, inset: (y: 4pt), grid(columns: (2em, 1fr), align: left, [(#context it.counter.display("1"))], it.body))\n= Daten\n{G}\n#figure(kind: "bsp", supplement: [Beispiel])[Die Wolle trocknet.] <b1>\n\nWie in @b1.', [r"Die Wolle trocknet"], [r"\\begin\{example\}"], head=DE)
B = f"= Brook <m>\n{E}\n== Water <s>\n{E}\n== Fences <t>\n{E}\n= Results <r>\n{E}\n"
case("v-ask-prev", '#show heading.where(level: 2): it => context { let ps = query(selector(heading.where(level: 1)).before(it.location())); assert(ps.len() > 0); let i = counter(heading).at(it.location()).last(); block[#ps.len().#i. #it.body] }\n' + B, [r"\\subsection\{Water\}", r"\\subsection\{Fences\}"], [], head=EN)
case("v-ask-sum", '#let total = state("t", 0)\n#let item(b, n) = { total.update(t => t + n); [#b (#n kg)] }\n' + B + 'We washed #item("wool", 4), #item("felt", 7) and nothing else, #context total.get() kg in all, #context { assert(total.final() == 11); [as said] }.', [r"wool \(4~?\s?kg\), felt \(7~?\s?kg\) and nothing else, 11~?\s?kg in all, as said"], [], head=EN)
case("v-ask-table", B + '#figure(table(columns: 2, [Section], [Page], ..("m", "s", "t", "r").map(k => (ref(label(k)), context locate(label(k)).page())).flatten().map(c => [#c])), caption: [Where things are.])', [r"\\begin\{tabular", r"Page"], [], head=EN)
case("v-ask-even", '#let side = context if calc.odd(here().page()) [recto] else [verso]\n' + B + 'This is a #side page.\n#pagebreak()\nThis is a #side page.', [r"This is a recto page", r"This is a verso page"], [], head=EN)
case("v-ask-kind", B + f'#figure({R1}, caption: [Brook.])\n#figure(table(columns: 1, [x]), caption: [Mill.])\n#context {{ let k = query(figure).map(f => f.kind); assert(k.at(0) == image and k.at(1) == table, message: repr(k)); [A picture and a table.] }}', [r"A picture and a table\."], [], head=EN)
case("v-ask-header", '#set page(header: context { let n = counter(page).get().first(); if n > 1 [Fell #h(1fr) #n] else [Working paper 12] }, footer: context [#counter(page).display("1 / 1", both: true)])\n' + B, [r"\\subsection\{Fences\}"], [], head=EN)
case("v-ask-list", B + '+ wool\n+ felt\n#context { let e = query(enum); assert(e.len() == 1 and e.first().children.len() == 2); [Two things.] }', [r"Two things\."], [], head=EN)
case("v-ask-ref", '#show ref: it => { let e = it.element; if e == none { return it }; let n = counter(heading).at(e.location()); assert(n.len() >= 1); if e.numbering == none [??] else { link(it.target, [Sect. ] + numbering("1.1", ..n)) } }\n' + B + 'See @t and @r.', [r"Sect(\.|ion)"], [r"\?\?"], head=EN)

if __name__ == "__main__":
    cases.main()
