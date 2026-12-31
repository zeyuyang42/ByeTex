//! Equation numbers, and what a paper's own show rules did to them.

use std::collections::HashMap;

use typst::diag::SourceResult;
use typst::foundations::{NativeElement, Packed, StyleChain};
use typst::introspection::{Counter, SplitLocator, TagElem};
use typst::layout::{BlockBody, BlockElem};
use typst::math::EquationElem;
use typst::model::Numbering;
use typst::routines::Pair;
use typst_html::HtmlElem;

use super::typed::in_brackets;
use super::walk::Row;
use crate::ir::{self, Block, Inline};
use crate::lower::Ctx;

/// The number Typst prints next to the equation; empty if the author's function
/// gives none.
pub fn shown(
    ctx: &mut Ctx,
    elem: &Packed<EquationElem>,
    numbering: &Numbering,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<Option<String>> {
    let Some(location) = elem.location() else {
        return Ok(None);
    };
    let content = Counter::of(EquationElem::ELEM).display_at(
        ctx.engine,
        location,
        styles,
        numbering,
        elem.span(),
    )?;
    let body = ctx.inlines(&content, locator, styles)?;
    if body.is_empty() {
        return Ok(Some(String::new()));
    }
    let text = named(&body).unwrap_or_else(|| text_of(&body));
    // `（1）`
    let text = text.replace('（', "(").replace('）', ")");
    Ok(Some(text.trim().to_string()).filter(|t| !t.is_empty()))
}

/// The numbers of equations that the template has printed, by their place in the
/// source. An argument of the template that is read on its own, such as the
/// abstract, does not know the rules that hold where it is printed.
#[derive(Debug, Default)]
pub struct Printed {
    known: HashMap<u64, ir::Equation>,
    /// An argument is being read.
    pub again: bool,
}

impl Printed {
    pub fn settle(&mut self, place: u64, eq: &mut ir::Equation) {
        if !self.again {
            self.known.insert(place, eq.clone());
            return;
        }
        let known = self.known.get(&place);
        let Some(known) = known.filter(|k| k.rows.len() == eq.rows.len()) else {
            return;
        };
        eq.numbered = known.numbered;
        eq.number.clone_from(&known.number);
        eq.per_row = known.per_row;
        for (row, known) in eq.rows.iter_mut().zip(&known.rows) {
            row.numbered = known.numbered;
            row.number.clone_from(&known.number);
        }
    }
}

/// Break points of a row, shifted by the cells before them. Only the cell after
/// the last alignment point can be broken without moving the others.
pub fn row_breaks(row: &Row, tex: &str) -> Vec<ir::Break> {
    if row.cells.len() > 2 {
        let (left, right) = (&row.cells[0], &row.cells[1]);
        let Some(at) = tex
            .find('&')
            .filter(|at| tex[at + 1..].starts_with(&right.tex))
        else {
            return Vec::new();
        };
        let before = (left.extent.width * 1000.0) as u32;
        let breaks = right.breaks.iter().map(|b| ir::Break {
            at: b.at + at + 1,
            width: b.width + before,
            kind: b.kind,
        });
        return breaks.collect();
    }
    let Some(last) = row.cells.last().filter(|last| tex.ends_with(&last.tex)) else {
        return Vec::new();
    };
    let at = tex.len() - last.tex.len();
    let before: f32 = row.cells[..row.cells.len() - 1]
        .iter()
        .map(|c| c.extent.width)
        .sum();
    last.breaks
        .iter()
        .map(|b| ir::Break {
            at: b.at + at,
            width: b.width + (before * 1000.0) as u32,
            kind: b.kind,
        })
        .collect()
}

/// The equation a wrapper from `engine` holds.
fn wrapped<'a>(pair: &Pair<'a>) -> Option<&'a Packed<EquationElem>> {
    let (content, styles) = pair;
    if let Some(elem) = content.to_packed::<EquationElem>() {
        return Some(elem);
    }
    if let Some(elem) = content.to_packed::<HtmlElem>() {
        return elem.body.get_ref(*styles).as_ref()?.to_packed();
    }
    if let Some(elem) = content.to_packed::<BlockElem>() {
        if let Some(BlockBody::Content(body)) = elem.body.get_ref(*styles) {
            return body.to_packed();
        }
    }
    None
}

/// The styles an equation is shown with, given what stands between its tags.
/// The tag itself does not know the `show … : set …` rules for equations.
pub fn styles_inside<'a>(shown: &[Pair<'a>]) -> Option<StyleChain<'a>> {
    shown
        .iter()
        .find(|p| wrapped(p).is_some())
        .map(|(_, styles)| *styles)
}

/// Lowers a tagged display equation, minding what a show rule made of it.
pub fn lower(
    ctx: &mut Ctx,
    elem: &Packed<EquationElem>,
    shown: &[Pair],
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<ir::Equation> {
    let visible: Vec<&Pair> = shown.iter().filter(|(c, _)| !c.is::<TagElem>()).collect();
    if let [only] = visible.as_slice() {
        if wrapped(only).is_some_and(|inner| inner.location() == elem.location()) {
            for (inner, _) in shown {
                if let Some(tag) = inner.to_packed::<TagElem>() {
                    ctx.tag(&tag.tag);
                }
            }
            return super::display(ctx, elem, locator, only.1);
        }
    }

    // A show rule put something of its own here. Read it for the numbers.
    let mut eq = super::display(ctx, elem, locator, styles_inside(shown).unwrap_or(styles))?;
    let blocks = crate::lower::block::blocks(ctx, shown, locator)?;
    let bare = eq.numbered && only_maths(&blocks);
    let mut inner = Vec::new();
    let mut words = Vec::new();
    collect(blocks, &mut inner, &mut words);
    words.retain(|(w, _)| is_number(w));
    let (numbers, labels): (Vec<String>, Vec<Option<String>>) = words.into_iter().unzip();
    if let [one] = inner.as_mut_slice() {
        eq.alias = one.label.take().filter(|l| eq.label.as_ref() != Some(l));
        // The rule set the same equation again and gave it a number.
        if !eq.numbered && one.numbered && numbers.is_empty() && one.rows.len() == eq.rows.len() {
            one.ends_par = eq.ends_par;
            one.label = eq.label.take().or_else(|| eq.alias.take());
            one.alias = eq.alias.take();
            return Ok(std::mem::take(one));
        }
    }
    // The author's function prints nothing, as the rule sets the numbers.
    if eq.number.take_if(|n| n.is_empty()).is_some() {
        eq.numbered = !numbers.is_empty();
    }
    // The rule sets the formula without numbers and those beside it.
    if !eq.numbered
        && numbers.len() > 1
        && (numbers.len() == eq.rows.len() || numbers.len() == labelled(&eq))
        && elem.numbering.get_ref(styles).is_some()
    {
        eq.numbered = true;
        eq.rows.iter_mut().for_each(|r| r.numbered = true);
    }
    if !eq.numbered {
        // The rule counts by itself.
        let typed: Vec<&str> = numbers.iter().filter_map(|n| in_brackets(n)).collect();
        if let [number] = typed.as_slice() {
            super::typed::give(&mut eq, number);
        }
        return Ok(eq);
    }
    if numbers.is_empty() {
        // The rule set the same equation again, perhaps without a number.
        // Otherwise it drew the number in a way we cannot read.
        if let [one] = inner.as_slice() {
            eq.numbered = one.numbered;
            eq.number = one.number.clone();
        } else if inner.is_empty() {
            eq.numbered &= !bare;
        } else if inner.len() == eq.rows.len() {
            // Row by row.
            eq.numbered = inner.iter().any(|one| one.numbered);
            eq.per_row = eq.numbered;
            for (row, one) in eq.rows.iter_mut().zip(inner) {
                row.numbered = one.numbered;
                row.number = one.number;
                row.label = row.label.take().or(one.label);
            }
        }
        return Ok(eq);
    }
    let numbers: Vec<String> = numbers.into_iter().map(|n| whole(n, &eq)).collect();
    let marked = eq.rows.iter().filter(|r| !r.numbered).count();
    if numbers.len() == eq.rows.len() && eq.rows.len() > 1 {
        eq.per_row = true;
        eq.rows.iter_mut().for_each(|r| r.numbered = true);
    } else if eq.rows.len() > 1 && numbers.len() + marked == eq.rows.len() {
        eq.per_row = true;
    } else if eq.rows.len() > 1 && numbers.len() == labelled(&eq) {
        eq.per_row = true;
        for row in &mut eq.rows {
            row.numbered = row.label.is_some();
        }
    } else {
        eq.number = numbers.into_iter().next();
        return Ok(eq);
    }
    let mut numbers = numbers.into_iter().zip(labels);
    for row in eq.rows.iter_mut().filter(|r| r.numbered) {
        if let Some((number, label)) = numbers.next() {
            row.number = Some(number);
            row.label = row.label.take().or(label);
        }
    }
    Ok(eq)
}

/// A rule that numbers lines by hand may print the bare counter, `(3a)`, where
/// all references say `(A3)`: the paper would have a second equation 3.
fn whole(number: String, eq: &ir::Equation) -> String {
    let own = eq.number.as_deref().unwrap_or_default();
    let own = own.trim_matches(|c| "()[]".contains(c));
    let digits = own.trim_start_matches(|c: char| !c.is_ascii_digit());
    let lead = &own[..own.len() - digits.len()];
    let bare = number.trim_start_matches(['(', '[']);
    let line = bare.strip_prefix(digits).and_then(|r| r.chars().next());
    let fits = eq.label.is_some()
        && !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit())
        && lead.starts_with(|c: char| c.is_ascii_uppercase())
        && line.is_some_and(|c| c.is_ascii_lowercase());
    match fits {
        true => number.replacen(digits, own, 1),
        false => number,
    }
}

/// Whether the rule left the formula as one in the text, without a number.
fn only_maths(blocks: &[Block]) -> bool {
    !blocks.is_empty()
        && blocks.iter().all(|block| match block {
            Block::Par(body) => body.iter().all(|inline| match inline {
                Inline::Math(tex) => !super::typed::ends_in_number(tex),
                Inline::Text(text) => text.trim().is_empty(),
                other => matches!(other, Inline::NoBreakSpace | Inline::Break),
            }),
            Block::Align(_, body) | Block::Boxed(body) => only_maths(body),
            _ => false,
        })
}

fn labelled(eq: &ir::Equation) -> usize {
    eq.rows.iter().filter(|r| r.label.is_some()).count()
}

/// `(1)`, `(2.3)`, `(A.4)`, `(5b)`, `[6]`, `(7')`.
fn is_number(text: &str) -> bool {
    let inner = text.trim();
    let bare = inner.trim_matches(|c| "()[]".contains(c));
    (bare.len() < inner.len() || bare.chars().all(|c| c.is_ascii_digit()))
        && !bare.is_empty()
        && bare.len() < 9
        && bare
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-–'′*".contains(c))
        && (bare.chars().any(|c| c.is_ascii_digit()) || bare.len() < 4)
}

/// A number, and the label of the figure that the paper sets it with.
type Word = (String, Option<String>);

fn collect(blocks: Vec<Block>, equations: &mut Vec<ir::Equation>, words: &mut Vec<Word>) {
    for block in blocks {
        match block {
            Block::Equation(eq) => {
                let typed = super::typed::typed_numbers(&eq);
                words.extend(typed.into_iter().map(|n| (n, None)));
                equations.push(eq);
            }
            Block::Par(body) => words.push((text_of(&body), None)),
            Block::Align(_, body) | Block::Boxed(body) => collect(body, equations, words),
            Block::Figure(ir::Figure { label, body, .. })
            | Block::Theorem(ir::Theorem { label, body, .. }) => {
                let first = words.len();
                collect(body, equations, words);
                if let Some((_, name @ None)) = words.get_mut(first) {
                    *name = label;
                }
            }
            Block::Grid(grid) => {
                for cell in grid.cells {
                    collect(cell.body, equations, words);
                }
            }
            Block::Table(table) => {
                for cell in table.rows.into_iter().flat_map(|r| r.cells) {
                    collect(cell.body, equations, words);
                }
            }
            _ => {}
        }
    }
}

/// A name with an index or in small capitals, such as `(U#sub[S])`, as maths.
fn named(inlines: &[Inline]) -> Option<String> {
    let special =
        |i: &Inline| matches!(i, Inline::Sub(_) | Inline::Super(_) | Inline::SmallCaps(_));
    let plain = text_of(inlines);
    let first = plain.chars().find(|c| c.is_alphanumeric())?;
    // `(3a)` counts.
    if !first.is_alphabetic() || !inlines.iter().any(special) {
        return None;
    }
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(t) => {
                for part in t.split_inclusive(['(', ')', '[', ']']) {
                    let word = part.trim_end_matches(['(', ')', '[', ']']);
                    if !word.trim().is_empty() {
                        out.push_str(&format!("\\text{{{}}}", crate::tex::escape(word)));
                    }
                    out.push_str(&part[word.len()..]);
                }
            }
            Inline::SmallCaps(b) => {
                let words = text_of(b);
                let bare = words.trim_matches(['(', ')', '[', ']']);
                let (before, after) = words.split_once(bare).filter(|_| !bare.is_empty())?;
                let bare = crate::tex::escape(bare);
                out.push_str(&format!("{before}\\text{{\\textsc{{{bare}}}}}{after}"));
            }
            Inline::Sub(b) | Inline::Super(b) => {
                let sign = if matches!(inline, Inline::Sub(_)) {
                    '_'
                } else {
                    '^'
                };
                let inner = match b.as_slice() {
                    [Inline::Math(tex)] => tex.replace("{}'", "\\prime"),
                    b => format!("\\text{{{}}}", crate::tex::escape(&text_of(b))),
                };
                out.push_str(&format!("{sign}{{{inner}}}"));
            }
            Inline::Math(tex) => out.push_str(tex),
            _ => return None,
        }
    }
    Some(out)
}

pub fn text_of(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(t) => out.push_str(t),
            Inline::Strong(b)
            | Inline::Emph(b)
            | Inline::SmallCaps(b)
            | Inline::Underline(b)
            | Inline::Overline(b)
            | Inline::Turned(_, b)
            | Inline::Strike(b)
            | Inline::Sub(b)
            | Inline::Super(b)
            | Inline::Colored(_, b)
            | Inline::Highlight(_, b)
            | Inline::Quoted(b)
            | Inline::Link { body: b, .. }
            | Inline::Jump { body: b, .. } => out.push_str(&text_of(b)),
            Inline::Math(t) => out.push_str(t),
            Inline::NoBreakSpace => out.push(' '),
            _ => {}
        }
    }
    out
}
