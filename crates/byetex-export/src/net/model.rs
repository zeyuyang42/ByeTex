//! The words of the neutral model, in its own order, each with the place it
//! has there.

use crate::ir::{self, Block, Inline, Inlines, Paper, Step};

/// Which part of the model a line is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    Front,
    Body,
    /// Said to the author in a warning.
    Told,
}

/// A run of text with no paragraph inside it.
#[derive(Debug, Clone)]
pub struct Line {
    pub place: Where,
    /// The way to its block: which list of blocks, of those that the block
    /// before has, and the place in that list. See [`children`].
    pub path: Vec<(usize, usize)>,
    /// Words that a class or a style may print another way or not at all.
    /// Nobody misses them, but they account for words on the page.
    pub soft: bool,
    pub text: String,
}

pub fn lines(paper: &Paper) -> Vec<Line> {
    let mut walk = Walk {
        paper,
        out: Vec::new(),
        path: Vec::new(),
        place: Where::Front,
        extra: String::new(),
    };
    walk.front(&paper.front);
    walk.place = Where::Body;
    walk.blocks(0, &paper.body);
    for part in &paper.math_parts {
        walk.line(part, true);
    }
    walk.out
}

/// Stands for a list of blocks in a footnote.
pub const NOTE: usize = usize::MAX;

/// The lists of blocks in a block, in the order in which [`lines`] has them.
pub fn children(block: &mut Block) -> Vec<&mut Vec<Block>> {
    match block {
        Block::List(list) => list.items.iter_mut().map(|i| &mut i.body).collect(),
        Block::Terms(items) | Block::Pairs(items) => {
            items.iter_mut().map(|(_, body)| body).collect()
        }
        Block::Quote { body, .. } | Block::Align(_, body) | Block::Boxed(body) => vec![body],
        Block::Figure(figure) => std::iter::once(&mut figure.body)
            .chain(figure.panels.iter_mut().map(|p| &mut p.body))
            .collect(),
        Block::Table(table) => {
            let cells = table.rows.iter_mut().flat_map(|r| &mut r.cells);
            cells.map(|c| &mut c.body).collect()
        }
        Block::Grid(grid) => grid.cells.iter_mut().map(|c| &mut c.body).collect(),
        Block::Theorem(theorem) => vec![&mut theorem.body],
        _ => Vec::new(),
    }
}

struct Walk<'a> {
    paper: &'a Paper,
    out: Vec<Line>,
    path: Vec<(usize, usize)>,
    place: Where,
    /// Soft words met inside a line.
    extra: String,
}

impl Walk<'_> {
    fn push(&mut self, text: String, soft: bool) {
        if text.chars().any(char::is_alphanumeric) {
            self.out.push(Line {
                place: self.place,
                path: self.path.clone(),
                soft,
                text,
            });
        }
    }

    fn front(&mut self, front: &ir::Front) {
        self.line(&front.title, false);
        self.line(&front.subtitle, false);
        self.line(&front.translated, false);
        for author in &front.authors {
            self.push(author.name.clone(), true);
            for more in [&author.email, &author.orcid, &author.url] {
                self.push(more.clone().unwrap_or_default(), true);
            }
            if let Some(note) = &author.note {
                self.line(note, true);
            }
        }
        for a in &front.affiliations {
            let parts = [
                &a.department,
                &Some(a.institution.clone()),
                &a.address,
                &a.city,
                &a.region,
                &a.postcode,
                &a.country,
            ];
            let all: Vec<&str> = parts.into_iter().flatten().map(String::as_str).collect();
            self.push(all.join(" "), true);
        }
        self.blocks(0, &front.abstract_);
        for line in front.keywords.iter().chain([&front.date]) {
            self.line(line, true);
        }
        for line in front.thanks.iter().chain(&front.unplaced) {
            self.line(line, false);
        }
        for h in &front.history {
            self.push(format!("{} {}", h.word, h.date), true);
        }
        for text in front.asides.iter().chain(&front.lines) {
            self.push(text.clone(), true);
        }
        for text in &front.page {
            if crate::lower::front::says_where(front, text) {
                self.push(text.clone(), true);
            }
        }
        let w = &front.wording;
        for text in [&w.keywords, &w.corresponding, &w.equal]
            .into_iter()
            .flatten()
        {
            self.push(text.clone(), true);
        }
        if let Some(e) = &front.event {
            for text in [
                &e.name, &e.short, &e.date, &e.place, &e.year, &e.doi, &e.isbn, &e.journal,
            ] {
                self.push(text.clone(), true);
            }
        }
        self.place = Where::Told;
        for warning in &self.paper.warnings {
            self.push(warning.clone(), true);
        }
    }

    fn blocks(&mut self, list: usize, blocks: &[Block]) {
        for (index, block) in blocks.iter().enumerate() {
            self.path.push((list, index));
            self.block(block);
            self.path.pop();
        }
    }

    fn block(&mut self, block: &Block) {
        match block {
            Block::Heading { body, count, .. } => {
                let number: Vec<String> = count.iter().map(u64::to_string).collect();
                self.push(number.join("."), true);
                self.line(body, false);
            }
            Block::Par(body) => self.line(body, false),
            Block::List(list) => {
                for (i, item) in list.items.iter().enumerate() {
                    self.push(item.mark.clone().unwrap_or_default(), true);
                    self.blocks(i, &item.body);
                }
            }
            Block::Terms(items) | Block::Pairs(items) => {
                for (i, (term, body)) in items.iter().enumerate() {
                    self.line(term, false);
                    self.blocks(i, body);
                }
            }
            Block::Quote { body, attribution } => {
                self.blocks(0, body);
                if let Some(who) = attribution {
                    self.line(who, false);
                }
            }
            Block::Code { text, title, .. } => {
                self.push(title.clone().unwrap_or_default(), true);
                self.push(text.clone(), false);
            }
            Block::Equation(equation) => {
                self.push(equation.number.clone().unwrap_or_default(), true);
                for row in &equation.rows {
                    self.push(maths(&row.tex), true);
                    let more = [&row.number, &row.tag].into_iter().flatten();
                    let more: Vec<String> = more.cloned().collect();
                    self.push(more.join(" "), true);
                }
            }
            Block::Figure(figure) => {
                self.blocks(0, &figure.body);
                for (i, panel) in figure.panels.iter().enumerate() {
                    self.blocks(i + 1, &panel.body);
                    if let Some(caption) = &panel.caption {
                        self.line(caption, false);
                    }
                }
                self.push(figure.word.clone(), true);
                if let Some(caption) = &figure.caption {
                    self.line(caption, false);
                }
            }
            Block::Table(table) => {
                for (i, cell) in table.rows.iter().flat_map(|r| &r.cells).enumerate() {
                    self.blocks(i, &cell.body);
                }
            }
            Block::Graphic(graphic) => self.graphic(graphic),
            Block::Grid(grid) => {
                for (i, cell) in grid.cells.iter().enumerate() {
                    self.blocks(i, &cell.body);
                }
            }
            Block::Theorem(theorem) => {
                let number = theorem.number.as_deref().unwrap_or_default();
                self.push(format!("{} {number}", theorem.word), true);
                if let Some(name) = &theorem.name {
                    self.line(name, false);
                }
                self.blocks(0, &theorem.body);
            }
            Block::Algorithm(algorithm) => {
                if let Some(caption) = &algorithm.caption {
                    self.line(caption, false);
                }
                for line in &algorithm.lines {
                    if let Some(words) = step(&line.step) {
                        self.push(words, true);
                    }
                    if let Step::Routine(_, name) = &line.step {
                        self.line(name, false);
                    }
                    self.line(&line.body, false);
                    if let Some(aside) = &line.aside {
                        self.line(aside, false);
                    }
                }
            }
            Block::Align(_, body) | Block::Boxed(body) => self.blocks(0, body),
            Block::Bibliography { title } => {
                if let Some(title) = title {
                    self.line(title, true);
                }
                for file in &self.paper.bib {
                    self.push(file.text.clone(), true);
                }
            }
            Block::References(items) => {
                for item in items {
                    if let Some(title) = &item.title {
                        self.line(title, true);
                    }
                    self.push(item.label.clone().unwrap_or_default(), true);
                    self.line(&item.body, false);
                }
            }
            Block::AppendixStart
            | Block::AppendixWord(_)
            | Block::Series(_)
            | Block::Rule
            | Block::PageBreak => {}
        }
    }

    fn graphic(&mut self, graphic: &ir::Graphic) {
        if let Some(asset) = self.paper.assets.get(graphic.asset) {
            self.push(asset.words.clone(), true);
        }
        self.push(graphic.alt.clone().unwrap_or_default(), true);
    }

    fn line(&mut self, body: &Inlines, soft: bool) {
        let mut text = String::new();
        let mut notes = Vec::new();
        self.inlines(body, &mut text, &mut notes);
        self.push(text, soft);
        let extra = std::mem::take(&mut self.extra);
        self.push(extra, true);
        for note in notes {
            self.blocks(NOTE, note);
        }
    }

    fn inlines<'b>(&mut self, body: &'b [Inline], out: &mut String, notes: &mut Vec<&'b [Block]>) {
        for inline in body {
            match inline {
                Inline::Text(t) | Inline::Code(t) => out.push_str(t),
                Inline::Break | Inline::NoBreakSpace => out.push(' '),
                Inline::Strong(b)
                | Inline::Emph(b)
                | Inline::SmallCaps(b)
                | Inline::Underline(b)
                | Inline::Overline(b)
                | Inline::Turned(_, b)
                | Inline::Strike(b)
                | Inline::Sub(b)
                | Inline::Super(b)
                | Inline::Colored(_, b)
                | Inline::Highlight(_, b)
                | Inline::Quoted(b)
                | Inline::Link { body: b, .. }
                | Inline::Jump { body: b, .. } => self.inlines(b, out, notes),
                Inline::Math(t) => {
                    out.push(' ');
                    self.extra.push_str(&maths(t));
                    self.extra.push(' ');
                }
                Inline::Ref(r) => {
                    out.push(' ');
                    let mut words = String::new();
                    self.inlines(&r.supplement, &mut words, notes);
                    self.extra.push_str(&words);
                    self.extra.push(' ');
                }
                Inline::Cite(cite) => {
                    out.push(' ');
                    for item in &cite.items {
                        let mut words = String::new();
                        self.inlines(&item.shown, &mut words, notes);
                        words.push(' ');
                        if let Some(more) = &item.supplement {
                            self.inlines(more, &mut words, notes);
                        }
                        self.extra.push_str(&words);
                        self.extra.push(' ');
                    }
                }
                Inline::Footnote { body, .. } => {
                    out.push(' ');
                    notes.push(body);
                }
                Inline::Graphic(graphic) => {
                    out.push(' ');
                    self.graphic(graphic);
                }
                Inline::Stack(lines) => {
                    for line in lines {
                        self.inlines(line, out, notes);
                        out.push(' ');
                    }
                }
                // Gone by now.
                Inline::Held(_) | Inline::Blank { .. } => {}
                Inline::FootnoteRef(_) | Inline::Anchor(_) => {}
            }
        }
    }
}

/// The words in a formula: no commands, but their arguments.
fn maths(tex: &str) -> String {
    let mut out = String::new();
    let mut command = false;
    for c in tex.chars() {
        if c == '\\' {
            command = true;
            out.push(' ');
        } else if !(command && c.is_ascii_alphabetic()) {
            command = false;
            out.push(c);
        }
    }
    out
}

/// What the class prints for a line of pseudocode.
fn step(step: &Step) -> Option<String> {
    let words = match step {
        Step::Plain => return None,
        Step::Input(word) | Step::Output(word) => word.as_str(),
        Step::Open(_) => "for all each while loop repeat if then do",
        Step::Routine(..) => "procedure function algorithm",
        Step::ElseIf => "else if elif then",
        Step::Else => "else otherwise",
        Step::Until => "until",
        Step::Return => "return",
        Step::Close { .. } => "end for all while loop repeat if procedure function",
    };
    Some(words.to_string())
}
