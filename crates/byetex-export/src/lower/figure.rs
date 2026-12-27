//! Figures, and the things papers build out of figures: theorems, algorithms.

use typst::diag::SourceResult;
use typst::foundations::{Content, NativeElement, Packed, Smart, StyleChain, Value};
use typst::introspection::SplitLocator;
use typst::layout::PlacementScope;
use typst::model::{FigureElem, FigureKind, TableElem};
use typst::text::RawElem;
use typst::visualize::ImageElem;

use super::{label_name, Ctx};
use crate::ir::{self, Block};

/// What a figure stands for.
pub enum Role {
    Float(ir::FigureKind),
    /// Environment family, e.g. `lemma`.
    Theorem(String),
    Algorithm,
}

/// Environment families with a LaTeX counterpart, by the word that names them.
const THEOREMS: &[&str] = &[
    "theorem",
    "lemma",
    "corollary",
    "proposition",
    "conjecture",
    "definition",
    "example",
    "remark",
    "axiom",
    "claim",
    "assumption",
    "hypothesis",
    "notation",
    "property",
    "observation",
    "fact",
    "problem",
    "exercise",
    "note",
    "condition",
    "criterion",
    "question",
    "proof",
];

pub fn role(elem: &Packed<FigureElem>) -> Role {
    let kind = match elem.kind.get_ref(StyleChain::default()) {
        Smart::Custom(kind) => kind.clone(),
        Smart::Auto => return Role::Float(ir::FigureKind::Image),
    };
    match kind {
        FigureKind::Elem(e) if e == TableElem::ELEM => Role::Float(ir::FigureKind::Table),
        FigureKind::Elem(e) if e == RawElem::ELEM => Role::Float(ir::FigureKind::Code),
        FigureKind::Elem(e) if e == ImageElem::ELEM => Role::Float(ir::FigureKind::Image),
        FigureKind::Elem(e) => Role::Float(ir::FigureKind::Other(e.name().to_string())),
        FigureKind::Name(name) => {
            let lower = name.to_lowercase();
            let word = supplement_word(elem).to_lowercase();
            if lower.contains("algorithm") || word.starts_with("algorithm") {
                return Role::Algorithm;
            }
            for family in THEOREMS {
                if lower == *family || word == *family {
                    return Role::Theorem((*family).to_string());
                }
            }
            if lower.contains("theorem") || lower.contains("thm") {
                return Role::Theorem("theorem".to_string());
            }
            match lower.as_str() {
                "image" | "figure" => Role::Float(ir::FigureKind::Image),
                "table" => Role::Float(ir::FigureKind::Table),
                _ => Role::Float(ir::FigureKind::Other(name.to_string())),
            }
        }
    }
}

fn supplement_word(elem: &Packed<FigureElem>) -> String {
    match elem.clone().pack().field_by_name("supplement") {
        Ok(Value::Content(content)) => content.plain_text().to_string(),
        _ => String::new(),
    }
}

pub fn figure(
    ctx: &mut Ctx,
    elem: &Packed<FigureElem>,
    styles: StyleChain,
    locator: &mut SplitLocator,
    out: &mut Vec<Block>,
) -> SourceResult<()> {
    let label = elem.label().map(label_name);
    let numbered = elem.numbering.get_ref(styles).is_some();
    let caption = match elem.caption.get_ref(styles) {
        Some(caption) => Some(ctx.plain_inlines(&caption.body, locator, styles)?),
        None => None,
    };
    match role(elem) {
        Role::Theorem(kind) => {
            let word = supplement_word(elem);
            let body = ctx.blocks(&elem.body, locator, styles)?;
            out.push(Block::Theorem(ir::Theorem {
                kind,
                word,
                name: caption.filter(|c| !c.is_empty()),
                label,
                numbered,
                body,
            }));
        }
        Role::Algorithm => {
            let body = ctx.blocks(&elem.body, locator, styles)?;
            out.push(Block::Figure(ir::Figure {
                kind: ir::FigureKind::Other("Algorithm".into()),
                body,
                caption,
                label,
                numbered,
                wide: false,
                placement: ir::Placement::Here,
                panels: Vec::new(),
                panel_columns: 0,
            }));
        }
        Role::Float(kind) => {
            let body = ctx.blocks(&elem.body, locator, styles)?;
            let placement = match elem.placement.get(styles) {
                None => ir::Placement::Here,
                Some(Smart::Auto) => ir::Placement::Auto,
                Some(Smart::Custom(align)) => match align {
                    typst::layout::VAlignment::Bottom => ir::Placement::Bottom,
                    _ => ir::Placement::Top,
                },
            };
            out.push(Block::Figure(ir::Figure {
                kind,
                body,
                caption,
                label,
                numbered,
                wide: elem.scope.get(styles) == PlacementScope::Parent,
                placement,
                panels: Vec::new(),
                panel_columns: 0,
            }));
        }
    }
    Ok(())
}

#[allow(dead_code)]
fn unused(_: &Content) {}
