//! Runs the Typst compiler over the paper and hands the result to [`lower`].
//!
//! This mirrors `typst::compile`, with two changes. The rule table is ours: for
//! the target we run under, only inline elements have a rule, and all it does
//! is wrap them so that paragraphs still form around them. Everything else
//! arrives untouched, after the user's own show rules. And calls of the
//! paper's functions pass by [`lower::front::call`], so that a template's
//! arguments (title, authors, abstract, …) reach us as values rather than as
//! centred text.

use std::cell::Cell;
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::LazyLock;

use comemo::{Constraint, Track};
use ecow::{EcoString, EcoVec};
use typst::diag::{FileError, FileResult, SourceDiagnostic, SourceResult, StrResult};
use typst::engine::{Engine, Route, Sink, Traced};
use typst::foundations::{
    Bytes, Content, Datetime, Duration, Label, NativeElement, NativeRuleMap, Selector,
    SequenceElem, ShowFn, StyleChain, StyledElem, Target, TargetElem,
};
use typst::introspection::{
    CounterUpdateElem, DocumentPosition, EmptyIntrospector, Introspector, Location, PagedPosition,
    StateUpdateElem, MAX_ITERS,
};
use typst::layout::{BlockElem, GridCell, LayoutElem, PageElem};
use typst::math::EquationElem;
use typst::model::{
    CiteGroup, DirectLinkElem, EmphElem, FigureElem, FootnoteElem, HeadingElem, LinkElem,
    Numbering, ParbreakElem, QuoteElem, RefElem, StrongElem, TableCell,
};
use typst::routines::Routines;
use typst::syntax::ast;
use typst::syntax::package::PackageSpec;
use typst::syntax::{
    DiagSpan, FileId, LinkedNode, RootedPath, Source, SyntaxKind, VirtualPath, VirtualRoot,
};
use typst::text::{
    Font, FontBook, HighlightElem, OverlineElem, RawElem, SmallcapsElem, StrikeElem, SubElem,
    SuperElem, UnderlineElem,
};
use typst::utils::{LazyHash, Protected};
use typst::{Library, World};
use typst_html::{tag, HtmlElem, HtmlIntrospector};
use typst_layout::PagedIntrospector;
use typst_library::LibraryBuilder;

use crate::lower::{self, Captured};
use crate::world::ExportWorld;
use crate::{ir, Error};

/// The target we compile for. It is Typst's HTML slot because that one is not
/// paginated; nested pictures are laid out under `Target::Paged` as usual.
pub const TARGET: Target = Target::Html;

/// Markers we splice into the source around the paper's own text, so that what
/// a template adds before and after it can be told apart.
pub const BODY_START: &str = "byetex-body-start";
pub const BODY_END: &str = "byetex-body-end";

static ROUTINES: LazyLock<Routines> = LazyLock::new(|| Routines {
    rules,
    eval_string: typst_eval::eval_string,
    eval_closure: lower::front::call::eval_closure,
    realize: typst_realize::realize,
    layout_frame: typst_layout::layout_frame,
    html_module: typst_html::module,
    html_mathml_body: typst_html::html_mathml_body,
    html_span_filled: typst_html::html_span_filled,
});

/// The standard library with our rule table.
pub fn library() -> Library {
    LibraryBuilder::from_routines(&ROUTINES).build()
}

fn rules() -> NativeRuleMap {
    let mut rules = NativeRuleMap::new();
    typst_layout::register(&mut rules);
    macro_rules! inline {
        ($($elem:ty),* $(,)?) => {
            $(rules.register::<$elem>(TARGET, |elem, _, _| Ok(wrap(elem.clone().pack())));)*
        };
    }
    inline!(
        StrongElem,
        EmphElem,
        SubElem,
        SuperElem,
        UnderlineElem,
        OverlineElem,
        StrikeElem,
        HighlightElem,
        SmallcapsElem,
        RefElem,
        CiteGroup,
        FootnoteElem,
        LinkElem,
        DirectLinkElem,
    );
    rules.register::<EquationElem>(TARGET, |elem, _, styles| {
        Ok(wrap_if(elem.block.get(styles), elem.clone().pack()))
    });
    rules.register::<RawElem>(TARGET, |elem, _, styles| {
        Ok(wrap_if(elem.block.get(styles), elem.clone().pack()))
    });
    rules.register::<QuoteElem>(TARGET, |elem, _, styles| {
        Ok(wrap_if(elem.block.get(styles), elem.clone().pack()))
    });
    rules.register(TARGET, LAYOUT_RULE);
    // Reached where the author's rule for cells puts the cell itself.
    rules.register::<TableCell>(TARGET, |elem, _, _| Ok(elem.body.clone()));
    rules.register::<GridCell>(TARGET, |elem, _, _| Ok(elem.body.clone()));
    rules
}

thread_local! {
    /// The part of the column that the place being read has: a cell, a box.
    pub static SHARE: Cell<f64> = const { Cell::new(1.0) };
}

/// `layout(size => …)` gets the size of a column of the paper.
const LAYOUT_RULE: ShowFn<LayoutElem> = |elem, engine, styles| {
    use typst::foundations::{dict, Context};
    use typst::layout::Abs;
    let context = Context::new(elem.location(), Some(styles));
    let size = dict! {
        "width" => Abs::pt(lower::graphic::column_width(styles) * SHARE.get()),
        "height" => Abs::pt(700.0),
    };
    Ok(elem.func.call(engine, context.track(), [size])?.display())
};

/// Text width assumed wherever a paper asks for one, in points.
pub const TEXT_WIDTH_PT: f64 = 480.0;

fn wrap_if(block: bool, elem: Content) -> Content {
    if block {
        BlockElem::packed(elem)
    } else {
        wrap(elem)
    }
}

/// Wraps an inline element so that realization groups it into paragraphs.
fn wrap(elem: Content) -> Content {
    let span = elem.span();
    HtmlElem::new(tag::span)
        .with_body(Some(elem))
        .pack()
        .spanned(span)
}

/// The world as the compiler sees it: one file with body markers added.
struct MarkedWorld<'a> {
    inner: &'a ExportWorld,
    changed: Source,
}

impl World for MarkedWorld<'_> {
    fn library(&self) -> &LazyHash<Library> {
        self.inner.library()
    }
    fn book(&self) -> &LazyHash<FontBook> {
        self.inner.book()
    }
    fn main(&self) -> FileId {
        self.inner.main()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.changed.id() {
            Ok(self.changed.clone())
        } else {
            self.inner.source(id)
        }
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.inner.file(id)
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.inner.font(index)
    }
    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        self.inner.today(offset)
    }
}

/// Marks where the author's own text starts and ends, so that it can be told
/// from what a template prints around it. `None` if nothing wraps the text.
fn mark_body(source: &Source) -> Option<Source> {
    let text = source.text();
    let root = LinkedNode::new(source.root());
    // What is not closed has no end to put a marker at.
    if !source.root().errors_and_warnings().0.is_empty() {
        return None;
    }
    // By their full names: `#let metadata = yaml("paper.yaml")` is common.
    let start = format!("#std.metadata(\"{BODY_START}\")#std.parbreak()");
    let end = format!("#std.parbreak()#std.metadata(\"{BODY_END}\")");
    let mut inserts: Vec<(usize, String)> = Vec::new();

    for node in root.children() {
        // `#show: template.with(…)`, `#show: doc => paper(…, doc)`. Several may
        // follow each other; the text starts after the last one that comes
        // before the first section.
        if let Some(show) = node.cast::<ast::ShowRule>() {
            if show.selector().is_none() && !matches!(show.transform(), ast::Expr::SetRule(_)) {
                inserts.push((node.range().end, format!(";{start}")));
            }
            continue;
        }
        if matches!(node.kind(), SyntaxKind::Heading | SyntaxKind::ModuleInclude) {
            break;
        }
        // `#paper(title: …)[ … ]`: a call whose content block holds the paper.
        if node.kind() == SyntaxKind::FuncCall {
            if let Some(range) = paper_block(&node, text.len()) {
                inserts.push((range.start + 1, start.clone()));
                inserts.push((range.end - 1, end.clone()));
                return Some(splice(source, inserts));
            }
        }
    }
    if inserts.is_empty() {
        return None;
    }
    inserts.push((text.len(), format!("\n{end}")));
    Some(splice(source, inserts))
}

/// The content block of a call that has sections in it, or most of the file.
fn paper_block(call: &LinkedNode, len: usize) -> Option<std::ops::Range<usize>> {
    let args = call.children().find(|n| n.kind() == SyntaxKind::Args)?;
    let mut blocks = Vec::new();
    for arg in args.children() {
        match arg.kind() {
            SyntaxKind::ContentBlock => blocks.push(arg),
            SyntaxKind::Named => blocks.extend(
                arg.children()
                    .filter(|n| n.kind() == SyntaxKind::ContentBlock),
            ),
            _ => {}
        }
    }
    let sections = |block: &LinkedNode| {
        block.children().any(|markup| {
            markup
                .children()
                .any(|n| matches!(n.kind(), SyntaxKind::Heading | SyntaxKind::ModuleInclude))
        })
    };
    // A few lines that include the sections are shorter than the abstract.
    let block = blocks
        .into_iter()
        .max_by_key(|b| (sections(b), b.range().len()))?;
    let has_sections = sections(&block);
    // `#align(center)[= Title]` is a call around a heading, too.
    let is_layout = matches!(
        call.cast::<ast::FuncCall>()?.callee(),
        ast::Expr::Ident(name) if matches!(
            name.as_str(),
            "align" | "block" | "box" | "pad" | "place" | "text" | "figure" | "heading" | "grid"
                | "stack" | "rect" | "move" | "par" | "table" | "columns" | "page"
        )
    );
    // A theorem or an abstract can be most of a short file.
    let whole = args.children().any(|n| n.kind() == SyntaxKind::Named)
        || block
            .children()
            .any(|markup| markup.children().any(|n| n.kind() == SyntaxKind::Parbreak));
    let big = whole && block.range().len() * 2 >= len;
    (has_sections && (big || !is_layout) || big && !is_layout).then(|| block.range())
}

/// Puts text into a source file; the places are in order.
fn splice(source: &Source, inserts: Vec<(usize, String)>) -> Source {
    let text = source.text();
    let mut marked = String::with_capacity(text.len() + 256);
    let mut from = 0;
    for (at, insert) in inserts {
        marked.push_str(&text[from..at]);
        marked.push_str(&insert);
        from = at;
    }
    marked.push_str(&text[from..]);
    Source::new(source.id(), marked)
}

/// Marks the paper's text in the main file, or in the file that the main one
/// includes when the template call is there.
fn mark(world: &ExportWorld, main: &Source) -> Option<Source> {
    let mut queue = vec![main.clone()];
    let mut seen = 0;
    while let Some(source) = queue.pop() {
        if let Some(marked) = mark_body(&source) {
            return Some(marked);
        }
        seen += 1;
        if seen > 40 {
            break;
        }
        let mut included: Vec<Source> = source
            .root()
            .children()
            .filter_map(|n| n.cast::<ast::ModuleInclude>())
            .filter_map(|include| match include.source() {
                ast::Expr::Str(path) => Some(path.get().to_string()),
                _ => None,
            })
            .filter_map(|path| {
                let id = source.id();
                let path = id.get().vpath().parent()?.join(&path).ok()?;
                let id = RootedPath::new(id.get().root().clone(), path).intern();
                world.source(id).ok()
            })
            .collect();
        // Depth first, in the order of the text.
        included.reverse();
        queue.extend(included);
    }
    None
}

/// Ends the paragraph at every `set page`, as the new page does in Typst. For
/// our target the compiler passes over such rules, and the text before and
/// after one would become one paragraph. `None` if there are none.
fn with_page_ends(content: &Content) -> Option<Content> {
    if let Some(sequence) = content.to_packed::<SequenceElem>() {
        let changed: Vec<Option<Content>> = sequence.children.iter().map(with_page_ends).collect();
        if changed.iter().all(Option::is_none) {
            return None;
        }
        let old = sequence.children.iter().cloned();
        let new = changed
            .into_iter()
            .zip(old)
            .map(|(new, old)| new.unwrap_or(old));
        let new: Vec<Content> = new.collect();
        let mut sequence = content.clone();
        sequence.to_packed_mut::<SequenceElem>()?.children = new;
        return Some(sequence);
    }
    let styled = content.to_packed::<StyledElem>()?;
    let inner = with_page_ends(&styled.child);
    let page = styled
        .styles
        .iter()
        .any(|s| s.element() == Some(PageElem::ELEM));
    if inner.is_none() && !page {
        return None;
    }
    let mut new = content.clone();
    if let Some(inner) = inner {
        new.to_packed_mut::<StyledElem>()?.child = inner;
    }
    let end = || ParbreakElem::shared().clone();
    Some(match page {
        true => Content::sequence([end(), new, end()]),
        false => new,
    })
}

/// Compiles the paper and lowers it to the neutral model. `forgiving` when it
/// may go on without the pages.
pub fn evaluate(world: &ExportWorld, forgiving: bool) -> Result<ir::Paper, Error> {
    let main = world.source(world.main()).map_err(|e| {
        let name = world.main().get().vpath().get_without_slash();
        Error::Typst(vec![match e {
            FileError::InvalidUtf8 => format!(
                "{name} is not stored as UTF-8 text; open it in your editor and save it with \
                 the encoding UTF-8"
            ),
            e => format!("{name}: {e}"),
        }])
    })?;
    let marked = mark(world, &main).map(|changed| {
        let inner = world;
        compile(&MarkedWorld { inner, changed }, forgiving)
    });
    let marked = match marked {
        Some(Ok(done)) if done.errors.is_empty() && done.prints => return Ok(done.paper),
        other => other.and_then(Result::ok),
    };
    // A template may trip over the markers; or the paper has an error, which is
    // then reported for the file as the author wrote it.
    let report = |errors: &[SourceDiagnostic]| {
        let mut lines: Vec<String> = errors.iter().map(|e| describe(world, e)).collect();
        lines.dedup();
        lines
    };
    let (plain, errors) = match compile(world, forgiving) {
        Ok(done) if done.errors.is_empty() => {
            let mut paper = done.paper;
            if let Some(error) = done.rejected.first() {
                paper.warnings.push(format!(
                    "Typst cannot print this paper ({}), so the words of its pages could not be \
                     compared with the LaTeX; please read it through.",
                    error.message.trim_end_matches('.')
                ));
            }
            return Ok(paper);
        }
        Ok(mut done) => {
            let errors = std::mem::take(&mut done.errors);
            (Some(done), errors)
        }
        Err(errors) => (None, errors),
    };
    // Only the author's own file knows the lines, so its errors are told unless
    // the marked one has fewer.
    let (best, errors) = match (marked, plain) {
        (Some(a), Some(b)) if a.errors.len() > errors.len() => (b, errors),
        (Some(a), _) if a.errors.len() < errors.len() && a.prints => {
            let errors = a.errors.clone();
            (a, errors)
        }
        (Some(a), _) => (a, errors),
        (None, Some(b)) => (b, errors),
        (None, None) => return Err(Error::Typst(report(&errors))),
    };
    if !best.prints {
        return Err(Error::Typst(report(&errors)));
    }
    // Typst prints the paper, so what fails here is ours to live with.
    let mut paper = best.paper;
    let mut told = Vec::new();
    for error in &errors {
        let line = placed(world, error);
        if told.contains(&line) {
            continue;
        }
        // One mistake may come from several places that read the same part.
        let same = errors.iter().filter(|e| placed(world, e) == line);
        let mut hints = same.flat_map(|e| &e.hints);
        let words = hints.find_map(|h| h.v.strip_prefix(NEAR));
        let near = words.map(|w| format!(" The part starts with “{w}”."));
        paper.warnings.push(format!(
            "A part of the paper asks Typst for something that is only known on its own pages \
             ({line}); please compare that part with your PDF.{}",
            near.unwrap_or_default()
        ));
        told.push(line);
    }
    Ok(paper)
}

/// Starts the hint of an error that has the first words of the part that
/// failed.
pub const NEAR: &str = "near: ";

/// What one reading of the paper gives.
struct Compiled {
    paper: ir::Paper,
    /// What still fails when everything else has settled.
    errors: EcoVec<SourceDiagnostic>,
    /// Typst itself has no errors.
    prints: bool,
    /// Those that it has.
    rejected: EcoVec<SourceDiagnostic>,
}

/// File and line of a place in the paper or in a package.
fn place(world: &dyn World, span: DiagSpan) -> Option<String> {
    use typst::WorldExt;
    let id = span.id()?;
    let range = world.range(span)?;
    let source = world.source(id).ok()?;
    let line = source.lines().byte_to_line(range.start)? + 1;
    let file = id.get().vpath().get_without_slash();
    Some(match id.get().root() {
        VirtualRoot::Project => format!("{file}:{line}"),
        VirtualRoot::Package(package) => format!("{package}/{file}:{line}"),
    })
}

fn placed(world: &dyn World, diag: &SourceDiagnostic) -> String {
    let message: Vec<&str> = diag.message.lines().map(str::trim).collect();
    let message = message.join(" ");
    match place(world, diag.span) {
        Some(place) => format!("{place}: {message}"),
        None => message,
    }
}

/// An error as Typst tells it, with its hints below it.
fn describe(world: &ExportWorld, diag: &SourceDiagnostic) -> String {
    let mut out = placed(world, diag);
    // An error in a package comes from a place in the paper.
    let inside = |span: DiagSpan| {
        span.id()
            .is_some_and(|id| *id.get().root() == VirtualRoot::Project)
    };
    if !inside(diag.span) {
        let mut trace = diag.trace.iter().map(|t| DiagSpan::from(t.span));
        if let Some(at) = trace.find(|s| inside(*s)).and_then(|s| place(world, s)) {
            out.push_str(&format!("\n  hint: it comes from {at}"));
        }
    }
    let missing = diag
        .message
        .strip_prefix("package not found (searched for ");
    let missing = missing.and_then(|m| m.trim_end_matches(')').parse::<PackageSpec>().ok());
    if let Some(package) = missing {
        out = out.replace(
            diag.message.as_str(),
            &format!("the package {package} is not on this computer"),
        );
        out.push_str(&format!("\n  hint: {}", world.advice(&package)));
    }
    for hint in diag.hints.iter().filter(|h| !h.v.starts_with(NEAR)) {
        out.push_str(&format!("\n  hint: {}", hint.v));
    }
    out
}

fn compile(world: &dyn World, forgiving: bool) -> SourceResult<Compiled> {
    let library = world.library();
    let base = StyleChain::new(&library.styles);
    let target = TargetElem::target.set(TARGET).wrap();
    let styles = base.chain(&target);
    let whole = world;
    let world = world.track();

    let main = world.source(world.main()).expect("main was loaded before");
    let traced = Traced::default();
    let mut sink = Sink::new();
    let content = typst_eval::eval(
        world,
        library,
        traced.track(),
        sink.track_mut(),
        Route::default().track(),
        &main,
    )?
    .content();
    let content = with_page_ends(&content).unwrap_or(content);
    let captured = Captured {
        calls: lower::front::call::found(sink.values()),
        pages: lower::front::layout::Pages::new(whole),
    };

    let empty = EmptyIntrospector;
    let untraced = Traced::default();
    let mut previous: Option<PaperIntrospector> = None;
    let rejected = captured.pages.layout().errors.clone();
    let prints = rejected.is_empty();
    if !prints && !forgiving {
        return Err(rejected);
    }
    let pages = NonZeroUsize::new(captured.pages.layout().pages).unwrap_or(NonZeroUsize::MIN);
    // What Typst remembers of the pages is of little use below, and a paper that
    // measures nested boxes fills gigabytes with it.
    comemo::evict(0);
    let mut last = None;
    for _ in 0..MAX_ITERS {
        let constraint = Constraint::new();
        let introspector: &dyn Introspector = match &previous {
            Some(p) => p,
            None => &empty,
        };
        let mut sink = Sink::new();
        let mut engine = Engine {
            library,
            world,
            introspector: Protected::new(introspector.track_with(&constraint)),
            traced: untraced.track(),
            sink: sink.track_mut(),
            route: Route::default(),
        };
        let (paper, nodes, strays) = lower::document(&mut engine, &content, styles, &captured)?;
        let next = PaperIntrospector {
            elements: HtmlIntrospector::new(&nodes),
            strays,
            pages,
            printed: None,
            twins: HashMap::new(),
        }
        .placed(&captured.pages.layout().places);
        let stable = constraint.validate(&next as &dyn Introspector);
        let delayed = sink.delayed();
        previous = Some(next);
        last = Some((paper, delayed));
        if stable {
            break;
        }
    }
    // Some papers never settle; Typst prints those with a warning, and so do we.
    let (mut paper, errors) = last.unwrap_or_default();
    let labelled = previous.map(|p| p.query_labelled()).unwrap_or_default();
    paper.labels = labelled
        .iter()
        .filter_map(|e| Some(lower::label_name(e.label()?)))
        .collect();
    print(&mut paper, captured.pages);
    Ok(Compiled {
        paper,
        errors,
        prints,
        rejected,
    })
}

/// Puts the printed pages beside the paper.
fn print(paper: &mut ir::Paper, pages: lower::front::layout::Pages) {
    let mut printed = pages.print();
    printed.translate(&std::mem::take(&mut paper.formulas));
    paper.printed = printed;
}

/// Answers the paper's questions about itself. There are no pages here, so
/// places are those on the pages that Typst prints.
struct PaperIntrospector {
    elements: HtmlIntrospector,
    strays: lower::strays::Strays,
    pages: NonZeroUsize,
    /// The pages that Typst prints.
    printed: Option<Arc<PagedIntrospector>>,
    /// The elements on those pages that are the same as ours.
    twins: HashMap<Location, Location>,
}

impl PaperIntrospector {
    fn placed(mut self, places: &lower::front::layout::Places) -> Self {
        let ours: Vec<Content> = self.elements.elements().all().cloned().collect();
        let mut near = None;
        for (elem, twin) in ours.iter().zip(places.twins(&ours)) {
            // What only we have stands behind what comes before it.
            near = twin.or(near);
            if let (Some(at), Some(twin)) = (elem.location(), near) {
                self.twins.insert(at, twin);
            }
        }
        self.printed.clone_from(&places.printed);
        self
    }

    /// The same place on the pages.
    fn twin(&self, at: Location) -> Location {
        let home = self.home(at);
        self.twins.get(&home).copied().unwrap_or(home)
    }

    fn place(&self, at: Location) -> Option<PagedPosition> {
        self.printed.as_ref()?.position(self.twin(at))
    }

    /// What the pages have where we have nothing: headers, hidden marks.
    fn on_pages(&self, selector: &Selector) -> Option<(&PagedIntrospector, Selector)> {
        let printed = self.printed.as_deref()?;
        let selector = lower::strays::moved(selector, &|at| self.twin(at));
        (!printed.query(&selector).is_empty()).then_some((printed, selector))
    }

    /// Whether we have nothing of what is asked for; or it is a counter or a
    /// state of the author's whose steps we did not all meet, or met twice.
    fn lacks(&self, selector: &Selector) -> bool {
        let ours = self.elements.query(selector).len();
        let own = matches!(selector, Selector::Elem(elem, Some(_))
            if *elem == CounterUpdateElem::ELEM || *elem == StateUpdateElem::ELEM);
        ours == 0
            || own && {
                let theirs = self.printed.as_ref().map(|p| p.query(selector).len());
                theirs.is_some_and(|n| n > 0 && n != ours)
            }
    }

    fn knows(&self, place: Location) -> bool {
        self.elements.position(place).is_some()
    }

    fn home(&self, place: Location) -> Location {
        self.strays.home(place, |l| self.knows(l))
    }

    fn settle(&self, selector: &Selector) -> Selector {
        self.strays.settle(selector, &|l| self.knows(l))
    }
}

impl Introspector for PaperIntrospector {
    fn query(&self, selector: &Selector) -> EcoVec<Content> {
        let settled = self.settle(selector);
        if self.lacks(&settled) {
            if let Some((printed, selector)) = self.on_pages(selector) {
                return printed.query(&selector);
            }
        }
        self.elements.query(&settled)
    }
    fn query_first(&self, selector: &Selector) -> Option<Content> {
        let found = self.elements.query_first(&self.settle(selector));
        found.or_else(|| {
            let (printed, selector) = self.on_pages(selector)?;
            printed.query_first(&selector)
        })
    }
    fn query_unique(&self, selector: &Selector) -> StrResult<Content> {
        let settled = self.settle(selector);
        match self.elements.query_first(&settled) {
            Some(_) => self.elements.query_unique(&settled),
            None => match self.on_pages(selector) {
                Some((printed, selector)) => printed.query_unique(&selector),
                None => self.elements.query_unique(&settled),
            },
        }
    }
    fn query_label(&self, label: Label) -> StrResult<&Content> {
        match &self.printed {
            Some(printed) if self.elements.label_count(label) == 0 => printed.query_label(label),
            _ => self.elements.query_label(label),
        }
    }
    fn query_labelled(&self) -> EcoVec<Content> {
        self.elements.query_labelled()
    }
    fn query_count_before(&self, selector: &Selector, end: Location) -> usize {
        let settled = self.settle(selector);
        if self.lacks(&settled) {
            if let Some((printed, selector)) = self.on_pages(selector) {
                return printed.query_count_before(&selector, self.twin(end));
            }
        }
        self.elements.query_count_before(&settled, self.home(end))
    }
    fn label_count(&self, label: Label) -> usize {
        match (self.elements.label_count(label), &self.printed) {
            (0, Some(printed)) => printed.label_count(label),
            (count, _) => count,
        }
    }
    fn locator(&self, key: u128, base: Location) -> Option<Location> {
        let base = self.home(base);
        let found = self.elements.locator(key, base)?;
        // The number of a figure is read at the figure. The next element that
        // comes from its numbering belongs to another one.
        let whole = self.elements.query_first(&Selector::Location(base));
        let closed = whole.is_some_and(|e| e.is::<FigureElem>() || e.is::<HeadingElem>());
        let within = Selector::Within {
            selector: Arc::new(Selector::Location(found)),
            ancestor: Arc::new(Selector::Location(base)),
        };
        let own = !closed || self.elements.query_first(&within).is_some();
        own.then_some(found)
    }
    fn pages(&self, _: Location) -> Option<NonZeroUsize> {
        Some(self.pages)
    }
    fn page(&self, at: Location) -> Option<NonZeroUsize> {
        Some(self.place(at).map_or(NonZeroUsize::MIN, |p| p.page))
    }
    fn position(&self, location: Location) -> Option<DocumentPosition> {
        self.place(location).map(DocumentPosition::Paged)
    }
    fn page_numbering(&self, at: Location) -> Option<&Numbering> {
        self.printed.as_ref()?.page_numbering(self.twin(at))
    }
    fn page_supplement(&self, at: Location) -> Option<&Content> {
        self.printed.as_ref()?.page_supplement(self.twin(at))
    }
    fn anchor(&self, _: Location) -> Option<&EcoString> {
        None
    }
    fn document(&self, _: Location) -> Option<Location> {
        None
    }
    fn path(&self, _: Location) -> Option<&VirtualPath> {
        None
    }
}
