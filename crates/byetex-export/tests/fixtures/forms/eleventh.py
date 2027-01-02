"""An eleventh set: statements, proofs, pairs of pictures, notes and citations."""
import cases
from cases import case

cases.C.clear()
E = "Ferrymen crossed the river at dusk, and rang a bell so that the farms on the other side would know. "
G = "Fährleute fuhren in der Dämmerung über den Fluss und läuteten, damit die Höfe es wussten. "


def top(title, name, lang="en", number="1.1", more=""):
    n = f'#set heading(numbering: "{number}")\n' if number else ""
    return f'''#set page(margin: (x: 2.4cm, y: 3cm){more})
#set text(11pt, lang: "{lang}")
{n}#align(center)[
  #text(20pt, weight: 600)[{title}]
  #v(4pt)
  {name}, School of Rivers, Bell Ford
]
'''


EN, DE = top("Bells at Dusk", "Jonas Reed"), top("Glocken am Fluss", "Jonas Ried", "de")
PLAIN = top("Bells at Dusk", "Jonas Reed", number="")
ALL = ("ieee", "acm-sigconf", "prl", "elsevier", "lncs")
AMS = ("ieee", "prl", "elsevier")
B = '\n\n#bibliography(bytes("@book{lee, author={Ann Lee}, title={Bells}, year={1984}}\\n@book{kim, author={Bo Kim}, title={Fords}, year={1990}}\\n@book{orr, author={Cy Orr}, title={Boats}, year={1991}}"))'

# Names of proofs.
FIG = '#let env(k, w) = (body, name: none) => figure(body, caption: name, kind: k, supplement: w, numbering: none)\n#let proof = env("proof", [%s])\n#show figure.where(kind: "proof"): it => block(width: 100%%)[#emph[#it.supplement#if it.caption != none [ #it.caption.body].] #it.body #h(1fr) $square$]\n'
S = "*Theorem 1.* _Bells ring._ \n\n"
for i, (word, name, want, head) in enumerate([("Proof", "of the main theorem", "Proof of the main theorem", EN), ("Proof", "of Theorem 1", "Proof of Theorem 1", EN), ("Proof", "for small bells", "Proof for small bells", EN), ("Beweis", "von Satz 1", "Beweis von Satz 1", DE), ("Proof", "Proof of Theorem 1", "Proof of Theorem 1", EN), ("Proof", "idea", r"Proof \(idea\)", EN)]):
    case(f"a-proof-{i}", FIG % word + f'= Main\n{S}#proof(name: [{name}])[They do.]\n\n#proof[It is so.]\n\n{E}', [r"[\[{]" + want + r"[\]}]"], [r"Proof (of )?Proof", r"[\[{]of "], ("ieee", "lncs", "acm-sigconf"), head=head)
case("a-proof-show", f'= Main\n{S}#let prf(..a) = block[_Proof#if a.pos().len() > 1 [ (#a.pos().first())]._ #a.pos().last() #h(1fr) $square.filled$]\n#prf[Ann Lee][They do.]\n\n#prf[They do as well.]\n\n{E}', [r"[\[{]Proof \(Ann Lee\)[\]}]"], [r"\\begin\{proof[^\n]*\n[^\n]*They do\.[^\n]*square"], ("ieee", "lncs"), head=EN)

# Statements over formulas.
D = r"(?s)\\begin\{definition\}(?:(?!\\end\{definition\}).)*"
OUT = r"(?s)\\end\{definition\}.*Ferrymen"
FLOW = "*Definition 1.* A _ford_ is a map"
for i, body in enumerate([f"{FLOW}\n$ f : A -> B $\nwith the bells\n$ f(a) = b $\nand a boat.\n\n{E}",
                          f"#let d(b) = {{ v(1em); [*Definition 1.* ]; b; v(1em) }}\n#d[A _ford_ is a map\n$ f : A -> B $ <e>\nwith\n$ f(a) = b $\nand a boat.]\n\n{E}",
                          f"{FLOW} $ f : A -> B, $ where $A$ has a bell, and $ B != A, $ and a boat.\n\n{E}"]):
    case(f"a-flow-{i}", "= Main\n" + E + "\n\n" + body, [D + r"and a boat", OUT], [], ALL, head=EN)
case("a-flow-end", f"= Main\n{E}\n\n{FLOW}\n$ f : A -> B. $\n\n{E} It has a boat.", [D + r"to B"], [D + "It has a boat"], ("ieee", "prl"), head=EN)
case("a-flow-it", f"= Main\n{E}\n\n*Theorem 1.* _If_\n$ a = b $\n_then the bell rings._\n\n{E} It has a boat.", [r"(?s)begin\{theorem\}.*bell rings\.\s*\\end\{theorem\}"], [r"(?s)begin\{theorem\}(?:(?!end\{theorem).)*Ferrymen"], ("ieee", "lncs"), head=EN)
case("a-flow-text", f"= Main\n{E}\n\n*Example 1.* Take the bell\n$ a = b. $\nIt rings.\n\n{E}", [r"(?s)begin\{example\}.*It rings\.\s*\\end\{example\}"], [], ("ieee", "elsevier"), head=EN)

# Statements in the look of the source.
TH = '#let st(w, n, b, it: true) = block(above: 1em, below: 1em)[*#w #n.* #if it { emph(b) } else { b }]\n'
def plain(w):
    return r"(?s)^((?!theoremstyle).)*\\newtheorem\{[a-z]*\}(\[[a-z]*\])?\{" + w
case("a-look-0", TH + f'= Main\n#st("Theorem", 1)[Bells ring.]\n#st("Remark", 1)[Boats float.]\n#st("Definition", 1)[A _ford_ is wet.]\n\n{E}', [plain("Remark"), plain("Definition")], [r"theoremstyle\{(remark|definition)\}"], AMS, head=EN)
case("a-look-1", TH + f'= Main\n#st("Theorem", 1)[Bells ring.]\n#st("Remark", 1, it: false)[Boats float.]\n#st("Definition", 1, it: false)[A _ford_ is wet.]\n\n{E}', [r"(?s)theoremstyle\{definition\}\n\\newtheorem\{definition\}", r"(?s)theoremstyle\{remark\}\n\\newtheorem\{remark\}"], [plain("Remark"), plain("Definition")], AMS, head=EN)
case("a-look-2", TH + f'= Main\n#st("Theorem", 1)[Bells ring.]\n#st("Assumption", 1)[Boats float.]\n#st("Assumption", 2)[$ a = b $]\n\n{E}', [plain("Assumption")], [], AMS, head=EN)
case("a-look-3", TH + f'= Main\n#st("Theorem", 1, it: false)[Bells ring.]\n#st("Lemma", 1)[Boats float.]\n\n{E}', [plain("Lemma"), r"(?s)theoremstyle\{definition\}\n\\newtheorem\{theorem\}"], [], AMS, head=EN)
case("a-look-4", '#show figure.where(kind: "t"): it => align(left)[*#it.supplement #context it.counter.display("1").* _#it.body _]\n#let t(w, b) = figure(b, kind: "t", supplement: w, numbering: "1")\n' + f'= Main\n#t("Theorem")[Bells ring.]\n#t("Remark")[Boats float.]\n\n{E}', [plain("Remark")], [], AMS, head=EN)
case("a-look-de", TH + f'= Teil\n#st("Satz", 1)[Glocken läuten.]\n#st("Bemerkung", 1)[Boote schwimmen.]\n#st("Beispiel", 1, it: false)[Ein Boot.]\n\n{G}', [plain("Bemerkung"), plain("Satz")], [plain("Beispiel")], AMS, head=DE)
case("a-look-cl", TH + f'= Main\n#st("Theorem", 1)[Bells ring.]\n#st("Assumption", 1)[Boats float.]\n#st("Notation", 1, it: false)[Boats are $b$.]\n\n{E}', [r"spnewtheorem\{assumption\}[^\n]*itshape", r"spnewtheorem\{notation\}[^\n]*rmfamily"], [], ("lncs",), head=EN)

# End marks.
for i, sign in enumerate(["$qed$", "$square.filled$", "■", "$square$", "□"]):
    case(f"a-mark-{i}", f'= Main\n{S}_Proof._ The bell rings. #h(1fr) {sign}\n\n= The rest\n{E} So the claim follows. #h(1fr) {sign}\n\n= End\n{E}', [r"claim follows\.\\qed"], [r"blacksquare", r"claim follows[^\n]*square"], ("ieee", "lncs", "acm-sigconf"), head=EN)
case("a-mark-no", f'= Main\n{E} So the claim follows. #h(1fr) $qed$\n\n{E}', [r"claim follows\.[^\n]*blacksquare"], [r"\\qed"], ("ieee", "lncs"), head=EN)

# Pairs of pictures.
W = "#lorem(260)\n\n" * 6
R = 'rect(width: %s, height: 3.2cm, fill: aqua, align(center + horizon, text(9pt)[river]))'
SIDE = [r"begin\{figure\*\}"]
for i, f in enumerate([f"grid(columns: (1fr, 1fr), gutter: 5mm, {R % '100%'}, {R % '100%'})", f"stack(dir: ltr, spacing: 1cm, {R % '7cm'}, {R % '7cm'})", f"[#{R % '48%'} #h(1fr) #{R % '48%'}]".replace("rect(", "box(").replace("[#", "[#"), f"grid(columns: 2, gutter: 5mm, figure({R % '7cm'}, caption: [Left.], numbering: none), figure({R % '7cm'}, caption: [Right.], numbering: none))"]):
    case(f"a-pair-{i}", f"= Main\n{W}#figure({f}, caption: [The river twice.])\n\n{W}", SIDE if i != 2 else [r"begin\{figure\*?\}"], [], ("ieee", "acm-sigconf", "prl"), head=EN)
case("a-pair-small", f"= Main\n{W}#figure(grid(columns: 2, gutter: 5mm, {R % '3.8cm'}, {R % '3.8cm'}), caption: [The river twice.])\n\n{W}", [r"begin\{figure\}"], [r"figure\*"], ("ieee", "acm-sigconf", "prl"), head=EN)
case("a-pair-under", f"= Main\n{W}#figure(grid(columns: 1, gutter: 5mm, {R % '14cm'}, {R % '14cm'}), caption: [The river twice.])\n\n{W}", [r"begin\{figure\*?\}"], [r"\\hfill"], ("ieee",), head=EN)

# Rows with names.
ROW = "[Bells], [0.13 \\ (0.02)], [0.15 \\ (0.03)], [Boats], [], [0.23 \\ (0.02)]"
for i, t in enumerate([f"table(columns: 3, [], [(1) \\ All], [(2) \\ Few], {ROW})", f"table(columns: 3, stroke: none, align: (left, center, center), table.hline(), table.header([], [All], [Few]), table.hline(), {ROW}, table.hline())", f"table(columns: 3, align: (left, right, right), table.header([], [A \\ b], [F \\ g]), {ROW})"]):
    case(f"a-row-{i}", f"= Main\n{E}\n#figure({t}, caption: [Bells.])", [r"makecell\[t[lcr]\]\{0\.13", r"makecell\[t[lcr]\]\{0\.23"], [r"makecell\[[lcr]\]\{0"], ALL, head=EN)

# Citations.
for i, (t, want) in enumerate([("The bell is old.#super[@lee] Then it rang.", [r"old~\\cite\{lee\}\. Then"]), ("Bells#super[@lee, @kim] ring, boats#super[@orr] float.", [r"Bells~\\cite\{lee, ?kim\} ring", r"boats~\\cite\{orr\} float"]), ("In time,@lee bells rang;@kim later@orr: not.", [r"time~\\cite\{lee\}, bells", r"rang~\\cite\{kim\}; later~\\cite\{orr\}: not"]), ("See (@lee) and [@kim], also “bells”@orr.", [r"\(\\cite\{lee\}\)", r"''~\\cite\{orr\}\."]), ("As Lee et al.@lee said, e.g.@kim here. In 1984.@orr", [r"al\.~\\cite\{lee\} said", r"e\.g\.[^\\]*\\cite\{kim\}", r"1984~\\cite\{orr\}\."]), ("The *bell*@lee, the _boat_@kim, the $x$@orr.", [r"\}~\\cite\{lee\},", r"\}~\\cite\{kim\},", r"\$~\\cite\{orr\}\."])]):
    case(f"a-cite-{i}", f"= Main\n{E} {t}\n\n{E}{B}", want, [r"textsuperscript\{[^}]*cite"], ("ieee", "lncs", "elsevier"), head=EN)
case("a-cite-up", f"= Main\n{E} The bell is old.@lee Then it rang.\n\n{E}{B}", [r"old\.\\cite\{lee\} Then"], [], ("nature", "jacs"), head=EN)

# Beside and below.
case("a-goes-on", f"= Main\n{E} We take\n\n$ a = b, $\n\nwhich rings, and\n$ c = d $\n\nWe go.", [r"\\end\{equation\*?\}\nwhich rings", r"\\end\{equation\*?\}\n\nWe go"], [], ALL, head=EN)
case("a-box", f"= Main\n{E}\n\n#rect(width: 100%, inset: 8pt)[*Finding.* {E}]\n\n#block(fill: luma(230), inset: 8pt)[{E}]\n\n{E}", [r"\\noindent\s*\\textbf\{Finding"], [r"begin\{framed\}\n[A-Z\\]textbf"], ALL, head=EN)
case("a-bold-head", f"= Main\n{E}\n\n*List of names*\n\n{E}\n\n*Bells ring* at dusk.\n\n{E}", [r"\\noindent \\textbf\{List of names\}|section\*?\{List of names\}"], [r"\\noindent \\textbf\{Bells ring\}"], ALL, head=EN)
case("a-hang", f"= Main\n{E}\n\n#block[#set par(hanging-indent: 2em)\n*1742* One bell for the farm of Orr \\\nalso: a rope\n\n*1743* Two boats \\\nalso: an oar]\n\n{E}", [r"hangindent[^\n]*1742", r"hangindent[^\n]*1743"], [r"hangindent[^\n]*Ferrymen"], ALL, head=EN)
case("a-hang-no", f"= Main\n#set par(hanging-indent: 2em)\n{E}\n\n{E}", [], [r"hangindent"], ALL, head=EN)
case("a-labels", f"= Main\n{E}\n\n#enum(numbering: n => [*Q#n.*], [Do they ring?], [Do they float?])\n\n#enum(numbering: n => emph[H#n:], [They ring.])\n\n{E}", [r"textbf\{Q", r"emph\{H"], [], ALL, head=EN)
case("a-keys", f'= Main\n#let key(k) = box(stroke: 0.5pt, radius: 2pt, inset: (x: 3pt), outset: (y: 3pt), raw(k))\n{E} Press #key("Ctrl") and #key("C").\n\n{E}', [r"fbox\{\\texttt\{Ctrl\}\}", r"fbox\{\\texttt\{C\}\}"], [], ALL, head=EN)
case("a-said", f"= Main\n{E}\n\n#quote(block: true, quotes: true, attribution: [Ann])[The bell was cracked, and nobody would say who did it.]\n\n#quote(block: true)[The boat sank.]\n\n{E}", [r"``The bell", r"did it\.''", r"\nThe boat sank\.\n"], [], ALL, head=EN)

# Numbers of sections, notes to tables.
case("a-depth", f'#counter(heading).update((2,))\n== Bells\n{E}\n\n*Definition 2.1.1.* A bell rings.\n\n== Boats\n*Theorem 2.2.1.* _Boats float._\n\n{E}', [r"secnumdepth"], [], ("prl",), head=EN)
RO = "[North bell and its rope], [rings at dusk on most days], [heard on the other side], [%s], "
case("a-note", f'= Main\n{W}#figure(table(columns: 4, {RO % 12}{RO % "9#footnote[With a cracked bell.]"}{RO % "7#footnote[In rain.]"}), caption: [Bells.])\n\n{E} More.#footnote[Later.]\n\n{W}', [r"(?s)With a cracked bell\.(?:(?!begin\{table).)*In rain\.(?:(?!begin\{table).)*\\end\{table\*\}"], [r"footnotetext\{(With|In)"], ("ieee", "acm-sigconf"), head=EN)

if __name__ == "__main__":
    cases.main()
