"""Captions typed by hand beside a long run of text, and pictures in narrow boxes.
`h-` was written before the fixes were tried on it."""
import cases
from cases import case

cases.C.clear()
E = "Cobblers measured feet with a strip of paper, notched it twice, and kept the strips on a nail for years. "
EN = '''#set page(margin: 2.6cm)
#align(center)[#text(16pt)[*Strips on a Nail*] \\ #v(2pt) Rosa Last \\ _Last and Awl Institute, Heel Street_]
'''
ONE, ALL = ("elsevier", "lncs"), ("elsevier", "lncs", "ieee", "acm-sigconf", "prl")
T = "table(columns: 2, [Shoe], [Size], [Boot], [26], [Clog], [25])"
KEEP = r"\{\\nobreakat\{begin\}\\begin\{center\}"
ROOM = r"\\roomfor\{[^}]*\}\nTable"
# Numbers that the class would not print: the captions stay text.
case("cap-0", f"= Feet\n{E}\n\n#align(center)[\nTable 2: Feet of the town\n#{T}\n]\n\n{E}", [r"Table 2: Feet of the town\n\n" + KEEP], [], ALL, head=EN)
case("cap-1", f"= Feet\n{E}\n\n#align(center)[#{T}\nTable 4. Feet of the town]\n\n{E}", [r"\{\\nobreakat\{end\}\\begin\{center\}"], [], ALL, head=EN)
case("h-cap-0", f"= Füße\n{E}\n\n*Tabelle 3:* Füße der Stadt\n\n#{T}\n\n{E}", [KEEP], [], ALL, head=EN)
case("h-cap-1", f"= Feet\n{E}\n\n*Table 2.* Feet of the town\n\n#table(columns: 2, ..range(140).map(i => [foot #i]))\n\n{E}", [r"roomfor|nobreakat"], [], ALL, head=EN)
case("h-cap-2", f"= Feet\n{E} Table 2 is not here.\n\n#{T}\n\n{E}", [], [r"nobreakat|roomfor"], ALL, head=EN)
case("h-cap-3", f"= Feet\n{E}\n\n#show figure: set block(breakable: true)\n#figure(table(columns: 2, ..range(140).map(i => [foot #i])), caption: [Feet])\n\n{E}", [r"roomfor\{[^}]*\}\n\{[^\n]*\n\\begin\{longtable\}"], [], ONE, head=EN)

P = 'image(bytes("<svg xmlns=\'http://www.w3.org/2000/svg\' width=\'300\' height=\'180\'><rect x=\'50\' y=\'20\' width=\'200\' height=\'140\'/></svg>"), width: 100%)'
F = f"#figure({P}, caption: [Two feet.])"
SMALL = [r"width=0\.[34]\d\\linewidth"]
case("box-0", f"= Feet\n{E}\n\n#box(width: 5.6cm)[{F}]\n\n{E}", SMALL, [], ONE, head=EN)
case("box-1", f"= Feet\n{E}\n\n#align(right, box(width: 5cm, inset: 2pt)[{F}])\n\n{E}", SMALL, [], ONE, head=EN)
case("h-box-0", f"= Feet\n{E}\n\n#place(top + right, float: true, box(width: 5.4cm)[{F}])\n\n{E}", SMALL, [], ONE, head=EN)
case("h-box-1", f"= Feet\n{E}\n\n#pad(left: 10cm)[{F}]\n\n{E}", SMALL, [], ONE, head=EN)
case("h-box-2", f"= Feet\n{E}\n\n#grid(columns: (5.4cm, 1fr), column-gutter: 1em, box(width: 5cm)[{F}], [{E}{E}])\n\n{E}", SMALL, [], ONE, head=EN)
case("h-box-3", f"= Feet\n{E}\n\n{F}\n\n#box(width: 100%)[{F}]\n\n{E}", [r"width=\\linewidth(?s:.*)width=\\linewidth"], [r"width=0"], ONE, head=EN)

if __name__ == "__main__":
    cases.main()
