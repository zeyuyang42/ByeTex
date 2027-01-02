//! Where floats stand in the source.
//!
//! Typst sets a figure across both columns at the top of the page where it
//! stands. LaTeX cannot: the earliest place for it is the page after. So such
//! figures go about a page up, or into one column where they fit.

use super::Writer;
use crate::ir::{Block, Figure, FigureKind, Graphic, Inline, Placement, Size};

/// Lines of text on a page with two columns.
const PAGE: f64 = 116.0;

/// Smallest scale at which the letters in a picture can still be read.
const LEGIBLE: f64 = 0.65;

impl Writer<'_> {
    /// The text with each figure that spans the page moved up.
    pub(super) fn arrange(&self, body: &[Block]) -> Vec<Block> {
        let mut blocks: Vec<&Block> = body.iter().collect();
        if self.journal.columns < 2 {
            return body.to_vec();
        }
        let wide: Vec<&Figure> = body
            .iter()
            .filter_map(|b| match b {
                Block::Figure(f) if self.spans_page(f) => Some(f),
                _ => None,
            })
            .collect();
        for figure in wide {
            self.move_up(figure, &mut blocks);
        }
        blocks.into_iter().cloned().collect()
    }

    fn move_up(&self, figure: &Figure, blocks: &mut Vec<&Block>) {
        let own = |b: &&Block| matches!(b, Block::Figure(f) if std::ptr::eq(f, figure));
        let Some(at) = blocks.iter().position(own) else {
            return;
        };
        let mut starts = Vec::with_capacity(blocks.len());
        let mut line = self.title_lines();
        for block in blocks.iter() {
            starts.push(line);
            line += self.lines(block);
        }
        let labels = labels(figure);
        let mentioned = blocks.iter().position(|b| mentions(b, &labels));
        let goal = starts[mentioned.unwrap_or(at)] - 0.9 * PAGE;
        if starts[at] <= goal {
            return;
        }
        // Appendices count their figures anew.
        let appendix = blocks[..at]
            .iter()
            .rposition(|b| matches!(b, Block::AppendixStart | Block::Series(_)));
        let text = |b: &&Block| matches!(b, Block::Par(p) if !p.is_empty());
        let first = match appendix {
            Some(a) => a + 1,
            // Not in front of all text.
            None => {
                // What comes before the first section may be an abstract.
                let head = |b: &&Block| matches!(b, Block::Heading { .. });
                let head = blocks[..at].iter().position(head).unwrap_or(0);
                match blocks[head..].iter().position(text) {
                    Some(first) => head + first + 1,
                    None => return,
                }
            }
        };
        // Where sections count their figures, it stays in its own.
        let own = figure.number.as_deref().and_then(|n| n.split_once('.'));
        let own = own.and_then(|(n, _)| n.parse::<u64>().ok());
        let section = blocks[..at]
            .iter()
            .rposition(|b| matches!(b, Block::Heading { level: 1, .. }))
            .filter(|&i| match (blocks[i], own) {
                (Block::Heading { count, .. }, Some(n)) => *count == [n],
                _ => false,
            });
        let first = first.max(section.map_or(0, |s| {
            let begin = blocks[s..at].iter().position(text);
            begin.map_or(at, |t| s + t + 1)
        }));
        // A figure in one column that has to come along stays near its place.
        let least = |i: usize| {
            let between = blocks[i..at].iter().enumerate();
            let near = between.filter_map(|(j, b)| match b {
                Block::Figure(f) if same_kind(f, figure) && !self.spans_page(f) => {
                    let labels = self::labels(f);
                    let first = blocks.iter().position(|b| mentions(b, &labels));
                    Some(starts[first.unwrap_or(i + j).min(i + j)] - 0.25 * PAGE)
                }
                _ => None,
            });
            near.fold(goal, f64::max)
        };
        let fits = |i: &usize| starts[*i] >= least(*i) && is_gap(blocks, *i);
        let Some(to) = (first..at).find(fits) else {
            return;
        };
        // The others of its kind come along, so that they keep their numbers.
        let mut others: Vec<usize> = (to..at)
            .filter(|&i| matches!(blocks[i], Block::Figure(f) if same_kind(f, figure)))
            .collect();
        others.push(at);
        let moved: Vec<&Block> = others.iter().map(|&i| blocks[i]).collect();
        for i in others.into_iter().rev() {
            blocks.remove(i);
        }
        blocks.splice(to..to, moved);
    }

    /// Not much more than a page of text.
    fn is_short(&self) -> bool {
        (0.5 * PAGE..1.4 * PAGE).contains(&self.length())
    }

    /// Lines of the paper without its figures.
    fn length(&self) -> f64 {
        let text = self.paper.body.iter().map(|b| match b {
            Block::Figure(_) => 0.0,
            other => self.height(other, false),
        });
        self.title_lines() + text.sum::<f64>()
    }

    /// Height of the title and the abstract in lines of a column.
    fn title_lines(&self) -> f64 {
        let front = &self.paper.front;
        25.0 + front
            .abstract_
            .iter()
            .map(|b| self.height(b, false))
            .sum::<f64>()
    }

    /// Rough height in lines of a column.
    fn lines(&self, block: &Block) -> f64 {
        self.height(block, true)
    }

    /// The height with or without figures: where these go depends on that of
    /// the rest.
    fn height(&self, block: &Block, figures: bool) -> f64 {
        let text = |body: &[Inline]| self.text_lines(body);
        let all = |blocks: &[Block]| {
            let each = blocks.iter().map(|b| self.height(b, figures));
            each.sum::<f64>()
        };
        match block {
            Block::Heading { .. } => 2.5,
            Block::Par(body) => text(body),
            Block::Equation(eq) => 2.5 * eq.rows.len() as f64,
            Block::List(list) => list.items.iter().map(|i| all(&i.body)).sum(),
            Block::Terms(items) | Block::Pairs(items) => {
                items.iter().map(|(_, body)| all(body)).sum()
            }
            Block::Quote { body, .. } | Block::Align(_, body) | Block::Boxed(body) => all(body),
            Block::Theorem(t) => 1.0 + all(&t.body),
            Block::Algorithm(a) => 3.0 + a.lines.len() as f64,
            Block::Code { text, .. } => text.lines().count() as f64,
            Block::Table(t) => 1.0 + t.rows.len() as f64,
            Block::Figure(_) if !figures => 0.0,
            // Both columns give way.
            Block::Figure(f) if self.spans_page(f) => 2.0 * self.float_lines(f),
            Block::Figure(f) => self.float_lines(f),
            Block::References(items) => 2.5 * items.len() as f64,
            Block::Graphic(_) => 10.0,
            Block::Grid(_) => 10.0,
            _ => 0.0,
        }
    }

    /// Whether a label is on a part of a figure.
    fn text_lines(&self, body: &[Inline]) -> f64 {
        let room = self.line_width() / self.page().sizes[0];
        (super::measure::inlines(body) / room).ceil()
    }

    fn float_lines(&self, f: &Figure) -> f64 {
        let caption = f.caption.as_deref().map_or(0.0, |c| self.text_lines(c));
        let body = f.body.iter().map(|b| match b {
            Block::Graphic(_) => 0.6 * self.line_width() / 11.0,
            other => self.lines(other),
        });
        let panels = f.panels.len().div_ceil(f.panel_columns.max(1)) as f64;
        2.0 + caption + body.sum::<f64>() + 10.0 * panels
    }

    /// Whether pairs of pictures go across the page. In a short paper they
    /// would come behind the text, and with many floats on one page there is
    /// no room for the text about them.
    fn pairs_span(&self) -> bool {
        *self.pairs_span.get_or_init(|| {
            let length = self.length();
            // A letter is known to be short, anything else may be a part.
            let letter = matches!(self.journal.id, "prl" | "apl");
            if length < PAGE && (letter || length > 0.5 * PAGE) {
                return false;
            }
            let body = &self.paper.body;
            let (mut line, mut pairs, mut taken) = (self.title_lines(), 0.0, 0.0);
            for block in body {
                let Block::Figure(f) = block else {
                    line += self.height(block, false);
                    continue;
                };
                let pair = self.is_pair(f);
                pairs += f64::from(u8::from(pair));
                let wide = pair || self.is_wide(f);
                let height = self.float_lines(f) * if wide { 2.0 } else { 1.0 };
                let labels = labels(f);
                let before = body.iter().take_while(|b| !mentions(b, &labels));
                let mentioned = before.map(|b| self.height(b, false)).sum::<f64>();
                let mentioned = (self.title_lines() + mentioned).min(line);
                // They go about a page up, all onto the second one.
                let second = wide && mentioned + taken < 1.9 * PAGE;
                if second && taken + height < 0.8 * PAGE {
                    taken += height;
                }
            }
            taken < 0.6 * PAGE && (pairs < 2.0 || length > (pairs + 1.0) * PAGE)
        })
    }

    /// Two pictures that have no room beside each other in a column.
    fn is_pair(&self, figure: &Figure) -> bool {
        figure.panels.len() == 2 && !self.is_wide(figure) && self.squeezed(figure)
    }

    pub(super) fn is_part(&self, label: &str) -> bool {
        self.paper.body.iter().any(|b| match b {
            Block::Figure(f) => f.panels.iter().any(|p| p.label.as_deref() == Some(label)),
            _ => false,
        })
    }

    /// Whether a figure goes across both columns.
    pub(super) fn spans_page(&self, figure: &Figure) -> bool {
        let columns = self.journal.columns;
        columns > 1
            && !self.in_box
            && (self.is_wide(figure) || self.pairs_span() && self.is_pair(figure))
    }

    fn is_wide(&self, figure: &Figure) -> bool {
        if figure.wide && self.fits_column(figure) {
            return false;
        }
        let mut tables = figure.body.iter().filter_map(|b| match b {
            Block::Table(t) => Some(t),
            _ => None,
        });
        figure.wide
            || tables.any(|t| self.fit(t, true, false).wide)
            || self.has_wide_drawing(figure)
            || self.has_wide_code(figure)
            || (figure.panels.len() > 2 || figure.sided && !self.is_letter())
                && self.squeezed(figure)
    }

    /// The pictures of a figure, with the share of the line that each may
    /// take. `None` when there is anything else in it.
    fn pictures<'f>(&self, figure: &'f Figure) -> Option<Vec<(&'f Graphic, f64)>> {
        let own = figure.body.iter().map(|b| match b {
            Block::Graphic(g) => Some((g, 1.0)),
            _ => None,
        });
        let air = if figure.panel_columns > 1 { 0.97 } else { 1.0 };
        let panels = figure.panels.iter().map(|p| match p.body.as_slice() {
            [Block::Graphic(g)] => Some((g, p.width.clamp(0.05, 1.0) * air)),
            _ => None,
        });
        own.chain(panels).collect::<Option<Vec<_>>>()
    }

    /// The smallest scale of the pictures in one column, against the author's
    /// page.
    fn scale(&self, figure: &Figure) -> Option<f64> {
        let theirs = self.their_room(figure);
        let scales = self.pictures(figure)?.into_iter().map(|(g, share)| {
            let was = match g.width.unwrap_or(Size::Relative(1.0)) {
                Size::Points(pt) => pt,
                Size::Relative(f) if theirs > 0.0 => f * theirs * share,
                Size::Relative(_) => return None,
            };
            Some(share * self.line_width() / was.max(1.0))
        });
        let scales = scales.collect::<Option<Vec<f64>>>()?;
        scales.into_iter().min_by(f64::total_cmp)
    }

    /// Too short for a page after the first figure.
    fn is_letter(&self) -> bool {
        matches!(self.journal.id, "prl" | "apl") || self.is_short()
    }

    /// Small pictures that a letter sets in one column: it may have no later
    /// page to take a wide figure. Nor has any other paper that short.
    fn fits_column(&self, figure: &Figure) -> bool {
        if !self.is_letter() {
            return false;
        }
        // Shares of the page say nothing about the size.
        let sized = |g: &Graphic| matches!(g.width, Some(Size::Points(_)));
        let pictures = self.pictures(figure).unwrap_or_default();
        !pictures.is_empty()
            && pictures.iter().all(|(g, _)| sized(g))
            && self.scale(figure).is_some_and(|s| s >= 0.7)
    }

    /// Panels next to each other whose letters get too small in one column.
    pub(super) fn squeezed(&self, figure: &Figure) -> bool {
        self.journal.columns > 1
            && !figure.wide
            && !self.in_box
            && figure.panel_columns > 1
            && figure.panels.len() > 1
            && self.scale(figure).is_some_and(|s| s < LEGIBLE)
    }

    /// Keeps figures at the start of the text from going above the title or
    /// the abstract, in the classes that would let them.
    pub(super) fn below_title(&self, body: &[Block]) -> &'static str {
        let lets = match self.journal.class {
            "IEEEtran" | "article" => self.journal.columns > 1,
            "cas-sc"
            | "cas-dc"
            | "ecca"
            | "jmlr"
            | "mnras"
            | "oup-authoring-template"
            | "quantumarticle" => true,
            _ => false,
        };
        if !lets {
            return "";
        }
        let page = PAGE / if self.journal.columns > 1 { 1.0 } else { 2.0 };
        let mut line = self.title_lines();
        for block in body {
            let goes_up = match block {
                Block::Figure(f) => f.placement != Placement::Bottom && !self.spans_page(f),
                Block::Algorithm(_) => true,
                _ => false,
            };
            if goes_up {
                return "\\suppressfloats[t] % no figure above the title\n\n";
            }
            line += self.lines(block);
            if line > page {
                break;
            }
        }
        ""
    }
}

/// Whether a paragraph ends before block `i`, and not just for a formula.
fn is_gap(blocks: &[&Block], i: usize) -> bool {
    let before = i.checked_sub(1).map(|i| blocks[i]);
    match blocks[i] {
        Block::Equation(_) => false,
        Block::Par(_) => !matches!(before, Some(Block::Equation(eq)) if !eq.ends_par),
        _ => true,
    }
}

fn same_kind(a: &Figure, b: &Figure) -> bool {
    match (&a.kind, &b.kind) {
        (FigureKind::Table, FigureKind::Table) | (FigureKind::Image, FigureKind::Image) => true,
        _ => a.kind == b.kind && a.word == b.word,
    }
}

fn labels(figure: &Figure) -> Vec<&str> {
    let panels = figure.panels.iter().filter_map(|p| p.label.as_deref());
    figure.label.as_deref().into_iter().chain(panels).collect()
}

/// Whether the text of a block refers to one of `labels`.
fn mentions(block: &Block, labels: &[&str]) -> bool {
    let mut found = false;
    let mut copy = vec![block.clone()];
    crate::lower::front::text::visit(&mut copy, &mut |body| {
        found |= body
            .iter()
            .any(|i| matches!(i, Inline::Ref(r) if labels.contains(&r.label.as_str())));
    });
    found
}
