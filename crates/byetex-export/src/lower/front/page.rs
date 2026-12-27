//! Reads a title page that the paper prints itself: a large title, names with
//! marks or in a grid, affiliations, an abstract, keywords.

use std::ops::Range;

use super::data;
use super::people::{self, People};
use super::shown;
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
    pub centered: bool,
    /// It went into the front matter.
    pub used: bool,
    /// It did not, but it stands on the title page, not in the text below.
    pub above: bool,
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

impl Item {
    pub fn line(&self) -> Option<&Line> {
        match &self.what {
            What::Line(line) => Some(line),
            What::Block(_) => None,
        }
    }

    fn text(&self) -> String {
        self.line()
            .map(|l| squeeze(&plain(&l.body)))
            .unwrap_or_default()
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
        for (top, block) in blocks.iter().enumerate() {
            self.block(block, top, from_body, false, runs);
        }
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
            centered,
            used: false,
            above: false,
        });
    }

    fn block(&mut self, block: &Block, top: usize, from_body: bool, centered: bool, runs: &[Run]) {
        self.par += 1;
        match block {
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
                for line in text::split(body, &|_| false, true) {
                    for (n, part) in split_leads(line).into_iter().enumerate() {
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
                for block in inner {
                    self.block(block, top, from_body, *align == Align::Center, runs);
                }
            }
            Block::Boxed(inner) => {
                self.next_box += 1;
                self.boxes.push(self.next_box);
                for block in inner {
                    self.block(block, top, from_body, centered, runs);
                }
                self.boxes.pop();
            }
            Block::Table(table) if is_people(table) => {
                for cell in table.rows.iter().flat_map(|r| &r.cells) {
                    self.next_cell += 1;
                    self.cell = Some(self.next_cell);
                    for block in &cell.body {
                        self.block(block, top, from_body, centered, runs);
                    }
                }
                self.cell = None;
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
            if let Inline::Math(tex) = inline {
                if let Some(mark) = people::raised(tex) {
                    *inline = Inline::Super(vec![Inline::Text(mark)]);
                }
            }
        }
        let (size, bold) = look(&plain(&body), runs);
        // `*A Title*` is bold without a style of its own.
        let bold = bold || text::is_bold(&body);
        let line = Line {
            body,
            size,
            bold,
            heading,
        };
        self.push(What::Line(line), top, from_body, centered);
    }
}

/// Whether every cell of a table is a person with an address.
fn is_people(table: &ir::Table) -> bool {
    let mut some = false;
    for cell in table.rows.iter().flat_map(|r| &r.cells) {
        let mut lines = Vec::new();
        for block in &cell.body {
            match block {
                Block::Par(body) => lines.extend(text::split(body, &|_| false, true)),
                Block::Align(_, _) | Block::Heading { .. } => return false,
                _ => return false,
            }
        }
        lines.retain(|l| !text::is_blank(l));
        let Some((first, rest)) = lines.split_first() else {
            continue;
        };
        let name = text::plain_no_marks(first).replace(',', " ");
        let address = |l: &Inlines| {
            let line = plain(l);
            line.contains('@') || words::is_place(&line)
        };
        if !words::is_name(name.trim()) || !rest.iter().any(address) {
            return false;
        }
        some = true;
    }
    some
}

/// The size and weight in which most of a line was set.
fn look(line: &str, runs: &[Run]) -> (f64, bool) {
    // The runs that are this line and nothing else, if marks do not hide them.
    let bare = |s: &str| -> String { s.chars().filter(|c| !c.is_whitespace()).collect() };
    let whole = bare(line);
    let exact = (0..runs.len()).find_map(|from| {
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
    });
    let runs = exact.map_or(runs, |range| &runs[range]);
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
fn split_leads(line: Inlines) -> Vec<Inlines> {
    let mut parts: Vec<Inlines> = vec![Vec::new()];
    for inline in line {
        let starts = match &inline {
            Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b) => {
                words::lead(&plain(b)).is_some()
            }
            _ => false,
        };
        let filled = parts.last().is_some_and(|p| !text::is_blank(p));
        if starts && filled {
            parts.push(Vec::new());
        }
        if let Some(last) = parts.last_mut() {
            last.push(inline);
        }
    }
    parts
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
    let (lead, len) = words::lead_prefix(&all[start..])?;
    let mut rest = line.body.clone();
    text::trim_start(&mut rest, &[]);
    cut_start(&mut rest, len);
    Some((lead, trim_marks(rest)))
}

fn trim_marks(mut rest: Inlines) -> Inlines {
    text::trim_start(&mut rest, &['.', ':', '—', '–', '-', '\u{a0}', '\u{202f}']);
    rest
}

/// Removes the first `len` bytes of text, wherever the markup puts them.
fn cut_start(body: &mut Inlines, mut len: usize) -> usize {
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

/// What we already know about the paper.
#[derive(Default)]
pub struct Known {
    /// From `set document`.
    pub title: String,
    pub authors: Vec<String>,
    /// The page says that it hides the authors.
    pub anonymous: bool,
    /// A section follows the region, so its end is certain.
    pub closed: bool,
    /// The first heading is the title.
    pub heading_title: bool,
    /// A template call gave the title, so it names a subtitle too.
    pub template: bool,
    /// Size of the text that the first section begins with, if it is known.
    pub text_size: Option<f64>,
}

/// The size most of these were set in.
pub fn usual_size(runs: &[Run]) -> Option<f64> {
    let mut sizes: Vec<(f64, usize)> = Vec::new();
    for run in runs {
        let weight = run.text.len();
        match sizes.iter_mut().find(|(s, _)| (*s - run.size).abs() < 0.05) {
            Some((_, w)) => *w += weight,
            None => sizes.push((run.size, weight)),
        }
    }
    sizes.into_iter().max_by_key(|(_, w)| *w).map(|(s, _)| s)
}

/// Reads the page into `front`; marks the items that it used. Returns where
/// the paper's running text begins; nothing below is part of the title page.
pub fn read(front: &mut ir::Front, items: &mut [Item], known: &Known) -> usize {
    let first_lead = items
        .iter()
        .position(|i| {
            i.line()
                .and_then(lead)
                .is_some_and(|(l, _)| l != Lead::Other)
        })
        .unwrap_or(items.len());

    let title = find_title(front, items, first_lead, known);
    let title_boxes = title
        .map(|(at, _)| items[at].boxes.clone())
        .unwrap_or_default();
    if let Some((at, len)) = title {
        let mut body: Inlines = Vec::new();
        for item in &mut items[at..at + len] {
            item.used = true;
            if let Some(line) = item.line() {
                if !body.is_empty() {
                    body.push(Inline::Text(" ".into()));
                }
                body.extend(line.body.clone());
            }
        }
        if front.title.is_empty() {
            front.title = body;
        }
    }

    if known.anonymous && front.authors.is_empty() {
        nobody(front, items);
    }

    // Names and addresses stand between title and abstract.
    let from = title.map(|(at, len)| at + len);
    let start = text_start(
        items,
        from.unwrap_or(0),
        &title_boxes,
        !front.abstract_.is_empty(),
        known,
    );
    if front.authors.is_empty() && (from.is_some() || !known.authors.is_empty()) {
        let from = from.unwrap_or(0);
        let end = items[from..]
            .iter()
            .position(|i| i.line().and_then(lead).is_some())
            .map_or(items.len(), |n| from + n);
        if known.closed || end < items.len() || title.is_some() {
            let stop = end.min(start).saturating_sub(from);
            crowd(front, &mut items[from..], stop, known);
        }
    }

    let mut from_page = false;
    let mut at = 0;
    while at < start {
        let Some((what, rest)) = items[at].line().filter(|_| !items[at].used).and_then(lead) else {
            at += 1;
            continue;
        };
        let mut end = extent(&items[..start], at, &rest, &title_boxes, what, known.closed);
        if let (Lead::Abstract, true) = (what, end < start) {
            // The title over the next abstract is no part of this one.
            end = title_above(items, end).map_or(end, |t| t.start.max(at + 1));
        }
        match what {
            Lead::Abstract => {
                let first = front.abstract_.is_empty();
                if first || from_page {
                    // The abstract in a second language keeps its word.
                    let word = items[at].line().map(|l| lead_word(l, &rest));
                    let word = word.unwrap_or_default();
                    let mut blocks = gather(&items[at + 1..end], items[at].par, rest);
                    if !first {
                        if let Some(Block::Par(body)) = blocks.first_mut() {
                            body.insert(0, Inline::Text(" ".into()));
                            body.insert(0, Inline::Strong(vec![Inline::Text(word)]));
                        }
                    }
                    front.abstract_.extend(blocks);
                    from_page = true;
                    items[at..end].iter_mut().for_each(|i| i.used = true);
                }
            }
            Lead::Keywords => {
                if front.keywords.is_empty() {
                    let line = keyword_text(rest, &items[at + 1..end]);
                    front.keywords = data::keyword_line(line);
                    items[at..end].iter_mut().for_each(|i| i.used = true);
                } else {
                    // Keywords in a second language.
                    items[at..end].iter_mut().for_each(|i| i.above = true);
                }
            }
            Lead::Thanks
                if !items[at].from_body
                    || items[at].line().is_some_and(|l| l.heading.is_none()) =>
            {
                let mut line = rest;
                for item in &items[at + 1..end] {
                    if let Some(next) = item.line() {
                        line.push(Inline::Text(" ".into()));
                        line.extend(next.body.clone());
                    }
                }
                if !text::is_blank(&line) && !items[at].from_body {
                    front.thanks.push(text::trim(line, &[]));
                    items[at..end].iter_mut().for_each(|i| i.used = true);
                }
            }
            Lead::Other if items[..at].iter().any(|i| i.used) => {
                items[at..end].iter_mut().for_each(|i| i.above = true);
            }
            _ => {}
        }
        at = end.max(at + 1);
    }

    if front.abstract_.is_empty() {
        if let Some((at, len)) = title {
            let from = (at + len).min(start);
            unnamed_abstract(front, &mut items[from..start], &title_boxes);
        }
    }
    start
}

/// Where the running text begins: prose that is not the abstract, or a block
/// such as an equation, below the title and all that belongs to it.
fn text_start(
    items: &[Item],
    from: usize,
    title_boxes: &[usize],
    has_abstract: bool,
    known: &Known,
) -> usize {
    // The abstract may still come, after a remark or a picture.
    let abstract_near = |at: usize| {
        let mut words = 0;
        for item in &items[at..] {
            if item.line().and_then(lead).map(|(l, _)| l) == Some(Lead::Abstract) {
                return true;
            }
            words += tokens(&item.text()).len();
            let display = matches!(&item.what, What::Block(Block::Equation(_)));
            if words > 150 || display {
                return false;
            }
        }
        false
    };
    let mut seen = has_abstract;
    let mut at = from;
    while let Some(item) = items.get(at) {
        if !item.from_body {
            at += 1;
            continue;
        }
        let Some(line) = item.line() else {
            let part = matches!(item.what, What::Block(Block::Rule));
            if !part && (seen || !abstract_near(at)) {
                return at;
            }
            at += 1;
            continue;
        };
        if let Some((what, rest)) = lead(line) {
            seen |= what == Lead::Abstract;
            at = extent(items, at, &rest, title_boxes, what, known.closed).max(at + 1);
            continue;
        }
        let next = items[at..].iter().position(|i| i.par != item.par);
        let above = |n: usize| title_above(items, n).is_some_and(|t| t.contains(&at));
        if (at + 1..=at + next.unwrap_or(1) + 1).any(above) {
            at += 1;
            continue;
        }
        let text = item.text();
        let count = tokens(&text).len();
        let own_box = item.boxes.iter().find(|b| !title_boxes.contains(b));
        if let (Some(b), false, true) = (own_box, seen || abstract_near(at), count >= 25) {
            // An abstract without its name.
            seen = true;
            at += items[at..]
                .iter()
                .position(|i| !i.boxes.contains(b))
                .unwrap_or(items.len() - at);
            continue;
        }
        let credit = is_credit(line, &text, count, known);
        let begins = if seen {
            line.bold && count > 0 || !credit && (count > 4 || text.ends_with(['.', ':']))
        } else {
            !credit && count >= 12
        };
        if begins && (seen || !abstract_near(at)) {
            return at;
        }
        at += 1;
    }
    items.len()
}

/// Whether a line gives names, addresses, dates or a note with a mark.
fn is_credit(line: &Line, text: &str, count: usize, known: &Known) -> bool {
    let marked = matches!(line.body.first(), Some(Inline::Super(_)))
        || text.chars().next().is_some_and(people::is_symbol_char)
        || text.chars().next().is_some_and(|c| "¹²³⁴⁵⁶⁷⁸⁹".contains(c));
    marked
        || count <= 30 && (text.contains('@') || words::is_place(text) && !text.ends_with('.'))
        || count <= 60 && names_in(line, known)
        || words::date(text).is_some()
}

/// The line in place of the names, and the empty form below it.
fn nobody(front: &mut ir::Front, items: &mut [Item]) {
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
    for item in items {
        let text = item.text();
        if !item.used && item.line().is_some() && !found && shown::says_anonymous(&text) {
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
fn lead_word(line: &Line, rest: &[Inline]) -> String {
    let (all, rest) = (plain(&line.body), plain(rest));
    let word = all.trim_end().strip_suffix(rest.trim_end()).unwrap_or(&all);
    let marks = |c: char| c.is_whitespace() || matches!(c, '.' | ':' | '—' | '–' | '-');
    format!("{}.", squeeze(word.trim_matches(marks)))
}

/// Keywords below each other as one line.
fn keyword_text(mut line: Inlines, items: &[Item]) -> Inlines {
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
fn title_above(items: &[Item], at: usize) -> Option<Range<usize>> {
    let below = items.get(at)?.line()?;
    if lead(below)?.0 != Lead::Abstract {
        return None;
    }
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
    let end = items[..at]
        .iter()
        .rposition(|i| !matches!(i.what, What::Block(Block::Rule)))?;
    let last = items.get(end).filter(|i| is_title(i))?;
    let above = items[..end].iter().rev();
    let more = above.take_while(|i| i.par == last.par && is_title(i));
    Some(end - more.count()..end + 1)
}

/// Puts the title and the keywords in the language of a second abstract next
/// to it: the title in bold above, the keywords below.
pub fn translations(front: &mut ir::Front, items: &mut [Item]) {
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
            let stop = extent(items, at, &rest, &[], what, false);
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
        if let Some(title) = title_above(items, at) {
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
        }
    }
}

/// The addresses in a line that has nothing else to say, `Contact: ann@x.org`.
pub fn contact(line: &Inlines) -> Option<Vec<String>> {
    let (mails, rest) = line_mails(line);
    (!mails.is_empty() && people::only_filler(&rest)).then_some(mails)
}

/// Where the text under a run-in heading ends.
fn extent(
    items: &[Item],
    at: usize,
    rest: &Inlines,
    title_boxes: &[usize],
    what: Lead,
    closed: bool,
) -> usize {
    let own = &items[at];
    let next_lead = |i: &Item| {
        i.line()
            .is_some_and(|l| lead(l).is_some() || contact(&l.body).is_some())
    };
    let stop = items[at + 1..]
        .iter()
        .position(next_lead)
        .map_or(items.len(), |n| at + 1 + n);
    let inside = |b: usize| {
        items[at + 1..stop]
            .iter()
            .position(|i| !i.boxes.contains(&b))
            .map_or(stop, |n| at + 1 + n)
    };
    let same_par = items[at + 1..stop]
        .iter()
        .position(|i| i.par != own.par)
        .map_or(stop, |n| at + 1 + n);
    // Keywords and the like take their own paragraph, or the next one.
    if what != Lead::Abstract {
        if !text::is_blank(rest) || same_par > at + 1 {
            return same_par;
        }
        let Some(next) = items.get(at + 1).filter(|_| at + 1 < stop) else {
            return at + 1;
        };
        return items[at + 1..stop]
            .iter()
            .position(|i| i.par != next.par)
            .map_or(stop, |n| at + 1 + n);
    }
    let own_box = own.boxes.iter().find(|b| !title_boxes.contains(b));
    if let Some(&b) = own_box {
        let end = inside(b);
        // Unless only the word itself is boxed.
        if end > at + 1 || !text::is_blank(rest) {
            return end;
        }
    }
    if text::is_blank(rest) {
        let next_box = items
            .get(at + 1)
            .and_then(|i| i.boxes.iter().find(|b| !own.boxes.contains(b)));
        if let Some(&b) = next_box {
            return inside(b);
        }
    }
    let count: usize = items[at + 1..stop]
        .iter()
        .map(|i| tokens(&i.text()).len())
        .sum();
    if own.line().is_some_and(|l| l.heading.is_some()) || closed && count < 400 {
        return stop;
    }
    // Nothing tells the abstract from the text after it: one paragraph.
    if !text::is_blank(rest) || same_par > at + 1 {
        return same_par;
    }
    match items.get(at + 1).filter(|_| at + 1 < stop) {
        Some(next) => items[at + 1..stop]
            .iter()
            .position(|i| i.par != next.par)
            .map_or(stop, |n| at + 1 + n),
        None => at + 1,
    }
}

/// Puts lines back together as paragraphs. `first` opens the one with
/// number `par`.
fn gather(items: &[Item], par: usize, first: Inlines) -> Vec<Block> {
    let mut out = Vec::new();
    let mut open = (!text::is_blank(&first)).then_some(par);
    let mut body = first;
    for item in items {
        match &item.what {
            What::Line(line) => {
                if open == Some(item.par) {
                    body.push(Inline::Break);
                } else {
                    flush(&mut body, &mut out);
                    open = Some(item.par);
                }
                body.extend(line.body.clone());
            }
            What::Block(Block::Rule) => {}
            What::Block(block) => {
                flush(&mut body, &mut out);
                open = None;
                out.push(block.clone());
            }
        }
    }
    flush(&mut body, &mut out);
    out
}

fn flush(body: &mut Inlines, out: &mut Vec<Block>) {
    let body = text::trim(std::mem::take(body), &[]);
    if !text::is_blank(&body) {
        out.push(Block::Par(body));
    }
}

/// A boxed paragraph of some length below the names is the abstract, even if
/// nothing says so.
fn unnamed_abstract(front: &mut ir::Front, items: &mut [Item], title_boxes: &[usize]) {
    let found = items.iter().position(|i| {
        !i.used
            && i.boxes.iter().any(|b| !title_boxes.contains(b))
            && i.line().is_some_and(|l| l.heading.is_none())
            && tokens(&i.text()).len() >= 25
    });
    let Some(at) = found else { return };
    let Some(&b) = items[at].boxes.iter().find(|b| !title_boxes.contains(b)) else {
        return;
    };
    let end = items[at..]
        .iter()
        .position(|i| i.used || !i.boxes.contains(&b) || i.line().and_then(lead).is_some())
        .map_or(items.len(), |n| at + n);
    front.abstract_ = gather(&items[at..end], 0, Vec::new());
    items[at..end].iter_mut().for_each(|i| i.used = true);
}

/// The title: the line that says so, or else the largest one.
fn find_title(
    front: &ir::Front,
    items: &[Item],
    end: usize,
    known: &Known,
) -> Option<(usize, usize)> {
    let wanted = if front.title.is_empty() {
        tokens(&known.title)
    } else {
        tokens(&text::plain_no_marks(&front.title))
    };
    let of = |i: &Item| {
        i.line()
            .map(|l| tokens(&text::plain_no_marks(&l.body)))
            .unwrap_or_default()
    };
    if !wanted.is_empty() {
        for at in 0..items.len() {
            let mut have = Vec::new();
            for len in 1..=6.min(items.len() - at) {
                have.extend(of(&items[at + len - 1]));
                if have == wanted {
                    return Some((at, len));
                }
                if !wanted.starts_with(&have) {
                    break;
                }
            }
        }
        if !front.title.is_empty() {
            return None;
        }
    }
    let heading = items[..end].iter().position(|i| {
        i.line()
            .is_some_and(|l| l.heading == Some(0) || known.heading_title && l.heading.is_some())
    });
    if let Some(at) = heading {
        return Some((at, 1));
    }
    // A larger line further down is a heading of the text.
    let mut words = 0;
    let end = items[..end]
        .iter()
        .position(|i| {
            words += tokens(&i.text()).len();
            words > 100
                || matches!(&i.what, What::Block(b)
                    if matches!(b, Block::Equation(_) | Block::List(_) | Block::Code { .. }))
        })
        .unwrap_or(end);
    // Size of ordinary text here: the one most of it is set in.
    let mut sizes: Vec<(f64, usize)> = Vec::new();
    for line in items.iter().filter_map(Item::line) {
        let weight = plain(&line.body).len();
        match sizes
            .iter_mut()
            .find(|(s, _)| (*s - line.size).abs() < 0.05)
        {
            Some((_, w)) => *w += weight,
            None => sizes.push((line.size, weight)),
        }
    }
    let base = sizes.iter().max_by_key(|(_, w)| *w)?.0;
    fn candidate(i: &Item) -> Option<&Line> {
        i.line().filter(|l| {
            l.heading.is_none() && lead(l).is_none() && tokens(&plain(&l.body)).len() <= 40
        })
    }
    let largest = items[..end]
        .iter()
        .filter_map(candidate)
        .map(|l| l.size)
        .fold(0.0, f64::max);
    let small = sizes.iter().map(|(s, _)| *s).fold(f64::MAX, f64::min);
    // Alone above the first section, the title is all there is to measure.
    let alone = known.text_size.is_some_and(|s| largest >= s * 1.3)
        && items[..end].iter().filter_map(candidate).count() <= 5
        && items.iter().find_map(candidate).is_some_and(|l| {
            (l.size - largest).abs() < 0.05 && tokens(&plain(&l.body)).len() <= 25
        });
    let at = if largest > base * 1.08 || largest > small * 1.3 || alone {
        items[..end]
            .iter()
            .position(|i| candidate(i).is_some_and(|l| (l.size - largest).abs() < 0.05))
    } else {
        // No line stands out by size: a bold, centred one at the very top.
        items[..end]
            .first()
            .and_then(candidate)
            .filter(|l| l.bold && items[0].centered)
            .map(|_| 0)
    }?;
    let first = items[at].line()?;
    let mut len = 1;
    while let Some(next) = items[..end].get(at + len).and_then(candidate) {
        // A long title runs over several lines of the same look.
        let same = (next.size - first.size).abs() < 0.05 && next.bold == first.bold;
        let names = names_in(next, known);
        if !same || names || len >= 5 || (first.size - base).abs() < 0.05 && !next.bold {
            break;
        }
        len += 1;
    }
    Some((at, len))
}

/// Whether a line lists authors.
fn names_in(line: &Line, known: &Known) -> bool {
    let found = people::persons(&line.body);
    if found.is_empty() {
        return false;
    }
    let all = text::fold(&plain(&line.body));
    if known
        .authors
        .iter()
        .any(|a| !a.is_empty() && all.contains(&text::fold(&squeeze(a))))
    {
        return true;
    }
    found.iter().all(|p| words::is_name(&p.author.name))
        && (found.len() > 1
            || found[0].author.name.split_whitespace().count() >= 2
            || !found[0].marks.is_empty())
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
        && line[head.len()..].starts_with([')', '.', ']']);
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

/// Cuts a line at its superscripts: `¹ X, ² Y` gives two marked entries.
fn marked_parts(body: &Inlines) -> Vec<(Option<String>, Inlines)> {
    let mut out: Vec<(Option<String>, Inlines)> = Vec::new();
    // An address line is often all in italics.
    let body = text::unstyled(text::trim(body.clone(), &[]));
    let body = body.into_iter().flat_map(|inline| match inline {
        Inline::Text(t) => typed_marks(&t),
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
        .map(|(mark, part)| (mark, text::trim(part, &[',', ';'])))
        .filter(|(_, part)| !text::is_blank(part))
        .collect();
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

/// Lines that hold nothing but affiliations.
pub fn affiliation_lines(people: &mut People, lines: Vec<Inlines>) {
    let mut open: Vec<String> = Vec::new();
    let marked = lines
        .iter()
        .any(|l| marked_parts(l).iter().any(|(m, _)| m.is_some()));
    for line in lines {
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

/// Reads names, affiliations, addresses, dates and notes below the title, up
/// to `stop`; from there on only notes about who to write to.
fn crowd(front: &mut ir::Front, items: &mut [Item], stop: usize, known: &Known) {
    let mut people = People::default();
    // Persons that an unmarked address belongs to.
    let mut group = 0..0;
    // The address that further lines may continue.
    let mut address: Option<(usize, usize, Option<usize>)> = None;
    let mut mails: Vec<(usize, Vec<String>)> = Vec::new();
    let mut last_cell = None;

    let mut any_author = false;
    for at in 0..items.len() {
        let next_is_names = items
            .get(at + 1)
            .and_then(Item::line)
            .is_some_and(|l| names_in(l, known));
        let next_is_place = items
            .get(at + 1)
            .is_some_and(|i| words::is_place(&i.text()) || i.text().contains('@'));
        let item = &items[at];
        let (cell, par) = (item.cell, item.par);
        let Some(line) = item.line() else {
            address = None;
            continue;
        };
        if line.heading.is_some() {
            continue;
        }
        if at >= stop {
            let used = any_author && marked_contact(&mut people, line, &mut mails);
            items[at].used = used;
            continue;
        }
        if cell != last_cell {
            address = None;
        }
        let new_cell = cell.is_some() && cell != last_cell;
        last_cell = cell;
        let text = item.text();
        let used = 'line: {
            if tokens(&text).len() > 60 {
                break 'line false;
            }
            if front.date.is_empty() && words::date(&text).is_some() {
                // Other things may stand on the same line, set apart by space.
                for part in text::split(&line.body, &|c| c == text::GAP, false) {
                    let part = text::one_line(text::trim(part, &[]));
                    if front.date.is_empty() && words::date(&plain(&part)).is_some() {
                        front.date = part;
                    } else if !text::is_blank(&part) {
                        front.unplaced.push(part);
                    }
                }
                break 'line true;
            }
            let parts = marked_parts(&line.body);
            if parts.iter().any(|(mark, _)| mark.is_some()) && any_author {
                address = None;
                let mut all = true;
                for (mark, part) in parts {
                    all &= marked(&mut people, mark, part, &mut mails);
                }
                break 'line all;
            }
            // Each cell of a grid starts with a name.
            let first_in_cell =
                new_cell && words::is_name(&text::plain_no_marks(&line.body).replace(',', " "));
            // `Port Marrow` below a university is a town, not a person.
            let new_name = names_in(line, known)
                && (matches_known(&text, known)
                    || cell.is_none() && (address.is_none() || next_is_place));
            if first_in_cell || new_name {
                if !any_author
                    && next_is_names
                    && cell.is_none()
                    && front.subtitle.is_empty()
                    && !known.template
                    && !matches_known(&text, known)
                    && looks_subtitle(line)
                {
                    front.subtitle = text::one_line(text::unstyled(line.body.clone()));
                    break 'line true;
                }
                let found = people::persons(&line.body);
                let from = people.persons.len();
                let joins = address.is_none() && !group.is_empty() && cell.is_none();
                people.persons.extend(found);
                group = if joins {
                    group.start..people.persons.len()
                } else {
                    from..people.persons.len()
                };
                address = None;
                any_author = true;
                break 'line true;
            }
            if !any_author {
                if front.subtitle.is_empty()
                    && !known.template
                    && at == 0
                    && !words::is_place(&text)
                    && !text.contains('@')
                    && looks_subtitle(line)
                {
                    front.subtitle = text::one_line(text::unstyled(line.body.clone()));
                    break 'line true;
                }
                break 'line false;
            }
            let (found, rest) = line_mails(&line.body);
            let rest = squeeze(&rest);
            if let Some(id) = words::orcid(&rest) {
                if tokens(&rest.replace(&id, ""))
                    .iter()
                    .all(|t| words::FILLER.contains(&t.as_str()))
                {
                    if let Some(person) = people.persons[group.clone()]
                        .iter_mut()
                        .find(|p| p.author.orcid.is_none())
                    {
                        person.author.orcid = Some(id);
                        break 'line true;
                    }
                }
            }
            if !found.is_empty() {
                let bare = rest.trim_matches(|c: char| !c.is_alphanumeric());
                if words::says_corresponding(bare) {
                    corresponding(&mut people, &found);
                }
                mails.push((group.start, found));
                if bare.is_empty() || people::only_filler(bare) {
                    break 'line true;
                }
                if !words::is_place(bare) {
                    break 'line note(&mut people, &group, bare);
                }
            }
            let line_text = rest
                .trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';'))
                .to_string();
            // A town or street below the organisation.
            let goes_on = address.filter(|(_, p, c)| *p == par || c.is_some() && *c == cell);
            if let Some((a, _, _)) = goes_on {
                let is_new = words::is_place(&line_text)
                    && !words::affiliation(&people::describe(&people.affiliations[a]))
                        .city
                        .is_none();
                if !is_new && tokens(&line_text).len() <= 14 && !line_text.ends_with('.') {
                    let whole =
                        format!("{}, {line_text}", people::describe(&people.affiliations[a]));
                    people.affiliations[a] = words::affiliation(&whole);
                    break 'line true;
                }
            }
            if words::is_place(&line_text) && tokens(&line_text).len() <= 30 {
                // Changed later if more lines follow, so never shared yet.
                people.affiliations.push(words::affiliation(&line_text));
                people.ids.push(Vec::new());
                let a = people.affiliations.len() - 1;
                for person in &mut people.persons[group.clone()] {
                    if person.marks.iter().all(|m| people::is_symbol(m)) {
                        person.author.affiliations.push(a);
                    }
                }
                address = Some((a, par, cell));
                break 'line true;
            }
            if cell.is_some() && !line_text.is_empty() {
                break 'line note(&mut people, &group, &line_text);
            }
            false
        };
        items[at].used = used;
    }
    if people.persons.is_empty() {
        return;
    }

    for (from, list) in mails {
        // Below a group's own address, or for everybody.
        let open = people.mails(list, None);
        for mail in open {
            match people
                .persons
                .get_mut(from)
                .filter(|p| p.author.email.is_none())
            {
                Some(person) => person.author.email = Some(mail),
                None => front.unplaced.push(vec![Inline::Text(mail)]),
            }
        }
    }
    merge_same(&mut people);
    data::notes(&mut people);
    // Spelling of names as the author gave them to the PDF.
    if known.authors.len() == people.persons.len() {
        for (person, name) in people.persons.iter_mut().zip(&known.authors) {
            if text::fold(&squeeze(name)) == text::fold(&person.author.name) {
                person.author.name = squeeze(name);
            }
        }
    }
    people.finish(front);
}

fn matches_known(text: &str, known: &Known) -> bool {
    let text = text::fold(text);
    known
        .authors
        .iter()
        .any(|a| !a.is_empty() && text.contains(&text::fold(a)))
}

fn looks_subtitle(line: &Line) -> bool {
    let count = tokens(&plain(&line.body)).len();
    (2..=25).contains(&count)
}

/// Joins affiliations that turned out equal.
fn merge_same(people: &mut People) {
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
}

/// E-mail addresses in a line, in links or as text, and the rest of it.
fn line_mails(body: &[Inline]) -> (Vec<String>, String) {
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
    (found, rest)
}

/// A line like `* Contact author: a@b.org`, wherever it stands, if somebody
/// carries its mark. Returns whether it was used.
fn marked_contact(people: &mut People, line: &Line, mails: &mut Vec<(usize, Vec<String>)>) -> bool {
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
fn marked(
    people: &mut People,
    mark: Option<String>,
    part: Inlines,
    mails: &mut Vec<(usize, Vec<String>)>,
) -> bool {
    let (found, rest) = line_mails(&part);
    let rest = squeeze(&rest);
    let bare = rest
        .trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '.'))
        .to_string();
    let Some(mark) = mark else {
        return false;
    };
    let carries = |p: &people::Person| p.marks.contains(&mark);
    let who: Vec<usize> = (0..people.persons.len())
        .filter(|&i| carries(&people.persons[i]))
        .collect();
    let corr = words::says_corresponding(&bare);
    let equal = words::says_equal(&bare);
    if corr || equal || people::is_symbol(&mark) && !words::is_place(&bare) {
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
            mails.push((usize::MAX, found));
        }
        for person in &mut people.persons {
            person.marks.retain(|m| *m != mark);
        }
        if corr || equal || bare.is_empty() || people::only_filler(&bare) {
            return true;
        }
        for &i in &who {
            if people.persons[i].author.note.is_none() {
                people.persons[i].author.note = Some(vec![Inline::Text(rest.clone())]);
            }
        }
        return !who.is_empty();
    }
    if bare.is_empty() {
        mails.push((usize::MAX, found));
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
        mails.push((usize::MAX, found));
        return true;
    }
    let a = people.affiliation(words::affiliation(&bare), vec![mark]);
    if !found.is_empty() {
        // Everyone at this place, matched by name.
        people.link_only(a);
        let open = people.mails(found, Some(a));
        if !open.is_empty() {
            mails.push((usize::MAX, open));
        }
    }
    true
}

fn corresponding(people: &mut People, mails: &[String]) {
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
fn note(people: &mut People, group: &std::ops::Range<usize>, text: &str) -> bool {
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
