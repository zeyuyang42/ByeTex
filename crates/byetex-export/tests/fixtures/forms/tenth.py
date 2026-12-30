"""A tenth set, written after the ninth one passed. Run like cases.py."""
import cases
from cases import case

cases.C.clear()
E = "Glaziers walked from farm to farm with panes on their backs, and sang so that people would open. "
G = "Glaser gingen mit Scheiben auf dem Rücken von Hof zu Hof und sangen, damit man ihnen öffnete. "
F = "Les vitriers allaient de ferme en ferme, des carreaux sur le dos, et chantaient pour qu’on ouvre. "


def top(title, name, lang="en", number="1.1", more=""):
    n = f'#set heading(numbering: "{number}")\n' if number else ""
    return f'''#set page(margin: (x: 2.4cm, y: 3cm){more})
#set text(11pt, lang: "{lang}")
{n}#align(center)[
  = #text(20pt)[{title}]
  #v(4pt)
  {name}, School of Glass, Pane Hill
]
'''.replace("  = #text(20pt)[", "  #text(20pt, weight: 600)[")


EN, DE, FR = top("Panes on Their Backs", "Greta Holm"), top("Scheiben auf dem Rücken", "Gerda Holm", "de"), top("Des carreaux sur le dos", "Gisèle Orme", "fr")
PLAIN = top("Panes on Their Backs", "Greta Holm", number="")
TWO = top("Panes on Their Backs", "Greta Holm", more=", columns: 2")
ALL = ("ieee", "acm-sigconf", "prl", "elsevier", "lncs")
T = "= Data\n" + E + "\n"

case("k-stars", T + '#let sig(v, p) = { let s = if p < 0.01 [\\*\\*] else if p < 0.05 [\\*]; if p < 0.05 { strong[#v#super(s)] } else [#v] }\n#figure(table(columns: 3, [], [Walk], [Song], [Panes], sig(0.41, 0.001), sig(-0.12, 0.2), [Farms], sig(0.03, 0.6), sig(-0.33, 0.03)), caption: [Bold: p < 0.05.])', [r"textbf[^&\n]*0\.41", r"(textbf|boldmath)[^&\n]*0\.33"], [r"(textbf|boldmath)[^&\n]*0\.12", r"textbf[^&\n]*0\.03"], ALL, head=EN)
case("k-row-show", T + '#show table.cell: it => if it.y > 0 and calc.even(it.y) { emph(it) } else if it.y == 0 { smallcaps(it) } else { it }\n#figure(table(columns: 2, [Farm], [Panes], [North], [12], [South], [8], [West], [3]), caption: [Italic rows: broken.])', [r"(emph|textit)\{South\}", r"(emph|textit)\{8\}", r"textsc\{Farm\}"], [r"(emph|textit)\{(North|West)"], ALL, head=EN)
case("k-col-set", T + '#show table.cell.where(x: 0): set text(weight: "bold", fill: maroon)\n#figure(table(columns: 2, [Farm], [Panes], [North], [12]), caption: [Panes.])', [r"textbf[^&\n]*North", r"textcolor[^&\n]*North"], [r"textbf[^&\n]*12"], ALL, head=EN)
case("k-note-bold", T + '#figure(table(columns: 2, table.cell(colspan: 2)[*Farms#footnote[Where $x_1$ was seen.]*], [North], [12]), caption: [Panes.])', [r"textbf\{Farms", r"Where \$x_1\$ was"], [r"boldsymbol"], ("ieee", "elsevier", "lncs"), head=EN)
case("k-heat", T + '#let c(v) = table.cell(fill: if v > 5 { rgb("#ffcccc") } else { none }, [#v])\n#figure(table(columns: 3, c(3), c(9), c(1), c(7), c(2), c(8)), caption: [Shaded: more than 5.])', [r"cellcolor[^&\n]*9", r"cellcolor[^&\n]*7", r"cellcolor[^&\n]*8"], [r"cellcolor[^&\n]*3 &"], ALL, head=EN)
case("k-loose", f'= Data\n{E}\n\n#table(columns: 3, stroke: none, [], [*Old*], [*New*], [North], [12], [*15*], [South], [*9*], [8])\n\n{E}', [r"\\textbf\{15\}", r"\\textbf\{9\}"], [r"\\textbf\{12"], ALL, head=EN)

for i, (h, steps) in enumerate([("*Algorithm 1.* Selling panes", "Input: farm $f$ \\\n*for* $i = 1$ *to* $n$ *do* \\\n#h(1em)sing \\\n#h(1em)*if* door opens *then* \\\n#h(2em)sell \\\n*return* money"),
                                ("#strong[Algorithm 1 (Selling panes)]", "\\\n#text(8pt)[1] #h(0.5em) walk \\\n#text(8pt)[2] #h(0.5em) *while* no door *do* \\\n#text(8pt)[3] #h(1.5em) sing \\\n#text(8pt)[4] #h(0.5em) *return* money")]):
    case(f"k-alg-{i}", f'= Work\n{E}\n\n#block(width: 100%, stroke: (top: 0.8pt, bottom: 0.8pt), inset: (y: 6pt))[\n{h} {steps}\n]\n\n{E} See Algorithm 1.', [r"(sing|\\State sing)", r"caption\{[^\n]*Selling panes" if i else r"Selling panes"], [], ("ieee", "lncs"), head=EN)
case("k-alg-de", f'= Arbeit\n{G} Algorithmus 1 zeigt es.\n\n#block(fill: luma(240), inset: 8pt, width: 100%)[\n*Algorithmus 1* Scheiben verkaufen\n+ gehen\n+ *solange* keine Tür *führe aus*\n  + singen\n+ *Rückgabe* Geld\n]\n\n{G}', [r"caption\{Scheiben verkaufen\}", r"singen"], [r"textbf\{Algorithmus"], ("elsevier", "lncs"), head=DE)
case("k-alg-no", f'= Work\n{E}\n\n#block(inset: 6pt, stroke: 0.4pt)[*Algorithmic panes.* {E} {E}]\n\n{E}', [r"Algorithmic panes"], [r"begin\{algorithm"], ("ieee",), head=EN)

TAB = "#table(columns: 2, [North], [12], [South], [8])"
case("k-cap-after", f'= Data\n{E} Table 1 tells, and so does Table 2.\n\n{TAB}\n\n*Table 1:* Panes per farm.\n\n{E}\n\n{TAB}\n\n*Table 2:* Songs per farm.\n\n{E}', [r"caption\{Panes per farm\.?\}", r"caption\{Songs per farm\.?\}", r"Table~\\ref"], [r"textbf\{Table"], ("ieee", "lncs"), head=EN)
case("k-cap-fr", f'= Données\n{F} Le tableau 1 le montre.\n\n#align(center)[\n  *Tableau 1*\n\n  Carreaux par ferme\n\n  {TAB}\n]\n\n{F}', [r"Carreaux par ferme", r"North"], [], ("elsevier", "ieee"), head=FR)

P = "\n\n" + E * 3 + "\n\n"
case("k-head-line", f'#let sec(t) = {{ v(1em); text(14pt, weight: "bold", t); line(length: 100%, stroke: 0.4pt) }}\n#sec[Introduction]{P}#sec[Songs]{P}#sec[Results]{P}#sec[Discussion]{P}', [r"section\*?\{Introduction\}", r"section\*?\{Songs\}", r"section\*?\{Discussion\}"], [], ("ieee", "lncs"), head=PLAIN)
case("k-head-letters", f'= One{P}#align(center)[_A. Songs_]{P}#align(center)[_B. Doors_]{P}= Two{P}', [r"Songs", r"Doors"], [r"section\*?\{A\. Songs"], ("ieee",), head=top("Panes on Their Backs", "Greta Holm", number="I."))
case("k-head-part", f'#let s(n, t) = block(text(13pt, smallcaps[§#n #h(.4em) #t]))\n#s(1)[Introduction]{P}#s(2)[Songs]{P}#s(3)[Results]{P}', [r"section\*?\{[^\n]*Introduction\}", r"section\*?\{[^\n]*Songs\}", r"section\*?\{[^\n]*Results\}"], [], ("ieee", "elsevier"), head=PLAIN)

Q = "He sang so badly that we opened the door only to make him stop, and then my mother bought two panes."
for i, (b, yes) in enumerate([('#block(inset: (left: 3em), text(style: "italic")[@@])', 1), ('#block(inset: (x: 2em, y: 1em))[@@\n\n@@]', 1), ('#block(fill: luma(240), inset: 10pt)[@@]', 0), ('#block(inset: (left: 1em), stroke: (left: 1pt + red))[#text(red)[*Warning.*] @@]', 0), ('#block(width: 85%, inset: (left: 15%))[@@]', 1), ('#pad(left: 1em)[@@]', 0)]):
    case(f"k-quote-{i}", f'= Voices\n{E * 2}\n\n{b.replace("@@", Q)}\n\n{E}', [r"(?s)\\begin\{quot[^\n]*\n.*sang so badly" if yes else "sang so badly"], [] if yes else [r"begin\{quot"], ("ieee", "elsevier"), head=EN)

case("k-ex-pic", f'= Songs\n{E} @s1 is one.\n#figure(rect(width: 6cm, height: 1cm, fill: silver), caption: [The first line of the song.], kind: "example", supplement: [Example]) <s1>\n{E}', [r"caption\{The first line of the song\.\}", r"includegraphics", r"Example~\\ref\{s1\}"], [r"newtheorem"], ("ieee", "acm-sigconf", "prl"), head=EN)
case("k-ex-text", f'= Songs\n{E} @s1 is one.\n#figure([We sing three lines and wait at the door.], caption: [Waiting], kind: "example", supplement: [Example]) <s1>\n{E}', [r"begin\{example\}\[Waiting\]"], [], ("ieee", "lncs"), head=EN)
case("k-fn-list", f'= Law\n{E}#footnote[Holm, 1.] <a> {E}#footnote[Holm, 5.] <b> {E} See notes @a and @b.', [r"textsuperscript\{\\ref\{a\}\}", r"textsuperscript\{\\ref\{b\}\}"], [], ("ieee",), head=EN)
case("k-fn-mark", f'= Law\n#show ref: it => if it.element != none and it.element.func() == footnote {{ super(link(it.target, numbering("1", ..counter(footnote).at(it.target)))) }} else {{ it }}\n{E}#footnote[Holm, 1.] <a> {E} again@a', [r"again\\textsuperscript\{\\ref\{a\}\}"], [], ("ieee", "elsevier"), head=EN)
case("k-end-word", f'= Main\n*Lemma 1.* _Doors open._\n\n_Proof of @x._ They do. #h(1fr) ⊣\n\n*Lemma 2.* _Doors close._ \n\n$ a = b $ <x>'.replace(" of @x", "").replace(" <x>", ""), [r"qedsymbol\}\{\$\\dashv\$\}"], [], ("ieee", "elsevier"), head=EN)
case("k-st-deep", f'= Main\n#let th(b) = block[*Theorem 1.* #text(style: "italic", b)]\n#th[Let $p$ be a pane.\n+ If $p$ breaks, then\n  - the farm is cold, and\n  - $p$ is sold.\n+ Else we sing.\n]\n\n{E}', [r"\\item the farm is cold, and", r"\\item Else we sing\."], [r"(emph|textit)\{the farm"], ("ieee", "lncs"), head=EN)
CODE = "```c\nint sell(struct farm *f, struct pane *p, int panes, const char *song, int hours) {\n    while (!f->door_open && hours-- > 0) {\n        sing(song, f->distance, p->thickness, panes, hours, f->dogs, f->children);\n    }\n    return panes * p->price;\n}\n```"
case("k-code-two", f'= Code\n{E}\n#figure(grid(columns: 1, row-gutter: 6pt, {CODE}), caption: [Selling.], kind: raw, supplement: [Listing])', [r"\n    while", r"\n        sing"], [], ALL, head=EN)
case("k-code-loose", f'= Code\n{E}\n\n{CODE[0:]}\n\n{E}', [r"\n    while", r"\n        sing"], [], ("prl", "acm-sigconf"), head=TWO)
PIC = 'rect(width: 100%, height: 22mm, fill: yellow)'
case("k-grid-of-figs", f'= Data\n{E} See @x and @y.\n\n#grid(columns: 2, gutter: 5mm, [#figure({PIC}, caption: [Door.]) <x>], [#figure({PIC}, caption: [Pane.]) <y>])\n\n{E * 3}', [r"caption\{Door\.\}", r"caption\{Pane\.\}"], [r"width=0\.[12]\d*\\linewidth"], ALL, head=EN)
case("k-num-list", '#set figure(numbering: (..n) => { let c = counter(heading).get(); numbering("A.1", c.at(0), ..n) })\n= One\n' + E + f'\n#figure({PIC}, caption: [Door.]) <x>\n#figure(table(columns: 1, [a]), caption: [Tab.]) <t>\n= Two\n$ a = b $\n#figure({PIC}, caption: [Pane.]) <y>\nSee @x, @t and @y.', [r"\\ref\{x\}", r"\\ref\{t\}", r"\\ref\{y\}"], [], ("ieee", "acm-sigconf"), head=EN)
case("k-cites", f'= Data\nPanes are heavy @k. Figure 1 shows one; compare @k, Figure 1.\n#figure({PIC}, caption: [Pane.]) <p>\n#bibliography(bytes("@book{{k, author={{Ann Lee}}, title={{Glass}}, year={{1984}}}}"))', [r"Fig(\.|ure)~\\ref\{p\} shows", r", Figure 1\."], [], ("ieee", "lncs"), head=EN)

if __name__ == "__main__":
    cases.main()
