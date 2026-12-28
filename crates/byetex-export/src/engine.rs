//! Runs the Typst compiler over the paper and hands the result to [`lower`].
//!
//! This mirrors `typst::compile`, with two changes. The rule table is ours: for
//! the target we run under, only inline elements have a rule, and all it does
//! is wrap them so that paragraphs still form around them. Everything else
//! arrives untouched, after the user's own show rules. And calls of the
//! paper's functions pass by [`lower::front::call`], so that a template's
//! arguments (title, authors, abstract, …) reach us as values rather than as
//! centred text.

use std::num::NonZeroUsize;
use std::sync::LazyLock;

use comemo::{Constraint, Track};
use ecow::{EcoString, EcoVec};
use typst::diag::{FileResult, SourceDiagnostic, SourceResult, StrResult};
use typst::engine::{Engine, Route, Sink, Traced};
use typst::foundations::{
    Bytes, Content, Datetime, Duration, Label, NativeElement, NativeRuleMap, Selector, ShowFn,
    StyleChain, Target, TargetElem,
};
use typst::introspection::{
    DocumentPosition, EmptyIntrospector, Introspector, Location, MAX_ITERS,
};
use typst::layout::{BlockElem, LayoutElem};
use typst::math::EquationElem;
use typst::model::{
    CiteGroup, DirectLinkElem, EmphElem, FootnoteElem, LinkElem, Numbering, QuoteElem, RefElem,
    StrongElem,
};
use typst::routines::Routines;
use typst::syntax::ast;
use typst::syntax::{FileId, LinkedNode, RootedPath, Source, SyntaxKind, VirtualPath};
use typst::text::{
    Font, FontBook, HighlightElem, OverlineElem, RawElem, SmallcapsElem, StrikeElem, SubElem,
    SuperElem, UnderlineElem,
};
use typst::utils::{LazyHash, Protected};
use typst::{Library, World};
use typst_html::{tag, HtmlElem, HtmlIntrospector};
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
    rules
}

/// `layout(size => …)` gets the size of an ordinary one-column text block.
const LAYOUT_RULE: ShowFn<LayoutElem> = |elem, engine, styles| {
    use typst::foundations::{dict, Context};
    use typst::layout::Abs;
    let context = Context::new(elem.location(), Some(styles));
    let size = dict! {
        "width" => Abs::pt(TEXT_WIDTH_PT),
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
    let start = format!("#metadata(\"{BODY_START}\")#parbreak()");
    let end = format!("#parbreak()#metadata(\"{BODY_END}\")");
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

/// Compiles the paper and lowers it to the neutral model.
pub fn evaluate(world: &ExportWorld) -> Result<ir::Paper, Error> {
    let main = world
        .source(world.main())
        .map_err(|e| Error::Typst(vec![format!("{e}")]))?;
    if let Some(marked) = mark(world, &main) {
        let world = MarkedWorld {
            inner: world,
            changed: marked,
        };
        if let Ok(paper) = compile(&world) {
            return Ok(paper);
        }
        // A template may trip over the markers; or the paper has an error,
        // which is then reported for the file as the author wrote it.
    }
    compile(world).map_err(|errors| {
        let mut lines: Vec<String> = errors.iter().map(|e| describe(world, e)).collect();
        lines.dedup();
        Error::Typst(lines)
    })
}

fn describe(world: &dyn World, diag: &SourceDiagnostic) -> String {
    use typst::WorldExt;
    let place = diag.span.id().and_then(|id| {
        let range = world.range(diag.span)?;
        let source = world.source(id).ok()?;
        let line = source.lines().byte_to_line(range.start)? + 1;
        Some(format!("{}:{line}: ", id.get().vpath().get_without_slash()))
    });
    format!("{}{}", place.unwrap_or_default(), diag.message)
}

fn compile(world: &dyn World) -> SourceResult<ir::Paper> {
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
    let captured = Captured {
        calls: lower::front::call::found(sink.values()),
        pages: lower::front::layout::Pages::new(whole),
    };

    let empty = EmptyIntrospector;
    let untraced = Traced::default();
    let mut previous: Option<PaperIntrospector> = None;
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
        let (mut paper, nodes) = lower::document(&mut engine, &content, styles, &captured)?;
        let next = PaperIntrospector(HtmlIntrospector::new(&nodes), pages);
        let stable = constraint.validate(&next as &dyn Introspector);
        let delayed = sink.delayed();
        if stable {
            if !delayed.is_empty() {
                return Err(delayed);
            }
            print(&mut paper, captured.pages);
            return Ok(paper);
        }
        previous = Some(next);
        last = Some((paper, delayed));
    }
    // Some papers never settle; Typst prints those with a warning, and so do we.
    match last {
        Some((_, delayed)) if !delayed.is_empty() => Err(delayed),
        Some((mut paper, _)) => {
            print(&mut paper, captured.pages);
            Ok(paper)
        }
        None => Ok(ir::Paper::default()),
    }
}

/// Puts the printed pages beside the paper.
fn print(paper: &mut ir::Paper, pages: lower::front::layout::Pages) {
    let mut printed = pages.print();
    printed.translate(&std::mem::take(&mut paper.formulas));
    paper.printed = printed;
}

/// Answers the paper's questions about itself. There are no pages, so every
/// element reports page 1, which keeps `here().page()` working. How many there
/// are is known, for papers that print it.
struct PaperIntrospector(HtmlIntrospector, NonZeroUsize);

impl Introspector for PaperIntrospector {
    fn query(&self, selector: &Selector) -> EcoVec<Content> {
        self.0.query(selector)
    }
    fn query_first(&self, selector: &Selector) -> Option<Content> {
        self.0.query_first(selector)
    }
    fn query_unique(&self, selector: &Selector) -> StrResult<Content> {
        self.0.query_unique(selector)
    }
    fn query_label(&self, label: Label) -> StrResult<&Content> {
        self.0.query_label(label)
    }
    fn query_labelled(&self) -> EcoVec<Content> {
        self.0.query_labelled()
    }
    fn query_count_before(&self, selector: &Selector, end: Location) -> usize {
        self.0.query_count_before(selector, end)
    }
    fn label_count(&self, label: Label) -> usize {
        self.0.label_count(label)
    }
    fn locator(&self, key: u128, base: Location) -> Option<Location> {
        self.0.locator(key, base)
    }
    fn pages(&self, _: Location) -> Option<NonZeroUsize> {
        Some(self.1)
    }
    fn page(&self, _: Location) -> Option<NonZeroUsize> {
        Some(NonZeroUsize::MIN)
    }
    fn position(&self, location: Location) -> Option<DocumentPosition> {
        self.0
            .elements()
            .position(location)
            .cloned()
            .map(DocumentPosition::Html)
    }
    fn page_numbering(&self, _: Location) -> Option<&Numbering> {
        None
    }
    fn page_supplement(&self, _: Location) -> Option<&Content> {
        None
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
