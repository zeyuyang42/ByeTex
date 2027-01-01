//! Cross-references, citations and links.

use typst::diag::SourceResult;
use typst::foundations::Packed;
use typst::foundations::{Content, ContextElem, NativeElement, Selector, Smart, StyleChain, Value};
use typst::introspection::{QueryIntrospection, SplitLocator, TagElem};
use typst::layout::PageElem;
use typst::math::EquationElem;
use typst::model::{
    BibliographyElem, CitationForm, CiteElem, CiteGroup, Destination, FigureElem, FigureKind,
    FootnoteElem, HeadingElem, LinkElem, LinkTarget, RefElem, RefForm, Supplement,
};

use typst::routines::Pair;
use typst::text::LocalName;

use super::{label_name, Ctx};
use crate::ir::{self, Inline, Inlines, RefTarget};

/// What a show rule made of a reference: plain words, and the words as text.
pub struct Shown {
    pub text: String,
    pub body: Inlines,
}

pub fn reference(
    ctx: &mut Ctx,
    elem: &Packed<RefElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
    shown: Option<Shown>,
    out: &mut Inlines,
) -> SourceResult<()> {
    let found = ctx.engine.introspect(QueryIntrospection(
        Selector::Label(elem.target),
        elem.span(),
    ));
    let custom = match elem.supplement.get_ref(styles) {
        Smart::Custom(Some(Supplement::Content(content))) => {
            Some(ctx.inlines(content, locator, styles)?)
        }
        Smart::Custom(None) => Some(Vec::new()),
        _ => None,
    };
    // One word for each kind of thing: `ref.supplement` as a function.
    let by_kind = match elem.supplement.get_ref(styles) {
        Smart::Custom(Some(word @ Supplement::Func(_))) => Some(word),
        _ => None,
    };
    let Some(target) = found.first() else {
        // Not a place in the paper, so it is a bibliography key.
        if BibliographyElem::has(ctx.engine, elem.target, elem.span()) {
            // `show ref: it => [Source: #cite(form: "prose", it.target)]`
            let own = shown.filter(|s| {
                let worded = s.text.chars().any(char::is_alphabetic);
                form_of_cite(&s.body).is_some_and(|f| worded || f != ir::CiteForm::Normal)
            });
            if let Some(own) = own {
                out.extend(own.body);
                return Ok(());
            }
            out.push(Inline::Cite(ir::Cite {
                items: vec![ir::CiteItem {
                    key: label_name(elem.target),
                    supplement: custom.filter(|c| !c.is_empty()),
                    shown: Vec::new(),
                }],
                form: ir::CiteForm::Normal,
            }));
        }
        // A rule of the paper makes its own citations of such keys. Without one
        // this is the first pass and the target is not known yet.
        else if let Some(shown) = shown {
            out.extend(shown.body);
        }
        return Ok(());
    };
    let page = elem.form.get(styles) == RefForm::Page;
    let kind = classify(ctx, target);
    // `note 12` in the text, where the paper's own rule does not raise it.
    let level = kind == RefTarget::Footnote
        && shown.as_ref().is_some_and(|s| {
            !is_raised(&s.body) && words_before_number(&s.text).is_some_and(|w| w.len() < 20)
        });
    if kind == RefTarget::Footnote && !level {
        out.push(Inline::FootnoteRef(label_name(elem.target)));
        return Ok(());
    }
    let is_custom = custom.is_some();
    let mut supplement = match custom {
        Some(custom) => custom,
        None => match by_kind {
            Some(word) => {
                let word = word.resolve(ctx.engine, styles, [target.clone()])?;
                ctx.inlines(&word, locator, styles)?
            }
            None if page => page_word(ctx, styles, locator)?,
            None => default_supplement(ctx, target, styles, locator)?,
        },
    };
    if let Some(words) = words_of_number(ctx, target) {
        let said = super::front::text::plain(&supplement);
        let said = said.trim();
        if said.is_empty() || said.eq_ignore_ascii_case("section") {
            supplement = vec![Inline::Text(words)];
        }
    }
    if let (Some(shown), RefTarget::Other) = (&shown, &kind) {
        let last = shown.text.split_whitespace().last().unwrap_or_default();
        let number = last.trim_matches(|c: char| !c.is_alphanumeric());
        if number.contains(|c: char| c.is_ascii_digit()) {
            ctx.shown_numbers
                .insert(label_name(elem.target), number.to_string());
        }
    }
    let (before, after) = match &shown {
        Some(shown) if !is_custom => signs_around(&shown.text),
        _ => Default::default(),
    };
    if let Some(shown) = shown {
        match words_before_number(&shown.text) {
            // The paper's own rule prints other words, or none.
            Some(words) if !is_custom => {
                supplement = match words.is_empty() {
                    true => Vec::new(),
                    false => vec![Inline::Text(words)],
                }
            }
            Some(_) => {}
            // It prints no number at all, e.g. the title of the section.
            None if shown.text.chars().any(char::is_alphabetic) => {
                let body = match shown.body {
                    // The rule links by itself.
                    body if matches!(body.as_slice(), [Inline::Jump { .. }]) => body,
                    body => vec![Inline::Jump {
                        label: label_name(elem.target),
                        body,
                    }],
                };
                out.extend(body);
                return Ok(());
            }
            None => {}
        }
    }
    if !before.is_empty() {
        out.push(Inline::Text(before));
    }
    out.push(Inline::Ref(ir::Ref {
        label: label_name(elem.target),
        target: kind,
        supplement,
        custom: is_custom,
        page,
        part: false,
    }));
    if !after.is_empty() {
        out.push(Inline::Text(after));
    }
    Ok(())
}

fn is_raised(body: &[Inline]) -> bool {
    body.iter().any(|i| match i {
        Inline::Super(_) | Inline::FootnoteRef(_) => true,
        Inline::Jump { body, .. } | Inline::Link { body, .. } => is_raised(body),
        Inline::Strong(b) | Inline::Emph(b) | Inline::Colored(_, b) => is_raised(b),
        _ => false,
    })
}

/// The word that the numbering of a heading brings along: `Appendix A`.
fn words_of_number(ctx: &mut Ctx, target: &Content) -> Option<String> {
    let heading = target.to_packed::<HeadingElem>()?;
    let styles = StyleChain::default();
    let numbering = heading.numbering.get_ref(styles).as_ref()?;
    if !matches!(numbering, typst::model::Numbering::Func(_)) {
        return None;
    }
    let number = super::block::whole_number(ctx, heading, styles)?;
    let words = words_before_number(number.trim_end_matches([':', '.', ' ']))?;
    let mut chars = words.chars();
    let first = chars.next().filter(|c| c.is_alphabetic())?;
    // `APPENDIX A` is the look of the heading.
    let loud = words.chars().all(|c| !c.is_lowercase());
    Some(match loud {
        true => format!("{first}{}", chars.as_str().to_lowercase()),
        false => words,
    })
}

/// The words in `Fig. 3a`, `Eq. (2.1)`, `(4)`; `None` when there is no number.
fn form_of_cite(body: &[Inline]) -> Option<ir::CiteForm> {
    body.iter().find_map(|inline| match inline {
        Inline::Cite(cite) => Some(cite.form),
        Inline::Strong(b) | Inline::Emph(b) | Inline::Super(b) | Inline::Colored(_, b) => {
            form_of_cite(b)
        }
        _ => None,
    })
}

/// `第` and `章` of `第3章`, which stand without a space. Of `2章1節` the last.
fn signs_around(text: &str) -> (String, String) {
    let sign = |c: &char| super::front::words::is_east_asian(*c);
    let Some(word) = text.split_whitespace().last() else {
        return Default::default();
    };
    let inner = word.trim_matches(|c| sign(&c));
    if !inner.contains(|c: char| c.is_ascii_digit()) {
        return Default::default();
    }
    let before = word.chars().take_while(sign).collect();
    let after: String = word.chars().rev().take_while(sign).collect();
    (before, after.chars().rev().collect())
}

fn words_before_number(text: &str) -> Option<String> {
    let text = text.replace('§', "§ ");
    let text = text.trim();
    let is_number = |token: &str| {
        let core = token.trim_matches(|c: char| "()[].,;:§".contains(c));
        core.chars().any(|c| c.is_ascii_digit())
            || (!core.is_empty() && core.chars().all(|c| "IVXLC".contains(c)))
            || (core.len() == 1 && core.chars().all(|c| c.is_ascii_uppercase()))
    };
    let blank = |c: char| c.is_whitespace();
    let mut words: Vec<&str> = text.split(blank).filter(|t| !t.is_empty()).collect();
    if !words.last().copied().is_some_and(is_number) {
        return None;
    }
    if words.pop().is_some_and(|number| number.starts_with('§')) {
        words.push("§");
    }
    Some(words.join(" "))
}

/// Whether something in the paper links to this label.
pub fn is_jump_target(ctx: &mut Ctx, label: typst::foundations::Label) -> bool {
    if ctx.jumps.is_none() {
        let span = typst::syntax::Span::detached();
        let mut jumps = std::collections::HashSet::new();
        for elem in [LinkElem::ELEM, RefElem::ELEM] {
            let found = ctx
                .engine
                .introspect(QueryIntrospection(Selector::Elem(elem, None), span));
            for item in found {
                if let Some(link) = item.to_packed::<LinkElem>() {
                    if let LinkTarget::Label(label) = &link.dest {
                        jumps.insert(label_name(*label));
                    }
                } else if let Some(r) = item.to_packed::<RefElem>() {
                    jumps.insert(label_name(r.target));
                }
            }
        }
        ctx.jumps = Some(jumps);
    }
    ctx.jumps
        .as_ref()
        .is_some_and(|jumps| jumps.contains(&label_name(label)))
}

/// Packages that number the rows of an equation set an empty figure next to
/// each, which carries the label.
pub fn numbers_a_row(figure: &Packed<FigureElem>) -> bool {
    matches!(
        figure.kind.get_ref(StyleChain::default()),
        Smart::Custom(FigureKind::Elem(elem)) if *elem == EquationElem::ELEM
    )
}

/// What kind of thing a label sits on.
fn classify(ctx: &mut Ctx, target: &Content) -> RefTarget {
    if let Some(heading) = target.to_packed::<HeadingElem>() {
        let level = heading.resolve_level(StyleChain::default()).get();
        // Appendix headings are recognised when they are lowered; the numbering
        // travels with the materialized element.
        let appendix = matches!(
            heading.numbering.get_ref(StyleChain::default()),
            Some(typst::model::Numbering::Pattern(p))
                if p.pieces.first().is_some_and(|(_, k)|
                    k.shorthand() == Some("A"))
        ) || matches!(
            heading.numbering.get_ref(StyleChain::default()),
            Some(typst::model::Numbering::Func(_))
        ) && in_appendix(ctx, target);
        if appendix {
            RefTarget::Appendix { level }
        } else {
            RefTarget::Heading { level }
        }
    } else if target.is::<EquationElem>()
        || target.to_packed::<FigureElem>().is_some_and(numbers_a_row)
    {
        RefTarget::Equation
    } else if let Some(figure) = target
        .to_packed::<FigureElem>()
        .filter(|f| !numbers_a_row(f))
    {
        match super::figure::role(figure) {
            super::figure::Role::Theorem(kind) => RefTarget::Theorem(kind),
            super::figure::Role::Algorithm => RefTarget::Algorithm,
            super::figure::Role::Float(kind) => RefTarget::Figure(kind),
        }
    } else if target.is::<FootnoteElem>() {
        RefTarget::Footnote
    } else {
        RefTarget::Other
    }
}

/// Whether a heading stands behind the one that is numbered `A`, with other
/// numbered sections before that.
fn in_appendix(ctx: &mut Ctx, heading: &Content) -> bool {
    if ctx.appendix.is_none() {
        let span = typst::syntax::Span::detached();
        let all = ctx.engine.introspect(QueryIntrospection(
            Selector::Elem(HeadingElem::ELEM, None),
            span,
        ));
        let mut found = std::collections::HashSet::new();
        let mut sections = 0;
        for item in &all {
            let Some(heading) = item.to_packed::<HeadingElem>() else {
                continue;
            };
            let styles = StyleChain::default();
            let numbered = heading.numbering.get_ref(styles).is_some();
            if found.is_empty() && numbered && heading.resolve_level(styles).get() == 1 {
                if sections == 0 || !super::block::is_lettered(ctx, heading, styles) {
                    sections += 1;
                    continue;
                }
                found.extend(item.location());
            } else if !found.is_empty() {
                found.extend(item.location());
            }
        }
        ctx.appendix = Some(found);
    }
    heading.location().is_some_and(|l| {
        ctx.appendix
            .as_ref()
            .is_some_and(|found| found.contains(&l))
    })
}

/// `context counter(page).at(<x>).first()` prints the page of something: a
/// live number in LaTeX. Returns it with the index of the end tag.
pub fn page_number(
    ctx: &mut Ctx,
    elem: &Content,
    pairs: &[Pair],
    at: usize,
) -> Option<(ir::Ref, usize)> {
    use typst::World;
    elem.to_packed::<ContextElem>()?;
    let end = super::end_of(pairs, at + 1, elem.location()?)?;
    let mut shown = String::new();
    for (inner, _) in &pairs[at + 1..end] {
        if !inner.is::<TagElem>() {
            shown.push_str(&inner.plain_text());
        }
    }
    if shown.is_empty() || !shown.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let source = ctx.engine.world.source(elem.span().id()?).ok()?;
    let code = source.text().get(source.find(elem.span())?.range())?;
    let page = code.contains("counter(page)") && code.contains(".at(") || code.contains(".page()");
    let mut labels = code.split('<').skip(1).filter_map(|rest| {
        let (name, _) = rest.split_once('>')?;
        let ok = |c: char| c.is_alphanumeric() || "-_:.".contains(c);
        (!name.is_empty() && name.chars().all(ok)).then_some(name)
    });
    let (Some(name), None, true) = (labels.next(), labels.next(), page) else {
        return None;
    };
    let label = typst::foundations::Label::new(typst::utils::PicoStr::intern(name))?;
    let found = ctx
        .engine
        .introspect(QueryIntrospection(Selector::Label(label), elem.span()));
    let target = classify(ctx, found.first()?);
    (!matches!(target, RefTarget::Other | RefTarget::Footnote)).then(|| {
        let page = ir::Ref {
            label: name.to_string(),
            target,
            supplement: Vec::new(),
            custom: true,
            page: true,
            part: false,
        };
        (page, end)
    })
}

/// The word Typst puts before the number: `Section`, `Fig.`, …
/// `page` in front of the number of a page.
fn page_word(
    ctx: &mut Ctx,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Inlines> {
    match styles.get_ref(PageElem::supplement) {
        Smart::Custom(Some(word)) => ctx.inlines(word, locator, styles),
        Smart::Custom(None) => Ok(Vec::new()),
        Smart::Auto => Ok(vec![Inline::Text(PageElem::local_name_in(styles).into())]),
    }
}

fn default_supplement(
    ctx: &mut Ctx,
    target: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Inlines> {
    match target.field_by_name("supplement") {
        Ok(Value::Content(content)) => ctx.inlines(&content, locator, styles),
        Ok(Value::Func(func)) => {
            use comemo::Track;
            let context = typst::foundations::Context::new(target.location(), Some(styles));
            let content = func
                .call(ctx.engine, context.track(), [target.clone()])?
                .display();
            ctx.inlines(&content, locator, styles)
        }
        _ => Ok(Vec::new()),
    }
}

pub fn cites(
    ctx: &mut Ctx,
    children: &[Content],
    group_elem: Option<&Packed<CiteGroup>>,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Inlines,
) -> SourceResult<()> {
    let mut groups: Vec<ir::Cite> = Vec::new();
    for child in children {
        let Some(cite) = child.to_packed::<CiteElem>() else {
            continue;
        };
        let form = match cite.form.get(styles) {
            None => ir::CiteForm::Hidden,
            Some(CitationForm::Normal) => ir::CiteForm::Normal,
            Some(CitationForm::Prose) => ir::CiteForm::Prose,
            Some(CitationForm::Full) => ir::CiteForm::Full,
            Some(CitationForm::Author) => ir::CiteForm::Author,
            Some(CitationForm::Year) => ir::CiteForm::Year,
        };
        let supplement = match cite.supplement.get_ref(styles) {
            Some(content) => Some(ctx.inlines(content, locator, styles)?),
            None => None,
        };
        let item = ir::CiteItem {
            key: label_name(cite.key),
            supplement,
            shown: Vec::new(),
        };
        match groups.last_mut() {
            Some(group) if group.form == form => group.items.push(item),
            _ => groups.push(ir::Cite {
                items: vec![item],
                form,
            }),
        }
    }
    // What is only listed prints nothing; the words are of what is before it.
    let printed = |c: &&mut ir::Cite| c.form != ir::CiteForm::Hidden;
    if let (Some(cite), Some(elem)) = (groups.iter_mut().rev().find(printed), group_elem) {
        let spelled = cite.form != ir::CiteForm::Normal;
        if spelled && elem.location().is_some() {
            // Fails until the compiler has seen the bibliography once.
            let content = elem.realize(ctx.engine).unwrap_or_default();
            let mut shown = ctx.plain_inlines(&content, locator, styles)?;
            if cite.form == ir::CiteForm::Prose {
                shown = without_number(shown);
            }
            if let Some(item) = cite.items.first_mut() {
                item.shown = shown;
            }
        }
    }
    out.extend(groups.into_iter().map(Inline::Cite));
    Ok(())
}

/// `Knuth [3]` or `Knuth (1984)` → `Knuth`.
fn without_number(mut body: Inlines) -> Inlines {
    while let Some(last) = body.last_mut() {
        match last {
            Inline::Text(text) => {
                let open = text.rfind(['(', '[']);
                if let Some(at) = open {
                    text.truncate(at);
                    *text = text.trim_end().to_string();
                    break;
                }
                let filler = |c: char| c.is_whitespace() || c.is_ascii_digit() || ")],".contains(c);
                if !text.chars().all(filler) {
                    break;
                }
                body.pop();
            }
            Inline::Super(_) | Inline::NoBreakSpace | Inline::Jump { .. } => {
                body.pop();
            }
            _ => break,
        }
    }
    body.retain(|i| !matches!(i, Inline::Text(t) if t.is_empty()));
    body
}

/// A plain citation of one key.
pub fn cite_label(key: String) -> Inline {
    Inline::Cite(ir::Cite {
        items: vec![ir::CiteItem {
            key,
            supplement: None,
            shown: Vec::new(),
        }],
        form: ir::CiteForm::Normal,
    })
}

pub fn link(
    ctx: &mut Ctx,
    elem: &Packed<LinkElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Inlines,
) -> SourceResult<()> {
    let body = undecorated(ctx.plain_inlines(&elem.body, locator, styles)?);
    match &elem.dest {
        LinkTarget::Dest(Destination::Url(url)) => {
            out.push(Inline::Link {
                url: url.clone().into_inner().to_string(),
                body,
            });
        }
        LinkTarget::Label(label) => {
            out.push(Inline::Jump {
                label: label_name(*label),
                body,
            });
        }
        // A link to a place that some element of the paper sits at.
        LinkTarget::Dest(Destination::Location(location)) => {
            let found = ctx.engine.introspect(QueryIntrospection(
                Selector::Location(*location),
                elem.span(),
            ));
            match found.first().and_then(|target| target.label()) {
                Some(label) => out.push(Inline::Jump {
                    label: label_name(label),
                    body,
                }),
                None => out.extend(body),
            }
        }
        LinkTarget::Dest(_) => out.extend(body),
    }
    Ok(())
}

/// How links look is up to the class: colour and underline go.
fn undecorated(mut body: Inlines) -> Inlines {
    loop {
        body = match body.as_mut_slice() {
            [Inline::Colored(_, inner) | Inline::Underline(inner)] => std::mem::take(inner),
            _ => return body,
        };
    }
}
