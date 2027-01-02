//! The words that the author's pages print, in the order in which they are
//! read, with what is known about each: where it stands, how it looks and
//! whether it is text at all.

use std::collections::HashMap;
use std::ops::Range;

use typst::foundations::{Content, Value};
use typst::introspection::{Location, Tag};
use typst::layout::{Frame, FrameItem, Point};
use typst::model::{Destination, FootnoteBody, FootnoteElem, FootnoteEntry, LinkElem, LinkTarget};
use typst::pdf::AttachElem;
use typst::text::{FontStyle, Lang, Locale};
use typst_layout::PagedDocument;

/// A stretch of text in one style.
#[derive(Debug, Clone)]
pub struct Piece {
    pub page: usize,
    pub x: Range<f64>,
    /// The baseline.
    pub y: f64,
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
    pub part: Part,
    /// Counts paragraphs, headings, cells and other pieces that stand by
    /// themselves.
    pub unit: usize,
    /// Zero for the running text; every note, figure or placed box has its own.
    pub flow: usize,
    pub text: String,
}

/// What a piece of text belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Text,
    Heading,
    Note,
    /// Code, which may have line numbers.
    Code,
    /// Formulas, references and citations: printed another way on purpose.
    Made,
    /// Tables of contents, and lists and notes of references that the compiler
    /// makes.
    List,
    /// Running heads, page and line numbers.
    Edge,
}

impl Part {
    /// Text that has to come through word for word.
    pub fn is_text(self) -> bool {
        self < Part::Made
    }
}

/// All pages of a paper.
#[derive(Debug, Clone, Default)]
pub struct Printed {
    pub pieces: Vec<Piece>,
    /// How many pieces stand before each display equation.
    pub displays: Vec<usize>,
    /// The words of links to other places, and their addresses.
    pub links: Vec<(String, String)>,
    /// Formulas in the text.
    pub formulas: Vec<Formula>,
    /// Notes whose mark is printed while their text is not: Typst loses the
    /// notes of some placed titles.
    pub swallowed: Vec<String>,
    /// The names of files that are attached to the PDF.
    pub attached: Vec<String>,
    /// How many letters of running text there are in each language.
    pub languages: Vec<(Locale, usize)>,
    /// The same for the colours.
    pub inks: Vec<(Option<crate::ir::Color>, usize)>,
}

impl Printed {
    /// The language of most of the text, where next to nothing is in `named`:
    /// the first language that the compiler comes across may be that of a
    /// single word.
    pub fn language(&self, named: Locale) -> Locale {
        let count = |lang: Lang| -> usize {
            let same = self.languages.iter().filter(|(l, _)| l.lang == lang);
            same.map(|(_, n)| n).sum()
        };
        let all: usize = self.languages.iter().map(|(_, n)| n).sum();
        let most = self.languages.iter().max_by_key(|(_, n)| n);
        match most {
            Some((most, _)) if count(named.lang) * 3 < all && count(most.lang) * 2 > all => *most,
            _ => named,
        }
    }

    /// The colour of most of the text, which nobody takes for a colour.
    pub fn ink(&self) -> Option<crate::ir::Color> {
        let all: usize = self.inks.iter().map(|(_, n)| n).sum();
        let (ink, n) = self.inks.iter().max_by_key(|(_, n)| n)?;
        // White on a dark ground is no ink for a white page.
        let dark = |c: &crate::ir::Color| {
            299 * u32::from(c.r) + 587 * u32::from(c.g) + 114 * u32::from(c.b) < 160_000
        };
        // A few coloured words are no running text.
        ink.filter(|c| *n >= 200 && n * 2 > all && dark(c))
    }
}

/// A formula in the text.
#[derive(Debug, Clone)]
pub struct Formula {
    /// The pieces it is printed with.
    pub pieces: Range<usize>,
    /// Where the source has it; see [`Printed::translate`].
    span: u64,
    pub tex: Option<String>,
}

/// What formulas have become in LaTeX, by their place in the source. `None`
/// where a function of the paper makes several of them.
pub type Translated = HashMap<u64, Option<String>>;

/// An element that has begun and not ended.
struct Open {
    location: Location,
    part: Part,
    stands: Stands,
    /// Text in it has cells and no paragraphs.
    cells: bool,
    flow: usize,
    /// Its number, if it is a formula in the text.
    formula: Option<usize>,
    /// It is a citation.
    cites: bool,
}

/// How an element stands on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stands {
    InLine,
    /// As a paragraph or a list of them.
    Alone,
    /// Wherever there is room.
    Afloat,
}

#[derive(Default)]
struct Reader {
    out: Printed,
    open: Vec<Open>,
    unit: usize,
    flows: usize,
    /// Notes whose marks have been met, and those that have been printed.
    notes: Vec<(Location, String)>,
    entries: Vec<Location>,
    /// Notes that a citation has made.
    cited: Vec<Location>,
    /// The last heading has a number.
    counted: bool,
}

impl Printed {
    pub fn read(document: &PagedDocument) -> Self {
        let mut reader = Reader::default();
        for (page, sheet) in document.pages().iter().enumerate() {
            reader.frame(&sheet.frame, Point::zero(), page);
        }
        reader.swallowed();
        reader.out
    }

    /// Gives the formulas the LaTeX they have become.
    pub fn translate(&mut self, translated: &Translated) {
        for formula in &mut self.formulas {
            formula.tex = translated.get(&formula.span).cloned().flatten();
        }
    }

    /// The formula that a piece belongs to.
    pub(super) fn formula(&self, piece: usize) -> Option<&Formula> {
        let next = self.formulas.partition_point(|f| f.pieces.end <= piece);
        self.formulas
            .get(next)
            .filter(|f| f.pieces.contains(&piece))
    }
}

impl Reader {
    fn is_loose_mark(&self, text: &typst::text::TextItem) -> bool {
        text.width().to_pt() < 0.01
            && self
                .out
                .pieces
                .last()
                .is_some_and(|p| !text.text.is_empty() && p.text.ends_with(text.text.as_str()))
    }

    fn frame(&mut self, frame: &Frame, at: Point, page: usize) {
        for (point, item) in frame.items() {
            let at = at + *point;
            match item {
                FrameItem::Group(group) => {
                    let moved = Point::new(group.transform.tx, group.transform.ty);
                    self.frame(&group.frame, at + moved, page);
                }
                // A mark without a slot of its own comes with its letter again.
                FrameItem::Text(text) if self.is_loose_mark(text) => {}
                FrameItem::Text(text) => {
                    let variant = text.font.info().variant;
                    if self.part() < Part::Code {
                        let letters = text.text.chars().filter(|c| c.is_alphabetic()).count();
                        let locale = Locale::new(text.lang, text.region);
                        let languages = &mut self.out.languages;
                        match languages.iter_mut().find(|(l, _)| *l == locale) {
                            Some((_, n)) => *n += letters,
                            None => languages.push((locale, letters)),
                        }
                        let ink = crate::lower::ink(&text.fill);
                        let inks = &mut self.out.inks;
                        match inks.iter_mut().find(|(i, _)| *i == ink) {
                            Some((_, n)) => *n += letters,
                            None => inks.push((ink, letters)),
                        }
                    }
                    let x = at.x.to_pt();
                    let piece = Piece {
                        page,
                        x: x..x + text.width().to_pt(),
                        y: at.y.to_pt(),
                        size: text.size.to_pt(),
                        bold: variant.weight.to_number() >= 600,
                        italic: variant.style != FontStyle::Normal,
                        part: self.part(),
                        unit: self.unit,
                        flow: self.open.last().map_or(0, |o| o.flow),
                        text: text.text.to_string(),
                    };
                    self.piece(piece);
                }
                FrameItem::Tag(Tag::Start(elem, _)) => {
                    self.link(elem);
                    if let Some(file) = elem.to_packed::<AttachElem>() {
                        let name = file.path.derived.rsplit('/').next().unwrap_or_default();
                        self.out.attached.push(name.to_string());
                    }
                    let mut part = part_of(elem);
                    if self.is_cited(elem) {
                        part = Some((Part::List, Stands::Afloat));
                    }
                    if elem.elem().name() == "equation" && is_block(elem) {
                        self.out.displays.push(self.out.pieces.len());
                    }
                    match elem.elem().name() {
                        "heading" => {
                            let numbering = elem.field_by_name("numbering");
                            self.counted = !matches!(numbering, Ok(Value::None) | Err(_));
                        }
                        "outline" if !self.counted => self.heads_list(),
                        _ => {}
                    }
                    self.note(elem);
                    if let (Some((part, stands)), Some(location)) = (part, elem.location()) {
                        let formula = (elem.elem().name() == "equation" && !is_block(elem))
                            .then(|| self.formula(elem));
                        self.unit += usize::from(stands != Stands::InLine);
                        let flow = if stands == Stands::Afloat {
                            self.flows += 1;
                            self.flows
                        } else {
                            self.open.last().map_or(0, |o| o.flow)
                        };
                        self.open.push(Open {
                            location,
                            part,
                            stands,
                            cells: matches!(elem.elem().name(), "table" | "grid"),
                            flow,
                            formula,
                            cites: matches!(elem.elem().name(), "cite" | "citegroup"),
                        });
                    }
                }
                FrameItem::Tag(Tag::End(location, ..)) => {
                    if let Some(i) = self.open.iter().rposition(|o| o.location == *location) {
                        let ended = self.open.remove(i);
                        let pieces = self.out.pieces.len();
                        if let Some(f) = ended.formula.and_then(|f| self.out.formulas.get_mut(f)) {
                            f.pieces.end = pieces;
                        }
                        if ended.stands != Stands::InLine {
                            self.unit += 1;
                            // Citations set as notes may not end where they began.
                            let inner = self.open.split_off(i);
                            let blocks = |o: &Open| o.stands != Stands::InLine;
                            self.open.extend(inner.into_iter().filter(blocks));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// The heading right before a table of contents goes with it.
    fn heads_list(&mut self) {
        let Some(unit) = self.out.pieces.last().map(|p| p.unit) else {
            return;
        };
        for piece in self.out.pieces.iter_mut().rev() {
            if piece.unit != unit || piece.part != Part::Heading {
                break;
            }
            piece.part = Part::List;
        }
    }

    /// Notes a formula in the text; it ends with its tag.
    fn formula(&mut self, elem: &Content) -> usize {
        let at = self.out.pieces.len();
        self.out.formulas.push(Formula {
            pieces: at..at,
            span: elem.span().into_raw().get(),
            tex: None,
        });
        self.out.formulas.len() - 1
    }

    fn note(&mut self, elem: &Content) {
        if let Some(entry) = elem.to_packed::<FootnoteEntry>() {
            self.entries.extend(entry.note.location());
        } else if let (Some(note), Some(at)) = (elem.to_packed::<FootnoteElem>(), elem.location()) {
            if self.open.iter().any(|o| o.cites) {
                self.cited.push(at);
                self.entries.push(at);
            } else if let FootnoteBody::Content(body) = &note.body {
                self.notes.push((at, body.plain_text().to_string()));
            }
        }
    }

    /// Whether this is the text of a note that the style of citations asks for.
    fn is_cited(&self, elem: &Content) -> bool {
        let entry = elem.to_packed::<FootnoteEntry>();
        let note = entry.and_then(|e| e.note.location());
        note.is_some_and(|n| self.cited.contains(&n))
    }

    /// The notes that should have been printed.
    fn swallowed(&mut self) {
        for (at, text) in std::mem::take(&mut self.notes) {
            if self.entries.contains(&at) || self.out.swallowed.contains(&text) {
                continue;
            }
            self.out.swallowed.push(text);
        }
    }

    fn link(&mut self, elem: &Content) {
        let Some(link) = elem.to_packed::<LinkElem>() else {
            return;
        };
        let LinkTarget::Dest(Destination::Url(url)) = &link.dest else {
            return;
        };
        // Headers come on every page, and lists have their own fields.
        if matches!(self.part(), Part::Edge | Part::List) {
            return;
        }
        let words = link.body.plain_text();
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        let found = (words, url.as_str().to_string());
        if !self.out.links.contains(&found) {
            self.out.links.push(found);
        }
    }

    fn piece(&mut self, mut piece: Piece) {
        let cells = self
            .open
            .iter()
            .rev()
            .find(|o| o.stands != Stands::InLine)
            .is_some_and(|o| o.cells);
        if let Some(last) = self.out.pieces.last().filter(|l| l.unit == piece.unit) {
            let level = (last.y - piece.y).abs() < last.size * 0.7;
            let gap = piece.x.start - last.x.end;
            let apart = level && !(-last.size..last.size * 1.5).contains(&gap);
            // The next line of a cell starts where the one before did.
            let below = !level && (last.x.start - piece.x.start).abs() > 1.0;
            if cells && (apart || below) {
                self.unit += 1;
                piece.unit = self.unit;
            }
        }
        self.out.pieces.push(piece);
    }

    /// What the text here belongs to. Where a page ends in the middle of
    /// something, the notes and figures of the page come in between.
    fn part(&self) -> Part {
        let mut out = Part::Text;
        for open in &self.open {
            out = match (out, open.stands) {
                (Part::Edge, _) => Part::Edge,
                (_, Stands::Afloat) => open.part,
                (Part::Made, Stands::Alone) => open.part,
                _ => out.max(open.part),
            };
        }
        out
    }
}

/// Whether a formula or a piece of code stands by itself.
fn is_block(elem: &Content) -> bool {
    matches!(elem.field_by_name("block"), Ok(Value::Bool(true)))
}

/// What an element's text is, and how it stands.
fn part_of(elem: &Content) -> Option<(Part, Stands)> {
    use Stands::{Afloat, Alone, InLine};
    Some(match elem.elem().name() {
        "artifact" | "repeat" => (Part::Edge, Alone),
        "outline" | "bibliography" => (Part::List, Alone),
        "equation" | "ref" | "cite" | "citegroup" => (Part::Made, InLine),
        "heading" => (Part::Heading, Alone),
        // Tables of contents have entries, too.
        "entry" if elem.is::<FootnoteEntry>() => (Part::Note, Afloat),
        "raw" if is_block(elem) => (Part::Code, Alone),
        "figure" | "place" | "caption" | "table" => (Part::Text, Afloat),
        "par" | "title" | "item" | "grid" | "quote" | "list" | "enum" | "terms" => {
            (Part::Text, Alone)
        }
        _ => return None,
    })
}
