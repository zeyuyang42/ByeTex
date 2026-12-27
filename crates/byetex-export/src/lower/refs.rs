//! Cross-references, citations and links.

use typst::diag::SourceResult;
use typst::foundations::Packed;
use typst::foundations::{Content, NativeElement, Selector, Smart, StyleChain, Value};
use typst::introspection::{QueryIntrospection, SplitLocator};
use typst::math::EquationElem;
use typst::model::{
    BibliographyElem, CitationForm, CiteElem, Destination, FigureElem, FigureKind, FootnoteElem,
    HeadingElem, LinkElem, LinkTarget, RefElem, RefForm, Supplement,
};

use super::{label_name, Ctx};
use crate::ir::{self, Inline, Inlines, RefTarget};

pub fn reference(
    ctx: &mut Ctx,
    elem: &Packed<RefElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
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
    let Some(target) = found.first() else {
        // Not a place in the paper, so it is a bibliography key.
        if BibliographyElem::has(ctx.engine, elem.target, elem.span()) {
            out.push(Inline::Cite(ir::Cite {
                items: vec![ir::CiteItem {
                    key: label_name(elem.target),
                    supplement: custom.filter(|c| !c.is_empty()),
                }],
                form: ir::CiteForm::Normal,
            }));
        }
        // Otherwise this is the first pass and the target is not known yet.
        return Ok(());
    };
    let page = elem.form.get(styles) == RefForm::Page;
    let is_custom = custom.is_some();
    let supplement = match custom {
        Some(custom) => custom,
        None => default_supplement(ctx, target, styles, locator)?,
    };
    out.push(Inline::Ref(ir::Ref {
        label: label_name(elem.target),
        target: classify(ctx, target),
        supplement,
        custom: is_custom,
        page,
    }));
    Ok(())
}

/// Packages that number the rows of an equation set an empty figure next to
/// each, which carries the label.
fn numbers_a_row(figure: &Packed<FigureElem>) -> bool {
    matches!(
        figure.kind.get_ref(StyleChain::default()),
        Smart::Custom(FigureKind::Elem(elem)) if *elem == EquationElem::ELEM
    )
}

/// What kind of thing a label sits on.
fn classify(ctx: &Ctx, target: &Content) -> RefTarget {
    if let Some(heading) = target.to_packed::<HeadingElem>() {
        let level = heading.resolve_level(StyleChain::default()).get();
        // Appendix headings are recognised when they are lowered; the numbering
        // travels with the materialized element.
        let appendix = matches!(
            heading.numbering.get_ref(StyleChain::default()),
            Some(typst::model::Numbering::Pattern(p))
                if p.pieces.first().is_some_and(|(_, k)|
                    k.shorthand() == Some("A"))
        );
        let _ = ctx;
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

/// The word Typst puts before the number: `Section`, `Fig.`, …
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
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Inlines,
) -> SourceResult<()> {
    let mut group: Option<ir::Cite> = None;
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
        };
        match &mut group {
            Some(group) if group.form == form => group.items.push(item),
            _ => {
                out.extend(group.take().map(Inline::Cite));
                group = Some(ir::Cite {
                    items: vec![item],
                    form,
                });
            }
        }
    }
    out.extend(group.map(Inline::Cite));
    Ok(())
}

/// A plain citation of one key.
pub fn cite_label(key: String) -> Inline {
    Inline::Cite(ir::Cite {
        items: vec![ir::CiteItem {
            key,
            supplement: None,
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
    let body = ctx.inlines(&elem.body, locator, styles)?;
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
        LinkTarget::Dest(_) => out.extend(body),
    }
    Ok(())
}

#[allow(dead_code)]
fn unused(_: FigureKind) -> bool {
    CiteElem::ELEM == CiteElem::ELEM
}
