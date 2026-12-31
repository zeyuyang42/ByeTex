"""The size of pictures on the page, blanks to fill in, and what cannot be
broken at the end of a line. The original and the exports are compiled and
measured. `h-` was written before the fixes were tried on it.

    python3 eighteenth.py OUT_DIR BIN TYPST [regex]
"""
import os, re, struct, subprocess, sys, zlib
import pymupdf

C = {}
ALL = ("elsevier", "lncs", "ieee", "prl", "acm-sigconf")
COLUMN = {"elsevier": 390, "lncs": 347, "ieee": 252, "prl": 246, "acm-sigconf": 241}
TEXT = {"elsevier": 390, "lncs": 347, "ieee": 516, "prl": 510, "acm-sigconf": 506}
B = "Bees leave the hive when the lime trees flower, and they come home when the light goes behind the barn at the end of the lane. "
TOP = '#align(center)[#text(16pt)[*Bees by the Barn*] \\ #v(2pt) Mel Comb \\ _Hive Institute, Clover Road_]\n'
ONE = "#set page(margin: 2.6cm)\n" + TOP
TWO = '#set page(margin: 2cm, columns: 2)\n#place(top + center, scope: "parent", float: true)[#text(16pt)[*Bees by the Barn*] \\ #v(2pt) Mel Comb \\ _Hive Institute, Clover Road_]\n'


def case(name, source, want=(), no=(), size=None, journals=ALL):
    C[name] = (source, want, no, size, journals)


# ---- pictures: `wide` ones may take the page, others a column
def size(name, body, wide=False, head=ONE):
    case(name, f"{head}\n= Gate\n{B * 3}\n\n{body}\n\n{B * 12}", size="wide" if wide else "column")


CAP = "caption: [Bees at the gate.]"
size("size-parent", f'#figure(image("hive.png", width: 82%), placement: top, scope: "parent", {CAP})', True, TWO)
size("size-column", f'#figure(image("hive.png", width: 82%), {CAP})', head=TWO)

size("h-size-place", f'#place(top, scope: "parent", float: true)[#figure(image("hive.png", width: 70%), {CAP})]', True, TWO)
size("h-size-place-figure", f'#place(bottom + center, scope: "parent", float: true, figure(image("hive.png", width: 60%), {CAP}))', True, TWO)
size("h-size-points", f'#figure(image("hive.png", width: 14cm), placement: auto, scope: "parent", {CAP})', True, TWO)
size("h-size-mixed", f'#figure(image("hive.png", width: 90% - 1cm), placement: top, scope: "parent", {CAP})', True, TWO)
size("h-size-boxed", f'#figure(box(width: 80%, image("hive.png", width: 100%)), placement: top, scope: "parent", {CAP})', True, TWO)
size("h-size-block", f'#figure(block(inset: 8pt, stroke: 0.5pt, image("hive.png", width: 75%)), placement: top, scope: "parent", {CAP})', True, TWO)
size("h-size-three", f'#figure(image("hive.png", width: 66%), placement: top, scope: "parent", {CAP})', True, TWO.replace("columns: 2", "columns: 3"))
size("h-size-show", f'#figure(image("hive.png", width: 90%), {CAP})', head=ONE + "#show: columns.with(2)\n")
size("h-size-set", f'#set figure(placement: top, scope: "parent")\n#figure(image("hive.png", width: 78%), {CAP})', True, TWO)
size("h-size-one", f'#figure(image("hive.png", width: 45%), {CAP})')
size("h-size-bare", '#align(center, image("hive.png", width: 60%))')
size("h-size-bare-two", '#align(center, image("hive.png", width: 90%))', head=TWO)
size("h-size-set-image", f'#set image(width: 76%)\n#figure(image("hive.png"), placement: top, scope: "parent", {CAP})', True, TWO)
size("h-size-note", f'#figure([#image("hive.png", width: 84%) #text(8pt)[Drawn by hand.]], placement: top, scope: "parent", {CAP})', True, TWO)
size("h-size-after", f'#colbreak(weak: true)\n#figure(image("hive.png", width: 100%), placement: bottom, scope: "parent", {CAP})', True, TWO)


# ---- blanks to fill in: lines, no pictures
LINE = r"\\hrulefill|\\rule\{|\\dotfill|\\underline|\\blank"
def blank(name, body, n=1):
    case(name, f"{ONE}\n= Gate\n{B}\n\n{body}\n\n{B}", [rf"(?s)(?:(?:{LINE}).*?){{{n}}}\Z"], ["includegraphics"])


blank("blank-box", "+ How many years have you kept bees? #box(width: 2cm, stroke: (bottom: .5pt))\n+ In which villages do you keep them? #box(width: 1fr, stroke: (bottom: .5pt))", 2)

blank("h-blank-dots", "Name of the keeper #box(width: 1fr, repeat[.])")
blank("h-blank-line", "Name of the keeper: #box(width: 1fr, line(length: 100%))")
blank("h-blank-line-short", "Hives: #box(width: 3cm, line(length: 100%, stroke: 0.5pt)) and drones: #box(line(length: 2cm))", 2)
blank("h-blank-tall", "We kept #box(width: 1.5cm, height: 1em, stroke: (bottom: 1pt)) hives last year.")
blank("h-blank-dotted", "Village: #box(width: 1fr, stroke: (bottom: (thickness: 0.5pt, dash: \"dotted\")))")
blank("h-blank-table", "#table(columns: (auto, 1fr), stroke: none, [Name], [#box(width: 1fr, stroke: (bottom: .5pt))], [Village], [#box(width: 4cm, stroke: (bottom: .5pt))])", 2)
blank("h-blank-let", "#let blank(w) = box(width: w, stroke: (bottom: 0.6pt + gray), outset: (bottom: 2pt))[]\nI, #blank(5cm), keep #blank(1.2cm) hives in #blank(1fr).", 3)
blank("h-blank-space", "Name: #box(width: 1fr, stroke: (bottom: .5pt))[#sym.space.nobreak]")
blank("h-blank-sign", "#grid(columns: (1fr, 1fr), gutter: 1cm, [#line(length: 100%) Place and date], [#line(length: 100%) Signature])", 1)
blank("h-blank-repeat", "Name: #box(width: 4cm, repeat[\\_]) \\\nVillage: #box(width: 1fr, repeat(gap: 2pt)[.])", 2)


# Other ways to leave room for an answer, written after the first ones held.
blank("h-more-typed", "Name: \\_\\_\\_\\_\\_\\_\\_\\_\\_\\_ and that is all.", 0, )
blank("h-more-under", "Name: #underline[#h(3cm)] and village.", 1)
blank("h-more-line", "Name: #box(line(length: 3cm)) and village.", 1)
blank("h-more-thin", "Name: #box(width: 1fr, line(length: 100%, stroke: 0.4pt + gray)) \\\nVillage: #box(width: 1fr, line(length: 100%, stroke: (dash: \"dotted\")))", 2)
blank("h-more-lines", "What do you like about bees?\n\n#line(length: 100%)\n#line(length: 100%)\n#line(length: 100%)\n\nThank you.", 3)
blank("h-more-item", "+ What do you like about bees?\n  #v(6mm)\n  #line(length: 100%)\n+ How many have you?\n  #v(6mm)\n  #line(length: 100%)", 2)
blank("h-more-right", "#align(right)[#line(length: 5cm) Signature of the keeper]", 1)
blank("h-more-table", '#table(columns: (auto, 1fr), stroke: none, [Name], [#box(width: 100%, stroke: (bottom: 0.4pt))[~]], [Village], [#box(width: 100%, stroke: (bottom: 0.4pt))[~]])', 2)


# ---- nothing runs into the margin
def fits(name, body, want=(), head=ONE):
    case(name, f"{head}\n= Gate\n{B}\n\n{body}\n\n{B}", want)


DRAW = 'box(width: 100%, height: 40pt, { place(line(start: (0%, 10pt), end: (100%, 10pt))); place(line(start: (0%, 20pt), end: (100%, 20pt))); place(dx: 30%, dy: 8pt, circle(radius: 3pt)) })'
MAIL = "melisande.combermere@bees.landwirtschaft.uni-kleefeld.example.org"
fits("fits-example", f'#figure([#{DRAW}\n\n#{DRAW}], kind: "example", supplement: [Example], caption: [Two staves.])')
fits("fits-mail", f"Mel Comb looks after the bees of the institute. Write to {MAIL.replace('@', chr(92) + '@')}. She thanks the keepers of the village.")

fits("h-fits-lemma", f'#figure([The bees do this. #{DRAW}], kind: "lemma", supplement: [Lemma], numbering: "1")')
fits("h-fits-item", f"- The first hive stands in the sun and looks like this: #{DRAW}\n- The second one stands in the shade.")
fits("h-fits-quote", f"#pad(x: 1cm)[An old keeper of the village drew this for us: #{DRAW}]")
fits("h-fits-line", f"The bees come home along the line that is drawn here, #{DRAW} and they do not leave it.")
fits("h-fits-line-image", '#set par(justify: true)\nThe bees come home along the lane that is shown here #box(image("hive.png", width: 90%)) and they do not leave it.')
fits("h-fits-path", "The counts of all the years are kept in a file named `/home/combermere/bees/2019/counts/final_version_for_the_institute.csv` on the machine of the institute.")
fits("h-fits-url", "The counts of all the years are to be found on the pages at bees.landwirtschaft.uni-kleefeld.example.org/hives/2019/counts/final.html of the institute.")
fits("h-fits-word", "Die Zählung folgt der Verordnung über die Bienenseuchenbekämpfungsmittelzulassungsprüfungsverfahrensordnung und dem Bienenstockaufstellungsgenehmigungsverfahrensgesetz von 1931.")
fits("h-fits-doi", "The counts are deposited under 10.5281/zenodo.bees.kleefeld.2019.counts.final.0001234567 and can be used by all who keep bees in the village.")
fits("h-fits-mail-link", f'Mel Comb looks after the bees of the institute. Write to #link("mailto:{MAIL}")[{MAIL.replace("@", chr(92) + "@")}] or come to the barn.')
fits("h-fits-list-mail", f"+ Mel Comb, who can be reached at {MAIL.replace('@', chr(92) + '@')}\n+ Bo Wax, who cannot be reached")
RULE = "$ frac(Gamma, x : A tack.r y : B quad Gamma tack.r z : A times B, Gamma tack.r (x, z) : A times (B times C)) $"
IN = RULE.replace("$ ", "$").replace(" $", "$").replace("frac(", "display(frac(").replace("(B times C))", "(B times C)))")
IN = "$display(frac(x : A tack.r y : B quad Gamma tack.r z : A times B, Gamma tack.r (x, z) : A times (B times C))) \"Pair\"$"
fits("h-fits-rules", f'#figure(block(stroke: 0.5pt, inset: 8pt, width: 100%)[{IN} #h(2em) {IN}\n\n{IN} #h(2em) {IN}], {CAP})')
fits("h-fits-rules-text", f"The rules are {IN} and {IN} and there are no others.")
fits("h-fits-two", f'#box(image("hive.png", width: 48%)) #box(image("hive.png", width: 48%))')
fits("h-fits-footnote", f"The bees are well.#footnote[Ask at {MAIL.replace('@', chr(92) + '@')} or at the barn, where the keeper of the bees is to be found in the morning.]")
# Points to align at in a formula of one line.
HO = 'op("Hom")'
fits("fits-points", f"$ {HO}(eta X times eta A, Y) & tilde.equiv {HO}(product.co_k eta(P_k), Y) & tilde.equiv product_k {HO}(eta(P_k), Y) & tilde.equiv product_k product.co_j {HO}_C (P_k, B_j) = Phi(X) . $")
fits("h-fits-points-two", f"$ F(X) &= {HO}(eta X times eta A, Y) times {HO}(eta X times eta B, Y) &<= product_k {HO}(eta(P_k), Y) times product_k product.co_j {HO}_C (P_k, B_j) $")
fits("h-fits-points-sum", f"$ T(n) &= sum_(k=1)^n (a_k + b_k + c_k) x^k & + sum_(k=1)^n (d_k + e_k + f_k) y^k & + sum_(k=1)^n (g_k + h_k + p_k) z^k & + sum_(k=1)^n (q_k + r_k + s_k) w^k $")
fits("h-fits-points-end", "$ integral_0^1 (f(x) + g(x))^2 dif x & = integral_0^1 f(x)^2 dif x + 2 integral_0^1 f(x) g(x) dif x + integral_0^1 g(x)^2 dif x & = 0 $")
fits("h-fits-points-number", f'#math.equation(block: true, numbering: "(1)", ${HO}(eta X times eta A, Y) & tilde.equiv {HO}(product.co_k eta(P_k), Y) & tilde.equiv product_k {HO}(eta(P_k), Y) & = Phi(X)$)')
fits("h-fits-cell", f"#figure(table(columns: 2, [Keeper], [Address], [Mel Comb], [{MAIL.replace('@', chr(92) + '@')}], [Bo Wax], [None]), {CAP})")


# ---- the head of a proof, with one stop
def proof(name, head):
    case(name, f"{ONE}\n#set heading(numbering: \"1\")\n= Gate\n*Theorem 1.* _All bees come home._\n\n{head} They leave in the morning, and at night the hive is full. {B} #h(1fr) $square$\n\n{B}", [], [r"\\begin\{proof\}\[[^\]]*[.:~ ]\]"])


proof("proof-french", "_Démonstration._~")

proof("h-proof-german", "_Beweis._~")
proof("h-proof-colon", "*Preuve :* ")
proof("h-proof-named", "_Démonstration du théorème 1._ ")
proof("h-proof-plain", "_Proof._ ")
proof("h-proof-sketch", "_Sketch of proof._~")
proof("h-proof-dash", "_Dimostrazione._ -- ")


def png(path):
    w, h = 1200, 480
    row = b"\0" + b"".join(bytes((200, 120 + x % 80, 60)) for x in range(w))
    chunk = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    data = chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(row * h)) + chunk(b"IEND", b"")
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + data)


def picture(path):
    with pymupdf.open(path) as pdf:
        found = [i["bbox"] for page in pdf for i in page.get_image_info()]
    return max((b[2] - b[0] for b in found), default=0)


def look(o, p, j, tex, want, no, size):
    body = tex.split("\\begin{document}")[-1]
    bad = [f"lacks {w}" for w in want if not re.search(w, body)] + [f"has {n}" for n in no if re.search(n, body)]
    env = dict(os.environ, max_print_line="1000")
    for _ in range(2):
        subprocess.run(["pdflatex", "-interaction=nonstopmode", "paper"], cwd=o, env=env, capture_output=True)
    if not os.path.exists(o + "/paper.pdf"):
        return bad + ["no PDF"]
    log = open(o + "/paper.log", errors="replace").read()
    bad += re.findall(r"^!.*|.*Float too large.*", log, re.M)[:2]
    wide = [float(w) for w in re.findall(r"Overfull \\hbox \(([\d.]+)pt", log)]
    bad += [f"overfull by {w}" for w in wide if w > 5][:1]
    if size:
        room = (TEXT if size == "wide" else COLUMN)[j]
        was, now = picture(p + "/paper.pdf"), picture(o + "/paper.pdf")
        due = min(was, room)
        if not 0.9 * due <= now <= 1.5 * max(was, due):
            bad.append(f"{now:.0f}pt wide, {was:.0f}pt in the original, room {room}pt")
    with pymupdf.open(o + "/paper.pdf") as pdf:
        words = " ".join(page.get_text() for page in pdf)
    if re.search(r"[a-zé]\.\.(?!\.)", words) and "dots" not in o and "repeat" not in o:
        bad.append("two stops")
    return bad


def main():
    out, binary, typst = sys.argv[1:4]
    only = sys.argv[4] if len(sys.argv) > 4 else ""
    score = {"": [0, 0], "h": [0, 0]}
    for name, (source, want, no, size, journals) in C.items():
        if not re.search(only, name):
            continue
        p = f"{out}/p/{name}"
        os.makedirs(p, exist_ok=True)
        open(f"{p}/paper.typ", "w").write(source + "\n")
        png(f"{p}/hive.png")
        made = subprocess.run([typst, "compile", f"{p}/paper.typ"], capture_output=True, text=True)
        if made.returncode:
            print("BAD CASE", name, made.stderr[:300])
        for j in journals:
            o = f"{out}/o/{name}-{j}"
            run = subprocess.run([binary, "export", f"{p}/paper.typ", "-j", j, "-o", o, "--force"], capture_output=True, text=True)
            bad = [run.stderr[-300:]] if run.returncode else look(o, p, j, open(o + "/paper.tex").read(), want, no, size)
            if bad:
                print(name, j, bad)
            part = score["h" if name.startswith("h-") else ""]
            part[0] += not bad
            part[1] += 1
    for part, (good, total) in score.items():
        print("held out:" if part else "own:", good, "of", total)


if __name__ == "__main__":
    main()
