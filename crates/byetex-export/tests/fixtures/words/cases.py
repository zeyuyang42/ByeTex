# name -> (Typst source, probes). A probe is counted on the original's page and on the journal's:
# "text" as it is, "~text" whatever its capitals, "word:Cqx" the caption word before Cqx.
P='#align(center)[#text(17pt)[*A Paper on Things*]\\ Ada Smith]\n\n*Abstract.* We do it well.\n\n= Introduction\n\nSome words stand here.\n\n'
IMG='rect(width: 3cm, height: 1cm)'
TAB='table(columns: 2)[Ox][Yak][1][2]'
RAW='```py\nx = 1\n```'
ALG='align(left)[+ Take $x$. \n + Return $y$.]'
C={}
LANGS="de fr es it pt nl pl cs ru sv da fi ro tr hu no".split()
def fig(body,cap,extra="",label=""): return f"#figure({body}, caption: [{cap}]{', '+extra if extra else ''})"+(f" <{label}>" if label else "")+"\n\nMore words are here.\n\n"
W3=["word:Cqa","word:Cqb","word:Cqc"]
R3="Rqa @a Zq. Rqb @b Zq. Rqc @c Zq.\n\n"
for l in LANGS:
    C["cap-"+l]=(f'#set text(lang: "{l}")\n'+P+R3+fig(IMG,"Cqa words","","a")+fig(TAB,"Cqb words","","b")+fig(RAW,"Cqc words","","c"),W3+["ref:a","ref:b","ref:c"])
AW=dict(de="Algorithmus",fr="Algorithme",es="Algoritmo",it="Algoritmo",pt="Algoritmo",nl="Algoritme",pl="Algorytm",cs="Algoritmus",sv="Algoritm",da="Algoritme",fi="Algoritmi",hu="Algoritmus")
for l,w in AW.items():
    C["alg-"+l]=(f'#set text(lang: "{l}")\n'+P+"Rqa @a Zq.\n\n"+fig(ALG,"Cqa words",f'kind: "algorithm", supplement: [{w}]',"a"),["word:Cqa","ref:a"])
OWN=dict(de=("Abb.","Übersicht","Quelltext"),fr=("Fig.","Tabl.","Extrait"),es=("Gráfico","Cuadro","Código"),it=("Fig.","Tavola","Codice"),pt=("Gráfico","Quadro","Código"),en=("Plate","Chart","Program"),en2=("Map","Schedule","Script"),en3=("Fig.","Tab.","Code"),pl=("Rys.","Tab.","Kod"),fi=("Kuvio","Taulu","Koodi"),sv=("Bild","Tablå","Kod"),cs=("Obr.","Tab.","Kód"),da=("Fig.","Skema","Kode"))
for l,(a,b,c) in OWN.items():
    body=f'#set text(lang: "{l[:2]}")\n'+P+R3
    C["own-"+l]=(body+fig(IMG,"Cqa words",f"supplement: [{a}]","a")+fig(TAB,"Cqb words",f"supplement: [{b}]","b")+fig(RAW,"Cqc words",f"supplement: [{c}]","c"),W3+["ref:a","ref:b","ref:c"])
    C["set-"+l]=(f'#show figure.where(kind: image): set figure(supplement: [{a}])\n#show figure.where(kind: table): set figure(supplement: [{b}])\n#show figure.where(kind: raw): set figure(supplement: "{c}")\n'+body+fig(IMG,"Cqa words","","a")+fig(TAB,"Cqb words","","b")+fig(RAW,"Cqc words","","c"),W3)
    K=dict(de=("Karte","Schema","Kasten"),fr=("Carte","Schéma","Encadré"),es=("Mapa","Esquema","Recuadro"),pl=("Mapa","Schemat","Ramka"),fi=("Kartta","Kaavio","Laatikko")).get(l,("Map","Scheme","Box"))
    C["kind-"+l]=(body+fig(IMG,"Cqa words",f'kind: "{K[0].lower()}", supplement: [{K[0]}]',"a")+fig(TAB,"Cqb words",f'kind: "{K[1].lower()}", supplement: [{K[1]}]',"b")+fig("block(stroke: 1pt, inset: 6pt)[Words in the box stand here, and there are some of them.]","Cqc words",f'kind: "{K[2].lower()}", supplement: [{K[2]}]',"c"),W3+["ref:a","ref:b","ref:c","Words in the box"])
C["kind-mix"]=(P+fig(IMG,"Cqa words","supplement: [Plate]")+fig(IMG,"Cqb words")+fig(TAB,"Cqc words",'supplement: [Chart]')+fig(TAB,"Cqd words"),["word:Cqa","word:Cqb","word:Cqc","word:Cqd"])
C["sep"]=('#set figure.caption(separator: [ --- ])\n#show figure.caption: it => [*#it.supplement #context it.counter.display(it.numbering)* | #it.body]\n#set text(lang: "es")\n'+P+fig(IMG,"Cqa words")+fig(TAB,"Cqb words"),["word:Cqa","word:Cqb"])
# panels
S='rect(width: 2cm, height: 1cm)'
def pan(name,body,probes,pre=""): C["pan-"+name]=(pre+P+body,probes)
def grid(cells,n=2): return f"grid(columns: {n}, gutter: 4mm, {', '.join(cells)})"
two=lambda f: [f(x,t) for x,t in (("a","Oxen"),("b","Yaks"))]
L=["(a)","(b)","Oxen","Yaks"]
pan("below",fig(grid(two(lambda x,t:f"[#{S} ({x}) {t}]")),"Cqa words of both"),L)
pan("above",fig(grid(two(lambda x,t:f"[({x}) {t} #{S}]")),"Cqa words of both"),L)
pan("bold",fig(grid(two(lambda x,t:f"[*({x})* {t} #{S}]")),"Cqa words of both"),L)
pan("rows",fig(grid([S,S,"[(a) Oxen]","[(b) Yaks]"]),"Cqa words of both"),L)
pan("bare",fig(grid([S,S,"[(a)]","[(b)]"]),"Cqa with (a) Oxen and (b) Yaks"),["(a)","(b)"])
pan("stack",fig(grid(two(lambda x,t:f"stack(spacing: 2mm, {S}, [({x}) {t}])")),"Cqa words of both"),L)
pan("paren",fig(grid(two(lambda x,t:f"[#{S} {x}) {t}]")),"Cqa words of both"),["Oxen","Yaks","a)","b)"])
pan("place",fig(grid(two(lambda x,t:f"box({S} + place(top + left, dx: 2pt, dy: 2pt)[*{x.upper()}*])")),"Cqa *A* Oxen. *B* Yaks."),["A Oxen","B Yaks"])
pan("capital",fig(grid(two(lambda x,t:f"[*{x.upper()}* {t} #{S}]")),"Cqa words of both"),["Oxen","Yaks"])
pan("nested",fig(grid(two(lambda x,t:f"figure({S}, caption: [{t}], supplement: [Panel], numbering: \"(a)\", kind: \"sub\")")),"Cqa words of both"),L)
pan("letter",fig(grid(two(lambda x,t:f"figure({S}, caption: [({x})], supplement: none, numbering: none)")),"Cqa (a) Oxen and (b) Yaks"),["(a)","(b)"])
pan("fn",'#let panel(l, t, b) = align(center, b + v(2pt) + text(8pt)[(#l) #t])\n'+fig(grid(two(lambda x,t:f"panel(\"{x}\", [{t}], {S})")),"Cqa words of both"),L)
pan("tables",fig(grid(two(lambda x,t:f"[({x}) {t} #{TAB}]")),"Cqa words of both","kind: table"),L)
pan("roman",fig(grid([f"[#{S} (i) Oxen]",f"[#{S} (ii) Yaks]"]),"Cqa words of both"),["(i)","(ii)","Oxen","Yaks"])
pan("subword",fig(grid(two(lambda x,t:f"[#{S} Panel {x.upper()}: {t}]")),"Cqa words of both"),["Panel A","Panel B","Oxen","Yaks"])
# letters outside Latin-1 in every kind of place
WORDS=dict(caucasus="qʼa aqʼa wercʼa",semitic="ḥamza ṣadr ṭarīq ʿayn ʾalif",ipa="ʃəˈlɛk ŋɔː ɬaʔ ɣiθ",turkish="ığdır İzmir şöğüt",polish="źdźbło łąka żółć",czech="říčka ťuhýk dům",hungarian="őrült fűző",romanian="șarpe țară măr",baltic="ģimene ķēde ūsas",icelandic="þorn eða æska",yoruba="ọmọ ẹ̀kọ́ ṣàn",viet="trường học bằng",nahuatl="tɬa ƛal kʷa",greek="λόγος ἀρχή ᾠδή",russian="слово ёлка объём",hebrew="שלום",maltese="ħobż ġnien",welsh="ŵyr ŷd",pinyin="lǜ nǐ hǎo",tones="mɛ̃ ã́ ɛ́",glyphs="Aṣṭādhyāyī ṅa ñca ḷa")
def places(w):
    one=w.split()[0]
    cells=", ".join(f"[{x}]" for x in w.split())
    n=len(w.split())
    return f'''In text {w} end. *{w}* and _{w}_ too.#footnote[A note {w} end.]

== Heading {one}

- An item {w} end

#figure(table(columns: {n+1}, [Word], {cells}, [*Bold*], {cells.replace("[","[*").replace("]","*]")}), caption: [Cqa {w} end.])

#figure(grid(columns: 2, {S}, {S}, [(a) {one}], [(b) {one}]), caption: [Panels.])

#block(inset: (left: 1em), grid(columns: {n}, column-gutter: 1em, row-gutter: .5em, {cells}, {", ".join("[gl"+str(i)+"]" for i in range(n))}))

#box(stack(dir: ttb, spacing: 3pt, [{one}], [glx])) #h(4pt) #box(stack(dir: ttb, spacing: 3pt, [{one}], [gly]))

The word $"{one}"$ and #smallcaps[{one}] and #quote[{one}].
'''
for k,w in WORDS.items(): C["let-"+k]=(P+places(w),["tex:"+x for x in w.split()]+["gl0","glx","gly"])
# reference lists: the bibliography is a second file
def bib(name,entries,text,probes,opts="",lang="en"): C["bib-"+name]=(f'#set text(lang: "{lang}")\n'+P+text+f'\n\n#bibliography("refs.bib"{opts})\n',probes,entries)
A1='@article{k1, author={Berg, Ann}, title={%s}, journal={Journal of Oxen}, year={1999}, volume={3}, pages={1--9}}\n'
A2='@article{k2, author={Berg, Ann}, title={%s}, journal={Journal of Oxen}, year={1999}, volume={3}, pages={1--9}}\n'
A3='@book{k3, author={Colm, Eve}, title={%s}, publisher={Yak Press}, address={Oslo}, year={2003}}\n'
bib("same",A1%"Quiet herds"+A2%"Quiet herds"+A3%"Loud herds","See @k1. Again @k2 and @k3. Both @k1 @k2.",["~Quiet herds","~Loud herds"])
bib("parts",A1%"Herds, Part 1"+(A2%"Herds, Part 2")+A3%"Herds, Part 3","See @k1 @k2 @k3 and @k2.",["~Part 1","~Part 2","~Part 3"])
bib("crossref",'@incollection{k1, author={Berg, Ann}, title={On oxen}, crossref={k3}, pages={3--9}}\n@incollection{k2, author={Dahl, Bo}, title={On yaks}, crossref={k3}, pages={10--19}}\n@book{k3, editor={Colm, Eve}, booktitle={All Herds}, title={All Herds}, publisher={Yak Press}, year={2003}}\n',"See @k1, @k2 and @k3.",["~On oxen","~On yaks","~All Herds"])
bib("full",A1%"Quiet herds"+A3%"Loud herds","See @k3.",["~Quiet herds","~Loud herds"],", full: true")
bib("capitals",A1%"The {DNA} of {Bayes} and {NASA} oxen in {N}orway"+A3%"{McKay} groups over {$\\mathbb{Q}$} and {iOS}","See @k1 @k3.",["DNA","Bayes","NASA","Norway","McKay","iOS"])
bib("german",A1%"{Die Zahl der Ochsen im Winter}"+A3%"Über den Gang der Uhren","Siehe @k1 @k3.",["Zahl","Ochsen","Winter","Gang","Uhren"],lang="de")
bib("german-langid",(A1%"Die Zahl der Ochsen im Winter").replace("year=","langid={german}, year=")+(A3%"Über den Gang der Uhren").replace("year=","langid={ngerman}, year="),"See @k1 @k3.",["Zahl","Ochsen","Winter","Gang","Uhren"])
bib("names",A1%"Trees after Markov: the XYZ method with 3D data in ImageNet"+A3%"A Guide","See @k1 @k3.",["XYZ","3D","ImageNet"])
bib("math",A1%"On $B$-trees and {$H_2$O}: A study"+A3%"$K$-theory","See @k1 @k3.",["-trees","-theory"])
bib("letters",(A1%"Źdźbło and ʃəˈlɛk").replace("Berg","Łukasiewicz")+(A3%"Ḥamza in Ṭarīq").replace("Colm","Çağlar"),"See @k1 @k3.",["tex:Łukasiewicz","tex:Çağlar"])
for t,o in dict(prim="[Primary Sources]",lit="[Literatur]",none="none",auto="auto").items(): bib("title-"+t,A1%"Quiet herds"+A3%"Loud herds","See @k1 @k3.",["~Quiet herds","~Primary Sources" if t=="prim" else "~Loud herds"],f", title: {o}")
C["bib-hand"]=(P+"As in Berg (1999) and Colm (2003).\n\n= Primary Sources\n\nBerg, A. _Quiet herds_. Oslo, 1999.\n\nColm, E. _Loud herds_. Oslo, 2003.\n\n= Secondary Works\n\nDahl, B. _Old herds_. Oslo, 2004.\n\nEk, C. _New herds_. Oslo, 2005.\n",["~Primary Sources","~Secondary Works","Quiet herds","Loud herds","Old herds","New herds"])
C["bib-hand-num"]=(P+"As in [1] and [2, 3].\n\n= References\n\n#set enum(numbering: \"[1]\")\n+ Berg, A. _Quiet herds_. Oslo, 1999.\n+ (a) Colm, E. _Loud herds_. Oslo, 2003; (b) Dahl, B. _Old herds_. Oslo, 2004.\n+ Ek, C. _New herds_. Oslo, 2005.\n",["Quiet herds","Loud herds","Old herds","New herds"])
C["bib-hand-split"]=('#set heading(numbering: "1.")\n'+P+"As in Berg (1999).\n\n#heading(numbering: none)[References]\n\n#heading(level: 2, numbering: none)[Archives]\n\nCity Archive, box 7.\n\n#heading(level: 2, numbering: none)[Printed Works]\n\nBerg, A. _Quiet herds_. Oslo, 1999.\n",["~Archives","~Printed Works","box 7","Quiet herds"])
C["bib-both"]=(P+"See @k1.\n\n= Archival Sources\n\nCity Archive, box 7.\n\n#bibliography(\"refs.bib\", title: [Secondary Works])\n",["~Archival Sources","~Secondary Works","box 7","~Quiet herds"],A1%"Quiet herds")

# labels with text beside them; "line:Lqa|Tqa" wants both on one line
LONG="and a good many further words that say what is meant by it, so that the entry takes more than a line of any column in print"
def pairs(rows,opts="columns: (3.2em, 1fr), row-gutter: .55em"): return f"#grid({opts},\n"+",\n".join("  "+", ".join(r) for r in rows)+")\n"
def lab(n): return "Lq"+chr(97+n//26)+chr(97+n%26)
def txt(n): return "T"+lab(n)[1:]
def rows(n,size=9,form="[{}]",start=0): return [(form.format(lab(i)),f"[{txt(i)} "+(LONG if i%size==0 else "some words here")+"]") for i in range(start,start+n)]
def near(*ns): return [f"line:{lab(n)}|{txt(n)}" for n in ns]
SYM='$"{}"$'
MATHS=[("$A$","[Tqa area]"),("$c_p$","[Tqb specific heat]"),("$G$","[Tqc mass flux]"),("$eta_\"o\"$","[Tqd surface efficiency of the fins and of everything else]"),("$rho$","[Tqe density]")]
SEE=["line:A|Tqa","line:G|Tqc"]
BOX=lambda b,o="stroke: .6pt, inset: 8pt, width: 100%": f"#block({o})[\n*Nomenclature*\n{b}]\n"
BEFORE=P.replace("= Introduction","%s\n\n= Introduction")
after="\nAnd the text goes on here with more words.\n"
C["pair-front-box"]=(BEFORE%BOX("#columns(2)["+pairs(MATHS+rows(8,9,SYM))+"]"),SEE+near(0,3,7))
C["pair-front-bare"]=(BEFORE%("*Notation*\n\n"+pairs(MATHS)),SEE)
C["pair-front-abbr"]=(BEFORE%("*Abbreviations*\n\n"+pairs([("HVAC","[Tqa heating, ventilation and air conditioning]"),("COP","[Tqb coefficient of performance]"),("GWP","[Tqc global warming potential]"),("LMTD","[Tqd logarithmic mean temperature difference]")]).replace("HVAC","[HVAC]").replace("COP,","[COP],").replace("GWP,","[GWP],").replace("LMTD,","[LMTD],")),["line:HVAC|Tqa","line:COP|Tqb","line:LMTD|Tqd"])
C["pair-text"]=(P+"We use these symbols.\n\n"+pairs(MATHS+rows(6,4,SYM))+after,SEE+near(0,4,5))
C["pair-box-text"]=(P+BOX(pairs(MATHS+rows(6,4,SYM)))+after,SEE+near(0,4,5))
C["pair-long2"]=(P+pairs(rows(70,9,SYM))+after,near(0,20,33,52,69))
C["pair-long2-short"]=(P+pairs(rows(70,99)[1:])+after,near(1,20,33,52,69))
C["pair-long-box"]=(P+BOX(pairs(rows(70,9)))+after,near(0,20,33,52,69))
four=[a+b for a,b in zip(rows(5,2),rows(5,2,"[{}]",5))]
C["pair-four"]=(P+pairs(four,"columns: (3em, 1fr, 3em, 1fr), gutter: .6em")+after,near(0,1,5,9))
C["pair-four-short"]=(P+pairs([a+b for a,b in zip(rows(6,99)[1:],rows(6,99,"[{}]",6)[1:])],"columns: (3em, 1fr, 3em, 1fr), gutter: .6em")+after,near(1,5,7,11))
C["pair-four-long"]=(P+pairs([a+b for a,b in zip(rows(45,9,SYM),rows(45,9,SYM,45))],"columns: (3em, 1fr, 3em, 1fr), gutter: .6em")+after,near(0,44,45,89))
C["pair-four-front"]=(BEFORE%BOX(pairs([a+b for a,b in zip(MATHS,rows(5,9,SYM))],"columns: (3em, 1fr, 3em, 1fr), gutter: .6em")),SEE+near(0,4))
three=[(a,b,"[Uq"+lab(i)[2:]+"]") for i,(a,b) in enumerate(rows(8,4,SYM))]
C["pair-three"]=(P+pairs(three,"columns: (3em, 1fr, 4em), gutter: .6em")+after,near(0,1,7)+["Uqaa","Uqah"])
C["pair-three-long"]=(P+pairs([(a,b,"[Uq"+lab(i)[2:]+"]") for i,(a,b) in enumerate(rows(70,9))],"columns: (3em, 1fr, 4em), gutter: .6em")+after,near(0,33,69)+["Uqaa","Uqcr"])
C["pair-groups"]=(P+pairs(MATHS+[("grid.cell(colspan: 2)[_Greek letters and dimensionless groups_]",)]+rows(4,3,SYM)+[("[_Subscripts_]","[]")]+rows(4,9,"[{}]",4))+after,SEE+near(0,3,4,7)+["Greek letters and dimensionless groups","Subscripts"])
C["pair-interview"]=(P+pairs([("[*Lqaa:*]",f"[Tqaa {LONG}? {LONG}?]"),("[*Lqab:*]",f"[Tqab {LONG}. {LONG}.\n\n  A second paragraph {LONG}.]"),("[*Lqac:*]","[Tqac no.]")],"columns: (5em, 1fr), row-gutter: 1em")+after,near(0,1,2))
C["pair-dates"]=(P+pairs([("[1998]",f"[Tqa {LONG}.]"),("[2001–2004]","[Tqb the second bridge is built.]"),("[12 March 2019]",f"[Tqc {LONG}.]"),("[2020]","[Tqd it closes.]")],"columns: (auto, 1fr), gutter: .8em")+after,["line:1998|Tqa","line:2001|Tqb","line:2019|Tqc","line:2020|Tqd"])
C["pair-roles"]=(P+pairs([("[Principal investigator]",f"[Tqa Ann Berg, {LONG}]"),("[Field work]","[Tqb Bo Dahl, Eve Colm]"),("[Data]","[Tqc nobody in particular]")],"columns: (auto, 1fr), gutter: .8em")+after,["line:investigator|Tqa","line:work|Tqb","line:Data|Tqc"])
C["pair-widelabel"]=(P+pairs([("[Mean time between two failures]",f"[Tqa {LONG}]"),("[MTTR]",f"[Tqb {LONG}]"),("[Availability of the plant]","[Tqc a share]")],"columns: (35%, 1fr), gutter: .8em")+after,["line:MTTR|Tqb"])
C["pair-marks"]=(P+pairs([("$[a, b]$",f"[Tqa {LONG}]"),("$[0]$","[Tqb the zero vector of the space]"),("[\\#]","[Tqc the number of things that are]"),("$f: X -> Y$","[Tqd a map]")],"columns: (auto, 1fr), gutter: .8em")+after,["line:]|Tqa","line:#|Tqc","line:Y|Tqd"])
C["pair-rich"]=(P+"#set math.equation(numbering: \"(1)\")\n$ x = 1 $ <eq>\n\n"+pairs([("$alpha$",f"[Tqa a share, see @eq.#footnote[A note Nqa here.] {LONG}]"),("[Lqb]","[Tqb steps:\n  - one Iqa\n  - two Iqb]"),("[Lqc]","[Tqc a formula $ y = 2 $ and Wqa words after it]"),("[Lqd]","[Tqd `code` and #link(\"https://example.org\")[a link]]")])+after,["line:α|Tqa","line:Lqb|Tqb","line:Lqc|Tqc","line:Lqd|Tqd","Nqa","Iqb","Wqa"])
C["pair-in-item"]=(P+"- The symbols are\n  "+pairs(rows(4,3,SYM)).replace("\n","\n  ")+"\n- and that is all\n"+after,near(0,1,3))
C["pair-in-cell"]=(P+"#figure(table(columns: 2, [Part], [Symbols], [One], ["+pairs(rows(3,2,SYM))+"]), caption: [Words.])"+after,near(0,1,2))
C["pair-numbers"]=(P+pairs([("[1.]",f"[Tqa {LONG}]"),("[2.]","[Tqb short]"),("[3.]","[Tqc shorter]")],"columns: (2em, 1fr), gutter: .4em")+after,["line:1.|Tqa","line:2.|Tqb"])
C["pair-not-columns"]=(P+f"#grid(columns: (1fr, 1fr), gutter: 1em, [*Before.* Qqa {LONG}.], [*After.* Qqb {LONG}.])\n"+after,["Qqa","Qqb"])
C["pair-not-heads"]=(P+f"#grid(columns: (1fr, 1fr), gutter: 1em, [*Strengths*], [*Weaknesses*], [Qqa {LONG}.], [Qqb {LONG}.])\n"+after,["Qqa","Qqb","Strengths","Weaknesses"])
C["pair-not-affiliations"]=("#align(center)[#text(17pt)[*A Paper on Things*]\\ Ada Smith#super[1], Bo Dahl#super[2]\n#grid(columns: (1em, 1fr), align: left, [1], [Institute of Oxen, University of Umeå, Sweden], [2], [Department of Yaks, Nordic Museum of Things, Oslo, Norway])]\n\n*Abstract.* We do it well.\n\n= Introduction\n\nSome words.\n",["Institute of Oxen"])
C["pair-not-dates"]=(BEFORE%"#grid(columns: (6em, 1fr), row-gutter: .5em, [Keywords], [oxen, yaks, and things of that kind], [Received], [3 June 2025], [Correspondence], [ada\\@example.org])",["yaks"])
# the same family again, written after the code
C["pair2-loop"]=(P+'#let words = (Lqaa: "Tqaa is the first of a long row of words to be said about it", Lqab: "Tqab the second", Lqac: "Tqac the third, which is said in many more words than the second one")\n#grid(columns: 2, column-gutter: 1em, row-gutter: .6em, ..for (k, v) in words { (strong(k), v) })\n'+after,near(0,1,2))
C["pair2-lines"]=(P+pairs(rows(6,2,"[#smallcaps[{}]]"),"columns: (4em, 1fr), inset: 4pt, stroke: (bottom: .4pt + gray)")+after,near(0,1,5))
C["pair2-hlines"]=(P+"#grid(columns: (5em, 1fr), inset: 4pt, grid.hline(), "+", ".join(", ".join(r) for r in rows(5,2))+", grid.hline())\n"+after,near(0,1,4))
C["pair2-header"]=(P+pairs([("grid.header([*Sign*], [*Meaning*])",)]+rows(6,2,SYM),"columns: (4em, 1fr), row-gutter: .5em")+after,near(0,1,5)+["line:Sign|Meaning"])
C["pair2-right"]=(P+pairs(rows(5,2),"columns: (6em, 1fr), align: (right, left), gutter: .8em")+after,near(0,1,4))
C["pair2-qa"]=(P+pairs([("[Q]",f"[Tqa {LONG}?]"),("[A]",f"[Tqb {LONG}.]"),("[Q]","[Tqc why?]"),("[A]",f"[Tqd {LONG}.]")],"columns: (1.5em, 1fr), row-gutter: .6em")+after,["line:Q|Tqa","line:A|Tqb","line:Q|Tqc","line:A|Tqd"])
C["pair2-times"]=(P+pairs([("[09:00–10:30]",f"[Tqa opening, {LONG}]"),("[11:00]","[Tqb coffee and a walk to the river with all of the guests]"),("[after dark]","[Tqc nothing]")],"columns: (auto, 1fr), column-gutter: 2em, row-gutter: .5em")+after,["line:09:00|Tqa","line:11:00|Tqb","line:dark|Tqc"])
C["pair2-six"]=(P+pairs([a+b+c for a,b,c in zip(rows(8,3,SYM),rows(8,3,SYM,8),rows(8,3,SYM,16))],"columns: (2.5em, 1fr, 2.5em, 1fr, 2.5em, 1fr), gutter: .5em")+after,near(0,1,8,23))
C["pair2-holes"]=(P+pairs(rows(3,2)+[("[]","[Zqa more on the one before]")]+rows(3,2,"[{}]",3)+[("[]","[]")])+after,near(0,2,3,5)+["Zqa"])
C["pair2-two"]=(P+pairs([("[*Lqaa.*]",f"[Tqaa {LONG}.]"),("[*Lqab.*]",f"[Tqab {LONG}.]")],"columns: (4em, 1fr), row-gutter: 1em")+after,near(0,1))
C["pair2-columns-late"]=(P+"== Notation\n\n#block(fill: luma(240), inset: 8pt)[#columns(2)["+pairs(rows(12,4,SYM))+"]]\n"+after,near(0,5,11))
C["pair2-cite-label"]=(P+pairs([("[Lqaa#footnote[Note Nqa.]]",f"[Tqaa {LONG}]"),("[Lqab]","[Tqab short]"),("[Lqac]","[Tqac shorter]")])+after,["line:Lqab|Tqab","line:Lqac|Tqac","Nqa"])
C["pair2-code-label"]=(P+pairs([("[`--lqaa`]",f"[Tqa {LONG}]"),("[`--verbose_x`]","[Tqb says more]"),("[`-q`]","[Tqc says less]")],"columns: (auto, 1fr), gutter: 1em")+after,["line:verbose|Tqb","line:q|Tqc"])
C["pair2-german"]=('#set text(lang: "de")\n'+P+"= Abkürzungen\n\n"+pairs([("[DFG]","[Tqa Deutsche Forschungsgemeinschaft, Bonn, die größte Einrichtung ihrer Art]"),("[z. B.]","[Tqb zum Beispiel]"),("[Hrsg.]","[Tqc Herausgeberin oder Herausgeber]")],"columns: (4em, 1fr), row-gutter: .6em")+after,["line:DFG|Tqa","line:B.|Tqb","line:Hrsg|Tqc"])
C["pair2-item-box"]=(P+"+ First.\n+ "+BOX(pairs(rows(5,2))).replace("\n","\n  ")+after,near(0,1,4))
C["pair2-quote"]=(P+"#quote(block: true)["+pairs(rows(4,2))+"]"+after,near(0,1,3))
C["pair2-appendix"]=(P+"#set heading(numbering: \"A.1\")\n#counter(heading).update(0)\n= Symbols\n\n"+pairs(rows(40,7,SYM)+[("[_Greek_]","[]")]+rows(20,7,SYM,40))+after,near(0,39,40,59)+["Greek"])
C["pair2-formula"]=(P+pairs([("[Lqaa]","[$ x = y + z $]"),("[Lqab]",f"[Tqab {LONG} $ a = b $]"),("[Lqac]","[Tqac end of it]")])+after,near(1,2))
C["pair2-not-picture"]=(P+f"#grid(columns: (3cm, 1fr), gutter: 1em, rect(width: 2cm, height: 1cm), [Qqa {LONG}.])\n"+after,["Qqa"])
C["pair2-not-stats"]=(P+"#figure(grid(columns: 3, gutter: 1em, [A], [B], [C], [1], [2], [3]), caption: [Qqa words.])\n"+after,["Qqa"])
C["pair2-not-authors"]=("#align(center)[#text(17pt)[*A Paper on Things*]\n#grid(columns: (1fr, 1fr), [Ada Smith], [Bo Dahl], [Institute of Oxen, University of Umeå, Sweden], [Department of Yaks, University of Oslo, Norway])]\n\n*Abstract.* We do it well.\n\n= Introduction\n\nSome words.\n",["Institute of Oxen","Department of Yaks"])
C["pair2-not-abstract"]=(BEFORE%"#grid(columns: (8em, 1fr), row-gutter: 1em, [*OBJECTIVE*], [To count the oxen.], [*DESIGN*], [A Qqa study of one farm.], [*SETTING*], [A farm.], [*RESULTS*], [There are more oxen than we thought.], [*CONCLUSIONS*], [We need a larger barn, Qqb.])",["Qqa","Qqb"])
