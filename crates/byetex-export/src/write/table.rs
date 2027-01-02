//! Tables: the author's lines and alignment, fitted to the class's columns.

use super::{measure, Writer};
use crate::ir::{Align, Block, Cell, Inline, Inlines, RowRule, Table};

/// How a table is made to fit.
#[derive(Debug, Clone, Default)]
pub(super) struct Fit {
    /// Needs both columns of a two-column page.
    pub wide: bool,
    size: Option<&'static str>,
    /// Less space between columns.
    tight: bool,
    /// Nearly as wide as the line, with formulas, whose width is a guess.
    doubtful: bool,
    /// Scaled down, because nothing else is enough.
    scaled: bool,
    /// Per column: its share of the line when its text has to wrap.
    wraps: Vec<Option<f64>>,
    /// Per column: the width in ems at which its heading is broken.
    heads: Vec<f64>,
    /// Longer than a page.
    pub long: bool,
    /// How many pages it takes.
    pages: f64,
    /// Per column: its width in points.
    widths: Vec<f64>,
    /// In points, with the lines close together.
    height: f64,
    /// The size of its letters.
    points: f64,
    /// Set without the wide lines of a manuscript.
    single: bool,
}

/// A dashed line between columns: `arydshln` changes every table of the paper.
const DASHBAR: &str =
    "\\makeatletter\n\\newcommand{\\dashbar}{\\raisebox{-\\dp\\@arstrutbox}[0pt][0pt]{%\n  \
    \\vbox to\\dimexpr\\ht\\@arstrutbox+\\dp\\@arstrutbox\\relax{\\cleaders\n  \
    \\vbox to 3pt{\\vss\\hrule width\\arrayrulewidth height 1.8pt\\vss}\\vfill}}}\n\\makeatother";

/// The same between rows.
const DASHRULE: &str = "\\newcommand{\\dashrule}[1]{\\multispan{#1}\\cleaders\n  \
    \\hbox to 4pt{\\hss\\vrule width 2.4pt height\\arrayrulewidth\\hss}\\hfill\\cr}";

/// Commands from the text size down.
const SIZES: [Option<&str>; 4] = [
    None,
    Some("small"),
    Some("footnotesize"),
    Some("scriptsize"),
];

impl Writer<'_> {
    /// A citation as `(Knuth et al., 1984)` is much wider than `[1]`.
    fn as_cited(&self, table: &Table) -> Option<Table> {
        let names = matches!(
            self.journal.citations,
            crate::journals::Citations::Natbib { author_year: true }
        );
        if !names || self.paper.bib.is_empty() {
            return None;
        }
        let mut table = table.clone();
        for cell in table.rows.iter_mut().flat_map(|r| &mut r.cells) {
            crate::lower::front::text::visit(&mut cell.body, &mut |body| {
                for inline in body {
                    if let Inline::Cite(cite) = inline {
                        let works: Vec<_> = cite.items.iter().map(|i| self.short(&i.key)).collect();
                        *inline = Inline::Text(format!("({})", works.join("; ")));
                    }
                }
            });
        }
        Some(table)
    }

    /// `Knuth et al., 1984` for the work with this key, as far as we can tell.
    fn short(&self, key: &str) -> String {
        let entry = self.paper.bib.iter().find_map(|file| {
            let (_, rest) = file.text.split_once(&format!("{{{key},"))?;
            rest.split("\n}").next()
        });
        let field = |name: &str| {
            let (_, rest) = entry?.split_once(&format!("{name} = {{"))?;
            Some(rest.lines().next()?.trim_end_matches([',', '}']))
        };
        let people = field("author").or(field("editor")).unwrap_or("Someone");
        let people: Vec<&str> = people.split(" and ").collect();
        let family = |name: &str| match name.split_once(',') {
            Some((family, _)) => family.to_string(),
            None => name.split(' ').next_back().unwrap_or(name).to_string(),
        };
        let names = match people.as_slice() {
            [one] => family(one),
            [one, two] => format!("{} and {}", family(one), family(two)),
            _ => format!("{} et al.", family(people[0])),
        };
        format!("{names}, 2000")
    }

    pub(super) fn fit(&self, table: &Table, may_widen: bool, widened: bool) -> Fit {
        let cited = self.as_cited(table);
        let table = cited.as_ref().unwrap_or(table);
        let n = table.columns.len();
        // Width of each column on one line, in ems, and whether its cells are
        // paragraphs.
        let mut natural = vec![0.0f64; n];
        let mut blocks = vec![false; n];
        // The same with headings broken into lines.
        let mut broken = vec![0.0f64; n];
        let heads = table.header_rows.max(1);
        for (y, row) in table.rows.iter().enumerate() {
            for cell in &row.cells {
                let (width, paragraphs) = measure::cell(&cell.body);
                if cell.colspan == 1 && cell.x < n {
                    natural[cell.x] = natural[cell.x].max(width);
                    blocks[cell.x] |= paragraphs;
                    let least = if y < heads { least(&cell.body) } else { width };
                    broken[cell.x] = broken[cell.x].max(least);
                }
            }
        }
        // A merged cell can be wider than what it spans.
        for cell in table.rows.iter().flat_map(|r| &r.cells) {
            if cell.colspan > 1 && cell.x + cell.colspan <= n {
                let span = cell.x..cell.x + cell.colspan;
                let (width, _) = measure::cell(&cell.body);
                let have: f64 = natural[span.clone()].iter().sum();
                if width > have && !is_prose(&cell.body) {
                    let more = (width - have) / cell.colspan as f64;
                    natural[span.clone()].iter_mut().for_each(|w| *w += more);
                    broken[span].iter_mut().for_each(|w| *w += more);
                }
            }
        }
        let long: Vec<bool> = (0..n).map(|x| blocks[x] || natural[x] > 20.0).collect();
        let any_long = long.iter().any(|l| *l);

        let share = self.panel.unwrap_or(1.0);
        let mut places = Vec::new();
        if !widened {
            // Items of a list are set in.
            let indent = if may_widen { 0 } else { self.in_list.min(4) };
            places.push((self.line_width() * share - 25.0 * indent as f64, false));
        }
        if widened || may_widen && self.journal.columns > 1 {
            places.push((self.text_width() * share, true));
        }
        let sizes = self.page().sizes;
        let mut fit = Fit {
            wide: widened,
            ..Default::default()
        };
        for (i, &(room, wide)) in places.iter().enumerate() {
            let last = i + 1 == places.len();
            // Breaking the headings is better than a table across the page.
            for natural in [&natural, &broken] {
                let is_broken = std::ptr::eq(natural, &broken);
                for (step, (&pt, &size)) in sizes.iter().zip(&SIZES).enumerate() {
                    let tiny = step == 3 || pt < 7.9;
                    // Small print is for tables that have nowhere else to go.
                    if tiny && (!last || !is_broken) {
                        continue;
                    }
                    let gap = if step >= 2 { 8.0 } else { 12.0 };
                    let gaps = n as f64 * gap;
                    let stiff: f64 = (0..n).filter(|&x| !long[x]).map(|x| natural[x] * pt).sum();
                    let soft: f64 = (0..n).filter(|&x| long[x]).map(|x| natural[x] * pt).sum();
                    fit.wide = wide;
                    fit.size = size;
                    fit.tight = step >= 2;
                    fit.heads = match is_broken {
                        true => broken.clone(),
                        false => Vec::new(),
                    };
                    if stiff + soft + gaps <= room && !blocks.iter().any(|b| *b) {
                        return self.lengthen(fit, table, pt, natural, room);
                    }
                    if any_long {
                        let count = long.iter().filter(|l| **l).count() as f64;
                        let left = room - stiff - gaps;
                        // Room for a few words per line, and not too many lines.
                        let fine = left >= count * 9.0 * pt && (left >= soft / 6.0 || last);
                        if fine {
                            fit.wraps = share_out(natural, &long, left / room, soft / pt);
                            return self.lengthen(fit, table, pt, natural, room);
                        }
                    }
                }
            }
        }
        // Still too wide: let every column with words in it wrap, or scale.
        let room = places.last().map_or(self.line_width(), |p| p.0);
        if any_long {
            let total: f64 = natural.iter().map(|w| w.max(2.0).sqrt()).sum();
            let gaps = n as f64 * 8.0 / room;
            fit.wraps = natural
                .iter()
                .map(|w| Some(w.max(2.0).sqrt() / total * (1.0 - gaps).max(0.3)))
                .collect();
        } else {
            fit.scaled = true;
        }
        self.lengthen(fit, table, 8.0, &natural, room)
    }

    /// Gives a column that wraps the room for its widest formula, which cannot
    /// wrap, from the columns of words beside it.
    fn hold(&self, wraps: &mut [Option<f64>], table: &Table, pt: f64, natural: &[f64], room: f64) {
        let mut needs = vec![0.0f64; wraps.len()];
        for cell in table.rows.iter().flat_map(|r| &r.cells) {
            if cell.colspan == 1 && cell.x < needs.len() {
                let stiff = super::math::stiffest(&cell.body);
                needs[cell.x] = needs[cell.x].max((stiff + 0.5) * pt / room);
            }
        }
        let short = |wraps: &[Option<f64>], x: usize| wraps[x].map_or(0.0, |w| needs[x] - w);
        let lack: f64 = (0..wraps.len()).map(|x| short(wraps, x).max(0.0)).sum();
        // Words need some room, too: at least a third of the line they have.
        let spare = |wraps: &[Option<f64>], x: usize| match wraps[x] {
            Some(w) => {
                let words = (natural[x] * pt / room).min(w * 0.4).max(needs[x]);
                (w - words).max(0.0)
            }
            None => 0.0,
        };
        let have: f64 = (0..wraps.len()).map(|x| spare(wraps, x)).sum();
        if lack <= 0.0 || have <= 0.0 {
            return;
        }
        let (take, give) = ((lack / have).min(1.0), (have / lack).min(1.0));
        let old = wraps.to_vec();
        for (x, wrap) in wraps.iter_mut().enumerate() {
            let change = short(&old, x).max(0.0) * give - spare(&old, x) * take;
            *wrap = wrap.map(|w| w + change);
        }
    }

    fn lengthen(&self, mut fit: Fit, table: &Table, pt: f64, natural: &[f64], room: f64) -> Fit {
        fit.points = pt;
        self.hold(&mut fit.wraps, table, pt, natural, room);
        fit.widths = natural.iter().map(|w| w * pt).collect();
        for (width, wrap) in fit.widths.iter_mut().zip(&fit.wraps) {
            *width = wrap.map_or(*width, |share| share * room);
        }
        let lines = |cell: &crate::ir::Cell| match fit.wraps.get(cell.x) {
            Some(Some(_)) if cell.colspan == 1 && cell.rowspan == 1 => {
                measure::lines(&cell.body, fit.widths[cell.x] / pt)
            }
            // A note under the table that has the whole width.
            _ if cell.colspan > 1 => measure::lines(&cell.body, room / pt),
            _ => 1.0,
        };
        let rows = table.rows.iter();
        let rows = rows.map(|r| r.cells.iter().map(lines).fold(1.0, f64::max));
        let lines: f64 = rows.sum();
        fit.height = lines * pt * 1.2 + 8.0;
        let wraps = fit.wraps.iter().any(Option::is_some);
        let gaps = fit.widths.len() as f64 * if fit.tight { 8.0 } else { 12.0 };
        let whole: f64 = fit.widths.iter().sum::<f64>() + gaps;
        let formulas = table
            .rows
            .iter()
            .flat_map(|r| &r.cells)
            .any(has_long_formula);
        fit.doubtful = !wraps && formulas && whole > room * 0.8;
        fit.pages = lines * pt * 1.25 / 560.0;
        fit.long = fit.pages > 1.0;
        fit
    }

    /// Takes in the lines of the table when it is too tall for its page with
    /// what stands `beside` it in the float.
    pub(super) fn settle(&self, fit: &mut Fit, beside: f64) {
        if self.in_box || self.in_table {
            return;
        }
        let (all, page) = (fit.height + beside, self.text_height());
        let spread = self.spread();
        fit.single = spread > 1.0 && all * spread > page;
        fit.long |= all > page;
    }

    /// The pieces of a table that is so long that it cannot be read when it is
    /// scaled down to one page. For two-column pages, where `longtable` does
    /// not work.
    pub(super) fn pieces(&self, table: &Table, fit: &Fit) -> Option<Vec<Table>> {
        if self.journal.columns == 1 || self.in_box || fit.pages < 1.4 {
            return None;
        }
        let head = table.header_rows.min(table.rows.len());
        let size = (table.rows.len() as f64 / fit.pages.ceil()).ceil() as usize;
        let mut pieces = Vec::new();
        let mut from = head;
        while from < table.rows.len() {
            let mut to = (from + size.max(1)).min(table.rows.len());
            // Merged cells stay whole.
            while to < table.rows.len()
                && (from..to).any(|y| table.rows[y].cells.iter().any(|c| y + c.rowspan > to))
            {
                to += 1;
            }
            let rule = |y: usize| table.rules.get(y).cloned().unwrap_or_default();
            let mut piece = table.clone();
            piece.rows = [&table.rows[..head], &table.rows[from..to]].concat();
            piece.rules = (0..=head).map(rule).collect();
            if head == 0 {
                piece.rules[0] = rule(from);
            }
            piece.rules.extend((from + 1..=to).map(rule));
            let dash = |y: usize| table.dashed.0.get(y).copied().unwrap_or(false);
            piece.dashed.0 = (0..=head).chain(from + 1..=to).map(dash).collect();
            pieces.push(piece);
            from = to;
        }
        (pieces.len() > 1).then_some(pieces)
    }

    /// A table outside any figure.
    pub(super) fn loose_table(&mut self, table: &Table, out: &mut String) {
        let mut fit = self.fit(table, false, false);
        self.settle(&mut fit, 0.0);
        if fit.long && self.journal.columns == 1 && !self.in_box {
            let long = self.long_table(table, &fit, String::new());
            out.push_str(&long);
        } else {
            let table = self.table(table, &fit);
            if self.in_list > 0 {
                out.push_str(&format!("{table}\n"));
                return;
            }
            out.push_str(&format!("\\begin{{center}}\n{table}\\end{{center}}\n\n"));
        }
        let notes = self.release_notes();
        out.push_str(&notes);
    }

    pub(super) fn table(&mut self, table: &Table, fit: &Fit) -> String {
        let (spec, body) = self.rows(table, fit);
        let mut out = String::new();
        // nature doubles the space between lines, so half as many fit.
        let nature = self.journal.class == "nature";
        if nature && self.in_float && (fit.single || table.rows.len() > 18) {
            out.push_str("\\spacing{1}\n");
        } else if fit.single {
            out.push_str("\\linespread{1}\\selectfont\n");
        }
        if let Some(size) = fit.size {
            out.push_str(&format!("\\{size}\n"));
        }
        if fit.tight {
            out.push_str("\\setlength{\\tabcolsep}{4pt}\n");
        }
        let two_column_long = fit.long && self.journal.columns > 1;
        let shrinks = fit.scaled || fit.doubtful || two_column_long;
        if shrinks {
            self.need("adjustbox");
            let height = if two_column_long {
                ",max totalheight=0.9\\textheight"
            } else {
                ""
            };
            out.push_str(&format!(
                "\\begin{{adjustbox}}{{max width=\\linewidth{height}}}\n"
            ));
        }
        out.push_str(&format!(
            "\\begin{{tabular}}{{{spec}}}\n{body}\\end{{tabular}}\n"
        ));
        if shrinks {
            out.push_str("\\end{adjustbox}\n");
        }
        // The size is for this table only.
        if fit.size.is_some() || fit.tight || fit.single && !self.in_float {
            out = format!("{{{}}}\n", out.trim_end());
        }
        out
    }

    /// A table that runs over pages.
    pub(super) fn long_table(&mut self, table: &Table, fit: &Fit, caption: String) -> String {
        self.load("longtable");
        let (spec, body) = self.rows(table, fit);
        let mut out = String::new();
        if !caption.is_empty() && table.header_rows == 0 {
            // The package keeps the caption with a repeated head only.
            out.push_str(self.room_for_head());
        }
        out.push('{');
        if let Some(size) = fit.size {
            out.push_str(&format!("\\{size}"));
        }
        if fit.tight {
            out.push_str("\\setlength{\\tabcolsep}{4pt}");
        }
        out.push_str(&format!("%\n\\begin{{longtable}}{{{spec}}}\n"));
        if !caption.is_empty() {
            let caption = caption.trim_end().replace("\n\\label", "\\label");
            out.push_str(&format!("{caption}\\\\\n"));
        }
        if table.header_rows > 0 {
            // Repeat the head: everything up to the line under it.
            let mut at = 0;
            let mut ends = body.split_inclusive('\n').filter_map(|line| {
                at += line.len();
                let line = line.trim_end();
                let open = line.ends_with(']') && line.contains(" \\\\[");
                (open || line.ends_with(" \\\\")).then_some(at)
            });
            if let Some(end) = ends.nth(table.header_rows - 1) {
                let rest = &body[end..];
                let rule = rest
                    .lines()
                    .next()
                    .filter(|l| l.starts_with("\\midrule") || l.starts_with("\\hline"));
                let end = end + rule.map_or(0, |l| l.len() + 1);
                let head = &body[..end];
                // The caption stands on the first page only.
                if !caption.is_empty() && !head.contains("\\label") {
                    out.push_str(&format!("{head}\\endfirsthead\n"));
                }
                out.push_str(&format!("{head}\\endhead\n{}", &body[end..]));
                out.push_str("\\end{longtable}}\n\n");
                return out;
            }
        }
        out.push_str(&body);
        out.push_str("\\end{longtable}}\n\n");
        out
    }

    /// The column specification and the rows with their lines.
    fn rows(&mut self, table: &Table, fit: &Fit) -> (String, String) {
        let nested = std::mem::replace(&mut self.in_table, true);
        let n = table.columns.len();
        let ruled = table.vrules.iter().any(|v| *v);
        let lines = |x: usize| table.vrules.get(x).copied().unwrap_or(false);
        let dashed = |x: usize| lines(x) && table.dashed.1.get(x).copied().unwrap_or(false);
        if (0..=n).any(dashed) {
            self.load("array");
            self.define(DASHBAR);
        }
        let bar = |x: usize| match lines(x) {
            true if dashed(x) => "!{\\dashbar}",
            true => "|",
            false => "",
        };
        let mut spec = bar(0).to_string();
        for (x, column) in table.columns.iter().enumerate() {
            let align = column.align.unwrap_or(Align::Left);
            match fit.wraps.get(x).copied().flatten() {
                Some(share) => {
                    self.load("array");
                    let set = match align {
                        Align::Left => "\\raggedright",
                        Align::Center => "\\centering",
                        Align::Right => "\\raggedleft",
                    };
                    spec.push_str(&format!(
                        ">{{{set}\\arraybackslash}}p{{{share:.2}\\linewidth}}"
                    ));
                }
                None => spec.push(letter(align)),
            }
            spec.push_str(bar(x + 1));
        }

        let mut out = String::new();
        self.rule(table, 0, ruled, &mut out);
        // Rows still covered by a merged cell, and how many columns it takes.
        let mut covered = vec![(0usize, 1usize); n];
        let (taken, missing) = self.lines_taken(table, fit);
        for (y, row) in table.rows.iter().enumerate() {
            let fill = row.cells.first().and_then(|c| c.fill).filter(|first| {
                row.cells
                    .iter()
                    .all(|c| c.fill == Some(*first) && c.rowspan == 1)
                    && row.cells.iter().map(|c| c.colspan).sum::<usize>() == n
            });
            if let Some(fill) = fill {
                self.need("xcolor");
                self.need("colortbl");
                out.push_str(&format!("\\rowcolor[HTML]{{{}}}\n", hex(fill)));
            }
            let mut cells = Vec::new();
            let mut x = 0;
            while x < n {
                if covered[x].0 > 0 {
                    covered[x].0 -= 1;
                    let span = covered[x].1.max(1);
                    cells.push(if span > 1 {
                        format!(
                            "\\multicolumn{{{span}}}{{{}c{}}}{{}}",
                            first_bar(x, bar(0)),
                            bar(x + span)
                        )
                    } else {
                        String::new()
                    });
                    x += span;
                    continue;
                }
                let Some(cell) = row.cells.iter().find(|c| c.x == x) else {
                    cells.push(String::new());
                    x += 1;
                    continue;
                };
                let span = cell.colspan.max(1).min(n - x);
                if cell.rowspan > 1 {
                    covered[x] = (cell.rowspan - 1, span);
                }
                let wraps = span == 1 && fit.wraps.get(x).copied().flatten().is_some();
                let head = y < table.header_rows.max(1) && span == 1 && !wraps;
                let body_row = y >= table.header_rows.max(1);
                let words = only_text(cell)
                    .is_some_and(|p| !p.iter().any(|i| matches!(i, Inline::Graphic(_))));
                let at_top = body_row && cell.at_top && cell.rowspan > 1 && words;
                self.in_body = body_row && (cell.rowspan < 2 || at_top);
                let around = std::mem::replace(&mut self.on_fill, cell.fill.is_some());
                // In a paragraph the line is the cell.
                let room = (!wraps).then(|| self.room_of(table, row, cell));
                let outer = std::mem::replace(&mut self.cell_room, room);
                let mut body = match (fit.heads.get(x), cell.body.as_slice()) {
                    (Some(&width), [Block::Par(text)]) if head => {
                        let text = break_at(text, width);
                        let align = cell.align.or(table.columns[x].align);
                        self.cell_lines(&text, align, false)
                    }
                    _ => {
                        let width = fit.widths.get(x).filter(|_| wraps);
                        let em = fit.points;
                        let room = width.map(|w| w / em).filter(|_| em > 0.0);
                        let narrow = std::mem::replace(&mut self.narrow, room);
                        let body = self.cell(cell, wraps);
                        self.narrow = narrow;
                        body
                    }
                };
                self.in_body = false;
                self.on_fill = around;
                self.cell_room = outer;
                if !wraps && !(span > 1 && is_prose(&cell.body)) && has_paragraphs(&body) {
                    let size = self.page().sizes[0];
                    let gap = if fit.tight { 8.0 } else { 12.0 };
                    let have = fit.widths.iter().skip(x).take(span);
                    let have = have.map(|w| w + gap).sum::<f64>() - gap;
                    let need = measure::cell(&cell.body).0 * size + 3.0 * size;
                    let width = have.max(need.min(0.45 * self.line_width()));
                    body = format!(
                        "\\begin{{minipage}}[t]{{{width:.0}pt}}\n{}\n\\end{{minipage}}",
                        body.trim()
                    );
                }
                // Fractions would touch the lines of the table and those of the next
                // row.
                let tall = ["\\frac{", "\\dfrac", "\\displaystyle", "matrix}"];
                if (!wraps || super::math::in_one_piece(&cell.body))
                    && tall.iter().any(|t| body.contains(t))
                {
                    self.define(
                        "\\newcommand{\\roomy}[1]{\\raisebox{0pt}[\\dimexpr\\height+3pt][\\dimexpr\\depth+3pt]{#1}}",
                    );
                    body = format!("\\roomy{{{body}}}");
                }
                if let Some(fill) = cell.fill.filter(|_| fill.is_none()) {
                    self.need("xcolor");
                    self.need("colortbl");
                    body = format!("\\cellcolor[HTML]{{{}}}{body}", hex(fill));
                }
                if cell.rowspan > 1 {
                    self.need("multirow");
                    let width = if wraps { "=" } else { "*" };
                    // As many lines as it takes, for which there is room below.
                    let count = taken
                        .iter()
                        .find(|(row, x, _)| (*row, *x) == (y, cell.x))
                        .map_or(cell.rowspan, |t| t.2);
                    let place = match at_top && !body.contains("\\rotatebox") {
                        true => "[t]",
                        false => "",
                    };
                    body = format!("\\multirow{place}{{{count}}}{{{width}}}{{{body}}}")
                        .replace("\\rotatebox{", "\\rotatebox[origin=c]{");
                }
                let column = table.columns[x].align.unwrap_or(Align::Left);
                let align = cell.align.unwrap_or(column);
                let differs = align != column && !wraps && !body.is_empty();
                let gap = if fit.tight { 8.0 } else { 12.0 };
                let have = fit.widths.iter().skip(x).take(span);
                let have = have.map(|w| w + gap).sum::<f64>() - gap;
                if span > 1 && is_prose(&cell.body) && have > 40.0 {
                    // Notes on the table take as many lines as they need.
                    self.load("array");
                    let set = match align {
                        Align::Left => "\\raggedright",
                        Align::Center => "\\centering",
                        Align::Right => "\\raggedleft",
                    };
                    let body = self.cell(cell, true);
                    cells.push(format!(
                        "\\multicolumn{{{span}}}{{{}>{{{set}\\arraybackslash}}p{{{have:.0}pt}}{}}}{{{body}}}",
                        first_bar(x, bar(0)),
                        bar(x + span)
                    ));
                    x += span;
                    continue;
                }
                if span > 1 || differs {
                    let spec =
                        format!("{}{}{}", first_bar(x, bar(0)), letter(align), bar(x + span));
                    body = format!("\\multicolumn{{{span}}}{{{spec}}}{{{body}}}");
                }
                cells.push(body);
                x += span;
            }
            let line = cells.join(" & ");
            // `[` after a line end would be read as an option.
            if line.starts_with(['[', '*']) {
                out.push_str("{}");
            }
            out.push_str(&line);
            out.push_str(" \\\\");
            if missing[y] > 0 {
                out.push_str(&format!("[{}\\normalbaselineskip]", missing[y]));
            }
            out.push('\n');
            self.rule(table, y + 1, ruled, &mut out);
        }
        self.in_table = nested;
        (spec, out)
    }

    /// The merged cells with more lines than the rows they cover, as row, column
    /// and lines; and how many lines are missing below each row.
    fn lines_taken(&self, table: &Table, fit: &Fit) -> (Vec<(usize, usize, usize)>, Vec<usize>) {
        let size = SIZES.iter().position(|s| *s == fit.size).unwrap_or(0);
        let pt = self.page().sizes[size];
        let lines = |y: usize, cell: &Cell| -> usize {
            let Some(text) = only_text(cell) else {
                return 1;
            };
            if cell.colspan > 1 {
                return lines_of(text).len();
            }
            if fit.wraps.get(cell.x).copied().flatten().is_some() {
                let room = fit.widths.get(cell.x).copied().unwrap_or(f64::MAX);
                let needs = |line: &Inlines| (measure::inlines(line) * pt / room).ceil();
                return lines_of(text).iter().map(needs).sum::<f64>().max(1.0) as usize;
            }
            match fit.heads.get(cell.x) {
                Some(&width) if y < table.header_rows.max(1) => {
                    lines_of(&break_at(text, width)).len()
                }
                _ => lines_of(text).len(),
            }
        };
        let mut height: Vec<usize> = Vec::new();
        for (y, row) in table.rows.iter().enumerate() {
            let single = row.cells.iter().filter(|c| c.rowspan < 2);
            height.push(single.map(|c| lines(y, c)).max().unwrap_or(1).max(1));
        }
        let (mut taken, mut missing) = (Vec::new(), vec![0; height.len()]);
        for (y, row) in table.rows.iter().enumerate() {
            for cell in row.cells.iter().filter(|c| c.rowspan > 1) {
                let end = (y + cell.rowspan).min(height.len());
                let need = lines(y, cell);
                let have = height[y..end].iter().sum::<usize>();
                if need > have {
                    let last = &mut missing[end - 1];
                    *last = (*last).max(need - have);
                    taken.push((y, cell.x, need));
                }
            }
        }
        (taken, missing)
    }

    fn rule(&mut self, table: &Table, y: usize, ruled: bool, out: &mut String) {
        let Some(rule) = table.rules.get(y) else {
            return;
        };
        let dashed = table.dashed.0.get(y).copied().unwrap_or(false);
        if dashed && matches!(rule, RowRule::Full { .. }) {
            self.define(DASHRULE);
            let line = format!("\\dashrule{{{}}}\n", table.columns.len());
            if ruled {
                out.push_str(&line);
            } else {
                self.need("booktabs");
                out.push_str(&format!("\\addlinespace[2pt]\n{line}\\addlinespace[2pt]\n"));
            }
            return;
        }
        if ruled {
            match rule {
                RowRule::None => {}
                RowRule::Full { .. } => out.push_str("\\hline\n"),
                RowRule::Partial(ranges) => {
                    for (a, b) in ranges {
                        out.push_str(&format!("\\cline{{{}-{b}}}", a + 1));
                    }
                    out.push('\n');
                }
            }
            return;
        }
        match rule {
            RowRule::None => return,
            RowRule::Full { .. } => out.push_str(if y == 0 {
                "\\toprule\n"
            } else if closes(&table.rules, y) || y == table.rows.len() {
                "\\bottomrule\n"
            } else {
                "\\midrule\n"
            }),
            RowRule::Partial(ranges) => {
                for (a, b) in ranges {
                    out.push_str(&format!("\\cmidrule(lr){{{}-{b}}}", a + 1));
                }
                out.push('\n');
            }
        }
        self.need("booktabs");
    }

    /// See [`Self::cell_room`].
    fn room_of(&self, table: &Table, row: &crate::ir::Row, cell: &Cell) -> (f64, f64) {
        let line = self.line_width() * self.panel.unwrap_or(1.0);
        let even = 1.0 / table.columns.len().max(1) as f64;
        let columns = table.columns.iter().skip(cell.x).take(cell.colspan.max(1));
        let share: f64 = columns.map(|c| c.width.unwrap_or(even)).sum();
        let sizes = row.cells.iter().flat_map(|c| &c.body).map(|b| match b {
            Block::Graphic(g) => match g.width {
                Some(crate::ir::Size::Points(pt)) => pt,
                _ => 0.0,
            },
            _ => 0.0,
        });
        let all: f64 = sizes.sum();
        // Words next to pictures need some room, too.
        let words = row
            .cells
            .iter()
            .filter(|c| !super::has_graphic(&c.body))
            .count();
        let free = line * (0.95 - 0.12 * words.min(4) as f64);
        (share * 0.94, (free / all.max(1.0)).min(1.0))
    }

    fn cell(&mut self, cell: &Cell, wraps: bool) -> String {
        match cell.body.as_slice() {
            [] => String::new(),
            [Block::Par(body)] => self.cell_lines(body, cell.align, wraps),
            [Block::Align(align, inner)] => {
                if let [Block::Par(body)] = inner.as_slice() {
                    return self.cell_lines(body, Some(*align), wraps);
                }
                let inner = self.blocks(inner);
                inner.trim().replace("\n\n", "\\par ")
            }
            [Block::Graphic(graphic)] => self.graphic(graphic),
            [Block::Table(table)] => {
                let fit = Fit::default();
                self.table(table, &fit).trim().to_string()
            }
            many => {
                let parts: Vec<String> = many
                    .iter()
                    .map(|b| self.blocks(std::slice::from_ref(b)).trim().to_string())
                    .collect();
                parts.join("\\par ")
            }
        }
    }

    /// Text of a cell; line breaks need a box of their own.
    fn cell_lines(&mut self, body: &[Inline], align: Option<Align>, wraps: bool) -> String {
        let mut lines: Vec<String> = Vec::new();
        for line in lines_of(body) {
            let text = self.inlines(&line);
            // Between quotation marks a break is still there.
            let parts = match text.contains('{') {
                true => vec![text.as_str()],
                false => text.split("\\newline\n").collect(),
            };
            let parts = parts.into_iter().map(|p| p.trim().to_string());
            lines.extend(parts.filter(|p| !p.is_empty()));
        }
        if lines.len() < 2 {
            return lines.into_iter().next().unwrap_or_default();
        }
        if wraps {
            return lines.join(match align {
                Some(Align::Center | Align::Right) => " \\linebreak{} ",
                _ => " \\newline ",
            });
        }
        self.need("makecell");
        // The marks of a list stand below each other.
        let marked = lines.iter().filter(|l| l.starts_with("•~")).count() > 1;
        let align = align.filter(|_| !marked);
        let align = letter(align.unwrap_or(Align::Left));
        // The name of a row stands beside the first line of its values.
        let align = match self.in_body {
            true => format!("t{align}"),
            false => align.to_string(),
        };
        format!("\\makecell[{align}]{{{}}}", lines.join(" \\\\ "))
    }
}

/// Whether it has a formula with several signs that are wider than they look.
fn has_long_formula(cell: &Cell) -> bool {
    only_text(cell).is_some_and(|text| {
        let long = |i: &Inline| matches!(i, Inline::Math(tex) if measure::math(tex) > 8.0);
        text.iter().any(long)
    })
}

/// The text of a cell that holds nothing else.
fn only_text(cell: &Cell) -> Option<&Inlines> {
    match cell.body.as_slice() {
        [Block::Par(text)] => Some(text),
        [Block::Align(_, inner)] => match inner.as_slice() {
            [Block::Par(text)] => Some(text),
            _ => None,
        },
        _ => None,
    }
}

/// The lines of a text, also where a break stands within bold words.
pub(super) fn lines_of(body: &[Inline]) -> Vec<Inlines> {
    let (mut lines, mut last) = (Vec::new(), Vec::new());
    for inline in body {
        let (inner, wrap): (&Inlines, &dyn Fn(Inlines) -> Inline) = match inline {
            Inline::Break => {
                lines.push(std::mem::take(&mut last));
                continue;
            }
            Inline::Strong(b) => (b, &Inline::Strong),
            Inline::Emph(b) => (b, &Inline::Emph),
            Inline::SmallCaps(b) => (b, &Inline::SmallCaps),
            Inline::Underline(b) => (b, &Inline::Underline),
            Inline::Overline(b) => (b, &Inline::Overline),
            Inline::Strike(b) => (b, &Inline::Strike),
            Inline::Sub(b) => (b, &Inline::Sub),
            Inline::Super(b) => (b, &Inline::Super),
            Inline::Colored(color, b) => (b, &|b| Inline::Colored(*color, b)),
            Inline::Highlight(color, b) => (b, &|b| Inline::Highlight(*color, b)),
            Inline::Link { url, body } => (body, &|body| Inline::Link {
                url: url.clone(),
                body,
            }),
            Inline::Jump { label, body } => (body, &|body| Inline::Jump {
                label: label.clone(),
                body,
            }),
            other => {
                last.push(other.clone());
                continue;
            }
        };
        for (i, part) in lines_of(inner).into_iter().enumerate() {
            if i > 0 {
                lines.push(std::mem::take(&mut last));
            }
            if !part.is_empty() {
                last.push(wrap(part));
            }
        }
    }
    lines.push(last);
    lines
}

/// Whether the text of a cell needs a column with lines of a fixed length.
fn has_paragraphs(body: &str) -> bool {
    [
        "itemize",
        "enumerate",
        "description",
        "LaTeXdescription",
        "quote",
        "center",
        "flushleft",
        "flushright",
        "algorithmic",
    ]
    .iter()
    .any(|env| body.contains(&format!("\\begin{{{env}}}")))
        || body.contains("\\par ")
}

/// Whether a merged cell holds sentences and not the name of its columns.
fn is_prose(body: &[Block]) -> bool {
    match body {
        [Block::Align(_, inner)] => is_prose(inner),
        [Block::Par(text)] => measure::cell(body).0 > 22.0 && words(text).len() > 7,
        _ => false,
    }
}

/// Signs that hold on to what stands on both sides.
const SIGNS: &[&str] = &["=", "<", ">", "≤", "≥", "±", "×", "≈", "+", "/"];

/// The words of a heading, each with what is stuck to it.
fn words(body: &[Inline]) -> Vec<Vec<Inline>> {
    let mut words = vec![Vec::new()];
    for inline in body {
        let Inline::Text(text) = inline else {
            if let Some(word) = words.last_mut() {
                word.push(inline.clone());
            }
            continue;
        };
        for (i, part) in text.split(' ').enumerate() {
            if i > 0 {
                words.push(Vec::new());
            }
            if let (Some(word), false) = (words.last_mut(), part.is_empty()) {
                word.push(Inline::Text(part.to_string()));
            }
        }
    }
    words.retain(|w| !w.is_empty());
    // "n = 12" is one word.
    let mut out: Vec<Vec<Inline>> = Vec::new();
    let mut open = false;
    for word in words {
        let sign = matches!(word.as_slice(), [Inline::Text(t)] if SIGNS.contains(&t.as_str()));
        match out.last_mut() {
            Some(last) if open || sign => {
                last.push(Inline::Text(" ".into()));
                last.extend(word);
            }
            _ => out.push(word),
        }
        open = sign;
    }
    out
}

type Wrap = fn(Vec<Inline>) -> Inline;

/// Text set off as a whole, and how to set it off again.
fn unwrap(body: &[Inline]) -> (&[Inline], Wrap) {
    match body {
        [Inline::Strong(inner)] => (inner, Inline::Strong),
        [Inline::Emph(inner)] => (inner, Inline::Emph),
        _ => (body, |mut b| b.pop().unwrap_or(Inline::Break)),
    }
}

/// Least width of a heading in ems when it may take up to three lines.
fn least(body: &[Block]) -> f64 {
    let [Block::Par(text)] = body else {
        return measure::cell(body).0;
    };
    let whole = measure::inlines(text);
    if text.iter().any(|i| matches!(i, Inline::Break)) {
        return whole;
    }
    let (inner, _) = unwrap(text);
    let bold = if inner.len() == text.len() {
        1.0
    } else {
        measure::BOLD
    };
    let word = words(inner)
        .iter()
        .map(|w| measure::inlines(w) * bold)
        .fold(0.0, f64::max);
    word.max(whole / 2.4).min(whole)
}

/// Breaks a heading into lines of at most `width` ems.
fn break_at(body: &[Inline], width: f64) -> Vec<Inline> {
    let (inner, wrap) = unwrap(body);
    let wrapped = !std::ptr::eq(inner, body);
    if measure::inlines(body) <= width + 0.01 || body.iter().any(|i| matches!(i, Inline::Break)) {
        return body.to_vec();
    }
    let bold = if wrapped { measure::BOLD } else { 1.0 };
    let mut lines: Vec<Vec<Inline>> = Vec::new();
    let mut used = f64::MAX;
    for word in words(inner) {
        let more = measure::inlines(&word) * bold;
        match lines.last_mut() {
            Some(line) if used + 0.4 + more <= width + 0.01 => {
                line.push(Inline::Text(" ".into()));
                line.extend(word);
                used += 0.4 + more;
            }
            _ => {
                lines.push(word);
                used = more;
            }
        }
    }
    let mut out = Vec::new();
    for (i, line) in lines.into_iter().enumerate() {
        if i > 0 {
            out.push(Inline::Break);
        }
        if wrapped {
            out.push(wrap(line));
        } else {
            out.extend(line);
        }
    }
    out
}

/// Whether this is the last of the usual three lines; rows below it are notes.
fn closes(rules: &[RowRule], y: usize) -> bool {
    let full = |r: &&RowRule| matches!(r, RowRule::Full { .. });
    rules.iter().take(y).filter(full).count() >= 2
        && rules.iter().skip(y + 1).all(|r| *r == RowRule::None)
}

/// Divides what is left of the line among the columns that wrap, longer texts
/// getting more, but not in full proportion.
fn share_out(natural: &[f64], long: &[bool], left: f64, soft: f64) -> Vec<Option<f64>> {
    let weight = |w: f64| (w / soft.max(1.0)).sqrt();
    let total: f64 = natural
        .iter()
        .zip(long)
        .filter(|(_, l)| **l)
        .map(|(w, _)| weight(*w))
        .sum();
    natural
        .iter()
        .zip(long)
        .map(|(w, l)| l.then(|| (left * weight(*w) / total.max(1e-6)).min(0.95)))
        .collect()
}

fn letter(align: Align) -> char {
    match align {
        Align::Left => 'l',
        Align::Center => 'c',
        Align::Right => 'r',
    }
}

fn first_bar(x: usize, bar: &'static str) -> &'static str {
    if x == 0 {
        bar
    } else {
        ""
    }
}

fn hex(color: crate::ir::Color) -> String {
    format!("{:02X}{:02X}{:02X}", color.r, color.g, color.b)
}
