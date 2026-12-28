# Each case: Typst source. Hqx = title of a heading, Tqx = body of a statement, Cqx = a caption,
# Rqx ... Zq = a reference. The number before (or between) must be the one on the original's page.
P='#align(center)[#text(17pt)[*A Paper on Things*]\\ Ada Smith]\n\n*Abstract.* We do it well.\n\n'
T='Some words stand here. Xend\n\n'
def H(n,t,l="",lev=1): return "="*lev+f" {t}"+(f" <{l}>" if l else "")+"\n\n"+T
def R(t,x): return f"Rq{t} {x} Zq. Xend\n\n"
FIG=lambda t,l="",k="image": f"#figure({'rect(width: 3cm)' if k=='image' else 'table(columns: 2)[a][b]'}, caption: [Cq{t}])"+(f" <{l}>" if l else "")+"\n\n"+T
ENV='''#let env(word) = (body, name: none) => figure(kind: "theorem", supplement: word, numbering: "1", {align(left)[*#word #context counter(figure.where(kind: "theorem")).display()#if name != none [ (#name)].* _#{body}_]})
#show figure.where(kind: "theorem"): it => it.body
#let theorem = env("Theorem")
#let lemma = env("Lemma")
'''
OWN='''#let own(word) = body => figure(kind: lower(word), supplement: word, numbering: "1", align(left)[*#word #context counter(figure.where(kind: lower(word))).display().* _#{body}_])
#show figure.where(kind: "theorem"): it => it.body
#show figure.where(kind: "lemma"): it => it.body
#let theorem = own("Theorem")
#let lemma = own("Lemma")
'''
HAND='''#let tc = counter("thm")
#let thm(word) = (body, name: none) => block(width: 100%)[#tc.step()*#word #context tc.display()#if name != none [ (#name)].* _#{body}_]
#let theorem = thm("Theorem")
#let lemma = thm("Lemma")
'''
SEC='''#let tc = counter("thm")
#show heading.where(level: 1): it => { tc.update(0); it }
#let env(word) = (body, name: none) => figure(kind: "theorem", supplement: word, numbering: n => numbering("NN", counter(heading).get().first(), n), align(left)[*#word #context numbering("NN", counter(heading).get().first(), counter(figure.where(kind: "theorem")).get().first()).* _#{body}_])
#show heading.where(level: 1): it => { counter(figure.where(kind: "theorem")).update(0); it }
#show figure.where(kind: "theorem"): it => it.body
#let theorem = env("Theorem")
#let lemma = env("Lemma")
'''
n=lambda s: f'#set heading(numbering: "{s}")\n'
def body(app="", pre="", nm=None):
    return H(0,"Hqa","a")+H(0,"Hqb","b")+H(0,"Hqc","c",2)+H(0,"Hqd","d",2)+R("a","@a")+R("b","@b")+R("d","@d")+R("e","@d[]")
APP=lambda s,sup="": f'#counter(heading).update(0)\n#set heading(numbering: {s}{sup})\n'+H(0,"Hqm","m")+H(0,"Hqn","n")+H(0,"Hqo","o",2)+R("m","@m")+R("n","@n[]")+R("o","@o")+R("p","@b")
S=', supplement: [Appendix]'
C={}
for k,s in dict(dot="1.",dotted="1.1",roman="I.",romanA="I.A.1",alpha="A.",sign="§1",sign2="§ 1.1",paren="1)").items(): C["h-"+k]=n(s)+body()
for k,s,x in [("A",'"A"',""),("A1",'"A.1"',S),("Adot",'"A.1."',S),("S1",'"S1"',S),("Sfn",'(..n) => "S" + n.pos().map(str).join(".")',S),
  ("wordfn",'(..n) => if n.pos().len() == 1 [Appendix #numbering("A", ..n)] else [#numbering("A.1", ..n)]',""),("nosp",'"A1"',S),("roman",'"I"',S),("plain",'"1.1"',S),("SI",'(..n) => "SI-" + n.pos().map(str).join(".")',S),("dash",'"A-1"',S),
  ("wordsup",'(..n) => if n.pos().len() == 1 [Appendix #numbering("A", ..n)] else [#numbering("A.1", ..n)]',", supplement: none"),("supp",'(..n) => "S" + numbering("1.1", ..n)',", supplement: [Supplementary Note]"),("late",'"A.1"',"")]:
    C["app-"+k]=n("1.1")+body()+APP(s,x)
C["app-anhang"]='#set text(lang: "de")\n'+n("1.1")+body()+APP('(..n) => "Anhang " + numbering("A.1", ..n)',', supplement: none')
C["app-after"]=n("1.")+body()+'#set heading(numbering: "A.1", supplement: [Appendix])\n#counter(heading).update(0)\n'+H(0,"Hqm","m")+H(0,"Hqo","o",2)+R("m","@m")+R("o","@o")+R("t","Appendix A")
C["app-noupdate"]=n("1.")+body()+'#set heading(numbering: (..n) => numbering("A.1", n.pos().first() - 2, ..n.pos().slice(1)), supplement: [Appendix])\n'+H(0,"Hqm","m")+H(0,"Hqn","n")+R("m","@m")+R("n","@n")
C["app-two"]=n("1.")+body()+APP('"A.1"',S)+'#counter(heading).update(0)\n#set heading(numbering: "S1.1", supplement: [Supplement])\n'+H(0,"Hqs","s")+H(0,"Hqt","t")+H(0,"Hqu","u",2)+R("s","@s")+R("t","@t")+R("u","@u")+R("v","@m")
C["app-func"]='''#let appendix(body) = { set heading(numbering: "A.1", supplement: [Appendix]); counter(heading).update(0); body }
'''+n("1.1")+body()+'#show: appendix\n'+H(0,"Hqm","m")+H(0,"Hqo","o",2)+R("m","@m")+R("o","@o")
C["app-typed"]=n("1.")+body()+'#set heading(numbering: none)\n= Appendix A: Hqm\n\n'+T+'= Appendix B: Hqn\n\n'+T+R("m","Appendix A")
C["app-back"]=n("1.")+H(0,"Hqa","a")+H(0,"Hqb","b")+'#set heading(numbering: "A")\n#counter(heading).update(0)\n'+H(0,"Hqm","m")+'#set heading(numbering: "1.")\n#counter(heading).update(2)\n'+H(0,"Hqc","c")+R("a","@a")+R("m","@m")+R("c","@c")
C["h-gap"]=n("1.")+H(0,"Hqa","a")+'#heading(numbering: none)[Hqx]\n\n'+T+H(0,"Hqb","b")+R("a","@a")+R("b","@b")
C["h-late"]='= Hqx\n\n'+T+n("1.")+H(0,"Hqa","a")+H(0,"Hqb","b")+R("a","@a")+R("b","@b")
C["h-from3"]=n("1.")+'#counter(heading).update(2)\n'+H(0,"Hqa","a")+H(0,"Hqb","b")+H(0,"Hqc","c",2)+R("a","@a")+R("c","@c")
C["h-zero"]=n("1.")+'#counter(heading).update(n => n - 1)\n'.replace("n => n - 1","0")+H(0,"Hqa","a")+H(0,"Hqb","b")+R("b","@b")
C["h-restart"]=n("1.")+H(0,"Hqa","a")+H(0,"Hqb","b")+'#counter(heading).update(0)\n'+H(0,"Hqc","c")+H(0,"Hqd","d")+R("b","@b")+R("d","@d")
C["h-chapter"]='#set heading(numbering: (..n) => "3." + n.pos().map(str).join("."))\n'+body()
C["h-chapter1"]=n("1.1")+'= Title of chapter\n\n#counter(heading).update(3)\n'+H(0,"Hqa","a",2)+H(0,"Hqb","b",2)+H(0,"Hqc","c",3)+R("a","@a")+R("c","@c")
C["h-part"]=n("I.1")+body()
for k,e in dict(env=ENV,own=OWN,hand=HAND,secdot=SEC.replace("NN","1.1"),secdash=SEC.replace("NN","1-1")).items():
    r=lambda t,x: "" if k=="hand" else R(t,x)
    l=lambda x: "" if k=="hand" else f" <{x}>"
    C["t-"+k]=e+n("1.")+H(0,"Hqa","a")+f'#theorem[Tqa is so.]{l("ta")}\n\n{T}#lemma[Tqb is so.]{l("tb")}\n\n{T}'+H(0,"Hqb","b")+f'#lemma[Tqc is so.]{l("tc")}\n\n{T}#theorem[Tqd is so.]{l("td")}\n\n{T}'+r("a","@ta")+r("d","@td")
A2='#counter(heading).update(0)\n#set heading(numbering: "A.1", supplement: [Appendix])\n'
C["t-secapp"]=SEC.replace('numbering("NN"','numbering(heading.numbering')+n("1.1")+H(0,"Hqa","a")+'#theorem[Tqa is so.] <ta>\n\n'+T+A2+H(0,"Hqm","m")+'#theorem[Tqm is so.] <tm>\n\n'+T+'#lemma[Tqn is so.] <tn>\n\n'+T+R("m","@tm")+R("n","@tn")
C["t-appA1"]=ENV+n("1.")+H(0,"Hqa","a")+'#theorem[Tqa is so.] <ta>\n\n'+T+A2+'#counter(figure.where(kind: "theorem")).update(0)\n#show figure.where(kind: "theorem"): set figure(numbering: "A1")\n'+H(0,"Hqm","m")+'#figure(kind: "theorem", supplement: [Theorem], numbering: n => "A." + str(n), align(left)[*Theorem A.#context counter(figure.where(kind: "theorem")).display("1").* _Tqm is so._]) <tm>\n\n'+T+R("a","@ta")+R("m","@tm")
RE='''#let restate(l, body) = block(width: 100%)[*Theorem #ref(l, supplement: none).* _#{body}_]
'''
two='#theorem[Tqa is so.] <ta>\n\n'+T+'#lemma[Tqb is so.] <tb>\n\n'+T+'#theorem[Tqc is so.] <tc>\n\n'+T
C["r-ref"]=ENV+RE+n("1.")+H(0,"Hqa","a")+two+A2+H(0,"Hqm","m")+'We restate it. Xend\n\n#restate(<ta>)[Tqr is so.]\n\n'+T+'#lemma[Tqs is new.] <ts>\n\n'+T+R("a","@ta")+R("s","@ts")
C["r-typed"]=ENV+n("1.")+H(0,"Hqa","a")+two+A2+H(0,"Hqm","m")+'*Theorem 1* (restated)*.* _Tqr is so._\n\n'+T+'*Theorem 3.* _Tqu is so._\n\n'+T+'#lemma[Tqs is new.] <ts>\n\n'+T+R("s","@ts")
C["r-number"]='''#let env(word) = (body, number: auto) => {figure(kind: "thm", supplement: word, numbering: "1", {align(left)[*#word #if number == auto { context counter(figure.where(kind: "thm")).display() } else { number }.* _#{body}_]})
  if number != auto { counter(figure.where(kind: "thm")).update(n => n - 1) }}
#show figure.where(kind: "thm"): it => it.body
#let theorem = env("Theorem")
#let lemma = env("Lemma")
'''+n("1.")+H(0,"Hqa","a")+'#[#theorem[Tqa is so.] <ta>]\n\n'+T+'#[#lemma[Tqb is so.] <tb>]\n\n'+T+'#[#theorem[Tqc is so.] <tc>]\n\n'+T+H(0,"Hqb","b")+'#theorem(number: ref(<ta>, supplement: none))[Tqr is so.]\n\n'+T+'#theorem(number: [2])[Tqu is so.]\n\n'+T+'#lemma[Tqs is new.]\n\n'+T
C["r-number"]=C["r-number"].replace("#[#theorem[Tqa is so.] <ta>]","#theorem[Tqa is so.]").replace("#[#lemma[Tqb is so.] <tb>]","#lemma[Tqb is so.]").replace("#[#theorem[Tqc is so.] <tc>]","#theorem[Tqc is so.]").replace("ref(<ta>, supplement: none)","[1]")
C["r-numref"]=C["r-number"].replace("*#word #if",'*#word #if').replace('#let theorem = env("Theorem")','#let theorem = env("Theorem")\n#let th(body, l) = [#figure(kind: "thm", supplement: "Theorem", numbering: "1", align(left)[*Theorem #context counter(figure.where(kind: "thm")).display().* _#{body}_])#label(l)]').replace("#theorem[Tqa is so.]",'#th([Tqa is so.], "ta")').replace("number: [1]","number: ref(<ta>, supplement: none)")
C["t-prime"]=ENV+n("1.")+H(0,"Hqa","a")+two+'#figure(kind: "theorem", supplement: [Theorem], numbering: n => [1′], align(left)[*Theorem 1′.* _Tqp is so._]) <tp>\n#counter(figure.where(kind: "theorem")).update(n => n - 1)\n\n'+T+'#theorem[Tqq is so.] <tq>\n\n'+T+R("p","@tp")+R("q","@tq")
C["t-letter"]=ENV+n("1.")+H(0,"Hqa","a")+'''#let main = figure.with(kind: "main", supplement: [Theorem], numbering: "A")
#show figure.where(kind: "main"): it => align(left)[*Theorem #it.counter.display(it.numbering).* _#{it.body}_]
#main[Tqm is so.] <tm>

'''+T+'#main[Tqn is so.] <tn>\n\n'+T+two+R("m","@tm")+R("n","@tn")+R("c","@tc")
C["t-typed"]=n("1.")+H(0,"Hqa","a")+'*Theorem 1.* _Tqa is so._\n\n'+T+'*Theorem 2* (Smith)*.* _Tqb is so._\n\n'+T+"*Theorem 2'.* _Tqc is so._\n\n"+T+'*Lemma 3.* _Tqd is so._\n\n'+T+'*Theorem A.* _Tqe is so._\n\n'+T+R("t","Theorem 2")
C["t-star"]=ENV+n("1.")+H(0,"Hqa","a")+'*Theorem* (Main)*.* _Tqx is so._\n\n'+T+'*Theorem.* _Tqy is so._\n\n'+T+two+R("a","@ta")
C["t-proof"]=ENV+n("1.")+H(0,"Hqa","a")+two+'_Proof of_ @ta. Pqa by magic. $square$\n\n'+T+R("a","@ta")
C["t-named"]=ENV+n("1.")+H(0,"Hqa","a")+'#theorem(name: [Smith])[Tqa is so.] <ta>\n\n'+T+'#lemma(name: [Lemma 5 of Jones])[Tqb is so.] <tb>\n\n'+T+R("a","@ta")+R("b","@tb")
C["t-ctheorems"]='''#import "@preview/ctheorems:VER": *
#show: thmrules
#let theorem = thmbox("theorem", "Theorem")
#let lemma = thmbox("theorem", "Lemma")
#let rem = thmplain("remark", "Remark", base: "theorem")
'''+n("1.1")+H(0,"Hqa","a")+'#theorem[Tqa is so.] <ta>\n\n'+T+'#lemma[Tqb is so.] <tb>\n\n'+T+'#rem[Tqr is so.] <tr>\n\n'+T+H(0,"Hqb","b")+'#theorem[Tqc is so.] <tc>\n\n'+T+R("a","@ta")+R("c","@tc")+A2+H(0,"Hqm","m")+'#theorem[Tqm is so.] <tm>\n\n'+T+R("m","@tm")
C["t-theorion"]='''#import "@preview/theorion:VER": *
#show: show-theorion
'''+n("1.1")+H(0,"Hqa","a")+'#theorem[Tqa is so.] <ta>\n\n'+T+'#lemma[Tqb is so.] <tb>\n\n'+T+H(0,"Hqb","b")+'#theorem[Tqc is so.] <tc>\n\n'+T+R("a","@ta")+R("c","@tc")
IT=lambda pre,cnt=True: '#counter(figure.where(kind: image)).update(0)\n#counter(figure.where(kind: table)).update(0)\n'*cnt+f'#set figure(numbering: {pre})\n'
main=H(0,"Hqa","a")+FIG("a","fa")+FIG("b","tb","table")+H(0,"Hqb","b")+FIG("c","fc")+FIG("d","td","table")
app=FIG("m","fm")+FIG("n","tn","table")+FIG("o","fo")+R("c","@fc")+R("m","@fm")+R("n","@tn")+R("o","@fo[]")
C["f-S1"]=n("1.")+main+A2.replace("A.1","S1")+IT('n => "S" + str(n)')+H(0,"Hqm","m")+app
C["f-Spat"]=n("1.")+main+IT('"S1"')+'#heading(numbering: none)[Supplement]\n\n'+app
C["f-A1"]=n("1.")+main+A2+IT('"A1"').replace('"A1"','n => "A" + str(n)')+H(0,"Hqm","m")+app
C["f-Adot"]=n("1.")+main+A2+IT('n => numbering("A.1", counter(heading).get().first(), n)')+H(0,"Hqm","m")+app
C["f-Areset"]=n("1.")+main+A2+'#show heading.where(level: 1): it => { counter(figure.where(kind: image)).update(0); counter(figure.where(kind: table)).update(0); it }\n'+IT('n => numbering("A.1", counter(heading).get().first(), n)')+H(0,"Hqm","m")+app+H(0,"Hqn","n")+FIG("p","fp")+FIG("q","tq","table")+R("p","@fp")
C["f-cont"]=n("1.")+main+A2+H(0,"Hqm","m")+app
C["f-restart"]=n("1.")+main+A2+IT('"1"')+H(0,"Hqm","m")+app
sec='#show heading.where(level: 1): it => { counter(figure.where(kind: image)).update(0); counter(figure.where(kind: table)).update(0); it }\n#set figure(numbering: n => numbering("1.1", counter(heading).get().first(), n))\n'
C["f-chap"]=n("1.")+sec+main+R("a","@fa")+R("c","@fc")+R("d","@td")
C["f-chapdash"]=n("1.")+sec.replace("1.1","1-1")+main+R("a","@fa")+R("c","@fc")
C["f-chapfix"]=n("1.")+'#set figure(numbering: n => "2." + str(n))\n'+main+R("a","@fa")+R("c","@fc")
C["f-ifigured"]='#import "@preview/i-figured:VER"\n#show heading: i-figured.reset-counters\n#show figure: i-figured.show-figure\n'+n("1.")+H(0,"Hqa","a")+FIG("a","fa")+FIG("b","tb","table")+H(0,"Hqb","b")+FIG("c","fc")+R("a","@fa")+R("b","@tb")+R("c","@fc")
C["f-from"]=n("1.")+'#counter(figure.where(kind: image)).update(3)\n'+main+R("a","@fa")+R("c","@fc")
C["f-roman"]=n("1.")+'#show figure.where(kind: table): set figure(numbering: "I")\n'+main+R("b","@tb")+R("d","@td")
C["f-ED"]=n("1.")+main+'#counter(figure.where(kind: image)).update(0)\n#show figure.where(kind: image): set figure(supplement: [Extended Data Fig.])\n'+FIG("m","fm")+R("m","@fm")
C["f-typed"]=n("1.")+main+A2+H(0,"Hqm","m")+'#figure(rect(width: 3cm), numbering: none, caption: [*Figure S1.* Cqm])\n\n'+T+'#figure(rect(width: 3cm), numbering: none, caption: [*Figure S2.* Cqn])\n\n'+T+R("m","Figure S2")
C["f-panels"]=n("1.")+main+'#import "@preview/subpar:VER"\n#subpar.grid(figure(rect(), caption: [Left]), <pa>, figure(rect(), caption: [Right]), <pb>, columns: 2, caption: [Cqm], label: <pm>)\n\n'+T+R("m","@pm")+R("p","@pb")
C["f-eqs"]=n("1.")+'#set math.equation(numbering: "(1)")\n'+H(0,"Hqa","a")+'$ x = 1 $ <ea>\n\n'+A2+'#counter(math.equation).update(0)\n#set math.equation(numbering: n => "(A" + str(n) + ")")\n'+H(0,"Hqm","m")+'$ y = 2 $ <em>\n\n'+T+R("a","@ea")+R("m","@em")
C["f-eqcont"]=n("1.")+'#set math.equation(numbering: "(1)")\n'+H(0,"Hqa","a")+'$ x = 1 $ <ea>\n\n'+A2+H(0,"Hqm","m")+'$ y = 2 $ <em>\n\n'+T+R("a","@ea")+R("m","@em")

C["f-supfig"]=n("1.")+main+'#counter(figure.where(kind: image)).update(0)\n#counter(figure.where(kind: table)).update(0)\n#show figure.where(kind: image): set figure(supplement: [Supplementary Figure])\n#show figure.where(kind: table): set figure(supplement: [Supplementary Table])\n'+FIG("m","fm")+FIG("n","tn","table")+R("m","@fm")+R("n","@tn")
C["f-nocap"]=n("1.")+main+'#figure(rect(width: 2cm))\n\n'+FIG("m","fm")+R("m","@fm")
C["f-show"]=n("1.")+'#show figure.caption: it => [*#it.supplement #context it.counter.display(it.numbering).* #it.body]\n'+main+A2.replace("A.1","S1")+IT('n => "S" + str(n)')+H(0,"Hqm","m")+app
C["f-list"]=n("1.")+main+A2+IT('n => "A" + str(n)')+'#counter(figure.where(kind: raw)).update(0)\n'+H(0,"Hqm","m")+'#figure(caption: [Cqm], kind: raw, supplement: [Table], ```py\nx = 1\n```)\n\n'
C["f-list"]=C["f-list"].replace("supplement: [Table]","supplement: [Figure]")
C["f-single"]=n("1.")+main+'#set figure(numbering: "A")\n#counter(figure.where(kind: image)).update(0)\n'+FIG("m","fm")+FIG("o","fo")+R("m","@fm")
C["app-refdef"]=n("1.")+body()+'#counter(heading).update(0)\n#set heading(numbering: "A.1")\n#show heading.where(level: 1): set heading(supplement: [Appendix])\n'+H(0,"Hqm","m")+H(0,"Hqo","o",2)+R("m","@m")+R("o","@o")
C["f-context"]='#let chap = state("c", 4)\n#set figure(numbering: n => [#context chap.get().#n])\n'+n("1.")+H(0,"Hqa","a")+FIG("a","fa")+FIG("b","tb","table")+H(0,"Hqb","b")+FIG("c","fc")+R("a","@fa")+R("b","@tb")+R("c","@fc")
C["h-context"]='#let chap = state("c", 0)\n#set heading(numbering: (..n) => if chap.get() == 0 { numbering("1.", ..n) } else { [Appendix #context numbering("A", ..n)] })\n' +H(0,"Hqa","a")+H(0,"Hqb","b")+R("a","@a")+'#chap.update(1)\n#counter(heading).update(0)\n#set heading(supplement: none)\n'+H(0,"Hqm","m")+R("m","@m")
_e='#show heading.where(level: 1): it => { counter(math.equation).update(0); it }\n'
def _q(p): return '#set math.equation(numbering: n => "('+p+'" + str(counter(heading).get().first()) + "." + str(n) + ")")\n'
C["f-eqsecS"]=n("1.")+_e+_q("")+H(0,"Hqa","a")+'$ x = 1 $ <ea>\n\n'+H(0,"Hqb","b")+'$ x = 1 $ <eb>\n\n#counter(heading).update(0)\n#set heading(numbering: "S1", supplement: [Appendix])\n'+_q("S")+H(0,"Hqm","m")+'$ y = 2 $ <em>\n\n$ y = 2 $ <en>\n\n'+H(0,"Hqn","n")+'$ y = 2 $ <eo>\n\n'+R("a","@ea")+R("b","@eb")+R("m","@em")+R("n","@en")+R("o","@eo")
C["f-eqAS"]=n("1.")+'#set math.equation(numbering: "(1)")\n'+H(0,"Hqa","a")+'$ x = 1 $ <ea>\n\n#counter(heading).update(0)\n#set heading(numbering: "A.1", supplement: [Appendix])\n'+_e+'#set math.equation(numbering: n => "(A." + str(n) + ")")\n'+H(0,"Hqm","m")+'$ y = 2 $ <em>\n\n$ y = 2 $ <en>\n\n#counter(heading).update(0)\n#set heading(numbering: "S1", supplement: [Supplement])\n#set math.equation(numbering: n => "(S" + str(n) + ")")\n'+H(0,"Hqo","o")+'$ y = 2 $ <eo>\n\n$ y = 2 $ <ep>\n\n'+R("a","@ea")+R("m","@em")+R("n","@en")+R("o","@eo")+R("p","@ep")
