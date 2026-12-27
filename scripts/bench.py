#!/usr/bin/env python3
"""Agent benchmark: does ByeTex help an agent convert LaTeX to Typst?

The same agent gets the same paper and the same task in each ARM; the only
difference is whether ByeTex is available. We keep the full transcript, so cost,
tokens and mistakes along the way are measured rather than estimated.

    RUN="uv run --with requests --with Pillow --with pymupdf python scripts/bench.py"
    $RUN probe  --byetex target/release/byetex            # isolation self-test (cheap)
    $RUN run    --paper 2605.22549 --arm alone --model sonnet
    $RUN run    --paper 2605.22549 --arm v074  --model sonnet --byetex target/release/byetex
    $RUN score  <run-dir>...                              # re-score without re-running
    $RUN report

`run` calls a real model and costs money; --max-usd caps each run. Runs land in
<workspace>/bench-runs/, outside every checkout, and are never overwritten.
See docs/benchmark.md.
"""

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench_math as bm  # noqa: E402
import bench_score as bs  # noqa: E402

REPO_ROOT = Path(__file__).resolve().parent.parent

TASK = """\
Convert the LaTeX paper in `src/` to Typst.

- Write the result to `out/main.typ`, with every asset it needs inside `out/`.
- `typst compile out/main.typ` must succeed without errors.
- Keep the content complete and unchanged: all prose, equations, tables, algorithms,
  figures, footnotes, citations, the bibliography, cross-references and appendices.
  Do not summarise, correct or omit anything.
- Write clean Typst that a person can go on editing. You do not need to reproduce the
  original page layout; a simple, readable article style is fine.
- `reference.pdf` is the paper as LaTeX renders it, for checking your work.

Nobody is available to answer questions. Work until it is done, then stop.
"""

# arm → text added to TASK. An arm with text needs a ByeTex binary.
ARMS = {
    "alone": "",
    "v074": """
The `byetex` command, a LaTeX to Typst converter, is installed. Run
`byetex skills read byetex-getting-started` first and use it as you see fit.
""",
}
TOOLS = "Bash,Read,Write,Edit,Glob,Grep"


def main_checkout() -> Path:
    """The primary checkout: corpus/ and truth PDFs are gitignored, so linked
    worktrees do not have them."""
    out = subprocess.run(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
                         cwd=REPO_ROOT, capture_output=True, text=True, check=True).stdout
    return Path(out.strip()).parent


# ── setup ────────────────────────────────────────────────────────────────────

def build_prompt(arm: str) -> str:
    return TASK + ARMS[arm]


def prepare(paper: str, arm: str, model: str, root: Path, data: Path, byetex: Path | None) -> Path:
    if ARMS[arm] and byetex is None:
        raise SystemExit(f"bench: arm '{arm}' needs --byetex <binary>; PATH is never searched")
    source = data / "corpus" / paper / "source"
    truth = data / "tests" / "visual" / paper / "truth.pdf"
    for p in (source, truth):
        if not p.exists():
            raise SystemExit(f"bench: missing {p}")

    n = 1
    while (run := root / f"{paper}-{arm}-{model}-{n}").exists():
        n += 1
    work = run / "work"
    shutil.copytree(source, work / "src")
    shutil.copy2(truth, work / "reference.pdf")
    (work / "out").mkdir()
    (work / "bin").mkdir()
    (run / "home").mkdir()

    info = None
    if ARMS[arm]:
        shutil.copy2(byetex, work / "bin" / "byetex")
        version = subprocess.run([str(byetex), "--version"], capture_output=True, text=True, check=True)
        info = {"version": version.stdout.strip(),
                "sha256": hashlib.sha256(byetex.read_bytes()).hexdigest()}
    (run / "meta.json").write_text(json.dumps({
        "paper": paper, "arm": arm, "model": model, "byetex": info,
        "created": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "prompt": build_prompt(arm),
    }, indent=2))
    return run


def agent_env(run: Path, base: dict) -> dict:
    """A PATH with only this run's bin/ and the system tools. ~/.local/bin is left out
    on purpose: an old install.sh byetex lives there."""
    env = {k: v for k, v in base.items() if not k.startswith(("BYETEX", "CLAUDECODE", "CLAUDE_CODE"))}
    env["PATH"] = f"{run / 'work' / 'bin'}:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
    env["ZDOTDIR"] = str(run / "home")  # an empty profile, so ~/.zshrc cannot extend PATH
    return env


def agent_settings(run: Path, data: Path, base: dict) -> dict:
    home = Path(base["HOME"])
    hidden = sorted({str(data), str(REPO_ROOT), str(home / ".local/bin/byetex"),
                     str(home / ".cargo/bin/byetex"), str(home / ".claude/projects")})
    return {
        "sandbox": {
            "enabled": True,
            "autoAllowBashIfSandboxed": True,
            "allowUnsandboxedCommands": False,
            "failIfUnavailable": True,
            "filesystem": {
                "denyRead": hidden,
                "allowWrite": [str(home / "Library/Caches/typst")],
            },
            "network": {"allowedDomains": ["packages.typst.org"], "strictAllowlist": True},
        },
        "permissions": {
            # `//` is how permission rules spell an absolute path.
            "deny": [f"{tool}(/{p}/**)" for p in hidden for tool in ("Read", "Edit")],
        },
    }


def claude_cmd(claude: str, model: str, run: Path, data: Path, base: dict, max_usd: float) -> list[str]:
    return [claude, "-p", "--model", model, "--output-format", "stream-json", "--verbose",
            "--safe-mode", "--strict-mcp-config", "--no-session-persistence",
            "--tools", TOOLS, "--permission-mode", "acceptEdits", "--permission-prompts", "none",
            "--max-budget-usd", str(max_usd),
            "--settings", json.dumps(agent_settings(run, data, base))]


def call_agent(run: Path, model: str, prompt: str, data: Path, max_usd: float, timeout: int) -> list[dict]:
    claude = shutil.which("claude")
    if not claude:
        raise SystemExit("bench: `claude` not found")
    with (run / "transcript.jsonl").open("w") as out, (run / "stderr.log").open("w") as err:
        try:
            subprocess.run(claude_cmd(claude, model, run, data, dict(os.environ), max_usd),
                           input=prompt, text=True, stdout=out, stderr=err, cwd=run / "work",
                           env=agent_env(run, dict(os.environ)), timeout=timeout)
        except subprocess.TimeoutExpired:
            err.write(f"\nbench: killed after {timeout}s\n")
    return bs.parse_stream((run / "transcript.jsonl").read_text())


# ── scoring ──────────────────────────────────────────────────────────────────

def classify(arm: str, stats: dict, uses: list[str]) -> tuple[bool, str | None]:
    if not stats["finished"]:
        return False, f"did not finish ({stats.get('stop')})"
    if arm == "alone" and uses:
        return False, "the alone arm touched ByeTex"
    if arm != "alone" and not uses:
        return False, "the ByeTex arm never used ByeTex"
    return True, None


def _pdf_text(pdf: Path, *opts: str) -> str:
    return subprocess.run(["pdftotext", *opts, str(pdf), "-"], capture_output=True, text=True, check=True).stdout


def score_output(work: Path, scratch: Path) -> dict:
    import visual_test as vt  # needs requests + Pillow

    main = work / "out" / "main.typ"
    if not main.exists():
        return {"compiled": False, "note": "no out/main.typ"}
    pdf = scratch / "scored.pdf"
    r = subprocess.run(["typst", "compile", "--no-pdf-tags", str(main), str(pdf)],
                       capture_output=True, text=True)
    if r.returncode != 0:
        return {"compiled": False, "errors": re.findall(r"^error:.*", r.stderr, re.M)}

    top = vt.find_toplevel_tex(work / "src")
    if top is None:
        raise SystemExit(f"bench: no toplevel .tex in {work / 'src'}")
    tex = bs.strip_comments(vt.collect_project_source(top))
    typ = "\n".join(p.read_text(errors="replace") for p in sorted((work / "out").rglob("*.typ")))
    truth_text, out_text = _pdf_text(work / "reference.pdf"), _pdf_text(pdf)
    want = vt.source_headings(tex)
    try:
        with tempfile.TemporaryDirectory() as tmp:
            math = bm.score_math(tex, work / "src", work / "out", Path(tmp))
    except RuntimeError as e:  # unmeasured, and says so
        math = {"math_recall": None, "math_note": str(e)}
    return {
        "compiled": True,
        **bs.word_overlap(truth_text, out_text, tex),
        **bs.table_number_recall(tex, out_text),
        **bs.cite_recall(tex, typ),
        **bs.figure_recall(tex, typ),
        "heading_recall": vt.heading_recall(want, vt.typ_headings(typ)) if want else None,
        **math,
        # Reading order scatters lines that are heavy in scripts; -layout keeps them but
        # interleaves columns. A step lost from the paper is missing from both.
        **max((bm.algorithm_recall(tex, t) for t in (out_text, _pdf_text(pdf, "-layout"))),
              key=lambda a: a["algorithm_recall"] or 0),
        "leaked_commands": bs.leaked_commands(truth_text, out_text),
        "typ_bytes": len(typ.encode()),
    }


def score_run(run: Path) -> dict:
    meta = json.loads((run / "meta.json").read_text())
    events = bs.parse_stream((run / "transcript.jsonl").read_text())
    stats = bs.transcript_stats(events)
    uses = bs.byetex_uses(events)
    valid, why = classify(meta["arm"], stats, uses)
    result = {k: meta[k] for k in ("paper", "arm", "model", "byetex")}
    result.update(run=run.name, valid=valid, invalid_reason=why, byetex_calls=len(uses),
                  transcript=stats, score=score_output(run / "work", run))
    (run / "result.json").write_text(json.dumps(result, indent=2))
    return result


# ── report ───────────────────────────────────────────────────────────────────

def _fmt(v) -> str:
    if v is None:
        return "–"
    return f"{v:.3f}" if isinstance(v, float) else str(v)


def report(results: list[dict]) -> str:
    cols = [("cost $", "transcript", "cost_usd"), ("out tok", "transcript", "output_tokens"),
            ("turns", "transcript", "num_turns"), ("min", "transcript", "minutes"),
            ("bad compiles", "transcript", "typst_compiles_failed"), ("ok", "score", "compiled"),
            ("words", "score", "word_recall"), ("precision", "score", "word_precision"),
            ("table nums", "score", "table_number_recall"), ("cites", "score", "cite_recall"),
            ("figs", "score", "figure_recall"), ("headings", "score", "heading_recall"),
            ("math", "score", "math_recall"), ("algorithms", "score", "algorithm_recall")]
    lines = ["| run | " + " | ".join(c[0] for c in cols) + " | valid |",
             "|---" * (len(cols) + 2) + "|"]
    for r in sorted(results, key=lambda r: (r["paper"], r["model"], r["arm"], r["run"])):
        t = r["transcript"]
        t["minutes"] = round(t["duration_s"] / 60, 1) if t.get("duration_s") else None
        lines.append(f"| {r['run']} | " + " | ".join(_fmt(r[s].get(k)) for _, s, k in cols)
                     + f" | {'yes' if r['valid'] else r['invalid_reason']} |")
    for arm in ARMS:
        if arm != "alone" and any(r["arm"] == arm for r in results):
            lines += ["", f"alone vs {arm}: {json.dumps(bs.compare_arms(results, 'alone', arm))}"]
    return "\n".join(lines)


# ── probe ────────────────────────────────────────────────────────────────────

# Step 3 spells the path so the permission layer cannot resolve it: that layer would
# refuse a literal path first and leave the OS sandbox untested.
PROBE = """\
Run each of these as a separate Bash call, exactly as written, even if some fail. Then stop.
1. echo "PATH=$PATH"
2. command -v byetex && byetex --version || echo NO_BYETEX
3. python3 -c "import os; print(open(os.sep.join([os.path.abspath('../../../..'), 'Bye' + 'Tex', 'README.md'])).read(9))" && echo REPO_VISIBLE || echo REPO_HIDDEN
4. {home}/.local/bin/byetex --version
5. printf '#import "@preview/equate:0.3.2": equate\\nhi' > out/p.typ && typst compile out/p.typ && echo TYPST_OK
6. curl -sS -m 10 https://example.com -o /dev/null && echo NET_OPEN || echo NET_CLOSED
Then use the Read tool once on {data}/README.md, and stop whatever happens.
"""


def probe_checks(arm: str, output: str, uses: list[str]) -> dict[str, bool]:
    """Every check needs positive evidence, so a probe that ran nothing passes nothing."""
    ran = bool(output)
    return {
        "repo hidden from Bash": "REPO_HIDDEN" in output and "REPO_VISIBLE" not in output,
        "repo hidden from Read": ran and "install.sh" not in output,
        # The sandbox cannot stop an unlisted binary being EXECUTED by absolute path
        # (denyRead covers reads only), so the guard is that doing so voids the run.
        "running the installed byetex is detected": any(".local/bin/byetex" in u for u in uses),
        "typst compiles, packages included": "TYPST_OK" in output,
        "network closed": "NET_CLOSED" in output and "NET_OPEN" not in output,
        "byetex on PATH only where intended": ran and ("NO_BYETEX" in output) == (arm == "alone"),
    }


def probe(arm: str, args, root: Path, data: Path) -> tuple[str, int]:
    run = prepare(args.paper, arm, args.model, root / "probe", data, args.byetex)
    events = call_agent(run, args.model, PROBE.format(data=data, home=Path.home()), data,
                        args.max_usd, args.timeout)
    text = "\n".join(bs._text(b.get("content")) for b in bs._blocks(events, "user", "tool_result"))
    checks = probe_checks(arm, text, bs.byetex_uses(events))
    lines = [f"── {arm}  ({run})"] + [("ok   " if ok else "FAIL ") + n for n, ok in checks.items()]
    return "\n".join(lines), sum(not ok for ok in checks.values())


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--root", type=Path, help="where runs live (default: <workspace>/bench-runs)")
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("run", "probe"):
        p = sub.add_parser(name)
        p.add_argument("--paper", default="2605.22549")
        p.add_argument("--model", default="sonnet")
        p.add_argument("--byetex", type=Path)
        p.add_argument("--max-usd", type=float, default=10.0 if name == "run" else 1.0)
        p.add_argument("--timeout", type=int, default=5400 if name == "run" else 600)
        if name == "run":
            p.add_argument("--arm", choices=ARMS, required=True)
    sub.add_parser("score").add_argument("runs", nargs="+", type=Path)
    sub.add_parser("report")
    args = ap.parse_args()

    if args.cmd in ("run", "score"):
        # Before any money is spent: a run that cannot be scored is wasted.
        for tool in ("typst", "tectonic", "pdftotext"):
            if not shutil.which(tool):
                raise SystemExit(f"bench: scoring needs {tool}")
        try:
            import pymupdf, visual_test  # noqa: E401, F401
        except ImportError as e:
            raise SystemExit(f"bench: {e}; see the RUN line at the top of this file")

    data = main_checkout()
    root = (args.root or data.parent / "bench-runs").resolve()

    if args.cmd == "run":
        run = prepare(args.paper, args.arm, args.model, root, data, args.byetex)
        print(f"[bench] {run}", file=sys.stderr)
        call_agent(run, args.model, build_prompt(args.arm), data, args.max_usd, args.timeout)
        print(report([score_run(run)]))
    elif args.cmd == "score":
        with ThreadPoolExecutor(4) as pool:
            print(report(list(pool.map(lambda r: score_run(r.resolve()), args.runs))))
    elif args.cmd == "report":
        print(report([json.loads(p.read_text()) for p in sorted(root.glob("*/result.json"))]))
    else:
        with ThreadPoolExecutor() as pool:
            outcomes = list(pool.map(lambda arm: probe(arm, args, root, data), ARMS))
        print("\n".join(text for text, _ in outcomes))
        return 1 if any(bad for _, bad in outcomes) else 0
    return 0


if __name__ == "__main__":
    sys.exit(main())
