"""Numbers of the steps of an algorithm, grids in the running text, space that
is no space, and marks of notes in a table. What the pages of the exports say
is read back. `h-` was written before the fixes were tried on it.

    python3 nineteenth.py OUT_DIR BIN TYPST [regex]
"""
import os, re, subprocess, sys, unicodedata
import pymupdf

C = {}
ALL = ("elsevier", "lncs", "ieee", "prl", "acm-sigconf")
B = "Bees leave the hive when the lime trees flower, and they come home when the light goes behind the barn at the end of the lane. "
ONE = '#set page(margin: 2.6cm)\n#align(center)[#text(16pt)[*Bees by the Barn*] \\ #v(2pt) Mel Comb \\ _Hive Institute, Clover Road_]\n'


def case(name, body, test, head=""):
    C[name] = (f"{head}{ONE}\n= Gate\n{B}\n\n{body}\n\n{B}\n", test)


def lines(pdf, columns=1):
    # What stands on one base line, one column after the other.
    out = []
    with pymupdf.open(pdf) as doc:
        for page in doc:
            half = page.rect.width / 2
            rows = []
            for block in page.get_text("dict")["blocks"]:
                for line in block.get("lines", []):
                    for span in line["spans"]:
                        x, y = span["origin"]
                        side = columns == 2 and x > half - 4
                        row = next((r for r in rows if r[0] == side and abs(r[1] - y) < 4.6), None)
                        if row is None:
                            row = [side, y, []]
                            rows.append(row)
                        row[2].append((x, span["bbox"][2], span["text"]))
            rows.sort(key=lambda r: (r[0], r[1]))
            for _, _, spans in rows:
                text, end = "", None
                for x, x1, t in sorted(spans, key=lambda s: s[0]):
                    text += (" " if end is not None and x - end > 1 else "") + t
                    end = x1
                text = re.sub("[\u200b\u2060\u00ad]", "", unicodedata.normalize("NFKC", text))
                out.append(re.sub(r"\s+", " ", text).strip())
    return out


# ---- `steps`: the first word of a step -> the number the original prints
def steps(name, body, want, fig=True, head=""):
    def test(text, tex):
        bad = []
        for word, number in want.items():
            line = next((l for l in text if word in l), None)
            if line is None:
                bad.append(f"{word} is gone")
                continue
            before = re.sub(r"[\s:.•·∙\-–|()]+", "", line.split(word)[0])
            if before != number:
                bad.append(f"{word} has {before!r}, not {number!r}")
        return bad
    if fig:
        body = f'#figure(kind: "algorithm", supplement: [Algorithm], caption: [One day.], block(width: 100%, align(left)[\n{body}\n]))'
    case(name, body, test, head)


steps("steps-points", "Given the state $x$:\n+ Alder drawn from $N(0, 1)$.\n+ Birch drawn with\n  - Cedar $= a + b$,\n  - Damson $= c$.\n+ Elder drawn.\n+ Fir drawn.",
      dict(Alder="1", Birch="2", Cedar="", Damson="", Elder="3", Fir="4"))
steps("steps-letters", '#set enum(numbering: "1.a.")\n+ Alder read.\n+ Birch solved.\n  + Cedar if none.\n  + Damson if three.\n+ Elder sent.',
      dict(Alder="1", Birch="2", Cedar="a", Damson="b", Elder="3"))
steps("h-steps-again", "+ Alder read.\n+ Birch solved.\n  + Cedar if none.\n  + Damson if three.\n+ Elder sent.",
      dict(Alder="1", Birch="2", Cedar="1", Damson="2", Elder="3"))
steps("h-steps-full", '#set enum(numbering: "1.1.", full: true)\n+ Alder read.\n+ Birch solved.\n  + Cedar if none.\n  + Damson if three.\n+ Elder sent.',
      dict(Alder="1", Birch="2", Cedar="21", Damson="22", Elder="3"))
steps("h-steps-par", "+ Alder read.\n\n  Birch follows from it.\n+ Cedar if none. \\\n  Damson if three.\n+ Elder sent.",
      dict(Alder="1", Birch="", Cedar="2", Damson="", Elder="3"))
steps("h-steps-formula", "+ Alder read.\n+ Birch solved by $ a = b + c $\n+ Elder sent.\n+ Fir drawn.", dict(Alder="1", Birch="2", Elder="3", Fir="4"))
steps("h-steps-start", "#set enum(start: 5)\n+ Alder read.\n+ Birch solved.\n+ Elder sent.", dict(Alder="5", Birch="6", Elder="7"))
steps("h-steps-roman", '#set enum(numbering: "(i)")\n+ Alder read.\n+ Birch solved.\n+ Elder sent.', dict(Alder="i", Birch="ii", Elder="iii"))
steps("h-steps-named", '#set enum(numbering: n => [*S#n*])\n+ Alder read.\n+ Birch solved.\n+ Elder sent.', dict(Alder="S1", Birch="S2", Elder="S3"))
steps("h-steps-bullets", "- Alder read.\n- Birch solved.\n  + Cedar if none.\n  + Damson if three.\n- Elder sent.",
      dict(Alder="", Birch="", Cedar="1", Damson="2", Elder=""))
steps("h-steps-deep", '#set enum(numbering: "1.a.i.")\n+ Alder read.\n  + Birch solved.\n    + Cedar if none.\n    + Damson if three.\n  + Elder sent.\n+ Fir drawn.',
      dict(Alder="1", Birch="a", Cedar="i", Damson="ii", Elder="b", Fir="2"))
steps("h-steps-loop", "+ Alder read.\n+ *for* each hive *do*\n  - Birch solved.\n  - Cedar if none.\n+ *end for*\n+ Elder sent.",
      dict(Alder="1", each="2for", Birch="", Cedar="", Elder="4"))
steps("h-steps-input", "+ *Input:* Alder in a hive.\n+ *Output:* Birch in a barn.\n+ Cedar if none.\n+ Damson if three.",
      dict(Alder="1Input", Birch="2Output", Cedar="3", Damson="4"))
steps("h-steps-zero", '#grid(columns: 2, column-gutter: 8pt, row-gutter: 6pt, [0], [Alder read.], [1], [Birch solved.], [2], [Cedar if none.], [3], [Damson if three.])',
      dict(Alder="0", Birch="1", Cedar="2", Damson="3"))
steps("h-steps-gaps", '#grid(columns: 2, column-gutter: 8pt, row-gutter: 6pt, [1:], [Alder read.], [], [Birch explains it.], [2:], [Cedar if none.], [3:], [Damson if three.])',
      dict(Alder="1", Birch="", Cedar="2", Damson="3"))
steps("h-steps-on", '#grid(columns: 2, column-gutter: 8pt, row-gutter: 6pt, [7:], [Alder read.], [8:], [Birch solved.], [9:], [Cedar if none.], [10:], [Damson if three.])',
      dict(Alder="7", Birch="8", Cedar="9", Damson="10"))
steps("h-steps-typed", "1: Alder read. \\\n2: Birch solved with \\\n#h(1em) Cedar if none. \\\n3: Damson if three. \\\n4: Elder sent.",
      dict(Alder="1", Birch="2", Cedar="", Damson="3", Elder="4"))
steps("h-steps-lovelace", "#pseudocode-list[\n+ Alder read.\n+ Birch solved.\n  - Cedar if none.\n  + Damson if three.\n+ Elder sent.\n]",
      dict(Alder="1", Birch="2", Cedar="", Damson="3", Elder="4"), head='#import "@preview/lovelace:0.3.0": *\n')
steps("h-steps-text", '#block(stroke: 0.5pt, inset: 6pt, width: 100%)[\n*Algorithm 1.* A day in the hive\n+ Alder read.\n+ Birch solved.\n  - Cedar if none.\n  - Damson if three.\n+ Elder sent.\n]\nStep 3 is the last one.',
      dict(Alder="1", Birch="2", Cedar="", Damson="", Elder="3"), False)
steps("h-steps-remark", "+ Alder read.\n+ $triangle.r$ now the barn\n+ Birch solved.\n+ Elder sent.", dict(Alder="1", Birch="3", Elder="4"))


# ---- `grid`: what stands side by side stays on one line; long text stays whole
def grid(name, body, want, head=""):
    def test(text, tex):
        bad = [f"{w!r} on no line" for w in want if not any(re.search(w, l) for l in text)]
        return bad
    case(name, body, test, head)


TERMS = '..(($b$, [semispan, m]), ($c$, [mean chord, m]), ($M, C$, [mass and damping]), ($k$, [reduced frequency])).map(((s, d)) => (s, [=], d)).flatten()'
grid("grid-terms", f"#grid(columns: (auto, auto, 1fr), column-gutter: .8em, row-gutter: .55em, {TERMS})", [r"b = semispan", r"c = mean chord", r"M, ?C = mass", r"k = reduced"])
grid("grid-argument", "+ It is raining on the hive.\n+ If it is raining, the bees stay in.\n#line(length: 60%)\n#grid(columns: (1cm, 1fr), [$therefore$], [The bees stay in today.])\n\nThe reasoning is quick.", [r"∴ The bees stay in"])
grid("h-grid-two", "#grid(columns: (3cm, 1fr), row-gutter: 6pt, [*Hive*], [a home for bees], [*Barn*], [a home for cows], [*Lane*], [a way home])", ["Hive:? a home for bees", "Barn:? a home for cows", "Lane:? a way home"])
grid("h-grid-units", "Symbols:\n#grid(columns: 4, column-gutter: 1em, row-gutter: 5pt, $rho$, [=], [density of air], [kg/m], $nu$, [=], [viscosity], [m/s], $c$, [=], [chord], [m])", ["= density of air kg/m", "= viscosity m/s", "= chord m$"])
grid("h-grid-once", "The bees say:\n#grid(columns: (auto, 1fr), column-gutter: 1em, [(H)], [Every hive has one queen.])\nThis holds in every barn.", [r"\(H\) Every hive has"])
grid("h-grid-colon", "#grid(columns: (auto, auto, 1fr), column-gutter: 6pt, row-gutter: 6pt, [Keeper], [:], [Mel Comb], [Barn], [:], [red, at the lane], [Hives], [:], [twelve])", ["Keeper : Mel Comb", "Barn : red, at", "Hives : twelve"])
grid("h-grid-sides", "#grid(columns: (1fr, 1fr, 1fr), row-gutter: 6pt, [clover], [heather], [lime], [willow], [thyme], [sage])", ["clover heather lime", "willow thyme sage"])
grid("h-grid-formulas", "#grid(columns: (auto, auto), column-gutter: 2em, row-gutter: 8pt, [Rent], [$r = a + b$], [Yield], [$y = c d$])", ["Rent:? r = a \\+ b", "Yield:? y = cd"])
grid("h-grid-pages", f"#grid(columns: (1fr, 1fr), gutter: 1cm, [{B * 2}Alder ends here.], [Birch starts here. {B * 2}])", ["Alder", "Birch starts"])
grid("h-grid-arrow", "#align(center, grid(columns: 3, column-gutter: 1em, [barley], $arrow.r$, [honey]))", ["barley → honey"])


NOMEN = "#let nomenclature(..terms) = { heading(numbering: none)[Nomenclature]; grid(columns: (auto, auto, 1fr), column-gutter: .8em, row-gutter: .55em, ..terms.pos().map(((s, d)) => (s, [=], d)).flatten()) }\n"
C["grid-first"] = (NOMEN + ONE + f"#pad(x: 1cm)[*{B}*]\n#nomenclature(($b$, [semispan, m]), ($c$, [mean chord, m]), ($M, C$, [mass and damping]), ($k$, [reduced frequency]))\n= Gate\n{B}\n", C["grid-terms"][1])
C["h-grid-first-two"] = (ONE + f"*Abstract.* {B}\n\n#heading(numbering: none)[List of words]\n#grid(columns: 2, gutter: 8pt, [HIVE], [home of the bees], [BARN], [home of the cows], [LANE], [way to the barn])\n= Gate\n{B}\n", C["h-grid-two"][1])
grid("h-grid-first-two", "", ["HIVE:? home of", "BARN:? home of", "LANE:? way to"])
C["h-grid-first-two"] = (ONE + f"*Abstract.* {B}\n\n#heading(numbering: none)[List of words]\n#grid(columns: 2, gutter: 8pt, [HIVE], [home of the bees], [BARN], [home of the cows], [LANE], [way to the barn])\n= Gate\n{B}\n", C["h-grid-first-two"][1])
grid("h-grid-name", "The rule of the barn:\n#grid(columns: (2cm, 1fr), [*Rule*], [Nobody leaves the hive at night.])\nIt is old.", ["Rule:? Nobody leaves"])
grid("h-grid-three", "The way home:\n#grid(columns: (1fr, auto, 1fr), align: center, [the hive], [and then], [the barn])\nIt is short.", ["the hive and then the barn"])
grid("h-grid-long", f"#grid(columns: (1.5cm, 1fr), row-gutter: 8pt, [Step A], [{B}], [Step B], [{B}])", ["Step A:? Bees", "Step B:? Bees"])
grid("h-grid-proof", "#grid(columns: (auto, 1fr, auto), column-gutter: 1em, row-gutter: 6pt, [1.], [All hives are red.], [premise], [2.], [This is a hive.], [premise], [3.], [This is red.], [1, 2])", ["1\\. All hives are red\\. premise", "3\\. This is red\\. 1, 2"])
grid("h-grid-line", "All bees are small. \\\nMaja is a bee.\n#line(length: 5cm, stroke: .5pt)\n#grid(columns: (auto, 1fr), gutter: 6pt, [∴], [Maja is small.])", ["∴ Maja is small"])


# ---- `space`: a gap that is none
def space(name, body, want, no=(), head=""):
    def test(text, tex):
        whole = " ".join(text)
        return [f"{w!r} is missing" for w in want if not re.search(w, whole)] + [f"{w!r} is there" for w in no if re.search(w, whole)]
    case(name, body, test, head)


space("space-initial", "#text(size: 20pt)[T]#h(-0.15em)he keeper of the hive went home. " + B, ["The keeper"], ["T he"])
space("h-space-kern", "The mark of the barn is H#h(-1pt)I#h(-1pt)V#h(-1pt)E and it is red.", ["is HIVE and"])
space("h-space-thin", "We used 12#h(0.1em)mg and 14#h(1.5pt)cm in the B#h(0.02em)A#h(0.02em)R#h(0.02em)N of old.", ["12 ?mg", "BARN of"])
space("h-space-weak", "The bees#h(0pt, weak: true)wax is yellow, and the honey #h(-2pt)comb is not.", ["beeswax is", "honey comb"])
space("h-space-styled", "#text(20pt, weight: \"bold\")[I]#h(-2pt)#smallcaps[n the] barn there are bees. " + B, [r"I[nN] ?(the|THE) barn"], ["I n the", "I N THE"])
space("h-space-wide", "The keeper#h(1cm)the barn, and the hive#h(1em)the lane.", ["keeper the barn", "hive the lane"])
space("h-space-joined", "The word bee#h(-0.2em)#text(fill: red)[hive]#h(-0.1em)s has nine letters.", ["beehives has"])
space("h-space-maths", "The sum $a#h(-0.1em)b + c$ and $x#h(1em)y$ of the hive#h(-0.05em). It is all.", ["hive\\. It"])
space("h-space-overlay", "It is not =#h(-0.6em)\\/ to the barn, they say#h(-0.1em), and so on.", ["say, and so"])
space("h-space-linebreak", "The barn is red#h(-3pt)\n and the lane is long.", ["red and the"])

space("h-space-box", "The bar#box(width: 0pt)ley is ripe, the bar#box[]n is red, the l#box(width: -1pt)ane is long.", ["barley is ripe", "barn is red", "lane is long"])
space("h-space-move", "The word bee#h(-0.1em)#box(baseline: 2pt)[hive] and H#h(-.36em)#text(size: 7pt, baseline: -2pt)[A]#h(-.15em)T are one.", ["beehive and", "HAT are"])
space("h-space-signs", "The bar#sym.space.hair\\u{200B}ley and the bee\\u{2060}hive and the la\\u{00AD}ne of 3#sym.space.thin#sym.times#sym.space.thin\\u{200A}4.", ["bar ?ley and", "beehive and", "lane of"])
C["h-space-title"] = (ONE.replace("*Bees by the Barn*", "*B#h(-0.05em)ees by the Barn*") + f"\n= The G#h(-1pt)ate\n{B}\n", C["h-space-box"][1])
space("h-space-title", "", ["(?i)Bees by the Barn", "(?i)the gate"], ["(?i)b ees", "(?i)g ate"])
C["h-space-title"] = (ONE.replace("*Bees by the Barn*", "*B#h(-0.05em)ees by the Barn*") + f"\n= The G#h(-1pt)ate\n{B}\n", C["h-space-title"][1])
space("h-space-cell", "#figure(table(columns: 2, [H#h(-1pt)ive], [Bees], [No#h(-0.1em)rth], [1#h(0.05em)40], [South], [120]), caption: [Bees in the b#h(-.1em)arn.])", ["Hive", "North", "1 ?40"], ["(?i)b arn"])


# ---- `note`: the mark in the table is the mark of the note
def note(name, body, pairs, head=""):
    # pairs: words before the mark, words after the mark at the note
    def test(text, tex):
        raw = "\n".join(text)
        bad = []
        for before, after in pairs:
            m = re.search(re.escape(before) + r"\s*(?:\[?)([\w*†‡§¶]{1,2})\b", raw, re.I) or re.search(re.escape(before) + r"\s*([*†‡§¶]+)", raw, re.I)
            n = re.search(r"([\w*†‡§¶]{1,2})\s*\]?\)?\s*" + re.escape(after), raw)
            if not m or not n or m[1] != n[1]:
                bad.append(f"mark {m and m[1]!r}, note {n and n[1]!r}")
        return bad
    case(name, body, test, head)


T = "table(columns: 2, [Hive], [Bees], [North], [{}], [South], [120])"
note("note-caption", f"#figure({T.format('140')}, caption: [Bees in the barn.#footnote[Counted by hand.]])", [("in the barn.", "Counted by hand")])
note("h-note-caption-two", f"#figure({T.format('140')}, caption: [Bees in the barn#footnote[Counted by hand.] and lane.#footnote[Seen from afar.]])", [("in the barn", "Counted by hand"), ("and lane.", "Seen from afar")])
note("h-note-after", f"The lane is long.#footnote[As we know.]\n\n#figure({T.format('140')}, caption: [Bees in the barn.#footnote[Counted by hand.]])\n\nIt ends here.#footnote[Not quite.]", [("lane is long.", "As we know"), ("in the barn.", "Counted by hand"), ("ends here.", "Not quite")])
note("h-note-cell", f"#figure({T.format('140#footnote[Counted by hand.]')}, caption: [Bees in the barn.])", [("140", "Counted by hand")])
note("h-note-both", f"#figure({T.format('140#footnote[Counted by hand.]')}, caption: [Bees in the barn.#footnote[Seen from afar.]])", [("140", "Counted by hand"), ("in the barn.", "Seen from afar")])
note("h-note-picture", "#figure(rect(width: 4cm, height: 2cm), caption: [Bees in the barn.#footnote[Counted by hand.]])", [("in the barn.", "Counted by hand")])
note("h-note-wide", f"#figure({T.format('140')}, placement: top, scope: \"parent\", caption: [Bees in the barn.#footnote[Counted by hand.]])", [("in the barn.", "Counted by hand")], "#set page(columns: 2)\n")
note("h-note-algorithm", '#figure(kind: "algorithm", supplement: [Algorithm], caption: [Bees in the barn.#footnote[Counted by hand.]])[\n+ Alder read.\n+ Birch solved.\n+ Elder sent.]', [("in the barn.", "Counted by hand")])
note("h-note-twice", f"#figure({T.format('140')}, caption: [Bees in the barn.#footnote[Counted by hand.]])\n\n#figure({T.format('150')}, caption: [Cows in the shed.#footnote[Seen from afar.]])", [("in the barn.", "Counted by hand"), ("in the shed.", "Seen from afar")])


# ---- a second round, written after the first was solved
steps("h-more-resumed", "*Phase one*\n+ Alder read.\n+ Birch solved.\n*Phase two*\n#set enum(start: 3)\n+ Cedar if none.\n+ Damson if three.", dict(Alder="1", Birch="2", Cedar="3", Damson="4"))
steps("h-more-again", "*Phase one*\n+ Alder read.\n+ Birch solved.\n\n*Phase two*\n+ Cedar if none.\n+ Damson if three.", dict(Alder="1", Birch="2", Cedar="1", Damson="2"))
steps("h-more-item", "#enum(enum.item(2)[Alder read.], enum.item(4)[Birch solved.], enum.item(7)[Cedar if none.])", dict(Alder="2", Birch="4", Cedar="7"))
steps("h-more-prime", '#enum(numbering: n => if n == 3 [2#sym.prime.] else [#n.], [Alder read.], [Birch solved.], [Cedar if none.])', dict(Alder="1", Birch="2", Cedar="2′"))
steps("h-more-step", "*Step 1.* Alder read. \\\n*Step 2.* Birch solved. \\\n*Step 3.* Cedar if none.", dict(Alder="Step1", Birch="Step2", Cedar="Step3"))
steps("h-more-loose", "+ Alder read.\n\n+ Birch solved.\n  + Cedar if none.\n\n  + Damson if three.\n\n+ Elder sent.", dict(Alder="1", Birch="2", Cedar="1", Damson="2", Elder="3"))
steps("h-more-if", '#set enum(numbering: "1.a.")\n+ Alder read.\n+ *if* Birch solved *then*\n  + Cedar if none.\n  + Damson if three.\n+ *else*\n  + Elder sent.\n+ Fir drawn.', dict(Alder="1", Birch="2if", Cedar="a", Damson="b", Elder="a", Fir="4"))
steps("h-more-blank", "1: Alder read. \\\n2: \\\n3: Birch solved. \\\n4: Cedar if none.", dict(Alder="1", Birch="3", Cedar="4"))
steps("h-more-code", '#set raw(theme: none)\n#show raw.line: l => box(width: 100%)[#text(gray)[#l.number]#h(1em)#l.body]\n```\nAlder = read()\nBirch = solve()\nCedar = none()\n```', dict(Alder="1", Birch="2", Cedar="3"))
steps("h-more-spanish", '#block(stroke: 0.5pt, inset: 6pt, width: 100%)[\n*Algoritmo 1.* Un día\n#set enum(numbering: "1.a)")\n+ Alder read.\n+ Birch solved.\n  + Cedar if none.\n  + Damson if three.\n+ Elder sent.\n]\nEl paso 3 es el último.', dict(Alder="1", Birch="2", Cedar="a", Damson="b", Elder="3"), False)
grid("h-more-stack", "The way:\n#stack(dir: ltr, spacing: 1em, [the hive], $->$, [the barn])\nIt is short.", ["the hive → the barn"])
grid("h-more-item", "- The rule is\n  #grid(columns: (auto, 1fr), column-gutter: 1em, [(R)], [no bee leaves at night])\n- and it is old.", [r"\(R\) no bee leaves"])
grid("h-more-dash", "#grid(columns: (auto, auto, 1fr), column-gutter: 6pt, row-gutter: 6pt, [CPU], [–], [the central processing unit of the machine in the barn], [RAM], [–], [the memory], [SSD], [–], [the disk that never turns but keeps all we know of bees])", ["CPU – the central", "RAM – the memory", "SSD – the disk"])
grid("h-more-reading", "#grid(columns: (auto, 1fr), gutter: 8pt, [*Q.*], [Do bees sleep?], [*A.*], [They do, at night, and long.])", [r"Q\. Do bees", r"A\. They do"])
grid("h-more-map", "The map is\n#align(center, grid(columns: 4, column-gutter: 1em, $f$, [:], $A -> B$, [for all hives]))\nand no other.", ["f : A → ?B for all hives"])
grid("h-more-box", "#block(stroke: 1pt, inset: 6pt)[#grid(columns: (auto, 1fr), gutter: 1em, [*Note*], [Bees see blue best.])]", ["Note:? Bees see"])
grid("h-more-cite", "#grid(columns: (auto, 1fr), gutter: 1em, [*Claim*], [Bees see blue best.#footnote[Counted by hand.]])", ["Claim:? Bees see blue best"])
space("h-more-tracking", "The #text(tracking: 0.2em)[barn] is red, the #text(tracking: -0.05em)[hive] too, and a#h(0pt)way.", ["b ?a ?r ?n is red", "hive too", "away"])
space("h-more-note", "Bees fly#h(-0.1em)#footnote[At day.]#h(0.1em), and rest#h(-1pt)#super[x].", ["fly ?1 ?, and", "rest ?x"])
space("h-more-percent", "The left#h(10%)the right, the up#h(-5%)per.", ["left the right"])
space("h-more-caption", "#figure(rect(width: 3cm, height: 1cm), caption: [T#h(-0.15em)he hive and 5#h(0.15em)kg of w#h(-0.02em)ax.])", ["(?i)The hive and 5 ?kg of wax"])
space("h-more-list", "- T#h(-0.1em)he hive\n- T#h(-0.1em)he barn\n+ A#h(-0.05em)V#h(-0.05em)A", ["The hive", "The barn", "AVA"])
note("h-more-star", f"#set footnote(numbering: \"*\")\n#figure({T.format('140')}, caption: [Bees in the barn.#footnote[Counted by hand.]])", [("in the barn.", "Counted by hand")])
note("h-more-letter", f"#figure({T.format('140#footnote(numbering: \"a\")[Counted by hand.]')}, caption: [Bees in the barn.])\n\nThe lane is long.#footnote[As we know.]", [("140", "Counted by hand"), ("lane is long.", "As we know")])
note("h-more-two-cells", f"#figure(table(columns: 2, [Hive], [Bees], [North], [140#footnote[Counted by hand.]], [South], [120#footnote[Seen from afar.]]), caption: [Bees in the barn.])", [("140", "Counted by hand"), ("120", "Seen from afar")])


def main():
    out, binary, typst = sys.argv[1:4]
    only = sys.argv[4] if len(sys.argv) > 4 else ""
    score = {}
    for name, (source, test) in C.items():
        if not re.search(only, name):
            continue
        p = f"{out}/p/{name}"
        os.makedirs(p, exist_ok=True)
        open(f"{p}/paper.typ", "w").write(source)
        made = subprocess.run([typst, "compile", f"{p}/paper.typ"], capture_output=True, text=True)
        if made.returncode:
            print("BAD CASE", name, made.stderr[:300])
            continue
        own = test(lines(f"{p}/paper.pdf", 2 if "(columns: 2)" in source else 1), "")
        if own:
            print("BAD TEST", name, own)
        for j in ALL:
            o = f"{out}/o/{name}-{j}"
            run = subprocess.run([binary, "export", f"{p}/paper.typ", "-j", j, "-o", o, "--force"], capture_output=True, text=True)
            if run.returncode:
                bad = [run.stderr[-300:]]
            else:
                for _ in range(2):
                    subprocess.run(["pdflatex", "-interaction=nonstopmode", "paper.tex"], cwd=o, capture_output=True)
                try:
                    log = open(o + "/paper.log", errors="replace").read()
                    n = 1 if j in ("elsevier", "lncs") else 2
                    text = lines(o + "/paper.pdf", n)
                    if "note" in name or "title" in name:
                        text += lines(o + "/paper.pdf")
                    bad = re.findall(r"^! .*", log, re.M)[:2] or test(text, open(o + "/paper.tex").read())
                except Exception as e:
                    bad = [repr(e)]
            if bad:
                print(name, j, bad)
            part = score.setdefault((name.startswith("h-"), name.replace("h-", "").split("-")[0]), [0, 0])
            part[0] += not bad
            part[1] += 1
    for (held, kind), (good, total) in sorted(score.items()):
        print("held out" if held else "own", kind, good, "of", total)
    for held in (False, True):
        some = [v for k, v in score.items() if k[0] == held]
        print("held out:" if held else "own:", sum(v[0] for v in some), "of", sum(v[1] for v in some))


if __name__ == "__main__":
    main()
