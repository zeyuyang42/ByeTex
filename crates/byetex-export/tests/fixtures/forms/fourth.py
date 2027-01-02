"""A fourth set, written after the third one passed. Run like cases.py."""
import cases
from cases import case

cases.C.clear()
E = "Salt was boiled on the shore in flat iron pans, and the smoke could be seen from the islands. "
G = "Das Salz wurde am Ufer in flachen Pfannen gesotten, und den Rauch sah man bis auf die Inseln. "
F = "Le sel était cuit sur la rive dans des poêles plates, et la fumée se voyait depuis les îles. "
PT = "O sal era fervido na margem em panelas planas, e o fumo via-se das ilhas. "


def top(title, name, lang="en", extra=""):
    return f'''#let paper(title: none, author: none, body) = {{
  set page(width: 21cm, height: 29.7cm, margin: (x: 2.8cm, y: 3cm), numbering: "1")
  set text(size: 10pt, lang: "{lang}")
  {extra}
  align(center)[#text(1.6em, weight: 700, title) \\ #v(0.4em) #author]
  v(1em)
  body
}}
#show: paper.with(title: [{title}], author: [{name}])
'''


EN, DE, FR, POR = top("Salt on the Shore", "Tom Reed"), top("Salz am Ufer", "Tim Ried", "de"), top("Le sel de la rive", "Tom Roseau", "fr"), top("O sal da margem", "Tomé Reis", "pt")
A, B2 = 'image("a.svg", width: 100%)', 'image("b.svg", width: 100%)'
A, B2 = "rect(width: 100%, height: 28mm, fill: silver)", "polygon.regular(size: 26mm, vertices: 7, fill: navy)"

# steps
case("fs-raw", f'= Work\n{E}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Boiling], align(left, grid(columns: (auto, auto), column-gutter: 1em, row-gutter: .6em, ..range(1, 5).zip(([*while* water $w > 0$ *do*], [#h(1.5em) boil], [*end while*], [*return* salt])).map(((n, t)) => (text(0.8em)[#n], t)).flatten())))', [r"algorithmic\}\[1\]", r"boil", r"\\Return salt|\\textbf\{return\} salt"], [r"\\Comment\{"], head=EN)
case("fs-french", f'= Travail\n{F}\n#figure(kind: "algorithme", supplement: [Algorithme], caption: [Cuisson], table(columns: 2, stroke: none, align: left, [1], [*Entrée :* eau $w$], [2], [*tant que* $w > 0$ *faire*], [3], [#h(1em)$w <- w - 1$], [4], [*fin*], [5], [*retourner* sel]))', [r"algorithmic\}\[1\]", r"Algorithme", r"w - 1"], [r"\\Comment\{"], head=FR)
case("fs-two-counts", f'= Work\n{E}\n#figure(kind: "algorithm", supplement: [Algorithm], caption: [Boiling], grid(columns: (1.4em, 1fr, auto), align: (right, left, right), row-gutter: 4pt, column-gutter: 6pt, [1], [$w <- 10$], [#text(gray)[start]], [2], [*while* $w > 0$ *do*], [], [3], [#h(1em)$w <- w - 1$], [#text(gray)[boil]], [4], [*return*], []))', [r"algorithmic\}\[1\]", r"start", r"boil"], [r"textbf\{while\}[^\n]*\\Comment"], head=EN)
# pictures
case("fp-pt", f'= Dados\n{PT}\n#figure(grid(columns: (1fr, 1fr), gutter: 1em, align: horizon + center, {A}, {B2}), caption: [À esquerda, a margem; à direita, as ilhas.])', [r"figure\*"], [r"\\\\\[1ex\]"], ("ieee", "acm-sigconf"), head=POR)
case("fp-inline", f'= Data\n{E}\n#figure([#box(width: 40%, {A}) #h(2em) #box(width: 40%, {B2})], caption: [Shore on the left and islands on the right.])', [r"includegraphics"], [r"\\\\\[1ex\]"], ("ieee",), head=EN)
case("fp-labels-below", f'= Data\n{E}\n#figure(grid(columns: 2, column-gutter: 1em, row-gutter: .5em, {A}, {B2}, [(a) Shore], [(b) Islands]), caption: [Two views.]) <v>\nSee @v (a).', [r"Shore", r"Islands"], [], ("ieee", "lncs", "elsevier"), head=EN)
case("fp-table-of-pictures", f'= Data\n{E}\n#figure(table(columns: (auto, 1fr, 1fr), align: center + horizon, table.header([], [Raw], [Boiled]), [North], [#box({B2})], [#box({B2})], [South], [#box({B2})], [#box({B2})]), caption: [Salt.])', [r"Raw|includegraphics", ], [r"width=\\linewidth"], ("ieee", "lncs"), head=EN)
# notes
case("fn-pt", f'= Direito\n{PT}#footnote[Reis, _O sal_, p. 4.] {PT}#footnote[Reis, op. cit., nota 1, p. 9.]', [r"nota[~ ]1"], [], ("elsevier", "ieee"), head=POR)
case("fn-title", f'= Law\n{E}#footnote[Reed, _Salt_, 4.] {E}#footnote[Reed, supra note 1, at 9.]', [r"footnote\{Reed, \\emph\{Salt\}", r"supra note[~ ]1"], [], ("elsevier", "ieee", "lncs", "acm-sigconf"), head='#align(center)[#text(1.6em)[*Salt on the Shore*#footnote(numbering: "*")[Read in part at the Salt Society.]] \\ Tom Reed]\n#counter(footnote).update(0)\n')
# statements
case("ft-rq", f'= Questions\n{E}\n\n#block(inset: (left: 1em))[*RQ1.* Who boiled the salt?\n\n*RQ2.* Who bought it?]\n\n{E}', [r"Who boiled the salt\?", r"Who bought it\?"], [r"boiled the salt\? *\\textbf"], head=EN)
case("ft-conj", f'= Ideas\n{E}\n\n#block[*Conjecture 1.* Salt lasts.\n\n*Conjecture 2.* Smoke does not.\n\nThis second one is weak.]\n\n{E}', [r"(?s)Salt lasts\.\s*\\end\{", r"(?s)Smoke does not\.\s*(This second one is weak\.\s*)?\\end\{"], [], head=EN)
case("ft-box-qed", f'= Main\n*Theorem 1* (Reed). _Salt lasts._\n\n*Proof.* It is in the pan. #h(1fr) #box(width: 6pt, height: 6pt, stroke: 0.5pt)\n\n{E}', [r"(?s)in the pan\.\s*\\(end|qed)"], [r"includegraphics"], head=EN)
case("ft-german-proof", f'= Kern\n*Satz 1.* _Salz bleibt._\n\n_Beweis._ Es liegt in der Pfanne. #h(1fr) q. e. d.\n\n{G}', [r"q\.\s*e\.\s*d\."], [r"square"], head=DE)
# quotations
Q = "We boiled all night, and in the morning there was salt in our hair and in the bread, and nobody minded."
case("fq-attrib", f'= Voices\n{E}\n\n#quote(block: true, attribution: [Woman, 77])[{Q}]\n\n{E}', [r"(?s)\\begin\{quot.*Woman, 77"], [], head=EN)
case("fq-right", f'= Voices\n{E}\n\n#pad(x: 1.5em)[{Q}\n#align(right)[--- Woman, 77]]\n\n{E}', [r"(?s)\\begin\{quot.*Woman, 77"], [], head=EN)
case("fq-grid", f'= Voices\n{E}\n\n#grid(columns: (1.5cm, 1fr, 1.5cm), [], [{Q}], [])\n\n{E}', [r"nobody minded"], [r"\\begin\{tabular"], head=EN)
case("fq-margin", f'= Stimmen\n{G}\n\n#block(inset: (left: 1cm, right: 1cm), above: 1.2em, below: 1.2em)[#set par(leading: 0.5em); #set text(0.9em); Wir haben die ganze Nacht gesotten, und am Morgen war Salz in den Haaren und im Brot. #footnote[Gespräch 3.]]\n\n{G}', [r"(?s)\\begin\{quot.*Gespräch 3"], [], head=DE)
# headings
P = "\n\n" + E * 3 + "\n\n"
case("fh-dash", f'*1 --- Introduction*{P}*2 --- The shore*{P}*3 --- Results*{P}', [r"\\section\*?\{[^\n]*The shore\}"], [], head=EN)
case("fh-func", f'#let sec(n, t) = block(above: 1.5em, below: 0.8em, text(12pt, weight: "bold")[#n #h(0.4em) #t])\n#let sub(n, t) = block(above: 1.2em, below: 0.6em, text(style: "italic")[#n #h(0.4em) #t])\n#sec("1", "Introduction"){P}#sec("2", "The shore"){P}#sub("2.1", "Pans"){P}#sub("2.2", "Smoke"){P}#sec("3", "Results"){P}', [r"\\section\*?\{The shore\}", r"\\subsection\*?\{Pans\}", r"\\subsection\*?\{Smoke\}"], [], head=EN)
case("fh-colour", f'#text(navy)[*1. Introduction*]{P}#text(navy)[*2. The shore*]{P}#text(navy)[*3. Results*]{P}', [r"\\section\*?\{[^\n]*The shore"], [], head=EN)
# examples
case("fx-num", f'#let c = counter("cex")\n#let gex(..ls) = {{ c.step(); block(inset: (left: 1em), grid(columns: (2.5em, 1fr), context c.display("(1)"), stack(spacing: 0.6em, ..ls.pos()))) }}\n= Data\n{E}\n#gex[Das Salz liegt.][the salt lies][‘The salt lies.’]\n#gex[Der Rauch steigt.][the smoke rises][‘The smoke rises.’]\n\n{E}', [r"Das Salz liegt", r"the smoke rises"], [], head=EN)
# papers that ask
N = '#set heading(numbering: "1.1")\n'
B = f"= Shore <m>\n{E}\n== Pans <s>\n{E}\n== Smoke <t>\n{E}\n= Results <r>\n{E}\n"
case("fa-index", N + '#show heading.where(level: 2): it => { let n = counter(heading).at(it.location()); let parent = query(heading.where(level: 1)).at(n.first() - 1); block[#n.map(str).join(".") #it.body (#parent.body)] }\n' + B, [r"Pans", r"Smoke", r"\\section\{Results\}"], [], head=EN)
case("fa-only-later", N + B + '#let marks = ("alpha", "beta", "gamma")\n#context { let l = counter(heading).get(); marks.at(l.at(0) + l.at(1, default: 0) - 1) } is the mark.', [r"beta is the mark"], [], head=EN)
case("fa-page-of", N + B + '#pagebreak()\n= End <z>\nThe shore is on page #context counter(page).at(<m>).first() of #context counter(page).final().first().', [r"page (1|\\pageref\{m\}) of (2|\\pageref)"], [], head=EN)
case("fa-numbered-fig", '#show figure.caption: it => context { let n = counter(heading).get().first(); let k = it.counter.get().first(); assert(n > 0); [*#it.supplement #n.#k* #it.body] }\n' + N + B + f'#figure({B2}, caption: [A heap.]) <h>\nSee @h.', [r"\\caption\{A heap\.?\}"], [], head=EN)
case("fa-between", N + B + '#context { let a = query(selector(heading).after(<m>).before(<r>)); assert(a.len() == 4, message: str(a.len())); [Four of them.] }', [r"Four of them\."], [], head=EN)
case("fa-numbers-eq", N + '#set math.equation(numbering: (..n) => context numbering("(1.a)", counter(heading).get().first(), ..n))\n' + B + '$ a = b $ <q1>\nSee @q1.', [r"\\begin\{equation\}", r"ref\{q1\}"], [], head=EN)
case("fa-outline-own", N + '#context { for h in query(heading.where(level: 1)) [#h.body #box(width: 1fr, repeat[.]) #h.location().page() \\ ] }\n' + B, [r"\\section\{Results\}"], [], head=EN)

if __name__ == "__main__":
    cases.main()
