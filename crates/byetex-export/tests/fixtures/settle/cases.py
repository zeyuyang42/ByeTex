"""Papers that ask Typst about themselves: counters, states, queries, places.

  python cases.py DIR      writes DIR/<name>/paper.typ, one folder each"""
import os,sys
HEAD='#align(center)[#text(17pt)[*A Paper on Quiet Oxen*]\\ Ada Smith]\n\n*Abstract.* We count the oxen that stand still.\n\n'
BODY='''= Introduction <s1>
Oxen stand on the hill in the evening and look at the river for a long time.

== Hills <s11>
A hill is higher than the field around it, as anybody can see.

== Rivers <s12>
A river runs along the field and turns at the mill.

=== Banks <s121>
The bank is made of clay and of roots.

= Methods <s2>
We counted every ox twice, once in the morning.

$ n = a + b $ <e1>

#figure(rect(width: 4cm, height: 2cm), caption: [The hill at noon.]) <f1>

== Counting <s21>
We used a pencil.

$ m = n^2 $ <e2>

#figure(table(columns: 2, [Hill], [Oxen], [North], [12], [South], [17]), caption: [Oxen by hill.]) <t1>

= Results <s3>
There were 29 oxen in all.

#figure(rect(width: 3cm, height: 2cm), caption: [The hill at dusk.]) <f2>

== More counts <s31>
And one more came later.
'''
C={}
def add(name,rules="",before="",after="",body=BODY,head=HEAD): C[name]=rules+"\n"+head+before+body+after
N='#set heading(numbering: "1.1")\n#set math.equation(numbering: "(1)")\n'
R='\nSee @s12, @s121, @f1, @f2, @t1, @e1 and @e2.\n'
add("head-at",N+'''#show heading.where(level: 2): it => block[#context numbering("A.", counter(heading).get().at(1)) #it.body]
#show heading.where(level: 3): it => block[#context numbering("1)", counter(heading).get().at(2)) #it.body]''',after=R)
add("head-slice",N+'#show heading.where(level: 2): it => block[#context counter(heading).get().slice(0, 2).map(str).join("–") #h(.5em) #it.body]',after=R)
add("head-loc",N+'#show heading: it => block[#numbering(it.numbering, ..counter(heading).at(it.location())) | #it.body]',after=R)
add("head-context",N+'#show heading.where(level: 2): it => context { let c = counter(heading).get(); block[§ #c.at(0).#c.at(1) — #it.body] }',after=R)
add("head-destruct",N+'#show heading.where(level: 2): it => context { let (a, b) = counter(heading).get(); block[#a:#b #it.body] }',after=R)
add("head-assert",N+'#show heading.where(level: 2): it => context { assert(counter(heading).get().len() == 2, message: "two numbers"); it }',after=R)
add("head-parent",N+'#show heading.where(level: 2): it => { it; context { let up = query(selector(heading.where(level: 1)).before(here())).last(); text(8pt)[Part of #up.body.] } }',after=R)
add("head-first-after",N+'#show heading.where(level: 1): it => { it; context { let next = query(selector(heading.where(level: 2)).after(here())).first(); text(8pt)[First comes #next.body.] } }',after=R)
add("head-state",'#let ch = state("ch", ())\n#show heading.where(level: 1): it => { ch.update(c => c + (it.body,)); it }\n#show heading.where(level: 2): it => block[#context ch.get().last(): #it.body]')
add("eq-chapter",'#set heading(numbering: "1.1")\n#set math.equation(numbering: n => context { let h = counter(heading).get(); [(#h.at(0).#n)] })',after='\nSee @s12 and @f1.\n')
add("eq-section",'#set heading(numbering: "1.1")\n#set math.equation(numbering: n => numbering("(1.1)", counter(heading).get().first(), n))',after=R)
add("fig-chapter",N+'#set figure(numbering: n => numbering("1.1", counter(heading).get().at(0), n))\n#show heading.where(level: 1): it => { counter(figure.where(kind: image)).update(0); it }',after=R)
add("cap-context",N+'#show figure.caption: it => context [*#it.supplement #it.counter.display(it.numbering)* – #it.body]',after=R)
add("cap-count",N+'#show figure.caption: it => context { let n = counter(figure.where(kind: it.kind)).get().first(); [#it.supplement #n of #counter(figure.where(kind: it.kind)).final().first(): #it.body] }',after=R)
THM='#let thm(name, body) = figure(kind: "thm", supplement: [Theorem], numbering: "1", block(width: 100%, align(left)[*Theorem #context { counter(heading).get().at(0) }.#context counter(figure.where(kind: "thm")).get().at(0) (#name).* #body]))\n#show figure.where(kind: "thm"): it => it.body\n'
add("thm-figure",N+THM,after='\n#thm[Oxen][Every ox stands.] <th1>\n\n== Late <late>\n\n#thm[Yaks][Every yak walks.]\n'+R)
add("thm-counter",N+'#let c = counter("thm")\n#let thm(body) = { c.step(level: 2); block[*Claim #context { let v = c.get(); [#v.at(0).#v.at(1)] }.* _#body _] }\n#show heading.where(level: 1): it => { c.step(); it }\n',after='\n#thm[Every ox stands.]\n\n#thm[Every yak walks.]\n'+R)
add("ref-element",N+'#show ref: it => { let el = it.element; if el != none and el.func() == math.equation { link(el.location(), [formula #numbering("(1)", counter(math.equation).at(el.location()).at(0))]) } else if el != none and el.func() == heading { [part #numbering("1.1", ..counter(heading).at(el.location()))] } else { it } }',after=R)
add("ref-query",N+'#let sec(l) = context { let h = query(l).first(); link(h.location())[“#h.body” (Section #numbering("1.1", ..counter(heading).at(h.location())))] }',after='\nSee #sec(<s12>) and #sec(<s121>).\n'+R)
add("ref-late",N+'#let sec(l) = context { query(l).at(0).body }',before='First we meet #sec(<s31>) and #sec(<s12>).\n\n',after=R)
add("ref-example",N+'#let ex-c = counter("ex")\n#let ex(l, body) = { ex-c.step(); [#block[(#context ex-c.get().first()) #body] #label(l)] }\n#let exref(l) = context [(#ex-c.at(label(l)).first())]\n',before='As #exref("b") shows, oxen talk.\n\n',after='\n#ex("a")[The ox talks.]\n\n#ex("b")[The ox sings.]\n\nBoth #exref("a") and #exref("b") are fine.\n')
add("totals",N,before='This paper has #context counter(figure.where(kind: image)).final().first() figures, #context counter(figure.where(kind: table)).final().first() table, #context counter(math.equation).final().at(0) formulas and #context query(heading.where(level: 1)).len() parts.\n\n',after=R)
add("totals-label",N,before='It ends with number #context counter("ox").at(<end>).first().\n\n',after='\n#counter("ox").step() #counter("ox").step() Done. #metadata("x") <end>\n'+R)
add("list-of-figures",N,after='\n= Pictures\n\n#context for f in query(figure.where(kind: image)) [- #f.supplement #numbering("1", ..f.counter.at(f.location())): #f.caption.body\n]\n'+R)
add("contents",N+'#show outline.entry.where(level: 1): it => { let l = it.element.location(); strong(it) }',before='#outline(depth: 2)\n\n',after=R)
add("contents-own",N,before='#context { let hs = query(heading.where(level: 1)); let last = hs.last(); [The parts are #hs.map(h => h.body).slice(0, -1).join(", ") and #last.body.] }\n\n',after=R)
add("endnotes",N+'#let notes = state("notes", ())\n#let en(b) = { notes.update(n => n + (b,)); context super(str(notes.get().len())) }\n',before='Oxen eat grass#en[It is green.] and hay#en[It is dry.] all day.\n\n',after='\n= Notes\n\n#context for (i, n) in notes.final().enumerate() [#(i + 1). #n\n\n]\n')
add("acronyms",N+'#let seen = state("seen", (:))\n#let full = (NOA: "number of oxen in the area", POE: "presence of evening")\n#let ac(k) = { context { if k in seen.get() { k } else [#full.at(k) (#k)] }; seen.update(s => { s.insert(k, true); s }) }\n',before='The #ac("NOA") and the #ac("POE") matter. The #ac("NOA") matters more.\n\n',after='\n#context { let used = seen.final(); [We used #used.len() short forms, the first is #used.keys().first().] }\n')
add("glossary",N+'#let term(k, d) = [#metadata((key: k, text: d)) <term>#emph(k)]\n',before='An #term("ox", "a large animal") stands by a #term("mill", "a house that grinds").\n\n',after='\n= Words\n\n#context for t in query(<term>).map(m => m.value).sorted(key: t => t.key) [/ #t.key: #t.text\n]\n')
add("appendix-state",'#let app = state("app", false)\n#set heading(numbering: (..n) => context if app.get() { "App. " + numbering("A.1", ..n) } else { numbering("1.1", ..n) })\n',after='\n#app.update(true)\n#counter(heading).update(0)\n\n= Raw counts\n\nTwelve and seventeen.\n\n== Pencils\n\nThree.\n')
add("page-odd",N+'#show heading.where(level: 1): it => { it; context { let side = ("left", "right").at(calc.rem(here().page(), 2)); if side == "left" { v(1pt) } } }',after=R)
add("page-first-heading",N+'''#set page(header: context { let hs = query(heading.where(level: 1)).filter(h => h.location().page() == here().page()); if hs.len() > 0 { emph(hs.first().body) } })''',after=R)
add("page-query",N+'#let here-head() = context { let hs = query(heading).filter(h => h.location().page() == here().page()); hs.first().body }\n',after='\n#pagebreak()\n\n= Late part\n\nWe are now in #here-head().\n\n#pagebreak()\n\n= Last part\n\nAnd now in #here-head().\n')
add("page-ref",N+'#let pg(l) = context locate(l).page()\n',after='\n#pagebreak()\n\n= Late part <late>\n\nMore on page #pg(<s1>) and on page #pg(<late>).\n')
add("page-array",N,after='\n#pagebreak()\n\n= Late part\n\nThe mark here is #context ("alpha", "beta", "gamma").at(here().page() - 1).\n\n#pagebreak()\n\nThen it is #context { let marks = ("two": "beta", "three": "gamma"); marks.at(("", "", "two", "three").at(here().page())) }.\n')
add("page-place",N,after='\nThe word stands #context { let y = here().position().y; if y > 5cm [low] else [high] } on the page and #context { let d = locate(<s2>).position().y - locate(<s1>).position().y; assert(d > 0pt); [far from the start] }.\n')
add("page-ratio",N,after='\n#v(3cm)\nWe are #context { let y = here().position().y; [at #calc.round(100 / (y / 1cm) * 0 + 7) marks] } down.\n')
add("measure",N+'#let fit(b) = context { let s = measure(b); assert(s.width > 0pt); if s.width > 5cm { block(b) } else { box(b) } }\n#show heading.where(level: 2): it => fit(it.body + [ no. ] + counter(heading).display())',after='\nA #fit[small thing] here.\n'+R)
add("measure-counter",N+'#show heading.where(level: 2): it => layout(size => { let b = [#context counter(heading).get().at(1)/ #it.body]; let h = measure(width: size.width, b).height; block(height: h, b) })',after=R)
add("cells",N+'#let rn = counter("row")\n#let r() = { rn.step(); context rn.get().first() }\n',after='\n#figure(table(columns: 3, [No.], [Ox], [Age], r(), [Anna], [4], r(), [Bert], [5], r(), [Carl], [6]), caption: [Oxen by age.]) <t2>\n\nThere are #context rn.final().first() rows in @t2.\n')
add("panels",N+'#let pc = counter("panel")\n#let panel(b, c) = { pc.step(); stack(spacing: 4pt, b, [(#context numbering("a", pc.get().last())) #c]) }\n',after='\n#figure(grid(columns: 2, gutter: 1em, panel(rect(width: 2cm, height: 1cm), [Morning]), panel(rect(width: 2cm, height: 1cm), [Evening])), caption: [Two hills.]) <f3>\n'+R)
add("lines",N+'#let ln = counter("ln")\n#let algo(..l) = { ln.update(0); figure(kind: "algorithm", supplement: [Algorithm], align(left, stack(spacing: 5pt, ..l.pos().map(x => [#ln.step()#context ln.get().at(0): #x]))), caption: [Counting.]) }\n',after='\n#algo[Take a pencil.][Count the oxen.][Write it down.]\n')
add("unnumbered-eq",N+'#show math.equation.where(block: true): it => { if it.has("label") { it } else { counter(math.equation).update(n => n - 1); math.equation(block: true, numbering: none, it.body) } }\n' if False else N,after='\n$ k = 1 $\n\nThe last number was #context counter(math.equation).get().first().\n'+R)
add("words",N+'#let count = state("wc", 0)\n#show regex("\\\\box\\\\w*\\\\b"): it => { count.update(c => c + 1); it }\n',after='\nWe wrote it #context { let n = count.final(); assert(type(n) == int); if n > 1 [often] else [seldom] }.\n')
add("header-chapter",N+'#set page(header: context { let e = query(selector(heading.where(level: 1)).before(here())); if e.len() == 0 { [Start] } else { e.last().body } }, footer: context [#counter(page).display() of #counter(page).final().first()])',after=R)
add("intro-map",N,before='',after=R,body=BODY.replace('for a long time.','for a long time. The rest is as follows: #context { let h = query(heading.where(level: 1)).slice(1); h.map(x => [Section #numbering("1", ..counter(heading).at(x.location())) (#x.body)]).join("; ") }.'))
add("state-at",N+'#let place = state("place", "barn")\n',before='At the end it is the #context place.final(), at the methods the #context place.at(<s2>).\n\n',after='\n#place.update("mill")\nNow it is the #context place.get().\n')
add("lang-de",'#set text(lang: "de")\n'+N+'#show heading.where(level: 2): it => block[#context [Teil #counter(heading).get().at(1)] : #it.body]',after=R)
add("args",'''#let paper(title: none, authors: (), abstract: [], doc) = {
  set heading(numbering: "1.1")
  show heading.where(level: 2): it => block(text(style: "italic")[#context numbering("A.", counter(heading).get().at(1)) #it.body])
  align(center)[#text(17pt, title) \\ #authors.map(a => a.name).join(", ")]
  [*Abstract.* #abstract]
  context [Parts: #query(heading.where(level: 1)).map(h => h.body).join(", ").]
  doc
}
#show: paper.with(title: [A Paper on Quiet Oxen], authors: ((name: "Ada Smith"),), abstract: [We count the oxen that stand still. See #context query(heading).first().body.])
''',head="",after='\nSee @s12.\n')
if __name__=="__main__":
    for k,v in C.items():
        os.makedirs(f"{sys.argv[1]}/{k}",exist_ok=True); open(f"{sys.argv[1]}/{k}/paper.typ","w").write(v)
