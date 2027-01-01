"""Tables as tall as a page, numbers in the margin, lettered cells under
pictures, notes right under a table, references in headings and long
addresses. The exports are compiled: a float that is too large for its page or
an undefined reference counts as a fault. `h-` was written before the fixes
were tried on it."""
import os, re, subprocess, sys
import cases
from cases import C, case

C.clear()
B = "Bees leave the hive when the lime trees flower, and they come home when the light goes behind the barn at the end of the lane. "
HEAD = '''#set page(margin: 2.6cm)
#align(center)[#text(16pt)[*Bees by the Barn*] \\ #v(2pt) Mel Comb \\ _Hive Institute, Clover Road_]
'''
SPREAD = ("elsevier", "lncs", "jacs", "nature", "ieee-review")
ALL = ("elsevier", "lncs", "ieee", "prl", "acm-sigconf")


def tall(name, table, caption="Bees counted at the gate.", before="", after="", journals=SPREAD, n=0):
    last = [rf"\b{n}\b"] if n else []
    case(name, f"{before}\n= Gate\n{B}\n\n#figure({table}, caption: [{caption}])\n{after}\n\n{B * 3}", last, [], journals, head=HEAD)


def rows(n, cols=4, more=""):
    cells = ", ".join(["[Day]", "[Bees]", "[Drones]", "[Rain]"][:cols])
    body = "[#(i + 1)], [#(i * 37)], [#(i * 3)], [no]".split(", ")[:cols]
    return f"table(columns: {cols}, table.header({cells}), {more}..range({n}).map(i => ({', '.join(body)})).flatten())"


for n in (22, 27, 32, 37, 42):
    tall(f"tall-{n}", rows(n), n=n)
tall("tall-caption", rows(25), caption=B * 3, n=25)
tall("tall-words", f"table(columns: (auto, 1fr), [Day], [What we saw], ..range(12).map(i => ([#(i + 1)], [{B}])).flatten())", n=12)
tall("tall-two", rows(34), journals=("ieee", "prl", "acm-sigconf"), n=34)

NUM = "#let rnz = counter(\"rn\")\n#let rn = { rnz.step(); place(dx: -1.3cm, text(8.5pt, weight: \"bold\", context rnz.display())) }"
case("margin-counter", f"{NUM}\n= Gate\n#rn {B}\n\n#rn Drones do not. {B}\n\n#rn Queens stay. {B}", [r"\\textbf\{2\}\}?[ ~]*Drones", r"\\textbf\{3\}\}?[ ~]*Queens"], [], ALL, head=HEAD)
case("margin-right", f"= Gate\n#place(right, dx: 1.2cm)[12] {B}\n\n#place(right, dx: 1.2cm)[13] Drones do not. {B}", [r"13\}?[ ~]*Drones"], [], ALL, head=HEAD)

PIC = 'rect(width: 100%, height: 2cm, fill: gradient.linear(red, blue))'
def letters(name, marks, no, journals=ALL):
    cells = ", ".join(marks)
    case(name, f"= Gate\n{B}\n\n#figure(grid(columns: {len(marks)}, gutter: 6pt, {', '.join([PIC] * len(marks))}, {cells}), caption: [Hives in sun and in shade.])\n\n{B}", [], no, journals, head=HEAD)
letters("letters-strong-in", ["[(*a*)]", "[(*b*)]", "[(*c*)]"], [r"\(\\textbf\{a\}\)", r"\\textbf\{\(?b"])
letters("letters-emph-in", ["[(_a_) sun]", "[(_b_) shade]"], [r"\(\\(emph|textit)\{a\}\)", r"\\emph\{b\}"])

NOTE = "The rain was measured at the barn, not at the gate."
IN = r"(?s)\\begin\{table\*?\}(?:(?!\\end\{table).)*The rain was measured"
def note(name, mark, line, journals=ALL, gap="", want=(IN,), no=()):
    t = f"table(columns: 3, [Day], [Bees], [Rain{mark}], [1], [310], [2], [2], [347], [0])"
    case(name, f"= Gate\n{B}\n\n#figure({t}, caption: [Bees and rain.])\n{gap}\n{line}\n\n{B * 2}", list(want), list(no), journals, head=HEAD)
note("note-super", "#super[1]", f"#text(8.5pt)[#super[1] {NOTE}]", gap="#v(-1em)")
note("note-super-letter", "#super[a]", f"#super[a] {NOTE}")
note("note-small", "", f"#text(8pt)[{NOTE}]")

def ref(name, body, want, journals=("acm", "prl", "worlddev", "ieee", "aas"), no=()):
    case(name, f'#set heading(numbering: "1.1")\n#set math.equation(numbering: "(1)")\n= Gate <sec-gate>\n{B}\n$ a = b + c $ <eq-bee>\n{body}\n{B}', want, list(no), journals, head=HEAD.replace("2.6cm", '2.6cm, numbering: "1"', 1))
ref("ref-equation", "= Proof of @eq-bee", [r"(\\section\{[^\n]*|\\caselessa\}\{)(\\eqref|\(\\ref)\{eq-bee"])

def mail(name, authors, journals=("acm-sigconf", "acm-sigplan", "ieee-conference")):
    case(name, f"= Gate\n{B}", [r"@.*example"], [], journals, head=f'''#set page(margin: 2.6cm)
#align(center)[#text(16pt)[*Bees by the Barn*]
#v(4pt)
#grid(columns: {len(authors)}, gutter: 1em, {", ".join(f"[{n} \\ Hive Institute \\ Clover, Kent \\ {m}]".replace("@", "\\@") for n, m in authors)})]
''')
mail("mail-long", (("Mel Comb", "mel.comb@example.org"), ("Aurelia Honeysuckle", "aurelia.honeysuckle-lindenbaum@beekeeping.institute.example.org"), ("Bo Wax", "bo@example.org")))

# ---- held out
tall("h-tall-24-lines", rows(24, more="table.hline(), "), n=24)
tall("h-tall-30-stroke", "table(columns: 5, stroke: 0.4pt, " + ", ".join(f"[{i}], [{i * 7}], [{i * 9}], [dry], [warm]" for i in range(1, 31)) + ")", n=30)
tall("h-tall-booktabs", "table(columns: 3, stroke: none, table.hline(), [Hive], [Weight (kg)], [State], table.hline(), ..range(28).map(i => ([H#(i + 1)], [#(20 + i)], [strong])).flatten(), table.hline())", n=28)
tall("h-tall-groups", "table(columns: 3, " + ", ".join(f"table.cell(rowspan: 4)[Field {g}], " + ", ".join(f"[{g * 4 + k}], [{k * 11}]" for k in range(1, 5)) for g in range(7)) + ")", n=28)
tall("h-tall-prose", "table(columns: (2cm, 1fr, 1fr), [Term], [Meaning], [Use], ..range(9).map(i => ([Term #(i + 1)], [" + B + "], [Said by keepers of the old school when they mean that a hive is not to be opened before noon.])).flatten())", n=9)
tall("h-tall-small", "text(8pt, " + rows(36) + ")", n=36)
tall("h-tall-note", rows(26), after="_Note._ Counted by hand at noon, every day, by the same two people.", n=26)
tall("h-tall-apa", rows(30), journals=("apa", "asce", "itax", "worlddev", "economica", "acm-review", "elsevier-harvard", "aas"), n=30)
tall("h-tall-columns", rows(45), journals=("ieee", "prl", "acm-sigconf", "ieee-conference", "elsevier-cas-2"), n=45)

case("h-margin-typed", f"= Gate\n#place(left, dx: -2em, text(size: 0.8em)[1]) {B}\n\n#place(left, dx: -2em, text(size: 0.8em)[2]) Drones do not. {B}", [r"2\}*[ ~]*Drones"], [], ALL, head=HEAD)
case("h-margin-show", "#let n = counter(\"p\")\n#let para(b) = block[#n.step()#place(dx: -8mm)[#text(gray, 8pt)[#context n.display()]]#b]\n= Gate\n#para[" + B + "]\n\n#para[Drones do not. " + B + "]\n\n#para[Queens stay. " + B + "]", [r"3\}*[ ~]*Queens"], [], ALL, head=HEAD)
case("h-margin-head", f"{NUM}\n= Gate\n== Noon\n#rn Drones do not. {B}\n== Dusk\n#rn Queens stay. {B}\n\n#rn They sleep. {B}", [r"\\textbf\{1\}\}?[ ~]*Drones", r"\\textbf\{2\}\}?[ ~]*Queens"], [], ALL, head=HEAD)
case("h-margin-brackets", f"= Gate\n#place(dx: -1cm)[\\[4\\]] {B}\n\n#place(dx: -1cm)[\\[5\\]] Drones do not. {B}", [r"5\{?\]\}*[ ~]*Drones"], [], ALL, head=HEAD)
case("h-margin-letter", f"= Gate\n#place(dx: -1cm)[*3a*] {B}\n\n#place(dx: -1cm)[*3b*] Drones do not. {B}", [r"\\textbf\{3b\}[ ~]*Drones"], [], ALL, head=HEAD)
case("h-margin-list", f"{NUM}\n= Gate\n#rn {B}\n\n#rn There are three:\n- drones\n- queens\n\n#rn They sleep. {B}", [r"\\textbf\{2\}\}?[ ~]*There", r"\\textbf\{3\}\}?[ ~]*They"], [], ALL, head=HEAD)

letters("h-letters-strong", ["[*(a)*]", "[*(b)*]"], [r"\\subfloat\[[^\]]*\(?[ab]\)?[^\]]*\]"])
letters("h-letters-word", ["[(*a*) in the sun]", "[(*b*) in the shade]"], [r"\\textbf\{a\}", r"\\textbf\{b\}"])
letters("h-letters-upper", ["[(*A*)]", "[(*B*)]"], [r"\\textbf\{A\}", r"\(A\)"])
letters("h-letters-bare", ["[#strong[a]) Sun]", "[#strong[b]) Shade]"], [r"\\textbf\{a\}", r"\\textbf\{b\}"])
letters("h-letters-text", ["[(#text(weight: \"bold\")[a])]", "[(#text(weight: \"bold\")[b])]", "[(#text(weight: \"bold\")[c])]", "[(#text(weight: \"bold\")[d])]"], [r"\\textbf\{a\}", r"\\textbf\{d\}"])
letters("h-letters-math", ["[($a$)]", "[($b$)]"], [r"\[\(\$a\$\)", r"\(\$b\$\)"])

note("h-note-star", "#super[\\*]", f"#text(9pt)[#super[\\*] {NOTE}]", gap="#v(-0.5em)")
note("h-note-dagger", "†", f"† {NOTE}")
note("h-note-two", "#super[1]", f"#text(8pt)[#super[1] {NOTE} \\ #super[2] Bees that died are left out.]")
note("h-note-block", "#super[1]", f"#block(above: 4pt)[#set text(8pt); #super[1] {NOTE}]")
note("h-note-centred", "#super[b]", f"#align(center, text(8pt)[#super[b] {NOTE}])")
note("h-note-math", "$zws^1$", f"#text(8pt)[$zws^1$ {NOTE}]")
note("h-note-not", "", f"{NOTE}", want=(), no=(IN,))
note("h-note-not-super", "", f"#super[14]C ages are given here. {NOTE}", want=(), no=(IN,))

ref("h-ref-section", "= More on @sec-gate and @eq-bee", [r"sec-gate", r"eq-bee"])
ref("h-ref-page", "= What #ref(<sec-gate>, form: \"page\") says", [r"sec-gate"])
ref("h-ref-two", "= From @eq-bee to @eq-wax\n$ d = e $ <eq-wax>", [r"eq-bee", r"eq-wax"])
ref("h-ref-typed", "= Proof of (#ref(<eq-bee>, supplement: none))\n== The rest of @eq-bee", [r"eq-bee"])
ref("h-ref-star", "#heading(numbering: none)[Appendix: proof of @eq-bee]", [r"eq-bee"])

mail("h-mail-long-two", (("Mel Comb", "melisande.combermere.von.und.zu.wabenfeld@physics.uni-klee.example.org"), ("Bo Wax", "bo@example.org")))
mail("h-mail-long-four", (("Mel Comb", "m@example.org"), ("Aurelia Honey", "aurelia.honey@student.agriculture.example.org"), ("Bo Wax", "bo.wax@agriculture.example.org"), ("Cy Hive", "cyprian.hive-wood@student.agriculture.example.org")))

def verse(name, body, want, no=(), before=""):
    case(name, f"{before}\n= Gate\n{B}\n\n{body}\n\n{B}", want, list(no), ALL, head=HEAD)
GAP = r"\\(medskip|smallskip|addvspace|vspace|bigskip)[^\n]*\s+Gold"
V1 = "Bees at noon \\\nover the wall \\\nhome again soon"
V2 = "Gold in the comb \\\nwax on the floor \\\nnobody to roam"
verse("verse-pad", f"#pad(left: 2cm)[{V1}\n\n#v(0.3em)\n{V2}]", [GAP])


def pair(name, a, b, want, journals=("ieee", "prl", "acm-sigconf")):
    node = '#let bee(w, t) = box(width: w, height: 60pt)[#place(rect(width: 100%, height: 100%))#place(center + horizon, t)#place(line(end: (100%, 100%)))]'
    case(name, f"{node}\n= Gate\n{B}\n\n#figure(grid(columns: 2, gutter: 8pt, bee({a})[wing], bee({b})[sting], [(a) one], [(b) two]), caption: [Two bees.])\n\n{B}", want, [], journals, head=HEAD)
pair("pair-half", "100pt", "200pt", ["ratio 2"])

# ---- held out, written before the last two fixes
verse("h-verse-quote", f"#quote(block: true)[{V1}\n\n{V2}]", [GAP])
verse("h-verse-block", f"#block(inset: (left: 3em))[_{V1}_\n\n_{V2}_]", [r"\\(medskip|smallskip|addvspace|vspace|bigskip)[^\n]*\s+\\emph\{Gold"])
verse("h-verse-three", f"#pad(x: 2.5em)[#set par(leading: 0.5em)\n{V1}\n\n{V2}\n\nLast of the light \\\nlast of the bees]", [GAP, r"skip[^\n]*\s+Last of"])
verse("h-verse-prose", f"#quote(block: true)[{B}\n\n{B}]", [r"quot"], [r"\\(medskip|smallskip|addvspace)"])
verse("h-verse-author", f"#quote(block: true, attribution: [Mel Comb])[{V1}\n\n{V2}]", [GAP, r"Mel Comb"])
pair("h-pair-third", "80pt", "240pt", ["ratio 3"])
pair("h-pair-second", "230pt", "115pt", ["ratio 0.5"])
pair("h-pair-fits", "60pt", "90pt", ["ratio 1.5"])
pair("h-pair-wide", "120pt", "180pt", ["ratio 1.5"], journals=("elsevier", "lncs"))


def main():
    out, binary = sys.argv[1], sys.argv[2]
    only = sys.argv[3] if len(sys.argv) > 3 else ""
    score = {"": [0, 0], "h": [0, 0]}
    env = dict(os.environ, max_print_line="1000")
    for name, (source, journals, want, no) in C.items():
        if not re.search(only, name):
            continue
        os.makedirs(f"{out}/p/{name}", exist_ok=True)
        open(f"{out}/p/{name}/paper.typ", "w").write(source + "\n")
        for j in journals:
            o = f"{out}/o/{name}-{j}"
            run = subprocess.run([binary, "export", f"{out}/p/{name}/paper.typ", "-j", j, "-o", o, "--force"], capture_output=True, text=True)
            tex = open(o + "/paper.tex").read() if run.returncode == 0 else ""
            body = tex.split("\\begin{document}")[-1]
            ratios = [float(w[6:]) for w in want if w.startswith("ratio ")]
            widths = [float(w) for w in re.findall(r"width=([\d.]+)\\linewidth", tex)]
            bad = [f"{widths} is not {r}" for r in ratios if len(widths) != 2 or abs(widths[1] / widths[0] / r - 1) > 0.08]
            bad += [f"lacks {w}" for w in want if not w.startswith("ratio ") and not re.search(w, tex)] + [f"has {n}" for n in no if re.search(n, body)]
            for _ in range(2):
                subprocess.run(["pdflatex", "-interaction=nonstopmode", "paper"], cwd=o, env=env, capture_output=True)
            log = open(o + "/paper.log", errors="replace").read() if os.path.exists(o + "/paper.log") else "! no log"
            bad += re.findall(r"^!.*|.*Float too large.*|.*Reference .* undefined.*", log, re.M)[:3]
            wide = [float(w) for w in re.findall(r"Overfull \\hbox \(([\d.]+)pt", log)]
            bad += [f"overfull by {w}" for w in wide if w > 15][:1]
            bad += re.findall(r"Overfull \\vbox \((?:[2-9]\d|\d{3,})\.\d+pt[^\n]*", log)[:1]
            if run.returncode or bad:
                print(name, j, bad or run.stderr[-300:])
            part = score["h" if name.startswith("h-") else ""]
            part[0] += not (run.returncode or bad)
            part[1] += 1
    for part, (good, total) in score.items():
        print("held out:" if part else "own:", good, "of", total)


if __name__ == "__main__":
    main()
