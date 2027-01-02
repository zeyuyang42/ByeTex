//! Matrices, vectors and case distinctions.

use typst::diag::SourceResult;
use typst::foundations::{Content, Packed, StyleChain};
use typst::introspection::SplitLocator;
use typst::layout::grid::resolve::{CellGrid, Entry};
use typst::layout::{GridCell, HAlignment};
use typst::math::*;
use typst::model::TableCell;
use unicode_math_class::MathClass;

use super::item::*;
use super::symbols;
use super::walk::{split_cells, walk};
use crate::lower::{table, Ctx, Look};

/// Lowers every cell; a cell splits further at its own alignment points.
fn cells(
    ctx: &mut Ctx,
    rows: &[Vec<&Content>],
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<Vec<Vec<Vec<Group>>>> {
    let env = Env {
        size: styles.get(EquationElem::size),
        color: Look::of(styles).color,
    };
    let mut out = Vec::new();
    for row in rows {
        let mut line = Vec::new();
        for cell in row {
            let mut raw = Vec::new();
            walk(ctx, cell, locator, styles, &mut raw)?;
            // Typst ignores line breaks here.
            raw.retain(|r| !matches!(r, Raw::Break));
            let cell = split_cells(raw, env, true)
                .into_iter()
                .next()
                .map(|r| r.cells)
                .unwrap_or_else(|| vec![Group::default()]);
            line.push(cell);
        }
        out.push(line);
    }
    // Every row needs the same number of sub-columns.
    let columns = out.iter().map(Vec::len).max().unwrap_or(0);
    for c in 0..columns {
        let most = out
            .iter()
            .filter_map(|r| r.get(c))
            .map(Vec::len)
            .max()
            .unwrap_or(1);
        for row in &mut out {
            while row.len() <= c {
                row.push(vec![Group::default()]);
            }
            while row[c].len() < most {
                row[c].push(Group::default());
            }
        }
    }
    Ok(out)
}

fn extent(cells: &[Vec<Vec<Group>>], unit: f32) -> Extent {
    let columns = cells.first().map_or(0, Vec::len);
    let mut width = 1.0;
    for c in 0..columns {
        let widest = cells
            .iter()
            .filter_map(|r| r.get(c))
            .map(|c| c.iter().map(|g| g.extent.width).sum::<f32>())
            .fold(0.0, f32::max);
        width += widest + 1.0;
    }
    let height: f32 = cells
        .iter()
        .map(|r| {
            let mut line = Extent::default();
            for g in r.iter().flatten() {
                line.beside(g.extent);
            }
            (line.up + line.down + 0.2).max(1.2)
        })
        .sum();
    Extent::new(
        width * unit,
        height * unit / 2.0 + AXIS,
        height * unit / 2.0 - AXIS,
    )
}

fn lines(cells: &[Vec<Vec<Group>>]) -> Vec<String> {
    // After an alignment point, `=` needs something to stand next to.
    let text = |(i, g): (usize, &Group)| match i % 2 == 1 && g.dangling {
        true => format!("{{}}{}", g.tex),
        false => g.tex.clone(),
    };
    cells
        .iter()
        .map(|row| {
            row.iter()
                .flat_map(|cell| cell.iter().enumerate().map(text))
                .collect::<Vec<_>>()
                .join(" & ")
                .trim_end()
                .to_string()
        })
        .collect()
}

/// What stands between `\begin{…}` and `\end{…}`. Every row has its own line in
/// the source unless all of it is short.
pub fn rows(lines: &[String]) -> String {
    let length: usize = lines.iter().map(String::len).sum();
    let tall = match lines.len() {
        0..=2 => length > 60,
        3..=4 => length > 20,
        _ => true,
    };
    let (edge, end) = if tall {
        ("\n", " \\\\\n")
    } else {
        (" ", " \\\\ ")
    };
    let mut out = edge.to_string();
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            out.push_str(end);
        }
        // `[` right after `\\` would be read as a length.
        if i > 0 && (line.starts_with('[') || line.starts_with('*')) {
            out.push_str("{}");
        }
        out.push_str(line);
    }
    out.push_str(edge);
    out
}

fn push(out: &mut Vec<Raw>, tex: String, styles: StyleChain, extent: Extent, fenced: (bool, bool)) {
    let mut item = Item::new(
        Body::Tex(tex),
        MathClass::Normal,
        styles.get(EquationElem::size),
        Look::of(styles).color,
    );
    item.extent = extent;
    if fenced.0 {
        item.class = MathClass::Opening;
    }
    if fenced.1 {
        item.rclass = MathClass::Closing;
    }
    out.push(Raw::Item(Box::new(item)));
}

fn side(c: Option<char>, prefix: &str) -> String {
    c.and_then(|c| symbols::grown(c, prefix))
        .unwrap_or_else(|| format!("{prefix}."))
}

#[allow(clippy::too_many_arguments)]
fn matrix(
    ctx: &mut Ctx,
    content: &[Vec<&Content>],
    (open, close): (Option<char>, Option<char>),
    align: HAlignment,
    lines_at: (&[usize], &[usize]),
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Vec<Raw>,
) -> SourceResult<()> {
    let size = styles.get(EquationElem::size);
    // In running text Typst sets the cells in script size, like `smallmatrix`.
    let small = size != MathSize::Display;
    let inner = style_for_denominator(styles);
    let inner = styles.chain(&inner);
    let cells = cells(ctx, content, locator, inner)?;
    let shape: Vec<usize> = cells
        .first()
        .map(|r| r.iter().map(Vec::len).collect())
        .unwrap_or_default();
    let columns: usize = shape.iter().sum();
    let (hlines, vlines) = lines_at;
    let align = match align {
        HAlignment::Left | HAlignment::Start => 'l',
        HAlignment::Right | HAlignment::End => 'r',
        HAlignment::Center => 'c',
    };
    let plain = align == 'c'
        && hlines.is_empty()
        && vlines.is_empty()
        && columns <= 10
        && shape.iter().all(|&n| n == 1);
    let mut extent = extent(&cells, scale(inner.get(EquationElem::size)));
    extent.width += 0.6;
    let mut text = lines(&cells);

    let known = match (open, close) {
        (None, None) => Some("matrix"),
        (Some('('), Some(')')) => Some("pmatrix"),
        (Some('['), Some(']')) => Some("bmatrix"),
        (Some('{'), Some('}')) => Some("Bmatrix"),
        (Some('|'), Some('|')) => Some("vmatrix"),
        (Some('‖'), Some('‖')) => Some("Vmatrix"),
        _ => None,
    };
    let fenced = (open.is_some(), close.is_some());
    let tex = match (plain, small, known) {
        (true, false, Some(name)) => {
            format!("\\begin{{{name}}}{}\\end{{{name}}}", rows(&text))
        }
        _ => {
            let table = if plain {
                let name = if small { "smallmatrix" } else { "matrix" };
                format!("\\begin{{{name}}}{}\\end{{{name}}}", rows(&text))
            } else {
                let mut spec = String::new();
                for (c, &subs) in shape.iter().enumerate() {
                    if vlines.contains(&c) {
                        spec.push('|');
                    }
                    if subs == 1 {
                        spec.push(align);
                    } else {
                        for s in 0..subs {
                            if s > 0 && s % 2 == 1 {
                                spec.push_str("@{}");
                            }
                            spec.push(if s % 2 == 0 { 'r' } else { 'l' });
                        }
                    }
                }
                if vlines.contains(&shape.len()) {
                    spec.push('|');
                }
                let count = text.len();
                for (y, line) in text.iter_mut().enumerate() {
                    if hlines.contains(&y) {
                        *line = format!("\\hline {line}");
                    }
                    if y + 1 == count && hlines.contains(&count) {
                        line.push_str(" \\\\ \\hline");
                    }
                }
                let table = format!("\\begin{{array}}{{{spec}}}{}\\end{{array}}", rows(&text));
                if small {
                    format!("{{\\scriptstyle {table}}}")
                } else {
                    table
                }
            };
            if fenced == (false, false) {
                table
            } else {
                format!(
                    "{} {table} {}",
                    side(open, "\\left"),
                    side(close, "\\right")
                )
            }
        }
    };
    push(out, tex, styles, extent, fenced);
    Ok(())
}

/// A table in a formula, such as the moves of a game. `false`: it has cells
/// that an array cannot hold.
pub fn table(
    ctx: &mut Ctx,
    grid: &CellGrid,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Vec<Raw>,
) -> SourceResult<bool> {
    let step = table::step(grid);
    let width = grid.cols.len().div_ceil(step);
    let height = grid.rows.len().div_ceil(step);
    let cells: Vec<_> = grid.entries.iter().filter_map(Entry::as_cell).collect();
    if width == 0 || cells.len() != width * height || cells.iter().any(|c| c.fill.is_some()) {
        return Ok(false);
    }
    let bodies: Vec<Content> = cells.iter().map(|c| table::cell_body(c)).collect();
    let content: Vec<Vec<&Content>> = bodies.chunks(width).map(|r| r.iter().collect()).collect();
    let align = cells
        .first()
        .and_then(|c| match c.body.to_packed::<TableCell>() {
            Some(c) => Some(c.align.get(styles)),
            None => c.body.to_packed::<GridCell>().map(|c| c.align.get(styles)),
        })
        .and_then(|align| align.custom()?.x())
        .unwrap_or(HAlignment::Left);
    let across: Vec<usize> = (0..=height)
        .filter(|&y| table::row_rule(grid, y, width, height) != Default::default())
        .collect();
    let down: Vec<usize> = (0..=width)
        .filter(|&x| table::column_rule(grid, x, width, height))
        .collect();
    matrix(
        ctx,
        &content,
        (None, None),
        align,
        (&across, &down),
        locator,
        styles,
        out,
    )?;
    Ok(true)
}

pub fn mat(
    ctx: &mut Ctx,
    elem: &Packed<MatElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Vec<Raw>,
) -> SourceResult<()> {
    let content: Vec<Vec<&Content>> = elem.rows.iter().map(|r| r.iter().collect()).collect();
    let height = content.len();
    let width = content.first().map_or(0, Vec::len);
    let place = |offsets: &AugmentOffsets, count: usize| -> Vec<usize> {
        offsets
            .0
            .iter()
            .map(|&o| {
                if o < 0 {
                    count.saturating_sub(o.unsigned_abs())
                } else {
                    o.unsigned_abs()
                }
            })
            .collect()
    };
    let (h, v) = match elem.augment.get_cloned(styles) {
        Some(augment) => (place(&augment.hline, height), place(&augment.vline, width)),
        None => Default::default(),
    };
    let delim = elem.delim.get(styles);
    matrix(
        ctx,
        &content,
        (delim.open(), delim.close()),
        elem.align.get(styles),
        (&h, &v),
        locator,
        styles,
        out,
    )
}

pub fn vec(
    ctx: &mut Ctx,
    elem: &Packed<VecElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Vec<Raw>,
) -> SourceResult<()> {
    let content: Vec<Vec<&Content>> = elem.children.iter().map(|c| vec![c]).collect();
    let delim = elem.delim.get(styles);
    matrix(
        ctx,
        &content,
        (delim.open(), delim.close()),
        elem.align.get(styles),
        (&[], &[]),
        locator,
        styles,
        out,
    )
}

pub fn cases(
    ctx: &mut Ctx,
    elem: &Packed<CasesElem>,
    locator: &mut SplitLocator,
    styles: StyleChain,
    out: &mut Vec<Raw>,
) -> SourceResult<()> {
    let content: Vec<Vec<&Content>> = elem.children.iter().map(|c| vec![c]).collect();
    // `cases` sets its branches in text style everywhere.
    let inner = EquationElem::size.set(MathSize::Text).wrap();
    let inner = styles.chain(&inner);
    let cells = cells(ctx, &content, locator, inner)?;
    let mut extent = extent(&cells, 1.0);
    extent.width += 0.5;
    let mut branches: Vec<Vec<String>> = cells
        .iter()
        .flatten()
        .map(|branch| branch.iter().map(|g| g.tex.clone()).collect())
        .collect();
    if branches.iter().all(|b| b.len() == 1) {
        // `x quad "if" y`: the wide space is the column gap of `cases`.
        let parts: Option<Vec<Vec<String>>> = branches.iter().map(|b| halves(&b[0])).collect();
        if let Some(parts) = parts {
            branches = parts;
        }
    } else {
        for branch in &mut branches {
            for cell in branch.iter_mut() {
                let trimmed = cell.trim().trim_start_matches("\\qquad").trim();
                let trimmed = trimmed.strip_prefix("\\quad").unwrap_or(trimmed).trim();
                let trimmed = trimmed.strip_suffix("\\qquad").unwrap_or(trimmed).trim();
                let trimmed = trimmed.strip_suffix("\\quad").unwrap_or(trimmed).trim();
                *cell = trimmed.to_string();
            }
        }
    }
    let columns = branches.iter().map(Vec::len).max().unwrap_or(1);
    // `a &= b`: aligned at the sign, without a gap.
    let equations = columns == 2
        && cells.iter().flatten().any(|b| b.len() == 2)
        && cells
            .iter()
            .flatten()
            .all(|b| b.get(1).is_none_or(|g| g.dangling));
    let text: Vec<String> = branches
        .iter()
        .map(|b| b.join(" & ").trim_end().to_string())
        .collect();
    let delim = elem.delim.get(styles);
    let reverse = elem.reverse.get(styles);
    let (open, close) = if reverse {
        (None, delim.close())
    } else {
        (delim.open(), None)
    };
    let tex = if equations {
        let text: Vec<String> = text.iter().map(|t| t.replacen(" & ", " &", 1)).collect();
        format!(
            "{} \\begin{{aligned}}{}\\end{{aligned}} {}",
            side(open, "\\left"),
            rows(&text),
            side(close, "\\right")
        )
    } else if open == Some('{') && columns <= 2 {
        let body = text.join(" \\\\\n");
        format!("\\begin{{cases}}\n{body}\n\\end{{cases}}")
    } else {
        format!(
            "{} \\begin{{array}}{{@{{}}{}@{{}}}}{}\\end{{array}} {}",
            side(open, "\\left"),
            "l".repeat(columns),
            rows(&text),
            side(close, "\\right")
        )
    };
    push(out, tex, styles, extent, (open.is_some(), close.is_some()));
    Ok(())
}

/// Cuts a branch at its only wide space.
fn halves(tex: &str) -> Option<Vec<String>> {
    let wide = if tex.contains("\\qquad") {
        "\\qquad"
    } else {
        "\\quad"
    };
    let (left, right) = tex.split_once(wide)?;
    let level = |s: &str| {
        s.matches('{').count() == s.matches('}').count()
            && s.matches("\\begin").count() == s.matches("\\end").count()
            && s.matches("\\left").count() == s.matches("\\right").count()
    };
    if right.contains("\\quad") || right.contains("\\qquad") || !level(left) || !level(right) {
        return None;
    }
    Some(vec![left.trim().to_string(), right.trim().to_string()])
}
