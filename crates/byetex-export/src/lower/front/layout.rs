//! Where the words of the title page stand on paper: the first pages as the
//! compiler sets them, and the place of a line among them.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use ecow::EcoVec;
use typst::diag::SourceDiagnostic;
use typst::foundations::{Content, Element};
use typst::introspection::Location;
use typst::layout::{Frame, FrameItem, Point};
use typst::model::Destination;
use typst::syntax::Span;
use typst::text::FontStyle;
use typst::World;
use typst_layout::{PagedDocument, PagedIntrospector};

use super::text::fold;
use crate::net::Printed;

/// A title page seldom runs further.
const PAGES: usize = 3;

/// Text in one style, as set.
#[derive(Debug, Clone)]
pub struct Print {
    pub page: usize,
    pub x: Range<f64>,
    /// The baseline.
    pub y: f64,
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
    pub text: String,
}

/// The place and the look of a line.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    pub page: usize,
    /// The first line of it, if it is broken.
    pub x: Range<f64>,
    pub y: Range<f64>,
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
}

impl Spot {
    /// Whether two pieces share a column of the page.
    pub fn below(&self, above: &Spot) -> bool {
        let middle = |s: &Spot| (s.x.start + s.x.end) / 2.0;
        let over = self.x.end.min(above.x.end) - self.x.start.max(above.x.start);
        let small = (self.x.end - self.x.start).min(above.x.end - above.x.start);
        self.page == above.page
            && self.y.start > above.y.start + 1.0
            && (over > small * 0.5
                || (middle(self) - middle(above)).abs() < 12.0
                || (self.x.start - above.x.start).abs() < 3.0)
    }
}

/// The first pages, with headers and footers.
#[derive(Debug, Default)]
pub struct Layout {
    pub prints: Vec<Print>,
    pub links: Vec<String>,
    /// How many pages the whole paper has.
    pub pages: usize,
    /// Letters and digits of all pages in the order in which they were set,
    /// and the print each one is in.
    letters: Vec<char>,
    of: Vec<usize>,
    /// The size most of the text has.
    pub usual: f64,
    height: f64,
    /// Width of the margins beside the text.
    beside: f64,
    /// Where lines of ordinary text begin, by page side or column.
    margins: Vec<f64>,
    pub print: Printed,
    pub places: Places,
    /// Why there are no pages.
    pub errors: EcoVec<SourceDiagnostic>,
}

/// The elements of the paper as they are on its pages.
#[derive(Debug, Default)]
pub struct Places {
    /// With their ranks among all elements.
    of: HashMap<(Element, Span), Vec<(usize, Location)>>,
    pub printed: Option<Arc<PagedIntrospector>>,
}

impl Places {
    fn read(document: &PagedDocument) -> Self {
        let introspector = document.introspector();
        let mut of: HashMap<_, Vec<_>> = HashMap::new();
        for (rank, elem) in introspector.elements().all().enumerate() {
            let key = (elem.func(), elem.span());
            let at = elem.location().map(|at| (rank, at));
            of.entry(key).or_default().extend(at);
        }
        Self {
            of,
            printed: Some(introspector.clone()),
        }
    }

    /// For each of `ours`, the same element on the pages.
    ///
    /// Where both have equally many from one place in the source, they go in
    /// pairs. Others are looked for between such pairs: a numbering is asked
    /// for more often by one than by the other.
    pub fn twins(&self, ours: &[Content]) -> Vec<Option<Location>> {
        let key = |elem: &Content| (elem.func(), elem.span());
        let mut counts: HashMap<_, usize> = HashMap::new();
        for elem in ours {
            *counts.entry(key(elem)).or_default() += 1;
        }
        let mut met: HashMap<_, usize> = HashMap::new();
        let mut found: Vec<Option<(usize, Location)>> = ours
            .iter()
            .map(|elem| {
                let all = self
                    .of
                    .get(&key(elem))
                    .filter(|_| !elem.span().is_detached())?;
                let n = met.entry(key(elem)).or_default();
                *n += 1;
                (counts[&key(elem)] == all.len()).then(|| all[*n - 1])
            })
            .collect();
        let mut from = 0;
        while from < ours.len() {
            if found[from].is_some() {
                from += 1;
                continue;
            }
            let to = (from..ours.len()).find(|i| found[*i].is_some());
            let start = from.checked_sub(1).and_then(|i| found[i]).map(|f| f.0);
            let end = to.and_then(|i| found[i]).map(|f| f.0);
            let to = to.unwrap_or(ours.len());
            let mut met: HashMap<_, usize> = HashMap::new();
            for i in from..to {
                let elem = &ours[i];
                let all = self
                    .of
                    .get(&key(elem))
                    .filter(|_| !elem.span().is_detached());
                let Some(all) = all else { continue };
                let inside: Vec<_> = all
                    .iter()
                    .filter(|(rank, _)| start.is_none_or(|s| *rank > s))
                    .filter(|(rank, _)| end.is_none_or(|e| *rank < e))
                    .collect();
                let n = met.entry(key(elem)).or_default();
                found[i] = inside.get(*n).or(inside.last()).map(|f| **f);
                *n += 1;
            }
            from = to;
        }
        found.into_iter().map(|f| f.map(|f| f.1)).collect()
    }
}

/// Prints on one line at the edge of the page.
struct Row {
    y: f64,
    start: f64,
    end: f64,
    text: String,
    size: f64,
    /// Letters, and those that nothing in the paper accounts for.
    all: usize,
    free: usize,
}

impl Layout {
    fn new(world: &dyn World) -> Self {
        let mut out = Self::default();
        let document = match typst::compile::<PagedDocument>(world).output {
            Ok(document) => document,
            Err(errors) => {
                out.errors = errors;
                return out;
            }
        };
        out.print = Printed::read(&document);
        out.places = Places::read(&document);
        out.pages = document.pages().len();
        for (page, sheet) in document.pages().iter().take(PAGES).enumerate() {
            out.walk(&sheet.frame, Point::zero(), page);
            if page == 0 {
                out.height = sheet.frame.height().to_pt();
                out.beside = sheet.frame.width().to_pt() * 0.119;
            }
        }
        for (at, print) in out.prints.iter().enumerate() {
            for c in letters(&print.text) {
                out.letters.push(c);
                out.of.push(at);
            }
        }
        let mut sizes: Vec<(f64, usize)> = Vec::new();
        for print in &out.prints {
            let weight = print.text.len();
            match sizes
                .iter_mut()
                .find(|(s, _)| (*s - print.size).abs() < 0.05)
            {
                Some((_, w)) => *w += weight,
                None => sizes.push((print.size, weight)),
            }
        }
        out.usual = sizes
            .iter()
            .max_by_key(|(_, w)| *w)
            .map_or(0.0, |(s, _)| *s);
        // Two columns have two left edges.
        let mut edges: Vec<(f64, usize)> = Vec::new();
        let mut last = f64::NAN;
        for print in &out.prints {
            let new = (print.y - last).abs() > 1.0;
            last = print.y;
            if !new || (print.size - out.usual).abs() > 0.05 {
                continue;
            }
            match edges
                .iter_mut()
                .find(|(x, _)| (*x - print.x.start).abs() < 1.0)
            {
                Some((_, n)) => *n += 1,
                None => edges.push((print.x.start, 1)),
            }
        }
        edges.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let most = edges.first().map_or(0, |e| e.1);
        let edges = edges.iter().take(2).filter(|(_, n)| *n * 3 >= most);
        out.margins = edges.map(|(x, _)| *x).collect();
        if most >= 5 {
            let left = out.margins.iter().copied().fold(f64::INFINITY, f64::min);
            out.beside = left.min(out.beside * 2.0);
        }
        out
    }

    /// Whether a paragraph starts further in than ordinary text.
    pub fn is_inset(&self, spot: &Spot) -> bool {
        // An indent of the first line is no margin.
        !self.margins.is_empty()
            && self
                .margins
                .iter()
                .all(|m| !(-2.0..=2.2 * self.usual).contains(&(spot.x.start - m)))
    }

    fn walk(&mut self, frame: &Frame, at: Point, page: usize) {
        for (point, item) in frame.items() {
            let at = at + *point;
            match item {
                FrameItem::Group(group) => self.walk(&group.frame, at, page),
                FrameItem::Text(text) => {
                    let variant = text.font.info().variant;
                    let x = at.x.to_pt();
                    self.prints.push(Print {
                        page,
                        x: x..x + text.width().to_pt(),
                        y: at.y.to_pt(),
                        size: text.size.to_pt(),
                        bold: variant.weight.to_number() >= 600,
                        italic: variant.style != FontStyle::Normal,
                        text: text.text.to_string(),
                    });
                }
                FrameItem::Link(Destination::Url(url), _) => {
                    self.links.push(url.as_str().to_string());
                }
                _ => {}
            }
        }
    }

    /// Where some letters stand: from `after` on, or else anywhere.
    fn place(&self, part: &[char], after: usize) -> Option<Range<usize>> {
        let seek = |from: usize, to: usize| {
            self.letters[from..to]
                .windows(part.len())
                .position(|w| w == part)
                .map(|at| from + at..from + at + part.len())
        };
        if part.is_empty() || part.len() > self.letters.len() {
            return None;
        }
        let after = after.min(self.letters.len());
        let end = (after + part.len()).min(self.letters.len());
        seek(after, self.letters.len()).or_else(|| seek(0, end))
    }

    /// A line with marks of notes or numbers between its words that only the
    /// page has: where it begins, and where it ends if that is not far.
    fn ends(&self, all: &[char], after: usize) -> Option<Range<usize>> {
        let from = [40, 20, 12, 8]
            .into_iter()
            .filter(|n| *n < all.len())
            .find_map(|n| self.place(&all[..n], after))?;
        let to = [40, 20, 12, 8]
            .into_iter()
            .filter(|n| *n < all.len())
            .find_map(|n| self.place(&all[all.len() - n..], from.start))
            .filter(|to| to.end > from.end && to.end - from.start < all.len() * 3 / 2 + 20);
        Some(from.start..to.map_or(from.end, |to| to.end))
    }

    /// The place of a line; `cursor` moves behind it.
    pub fn spot(&self, line: &str, cursor: &mut usize) -> Option<Spot> {
        let all = letters(line);
        let found = self.place(&all, *cursor);
        let found = found.or_else(|| self.ends(&all, *cursor)).or_else(|| {
            // Formulas read differently here and there.
            let pieces = line.split(|c: char| "\\^_{}$".contains(c));
            let longest = pieces.map(letters).max_by_key(Vec::len)?;
            let start = &longest[..longest.len().min(40)];
            (start.len() >= 4)
                .then(|| self.place(start, *cursor))
                .flatten()
        })?;
        let spot = self.look(found.clone())?;
        // The running head may have the title, too, in small type.
        if spot.size < self.usual && spot.page == 0 && all.len() >= 8 {
            let again = self.place(&all, found.end).filter(|a| a.start >= found.end);
            let again = again.and_then(|a| Some((a.end, self.look(a)?)));
            if let Some((end, large)) = again.filter(|(_, l)| l.page == 0 && l.size > self.usual) {
                *cursor = end;
                return Some(large);
            }
        }
        *cursor = found.end;
        Some(spot)
    }

    pub fn look(&self, found: Range<usize>) -> Option<Spot> {
        let first = self.prints.get(*self.of.get(found.start)?)?;
        let mut spot = Spot {
            page: first.page,
            x: first.x.clone(),
            y: first.y..first.y,
            size: first.size,
            bold: false,
            italic: false,
        };
        let mut sizes: Vec<(f64, usize)> = Vec::new();
        let (mut bold, mut italic) = (0, 0);
        let mut last = None;
        for at in found.clone() {
            let print = &self.prints[self.of[at]];
            bold += usize::from(print.bold);
            italic += usize::from(print.italic);
            match sizes
                .iter_mut()
                .find(|(s, _)| (*s - print.size).abs() < 0.05)
            {
                Some((_, w)) => *w += 1,
                None => sizes.push((print.size, 1)),
            }
            if last == Some(self.of[at]) {
                continue;
            }
            last = Some(self.of[at]);
            if print.page == spot.page {
                spot.y.start = spot.y.start.min(print.y);
                spot.y.end = spot.y.end.max(print.y);
                if (print.y - first.y).abs() < first.size {
                    spot.x.start = spot.x.start.min(print.x.start);
                    spot.x.end = spot.x.end.max(print.x.end);
                }
            }
        }
        let len = found.len();
        spot.bold = bold * 2 > len;
        spot.italic = italic * 2 > len;
        spot.size = sizes.iter().max_by_key(|(_, w)| *w)?.0;
        Some(spot)
    }

    /// All places of these letters.
    pub fn all<'a>(&'a self, part: &'a [char]) -> impl Iterator<Item = Range<usize>> + 'a {
        let len = part.len();
        let last = self.letters.len().saturating_sub(len.max(1) - 1);
        let from = if len == 0 { last } else { 0 };
        (from..last)
            .filter(move |&at| &self.letters[at..at + len] == part)
            .map(move |at| at..at + len)
    }

    /// The print of the letter before `end`, and what stands behind it there.
    pub fn rest_of_print(&self, end: usize) -> (usize, String) {
        let at = self.of[end - 1];
        let mut left = end - self.of.partition_point(|o| *o < at);
        let mut text = self.prints[at].text.as_str();
        while let Some(c) = text.chars().next().filter(|_| left > 0) {
            left = left.saturating_sub(letters(c.encode_utf8(&mut [0; 4])).len());
            text = &text[c.len_utf8()..];
        }
        (at, text.to_string())
    }

    /// What stands in front of a letter on its line, as far as a mark goes.
    pub fn mark_before(&self, at: usize) -> String {
        let Some(&own) = self.of.get(at) else {
            return String::new();
        };
        let print = &self.prints[own];
        let first = self.of.partition_point(|o| *o < own);
        let inside = at - first;
        let mut out: String = print.text.chars().take(inside).collect();
        if inside > 4 {
            return String::new();
        }
        if let Some(before) = own.checked_sub(1).map(|i| &self.prints[i]) {
            let near = before.page == print.page
                && (before.y - print.y).abs() < print.size * 0.8
                && (-1.0..print.size * 2.5).contains(&(print.x.start - before.x.end));
            if near && before.text.chars().count() <= 5 {
                out.insert_str(0, &before.text);
            }
        }
        out
    }

    /// The page on which these words stand first.
    pub fn page_of(&self, text: &str) -> Option<usize> {
        let part = letters(text);
        let at = (!part.is_empty())
            .then(|| self.letters.windows(part.len()).position(|w| w == part))
            .flatten()?;
        let print = self.prints.get(*self.of.get(at)?)?;
        Some(print.page)
    }

    /// How often these words are printed.
    pub fn times(&self, text: &str) -> usize {
        let part = letters(text);
        if part.is_empty() {
            return 0;
        }
        let all = self.letters.windows(part.len());
        all.filter(|w| *w == part).count()
    }

    /// Lines on the first page that none of these texts account for, such as
    /// a header, a stamp in the margin or a footer.
    pub fn others(&self, known: &[String]) -> Vec<String> {
        let mut covered = vec![false; self.letters.len()];
        let first = self.of.iter().take_while(|&&o| self.prints[o].page == 0);
        let first = &self.letters[..first.count()];
        let mut cover = |part: &[char]| {
            let mut from = 0;
            while let Some(at) = first[from..].windows(part.len()).position(|w| w == part) {
                covered[from + at..from + at + part.len()].fill(true);
                from += at + part.len();
            }
            from > 0
        };
        for text in known {
            let part = letters(text);
            if part.len() < 2 || cover(&part) {
                continue;
            }
            // The page has numbers between the words, such as `[3]`.
            const LEN: usize = 16;
            for part in part.windows(LEN).step_by(LEN / 4) {
                cover(part);
            }
        }
        let mut rows: Vec<Row> = Vec::new();
        // Only what stands in the margins is not part of the text. How wide
        // they are above and below shows only from those beside it.
        // A sheet that is set up to its edges has no margins above either.
        let at_edge = |p: &&Print| {
            p.page == 0 && p.x.start < 25.0 && p.text.contains(|c: char| c.is_alphabetic())
        };
        let at_edge: Vec<&Print> = self.prints.iter().filter(at_edge).collect();
        let tight = at_edge.len() >= 5;
        let left = match tight {
            true => (at_edge.iter()).fold(self.beside, |x, p| p.x.start.min(x)),
            false => self.beside,
        };
        let edge = if tight { left / 2.0 } else { left.max(50.0) };
        let repeats = |print: &Print| {
            print.text.chars().count() >= 3
                && (print.y < self.height * 0.13 || print.y > self.height * 0.87)
                && self
                    .prints
                    .iter()
                    .any(|p| p.page == 1 && (p.y - print.y).abs() < 0.5 && p.text == print.text)
        };
        // The first word of a line that goes on in the text is no note beside it.
        let goes_on = |print: &Print| {
            let near = -0.5..print.size * 0.6;
            self.prints.iter().any(|p| {
                // An index stands lower than its line.
                let index = p.size > print.size * 1.2 && (p.y - print.y).abs() < p.size * 0.6;
                p.page == print.page
                    && ((p.y - print.y).abs() < 0.5 || index)
                    && p.x.start > print.x.start
                    && p.x.end >= left
                    && near.contains(&(p.x.start - print.x.end))
            })
        };
        let is_index = |at: usize| {
            let print = &self.prints[at];
            let small = |b: &Print| b.page == print.page && print.size < b.size * 0.8;
            let near = |b: &Print| (print.x.start - b.x.end).abs() < 1.5;
            let before = self.prints[..at].iter().rev().take(4);
            let level = |b: &Print| (print.y - b.y).abs() < b.size * 0.6;
            let mut before = before.take_while(|b| level(b));
            let mut last = print.x.start;
            before.any(|b| {
                let joined = (last - b.x.end).abs() < 1.5;
                last = b.x.start;
                joined && small(b) && (near(b) || b.x.end < print.x.start)
            })
        };
        let top = if tight { edge } else { edge.clamp(60.0, 72.0) };
        let outside = |print: &Print| print.y < top || print.y > self.height - edge * 0.97;
        // The end of a line that says something else on every page: `Fig. 1.
        // The arm` is no footer although each page has a `Fig.` there.
        let own_end = |print: &Print| {
            let mut end = print.x.end;
            let level = self.prints.iter().filter(|p| {
                p.page == print.page && (p.y - print.y).abs() < 0.5 && p.x.start > print.x.start
            });
            for p in level {
                if p.x.start - end > print.size * 0.6 {
                    break;
                }
                end = p.x.end;
                if p.text.chars().filter(|c| c.is_alphabetic()).count() > 11 && !repeats(p) {
                    return true;
                }
            }
            false
        };
        // The last lines of a footnote that reaches into the margin.
        let flows = |print: &Print| {
            let mut last = print;
            for _ in 0..12 {
                let above = self.prints.iter().rfind(|p| {
                    let gap = last.y - p.y;
                    p.page == last.page
                        && gap > 2.0
                        && gap < last.size * 1.45
                        && (p.size - last.size).abs() < 0.05
                        && p.x.start < last.x.end + 80.0
                        && p.x.end > last.x.start - 80.0
                });
                let Some(above) = above else { return false };
                if !outside(above) {
                    return true;
                }
                last = above;
            }
            false
        };
        for (index, print) in self.prints.iter().enumerate() {
            if is_index(index) {
                continue;
            }
            if print.page > 0 {
                continue;
            }
            let low = print.y > self.height * 0.5;
            let beside = print.x.start < left - 10.0 && !goes_on(print);
            let outside = beside || outside(print) && !(low && flows(print));
            if !outside && (!repeats(print) || own_end(print)) {
                continue;
            }
            let range =
                self.of.partition_point(|o| *o < index)..self.of.partition_point(|o| *o <= index);
            let open = covered[range.clone()].iter().filter(|c| !**c).count();
            let same = |row: &&mut Row| (row.y - print.y).abs() < 2.0;
            match rows.last_mut().filter(same) {
                Some(row) => {
                    if print.x.start > row.end + 0.5 {
                        row.text.push(' ');
                    }
                    row.text.push_str(&print.text);
                    row.end = print.x.end;
                    row.all += range.len();
                    row.free += open;
                }
                None => rows.push(Row {
                    y: print.y,
                    start: print.x.start,
                    end: print.x.end,
                    text: print.text.clone(),
                    size: print.size,
                    all: range.len(),
                    free: open,
                }),
            }
        }
        // A sentence over several lines.
        let mut joined: Vec<Row> = Vec::new();
        for row in rows {
            let below = |last: &&mut Row| {
                (last.start - row.start).abs() < 1.0
                    && (last.size - row.size).abs() < 0.05
                    && row.y > last.y
                    && row.y - last.y < row.size * 1.6
            };
            match joined.last_mut().filter(below) {
                Some(last) => {
                    last.text.push(' ');
                    last.text.push_str(&row.text);
                    last.y = row.y;
                    last.all += row.all;
                    last.free += row.free;
                }
                None => joined.push(row),
            }
        }
        joined
            .into_iter()
            .filter(|row| row.all > 0 && row.free * 3 > row.all)
            // The middle of a sentence
            .filter(|row| !row.text.trim_start().starts_with([';', ',', ')', '.']))
            .map(|row| super::text::squeeze(&row.text))
            .collect()
    }

    /// The text of the pages, line by line, and where its links go.
    pub fn lines(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut last = (usize::MAX, f64::NAN);
        for print in self.prints.iter().filter(|p| p.page < 2) {
            match out.last_mut() {
                // Marks stand a little higher.
                Some(line) if last.0 == print.page && (print.y - last.1).abs() < 5.0 => {
                    line.push(' ');
                    line.push_str(&print.text);
                }
                _ => out.push(print.text.clone()),
            }
            last = (print.page, print.y);
        }
        out.extend(self.links.iter().cloned());
        out
    }
}

pub fn letters(text: &str) -> Vec<char> {
    fold(text).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// The laid-out paper; made on first use.
pub struct Pages<'a> {
    world: &'a dyn World,
    layout: OnceCell<Layout>,
    lines: OnceCell<Vec<String>>,
}

impl<'a> Pages<'a> {
    pub fn new(world: &'a dyn World) -> Self {
        Self {
            world,
            layout: OnceCell::new(),
            lines: OnceCell::new(),
        }
    }

    pub fn layout(&self) -> &Layout {
        self.layout.get_or_init(|| Layout::new(self.world))
    }

    /// Whether some text can be read on the first pages. True if there are
    /// none.
    pub fn prints(&self, text: &str) -> bool {
        let layout = self.layout();
        let part: Vec<char> = letters(text).into_iter().take(40).collect();
        part.len() < 3
            // Formulas do not read as they are printed.
            || text.contains(['\\', '{', '^'])
            || layout.letters.is_empty()
            || layout.letters.windows(part.len()).any(|w| w == part.as_slice())
    }

    /// All pages, for looking whether anything is missing.
    pub fn print(self) -> Printed {
        self.layout();
        self.layout.into_inner().unwrap_or_default().print
    }

    pub fn lines(&self) -> &[String] {
        self.lines.get_or_init(|| self.layout().lines())
    }
}
