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
