"""A ninth set, written after the eighth one passed. Run like cases.py."""
import cases
from cases import case

cases.C.clear()
E = "Beekeepers moved their hives to the heath in August, on carts that left before the sun was up. "
G = "Im August brachten die Imker ihre Körbe in die Heide, auf Wagen, die vor der Sonne aufbrachen. "
F = "En août, les apiculteurs menaient leurs ruches à la lande, sur des chariots partis avant le jour. "
S = "En agosto los apicultores llevaban sus colmenas al brezal en carros que salían antes del sol. "


def top(title, name, lang="en", number="1.", more=""):
    n = f'#set heading(numbering: "{number}")\n' if number else ""
    return f'''#set page(paper: "a4", margin: 25mm{more})
#set text(font: "New Computer Modern", lang: "{lang}")
#set par(justify: true)
{n}#align(center, text(1.6em, strong[{title}]))
#align(center)[{name} \\ _Heath Institute, Moorby_]
'''


EN, DE, FR, ES = top("Hives on the Heath", "Hugh Merrow"), top("Körbe in der Heide", "Hanna Moor", "de"), top("Des ruches sur la lande", "Hélène Morand", "fr"), top("Colmenas en el brezal", "Hugo Moreno", "es")
PLAIN = top("Hives on the Heath", "Hugh Merrow", number="")
TWO = top("Hives on the Heath", "Hugh Merrow", more=", columns: 2")
ALL = ("ieee", "acm-sigconf", "prl", "elsevier", "lncs")
T = "= Data\n" + E + "\n"

# --- emphasis in cells
case("n-w700", T + '#let hl(body) = { set text(weight: 700); body }\n#figure(caption: [Largest in bold.], table(columns: (auto, 1fr, 1fr), align: center, table.header[Hive][Spring][Autumn], [North], hl[12.4], [$9.1$], [South], [$8.0$], hl[11.3 ± 0.2]))', [r"(textbf|boldmath|mathbf|bm)[^&\n]*12\.4", r"(textbf|boldmath|mathbf|bm)[^&\n]*11\.3"], [r"(textbf|boldmath|mathbf|bm)[^&\n]*9\.1"], ALL, head=EN)
case("n-max", T + '#let d = ((3, 9, 4), (7, 2, 5))\n#figure(caption: [Row maxima are bold.], table(columns: 3, ..d.map(r => { let m = calc.max(..r); r.map(x => if x == m [*#x*] else [#x]) }).flatten()))', [r"\\textbf\{9\}", r"\\textbf\{7\}"], [r"\\textbf\{4\}"], ALL, head=EN)
case("n-regex", T + '#show regex("\\d+†"): set text(style: "italic")\n#figure(caption: [† lost in winter.], table(columns: 2, [North], [12†], [South], [8]))', [r"(emph|textit)\{12"], [r"(emph|textit)\{8"], ("ieee", "elsevier"), head=EN)
case("n-cellshow", T + '#show table.cell: it => if it.x == 1 and it.y == 2 { set text(blue); strong(it) } else { it }\n#figure(caption: [Blue: moved.], table(columns: 2, [Hive], [Honey], [North], [12], [South], [8]))', [r"textcolor[^&\n]*8", r"(textbf|bfseries)[^&\n]*8"], [r"textcolor[^&\n]*12"], ALL, head=EN)
case("n-cellfill", T + '#figure(caption: [Grey: no data.], table(columns: 3, [Hive], [A], [B], [North], table.cell(fill: luma(200))[], [4], [South], [6], table.cell(fill: luma(200), colspan: 1)[--]))', [r"cellcolor[^&\n]*"], [], ALL, head=EN)
case("n-smallcaps", T + '#figure(caption: [Small capitals: wild.], table(columns: 2, [Hive], [Kind], [North], smallcaps[Carnica], [South], [Ligustica]))', [r"textsc\{Carnica\}"], [r"textsc\{Lig"], ALL, head=EN)
case("n-boxed", T + '#figure(caption: [Boxed: chosen.], table(columns: 2, [Hive], [Honey], [North], box(stroke: 0.6pt, inset: 2pt)[12], [South], [8]))', [r"(fbox|boxed)\{\$?12"], [r"(fbox|boxed)\{\$?8"], ALL, head=EN)
case("n-grid-emph", T + '#figure(caption: [Emphasis.], grid(columns: 2, inset: 4pt, stroke: 0.4pt, [Hive], [Honey], emph[North], strong(delta: 300)[12], [South], text(purple)[8]), kind: table)', [r"(emph|textit)\{North\}", r"textbf\{12\}", r"textcolor[^&\n]*8"], [], ("ieee", "lncs"), head=EN)
case("n-gradient", T + '#let shade(v) = table.cell(fill: color.mix((green, v * 10%), (white, 100% - v * 10%)))[#v]\n#figure(caption: [Darker is more.], table(columns: 3, ..range(1, 7).map(shade)))', [r"(cellcolor[^\n]*){3}"], [], ALL, head=EN)

# --- counters
case("n-num-app", '#set figure(numbering: n => context { let h = counter(heading).get(); [#h.first();#n] })\n= One\n' + E + '\n#figure(rect(width: 3cm), caption: [Hive.]) <h>\n' + '= Two\n' + E + '\n#figure(rect(width: 2cm), caption: [Cart.]) <c>\nSee @h and @c.', [r"caption\{Hive\.\}", r"\\ref\{h\}", r"\\ref\{c\}"], [], ("ieee", "lncs"), head=EN)

# --- algorithms and captions typed by hand
case("n-alg-fr", f'= Travail\n{F} L’algorithme 1 le montre.\n\n#block(stroke: (top: 1pt, bottom: 1pt), inset: (y: 4pt))[\n*Algorithme 1* Déplacer une ruche \\\n#line(length: 100%, stroke: 0.4pt)\n1. fermer la ruche \\\n2. *tant que* il fait nuit *faire* \\\n3. #h(1em) avancer \\\n4. *fin* \\\n]\n\n{F}', [r"fermer la ruche", r"avancer", r"plac\w*er une ruche"], [], ("ieee", "elsevier"), head=FR)
case("n-alg-enum", f'= Work\n{E}\n\n#rect(width: 100%, stroke: 0.5pt)[\n  *Algorithm 1*: Moving a hive\n  #set enum(numbering: "1:")\n  + *for* each hive $h$ *do*\n    + close $h$ #h(1fr) // stays\n    + *if* $h$ is heavy *then*\n      + call the neighbour\n  + *return* home\n]\n\n{E}', [r"\\For(All)?\{", r"2: \\textbf\{if\} \$h\$ is heavy \\textbf\{then\}\s*\\Statex \\hspace\{3em\}1: call the neighbour", r"caption\{[^\n]*Moving a hive"], [r"textbf\{Algorithm"], ("ieee", "lncs", "acm-sigconf"), head=EN)
case("n-alg-two", f'= Work\n{E}\n' + "\n".join(f'\n#block(stroke: 0.5pt, inset: 6pt, width: 100%)[*Algorithm {n}* {t} \\\n1: look at the sky \\\n2: *if* it rains *then* \\\n3: #h(1em) {x} \\\n4: *end if*]\n\n{E}' for n, t, x in ((1, "Leaving", "stay"), (2, "Returning", "hurry"))), [r"(?s)caption\{Leaving\}.*caption\{Returning\}", r"\\If\{it rains\}\s*\\State hurry"], [r"textbf\{Algorithm"], ("ieee", "elsevier"), head=EN)
case("n-cap-es", f'= Datos\n{S} La Tabla 1 lo muestra.\n\n*Tabla 1.*\n\n_Miel por colmena_\n\n#table(columns: 2, [Norte], [12], [Sur], [8])\n\n{S}', [r"caption\{Miel por colmena\}"], [r"textbf\{Tabla"], ("elsevier", "lncs", "ieee"), head=ES)
case("n-cap-fig", f'= Data\n{E}\n\n#align(center, rect(width: 5cm, height: 2cm, fill: aqua))\n\n*Figure 1*\n\n_A Hive_\n\n{E}', [r"A Hive"], [], ("ieee",), head=EN)
case("n-cap-roman", f'= Data\n{E} See Table I.\n\n#align(center)[TABLE I]\n\n#align(center, smallcaps[Honey per Hive])\n\n#align(center, table(columns: 2, [North], [12], [South], [8]))\n\n{E}', [r"(?i)honey per hive", r"North"], [], ("ieee", "elsevier"), head=EN)

# --- headings of the author's own
P = "\n\n" + E * 3 + "\n\n"
case("n-head-ctx", '#let sec = counter("sec")\n#let ss = counter("ss")\n#let H(t) = { sec.step(); ss.update(0); block(above: 2em, text(14pt, blue)[*#context sec.display() #h(0.6em) #t*]) }\n#let HH(t) = { ss.step(); block(text(11pt)[_#context [#sec.get().first().#ss.get().first()] #h(0.6em) #t _]) }\n' + f'#H[Introduction]{P}#H[Methods]{P}#HH[Hives]{P}#HH[Carts]{P}#H[Results]{P}', [r"\\section\*?\{Introduction\}", r"\\section\*?\{Methods\}", r"\\subsection\*?\{Hives\}", r"\\subsection\*?\{Carts\}"], [], ("ieee", "acm-sigconf"), head=PLAIN)
case("n-head-roman-upper", f'#let sec(n, t) = align(center)[#upper[#n. #t]]\n#sec("I")[Introduction]{P}#sec("II")[Hives and carts]{P}#sec("III")[Results]{P}#sec("IV")[Conclusion]{P}', [r"(?i)\\section\{Introduction\}", r"(?i)\\section\{Hives and carts\}", r"(?i)\\section\{Conclusion\}"], [], ("ieee", "elsevier"), head=PLAIN)
case("n-head-es", f'#let sec(t) = align(center, smallcaps(text(12pt, t)))\n#sec[Introducción]\n{S * 3}\n#sec[Métodos]\n{S * 3}\n#sec[Las colmenas]\n{S * 3}\n#sec[Resultados]\n{S * 3}', [r"section\*?\{Introducción\}", r"section\*?\{Las colmenas\}"], [r"textsc\{M"], ("elsevier", "lncs"), head=top("Colmenas en el brezal", "Hugo Moreno", "es", ""))
case("n-head-verse", f'= One{P}#align(center)[_1. We go at night_]\n\n#align(center)[_We come at noon_]{P}= Two{P}', [r"We go at night", r"We come at noon"], [r"section\*?\{We go"], ("ieee",), head=EN)

# --- quotations
Q = "They hum all the way to the heath, and when the cart stops they stop too, and then you hear the larks."
for i, b in enumerate(['#block(width: 100%, inset: (left: 24pt), text(size: 0.9em, [@@]))', '#block(stroke: (left: 3pt + rgb("#ddd")), inset: (left: 10pt, top: 2pt, bottom: 2pt), emph[@@])', '#grid(columns: (2em, 1fr, 2em), [], [@@], [])', '#block(inset: (x: 3em))[“@@” \\ #align(right)[— Beekeeper, 71]]']):
    case(f"n-quote-{i}", f'= Voices\n{E * 2}\n\n{b.replace("@@", Q)}\n\n{E}', [r"(?s)\\begin\{quot[^\n]*\n.*They hum" if i != 2 else "They hum"], [], ("ieee", "prl"), head=EN)
case("n-quote-bullets", f'= Voices\n{E * 2} The rule of the guild says:\n\n#pad(x: 3em)[Whoever moves a hive at night shall, before the sun is up,\n- close the door with moss, and\n- tell the neighbour.\n]\n\n{E}', [r"(?s)begin\{quot.*begin\{itemize\}.*moss.*end\{quot"], [], ("ieee", "elsevier"), head=EN)
case("n-contrib", f'= Aims\n{E * 2}\n\n#block(inset: (x: 0.6em))[Our contributions are these three, all of them made on the heath:\n+ a hive;\n+ a cart.\n]\n\n{E}', [r"begin\{enumerate\}"], [r"begin\{quot"], ("ieee",), head=EN)

# --- notes, end marks, statements
case("n-note-word", f'#show ref: it => {{ let e = it.element; if e != none and e.func() == footnote {{ [note #counter(footnote).at(e.location()).first()] }} else {{ it }} }}\n= Law\n{E}#footnote[Merrow, 1.] <first> {E}#footnote[Merrow, @first, at 2.] {E} As said in @first, bees fly.', [r"note[~ ]\\ref\{first\}, at 2", r"in note[~ ]\\ref\{first\}, bees"], [r"textsuperscript\{\\ref"], ("ieee", "elsevier", "lncs"), head=EN)
case("n-end-lhd", f'= Main\n*Proposition 1.* _Bees sleep._\n\n*Proof.* It is dark. #h(1fr) ⊣\n\n{E}', [r"dashv"], [r"dashv\$?\n\n\\end\{proof"], ("ieee", "acm-sigconf"), head=EN)
case("n-adjoint", f'= Main\n{E} As $F tack.l G$ holds, we write $F$ ⊣ $G$ below.\n\n_Proof._ We see that $F tack.l G$. #h(1fr) $square$\n\n{E}', [r"\$F \\dashv G\$"], [r"qedsymbol\}\{\$\\dashv"], ("ieee",), head=EN)
case("n-st-env", f'#let lem(b) = {{ counter("l").step(); block[#smallcaps[Lemma] #context counter("l").display(). #emph(b)] }}\n= Main\n#lem[Let $h$ be a hive. Then\n- the bees sleep, or\n- $h$ is empty.\n]\n\n{E}', [r"\\item the bees sleep, or", r"\\item \$h\$ is empty\."], [r"emph\{the bees"], ("ieee", "lncs"), head=EN)
case("n-st-name", f'= Main\n*Theorem 1* (A). _Bees sleep._\n\n*Theorem 2 (i).* _Bees wake. (ii) They fly._\n\n{E}', [r"Bees sleep", r"\(ii\) They fly"], [], ("ieee",), head=EN)

# --- code and pictures
CODE = "```rust\nfn move_hive(hive: &mut Hive, cart: &mut Cart, neighbours: &[Neighbour], hour: u8) {\n    for n in neighbours.iter().filter(|n| n.is_awake(hour) && n.has_moss()) {\n        n.tell(hive.name(), cart.leaves_at(hour), \"we go to the heath tonight\");\n    }\n}\n```"
case("n-code-box", f'= Code\n{E}\n#figure(caption: [Moving.], block(width: 100%, stroke: 0.4pt, inset: 6pt, {CODE}))', [r"\n    for n in", r"\n        n\.tell"], [], ALL, head=EN)
case("n-code-place", f'= Code\n{E}\n#figure(placement: top, caption: [Moving.], supplement: [Listing], kind: raw, {CODE})\n\n{E * 4}', [r"\n    for n in", r"\n        n\.tell"], [], ("prl", "ieee"), head=TWO)
PIC = 'rect(width: 100%, height: 24mm, fill: gradient.linear(white, orange))'
case("n-row-two", f'= Data\n{E} See @x and @y.\n\n#place(auto, scope: "parent", float: true)[\n  #grid(columns: (2fr, 1fr), column-gutter: 5mm,\n    [#figure({PIC}, caption: [Heath.]) <x>],\n    [#figure({PIC}, caption: [Cart.]) <y>])\n]\n\n{E * 6}', [r"caption\{Heath\.\}", r"caption\{Cart\.\}"], [r"width=0\.[12]\d*\\linewidth\]\{[^\n]*\n\\caption\{Heath"], ("ieee", "prl"), head=TWO)
case("n-wide-one", f'= Data\n{E} See @x.\n\n#place(top, scope: "parent", float: true)[#figure({PIC}, caption: [Heath.]) <x>]\n\n{E * 6}', [r"figure\*", r"caption\{Heath\.\}"], [], ("ieee", "acm-sigconf"), head=TWO)
case("n-nested-wide", f'= Data\n{E}\n- Look:\n  - #table(columns: 3, [Heathbeekeepersassociation], [Heathbeekeepersassociation], [Heathbeekeepersassociation], [1], [2], [3])\n- {E}', [r"Heathbeekeepersassociation"], [], ("prl", "ieee"), head=EN)
case("n-greek", '= Data\nThe word η μέλισσα, or ὁ μελισσουργός, not α and β.', [r"η μέλισσα", r"\$\\alpha\$ and \$\\beta\$"], [], ("ieee", "elsevier"), head=EN)
case("n-dates", f'#align(center)[Received: 4 May 2021; Accepted: 9 June 2021]\n= Data\n{E}', [r"received\{4 May 2021\}"], [r"(?s)4 May 2021.*4 May 2021"], ("acm-sigconf",), head=EN)

if __name__ == "__main__":
    cases.main()
