#!/usr/bin/env python3
"""Compares the printed shape of signs and maths letters, one per page.

    python pages.py TYPST BYETEX DIR [math|text|letters] [SIGNS]

SIGNS is a file with one sign per line (default: sym.txt beside this script).
Needs pdflatex, pymupdf and numpy. Prints the signs that are missing on the
LaTeX page and those that look least alike; many of the latter are only other
fonts, so look at the pages.
"""
import pathlib
import subprocess
import sys

import numpy as np
import pymupdf

HERE = pathlib.Path(__file__).parent
FONTS = '#set text(font: ("New Computer Modern", "Libertinus Serif"))\n'
FRONT = (
    "#align(center, text(18pt)[*Title of it*])\n#align(center)[Ann Author]\n\n"
    "*Abstract.* #lorem(60)\n\n= Signs\n#lorem(40)\n\n"
)
LATIN = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"
GREEK = "ΓΔΘΛΞΠΣΥΦΨΩαβγδεζηθικλμνξπρστυφχψω"


def quoted(sign):
    return '"' + "".join(f"\\u{{{ord(c):x}}}" for c in sign) + '"'


def middle(page):
    """Height of the first letter, and the ink between it and the last one."""
    pix = page.get_pixmap(dpi=260, colorspace="gray")
    ink = np.frombuffer(pix.samples, dtype=np.uint8).reshape(pix.h, pix.stride)[:, : pix.w] < 145
    columns = ink.any(0)
    if not columns.any():
        return None
    at = np.where(columns)[0]
    left, right = at[0], at[-1]
    while left < right and columns[left]:
        left += 1
    while right > left and columns[right]:
        right -= 1
    rows = np.where(ink[:, at[0] : left].any(1))[0]
    part = ink[:, left : right + 1]
    if not part.any():
        # An italic letter may reach over the sign; then it is no loss.
        return (np.ptp(rows) + 1, None) if at[-1] - at[0] < 3.2 * (np.ptp(rows) + 1) else None
    r, c = np.where(part.any(1))[0], np.where(part.any(0))[0]
    return np.ptp(rows) + 1, part[r[0] : r[-1] + 1, c[0] : c[-1] + 1]


def small(ink, n=24):
    side = max(ink.shape)
    square = np.zeros((side, side))
    y, x = (side - ink.shape[0]) // 2, (side - ink.shape[1]) // 2
    square[y : y + ink.shape[0], x : x + ink.shape[1]] = ink
    cell = np.minimum(np.arange(side) * n // side, n - 1)
    out = np.zeros((n, n))
    np.add.at(out, (cell[:, None], cell[None, :]), square)
    grown = np.pad(out, 1)
    return sum(grown[1 + i : n + 1 + i, 1 + j : n + 1 + j] for i in (-1, 0, 1) for j in (-1, 0, 1))


def main():
    typst, byetex, work = sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3])
    kind = sys.argv[4] if len(sys.argv) > 4 else "math"
    listed = pathlib.Path(sys.argv[5]) if len(sys.argv) > 5 else HERE / "sym.txt"
    signs = listed.read_text().split("\n")[:-1]
    if kind == "letters":
        signs = [f"{f}({c})" for f in "bb cal scr frak bold mono sans".split() for c in LATIN + GREEK]
        parts = [f"$ H {s} H $" for s in signs]
    elif kind == "math":
        parts = [f"$ H #symbol({quoted(s)}) H $" for s in signs]
    else:
        parts = [f"H #{quoted(s)} H" for s in signs]
    work.mkdir(parents=True, exist_ok=True)
    page = "#set page(width: 9cm, height: 3cm, margin: .5cm)\n"
    (work / "wanted.typ").write_text(page + FONTS + "\n#pagebreak()\n".join(parts))
    subprocess.run([typst, "compile", work / "wanted.typ"], check=True)
    (work / "paper.typ").write_text(FONTS + FRONT + "\n\n".join(parts))
    out = work / "out"
    subprocess.run([byetex, "export", work / "paper.typ", "-j", "ieee", "-o", out, "--force"], check=True)
    head, body = (out / "paper.tex").read_text().split("\\section", 1)
    title, body = body.split("\n", 1)
    body = body.replace("\\end{document}", "")
    if kind == "text":
        shown = [p for p in body.split("\n\n") if p.strip()][1:]
    else:
        shown = ["\\begin{equation*}" + p for p in body.split("\\begin{equation*}")[1:]]
    assert len(shown) == len(signs), (len(shown), len(signs))
    head = head.split("\\begin{document}")[0]
    pages = "\n\n\\clearpage\n".join(shown)
    start = "\\begin{document}\\onecolumn\\pagestyle{empty}\n"
    (out / "pages.tex").write_text(f"{head}{start}{pages}\n\\end{{document}}\n")
    subprocess.run(["pdflatex", "-interaction=nonstopmode", "pages.tex"], cwd=out, stdout=subprocess.DEVNULL)
    ours, wanted = pymupdf.open(out / "pages.pdf"), pymupdf.open(work / "wanted.pdf")
    found = []
    for i, sign in enumerate(signs):
        a, b = middle(wanted[i]), middle(ours[i])
        if a is None or a[1] is None:
            continue
        if b is None:
            found.append((-1.0, sign))
        elif b[1] is not None:
            x, y = small(a[1]), small(b[1])
            found.append((float((x * y).sum() / np.sqrt((x * x).sum() * (y * y).sum())), sign))
    found.sort()
    print("missing:", " ".join(s for v, s in found if v < 0) or "none")
    print("least alike:", " ".join(f"{s} {v:.2f}" for v, s in found[:60] if v >= 0))


main()
