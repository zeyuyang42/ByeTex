//! Turns realized Typst content into the neutral model.
//!
//! [`Ctx`] carries the compiler engine, because most elements hold bodies that
//! still have to be realized. A realized body is a flat list of
//! `(element, styles)` pairs; [`block`] reads such lists as paragraphs and
//! block elements, [`inline`] reads them as text.
//!
//! Elements that carry meaning are bracketed by start and end tags that hold
//! the original element. When a show rule replaced such an element with
//! something purely visual, we go by the tag: the journal's class decides how
//! a heading looks, not the paper's template.

pub mod algorithm;
mod aside;
pub mod bib;
mod blank;
pub mod block;
pub mod equations;
pub mod figure;
pub mod floats;
pub mod front;
pub mod graphic;
pub mod headings;
pub mod inline;
mod joined;
pub mod lenient;
pub mod math;
pub mod refs;
pub mod steps;
pub mod strays;
pub mod table;
pub mod theorem;

use std::collections::{HashMap, HashSet};

use typst::diag::SourceResult;
use typst::engine::Engine;
use typst::foundations::{Content, StyleChain};
use typst::introspection::{Location, Locator, SplitLocator, Tag, TagElem};
use typst::model::DocumentInfo;
use typst::routines::{Arenas, FragmentKind, Pair, RealizationKind};
use typst::text::{FontStyle, TextElem};
use typst::visualize::Paint;
use typst_html::HtmlNode;

use crate::ir;

/// Anchor at the end of an entry whose later lines are set in.
pub const HANGS: &str = "byetex-hangs";

/// Things found while the paper was evaluated.
pub struct Captured<'a> {
    /// Calls that may carry the title page, such as `#show: paper.with(…)`,
    /// the most telling one first.
    pub calls: Vec<front::call::Call>,
    pub pages: front::layout::Pages<'a>,
}

/// Shared state for lowering one paper.
pub struct Ctx<'a, 'e> {
    pub engine: &'a mut Engine<'e>,
    /// Everything the compiler may be asked about later, in order.
    pub nodes: Vec<HtmlNode>,
    pub strays: strays::Strays,
    pub assets: Vec<ir::Asset>,
    pub bib: Vec<ir::BibFile>,
    pub warnings: Vec<String>,
    /// The look of ordinary text here; only departures from it are marked up.
    pub base: Look,
    /// Elements whose start tag sat just before the current paragraph.
    pub open: Vec<Content>,
    pub in_appendix: bool,
    /// What the last appendix is called in the text.
    pub appendix_word: Option<String>,
    /// See [`ir::Paper::section_sign`].
    pub section_sign: bool,
    /// See [`ir::Paper::chapter`]; 0 when the headings disagree.
    pub chapter: Option<u64>,
    /// What the section counter showed before the first appendix.
    pub before_appendix: u64,
    /// The way of counting sections that is the author's own, if one is on.
    pub series: Option<ir::Series>,
    /// Hash of already drawn pictures → asset index.
    pub drawn: HashMap<u128, usize>,
    /// Shapes met so far, to tell a drawing from text.
    pub seen: figure::Seen,
    /// How many figures we are inside of.
    pub figures: usize,
    /// Where the figure that comes next puts its content.
    pub place: Option<typst::layout::Alignment>,
    /// A show rule took the numbers off the formulas in the next figure.
    pub uncounted: bool,
    /// Lowering a paragraph, which can be split at a block inside it.
    pub hold: bool,
    /// Inside pseudocode, where indents carry meaning.
    pub pseudocode: bool,
    /// The numbered algorithms so far.
    pub algorithms: Vec<typst::syntax::Span>,
    /// Inside lines whose wide gaps belong to the text.
    pub spaced: bool,
    /// Words that a show rule prints before and after the title of a heading.
    pub around: (String, String),
    /// What is read now stands behind the title page.
    pub in_text: bool,
    /// What is lowered is read for its words; nothing in it is a drawing.
    pub words_only: bool,
    /// Inside a cell of a table.
    pub in_cell: bool,
    /// Top-level headings with ordinary numbers so far.
    pub sections: usize,
    /// Share of the text column that is available here.
    pub share: f64,
    /// The columns that this place spans, or the part of the page's column
    /// that columns inside of it leave.
    pub span: f64,
    /// See [`ir::Paper::math_parts`].
    pub math_parts: Vec<ir::Inlines>,
    /// Notes for reading the title page.
    pub watch: front::Watch,
    /// What the author's rule does to the number of the heading that is next.
    pub shown: block::Shown,
    /// The number of the last numbered heading.
    pub printed: Vec<u64>,
    /// The numbers that the author's figures print, by their captions.
    pub float_numbers: HashMap<String, String>,
    /// Headings of the appendix; filled on first use.
    pub appendix: Option<std::collections::HashSet<Location>>,
    /// Labels that links and references point at; filled on first use.
    pub jumps: Option<std::collections::HashSet<String>>,
    /// The numbers that the paper prints for labels on nothing of its own.
    pub shown_numbers: std::collections::HashMap<String, String>,
    pub roman_sections: bool,
    /// Labels on figures with nothing in them, and the word before the number.
    pub empty: std::collections::HashMap<String, String>,
    /// Formulas in the text, by their place in the source.
    pub formulas: crate::net::Translated,
    pub numbers: math::Printed,
    /// Which sign each command of LaTeX stands for in this paper.
    pub signs: HashMap<&'static str, char>,
    /// The signs that the pages show.
    pub shapes: HashSet<char>,
}

/// The visible text properties we turn into markup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    /// Set in a typewriter font.
    pub mono: bool,
    pub color: Option<ir::Color>,
}

pub fn rgb(color: &typst::visualize::Color) -> ir::Color {
    let c = color.to_rgb();
    // Over white, as colours can be translucent.
    let byte = |v: f32| ((v * c.alpha + 1.0 - c.alpha) * 255.0).round() as u8;
    ir::Color {
        r: byte(c.red),
        g: byte(c.green),
        b: byte(c.blue),
    }
}

fn is_mono(font: &str) -> bool {
    let font = font.to_lowercase();
    !font.contains("monotype")
        && [
            "mono",
            "courier",
            "consolas",
            "menlo",
            "typewriter",
            "inconsolata",
            " code",
        ]
        .iter()
        .any(|w| font.contains(w))
}

impl Look {
    pub fn of(styles: StyleChain) -> Self {
        Self {
            bold: styles.get(TextElem::weight).to_number() >= 600,
            italic: styles.get(TextElem::style) != FontStyle::Normal,
            mono: styles
                .get_ref(TextElem::font)
                .into_iter()
                .next()
                .is_some_and(|f| is_mono(f.as_str())),
            color: ink(styles.get_ref(TextElem::fill)),
        }
    }
}

/// The colour of some text, unless a reader takes it for black.
pub(crate) fn ink(fill: &Paint) -> Option<ir::Color> {
    let Paint::Solid(color) = fill else {
        return None;
    };
    let c = color.to_rgb();
    let byte = |v: f32| (v * 255.0).round() as u8;
    let (r, g, b) = (byte(c.red), byte(c.green), byte(c.blue));
    (r.max(g).max(b) > 0x33).then_some(ir::Color { r, g, b })
}

/// What a body is realized as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Paragraphs and blocks.
    Flow,
    /// The inside of a paragraph.
    Par,
    Math,
}

/// Lowers the whole document. Also returns the nodes the introspector needs.
pub fn document(
    engine: &mut Engine,
    content: &Content,
    styles: StyleChain,
    captured: &Captured,
) -> SourceResult<(ir::Paper, Vec<HtmlNode>, strays::Strays)> {
    let mut ctx = Ctx {
        engine,
        nodes: Vec::new(),
        strays: Default::default(),
        assets: Vec::new(),
        bib: Vec::new(),
        warnings: Vec::new(),
        base: Look {
            color: captured.pages.layout().print.ink(),
            ..Look::default()
        },
        open: Vec::new(),
        in_appendix: false,
        appendix_word: None,
        section_sign: false,
        chapter: None,
        before_appendix: 0,
        series: None,
        drawn: HashMap::new(),
        seen: figure::Seen::default(),
        figures: 0,
        hold: false,
        pseudocode: false,
        algorithms: Vec::new(),
        spaced: false,
        around: Default::default(),
        in_text: false,
        words_only: false,
        in_cell: false,
        sections: 0,
        share: 1.0,
        span: 1.0,
        place: None,
        uncounted: false,
        math_parts: Vec::new(),
        watch: front::Watch::default(),
        shown: block::Shown::Usual,
        printed: Vec::new(),
        float_numbers: HashMap::new(),
        appendix: None,
        jumps: None,
        shown_numbers: Default::default(),
        empty: Default::default(),
        roman_sections: false,
        formulas: Default::default(),
        numbers: Default::default(),
        signs: HashMap::new(),
        shapes: {
            let pieces = &captured.pages.layout().print.pieces;
            let chars = pieces.iter().flat_map(|p| p.text.chars());
            chars.filter(|c| math::symbols::is_shape(*c)).collect()
        },
    };
    let mut info = DocumentInfo::default();
    info.populate(styles);
    info.populate_locale(styles);

    let arenas = Arenas::default();
    let mut locator = Locator::root().split();
    let pairs = (ctx.engine.library.routines.realize)(
        RealizationKind::Document { info: &mut info },
        ctx.engine,
        &mut locator,
        &arenas,
        content,
        styles,
    )?;
    let parts = block::split_document(&mut ctx, &pairs, &mut locator)?;
    let (front, mut body) = front::resolve(&mut ctx, captured, &info, parts, &mut locator, styles)?;
    math::typed::settle(&mut body);

    let printed = &captured.pages.layout().print;
    let lang = printed.language(info.locale.unwrap_or_default());
    let lang = lang.rfc_3066().to_string();
    let glyphs =
        ctx.lenient(|ctx| graphic::glyphs(ctx, &front, &body, &lang, &mut locator, styles));
    let (cjk, glyphs) = glyphs.unwrap_or_default();
    let mut paper = ir::Paper {
        front,
        body,
        glyphs,
        cjk,
        bib: std::mem::take(&mut ctx.bib),
        assets: std::mem::take(&mut ctx.assets),
        column_width: pairs
            .iter()
            .find(|(child, _)| child.is::<typst::model::ParElem>())
            .map_or(0.0, |(_, styles)| graphic::column_width(*styles)),
        lang,
        warnings: std::mem::take(&mut ctx.warnings),
        math_parts: std::mem::take(&mut ctx.math_parts),
        section_sign: ctx.section_sign,
        counts_notes: false,
        chapter: ctx.chapter.filter(|n| *n > 0),
        roman_sections: ctx.roman_sections,
        names_sections: false,
        own: None,
        printed: Default::default(),
        formulas: std::mem::take(&mut ctx.formulas),
        labels: Vec::new(),
        inputs: Vec::new(),
    };
    theorem::as_their_kind(&mut paper, &ctx.float_numbers);
    floats::finish(&mut paper, &ctx.float_numbers);
    theorem::finish(&mut paper);
    theorem::place_empty(&mut paper, &ctx.empty, &ctx.shown_numbers);
    steps::notes(&mut paper);
    Ok((paper, ctx.nodes, ctx.strays))
}

/// How far the headings are counted.
pub struct Counted {
    in_appendix: bool,
    appendix_word: Option<String>,
    before_appendix: u64,
    series: Option<ir::Series>,
    sections: usize,
    chapter: Option<u64>,
    printed: Vec<u64>,
    section_sign: bool,
}

impl Ctx<'_, '_> {
    /// To go back to after something that is only looked at.
    pub fn counted(&self) -> Counted {
        Counted {
            in_appendix: self.in_appendix,
            appendix_word: self.appendix_word.clone(),
            before_appendix: self.before_appendix,
            series: self.series.clone(),
            sections: self.sections,
            chapter: self.chapter,
            printed: self.printed.clone(),
            section_sign: self.section_sign,
        }
    }

    pub fn recount(&mut self, to: Counted) {
        self.in_appendix = to.in_appendix;
        self.appendix_word = to.appendix_word;
        self.before_appendix = to.before_appendix;
        self.series = to.series;
        self.sections = to.sections;
        self.chapter = to.chapter;
        self.printed = to.printed;
        self.section_sign = to.section_sign;
    }

    /// What comes now has all columns of the page.
    fn across(&mut self, styles: StyleChain) {
        let n = styles.get(typst::layout::PageElem::columns).get() as f64;
        // With the gutters, as `column_width` counts them.
        let all = n / (1.0 - 0.04 * (n - 1.0)).max(0.5);
        if self.span < all {
            self.share *= all / self.span;
            self.span = all;
        }
    }

    /// Realizes a body and passes the flat list to `f`, along with whether a
    /// flow turned out to be a single run of text without paragraphs.
    pub fn realize<R>(
        &mut self,
        kind: Kind,
        content: &Content,
        locator: Locator,
        styles: StyleChain,
        f: impl FnOnce(&mut Self, &[Pair], bool, &mut SplitLocator) -> SourceResult<R>,
    ) -> SourceResult<R> {
        self.engine.route.increase();
        let out = self.realize_here(kind, content, locator, styles, f);
        self.engine.route.decrease();
        out
    }

    fn realize_here<R>(
        &mut self,
        kind: Kind,
        content: &Content,
        locator: Locator,
        styles: StyleChain,
        f: impl FnOnce(&mut Self, &[Pair], bool, &mut SplitLocator) -> SourceResult<R>,
    ) -> SourceResult<R> {
        self.engine.route.check_html_depth().map_err(|e| {
            ecow::eco_vec![typst::diag::SourceDiagnostic::error(
                content.span(),
                e.message().clone()
            )]
        })?;
        let arenas = Arenas::default();
        let mut locator = locator.split();
        let mut fragment = FragmentKind::Block;
        crate::engine::SHARE.set(self.share);
        let pairs = (self.engine.library.routines.realize)(
            match kind {
                Kind::Flow => RealizationKind::Fragment {
                    kind: &mut fragment,
                },
                Kind::Par => RealizationKind::Par,
                Kind::Math => RealizationKind::Math,
            },
            self.engine,
            &mut locator,
            &arenas,
            content,
            styles,
        )?;
        let inline = kind == Kind::Flow && fragment == FragmentKind::Inline;
        f(self, &pairs, inline, &mut locator)
    }

    /// Lowers a body to blocks.
    pub fn blocks(
        &mut self,
        content: &Content,
        locator: &mut SplitLocator,
        styles: StyleChain,
    ) -> SourceResult<Vec<ir::Block>> {
        let locator = locator.next(&content.span());
        let hold = std::mem::replace(&mut self.hold, false);
        let mono = std::mem::replace(&mut self.base.mono, Look::of(styles).mono);
        let out = self.realize(
            Kind::Flow,
            content,
            locator,
            styles,
            |ctx, pairs, inline, locator| {
                // A `box` that is all of a figure is as good as a `block`.
                let boxed = ctx.figures > 0 && ctx.share == 1.0 && {
                    let mut seen = pairs.iter().filter(|(c, _)| !c.is::<TagElem>());
                    matches!((seen.next(), seen.next()),
                        (Some((c, styles)), None) if block::is_framed_box(c, *styles))
                };
                if inline && !boxed {
                    let mut out = Vec::new();
                    block::par(ctx, &mut out, |ctx| inline::inlines(ctx, pairs, locator))?;
                    Ok(out)
                } else {
                    block::blocks(ctx, pairs, locator)
                }
            },
        );
        self.hold = hold;
        self.base.mono = mono;
        out
    }

    /// Lowers a body to text. Paragraph breaks become line breaks.
    pub fn inlines(
        &mut self,
        content: &Content,
        locator: &mut SplitLocator,
        styles: StyleChain,
    ) -> SourceResult<ir::Inlines> {
        let locator = locator.next(&content.span());
        self.realize(
            Kind::Par,
            content,
            locator,
            styles,
            |ctx, pairs, _, locator| inline::inlines(ctx, pairs, locator),
        )
    }

    /// Like [`Self::inlines`], with the current look taken as plain, so that
    /// e.g. a bold heading does not come out as `\textbf`.
    pub fn plain_inlines(
        &mut self,
        content: &Content,
        locator: &mut SplitLocator,
        styles: StyleChain,
    ) -> SourceResult<ir::Inlines> {
        let saved = std::mem::replace(&mut self.base, Look::of(styles));
        let out = self.inlines(content, locator, styles);
        self.base = saved;
        out
    }

    pub fn warn(&mut self, message: impl Into<String>) {
        let message = message.into();
        if !self.warnings.contains(&message) {
            self.warnings.push(message);
        }
    }

    /// A mark for reading the title page, which has no figures in this sense.
    pub fn mark(&self, out: &mut Vec<ir::Block>, name: &str) {
        if self.figures == 0 && !self.pseudocode {
            self.watch.mark(out, name);
        }
    }

    /// Records the tags among `pairs`, except for elements that were recorded
    /// since `from` already: a counter must not step twice.
    pub fn tags_once(&mut self, from: usize, pairs: &[Pair]) {
        let mut known: Vec<Content> = self.nodes[from.min(self.nodes.len())..]
            .iter()
            .filter_map(|node| match node {
                HtmlNode::Tag(Tag::Start(elem, _)) => Some(elem.clone()),
                _ => None,
            })
            .collect();
        let mut skipped = Vec::new();
        for (inner, _) in pairs {
            let Some(tag) = inner.to_packed::<TagElem>() else {
                continue;
            };
            match &tag.tag {
                Tag::Start(elem, _) => {
                    // An update that looked at its place is not quite equal.
                    let same = |k: &Content| {
                        k == elem
                            || k.func() == elem.func()
                                && k.span() == elem.span()
                                && !k.span().is_detached()
                    };
                    if let Some(at) = known.iter().position(same) {
                        let twin = known.swap_remove(at);
                        if let (Some(place), Some(at)) = (elem.location(), twin.location()) {
                            skipped.push(place);
                            self.strays.add(place, at);
                        }
                        continue;
                    }
                }
                Tag::End(location, ..) if skipped.contains(location) => continue,
                Tag::End(..) => {}
            }
            self.tag(&tag.tag);
        }
    }

    /// Records a tag so that queries and counters can find it.
    pub fn tag(&mut self, tag: &Tag) {
        self.nodes.push(HtmlNode::Tag(tag.clone()));
    }
}

/// The element a start tag stands for.
pub fn started(content: &Content) -> Option<&Content> {
    match &content.to_packed::<TagElem>()?.tag {
        Tag::Start(elem, _) => Some(elem),
        Tag::End(..) => None,
    }
}

/// Index of the end tag for `location` in `pairs[from..]`.
pub fn end_of(pairs: &[Pair], from: usize, location: Location) -> Option<usize> {
    pairs[from..]
        .iter()
        .position(|(content, _)| match content.to_packed::<TagElem>() {
            Some(tag) => matches!(tag.tag, Tag::End(loc, ..) if loc == location),
            None => false,
        })
        .map(|i| from + i)
}

/// A LaTeX-safe label.
pub fn label_name(label: typst::foundations::Label) -> String {
    label.resolve().as_str().to_string()
}

/// The characters of a code element.
pub fn raw_text(content: &Content) -> String {
    match content.field_by_name("text") {
        Ok(typst::foundations::Value::Str(s)) => s.to_string(),
        _ => content.plain_text().to_string(),
    }
}

/// Last part of a path given in the paper.
pub fn file_name(path: &typst::foundations::PathOrStr) -> Option<String> {
    use typst::foundations::PathOrStr;
    let full = match path {
        PathOrStr::Path(path) => path.vpath().get_without_slash().to_string(),
        PathOrStr::Str(s) => s.to_string(),
    };
    full.rsplit(['/', '\\'])
        .next()
        .filter(|n| !n.is_empty())
        .map(str::to_string)
}
