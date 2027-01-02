"""Small papers whose form used to get lost: steps, pictures side by side,
notes, statements, quotations, subheadings, examples.

    python3 cases.py OUT_DIR      writes OUT_DIR/p/<name>/paper.typ
    python3 cases.py OUT_DIR BIN  exports them, too, and looks at the result

Each case: source, journals, what the LaTeX must hold, what it must not hold.
"""
import os, re, subprocess, sys

PIC = ('rect(width: 100%, height: 2cm, fill: aqua)', 'circle(radius: 1cm, fill: red)',
       'polygon((0pt, 0pt), (60pt, 0pt), (30pt, 40pt))')
HEAD = '''#set page(width: 595pt, height: 842pt, margin: 70pt)
#set par(justify: true)
#align(center)[#text(17pt)[*On the Counting of Oxen*]

Ada Smith

University of the Hill]

'''
LOREM = 'We count the oxen on the hill, and we do so every morning before the sun is up. '
TWO = ("ieee", "acm-sigconf")
ONE = ("lncs", "elsevier")
ALL = ("ieee", "lncs")
C = {}


def case(name, source, want=(), no=(), journals=ALL, head=HEAD):
    C[name] = (head + source, journals, want, no)


# --- steps in grids and tables made by hand -------------------------------
def steps(rows, setup="columns: (auto, 1fr)", order="{n}, {s}"):
    out, n = [], 0
    for s in rows:
        n += 1
        out.append(order.format(n=f"[{n}]", s=s))
    return f"#grid({setup},\n  " + ",\n  ".join(out) + ")"


ALG = ["[*input* oxen $O$]", "[*for each* $o in O$ *do*]", "[#h(1em) *if* $o$ stands *then*]",
       "[#h(2em) $n <- n + 1$]", "[#h(1em) *end if*]", "[*end for*]", "[*return* $n$]"]
NEST = [r"\\State \\hspace\{\d(\.\d+)?em\}\\textbf\{if\}|\\If", r"\\State \\hspace\{[2-9](\.\d+)?em\}\$n|\\State \$n"]
case("steps-figure", f'= One\n{LOREM}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Counting oxen], '
     + steps(ALG)[1:] + ')', [r"\\begin\{algorithmic\}\[1\]", *NEST], [r"\\Comment\{"])
case("steps-grey", f'= One\n{LOREM}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Counting oxen], '
     + steps(ALG, order="text(fill: gray, 8pt){n}, {s}")[1:] + ')', [r"\\begin\{algorithmic\}\[1\]", *NEST], [r"\\Comment\{"])
case("steps-right", f'= One\n{LOREM}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Counting oxen], '
     + steps(ALG, "columns: (1fr, auto), align: (left, right)", "{s}, {n}")[1:] + ')', [r"\\begin\{algorithmic\}\[1\]", *NEST], [r"\\Comment\{"])
case("steps-pad", f'= One\n{LOREM}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Counting oxen], '
     + steps(["[*input* $O$]", "pad(left: 1em)[*for* $o in O$ *do*]", "pad(left: 2em)[$n <- n + 1$]", "[*return* $n$]"])[1:] + ')',
     [r"\\begin\{algorithmic\}\[1\]", r"hspace\{[23]em\}\$n|\\For"], [r"\\Comment\{"])
case("steps-table", f'= One\n{LOREM}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Counting oxen], table(stroke: none, columns: 2, '
     + ", ".join(f"[{i+1}:], {s}" for i, s in enumerate(ALG)) + '))', [r"\\begin\{algorithmic\}\[1\]", *NEST], [r"\\Comment\{", r"1:"])
case("steps-comment", f'= One\n{LOREM}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Counting oxen], grid(columns: (auto, 1fr, auto), '
     + ", ".join(f"[{i+1}], {s}, [{'#sym.triangle.stroked.r note ' + 'abcdefg'[i] if i % 3 == 0 else ''}]" for i, s in enumerate(ALG)) + '))',
     [r"\\begin\{algorithmic\}\[1\]", r"\\Comment\{note a\}|\\Comment\{.*note a"], [r"\\Comment\{.*\\textbf"])
case("steps-enum", f'= One\n{LOREM}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Counting oxen])[#set align(left)\n+ *input* $O$\n+ *for each* $o in O$ *do*\n  + *if* $o$ stands *then* $n <- n + 1$\n+ *return* $n$]',
     [r"\\begin\{algorithmic\}\[1\]", r"\\textbf\{return\} \$n\$|\\Return"], [r"\\Comment\{"])
case("steps-german", f'#set text(lang: "de")\n= Eins\nWir zählen die Ochsen.\n#figure(kind: "algorithm", supplement: [Algorithmus], caption: [Ochsen zählen], '
     + steps(["[*Eingabe:* $O$]", "[*für* $o in O$ *tue*]", "[#h(1.5em) $n <- n + 1$]", "[*Ausgabe:* $n$]"], order="[#text(7pt){n}]" if False else "{n}, {s}")[1:] + ')',
     [r"\\begin\{algorithmic\}\[1\]", r"hspace\{1\.5em\}\$n"], [r"\\Comment\{"])

# --- pictures side by side --------------------------------------------------
for i, (l, r) in enumerate((("Left", "Right"), ("left panel", "right panel"), ("Links", "Rechts"), ("À gauche", "à droite"), ("Izquierda", "derecha"))):
    case(f"sides-{i}", f'= One\n{LOREM} See @f.\n#figure(grid(columns: 2, gutter: 1em, {PIC[0]}, {PIC[1]}), caption: [Oxen at noon. {l}: morning. {r}: evening.]) <f>',
         [r"\\begin\{figure\*\}"], [r"\\\\\[1ex\]"], ("ieee",))
case("sides-text", f'= One\n{LOREM} The left picture in @f shows the hill, the right one the river.\n#figure(stack(dir: ltr, spacing: 1em, box(width: 45%, {PIC[0]}), box(width: 45%, {PIC[1]})), caption: [Two places.]) <f>',
     [r"\\begin\{figure\*\}"], [r"\\\\\[1ex\]"], ("ieee",))
case("sides-table", f'= One\n{LOREM}\n#figure(table(columns: (1fr, 1fr), stroke: none, {PIC[0]}, {PIC[2]}), caption: [Hill (left) and river (right).]) <f>',
     [r"includegraphics"], [r"\\\\\[1ex\]"], ("lncs", "ieee"))
case("sides-none", f'= One\n{LOREM}\n#figure(stack(dir: ttb, spacing: 1em, {PIC[1]}, {PIC[2]}), caption: [Above the hill, below the river.]) <f>',
     [r"includegraphics|\\\\"], [r"figure\*"], ("ieee",))
case("sides-letter", f'= One\n{LOREM}\n#figure(grid(columns: 2, {PIC[0]}, {PIC[1]}), caption: [Left: hill. Right: river.]) <f>',
     [r"includegraphics"], [r"\\\\\[1ex\]", r"figure\*"], ("prl",))
case("gallery-letters", f'= One\n{LOREM}\n#figure(grid(columns: 2, gutter: 1em, [{"#"}{PIC[1]}\n(a) Hill], [{"#"}{PIC[2]}\n(b) River]), caption: [Two places.]) <f>',
     [r"\\subfloat\[Hill\]|\(a\)", r"\\subfloat\[River\]|\(b\)"], [], ("ieee", "lncs"))
case("gallery-table", f'= One\n{LOREM}\n#figure(table(columns: 3, [], [Hill], [River], [Noon], circle(radius: 8mm), circle(radius: 8mm, fill: red), [Night], circle(radius: 8mm, fill: blue), circle(radius: 8mm, fill: gray)), caption: [Four pictures.])',
     [r"\\begin\{tabular", r"Noon", r"Night"], [r"width=\\linewidth"], ("ieee", "lncs"))
case("wide-in-column", f'#set page(columns: 2)\n= One\n{LOREM}\n#figure(grid(columns: 2, rect(width: 100%, height: 2cm), rect(width: 100%, height: 2cm, fill: red)), caption: [Two boxes.])',
     [r"includegraphics"], [], ("ieee", "elsevier"))

# --- notes ------------------------------------------------------------------
NOTES = f'= One\nFirst.#footnote[Harmsen, _Oxen_, 4.] Second.#footnote[Lind, _Hills_, 7.]\n\n{LOREM} Third.#footnote[{{}}]'
for i, ref in enumerate(("Harmsen (note 1), 12.", "See above, n. 1.", "Supra note 2.", "Vgl. oben Anm. 2.", "Voir note 1.", "Cf. nota 2.")):
    case(f"notes-{i}", NOTES.format(ref), [r"\\footnote\{Harmsen", re.escape(ref.split()[-1])], [], ("elsevier", "lncs"))
case("notes-thanks", '#align(center)[#text(17pt)[*On Oxen*]\n\nAda Smith#footnote[Professor of oxen. I thank my dog.]\n\nUniversity of the Hill]\n\n' + '= One\nFirst.#footnote[Harmsen, _Oxen_, 4.] Second.#footnote[Harmsen, supra note 2, at 7.]',
     [r"\\footnote\{Harmsen, \\emph\{Oxen\}"], [], ("ieee", "acm-sigconf", "elsevier", "lncs"), head='')
case("notes-star", '#align(center)[#text(17pt)[*On Oxen*]\n\n#footnote(numbering: "*")[Thanks to my dog.]Ada Smith\n\nUniversity of the Hill]\n#counter(footnote).update(0)\n\n= One\nFirst.#footnote[Harmsen, _Oxen_, 4.] Second.#footnote[Harmsen, note 1 above, at 7.]',
     [r"\\footnote\{Harmsen, \\emph\{Oxen\}"], [r"\\setcounter\{footnote\}\{1\}"], ("ieee", "elsevier"), head='')
case("notes-restart", f'= One\nA.#footnote[Harmsen, 4.] B.#footnote[See note 1.]\n#counter(footnote).update(0)\n= Two\nC.#footnote[Lind, 3.] D.#footnote[Lind, note 1, 4.]',
     [r"\\setcounter\{footnote\}\{0\}"], [], ("lncs",))
case("note-in-table", f'= One\n{LOREM}\n#figure(table(columns: 2, [Ox], [Weight#super[a]], [Bo], [600], [Ko], [580]), caption: [Weights.])\n#super[a] In kilograms.\n\n{LOREM}#footnote[A real note.]',
     [r"In kilograms", r"footnote\{A real note"], [], ("prl", "ieee"))

# --- statements -------------------------------------------------------------
case("hyp-block", f'= One\n{LOREM}\n#block(inset: (left: 1em))[*Hypothesis 1.* Oxen stand.\n\n*Hypothesis 2.* Cows stand.\n\n*Hypothesis 3.* Dogs do not.]\n\n{LOREM}',
     [r"(?s)Oxen stand\.\s*\\end\{", r"(?s)Cows stand\.\s*\\end\{"], [])
case("hyp-frame", f'= One\n{LOREM}\n#rect(width: 100%)[*H1.* Oxen stand at noon.\n\n*H2.* Cows stand at night.]\n\n{LOREM}',
     [r"H1", r"H2"], [])
case("hyp-spanish", f'#set text(lang: "es")\n= Uno\nContamos bueyes.\n#block[*Hipótesis 1.* Los bueyes están de pie.\n\n*Hipótesis 2.* Las vacas duermen.]\n\nContamos.',
     [r"(?s)de pie\.\s*\\end\{", r"(?s)duermen\.\s*\\end\{"], [])
RESTATE = ('#let thm(n, b, w: "Theorem") = block(width: 100%)[*#w #n.* _#b _]\n= One\n' + LOREM + '\n#thm(1)[Oxen stand.]\n#thm(2)[Cows sleep.]\n#thm(3)[Dogs run.]\n= Two\n' + LOREM + '\n#thm(3)[Dogs run.]\n#emph[Proof.] By looking. #h(1fr) $square$\n')
case("restated", RESTATE, [r"(?s)setcounter\{\w+\}\{2\}\s*\\begin\{theorem\}\s*Dogs|\{theorem\}\{?3"], [r"\\begin\{theorem\*\}"], ("ieee", "lncs", "elsevier", "acm-sigconf"))
for i, qed in enumerate(("$square$", "$square.filled$", "$square.filled.small$", "∎", "#sym.qed", "$script(square.filled)$", "Q.E.D.", "#box(rect(width: 5pt, height: 5pt))", "q.e.d.", "$qed$")):
    case(f"qed-{i}", f'= One\n*Theorem 1.* _Oxen stand._\n\n_Proof._ We look at them, and they stand. #h(1fr) {qed}\n\n{LOREM}',
         [r"\\begin\{proof\}|\\begin\{IEEEproof\}", r"(?s)they stand\.\s*(\\end\{|\\qed|\\hfill)"], [r"square"])

# --- quotations ---------------------------------------------------------------
Q = "The oxen were standing on the hill as they had stood there every morning since the war, and nobody had counted them."
for i, w in enumerate((f"pad(left: 2em, right: 2em)[{Q}]", f"pad(x: 1cm)[{Q}]", f"block(inset: (x: 2em))[{Q}]", f"block(inset: (left: 3em))[#text(9pt)[{Q}]]",
                       f"block(width: 100%, inset: (left: 1.5cm, right: 1.5cm, y: 4pt), text(size: 9pt)[{Q}])", f"quote(block: true)[{Q}]",
                       f"pad(left: 30pt, right: 30pt, par(first-line-indent: 0pt)[{Q}])", f"align(center, block(width: 80%, align(left)[{Q}]))")):
    case(f"quote-{i}", f'= One\n{LOREM} He writes:\n\n#{w}\n\n{LOREM}', [r"\\begin\{(quote|quotation|displayquote)\}"], [])
case("quote-two", f'= One\n{LOREM}\n\n#pad(x: 2em)[{Q}]\n\n#pad(x: 2em)[And they stood there still.]\n\n{LOREM}', [r"(?s)\\begin\{quot.*And they"], [])
case("quote-not", f'= One\n{LOREM}\n\n#block(inset: 4pt, stroke: 0.5pt)[{Q}]\n\n#par(hanging-indent: 1em)[{Q}]\n\n{LOREM}', [], [r"\\begin\{quot"])

# --- headings typed by hand ---------------------------------------------------
P = "\n\n" + LOREM * 3 + "\n\n"
for i, (a, b) in enumerate((("*2.1 Sample*", "*2.2 Method*"), ("_2.1 Sample_", "_2.2 Method_"), ("_2.1. Sample_", "_2.2. Method_"), ("#smallcaps[2.1 Sample]", "#smallcaps[2.2 Method]"),
                            ("#text(12pt)[2.1 Sample]", "#text(12pt)[2.2 Method]"), ("#underline[2.1 Sample]", "#underline[2.2 Method]"), ("#text(style: \"italic\")[2.1 #h(0.5em) Sample]", "#text(style: \"italic\")[2.2 #h(0.5em) Method]"))):
    case(f"typed-{i}", f"*1 Introduction*{P}*2 The study*{P}{a}{P}{b}{P}*3 Results*{P}", [r"\\subsection\*?\{Sample\}", r"\\subsection\*?\{Method\}", r"\\section\*?\{Results\}"], [])
case("typed-not", f"= One\n{LOREM}\n\n_2.1 oxen per hill is what we found._\n\n{LOREM}", [], [r"\\subsection"])

# --- examples -----------------------------------------------------------------
EX = '#show figure.where(kind: "ex"): it => grid(columns: (3em, 1fr), align: left, it.counter.display("(1)"), it.body)\n#let ex(b) = figure(kind: "ex", supplement: none, numbering: "(1)", b)\n= One\n' + LOREM
case("ex-rule", EX + '\n#ex[The ox stands.] <e1>\n\nAs in @e1.\n\n#ex[*The stands ox.] <e2>\n'.replace("*The", "\\*The"), [r"\\item.*The ox stands", r"\\item.*The stands ox"], [r"\\begin\{example\}"])
case("ex-formula", EX + '\n#ex($ f = lambda x. x $) <e1>\n\nAs in @e1.', [r"\\tag\{1\}|\\begin\{equation\}"], [r"\\begin\{example\}"])
case("ex-typed", f"= One\n{LOREM}\n\n(1) #h(1em) The ox stands.\n\n(2) #h(1em) The stands ox.\n\n{LOREM}", [r"The ox stands", r"The stands ox", r"\(1\)|\(\\arabic", ], [])
case("ex-enum", f'= One\n{LOREM}\n#set enum(numbering: "(1)", start: 4)\n+ The ox stands.\n+ The cow sleeps.\n\n{LOREM}', [r"\{enumi\}\{3\}|\(4\)"], [])


def main():
    out = sys.argv[1]
    for name, (source, *_ ) in C.items():
        os.makedirs(f"{out}/p/{name}", exist_ok=True)
        open(f"{out}/p/{name}/paper.typ", "w").write(source + "\n")
    if len(sys.argv) < 3:
        return
    good = total = 0
    for name, (_, journals, want, no) in C.items():
        if len(sys.argv) > 3 and not re.search(sys.argv[3], name):
            continue
        for j in journals:
            total += 1
            o = f"{out}/o/{name}-{j}"
            run = subprocess.run([sys.argv[2], "export", f"{out}/p/{name}/paper.typ", "-j", j, "-o", o, "--force"], capture_output=True, text=True)
            tex = open(o + "/paper.tex").read() if run.returncode == 0 else ""
            body = tex.split("\\begin{document}")[-1]
            bad = [f"lacks {w}" for w in want if not re.search(w, tex)] + [f"has {n}" for n in no if re.search(n, body)]
            if run.returncode or bad:
                print(name, j, bad or run.stderr[-300:])
            good += not (run.returncode or bad)
    print(good, "of", total)


if __name__ == "__main__":
    main()
