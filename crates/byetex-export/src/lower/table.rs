//! Tables and grids.

use typst::diag::SourceResult;
use typst::foundations::{Packed, Smart, StyleChain};
use typst::introspection::SplitLocator;
use typst::layout::resolve::{CellGrid, Entry};
use typst::layout::{Dir, FixAlignment, FixedAlignment, GridElem, Sizing};
use typst::model::{TableCell, TableElem};

use super::Ctx;
use crate::ir::{self, Block};

pub fn table(
    ctx: &mut Ctx,
    elem: &Packed<TableElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<ir::Table> {
    let grid = elem.grid.as_ref().unwrap().clone();
    cells(ctx, &grid, styles, locator)
}

fn cells(
    ctx: &mut Ctx,
    grid: &CellGrid,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<ir::Table> {
    // Gutter tracks sit between content tracks, so every other one is real.
    let step = if grid.has_gutter { 2 } else { 1 };
    let col_count = grid.cols.len().div_ceil(step);
    let row_count = grid.rows.len().div_ceil(step);

    let fractions: f64 = grid
        .cols
        .iter()
        .map(|s| {
            if let Sizing::Fr(fr) = s {
                fr.get()
            } else {
                0.0
            }
        })
        .sum();
    let columns = (0..col_count)
        .map(|x| ir::Column {
            align: None,
            width: match grid.cols[x * step] {
                Sizing::Fr(fr) if fractions > 0.0 => Some(fr.get() / fractions),
                Sizing::Rel(rel) if rel.rel.get() > 0.0 => Some(rel.rel.get()),
                Sizing::Rel(rel) => {
                    use typst::foundations::Resolve;
                    Some(rel.abs.resolve(styles).to_pt() / crate::engine::TEXT_WIDTH_PT)
                }
                _ => None,
            },
        })
        .collect();

    let mut table = ir::Table {
        columns,
        ..Default::default()
    };
    for y in 0..row_count {
        let mut row = ir::Row::default();
        for x in 0..col_count {
            let index = y * col_count + x;
            let Some(Entry::Cell(cell)) = grid.entries.get(index) else {
                continue;
            };
            let align =
                cell.body
                    .to_packed::<TableCell>()
                    .and_then(|c| match c.align.get(styles) {
                        Smart::Custom(a) => a.x().map(|x| match x.fix(Dir::LTR) {
                            FixedAlignment::Start => ir::Align::Left,
                            FixedAlignment::Center => ir::Align::Center,
                            FixedAlignment::End => ir::Align::Right,
                        }),
                        Smart::Auto => None,
                    });
            let body = match cell.body.to_packed::<TableCell>() {
                Some(c) => ctx.blocks(&c.body, locator, styles)?,
                None => ctx.blocks(&cell.body, locator, styles)?,
            };
            row.cells.push(ir::Cell {
                x,
                colspan: cell.colspan.get(),
                rowspan: cell.rowspan.get(),
                align,
                fill: None,
                body,
            });
        }
        table.rows.push(row);
    }
    table.header_rows = grid
        .headers
        .iter()
        .map(|h| h.range.end.div_ceil(step))
        .max()
        .unwrap_or(0);
    table.rules = vec![ir::RowRule::Full { heavy: false }; row_count + 1];
    table.vrules = vec![false; col_count + 1];
    for (x, column) in table.columns.iter_mut().enumerate() {
        column.align = table
            .rows
            .iter()
            .rev()
            .flat_map(|r| &r.cells)
            .find(|c| c.x == x && c.colspan == 1)
            .and_then(|c| c.align);
    }
    Ok(table)
}

/// A grid is layout, not data: read its cells in order.
pub fn grid(
    ctx: &mut Ctx,
    elem: &Packed<GridElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Vec<Block>,
) -> SourceResult<()> {
    let grid = elem.grid.as_ref().unwrap().clone();
    for entry in &grid.entries {
        if let Entry::Cell(cell) = entry {
            let body = match cell.body.to_packed::<typst::layout::GridCell>() {
                Some(c) => c.body.clone(),
                None => cell.body.clone(),
            };
            ctx.watch.mark(out, super::front::CELL);
            out.extend(ctx.blocks(&body, locator, styles)?);
        }
    }
    ctx.watch.mark(out, super::front::CELLS_END);
    Ok(())
}
