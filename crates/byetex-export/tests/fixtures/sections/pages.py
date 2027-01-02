"""Compares the numbers of headings, statements, figures and tables, and those of
references, on the pages of Typst and LaTeX.

  python pages.py --typst TYPST --bin BYETEX --packages DIR --out DIR [--only REGEX] [-v]

Needs pdftotext and a TeX installation. A class's own signs (I for 1, B.1 for BA) are accepted
where text and heading agree."""
import sys,re,subprocess,os,json,glob,argparse,shutil
from concurrent.futures import ThreadPoolExecutor
from cases import C,P
a=argparse.ArgumentParser(); a.add_argument("--bin",required=True); a.add_argument("--only",default="."); a.add_argument("--journals",default="ieee,acm-sigconf,prl,elsevier,lncs"); a.add_argument("--out",required=True); a.add_argument("--typst",default="typst"); a.add_argument("--packages",required=True); a.add_argument("--json"); a.add_argument("-v",action="store_true"); a=a.parse_args()
PK=a.packages; TY=a.typst
W=r"appendix|appendices|anhang|section|sects?\.?|secs?\.?|chapter|theorem|lemma|proposition|remark|figure|fig\.?|abb\w*\.?|table|tab\w*\.?|supplementary note|supplementary|supplement|equation|eq\.?|proof of|extended data fig\.?|§"
def norm(t):
    for x,y in dict(zip("’′–−\xa0 ","''--  ")).items(): t=t.replace(x,y)
    return t
import html
def text(pdf):
    raw=subprocess.run(["pdftotext","-bbox",pdf,"-"],capture_output=True,text=True).stdout
    segs=[]; words=[]
    for page in raw.split("<page")[1:]:
        ws=[(float(m[1]),float(m[2]),float(m[3]),float(m[4]),norm(html.unescape(m[5]))) for m in re.finditer(r'<word xMin="([\d.]+)" yMin="([\d.]+)" xMax="([\d.]+)" yMax="([\d.]+)">(.*?)</word>',page)]
        words+=[w[4] for w in ws]; lines=[]
        for w in sorted(ws,key=lambda w:w[0]):
            for l in lines:
                p=l[-1]
                if min(p[3],w[3])-max(p[1],w[1])>0.5*min(p[3]-p[1],w[3]-w[1]) and -3<w[0]-p[2]<26: l.append(w); break
            else: lines.append([w])
        segs+=[(min(w[1] for w in l),max(w[3] for w in l),l[0][0],l[-1][2],re.sub(r"\b(A PPENDIX|T ABLE|A NHANG|T HEOREM|S UPPLEMENT)\b",lambda m:m[0].replace(" ",""),re.sub("(?<=[0-9A-Z]) (?=')","", " ".join(w[4] for w in l))),len(segs)) for l in lines]; segs.append(None)
    return segs," ".join(words)
def bare(s,join=False):
    s=s.strip(); w=[m.lower() for m in re.findall(rf"(?i)(?<![a-z])(?:{W})(?![a-z])",s)]
    s=re.sub(rf"(?i)(?<![a-z])(?:{W})(?![a-z])"," ",s); s=re.sub(r"\([^()]*[a-z]{3,}[^()]*\)","",s)
    k=[x.strip(".:") for x in re.findall(r"[A-Za-z0-9][\w.*'-]*|\*",s)]
    return (".".join(k) if join else k[-1] if k else ""), w
def read(t):
    segs,run=t; out={}; page=[]
    for g in segs:
        if g is None: page=[]; continue
        page.append(g)
        m=re.search(r"\b([HTPC]) ?(q) ?([a-z])\b",g[4],re.I)
        if not m: continue
        name=(m[1]+m[2]+m[3]).capitalize(); pre=g[4][:m.start()]
        if name in out: continue
        if name[0] in "HCT" and not re.search(r"[\w§*]",pre):
            above=[h for q in [segs[segs.index(g)-len(page)+1:]] for h in q[:q.index(None)] if 0<g[0]-h[0]<26 and h[2]<g[3]+80 and h[3]>g[2]-80]
            above=[h[4] for h in above if re.search(rf"(?i)^(append|table|fig|anhang|tab|supp|theorem|lemma)\w*\.?( table| figure)? ?[\w.-]*$",h[4].strip())]; pre=above[-1] if above else pre
        if name[0]=="C":
            x=re.findall(r"(?i)(extended data fig\.?|supplementary figure|supplementary table|figure|fig\.|abb\.|table|tab\.)\s*([\w.'*-]*)[.:|]*\s*$",pre); pre=" ".join(x[-1]) if x else pre
        elif name[0]=="T":
            x=re.findall(r"(?i)(theorem|lemma|remark)\s*([\w.'*-]*)",pre); pre=" ".join(x[0]) if x else pre
        elif name[0]=="P": pre=" ".join(re.findall(r"(?i)theorem\s*([\w.'-]+)",pre)[-1:])
        out[name]=bare(pre)
    for m in re.finditer(r"Rq([a-z])\s(.{0,40}?)\s?Zq",run): out["R"+m[1]]=bare(m[2],True)
    return out
def val(s):
    def one(p):
        if p.isdigit(): return int(p)
        if re.fullmatch("[IVX]+",p): 
            v=[{"I":1,"V":5,"X":10}[c] for c in p]; return sum(-x if x<y else x for x,y in zip(v,v[1:]+[0]))
        if re.fullmatch("[A-Za-z]",p): return ord(p.upper())-64
        return p
    return [one(p) for p in re.split(r"[.-]",s) if p]
def fam(w):
    w=" ".join(w)
    for k,p in dict(note="supplementary note",app="append|anhang|supplement$",sec="sec|§|chapter",thm="theorem",lem="lemma",fig="fig|abb",tab="tab").items():
        if re.search(p,w): return k
    return ""
def special(s): return bool(re.fullmatch(r"[A-Z]{1,2}-?\d.*",s))
def judge(o,l,j,app,CH,TEX):
    bad=[]; roman=j in("ieee","prl")
    for k,(num,w) in o.items():
        if k not in l: bad.append(f"{k} lost ({num})"); continue
        n2,w2=l[k]; ok=num==n2; A,B=val(num),val(n2)
        plain=not re.match(r"[B-HJ-UWYZ]\d|SI|[A-Z]\d+\.|.*'",num)          # the class may set these in its own signs
        if not ok and (plain or num in("B1","S2S1")) and k[0]=="H":
            if num in("BA","B1","III","S2S1"): num="B.1" if num[0]=="B" else "II.1" if num=="III" else "S2.1"; A=val(num); ok=num==n2 or num[0]!="S" and (A==B or roman and B==[1])
            ap=k in app and re.match("A|B(?!nh)",num)
            same=A==B or re.fullmatch(r"[AB][A1]",num) and B==[ord(num[0])-64,1]
            last=roman and A[-1:]==B or len(num)==2 and roman and B==[1] or A[:1]==[3] and len(A)>1 and A[1:]==B and CH
            alone=len(A)==1 and len(B)==2 and B[-1:]==A          # "1)" below "2"
            ok=ok or bool(same or last or alone or CH and (A[1:]==B or A[-1:]==B)) and not (num[0].isdigit() and k in app and n2[0].isalpha()) and not(re.match("[AB]",num) and k in app and n2[:1].isdigit() and len(A)==1)
            ok=ok or roman and not n2 and not any(v[0] for q,v in l.items() if q[0]=="H")
        if not ok and plain and k[0] in "CR" and "tab" in (fam(w),fam(w2)): ok=A==B
        if not ok and k[0]=="R":
            t=[l[x+"q"+k[1]] for x in "HCT" if x+"q"+k[1] in l] if k[1]!="e" else [l["Hqd"]] if k[1]=="e" and "Hqd" in l else []
            to=k[:0]+k[1]; tw="tab" in fam(w)
            t=[x for x in t if x[0]]
            ok=num in("BA","B1","III","S2S1","2S1") and (B[-1:]==[1] and len(B)>1) or any(n2==x[0] for x in t) or plain and roman and (A==B or CH and A[1:]==B) or CH and A[1:]==B
        if not ok and num.endswith("'") and n2+"'"==num and TEX and "$'$" in TEX: ok=True          # the sign stands in a line of its own for pdftotext
        if not ok and j=="elsevier" and k[0]=="R" and num=="A1" and n2=="A.1": ok=True          # house form
        ok=ok or num=="3.2.1" and n2=="III-B1"
        f,f2=fam(w),fam(w2)
        if j=="elsevier" and f2=="app" and re.match("[A-Z]",n2): f=f2 if f=="sec" else f          # the class prints the word
        if ok and k[0]=="R" and f and f!=f2 and w!=["§"] and not (j=="prl" and f=="app" and not w2): bad.append(f"{k} word {w} -> {w2}")
        if ok and k[0]=="C" and f=="fig" and ("ext" in " ".join(w)+" ")!=("ext" in " ".join(w2)+" "): bad.append(f"{k} word {w} -> {w2}")
        if ok and k[0] in "CR" and "supplementary" in w and "supplementary" not in w2: bad.append(f"{k} word {w} -> {w2}")
        if w2 and len([x for x in w2 if fam([x])=="app"])>1: bad.append(f"{k} twice {w2}")
        if not ok: bad.append(f"{k} {num or '-'} -> {n2 or '-'}")
    return bad
def ver(s): return re.sub(r"@preview/([\w-]+):VER",lambda m:f"@preview/{m[1]}:"+os.listdir(f"{PK}/preview/{m[1]}")[0],s)
def one(k):
    d=f"{a.out}/{k}"; os.makedirs(d,exist_ok=True); open(d+"/paper.typ","w").write(ver(P+C[k])); r=subprocess.run([TY,"compile","--root",d,"--package-path",PK,d+"/paper.typ",d+"/o.pdf"],capture_output=True,text=True)
    if r.returncode: return [(k,"-",["TYPST "+r.stderr[:300]],0)]
    o=read(text(d+"/o.pdf")); app={"H"+c for c in "qmqnqoqp"}|{"Hq"+c for c in "mnop"}; res=[]
    if a.v: print(k,"ORIG",{x:y[0] for x,y in o.items()})
    for j in a.journals.split(","):
        e=f"{d}/{j}"; shutil.rmtree(e,ignore_errors=True)
        r=subprocess.run([a.bin,"export",d+"/paper.typ","-j",j,"-o",e,"--force","--package-path",PK],capture_output=True,text=True)
        if not os.path.exists(e+"/paper.tex"): res.append((k,j,["EXPORT "+r.stderr[:200]],len(o))); continue
        for _ in range(2): subprocess.run(["pdflatex","-interaction=nonstopmode","paper.tex"],cwd=e,capture_output=True,timeout=120)
        log=open(e+"/paper.log",errors="replace").read(); bad=["ERROR "+x[:80] for x in re.findall(r"^! (.*)",log,re.M)[:2]]
        l=read(text(e+"/paper.pdf")) if os.path.exists(e+"/paper.pdf") else {}
        if a.v: print("  ",j,{x:y[0] for x,y in l.items()})
        bad+=judge(o,l,j,app,k=='h-chapter',open(e+'/paper.tex').read()); res.append((k,j,bad,len(o)))
    return res
ks=[k for k in C if re.search(a.only,k)]
with ThreadPoolExecutor(2) as ex: R=[x for r in ex.map(one,ks) for x in r]
for k,j,b,_ in R:
    if b: print(f"{k:12} {j:12}"," | ".join(b))
print("cases",len(R),"with a fault",sum(bool(r[2]) for r in R),"numbers",sum(r[3] for r in R),"wrong",sum(len(r[2]) for r in R))
if a.json: json.dump(R,open(a.json,"w"))
