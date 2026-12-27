//! Tables.

use super::Writer;
use crate::ir::{Align, Block, RowRule, Table};

impl Writer<'_> {
    pub(super) fn table(&mut self, table: &Table) -> String {
        self.need("booktabs");
        self.in_table = true;
        let spec: String = table
            .columns
            .iter()
            .map(|c| match c.align {
                Some(Align::Center) => 'c',
                Some(Align::Right) => 'r',
                _ => 'l',
            })
            .collect();
        let mut out = format!("\\begin{{tabular}}{{{spec}}}\n\\toprule\n");
        for (y, row) in table.rows.iter().enumerate() {
            if y > 0 && y == table.header_rows {
                out.push_str("\\midrule\n");
            } else if let Some(RowRule::Partial(ranges)) = table.rules.get(y) {
                for (a, b) in ranges {
                    out.push_str(&format!("\\cmidrule{{{}-{}}}", a + 1, b));
                }
                out.push('\n');
            }
            let mut cells = Vec::new();
            for cell in &row.cells {
                let body = match cell.body.as_slice() {
                    [Block::Par(inlines)] => self.inlines(inlines),
                    other => self.blocks(other).trim().replace("\n\n", " "),
                };
                cells.push(if cell.colspan > 1 {
                    format!("\\multicolumn{{{}}}{{c}}{{{body}}}", cell.colspan)
                } else {
                    body
                });
            }
            out.push_str(&cells.join(" & "));
            out.push_str(" \\\\\n");
        }
        out.push_str("\\bottomrule\n\\end{tabular}\n");
        self.in_table = false;
        out
    }
}
