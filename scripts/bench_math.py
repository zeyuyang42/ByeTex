"""Equation and algorithm scoring for the agent benchmark (scripts/bench.py).

Source text cannot be compared: an agent may write `f_n (x)`, `f_(n)(x)` or a helper
function, and all are right. So both sides are RENDERED, one equation per page, and
the glyphs are compared: which symbols, at which script size, in what arrangement.

* LaTeX side: every equation in the paper's source, under the paper's own preamble.
* Typst side: every equation Typst itself reports for the finished document
  (`query(math.equation)`), so helper functions and templates have already run.

Only rendering needs tectonic, typst and pymupdf; the comparison is stdlib-only.
What it cannot see: a lost \\mathbb or \\mathbf (alphabets fold to plain letters),
delimiters, punctuation, primes, dots and accents.
"""

import re
import shutil
import subprocess
import unicodedata
from collections import Counter
from difflib import SequenceMatcher
from pathlib import Path

_INPUT = re.compile(r"\\(?:input|include|subfile)\s*\{([^}#]+)\}")


def inline_inputs(main: Path) -> str:
    """The paper as one comment-free text, each included file in its place."""
    from bench_score import strip_comments

    def read(path: Path, depth: int) -> str:
        def put(m) -> str:
            name = m[1].strip()
            for d in (main.parent, path.parent):
                for f in (d / f"{name}.tex", d / name):
                    if depth < 20 and f.is_file():
                        return read(f, depth + 1)
            return ""
        return _INPUT.sub(put, strip_comments(path.read_text(errors="replace")))
    return read(main, 0)


# ── finding equations in LaTeX ───────────────────────────────────────────────

_ENVS = "equation|align|gather|multline|eqnarray|displaymath|math|flalign|alignat"
_MATH = re.compile(
    r"\\\\"                                                        # a line break, not \[
    r"|\\[$%]"
    r"|\\begin\{(?P<verb>verbatim|lstlisting|minted|comment)\*?\}.*?\\end\{(?P=verb)\*?\}"
    rf"|\\begin\{{(?P<env>(?:{_ENVS})\*?)\}}(?P<envbody>.*?)\\end\{{(?P=env)\}}"
    r"|\$\$(?P<dd>.*?)\$\$"
    r"|\$(?P<d>(?:\\.|[^$\\])+)\$"
    r"|\\\((?P<p>.*?)\\\)"
    r"|\\\[(?P<b>.*?)\\\]", re.S)


def _clean(tex: str) -> str:
    tex = re.sub(r"\\(label|tag)\*?\s*\{[^{}]*\}|\\(nonumber|notag)\b", "", tex)
    return " ".join(tex.replace("{split}", "{aligned}").split())


def extract_math(tex: str) -> list[dict]:
    """Every equation of a comment-free LaTeX body, in order, each on one line."""
    out = []
    for m in _MATH.finditer(tex):
        env, display = m["env"], True
        if env:
            name, body = env.rstrip("*"), m["envbody"]
            if name == "alignat":
                body = re.sub(r"^\s*\{\d+\}", "", body)
            body = _clean(body)
            if name in ("align", "flalign", "alignat", "eqnarray"):
                body = rf"\begin{{aligned}}{body}\end{{aligned}}"
            elif name in ("gather", "multline"):
                body = rf"\begin{{gathered}}{body}\end{{gathered}}"
            display = name != "math"
        else:
            body = next((m[g] for g in ("dd", "d", "p", "b") if m[g] is not None), None)
            if body is None:
                continue
            display = m["dd"] is not None or m["b"] is not None
            body = _clean(body)
        if body:
            out.append({"tex": body, "display": display})
    return out


_DEFINES = re.compile(r"\\(?:(?:re)?newcommand|providecommand|DeclareMathOperator)\*?\s*(?:\{\\[^{}]+\}|\\[a-zA-Z]+)"
                      r"\s*(?:\[[^\]]*\]\s*)*(?=\{)|\\def\s*\\[a-zA-Z]+[^{}\n]*(?=\{)")


def hoist_macros(body: str) -> tuple[list[str], str]:
    """Pull macro definitions out of the document body: each equation is typeset away
    from its surroundings, so it needs them up front."""
    defs, rest, last = [], [], 0
    for m in _DEFINES.finditer(body):
        if m.start() < last:
            continue
        end = m.end() + len(_braced(body, m.end())) + 2
        defs.append(body[m.start():end])
        rest.append(body[last:m.start()])
        last = end
    return defs, "".join(rest) + body[last:]


# ── glyph signatures: [(char, script level, x, y)] ───────────────────────────

# NFKC folds these onto their variant (phi and varphi are different symbols).
_VARIANTS = {"PHI SYMBOL": "ϕ", "EPSILON SYMBOL": "ϵ", "THETA SYMBOL": "ϑ",
             "RHO SYMBOL": "ϱ", "PI SYMBOL": "ϖ", "KAPPA SYMBOL": "ϰ"}
_NAMED = {"ϕ": "PHI SYMBOL", "ϵ": "EPSILON SYMBOL", "ϑ": "THETA SYMBOL",
          "ϱ": "RHO SYMBOL", "ϖ": "PI SYMBOL", "ϰ": "KAPPA SYMBOL"}
_ALIAS = {"−": "-", "⫫": "⊥⊥", "⟂": "⊥", "∗": "*", "⋆": "*", "∕": "/", "⁄": "/", "ℓ": "ℓ",
          "∆": "Δ", "Ω": "Ω", "µ": "μ", "ı": "i", "ȷ": "j", "≔": "=",
          "⋅": "·", "∙": "·", "⋯": "···", "⟶": "→", "⟵": "←", "⟹": "⇒", "⟸": "⇐", "⟺": "⇔", "⟷": "↔", "↦": "→"}
# CMEX slots that carry no Unicode name: (text size, display size) of each operator.
# Everything else in that font is a delimiter piece, a radical or a wide accent.
_CMEX = {chr(slot): op for op, slots in {
    "∮": (0x48, 0x49), "⨀": (0x4A, 0x4B), "⨁": (0x4C, 0x4D), "⨂": (0x4E, 0x4F),
    "∑": (0x50, 0x58), "∏": (0x51, 0x59), "∫": (0x52, 0x5A), "⋃": (0x53, 0x5B),
    "⋂": (0x54, 0x5C), "⨄": (0x55, 0x5D), "⋀": (0x56, 0x5E), "⋁": (0x57, 0x5F),
    "∐": (0x60, 0x61)}.items() for slot in slots}
# Drawn from pieces, or drawn as accents, differently by each engine.
_SKIP = set("|∣∥‖~∼˜ˆ^¯ˉ√⏞⏟⏠⏡⎵⎴¬")


def normalize(ch: str, font: str = "") -> str:
    if "CMEX" in font:
        ch = {"⊗": "⨂", "⊕": "⨁", "⊙": "⨀"}.get(ch, ch)
        if ch.isascii():
            return _CMEX.get(ch, "")
    if "CMSY" in font and ch.isascii():
        if ch == "\\":
            return "∖"
        if not ch.isalpha():  # unnamed slots: the tail of ↦, the stroke of ≠
            return ""
    name = unicodedata.name(ch, "")
    for suffix, sym in _VARIANTS.items():
        if name.endswith(suffix) and (ch in _NAMED or name.startswith("MATHEMATICAL")):
            return sym
    if ch in _ALIAS:
        return _ALIAS[ch]
    if ch in _SKIP:
        return ""
    out = ""
    for c in unicodedata.normalize("NFKD", ch):
        c = _ALIAS.get(c, c)
        if c in _SKIP:
            continue
        cat = unicodedata.category(c[0])
        # Bracket pieces (⎛, ⌠ …) are category Sm but only ever parts of delimiters.
        if c[0].isalnum() or c in "/*-·" or (cat in ("Sm", "So") and not 0x2320 <= ord(c[0]) <= 0x23B7):
            out += c
    return out


def join_arrows(s: list) -> list:
    """TeX builds long arrows from minus signs butted against a head."""
    drop = set()
    for head, step in (("→", -1), ("⇒", -1), ("←", 1), ("⇐", 1)):
        for c in (c for c in s if c[0] == head):
            x = c[2]
            while near := [((d[2] - x) * step, k) for k, d in enumerate(s)
                           if k not in drop and d[0] in "-=" and d[1] == c[1]
                           and abs(d[3] - c[3]) < 1 and 0 <= (d[2] - x) * step < 10]:
                k = min(near)[1]
                drop.add(k)
                x = s[k][2]
    return [c for k, c in enumerate(s) if k not in drop]


def _glyphs(s) -> str:
    return "".join(sorted(c for c, *_ in s or () if c != "/"))


def _levels(s) -> Counter:
    return Counter((c, lv) for c, lv, *_ in s if c != "/")


def diff(a: list, b: list) -> str | None:
    """None when `b` shows the same maths as `a`, else the kind of difference."""
    if _glyphs(a) != _glyphs(b):
        return "symbols"
    if _levels(a) != _levels(b):
        # a/b set as a stacked fraction: usually the same maths, sometimes not
        # (1/2n regroups), and the glyphs alone cannot say which.
        return "slash" if sum(c[0] == "/" for c in a) > sum(c[0] == "/" for c in b) else "script level"

    def grouped(s):
        d: dict = {}
        for c in sorted((c for c in s if c[0] != "/"), key=lambda c: (c[2], c[3])):
            d.setdefault(c[:2], []).append(c)
        return d
    ga, gb = grouped(a), grouped(b)
    pairs = [p for k in ga for p in zip(ga[k], gb[k])]
    # Breaking a line changes heights and reading order without changing the maths.
    def height(s):
        return max(c[3] for c in s) - min(c[3] for c in s) if s else 0
    if height(b) > height(a) + 10:
        return None
    if height(a) < 14:  # one row, no display fractions: scripts are above or below
        def sides(s):
            level0 = Counter(c[3] for c in s if c[1] == 0)
            base = level0.most_common(1)[0][0] if level0 else None
            return Counter((c[0], c[1], c[3] > base) for c in s
                           if c[1] and base is not None and abs(c[3] - base) > 1)
        if sides(a) != sides(b) and sides(a).total() == sides(b).total():
            return "position"
    pairs.sort(key=lambda t: t[0][2])
    if any(p2[2] - p[2] > 3 and q2[2] - q[2] < -3 for (p, q), (p2, q2) in zip(pairs, pairs[1:])):
        return "order"
    return None


def match(want: list, have: list) -> list[str | None]:
    """A verdict per wanted equation. Merging, splitting or moving equations is an
    editing choice and passes; each output equation is used at most once."""
    want = [s or [] for s in want]
    kw, kh = [_glyphs(s) for s in want], [_glyphs(s) for s in have]
    verdict: list = ["missing"] * len(want)
    free = set(range(len(have)))
    gaps = []
    for op, i1, i2, j1, j2 in SequenceMatcher(None, kw, kh, autojunk=False).get_opcodes():
        if op == "equal":
            for i, j in zip(range(i1, i2), range(j1, j2)):
                verdict[i] = diff(want[i], have[j])
                free.discard(j)
        elif i2 > i1:
            gaps.append((i1, i2, j1, j2))
    for i1, i2, j1, j2 in gaps:
        # Regrouped: some run of outputs holds exactly the glyphs of some run of inputs.
        i = i1
        while i < i2:
            hit = next(((n, j, m) for n in range(1, min(6, i2 - i) + 1)
                        for j in range(j1, j2) for m in range(1, min(6, j2 - j) + 1)
                        if (n > 1 or m > 1) and all(x in free for x in range(j, j + m))
                        and "".join(sorted("".join(kw[i:i + n]))) == "".join(sorted("".join(kh[j:j + m])))
                        and "".join(kw[i:i + n])), None)
            if hit is None:
                i += 1
                continue
            n, j, m = hit
            a, b = sum(want[i:i + n], []), sum(have[j:j + m], [])
            v = None if _levels(a) == _levels(b) else diff(a, b)
            for x in range(i, i + n):
                verdict[x] = v
            free -= set(range(j, j + m))
            i += n
    pool: dict = {}
    for j in sorted(free):
        pool.setdefault(kh[j], []).append(j)
    for i, v in enumerate(verdict):
        if v == "missing" and pool.get(kw[i]):
            verdict[i] = diff(want[i], have[pool[kw[i]].pop(0)])
    # Still missing, but something else sits in the same place: it came out wrong.
    for i1, i2, j1, j2 in gaps:
        if i2 - i1 == j2 - j1:
            for i, j in zip(range(i1, i2), range(j1, j2)):
                if verdict[i] == "missing" and set(kw[i]) & set(kh[j]):
                    verdict[i] = "symbols"
    return verdict


def summarize(equations: list[dict], want: list, have: list, full: list | None = None) -> dict:
    """`want[i]` is None where LaTeX could not typeset equation i on its own. `full` is
    `want` again with \\tfrac and \\dfrac as \\frac: fraction size is not maths."""
    keep = [i for i, s in enumerate(want)
            if s is not None and any(c[0].isalpha() for c in s)]  # `$100$` may be plain text
    verdicts = match([want[i] for i in keep], have)
    if full:
        again = match([full[i] for i in keep], have)
        verdicts = [None if v and full[i] is not None and w is None else v
                    for i, v, w in zip(keep, verdicts, again)]
    wrong = [{"tex": equations[i]["tex"][:200], "why": v}
             for i, v in zip(keep, verdicts) if v not in (None, "slash")]
    return {
        "math_recall": 1 - len(wrong) / len(keep) if keep else None,
        "math_total": len(keep),
        "math_untestable": sum(s is None for s in want),
        "math_slash_restyled": verdicts.count("slash"),
        "math_wrong_kinds": dict(Counter(w["why"] for w in wrong)),
        "math_wrong": wrong,
    }


# ── rendering ────────────────────────────────────────────────────────────────

_PAGE_IN = 60  # wide enough that no equation wraps, and unlike any real page


def _signature(page) -> list:
    import pymupdf

    out = []
    for block in page.get_text("rawdict", flags=pymupdf.TEXT_CID_FOR_UNKNOWN_UNICODE)["blocks"]:
        for line in block.get("lines", []):
            for span in line["spans"]:
                level = 0 if span["size"] > 8.5 else 1 if span["size"] > 6 else 2
                for ch in span["chars"]:
                    x, y = ch["origin"]
                    out += [(c, level, x, y) for c in normalize(ch["c"], span["font"])]
    return join_arrows(out)


_MARK = re.compile(r"QQ(\d+)QQ")


def split_marker(s: list) -> tuple[int, list] | None:
    """A page opens with `QQ<n>QQ` on its own line, far above equation n."""
    m = _MARK.search("".join(c[0] for c in s))
    if not m:
        return None
    return int(m.group(1)), [c for c in s[m.end():]]


def error_lines(stderr: str, main: str) -> set[int]:
    """Lines of `main` that tectonic reports errors for, or that open what never closes."""
    return {int(n) for pair in re.findall(
        rf"^error: {re.escape(main)}:(\d+):|on input line (\d+)\s+ended by", stderr, re.M)
        for n in pair if n}


def latex_signatures(tex: str, src: Path, scratch: Path, extra: str = "") -> tuple[list[dict], list]:
    """Render each equation of `tex` (comment-free, inputs inlined) on its own page."""
    import pymupdf

    preamble, _, body = tex.partition(r"\begin{document}")
    defs, body = hoist_macros(body.partition(r"\end{document}")[0])
    eqs = extract_math(body)
    if not eqs:
        return [], []
    # Bitmap-only fonts cannot be embedded here; the alphabet is not compared anyway.
    preamble = re.sub(r"\\usepackage(\[[^\]]*\])?\{(bbm|dsfont)\}",
                      r"\\providecommand{\\mathbbm}[1]{\\mathbb{#1}}\\providecommand{\\mathds}[1]{\\mathbb{#1}}", preamble)
    # Runs external programs; irrelevant to equations.
    preamble = re.sub(r"\\(usepackage|RequirePackage)(\[[^\]]*\])?\{(minted|svg)\}|\\pdfoutput\s*=\s*\d", "", preamble)
    head = (preamble + "\\begin{document}\n" + "\n".join([*defs, extra]) + "\n"
            "\\shipout\\hbox{}\n"  # first-page hooks (hyperref, …) may fail here harmlessly
            f"\\pdfpagewidth={_PAGE_IN}in \\pdfpageheight=20in \\fontsize{{10}}{{12}}\\selectfont\n")
    first = head.count("\n") + 1
    bad: set[int] = set()
    work = scratch / "eqs-latex"
    shutil.rmtree(work, ignore_errors=True)
    shutil.copytree(src, work)
    main = work / "bench-eqs.tex"
    for _ in range(12):
        lines = [r"\shipout\vbox{\hbox{\rmfamily QQ%dQQ}\vskip 100pt\hbox{%s}}" % (
            i, "" if i in bad else f"${chr(92) + 'displaystyle ' if e['display'] else ''}{e['tex']}$")
            for i, e in enumerate(eqs)]
        main.write_text(head + "\n".join(lines) + "\n\\end{document}\n")
        r = subprocess.run(["tectonic", "-Z", "continue-on-errors", main.name],
                           cwd=work, capture_output=True, text=True)
        new = {n - first for n in error_lines(r.stderr, main.name)}
        new = {n for n in new if 0 <= n < len(eqs)} - bad
        if not new:
            break
        bad |= new
    pdf = main.with_suffix(".pdf")
    if not pdf.exists():
        raise RuntimeError(f"LaTeX equations did not render:\n{r.stderr[-1500:]}")
    pages = dict(m for p in pymupdf.open(pdf) if (m := split_marker(_signature(p))))
    if set(pages) != set(range(len(eqs))):
        raise RuntimeError(f"{len(pages)} pages for {len(eqs)} LaTeX equations")
    return eqs, [None if i in bad else pages[i] for i in range(len(eqs))]


# Styling set inside an included file stays there, so equations print in the default
# math font at 10pt whatever the document chose.
_WRAPPER = """\
#include "%s"
#[] <bench-end>
#set text(size: 10pt)
#context for e in query(selector(math.equation).before(<bench-end>)) {
  page(width: %din, height: 20in, margin: 1in, columns: 1, header: none, footer: none,
    numbering: none, math.equation(block: e.block, numbering: none, e.body))
}
"""


def typst_signatures(out: Path, main: str, scratch: Path) -> list:
    import pymupdf

    work = scratch / "eqs-typst"
    shutil.rmtree(work, ignore_errors=True)
    shutil.copytree(out, work)
    (work / "bench-eqs.typ").write_text(_WRAPPER % (main, _PAGE_IN))
    r = subprocess.run(["typst", "compile", "--no-pdf-tags", "bench-eqs.typ", "bench-eqs.pdf"],
                       cwd=work, capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(f"Typst equations did not render:\n{r.stderr[-1500:]}")
    return [_signature(p) for p in pymupdf.open(work / "bench-eqs.pdf") if p.rect.width > 4000]


def score_math(tex: str, src: Path, out: Path, scratch: Path, main: str = "main.typ") -> dict:
    eqs, want = latex_signatures(tex, src, scratch)
    full = None
    if re.search(r"\\[td]frac", tex):
        _, full = latex_signatures(tex, src, scratch / "full", r"\let\tfrac\frac\let\dfrac\frac")
    return summarize(eqs, want, typst_signatures(out, main, scratch), full)


# ── algorithms ───────────────────────────────────────────────────────────────

_ALGO = re.compile(r"\\begin\{algorithm\*?\}(.*?)\\end\{algorithm\*?\}", re.S)
_ALGIC = re.compile(r"\\begin\{algorithmic\}(.*?)\\end\{algorithmic\}", re.S)
_STEP = {"state": "{}", "require": "require {}", "ensure": "ensure {}", "return": "return {}",
         "if": "if {} then", "elsif": "else if {} then", "else": "else {}", "for": "for {} do",
         "forall": "for all {} do", "while": "while {} do", "repeat": "repeat {}", "until": "until {}",
         "input": "input {}", "output": "output {}", "loop": "loop {}"}
_STEP_CMD = re.compile(r"\\(statex|state|require|ensure|return|if|elsif|elseif|else|forall|for|while|repeat|until"
                       r"|input|output|loop|end[a-z]*)(?![a-zA-Z])", re.I)


def _words(text: str) -> list[str]:
    return [w.lower() for w in re.findall(r"[A-Za-z]{2,}", unicodedata.normalize("NFKC", text))]


def _plain(tex: str) -> str:
    tex = re.sub(r"\\label\s*\{[^}]*\}|\$[^$]*\$|\\\(.*?\\\)|\\(?:eq|c|C)?ref\s*\{[^}]*\}"
                 r"|\\cite[a-z]*\s*(?:\[[^\]]*\])*\{[^}]*\}", " ", tex, flags=re.S)
    return re.sub(r"\\[a-zA-Z]+\*?", " ", tex)


def _braced(tex: str, start: int) -> str:
    depth = 0
    for i in range(start, len(tex)):
        depth += (tex[i] == "{") - (tex[i] == "}")
        if depth == 0:
            return tex[start + 1:i]
    return tex[start + 1:]


def algorithm_steps(tex: str) -> list[list[list[str]]]:
    """Per algorithm, the words each typeset line must show. Understands algorithmic
    and algpseudocode; anything else gives an empty list, which is not a pass."""
    out = []
    for m in _ALGO.finditer(tex):
        body, steps = m.group(1), []
        if inner := _ALGIC.search(body):
            if (c := re.search(r"\\caption\s*(?:\[[^\]]*\])?\s*(?=\{)", body)):
                steps.append(["algorithm", *_words(_plain(_braced(body, c.end())))])
            code = inner.group(1)
            cmds = list(_STEP_CMD.finditer(code))
            for k, cmd in enumerate(cmds):
                name = cmd.group(1).lower().replace("statex", "state").replace("elseif", "elsif")
                if name.startswith("end"):
                    continue
                text = code[cmd.end():cmds[k + 1].start() if k + 1 < len(cmds) else len(code)]
                if words := _words(_STEP[name].format(_plain(text))):
                    steps.append(words)
        out.append(steps)
    return out


def _shows(step: list[str], lines: list[list[str]], i: int) -> bool:
    """`step` starts on line i and reads on from there, wrapping if it must."""
    if step[0] not in lines[i][:3]:
        return False
    seen = [w for line in lines[i:i + 6] for w in line][:2 * len(step) + 6]
    it = iter(seen)
    return all(w in it for w in step)


def algorithm_recall(tex: str, out_text: str) -> dict:
    algos = algorithm_steps(tex)
    # Text extraction splits words at line ends, never joins them.
    lines = [w for line in out_text.splitlines() if (w := _words(line))]
    total, missing = 0, []
    for steps in algos:
        size = 4 * len(steps) + 10
        shown = [{i for i in range(len(lines)) if _shows(s, lines, i)} for s in steps]
        # Judge inside the one stretch of the paper that fits best, so a short step
        # like "return" cannot be satisfied by prose pages away.
        starts = {0} | {i for s in shown for i in s}
        best = max(starts, key=lambda a: sum(any(a <= i < a + size for i in s) for s in shown))
        for step, s in zip(steps, shown):
            total += 1
            if not any(best <= i < best + size for i in s):
                missing.append(" ".join(step))
    return {"algorithm_recall": 1 - len(missing) / total if total else None,
            "algorithms_total": len(algos), "algorithm_steps_missing": missing}
