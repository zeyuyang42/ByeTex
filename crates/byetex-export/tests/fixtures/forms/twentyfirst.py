"""What the packages and templates of other people do behind the text: lists of
works, appendices, statements, figures whose look comes from a show rule.

    python3 twentyfirst.py OUT_DIR BIN [regex] [journals]
"""
import os, re, subprocess, sys

ALL = "ieee lncs elsevier"
C = {}
S = "The weight of the grain grows with the rain that falls on the field in the first month of the year. "


def case(name, body, want=(), lack=(), head=""):
    """`want`: text or (text, count); all in the LaTeX without line ends."""
    C[name] = (f"#set page(margin: 2.5cm)\n{head}\n#align(center)[#text(17pt)[*On Grain*] \\ Ann Roe]\n= Introduction\n{S}\n\n{body}\n\n{S}\n", want, lack)


# Lists of works that a package writes.
W = '#let works = (a: "A. Roe. 2001. Oxen on the hill. Hill Press.", b: "B. Poe. 2002. Hay in the barn. Barn Press.", c: "C. Loe. 2003. Rain on the field. Field Press.")\n#let no(k) = works.keys().position(x => x == k) + 1\n#let see(k) = [[#link(label("w-" + k), str(no(k)))]]\n'
WL = [r"\bibitem", r"\cite{ref1}", r"\cite{ref3}"]
def works(name, entry, title="#heading(numbering: none)[References]"):
    case("works-" + name, "Oxen #see(\"a\") and rain #see(\"c\").\n" + title + "\n#for (i, (k, w)) in works.pairs().enumerate() {" + entry + "}", [(r"\bibitem", 3)] + WL[1:], [r"\begin{enumerate}"], head=W)
works("grid", '[#grid(columns: (2em, 1fr), [[#(i + 1)]], w)#label("w-" + k)]')
works("grid-in", 'grid(columns: (2em, 1fr), [[#(i + 1)]], [#w#label("w-" + k)])')
works("par", '[[#(i + 1)] #w#label("w-" + k)\n\n]')
works("block", '[#block(spacing: 6pt)[[#(i + 1)] #w]#label("w-" + k)]')
works("hang", '[#par(hanging-indent: 2em)[[#(i + 1)] #w]#label("w-" + k)]')
works("word", '[#grid(columns: (2em, 1fr), [[#(i + 1)]], w)#label("w-" + k)]', "= Literature")
case("works-table", 'Oxen #see("a") and rain #see("c").\n#heading(numbering: none)[References]\n#table(columns: (2em, 1fr), stroke: none, ..works.pairs().enumerate().map(((i, (k, w))) => ([[#(i + 1)]], [#w#label("w-" + k)])).flatten())', [(r"\bibitem", 3)], head=W)

# Where the appendix begins.
AP = '#set heading(numbering: "1.1")\n#let ap(w: [Appendix], body) = { set heading(numbering: "A.1", supplement: w); counter(heading).update(0); body }\n'
AE = "= Fields\nx\n#ap[\n= Maps <m>\ny\n== Small\nz\n= Lists\nz\n]\nSee @m."
AW = [(r"\append", 1), r"\section{Maps}", r"\section{Lists}"]
for n, r in dict(smallcaps="#show heading.where(level: 1): smallcaps", upper="#show heading.where(level: 1): upper", text="#show heading: set text(blue)", centre="#show heading.where(level: 1): it => align(center, it)",
                 block="#show heading.where(level: 1): it => block(width: 100%)[#counter(heading).display() #h(1em) #it.body]",
                 breaks="#show heading.where(level: 1): it => { pagebreak(weak: true); it }", twice="#show heading: smallcaps\n#show heading: set text(red)").items():
    case("app-" + n, AE, AW, [r"\setcounter{section}"], head=AP + r)
case("app-func", "= Fields\nx\n#counter(heading).update(0)\n#set heading(numbering: (..n) => if n.pos().len() == 1 [Appendix #numbering(\"A\", ..n):] else { numbering(\"A.1\", ..n) })\n= Maps\ny\n= Lists\nz", AW, [r"\setcounter{section}", "Appendix A"], head='#set heading(numbering: "1")')
ZH = '#set text(lang: "zh")\n'
case("app-zh", "= 田\nx\n#counter(heading).update(0)\n#set heading(numbering: (..n) => [附录#numbering(\"A\", ..n)])\n= 地图\ny\n= 清单\nz", [(r"\append", 1), r"\section{地图}", r"\section{清单}"], ["附录A"], head=ZH + '#set heading(numbering: "1")')
case("app-zh-shown", "= 田\nx\n#counter(heading).update(0)\n#set heading(numbering: (..n) => [附录 #numbering(\"A\", ..n)])\n= 地图\ny", [(r"\append", 1), r"\section{地图}"], [r"\section{附录"], head=ZH + '#set heading(numbering: "1")\n#show heading.where(level: 1): it => align(center)[#counter(heading).display(it.numbering) #it.body]')
case("num-zh", "= 田\nx\n= 雨\ny", [r"\section{田}", r"\section{雨}"], ["第二章"], head=ZH + '#set heading(numbering: n => [第#numbering("一", n)章])\n#show heading.where(level: 1): it => align(center)[#counter(heading).display(it.numbering) #it.body]')
case("num-zh-arabic", "= 田\nx\n= 雨\ny", [r"\section{田}", r"\section{雨}"], ["第 2", "第2"], head=ZH + '#set heading(numbering: n => [第 #n 章])\n#show heading.where(level: 1): it => align(center)[#counter(heading).display(it.numbering)#h(1em)#it.body]')
case("num-typed-zh", "#heading(numbering: none)[附录A 地图]\ny\n#heading(numbering: none)[附录B 清单]\nz", ["附录A 地图"], head=ZH)
for lang, a, b in (("pt", "Apêndice", "Anexo"), ("en", "Appendix", "Annex"), ("es", "Apéndice", "Anexo")):
    case("annex-" + lang, f"= Fields\nx\n#ap(w: [{a}])[= Maps <m>\ny\n]\n#ap(w: [{b}])[= Rules <r>\ny\n]\nSee @m and @r.", [(r"\renewcommand{\appendixname}{" + b + "}", 1), r"\section{Rules}"], head=AP + f'#set text(lang: "{lang}")')
case("annex-only", "= Fields\nx\n#ap(w: [Annex])[= Maps <m>\ny\n= Lists\nz\n]\nSee @m.", [(r"\renewcommand{\appendixname}{Annex}", 1)], head=AP)
case("annex-none", "= Fields\nx\n#ap[= Maps <m>\ny\n= Lists\nz\n]\nSee @m.", [(r"\append", 1)], [r"\appendixname}{"], head=AP)

# What a rule calls a statement.
TH = '#let st(kind, body, name: none) = figure(body, kind: "thm", supplement: [#kind], numbering: "1", caption: name)\n'
def th(name, words, look, want, body=None, lang="en", lack=()):
    case("thm-" + name, body or '#st("theorem")[Oxen graze.]\n#st("lemma", name: [Rain])[Hay dries.]\n#st("proof")[It is clear.]', want, lack,
         head=f'#set text(lang: "{lang}")\n{TH}#let say = (theorem: "{words[0]}", lemma: "{words[1]}", proof: "{words[2]}")\n#show figure.where(kind: "thm"): it => {{ let w = say.at(it.supplement.text); {look} }}')
LK = {
    "bold": 'block(width: 100%, align(left)[*#w#if w != say.proof [ #it.counter.display()]*#if it.caption != none [ (#it.caption.body)]*.* #it.body])',
    "emph": 'block(width: 100%, align(left)[#if w == say.proof [_#w._] else [*#w #it.counter.display().*#if it.caption != none [ _(#it.caption.body)_]] #emph(it.body)])',
    "caps": 'block(width: 100%, align(left)[#smallcaps[*#w*] #if w != say.proof [*#it.counter.display()*]: #it.body])',
    "box": 'block(width: 100%, inset: 8pt, fill: luma(240), align(left)[*#w #if w != say.proof { it.counter.display() }.* #it.body])',
}
for look, l in LK.items():
    th("fr-" + look, ("Théorème", "Lemme", "Preuve"), l, ["{Théorème}", "{Lemme}", "Preuve"], lang="fr", lack=["{theorem}{theorem}", "{theorem}{Theorem}"])
    th("de-" + look, ("Satz", "Hilfssatz", "Beweis"), l, ["{Satz}", "{Hilfssatz}"], lang="de", lack=["{theorem}{theorem}"])
    th("en-" + look, ("Theorem", "Lemma", "Proof"), l, ["{Theorem}", "{Lemma}", r"\begin{proof}"], lack=["{theorem}{theorem}", "[Proof]", "{lemma}{lemma}"])
for look in LK:
    C["thm-en-" + look][1][:2] = [r"\begin{theorem}", r"\begin{lemma}"]  # llncs has both
RM = '#let remark(b) = figure(b, kind: "remark", supplement: [Remark], numbering: "1")\n'
case("thm-bare", "#remark[Hay dries.]\n\n#remark[Hay burns.]", [r"theorem*{remark"], head=RM + '#show figure.where(kind: "remark"): it => block(width: 100%, align(left)[_Remark._ #it.body])', lack=["Remark 1"])
case("thm-not-bare", "#remark[Hay dries.]\n\n#remark[Hay burns.]", [(r"\begin{remark}", 2)], [r"\newtheorem*{remark}"], head=RM + '#show figure.where(kind: "remark"): it => block(width: 100%, align(left)[*Remark #it.counter.display().* #it.body])')

# Lines that a rule sets around a figure.
F = '#let box-of(c) = rect(width: 3cm, height: 1cm, fill: c)\n'
T2 = "table(columns: 2, [north], [12], [south], [14])"
def fig(name, rule, want, lack=(), body=None):
    case("fig-" + name, body or f"#figure(caption: [The north field.], box-of(red)) <f>\n\n#figure(caption: [Its weights.], {T2})\nSee @f.", list(want) + [("The north field.", 1), ("Its weights.", 1), ("north & 12", 1)], lack, head=F + "#show figure: it => " + rule)
SRC = ("Source: own work.", 2)
fig("below", "block[#it.body #it.caption #block[Source: own work.]]", [SRC])
fig("above", "block[#it.caption #it.body #block[Source: own work.]]", [SRC])
fig("left", "block[#it.caption #it.body #align(left, text(8pt)[Source: own work.])]", [SRC])
fig("it", "{ it; align(center, text(8pt)[Source: own work.]) }", [SRC])
fig("grid", "grid(columns: 1, row-gutter: 6pt, it.caption, it.body, [Source: own work.])", [SRC])
fig("none", "block[#it.body #v(4pt) #it.caption]", [], ["Source"])
fig("own-caption", "block[#it.body #block[*#it.supplement #it.counter.display(it.numbering)* #it.caption.body]]", [], [r"\footnotesize Figure", "Figure 1"])
fig("bar", "block[#it.body #block[#it.supplement #it.counter.display() | #it.caption.body]]", [], [" | "])
fig("two-lines", "block[#it.body #block[#smallcaps[#it.supplement #it.counter.display()]] #block[#it.caption.body]]", [])
fig("frame", "block(stroke: 1pt, inset: 6pt)[#it.body #it.caption]", [])
fig("note-words", "block[#it.caption #it.body Note: weights in kg, by hand.]", [("Note: weights in kg, by hand.", 2)])

# Rules for citations and references.
BIB = '#let bib = bytes("@book{a, title={Oxen}, author={Roe, Ann}, publisher={Hill}, year={2001}}")\n'
case("ref-words", "Oxen. @a\n#bibliography(bib)", ["Source:", r"\cite{a}"], head=BIB + '#show ref: it => if it.element == none [(Source: #cite(it.target))] else { it }')
case("ref-colour", "Oxen @a graze.\n#bibliography(bib)", [r"\cite{a}"], ["Source"], head=BIB + "#show ref: set text(blue)\n#show cite: set text(blue)")
case("ref-caption", "#figure(rect[x], caption: [Oxen. @a])\n#bibliography(bib)", [r"from~\cite{a}"], head=BIB + '#show figure: it => { show ref: r => [(from #cite(r.target))]; it }')


def main():
    out, binary = os.path.abspath(sys.argv[1]), sys.argv[2]
    only = re.compile(sys.argv[3] if len(sys.argv) > 3 else ".")
    journals = (sys.argv[4] if len(sys.argv) > 4 else ALL).split()
    good = total = 0
    for name, (source, want, lack) in C.items():
        if not only.search(name):
            continue
        for journal in journals:
            work = f"{out}/{name}/{journal}"
            os.makedirs(work, exist_ok=True)
            with open(f"{work}/paper.typ", "w") as f:
                f.write(source)
            done = subprocess.run([binary, "export", f"{work}/paper.typ", "-j", journal, "--force", "-o", f"{work}/out"], capture_output=True, text=True)
            total += 1
            path, bad = f"{work}/out/paper.tex", []
            if done.returncode or not os.path.exists(path):
                bad = [(done.stderr or done.stdout).strip()[-200:]]
            else:
                with open(path) as f:
                    tex = re.sub(r"(?m)^\s*%.*$", "", f.read())
                tex = re.sub(r"\s+", " ", tex.replace("~", " "))
                for w in want:
                    w, n = w if isinstance(w, tuple) else (w, 0)
                    have = tex.count(w.replace("~", " "))
                    if have != n if n else not have:
                        bad.append(f"{w!r}: {have}")
                bad += [f"has {w!r}" for w in lack if w in tex]
            good += not bad
            if bad:
                print(f"{name} {journal}: " + "; ".join(bad))
    print(f"{good} of {total}")


if __name__ == "__main__":
    main()
