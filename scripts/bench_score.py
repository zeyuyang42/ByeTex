"""Pure scoring for the agent benchmark (scripts/bench.py). Stdlib only, no I/O.

Two rules shape everything here:

* **Named metrics, never a composite.** docs/scorecard.md records how a scalar hid
  real drift. Quality is a set of non-inferiority checks; cost is compared only
  once those hold.
* **Unmeasured is `None`, never 0 or 1.** An empty measurement must not read as a
  clean one.
"""

import json
import re
import unicodedata
from collections import Counter
from statistics import median

# A quality metric may fall this far below the reference arm before it counts as a
# drop: PDF text extraction alone moves word overlap by a few tenths of a percent.
QUALITY_TOLERANCE = 0.01
QUALITY_METRICS = ("word_recall", "word_precision", "table_number_recall",
                   "cite_recall", "figure_recall", "heading_recall",
                   "math_recall", "algorithm_recall")
# The agreed bar: at least 40% cheaper at equal quality.
MIN_COST_SAVING = 0.40


# ── text overlap ─────────────────────────────────────────────────────────────

def words(text: str) -> list[str]:
    """Prose words of 5+ letters. Shorter tokens are dominated by math identifiers,
    which PDF extraction splits and glues differently per typesetter: counting them
    put a 6% noise floor under a conversion that had lost nothing."""
    # Drop every intra-word hyphen, not just line-end ones: "lower-triangular" may
    # or may not be broken at its own hyphen. LaTeX breaks with "-", Typst with
    # U+2010/U+00AD.
    text = re.sub(r"(?<=\w)[-\u2010\u2011\u00ad]\s*(?=\w)", "", text)
    return re.findall(r"[a-z]{5,}", unicodedata.normalize("NFKC", text).lower())


def word_overlap(truth_text: str, out_text: str, source: str | None = None) -> dict:
    """Multiset overlap, so a paragraph dropped from a repetitive paper still costs.

    With `source` (the .tex), recall only requires words the author typed there. That
    excludes bibliography first names (a citation-style choice; `cite_recall` covers
    references) and math glued into pseudo-words.
    """
    t, o = Counter(words(truth_text)), Counter(words(out_text))
    precision = (t & o).total() / o.total() if o else None
    if source is not None:
        vocab = set(words(strip_comments(source)))
        t = Counter({w: n for w, n in t.items() if w in vocab})
    return {
        "word_recall": (t & o).total() / t.total() if t else None,
        "word_precision": precision,
    }


# ── source-anchored checks ───────────────────────────────────────────────────

def strip_comments(tex: str) -> str:
    """Drop what LaTeX never typesets: comments and \\iffalse … \\fi (not nested)."""
    tex = re.sub(r"(?<!\\)%.*", "", tex)
    return re.sub(r"\\iffalse\b.*?\\fi\b", "", tex, flags=re.S)


_TABULAR = re.compile(r"\\begin\{(tabular[x*]?|longtable)\}(.*?)\\end\{\1\}", re.S)
_DECIMAL = re.compile(r"(?<![\w.])\d+\.\d+(?![\w.]*\d)")


def table_numbers(tex: str) -> list[str]:
    """Decimal numbers in table cells. Decimals only: integers also occur in column
    specs, widths and spans, which are not content."""
    return [n for m in _TABULAR.finditer(strip_comments(tex)) for n in _DECIMAL.findall(m.group(2))]


def table_number_recall(tex: str, out_text: str) -> dict:
    want = Counter(table_numbers(tex))
    have = Counter(_DECIMAL.findall(unicodedata.normalize("NFKC", out_text)))
    missing = want - have
    return {
        "table_number_recall": 1 - missing.total() / want.total() if want else None,
        "table_numbers_total": want.total(),
        "table_numbers_missing": sorted(missing.elements()),
    }


_CITE = re.compile(r"\\[a-zA-Z]*cite[a-zA-Z]*\*?\s*(?:\[[^\]]*\]\s*)*\{([^}]*)\}")


def cited_keys(tex: str) -> set[str]:
    return {k.strip() for m in _CITE.finditer(strip_comments(tex))
            for k in m.group(1).split(",") if k.strip() and k.strip() != "*"}


def cite_recall(tex: str, typ: str) -> dict:
    keys = cited_keys(tex)
    missing = sorted(
        k for k in keys
        if not re.search(r"[@<\"]" + re.escape(k) + r"(?![\w:\-]|\.\w)", typ))
    return {
        "cite_recall": 1 - len(missing) / len(keys) if keys else None,
        "cites_total": len(keys),
        "cites_missing": missing,
    }


_GRAPHIC = re.compile(r"\\includegraphics\*?\s*(?:\[[^\]]*\]\s*)?\{([^}]*)\}")


def _stem(path: str) -> str:
    return re.sub(r"\.(pdf|png|jpe?g|eps|svg|gif|webp)$", "", path.strip().rsplit("/", 1)[-1], flags=re.I)


def figure_recall(tex: str, typ: str) -> dict:
    """Included graphics whose file stem the Typst references (formats may convert)."""
    want = {_stem(m.group(1)) for m in _GRAPHIC.finditer(strip_comments(tex))} - {""}
    have = {_stem(s) for s in re.findall(r'"([^"\n]+)"', typ)}
    missing = sorted(want - have)
    return {
        "figure_recall": 1 - len(missing) / len(want) if want else None,
        "figures_total": len(want),
        "figures_missing": missing,
    }


def leaked_commands(truth_text: str, out_text: str) -> list[str]:
    find = re.compile(r"\\[a-zA-Z]{2,}").findall
    return sorted(set(find(out_text)) - set(find(truth_text)))


# ── transcripts (claude -p --output-format stream-json) ──────────────────────

def parse_stream(text: str) -> list[dict]:
    out = []
    for line in text.splitlines():
        try:
            ev = json.loads(line)
        except ValueError:
            continue
        if isinstance(ev, dict):
            out.append(ev)
    return out


def _blocks(events: list[dict], ev_type: str, block_type: str):
    for ev in events:
        if ev.get("type") != ev_type:
            continue
        content = (ev.get("message") or {}).get("content")
        for b in content if isinstance(content, list) else []:
            if isinstance(b, dict) and b.get("type") == block_type:
                yield b


def _text(content) -> str:
    if isinstance(content, str):
        return content
    return "\n".join(b.get("text", "") for b in content or [] if isinstance(b, dict))


def transcript_stats(events: list[dict]) -> dict:
    results = {b.get("tool_use_id"): b for b in _blocks(events, "user", "tool_result")}
    calls = list(_blocks(events, "assistant", "tool_use"))
    names = Counter(c["name"] for c in calls)

    compiles = failed = errors = authored = bash_bytes = 0
    for c in calls:
        inp = c.get("input") or {}
        authored += len(inp.get("content") or "") + len(inp.get("new_string") or "")
        cmd = inp.get("command") or ""
        bash_bytes += len(cmd)
        if re.search(r"\btypst\s+(c|compile)\b", cmd):
            compiles += 1
            # Read the text, not just is_error: `typst compile … | head` exits 0.
            n = len(re.findall(r"^error:", _text(results.get(c["id"], {}).get("content")), re.M))
            errors += n
            failed += n > 0

    final = next((e for e in reversed(events) if e.get("type") == "result"), None)
    usage = list((final or {}).get("modelUsage", {}).values())

    def total(key):
        return sum(u.get(key, 0) for u in usage) if usage else None

    return {
        "finished": bool(final) and final.get("subtype") == "success" and not final.get("is_error"),
        "stop": (final or {}).get("subtype"),
        "cost_usd": (final or {}).get("total_cost_usd"),
        "num_turns": (final or {}).get("num_turns"),
        "duration_s": final["duration_ms"] / 1000 if final and "duration_ms" in final else None,
        "input_tokens": total("inputTokens"),
        "output_tokens": total("outputTokens"),
        "cache_read_tokens": total("cacheReadInputTokens"),
        "cache_write_tokens": total("cacheCreationInputTokens"),
        "typst_compiles": compiles,
        "typst_compiles_failed": failed,
        "typst_errors_seen": errors,
        "tool_errors": sum(bool(r.get("is_error")) for r in results.values()),
        "tool_calls": dict(sorted(names.items())),
        "bytes_authored": authored,
        "bash_command_bytes": bash_bytes,
    }


# `byetex-120626` is the workspace directory every run lives under, so the bare name
# proves nothing; the binary or the repo checkout does.
_BYETEX = re.compile(r"\bbyetex\b(?!-\d)|/ByeTex\b")


def byetex_uses(events: list[dict]) -> list[str]:
    """Tool inputs that touch ByeTex. Must be empty in the `alone` arm."""
    return [s for c in _blocks(events, "assistant", "tool_use")
            if _BYETEX.search(s := json.dumps(c.get("input") or {}))]


# ── arm comparison ───────────────────────────────────────────────────────────

def _med(runs: list[dict], section: str, key: str):
    vals = [r[section].get(key) for r in runs]
    vals = [v for v in vals if v is not None]
    return median(vals) if vals else None


def compare_arms(runs: list[dict], ref: str, arm: str) -> dict:
    """Compare `arm` to `ref` over the (paper, model) cells both have valid runs for."""
    cells: dict = {}
    for r in runs:
        if r["valid"]:
            cells.setdefault((r["paper"], r["model"]), {}).setdefault(r["arm"], []).append(r)
    pairs = [(c[ref], c[arm]) for c in cells.values() if ref in c and arm in c]
    if not pairs:
        return {"verdict": "no-data", "cells": 0}

    dropped: set[str] = set()
    ref_cost = arm_cost = 0.0
    for a, b in pairs:
        ref_cost += _med(a, "transcript", "cost_usd") or 0
        arm_cost += _med(b, "transcript", "cost_usd") or 0
        if sum(r["score"]["compiled"] for r in b) / len(b) < sum(r["score"]["compiled"] for r in a) / len(a):
            dropped.add("compiled")
        for m in QUALITY_METRICS:
            x, y = _med(a, "score", m), _med(b, "score", m)
            if x is not None and (y is None or y < x - QUALITY_TOLERANCE):
                dropped.add(m)
    saving = 1 - arm_cost / ref_cost if ref_cost else None
    if dropped:
        verdict = "quality-drop"
    elif saving is None:
        verdict = "no-data"
    else:
        verdict = "win" if saving >= MIN_COST_SAVING else "too-small"
    return {"verdict": verdict, "cells": len(pairs), "quality_ok": not dropped,
            "dropped": sorted(dropped), "cost_saving": saving,
            "ref_cost_usd": ref_cost, "arm_cost_usd": arm_cost}
