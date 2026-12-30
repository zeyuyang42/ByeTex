"""Merged heads with many lines, dashed lines, listings in columns, wide list
marks, end marks behind formulas, numbers and units. `h-` was written before the
fixes were tried on it."""
import cases
from cases import case

cases.C.clear()
E = "Cobblers measured feet with a strip of paper, notched it twice, and kept the strips on a nail for years. "
L = "\n\n" + "#lorem(240)\n\n" * 6


def top(more="", lang="en"):
    return f'''#set page(margin: 2.6cm{more})
#set text(lang: "{lang}")
#set heading(numbering: "1.1")
#align(center)[#text(16pt)[*Strips on a Nail*] \\ #v(2pt) Rosa Last \\ _Last and Awl Institute, Heel Street_]
'''


EN, TWO = top(), top(", columns: 2")
ALL = ("ieee", "acm-sigconf", "prl", "elsevier", "lncs")
AMS = ("ieee", "acm-sigconf", "prl", "elsevier")
SET = ("ieee", "prl", "lncs")


def fig(table, note="Feet."):
    return f"= Feet\n{E}\n\n#figure({table}, caption: [{note}])\n\n{E}"


# Heads and names of rows with more lines than the rows they cover.
case("rows-0", fig('table(columns: 3, stroke: none, table.hline(), table.cell(rowspan: 2)[Shoe], table.cell(colspan: 2)[Left], [toe], [heel], table.hline(), [Boot], [26], [25], [Clog], [25], [24], table.hline())'), [r"multirow\{2\}"], [r"normalbaselineskip"], ALL, head=EN)
case("rows-1", fig('table(columns: 3, stroke: none, table.hline(), table.cell(rowspan: 2)[Time \\ to \\ lace \\ (s)], table.cell(colspan: 2)[Left], [toe], [heel], table.hline(), [Boot], [26], [25], [Clog], [25], [24], table.hline())'), [r"multirow(\[t\])?\{4\}", r"\\\\\[2\\normalbaselineskip\]\n\\(midrule|hline)"], [], ALL, head=EN)
case("h-rows-0", fig('table(columns: 4, table.header(table.cell(rowspan: 2)[Shoe], table.cell(colspan: 2)[Left], table.cell(rowspan: 2)[Wear#linebreak()per#linebreak()year], [toe], [heel]), [Boot], [26], [25], [3], [Clog], [25], [24], [2])'), [r"multirow(\[t\])?\{3\}", r"\\\\\[1\\normalbaselineskip\]\n\\hline"], [], ALL, head=EN)
case("h-rows-1", fig('table(columns: 2, table.cell(rowspan: 2, align: horizon)[old \\ boots \\ of \\ Rosa], [26], [25], table.cell(rowspan: 2)[clogs], [24], [23])'), [r"multirow\{4\}", r"\[2\\normalbaselineskip\]", r"multirow\[t\]\{2\}\{\*\}\{clogs"], [], ALL, head=EN)
case("h-rows-2", fig('table(columns: 2, [Shoe], [Size], table.cell(rowspan: 2)[old \\ boots], [26 \\ left], [25 \\ right], [clogs], [24])'), [r"multirow\[t\]\{2\}"], [r"normalbaselineskip"], ALL, head=EN)
case("rows-top", fig('table(columns: 2, stroke: none, table.hline(), [Shoe], [Size], table.hline(), table.cell(rowspan: 3)[Boot], [26], [25], [24], table.cell(rowspan: 2, align: horizon)[Clog], [23], [22], table.hline())'), [r"multirow\[t\]\{3\}\{\*\}\{Boot", r"multirow\{2\}\{\*\}\{Clog"], [], ALL, head=EN)
case("h-rows-top", fig('table(columns: 2, align: (left + horizon, right), [Shoe], [Size], table.cell(rowspan: 2)[Boot], [26], [25], table.cell(rowspan: 2, align(top)[Clog]), [23], [22])'), [r"multirow\{2\}\{\*\}\{Boot", r"multirow\[t\]\{2\}\{\*\}\{Clog"], [], ALL, head=EN)

# Dashed lines.
D = '(thickness: 0.5pt, dash: "dashed")'
case("dash-0", fig(f'table(columns: 4, stroke: (x, y) => (top: 0.5pt, bottom: 0.5pt, left: if x == 3 {{ {D} }} else {{ 0.5pt }}, right: 0.5pt), [Foot], [A], [B], [C], [left], [\\*], [], [], [right], [], [\\*], table.cell(fill: luma(220))[\\*])'), [r"\{\|l\|c\|c!\{\\dashbar\}c\||\{\|.\|.\|.!\{\\dashbar\}.\|"], [], ALL, head=EN)
case("dash-1", fig(f'table(columns: 3, stroke: none, table.hline(), [Foot], [A], [B], table.hline(), [left], [1], [2], table.hline(stroke: {D}), [both], [3], [4], table.hline())'), [r"\\dashrule\{3\}", r"\\toprule", r"\\bottomrule"], [r"dashbar"], ALL, head=EN)
case("h-dash-0", fig(f'table(columns: 3, stroke: 0.5pt, table.vline(x: 2, stroke: (dash: "dotted")), [Foot], [A], [B], [left], table.cell(colspan: 2)[none], [right], [1], [2])'), [r"\|.\|.!\{\\dashbar\}.\|", r"multicolumn\{2\}"], [], ALL, head=EN)
case("h-dash-1", fig(f'table(columns: 3, stroke: (x, y) => if y == 2 {{ (top: {D}) }} else {{ (top: .5pt) }}, [Foot], [A], [B], [left], [1], [2], [both], [3], [4])'), [r"\\dashrule\{3\}"], [r"dashbar"], ALL, head=EN)
case("h-dash-2", fig('table(columns: 3, stroke: (dash: "solid", thickness: .5pt), [Foot], [A], [B], [left], [1], [2])'), [r"\\hline"], [r"dashbar|dashrule"], ALL, head=EN)

# Listings in columns.
def code(rows, wide):
    return "\n".join(f"{a:<{wide}}{b}".rstrip() for a, b in rows)


REC = [("SHOE 17", "SHOE 42"), ("020 toe 26 left", "020 toe 26 left and wide"), ("100 heel, low", "245 heel, low, by a Falk of Heel St."), ("245 lace brown", "    with a nail ; ill. by M. Orr"), ("264 sole leather", "260 sole [1987?]"), ("300 sold", "")]
case("code-0", f"= Feet\n{E}\n\n#figure(```text\n{code(REC, 26)}\n```, caption: [Two shoes.])\n\n{E}", [r"begin\{Verbatim\}\[fontsize"], [r"breaklines"], ALL, head=EN)
case("code-1", f"= Feet{L}#figure(```text\n{code(REC, 46)}\n```, caption: [Two shoes.]){L}", [r"begin\{Verbatim\}\[fontsize"], [r"breaklines"], ALL, head=EN)
case("h-code-0", f"= Feet\n{E}\n\n```\n{code([(a, '# ' + b) for a, b in REC[1:]], 24)}\n```\n\n{E}", [r"begin\{Verbatim\}\[fontsize"], [r"breaklines"], ALL, head=EN)
case("h-code-1", f"= Feet\n{E}\n\n```py\ndef lace(shoe, foot, colour, length, nail):\n    return [notch for notch in shoe.strip(foot, colour) if notch.length < length and notch.nail == nail and foot]\n```\n\n{E}", [r"breaklines"], [], ("ieee", "prl"), head=EN)

# Marks of lists that are wider than the class expects.
def enum(pattern):
    return f"= Feet\n{E}\n\n#enum(numbering: \"{pattern}\")[{E}][Shoes shrink.][Laces break.]\n\n{E}"


WIDE = r"IEEEsetlabelwidth|setlength\{\\leftmargini\}|leftmargin=\*"
case("mark-0", enum("Model A."), [WIDE], [], ALL, head=EN)
case("mark-1", enum("(C1)"), [WIDE], [], ("lncs",), head=EN)
case("mark-2", enum("1."), [], [WIDE], ALL, head=EN)
case("h-mark-0", enum("Step 1:"), [WIDE], [], ALL, head=EN)
case("h-mark-1", enum("(a)"), [], [WIDE], ALL, head=EN)
case("h-mark-2", f"= Feet\n{E}\n\n- One\n  #enum(numbering: \"(Toe 1)\")[Feet swell.][Shoes shrink.]\n- Two\n\n{E}", [r"IEEEsetlabelwidth|setlength\{\\leftmarginii\}|leftmargin=\*"], [], ALL, head=EN)

# One end mark for each proof.
PF = "#let pf(b, s) = block[_Proof._ #b#h(1fr)#s]\n"
case("mark-qed-0", PF + f"= Feet\n#pf([Measure the foot, and let $s = t_1$.], [⊣])\n\n{E}\n\n#pf([Measure again.], [⊣])\n\n{E}", [r"renewcommand\{\\qedsymbol\}(?s:.*)renewcommand\{\\qedsymbol\}"], [r"\$\.? *\$\\dashv\$\n\\end"], AMS, head=EN)
case("h-mark-qed-0", PF + f"= Feet\n#pf([Measure the foot $f$ with $s$. Then $f <= s$.], [ ⊣])\n\n{E}\n\n#pf([It holds that $G tack.l H$.], [∎])\n\n{E}", [r"renewcommand\{\\qedsymbol\}\{\$\\dashv\$\}", r"\\dashv H\$\.\n"], [r"leq s\$\. *\$\\dashv"], AMS, head=EN)

# Heads of statements.
T = '#let st(w, s) = b => figure(kind: "st", supplement: w, numbering: "1", placement: none, align(left, block({ text(gray, s); [ ]; strong[#w #context counter(figure.where(kind: "st")).display()]; [. ]; emph(b) })))\n#show figure.where(kind: "st"): it => it.body\n'
case("head-0", T + f'#let claim = st("Claim", sym.triangle.small.r)\n#let lemma = st("Lemma", sym.triangle.filled.small.r)\n= Feet\n#lemma[Feet differ.]\n\n{E}\n\n#claim[Shoes do not.]\n\n{E}', [r"begin\{claim\}\n?Shoes|begin\{claim\}\n?\\(emph|itshape)\S*Shoes"], [r"textbf\{Claim"], AMS, head=EN)
case("h-head-0", T + f'#let fact = st("Fact", sym.diamond.stroked.small)\n#let lemma = st("Lemma", sym.square.filled.tiny)\n= Feet\n#lemma[Feet differ.]\n\n{E}\n\n#fact[Shoes do not.]\n\n{E}', [r"begin\{lemma\}", r"begin\{fact\}"], [r"textbf\{(Fact|Lemma)"], AMS, head=EN)
case("talk-0", f"= Feet\n{E}\n\n*Hypothesis 1* is confirmed. {E}\n\n*Hypothesis 2* finds support, too. {E}\n\n*Hypothesis 3*: with the shoes taken off, the effect is gone. {E}", [r"textbf\{Hypothesis 1\}", r"textbf\{Hypothesis 3"], [r"begin\{hypothesis\}"], ALL, head=EN)
case("talk-1", f"= Feet\n{E}\n\n*Hypothesis 1.* Feet swell. \n\n*Hypothesis 2.* Shoes shrink.\n\n{E}", [r"begin\{hypothesis\}(?s:.*)begin\{hypothesis\}"], [], ALL, head=EN)
case("h-talk-0", f"= Füße\n{E}\n\n*Satz 1*: Füße wachsen. {E}\n\n*Satz 2* gilt auch hier. {E}\n\n_Beweis._ Messen. $square$\n\n*Lemma 3.* _Schuhe schrumpfen._\n\n{E}", [r"textbf\{Satz 1", r"textbf\{Satz 2", r"begin\{lemma\}"], [r"begin\{theorem\}"], ALL, head=top(lang="de"))

# Figures counted by section stay in theirs.
COUNT = '#set figure(numbering: n => context [#counter(heading).get().first().#n])\n#show heading.where(level: 1): it => { counter(figure.where(kind: table)).update(0); it }\n'
F = '#figure(placement: top, scope: "parent", table(columns: 6, ..range(12).map(i => [a rather long cell of leather #i])), caption: [Feet %s.])\n\n'
case("count-0", COUNT + f"= Feet{L}{F % 'one'}{E}\n\n= Shoes\n{E}\n\n{F % 'two'}{E}{L}", [r"section\{Shoes\}(?s:.*)caption\{Feet two"], [], ("ieee", "acm-sigconf"), head=TWO)
case("h-count-0", COUNT + f"= Feet{L}= Shoes\n{E}\n\n== Laces\n{E}\n\n{F % 'one'}{E}{L}= Nails\n{F % 'two'}{E}", [r"section\{Shoes\}(?s:.*)caption\{Feet one(?s:.*)section\{Nails\}(?s:.*)caption\{Feet two"], [], ("ieee", "acm-sigconf"), head=TWO)

# Numbers with their units.
case("unit-0", f"= Feet\n{E} The strip was 12 cm long at 300 °C, 40 000 feet, 3.2 % of all, in 2020 100 of them.", [r"12~cm", r"300~°C|300~\\", r"40~000", r"3\.2~\\%", r"2020 100"], [], ALL, head=EN)
case("h-unit-0", f"= Feet\n{E} Between 5 and 10 km/h, at 1 200 300 Hz; lace 7 is cut (24 h), 8 men saw 9 kilos; pay 3 €.", [r"10~km/h", r"1~200~300~Hz", r"24~h\)", r"7 is", r"8 men", r"9 kilos"], [], ALL, head=EN)

if __name__ == "__main__":
    cases.main()
