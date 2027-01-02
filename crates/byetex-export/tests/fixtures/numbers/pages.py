"""Compares equation numbers, and those of references, on the pages of Typst and LaTeX.

  python pages.py --typst TYPST --byetex BYETEX --packages DIR --work DIR [--only REGEX] [--want]

Needs PyMuPDF and a TeX installation. `--want` writes what Typst prints to wanted.txt, which
`tests/numbers.rs` checks the LaTeX against without a TeX installation."""
import argparse, collections, os, re, shutil, subprocess
from concurrent.futures import ThreadPoolExecutor
import pymupdf

HERE = os.path.dirname(os.path.abspath(__file__))
JOURNALS = "ieee acm-sigconf prl elsevier lncs".split()
TWO_COLUMNS = {"ieee", "acm-sigconf", "prl", "aas", "mnras", "quantum"}
WIDE_ABSTRACT = {"abstract": {"prl"}}  # it runs across both columns
SIGNS = str.maketrans({"⋆": "*", "∗": "*", "★": "*", "′": "'", "’": "'", "–": "-", "−": "-", "—": "-"})
NUMBER = re.compile(r"(Eq\. ?)?(\d[\d.'a-z-]{0,7}|[A-Z]{1,2}[.-]?\d{0,2}|LP|[*†‡§¶]{1,3}|[ivx]{1,5})")


def cases():
    parts, out = {}, collections.OrderedDict()
    for chunk in open(HERE + "/cases.txt", encoding="utf8").read().split("@@ ")[1:]:
        head, text = chunk.split("\n", 1)
        kind, rest = head.split(" ", 1)
        name, _, uses = rest.partition(":")
        if kind == "part":
            parts[name] = text
        else:
            uses = uses.split()
            out[name] = "".join(parts[p] for p in uses if p == "head") + text + "".join(parts[p] for p in uses if p != "head")
    return out


def bare(word):
    word = word.translate(SIGNS).strip(",;:")
    word = word.strip("()[]").rstrip(".")
    return re.sub(r"^Eq\. ?", "", word)


def is_number(word):
    word = word.translate(SIGNS)
    return bool(NUMBER.fullmatch(word.strip("()[]").rstrip("."))) and (word[0] in "([" or re.fullmatch(r"\d+\.", word) is not None)


def numbers(pdf, columns):
    """{marker: [numbers]}, {reference: [numbers]}"""
    eqs, text = collections.OrderedDict(), ""
    for page in pymupdf.open(pdf):
        words = [w[:5] for w in page.get_text("words", sort=False)]
        joined = []
        for w in words:  # `(Eq. 1)`, `(⋆)` in several fonts
            if joined and (joined[-1][4] in ("(Eq.", "(", "[") or re.fullmatch(r"[(\[][^)\]]{1,5}", joined[-1][4]) and w[4] in (")", "]", "')", "′)")) and abs(joined[-1][3] - w[3]) < 6:
                l = joined.pop()
                w = (l[0], min(l[1], w[1]), w[2], max(l[3], w[3]), l[4] + w[4])
            joined.append(w)
        mid = page.rect.width / 2
        side = lambda x: columns and x > mid
        marks = [w for w in joined if re.fullmatch(r"[qrst]([a-z])\1?", w[4])]
        for w in marks:
            eqs.setdefault(w[4][:2], [])
        rows = collections.defaultdict(list)
        for w in marks:
            rows[(w[4][:2], side(w[0]))].append(w)
        for w in joined:
            if not is_number(w[4]):
                continue
            y = (w[1] + w[3]) / 2
            best = None
            for (name, s), ws in rows.items():
                if s != side((w[0] + w[2]) / 2):
                    continue
                top, end = min(m[1] for m in ws), max(m[3] for m in ws)
                off = max(top - y, y - end, 0)
                apart = min(max(m[0] - w[2], w[0] - m[2]) for m in ws)
                if off < 2 and apart > 8 and (best is None or off < best[0]):
                    best = (off, name)
            if best:
                eqs[best[1]].append((page.number, y, bare(w[4])))
        text += " " + " ".join(w[4] for w in words)
    refs = {}
    for m in re.finditer(r"\b((?:RR|SS|UU|VV)\d)\b(.*?);", text):
        found = re.split(r"[\s(),–—\[\]~]+", m[2].replace("–", " "))
        refs.setdefault(m[1], [bare(f) for f in found if f and re.fullmatch(NUMBER, bare(f)) and not re.fullmatch("[A-Z]{3,}", f)])
    return {k: [n for *_, n in sorted(v)] for k, v in eqs.items()}, refs


def run(cmd, cwd=None, timeout=120):
    try:
        return subprocess.run(cmd, cwd=cwd, timeout=timeout, stdout=subprocess.PIPE, stderr=subprocess.STDOUT).stdout.decode("utf8", "replace")
    except subprocess.TimeoutExpired:
        return "timeout"


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    for name in ("typst", "byetex", "packages", "work"):
        ap.add_argument("--" + name)
    ap.add_argument("--only", default="")
    ap.add_argument("--journals", default=",".join(JOURNALS))
    ap.add_argument("--want", action="store_true")
    a = ap.parse_args()
    a.work = os.path.abspath(a.work)
    want, lines = {}, []
    todo = [(n, s) for n, s in cases().items() if re.search(a.only, n)]
    for name, source in todo:
        d = f"{a.work}/{name}"
        os.makedirs(d, exist_ok=True)
        open(d + "/paper.typ", "w", encoding="utf8").write(source)
        log = run([a.typst, "compile", "--package-path", a.packages, d + "/paper.typ", d + "/typst.pdf"])
        if "error" in log:
            print(name, "Typst:", log[:600])
            continue
        want[name] = numbers(d + "/typst.pdf", False)
        show = lambda t: " ".join(f"{k}={','.join(v)}" for k, v in t.items())
        lines.append(f"{name}: {show(want[name][0])} | {show(want[name][1])}\n")
    if a.want:
        open(HERE + "/wanted.txt", "w", encoding="utf8").writelines(lines)
        return

    def job(which):
        name, journal = which
        out = f"{a.work}/{name}/{journal}"
        shutil.rmtree(out, ignore_errors=True)
        run([a.byetex, "export", f"{a.work}/{name}/paper.typ", "-j", journal, "-o", out, "--force", "--package-path", a.packages])
        log = run(["latexmk", "-pdf", "-interaction=nonstopmode", "paper.tex"], cwd=out)
        if not os.path.exists(out + "/paper.pdf"):
            return name, journal, None, log[-500:]
        errors = re.findall(r"^! .*", open(out + "/paper.log", encoding="utf8", errors="replace").read(), re.M)
        return name, journal, numbers(out + "/paper.pdf", journal in TWO_COLUMNS - WIDE_ABSTRACT.get(name, set())), errors

    total = collections.defaultdict(lambda: [0, 0, 0, 0])
    with ThreadPoolExecutor(2) as pool:
        for name, journal, got, log in pool.map(job, [(n, j) for n in want for j in a.journals.split(",")]):
            t, wrong = total[journal], []
            for i, wanted in enumerate(want[name]):
                for key, value in wanted.items():
                    found = got[i].get(key) if got else None
                    t[2 * i + 1] += 1
                    t[2 * i] += found == value
                    if found != value:
                        wrong.append(f"{key} {','.join(value) or '-'}→{'?' if found is None else ','.join(found) or '-'}")
            if wrong or log:
                print(f"{name} {journal}:", "; ".join(wrong), log or "")
    for journal, t in [*total.items(), ("all", [sum(t[i] for t in total.values()) for i in range(4)])]:
        print(f"{journal}: equations {t[0]} of {t[1]}, references {t[2]} of {t[3]}")


if __name__ == "__main__":
    main()
