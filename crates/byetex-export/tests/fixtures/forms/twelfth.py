"""A held-out set for the causes of the eleventh one, written after it passed."""
import cases
from cases import case

cases.C.clear()
E = "Bakers rose at three, lit the oven with last year’s vines, and slept again until the dough had risen. "
F = "Les boulangers se levaient à trois heures, allumaient le four, puis dormaient encore un peu. "


def top(title, name, lang="en", number="1.", more="", size="10pt"):
    n = f'#set heading(numbering: "{number}")\n' if number else ""
    return f'''#set page(paper: "a4"{more})
#set text(size: {size}, lang: "{lang}")
#set par(justify: true)
{n}#align(center, text(1.7em, weight: "bold")[{title}])
#align(center)[{name} \\ Guild of Bakers, Oven Lane]
'''


EN, FR = top("Dough before Dawn", "Mara Finch"), top("La pâte avant l’aube", "Mara Finet", "fr")
TWO = top("Dough before Dawn", "Mara Finch", more=", columns: 2")
ALL = ("ieee", "acm-sigconf", "prl", "elsevier", "lncs")
AMS = ("ieee", "prl", "elsevier")
B = '\n\n#bibliography(bytes("@article{rye, author={Ann Rye}, title={Crust}, journal={Oven}, year={1984}}\\n@article{oat, author={Bo Oat}, title={Crumb}, journal={Oven}, year={1990}}\\n@article{bran, author={Cy Bran}, title={Yeast}, journal={Oven}, year={1991}}"), style: "ieee")'

# Proofs with something in the place of the name.
K = '''#let thmkind(k, s) = (..a) => figure(kind: k, supplement: s, numbering: if k == "proof" { none } else { "1" }, caption: if a.pos().len() > 1 { a.pos().first() }, a.pos().last())
#show figure.where(kind: "proof"): it => align(left, block[*#it.supplement #if it.caption != none { it.caption.body }.* #it.body #h(1fr) #sym.square.stroked])
#show figure.where(kind: "theorem"): it => align(left, block[*#it.supplement #context it.counter.display()#if it.caption != none [ (#it.caption.body)].* #emph(it.body)])
#let theorem = thmkind("theorem", "Theorem")
#let proof = thmkind("proof", "%s")
'''
for i, (word, name, want, head) in enumerate([("Proof", "of @rise", r"Proof of Theorem~\\ref\{rise\}", EN), ("Proof", "of the first part", "Proof of the first part", EN), ("Preuve", "du théorème 1", "Preuve du théorème 1", FR), ("Proof", "by heat", r"Proof (\(by heat\)|by heat)", EN), ("Proof", "Second proof of @rise", r"Second proof of Theorem~\\ref\{rise\}", EN)]):
    case(f"b-proof-{i}", K % word + f'= Dough\n#theorem[Dough rises.] <rise>\n\n{E}\n\n#proof[{name}][It is warm.]\n\n#proof[It is wet.]\n\n{E}', [r"[\[{]" + want + r"[\]}]", r"begin\{proof(\}\[Preuve\]|of\}\{Preuve\})\n" if word == "Preuve" else r"begin\{proof\}\n"], [r"Proof Second", r"[\[{](of|du) "], ("ieee", "lncs", "acm-sigconf"), head=head)

# What belongs to a statement.
def inside(kind, words):
    return rf"(?s)begin\{{{kind}\}}(?:(?!end\{{{kind}\}}).)*{words}"
def outside(kind, words):
    return rf"(?s)end\{{{kind}\}}(?:(?!begin\{{{kind}\}}).)*{words}"
case("b-in-0", f"= Dough\n{E}\n\n*Definition 1* (Loaf)*.* A _loaf_ is a pair\n$ (c, d), $\nwhere $c$ is a crust. It has\n$ c > 0 $\nand is brown.\n\nA crumb is no loaf. {E}", [inside("definition", "is brown"), outside("definition", "no loaf")], [], ALL, head=EN)
case("b-in-1", f"= Dough\n{E}\n\n#block(inset: (y: 4pt))[*Definition 1.* A _loaf_ is a pair\n$ (c, d) $ <pair>\nwhere $c$ is a crust.\n\n It is brown.]\n\nA crumb is no loaf. {E}", [inside("definition", "is brown"), outside("definition", "no loaf")], [], ALL, head=EN)
case("b-in-2", f"= Dough\n#let defi(x) = [\n  *Definition 1.* #x\n  #v(.5em)\n]\n{E}\n\n#defi[Let $d$ be dough with\n  $ d = f + w $\n  for flour $f$ and\n  $ f > w. $\n]\nA crumb is no loaf. {E}", [inside("definition", r"f > w")], [inside("definition", "no loaf")], ALL, head=EN)
case("b-in-3", f"= Dough\n{E}\n\n*Remark 1.* It holds that\n\n$ d = f + w. $\n\nA crumb is no loaf. {E}", [inside("remark", r"f \+ w")], [inside("remark", "no loaf")], ALL, head=EN)
case("b-in-4", f"= Dough\n{E}\n\n*Lemma 1.* _For dough_ $d$\n$ d = f + w $\n_holds, and_\n$ f > w $\n_holds as well._\n\nA crumb is no loaf. {E}", [inside("lemma", "holds as well"), outside("lemma", "no loaf")], [], ("ieee", "lncs", "prl"), head=EN)

# The look of statements.
def before(w):
    return r"(?s)^((?!theoremstyle).)*\\newtheorem\{[a-zé]*\}(\[[a-z]*\])?\{" + w
def under(style, w):
    return r"(?s)theoremstyle\{(acm)?" + style + r"\}(?:(?!theoremstyle).)*\\newtheorem\{[a-zé]*\}(\[[a-z]*\])?\{" + w
IT = '#let stm(w, body, slant: "italic") = { par(first-line-indent: 0pt)[#strong[#w.] #text(style: slant, body)]; parbreak() }\n'
case("b-look-0", IT + f'= Dough\n#stm("Proposition 1")[Dough rises.]\n#stm("Example 1")[Bread is dough.]\n#stm("Remark 1")[Crumbs fall.]\n#stm("Remark 2")[$ c = d $]\n\n{E}', [before("Proposition"), before("Example"), before("Remark")], [], AMS, head=EN)
case("b-look-1", IT + f'= Dough\n#stm("Proposition 1")[Dough rises.]\n#stm("Definition 1", slant: "normal")[A _loaf_ is bread.]\n#stm("Assumption 1", slant: "normal")[Crumbs fall.]\n\n{E}', [before("Proposition"), under("definition", "Definition"), under("definition", "Assumption")], [], AMS, head=EN)
case("b-look-2", IT + f'= Dough\n#stm("Remark 1")[Crumbs fall.]\n#stm("Remark 2", slant: "normal")[Crumbs fall again.]\n#stm("Theorem 1")[Dough rises.]\n\n{E}', [under("remark", "Remark")], [], AMS, head=EN)
case("b-look-3", IT + f'= Pâte\n#stm("Théorème 1")[La pâte lève.]\n#stm("Définition 1")[Un _pain_ est cuit.]\n#stm("Remarque 1", slant: "normal")[Les miettes tombent.]\n\n{F}', [before("Définition"), under("remark", "Remarque")], [], AMS, head=FR)
case("b-look-4", K % "Proof" + '#show figure.where(kind: "note"): it => align(left, block[_#it.supplement #context it.counter.display()._ #it.body])\n#let note = thmkind("note", "Remark")\n' + f'= Dough\n#theorem[Dough rises.]\n#note[Crumbs fall.]\n\n{E}', [before("Theorem"), under("remark", "Remark")], [], AMS, head=EN)
case("b-look-5", IT + f'= Dough\n#stm("Definition 1")[A loaf is bread with\n- a crust, and\n- a crumb.]\n#stm("Theorem 1")[Dough rises.]\n\n{E}', [before("Definition")], [r"emph\{a crust"], AMS, head=EN)

# End signs.
for i, sign in enumerate(["#sym.qed", "#text(fill: gray)[■]", "$ballot$", "#box(rect(width: 6pt, height: 6pt, fill: black))"]):
    case(f"b-sign-{i}", f'= Dough\n*Lemma 1.* _Dough rises._\n\n*Proof.* It is warm. #h(1fr) {sign}\n\n= Omitted\n{E} This ends it. #h(1fr) {sign}\n\n{E}', [r"This ends it\.[^\n]*(\\qed|\\hspace)"] if i == 2 else [r"This ends it\. \\includegraphics"] if i == 3 else [r"This ends it\.\\qed"], [], ("ieee", "lncs", "elsevier"), head=EN)
case("b-sign-word", f'= Dough\n*Lemma 1.* _Dough rises._\n\n*Proof.* It is warm. #h(1fr) $qed$\n\nWe mark it with ■ and with □.\n\n{E}', [r"with \S*\$?\\blacksquare\$? and with \S*\$?\\square\$?\."], [r"with[^\n]*\\qed"], ("ieee", "lncs"), head=EN)

# Two beside each other.
W = "\n\n" + "#lorem(230)\n\n" * 7
I = 'image(bytes("<svg xmlns=\'http://www.w3.org/2000/svg\' width=\'300\' height=\'150\'><circle cx=\'150\' cy=\'75\' r=\'60\'/></svg>"), width: %s)'
SIDE = [r"begin\{figure\*\}", r"\\hfill|\\qquad|\\quad"]
for i, f in enumerate([f"grid(columns: 2, column-gutter: 6mm, {I % '100%'}, {I % '100%'})", f"stack(dir: ltr, spacing: 6mm, {I % '7.5cm'}, {I % '7.5cm'})", f"grid(columns: (1fr, 1fr), gutter: 4mm, [#{I % '100%'} (a) Oven], [#{I % '100%'} (b) Loaf])", f"[#{I % '49%'} #{I % '49%'}]", f"grid(columns: 2, gutter: 4mm, figure({I % '7.5cm'}, caption: [Oven.], numbering: none), figure({I % '7.5cm'}, caption: [Loaf.], numbering: none))"]):
    case(f"b-two-{i}", f"= Dough{W}#figure({f}, caption: [Oven and loaf.]) <two>{W}See @two.", SIDE, [r"\\\\\[1ex\]"], ("ieee", "acm-sigconf", "prl"), head=EN)
case("b-two-col", f"= Dough{W}#figure(grid(columns: 2, {I % '100%'}, {I % '100%'}), caption: [Oven and loaf.]){W}", [r"begin\{figure\}", r"\\hfill|\\qquad|\\quad"], [r"figure\*", r"\\\\\[1ex\]"], ("ieee", "acm-sigconf"), head=TWO)
case("b-two-tiny", f"= Dough\n{E}\n#figure(grid(columns: 2, {I % '100%'}, {I % '100%'}), caption: [Oven and loaf.])\n\n{E}", [r"begin\{figure"], [], ALL, head=EN)

# Tables with two lines in a cell.
case("b-cell-0", f"= Dough\n{E}\n#figure(table(columns: (auto, 1fr, 1fr), table.header([Bread], [Rye], [Oat]), [Rise], [1.2#super[\\*] \\ #text(8pt)[(0.4)]], [0.8 \\ #text(8pt)[(0.3)]]), caption: [Rise.])", [r"\[t[lcr]?\]\{1\.2|1\.2"], [r"makecell\[[lcr]\]\{1"], ALL, head=EN)
case("b-cell-1", f"= Dough\n{E}\n#figure(table(columns: 3, align: center, [], [Rye \\ (kg)], [Oat \\ (kg)], [Rise], [1.2 \\ (0.4)], [0.8 \\ (0.3)]), caption: [Rise.])", [r"makecell\[c\]\{Rye", r"makecell\[tc\]\{1\.2"], [], ALL, head=EN)

# Citations.
for i, (t, want) in enumerate([("Dough rises.#super[@rye]#super[,@oat] So it is.", [r"cite\{rye", "oat"]), ("Rye#super[@rye] and oat#super([@oat@bran]) differ", [r"Rye~\\cite\{rye\} and", r"oat~\\cite\{oat, ?bran\} differ"]), ("“Dough rises.”@rye Then, in Rye (1984),@oat it falls;@bran and", [r"Rye \(1984\)~\\cite\{oat\}, it", r"falls~\\cite\{bran\}; and"]), ("Is it so?@rye Yes!@oat See @bran.", [r"so\?~\\cite\{rye\} Yes!~\\cite\{oat\} See~\\cite\{bran\}\."]), ("It has 12 %@rye water, x-ray@oat, and 3.5@bran.", [r"%~\\cite\{rye\} water", r"ray~\\cite\{oat\}, and", r"3\.5~\\cite\{bran\}\."])]):
    case(f"b-cite-{i}", f"= Dough\n{E} {t}\n\n{E}{B}", want, [r"textsuperscript\{[^}]*cite"], ("ieee", "acm-sigconf", "elsevier", "prl"), head=EN)
case("b-super", f"= Dough\n{E} It weighs 10#super[3] g, and the 2#super[nd] is @rye.\n\n{E}{B}", [r"10(\\textsuperscript|\$\^)\{?3", r"textsuperscript\{nd\}"], [], ("ieee", "acm-sigconf"), head=EN)

# Margins.
case("b-on-0", f"= Dough\n{E} So\n\n$ d &= f + w \\\n  &= 2 $\n\nand it rises.\n\n{E}", [r"\\end\{align(ed)?\*?\}(\n\\end\{equation\*?\})?\nand it rises"], [], ALL, head=EN)
case("b-on-1", f"= Dough\n{E} So\n$ d = f + w $\nand it rises. Next\n\n$ d = 2. $\n\nde Rye wrote it.\n\nHe slept.", [r"\\end\{equation\*?\}\nand it rises", r"\n\nHe slept"], [], ALL, head=EN)
case("b-frame", f"= Dough\n{E}\n\n#box(stroke: 1pt, inset: 6pt, width: 100%)[{E}\n\n{E}]\n\n#block(stroke: (left: 2pt), inset: (left: 6pt))[_Note._ {E}]\n\n{E}", [], [r"begin\{framed\}\n(Bakers|\\emph)"], ALL, head=EN)
case("b-lone-bold", f"= Dough\n{E}\n\n*For the baker*\n+ Rise.\n+ Sleep.\n\n*Never put cold water into the dough when the oven is already hot and full.*\n\n{E}", [r"\n\\noindent \\textbf\{For the baker\}|section\*?\{For the baker\}|\\paragraph\*?\{For the baker"], [r"noindent \\textbf\{Never"], ALL, head=EN)
case("b-hang", f"= Ledger\n{E}\n\n#par(hanging-indent: 1.5em)[*3 May* To Finch, twelve loaves, 4 s. \\ Paid in rye.]\n#par(hanging-indent: 1.5em)[*4 May* To Oat, two loaves. \\ Never paid.]\n\n{E}", [r"hangindent[^\n]*3 May", r"hangindent[^\n]*4 May"], [], ALL, head=EN)
case("b-hang-list", f"= Ledger\n{E}\n\n#[#set par(hanging-indent: 1.5em)\nRye, A.: Crust. Oven 3 (1984).\n\nOat, B.: Crumb. Oven 4 (1990).]\n\n{E}", [r"Rye, A"], [r"hangindent"], ALL, head=EN)
case("b-marks", f"= Dough\n{E}\n\n#[#set enum(numbering: n => text(weight: \"bold\")[Step #n:])\n+ Rise.\n+ Sleep.]\n\n#enum(numbering: \"(a)\")[Mix.][Wait.]\n\n{E}", [r"textbf\{Step"], [r"textbf\{\(\\alph"], ALL, head=EN)
case("b-keys", f"= Oven\n{E} Turn #box(stroke: 0.6pt + gray, inset: 2pt, radius: 3pt)[`HEAT`] to #box(stroke: 1pt, inset: 2pt)[*II*], then wait.\n\n{E}", [r"fbox\{\\texttt\{HEAT\}\}", "II"], [], ALL, head=EN)
case("b-said", f"= Dough\n{F}\n\n#quote(block: true, quotes: true)[La pâte était froide.]\n\n#quote(block: true)[« Elle lève. »]\n\n{F}", [r"(«|``|\\guillemotleft|\\og)[^\n]*La pâte était froide\.", "Elle lève"], [r"(«|\\guillemotleft)\S*\s*(«|\\guillemotleft)"], ("ieee", "elsevier"), head=FR)
case("b-deep", f'#set heading(numbering: "I.A.1.")\n= Dough\n{E}\n\n*Theorem I.1.* _Dough rises._\n\n== Rye\n{E}', [], [], ("prl", "ieee"), head=EN)
case("b-note-pic", f"= Dough{W}#figure(grid(columns: 2, gutter: 6mm, {I % '100%'}, {I % '100%'}), caption: [Oven and loaf#footnote[Both are brown.].]) <two>{W}", [r"(?s)begin\{figure\*\}(?:(?!end\{figure).)*Both are brown\."], [r"footnotetext\{Both"], ("ieee", "acm-sigconf"), head=EN)

if __name__ == "__main__":
    cases.main()
