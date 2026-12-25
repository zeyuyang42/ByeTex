#!/usr/bin/env python3
# requires: none
"""Unit tests for scripts/bench_score.py — the pure half of the agent benchmark.

Every check that asserts "clean" is paired with one asserting the SAME metric
fires on a damaged input: a metric that cannot fail is indistinguishable from a
perfect result, and this repo has shipped that bug more than once.

Run: python3 scripts/tests/bench_score_test.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))  # scripts/
import bench_score as bs  # noqa: E402

fails: list[str] = []


def check(cond, desc):
    print(("ok   " if cond else "FAIL ") + desc)
    if not cond:
        fails.append(desc)


# ── word multiset ────────────────────────────────────────────────────────────
r = bs.word_overlap("kernel tests matter", "kernel tests matter")
check(r["word_recall"] == 1.0 and r["word_precision"] == 1.0, "identical text scores 1/1")
r = bs.word_overlap("kernel test kernel test kernel", "kernel test kernel test")
check(r["word_recall"] < 1.0, "a repeated word dropped lowers recall (a set would miss it)")
r = bs.word_overlap("alpha kernel", "alpha kernel gamma delta")
check(r["word_recall"] == 1.0 and r["word_precision"] == 0.5, "invented words lower precision only")
r = bs.word_overlap("a stan-\ndard normal", "a standard normal")
check(r["word_recall"] == 1.0, "line-break hyphenation is undone")
for name, hy in (("U+00AD", "\u00ad"), ("U+2010", "\u2010")):
    r = bs.word_overlap("a standard normal", f"a stan{hy}\ndard normal")
    check(r["word_recall"] == 1.0, f"Typst's {name} line-break hyphen is undone")
r = bs.word_overlap("kernel K ( X , Y ) tr hk", "kernel KXY trhk")
check(r["word_recall"] == 1.0 and r["word_precision"] == 1.0,
      "short math identifiers, which extraction glues at random, are not words")
r = bs.word_overlap("lower-triangular sum", "lower-\ntriangular sum")
check(r["word_recall"] == 1.0, "a compound split at its own hyphen still matches")
r = bs.word_overlap("kernel Aaditya TbnmHSIC", "kernel", source=r"\\textbf{kernel} tests")
check(r["word_recall"] == 1.0, "words absent from the .tex (bib names, glued math) are not required")
r = bs.word_overlap("kernel tests", "kernel", source="kernel tests")
check(r["word_recall"] == 0.5, "...but a lost source word still is")
r = bs.word_overlap("", "anything")
check(r["word_recall"] is None, "empty truth is unmeasured, not perfect")

# ── table numbers, anchored in the LaTeX source ──────────────────────────────
TEX = r"""
\begin{document}
Prose number 99.9 is not a table cell.
\begin{tabular}{lr}
 A & 0.051 \\  % 0.777 commented out
 B & 12.5 \\
 C & 0.051 \\
\end{tabular}
\end{document}
"""
check(sorted(bs.table_numbers(TEX)) == ["0.051", "0.051", "12.5"],
      "table numbers: cells only, comments stripped, duplicates kept")
r = bs.table_number_recall(TEX, "A 0.051 B 12.5 C 0.051")
check(r["table_number_recall"] == 1.0, "all cells present")
r = bs.table_number_recall(TEX, "A 0.051 B 12.6 C 0.051")
check(abs(r["table_number_recall"] - 2 / 3) < 1e-9 and r["table_numbers_missing"] == ["12.5"],
      "one altered digit is caught and named")
check(bs.table_number_recall("no tables", "x")["table_number_recall"] is None,
      "no tables is unmeasured, not perfect")

check(bs.strip_comments("a \\iffalse \\section{Off} \\fi b % c").split() == ["a", "b"],
      r"\\iffalse blocks are dead text, like comments")

# ── citations ────────────────────────────────────────────────────────────────
SRC = r"See \citep[see][p.~3]{gretton2008,foo:2020} and \cite{bar_x}. % \cite{ghost}"
check(bs.cited_keys(SRC) == {"gretton2008", "foo:2020", "bar_x"}, "cited keys incl. optional args")
r = bs.cite_recall(SRC, "@gretton2008 @foo:2020 #cite(<bar_x>)")
check(r["cite_recall"] == 1.0, "both Typst citation forms count")
r = bs.cite_recall(SRC, "@gretton2008x @foo:2020")
check(abs(r["cite_recall"] - 1 / 3) < 1e-9 and r["cites_missing"] == ["bar_x", "gretton2008"],
      "a longer key does not satisfy a shorter one")
r = bs.cite_recall(r"\cite{a}", "See @a.")
check(r["cite_recall"] == 1.0, "sentence punctuation after a key is not part of it")

# ── figures ──────────────────────────────────────────────────────────────────
FIG = r"\includegraphics[width=1in]{figs/a.eps} \includegraphics{b-2} % \includegraphics{ghost}"
check(bs.figure_recall(FIG, 'image("img/a.svg") image("b-2.pdf")')["figure_recall"] == 1.0,
      "a figure matches by stem, whatever its directory or converted format")
r = bs.figure_recall(FIG, 'image("a.svg") image("b.pdf")')
check(r["figure_recall"] == 0.5 and r["figures_missing"] == ["b-2"], "a missing figure is named")

# ── leaked LaTeX in the rendered text ────────────────────────────────────────
check(bs.leaked_commands("fine text", r"fine \textbf text \begin{align}") == [r"\begin", r"\textbf"],
      "leaked commands in the render are listed")
check(bs.leaked_commands(r"we use \texttt here", r"we use \texttt here") == [],
      "a command the truth also prints is not a leak")

# ── transcript accounting ────────────────────────────────────────────────────


def asst(mid, *blocks, usage=None):
    return {"type": "assistant", "message": {"id": mid, "content": list(blocks), "usage": usage or {}}}


def tool(tid, name, **inp):
    return {"type": "tool_use", "id": tid, "name": name, "input": inp}


def result(tid, text, err=False):
    return {"type": "user", "message": {"content": [
        {"type": "tool_result", "tool_use_id": tid, "is_error": err, "content": text}]}}


EVENTS = [
    asst("m1", tool("t1", "Write", file_path="out/main.typ", content="x" * 100)),
    result("t1", "ok"),
    asst("m2", tool("t2", "Bash", command="cd out && typst compile main.typ")),
    result("t2", "error: unknown variable: foo\nerror: unclosed delimiter", err=True),
    asst("m3", tool("t3", "Edit", file_path="out/main.typ", old_string="x", new_string="yy")),
    result("t3", "ok"),
    asst("m4", tool("t4", "Bash", command="typst compile out/main.typ 2>&1 | head -5")),
    result("t4", "error: unknown variable: bar"),
    asst("m5", tool("t5", "Bash", command="typst compile out/main.typ")),
    result("t5", ""),
    asst("m6", tool("t6", "Bash", command="cat > a.typ <<E\nhi\nE")),
    result("t6", ""),
    {"type": "result", "subtype": "success", "is_error": False, "num_turns": 6, "duration_ms": 1000,
     "total_cost_usd": 0.5,
     "modelUsage": {
         "big": {"inputTokens": 10, "outputTokens": 200, "cacheReadInputTokens": 3000,
                 "cacheCreationInputTokens": 400},
         "small": {"inputTokens": 1, "outputTokens": 2, "cacheReadInputTokens": 3,
                   "cacheCreationInputTokens": 4}}},
]
s = bs.transcript_stats(EVENTS)
check(s["output_tokens"] == 202 and s["input_tokens"] == 11 and s["cache_read_tokens"] == 3003
      and s["cache_write_tokens"] == 404, "tokens are summed over every model used")
check(s["cost_usd"] == 0.5 and s["num_turns"] == 6, "cost and turns come from the result event")
check(s["typst_compiles"] == 3 and s["typst_compiles_failed"] == 2,
      "a failure hidden by `| head` still counts as a failed compile")
check(s["typst_errors_seen"] == 3, "every error line is counted")
check(s["bytes_authored"] == 102, "Write content + Edit new_string are what the agent typed")
check(s["tool_calls"] == {"Bash": 4, "Edit": 1, "Write": 1}, "tool calls by name")
check(s["finished"] is True, "a success result is finished")
check(bs.transcript_stats(EVENTS[:-1])["finished"] is False, "no result event means NOT finished")
check(bs.transcript_stats(EVENTS[:-1])["output_tokens"] is None,
      "no result event leaves tokens unmeasured, never 0")

# ── contamination of the no-ByeTex arm ───────────────────────────────────────
check(bs.byetex_uses(EVENTS) == [], "clean transcript")
dirty = EVENTS[:1] + [asst("m9", tool("t9", "Bash", command="which byetex && byetex convert a.tex"))]
check(len(bs.byetex_uses(dirty)) == 1, "a byetex invocation is caught")
home = [asst("m9", tool("t9", "Bash", command="cd /w/byetex-120626/bench-runs/x && typst compile m.typ"))]
check(bs.byetex_uses(home) == [], "the workspace directory name alone is not contamination")
peek = [asst("m9", tool("t9", "Read", file_path="/w/byetex-120626/ByeTex/skills/INDEX.md"))]
check(len(bs.byetex_uses(peek)) == 1, "reading the repo is contamination")

# ── parsing a stream with junk in it ─────────────────────────────────────────
lines = "\n".join(["", "not json", json.dumps(EVENTS[0])])
check(bs.parse_stream(lines) == [EVENTS[0]], "non-JSON lines are skipped")

# ── arm comparison ───────────────────────────────────────────────────────────


def run(arm, cost, recall, compiled=True, valid=True, paper="p", model="m"):
    return {"paper": paper, "model": model, "arm": arm, "valid": valid,
            "score": {"compiled": compiled, "word_recall": recall, "word_precision": 0.9,
                      "table_number_recall": 1.0, "cite_recall": 1.0, "heading_recall": 1.0, "figure_recall": 1.0},
            "transcript": {"cost_usd": cost, "output_tokens": 10, "finished": True}}


c = bs.compare_arms([run("alone", 2.0, 0.90), run("v074", 1.0, 0.90)], "alone", "v074")
check(c["cost_saving"] == 0.5 and c["quality_ok"] and c["verdict"] == "win",
      "half the cost at equal quality wins")
c = bs.compare_arms([run("alone", 2.0, 0.90), run("v074", 1.5, 0.90)], "alone", "v074")
check(c["verdict"] == "too-small", "25% saving misses the 40% bar")
c = bs.compare_arms([run("alone", 2.0, 0.90), run("v074", 0.1, 0.80)], "alone", "v074")
check(not c["quality_ok"] and c["verdict"] == "quality-drop" and "word_recall" in c["dropped"],
      "a big saving cannot buy back lost content")
c = bs.compare_arms([run("alone", 2.0, 0.90), run("v074", 0.1, None, compiled=False)], "alone", "v074")
check(c["verdict"] == "quality-drop", "failing to compile is a quality drop")
c = bs.compare_arms([run("alone", 2.0, 0.90), run("v074", 0.1, 0.90, valid=False)], "alone", "v074")
check(c["verdict"] == "no-data", "invalid runs are excluded, not averaged in")
c = bs.compare_arms([run("alone", 2.0, 0.90, paper="a"), run("v074", 0.1, 0.90, paper="b")],
                    "alone", "v074")
check(c["verdict"] == "no-data", "arms are only compared on papers both ran")

if fails:
    print(f"\n{len(fails)} FAILED")
    sys.exit(1)
print("\nall passed")
