"""A seventh set, written after the sixth one passed. Run like cases.py."""
import cases
from cases import case

cases.C.clear()
E = "Kites were flown from the dyke in autumn, and the wind took most of them to the other side. "
G = "Im Herbst ließ man am Deich Drachen steigen, und der Wind trug die meisten ans andere Ufer. "
F = "En automne on lançait des cerfs-volants depuis la digue, et le vent en emportait la plupart. "
S = "En otoño se volaban cometas desde el dique, y el viento se llevaba la mayoría a la otra orilla. "
N = "In de herfst vlogen de vliegers van de dijk, en de wind nam de meeste mee naar de overkant. "


def top(title, name, lang="en", number=True):
    n = '#set heading(numbering: "1.1.")\n' if number else ""
    return f'''#set page(margin: 3cm)
#set text(lang: "{lang}")
{n}#align(center)[
  #block(text(weight: 700, 1.7em, "{title}"))
  #block[{name} #h(1em) #link("mailto:{name.split()[0].lower()}@example.org")]
  #block[Dyke School, Eastport]
]
'''


EN, DE, FR, ES, NL = top("Kites over the Dyke", "Olive Marsh"), top("Drachen am Deich", "Olga Marsch", "de"), top("Les cerfs-volants de la digue", "Odile Marais", "fr"), top("Cometas en el dique", "Olga Marín", "es"), top("Vliegers boven de dijk", "Olga Meers", "nl")
PLAIN = top("Kites over the Dyke", "Olive Marsh", number=False)
A, B2 = "rect(width: 100%, height: 26mm, fill: blue.lighten(60%))", "rect(width: 100%, height: 26mm, stroke: 2pt)"

case("y-steps-dutch", f'= Werk\n{N}\n#figure(kind: "algorithm", supplement: [Algoritme], caption: [Vliegeren], grid(columns: (1.6em, 1fr), align: (right, left), column-gutter: 0.6em, row-gutter: 0.45em, ..([*invoer:* vlieger $k$], [*zolang* er wind is *doe*], [#h(1.2em)geef lijn], [*geef terug* $k$]).enumerate(start: 1).map(((i, x)) => (text(0.8em, luma(120))[#i], x)).flatten()))', [r"algorithmic\}\[1\]", r"geef lijn"], [r"\\Comment\{", r"textcolor"], head=NL)
case("y-steps-notes", f'= Work\n{E}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Flying], table(columns: (auto, 1fr, auto), stroke: none, align: left, [1:], [$l <- 0$], [#sym.slash.double length of the line], [2:], [*while* wind *do*], [], [3:], [#h(1em)$l <- l + 1$], [#sym.slash.double let go], [4:], [*return* $l$], []))', [r"algorithmic\}\[1\]", r"length of the line", r"let go"], [r"\\Comment\{[^\n]*textbf\{while"], head=EN)
case("y-steps-table-cited", f'= Work\n{E} In lines 2--3 of @k the line gets longer.\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Flying], table(columns: 2, stroke: none, align: left, [1], [*Input:* kite $k$], [2], [*while* wind *do*], [3], [#h(1em)$l <- l + 1$], [4], [*return* $l$])) <k>', [r"algorithmic\}\[1\]", r"lines 2", r"\\State[^\n]*Input"], [r"\\Require"], head=EN)
case("y-pics-nl", f'= Gegevens\n{N}\n#figure(grid(columns: 2, column-gutter: 4mm, {A}, {B2}), caption: [Links de dijk, rechts de overkant.])', [r"includegraphics"], [], ("ieee", "lncs"), head=NL)
case("y-pics-prose", f'= Data\n{E} @p shows the dyke (left panel) and the far side (right panel).\n#figure(table(columns: 2, stroke: none, {A}, {B2}, [morning], [evening]), caption: [Two sides.]) <p>', [r"table\*", r"morning", r"evening"], [r"\\\\\[1ex\]"], ("ieee",), head=EN)
case("y-pics-es", f'= Datos\n{S}\n#figure(grid(columns: 2, column-gutter: 4mm, {A}, {B2}), caption: [Izquierda: el dique. Derecha: la otra orilla.])', [r"includegraphics"], [r"\\\\\[1ex\]"], ("ieee", "elsevier", "prl"), head=ES)
case("y-pics-rows", f'= Data\n{E}\n#figure(grid(columns: 1, row-gutter: 3mm, {A}, {B2}), caption: [The dyke (upper panel) and the far side (lower panel).])', [r"includegraphics"], [r"figure\*", r"\\hfill"], ("ieee",), head=EN)
case("y-notes-de", f'= Recht\n{G}#footnote[Marsch, _Deichrecht_, S. 1.] {G}#footnote[Marsch, a. a. O. (Anm. 1), S. 2.] {G}#footnote[Vgl. Anm. 2.]', [r"Anm\.[~ ]1", r"Anm\.[~ ]2"], [], ("elsevier", "lncs", "acm-sigconf"), head=DE)
case("y-notes-list", f'= Law\n- {E}#footnote[Marsh, 1.]\n- {E}#footnote[Marsh, note 1, at 2.]\n\n{E}#footnote[Both notes 1 and 2.]', [r"note[~ ]1, at 2", r"notes 1 and 2"], [], ("elsevier", "ieee"), head=EN)
case("y-claims", f'= Ideas\n{E}\n\n#block(stroke: 0.5pt, inset: 6pt)[*Claim 1.* Kites fly.\n\n*Claim 2.* Dykes do not.]\n\n{E}', [r"(?s)Kites fly\.\s*\\end\{", r"(?s)Dykes do not\.\s*\\end\{"], [], head=EN)
case("y-hyp-prose", f'= Ideas\n{E}\n\n*Hypothesis 1* (wind). Kites fly.\n\n*Hypothesis 2* (weight). Dykes do not.\n\n{E}', [r"(?s)wind.*Kites fly\.\s*\\end\{", r"(?s)weight.*Dykes do not\.\s*\\end\{"], [], head=EN)
case("y-fr-proof", f'= Cœur\n*Théorème 1.* _Le vent souffle._\n\n_Preuve._ On l’entend. #h(1fr) $square.filled$\n\n*Corollaire 2.* _Les cerfs-volants volent._\n\n{F}', [r"(?s)On l.entend\.\s*\\(end|qed)", r"(?s)volent\.\s*\\end\{"], [r"blacksquare"], head=FR)
case("y-restate", '#let th(k, t, b) = block(width: 100%)[*#k #t.* _#b _]\n= Main\n' + E + '\n#th("Theorem", "1")[Kites fly.]\n#th("Theorem", "2")[Dykes do not.]\n= Proofs\n' + E + '\n#th("Theorem", "2")[Dykes do not.]\n_Proof._ They are heavy. $square$\n#th("Theorem", "1")[Kites fly.]\n_Proof._ They are light. $square$', [r"(?s)Proofs.*setcounter\{\w+\}\{1\}\s*\\begin\{theorem\}\s*Dykes.*setcounter\{\w+\}\{0\}\s*\\begin\{theorem\}\s*Kites"], [], head=EN)
Q = "The line cut into my fingers, and I would not let go, and my brother shouted that the kite was gone long ago."
case("y-quote", f'= Voices\n{E}\n\n#block(width: 100%, inset: (x: 1.8em, y: 0.3em))[\n  #set text(size: 9.5pt)\n  {Q} (Man, 66)\n]\n\n{E}', [r"(?s)\\begin\{quot.*Man, 66"], [], head=EN)
case("y-quote-emph", f'= Voix\n{F}\n\n#pad(x: 2em, emph[« La ficelle me coupait les doigts, et je ne voulais pas lâcher, et mon frère criait. » (M., 66 ans)])\n\n{F}', [r"\\begin\{quot"], [], head=FR)
case("y-quote-many", "\n\n".join([f"= Voices\n{E}"] + [f"#pad(left: 1.5em, right: 1.5em)[{Q}]\n\n{E}"] * 3), [r"(?s)(\\begin\{quot.*){3}"], [], head=EN)
P = "\n\n" + E * 3 + "\n\n"
case("y-head-bar", f'*1 | Introduction*{P}*2 | Kites*{P}_2.1 | Lines_{P}_2.2 | Tails_{P}*3 | Results*{P}', [r"\\section\*?\{Kites\}", r"\\subsection\*?\{Lines\}", r"\\subsection\*?\{Tails\}"], [], head=PLAIN)
case("y-head-strong-emph", f'= Kites{P}*_1.1 Lines_*{P}*_1.2 Tails_*{P}= Results{P}', [r"\\subsection\{Lines\}", r"\\subsection\{Tails\}"], [], head=EN)
case("y-head-numbers", f'= Kites{P}*2014 was a windy year*{P}= Results{P}', [r"2014 was a windy year"], [r"\\subsection\{was"], head=EN)
case("y-ex", f'#set figure.caption(separator: [ ])\n#let ex(b) = figure(kind: "lx", supplement: none, numbering: "(1)", grid(columns: (2.5em, 1fr), align: left, context counter(figure.where(kind: "lx")).display("(1)"), b))\n#show figure.where(kind: "lx"): set block(width: 100%)\n= Daten\n{G}\n#ex[Der Drachen steigt.] <l1>\n#ex[\\*Der steigt Drachen.] <l2>\n\nIn @l2 stimmt etwas nicht.', [r"Der Drachen steigt", r"Der steigt Drachen"], [r"\(1\)[^\n]*\(1\)"], head=DE)
B = f"= Dyke <m>\n{E}\n== Lines <s>\n{E}\n== Tails <t>\n{E}\n= Results <r>\n{E}\n"
case("y-ask-title", '#show heading.where(level: 2): it => { let p = query(selector(heading.where(level: 1)).before(it.location())).last(); block[#counter(heading).display() #it.body #sym.dash.en #p.body] }\n' + B, [r"\\subsection\{Lines\s*(--|–|\\textendash)[^}\n]*Dyke\}", r"\\section\{Results\}"], [], head=EN)
case("y-ask-both", B + '#context { let (h, n) = (query(heading).len(), counter(heading).final()); assert(n == (2,), message: repr(n)); [There are #h headings, #n.first() of them large.] }', [r"There are 4 headings, 2 of them large\."], [], head=EN)
case("y-ask-loop", '#let seen = state("seen", (:))\n#let first(k, long) = { context if k not in seen.get() [#long (#k)] else [#k]; seen.update(d => d + ((k): 1)) }\n' + B + '#first("KF", "kite flying") is old. #first("KF", "kite flying") is fun. #first("LO", "letting go") is not.', [r"kite flying \(KF\) is old\. KF is fun\. letting go \(LO\) is not\."], [], head=EN)
case("y-ask-array", B + '#let names = ("Dyke", "Lines", "Tails", "Results")\n#context for (i, h) in query(heading).enumerate() { assert(h.body.text == names.at(i)) }\n#context names.at(counter(heading).get().first() + 1) is the last name.', [r"Results is the last name\."], [], head=EN)
case("y-ask-figs", B + f'#figure({A}, caption: [Sky.]) <sky>\n#context {{ let c = counter(figure.where(kind: image)); [Of #c.final().first() picture, this is number #c.at(<sky>).first().] }}', [r"Of 1 picture, this is number 1\."], [], head=EN)
case("y-ask-pages", B + '#pagebreak()\n#context { let p = locate(<m>).page(); let q = here().page(); assert(q == p + 1); [#(q - p) page after the dyke.] }', [r"1 page after the dyke\."], [], head=EN)

if __name__ == "__main__":
    cases.main()
