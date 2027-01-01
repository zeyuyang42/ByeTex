#!/usr/bin/env python3
# requires: none
"""Unit tests for scripts/third_party_licenses.py, which writes the licence
texts that go into every release archive.

Run: python3 scripts/tests/third_party_licenses_test.py
"""
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))  # scripts/
import third_party_licenses as tpl  # noqa: E402

fails: list[str] = []


def check(cond: bool, desc: str) -> None:
    print(("ok: " if cond else "FAIL: ") + desc)
    if not cond:
        fails.append(desc)


check(tpl.allowed("MIT"), "MIT may be shipped")
check(tpl.allowed("MIT/Apache-2.0"), "the old slash form is an OR")
check(tpl.allowed("GPL-3.0 OR MIT"), "one good choice is enough")
check(not tpl.allowed("GPL-3.0-or-later"), "GPL alone is refused")
check(not tpl.allowed("MIT AND GPL-3.0"), "every part of an AND counts")
check(tpl.allowed("(MIT OR Apache-2.0) AND Unicode-3.0"), "brackets")
check(
    tpl.allowed("Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT"),
    "an exception stays with its licence",
)
check(not tpl.allowed(None), "no licence is no permission")


with tempfile.TemporaryDirectory() as tmp:

    def crate(name: str, licence: str, files: dict[str, str]) -> dict:
        folder = Path(tmp) / name
        folder.mkdir()
        for file, text in files.items():
            (folder / file).write_text(text)
        return {
            "name": name,
            "version": "1.0.0",
            "license": licence,
            "manifest_path": str(folder / "Cargo.toml"),
            "repository": f"https://example.org/{name}",
        }

    a = crate("a", "MIT", {"LICENSE": "text of A\n"})
    b = crate("b", "MIT", {"LICENSE-MIT": "text\n  of A\n", "LICENSE-APACHE": "long", "NOTICE": "notice of B\n"})
    c = crate("c", "Apache-2.0", {})
    d = crate("d", "MIT", {})

    text, problems = tpl.render([a, b, c], {"fonts.txt": "text of fonts"})
    check(problems == [], f"nothing missing: {problems}")
    check(text.count("text of A") == 1, "equal texts are written once")
    check("a 1.0.0, b 1.0.0" in text, "with every crate they belong to")
    check("long" not in text, "the Apache text is in the archive already")
    check("notice of B" in text, "a NOTICE file is kept")
    check("text of fonts" in text, "the extra texts are there")
    check("https://example.org/c" in text, "every crate says where its source is")

    _, problems = tpl.render([d], {})
    check(
        len(problems) == 1 and "d 1.0.0" in problems[0],
        "an MIT crate without its text is a problem",
    )
    _, problems = tpl.render([d], {"d.txt": "text of D"})
    check(problems == [], "licenses/<crate>.txt fills the gap")
    _, problems = tpl.render([crate("e", "GPL-3.0", {"LICENSE": "x"})], {})
    check(len(problems) == 1 and "GPL-3.0" in problems[0], "a bad licence is a problem")

if fails:
    print(f"\n{len(fails)} failed")
    sys.exit(1)
print("\nall passed")
