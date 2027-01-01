"""A small third set for the causes of the eleventh one, written after the twelfth passed."""
import cases
from cases import case

cases.C.clear()
E = "Cobblers measured feet with a strip of paper, notched it twice, and kept the strips on a nail for years. "


def top(title, name, more=""):
    return f'''#set page(margin: 2.6cm{more})
#set heading(numbering: "1.1")
#align(center)[#text(16pt)[*{title}*] \\ #v(2pt) {name} \\ _Last and Awl Institute, Heel Street_]
'''


EN, TWO = top("Strips on a Nail", "Rosa Last"), top("Strips on a Nail", "Rosa Last", ", columns: 2")
ALL = ("ieee", "acm-sigconf", "prl", "elsevier", "lncs")
AMS = ("ieee", "prl", "elsevier")
B = '\n\n#bibliography(bytes("@book{toe, author={Ann Toe}, title={Feet}, year={1984}}\\n@book{sole, author={Bo Sole}, title={Shoes}, year={1990}}"))'
L = "\n\n" + "#lorem(240)\n\n" * 6


def inside(kind, words):
    return rf"(?s)begin\{{{kind}\}}(?:(?!end\{{{kind}\}}).)*{words}"
def before(w):
    return r"(?s)^((?!theoremstyle).)*\\newtheorem\{[a-z]*\}(\[[a-z]*\])?\{" + w
def under(style, w):
    return r"(?s)theoremstyle\{(acm)?" + style + r"\}(?:(?!theoremstyle).)*\\newtheorem\{[a-z]*\}(\[[a-z]*\])?\{" + w


PF = '#let pf(of: none, body) = block[_Proof#if of != none [ of #of]._ #body #h(1fr) $square$]\n'
case("c-pf-0", PF + f"= Feet\n*Claim 1.* _Feet differ._\n\n#pf(of: [Claim 1])[Measure them.]\n\n#pf[Look.]\n\n{E}", [r"[\[{]Proof of Claim~?[^\n]*[\]}]", r"begin\{proof\}\n?Look"], [r"Proof Proof"], ALL, head=EN)
case("c-pf-1", '#show figure.where(kind: "proof"): it => align(left)[#smallcaps(it.supplement) #if it.caption != none [#it.caption.body]: #it.body #h(1fr) ∎]\n' + f'= Feet\n#figure(kind: "proof", supplement: "Proof", numbering: none, caption: [of the lower bound])[Measure them.]\n\n{E}', [r"[\[{]Proof of the lower bound[\]}]"], [], ("ieee", "lncs", "acm-sigconf"), head=EN)

case("c-in-0", f"= Feet\n{E}\n\n*Definition 1.* Let $s$ be a strip and\n$ s = t. $\nThen $t$ is a _toe_.\n\n{E} A nail is none.", [inside("definition", r"Then \$t\$ is")], [inside("definition", "A nail is none")], ALL, head=EN)
case("c-in-1", f"= Feet\n#let ex(n, b) = [*Example #n.* #b #h(1fr) $triangle.filled$]\n#ex(1)[The strip\n$ s = 26 $\nfits the foot.]\n\n{E} A nail is none.", [inside("example", "fits the foot")], [inside("example", "A nail is none")], ("ieee", "lncs", "prl"), head=EN)
case("c-in-2", f"= Feet\n{E}\n\n*Theorem 1.* _Every strip_ $s$ _has_\n- _a notch, and_\n- _a nail._\n\n{E}", [inside("theorem", "a nail")], [inside("theorem", "Cobblers")], ("ieee", "lncs"), head=EN)

Z = '#let z(w, it: true) = (n, b) => block[*#w #n* #h(.5em) #text(style: if it { "italic" } else { "normal" }, b)]\n#let (thm, rem, def) = (z("Theorem"), z("Remark", it: %s), z("Definition", it: %s))\n'
case("c-look-0", Z % ("true", "true") + f"= Feet\n#thm(1)[Feet differ.]\n#rem(1)[Shoes do not.]\n#def(1)[A _last_ is a wooden foot.]\n\n{E}", [before("Remark"), before("Definition")], [], AMS, head=EN)
case("c-look-1", Z % ("false", "true") + f"= Feet\n#thm(1)[Feet differ.]\n#rem(1)[Shoes do not.]\n#def(1)[A _last_ is a wooden foot.]\n\n{E}", [under("remark", "Remark"), before("Definition")], [], AMS, head=EN)

case("c-mark", f"= Feet\n*Lemma 1.* _Feet differ._\n\n_Proof._ Measure. #h(1fr) $square.stroked$\n\n= Proof of the rest\n{E}So the rest holds. #align(right)[$square.stroked$]\n\n= End\n{E}", [r"rest holds\."], [r"blacksquare"], ("ieee", "lncs"), head=EN)

V = 'image(bytes("<svg xmlns=\'http://www.w3.org/2000/svg\' width=\'300\' height=\'180\'><rect x=\'50\' y=\'20\' width=\'200\' height=\'140\'/></svg>"), width: %s)'
for i, f in enumerate([f"grid(columns: (1fr, 1fr), column-gutter: 5mm, row-gutter: 2mm, {V % '100%'}, {V % '100%'}, [(a) left], [(b) right])", f"grid(columns: 2, column-gutter: 1em, align(center, {V % '95%'}), align(center, {V % '95%'}))", f"box[#{V % '48%'} #h(1em) #{V % '48%'}]"]):
    case(f"c-pair-{i}", f"= Feet{L}#figure({f}, caption: [Two feet.]) <f>{L}@f shows it.", [r"begin\{figure\*\}"], [r"\\\\\[1ex\]"], ("ieee", "acm-sigconf", "prl"), head=EN)
case("c-pair-3", f"= Feet{L}#figure(stack(spacing: 4mm, {V % '80%'}, {V % '80%'}), caption: [Two feet.]){L}", [r"begin\{figure\*?\}"], [r"\\hfill"], ("ieee",), head=EN)

case("c-cell", f"= Feet\n{E}\n#figure(table(columns: 4, stroke: none, table.header([Shoe], [Left], [Right], [Both]), table.hline(), [Boot], [26.1#linebreak() (0.2)], [26.4#linebreak() (0.3)], [52.5], [Clog], [25.0#linebreak() (0.2)], [25.2#linebreak() (0.1)], [50.2]), caption: [Feet.])", [r"makecell\[tc\]\{26\.1", r"makecell\[tc\]\{25\.2"], [], ALL, head=EN)

case("c-cite-0", f"= Feet\n{E} Feet swell at noon#super[@toe], shoes shrink.@sole By dusk (see @toe) both hurt, i.e.@sole hurt.\n\n{E}{B}", [r"noon~\\cite\{toe\}, shoes", r"shrink~\\cite\{sole\}\. By", r"\(see~\\cite\{toe\}\) both", r"i\.e\.[^\n]*\\cite\{sole\} hurt"], [], ("ieee", "elsevier", "lncs"), head=EN)
case("c-cite-1", f"= Feet\n{E} Feet swell –@toe or not – and#super[@sole]\n\n{E} It ends.@toe\n\n- One.@toe\n- Two@sole\n{B}", [r"and~\\cite\{sole\}", r"It ends~\\cite\{toe\}\.", r"One~\\cite\{toe\}\.", r"Two~\\cite\{sole\}"], [r"textsuperscript"], ("ieee", "acm-sigconf"), head=EN)

case("c-on", f"= Feet\n#set math.equation(numbering: \"(1)\")\n{E} We measure\n\n$ s_1 = 26 $ <a>\n\nand then, by @a,\n\n$ s_2 = 27 $\n\nThis is all.", [r"end\{equation\*?\}\nand then", r"end\{equation\*?\}\n\nThis is all"], [], ("ieee", "lncs", "prl"), head=EN)
case("c-box", f"= Feet\n{E}\n\n#block(stroke: 0.5pt, inset: 1em, width: 100%)[*Key point:* {E}]\n\n#figure(block(stroke: 0.5pt, inset: 1em)[{E}], caption: [A note.])", [r"\\noindent\s*\\textbf\{Key point"], [r"begin\{framed\}\nCobblers"], ALL, head=EN)
case("c-hang", f"= Strips\n{E}\n\n#pad(left: 1em, par(hanging-indent: 1em)[*Toe, A.* size 26 \\ late payer])\n\n{E}", [r"Toe, A\."], [], ALL, head=EN)
case("c-enum", f"= Strips\n{E}\n\n#set enum(numbering: (..n) => strong(numbering(\"R1.\", ..n)))\n+ Do feet swell?\n+ Do shoes shrink?\n\n{E}", [r"textbf\{R"], [], ALL, head=EN)
case("c-note", f"= Strips{L}#figure(placement: auto, scope: \"parent\", table(columns: 2, [Boot], [26#footnote[Left only.]], [Clog], [25]), caption: [Feet.])\n\n{L}", [r"(?s)begin\{table\*?\}.*Left only\."], [], ("ieee", "acm-sigconf"), head=TWO)

if __name__ == "__main__":
    cases.main()
