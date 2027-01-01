#!/usr/bin/env python3
"""Write the licence texts of everything inside a `byetex` binary.

    scripts/third_party_licenses.py --target x86_64-unknown-linux-musl \
        --out THIRD-PARTY-LICENSES.txt

Walks the crates that are linked into the binary for that target (build tools
and macros are not), takes the licence and notice files out of their sources,
and adds the texts in `licenses/`, which belong to parts that do not carry
their own. Stops with an error if a licence is not on the list below or a text
that has to be shipped is missing, so that a new dependency cannot slip in.
"""
from __future__ import annotations

import argparse
import json
import re
import struct
import subprocess
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LINE = "=" * 80

# Licences that allow shipping inside an MIT OR Apache-2.0 program.
# MPL-2.0 is per file: unchanged files only need a pointer to their source.
ALLOWED = {
    "0BSD",
    "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "BSL-1.0",
    "CC0-1.0",
    "ISC",
    "MIT",
    "MPL-2.0",
    "Unicode-3.0",
    "Unlicense",
    "Zlib",
}
LICENCE_FILE = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense)", re.I)


def allowed(expression: str | None) -> bool:
    """Whether an SPDX expression can be met with licences from `ALLOWED`."""
    if not expression:
        return False
    tokens = re.findall(r"[()]|[^\s()]+", expression.replace("/", " OR "))

    def either() -> bool:
        good = both()
        while tokens and tokens[0] == "OR":
            tokens.pop(0)
            good = both() or good
        return good

    def both() -> bool:
        good = one()
        while tokens and tokens[0] == "AND":
            tokens.pop(0)
            good = one() and good
        return good

    def one() -> bool:
        token = tokens.pop(0)
        if token == "(":
            good = either()
            tokens.pop(0)
            return good
        if tokens and tokens[0] == "WITH":
            token += f" WITH {tokens[1]}"
            del tokens[:2]
        return token in ALLOWED

    return either() and not tokens


def linked_crates(target: str, features: list[str]) -> list[dict]:
    """The crates whose code ends up in the binary."""
    command = ["cargo", "metadata", "--format-version", "1", "--locked"]
    command += ["--filter-platform", target, *features]
    meta = json.loads(subprocess.check_output(command, cwd=ROOT))
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    todo = [i for i, p in packages.items() if p["name"] == "byetex"]
    seen: set[str] = set()
    while todo:
        package = todo.pop()
        if package in seen:
            continue
        seen.add(package)
        for dep in nodes[package]["deps"]:
            normal = any(kind["kind"] is None for kind in dep["dep_kinds"])
            targets = packages[dep["pkg"]]["targets"]
            macro = any("proc-macro" in t["kind"] for t in targets)
            if normal and not macro:
                todo.append(dep["pkg"])
    crates = [packages[i] for i in seen if packages[i]["source"]]
    return sorted(crates, key=lambda p: (p["name"], p["version"]))


def syntax_licences(crates: list[dict]) -> str | None:
    """The licences of the syntax definitions in `two-face`. They are packed:
    lists of (number, text, path), with 64-bit lengths."""
    for crate in crates:
        if crate["name"] == "two-face":
            folder = Path(crate["manifest_path"]).parent
            break
    else:
        return None
    packed = (folder / "generated/acknowledgements_full.bin").read_bytes()
    data, at, parts = zlib.decompress(packed), 0, []

    def number() -> int:
        nonlocal at
        at += 8
        return struct.unpack_from("<Q", data, at - 8)[0]

    def string() -> str:
        nonlocal at
        size = number()
        at += size
        return data[at - size : at].decode()

    while at < len(data):
        for _ in range(number()):
            at += 4
            text, path = string(), string()
            parts.append(f"--- {path}\n\n{text.strip()}\n")
    return "\n".join(parts)


def render(crates: list[dict], extra: dict[str, str]) -> tuple[str, list[str]]:
    """The file, and what is wrong with it. `extra` holds texts by file name."""
    problems, table = [], []
    texts: dict[str, tuple[str, list[str]]] = {}
    for crate in crates:
        name = f"{crate['name']} {crate['version']}"
        licence = crate["license"]
        table.append(f"{name:<36} {licence or '?'}\n{'':<36} {crate['repository']}")
        if not allowed(licence):
            problems.append(f"{name}: licence {licence} is not on the allowed list")
        folder = Path(crate["manifest_path"]).parent
        files = [f for f in folder.iterdir() if f.is_file() and LICENCE_FILE.match(f.name)]
        for file in sorted(files):
            if "APACHE" in file.name.upper():
                continue
            text = file.read_text(encoding="utf-8", errors="replace").strip()
            # Line breaks and indents differ between copies of one text.
            _, owners = texts.setdefault(" ".join(text.split()), (text, []))
            if name not in owners:
                owners.append(name)
        # Ours to choose: the Apache text is in the archive as LICENSE-APACHE.
        apache = "Apache-2.0" in (licence or "")
        if not files and not apache and f"{crate['name']}.txt" not in extra:
            problems.append(f"{name}: no licence text; add licenses/{crate['name']}.txt")

    out = [
        "Licences of the third-party parts inside the `byetex` binary.\n"
        "NOTICE has the short version. Crates without a text of their own below are\n"
        "used under the Apache License 2.0, see LICENSE-APACHE.\n",
        "\n".join(table) + "\n",
    ]
    for file, text in sorted(extra.items()):
        out.append(f"{LINE}\n{file.removesuffix('.txt')}\n{LINE}\n\n{text.strip()}\n")
    for text, owners in texts.values():
        out.append(f"{LINE}\n{', '.join(owners)}\n{LINE}\n\n{text}\n")
    return "\n".join(out), problems


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--target", required=True, help="Rust target triple")
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--no-default-features", action="store_true")
    args = parser.parse_args()

    features = ["--no-default-features"] if args.no_default_features else []
    crates = linked_crates(args.target, features)
    extra = {f.name: f.read_text() for f in (ROOT / "licenses").glob("*.txt")}
    grammar = ROOT / "crates/byetex-core/vendor/tree-sitter-latex/LICENSE"
    extra["tree-sitter-latex"] = grammar.read_text()
    if syntaxes := syntax_licences(crates):
        extra["Syntax definitions in two-face"] = syntaxes
    text, problems = render(crates, extra)
    args.out.write_text(text)
    for problem in problems:
        print(f"third_party_licenses: {problem}", file=sys.stderr)
    print(f"{args.out}: {len(crates)} crates, {len(text) // 1024} KB")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
