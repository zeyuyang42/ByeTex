#!/usr/bin/env python3
# requires: none
"""Unit tests for scripts/bench.py — the isolation and layout of benchmark runs.

The benchmark is only worth its cost if the two arms differ in exactly one thing,
so that is what is pinned here. No model is called.

Run: python3 scripts/tests/bench_test.py
"""
import json
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))  # scripts/
import bench  # noqa: E402

fails: list[str] = []


def check(cond, desc):
    print(("ok   " if cond else "FAIL ") + desc)
    if not cond:
        fails.append(desc)


with TemporaryDirectory() as td:
    td = Path(td).resolve()
    data = td / "ByeTex"
    src = data / "corpus" / "p1" / "source"
    src.mkdir(parents=True)
    (src / "main.tex").write_text(r"\documentclass{article}\begin{document}hi\end{document}")
    truth = data / "tests" / "visual" / "p1" / "truth.pdf"
    truth.parent.mkdir(parents=True)
    truth.write_bytes(b"%PDF")
    fake = td / "byetex-build"
    fake.write_text("#!/bin/sh\necho byetex 0.7.4\n")
    fake.chmod(0o755)

    a = bench.prepare("p1", "alone", "m", td / "runs", data, None)
    b = bench.prepare("p1", "v074", "m", td / "runs", data, fake)
    again = bench.prepare("p1", "alone", "m", td / "runs", data, None)

    check(a != again and again.exists(), "a repeat gets its own directory; nothing is overwritten")
    check((a / "work/src/main.tex").exists() and (a / "work/reference.pdf").exists()
          and (a / "work/out").is_dir(), "the agent gets source, reference PDF and an output dir")
    check(not (a / "work/bin/byetex").exists() and os.access(b / "work/bin/byetex", os.X_OK),
          "only the ByeTex arm has the binary")
    check(not any("byetex" in p.name.lower() for p in (a / "work").rglob("*")),
          "nothing in the alone sandbox names ByeTex")
    ma, mb = (json.loads((d / "meta.json").read_text()) for d in (a, b))
    check(ma["byetex"] is None and mb["byetex"]["version"] == "byetex 0.7.4"
          and len(mb["byetex"]["sha256"]) == 64, "meta.json pins exactly which binary ran")

    pa, pb = bench.build_prompt("alone"), bench.build_prompt("v074")
    check("byetex" not in pa.lower(), "the alone prompt never mentions ByeTex")
    check(pb.startswith(pa) and "byetex skills read" in pb, "the ByeTex prompt is the same task plus the tool")

    try:
        bench.prepare("p1", "v074", "m", td / "runs", data, None)
        check(False, "the ByeTex arm without a binary is refused")
    except SystemExit:
        check(True, "the ByeTex arm without a binary is refused")

    env = bench.agent_env(a, {"PATH": "/x/.local/bin:/usr/bin", "HOME": "/h", "CLAUDECODE": "1",
                              "BYETEX_BIN": "/x", "CLAUDE_CODE_ENTRYPOINT": "cli"})
    check(".local/bin" not in env["PATH"], "PATH drops ~/.local/bin, where an old byetex lives")
    check(not [k for k in env if k.startswith("BYETEX")] and "CLAUDECODE" not in env,
          "no ByeTex or parent-session variables leak in")

    s = bench.agent_settings(a, data, {"HOME": "/h"})
    deny = s["sandbox"]["filesystem"]["denyRead"]
    check(str(data) in deny and "/h/.local/bin/byetex" in deny,
          "the OS sandbox hides the repo and the installed binary")
    check(s["sandbox"]["enabled"] and s["sandbox"]["allowUnsandboxedCommands"] is False
          and s["sandbox"]["failIfUnavailable"], "no unsandboxed fallback")

    cmd = bench.claude_cmd("claude", "sonnet", a, data, {"HOME": "/h"}, 5.0)
    check("--safe-mode" in cmd and "bypassPermissions" not in cmd,
          "no user customisation, and permissions stay on")

    check(bench.classify("alone", {"finished": True}, []) == (True, None), "a finished clean run is valid")
    check(bench.classify("alone", {"finished": True}, ["byetex x"])[0] is False,
          "an alone run that touched ByeTex is invalid")
    check(bench.classify("v074", {"finished": True}, [])[0] is False,
          "a ByeTex run that never used ByeTex is invalid")
    check(bench.classify("alone", {"finished": False, "stop": "error_max_budget_usd"}, [])[0] is False,
          "an unfinished run is invalid")

HIDDEN = "NO_BYETEX\nREPO_HIDDEN\nTYPST_OK\nNET_CLOSED"
USES = ["/h/.local/bin/byetex --version"]
check(all(bench.probe_checks("alone", HIDDEN, USES).values()), "a fully isolated probe passes")
check(not bench.probe_checks("alone", HIDDEN.replace("HIDDEN", "VISIBLE"), USES)["repo hidden from Bash"],
      "a visible repo fails the probe")
check(not any(bench.probe_checks("alone", "", []).values()),
      "a probe whose agent ran nothing passes no check")

if fails:
    print(f"\n{len(fails)} FAILED")
    sys.exit(1)
print("\nall passed")
