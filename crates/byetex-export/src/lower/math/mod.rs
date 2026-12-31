//! Equations → LaTeX maths.
//!
//! [`walk`] reads realized content element by element into pieces, [`item`]
//! puts the pieces next to each other the way a careful author would type
//! them. Realizing first means that the paper's own functions, show rules and
//! `context` have run, also inside a formula.

mod item;
mod matrix;
mod number;
pub mod rules;
pub mod symbols;
pub mod typed;
mod units;
mod walk;

use typst::diag::SourceResult;
use typst::foundations::{Content, Packed, StyleChain};
use typst::introspection::SplitLocator;
use typst::math::{EquationElem, MathSize};
use typst::routines::Pair;
use typst::text::{TextElem, WeightDelta};
use typst::{World, WorldExt};

use self::item::Env;
use super::{label_name, Ctx};
use crate::ir;

pub use self::number::{styles_inside, Printed};

/// An equation in running text.
pub fn inline(
    ctx: &mut Ctx,
    elem: &Packed<EquationElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<String> {
    let mut raw = Vec::new();
    walk::walk(ctx, &elem.body, locator, styles, &mut raw)?;
    let env = Env {
        size: MathSize::Text,
        color: ctx.base.color,
    };
    let group = walk::close(raw, env);
    let WeightDelta(delta) = styles.get(TextElem::delta);
    let weight = i64::from(styles.get(TextElem::weight).to_number()) + delta;
    // In `*strong*` text.
    let tex = if weight >= 600 && !group.tex.is_empty() {
        format!("\\boldsymbol{{{}}}", group.tex)
    } else {
        group.breakable()
    };
    let known = ctx.formulas.entry(elem.span().into_raw().get());
    let known = known.or_insert_with(|| Some(tex.clone()));
    if known.as_ref().is_some_and(|k| *k != tex) {
        *known = None;
    }
    Ok(tex)
}

/// A displayed equation.
pub fn display(
    ctx: &mut Ctx,
    elem: &Packed<EquationElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<ir::Equation> {
    let display = EquationElem::size.set(MathSize::Display).wrap();
    let styles = styles.chain(&display);
    let mut raw = Vec::new();
    walk::walk(ctx, &elem.body, locator, styles, &mut raw)?;
    let env = Env {
        size: MathSize::Display,
        color: ctx.base.color,
    };
    let numbering = elem.numbering.get_ref(styles).as_ref();
    let number = match numbering {
        Some(numbering) => number::shown(ctx, elem, numbering, locator, styles)?,
        None => None,
    };
    let numbering = numbering.filter(|_| number.as_deref() != Some(""));
    let rows = walk::split(raw, env);
    let single = rows.len() == 1;
    let fills: Vec<bool> = rows
        .iter()
        .map(|r| r.marks.contains(&walk::Mark::Fill))
        .collect();
    let marks: Vec<walk::Mark> = rows.iter().flat_map(|r| r.marks.clone()).collect();
    let tags: Vec<(usize, String)> = rows
        .iter()
        .enumerate()
        .flat_map(|(i, row)| {
            row.marks.iter().filter_map(move |mark| match mark {
                walk::Mark::Tag(tag) => Some((i, tag.clone())),
                _ => None,
            })
        })
        .collect();
    let mut rows: Vec<ir::EquationRow> = rows
        .into_iter()
        .map(|row| {
            let mut tex = row.tex();
            let mut breaks = Vec::new();
            if single {
                // Nothing to align with.
                let mut before = 0;
                tex = row.cells.iter().fold(String::new(), |mut out, cell| {
                    let at = out.len() + usize::from(!out.is_empty() && !cell.tex.is_empty());
                    // The author's own points stand at signs, too.
                    if !out.is_empty() && cell.dangling {
                        let plus = ["+", "-", "\\pm", "\\mp", "\\cdot", "\\times"];
                        let kind = match plus.iter().any(|s| cell.tex.starts_with(s)) {
                            true => ir::BreakKind::Binary,
                            false => ir::BreakKind::Relation,
                        };
                        breaks.push(ir::Break {
                            at,
                            width: before,
                            kind,
                        });
                        before += 500;
                    }
                    breaks.extend(cell.breaks.iter().map(|b| ir::Break {
                        at: b.at + at,
                        width: b.width + before,
                        kind: b.kind,
                    }));
                    before += (cell.extent.width.max(0.0) * 1000.0) as u32;
                    if !out.is_empty() && !cell.tex.is_empty() {
                        out.push(' ');
                    }
                    out.push_str(&cell.tex);
                    out
                });
            } else {
                breaks = number::row_breaks(&row, &tex);
            }
            let milli = |em: f32| (em.max(0.0) * 1000.0) as u32;
            ir::EquationRow {
                cells: row
                    .cells
                    .iter()
                    .map(|c| ir::EquationCell {
                        width: milli(c.extent.width),
                        sign: c.dangling,
                    })
                    .collect(),
                width: milli(row.width()),
                tex,
                label: row.label,
                // Unless marked; only used when rows are numbered one by one.
                numbered: !row.marked,
                breaks,
                ..Default::default()
            }
        })
        .collect();
    let per_row = numbering.is_some()
        && (marks.contains(&walk::Mark::Rows) || rows.iter().any(|r| r.label.is_some()));
    let mut number = number;
    // Said as LaTeX says it, so that `(2)` is not taken for a count.
    for (row, mark) in tags {
        match rows.get_mut(row).filter(|_| per_row) {
            Some(row) => row.number = Some(format!("\\tag{{{mark}}}")),
            None => number = Some(format!("\\tag{{{mark}}}")),
        }
    }
    for mark in &marks {
        let walk::Mark::Letter(from) = *mark else {
            continue;
        };
        let letter = |i: usize| {
            let at = b'a'.checked_add(from)?.checked_add(u8::try_from(i).ok()?)?;
            at.is_ascii_lowercase()
                .then(|| format!("(1{})", char::from(at)))
        };
        if per_row {
            for (i, row) in rows
                .iter_mut()
                .filter(|r| r.numbered && r.number.is_none())
                .enumerate()
            {
                row.number = letter(i);
            }
        } else {
            number = letter(0).or(number);
        }
    }
    let mut eq = ir::Equation {
        rows,
        numbered: numbering.is_some(),
        label: elem
            .label()
            .map(label_name)
            // `<->` tells a package something.
            .filter(|l| !l.starts_with("byetex:") && l.contains(char::is_alphanumeric)),
        number,
        per_row,
        ends_par: ends_par(ctx, elem),
        alias: None,
    };
    if numbering.is_none() {
        typed::read(&mut eq, &fills);
    }
    Ok(eq)
}

/// Whether the author left an empty line after the equation. Typst's layout
/// does not tell, as it indents no paragraph there.
fn ends_par(ctx: &Ctx, elem: &Packed<EquationElem>) -> bool {
    let span = elem.span();
    let world = &ctx.engine.world;
    let after = |c: char| c.is_whitespace() || "])}".contains(c);
    let blank_line = || {
        let source = world.source(span.id()?).ok()?;
        let range = world.range(span)?;
        let text = source.text();
        if !text.get(range.clone())?.ends_with('$') {
            return None;
        }
        let rest = text.get(range.end..)?.trim_start_matches([' ', '\t']);
        let rest = match rest.strip_prefix('<') {
            Some(label) => label.split_once('>')?.1,
            None => rest,
        };
        // It may be the last thing in a block of its own.
        let blank = &rest[..rest.len() - rest.trim_start_matches(after).len()];
        let mut lines = blank.split([']', ')', '}']);
        let closed =
            lines.clone().count() > 1 && blank.trim_start_matches([' ', '\t']).starts_with('\n');
        Some(closed || lines.any(|l| l.matches('\n').count() > 1))
    };
    blank_line().unwrap_or(false)
}

/// A tagged equation between blocks; `shown` is what its show rules made of it.
pub fn block(
    ctx: &mut Ctx,
    elem: &Content,
    shown: &[Pair],
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Vec<ir::Block>,
) -> SourceResult<()> {
    let Some(elem) = elem.to_packed::<EquationElem>() else {
        return Ok(());
    };
    if elem.block.get(styles) {
        let mut eq = number::lower(ctx, elem, shown, styles, locator)?;
        ctx.numbers.settle(elem.span().into_raw().get(), &mut eq);
        if !eq.rows.is_empty() {
            out.push(ir::Block::Equation(eq));
        }
    } else {
        let styles = styles_inside(shown).unwrap_or(styles);
        let tex = inline(ctx, elem, locator, styles)?;
        out.push(ir::Block::Par(vec![ir::Inline::Math(tex)]));
        for (inner, _) in shown {
            if let Some(tag) = inner.to_packed::<typst::introspection::TagElem>() {
                ctx.tag(&tag.tag);
            }
        }
    }
    Ok(())
}

/// A displayed equation where only a line of text fits, e.g. in a caption.
pub fn in_line(eq: &ir::Equation) -> String {
    let typed = |number: &Option<String>| {
        let bare = number.as_deref()?.strip_prefix("\\tag{")?;
        Some(format!(" \\quad ({}", bare.replace('}', ")")))
    };
    let rows: Vec<String> = eq
        .rows
        .iter()
        .map(|r| r.tex.clone() + &typed(&r.number).unwrap_or_default())
        .collect();
    match rows.as_slice() {
        [one] => {
            let number = typed(&eq.number).unwrap_or_default();
            format!("\\displaystyle {one}{number}")
        }
        rows => format!(
            "\\begin{{aligned}} {} \\end{{aligned}}",
            rows.join(" \\\\ ")
        ),
    }
}
