//! Reads a title page that the paper prints itself: a large title, names with
//! marks or in a grid, affiliations, an abstract, keywords.

use std::ops::Range;

use super::layout::{self, Spot};
use super::people::{self, People};
use super::reader::{run_end, Mails, Reading};
use super::shown;
use super::tags::Tag;
use super::text::{self, plain, squeeze, tokens};
use super::words::{self, Lead};
use super::{Run, BOX_CLOSE, BOX_OPEN, CELL, CELLS_END};
use crate::ir::{self, Align, Block, Inline, Inlines};

/// One printed line, or a block that is not text.
#[derive(Debug, Clone)]
pub struct Item {
    pub what: What,
    /// Index of the top-level block it came from.
    pub top: usize,
    pub from_body: bool,
    /// Lines of one paragraph share this.
    pub par: usize,
    /// Goes on in the line of the item before it.
    pub glued: bool,
    /// Boxes around it, outermost first.
    pub boxes: Vec<usize>,
    /// Grid cell it sits in.
    pub cell: Option<usize>,
    /// The form of a line for each person tells a name, or an address.
    pub row: Option<bool>,
    pub centered: bool,
    /// Where it stands on paper.
    pub spot: Option<Spot>,
    /// Set in another way than ordinary text: smaller, narrower, in a box.
    pub set_off: bool,
    /// Set as the text of the paper is, from margin to margin.
    pub flush: bool,
    /// The table shows that this person has no address.
    pub homeless: bool,
    /// The paper's own text begins here, for its title was said once more.
    pub begins: bool,
    /// The town that somebody signs with.
    pub town: bool,
    /// It went into the front matter.
    pub used: bool,
}

#[derive(Debug, Clone)]
pub enum What {
    Line(Line),
    Block(Block),
}

#[derive(Debug, Clone)]
pub struct Line {
    pub body: Inlines,
    pub size: f64,
    pub bold: bool,
    pub heading: Option<usize>,
}

impl Line {
    pub fn of(body: Inlines) -> Self {
        Self {
            body,
            size: 0.0,
            bold: false,
            heading: None,
        }
    }
}

impl Item {
    pub fn line(&self) -> Option<&Line> {
        match &self.what {
            What::Line(line) => Some(line),
            What::Block(_) => None,
        }
    }

    pub fn text(&self) -> String {
        self.line()
            .map(|l| squeeze(&plain(&l.body)))
            .unwrap_or_default()
    }
}

/// `_¹Institute of Rest_`: the mark in front is no part of the italics.
fn lift_mark(body: &mut Inlines) {
    let Some(Inline::Emph(b) | Inline::Strong(b) | Inline::SmallCaps(b)) = body.first_mut() else {
        return;
    };
    lift_mark(b);
    // More of them take the whole line apart, in `marked_parts`.
    let marks = b.iter().filter(|i| matches!(i, Inline::Super(_))).count();
    if b.len() > 1 && marks == 1 && matches!(b.first(), Some(Inline::Super(_))) {
        let mark = b.remove(0);
        body.insert(0, mark);
    }
}

/// Lays blocks out as lines.
#[derive(Default)]
pub struct Lines {
    pub items: Vec<Item>,
    par: usize,
    boxes: Vec<usize>,
    next_box: usize,
    cell: Option<usize>,
    next_cell: usize,
}

impl Lines {
    pub fn add(&mut self, blocks: &[Block], from_body: bool, runs: &[Run]) {
        let mut at = 0;
        while at < blocks.len() {
            at += self.marked(blocks, at, None, from_body, false, runs);
            if let Some(block) = blocks.get(at) {
                self.block(block, at, from_body, false, runs);
            }
            at += 1;
        }
    }

    /// The blocks inside of another.
    fn inner(
        &mut self,
        blocks: &[Block],
        top: usize,
        from_body: bool,
        centered: bool,
        runs: &[Run],
    ) {
        let mut at = 0;
        while at < blocks.len() {
            at += self.marked(blocks, at, Some(top), from_body, centered, runs);
            if let Some(block) = blocks.get(at) {
                self.block(block, top, from_body, centered, runs);
            }
            at += 1;
        }
    }

    /// Reads marks and addresses that stand in cells of their own, and
    /// returns how many blocks they take.
    fn marked(
        &mut self,
        blocks: &[Block],
        at: usize,
        top: Option<usize>,
        from_body: bool,
        centered: bool,
        runs: &[Run],
    ) -> usize {
        let carried: Vec<String> = self
            .items
            .iter()
            .filter_map(Item::line)
            .flat_map(raised)
            .collect();
        let Some((lines, used)) = cells_with_marks(&blocks[at..], &carried) else {
            return 0;
        };
        self.par += 1;
        for (n, line) in lines {
            self.line(line, None, top.unwrap_or(at + n), from_body, centered, runs);
        }
        self.cell = None;
        used
    }

    fn push(&mut self, what: What, top: usize, from_body: bool, centered: bool) {
        self.items.push(Item {
            what,
            top,
            from_body,
            par: self.par,
            glued: false,
            boxes: self.boxes.clone(),
            cell: self.cell,
            row: None,
            centered,
            spot: None,
            set_off: false,
            flush: false,
            homeless: false,
            begins: false,
            town: false,
            used: false,
        });
    }

    fn block(&mut self, block: &Block, top: usize, from_body: bool, centered: bool, runs: &[Run]) {
        self.par += 1;
        match block {
            Block::List(list) if address_list(list).is_some() => {
                for line in address_list(list).unwrap_or_default() {
                    self.line(line, None, top, from_body, centered, runs);
                }
            }
            Block::Par(body) => {
                if let [Inline::Anchor(name)] = body.as_slice() {
                    match name.as_str() {
                        BOX_OPEN => {
                            self.next_box += 1;
                            self.boxes.push(self.next_box);
                            return;
                        }
                        BOX_CLOSE => {
                            self.boxes.pop();
                            return;
                        }
                        CELL => {
                            self.next_cell += 1;
                            self.cell = Some(self.next_cell);
                            return;
                        }
                        CELLS_END => {
                            self.cell = None;
                            return;
                        }
                        _ => {}
                    }
                }
                let lines = text::split(body, &|_| false, true).into_iter();
                let lines = lines.flat_map(|l| hanging(&l).unwrap_or(vec![l]));
                let lines: Vec<Inlines> = lines
                    .flat_map(|l| by_size(l, runs))
                    .flat_map(labelled)
                    .collect();
                // Where one is such a row, those beside it are.
                let sure = lines.iter().any(|l| person_row(l, false).is_some());
                for line in lines {
                    if let Some(parts) = person_row(&line, sure) {
                        let outer = self.cell;
                        self.next_cell += 1;
                        self.par += 1;
                        self.cell = Some(self.next_cell);
                        for part in parts {
                            self.line(part, None, top, from_body, centered, runs);
                        }
                        self.cell = outer;
                        self.par += 1;
                        continue;
                    }
                    for (n, part) in split_leads(line)
                        .into_iter()
                        .flat_map(split_roles)
                        .enumerate()
                    {
                        let len = self.items.len();
                        self.line(part, None, top, from_body, centered, runs);
                        if let (true, Some(item)) = (n > 0, self.items.get_mut(len)) {
                            item.glued = true;
                        }
                    }
                }
            }
            Block::Heading { body, level, .. } => {
                self.line(body.clone(), Some(*level), top, from_body, centered, runs);
            }
            Block::Align(align, inner) => {
                self.inner(inner, top, from_body, *align == Align::Center, runs);
            }
            Block::Boxed(inner) => {
                self.next_box += 1;
                self.boxes.push(self.next_box);
                self.inner(inner, top, from_body, centered, runs);
                self.boxes.pop();
            }
            Block::Table(table) if legend(table).is_some() => {
                self.par += 1;
                for line in legend(table).unwrap_or_default() {
                    self.line(line, None, top, from_body, centered, runs);
                }
            }
            Block::Table(table) if under_title(table).is_some() => {
                let Some((title, rest)) = under_title(table) else {
                    return;
                };
                self.par += 1;
                for line in title {
                    self.line(line, None, top, from_body, centered, runs);
                }
                self.block(&Block::Table(rest), top, from_body, centered, runs);
            }
            // A table of one column in large type is there for its look.
            Block::Table(table) if table.columns.len() == 1 && has_large(table, runs) => {
                for cell in table.rows.iter().flat_map(|r| &r.cells) {
                    self.par += 1;
                    let middle = centered
                        || cell.align == Some(Align::Center)
                        || table.columns[0].align == Some(Align::Center);
                    self.inner(&cell.body, top, from_body, middle, runs);
                }
            }
            Block::Table(table) => {
                let groups = people_cells(table).or_else(|| pairs(table));
                let Some(groups) = groups.or_else(|| summaries(table)) else {
                    self.push(What::Block(block.clone()), top, from_body, centered);
                    return;
                };
                for lines in groups {
                    self.next_cell += 1;
                    self.par += 1;
                    self.cell = Some(self.next_cell);
                    for line in lines {
                        self.line(line, None, top, from_body, centered, runs);
                    }
                }
                self.cell = None;
            }
            // The authors side by side below a title that is a heading
            Block::Grid(grid) if people_cells(&as_table(grid)).is_some() => {
                self.block(
                    &Block::Table(as_table(grid)),
                    top,
                    from_body,
                    centered,
                    runs,
                );
            }
            // `/ Keywords: bells, wages`
            Block::Terms(items) if items.iter().all(|(w, _)| words::lead(&plain(w)).is_some()) => {
                for (word, body) in items {
                    let word = plain(word).trim().to_string();
                    let head = Inline::Strong(vec![Inline::Text(word.clone())]);
                    let mut rest = body.iter();
                    let mut line = vec![head, Inline::Text(": ".into())];
                    let first = body.first();
                    if let Some(Block::Par(text)) = first {
                        line.extend(text.iter().cloned());
                        rest.next();
                    }
                    self.par += 1;
                    self.line(line, None, top, from_body, centered, runs);
                    for block in rest {
                        self.block(block, top, from_body, centered, runs);
                    }
                }
            }
            // `/ Ann Bee: North College, bee@x.org`
            Block::Terms(items) if items.iter().all(is_person) => {
                for (word, body) in items {
                    self.next_cell += 1;
                    self.par += 1;
                    self.cell = Some(self.next_cell);
                    self.line(word.clone(), None, top, from_body, centered, runs);
                    for line in cell_lines(body).unwrap_or_default() {
                        self.line(line, None, top, from_body, centered, runs);
                    }
                }
                self.cell = None;
            }
            Block::Terms(items) => {
                let lines: Option<Vec<_>> = items
                    .iter()
                    .map(|(word, body)| {
                        let text = body
                            .iter()
                            .map(text::block_text)
                            .collect::<Vec<_>>()
                            .join(" ");
                        Some((squeeze(&plain(word)), people::placed(&squeeze(&text))?))
                    })
                    .collect();
                let Some(lines) = lines else {
                    self.push(What::Block(block.clone()), top, from_body, centered);
                    return;
                };
                for (word, people) in lines {
                    for mut person in people {
                        self.next_cell += 1;
                        self.par += 1;
                        self.cell = Some(self.next_cell);
                        person.insert(1, word.clone());
                        for line in person {
                            let line = vec![Inline::Text(line)];
                            self.line(line, None, top, from_body, centered, runs);
                        }
                    }
                }
                self.cell = None;
            }
            Block::Quote { body, attribution } => {
                self.next_box += 1;
                self.boxes.push(self.next_box);
                for block in body {
                    self.block(block, top, from_body, centered, runs);
                }
                if let Some(source) = attribution {
                    let mut line = vec![Inline::Text("— ".into())];
                    line.extend(source.clone());
                    self.line(line, None, top, from_body, centered, runs);
                }
                self.boxes.pop();
            }
            other => self.push(What::Block(other.clone()), top, from_body, centered),
        }
    }

    fn line(
        &mut self,
        body: Inlines,
        heading: Option<usize>,
        top: usize,
        from_body: bool,
        centered: bool,
        runs: &[Run],
    ) {
        if text::is_blank(&body) {
            return;
        }
        let mut body = body;
        for inline in &mut body {
            if let Inline::Text(text) = inline {
                if let Some(round) = round_brackets(text) {
                    *text = round;
                }
            }
            if let Inline::Math(tex) = inline {
                if let Some(mark) = people::raised(tex) {
                    *inline = Inline::Super(vec![Inline::Text(mark)]);
                }
            }
        }
        let (size, bold) = look(&plain(&body), runs);
        // `*A Title*` is bold without a style of its own.
        let bold = bold || text::is_bold(&body);
        lift_mark(&mut body);
        let line = Line {
            body,
            size,
            bold,
            heading,
        };
        self.push(What::Line(line), top, from_body, centered);
    }
}

/// `Ann Bee [North College, Oslo]` as others write it, in round brackets.
fn round_brackets(text: &str) -> Option<String> {
    if !text.contains(" [") {
        return None;
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, (inside, after))) = rest
        .split_once(" [")
        .and_then(|(b, r)| Some((b, r.split_once(']')?)))
    {
        let whole = format!("{out}{before}");
        let name = whole.rsplit([',', ';', ')']).next().unwrap_or_default();
        let name = name.trim();
        // The name may be set in another way and stand before this text.
        let named = name.is_empty() || words::is_name(name) || tokens(name).len() == 1;
        if !named || !words::is_place(inside) {
            return None;
        }
        out = format!("{whole} ({inside})");
        rest = after;
    }
    (!out.is_empty()).then(|| out + rest)
}

/// Addresses in a numbered list, each with its number as the mark.
fn address_list(list: &ir::List) -> Option<Vec<Inlines>> {
    let mut lines = Vec::new();
    let mut places = 0;
    for (at, item) in list.items.iter().enumerate() {
        let [Block::Par(body)] = item.body.as_slice() else {
            return None;
        };
        let text = plain(body);
        if tokens(&text).len() > 25 {
            return None;
        }
        places += usize::from(words::is_place(&text) || text.contains(", "));
        let mut line = Inlines::new();
        if list.ordered {
            let number = item.number.unwrap_or(list.start + at as u64);
            let mark = item.mark.clone().unwrap_or_else(|| number.to_string());
            let mark = mark
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_string();
            line.push(Inline::Super(vec![Inline::Text(mark)]));
        }
        line.extend(text::one_line(body.clone()));
        lines.push(line);
    }
    let house = list
        .items
        .iter()
        .any(|i| i.body.iter().any(|b| words::is_place(&text::block_text(b))));
    (house && places == lines.len()).then_some(lines)
}

/// The marks that a line of names carries.
fn raised(line: &Line) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    // A mark at the start is that of an address.
    for inline in line.body.iter() {
        match inline {
            Inline::Super(b) if from > 0 => out.extend(people::marks_of(&mark_text(b))),
            Inline::Math(tex) if from > 0 => {
                let mark = people::raised(tex);
                out.extend(mark.iter().flat_map(|m| people::marks_of(m)));
            }
            _ => {}
        }
        from += plain(std::slice::from_ref(inline)).trim().len();
    }
    // `Ann Bee¹` typed with the sign itself, `Ann Bee ①`
    let signs = plain(&line.body);
    let signs = signs.chars().filter_map(people::unscript);
    out.extend(signs.map(String::from));
    out
}

fn mark_text(body: &[Inline]) -> String {
    match body {
        [Inline::Math(tex)] => people::math_mark(tex),
        body => squeeze(&plain(body)),
    }
}

/// A mark that has a cell for itself: `1`, `(a)`, `†`, `①`, `2)`.
fn lone_mark(line: &Inlines) -> Option<String> {
    let line = text::trim(line.clone(), &[]);
    let text = match line.as_slice() {
        [Inline::Super(b) | Inline::Strong(b) | Inline::Emph(b)] => mark_text(b),
        [Inline::Math(tex)] => people::raised(tex).unwrap_or_else(|| people::math_mark(tex)),
        body => squeeze(&plain(body)),
    };
    let text = text.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '.' | ':' | ' '));
    let count = text.chars().count();
    let roman = !text.is_empty() && text.chars().all(|c| matches!(c, 'i' | 'v' | 'x'));
    let digits = text.chars().all(|c| c.is_ascii_digit());
    let fits = count == 1 || count == 2 && digits || roman && count <= 4 || people::is_symbol(text);
    (fits && count > 0).then(|| people::marks_of(text).concat())
}

/// A piece of text by itself and the block it is from.
type Leaf = (usize, Vec<Inlines>);

/// Cells, or paragraphs that a stack has made. False where something else
/// follows.
fn leaves(block: &Block, at: usize, out: &mut Vec<Leaf>) -> bool {
    match block {
        Block::Par(body) if matches!(body.as_slice(), [Inline::Anchor(_)]) => {}
        Block::Par(body) => {
            let mut lines = text::split(body, &|_| false, true);
            lines.retain(|l| !text::is_blank(l));
            out.extend((!lines.is_empty()).then_some((at, lines)));
        }
        Block::Align(_, inner) | Block::Boxed(inner) => {
            return inner.iter().all(|b| leaves(b, at, out));
        }
        Block::Table(table) => {
            let mut cells = table.rows.iter().flat_map(|r| &r.cells);
            return cells.all(|c| c.body.iter().all(|b| leaves(b, at, out)));
        }
        Block::Grid(grid) => {
            return grid
                .cells
                .iter()
                .all(|c| c.body.iter().all(|b| leaves(b, at, out)));
        }
        Block::List(list) if list.items.iter().all(|i| i.mark.is_some()) => {
            for item in &list.items {
                let mark = item.mark.clone().unwrap_or_default();
                out.push((at, vec![vec![Inline::Text(mark)]]));
                if !item.body.iter().all(|b| leaves(b, at, out)) {
                    return false;
                }
            }
        }
        _ => return false,
    }
    true
}

/// `[1], [North College], [2], [South College]` in the cells of a grid, however
/// many columns it has, with e-mails or without. Returns the addresses with
/// their marks and how many blocks they take.
fn cells_with_marks(
    blocks: &[Block],
    carried: &[String],
) -> Option<(Vec<(usize, Inlines)>, usize)> {
    // Quickly out: something short has to come first.
    let first = blocks
        .iter()
        .position(|b| !matches!(b, Block::Par(p) if matches!(p.as_slice(), [Inline::Anchor(_)])))?;
    if first > 2 {
        return None;
    }
    let mut all = Vec::new();
    leaves(&blocks[first], first, &mut all);
    lone_mark(all.first()?.1.first()?).filter(|_| all[0].1.len() == 1)?;
    all.clear();
    let ends = |b: &Block| matches!(b, Block::Par(p) if matches!(p.as_slice(), [Inline::Anchor(name)] if name == CELLS_END));
    // A table or a list is all there is; cells end with their sign.
    let whole = !matches!(blocks[first], Block::Par(_));
    let cells = matches!(&blocks[0], Block::Par(p) if matches!(p.as_slice(), [Inline::Anchor(name)] if name == CELL));
    let mut used = 0;
    for (at, block) in blocks.iter().enumerate() {
        let before = all.len();
        if !leaves(block, at, &mut all) {
            all.truncate(before);
            break;
        }
        used = at + 1;
        // Grids in a grid end before it does.
        if (whole && !cells) || cells && ends(block) && !blocks.get(used).is_some_and(|b| {
            matches!(b, Block::Par(p) if matches!(p.as_slice(), [Inline::Anchor(name)] if name == CELL || name == CELLS_END))
        }) {
            break;
        }
    }
    let mut entries: Vec<(String, Vec<Leaf>)> = Vec::new();
    for (at, lines) in all {
        let mark = match lines.as_slice() {
            [line] => lone_mark(line),
            _ => None,
        };
        let mark = mark.filter(|m| entries.iter().all(|(own, _)| own != m));
        match (mark, entries.last_mut()) {
            (Some(mark), None) => entries.push((mark, Vec::new())),
            (Some(mark), Some((_, held))) if !held.is_empty() => {
                entries.push((mark, Vec::new()));
            }
            (_, Some((_, held))) => held.push((at, lines)),
            _ => return None,
        }
    }
    let said =
        |lines: &[Inlines]| squeeze(&lines.iter().map(|l| plain(l)).collect::<Vec<_>>().join(" "));
    // Paragraphs go on behind the last address.
    if let (false, false, Some((_, held))) = (whole, cells, entries.last_mut()) {
        let more = held.iter().skip(1).take_while(|(_, l)| {
            let text = said(l);
            text.contains('@') && text::count(&text) <= 12
        });
        let keep = 1 + more.count();
        if let Some((at, _)) = held.get(keep) {
            used = *at;
        }
        held.truncate(keep);
    }
    if entries
        .iter()
        .any(|(_, held)| held.is_empty() || held.len() > 4)
    {
        return None;
    }
    let known = entries.iter().filter(|(m, _)| carried.contains(m)).count();
    let texts: Vec<String> = entries
        .iter()
        .map(|(_, held)| {
            held.iter()
                .map(|(_, l)| said(l))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let house = |t: &String| words::is_place(t) || t.contains('@') || t.contains(", ");
    let short = texts
        .iter()
        .all(|t| text::count(t) <= 60 && words::lead(t).is_none());
    if !short || known == 0 || !texts.iter().any(house) {
        return None;
    }
    let lines = entries.into_iter().flat_map(|(mark, held)| {
        let at = held.last().map_or(0, |(at, _)| *at);
        let mut line = vec![Inline::Super(vec![Inline::Text(mark)])];
        let parts = held.into_iter().flat_map(|(_, lines)| lines);
        for (n, part) in parts.enumerate() {
            let text = plain(&part);
            let glue = if n == 0 || text.contains('@') {
                " "
            } else {
                ", "
            };
            line.push(Inline::Text(glue.into()));
            line.extend(part);
        }
        [(at, line)]
    });
    Some((lines.collect(), used))
}

/// The lines of a cell; nothing if it holds more than text.
fn cell_lines(blocks: &[Block]) -> Option<Vec<Inlines>> {
    let mut lines = Vec::new();
    for block in blocks {
        match block {
            Block::Par(body) if matches!(body.as_slice(), [Inline::Anchor(_)]) => {}
            Block::Par(body) => lines.extend(text::split(body, &|_| false, true)),
            Block::Align(_, inner) => lines.extend(cell_lines(inner)?),
            _ => return None,
        }
    }
    lines.retain(|l| !text::is_blank(l));
    Some(lines)
}

/// A table with the title in a row of its own over the authors.
fn under_title(table: &ir::Table) -> Option<(Vec<Inlines>, ir::Table)> {
    let mut rest = table.clone();
    if rest.rows.len() < 2 {
        return None;
    }
    let first = rest.rows.remove(0);
    let mut lines = Vec::new();
    for cell in &first.cells {
        lines.push(cell_lines(&cell.body)?);
    }
    lines.retain(|l| !l.is_empty());
    let [title] = lines.as_slice() else {
        return None;
    };
    let word = title.first().map(|l| plain(l)).unwrap_or_default();
    let free = words::lead(&word).is_none() && words::head(&word).is_none();
    let wide = rest.rows.iter().any(|r| r.cells.len() > 1);
    // `Author | Ann Bee`, `Date | 12 August 2017`
    let form = || {
        let of_people = |l: &Inlines| {
            let head = words::head_prefix(&plain(l));
            matches!(head, Some((words::Head::Names, _)))
        };
        pairs(&rest).is_some_and(|all| all.iter().flatten().any(of_people))
    };
    let below = wide && (people_cells(&rest).is_some() || form());
    (free && below).then(|| (title.clone(), rest))
}

/// Whether a term is a name, and what it says an address.
fn is_person((word, body): &(Inlines, Vec<Block>)) -> bool {
    let people = people::persons(word);
    let text = body.iter().map(text::block_text).collect::<String>();
    !people.is_empty()
        && people
            .iter()
            .all(|p| words::is_name(&p.author.name) && p.author.name.contains(' '))
        && (words::is_place(&text) || text.contains('@'))
        && cell_lines(body).is_some()
}

fn has_large(table: &ir::Table, runs: &[Run]) -> bool {
    let usual = super::usual_size(runs).unwrap_or(10.0);
    let cells = table.rows.iter().flat_map(|r| &r.cells);
    let mut lines = cells.filter_map(|c| cell_lines(&c.body)).flatten();
    lines.any(|l| look(&plain(&l), runs).0 > usual * 1.25)
}

/// A summary and its keywords in every cell, in two languages.
fn summaries(table: &ir::Table) -> Option<Vec<Vec<Inlines>>> {
    let cells = table.rows.iter().flat_map(|r| &r.cells);
    let cells: Vec<_> = cells.map(|c| cell_lines(&c.body)).collect::<Option<_>>()?;
    let opens = |cell: &Vec<Inlines>| {
        let mut line = cell.first().cloned().unwrap_or_default();
        text::trim_start(&mut line, &[]);
        let word = match line.first() {
            Some(Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b)) => {
                words::lead(&plain(b))
            }
            _ => None,
        };
        word.or(words::lead(&plain(&line))) == Some(Lead::Abstract)
    };
    if let Some(rows) = abstract_rows(table) {
        return Some(rows);
    }
    let filled = || cells.iter().filter(|c| !c.is_empty());
    let good = filled().count() > 0 && filled().all(opens);
    good.then(|| {
        filled()
            .map(|c| c.iter().cloned().flat_map(split_leads).collect())
            .collect()
    })
}

/// `Abstract` over the parts of it, the word of each beside its text.
fn abstract_rows(table: &ir::Table) -> Option<Vec<Vec<Inlines>>> {
    let mut rows = table.rows.iter();
    let head = rows.next()?;
    let mut filled = head.cells.iter().map(|c| cell_lines(&c.body));
    let mut lines = Vec::new();
    for cell in filled.by_ref() {
        lines.extend(cell?);
    }
    let [word] = lines.as_slice() else {
        return None;
    };
    if words::lead(&plain(word)) != Some(Lead::Abstract) {
        return None;
    }
    let mut out = vec![lines.clone()];
    let mut parts = 0;
    for row in rows {
        let cells: Vec<_> = row.cells.iter().filter(|c| !c.body.is_empty()).collect();
        let [word, text] = cells.as_slice() else {
            return None;
        };
        let (word, text) = (cell_lines(&word.body)?, cell_lines(&text.body)?);
        let [word] = word.as_slice() else {
            return None;
        };
        let name = plain(word);
        if !(1..=6).contains(&tokens(&name).len()) || text.is_empty() {
            return None;
        }
        parts += usize::from(words::is_part(&name));
        let ends = name.trim_end().ends_with([':', '.']);
        let mut line = word.clone();
        if words::lead(&name).is_some() {
            line = vec![Inline::Strong(vec![Inline::Text(name.trim().to_string())])];
        }
        line.push(Inline::Text(if ends { " " } else { ": " }.into()));
        for (at, part) in text.into_iter().enumerate() {
            if at > 0 {
                line.push(Inline::Text(" ".into()));
            }
            line.extend(part);
        }
        if words::lead(&name).is_some() || parts == 0 && out.len() > 1 {
            out.push(vec![line]);
        } else if let Some(last) = out.last_mut() {
            last.push(line);
        }
    }
    (parts > 1).then_some(out)
}

fn as_table(grid: &ir::Grid) -> ir::Table {
    let mut rows: Vec<ir::Row> = Vec::new();
    for cell in &grid.cells {
        if rows.len() <= cell.y {
            rows.resize_with(cell.y + 1, ir::Row::default);
        }
        rows[cell.y].cells.push(ir::Cell {
            x: cell.x,
            colspan: cell.colspan,
            rowspan: 1,
            body: cell.body.clone(),
            ..ir::Cell::default()
        });
    }
    ir::Table {
        rows,
        ..ir::Table::default()
    }
}

/// A table of the authors, one by one: each in a cell, a row or a column of
/// their own.
fn people_cells(table: &ir::Table) -> Option<Vec<Vec<Inlines>>> {
    let mut rows: Vec<Vec<Vec<Inlines>>> = Vec::new();
    for row in &table.rows {
        let cells: Option<Vec<_>> = row.cells.iter().map(|c| cell_lines(&c.body)).collect();
        rows.push(cells?);
    }
    // `North College` in one cell under two names
    let wide = |r: &ir::Row| r.cells.iter().any(|c| c.colspan > 1);
    if table.rows.iter().any(wide) && table.rows.len() > 1 {
        let filled = |r: &Vec<Spanned>| r.iter().any(|(_, c)| !c.is_empty());
        let spans = table.rows.iter().zip(&rows).map(|(row, cells)| {
            let places = row.cells.iter().map(|c| c.x..c.x + c.colspan.max(1));
            places.zip(cells.iter().cloned()).collect()
        });
        let spans: Vec<Vec<Spanned>> = spans.filter(filled).collect();
        // The title may stand over them.
        let more = spans.first().is_some_and(|r| r.len() > 1);
        if let Some(columns) = more.then(|| in_columns(&spans)).flatten() {
            return Some(columns);
        }
    }
    // An address beside several names is that of each.
    for (y, row) in table.rows.iter().enumerate() {
        for cell in row.cells.iter().filter(|c| c.rowspan > 1 && c.x > 0) {
            let Some(lines) = cell_lines(&cell.body).filter(|l| has_address(l, 0)) else {
                continue;
            };
            for below in rows.iter_mut().skip(y + 1).take(cell.rowspan - 1) {
                let at = cell.x.min(below.len());
                below.insert(at, lines.clone());
            }
        }
    }
    let is_word = |cell: &Vec<Inlines>| {
        cell.is_empty() || cell.len() == 1 && words::head(&plain(&cell[0])).is_some()
    };
    let filled = |row: &Vec<Vec<Inlines>>| row.iter().any(|c| !c.is_empty());
    rows.retain(filled);
    // `Name | Affiliation | E-mail | Role`
    let heads =
        |row: &Vec<Vec<Inlines>>| row.iter().filter(|c| !c.is_empty() && is_word(c)).count();
    let named = rows.len() > 1 && heads(&rows[0]) > 1 && {
        let first = rows[0].first().and_then(|c| c.first()).map(|l| plain(l));
        first.is_some_and(|w| words::head(&w) == Some(words::Head::Names))
    };
    let mut told = false;
    let mut others: Vec<(usize, String)> = Vec::new();
    if rows.len() > 1 && rows[0].iter().all(is_word) || named {
        told = named;
        let first = rows.remove(0);
        // `Lead` alone does not say what it is.
        let columns = first.iter().enumerate().filter(|(_, c)| !is_word(c));
        others.extend(columns.filter_map(|(i, c)| Some((i, plain(c.first()?)))));
    }
    let person = |cell: &Vec<Inlines>| opens_with_person(cell);
    let address = |cell: &Vec<Inlines>, from: usize| has_address(cell, from);
    let cells = || rows.iter().flatten().filter(|c| !c.is_empty());
    if cells().count() == 0 {
        return None;
    }
    if told && rows.iter().all(|r| r.first().is_some_and(&person)) {
        for row in &mut rows {
            for (at, word) in &others {
                if let Some(line) = row.get_mut(*at).and_then(|c| c.first_mut()) {
                    line.insert(0, Inline::Text(format!("{word}: ")));
                }
            }
        }
        return Some(rows.iter().map(|r| r.concat()).collect());
    }
    // Everything about a person in one cell.
    let lodged = cells().filter(|c| address(c, 1)).count();
    let full = |c: &Vec<Inlines>| c.first().is_some_and(|l| plain(l).trim().contains(' '));
    if (lodged * 2 >= cells().count() || lodged > 0 && cells().all(full))
        && cells().all(|c| person(c) && (address(c, 1) || lodged > 0 && c.len() > 1))
    {
        return Some(cells().cloned().collect());
    }
    // `Ann Bee \\ Red Kite` in every cell, all alike and without a number
    let height = cells().map(Vec::len).max().unwrap_or(0);
    let ends: Vec<String> = cells().filter_map(|c| c.last()).map(|l| plain(l)).collect();
    let twice = (1..ends.len()).any(|at| ends[..at].contains(&ends[at]));
    let alike = height > 1 && cells().all(|c| c.len() == height || twice && c.len() > 1);
    // `Mill, Otter SO21 2EB` is no measure.
    let word = |l: &String| !l.contains(|c: char| c.is_ascii_digit()) || l.contains(", ");
    let worded = || cells().flatten().map(|l| plain(l)).all(|l| word(&l));
    if alike && worded() && cells().all(|c| person(c) && full(c)) {
        return Some(cells().cloned().collect());
    }
    let spanned = |r: &Vec<Vec<Inlines>>| -> Vec<Spanned> {
        let cells = r.iter().cloned().enumerate();
        cells.map(|(x, c)| (x..x + 1, c)).collect()
    };
    if let Some(columns) = in_columns(&rows.iter().map(spanned).collect::<Vec<_>>()) {
        return Some(columns);
    }
    let first: Vec<&Vec<Inlines>> = rows.iter().filter_map(|r| r.first()).collect();
    let rest = rows.iter().flat_map(|r| r.iter().skip(1));
    // `Lampworks` between two colleges is a place.
    let strangers = |at: usize| {
        let cells = || rows.iter().filter_map(|r| r.get(at));
        let cells = || cells().filter(|c| !c.is_empty());
        let places = cells().filter(|c| address(c, 0)).count();
        places * 2 < cells().count() && cells().any(|c| person(c) && !address(c, 0))
    };
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    if first.iter().all(|c| person(c))
        && rest.clone().any(|c| address(c, 0))
        && !(1..width).any(strangers)
    {
        return Some(rows.iter().map(|r| r.concat()).collect());
    }
    None
}

fn opens_with_person(cell: &[Inlines]) -> bool {
    cell.first().is_some_and(|l| {
        let found = people::persons(l);
        !found.is_empty() && found.iter().all(|p| words::is_name(&p.author.name))
    })
}

fn has_address(cell: &[Inlines], from: usize) -> bool {
    cell.iter().skip(from).any(|l| {
        let line = plain(l);
        line.contains('@') || words::is_place(&line) || words::is_street(&line)
    })
}

/// The authors side by side with their addresses in the rows below; and once
/// more below that, if they are many.
pub fn columns_of_people(table: &ir::Table) -> Option<Vec<Vec<Inlines>>> {
    let row = |row: &ir::Row| -> Option<Vec<Spanned>> {
        let cell = |c: &ir::Cell| Some((c.x..c.x + c.colspan.max(1), cell_lines(&c.body)?));
        row.cells.iter().map(cell).collect()
    };
    let rows: Option<Vec<_>> = table.rows.iter().map(row).collect();
    let mut rows = rows?;
    // Where a cell says everything about its person, rows are only rows.
    let whole = |(_, c): &Spanned| c.len() > 1 && opens_with_person(c);
    let (first, below) = rows.split_first()?;
    // `Ann Bee \\ ann@x.org` over a row of addresses
    let mailed = |(_, c): &Spanned| {
        let mut rest = c.iter().skip(1).map(|l| plain(l));
        !rest.any(|l| words::is_place(&l) || !l.contains('@'))
    };
    let person = |(_, c): &Spanned| opens_with_person(c) && !has_address(c, 0);
    let strange = |r: &Vec<Spanned>| {
        let places = r.iter().filter(|(_, c)| has_address(c, 0)).count();
        places * 2 < r.len() && r.iter().any(person)
    };
    let named = first.iter().all(mailed) && !below.iter().any(strange);
    if below.iter().flatten().any(whole) || first.iter().any(whole) && !named {
        return None;
    }
    rows.retain(|r| r.iter().any(|(_, c)| !c.is_empty()));
    in_columns(&rows).filter(|c| c.len() > 1)
}

/// The columns a cell reaches over, and its lines.
type Spanned = (Range<usize>, Vec<Inlines>);

/// Somebody without an address among others who have one.
const NOWHERE: &str = "–";

fn in_columns(rows: &[Vec<Spanned>]) -> Option<Vec<Vec<Inlines>>> {
    let person = |c: &Vec<Inlines>| opens_with_person(c);
    let address = |c: &Vec<Inlines>| has_address(c, 0);
    let filled = |r: &Vec<Spanned>, is: &dyn Fn(&Vec<Inlines>) -> bool| {
        r.iter().any(|(_, c)| !c.is_empty()) && r.iter().all(|(_, c)| c.is_empty() || is(c))
    };
    let names = |r: &Vec<Spanned>| filled(r, &|c| person(c) && !address(c));
    // `TU Split` may be a name, too, but not with an address in every row.
    let first = rows.first()?;
    if rows.len() < 2 || !first.iter().all(|(_, c)| person(c)) {
        return None;
    }
    // `Lampworks` between two colleges is a place.
    let housed = |r: &Vec<Spanned>| {
        let places = r.iter().filter(|(_, c)| address(c)).count();
        places > 0 && places * 2 >= r.iter().filter(|(_, c)| !c.is_empty()).count()
    };
    let homes = |rows: &[Vec<Spanned>]| rows.iter().any(housed);
    let mut starts: Vec<usize> = (0..rows.len())
        .filter(|&i| i == 0 || names(&rows[i]))
        .collect();
    let mut ends = starts[1..].to_vec();
    ends.push(rows.len());
    if !starts
        .iter()
        .zip(&ends)
        .all(|(a, b)| homes(&rows[a + 1..*b]))
    {
        starts.truncate(1);
        ends = vec![rows.len()];
    }
    let mut below = rows[1..].iter().flatten().map(|(_, c)| c);
    let one = starts.len() == 1;
    if one && !below.clone().any(address) {
        return None;
    }
    if one && !homes(&rows[1..]) && below.any(|c| person(c) && !address(c)) {
        return None;
    }
    let mut out = Vec::new();
    for (from, to) in starts.into_iter().zip(ends) {
        let names = rows[from].iter().filter(|(_, c)| !c.is_empty());
        let meets = |a: &Range<usize>, b: &Range<usize>| a.start < b.end && b.start < a.end;
        let mut columns: Vec<Vec<Inlines>> = names
            .clone()
            .map(|(place, name)| {
                let below = rows[from + 1..to].iter().flatten();
                let below = below.filter(|(own, _)| meets(own, place));
                let mut lines = name.clone();
                lines.extend(below.flat_map(|(_, c)| c.iter().cloned()));
                lines
            })
            .collect();
        // One address in the middle is everybody's.
        let heights = names.map(|(_, c)| c.len()).collect::<Vec<_>>();
        let at_home = |(c, n): (&Vec<Inlines>, &usize)| has_address(c, *n);
        let lodged: Vec<bool> = columns.iter().zip(&heights).map(at_home).collect();
        let housed = lodged.iter().filter(|h| **h).count();
        let alone = |((c, n), h): ((&Vec<Inlines>, &usize), &bool)| {
            let mail = |l: &Inlines| plain(l).contains('@');
            *h || c[*n..].iter().all(mail)
        };
        let middle = columns.len() > 2
            && housed == 1
            && !lodged[0]
            && columns.iter().zip(&heights).zip(&lodged).all(alone);
        let shared = lodged.iter().position(|h| *h).filter(|_| middle);
        let shared = shared.map(|at| columns[at][heights[at]..].to_vec());
        for ((lines, name), at_home) in columns.iter_mut().zip(&heights).zip(&lodged) {
            if *at_home || housed == 0 {
                continue;
            }
            match &shared {
                Some(place) => lines.extend(place.iter().cloned()),
                None if housed > 1 && lines.len() == *name => {
                    lines.push(vec![Inline::Text(NOWHERE.into())]);
                }
                None => {}
            }
        }
        out.append(&mut columns);
    }
    Some(out)
}

/// A table of marks and what they stand for: `1 | North College, Oslo`.
fn legend(table: &ir::Table) -> Option<Vec<Inlines>> {
    let mut out = Vec::new();
    let mut place = false;
    for row in &table.rows {
        let [mark, value] = row.cells.as_slice() else {
            return None;
        };
        let (mark, value) = (cell_lines(&mark.body)?, cell_lines(&value.body)?);
        let ([mark], [first, ..]) = (mark.as_slice(), value.as_slice()) else {
            return None;
        };
        let sign = squeeze(&plain(mark));
        let sign = sign.trim_matches(|c| matches!(c, '(' | ')' | '[' | ']' | '.'));
        let short = sign.chars().count() <= 2 && !sign.contains(char::is_uppercase);
        if !short || sign.is_empty() || text::count(&plain(first)) < 2 {
            return None;
        }
        let text = value.iter().map(|l| plain(l)).collect::<Vec<_>>().join(" ");
        place |= words::is_place(&text) || text.contains('@');
        let mut line = vec![Inline::Super(vec![Inline::Text(sign.to_string())])];
        for part in value {
            line.push(Inline::Text(" ".into()));
            line.extend(part);
        }
        out.push(line);
    }
    (place && !out.is_empty()).then_some(out)
}

/// A list of facts about the paper in two columns, `Date of issue` beside
/// `15 January 2026`, line by line.
fn pairs(table: &ir::Table) -> Option<Vec<Vec<Inlines>>> {
    let mut out = Vec::new();
    let mut known = false;
    for row in &table.rows {
        let [name, value] = row.cells.as_slice() else {
            return None;
        };
        let (name, value) = (cell_lines(&name.body)?, cell_lines(&value.body)?);
        let [name] = name.as_slice() else {
            return None;
        };
        let word = plain(name);
        let text = value.iter().map(|l| plain(l)).collect::<Vec<_>>().join(" ");
        let count = tokens(&word).len();
        if !(1..=5).contains(&count) || value.is_empty() || tokens(&text).len() > 60 {
            return None;
        }
        known |= words::head(&word).is_some() || words::is_version(&text) || text.contains('@');
        let mut line = name.clone();
        if !word.trim_end().ends_with(':') {
            line.push(Inline::Text(":".into()));
        }
        for part in value {
            line.push(Inline::Text(" ".into()));
            line.extend(part);
        }
        out.push(vec![line]);
    }
    (known && !out.is_empty()).then_some(out)
}

/// A footnote that hangs on nothing and says who works where.
fn hanging(line: &Inlines) -> Option<Vec<Inlines>> {
    let line = text::trim(line.clone(), &[]);
    let [Inline::Footnote {
        body, label: None, ..
    }] = line.as_slice()
    else {
        return None;
    };
    let note = text::footnote_text(body);
    let text = plain(&note);
    (words::is_place(&text) && text.contains('@')).then(|| text::split(&note, &|_| false, true))
}

/// `#text(17pt)[A Title] Ann Bee, Cid Dee` in one paragraph: what is set
/// clearly larger is a line of its own.
fn by_size(line: Inlines, runs: &[Run]) -> Vec<Inlines> {
    let text = plain(&line);
    let count = |s: &str| s.chars().filter(|c| !c.is_whitespace()).count();
    let has_math = line
        .iter()
        .any(|i| matches!(i, Inline::Math(_) | Inline::Ref { .. }));
    let bare = |s: &str| -> String { s.chars().filter(|c| !c.is_whitespace()).collect() };
    let whole = bare(&text);
    // The runs that open the line, all in one size, and the one behind them.
    let head = (0..runs.len()).find_map(|from| {
        let large = runs[from].size;
        // `*Ann Bee* (North College) and *Cid Dee*`: back in the old size.
        let mut left = whole.as_str();
        let mut sizes = runs[from..].iter().map_while(|run| {
            left = left.strip_prefix(bare(&run.text).as_str())?;
            Some((run.size - large).abs() > 0.05)
        });
        if sizes.by_ref().any(|other| other) && sizes.any(|other| !other) {
            return None;
        }
        let mut rest = whole.as_str();
        let mut head = String::new();
        for run in &runs[from..] {
            let part = bare(&run.text);
            rest = rest.strip_prefix(part.as_str())?;
            if !part.is_empty() && (run.size - large).abs() > 0.05 {
                let (a, b) = (run.size.min(large), run.size.max(large));
                return (part.len() > 3 && a * 1.25 < b).then_some(head);
            }
            head.push_str(&run.text);
        }
        None
    });
    let word = |h: &String| h.split_whitespace().count() > 1 || words::is_kind_of_text(h);
    let Some(head) = head.filter(|h| !has_math && word(h)) else {
        return vec![line];
    };
    cut_behind(line, count(&head))
}

/// Two lines, cut at the space behind so many letters.
fn cut_behind(line: Inlines, far: usize) -> Vec<Inlines> {
    let seen = std::cell::Cell::new(0);
    let cut = |c: char| {
        let blank = c.is_whitespace();
        let here = blank && seen.get() == far;
        seen.set(seen.get() + usize::from(!blank || here));
        here
    };
    let parts = text::split(&line, &cut, false);
    match parts.as_slice() {
        [_, _] => parts,
        _ => vec![line],
    }
}

/// Where a line goes over to something else: behind so many letters.
fn turns(line: &str) -> Option<usize> {
    let count = |s: &str| s.chars().filter(|c| !c.is_whitespace()).count();
    // `JEL classification: Q57. Keywords: pigeons, monuments.`
    let known = words::lead_prefix(line).is_some() || words::head_prefix(line).is_some();
    let label = |at: usize| {
        let rest = &line[at..];
        let word = rest.split(':').next().unwrap_or_default();
        rest.len() > word.len()
            && word.split_whitespace().count() <= 4
            && words::lead(word).is_some()
    };
    if let Some((at, _)) = line
        .match_indices(". ")
        .find(|(at, _)| known && label(at + 2))
    {
        return Some(count(&line[..at + 1]));
    }
    // `Vera Lindholm, 12 Jan 2026`
    if let Some((name, date)) = line.split_once(", ") {
        if words::is_name(name) && name.contains(' ') && words::date(date).is_some() {
            return Some(count(&line[..name.len() + 1]));
        }
    }
    // `Ann Bee and Cid Dee (Received 3 June 2025)`
    let at = line.rfind(" (").filter(|_| line.ends_with(')'))?;
    (at > 0 && words::history(&line[at..]).is_some()).then(|| count(&line[..at]))
}

/// `收稿日期：…；基金项目：…；通信作者：…`: one line per label.
fn labelled(line: Inlines) -> Vec<Inlines> {
    // `Written by Ann Bee` on the left, the date on the right.
    let mut halves = text::split(&line, &|c| c == text::GAP, false);
    halves.retain(|h| !text::is_blank(h));
    if let [a, b] = halves.as_slice() {
        let date = |half: &Inlines| words::date(&plain(half)).is_some();
        let history = words::history(&plain(&line)).is_some();
        if date(a) != date(b) && !history {
            return halves.into_iter().map(|p| text::trim(p, &[])).collect();
        }
    }
    let plain_line = plain(&line);
    let has_math = line
        .iter()
        .any(|i| matches!(i, Inline::Math(_) | Inline::Ref { .. }));
    if let Some(far) = turns(&plain_line).filter(|_| !has_math) {
        return cut_behind(line, far)
            .into_iter()
            .map(|p| text::trim(p, &[',']))
            .collect();
    }
    let parts = text::split(&line, &|c| matches!(c, ';' | '；'), false);
    let word = |part: &Inlines| {
        let text = plain(part);
        let (word, _) = text.split_once([':', '：'])?;
        let known = words::lead(word).is_some()
            || words::head(word).is_some()
            || words::is_stage(word)
            || words::is_about_text(word)
            || words::says_corresponding(word) && word.chars().count() < 24;
        known.then(|| word.trim().to_string())
    };
    let all: Option<Vec<String>> = parts.iter().map(word).collect();
    match all {
        // A history stays together.
        Some(all) if all.len() > 1 && !all.iter().all(|w| words::is_stage(w)) => {
            parts.into_iter().map(|p| text::trim(p, &[])).collect()
        }
        _ => vec![line],
    }
}

/// The runs that are this line and nothing else, if marks do not hide them.
fn exact(line: &str, runs: &[Run]) -> Option<Range<usize>> {
    let bare = |s: &str| -> String { s.chars().filter(|c| !c.is_whitespace()).collect() };
    let whole = bare(line);
    (0..runs.len()).find_map(|from| {
        let mut rest = whole.as_str();
        let mut part = String::new();
        for (n, run) in runs[from..].iter().enumerate() {
            part.clear();
            part.extend(run.text.chars().filter(|c| !c.is_whitespace()));
            rest = rest.strip_prefix(part.as_str())?;
            if rest.is_empty() {
                return Some(from..from + n + 1);
            }
        }
        None
    })
}

/// The size and weight in which most of a line was set.
fn look(line: &str, runs: &[Run]) -> (f64, bool) {
    let runs = exact(line, runs).map_or(runs, |range| &runs[range]);
    let mut sizes: Vec<(f64, usize)> = Vec::new();
    let (mut bold, mut all) = (0, 0);
    for run in runs {
        let word = run.text.trim();
        if word.chars().count() < 2 && line.chars().count() > 3
            || !line.contains(word)
            || word.is_empty()
        {
            continue;
        }
        let weight = word.len();
        all += weight;
        if run.bold {
            bold += weight;
        }
        match sizes.iter_mut().find(|(s, _)| (*s - run.size).abs() < 0.05) {
            Some((_, w)) => *w += weight,
            None => sizes.push((run.size, weight)),
        }
    }
    let size = sizes
        .into_iter()
        .max_by_key(|(_, w)| *w)
        .map_or(0.0, |(s, _)| s);
    (size, bold * 2 > all)
}

/// Cuts a line where another run-in heading starts in the middle:
/// `JEL: D44. Keywords: auctions`.
pub fn split_leads(line: Inlines) -> Vec<Inlines> {
    let mut parts: Vec<Inlines> = vec![Vec::new()];
    for inline in line {
        // `*Keywords* sleep, snow    *Word count* 3204`
        let apart = matches!(inline, Inline::Strong(_))
            && parts.iter().flatten().any(|i| {
                matches!(i, Inline::Strong(b) if words::lead(&plain(b)).is_some())
            })
            && parts.last().is_some_and(|p| {
                matches!(p.last(), Some(Inline::Text(t)) if t.trim_end_matches(' ').ends_with(text::GAP))
            });
        let starts = match &inline {
            _ if apart => true,
            Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b) => {
                let text = plain(b);
                words::lead(&text).is_some()
                    || text.trim_end().ends_with(':') && words::is_about_text(&text)
            }
            _ => false,
        };
        // `2020 Mathematics Subject Classification` has its year in front.
        let filled = parts.last().is_some_and(|p| {
            plain(p)
                .chars()
                .any(|c| !c.is_whitespace() && !c.is_ascii_digit())
        });
        if starts && filled {
            parts.push(Vec::new());
        }
        if let Some(last) = parts.last_mut() {
            last.push(inline);
        }
    }
    parts
}

/// `Ann Bee · North College · ann@x.org`: somebody and all about him.
fn person_row(line: &Inlines, sure: bool) -> Option<Vec<Inlines>> {
    const MARKS: &[char] = &['·', '|', '•'];
    const DASHES: &[char] = &['–', '—'];
    let all = plain(line);
    if super::kinds::is_legend(&all) {
        return None;
    }
    let spaced = all.matches(" – ").count() + all.matches(" — ").count();
    let marks = match all.contains(MARKS) {
        true => MARKS,
        // `Ann Bee – North College – ann@x.org`
        false if spaced > 0 && all.matches(DASHES).count() == spaced => DASHES,
        // `Ann Bee #h(1fr) North College`
        false if text::split(line, &|c| c == text::GAP, false).len() > 1 => &[text::GAP],
        false => return None,
    };
    let parts: Vec<Inlines> = text::split(line, &|c| marks.contains(&c), false)
        .into_iter()
        .map(|p| text::trim(p, &[]))
        .filter(|p| !text::is_blank(p))
        .collect();
    let (first, rest) = parts.split_first()?;
    let one = people::persons(first);
    let named = matches!(one.as_slice(), [p] if words::is_name(&p.author.name));
    let about = rest
        .iter()
        .map(|p| plain(p))
        .any(|t| words::is_place(&t) || words::is_firm(&t) || t.contains('@'));
    let short = parts.iter().all(|p| tokens(&plain(p)).len() <= 16);
    let full = || plain(first).trim().contains(' ');
    let about = about || sure && !rest.is_empty() && full();
    // Several persons in one row are no such line.
    let gaps = marks == [text::GAP];
    let others = || rest.iter().map(|p| plain(p)).any(|t| words::is_name(&t));
    // `Ann Bee · Cid Dee — North College`
    let second = |t: String| {
        let name = t.split(" — ").next().and_then(|t| t.split(" – ").next());
        name.is_some_and(|n| n.len() < t.len() && n.contains(' ') && words::is_name(n))
    };
    if rest.iter().map(|p| plain(p)).any(second) {
        return None;
    }
    if gaps && (!full() || others()) {
        return None;
    }
    (named && about && short).then_some(parts)
}

/// Cuts `Contact: A. Bee · Manuscript of 21 April · 2,140 words`, where each
/// part tells something else.
fn split_roles(line: Inlines) -> Vec<Inlines> {
    const MARKS: &[char] = &['·', '|', '•'];
    let all = plain(&line);
    if !all.contains(MARKS) || lead(&Line::of(line.clone())).is_some() {
        return vec![line];
    }
    let parts = text::split(&line, &|c| MARKS.contains(&c), false);
    let parts: Vec<Inlines> = parts
        .into_iter()
        .map(|p| text::trim(p, &[]))
        .filter(|p| !text::is_blank(p))
        .collect();
    let texts: Vec<String> = parts.iter().map(|p| squeeze(&plain(p))).collect();
    let date = |t: &String| words::is_version(t) || words::history(t).is_some();
    let headed = |t: &String| {
        matches!(words::head_prefix(t), Some((words::Head::Contact, _))) && !t.contains('@')
    };
    let label = |t: &String| words::is_kind_of_text(t) || words::submission(t).is_some();
    // `WORKING PAPER · MIGRATION AND HOUSEHOLDS · No. 17` is one line.
    let series = |t: &String| {
        label(t) || t.contains(' ') && !t.chars().any(char::is_lowercase) || {
            let number = t.strip_prefix("No. ").or(t.strip_prefix("Nr. "));
            number.is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))
        }
    };
    let apart = texts.iter().any(|t| headed(t) || label(t)) || texts.iter().any(date);
    let apart = apart && !texts.iter().all(series);
    if texts.len() < 2 || !apart || texts.iter().all(date) || texts.iter().all(label) {
        return vec![line];
    }
    parts
}

/// Takes `Ann Bee, North College` apart into a cell with two lines.
fn housed(items: &mut Vec<Item>, at: usize, cells: &mut usize) -> bool {
    let free = items[at].cell.is_none();
    let Some(line) = items[at].line().filter(|l| l.heading.is_none() && free) else {
        return false;
    };
    let all = text::plain(&line.body);
    let Some((name, rest)) = all.split_once(", ") else {
        return false;
    };
    let full = words::is_name(name) && name.contains(' ') && !words::is_place(name);
    if !full || !(words::is_place(rest) || words::is_firm(rest)) || people::signed(&all).is_some() {
        return false;
    }
    *cells += 1;
    let halves = [0..name.len(), name.len() + 2..usize::MAX];
    let lines = halves.map(|r| Line {
        body: between(&line.body, r),
        ..line.clone()
    });
    let item = items.remove(at);
    for (n, line) in lines.into_iter().enumerate() {
        let mut item = item.clone();
        item.what = What::Line(line);
        item.cell = Some(*cells);
        item.row = Some(n == 0);
        items.insert(at + n, item);
    }
    true
}

/// Takes a line signed as in law reviews apart: the name with its notes, and
/// the town below it.
pub fn signatures(items: &mut Vec<Item>) {
    let mut cells = items.iter().filter_map(|i| i.cell).max().unwrap_or(0);
    let mut at = 0;
    while at < items.len() {
        let line = items[at].line().filter(|l| l.heading.is_none());
        let line = line.filter(|_| at > 0 && items[at].cell.is_none());
        let found = line.and_then(|l| Some((people::signed(&text::plain(&l.body))?, l.clone())));
        let Some((found, line)) = found else {
            at += 1;
            continue;
        };
        // The rows around `Cid Dee, independent scholar` have the same form.
        if found.len() == 1 && found[0].town.is_some() {
            let par = items[at].par;
            let mut next = at + 1;
            while next < items.len() && items[next].par == par && housed(items, next, &mut cells) {
                next += 2;
            }
            let mut above = at;
            while above > 1 && items[above - 1].par == par && housed(items, above - 1, &mut cells) {
                above -= 1;
                at += 1;
            }
        }
        let item = items.remove(at);
        let mut from = 0;
        // `Ann Bee, Lecturer, and Cid Dee, Dean, North College`: it is for all.
        let last = found.last().and_then(|one| one.town.clone());
        let alone = found.iter().filter(|one| one.town.is_some()).count() == 1;
        let house = |t: std::ops::Range<usize>| words::is_place(&text::plain(&line.body)[t]);
        let both = |t: &std::ops::Range<usize>| {
            let before = text::plain(&line.body)[..t.start].to_string();
            let word = before.rsplit(", ").next().unwrap_or_default();
            !word.is_empty() && people::of_both(word) == word
        };
        let shared = found.len() > 1 && alone && last.is_some_and(|t| both(&t) || house(t));
        for (n, one) in found.iter().enumerate() {
            cells += 1;
            let end = match found.get(n + 1) {
                Some(next) => next.name.start,
                None => usize::MAX,
            };
            let mut notes = Vec::new();
            for inline in between(&line.body, from..end) {
                if let Inline::Footnote { .. } = inline {
                    notes.push(inline);
                }
            }
            let mut name = between(&line.body, one.name.clone());
            name.retain(|i| !matches!(i, Inline::Footnote { .. }));
            for post in &one.posts {
                let mut said = between(&line.body, post.clone());
                said.push(Inline::Text(".".into()));
                name.push(Inline::Footnote {
                    body: vec![Block::Par(said)],
                    label: None,
                    number: None,
                    bare: false,
                });
            }
            name.extend(notes);
            let town = one.town.clone().map(|t| {
                let mut town = between(&line.body, t);
                town.retain(|i| !matches!(i, Inline::Footnote { .. }));
                town
            });
            let lines = [Some((name, false)), town.map(|t| (t, true))];
            for (body, town) in lines.into_iter().flatten() {
                let mut item = item.clone();
                item.what = What::Line(Line {
                    body,
                    ..line.clone()
                });
                // Without a town the line below may be the place of several.
                if (found.len() > 1 || one.town.is_some()) && !shared {
                    item.cell = Some(cells);
                    item.row = Some(!town);
                }
                item.town = town && !shared;
                items.insert(at, item);
                at += 1;
            }
            from = end;
        }
    }
}

/// `Prof. Dr. Ann Bee, LL.M., Cologne*`: the star at the end of the line is
/// for the person, not for the town.
pub fn late_marks(items: &mut [Item]) {
    for item in items.iter_mut().take(16) {
        let What::Line(line) = &mut item.what else {
            continue;
        };
        let all = text::plain(&line.body);
        let text = all.trim_end();
        let mark = text
            .rfind(|c: char| !people::is_symbol_char(c))
            .map_or(text.len(), |at| {
                at + text[at..].chars().next().map_or(0, char::len_utf8)
            });
        let (said, sign) = text.split_at(mark);
        if sign.is_empty() || said.contains(people::is_symbol_char) || said.len() > 160 {
            continue;
        }
        // The last comma is before the town.
        let Some((before, town)) = said.rsplit_once(", ") else {
            continue;
        };
        let town = town.trim();
        if !people::is_town(&town[people::of_both(town).len()..]) {
            continue;
        }
        let mut name = None;
        let mut from = 0;
        for part in before.split(", ") {
            let start = ["und ", "and ", "et ", "y ", "e "]
                .iter()
                .find_map(|w| part.strip_prefix(w))
                .unwrap_or(part);
            let whole = |t: &str| words::is_name(t) && t.contains(' ') && !words::is_place(t);
            let two = [" and ", " und ", " et ", " y ", " & "]
                .iter()
                .find_map(|w| start.split_once(w));
            let full = match two {
                Some((a, b)) => whole(a) && whole(b),
                None => whole(start),
            };
            if full {
                name = Some(from + part.len());
            }
            from += part.len() + 2;
        }
        let Some(at) = name else { continue };
        let mut body = between(&line.body, 0..at);
        body.push(Inline::Super(vec![Inline::Text(sign.to_string())]));
        body.extend(between(&line.body, at..mark));
        for inline in &line.body {
            if matches!(inline, Inline::Footnote { .. }) {
                body.push(inline.clone());
            }
        }
        line.body = body;
    }
}

/// The part of a line between two places in its plain text.
fn between(body: &[Inline], range: Range<usize>) -> Inlines {
    fn walk(body: &[Inline], at: &mut usize, range: &Range<usize>) -> Inlines {
        let mut out = Inlines::new();
        for inline in body {
            let mut inner = |b: &Inlines, wrap: fn(Inlines) -> Inline| {
                let part = walk(b, at, range);
                if !part.is_empty() {
                    out.push(wrap(part));
                }
            };
            match inline {
                Inline::Strong(b) => inner(b, Inline::Strong),
                Inline::Emph(b) => inner(b, Inline::Emph),
                Inline::SmallCaps(b) => inner(b, Inline::SmallCaps),
                Inline::Text(t) => {
                    let (start, end) = (*at, *at + t.len());
                    *at = end;
                    let (a, b) = (range.start.max(start), range.end.min(end));
                    if let Some(part) = (a < b).then(|| t.get(a - start..b - start)).flatten() {
                        out.push(Inline::Text(part.to_string()));
                    }
                }
                other => {
                    let start = *at;
                    *at += text::plain(std::slice::from_ref(other)).len();
                    if start >= range.start && *at <= range.end {
                        out.push(other.clone());
                    }
                }
            }
        }
        out
    }
    walk(body, &mut 0, &range)
}

/// The run-in heading at the start of a line, and the rest of the line.
pub fn lead(line: &Line) -> Option<(Lead, Inlines)> {
    let all = plain(&line.body);
    if let Some(lead) = words::lead(&all) {
        return Some((lead, Vec::new()));
    }
    // `*Abstract* We show`: the markup tells where the word ends.
    if let Some(Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b)) = line.body.first() {
        if let Some(lead) = words::lead(&plain(b)) {
            let rest = line.body[1..].to_vec();
            return Some((lead, trim_marks(rest)));
        }
    }
    let start = all.len() - all.trim_start().len();
    let shouted = || shouted_lead(&all[start..]);
    let (lead, len) = words::lead_prefix(&all[start..]).or_else(shouted)?;
    let mut rest = line.body.clone();
    text::trim_start(&mut rest, &[]);
    cut_start(&mut rest, len);
    Some((lead, trim_marks(rest)))
}

/// `KEYWORDS guilds; widows; credit`: only the capitals set the word apart.
fn shouted_lead(line: &str) -> Option<(Lead, usize)> {
    let mut end = 0;
    for word in line.split_inclusive(' ').take(3) {
        if word.chars().any(char::is_lowercase) || !word.contains(char::is_alphabetic) {
            break;
        }
        end += word.len();
        let rest = &line[end..];
        let list = rest.contains([',', ';', '·', '•', '|']) && rest.contains(char::is_lowercase);
        if list && words::lead(&line[..end]) == Some(Lead::Keywords) {
            return Some((Lead::Keywords, end));
        }
    }
    None
}

fn trim_marks(mut rest: Inlines) -> Inlines {
    text::trim_start(&mut rest, &['.', ':', '—', '–', '-', '\u{a0}', '\u{202f}']);
    rest
}

/// Removes the first `len` bytes of text, wherever the markup puts them.
pub fn cut_start(body: &mut Inlines, mut len: usize) -> usize {
    while len > 0 {
        let Some(first) = body.first_mut() else {
            break;
        };
        match first {
            Inline::Text(t) => {
                if t.len() > len {
                    let mut at = len;
                    while !t.is_char_boundary(at) {
                        at += 1;
                    }
                    t.drain(..at);
                    return 0;
                }
                len -= t.len();
            }
            Inline::Break | Inline::NoBreakSpace => len -= 1,
            Inline::Strong(b)
            | Inline::Emph(b)
            | Inline::SmallCaps(b)
            | Inline::Underline(b)
            | Inline::Overline(b)
            | Inline::Turned(_, b)
            | Inline::Colored(_, b) => {
                len = cut_start(b, len);
                if !b.is_empty() {
                    return len;
                }
            }
            _ => return 0,
        }
        body.remove(0);
    }
    len
}

/// The line in place of the names, and the empty form below it.
pub fn nobody(front: &mut ir::Front, items: &mut [Item]) {
    const FORM: &[&str] = &[
        "affiliation",
        "affiliations",
        "address",
        "email",
        "institution",
        "city",
        "country",
        "author",
        "authors",
        "s",
        "anonymous",
        "anonymized",
        "for",
        "review",
        "e",
        "mail",
    ];
    let mut found = false;
    let title = tokens(&text::plain_no_marks(&front.title)).join(" ");
    for item in items {
        let text = item.text();
        // `Anonymous Submission` may be the first line of the title.
        let of_title = title.contains(&tokens(&text).join(" ")) && title.contains(' ');
        let says = shown::says_anonymous(&text) && !of_title;
        if !item.used && item.line().is_some() && !found && says {
            let line = item.line().map(|l| l.body.clone());
            front.authors.push(shown::nobody(line));
            item.used = true;
            found = true;
        } else if found && !item.used && item.line().is_some() {
            // `Submission #142` is what reviewers go by.
            if tokens(&text).len() <= 6 && text.contains(|c: char| c.is_ascii_digit()) {
                front.unplaced.push(vec![Inline::Text(text)]);
                item.used = true;
                continue;
            }
            if !tokens(&text).iter().all(|w| FORM.contains(&w.as_str())) {
                break;
            }
            item.used = true;
        }
    }
}

/// The word of a run-in heading, without the `rest` of its line.
pub fn lead_word(line: &Line, rest: &[Inline]) -> String {
    let (all, rest) = (plain(&line.body), plain(rest));
    let word = all.trim_end().strip_suffix(rest.trim_end()).unwrap_or(&all);
    let marks = |c: char| c.is_whitespace() || matches!(c, '.' | ':' | '—' | '–' | '-');
    format!("{}.", squeeze(word.trim_matches(marks)))
}

/// Drops `Authors:` or `Address:` in front of what it announces.
pub fn without_head(body: &mut Inlines) {
    let line = plain(body);
    if let Some((_, len)) = words::head_prefix(&line) {
        let start = line.len() - line.trim_start().len();
        text::trim_start(body, &[]);
        cut_start(body, len - start);
        text::trim_start(body, &[]);
        return;
    }
    // `© 2026 г. А. Б. Орлов`
    if let Some(rest) = line.trim_start().strip_prefix('©') {
        let rest = rest.trim_start();
        let year = rest.chars().take_while(char::is_ascii_digit).count();
        let more = rest[year..].trim_start_matches([' ', '\u{a0}', ',']);
        let more = more.strip_prefix("г.").unwrap_or(more).trim_start();
        let len = line.trim_start().len() - more.len();
        text::trim_start(body, &[]);
        if year == 4 {
            cut_start(body, len);
            text::trim_start(body, &[]);
        }
        return;
    }
    // `By Jane Doe`, `Von Jan Moll`, `Written by Jane Doe`
    let bare = line.trim_start();
    let mut spaces = bare.match_indices(' ').map(|(i, _)| i);
    let two = spaces
        .nth(1)
        .map(|at| &bare[..at])
        .filter(|two| two.contains(' ') && words::head(two) == Some(words::Head::Names));
    let first = two.unwrap_or_else(|| bare.split(' ').next().unwrap_or_default());
    let next = line.trim_start()[first.len()..].trim_start();
    let small = ["di", "de", "av", "af", "door", "przez", "od", "van"].contains(&first);
    if (two.is_some()
        || small
        || ["by", "von", "par", "por"].contains(&first.to_lowercase().as_str())
        // `Door Jan de Wit`, but `Di Zhang`
        || ["Door", "Av", "Af", "Od", "Przez", "Di"].contains(&first)
            && next.split([',', '&']).next().is_some_and(|n| {
                n.split_whitespace().filter(|w| w.starts_with(char::is_uppercase)).count() > 1
            }))
        && next.starts_with(char::is_uppercase)
    {
        text::trim_start(body, &[]);
        cut_start(body, first.len() + 1);
        text::trim_start(body, &[]);
    }
}

/// Keywords below each other as one line.
pub fn keyword_text(mut line: Inlines, items: &[Item]) -> Inlines {
    for item in items {
        if !text::is_blank(&line) {
            line.push(Inline::Text(", ".into()));
        }
        match &item.what {
            What::Line(next) => line.extend(next.body.clone()),
            What::Block(block) => line.push(Inline::Text(squeeze(&text::block_text(block)))),
        }
    }
    line
}

/// The lines right above the abstract at `at` that give the title in its
/// language.
pub fn title_above(items: &[Item], at: usize, tags: &[Tag]) -> Option<Range<usize>> {
    let below = items.get(at)?.line()?;
    let is_title = |item: &Item| {
        item.line().is_some_and(|line| {
            let count = tokens(&item.text()).len();
            !item.used
                && (1..=40).contains(&count)
                && (line.bold || line.heading.is_some() || line.size > below.size + 0.5)
                && lead(line).is_none()
                && !item.text().contains('@')
        })
    };
    let end = items[..at].iter().enumerate().rposition(|(n, i)| {
        let people = match tags.get(n) {
            // `Lampes sous la pluie`, taken for a place for want of a better.
            Some(Tag::Place) => {
                let text = i.text();
                !is_title(i) || words::is_place(&text) || text.contains(',')
            }
            // `Bread Without Salt` looks like a name, but below the abstract
            // of those named above it is none.
            Some(Tag::Names) => {
                let words = tokens(&i.text());
                let mut people = items[..n]
                    .iter()
                    .zip(tags)
                    .filter(|(_, t)| **t == Tag::Names);
                let new = |(i, _): (&Item, &Tag)| {
                    let known = tokens(&i.text());
                    !words.iter().any(|w| known.contains(w))
                };
                let between = matches!(
                    n.checked_sub(1).and_then(|n| tags.get(n)),
                    Some(Tag::Abstract | Tag::Keywords)
                );
                let named = tags.iter().take(n).any(|t| *t == Tag::Names);
                !(is_title(i) && between && named && people.all(new))
            }
            Some(Tag::Contact | Tag::Codes) => true,
            Some(Tag::Label) => !is_title(i),
            _ => false,
        };
        !matches!(i.what, What::Block(Block::Rule)) && !people
    })?;
    let last = items.get(end).filter(|i| is_title(i))?;
    let above = items[..end].iter().rev();
    let more = above.take_while(|i| i.par == last.par && is_title(i));
    Some(end - more.count()..end + 1)
}

/// The title in another language, as the template was given it, unless it
/// stands over its abstract by now.
pub fn second_title(front: &mut ir::Front, items: &mut [Item], title: Inlines) {
    let own = layout::letters(&text::plain_no_marks(&title));
    let same = |line: &Inlines| layout::letters(&text::plain_no_marks(line)) == own;
    for item in items.iter_mut() {
        let text = layout::letters(&item.text());
        item.used |= text == own && !own.is_empty();
    }
    let over = front.abstract_.iter().any(|b| match b {
        Block::Par(line) => same(line),
        _ => false,
    });
    if over || own.is_empty() {
        return;
    }
    if same(&front.subtitle) {
        front.subtitle.clear();
    }
    front.translated = upright(&title);
}

/// Puts the title and the keywords in the language of a second abstract next
/// to it: the title in bold above, the keywords below.
pub fn translations(front: &mut ir::Front, items: &mut [Item], reading: &Reading) {
    let tags = &reading.tags[..items.len()];
    let mut other = Some(&reading.other_title).filter(|t| !t.is_empty());
    let leads: Vec<(usize, Lead, Inlines)> = items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| {
            let (what, rest) = lead(item.line()?)?;
            matches!(what, Lead::Abstract | Lead::Keywords).then_some((at, what, rest))
        })
        .collect();
    let main: Vec<Vec<String>> = front.keywords.iter().map(|k| text::words(k)).collect();
    let mut end = front.abstract_.len();
    let mut keywords = Vec::new();
    // From the end, so that the places before stay as they are.
    for (at, what, rest) in leads.into_iter().rev() {
        if what == Lead::Keywords {
            let stop = run_end(items, tags, at);
            let word = items[at].line().map(|l| lead_word(l, &rest));
            let line = text::trim(keyword_text(rest, &items[at + 1..stop]), &[]);
            let words = text::words(&line);
            let given = |k: &Vec<String>| k.is_empty() || words.windows(k.len()).any(|w| w == k);
            if !items[at].used && !words.is_empty() && !main.iter().all(given) {
                keywords.push((at..stop, word.unwrap_or_default(), line));
            }
            continue;
        }
        let mut start = text::words(&rest);
        if start.is_empty() {
            let next = items.get(at + 1).and_then(Item::line);
            start = next.map(|l| text::words(&l.body)).unwrap_or_default();
        }
        start.truncate(6);
        let place = front.abstract_[..end].iter().position(|b| {
            text::block_words(b)
                .windows(start.len().max(1))
                .any(|w| w == start)
        });
        // `Abstract. — The title in English. We show that …`
        let all = text::words(&rest);
        let mut inside = None;
        if place.is_none() {
            for (n, block) in front.abstract_[..end].iter().enumerate().skip(1) {
                let own: Vec<String> = text::block_words(block)
                    .into_iter()
                    .skip(1)
                    .take(6)
                    .collect();
                let at = all.windows(own.len().max(1)).position(|w| w == own);
                if let Some(from) = at.filter(|a| (3..=30).contains(a) && own.len() == 6) {
                    inside = Some((n, from));
                }
            }
        }
        let place = place.or(inside.map(|(n, _)| n));
        let Some(place) = place.filter(|p| *p > 0) else {
            // These belong to the paper's own language, or to nothing here.
            keywords.clear();
            continue;
        };
        for (used, word, line) in keywords.drain(..) {
            let mut body = vec![
                Inline::Strong(vec![Inline::Text(word)]),
                Inline::Text(" ".into()),
            ];
            body.extend(line);
            front.abstract_.insert(end, Block::Par(body));
            items[used].iter_mut().for_each(|i| i.used = true);
        }
        end = place;
        if let Some(title) = title_above(items, at, tags) {
            let mut line = Inlines::new();
            for item in &mut items[title] {
                item.used = true;
                if let What::Line(part) = &item.what {
                    if !line.is_empty() {
                        line.push(Inline::Text(" ".into()));
                    }
                    line.extend(text::unstyled(part.body.clone()));
                }
            }
            let line = vec![Inline::Strong(text::trim(line, &[]))];
            front.abstract_.insert(place, Block::Par(line));
        } else if let Some(title) = other.take() {
            let line = vec![Inline::Strong(title.clone())];
            front.abstract_.insert(place, Block::Par(line));
        } else if let Some((_, count)) = inside {
            let whole = plain(&rest);
            let end = whole
                .char_indices()
                .map(|(i, c)| i + c.len_utf8())
                .find(|&i| {
                    tokens(&whole[..i]).len() == count
                        && !whole[i..].starts_with(char::is_alphanumeric)
                });
            let title = squeeze(&whole[..end.unwrap_or(0)]);
            if !title.is_empty() {
                let line = vec![Inline::Strong(vec![Inline::Text(title)])];
                front.abstract_.insert(place, Block::Par(line));
            }
        }
    }
    // Without a text in that language there is no place for its title.
    if let Some(title) = other {
        front.translated = upright(title);
    }
}

/// A line that is all in italics is so only to set it off from another one.
pub fn upright(line: &Inlines) -> Inlines {
    fn leaves(line: &Inlines) -> Option<Inlines> {
        let mut out = Inlines::new();
        for inline in line {
            match inline {
                Inline::Emph(b) | Inline::Strong(b) => out.extend(b.iter().cloned()),
                Inline::Colored(_, b) => out.extend(leaves(b)?),
                Inline::Text(t) if t.contains(char::is_alphanumeric) => return None,
                Inline::Text(_) | Inline::Break | Inline::NoBreakSpace => out.push(inline.clone()),
                _ => return None,
            }
        }
        Some(out)
    }
    leaves(line).unwrap_or_else(|| line.clone())
}

/// The addresses in a line that has nothing else to say, `Contact: ann@x.org`.
pub fn contact(line: &Inlines) -> Option<Vec<String>> {
    let (mails, rest) = line_mails(line);
    (!mails.is_empty() && people::only_filler(&rest)).then_some(mails)
}

pub fn flush(body: &mut Inlines, out: &mut Vec<Block>) {
    let body = text::trim(std::mem::take(body), &[]);
    if !text::is_blank(&body) {
        out.push(Block::Par(body));
    }
}

/// Text in front of an affiliation: `1 University`, `a) Institute`, `* note`.
pub fn leading_mark(line: &str) -> (Option<String>, String) {
    let line = line.trim_start();
    let head: String = line
        .chars()
        .take_while(|c| !c.is_whitespace() && !matches!(c, ')' | '.' | ':' | ']'))
        .take(4)
        .collect();
    let typed: String = line.chars().map_while(people::unscript).collect();
    if !typed.is_empty() {
        let rest = line.trim_start_matches(|c| people::unscript(c).is_some());
        return (Some(typed), rest.trim_start().to_string());
    }
    let bare = head.trim_start_matches(['(', '[']);
    let rest = line[head.len()..].trim_start_matches([')', '.', ':', ']', ' ', '\u{a0}']);
    let number = !bare.is_empty() && bare.len() <= 2 && bare.chars().all(|c| c.is_ascii_digit());
    let letter = bare.len() == 1
        && bare.chars().all(|c| c.is_ascii_lowercase())
        && (line[head.len()..].starts_with([')', ']'])
            // Not `b.dee@x.org`.
            || line[head.len()..].starts_with(". "));
    let symbol = bare.chars().next().is_some_and(people::is_symbol_char);
    if (number || letter) && !rest.is_empty() {
        return (Some(bare.to_string()), rest.to_string());
    }
    if symbol {
        let len: usize = line
            .chars()
            .take_while(|c| people::is_symbol_char(*c))
            .map(char::len_utf8)
            .sum();
        let marks = people::marks_of(&line[..len]);
        return (
            marks.into_iter().next(),
            line[len..].trim_start().to_string(),
        );
    }
    (None, line.to_string())
}

/// `¹ North University, ² South College` with real superscripts.
fn typed_marks(text: &str) -> Inlines {
    let mut out = Inlines::new();
    let mut plain = String::new();
    let mut mark = String::new();
    for c in text.chars() {
        match people::unscript(c) {
            // Not the one in `m²`.
            Some(digit) if !mark.is_empty() || !plain.ends_with(char::is_alphanumeric) => {
                mark.push(digit);
            }
            _ => {
                if !mark.is_empty() {
                    if !plain.is_empty() {
                        out.push(Inline::Text(std::mem::take(&mut plain)));
                    }
                    let mark = std::mem::take(&mut mark);
                    out.push(Inline::Super(vec![Inline::Text(mark)]));
                }
                plain.push(c);
            }
        }
    }
    if !plain.is_empty() {
        out.push(Inline::Text(plain));
    }
    out
}

/// `1. North University; 2. South College`, or all in brackets, with the
/// numbers raised.
fn counted(body: &Inlines) -> Option<Inlines> {
    // `1. North College；2. South College`, where the first number was read
    // as that of a list.
    if let [Inline::Super(b), Inline::Text(rest)] = body.as_slice() {
        if squeeze(&plain(b)) == "1" && rest.contains("2") {
            let whole = vec![Inline::Text(format!("1. {}", rest.trim_start()))];
            return counted(&whole).filter(|parts| parts.len() > 2);
        }
    }
    // `(1) North College`, whatever comes behind.
    if let [Inline::Text(line), rest @ ..] = body.as_slice() {
        let mark = line
            .trim_start()
            .strip_prefix('(')
            .and_then(|l| l.split_once(") "));
        let fits =
            |m: &str| m.parse::<u8>().is_ok() || m.len() == 1 && m.contains(char::is_alphabetic);
        if let Some((mark, place)) = mark.filter(|(m, p)| fits(m) && p.trim().len() > 2) {
            let mut out = vec![Inline::Super(vec![Inline::Text(mark.to_string())])];
            out.push(Inline::Text(place.to_string()));
            out.extend(rest.iter().cloned());
            return Some(out);
        }
    }
    let [Inline::Text(line)] = body.as_slice() else {
        return None;
    };
    let line = line.trim();
    let line = match line.strip_prefix(['(', '（']) {
        Some(rest) if rest.starts_with(|c: char| c.is_ascii_digit()) => {
            rest.trim_end_matches([')', '）'])
        }
        _ => line,
    };
    let mut out = Inlines::new();
    let mut rest = line;
    let mut next = 1;
    while let Some(after) = rest.strip_prefix(&next.to_string()) {
        let after = after.trim_start_matches(['.', ')', ':', ' ', '\u{a0}']);
        next += 1;
        // The next number comes behind a mark.
        let end = [';', ',', '.', '；']
            .iter()
            .filter_map(|m| {
                let at = after.find(&format!("{m} {next}"))?;
                let behind = after[at + m.len_utf8() + 1 + next.to_string().len()..]
                    .chars()
                    .next()?;
                (!behind.is_ascii_digit()).then_some((at, at + m.len_utf8() + 1))
            })
            .chain(['；', '，', '。'].iter().filter_map(|m| {
                // `；2. 南湖` without a space.
                let at = after.find(&format!("{m}{next}."))?;
                Some((at, at + m.len_utf8()))
            }))
            .min();
        let mark = Inline::Super(vec![Inline::Text((next - 1).to_string())]);
        let (at, from) = end.unwrap_or((after.len(), after.len()));
        out.push(mark);
        out.push(Inline::Text(after[..at].to_string()));
        rest = &after[from..];
        if rest.is_empty() {
            break;
        }
    }
    (next > 2 && rest.is_empty()).then_some(out).or_else(|| {
        // One of several lines in brackets.
        (next == 2 && line != body_text(body)).then(|| vec![Inline::Text(line.to_string())])
    })
}

/// A number or a sign, alone.
fn is_bare_mark(text: &str) -> bool {
    let text = text.trim();
    people::is_symbol(text)
        || (1..=2).contains(&text.len()) && text.chars().all(|c| c.is_ascii_digit())
}

fn body_text(body: &Inlines) -> String {
    plain(body).trim().to_string()
}

/// Cuts a line at its superscripts: `¹ X, ² Y` gives two marked entries.
pub fn marked_parts(body: &Inlines) -> Vec<(Option<String>, Inlines)> {
    let mut out: Vec<(Option<String>, Inlines)> = Vec::new();
    // An address line is often all in italics.
    let set = body
        .iter()
        .any(|i| matches!(i, Inline::Strong(b) if is_bare_mark(&plain(b))));
    let body = if set {
        body.clone()
    } else {
        text::unstyled(text::trim(body.clone(), &[]))
    };
    let body = counted(&body).unwrap_or(body);
    // `#super[$dagger$]`, `$""^dagger$`
    let body = body.into_iter().map(|inline| match &inline {
        Inline::Super(b) => match b.as_slice() {
            [Inline::Math(tex)] => Inline::Super(vec![Inline::Text(people::math_mark(tex))]),
            _ => inline,
        },
        Inline::Math(tex) => match people::raised(tex) {
            Some(mark) => Inline::Super(vec![Inline::Text(mark)]),
            None => inline,
        },
        _ => inline,
    });
    let body = body.flat_map(|inline| match inline {
        Inline::Text(t) => typed_marks(&t),
        other => vec![other],
    });
    // `* Equal contribution. † Corresponding author.`
    let body = body.flat_map(|inline| match inline {
        Inline::Text(t) => symbols(&t),
        other => vec![other],
    });
    for inline in body {
        match &inline {
            Inline::Super(b) => {
                let mark = squeeze(&plain(b));
                if mark.chars().count() <= 3 {
                    out.push((Some(people::marks_of(&mark).join(",")), Vec::new()));
                    continue;
                }
            }
            // `**1** North College **2** South College`
            Inline::Strong(b) if is_bare_mark(&plain(b)) => {
                out.push((
                    Some(people::marks_of(&squeeze(&plain(b))).join(",")),
                    Vec::new(),
                ));
                continue;
            }
            Inline::Emph(b) | Inline::Strong(b)
                if matches!(b.first(), Some(Inline::Super(_))) && b.len() > 1 =>
            {
                out.extend(marked_parts(b));
                continue;
            }
            _ => {}
        }
        match out.last_mut() {
            Some((_, part)) => part.push(inline),
            None => out.push((None, vec![inline])),
        }
    }
    let mut out: Vec<_> = out
        .into_iter()
        .map(|(mark, part)| (mark, text::trim(part, &[',', ';', '•', '·', '|'])))
        .filter(|(_, part)| !text::is_blank(part))
        .collect();
    // `ᵃNorth College; and ᵇSouth College`
    let last = out.len().saturating_sub(1);
    for (_, part) in &mut out[..last] {
        if let Some(Inline::Text(t)) = part.last_mut() {
            if let Some(rest) = t.strip_suffix(" and").or(t.strip_suffix(" und")) {
                *t = rest.trim_end_matches([',', ';', ' ']).to_string();
            }
        }
    }
    if let [(mark @ None, part)] = out.as_mut_slice() {
        // The mark is plain text.
        let line = plain(part);
        let (found, rest) = leading_mark(&line);
        if found.is_some() {
            *mark = found;
            cut_start(part, line.len() - rest.len());
        }
    }
    out
}

/// Symbols that open a sentence become marks.
fn symbols(text: &str) -> Inlines {
    let mut out = Inlines::new();
    let mut from = 0;
    for (at, c) in text.char_indices() {
        if at < from || !people::is_symbol_char(c) {
            continue;
        }
        let before = text[from..at].trim_end();
        let opens = before.is_empty() || before.ends_with(['.', ';', ',']) && before.len() > 2;
        // `**` is one mark.
        let after = text[at..].trim_start_matches(c);
        let mark = &text[at..text.len() - after.len()];
        if opens && after.trim_start().starts_with(char::is_alphabetic) {
            out.push(Inline::Text(text[from..at].to_string()));
            out.push(Inline::Super(vec![Inline::Text(mark.to_string())]));
            from = at + mark.len();
        }
    }
    out.push(Inline::Text(text[from..].to_string()));
    out
}

/// Lines that hold nothing but affiliations.
pub fn affiliation_lines(people: &mut People, lines: Vec<Inlines>) {
    let mut open: Vec<String> = Vec::new();
    let marked = lines
        .iter()
        .any(|l| marked_parts(l).iter().any(|(m, _)| m.is_some()));
    for line in lines {
        let text = squeeze(&plain(&line));
        if words::orcids(&text).next().is_some() && !words::is_place(&text) {
            people.later.push(text);
            continue;
        }
        for (mark, part) in marked_parts(&line) {
            let text = squeeze(&plain(&part));
            match mark {
                Some(mark) => {
                    people.affiliation(words::affiliation(&text), vec![mark]);
                }
                None if marked => {
                    people.affiliation(words::affiliation(&text), Vec::new());
                }
                None => open.push(text.trim_end_matches(',').to_string()),
            }
        }
    }
    if !open.is_empty() {
        people.affiliation(words::affiliation(&open.join(", ")), Vec::new());
    }
}

/// Joins affiliations that turned out equal.
pub fn merge_same(people: &mut People) {
    let mut kept: Vec<usize> = Vec::new();
    let mut map = Vec::new();
    for (i, a) in people.affiliations.iter().enumerate() {
        let same = kept
            .iter()
            .position(|&k| people.affiliations[k] == *a && people.ids[k] == people.ids[i]);
        map.push(same.unwrap_or(kept.len()));
        if same.is_none() {
            kept.push(i);
        }
    }
    people.affiliations = kept
        .iter()
        .map(|&i| people.affiliations[i].clone())
        .collect();
    people.ids = kept.iter().map(|&i| people.ids[i].clone()).collect();
    for person in &mut people.persons {
        let mut list: Vec<usize> = Vec::new();
        for a in &person.author.affiliations {
            if let Some(&a) = map.get(*a) {
                if !list.contains(&a) {
                    list.push(a);
                }
            }
        }
        person.author.affiliations = list;
    }
    for (_, a) in &mut people.groups {
        *a = map.get(*a).copied().unwrap_or(0);
    }
    let mut seen = Vec::new();
    people.groups.retain(|g| {
        let new = !seen.contains(g);
        seen.push(g.clone());
        new
    });
}

/// `(e-mail: )`: brackets that lost what was in them.
pub fn without_empty(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some((before, inside, after)) = rest.split_once('(').and_then(|(before, more)| {
        let (inside, after) = more.split_once(')')?;
        Some((before, inside, after))
    }) {
        out.push_str(before);
        // `(A.B.)` behind an address says whose it is.
        let initials = inside.len() <= 12
            && inside.contains('.')
            && inside
                .chars()
                .all(|c| c.is_uppercase() || matches!(c, '.' | '-' | ' ' | ','));
        if !initials && !people::only_filler(inside) {
            out.push_str(&format!("({inside})"));
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// E-mail addresses in a line, in links or as text, and the rest of it.
pub fn line_mails(body: &[Inline]) -> (Vec<String>, String) {
    let mut found = Vec::new();
    let mut rest = String::new();
    for inline in body {
        match inline {
            Inline::Link { url, body } if url.starts_with("mailto:") => {
                found.push(url.trim_start_matches("mailto:").to_string());
                let text = plain(body);
                if !text.contains('@') {
                    rest.push_str(&text);
                }
            }
            Inline::Emph(b) | Inline::Strong(b) | Inline::Colored(_, b) => {
                let (mails, text) = line_mails(b);
                found.extend(mails);
                rest.push_str(&text);
            }
            other => {
                let (mails, text) = words::emails(&plain(std::slice::from_ref(other)));
                found.extend(mails);
                rest.push_str(&text);
            }
        }
    }
    if !found.is_empty() {
        rest = without_empty(&rest);
        // `South College. E-mail: ` without what followed.
        let end = rest.trim_end_matches(|c: char| !c.is_alphanumeric() && c != ')');
        let lower = end.to_lowercase();
        let word = [
            "e-mails",
            "e-mails",
            "e-mail",
            "emails",
            "email",
            "electronic mail",
            "courriel",
            "correo electrónico",
        ];
        if let Some(word) = word.iter().find(|w| lower.ends_with(*w)) {
            if lower.len() == end.len() && end.len() > word.len() {
                rest = end[..end.len() - word.len()]
                    .trim_end_matches(|c: char| c.is_whitespace() || ".,;(–—-".contains(c))
                    .to_string();
            }
        }
    }
    (found, rest)
}

/// A line like `* Contact author: a@b.org`, wherever it stands, if somebody
/// carries its mark. Returns whether it was used.
pub fn marked_contact(people: &mut People, line: &Line, mails: &mut Vec<Mails>) -> bool {
    let parts = marked_parts(&line.body);
    let [(Some(mark), part)] = parts.as_slice() else {
        return false;
    };
    let carried = people.persons.iter().any(|p| p.marks.contains(mark));
    // With a mark, a whole sentence may say it.
    let (found, rest) = line_mails(part);
    let says = !found.is_empty() && words::says_corresponding(&rest);
    if !carried || !people::is_symbol(mark) || !(says || contact(part).is_some()) {
        return false;
    }
    marked(people, Some(mark.clone()), part.clone(), mails)
}

/// An entry with a mark: an affiliation, or a note on the authors who carry
/// the mark. Returns false if it is neither.
pub fn marked(
    people: &mut People,
    mark: Option<String>,
    part: Inlines,
    mails: &mut Vec<Mails>,
) -> bool {
    // `² South College. Correspondence to: Ann Bee <ann@x.org>`
    let whole = squeeze(&plain(&part));
    // `… University (Corresponding Author: ann@x.org)`
    if let (Some(sign), Some((before, inside))) = (&mark, whole.rsplit_once(" (")) {
        let (found, said) = words::emails(inside.trim_end_matches([')', '.']));
        let said = said.trim_matches(|c: char| !c.is_alphanumeric());
        let short = inside.ends_with(')') && text::count(said) <= 3;
        let who: Vec<usize> = (0..people.persons.len())
            .filter(|&i| people.persons[i].marks.contains(sign))
            .collect();
        if let ([mail], [one], true, true) = (
            found.as_slice(),
            who.as_slice(),
            short,
            words::is_place(before),
        ) {
            let author = &mut people.persons[*one].author;
            author.email = Some(mail.clone());
            author.corresponding |= words::says_corresponding(said);
            let place = vec![Inline::Text(before.to_string())];
            let done = marked(people, mark.clone(), place, mails);
            let known = words::says_corresponding(said) || words::head(said).is_some();
            if !known && !said.is_empty() {
                note(people, &(*one..*one + 1), said);
            }
            return done;
        }
    }
    let ends = words::sentences(&whole);
    let ends = ends
        .iter()
        .skip(1)
        .map(|s| s.as_ptr() as usize - whole.as_ptr() as usize);
    let more = ends.map(|at| whole[..at].trim_end().len() - 1).find(|&at| {
        (words::is_place(&whole[..at])
            || words::is_plain_talk(&whole[..at]) && whole[at..].contains('@'))
            && !words::says_corresponding(&whole[..at])
            && words::says_corresponding(&whole[at..])
    });
    if let (Some(at), true) = (more, mark.is_some()) {
        let mut contact = part.clone();
        let start: String = whole[at + 2..].chars().take(12).collect();
        cut_start(&mut contact, plain(&part).find(&start).unwrap_or(at + 2));
        let place = vec![Inline::Text(whole[..at].to_string())];
        return marked(people, mark, place, mails)
            & super::reader::write_to(people, &contact, mails);
    }
    let (found, rest) = line_mails(&part);
    let rest = squeeze(&rest);
    let mut bare = rest
        .trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '.'))
        .to_string();
    // `Hove, U.K.` keeps its last dot.
    let short = bare.rsplit(' ').next().is_some_and(|w| w.contains('.'));
    if short && rest.contains(&format!("{bare}.")) && !bare.contains('@') {
        bare.push('.');
    }
    let Some(mark) = mark else {
        return false;
    };
    let mark = mark.replace('∗', "*");
    let carries = |p: &people::Person| p.marks.contains(&mark);
    let who: Vec<usize> = (0..people.persons.len())
        .filter(|&i| carries(&people.persons[i]))
        .collect();
    // `¹ North College. ORCID: 0000-…`
    let (rest, bare) = match (words::orcid(&bare), who.as_slice()) {
        (Some(id), &[one]) => {
            let mut left = bare.replace(&id, "");
            for word in [
                "https://orcid.org/",
                "orcid.org/",
                "ORCID iD",
                "ORCID",
                "ORCiD",
                "Orcid",
            ] {
                left = left.replace(word, "");
            }
            let left = without_empty(&left);
            let left = left
                .trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '.'))
                .to_string();
            people.persons[one].author.orcid.get_or_insert(id);
            if left.is_empty() {
                return true;
            }
            (left.clone(), left)
        }
        _ => (rest, bare),
    };
    let equal = words::says_equal(&bare);
    let only = !found.is_empty() && (bare.is_empty() || people::only_filler(&bare));
    // A mark that only leads to an address says whom to write to.
    let corr = words::says_corresponding(&bare)
        || only && people::is_symbol(&mark) && who.len() < people.persons.len().max(2);
    // `³ A list of members is at the end of the paper` tells no address.
    let told = !words::is_place(&bare) && words::is_plain_talk(&bare) && tokens(&bare).len() > 4;
    let status = words::is_status(&bare) || told;
    // `‡ Global Shake Network, Geneva, Switzerland`
    let lodged = words::is_place(&bare) || super::tags::ends_in_country(&bare);
    // `* Lecturer, North College. I thank …`: a note with a place in it.
    let parts = words::sentences(&bare);
    // `North College (grant NC-2020-11)` is where somebody works.
    let tells = |s: &&str| {
        let outer = s.split(" (").next().unwrap_or(s);
        words::tells(s) && !(s.ends_with(')') && words::is_place(outer) && !words::tells(outer))
    };
    let talks = !corr && !equal && (parts.iter().any(tells) || words::is_vita(&bare));
    if let (true, &[one], true) = (talks, who.as_slice(), found.is_empty()) {
        let person = &mut people.persons[one];
        person.marks.retain(|m| *m != mark);
        match &mut person.author.note {
            Some(old) => old.push(Inline::Text(format!(" {rest}"))),
            slot => *slot = Some(vec![Inline::Text(rest)]),
        }
        return true;
    }
    if corr || equal || status || people::is_symbol(&mark) && !lodged {
        for &i in &who {
            people.persons[i].author.corresponding |= corr;
            people.persons[i].author.equal_contribution |= equal;
            if let ([one], [mail]) = (who.as_slice(), found.as_slice()) {
                people.persons[*one].author.email = Some(mail.clone());
            }
        }
        if who.is_empty() {
            corresponding(people, &found);
        }
        if who.len() != 1 || found.len() != 1 {
            mails.push(Mails::anybody(found));
        }
        people.spent.push(mark);
        if equal {
            // `Equal contribution. Order decided by lot.`
            let more: Vec<&str> = words::sentences(&bare)
                .into_iter()
                .filter(|s| !words::says_equal(s) && !people::only_filler(s))
                .collect();
            if more.is_empty() || who.is_empty() {
                return more.is_empty();
            }
            let line = more.join(". ");
            let slot = &mut people.persons[who[0]].author.note;
            if slot.is_none() {
                *slot = Some(vec![Inline::Text(line)]);
            }
            return true;
        }
        if corr || bare.is_empty() || people::only_filler(&bare) {
            return only || tokens(&bare).len() <= 4;
        }
        for &i in &who {
            if people.persons[i].author.note.is_none() {
                people.persons[i].author.note = Some(vec![Inline::Text(rest.clone())]);
            }
        }
        return !who.is_empty();
    }
    // `ᵃ⁾ Electronic mail: ann@x.org`
    if bare.is_empty() || only {
        match (who.as_slice(), found.as_slice()) {
            (&[one], [mail]) => people.persons[one].author.email = Some(mail.clone()),
            _ => mails.push(Mails::anybody(found)),
        }
        if only {
            people.spent.push(mark);
        }
        return true;
    }
    // `J. Doe is with X University`, as IEEE authors write it.
    if let Some((names, place)) = words::is_with(&bare) {
        let a = people.affiliation(words::affiliation(place), Vec::new());
        for person in &mut people.persons {
            if words::mentions(names, &person.author.name) {
                person.author.affiliations.push(a);
            }
            person.marks.retain(|m| *m != mark);
        }
        mails.push(Mails::anybody(found));
        return true;
    }
    let a = people.affiliation(words::affiliation(&bare), vec![mark]);
    if !found.is_empty() {
        // Everyone at this place, matched by name.
        people.link_only(a);
        let open = people.mails(found, Some(a));
        if !open.is_empty() {
            mails.push(Mails::anybody(open));
        }
    }
    true
}

pub fn corresponding(people: &mut People, mails: &[String]) {
    let mut one = People {
        persons: people.persons.clone(),
        ..Default::default()
    };
    for person in &mut one.persons {
        person.author.email = None;
    }
    one.mails(mails.to_vec(), None);
    for (person, probe) in people.persons.iter_mut().zip(one.persons) {
        if probe.author.email.is_some() {
            person.author.corresponding = true;
        }
    }
}

/// Keeps a remark with the only author it can belong to.
pub fn note(people: &mut People, group: &std::ops::Range<usize>, text: &str) -> bool {
    if group.len() != 1 {
        return false;
    }
    let person = &mut people.persons[group.start];
    let line = vec![Inline::Text(text.to_string())];
    match &mut person.author.note {
        Some(old) => {
            old.push(Inline::Text(", ".into()));
            old.extend(line);
        }
        slot => *slot = Some(line),
    }
    true
}
