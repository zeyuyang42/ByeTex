//! Runs the Typst compiler over the paper and hands the result to [`lower`].
//!
//! This mirrors `typst::compile`, with two changes. The rule table is ours: for
//! the target we run under, only inline elements have a rule, and all it does
//! is wrap them so that paragraphs still form around them. Everything else
//! arrives untouched, after the user's own show rules. And the paper's
//! `#show: template.with(…)` call is traced, so its arguments (title, authors,
//! abstract, …) reach [`lower::front`] as values rather than as centred text.

use std::num::NonZeroUsize;
use std::sync::LazyLock;

use comemo::{Constraint, Track};
use ecow::{EcoString, EcoVec};
use typst::diag::{FileResult, SourceDiagnostic, SourceResult, StrResult};
use typst::engine::{Engine, Route, Sink, Traced};
use typst::foundations::{
    Bytes, Content, Datetime, Duration, Label, NativeElement, NativeRuleMap, Selector, ShowFn,
    StyleChain, Target, TargetElem, Value,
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
use typst::syntax::ast::{self, AstNode};
use typst::syntax::{FileId, LinkedNode, Source, Span, SyntaxKind, VirtualPath};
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
    eval_closure: typst_eval::eval_closure,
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

/// The world as the compiler sees it: the main file with body markers added.
struct MarkedWorld<'a> {
    inner: &'a ExportWorld,
    main: Source,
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
        if id == self.main.id() {
            Ok(self.main.clone())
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

/// Finds the paper's template call and marks where its own text starts and
/// ends. Returns the marked source and the span of the template expression.
fn mark_body(source: Source) -> (Source, Option<Span>) {
    let text = source.text().to_string();
    let root = LinkedNode::new(source.root());
    let marker = |name: &str| format!("#metadata(\"{name}\")");

    // `#show: template.with(…)`: the last selector-less show rule whose
    // transform is a call or a name, at the top level of the file.
    let mut found = None;
    for node in root.children() {
        if let Some(show) = node.cast::<ast::ShowRule>() {
            let transform = show.transform();
            if show.selector().is_none()
                && matches!(
                    transform,
                    ast::Expr::FuncCall(_) | ast::Expr::Ident(_) | ast::Expr::FieldAccess(_)
                )
            {
                found = Some((node.range(), transform.to_untyped().span()));
            }
        }
    }
    if let Some((range, _)) = found {
        let mut marked = String::with_capacity(text.len() + 80);
        marked.push_str(&text[..range.end]);
        marked.push(';');
        marked.push_str(&marker(BODY_START));
        marked.push_str(&text[range.end..]);
        marked.push('\n');
        marked.push_str(&marker(BODY_END));
        let source = Source::new(source.id(), marked);
        // Spans are renumbered on parsing, so look the expression up again.
        let span = LinkedNode::new(source.root())
            .children()
            .filter(|n| n.kind() == SyntaxKind::ShowRule && n.range().start == range.start)
            .find_map(|n| {
                n.cast::<ast::ShowRule>()
                    .map(|s| s.transform().to_untyped().span())
            });
        return (source, span);
    }

    // `#paper(title: …)[ … ]`: a top-level call whose trailing content block
    // holds most of the file.
    for node in root.children() {
        let Some(call) = node.cast::<ast::FuncCall>() else {
            continue;
        };
        let args = node.children().find(|n| n.kind() == SyntaxKind::Args);
        let Some(block) = args.and_then(|args| {
            args.children()
                .filter(|n| n.kind() == SyntaxKind::ContentBlock)
                .last()
        }) else {
            continue;
        };
        let range = block.range();
        if range.len() * 2 < text.len() {
            continue;
        }
        let mut marked = String::with_capacity(text.len() + 80);
        marked.push_str(&text[..range.start + 1]);
        marked.push_str(&marker(BODY_START));
        marked.push_str(&text[range.start + 1..range.end - 1]);
        marked.push_str(&marker(BODY_END));
        marked.push_str(&text[range.end - 1..]);
        let _ = call;
        return (Source::new(source.id(), marked), None);
    }
    (source, None)
}

/// Compiles the paper and lowers it to the neutral model.
pub fn evaluate(world: &ExportWorld) -> Result<ir::Paper, Error> {
    let main = world
        .source(world.main())
        .map_err(|e| Error::Typst(vec![format!("{e}")]))?;
    let (main, template) = mark_body(main);
    let world = MarkedWorld { inner: world, main };
    compile(&world, template).map_err(|errors| {
        let mut lines: Vec<String> = errors.iter().map(|e| describe(&world, e)).collect();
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

fn compile(world: &dyn World, template: Option<Span>) -> SourceResult<ir::Paper> {
    let library = world.library();
    let base = StyleChain::new(&library.styles);
    let target = TargetElem::target.set(TARGET).wrap();
    let styles = base.chain(&target);
    let world = world.track();

    let main = world.source(world.main()).expect("main was loaded before");
    let traced = Traced::new(template.unwrap_or(Span::detached()));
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
        template: sink
            .values()
            .into_iter()
            .find_map(|(value, _)| match value {
                Value::Func(func) => Some(func),
                _ => None,
            }),
    };

    let empty = EmptyIntrospector;
    let untraced = Traced::default();
    let mut previous: Option<PaperIntrospector> = None;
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
        let (paper, nodes) = lower::document(&mut engine, &content, styles, &captured)?;
        let next = PaperIntrospector(HtmlIntrospector::new(&nodes));
        let stable = constraint.validate(&next as &dyn Introspector);
        let delayed = sink.delayed();
        if stable {
            return if delayed.is_empty() {
                Ok(paper)
            } else {
                Err(delayed)
            };
        }
        previous = Some(next);
        last = Some((paper, delayed));
    }
    // Some papers never settle; Typst prints those with a warning, and so do we.
    match last {
        Some((_, delayed)) if !delayed.is_empty() => Err(delayed),
        Some((paper, _)) => Ok(paper),
        None => Ok(ir::Paper::default()),
    }
}

/// Answers the paper's questions about itself. There are no pages, so every
/// element reports page 1, which keeps `here().page()` working.
struct PaperIntrospector(HtmlIntrospector);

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
        Some(NonZeroUsize::MIN)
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
