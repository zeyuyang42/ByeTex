"""A third set, written after the second one passed. Run like cases.py."""
import cases
from cases import case

cases.C.clear()
E = "Peat was cut on the moor from May to August and dried in small stacks along the ditches. "
G = "Der Torf wurde von Mai bis August gestochen und in kleinen Haufen an den Gräben getrocknet. "
S = "La turba se cortaba de mayo a agosto y se secaba en montones junto a las zanjas. "
I = "La torba si tagliava da maggio ad agosto e si seccava in mucchi lungo i fossi. "


def top(title, name, place, lang="en"):
    return f'''#set document(title: "{title}", author: "{name}")
#set text(lang: "{lang}", size: 11pt)
#set par(first-line-indent: 1.2em, justify: true)
#align(center, block[#text(18pt, title-text)
  #v(0.5em)
  {name} \\
  _{place}_
])
'''.replace("title-text", f"[{title}]")


EN, DE = top("Peat on the Moor", "Hanne Brook", "Moor Museum"), top("Torf im Moor", "Hanne Bruch", "Moormuseum", "de")
ES, IT = top("Turba en el páramo", "Ana Prado", "Museo del Páramo", "es"), top("Torba nella brughiera", "Anna Prati", "Museo della Brughiera", "it")
BOX = "rect(width: 100%, height: 3cm, fill: luma(200))"
RND = "circle(radius: 1.4cm, fill: maroon)"

# steps
case("st-code-func", f'''#let step = counter("step")
#let line(b, i: 0) = {{ step.step(); grid(columns: (2em, 1fr), align(right, text(8pt, fill: gray, context step.display())) + h(4pt), pad(left: i * 1em, b)) }}
= Procedure
{E}
#figure(kind: "algorithm", supplement: [Algorithm], caption: [Stacking peat], block(width: 100%, stroke: (y: 0.6pt), inset: (y: 5pt), align(left)[
#line[*Input:* sods $S$]
#line[*for* $s in S$ *do*]
#line(i: 1)[*if* dry($s$) *then*]
#line(i: 2)[$n <- n + 1$]
#line[*return* $n$]
]))''', [r"algorithmic\}\[1\]", r"\$n \\leftarrow n \+ 1\$", r"Input|Require"], [r"\\Comment\{", r"textcolor"], head=EN)
case("st-spanish", f'''= Método
{S}
#figure(kind: "algorithm", supplement: [Algoritmo], caption: [Secado], table(columns: (auto, 1fr), stroke: none, align: (right + top, left), inset: 3pt, [#text(gray)[1]], [*Entrada:* turba $T$], [#text(gray)[2]], [*mientras* $T$ esté húmeda *hacer*], [#text(gray)[3]], [#h(1.2em)esperar un día], [#text(gray)[4]], [*devolver* $T$]))''', [r"algorithmic\}\[1\]", r"Algoritmo", r"esperar un d"], [r"\\Comment\{"], head=ES)
case("st-plain", f'= Procedure\n{E}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Stacking], align(left)[*Input:* $S$ \\ *for* $s in S$ *do* \\ #h(1em) $n <- n + 1$ \\ *return* $n$])', [r"\\begin\{algorithmic\}", r"\$n \\leftarrow n \+ 1\$"], [r"\\Comment\{"], head=EN)
case("st-colon", f'= Procedure\n{E} See line 2.\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Stacking], grid(columns: 2, column-gutter: 8pt, row-gutter: 5pt, align: left, ..([*Input:* $S$], [*for* $s in S$ *do*], [#h(1em) $n <- n + 1$], [*return* $n$]).enumerate().map(((i, l)) => ([#(i + 1):], l)).flatten()))', [r"algorithmic\}\[1\]", r"line~?\s?2"], [r"\\Comment\{", r"\\Require"], head=EN)
# pictures
case("pi-italian", f'= Dati\n{I}\n#figure(grid(columns: (1fr, 1fr), gutter: 10pt, {BOX}, {BOX}), caption: [La brughiera (a sinistra) e il fosso (a destra).])', [r"figure\*"], [r"\\\\\[1ex\]"], ("ieee",), head=IT)
case("pi-top", f'= Data\n{E}\n#figure(grid(rows: 2, gutter: 10pt, {BOX}, {BOX}), caption: [Top: the moor. Bottom: the ditch.])', [r"includegraphics"], [r"\\hfill"], ("ieee", "lncs"), head=EN)
case("pi-sub", f'= Data\n{E}\n#figure(grid(columns: 2, gutter: 10pt, figure({BOX}, caption: [Moor], numbering: "(a)", supplement: none), figure({BOX}, caption: [Ditch], numbering: "(a)", supplement: none)), caption: [Two places.])', [r"\\subfloat\[Moor|\\caption\{Moor", r"Ditch"], [], ("ieee", "lncs", "elsevier"), head=EN)
case("pi-row-text", f'= Data\n{E} As the right panel of @p shows, the ditch is deep.\n#figure(grid(columns: 2, column-gutter: 10pt, row-gutter: 4pt, {BOX}, {BOX}, [moor], [ditch]), caption: [Two places.]) <p>', [r"figure\*", r"moor", r"ditch"], [r"\\\\\[1ex\]"], ("ieee",), head=EN)
case("pi-wide", f'= Data\n{E}\n#figure(rect(width: 140%, height: 3cm), caption: [A very wide one.])', [r"includegraphics"], [], ("ieee", "lncs", "prl"), head=EN)
# notes
case("no-german", f'= Recht\n{G}#footnote[Bruch, _Moorrecht_ (1987), S. 4.] {G}#footnote[Ebd.]\n\n{G}#footnote[Bruch (wie Anm. 1), S. 12.] {G}#footnote[A. a. O. (Fn. 3).]', [r"Anm\.[~ ]1", r"Fn\.[~ ]3"], [], ("elsevier", "acm-sigconf"), head=DE)
case("no-label", f'= Law\n{E}#footnote[Brook, _Moor Law_, 4.] <fn1> {E}#footnote[See @fn1, at 5.] {E}@fn1', [r"\\ref\{fn1\}|\\footref|footnotemark"], [], ("ieee", "lncs"), head=EN)
case("no-heading", f'= Law#footnote[This part owes much to Ann.]\n{E}#footnote[Brook, 4.] {E}#footnote[Brook, supra note 2, at 5.]', [r"This part owes much", r"supra note 2"], [], ("ieee", "elsevier"), head=EN)
# statements
case("sm-italian", f'= Risultati\n{I}\n\n#block[*Ipotesi 1.* La torba brucia.\n\n*Ipotesi 2.* Il fango no.]\n\n{I}', [r"torba brucia", r"fango no"], [r"(?s)brucia\.\s*\\textbf\{Ipotesi 2"], head=IT)
case("sm-frame-each", f'#let hyp(n, b) = rect(width: 100%, radius: 3pt)[*Hypothesis #n.* #b]\n= Ideas\n{E}\n#hyp(1)[Peat burns.]\n#hyp(2)[Mud does not.]\n\n{E}', [r"(?s)burns\.\s*\\end\{", r"(?s)does not\.\s*\\end\{"], [], head=EN)
case("sm-restate-lemma", f'#let lem(n, b) = block(above: 1em)[*Lemma #n.* #emph(b)]\n= Main\n{E}\n#lem(1)[Peat burns.]\n#lem(2)[Mud does not.]\n#set heading(numbering: "A")\n#counter(heading).update(0)\n= Proofs\n{E}\n#lem(1)[Peat burns.]\n#block[_Proof._ We lit it. #h(1fr) $qed$]\n#lem(2)[Mud does not.]\n#block[_Proof._ We tried. #h(1fr) $qed$]', [r"(?s)We lit it\.\s*\\(end|qed)", r"(?s)We tried\.\s*\\(end|qed)", r"(?s)Proofs.*(setcounter\{\w+\}\{0\}|the\w+\}\{1\}).*Peat burns"], [], head=EN)
case("sm-qed-eq", f'= Main\n*Lemma 1.* _Peat burns._\n\n_Proof._ We see that\n$ x = y. #h(1fr) square.filled $\n\n{E}', [r"\\end\{(IEEE)?proof\}"], [r"blacksquare"], head=EN)
# quotations
Q = "In those years we cut peat every day, my brothers and I, and in the evening we could not feel our hands any more."
case("qu-interview", f'= Voices\n{E}\n\n#par(first-line-indent: 0pt, hanging-indent: 0pt)[#pad(left: 1cm, right: 1cm, emph[“{Q}” (Man, 81)])]\n\n{E}', [r"\\begin\{quot"], [], head=EN)
case("qu-spanish", f'= Voces\n{S}\n\n#block(inset: (x: 1cm), text(10pt)[En aquellos años cortábamos turba todos los días, mis hermanos y yo, y por la noche no sentíamos las manos. (Entrevista 4)])\n\n{S}', [r"\\begin\{quot", r"Entrevista 4"], [], head=ES)
case("qu-bar", f'= Voices\n{E}\n\n#block(stroke: (left: 2pt + gray), inset: (left: 1em))[{Q}]\n\n{E}', [r"we cut peat every day"], [], head=EN)
case("qu-abstract", f'#align(center, block(width: 85%, align(left)[*Abstract.* {E * 3}]))\n\n= Voices\n{E}', [r"\\begin\{abstract\}"], [r"\\begin\{quot"], head=EN)
# headings
P = "\n\n" + E * 3 + "\n\n"
case("he-roman", f'*I. Introduction*{P}*II. The moor*{P}_A. Sites_{P}_B. Tools_{P}*III. Results*{P}', [r"\\section\*?\{The moor\}", r"\\subsection\*?\{Sites\}", r"\\subsection\*?\{Tools\}"], [], head=EN)
case("he-parent-words", f'#set heading(numbering: "1.1")\n#show heading.where(level: 1): it => block[Chapter #counter(heading).display(): #it.body]\n= The moor{P}== Sites{P}', [r"\\section\{The moor\}", r"\\subsection\{Sites\}"], [r"Chapter"], head=EN)
case("he-unnumbered", f'= The moor{P}_Sites_{P}_Tools_{P}= Results{P}', [r"\\section\*\{The moor\}", r"\\emph\{Sites\}|\\(sub)*section\*\{(\\emph\{)?Sites"], [], head=EN)
# papers that ask
N = '#set heading(numbering: "1.1")\n'
B = f"= The moor <m>\n{E}\n== Sites <s>\n{E}\n== Tools <t>\n{E}\n= Results <r>\n{E}\n"
case("as-minitoc", N + '#show heading.where(level: 1): it => { it; context { let subs = query(selector(heading.where(level: 2)).after(it.location())); let next = query(selector(heading.where(level: 1)).after(it.location(), inclusive: false)); let end = if next.len() > 0 { next.first().location() } else { none }; let mine = if end == none { subs } else { query(selector(heading.where(level: 2)).after(it.location()).before(end)) }; if mine.len() > 0 [_In this section:_ #mine.map(h => h.body).join(", ").] } }\n' + B, [r"In this section:.*Sites, Tools"], [], head=EN)
case("as-refs", N + '#show ref: it => { let e = it.element; if e != none and e.func() == heading { let n = counter(heading).at(e.location()); link(e.location())[§#numbering("1.1", ..n) (#e.body)] } else { it } }\n' + B + "Compare @s with @r.", [r"\\ref\{s\}|§\{?\}?1\.1", r"Sites\)?"], [], head=EN)
case("as-float-count", N + B + f'#figure({RND}, caption: [Sod.]) <f>\n#context [There are #counter(figure.where(kind: image)).final().first() picture and #counter(heading).final().first() sections.]', [r"There are 1 picture and 2 sections"], [], head=EN)
case("as-assert", N + '#show heading: it => { let c = counter(heading).at(it.location()); assert(c.len() == it.level); assert(c.last() > 0); it }\n' + B, [r"\\subsection\{Tools\}"], [], head=EN)
case("as-panic", N + '#show heading.where(level: 2): it => context { let c = counter(heading).get(); if c.len() < 2 { panic("no parent") }; block[#c.at(0)–#c.at(1) #it.body] }\n' + B, [r"\\subsection\{Sites\}", r"\\subsection\{Tools\}"], [], head=EN)
case("as-dict", N + '#let info = state("info", (:))\n#let note-it(k, v) = info.update(d => { d.insert(k, v); d })\n' + B + '#note-it("sods", 42)\nWe cut #context info.final().at("sods") sods and #context info.get().at("sods") more.', [r"We cut 42 sods and 42 more"], [], head=EN)
case("as-pos", N + B + '#let w = [Peat]\n#context { let x = here().position().x; if x > 0pt [on the page] else [nowhere] } and #context measure(w).width.pt() > 5', [r"on the page"], [r"nowhere"], head=EN)
case("as-running", N + '#set page(header: context { let hs = query(selector(heading.where(level: 1)).before(here())); if hs.len() > 0 { emph(hs.last().body) } })\n' + B, [r"\\subsection\{Tools\}"], [], head=EN)
case("as-eq-count", N + '#set math.equation(numbering: "(1)")\n' + B + '$ a = b $ <x1>\n$ c = d $ <x2>\n#context { let n = counter(math.equation).at(<x2>).first(); assert(n == 2, message: str(n)); [Formula #n is the last one.] }', [r"Formula 2 is the last one"], [], head=EN)

if __name__ == "__main__":
    cases.main()
