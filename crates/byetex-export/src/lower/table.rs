//! Tables and grids.

use typst::diag::SourceResult;
use typst::foundations::{
    Content, Fold, Packed, Resolve, SequenceElem, Smart, StyleChain, StyledElem, Styles,
    Transformation,
};
use typst::introspection::SplitLocator;
use typst::layout::resolve::{Cell, CellGrid, Entry, LinePosition};
use typst::layout::{
    AlignElem, Alignment, BoxElem, Dir, FixAlignment, FixedAlignment, GridCell, GridElem, HElem,
    PadElem, Sizing, Spacing, VAlignment,
};
use typst::model::{TableCell, TableElem};
use typst::text::{SpaceElem, TextElem};
use typst::visualize::{Color, Paint};

use super::{algorithm, figure, Ctx};
use crate::ir::{self, Block, Inline, Inlines};
use crate::write::has_graphic;

pub fn table(
    ctx: &mut Ctx,
    elem: &Packed<TableElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Option<ir::Table>> {
    ctx.seen.text += 1;
    let Some(grid) = elem.grid.clone() else {
        return Ok(None);
    };
    // What is drawn in a cell says nothing about what surrounds the table.
    let seen = ctx.seen;
    let outer = std::mem::replace(&mut ctx.in_cell, true);
    let table = cells(ctx, &grid, styles, locator);
    ctx.in_cell = outer;
    let table = table?;
    ctx.seen = seen;
    Ok(Some(table))
}

/// Shares of the text width; `None` for columns that fit their content.
fn widths(ctx: &Ctx, grid: &CellGrid, styles: StyleChain) -> Vec<Option<f64>> {
    let step = step(grid);
    let full = super::graphic::column_width(styles) * ctx.share;
    let fractions: f64 = grid
        .cols
        .iter()
        .map(|s| match s {
            Sizing::Fr(fr) => fr.get(),
            _ => 0.0,
        })
        .sum();
    let fixed: f64 = grid
        .cols
        .iter()
        .map(|s| match s {
            Sizing::Rel(rel) => rel.rel.get() + rel.abs.resolve(styles).to_pt() / full,
            _ => 0.0,
        })
        .sum();
    grid.cols
        .iter()
        .step_by(step)
        .map(|size| match size {
            Sizing::Fr(fr) if fractions > 0.0 => {
                Some(fr.get() / fractions * (1.0 - fixed).clamp(0.1, 1.0))
            }
            Sizing::Rel(rel) => {
                let share = rel.rel.get() + rel.abs.resolve(styles).to_pt() / full;
                (share > 0.0).then_some(share.min(1.0))
            }
            _ => None,
        })
        .collect()
}

// Gutter tracks sit between content tracks, so every other one is real.
pub fn step(grid: &CellGrid) -> usize {
    if grid.has_gutter {
        2
    } else {
        1
    }
}

pub fn cell_body(cell: &Cell) -> Content {
    if let Some(c) = cell.body.to_packed::<TableCell>() {
        c.body.clone()
    } else if let Some(c) = cell.body.to_packed::<GridCell>() {
        c.body.clone()
    } else {
        cell.body.clone()
    }
}

/// Where the content of a cell puts itself: `align(right)[7]`, also in a box
/// that has a width of its own.
fn own_align(body: &Content, styles: StyleChain, boxed: bool) -> Option<Alignment> {
    if let Some(elem) = body.to_packed::<AlignElem>() {
        return Some(elem.alignment.get(styles));
    }
    if let Some(elem) = body.to_packed::<BoxElem>() {
        let wide = !matches!(elem.width.get(styles), Sizing::Auto);
        let inner = elem.body.get_ref(styles).as_ref();
        return inner
            .filter(|_| wide && !boxed)
            .and_then(|b| own_align(b, styles, true));
    }
    if let Some(styled) = body.to_packed::<StyledElem>() {
        return own_align(&styled.child, styles, boxed);
    }
    let all = body.to_packed::<SequenceElem>()?;
    let mut parts = all.children.iter().filter(|c| !c.is::<SpaceElem>());
    match (parts.next(), parts.next()) {
        (Some(only), None) => own_align(only, styles, boxed),
        _ => None,
    }
}

/// Whether the author has rules for this cell, and what they set.
fn rules_of(cell: &Content, styles: StyleChain) -> (bool, Styles) {
    let (mut found, mut set) = (false, Styles::new());
    for recipe in styles.recipes() {
        let hit = recipe.selector();
        if hit.is_some_and(|s| s.matches(cell, Some(styles))) {
            found = true;
            if let Transformation::Style(style) = recipe.transform() {
                set.apply(style.clone());
            }
        }
    }
    (found, set)
}

fn cells(
    ctx: &mut Ctx,
    grid: &CellGrid,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<ir::Table> {
    let step = step(grid);
    let col_count = grid.cols.len().div_ceil(step);
    let row_count = grid.rows.len().div_ceil(step);
    let columns = widths(ctx, grid, styles)
        .into_iter()
        .map(|width| ir::Column { align: None, width })
        .collect();

    let mut table = ir::Table {
        columns,
        ..Default::default()
    };
    // Pictures in cells count their width from the cell.
    let share = ctx.share;
    for y in 0..row_count {
        let mut row = ir::Row::default();
        for x in 0..col_count {
            let Some(Entry::Cell(cell)) = grid.entries.get(y * col_count + x) else {
                continue;
            };
            // A cell much wider or narrower than the others says so by its columns.
            let even = 1.0 / col_count.max(1) as f64;
            let columns = table.columns.iter().skip(x).take(cell.colspan.get());
            let known: Option<f64> = columns.map(|c| c.width).sum();
            let known = known.filter(|part| !ctx.in_cell && (part / even - 1.0).abs() > 0.1);
            ctx.share = share * known.unwrap_or(even).min(1.0);
            let own_place = own_align(&cell_body(cell), styles, false);
            let own = own_place
                .and_then(|a| a.x())
                .map(|x| match x.fix(Dir::LTR) {
                    FixedAlignment::Start => ir::Align::Left,
                    FixedAlignment::Center => ir::Align::Center,
                    FixedAlignment::End => ir::Align::Right,
                });
            // `show table.cell.where(x: 1): strong`
            let (ruled, set) = rules_of(&cell.body, styles);
            let table_styles = styles;
            let styles = styles.chain(&set);
            let place = cell
                .body
                .to_packed::<TableCell>()
                .map(|c| c.align.get(styles))
                .or_else(|| {
                    let c = cell.body.to_packed::<GridCell>()?;
                    Some(c.align.get(styles))
                });
            let level = own_place
                .and_then(|a| a.y())
                .or_else(|| match place {
                    Some(Smart::Custom(a)) => a.y(),
                    _ => None,
                })
                .or_else(|| styles.get(AlignElem::alignment).y());
            let at_top = matches!(level, None | Some(VAlignment::Top));
            let align = place
                .and_then(|align| match align {
                    Smart::Custom(a) => a.x().map(|x| match x.fix(Dir::LTR) {
                        FixedAlignment::Start => ir::Align::Left,
                        FixedAlignment::Center => ir::Align::Center,
                        FixedAlignment::End => ir::Align::Right,
                    }),
                    Smart::Auto => None,
                })
                // Figures centre what does not say where it goes.
                .or_else(
                    || match styles.get(AlignElem::alignment).x()?.fix(Dir::LTR) {
                        FixedAlignment::Start => None,
                        FixedAlignment::Center => Some(ir::Align::Center),
                        FixedAlignment::End => Some(ir::Align::Right),
                    },
                );
            let align = own.or(align);
            let mut body = match ruled {
                true => ctx.blocks(&cell.body, locator, table_styles)?,
                false => ctx.blocks(&cell_body(cell), locator, styles)?,
            };
            let words = body.iter_mut().find_map(|b| match b {
                // Not one of our own marks.
                Block::Par(p) if !matches!(p.as_slice(), [Inline::Anchor(_)]) => Some(p),
                _ => None,
            });
            let row_name = cell
                .body
                .to_packed::<TableCell>()
                .filter(|_| !ctx.pseudocode);
            if let (Some(cell), Some(text)) = (row_name, words) {
                // Rows that belong to the one above are often set in.
                let halves = (indent(&cell.body, styles) * 2.0).round().min(8.0) as usize;
                if halves > 0 && !matches!(align, Some(ir::Align::Center | ir::Align::Right)) {
                    let mut gap = "\u{2003}".repeat(halves / 2);
                    gap.push_str(["", "\u{2002}"][halves % 2]);
                    if let Some(Inline::Text(t)) = text.first_mut() {
                        let own = |c: char| c.is_whitespace() || c == super::front::text::GAP;
                        *t = t.trim_start_matches(own).to_string();
                    }
                    text.insert(0, Inline::Text(gap));
                }
            }
            let body = match ctx.pseudocode {
                true => numbered_line(body),
                false => lines_of_lists(numbered_line(body)),
            };
            row.cells.push(ir::Cell {
                x,
                colspan: cell.colspan.get(),
                rowspan: cell.rowspan.get(),
                align,
                at_top,
                fill: cell.fill.as_ref().and_then(color),
                body,
            });
        }
        table.rows.push(row);
    }
    ctx.share = share;

    table.header_rows = grid
        .headers
        .iter()
        .filter(|h| h.range.start == 0 || h.level.get() > 1)
        .map(|h| h.range.end.div_ceil(step))
        .max()
        .unwrap_or(0);
    table.rules = (0..=row_count)
        .map(|y| row_rule(grid, y, col_count, row_count))
        .collect();
    table.vrules = (0..=col_count)
        .map(|x| column_rule(grid, x, col_count, row_count))
        .collect();
    table.dashed = dashes(grid, col_count, row_count);
    without_spacers(&mut table);
    let row_count = table.rows.len();
    for (x, column) in table.columns.iter_mut().enumerate() {
        column.align = common_align(&table.rows[table.header_rows.min(row_count)..], x)
            .or_else(|| common_align(&table.rows, x));
    }
    Ok(table)
}

/// Takes out the empty rows that only keep a line away from the text, as
/// `table.cell(colspan: 3, inset: 2pt)[]` does. LaTeX's rules have that space.
fn without_spacers(table: &mut ir::Table) {
    let columns = table.columns.len();
    for y in (0..table.rows.len()).rev() {
        let spacer = match table.rows[y].cells.as_slice() {
            [c] => {
                columns > 1
                    && (c.colspan, c.rowspan) == (columns, 1)
                    && c.fill.is_none()
                    && c.body
                        .iter()
                        .all(|b| matches!(b, Block::Par(p) if p.is_empty()))
            }
            _ => false,
        };
        let ruled = |y: usize| !matches!(table.rules.get(y), None | Some(ir::RowRule::None));
        if !spacer || table.rows.len() == 1 || !(ruled(y) || ruled(y + 1)) {
            continue;
        }
        table.rows.remove(y);
        table.header_rows -= usize::from(y < table.header_rows);
        let weight = |rule: &ir::RowRule| match rule {
            ir::RowRule::None => 0,
            ir::RowRule::Partial(_) => 1,
            ir::RowRule::Full { heavy } => 2 + usize::from(*heavy),
        };
        let weaker = usize::from(weight(&table.rules[y + 1]) < weight(&table.rules[y]));
        table.rules.remove(y + weaker);
        if y + 1 < table.dashed.0.len() {
            table.dashed.0.remove(y + weaker);
        }
    }
}

/// The cells of a grid, and whether a line goes across before each row and
/// after the last.
pub fn rows_and_lines(grid: &CellGrid) -> (Vec<Vec<Content>>, Vec<bool>) {
    let step = step(grid);
    let columns = grid.cols.len().div_ceil(step);
    let count = grid.rows.len().div_ceil(step);
    let cell = |y: usize, x: usize| match grid.entries.get(y * columns + x) {
        Some(Entry::Cell(cell)) => Some(cell_body(cell)),
        _ => None,
    };
    let rows = (0..count).map(|y| (0..columns).filter_map(|x| cell(y, x)).collect());
    let line = |y| row_rule(grid, y, columns, count) != ir::RowRule::None;
    (rows.collect(), (0..=count).map(line).collect())
}

/// How far, in ems, a cell's text starts from the edge.
fn indent(body: &Content, styles: StyleChain) -> f64 {
    let size = styles.resolve(TextElem::size).to_pt().max(1.0);
    if let Some(gap) = body.to_packed::<HElem>() {
        match gap.amount {
            Spacing::Rel(rel) => rel.abs.resolve(styles).to_pt() / size,
            Spacing::Fr(_) => 0.0,
        }
    } else if let Some(pad) = body.to_packed::<PadElem>() {
        pad.left.get(styles).abs.resolve(styles).to_pt() / size
    } else if let Some(styled) = body.to_packed::<StyledElem>() {
        indent(&styled.child, styles)
    } else if let Some(all) = body.to_packed::<SequenceElem>() {
        let mut total = 0.0;
        for child in &all.children {
            if child.is::<SpaceElem>() {
                continue;
            }
            let more = indent(child, styles);
            total += more;
            if !child.is::<HElem>() {
                break;
            }
        }
        total
    } else {
        0.0
    }
}

/// The alignment most cells of a column have.
fn common_align(rows: &[ir::Row], x: usize) -> Option<ir::Align> {
    let count = |align| {
        rows.iter()
            .flat_map(|r| &r.cells)
            .filter(|c| c.x == x && c.colspan == 1 && c.align.unwrap_or(ir::Align::Left) == align)
            .count()
    };
    [ir::Align::Left, ir::Align::Center, ir::Align::Right]
        .into_iter()
        .map(|align| (count(align), align))
        .filter(|(n, _)| *n > 0)
        // The first of equals: left before centre before right.
        .rev()
        .max_by_key(|(n, _)| *n)
        .map(|(_, align)| align)
}

/// A paint as one colour; white and transparent are none.
fn color(paint: &Paint) -> Option<ir::Color> {
    let color = match paint {
        Paint::Solid(color) => color.to_rgb(),
        Paint::Gradient(gradient) => {
            let middle = gradient.sample(typst::visualize::RatioOrAngle::Ratio(
                typst::layout::Ratio::new(0.5),
            ));
            middle.to_rgb()
        }
        Paint::Tiling(_) => return None,
    };
    let byte = |v: f32| ((v * color.alpha + 1.0 - color.alpha) * 255.0).round() as u8;
    let color = ir::Color {
        r: byte(color.red),
        g: byte(color.green),
        b: byte(color.blue),
    };
    let white = ir::Color {
        r: 255,
        g: 255,
        b: 255,
    };
    (color != white).then_some(color)
}

/// The cell that covers `(x, y)`, and where it starts.
fn owner(grid: &CellGrid, x: usize, y: usize, columns: usize) -> Option<(usize, &Cell)> {
    let index = y * columns + x;
    match grid.entries.get(index)? {
        Entry::Cell(cell) => Some((index, cell)),
        Entry::Merged { parent } => Some((*parent, grid.entries.get(*parent)?.as_cell()?)),
    }
}

type Stroke = typst::visualize::Stroke<typst::layout::Abs>;

/// Thickness of a line that can be seen.
fn visible(stroke: &Stroke) -> Option<f64> {
    let paint = stroke.paint.clone().unwrap_or(Color::BLACK.into());
    if let Paint::Solid(color) = &paint {
        let rgb = color.to_rgb();
        if rgb.alpha < 0.02 || (rgb.red, rgb.green, rgb.blue) == (1.0, 1.0, 1.0) {
            return None;
        }
    }
    let width = stroke
        .thickness
        .unwrap_or(typst::layout::Abs::pt(1.0))
        .to_pt();
    (width > 0.0).then_some(width)
}

/// The lines above each row and before each column that are dashed or dotted
/// along most of their length.
fn dashes(grid: &CellGrid, columns: usize, rows: usize) -> (Vec<bool>, Vec<bool>) {
    let broken = |s: &Stroke| match &s.dash {
        Smart::Custom(Some(dash)) => visible(s).is_some() && !dash.array.is_empty(),
        _ => false,
    };
    let cell = |x: Option<usize>, y: Option<usize>| {
        let (x, y) = (x.filter(|x| *x < columns)?, y.filter(|y| *y < rows)?);
        owner(grid, x, y, columns)
    };
    let most = |all: Vec<bool>| {
        let hits = all.iter().filter(|b| **b).count();
        hits > 0 && hits * 2 > all.len()
    };
    let across = (0..=rows).map(|y| {
        let part = |x: usize| {
            let above = cell(Some(x), y.checked_sub(1));
            let above = above.map(|(_, c)| (&c.stroke.bottom, c.stroke_overridden.bottom));
            let below = cell(Some(x), Some(y));
            let below = below.map(|(_, c)| (&c.stroke.top, c.stroke_overridden.top));
            let lines = |y: Option<usize>, position| {
                let lines = y.and_then(|y| grid.hlines.get(y)).into_iter().flatten();
                lines.filter(move |l| l.position == position)
            };
            let drawn = lines(y.checked_sub(1), LinePosition::After)
                .chain(lines(Some(y), LinePosition::Before))
                .rfind(|l| l.start <= x && l.end.is_none_or(|end| x < end.get()));
            match drawn {
                Some(line) => line.stroke.as_deref().is_some_and(broken),
                None => stroke_of(above, below).is_some_and(|s| broken(&s)),
            }
        };
        most((0..columns).map(part).collect())
    });
    let down = (0..=columns).map(|x| {
        let part = |y: usize| {
            let left = cell(x.checked_sub(1), Some(y));
            let left = left.map(|(_, c)| (&c.stroke.right, c.stroke_overridden.right));
            let right = cell(Some(x), Some(y));
            let right = right.map(|(_, c)| (&c.stroke.left, c.stroke_overridden.left));
            let mut lines = grid.vlines.get(x).into_iter().flatten();
            let drawn = lines.rfind(|l| l.start <= y && l.end.is_none_or(|end| y < end.get()));
            match drawn {
                Some(line) => line.stroke.as_deref().is_some_and(broken),
                None => stroke_of(left, right).is_some_and(|s| broken(&s)),
            }
        };
        most((0..rows).map(part).collect())
    });
    (across.collect(), down.collect())
}

/// One side of a cell, and whether the cell asks for it itself.
type Side<'a> = (&'a Option<std::sync::Arc<Stroke>>, bool);

/// Thickness of the line between two cells. The later cell wins, also with a
/// line of no width, unless only the earlier one asks for its own.
fn border(first: Option<Side>, second: Option<Side>) -> Option<f64> {
    visible(&stroke_of(first, second)?)
}

fn stroke_of(first: Option<Side>, second: Option<Side>) -> Option<Stroke> {
    let own = |side: Option<Side>| side.is_some_and(|(_, own)| own);
    let (wins, loses) = if own(first) && !own(second) {
        (first, second)
    } else {
        (second, first)
    };
    let stroke = |side: Option<Side>| side.and_then(|(stroke, _)| stroke.as_deref().cloned());
    match (stroke(wins), stroke(loses)) {
        (Some(wins), Some(loses)) => Some(wins.fold(loses)),
        (Some(one), None) | (None, Some(one)) => Some(one),
        (None, None) => None,
    }
}

/// The line above row `y`, put together from drawn lines and cell borders the
/// way Typst does it: a drawn line wins over the borders.
pub fn row_rule(grid: &CellGrid, y: usize, columns: usize, rows: usize) -> ir::RowRule {
    // Per column: which line it belongs to, and how thick it is.
    let mut parts: Vec<Option<(usize, f64)>> = vec![None; columns];
    let above_below = |x: usize| {
        let above = y.checked_sub(1).and_then(|y| owner(grid, x, y, columns));
        let below = (y < rows).then(|| owner(grid, x, y, columns)).flatten();
        (above, below)
    };
    for (x, part) in parts.iter_mut().enumerate() {
        let (above, below) = above_below(x);
        if let (Some((a, _)), Some((b, _))) = (above, below) {
            if a == b {
                continue; // inside a merged cell
            }
        }
        let above = above.map(|(_, c)| (&c.stroke.bottom, c.stroke_overridden.bottom));
        let below = below.map(|(_, c)| (&c.stroke.top, c.stroke_overridden.top));
        *part = border(above, below).map(|w| (0, w));
        // With gutter, lines below a row are stored with that row.
        let lines = |y: Option<usize>, position| {
            y.and_then(|y| grid.hlines.get(y))
                .into_iter()
                .flatten()
                .filter(move |l| l.position == position)
        };
        let near = lines(y.checked_sub(1), LinePosition::After)
            .chain(lines(Some(y), LinePosition::Before));
        for (i, line) in near.enumerate() {
            if line.start <= x && line.end.is_none_or(|end| x < end.get()) {
                *part = line.stroke.as_deref().and_then(visible).map(|w| (i + 1, w));
            }
        }
    }
    let covered = parts.iter().flatten().count();
    if covered == 0 {
        return ir::RowRule::None;
    }
    // A border for the last row misses the cells that began further up.
    let merged = |x: usize| {
        let above = owner(grid, x, rows.saturating_sub(1), columns);
        above.is_some_and(|(_, c)| c.rowspan.get() > 1)
    };
    if y == rows && (0..columns).all(|x| parts[x].is_some() || merged(x)) {
        let width = parts.iter().flatten().map(|(_, w)| *w).fold(0.0, f64::max);
        return ir::RowRule::Full {
            heavy: width > 0.75,
        };
    }
    if covered == columns {
        let width = parts.iter().flatten().map(|(_, w)| *w).fold(0.0, f64::max);
        let groups: std::collections::BTreeSet<_> =
            parts.iter().flatten().map(|(i, _)| i).collect();
        if groups.len() == 1 {
            return ir::RowRule::Full {
                heavy: width > 0.75,
            };
        }
    }
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut last = None;
    for (x, part) in parts.iter().enumerate() {
        let id = part.map(|(id, _)| id);
        match (id, ranges.last_mut()) {
            (Some(_), Some(range)) if id == last && range.1 == x => range.1 = x + 1,
            (Some(_), _) => ranges.push((x, x + 1)),
            _ => {}
        }
        last = id;
    }
    if ranges.as_slice() == [(0, columns)] {
        return ir::RowRule::Full { heavy: false };
    }
    ir::RowRule::Partial(ranges)
}

/// Whether a line runs before column `x` along most of the table.
pub fn column_rule(grid: &CellGrid, x: usize, columns: usize, rows: usize) -> bool {
    let mut open = 0;
    let mut lined = 0;
    for y in 0..rows {
        let left = x.checked_sub(1).and_then(|x| owner(grid, x, y, columns));
        let right = (x < columns).then(|| owner(grid, x, y, columns)).flatten();
        if let (Some((a, _)), Some((b, _))) = (left, right) {
            if a == b {
                continue;
            }
        }
        open += 1;
        let left = left.map(|(_, c)| (&c.stroke.right, c.stroke_overridden.right));
        let right = right.map(|(_, c)| (&c.stroke.left, c.stroke_overridden.left));
        let mut line = border(left, right).is_some();
        for drawn in grid.vlines.get(x).into_iter().flatten() {
            if drawn.start <= y && drawn.end.is_none_or(|end| y < end.get()) {
                line = drawn
                    .stroke
                    .as_deref()
                    .is_some_and(|s| visible(s).is_some());
            }
        }
        lined += usize::from(line);
    }
    lined > 0 && lined * 2 > open
}

/// Coloured squares with a sign in some: a board, not data.
fn is_board(grid: &CellGrid, table: &ir::Table, styles: StyleChain) -> bool {
    let size = |s: &Sizing| match s {
        Sizing::Rel(rel) if rel.rel.is_zero() => Some(rel.abs.resolve(styles).to_pt()),
        _ => None,
    };
    let step = step(grid);
    let sides = grid.cols.iter().chain(&grid.rows);
    let sizes: Option<Vec<f64>> = match step {
        1 => sides.map(size).collect(),
        _ => None,
    };
    let Some(sizes) = sizes.filter(|s| s.len() > 5) else {
        return false;
    };
    let square = sizes.iter().all(|s| (s / sizes[0] - 1.0).abs() < 0.2);
    let fills = grid.entries.iter().filter_map(|e| match e {
        Entry::Cell(cell) => Some(&cell.fill),
        _ => None,
    });
    let filled = fills.clone().filter(|f| f.is_some()).count();
    let mixed = filled > 1 && fills.clone().any(|f| Some(f) != fills.clone().next());
    let mut signs = table.rows.iter().flat_map(|r| &r.cells).map(|c| {
        let mut text = String::new();
        super::front::text::visit(&mut c.body.clone(), &mut |line| {
            text.push_str(super::front::text::plain(line).trim());
        });
        text
    });
    square
        && mixed
        && signs.all(|t| t.chars().count() < 2 && !t.starts_with(|c: char| c.is_ascii_digit()))
}

/// Lowers a grid. Most are layout, not data, and are read in order; but a grid
/// also holds side-by-side pictures, numbered examples and small tables.
pub fn grid(
    ctx: &mut Ctx,
    elem: &Packed<GridElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Vec<Block>,
) -> SourceResult<()> {
    let Some(grid) = elem.grid.clone() else {
        return Ok(());
    };
    let seen = ctx.seen;
    let mut table = cells(ctx, &grid, styles, locator)?;
    if ctx.figures == 0 && !ctx.watch.before_headings() {
        for cell in table.rows.iter_mut().flat_map(|r| &mut r.cells) {
            super::blank::sign_here(&mut cell.body);
        }
    }
    if is_board(&grid, &table, styles) {
        ctx.seen.frames += 2;
        ctx.seen.places += 1;
        let cells = table.rows.into_iter().flat_map(|r| r.cells);
        out.extend(cells.flat_map(|c| c.body));
        return Ok(());
    }
    if ctx.figures > 0 || !ctx.watch.before_headings() {
        fold_lines(&mut table);
    }
    if ctx.pseudocode {
        out.extend(title_of_steps(&mut table));
        pseudocode_rows(table, out);
        return Ok(());
    }
    if let Some(eq) = super::math::typed::rows_of(&table).filter(|_| ctx.figures == 0) {
        out.push(Block::Equation(eq));
        return Ok(());
    }
    if let Some(rules) = inference_rules(&table) {
        ctx.seen = seen;
        ctx.seen.text += 1;
        let centred = Block::Par(rules);
        out.push(Block::Align(ir::Align::Center, vec![centred]));
        return Ok(());
    }
    if let Some(list) = numbered_rows(&table) {
        out.push(Block::List(list));
        return Ok(());
    }
    let drawn = ctx.seen.shapes + ctx.seen.places + ctx.seen.images + ctx.seen.frames
        > seen.shapes + seen.places + seen.images + seen.frames;
    // On the title page, unlined rows of short entries are the authors.
    let lined = table.rules.iter().any(|r| *r != ir::RowRule::None);
    // A table cannot go on in the next column.
    if table.rows.len() > 30 && ctx.figures == 0 {
        if let Some(pairs) = pairs_of(&table) {
            ctx.seen.text += 1;
            out.push(Block::Pairs(pairs));
            return Ok(());
        }
    }
    if !drawn
        && is_data(&table, ctx.figures > 0)
        && (lined || ctx.figures > 0 || !ctx.watch.before_headings())
    {
        ctx.seen.text += 1;
        out.push(Block::Table(table));
        return Ok(());
    }
    let mut bodies = table.rows.iter().flat_map(|r| &r.cells);
    let pictures = !ctx.watch.before_headings() && bodies.all(|c| has_graphic(&c.body));
    let pairs = match ctx.in_cell && !pictures {
        true => pairs_of(&table),
        false => None,
    };
    if let Some(pairs) = pairs {
        out.push(Block::Pairs(pairs));
        return Ok(());
    }
    if (ctx.figures > 0 || pictures) && table.columns.len() * table.rows.len() > 1 {
        out.push(Block::Grid(side_by_side(table)));
        return Ok(());
    }
    if let Some(blocks) = marked_rows(&table).filter(|_| !ctx.watch.before_headings()) {
        out.extend(blocks);
        return Ok(());
    }
    let full = super::graphic::available(ctx, styles);
    if let Some(blocks) = wrapped(&table, full) {
        out.extend(blocks);
        return Ok(());
    }
    // The people of a title page stand in grids, too.
    let title = ctx.watch.before_headings() && !are_symbols(&table);
    if let Some(pairs) = pairs_of(&table).filter(|_| !title && !ctx.words_only) {
        ctx.seen.text += 1;
        out.push(match table.columns.len() > 2 && is_small(&table) {
            true => Block::Table(table),
            false => Block::Pairs(pairs),
        });
        return Ok(());
    }
    if let Some(lines) = lines_of(&table).filter(|_| !ctx.watch.before_headings()) {
        out.extend(lines);
        return Ok(());
    }
    // A row of names over a row of addresses is read column by column.
    let columns = super::front::page::columns_of_people(&table).filter(|_| title);
    if let Some(columns) = columns {
        for lines in columns {
            ctx.mark(out, super::front::CELL);
            out.extend(lines.into_iter().map(Block::Par));
        }
        ctx.mark(out, super::front::CELLS_END);
        return Ok(());
    }
    let widths = widths_of(&table);
    for mut cell in table.rows.into_iter().flat_map(|r| r.cells) {
        // Figures that stood side by side come one by one, in their size.
        let share: f64 = widths.iter().skip(cell.x).take(cell.colspan).sum();
        super::graphic::fix_size(&mut cell.body, share * full);
        ctx.mark(out, super::front::CELL);
        out.extend(cell.body);
    }
    ctx.mark(out, super::front::CELLS_END);
    Ok(())
}

/// Rows of a few words each, with text at most at their end: what stands side
/// by side is one line for the reader.
fn lines_of(table: &ir::Table) -> Option<Vec<Block>> {
    let mut lines = Vec::new();
    let mut beside = false;
    for row in &table.rows {
        let cells = row.cells.iter().map(|c| c.body.as_slice());
        let cells: Vec<_> = cells.filter(|c| !c.is_empty()).collect();
        if !cells.is_empty() {
            beside |= cells.len() > 1;
            lines.push(Block::Par(line_of(&cells)?));
        }
    }
    beside.then_some(lines)
}

/// The words of `cells` in one line, if they fit on one.
pub fn line_of(cells: &[&[Block]]) -> Option<Inlines> {
    let ([Block::Par(text)], before) = cells.split_last()? else {
        return None;
    };
    let mut line = Vec::new();
    for cell in before {
        let label = label_in(cell)?;
        // Columns of text go one after the other.
        if ends_sentence(label) && figure::words_inline(label) > 2 {
            return None;
        }
        line.extend(label.iter().cloned());
        line.push(Inline::Text("\u{2003}".into()));
    }
    let whole = |i: &Inline| matches!(i, Inline::Break | Inline::Graphic(_));
    line.extend(text.iter().cloned());
    (!text.iter().any(whole)).then_some(line)
}

/// A row with nothing but a line in it is a rule between its neighbours.
fn fold_lines(table: &mut ir::Table) {
    let columns = table.columns.len();
    if columns < 2 {
        return;
    }
    let mut y = 0;
    while table.rows.len() > 2 && y < table.rows.len() {
        let cells = &table.rows[y].cells;
        let mut lines = Vec::new();
        for cell in cells {
            match cell.body.as_slice() {
                [Block::Rule] => lines.push((cell.x, cell.x + cell.colspan.max(1))),
                [] => {}
                _ => lines.clear(),
            }
        }
        let filled = cells.iter().filter(|c| !c.body.is_empty()).count();
        let spanned = table.rows[..y].iter().enumerate().any(|(i, row)| {
            let reaches = |c: &ir::Cell| i + c.rowspan > y;
            row.cells.iter().any(reaches)
        });
        if lines.is_empty() || lines.len() != filled || spanned {
            y += 1;
            continue;
        }
        let covered: usize = lines.iter().map(|(from, to)| to - from).sum();
        table.rows.remove(y);
        table.rules.remove(y);
        if table.rules[y] == ir::RowRule::None {
            table.rules[y] = if covered >= columns {
                ir::RowRule::Full { heavy: false }
            } else {
                ir::RowRule::Partial(lines)
            };
        }
        table.header_rows -= usize::from(y < table.header_rows);
    }
}

/// Marks text that goes on in the paragraph after it.
const GOES_ON: &str = "byetex-goes-on";

/// A figure with text around it: the words beside it break off in the middle
/// of a sentence, and the rest follows the grid. The figure goes first.
fn wrapped(table: &ir::Table, full: f64) -> Option<Vec<Block>> {
    let mut cells = table.rows.iter().flat_map(|r| &r.cells);
    let (a, b) = (cells.next()?, cells.next()?);
    if cells.any(|c| !c.body.is_empty()) {
        return None;
    }
    let is_figure = |c: &ir::Cell| {
        !c.body.is_empty()
            && c.body.iter().all(|b| match b {
                Block::Figure(_) => true,
                Block::Align(_, inner) => matches!(inner.as_slice(), [Block::Figure(_)]),
                _ => false,
            })
    };
    let (figure, text) = match (is_figure(a), is_figure(b)) {
        (true, false) => (a, b),
        (false, true) => (b, a),
        _ => return None,
    };
    let mut text = text.body.clone();
    match text.last_mut()? {
        Block::Par(p) if !ends_sentence(p) => p.push(Inline::Anchor(GOES_ON.into())),
        _ => return None,
    }
    let mut blocks = figure.body.clone();
    let share = widths_of(table).get(figure.x).copied().unwrap_or(1.0);
    super::graphic::fix_size(&mut blocks, share * full);
    blocks.extend(text);
    Some(blocks)
}

fn ends_sentence(body: &[Inline]) -> bool {
    let text = super::front::text::plain(body);
    let text = text.trim_end().trim_end_matches(['"', '”', '’', '»', ')']);
    text.ends_with(['.', '!', '?', ':', '…', '。'])
}

/// Joins text that a grid cut in two.
pub fn rejoin(blocks: &mut Vec<Block>) {
    let mark = |i: &Inline| matches!(i, Inline::Anchor(name) if name == GOES_ON);
    let mut at = 0;
    while at < blocks.len() {
        if let Block::Par(p) = &mut blocks[at] {
            if p.last().is_some_and(mark) {
                p.pop();
                let mut text = std::mem::take(p);
                if let Some(Block::Par(rest)) = blocks.get_mut(at + 1) {
                    text.push(Inline::Text(" ".into()));
                    text.append(rest);
                    blocks.remove(at + 1);
                }
                blocks[at] = Block::Par(super::inline::tidy(text));
            }
        }
        at += 1;
    }
}

/// The parts of the line that the columns take.
fn widths_of(table: &ir::Table) -> Vec<f64> {
    let given: f64 = table.columns.iter().filter_map(|c| c.width).sum();
    let open = table.columns.iter().filter(|c| c.width.is_none()).count();
    let rest = ((1.0 - given) / open.max(1) as f64).max(0.05);
    let mut widths: Vec<f64> = table
        .columns
        .iter()
        .map(|c| c.width.unwrap_or(rest))
        .collect();
    // Fixed columns that leave room keep their size; too wide ones shrink.
    let sum: f64 = widths.iter().sum();
    if sum > 1.0 {
        widths.iter_mut().for_each(|w| *w /= sum);
    }
    widths
}

pub fn side_by_side(table: ir::Table) -> ir::Grid {
    let widths = widths_of(&table);
    let cells = table
        .rows
        .into_iter()
        .enumerate()
        .flat_map(|(y, row)| {
            row.cells.into_iter().map(move |cell| ir::GridCell {
                x: cell.x,
                y,
                colspan: cell.colspan,
                body: cell.body,
            })
        })
        .collect();
    ir::Grid { widths, cells }
}

/// `[1. Donation]` in a cell is a list with one item for Typst: only a number
/// and a word for the reader.
fn numbered_line(mut body: Vec<Block>) -> Vec<Block> {
    match body.as_mut_slice() {
        [Block::Align(align, inner)] => {
            let inner = numbered_line(std::mem::take(inner));
            return vec![Block::Align(*align, inner)];
        }
        [Block::List(list)] if list.ordered => {
            if let [item] = list.items.as_mut_slice() {
                if let (Some(mark), None, [Block::Par(text)]) =
                    (&item.mark, &item.label, item.body.as_mut_slice())
                {
                    let mut line = vec![Inline::Text(format!("{mark} "))];
                    line.append(text);
                    return vec![Block::Par(super::inline::tidy(line))];
                }
            }
        }
        _ => {}
    }
    body
}

/// A table that only lines things up: no lines between its columns or rows.
pub fn is_plain(table: &ir::Table) -> bool {
    let inner = table.rules.len().saturating_sub(1).max(1);
    table.columns.len() <= 3
        && !table.vrules.iter().any(|v| *v)
        && table.rules[1.min(inner)..inner]
            .iter()
            .all(|r| *r == ir::RowRule::None)
}

/// Pictures side by side, with a few words to each: a table for its author
/// only.
pub fn is_gallery(table: &ir::Table) -> bool {
    let plain = table.rules.iter().all(|r| *r == ir::RowRule::None)
        && !table.vrules.iter().any(|v| *v)
        && table.header_rows == 0;
    let is_picture = |cell: &&ir::Cell| {
        let mut body = cell.body.as_slice();
        while let [Block::Align(_, inner)] = body {
            body = inner;
        }
        // Signs and logos belong into the text of a cell.
        let large = |g: &ir::Graphic| !matches!(g.width, Some(ir::Size::Points(pt)) if pt < 50.0);
        body.iter().any(|b| match b {
            Block::Graphic(g) => large(g),
            Block::Par(p) => p
                .iter()
                .any(|i| matches!(i, Inline::Graphic(g) if large(g))),
            _ => false,
        })
    };
    let filled = |cell: &&ir::Cell| !cell.body.is_empty();
    let mut rows = table.rows.iter().map(|r| {
        let cells = r.cells.iter().filter(filled);
        (cells.clone().count(), cells.filter(is_picture).count())
    });
    // Every row has only pictures, or only what stands below them.
    let whole = rows
        .clone()
        .all(|(all, pictures)| pictures == 0 || pictures == all);
    let count: usize = rows.clone().map(|(_, pictures)| pictures).sum();
    let words = rows
        .clone()
        .filter(|(all, pictures)| *pictures == 0 && *all > 0);
    let pictures = rows.clone().filter(|(_, pictures)| *pictures > 0);
    plain
        && whole
        && count > 1
        && words.count() <= pictures.count()
        && rows.next().is_some_and(|(_, pictures)| pictures > 0)
}

/// Takes the title off that stands across the columns above numbered steps.
pub fn title_of_steps(table: &mut ir::Table) -> Vec<Block> {
    let columns = table.columns.len();
    let across = |row: &ir::Row| match row.cells.as_slice() {
        [title] => title.colspan == columns,
        [title, rest @ ..] => title.colspan == 1 && rest.iter().all(|c| c.body.is_empty()),
        _ => false,
    };
    let steps = |row: &ir::Row| {
        row.cells.first().is_some_and(|c| match c.body.as_slice() {
            [Block::Par(line)] => algorithm::line_number(line).is_some(),
            [Block::Align(_, inner)] => matches!(inner.as_slice(),
                [Block::Par(line)] if algorithm::line_number(line).is_some()),
            _ => false,
        })
    };
    let [first, rest @ ..] = table.rows.as_slice() else {
        return Vec::new();
    };
    if columns < 2 || rest.len() < 2 || !across(first) || !rest.iter().all(steps) {
        return Vec::new();
    }
    table.rules.remove(0);
    table.header_rows = table.header_rows.saturating_sub(1);
    let title = table.rows.remove(0).cells.into_iter().next();
    title.map(|c| c.body).unwrap_or_default()
}

/// Lines with their numbers in a column of their own.
pub fn pseudocode_rows(table: ir::Table, out: &mut Vec<Block>) {
    fn bare(mut body: &[Block]) -> &[Block] {
        let blank = |b: &Block| match b {
            Block::Par(p) => p.iter().all(|i| match i {
                Inline::Text(t) => {
                    let gap = |c: char| c.is_whitespace() || c == algorithm::INDENT;
                    t.chars().all(gap)
                }
                _ => false,
            }),
            _ => false,
        };
        // A gap beside the number.
        while let [rest @ .., gap] = body {
            if rest.is_empty() || !blank(gap) {
                break;
            }
            body = rest;
        }
        while let [Block::Align(_, inner)] = body {
            body = inner;
        }
        body
    }
    let last = table.columns.len().saturating_sub(1);
    let alone = table.rows.len() == 1;
    // Numbers in any look, if they count.
    let counts = |x: usize| {
        let cells = table.rows.iter().flat_map(|r| &r.cells);
        let cells = cells.filter(|c| c.x == x && !c.body.is_empty());
        let numbers: Option<Vec<u64>> = cells
            .map(|c| match bare(&c.body) {
                [Block::Par(line)] => algorithm::line_number(line),
                _ => None,
            })
            .collect();
        // Each line may be a grid of its own.
        let alone = alone && x == 0 && last > 0;
        numbers.is_some_and(|n| {
            n.len() > usize::from(!alone) && n.windows(2).all(|w| w[1] == w[0] + 1)
        })
    };
    // An empty column with a width sets the line in. In ems of usual text.
    let set_in = |x: usize| -> f64 {
        let before = table.columns.iter().take(x).skip(1);
        before.filter_map(|c| c.width).sum::<f64>() * 45.0
    };
    let set_in: Vec<f64> = (0..=last).map(set_in).collect();
    let counting = [0, last].into_iter().find(|x| counts(*x));
    let is_number = |cell: &ir::Cell| match counting {
        Some(x) => cell.x == x,
        None => {
            cell.x == 0
                && is_mark(bare(&cell.body)).is_some_and(|m| m.chars().any(|c| c.is_ascii_digit()))
        }
    };
    // Where each line starts, if columns stand for indents.
    let starts: Vec<Vec<usize>> = (table.rows.iter())
        .map(|row| {
            let cells = row.cells.iter();
            cells
                .filter(|c| !c.body.is_empty() && !is_number(c))
                .map(|c| c.x)
                .collect()
        })
        .collect();
    let stepped = starts.iter().all(|s| s.len() <= 1);
    let left = starts.iter().flatten().min().copied().unwrap_or(0);
    let heads = table.header_rows;
    for (y, (row, start)) in table.rows.into_iter().zip(starts).enumerate() {
        let gap = if y < heads { ' ' } else { algorithm::FILL };
        let mut line: Vec<Inline> = Vec::new();
        let mut more = Vec::new();
        let mut marked = false;
        for (i, cell) in row.cells.into_iter().enumerate() {
            let number = !cell.body.is_empty() && is_number(&cell);
            let mut body = cell.body;
            while let [Block::Align(_, inner)] = &mut body[..] {
                body = std::mem::take(inner);
            }
            if i == 0 && body.is_empty() {
                continue;
            }
            if number {
                let known = match bare(&body) {
                    [Block::Par(text)] => algorithm::line_number(text).filter(|_| {
                        // `L3` is line 3, but `S3` has the name S3.
                        let text = super::front::text::plain(text);
                        !text.starts_with(|c: char| c.is_alphabetic() && !"Ll".contains(c))
                    }),
                    _ => None,
                };
                if let Some(n) = known {
                    line.insert(0, algorithm::number(n));
                    continue;
                }
                if let [Block::Par(text)] = bare(&body) {
                    let mut mark = text.clone();
                    mark.push(Inline::Text(" ".into()));
                    line.splice(0..0, mark);
                    marked = line.len() == text.len() + 1;
                    continue;
                }
            }
            if stepped && start.first() == Some(&cell.x) {
                let columns = (cell.x - left) as f64 * 1.5;
                algorithm::shift(&mut body, if alone { set_in[cell.x] } else { columns });
            }
            if let Some(Block::Par(first)) = body.first_mut() {
                let marked = std::mem::take(&mut marked);
                if !marked && line.iter().any(|i| !algorithm::is_number(i)) {
                    line.push(Inline::Text(gap.to_string()));
                }
                line.append(first);
                body.remove(0);
            }
            more.extend(body);
        }
        if !line.is_empty() {
            out.push(Block::Par(line));
        }
        out.extend(more);
    }
}

/// `(1)`, `2.`, `iv)`: a cell that only counts.
fn is_mark(body: &[Block]) -> Option<String> {
    let [Block::Par(p)] = body else {
        return None;
    };
    let mut text = String::new();
    for inline in p {
        match inline {
            Inline::Text(t) => text.push_str(t),
            Inline::Strong(b) => match b.as_slice() {
                [Inline::Text(t)] => text.push_str(t),
                _ => return None,
            },
            _ => return None,
        }
    }
    let text = text.trim().to_string();
    let core = text.trim_matches(['(', ')', '[', ']', '.', ':']);
    let fits = !core.is_empty()
        && core.len() <= 4
        && (core.chars().all(|c| c.is_ascii_digit())
            || core.len() < text.len()
                && (core.len() == 1 && core.chars().all(|c| c.is_ascii_alphabetic())
                    || core.chars().all(|c| "ivx".contains(c))));
    // `(P2)`, `(C*)`: the premises and the conclusion of an argument.
    let part = |c: &str| {
        let rest = c.trim_start_matches(|c: char| c.is_ascii_uppercase());
        let digits = rest.trim_end_matches(['*', '′', '\'']);
        (1..=2).contains(&(c.len() - rest.len())) && digits.chars().all(|c| c.is_ascii_digit())
    };
    let named = text.starts_with('(') && text.ends_with(')') && core.chars().count() <= 4;
    (fits || named && !core.is_empty() && part(core)).then_some(text)
}

/// Short items of a list in a cell as lines of text: the space that a list
/// has around it makes a row three lines high.
fn lines_of_lists(body: Vec<Block>) -> Vec<Block> {
    let short = |list: &ir::List| {
        list.items.iter().all(|i| {
            let one = match i.body.as_slice() {
                [Block::Par(p)] => p,
                _ => return false,
            };
            let plain = !one
                .iter()
                .any(|i| matches!(i, Inline::Break | Inline::Graphic(_)));
            plain
                && i.label.is_none()
                && super::figure::words_inline(one) <= 8
                && crate::write::text_width(one) <= 18.0
        }) && (!list.ordered || list.look.is_none() && list.items.iter().all(|i| i.mark.is_some()))
    };
    let lists = body.iter().filter(|b| matches!(b, Block::List(_))).count();
    let fits = |b: &Block| match b {
        Block::List(list) => short(list),
        Block::Par(_) => true,
        _ => false,
    };
    if lists == 0 || !body.iter().all(fits) {
        return body;
    }
    let mut out = Inlines::new();
    for block in body {
        let lines: Vec<Inlines> = match block {
            Block::Par(line) => vec![line],
            Block::List(list) => list
                .items
                .into_iter()
                .map(|item| {
                    let mark = item.mark.filter(|_| list.ordered);
                    let mark = mark.unwrap_or_else(|| "•".into());
                    let mut line = vec![Inline::Text(mark), Inline::NoBreakSpace];
                    line.extend(item.body.into_iter().flat_map(|b| match b {
                        Block::Par(p) => p,
                        _ => Vec::new(),
                    }));
                    line
                })
                .collect(),
            _ => Vec::new(),
        };
        for line in lines {
            if !out.is_empty() {
                out.push(Inline::Break);
            }
            out.extend(line);
        }
    }
    vec![Block::Par(out)]
}

/// Whether lines are drawn between its cells.
pub fn has_lines(table: &ir::Table) -> bool {
    table.rules.iter().any(|r| *r != ir::RowRule::None) || table.vrules.contains(&true)
}

/// A figure of inference rules: every cell has one. They stand side by side
/// as far as the column has room.
pub fn inference_rules(table: &ir::Table) -> Option<Inlines> {
    use super::math::rules;
    let lined = has_lines(table);
    let mut out = Inlines::new();
    for row in &table.rows {
        let mut line = Inlines::new();
        for cell in row.cells.iter().filter(|c| !c.body.is_empty()) {
            let cell = rules::lines_of(&cell.body)?;
            // The rule by itself: a name may stand above it or beside it.
            let one = rules::gather(&cell, false);
            // Between lines names and rules are columns of a table.
            if lined && one.is_none() {
                return None;
            }
            if !line.is_empty() {
                line.push(Inline::Text(" ".into()));
            }
            line.extend(one.unwrap_or(cell).into_iter().map(|i| match i {
                Inline::Break => Inline::Text(" ".into()),
                other => other,
            }));
        }
        if line.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(Inline::Break);
        }
        out.extend(rules::gather(&line, false)?);
    }
    let count = out.iter().filter(|i| matches!(i, Inline::Math(_))).count();
    (count > 1).then_some(out)
}

/// Rows of "(1) | text" are a numbered list set by hand.
fn numbered_rows(table: &ir::Table) -> Option<ir::List> {
    if table.columns.len() != 2 || table.vrules.iter().any(|v| *v) {
        return None;
    }
    let mut items = Vec::new();
    for row in &table.rows {
        let [mark, body] = row.cells.as_slice() else {
            return None;
        };
        let text = is_mark(&mark.body)?;
        // A column of plain numbers is data.
        if text.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        items.push(ir::ListItem {
            number: None,
            mark: Some(text),
            label: None,
            body: body.body.clone(),
        });
    }
    (!items.is_empty()).then_some(ir::List {
        ordered: true,
        pattern: None,
        start: 1,
        look: None,
        tight: false,
        items,
    })
}

/// Sentences with a name of their own beside them, like `(P1)` or `Q2.`
fn marked_rows(table: &ir::Table) -> Option<Vec<Block>> {
    if !(2..4).contains(&table.columns.len()) {
        return None;
    }
    let mut out = Vec::new();
    for row in &table.rows {
        let cells: Vec<&[Block]> = row.cells.iter().map(|c| c.body.as_slice()).collect();
        out.extend(marked(&cells)?);
    }
    (!out.is_empty()).then_some(out)
}

/// A sentence, its name before or behind it, and perhaps a word at the margin,
/// as one paragraph.
pub fn marked(cells: &[&[Block]]) -> Option<Vec<Block>> {
    // The name often stands at the right of its column.
    fn line(body: &[Block]) -> Option<&Vec<Inline>> {
        match body {
            [Block::Par(p)] => Some(p),
            [Block::Align(_, inner)] => line(inner),
            _ => None,
        }
    }
    let is_name = |body: &[Block]| {
        let text = line(body).map(|p| super::front::text::plain(p));
        let text = text.as_deref().unwrap_or_default().trim();
        let closed = text.starts_with('(') && text.ends_with(')') || text.ends_with(['.', ':']);
        closed && text.chars().count() <= 12
    };
    let bare = |p: &[Inline]| {
        let mut p = p.to_vec();
        let gap = |i: &Inline| match i {
            Inline::Text(t) => t.trim().is_empty(),
            Inline::NoBreakSpace => true,
            _ => false,
        };
        while p.last().is_some_and(gap) {
            p.pop();
        }
        p
    };
    let (mark, body, end) = match cells {
        [mark, body] => (*mark, *body, None),
        [mark, body, end] => (*mark, *body, Some(line(end)?)),
        _ => return None,
    };
    let wide = Inline::Text("\u{2003}".into());
    if end.is_none() && is_name(body) && !is_name(mark) {
        let [Block::Par(text)] = mark else {
            return None;
        };
        if figure::words_inline(text) < 4 {
            return None;
        }
        let mut text = bare(text);
        text.push(wide);
        text.extend(line(body)?.iter().cloned());
        return Some(vec![Block::Par(text)]);
    }
    let [Block::Par(first), rest @ ..] = body else {
        return None;
    };
    let long_end = end.is_some_and(|e| figure::words_inline(e) > 3);
    if !is_name(mark) || long_end || figure::words_inline(first) < 4 {
        return None;
    }
    let mut text = bare(line(mark)?);
    text.push(Inline::Text(" ".into()));
    text.extend(first.iter().cloned());
    let mut out = vec![Block::Par(text)];
    out.extend(rest.iter().cloned());
    if let (Some(end), Some(Block::Par(last))) = (end, out.last_mut()) {
        last.push(wide);
        last.extend(end.iter().cloned());
    }
    Some(out)
}

/// The words of a cell that may stand beside a text as its label.
fn label_of(cell: &ir::Cell) -> Option<&[Inline]> {
    label_in(&cell.body)
}

fn label_in(body: &[Block]) -> Option<&[Inline]> {
    match body {
        [] => Some(&[]),
        [Block::Par(p)] => {
            let short = figure::words_inline(p) <= 6
                && super::front::text::plain(p).chars().count() <= 40
                && !p
                    .iter()
                    .any(|i| matches!(i, Inline::Break | Inline::Graphic(_)));
            short.then_some(p)
        }
        _ => None,
    }
}

/// Labels with text beside them: a list of symbols, of abbreviations or of
/// dates, an interview. Two such lists side by side follow each other; a third
/// column of short entries, such as units, ends the text.
fn pairs_of(table: &ir::Table) -> Option<Pairs> {
    let columns = table.columns.len();
    let step = if columns == 3 { 3 } else { 2 };
    let whole = columns >= 2 && columns.is_multiple_of(step) && table.rows.len() >= 2;
    let is_thing = |b: &Block| {
        matches!(
            b,
            Block::Figure(_) | Block::Graphic(_) | Block::Grid(_) | Block::Heading { .. }
        )
    };
    let mut cells = table.rows.iter().flat_map(|r| &r.cells);
    if !whole || table.vrules.iter().any(|v| *v) || cells.any(|c| c.body.iter().any(is_thing)) {
        return None;
    }
    let signs = columns == 3 && is_sign_column(table);
    let mut lists: Vec<Pairs> = vec![Vec::new(); columns / step];
    let (mut full, mut label_words, mut text_words) = (0, 0, 0);
    for row in &table.rows {
        for (at, list) in lists.iter_mut().enumerate() {
            let cell = |x: usize| row.cells.iter().find(|c| c.x == at * step + x);
            let Some(first) = cell(0) else { continue };
            let label = label_of(first)?.to_vec();
            let mut body = cell(1).map(|c| c.body.clone()).unwrap_or_default();
            if let (Some(text), true) = (cell(2), signs) {
                let mut sign = label_of(cell(1)?)?.to_vec();
                sign.push(Inline::Text(" ".into()));
                body = text.body.clone();
                match body.first_mut() {
                    Some(Block::Par(p)) => drop(p.splice(0..0, sign)),
                    _ => body.insert(0, Block::Par(sign)),
                }
            } else if let Some(unit) = cell(2).filter(|c| step == 3 && !c.body.is_empty()) {
                let unit = label_of(unit)?;
                match body.last_mut() {
                    Some(Block::Par(p)) => {
                        p.push(Inline::Text("\u{2003}".into()));
                        p.extend(unit.iter().cloned());
                    }
                    _ => body.push(Block::Par(unit.to_vec())),
                }
            }
            if label.is_empty() && body.is_empty() {
                continue;
            }
            let words = figure::words(&body);
            label_words += figure::words_inline(&label);
            text_words += words;
            full += usize::from(!label.is_empty() && words > 0);
            list.push((label, body));
        }
    }
    let pairs = if columns > 3 && runs_across(&lists) {
        across(&lists).cloned().collect()
    } else {
        lists.concat()
    };
    (full >= 2 && full * 2 >= pairs.len() && text_words > label_words).then_some(pairs)
}

/// Whether the middle column says no more than `=` or `:`.
fn is_sign_column(table: &ir::Table) -> bool {
    let mut signs = table.rows.iter().map(|r| {
        let cell = r.cells.iter().find(|c| c.x == 1)?;
        let sign = match label_of(cell)? {
            [Inline::Math(tex)] => tex.clone(),
            sign => super::front::text::plain(sign),
        };
        let sign = sign.trim().to_string();
        let known = [
            "=",
            ":",
            "–",
            "—",
            "-",
            "→",
            "\\to",
            "\\rightarrow",
            "\\equiv",
            "≡",
        ];
        known.contains(&sign.as_str()).then_some(sign)
    });
    let first = signs.next().flatten();
    first.is_some() && signs.all(|s| s == first)
}

type Pairs = Vec<(Inlines, Vec<Block>)>;

fn across(lists: &[Pairs]) -> impl Iterator<Item = &(Inlines, Vec<Block>)> {
    let longest = lists.iter().map(Vec::len).max().unwrap_or(0);
    (0..longest).flat_map(|y| lists.iter().filter_map(move |l| l.get(y)))
}

/// Whether the labels are in the order of the alphabet along the rows and not
/// down the columns.
fn runs_across(lists: &[Pairs]) -> bool {
    let name = |p: &(Inlines, Vec<Block>)| super::front::text::plain(&p.0).to_lowercase();
    let rises = |names: Vec<String>| names.windows(2).filter(|w| w[0] <= w[1]).count();
    let down = rises(lists.iter().flatten().map(name).collect());
    rises(across(lists).map(name).collect()) > down
}

/// Whether each label is a sign of a formula or an abbreviation.
fn are_symbols(table: &ir::Table) -> bool {
    let step = if table.columns.len() == 3 { 3 } else { 2 };
    let (mut signs, mut all) = (0, 0);
    let labels = table.rows.iter().flat_map(|r| &r.cells);
    for label in labels.filter(|c| c.x % step == 0).filter_map(label_of) {
        if label.is_empty() {
            continue;
        }
        all += 1;
        // `^1` and `^a` lead to an affiliation.
        let sign = |i: &Inline| {
            matches!(i, Inline::Math(tex) if !tex.trim_start_matches(['{', '}']).starts_with('^')
                && !["dagger", "ast", "star"].iter().any(|w| tex.contains(w))
                && tex.contains(char::is_alphabetic))
        };
        let text = super::front::text::plain(label);
        let capitals = text.chars().filter(|c| c.is_uppercase()).count();
        // `OBJECTIVE` heads a part of the abstract.
        let brief = text.trim().chars().count() <= 6;
        let short = brief && !text.contains(char::is_whitespace) && capitals >= 2;
        signs += usize::from(label.iter().any(sign) || short);
    }
    signs >= 4 && signs * 3 >= all * 2
}

/// Whether a table of these cells fits on part of a page.
fn is_small(table: &ir::Table) -> bool {
    let cells = table.rows.iter().flat_map(|r| &r.cells);
    let mut texts = cells.map(|c| c.body.as_slice());
    table.rows.len() <= 20
        && texts.all(|b| match b {
            [] => true,
            [Block::Par(p)] => figure::words_inline(p) <= 25,
            _ => false,
        })
}

/// Whether a grid holds data: it has lines, or rows of short entries.
fn is_data(table: &ir::Table, figure: bool) -> bool {
    if table.columns.len() < 2 || table.rows.len() < 2 {
        return false;
    }
    let lined = table.rules.iter().any(|r| *r != ir::RowRule::None);
    let mut filled = 0;
    let short = table
        .rows
        .iter()
        .flat_map(|r| &r.cells)
        .all(|cell| match cell.body.as_slice() {
            [] => true,
            [Block::Par(p)] => {
                filled += 1;
                figure::words_inline(p) <= if lined { 30 } else { 6 }
                    && !p.iter().any(|i| {
                        matches!(
                            i,
                            Inline::Break | Inline::Link { .. } | Inline::Footnote { .. }
                        )
                    })
            }
            _ => false,
        });
    // In a figure, empty cells say who does nothing.
    short
        && (filled * 2 > table.columns.len() * table.rows.len()
            || figure && filled >= table.rows.len().max(3))
}
