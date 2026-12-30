"""Compares words on the pages of Typst and LaTeX: caption words and those of references,
letters of panels, labels with their text beside them, letters outside Latin-1, and entries and headings of reference lists.

  python pages.py --typst TYPST --bin BYETEX --out DIR [--only REGEX] [--journals a,b]

Needs pdftotext, pymupdf and a TeX installation. For some letters pdfTeX's fonts name no character, so
they are looked for in the .tex."""
import sys,re,subprocess,os,json,argparse,shutil,unicodedata
from concurrent.futures import ThreadPoolExecutor
from cases import C
a=argparse.ArgumentParser(); a.add_argument("--bin",required=True); a.add_argument("--only",default="."); a.add_argument("--journals",default="ieee,acm-sigconf,prl,elsevier,lncs"); a.add_argument("--out",required=True); a.add_argument("--typst",default="typst"); a.add_argument("--packages",default="/nonexistent"); a.add_argument("--json"); a=a.parse_args()
def text(pdf):
    t=subprocess.run(["pdftotext",pdf,"-"],capture_output=True,text=True).stdout
    t=unicodedata.normalize("NFKC",t).replace("’","'").replace("\f","\n").replace("–","-")
    return re.sub(r"-\n(?=[a-z])","",re.sub(r"\bL QA(?=[A-Z]\b)","LQA",t))
def flat(t): return re.sub(r"\s+","",t)
# A class prints its own form of `Figure`; babel has the whole word for `Abb.`
PLAIN=[{"fig","figure","figura","figur","figuur","abb","abbildung","rys","rysunek","obr","obrázek"},{"tab","tabl","tbl","table","tableau","tablica","tabela","tabulka","tabel"}]
ROMAN={"1":"I","2":"II","3":"III"}
def word(t,mark):
    t=re.sub(r"\s+"," ",t).replace("T ABLE","TABLE").replace("C Q","CQ").replace("İ","I"); i=t.lower().find(mark.lower())
    if i<0: return None
    b=re.sub(r"[\W_]*$","",t[max(0,i-60):i])
    m=re.search(r"([^\W\d_]+)\W*([\dIVX]+(?:\.\d+)*)$",b) or re.search(r"(?P<n>[\dI]+)\. ([^\W\d_]+)$",b)
    return None if not m else (m[2].lower(),m[1]) if re.fullmatch("[\\dI]+",m[1]) else (m[1].lower(),m[2])
def ref(t,k):
    m=re.search(rf"Rq{k}\s(.*?)\s?Zq",re.sub(r"\s+"," ",t)); m=m and re.match(r"(\D*?)\s*([\dIVX]+)$",m[1])
    return (m[1].strip(" .").lower(),m[2]) if m else None
def same(o,l):
    if o is None or l is None: return False
    fold=lambda w: next((i for i,p in enumerate(PLAIN) if w in p),w)
    return (o[1]==l[1] or ROMAN.get(o[1])==l[1]) and fold(o[0])==fold(l[0])
MARKS={"`":"\u0300","'":"\u0301","^":"\u0302","~":"\u0303",'"':"\u0308","=":"\u0304",".":"\u0307","u ":"\u0306","u":"\u0306","v":"\u030c","r":"\u030a","H":"\u030b","d":"\u0323","b":"\u0331","c":"\u0327","k":"\u0328"}
def letters(t):
    """The letters behind the commands that write them."""
    for name,letter in re.findall(r"\\DeclareRobustCommand\{(\\caseless[a-z]+)\}\{(.)\}",t): t=re.sub(re.escape(name)+r"(\{\})?(?![a-z])",letter,t)
    t=t.replace("{\\boldmath$\\theta$}","θ").replace("\\textquoteright{}","ʼ").replace("$\\theta$","θ"); t=re.sub(r"\\textsuperscript\{([hwjy])\}",lambda m:{"h":"ʰ","w":"ʷ","j":"ʲ","y":"ʸ"}[m[1]],t)
    for _ in range(3): t=re.sub(r"(?:\\accentover\{\\([`'^\"~=.]|[uvrHdbck](?![a-zA-Z]))\}|\\([`'^\"~=.]|[uvrHdbck](?![a-zA-Z])))\{([^{}\\]+)\}",lambda m:m[3]+MARKS[m[1] or m[2]],t)
    return unicodedata.normalize("NFC",t)
def beside(pdf,label,first):
    """Whether the text stands on the line of its label, to its right and on the page."""
    import pymupdf
    for p in pymupdf.open(pdf):
        W=[(w[0],w[2],w[3],unicodedata.normalize("NFKC",w[4])) for w in p.get_text("words")]
        for x0,x1,y,w in W:
            if first in w and p.rect.height-25>y and x0<p.rect.width-20:
                for a0,a1,b,v in W:
                    if (label in v or label.upper() in v or v==label[1:].upper()) and abs(b-y)<4 and a0<x0 and (v is w or a1<=x0+1) and x0-a0<250: return True
    return False
def one(k):
    src,probes,*refs=C[k]; d=f"{a.out}/{k}"; os.makedirs(d,exist_ok=True); open(d+"/paper.typ","w").write(src)
    if refs: open(d+"/refs.bib","w").write(refs[0])
    r=subprocess.run([a.typst,"compile",d+"/paper.typ",d+"/o.pdf"],capture_output=True,text=True)
    if r.returncode: return [(k,"-",["TYPST "+r.stderr[:300]])]
    o=text(d+"/o.pdf"); res=[]
    for j in a.journals.split(","):
        e=f"{d}/{j}"; shutil.rmtree(e,ignore_errors=True)
        r=subprocess.run([a.bin,"export",d+"/paper.typ","-j",j,"-o",e,"--force"],capture_output=True,text=True)
        if not os.path.exists(e+"/paper.tex"): res.append((k,j,["EXPORT "+r.stderr[:200]])); continue
        def tex(p): subprocess.run([p]+(["-interaction=nonstopmode"] if p!="bibtex" else [])+["paper"],cwd=e,capture_output=True,timeout=120)
        tex("pdflatex")
        if refs: tex("bibtex"); tex("pdflatex")
        tex("pdflatex")
        log=open(e+"/paper.log",errors="replace").read(); bad=["ERROR "+x[:80] for x in re.findall(r"^! (.*)",log,re.M)[:2]]+["MISSING "+x for x in sorted(set(re.findall(r"Missing character: (.*)",log)))[:2]]
        if re.search(r"undefined (references|citations)",log): bad.append("undefined reference")
        l=text(e+"/paper.pdf") if os.path.exists(e+"/paper.pdf") else ""; source=unicodedata.normalize("NFC",open(e+"/paper.tex").read()+(open(e+"/paper.bbl").read() if os.path.exists(e+"/paper.bbl") else ""))
        for p in probes:
            if p.startswith("word:"): x,y=word(o,p[5:]),word(l,p[5:]); ok=same(x,y)
            elif p.startswith("ref:"): x,y=ref(o,p[4:]),ref(l,p[4:]); ok=same(x,y)
            elif p.startswith("line:"): x,y=(beside(f,*p[5:].split("|")) for f in (d+"/o.pdf",e+"/paper.pdf")); ok=x and y
            elif p.startswith("tex:"):
                x=src.count(p[4:]) or refs[0].count(p[4:]); y=max(letters(source).count(unicodedata.normalize("NFC",p[4:])),flat(l).count(p[4:])); ok=y>=x
            else:
                f=(lambda s:flat(s).lower()) if p[0]=="~" else flat
                x,y=f(o).count(f(p.lstrip("~"))),f(l).count(f(p.lstrip("~"))); ok=x==y and x>0
            if not ok: bad.append(f"{p} {x} -> {y}")
        if k.startswith("pair"):
            bad+=[f"OVERFULL {x}" for x in re.findall(r"Overfull \\hbox \((\d+\.\d+)pt",log) if float(x)>3][:3]
            bad+=[f"{w} {x} -> {y}" for w in sorted(set(re.findall(r"\b[LTU]q[a-z]+",o))) for x,y in [(len(re.findall(w+r"\b",t)) for t in (o,l.replace(w.upper(),w)))] if x!=y][:3]
            if "-not-" not in k and k not in ("pair-in-cell","pair-numbers","pair2-two") and not re.search(r"pairlist|tabular",source): bad.append("no list")
            if "-not-" in k and "pairlist" in source: bad.append("a list of pairs")
        if "figures/" in source and k.startswith("let-"):
            n=len(set(re.findall(r"figures/drawing[\w.-]*",source)))
            if n>2: bad.append(f"{n} drawings")
        res.append((k,j,bad))
    return res
ks=[k for k in C if re.search(a.only,k)]
with ThreadPoolExecutor(2) as ex: R=[x for r in ex.map(one,ks) for x in r]
for k,j,b in R:
    if b: print(f"{k:16} {j:12}"," | ".join(b))
print("cases",len(R),"with a fault",sum(bool(r[2]) for r in R),"faults",sum(len(r[2]) for r in R))
if a.json: json.dump(R,open(a.json,"w"))
