//! The words that the author's pages print, in the order in which they are
//! read, with what is known about each: where it stands, how it looks and
//! whether it is text at all.

use std::ops::Range;

use typst::foundations::{Content, Value};
use typst::introspection::{Location, Tag};
use typst::layout::{Frame, FrameItem, Point};
use typst::model::FootnoteEntry;
use typst::model::{Destination, LinkElem, LinkTarget};
use typst::text::FontStyle;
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
    /// Tables of contents, and reference lists the compiler makes.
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
}

/// An element that has begun and not ended.
struct Open {
    location: Location,
    part: Part,
    stands: Stands,
    /// Text in it has cells and no paragraphs.
    cells: bool,
    flow: usize,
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
}

impl Printed {
    pub fn read(document: &PagedDocument) -> Self {
        let mut reader = Reader::default();
        for (page, sheet) in document.pages().iter().enumerate() {
            reader.frame(&sheet.frame, Point::zero(), page);
        }
        reader.out
    }
}

impl Reader {
    fn frame(&mut self, frame: &Frame, at: Point, page: usize) {
        for (point, item) in frame.items() {
            let at = at + *point;
            match item {
                FrameItem::Group(group) => {
                    let moved = Point::new(group.transform.tx, group.transform.ty);
                    self.frame(&group.frame, at + moved, page);
                }
                FrameItem::Text(text) => {
                    let variant = text.font.info().variant;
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
                    let part = part_of(elem);
                    if elem.elem().name() == "equation" && is_block(elem) {
                        self.out.displays.push(self.out.pieces.len());
                    }
                    if let (Some((part, stands)), Some(location)) = (part, elem.location()) {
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
                        });
                    }
                }
                FrameItem::Tag(Tag::End(location, ..)) => {
                    if let Some(i) = self.open.iter().rposition(|o| o.location == *location) {
                        let ended = self.open.remove(i);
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
