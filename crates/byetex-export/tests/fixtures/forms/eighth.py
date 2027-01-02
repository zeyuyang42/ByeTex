"""An eighth set, around the faults of the sixth exam. Run like cases.py."""
import cases
from cases import case

cases.C.clear()
E = "Barges carried slate down the canal until the frost, and the horses knew every lock by its sound. "
G = "Bis zum Frost fuhren Kähne mit Schiefer den Kanal hinab, und die Pferde kannten jede Schleuse. "
F = "Jusqu’au gel, des péniches descendaient l’ardoise sur le canal, et les chevaux savaient chaque écluse. "


def top(title, name, lang="en", number=True, more=""):
    n = '#set heading(numbering: "1.1")\n' if number else ""
    return f'''#set page(margin: 2.6cm{more})
#set text(lang: "{lang}")
{n}#align(center)[
  #text(18pt, weight: "bold")[{title}]

  {name}

  Lock House College, Slateford
]
'''


EN, DE, FR = top("Slate on the Canal", "Bridget Lowe"), top("Schiefer auf dem Kanal", "Birgit Loh", "de"), top("L’ardoise sur le canal", "Brigitte Lauze", "fr")
PLAIN = top("Slate on the Canal", "Bridget Lowe", number=False)
TWO = top("Slate on the Canal", "Bridget Lowe", more=", columns: 2")
ALL = ("ieee", "acm-sigconf", "prl", "elsevier", "lncs")

# --- emphasis in cells
T = "= Data\n" + E + "\n"
case("z-bold-fn", T + '#let best(x) = text(weight: "bold", x)\n#figure(table(columns: 3, [Lock], [A], [B], [Upper], best[4.1], [3.9], [Lower], [2.2], best[-2.7]), caption: [Bold: best value.])', [r"\\textbf\{4\.1\}", r"textbf\{\\boldmath\s*\$-2\.7\$\}|\\textbf\{\$\\mathbf|boldmath"], [r"\\textbf\{3\.9"], ALL, head=EN)
case("z-bold-if", T + '#let v = (1.2, -3.4, 0.7, 2.9)\n#let show-t(t) = if calc.abs(t) > 2 { strong(str(t)) } else { str(t) }\n#figure(table(columns: 4, ..("a", "b", "c", "d").map(x => [#x]), ..v.map(show-t)), caption: [Bold where $|t| > 2$.])', [r"textbf\{2\.9\}", r"(textbf|boldmath)[^&\n]*3\.4"], [r"textbf\{1\.2", r"textbf\{0\.7"], ALL, head=EN)
case("z-bold-show", T + '#show table.cell.where(x: 2): strong\n#figure(table(columns: 3, [Lock], [Old], [New], [Upper], [41], [39], [Lower], [22], [27]), caption: [New values in bold.])', [r"textbf\{39\}", r"textbf\{27\}"], [r"textbf\{41"], ALL, head=EN)
case("z-bold-show-set", T + '#show table.cell.where(y: 0): set text(weight: "bold")\n#show table.cell.where(x: 1, y: 2): set text(style: "italic")\n#figure(table(columns: 2, [Lock], [Depth], [Upper], [41], [Lower], [22]), caption: [Italic: guessed.])', [r"textbf\{(Lock|Depth)\}", r"(emph|textit)\{22\}"], [r"(emph|textit)\{41"], ALL, head=EN)
case("z-colour", T + '#let bad(x) = text(fill: red, x)\n#figure(table(columns: 2, [Lock], [Depth], [Upper], bad[41], [Lower], [22]), caption: [Red: too deep.])', [r"textcolor(\[HTML\])?\{\w+\}\{41\}"], [r"textcolor[^&\n]*22"], ALL, head=EN)
case("z-underline", T + '#figure(table(columns: 3, [Lock], [Depth], [Rise], [Upper], underline[41], strike[7], [Lower], [22], highlight[8]), caption: [Second best is underlined.])', [r"(underline|uline)\{41\}", r"(sout|st)\{7\}", r"(hl|colorbox|sethlcolor|highlight)[^&\n]*8"], [], ALL, head=EN)
case("z-fill", T + '#figure(table(columns: 3, fill: (x, y) => if x == 2 and y > 0 { yellow }, [Lock], [Depth], [Rise], [Upper], [41], [7], [Lower], [22], [8]), caption: [Yellow: measured twice.])', [r"cellcolor[^&\n]*7", r"cellcolor[^&\n]*8"], [r"cellcolor[^&\n]*41"], ALL, head=EN)
case("z-csv", T + '#let rows = (("Upper", "41", "1"), ("Lower", "22", "0"))\n#figure(table(columns: 2, [*Lock*], [*Depth*], ..rows.map(((n, d, b)) => (n, if b == "1" [_#(d)_] else [#d])).flatten()), caption: [Italics: estimated.])', [r"(emph|textit)\{41\}"], [r"(emph|textit)\{22\}"], ALL, head=EN)

# --- numbers of figures with context
case("z-num-section", '#set figure(numbering: n => { let h = counter(heading).get().first(); [#h.#n] })\n= One\n' + E + '\n= Two\n' + E + '\n$ a = b $ <e>\n#figure(rect(width: 3cm), caption: [Sky.]) <s>\nSee @s.', [r"caption\{Sky\.\}", r"\\ref\{s\}"], [], head=EN)
case("z-num-two", '#set math.equation(numbering: "(1)")\n#set figure(numbering: n => numbering("1.1", counter(heading).get().first(), n))\n= One\n$ a = b $ <e>\n#figure(table(columns: 2, [a], [b]), caption: [Tab.]) <t>\n= Two\n$ c = d $ <f>\n#figure(rect(width: 3cm), caption: [Pic.]) <p>\nSee @t, @p, @e and @f.', [r"\\ref\{t\}", r"\\ref\{p\}"], [], ALL, head=EN)

# --- algorithms typed by hand
ALG = ["*Algorithm 1* Passing a lock \\\n1: open the gate \\\n2: *while* water is low *do* \\\n3: #h(1.5em)wait \\\n4: *end while* \\\n5: *return* the horse",
       "*Algorithm 1:* Passing a lock\n\n+ open the gate\n+ *while* water is low *do*\n  + wait\n+ *end while*\n+ *return* the horse",
       "*Algorithm 1.* _Passing a lock_ \\\nopen the gate \\\n*while* water is low *do* \\\n#h(2em)wait \\\n*end while* \\\n*return* the horse"]
for i, a in enumerate(ALG):
    for k, box in enumerate(['#block(stroke: (y: 0.6pt), inset: (y: 5pt), width: 100%)[@@]', '#block(fill: luma(245), inset: 8pt, radius: 2pt)[\n@@\n]', '#rect(width: 100%)[@@]']):
        case(f"z-alg-{i}{k}", f'= Work\n{E} Algorithm 1 says how.\n\n{box.replace('@@', a)}\n\n{E}', [r"caption\{[^\n]*Passing a lock", r"\\While\{water is low\}\s*(\\State|\\Statex \\hspace\{1.5em\}1\.) wait"], [r"textbf\{Algorithm"], ("ieee", "lncs"), head=EN)
case("z-alg-other", f'= Work\n{E}\n\n#block(stroke: 0.5pt, inset: 6pt)[*Algorithms 1 and 2* were written by lock keepers. They \\ are old.]\n\n{E}', [r"Algorithms 1 and 2"], [r"begin\{algorithm"], head=EN)
case("z-alg-title", f'= Work\n{E}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Passing.], table(columns: (auto, 1fr), stroke: none, table.hline(), table.cell(colspan: 2)[*Lock keeper*], table.hline(stroke: .5pt), ..([open], [*while* low *do*], [#h(1em)wait], [*return*]).enumerate(start: 1).map(((i, x)) => ([#i:], x)).flatten(), table.hline()))', [r"Lock keeper", r"\\While\{low\}\s*\\State wait"], [r"begin\{tabular"], ("ieee", "acm-sigconf"), head=EN)

# --- captions typed by hand
TAB = "#table(columns: 2, stroke: none, table.hline(), [Lock], [Depth], table.hline(), [Upper], [41], table.hline())"
case("z-cap-apa", f'= Data\n{E} Table 1 and Table 2 tell.\n\n*Table 1*\n\n_Depth of Locks_\n\n{TAB}\n\n_Note._ In feet.\n\n{E}\n\n*Table 2*\n\n_Depth of Pools_\n\n{TAB}\n\n{E}', [r"caption\{Depth of Locks\}", r"caption\{Depth of Pools\}", r"Table~\\ref"], [r"textbf\{Table"], ALL, head=EN)
case("z-cap-block", f'= Data\n{E}\n\n#block(breakable: false, width: 100%)[\n  #set align(left)\n  *Table 1.* \\\n  _Depth of Locks_\n  {TAB}\n  #text(9pt)[_Note._ In feet.]\n]\n\n{E}', [r"Depth of Locks", r"In feet", r"Upper & 41"], [], ("ieee", "lncs"), head=EN)
case("z-cap-de", f'= Daten\n{G} Tabelle 1 zeigt es.\n\n#align(center)[*Tabelle 1*]\n\n#align(center)[Tiefe der Schleusen]\n\n#align(center, {TAB[1:]})\n\n{G}', [r"caption\{Tiefe der Schleusen\}"], [r"textbf\{Tabelle"], ("elsevier", "lncs"), head=DE)
case("z-cap-prose", f'= Data\n{E}\n\n*Table 1*\n\n{E * 5}\n\n{TAB}\n\n{E}', [r"textbf\{Table 1\}"], [], ("ieee",), head=EN)

# --- headings of the author's own
P = "\n\n" + E * 3 + "\n\n"
case("z-head-sc", '#let n = counter("part")\n#let part(t) = { n.step(); align(center, smallcaps[#context n.display("I.") #t]) }\n#let sub(t) = [_#(t)_]\n' + f'#part[Introduction]{P}#part[Locks]{P}#sub[A. Gates]{P}#sub[B. Horses]{P}#part[Results]{P}#align(center, smallcaps[Acknowledgment]){P}', [r"\\section\{Introduction\}", r"\\subsection\{Gates\}", r"\\subsection\{Horses\}", r"(section\*\{Acknowledgment\}|begin\{acks\})"], [r"textsc\{I"], ("ieee", "acm-sigconf", "elsevier"), head=PLAIN)
case("z-head-caps", f'#let part(t) = align(center, strong(upper(t)))\n#part[Introduction]{P}#part[Locks and horses]{P}#part[Results]{P}#part[Discussion]{P}', [r"(?i)section\*?\{Introduction\}", r"(?i)section\*?\{Locks and horses\}", r"(?i)section\*?\{Discussion\}"], [r"begin\{center\}"], ("ieee", "lncs"), head=PLAIN)
case("z-head-u", f'#let part(t) = block(above: 1.5em, below: 0.8em, underline(text(13pt, t)))\n#part[Introduction]{P}#part[Locks]{P}#part[Conclusion]{P}', [r"section\*?\{Introduction\}", r"section\*?\{Locks\}", r"section\*?\{Conclusion\}"], [], ("ieee",), head=PLAIN)
case("z-head-de", f'#let teil(n, t) = align(center, text(12pt, weight: "bold")[#n. #t])\n#teil[1][Einleitung]\n{G * 3}\n#teil[2][Schleusen]\n{G * 3}\n#teil[3][Ergebnisse]\n{G * 3}', [r"section\{Einleitung\}", r"section\{Schleusen\}", r"section\{Ergebnisse\}"], [r"begin\{center\}"], ("elsevier", "lncs"), head=top("Schiefer auf dem Kanal", "Birgit Loh", "de", False))
case("z-head-not", f'= Introduction{P}#align(center)[_Slow is the water, slow the day_]{P}= Results{P}#align(center, smallcaps[The End])', [r"Slow is the water", r"The End"], [r"section\*?\{(Slow|.*The End)"], ("ieee",), head=EN)

# --- quotations
Q = "The gate was heavy, and my father held it with his back while the horse stood and looked at him."
for i, b in enumerate(['#block(inset: (left: 1cm))[#set text(9.5pt)\n@@]', '#block(stroke: (left: 1.5pt + gray), inset: (left: 0.8em, y: 0.2em))[@@]', '#rect(stroke: (left: 2pt), inset: (left: 1em))[@@]', '#pad(left: 2.4em)[@@]', '#block(inset: (left: 0.4in, right: 0.4in))[_@@_]']):
    case(f"z-quote-{i}", f'= Voices\n{E * 2}\n\n{b.replace('@@', Q)}\n\n{E}', [r"(?s)\\begin\{quot[^\n]*\n.*The gate was heavy"], [], ("ieee", "acm-sigconf"), head=EN)
case("z-quote-rule", f'= Law\n{E * 2} We propose:\n\n#block(inset: (x: 0.5in), above: 1em, below: 1em)[\n  A boat may pass the gate before another boat that waits there only if\n  #set enum(numbering: "(a)")\n  + it carries slate that was paid for; or\n  + the keeper asks for it, namely\n    #set enum(numbering: "(i)")\n    + in winter, or\n    + at night.\n]\n\n{E}', [r"(?s)begin\{quot.*begin\{enumerate\}.*in winter.*end\{quot"], [], ("ieee", "elsevier"), head=EN)
case("z-quote-not", f'= Tips\n{E * 2}\n\n#block(inset: (left: 1em))[Short line here.]\n\n#block(inset: 8pt)[*Tip.* {Q}]\n\n{E}', [r"Short line here", r"Tip"], [r"begin\{quot"], ("ieee",), head=EN)

# --- notes named in the text
case("z-note-ref", f'#show ref: it => if it.element != none and it.element.func() == footnote {{ link(it.element.location(), numbering("1", ..counter(footnote).at(it.element.location()))) }} else {{ it }}\n= Law\n{E}#footnote[Lowe, 1.] <fn:a> {E}#footnote[Lowe, _supra_ note @fn:a, at 2.] {E}', [r"supra\}? note[~ ]\\ref\{fn:a\}, at 2"], [r"textsuperscript\{\\ref"], ALL, head=EN)
case("z-note-plain", f'= Law\n{E}#footnote[Lowe, 1.] <fn:a> {E}@fn:a', [r"textsuperscript\{\\ref\{fn:a\}\}"], [], ("ieee", "acm-sigconf"), head=EN)

# --- end marks, lists in statements
case("z-end-dashv", f'= Main\n*Theorem 1.* _Gates close._\n\n_Proof._ Water pushes them. #h(1fr) ⊣\n\n{E}', [r"qedsymbol\}\{\$\\dashv\$\}"], [r"them\.[^\n]*dashv\$?\n\\end"], ("ieee", "elsevier", "acm-sigconf"), head=EN)
case("z-end-claim", f'= Main\n#let cl(b) = block(inset: (left: 1.5em))[_Proof of the claim._ #b #h(1fr) $tack.l$#sub[Claim]]\n*Theorem 1.* _Gates close._\n\n_Proof._ We look.\n#cl[Water pushes them.]\nThis is all. #h(1fr) $square$\n\n{E}', [r"dashv", r"Claim\}"], [r"dashv\$\\textsubscript\{Claim\}\s*\\end\{proof"], ("ieee", "acm-sigconf"), head=EN)
case("z-st-list", f'= Main\n#let th(n, b) = block(width: 100%)[*Theorem #n.* _#(b)_]\n#th(1)[For a gate $g$ these hold:\n#set enum(numbering: "(i)")\n+ $g$ closes, and $h$ opens;\n+ the horse waits.\n]\n\n{E}', [r"\\item \$g\$ closes, and \$h\$ opens;", r"\\item the horse waits\."], [r"emph\{closes"], ("ieee", "lncs"), head=EN)
case("z-st-a", f'= Main\n#let result(k, n, b) = block(width: 100%)[*#k #n.* _#b _]\n#result([Theorem], 1)[(a) Gates close. (b) Horses wait.]\n\n#result([Theorem], 2)[(Lowe) Gates open.]\n\n{E}', [r"\(a\) Gates close", r"\(b\) Horses"], [r"begin\{theorem\}\[a"], ("ieee", "elsevier"), head=EN)

# --- code and pictures
CODE = "```python\ndef pass_lock(boat, gate, horses, water_level, keeper_is_awake):\n    if gate.open:\n        boat.go(horses.count(), water_level.now(), keeper_is_awake)\n    return boat\n```"
case("z-code-float", f'= Code\n{E}\n#figure({CODE}, caption: [Passing.])'.replace("figure(```", "figure(```"), [r"\n    if gate\.open", r"\n        boat\.go"], [], ALL, head=EN)
PIC = "rect(width: 100%, height: 26mm, fill: blue.lighten(60%))"
case("z-row", f'= Data\n{E} See @a, @b and @c.\n\n#place(top, scope: "parent", float: true, grid(columns: (1fr,) * 3, gutter: 4mm, [#figure({PIC}, caption: [Gates.]) <a>], [#figure({PIC}, caption: [Horses.]) <b>], [#figure({PIC}, caption: [Boats.]) <c>]))\n\n{E * 6}', [r"caption\{Gates\.\}", r"caption\{Boats\.\}"], [r"figure\*", r"width=0\.[12]"], ("ieee", "prl", "acm-sigconf"), head=TWO)
case("z-list-wide", f'= Data\n{E}\n+ Look:\n  #table(columns: 4, [Lockkeepersassociation], [Lockkeepersassociation], [Lockkeepersassociation], [Lockkeepersassociation], [1], [2], [3], [4])\n+ Then {E}', [r"Lockkeepersassociation"], [], ("prl", "ieee"), head=EN)
case("z-math-table", '= Data\n#figure(table(columns: 5, stroke: none, table.hline(), ..range(3).map(i => ([$#i$], ..range(4).map(j => $0.37#i#j - 0.0890 i$))).flatten(), table.hline()), caption: [Modes.])', [r"0\.0890 i"], [], ALL, head=EN)
case("z-cite-table", f'= Data\nWe follow @k. Table 1 lists the locks. In @k, Table 1, there are more.\n#figure({TAB[1:]}, caption: [Locks.]) <t>\n#bibliography(bytes("@book{{k, author={{Ann Lee}}, title={{Locks}}, year={{1984}}}}"))', [r"Table~\\ref\{t\} lists", r", Table 1, there"], [], ("ieee", "prl"), head=EN)
case("z-greek", '= Data\nShe said “η Μαρία διάβασε το βιβλίο” while η was 3.', [r"η Μαρία", r"while \$\\eta\$ was"], [], ALL, head=EN)

if __name__ == "__main__":
    cases.main()
