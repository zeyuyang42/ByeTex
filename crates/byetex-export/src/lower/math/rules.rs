//! Inference rules and derivations that authors draw with a line between
//! boxes. In LaTeX they are fractions.

use typst::diag::SourceResult;
use typst::foundations::{Content, StyleChain};
use typst::introspection::{SplitLocator, TagElem};
use typst::layout::grid::resolve::CellGrid;
use typst::layout::{
    AlignElem, Axis, BlockBody, BlockElem, BoxElem, GridElem, HElem, HideElem, MoveElem, PadElem,
    PlaceElem, ScaleElem, Sides, StackChild, StackElem, VElem,
};
use typst::math::{EquationElem, FracElem};
use typst::model::{ParElem, ParbreakElem, TableElem};
use typst::routines::Pair;
use typst::text::{SpaceElem, TextElem};
use typst::visualize::LineElem;

use crate::ir::{Block, Inline};
use crate::lower::{end_of, figure, started, Ctx, Kind};

/// What a drawing of a rule is made of.
#[derive(Debug, Clone)]
enum Part {
    Nothing,
    /// The line between premises and conclusion.
    Line,
    Leaf(Leaf),
    /// One under the other.
    Column(Vec<Part>),
    /// Side by side.
    Row(Vec<Part>),
}

#[derive(Debug, Clone, Default)]
struct Leaf {
    tex: String,
    /// It has a formula, and is no name alone.
    maths: bool,
    fraction: bool,
    /// Words of its text that are no name, and formulas.
    words: usize,
    formulas: usize,
    /// Of its letters, in points.
    size: f64,
}

/// Reads a box, stack or grid as an inference rule. `None` when it is
/// something else.
pub fn read(
    ctx: &mut Ctx,
    child: &Content,
    styles: StyleChain,
    locator: &mut SplitLocator,
) -> SourceResult<Option<String>> {
    if ctx.words_only || !has_line(child, styles, 0) {
        return Ok(None);
    }
    figure::attempt(ctx, |ctx| {
        let part = part(ctx, child, styles, locator)?;
        // A fraction alone needs no help.
        let part = part.filter(|p| !matches!(alone(p.clone()), Part::Leaf(_)));
        let rule = part.and_then(compile).filter(|l| l.fraction && l.maths);
        // Not a heading over a line and a sentence.
        let rule = rule.filter(|l| l.words <= 3 * l.formulas);
        Ok(rule.map(|l| l.tex))
    })
}

/// Whether a paragraph has nothing but inference rules.
pub fn are_rules(body: &[Inline]) -> bool {
    let is_rule = |tex: &str| {
        let named = ["\\textsc{", "\\text{", "\\textbf{", "\\textit{"];
        tex.starts_with("\\dfrac{")
            || named.iter().any(|n| tex.starts_with(n)) && tex.contains("} \\; \\dfrac{")
            || tex.starts_with("\\begin{array}{@{}") && tex.contains("\\dfrac{")
    };
    body.iter().any(|i| matches!(i, Inline::Math(_)))
        && body.iter().all(|i| match i {
            Inline::Math(tex) => is_rule(tex),
            Inline::Text(_) => crate::lower::front::text::is_blank(std::slice::from_ref(i)),
            Inline::Break | Inline::NoBreakSpace => true,
            _ => false,
        })
}

/// A piece of a line of rules.
enum Piece {
    Rule(String),
    /// A name or a side condition, as maths.
    Name(String),
}

/// Rules with their names beside or above them, as a paragraph of nothing but
/// rules. `None` when it says anything else. In the running text (`strict`)
/// only what looks like a name is one, and one rule is no list of rules.
pub fn gather(body: &[Inline], strict: bool) -> Option<Vec<Inline>> {
    let mut lines: Vec<Vec<Piece>> = vec![Vec::new()];
    for inline in body {
        let piece = match inline {
            Inline::Break => {
                lines.push(Vec::new());
                continue;
            }
            Inline::NoBreakSpace => continue,
            Inline::Math(tex) if are_rules(std::slice::from_ref(inline)) => {
                Piece::Rule(tex.clone())
            }
            Inline::Math(tex) => match from_fraction(std::slice::from_ref(inline)) {
                Some(rule) => match rule.into_iter().next() {
                    Some(Inline::Math(tex)) => Piece::Rule(tex),
                    _ => return None,
                },
                None if strict => return None,
                None => Piece::Name(tex.clone()),
            },
            other => {
                let words = crate::lower::front::text::plain(std::slice::from_ref(other));
                if words.trim_matches(is_gap).is_empty() {
                    continue;
                }
                Piece::Name(name_in_maths(other, strict)?)
            }
        };
        lines.last_mut()?.push(piece);
    }
    let mut out: Vec<Inline> = Vec::new();
    let mut count = 0;
    let mut above: Option<String> = None;
    for line in lines.into_iter().filter(|l| !l.is_empty()) {
        let rules = line.iter().filter(|p| matches!(p, Piece::Rule(_))).count();
        if rules == 0 {
            let name = joined(line);
            // A name on a line of its own belongs to the one rule below it.
            if above.replace(name).is_some() {
                return None;
            }
            continue;
        }
        let mut row = with_names(line)?;
        if let Some(name) = above.take() {
            let [rule] = row.as_mut_slice() else {
                return None;
            };
            *rule = format!(
                "\\begin{{array}}{{@{{}}c@{{}}}}\n{name} \\\\[2pt]\n{rule}\n\\end{{array}}"
            );
        }
        if count > 0 {
            out.push(Inline::Break);
        }
        count += rules;
        for (i, rule) in row.into_iter().enumerate() {
            if i > 0 {
                out.push(Inline::Text(" ".into()));
            }
            out.push(Inline::Math(rule));
        }
    }
    (above.is_none() && count > usize::from(strict)).then_some(out)
}

fn is_gap(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{200b}' | '\u{2060}' | '\u{feff}')
}

/// Names stand all behind their rules or all before them; the first piece of
/// the line tells which.
fn with_names(line: Vec<Piece>) -> Option<Vec<String>> {
    let first = matches!(line.first(), Some(Piece::Name(_)));
    let mut row: Vec<String> = Vec::new();
    let mut before = String::new();
    for piece in line {
        match piece {
            Piece::Rule(rule) => row.push(std::mem::take(&mut before) + &rule),
            Piece::Name(name) if first => {
                let gap = gap(before.trim_end_matches(" \\; "), &name);
                before.truncate(before.trim_end_matches(" \\; ").len());
                before.push_str(&format!("{gap}{name} \\; "));
            }
            Piece::Name(name) => {
                let rule = row.last_mut()?;
                let gap = gap(rule, &name);
                rule.push_str(&format!("{gap}{name}"));
            }
        }
    }
    // A name left over behind the last rule: the order is not what it seemed.
    before.is_empty().then_some(row)
}

/// Nothing stands between a bracket and what is in it.
fn gap(before: &str, next: &str) -> &'static str {
    let opens = before.ends_with(['(', '[']) || before.ends_with("(}") || before.ends_with("[}");
    let closes = [")", "]", "\\text{)", "\\text{]"]
        .iter()
        .any(|b| next.starts_with(b));
    // The author set it apart already.
    let own = ["\\;", "\\,", "\\:", "\\quad", "\\qquad", "\\hspace{"];
    let own = own.iter().any(|s| next.starts_with(s));
    match before.is_empty() || opens || closes || own {
        true => "",
        false => " \\; ",
    }
}

fn joined(line: Vec<Piece>) -> String {
    let words = line.into_iter().map(|p| match p {
        Piece::Name(tex) | Piece::Rule(tex) => tex,
    });
    words.collect::<Vec<_>>().join(" \\; ")
}

/// The name of a rule in maths.
fn name_in_maths(inline: &Inline, strict: bool) -> Option<String> {
    let whole = crate::lower::front::text::plain(std::slice::from_ref(inline));
    let whole = whole.trim_matches(is_gap);
    let bracketed = whole.starts_with(['(', '[', '⟨']) && whole.ends_with([')', ']', '⟩']);
    let short = whole.chars().count() <= 24 && whole.split_whitespace().count() <= 3;
    let set_off = matches!(
        inline,
        Inline::SmallCaps(_) | Inline::Strong(_) | Inline::Code(_)
    );
    let coded = !whole.contains(' ') && whole.contains(|c: char| c.is_uppercase() || c == '-');
    if !short && (strict || !bracketed && !set_off) || strict && !bracketed && !set_off && !coded {
        return None;
    }
    if whole.ends_with([',', ';', '.']) {
        return None;
    }
    set_name(inline)
}

fn set_name(inline: &Inline) -> Option<String> {
    let inner = |command: &str, body: &[Inline]| -> Option<String> {
        let parts: Option<Vec<String>> = body
            .iter()
            .map(|i| match i {
                Inline::Text(t) => plain_words(t),
                Inline::Math(tex) => Some(format!("${tex}$")),
                Inline::NoBreakSpace => Some(" ".into()),
                _ => None,
            })
            .collect();
        Some(format!("\\{command}{{{}}}", parts?.concat().trim()))
    };
    match inline {
        Inline::Text(_) => inner("text", std::slice::from_ref(inline)),
        Inline::SmallCaps(b) => inner("textsc", b),
        Inline::Strong(b) => inner("textbf", b),
        Inline::Emph(b) => inner("textit", b),
        _ => None,
    }
}

/// Words that are the same in LaTeX.
fn plain_words(text: &str) -> Option<String> {
    let text = text.replace(is_mark_of_width, "");
    let plain = |c: char| c.is_alphanumeric() || c.is_whitespace() || " (),.:-/'+*=[]".contains(c);
    text.chars().all(plain).then_some(text)
}

fn is_mark_of_width(c: char) -> bool {
    is_gap(c) && !c.is_whitespace()
}

/// A rule that the author wrote as a fraction with judgements, and its name
/// behind it.
pub fn from_fraction(body: &[Inline]) -> Option<Vec<Inline>> {
    let mut whole = String::new();
    for inline in body {
        match inline {
            Inline::Math(tex) => whole.push_str(tex),
            Inline::Text(t) => {
                let plain = |c: char| c.is_alphanumeric() || " (),.:-".contains(c);
                if !t.chars().all(plain) {
                    return None;
                }
                whole.push_str(&format!("\\text{{{t}}}"));
            }
            _ => return None,
        }
    }
    let rest = whole.strip_prefix("\\frac{")?;
    let judged = [
        "\\vdash",
        "\\Rightarrow",
        "\\vDash",
        "\\Vdash",
        "\\longrightarrow",
    ]
    .iter()
    .any(|sign| rest.contains(sign));
    judged.then(|| vec![Inline::Math(format!("\\dfrac{{{rest}"))])
}

/// Parts side by side that are rules, as one paragraph.
pub fn in_a_row(parts: &[impl AsRef<[Block]>]) -> Option<Vec<Inline>> {
    let mut row = Vec::new();
    for part in parts {
        if !row.is_empty() {
            row.push(Inline::Text(" ".into()));
        }
        row.extend(lines_of(part.as_ref())?);
    }
    (parts.len() > 1).then(|| gather(&row, false)).flatten()
}

/// The lines of a cell that may be a rule and its name.
pub fn lines_of(body: &[Block]) -> Option<Vec<Inline>> {
    let mut out = Vec::new();
    for block in body {
        if !out.is_empty() {
            out.push(Inline::Break);
        }
        match block {
            Block::Par(body) => out.extend(body.iter().cloned()),
            Block::Align(_, inner) | Block::Boxed(inner) => out.extend(lines_of(inner)?),
            Block::Equation(eq) if !eq.numbered && eq.label.is_none() => {
                let [row] = eq.rows.as_slice() else {
                    return None;
                };
                out.push(Inline::Math(row.tex.trim().to_string()));
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Whether a line stands somewhere in it, so that a closer look pays.
fn has_line(content: &Content, styles: StyleChain, depth: usize) -> bool {
    if depth > 24 {
        return false;
    }
    let next = |c: &Content| has_line(c, styles, depth + 1);
    if content.is::<LineElem>() {
        true
    } else if let Some(elem) = content.to_packed::<EquationElem>() {
        // The author's fraction has the line already.
        let fraction = elem
            .body
            .traverse(&mut |c: Content| match c.is::<FracElem>() {
                true => std::ops::ControlFlow::Break(()),
                false => std::ops::ControlFlow::Continue(()),
            });
        fraction.is_break()
    } else if let Some(elem) = content.to_packed::<StackElem>() {
        let blocks = elem.children.iter().filter_map(|c| match c {
            StackChild::Block(body) => Some(body),
            StackChild::Spacing(_) => None,
        });
        blocks.into_iter().any(next)
    } else if let Some(elem) = content.to_packed::<GridElem>() {
        // Its rows are only known once it is realized.
        elem.grid.as_ref().is_none_or(|grid| lined(grid, next))
    } else if let Some(elem) = content.to_packed::<TableElem>() {
        elem.grid.as_ref().is_none_or(|grid| lined(grid, next))
    } else if let Some(elem) = content.to_packed::<PlaceElem>() {
        next(&elem.body)
    } else if let Some(elem) = content.to_packed::<BoxElem>() {
        edge(&elem.stroke.get_cloned(styles)).is_some()
            || elem.body.get_ref(styles).as_ref().is_some_and(next)
    } else if let Some(elem) = content.to_packed::<BlockElem>() {
        edge(&elem.stroke.get_cloned(styles)).is_some()
            || matches!(elem.body.get_ref(styles), Some(BlockBody::Content(body)) if next(body))
    } else if let Some(sequence) = content.to_packed::<typst::foundations::SequenceElem>() {
        sequence.children.iter().any(next)
    } else if let Some(styled) = content.to_packed::<typst::foundations::StyledElem>() {
        next(&styled.child)
    } else if let Some(elem) = content.to_packed::<AlignElem>() {
        next(&elem.body)
    } else if let Some(elem) = content.to_packed::<PadElem>() {
        next(&elem.body)
    } else if let Some(elem) = content.to_packed::<MoveElem>() {
        next(&elem.body)
    } else {
        // What it is comes out later.
        content.is::<typst::foundations::ContextElem>() || content.is::<typst::layout::LayoutElem>()
    }
}

fn lined(grid: &CellGrid, next: impl Fn(&Content) -> bool) -> bool {
    let (rows, lines) = crate::lower::table::rows_and_lines(grid);
    lines.contains(&true) || rows.iter().flatten().any(next)
}

/// What a protocol or an algorithm has all around it is no part of a rule.
fn framed<T>(stroke: &Sides<Option<Option<T>>>) -> bool {
    let drawn = |side: &Option<Option<T>>| matches!(side, Some(Some(_)));
    drawn(&stroke.left) || drawn(&stroke.right) || drawn(&stroke.top) && drawn(&stroke.bottom)
}

/// A box may have the line as its lower or upper edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Top,
    Bottom,
}

fn edge<T>(stroke: &Sides<Option<Option<T>>>) -> Option<Edge> {
    let drawn = |side: &Option<Option<T>>| matches!(side, Some(Some(_)));
    match (drawn(&stroke.top), drawn(&stroke.bottom)) {
        _ if drawn(&stroke.left) || drawn(&stroke.right) => None,
        (true, false) => Some(Edge::Top),
        (false, true) => Some(Edge::Bottom),
        _ => None,
    }
}

fn with_edge(part: Part, edge: Option<Edge>) -> Part {
    match edge {
        Some(Edge::Top) => Part::Column(vec![Part::Line, part]),
        Some(Edge::Bottom) => Part::Column(vec![part, Part::Line]),
        None => part,
    }
}

type Read = SourceResult<Option<Part>>;

/// Reads one element. `None` when no rule has such a thing.
fn part(ctx: &mut Ctx, content: &Content, styles: StyleChain, locator: &mut SplitLocator) -> Read {
    if let Some(elem) = content.to_packed::<StackElem>() {
        let mut parts = Vec::new();
        for child in &elem.children {
            if let StackChild::Block(body) = child {
                let Some(part) = inside(ctx, body, styles, locator)? else {
                    return Ok(None);
                };
                parts.push(part);
            }
        }
        let dir = elem.dir.get(styles);
        if !dir.is_positive() {
            parts.reverse();
        }
        return Ok(Some(match dir.axis() {
            Axis::X => Part::Row(parts),
            Axis::Y => Part::Column(parts),
        }));
    }
    let grid = match (
        content.to_packed::<GridElem>(),
        content.to_packed::<TableElem>(),
    ) {
        (Some(elem), _) => Some(&elem.grid),
        // With more columns it has numbers or words.
        (_, Some(elem)) => Some(&elem.grid)
            .filter(|g| g.as_ref().is_some_and(|g| g.non_gutter_column_count() == 1)),
        _ => None,
    };
    if let Some(grid) = grid {
        let Some(grid) = grid else {
            return Ok(None);
        };
        let (rows, lines) = crate::lower::table::rows_and_lines(grid);
        let mut parts = Vec::new();
        for (y, row) in rows.iter().enumerate() {
            if lines.get(y) == Some(&true) {
                parts.push(Part::Line);
            }
            let mut cells = Vec::new();
            for cell in row {
                let Some(part) = inside(ctx, cell, styles, locator)? else {
                    return Ok(None);
                };
                cells.push(part);
            }
            parts.push(Part::Row(cells));
        }
        if lines.get(rows.len()) == Some(&true) {
            parts.push(Part::Line);
        }
        return Ok(Some(Part::Column(parts)));
    }
    if let Some(elem) = content.to_packed::<LineElem>() {
        let level = elem.end.get(styles).is_none()
            && elem.angle.get(styles).to_deg().rem_euclid(180.0).abs() < 0.5;
        return Ok(level.then_some(Part::Line));
    }
    if let Some(elem) = content.to_packed::<BoxElem>() {
        if framed(&elem.stroke.get_cloned(styles)) {
            return Ok(None);
        }
        return match elem.body.get_ref(styles) {
            Some(body) => {
                let edge = edge(&elem.stroke.get_cloned(styles));
                Ok(inside(ctx, body, styles, locator)?.map(|p| with_edge(p, edge)))
            }
            None => Ok(Some(Part::Nothing)),
        };
    }
    if let Some(elem) = content.to_packed::<BlockElem>() {
        if framed(&elem.stroke.get_cloned(styles)) {
            return Ok(None);
        }
        return match elem.body.get_ref(styles) {
            // A formula whose tag stands in the paragraph before: its show
            // rule would give this block again and again.
            Some(BlockBody::Content(body))
                if body.is::<EquationElem>() && body.location().is_some() =>
            {
                Ok(None)
            }
            Some(BlockBody::Content(body)) => {
                let edge = edge(&elem.stroke.get_cloned(styles));
                Ok(inside(ctx, body, styles, locator)?.map(|p| with_edge(p, edge)))
            }
            Some(_) => Ok(None),
            None => Ok(Some(Part::Nothing)),
        };
    }
    if let Some(elem) = content.to_packed::<AlignElem>() {
        return inside(ctx, &elem.body, styles, locator);
    }
    if let Some(elem) = content.to_packed::<PadElem>() {
        return inside(ctx, &elem.body, styles, locator);
    }
    if let Some(elem) = content.to_packed::<MoveElem>() {
        return inside(ctx, &elem.body, styles, locator);
    }
    if let Some(elem) = content.to_packed::<PlaceElem>() {
        return inside(ctx, &elem.body, styles, locator);
    }
    if let Some(elem) = content.to_packed::<ScaleElem>() {
        return inside(ctx, &elem.body, styles, locator);
    }
    if let Some(elem) = content.to_packed::<ParElem>() {
        return ctx.realize(
            Kind::Par,
            &elem.body,
            locator.next(&content.span()),
            styles,
            |ctx, pairs, _, locator| run(ctx, pairs, locator),
        );
    }
    let blank = content.is::<HideElem>()
        || content.is::<HElem>()
        || content.is::<VElem>()
        || content.is::<SpaceElem>()
        || content.is::<ParbreakElem>();
    Ok(blank.then_some(Part::Nothing))
}

/// Reads what a container holds.
fn inside(ctx: &mut Ctx, body: &Content, styles: StyleChain, locator: &mut SplitLocator) -> Read {
    let locator = locator.next(&body.span());
    ctx.realize(
        Kind::Flow,
        body,
        locator,
        styles,
        |ctx, pairs, inline, locator| {
            if inline {
                return run(ctx, pairs, locator);
            }
            // Things put at positions of their own stand beside each other: the
            // line and the name of the rule.
            let mut seen = pairs.iter().filter(|(c, _)| !c.is::<TagElem>());
            let placed = seen.all(|(c, _)| c.is::<PlaceElem>());
            let mut parts = Vec::new();
            let mut at = 0;
            while at < pairs.len() {
                let (child, styles) = pairs[at];
                if let Some((leaf, end)) = equation(ctx, pairs, at, locator)? {
                    parts.push(leaf);
                    at = end + 1;
                    continue;
                }
                at += 1;
                if let Some(tag) = child.to_packed::<TagElem>() {
                    ctx.tag(&tag.tag);
                    continue;
                }
                let Some(part) = part(ctx, child, styles, locator)? else {
                    return Ok(None);
                };
                parts.push(part);
            }
            Ok(Some(match placed {
                true => Part::Row(parts),
                false => Part::Column(parts),
            }))
        },
    )
}

/// The formula that begins at a place, and where it ends.
fn equation(
    ctx: &mut Ctx,
    pairs: &[Pair],
    at: usize,
    locator: &mut SplitLocator,
) -> SourceResult<Option<(Part, usize)>> {
    let (child, styles) = pairs[at];
    let Some(elem) = started(child).and_then(|e| e.to_packed::<EquationElem>()) else {
        return Ok(None);
    };
    let end = elem.location().and_then(|l| end_of(pairs, at + 1, l));
    let Some(end) = end else {
        return Ok(None);
    };
    let styles = super::styles_inside(&pairs[at + 1..end]).unwrap_or(styles);
    let from = ctx.nodes.len();
    let tex = super::inline(ctx, elem, locator, styles)?;
    ctx.tags_once(from, &pairs[at..=end]);
    // One with a number of its own is a formula like any other.
    let numbered = elem.block.get(styles) && elem.numbering.get_ref(styles).is_some();
    let ready = ready(&tex).filter(|_| !numbered);
    let fraction = ready.is_some();
    let part = match ready.as_deref().unwrap_or(&tex).trim() {
        "" => Part::Nothing,
        tex => Part::Leaf(Leaf {
            tex: tex.replace(" \\allowbreak", ""),
            maths: true,
            fraction,
            words: 0,
            formulas: 1,
            size: styles.resolve(TextElem::size).to_pt(),
        }),
    };
    Ok(Some((part, end)))
}

/// A fraction that is a rule: it has a statement below the line, where a
/// quotient has a quantity, or several premises above it.
fn ready(tex: &str) -> Option<String> {
    let tex = tex.trim().trim_end_matches(['.', ',']).trim_end();
    let rest = tex
        .strip_prefix("\\frac{")
        .or_else(|| tex.strip_prefix("\\dfrac{"))?;
    let (above, rest) = rest.split_at(crate::tex::closing(rest));
    let below = rest.strip_prefix("}{")?;
    let (below, end) = below.split_at(crate::tex::closing(below));
    let several = outside(above, &["\\quad", "\\qquad"]);
    let rule = end == "}" && (several || outside(below, STATEMENT));
    rule.then(|| format!("\\dfrac{{{above}}}{{{below}}}"))
}

/// Signs of a statement, which nothing can be divided by.
const STATEMENT: &[&str] = &[
    "=",
    ":",
    "<",
    ">",
    "\\vdash",
    "\\nvdash",
    "\\vDash",
    "\\Vdash",
    "\\models",
    "\\Rightarrow",
    "\\Longrightarrow",
    "\\to",
    "\\longrightarrow",
    "\\rightarrow",
    "\\Downarrow",
    "\\Uparrow",
    "\\downarrow",
    "\\rightsquigarrow",
    "\\leadsto",
    "\\hookrightarrow",
    "\\twoheadrightarrow",
    "\\mapsto",
    "\\xrightarrow",
    "\\Leftrightarrow",
    "\\leftrightarrow",
    "\\equiv",
    "\\approx",
    "\\sim",
    "\\simeq",
    "\\cong",
    "\\neq",
    "\\leq",
    "\\geq",
    "\\preceq",
    "\\sqsubseteq",
    "\\subseteq",
    "\\in",
    "\\wedge",
    "\\vee",
    "\\neg",
    "\\lnot",
    "\\forall",
    "\\exists",
    "\\multimap",
    "\\supset",
    "\\square",
    "\\Box",
    "\\Diamond",
    "\\bot",
    "\\dashv",
    "\\coloneqq",
];

/// Whether one of the signs stands in a formula outside all brackets.
fn outside(tex: &str, signs: &[&str]) -> bool {
    // For each open brace whether what is in it stands on the line.
    let mut open: Vec<bool> = Vec::new();
    let mut round = 0i32;
    let mut rest = tex;
    let mut last = ' ';
    while let Some(c) = rest.chars().next() {
        let len = match c {
            '\\' => {
                let name = rest[1..].find(|c: char| !c.is_ascii_alphabetic());
                name.unwrap_or(rest.len() - 1).max(1) + 1
            }
            _ => c.len_utf8(),
        };
        let len = len.min(rest.len());
        let token = rest.get(..len).unwrap_or(rest);
        match token {
            // `{\displaystyle …}` only sets the size.
            "{" => open.push(matches!(last, ' ' | '{')),
            "}" => {
                open.pop();
            }
            "(" | "[" | "\\langle" | "\\{" => round += 1,
            ")" | "]" | "\\rangle" | "\\}" => round -= 1,
            _ if round <= 0 && open.iter().all(|o| *o) && signs.contains(&token) => return true,
            _ => {}
        }
        // The space behind a command belongs to it.
        last = match c {
            '\\' => 'x',
            ' ' if last == 'x' => 'x',
            _ => c,
        };
        if token == "\\displaystyle" {
            last = ' ';
        }
        rest = rest.get(len..).unwrap_or_default();
    }
    false
}

/// Reads a line of text and formulas, with boxes among them.
fn run(ctx: &mut Ctx, pairs: &[Pair], locator: &mut SplitLocator) -> Read {
    let mut parts = Vec::new();
    // Words with their spaces, which end where something else starts.
    let mut words: Vec<Inline> = Vec::new();
    let mut at = 0;
    while at < pairs.len() {
        let (child, styles) = pairs[at];
        if let Some((leaf, end)) = equation(ctx, pairs, at, locator)? {
            parts.extend(name(&mut words));
            parts.push(leaf);
            at = end + 1;
            continue;
        }
        at += 1;
        if let Some(tag) = child.to_packed::<TagElem>() {
            ctx.tag(&tag.tag);
        } else if let Some(part) = part(ctx, child, styles, locator)? {
            if matches!(part, Part::Nothing) && !words.is_empty() {
                words.push(Inline::Text(" ".into()));
                continue;
            }
            parts.extend(name(&mut words));
            parts.push(part);
        } else if crate::lower::inline::handles(child) {
            crate::lower::inline::element(ctx, child, styles, locator, &mut words)?;
        } else {
            return Ok(None);
        }
    }
    parts.extend(name(&mut words));
    Ok(Some(Part::Row(parts)))
}

/// Words as they stand in a formula.
fn name(words: &mut Vec<Inline>) -> Option<Part> {
    fn tex(words: &[Inline]) -> Option<String> {
        let mut out = String::new();
        for inline in words {
            out.push_str(&match inline {
                Inline::Text(t) => crate::tex::escape(t),
                Inline::NoBreakSpace => "~".into(),
                Inline::Strong(b) => format!("\\textbf{{{}}}", tex(b)?),
                Inline::Emph(b) => format!("\\textit{{{}}}", tex(b)?),
                Inline::SmallCaps(b) => format!("\\textsc{{{}}}", tex(b)?),
                Inline::Colored(_, b) => tex(b)?,
                Inline::Math(t) => format!("${t}$"),
                _ => return None,
            });
        }
        Some(out)
    }
    let words = std::mem::take(words);
    let tex = match words.as_slice() {
        [Inline::Math(t)] => t.clone(),
        [Inline::SmallCaps(_) | Inline::Strong(_) | Inline::Emph(_)] => tex(&words)?,
        words => match tex(words)?.trim() {
            "" => return None,
            tex => format!("\\text{{{tex}}}"),
        },
    };
    Some(Part::Leaf(Leaf {
        words: tex.split_whitespace().count(),
        tex,
        maths: false,
        fraction: false,
        formulas: 0,
        size: 0.0,
    }))
}

/// Puts the parts together; `None` when they make no sense.
fn compile(part: Part) -> Option<Leaf> {
    let empty = Leaf::default();
    match part {
        Part::Nothing => Some(empty),
        Part::Line => None,
        Part::Leaf(leaf) => Some(leaf),
        Part::Row(parts) => {
            let leaves: Option<Vec<Leaf>> = parts.into_iter().map(compile).collect();
            let mut leaves = leaves?;
            leaves.retain(|l| !l.tex.is_empty());
            match leaves.len() {
                0 => Some(empty),
                1 => leaves.pop(),
                _ => Some(beside(&leaves)),
            }
        }
        Part::Column(parts) => column(parts),
    }
}

/// Things in one line: a rule and its name, or premises.
fn beside(leaves: &[Leaf]) -> Leaf {
    let mut fractions = leaves.iter().filter(|l| l.fraction);
    let rule = fractions.next().filter(|_| fractions.next().is_none());
    let named = rule.is_some_and(|rule| {
        leaves.iter().all(|l| {
            // Names are often set smaller than the rule.
            let small = l.size < 0.95 * rule.size;
            l.fraction || !l.maths || is_name(&l.tex) || small && is_label(&l.tex)
        })
    });
    let mut tex = String::new();
    for (i, leaf) in leaves.iter().enumerate() {
        if i > 0 {
            // `x is fresh` is one premise.
            let words = !leaf.fraction && !leaves[i - 1].fraction;
            let joined = words && leaf.maths != leaves[i - 1].maths;
            tex.push_str(match (named, joined) {
                (true, _) => " \\; ",
                (_, true) => "\\ ",
                _ => " \\quad ",
            });
        }
        tex.push_str(&leaf.tex);
    }
    Leaf {
        tex,
        maths: leaves.iter().any(|l| l.maths),
        fraction: named,
        words: match named {
            true => leaves.iter().filter(|l| l.fraction).map(|l| l.words).sum(),
            false => leaves.iter().map(|l| l.words).sum(),
        },
        formulas: leaves.iter().map(|l| l.formulas).sum(),
        size: largest(leaves),
    }
}

fn largest(leaves: &[Leaf]) -> f64 {
    leaves.iter().map(|l| l.size).fold(0.0, f64::max)
}

/// Without a relation, so that it may be the name of a rule.
fn is_label(tex: &str) -> bool {
    const RELATIONS: &[&str] = &[
        "\\vdash",
        "\\Rightarrow",
        "\\vDash",
        "\\in",
        "=",
        ":",
        "\\Vdash",
    ];
    let other = tex.replace("\\infty", "").replace("\\int", "");
    tex.len() < 80 && !RELATIONS.iter().any(|s| other.contains(s))
}

/// `(\to I)`, `\wedge_L`: the name of a rule rather than a premise.
fn is_name(tex: &str) -> bool {
    let tex = tex.trim().trim_start_matches("\\scriptstyle ");
    if !is_label(tex) {
        return false;
    }
    if tex.starts_with(['(', '[']) && tex.ends_with([')', ']']) {
        return tex.len() < 40;
    }
    // A connective and its side.
    let Some(command) = tex.strip_prefix('\\') else {
        return false;
    };
    let rest = command.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let command = &command[..command.len() - rest.len()];
    // Letters stand for formulas: `\varphi_1`.
    if super::symbols::is_letter(command) || command.starts_with("math") {
        return false;
    }
    let rest = rest.trim();
    let (marks, rest) = strip_commands(rest);
    let rest: String = rest.chars().filter(|c| c.is_alphanumeric()).collect();
    let labelled = marks && rest.is_empty() || (1..4).contains(&rest.len());
    labelled && rest.chars().all(|c| "LRIEilre0123456789".contains(c))
}

/// Takes the commands off, and says whether any sign was among them.
fn strip_commands(tex: &str) -> (bool, String) {
    let mut out = String::new();
    let mut signs = false;
    let mut parts = tex.split('\\');
    out.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let rest = part.trim_start_matches(|c: char| c.is_ascii_alphabetic());
        let command = &part[..part.len() - rest.len()];
        signs |= !command.starts_with("math") && !command.starts_with("text");
        out.push_str(rest);
    }
    (signs, out)
}

fn column(parts: Vec<Part>) -> Option<Leaf> {
    // `────── (name)` in a row of its own.
    fn line(part: &Part) -> Option<Option<Leaf>> {
        match part {
            Part::Line => Some(None),
            Part::Column(parts) | Part::Row(parts) => {
                let mut rest = parts.iter().filter(|p| !is_blank(p));
                let (first, second) = (rest.next()?, rest.next());
                if rest.next().is_some() {
                    return None;
                }
                match (line(first), second) {
                    (Some(None), None) => Some(None),
                    (Some(None), Some(name)) if matches!(part, Part::Row(_)) => {
                        Some(Some(compile(name.clone())?))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
    let mut flat = Vec::new();
    for part in parts {
        match alone(part) {
            // The line is the edge of a box.
            Part::Column(inner)
                if matches!(inner.first(), Some(Part::Line))
                    || matches!(inner.last(), Some(Part::Line)) =>
            {
                flat.extend(inner);
            }
            part => flat.push(part),
        }
    }
    let mut groups: Vec<Vec<Leaf>> = vec![Vec::new()];
    let mut names: Vec<Option<Leaf>> = Vec::new();
    for part in flat {
        if let Some(name) = line(&part) {
            groups.push(Vec::new());
            names.push(name);
            continue;
        }
        let leaf = compile(part)?;
        if !leaf.tex.is_empty() {
            groups.last_mut()?.push(leaf);
        }
    }
    let mut groups = groups.into_iter();
    let mut first = groups.next()?;
    // The name above the premises.
    let above = match first.as_slice() {
        [name, _, ..] if !name.maths && !names.is_empty() => Some(first.remove(0)),
        [name, rule] if rule.fraction && !name.maths => Some(first.remove(0)),
        _ => None,
    };
    if let ([rule, name], true) = (first.as_slice(), names.is_empty()) {
        if rule.fraction && !name.maths {
            let tex = format!(
                "\\begin{{array}}{{@{{}}c@{{}}}} {} \\\\ {} \\end{{array}}",
                rule.tex, name.tex
            );
            return Some(Leaf {
                tex,
                ..rule.clone()
            });
        }
    }
    let mut out = under(first);
    for (group, name) in groups.zip(names) {
        // Below the line of a protocol or an algorithm come its steps.
        if group.len() != 1 {
            return None;
        }
        let below = under(group);
        if !below.maths || below.fraction {
            return None;
        }
        // `x is a sentence` is no conclusion.
        if below.words > 3 * below.formulas {
            return None;
        }
        let mut tex = format!("\\dfrac{{{}}}{{{}}}", out.tex, below.tex);
        if let Some(name) = name {
            tex.push_str(" \\; ");
            tex.push_str(&name.tex);
        }
        out = Leaf {
            tex,
            maths: true,
            fraction: true,
            words: out.words + below.words,
            formulas: out.formulas + below.formulas,
            size: out.size.max(below.size),
        };
    }
    if let Some(name) = above {
        out.tex = format!(
            "\\begin{{array}}{{@{{}}l@{{}}}} {} \\\\ {} \\end{{array}}",
            name.tex, out.tex
        );
    }
    Some(out)
}

/// What is alone in its rows and columns.
fn alone(part: Part) -> Part {
    match part {
        Part::Row(mut parts) | Part::Column(mut parts)
            if parts.iter().filter(|p| !is_blank(p)).count() == 1 =>
        {
            parts.retain(|p| !is_blank(p));
            parts.pop().map_or(Part::Nothing, alone)
        }
        part => part,
    }
}

fn is_blank(part: &Part) -> bool {
    match part {
        Part::Nothing => true,
        Part::Row(parts) | Part::Column(parts) => parts.iter().all(is_blank),
        _ => false,
    }
}

/// Lines under each other without a rule between them.
fn under(mut leaves: Vec<Leaf>) -> Leaf {
    match leaves.len() {
        0 => Leaf::default(),
        1 => leaves.remove(0),
        _ => {
            let lines: Vec<&str> = leaves.iter().map(|l| l.tex.as_str()).collect();
            Leaf {
                tex: format!(
                    "\\begin{{gathered}} {} \\end{{gathered}}",
                    lines.join(" \\\\ ")
                ),
                maths: leaves.iter().any(|l| l.maths),
                fraction: false,
                words: leaves.iter().map(|l| l.words).sum(),
                formulas: leaves.iter().map(|l| l.formulas).sum(),
                size: largest(&leaves),
            }
        }
    }
}
