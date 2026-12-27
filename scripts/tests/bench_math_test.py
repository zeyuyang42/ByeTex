#!/usr/bin/env python3
# requires: none
"""Equation and algorithm scoring, pure parts (scripts/bench_math.py)."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import bench_math as bm  # noqa: E402

fails: list[str] = []


def check(cond, desc):
    print(("ok   " if cond else "FAIL ") + desc)
    if not cond:
        fails.append(desc)


# ── extraction ───────────────────────────────────────────────────────────────
TEX = r"""
Costs \$5 and $x_1$ \\[2pt] next \(y\).
\begin{align} a &= b \label{eq:a} \\ c &= d \nonumber \end{align}
\begin{verbatim} $no$ \end{verbatim}
\[ z \] $$ w $$
\begin{equation*} \begin{split} p &= q \end{split} \end{equation*}
"""
got = bm.extract_math(TEX)
check([e["display"] for e in got] == [False, False, True, True, True, True], "finds each equation in order")
check(got[0]["tex"] == "x_1" and got[1]["tex"] == "y", "escaped dollar and \\\\[2pt] are not math")
check("label" not in got[2]["tex"] and "nonumber" not in got[2]["tex"], "labels and \\nonumber are dropped")
check(r"\begin{aligned}" in got[2]["tex"], "align becomes aligned, legal inside a box")
check("split" not in got[5]["tex"], "split becomes aligned")
check(all("\n" not in e["tex"] for e in got), "one source line per equation, so log line numbers identify it")

body = r"See $a$. \newcommand{\tok}[1]{\mathsf{T}_{$#1$}} \DeclareMathOperator*{\argmin}{arg\,min} \def\x#1{y{z}} Then $\tok{b}$."
defs, rest = bm.hoist_macros(body)
check(defs == [r"\newcommand{\tok}[1]{\mathsf{T}_{$#1$}}", r"\DeclareMathOperator*{\argmin}{arg\,min}", r"\def\x#1{y{z}}"],
      "macros defined in the body are found whole")
check([e["tex"] for e in bm.extract_math(rest)] == ["a", r"\tok{b}"], "and a definition is not an equation")

import tempfile
from pathlib import Path
with tempfile.TemporaryDirectory() as d:
    (Path(d) / "s").mkdir()
    (Path(d) / "m.tex").write_text("\\begin{document}\n% \\input{no}\n$a$ \\input{s/one} $c$ \\input{gone}\n\\end{document}")
    (Path(d) / "s/one.tex").write_text("$b$ \\input{two}")
    (Path(d) / "s/two.tex").write_text("$x$")
    got = bm.inline_inputs(Path(d) / "m.tex")
    check([e["tex"] for e in bm.extract_math(got.partition("\\end{document}")[0])] == ["a", "b", "x", "c"],
          "included files are read where they are included, not after the end")

# ── glyphs ───────────────────────────────────────────────────────────────────
check(bm.normalize("𝜙") == bm.normalize("ϕ") != bm.normalize("φ") == bm.normalize("𝜑"), "phi and varphi stay distinct")
check(bm.normalize("𝜖") == bm.normalize("ϵ") != bm.normalize("ε"), "epsilon and varepsilon stay distinct")
check(bm.normalize("ℝ") == "R" and bm.normalize("𝑓") == "f", "math alphabets fold to letters")
check(bm.normalize("≠") == "=" and bm.normalize("−") == "-", "composed relations and minus agree")
check(bm.normalize("⫫") == "⊥⊥", "independence symbol equals two perps")
check(bm.normalize("⋯") == bm.normalize("·") * 3 and bm.normalize("⋅") == bm.normalize("·"), "cdots is three cdots")
check(bm.normalize("⟶") == bm.normalize("→") == "→", "long arrows are arrows")
check(bm.normalize("X", "CMEX10") == "∑" and bm.normalize("O", "ABCDEF+CMEX10") == "⨂", "display operators are read by font slot")
check(bm.normalize("b", "CMEX10") == "" and bm.normalize("X", "CMMI10") == "X", "wide accents are not letters, and other fonts are untouched")
check(bm.normalize("\\", "CMSY10") == bm.normalize("∖") == "∖", "setminus agrees")
check(bm.normalize("↦") == bm.normalize("→") and bm.normalize("7", "CMSY10") == "", "mapsto is an arrow plus a tail piece")
check(bm.normalize("(") == "" and bm.normalize(",") == "", "delimiters and punctuation are not compared")


def sig(text, level=0, x=0.0, y=0.0):
    return [(c, level, x + 6 * i, y) for i, c in enumerate(text)]


fnx = sig("f") + sig("n", 1, 6, 2) + sig("x", 0, 14)
swallowed = sig("f") + sig("n", 1, 6, 2) + sig("x", 1, 12, 2)
check(bm.diff(fnx, fnx) is None, "identical equations agree")
check(bm.diff(fnx, swallowed) == "script level", "arguments swallowed by a subscript are caught")
check(bm.diff(sig("expab"), sig("exp")) == "symbols", "dropped content is caught")
check(bm.diff(sig("ϕ"), sig("φ")) == "symbols", "swapped Greek is caught")
check(bm.diff(sig("a") + sig("n", 1, 6, 3), sig("a") + sig("n", 1, 6, -4)) == "position", "subscript turned superscript is caught")
check(bm.diff(sig("ab"), sig("ba")) == "order", "reordered symbols are caught")
check(bm.diff(sig("a/b"), sig("a", 1, 0, -4) + sig("b", 1, 0, 4)) == "slash", "a/b set as a fraction is its own kind")

stacked = lambda dx: sig("X") + sig("k", 1, 6, 3) + sig("k", 1, 6 + dx, -4)  # noqa: E731
check(bm.diff(stacked(0.5), stacked(-0.5)) is None, "a stacked sub/superscript pair is not confused with itself")
check(bm.diff(sig("a") + sig("n", 1, 6, 1.5), sig("a") + sig("n", 1, 6, 7)) is None, "a subscript hung lower on a tall bracket is still a subscript")
check(bm.diff(sig("ab=cd"), sig("ab") + sig("=cd", 0, 0, 20)) is None, "breaking a long line is not reordering it")
lifted = [("∑", 0, 0, -9)] + sig("a", 0, 9)
check(bm.diff(sig("∑") + sig("a", 0, 9), lifted) is None, "an operator's own anchor height is a font detail")
check(bm.normalize("⊗", "CMEX10") == "⨂" and bm.normalize("⊗", "CMSY10") == "⊗", "a big tensor product is not a small one")
pieces = [("d", 0, 0, 0), ("-", 0, 6, 0), ("-", 0, 11, 0), ("→", 0, 14, 0), ("-", 0, 40, 0)]
check([c[0] for c in bm.join_arrows(pieces)] == ["d", "→", "-"], "arrow shafts are part of the arrow, a distant minus is not")

# ── pairing ──────────────────────────────────────────────────────────────────
want = [sig("ab"), fnx, sig("cd"), sig("ef")]
check(bm.match(want, want) == [None] * 4, "a perfect copy has no mismatches")
check(bm.match(want, [sig("ab"), swallowed, sig("cd"), sig("ef")])[1] == "script level", "one bad equation is pinned to itself")
check(bm.match(want, [sig("ab"), fnx, sig("cdef")]) == [None] * 4, "merging neighbours is not an error")
check(bm.match([sig("cdef")], [sig("cd"), sig("ef")]) == [None], "nor is splitting one")
check(bm.match(want, [sig("ef"), sig("ab"), fnx, sig("cd")]) == [None] * 4, "nor is moving one")
check(bm.match(want, []) == ["missing"] * 4, "nothing out means everything missing")
check(bm.match([sig("ab")] * 3, [sig("ab")]).count("missing") == 2, "one copy cannot stand in for three")

check(bm.match([None, sig("ab")], [sig("ab")]) == ["missing", None], "an equation without a variant does not disturb the rest")
r = bm.summarize([{"tex": r"\tfrac ab"}], [sig("ab", 1)], [sig("ab", 0)], [sig("ab", 0)])
check(r["math_recall"] == 1.0, "a small fraction set at full size is the same maths")
r = bm.summarize([{"tex": r"\tfrac ab"}], [sig("ab", 1)], [sig("ac", 0)], [sig("ab", 0)])
check(r["math_recall"] == 0.0, "but a wrong one is still wrong")
check(bm.split_marker(sig("QQ12QQ") + sig("x", 0, 0, 60)) == (12, sig("x", 0, 0, 60)), "each page says which equation it holds")
check(bm.split_marker(sig("pageXYZQQ3QQx")) == (3, sig("pageXYZQQ3QQx")[12:]), "whatever a package stamps before the marker is dropped")
check(bm.split_marker(sig("xy")) is None, "a page without a marker holds none")
LOG = """error: bench-eqs.tex:12: Missing $ inserted
error: hyperref.sty:99: Undefined control sequence
error: bench-eqs.tex:40: LaTeX Error: \\begin{aligned} on input line 15 ended by \\end{document}."""
check(bm.error_lines(LOG, "bench-eqs.tex") == {12, 15, 40}, "a package's own errors are not blamed on an equation; unclosed environments are traced to where they open")

s = bm.summarize([{"tex": "a"}, {"tex": "b"}, {"tex": "7"}, {"tex": r"\bad"}],
                 [sig("a"), sig("b"), sig("7"), None], [sig("a")])
check(s["math_recall"] == 0.5 and s["math_total"] == 2, "bare numbers and untypesettable math leave the denominator")
check(s["math_untestable"] == 1, "but the untypesettable ones are reported")
check(s["math_wrong"] == [{"tex": "b", "why": "missing"}], "each failure names its source")
check(bm.summarize([], [], [])["math_recall"] is None, "no math is None, not 1.0")

# ── algorithms ───────────────────────────────────────────────────────────────
ALGO = r"""
\begin{algorithm}[t]
\caption{Fast wild bootstrap}\label{alg:x}
\begin{algorithmic}[1]
\REQUIRE Samples $x_i$, level $\alpha$
\FOR{$i = 1$ to $n$}
\STATE Compute the kernel matrix $K$ \COMMENT{cached}
\IF{the statistic is large}
\STATE reject the hypothesis
\ENDIF
\ENDFOR
\RETURN decision
\end{algorithmic}
\end{algorithm}
"""
steps = bm.algorithm_steps(ALGO)
check(len(steps) == 1 and steps[0][0] == ["algorithm", "fast", "wild", "bootstrap"], "the caption is a step")
check(["if", "the", "statistic", "is", "large", "then"] in steps[0], "conditions keep their keywords")
check(["compute", "the", "kernel", "matrix", "cached"] in steps[0], "comments are content")
check(not any(s and s[0] == "end" for s in steps[0]), "end lines are optional: many styles omit them")
GOOD = """Some prose.
Algorithm 1: Fast wild bootstrap
Require: Samples xi, level α
1: for i = 1 to n do
2:   Compute the kernel matrix K ▷ cached
3:   if the statistic is large then
4:     reject the hypothesis
5: return decision
"""
FLAT = "Some prose.\nSamples xi, level α i = 1 to n Compute the kernel matrix K the statistic is\nlarge reject the hypothesis decision\n"
check(bm.algorithm_recall(ALGO, GOOD)["algorithm_recall"] == 1.0, "a faithful algorithm scores 1")
check(bm.algorithm_recall(ALGO, GOOD.replace("Compute the kernel", "Compute the\nkernel"))["algorithm_recall"] == 1.0, "wrapped steps still count")
check(bm.algorithm_recall(ALGO, FLAT)["algorithm_recall"] < 0.3, "steps run together into a paragraph do not")
check(bm.algorithm_recall("no algorithms", GOOD)["algorithm_recall"] is None, "no algorithms is None")
two_e = r"\begin{algorithm}\KwIn{x}\end{algorithm}"
check(bm.algorithm_recall(two_e, GOOD) == {"algorithm_recall": None, "algorithms_total": 1, "algorithm_steps_missing": []}, "unsupported syntax is None, with the count showing")

if fails:
    print(f"\n{len(fails)} failed")
    sys.exit(1)
print("\nall passed")
