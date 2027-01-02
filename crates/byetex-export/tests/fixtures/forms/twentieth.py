"""Chinese and Japanese characters in every place that LaTeX moves, sets in
capitals or measures: the paper has to build in each journal.

    python3 twentieth.py OUT_DIR BIN [regex] [journals]
"""
import os, re, subprocess, sys

ALL = "elsevier lncs ieee prl acm-sigconf"
C = {}
S = "The weight of the grain grows with the rain that falls on the field in the first month of the year, as we show below. "


def case(name, body, head='#set text(lang: "zh")\n', title="稻田的重量", author="王小明", place="测试大学农学院", full=""):
    C[name] = f'''{head}#set page(margin: 2.5cm)
#align(center)[#text(17pt)[*{title}*] \\ #v(4pt) {author} \\ _{place}_]
{full}
= Introduction
{S}

{body}

{S}
'''


case("plain", "这里有很多水稻。")
for n, h in dict(one="= 研究方法", two="== 研究方法", three="=== 研究方法", four="==== 研究方法", none="#heading(numbering: none)[研究方法]",
                 gaps="= 参#h(1em)考#h(1em)法", mixed="= 方法 and results 结果 2", quote="= “方法”与「结果」", maths="= 方法 $x^2$ 与 $alpha$", bold="= *方法*与_结果_",
                 dash="= 方法——结果（一）：甲，乙。丙、丁；戊？", code="= `code` 方法", foot="= 方法#footnote[这是注。]", label="= 方法 <m>\nSee @m.",
                 num='#set heading(numbering: "一、")\n= 研究方法', chapter='#set heading(numbering: n => [第#n\\章])\n= 研究方法').items():
    case("h-" + n if n in ("gaps", "quote", "maths", "foot", "label", "num", "chapter", "dash", "code") else n, ("" if "set heading" in h else '#set heading(numbering: "1.")\n') + h + "\n" + S)
for n, h in dict(thanks="致谢", appendix="附录", refs="参考文献", abstract="摘要", intro="引言", conclusion="结论").items():
    case("h-word-" + n, f"#heading(numbering: none)[{h}]\n{S}")
B = '#let bib = bytes("@article{a, title={稻田的研究}, author={王, 小明}, journal={农学学报}, year={2001}, volume={3}, pages={1--4}}\\n@book{b, title={Rice fields}, author={Lee, Ann}, publisher={出版社}, year={2003}}")\n'
for n, t in dict(title='[参考文献]', gaps="[参#h(1em)考#h(1em)文#h(1em)献]", auto="auto", english="[References]", both="[参考文献 References]").items():
    for lang in ("zh", "ja", "en"):
        case(f"h-bib-{n}-{lang}", f"As @a and @b say.\n#bibliography(bib, title: {t})", head=f'#set text(lang: "{lang}")\n' + B)
T = "table(columns: 2, table.header([品种], [重量]), [早稻], [12], [晚稻], [14])"
case("fig", "#figure(rect(width: 3cm)[水], caption: [水稻的重量。])")
case("h-fig-wide", "#figure(rect(width: 12cm, height: 2cm)[水], placement: top, scope: \"parent\", caption: [水稻的重量（单位：kg）。])")
case("tab", f"#figure({T}, caption: [水稻的重量。]) <t>\n见@t。")
case("h-tab-word", f"#figure({T}, supplement: [表], caption: [水稻的重量。])", head='#set text(lang: "en")\n')
case("h-tab-note", f"#figure({T}, caption: [水稻的重量。#footnote[手工计数。]])")
case("h-tab-long", "#figure(table(columns: 2, table.header([品种], [重量])," + ", ".join("[早稻], [12]" for _ in range(60)) + "), caption: [长表。])\n#show figure: set block(breakable: true)")
case("h-alg", '#figure(kind: "algorithm", supplement: [算法], caption: [求重量])[\n+ 读入水稻\n+ *for* 每一株 *do*\n  + 称重\n+ 输出]')
case("h-code", "#figure(raw(block: true, lang: \"py\", \"x = 1  # 重量\\nprint(x)\"), caption: [程序。])")
case("h-sub", "#figure(grid(columns: 2, figure(rect[甲], caption: [左图]), figure(rect[乙], caption: [右图])), caption: [两图。])")
THM = '#let thm(k, n, b) = block[*#k* (#n). _#b _]\n'
case("h-thm", THM + "#thm([定理 1], [重量定理], [水稻有重量。])\n\n_证明._ 显然。 $square$")
case("h-thm-en", THM + "#thm([Theorem 1], [重量定理], [水稻有重量。])")
case("h-eq", '$ x = cases(1 "若下雨", 0 "否则") $ <e>\n$ y = "重量"/2 $')
case("h-foot", "水稻#footnote[早稻与晚稻。]很重。")
case("h-list", "+ 早稻\n+ 晚稻\n- 重\n/ 甲: 乙")
case("h-runin", "==== 方法\n早稻很重。")
case("h-quote", "#quote(block: true, attribution: [王])[水稻很重。]")
case("h-link", "#link(\"https://example.org\")[网站]与`代码`。")
case("h-title-sub", S, title="稻田的重量——以南方为例", author="王小明#super[1]，李小红#super[2]", place="#super[1]测试大学 #super[2]农学院")
case("h-abstract", S, full="*摘要：*水稻的重量随雨量增加。这是一个很短的摘要，但是它说明了一切，也说明了水稻的重量和雨量之间的关系。\n\n*关键词：*水稻；重量；雨量")
case("h-abstract-ja", S, head='#set text(lang: "ja")\n', title="稲の重さについて", author="山田太郎", place="試験大学", full="*概要* 稲の重さは雨の量とともに増える。これは短い概要であるが、すべてを説明している。\n\n*キーワード* 稲、重さ")
case("h-ko", "= 연구 방법\n벼는 무겁다.", head='#set text(lang: "ko")\n', title="벼의 무게", author="김철수", place="시험대학교")
case("h-en-title", "= Method\n" + S, head='#set text(lang: "en")\n', title="The weight of 稻田")
case("h-en-name", "= Method\n" + S, head='#set text(lang: "en")\n', title="The weight of rice", author="Wang Xiaoming (王小明)", place="Test University")
case("h-en-heading", "= Method 方法\n" + S + "\n== Results 结果\n" + S, head='#set text(lang: "en")\n', title="The weight of rice", author="Ann Lee", place="Test University")
case("h-ja-heading", '#set heading(numbering: "1.1")\n= はじめに\n稲は重い。\n== 方法とカタカナ\n' + S, head='#set text(lang: "ja")\n')


def main():
    out, binary = sys.argv[1:3]
    only = sys.argv[3] if len(sys.argv) > 3 else ""
    journals = (sys.argv[4] if len(sys.argv) > 4 else ALL).split()
    score = {}
    for name, source in C.items():
        if not re.search(only, name):
            continue
        p = f"{out}/p/{name}"
        os.makedirs(p, exist_ok=True)
        open(p + "/paper.typ", "w").write(source)
        for j in journals:
            o = f"{out}/o/{name}-{j}"
            run = subprocess.run([binary, "export", p + "/paper.typ", "-j", j, "-o", o, "--force"], capture_output=True, text=True)
            bad = []
            if run.returncode:
                bad = [run.stderr[-300:]]
            else:
                made = subprocess.run(["latexmk", "-pdf", "-interaction=nonstopmode", "paper.tex"], cwd=o, capture_output=True, text=True, errors="replace")
                log = open(o + "/paper.log", errors="replace").read() if os.path.exists(o + "/paper.log") else "! no log"
                bad = re.findall(r"^! .*", log, re.M)[:2] + re.findall(r"^Missing character.*", log, re.M)[:1]
                if made.returncode and not bad:
                    bad = [l for l in made.stdout.splitlines() if "rror" in l][-2:] or ["latexmk fails"]
            if bad:
                print(name, j, bad)
            part = score.setdefault(name.startswith("h-"), [0, 0])
            part[0] += not bad
            part[1] += 1
    for held, (good, total) in sorted(score.items()):
        print("held out:" if held else "own:", good, "of", total)


if __name__ == "__main__":
    main()
