"""Drawings built from layout parts, and layouts that only look like them.
Each drawing has to come out as one picture, in a figure and in the text;
each layout as text. `h-` was written before the fixes were tried on it."""
import re
import cases
from cases import case

cases.C.clear()
E = "Potters mark the foot of a bowl before it dries, since a damp mark closes and a dry one chips the glaze around it. "
EN = '''#set page(margin: 2.6cm)
#align(center)[#text(16pt)[*Marks on a Dish*] \\ #v(2pt) Rim Maker \\ _Potsherd Institute, Long Street_]
'''
TWO = ("elsevier", "ieee")
ONE_PICTURE = [r"\A(?:(?!\\includegraphics)(?s:.))*\\includegraphics(?:(?!\\includegraphics)(?s:.))*\Z"]

TWO_PICTURES = [r"(includegraphics(?s:.)*){2}"]


def drawing(name, before, body, words, want=ONE_PICTURE):
    """`words` stand in the picture only."""
    gone = [rf"(?m)^(?!%|\\Description).*\b{w}\b" for w in words]
    f = f"{before}\n= Feet\n{E}\n\n#figure({body}, caption: [A mark.])\n\n{E}"
    case(name + "-fig", f, want, gone, TWO, head=EN)
    t = f"{before}\n= Feet\n{E}\n\n#align(center, {body})\n\n{E}"
    case(name + "-text", t, want, gone, TWO, head=EN)


def layout(name, before, body, words, figure=True, ruled=False):
    """Stays text: no picture, every word there."""
    kept = [rf"\b{w}\b" for w in words]
    if figure:
        f = f"{before}\n= Feet\n{E}\n\n#figure({body}, caption: [A mark.])\n\n{E}"
        case(name + "-fig", f, kept, [r"includegraphics"], TWO, head=EN)
    t = f"{before}\n= Feet\n{E}\n\n#{body}\n\n{E}"
    case(name + "-text", t, kept, [] if ruled else [r"includegraphics"], TWO, head=EN)


# ---- drawings
TREE = '''#let tree(root, ..kids) = {
  let kids = kids.pos()
  if kids.len() == 0 { return box(inset: (x: 3pt), align(center, root)) }
  context {
    let boxes = kids.map(k => box(k))
    let ws = boxes.map(b => measure(b).width)
    let total = ws.sum() + 10pt * (ws.len() - 1)
    let w = calc.max(total, measure(root).width)
    let x0 = (w - total) / 2
    box(width: w, stack(dir: ttb, spacing: 2pt, align(center, root),
      box(width: w, height: 14pt, {
        let x = x0
        for cw in ws {
          place(line(start: (w / 2, 0pt), end: (x + cw / 2, 14pt), stroke: 0.5pt))
          x += cw + 10pt
        }
      }),
      pad(left: x0, grid(columns: ws, column-gutter: 10pt, align: top, ..boxes))))
  }
}'''
drawing("tree-measured", TREE, "tree([Kiln], [Ash], tree([Glaze], [Tin], [Lead]))", ["Kiln", "Tin"])
drawing("tree-two", TREE, "grid(columns: 2, column-gutter: 3em, align: bottom, tree([Kiln], [Ash], tree([Glaze], [Tin], [Lead])), tree([Wheel], [Foot], [Lip]))", ["Kiln", "Wheel", "Lip"], TWO_PICTURES)
drawing("tree-grid", "", "grid(columns: 2, column-gutter: 12pt, row-gutter: 3pt, align: center, grid.cell(colspan: 2)[Kiln], line(start: (20pt, 0pt), end: (0pt, 12pt)), line(end: (20pt, 12pt)), [Ash], [Glaze])", ["Kiln", "Ash"])
drawing("tree-stack", "", "stack(dir: ttb, spacing: 4pt, [Kiln], stack(dir: ltr, spacing: 6pt, line(start: (24pt, 0pt), end: (0pt, 14pt)), line(end: (24pt, 14pt))), stack(dir: ltr, spacing: 30pt, [Ash], [Glaze]))", ["Kiln", "Glaze"])
drawing("square", "#let ar = line(length: 1.2cm, stroke: 0.6pt)", "grid(columns: 3, gutter: 6pt, align: center + horizon, $A$, ar, $B$, line(angle: 90deg, length: 0.8cm), [], line(angle: 90deg, length: 0.8cm), $C$, ar, $D$)", [])
drawing("flow", "#let step(b) = rect(inset: 6pt, radius: 3pt, b)", "stack(dir: ltr, spacing: 4pt, step[Dig], align(horizon, line(length: 18pt)), step[Wedge], align(horizon, line(length: 18pt)), step[Throw])", ["Dig", "Wedge"])
drawing("flow-arrows", "#let step(b) = box(stroke: 0.6pt, inset: 6pt, b)", "grid(columns: 5, gutter: 5pt, align: horizon, step[Dig], [$arrow.r$], step[Wedge], [$arrow.r$], step[Throw])", ["Dig", "Wedge"])
drawing("flow-down", "#let step(b) = box(stroke: 0.6pt, inset: 6pt, b)", "stack(dir: ttb, spacing: 5pt, step[Dig the clay], $arrow.b$, step[Wedge it well], $arrow.b$, step[Throw])", ["Dig", "Wedge"])
drawing("timeline", "", "box(width: 8cm, height: 1.2cm, { place(dy: 0.5cm, line(length: 100%)); for (i, y) in ((0, [1710]), (45, [1745]), (90, [1790])) { place(dx: i * 1%, dy: 0.4cm, line(angle: 90deg, length: 0.2cm)); place(dx: i * 1% - 6pt, dy: 0.75cm, y) } })", ["1745"])
drawing("seats", "#let seat(n) = circle(radius: 9pt, align(center + horizon, text(8pt, n)))", "grid(columns: 4, gutter: 8pt, seat[Ada], seat[Bo], seat[Cy], seat[Di], grid.cell(colspan: 4, rect(width: 100%, align(center)[Wheel])), seat[Ed], seat[Flo], seat[Gus], seat[Hal])", ["Ada", "Hal"])
drawing("board", "", "grid(columns: (16pt,) * 4, rows: 16pt, align: center + horizon, fill: (x, y) => if calc.odd(x + y) { gray }, ..range(16).map(i => if calc.rem(i, 5) == 0 [K] else []))", [])
drawing("curve", "", "stack(dir: ttb, spacing: 3pt, stack(dir: ltr, spacing: 40pt, [Clay], [Slip]), curve(stroke: 0.6pt, curve.move((0pt, 0pt)), curve.cubic((10pt, 16pt), (50pt, 16pt), (60pt, 0pt))), [mixing])", ["Slip", "mixing"])

# ---- layouts
PROSE = E * 2
layout("table", "", "table(columns: 3, [Bowl], [Mark], [Year], [red], [star], [1710], [white], [ring], [1745])", ["star", "1745"])
layout("grid-lined", "", "grid(columns: 3, stroke: 0.5pt, inset: 5pt, [Bowl], [Mark], [Year], [red], [star], [1710], [white], [ring], [1745])", ["star", "1745"])
layout("grid-rules", "", "grid(columns: 3, inset: 5pt, grid.hline(), [Bowl], [Mark], [Year], grid.hline(), [red], [star], [1710], [white], [ring], [1745], grid.hline())", ["star", "1745"])
layout("frame", "", f"block(stroke: 0.6pt, inset: 8pt)[{PROSE}]", ["Potters", "glaze"], figure=False)
layout("frame-title", "", f"block(stroke: 0.6pt, inset: 8pt)[*Remark* #line(length: 100%) {PROSE}]", ["Remark", "glaze"], figure=False)
layout("side", "", f"grid(columns: (1fr, 1fr), gutter: 1em, [Before. {PROSE}], [After. {PROSE}])", ["Before", "After"], figure=False)
layout("side-ruled", "", f"grid(columns: (1fr, auto, 1fr), gutter: 1em, [Before. {PROSE}], line(angle: 90deg, length: 3cm), [After. {PROSE}])", ["Before", "After"], figure=False, ruled=True)
layout("cards", "#let card(t, b) = block(stroke: 0.5pt, inset: 6pt, radius: 3pt)[*#t* \\ #b]", f"grid(columns: 2, gutter: 8pt, card[Foot][{E}], card[Lip][{E}], card[Wall][{E}], card[Rim][{E}])", ["Lip", "Rim"], figure=False)
layout("stack-prose", "", f"stack(dir: ttb, spacing: 6pt, [First. {E}], line(length: 100%), [Then. {E}])", ["First", "Then"], figure=False)
layout("list-ruled", "", "stack(dir: ttb, spacing: 6pt, line(length: 100%), [- one kiln\n- two wheels], line(length: 100%))", ["kiln", "wheels"], figure=False)

# ---- held out
drawing("h-abstree", "", "align(center)[#stack(dir: ttb, spacing: 2pt, $times$, box(width: 60pt, height: 12pt)[#place(line(start: (30pt, 0pt), end: (10pt, 12pt)))#place(line(start: (30pt, 0pt), end: (50pt, 12pt)))], grid(columns: (30pt, 30pt), align: center, [seven], [nine]))]", ["seven", "nine"])
drawing("h-genealogy", "#let who(n, y) = box(stroke: 0.5pt + gray, inset: 4pt, align(center)[#n \\ #text(8pt, y)])", "grid(columns: 3, column-gutter: 0pt, align: center + horizon, who[Marta][1701], line(length: 1cm), who[Johann][1698], [], line(angle: 90deg, length: 0.7cm), [], [], who[Greta][1725], [])", ["Marta", "Greta"])
drawing("h-automaton", "#let st(n) = circle(radius: 11pt, stroke: 0.7pt, align(center + horizon, n))", "stack(dir: ltr, spacing: 3pt, st[wet], align(horizon, stack(spacing: 2pt, align(center, text(7pt)[sun]), line(length: 28pt))), st[dry], align(horizon, stack(spacing: 2pt, align(center, text(7pt)[fire]), line(length: 28pt))), st[hard])", ["wet", "fire"])
drawing("h-square-arrows", "", "grid(columns: 3, gutter: 8pt, align: center + horizon, $G$, $stretch(arrow.r, size: #30pt)^f$, $H$, line(angle: 90deg, length: 20pt), line(length: 25pt, angle: 45deg), line(angle: 90deg, length: 20pt), $K$, $stretch(arrow.r, size: #30pt)_g$, $L$)", [])
drawing("h-timeline", "#let ev(y, w) = stack(dir: ttb, spacing: 3pt, text(8pt, y), circle(radius: 2.5pt, fill: black), text(8pt, w))", "stack(dir: ltr, spacing: 0pt, ev[1710][founded], align(horizon, line(length: 2cm)), ev[1745][burnt], align(horizon, line(length: 2cm)), ev[1790][rebuilt])", ["founded", "burnt"])
drawing("h-class", "#let hut(n) = rect(width: 38pt, height: 22pt, align(center + horizon, text(8pt, n)))", "grid(columns: 3, gutter: 6pt, hut[Ina], hut[Joe], hut[Kim], hut[Lea], hut[Max], hut[Nat])", ["Ina", "Nat"])
drawing("h-poly", "", "stack(dir: ttb, spacing: 4pt, [apex], polygon(stroke: 0.6pt, (30pt, 0pt), (0pt, 40pt), (60pt, 40pt)), stack(dir: ltr, spacing: 44pt, [left], [right]))", ["apex", "left"])
layout("h-pros", "", "grid(columns: (1fr, 1fr), gutter: 1em, [*Pros* \n- cheap clay\n- quick fire], [*Cons* \n- weak foot\n- dull glaze])", ["Pros", "dull"], figure=False)
layout("h-callout", "", f"block(fill: luma(235), inset: 8pt, radius: 4pt)[#grid(columns: (auto, 1fr), gutter: 6pt, [*Note*], [{E}])]", ["Note", "glaze"], figure=False)
layout("h-quote-bar", "", f"block(stroke: (left: 2pt + gray), inset: (left: 8pt))[{PROSE}]", ["Potters"], figure=False)
layout("h-ruled-title", "", f"stack(dir: ttb, spacing: 5pt, align(center)[*Summary*], line(length: 100%, stroke: 0.4pt), [{PROSE}], line(length: 100%, stroke: 0.4pt))", ["Summary", "Potters"], figure=False)
layout("h-spans", "", "table(columns: 3, stroke: none, table.hline(), table.cell(colspan: 3)[Bowls], table.hline(start: 1, end: 3), [red], [star], [1710], [white], [ring], [1745], table.hline())", ["star", "1745"])
layout("h-chips", "", f"[We use #box(stroke: 0.5pt, inset: 2pt)[tin], #box(stroke: 0.5pt, inset: 2pt)[lead] and #box(fill: yellow, inset: 2pt)[ash] in every glaze. {E}]", ["tin", "ash"], figure=False)

# ---- held out, second set
drawing("k-stemma", "#let down(..xs) = box(width: 90pt, height: 16pt, for x in xs.pos() { place(line(start: (45pt, 0pt), end: (x, 16pt), stroke: 0.4pt)) })", "stack(dir: ttb, spacing: 3pt, align(center)[Archetype], align(center, down(10pt, 80pt)), align(center, stack(dir: ltr, spacing: 40pt, [Codex], [Scroll])))", ["Archetype", "Scroll"])
drawing("k-org", "#let unit(n) = box(fill: luma(230), inset: 5pt, radius: 2pt, n)", "grid(columns: (1fr, 1fr), align: center, row-gutter: 0pt, grid.cell(colspan: 2, unit[Director]), grid.cell(colspan: 2, line(angle: 90deg, length: 12pt)), grid.cell(colspan: 2, line(length: 50%)), line(angle: 90deg, length: 12pt), line(angle: 90deg, length: 12pt), unit[Throwing], unit[Firing])", ["Director", "Firing"])
drawing("k-loop", "#let st(n) = box(stroke: 1pt, radius: 50%, inset: 7pt, n)", "[#stack(dir: ltr, spacing: 4pt, st[idle], align(horizon)[$arrow.r.long$], st[busy], align(horizon)[$arrow.r.long$], st[done])]", ["idle", "busy"])
drawing("k-pipeline", "#let b(t) = rect(width: 60pt, fill: aqua.lighten(70%), stroke: 0.5pt, align(center, text(9pt, t)))\n#let v = align(center, line(angle: 90deg, length: 10pt))", "block(width: 60pt, stack(dir: ttb, b[Collect], v, b[Clean], v, b[Fit], v, b[Report]))", ["Collect", "Report"])
drawing("k-triangle", "", "box(width: 70pt, height: 60pt)[#place(top + center)[$A$]#place(bottom + left)[$B$]#place(bottom + right)[$C$]#place(line(start: (31pt, 12pt), end: (8pt, 48pt)))#place(line(start: (39pt, 12pt), end: (62pt, 48pt)))#place(line(start: (12pt, 55pt), end: (58pt, 55pt)))]", [])
drawing("k-go", "", "grid(columns: (12pt,) * 6, rows: 12pt, stroke: 0.3pt, align: center + horizon, fill: (x, y) => if (x, y) in ((1, 1), (2, 3), (4, 4)) { black } else if (x, y) in ((3, 1), (2, 2)) { luma(200) }, ..range(36).map(_ => []))", [])
drawing("k-desks", "#let desk(n) = box(width: 34pt, height: 18pt, stroke: 0.5pt, align(center + horizon, text(7pt, n)))", "stack(dir: ttb, spacing: 6pt, align(center, box(stroke: 0.5pt, inset: 4pt)[Blackboard]), stack(dir: ltr, spacing: 6pt, desk[Ulf], desk[Vera], desk[Willi]), stack(dir: ltr, spacing: 6pt, desk[Xaver], desk[Yara], desk[Zoe]))", ["Vera", "Zoe"])
drawing("k-bracket", "", "grid(columns: 3, column-gutter: 4pt, align: horizon, [Semifinal], curve(stroke: 0.5pt, curve.move((10pt, 0pt)), curve.line((0pt, 0pt)), curve.line((0pt, 24pt)), curve.line((10pt, 24pt))), stack(spacing: 14pt, [Alma], [Berta]))", ["Semifinal", "Berta"])
layout("k-derivation", "", "stack(dir: ttb, spacing: 3pt, align(center)[$A tack B$ #h(2em) $B tack C$], line(length: 90pt), align(center)[$A tack C$])", [r"vdash"], figure=False, ruled=True)
layout("k-definition-box", "", f"rect(width: 100%, inset: 8pt)[*Definition.* A _glaze_ is a thin coat. {E}]", ["Definition", "coat"], figure=False)
layout("k-key", "#let sw(c) = box(width: 8pt, height: 8pt, fill: c)", f"[Bowls are #sw(red) red, #sw(blue) blue or #sw(green) green in the plan. {E}]", ["red", "green"], figure=False, ruled=True)
layout("k-facts", "", f"grid(columns: (auto, 1fr), stroke: (bottom: 0.4pt), inset: 5pt, [Place], [{E}], [Date], [{E}], [Maker], [{E}])", ["Place", "Maker"], figure=False)
layout("k-interview", "", f"block(fill: luma(240), inset: 8pt)[*Q:* Who made it? \\ *A:* {E} #line(length: 100%) *Q:* When? \\ *A:* In 1710, they say, or a little later than that.]", ["Who", "1710"], figure=False)
layout("k-badge", "", f"grid(columns: (auto, 1fr), column-gutter: 8pt, circle(radius: 8pt, align(center + horizon, text(8pt)[1])), [{PROSE}], circle(radius: 8pt, align(center + horizon, text(8pt)[2])), [{PROSE}])", ["Potters"], figure=False, ruled=True)
layout("k-table-fill", "", "table(columns: 3, fill: (x, y) => if y == 0 { gray }, [Bowl], [Mark], [Year], [red], [star], [1710], [white], [ring], [1745])", ["star", "1745"])
layout("k-latin", "", "table(columns: (18pt,) * 4, rows: 18pt, align: center + horizon, ..\"ABCDBADCCDABDCBA\".clusters().map(c => [#c]))", [r"A & B & C & D"])
layout("k-matrix", "", "table(columns: (24pt,) * 3, rows: 24pt, align: center + horizon, fill: (x, y) => if x == y { green.lighten(60%) }, [51], [3], [2], [4], [47], [6], [1], [5], [60])", ["51", "47"])

if __name__ == "__main__":
    cases.main()
