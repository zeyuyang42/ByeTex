//! Equation numbers that the author typed: in the formula itself, in the cell
//! of a grid next to it, or on the line after it. They become real numbers, and
//! what the text says about `(2)` a live reference.

use std::collections::{HashMap, HashSet};

use super::number::text_of;
use crate::ir::{self, Block, Equation, EquationRow, Inline, Inlines, RefTarget};

/// What a number looks like as TeX: `\tag{…}` until [`settle`] has counted.
fn tagged(number: &str) -> String {
    format!("\\tag{{{number}}}")
}

fn tag_of(number: Option<&str>) -> Option<&str> {
    number?.strip_prefix("\\tag{")?.strip_suffix('}')
}

/// How sure a mark in brackets is to be a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// `1`, `2.3`, `A.1`, `4b`, `5'`.
    Count,
    /// `*`, `\star`, `\dagger`.
    Sign,
    /// `P`, `LP`, `ii`.
    Name,
}

fn kind(bare: &str) -> Option<Kind> {
    const SIGNS: &[&str] = &[
        "*",
        "**",
        "***",
        "\\star",
        "\\star\\star",
        "\\ast",
        "\\ast\\ast",
        "\\dagger",
        "\\ddagger",
        "\\diamond",
        "\\sharp",
        "\\natural",
        "⋆",
        "∗",
        "†",
        "‡",
        "★",
    ];
    if SIGNS.contains(&bare) {
        return Some(Kind::Sign);
    }
    let core = bare.trim_end_matches(['\'', '′', '*']);
    let counted = {
        let rest = core.strip_prefix(|c: char| c.is_ascii_uppercase());
        let rest = rest.map_or(core, |r| r.trim_start_matches(['.', '-']));
        let rest = rest.strip_suffix(|c: char| c.is_ascii_lowercase());
        let rest = rest.unwrap_or_else(|| {
            let rest = core.strip_prefix(|c: char| c.is_ascii_uppercase());
            rest.map_or(core, |r| r.trim_start_matches(['.', '-']))
        });
        rest.split(['.', '-', '–'])
            .all(|p| (1..=3).contains(&p.len()) && p.chars().all(|c| c.is_ascii_digit()))
            && rest.split(['.', '-', '–']).count() <= 3
    };
    if counted && core != "0" {
        return Some(Kind::Count);
    }
    let name = |s: &str| (1..=4).contains(&s.len()) && s.chars().all(|c| c.is_ascii_uppercase());
    let roman = matches!(
        bare,
        "i" | "ii" | "iii" | "iv" | "v" | "vi" | "vii" | "viii" | "ix"
    );
    (name(core) || roman).then_some(Kind::Name)
}

/// A number at the end of a formula.
struct Last<'a> {
    bare: &'a str,
    at: usize,
    /// Set as text.
    words: bool,
    /// `[3]`
    square: bool,
}

/// What stands between the brackets that end `tex`.
fn last_brackets(tex: &str) -> Option<Last<'_>> {
    let tex = tex.trim_end();
    if let Some(open) = tex.strip_suffix('}') {
        if let Some((before, rest)) = open.rsplit_once("\\textcolor[HTML]{") {
            let (_, inner) = rest.split_once("}{")?;
            let last = last_brackets(inner).filter(|l| l.at == 0)?;
            return Some(Last {
                at: before.len(),
                ..last
            });
        }
        return WORDS.iter().find_map(|command| {
            let (before, words) = open.rsplit_once(command)?;
            let square = in_square(words);
            Some(Last {
                bare: after_noun(words)
                    .or(square)
                    .or_else(|| in_brackets(words))?,
                at: before.len(),
                words: true,
                square: square.is_some(),
            })
        });
    }
    let square = tex.ends_with(']');
    let at = tex.rfind(if square { '[' } else { '(' })?;
    let bare = match square {
        true => in_square(&tex[at..])?,
        // Not the end of `f(1)`.
        false => plain(tex[at + 1..].strip_suffix(')')?),
    };
    Some(Last {
        bare,
        at,
        words: false,
        square,
    })
}

/// `a = b \quad (3)`
pub(super) fn ends_in_number(tex: &str) -> bool {
    last_brackets(without_spaces(tex).0).is_some_and(|last| kind(last.bare).is_some())
}

/// `[3]` → `3`, for numbers only.
fn in_square(words: &str) -> Option<&str> {
    let bare = words.trim().strip_prefix('[')?.strip_suffix(']')?;
    let digits = !bare.is_empty() && bare.chars().all(|c| c.is_ascii_digit() || c == '.');
    (digits && kind(bare) == Some(Kind::Count)).then_some(bare)
}

/// `Eq. (3)`, `(Eq. 3)`
fn after_noun(words: &str) -> Option<&str> {
    let words = words.trim();
    let inner = words.strip_prefix('(').and_then(|w| w.strip_suffix(')'));
    let (noun, number) = inner.unwrap_or(words).rsplit_once(['.', ' ', '~'])?;
    let bare = match inner {
        Some(_) => number,
        None => in_brackets(number)?,
    };
    (is_equation(&last_word(noun)?) && kind(bare) == Some(Kind::Count)).then_some(bare)
}

/// Whether a noun can only mean an equation.
fn is_equation(noun: &str) -> bool {
    NOUNS.contains(&noun)
        && ["eq", "éq", "ec", "gl", "form"]
            .iter()
            .any(|start| noun.starts_with(start))
}

const WORDS: &[&str] = &[
    "\\text{",
    "\\textup{",
    "\\mathrm{",
    "\\textbf{",
    "\\mathbf{",
];

/// `(3)` → `3`.
pub fn in_brackets(words: &str) -> Option<&str> {
    let inner = words.trim().strip_prefix(['(', '（'])?;
    let bare = inner.strip_suffix([')', '）'])?;
    (!bare.contains(['(', ')', '{', '}'])).then(|| bare.trim())
}

/// `\mathrm{P}` → `P`.
fn plain(bare: &str) -> &str {
    let bare = bare.trim();
    WORDS
        .iter()
        .find_map(|c| bare.strip_prefix(c)?.strip_suffix('}'))
        .filter(|inner| !inner.contains(['{', '}']))
        .unwrap_or(bare)
}

/// Takes the spaces off one end; returns the rest and how wide they were.
fn without_spaces(tex: &str) -> (&str, f32) {
    const SPACES: &[(&str, f32)] = &[
        ("\\qquad", 2.0),
        ("\\quad", 1.0),
        ("\\enspace", 0.5),
        ("\\;", 0.3),
        ("\\:", 0.2),
        ("\\,", 0.17),
        ("\\ ", 0.3),
        ("\\!", -0.17),
        ("~", 0.3),
    ];
    let mut tex = tex.trim_end();
    let mut em = 0.0;
    loop {
        if let Some((rest, width)) = tex
            .strip_suffix("em}")
            .and_then(|t| t.rsplit_once("\\hspace{"))
        {
            if let Ok(width) = width.parse::<f32>() {
                tex = rest.trim_end();
                em += width;
                continue;
            }
        }
        // `\ ` may have lost its space.
        if tex.ends_with('\\') && !tex.ends_with("\\\\") {
            tex = tex[..tex.len() - 1].trim_end();
            em += 0.3;
            continue;
        }
        match SPACES.iter().find(|(s, _)| tex.ends_with(s)) {
            Some((space, width)) => {
                tex = tex[..tex.len() - space.len()].trim_end();
                em += width;
            }
            None => return (tex, em),
        }
    }
}

/// `a = b \qquad \cdots\cdots (3)`: takes dots that lead to a number off.
fn without_leaders(tex: &str) -> Option<(&str, f32)> {
    let mut rest = tex;
    let mut count = 0;
    let mut gap = 0.0;
    while let Some(shorter) = ["\\cdots", "\\ldots", "\\dots"]
        .iter()
        .find_map(|dots| rest.strip_suffix(dots))
    {
        count += 1;
        (rest, gap) = without_spaces(shorter);
    }
    (count > 2 || count > 0 && gap > 0.9).then_some((rest, 9.0))
}

fn is_cell_end(tex: &str) -> bool {
    tex.ends_with('&') && !tex.ends_with("\\&")
}

/// Takes the typed number off a row. `fill`: there is a `#h(1fr)` in it.
pub fn cut(row: &mut EquationRow, fill: bool) -> Option<String> {
    let Last {
        bare,
        at,
        words,
        square,
    } = last_brackets(without_spaces(&row.tex).0)?;
    let kind = kind(bare)?;
    let (rest, gap) = without_spaces(&row.tex[..at]);
    let (rest, gap) = without_leaders(rest).unwrap_or((rest, gap));
    let points = row.cells.len();
    let own_cell = is_cell_end(rest) && points > 2;
    let gap = match (fill, own_cell) {
        (true, _) => 9.0,
        (_, true) => gap + 1.0,
        _ => gap,
    };
    let needed = match kind {
        // `a \equiv b \quad (3)`
        Kind::Count if square || rest.contains("\\equiv") => 1.9,
        Kind::Count | Kind::Sign => 0.95,
        Kind::Name if words => 0.95,
        Kind::Name => 1.9,
    };
    let mut rest = rest;
    while is_cell_end(rest) {
        rest = without_spaces(&rest[..rest.len() - 1]).0;
    }
    if gap < needed || rest.is_empty() || rest.ends_with(['=', '+', '(']) {
        return None;
    }
    let number = bare.to_string();
    let width = 1000.0 * (gap.min(8.0) + 0.45 * number.len() as f32 + 0.8);
    row.width = row.width.saturating_sub(width as u32);
    row.tex.truncate(rest.len());
    row.square = square;
    if points > 1 {
        row.cells.truncate(row.tex.matches('&').count() + 1);
    }
    row.breaks.retain(|b| b.at < row.tex.len());
    Some(number)
}

/// Finds typed numbers in the rows of a display that has none otherwise.
pub fn read(eq: &mut Equation, fills: &[bool]) {
    let fill = |i: usize| fills.get(i).copied().unwrap_or(false);
    let before = eq.rows.clone();
    let found: Vec<Option<String>> = eq
        .rows
        .iter_mut()
        .enumerate()
        .map(|(i, row)| cut(row, fill(i)))
        .collect();
    if found.iter().all(Option::is_none) {
        return;
    }
    // `(1)` in a column of reasons is one of them.
    let columns = |r: &EquationRow| r.tex.matches('&').count();
    let widest = before.iter().zip(&found).filter(|(_, n)| n.is_some());
    let widest = widest.map(|(r, _)| columns(r)).max().unwrap_or(0);
    let reason = |(row, n): (&EquationRow, &Option<String>)| {
        let last = row.tex.rsplit('&').next().unwrap_or_default();
        n.is_none() && columns(row) >= widest.max(2) && last.contains("\\text")
    };
    if before.iter().zip(&found).any(reason) {
        eq.rows = before;
        return;
    }
    eq.numbered = true;
    if let [one] = found.as_slice() {
        eq.number = one.as_deref().map(tagged);
        return;
    }
    eq.per_row = true;
    for (row, number) in eq.rows.iter_mut().zip(found) {
        row.numbered = number.is_some();
        row.number = number.as_deref().map(tagged);
    }
}

/// Sets the number that a show rule or a function drew next to a formula.
pub fn give(eq: &mut Equation, bare: &str) {
    eq.numbered = true;
    eq.per_row = false;
    eq.number = Some(tagged(bare));
}

/// The typed numbers of a display, in brackets.
pub fn typed_numbers(eq: &Equation) -> Vec<String> {
    let rows = eq.rows.iter().map(|r| r.number.as_deref());
    rows.chain([eq.number.as_deref()])
        .filter_map(tag_of)
        .map(|n| format!("({n})"))
        .collect()
}

// ---------- the whole paper ----------

/// Joins numbers with their formulas and makes everything about them live.
pub fn settle(body: &mut Vec<Block>) {
    let mut moved = HashSet::new();
    adopt(body, &mut moved);
    let mut count = Count::new(body);
    count.blocks(body);
    // Packages hang labels on something of their own.
    moved.extend(count.taken);
    let mut aliases = HashMap::new();
    each_equation(body, &mut |eq| {
        if let (Some(alias), Some(label)) = (eq.alias.take(), &eq.label) {
            aliases.insert(alias, label.clone());
        }
    });
    let mut square = false;
    each_equation(body, &mut |eq| {
        square |= eq.rows.iter().any(|r| r.square);
    });
    let mut mentions = Mentions {
        aliases,
        bare: false,
        labels: count.typed,
        used: HashSet::new(),
        moved,
        lists: has_lists(body),
        cited: has_typed_works(body),
        square,
    };
    each_text(body, &mut |text| mentions.text(text));
    let unused: HashSet<String> = count
        .made
        .into_iter()
        .filter(|l| !mentions.used.contains(l))
        .collect();
    each_equation(body, &mut |eq| {
        eq.label.take_if(|l| unused.contains(l));
        for row in &mut eq.rows {
            row.label.take_if(|l| unused.contains(l));
        }
    });
}

/// The lists of blocks that are part of the running text of `block`.
fn inner(block: &mut Block) -> Vec<&mut Vec<Block>> {
    match block {
        Block::List(list) => list.items.iter_mut().map(|i| &mut i.body).collect(),
        Block::Terms(terms) | Block::Pairs(terms) => terms.iter_mut().map(|t| &mut t.1).collect(),
        Block::Quote { body, .. } | Block::Align(_, body) | Block::Boxed(body) => vec![body],
        Block::Theorem(theorem) => vec![&mut theorem.body],
        _ => Vec::new(),
    }
}

/// A number that is all a block says.
fn lone_number(block: &Block) -> Option<String> {
    match block {
        Block::Par(body) if body.len() <= 3 => {
            let text = text_of(body);
            let bare = in_brackets(&text)?;
            kind(bare).map(|_| bare.to_string())
        }
        Block::Align(_, body) => match body.as_slice() {
            [one] => lone_number(one),
            _ => None,
        },
        _ => None,
    }
}

fn unnumbered(block: &mut Block) -> Option<&mut Equation> {
    match block {
        Block::Equation(eq) if !eq.numbered => Some(eq),
        _ => None,
    }
}

fn adopt(blocks: &mut Vec<Block>, moved: &mut HashSet<String>) {
    split_lines(blocks);
    for block in blocks.iter_mut() {
        for body in inner(block) {
            adopt(body, moved);
        }
        let made = match block {
            Block::Align(_, body) if matches!(body.as_slice(), [Block::Equation(_)]) => body.pop(),
            Block::Boxed(body) => match body.as_mut_slice() {
                [Block::Equation(eq)] => Some(Block::Equation(framed(eq))),
                _ => None,
            },
            Block::Par(body) => formula_line(body).map(Block::Equation),
            Block::Table(table) => rows_of(table).map(Block::Equation),
            Block::Figure(figure) if figure.caption.is_none() && figure.panels.is_empty() => {
                counted(
                    &figure.word,
                    &mut figure.label,
                    figure.numbered,
                    &figure.body,
                    moved,
                )
            }
            Block::Theorem(t) if t.name.is_none() => {
                counted(&t.word, &mut t.label, t.numbered, &t.body, moved)
            }
            _ => None,
        };
        if let Some(made) = made {
            *block = made;
        }
    }
    let mut i = 0;
    while i + 1 < blocks.len() {
        let (left, right) = blocks.split_at_mut(i + 1);
        let (a, b) = (&mut left[i], &mut right[0]);
        // After the formula, or before it.
        let gone = match (unnumbered(a), lone_number(b)) {
            (Some(eq), Some(number)) => {
                give(eq, &number);
                Some(i + 1)
            }
            _ => match (lone_number(a), unnumbered(b)) {
                (Some(number), Some(eq)) if kind(&number) == Some(Kind::Count) => {
                    give(eq, &number);
                    Some(i)
                }
                _ => None,
            },
        };
        match gone {
            Some(at) => {
                blocks.remove(at);
                i = at.max(1);
            }
            None => i += 1,
        }
    }
}

/// A display with a frame around it.
pub fn framed(eq: &Equation) -> Equation {
    let rows: Vec<&str> = eq.rows.iter().map(|r| r.tex.as_str()).collect();
    let tex = match rows.as_slice() {
        [one] => (*one).to_string(),
        rows => format!(
            "\\begin{{aligned}}\n{}\n\\end{{aligned}}",
            rows.join(" \\\\\n")
        ),
    };
    let width = eq.rows.iter().map(|r| r.width).max().unwrap_or(0);
    Equation {
        rows: vec![EquationRow {
            tex: format!("\\boxed{{{tex}}}"),
            width: width + 600,
            square: eq.rows.iter().any(|r| r.square),
            ..Default::default()
        }],
        per_row: false,
        ..eq.clone()
    }
}

/// `… is #box(width: 100%)[#h(1fr) $display(E = m c^2)$ #h(1fr) (1)] and …`:
/// a formula set large in the line, with a number, stands on its own.
fn split_lines(blocks: &mut Vec<Block>) {
    let mut at = 0;
    while at < blocks.len() {
        let found = match &blocks[at] {
            Block::Par(body) if body.len() > 2 => body.windows(2).position(|pair| {
                matches!(pair, [Inline::Math(tex), Inline::Text(text)]
                    if tex.starts_with("\\displaystyle") && leading_number(text).is_some())
            }),
            _ => None,
        };
        at += 1;
        let (Some(i), Some(Block::Par(body))) = (found, blocks.get_mut(at - 1)) else {
            continue;
        };
        let mut tail = body.split_off(i);
        let mut rest = tail.split_off(2);
        let (Some(Inline::Text(text)), Some(Inline::Math(tex))) = (tail.pop(), tail.pop()) else {
            continue;
        };
        let (number, after) = leading_number(&text).unwrap_or_default();
        let mut eq = formula(&tex);
        give(&mut eq, number);
        if !after.trim().is_empty() {
            rest.insert(0, Inline::Text(after.trim_start().to_string()));
        }
        let gone = !body.iter().any(|i| match i {
            Inline::Text(t) => !t.trim().is_empty(),
            _ => true,
        });
        if gone {
            at -= 1;
            blocks.remove(at);
        }
        blocks.insert(at, Block::Equation(eq));
        if !rest.is_empty() {
            blocks.insert(at + 1, Block::Par(rest));
        }
        at += 1;
    }
}

/// `(1) and` → `1` and ` and`.
fn leading_number(text: &str) -> Option<(&str, &str)> {
    let (bare, rest) = text.trim_start().strip_prefix('(')?.split_once(')')?;
    (kind(bare)? == Kind::Count).then_some((bare, rest))
}

/// `#h(1fr) $E = m c^2$ #h(1fr) (1)`.
fn formula_line(body: &[Inline]) -> Option<Equation> {
    let mut parts = body.iter().filter(|i| match i {
        Inline::Text(t) => !t.trim().is_empty(),
        Inline::NoBreakSpace | Inline::Break => false,
        _ => true,
    });
    let Inline::Math(tex) = parts.next()? else {
        return None;
    };
    let rest: Vec<Inline> = parts.cloned().collect();
    let text = text_of(&rest);
    let bare = in_brackets(&text)?;
    if kind(bare)? != Kind::Count {
        return None;
    }
    let mut eq = formula(tex);
    give(&mut eq, bare);
    Some(eq)
}

fn formula(tex: &str) -> Equation {
    let tex = tex.trim();
    let tex = tex.strip_prefix("\\displaystyle").unwrap_or(tex).trim();
    Equation {
        rows: vec![EquationRow {
            tex: tex.replace("\\allowbreak ", ""),
            numbered: true,
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// Formulas on one line that still know how wide they are and where the line
/// may end.
fn side_by_side(rows: &[EquationRow]) -> EquationRow {
    let mut one = EquationRow::default();
    for row in rows {
        if !one.tex.is_empty() {
            one.tex.push(' ');
            one.breaks.push(crate::ir::Break {
                at: one.tex.len(),
                width: one.width,
                kind: crate::ir::BreakKind::Clause,
            });
            one.tex.push_str("\\qquad ");
            one.width += 2000;
        }
        let (at, before) = (one.tex.len(), one.width);
        one.breaks
            .extend(row.breaks.iter().map(|b| crate::ir::Break {
                at: b.at + at,
                width: b.width + before,
                kind: b.kind,
            }));
        one.tex.push_str(&row.tex);
        one.width += row.width;
    }
    one
}

/// A table without lines whose rows are formulas with a number, or a row of
/// formulas.
pub fn rows_of(table: &ir::Table) -> Option<Equation> {
    let lined = table.rules.iter().any(|r| *r != ir::RowRule::None);
    if lined || table.vrules.contains(&true) || table.rows.is_empty() {
        return None;
    }
    if let [row] = table.rows.as_slice() {
        // One cell with several lines, one with their number or numbers.
        let cells: Vec<&[Block]> = row
            .cells
            .iter()
            .map(|c| match c.body.as_slice() {
                [Block::Align(_, inner)] => inner,
                body => body,
            })
            .filter(|body| !body.is_empty())
            .collect();
        if let [[Block::Equation(eq)], last] = cells.as_slice() {
            let found: Option<Vec<String>> = last.iter().map(lone_number).collect();
            let found = found.filter(|_| !eq.numbered && eq.rows.len() > 1);
            let mut eq = eq.clone();
            match found.as_deref() {
                Some([one]) => {
                    give(&mut eq, one);
                    return Some(eq);
                }
                Some(all) if all.len() == eq.rows.len() => {
                    eq.numbered = true;
                    eq.per_row = true;
                    for (row, number) in eq.rows.iter_mut().zip(all) {
                        row.numbered = true;
                        row.number = Some(tagged(number));
                    }
                    return Some(eq);
                }
                _ => {}
            }
        }
    }
    let mut whole = Equation {
        numbered: true,
        ..Default::default()
    };
    let mut numbers = Vec::new();
    let mut displays = true;
    let mut last = Vec::new();
    for row in &table.rows {
        let mut tex = Vec::new();
        let mut measured: Vec<EquationRow> = Vec::new();
        let mut number = None;
        for cell in row.cells.iter().filter(|c| !c.body.is_empty()) {
            let [block] = cell.body.as_slice() else {
                return None;
            };
            if let Some(found) = lone_number(block) {
                if number.replace(found).is_some() {
                    return None;
                }
                continue;
            }
            let block = match block {
                Block::Align(_, inner) => inner.first()?,
                other => other,
            };
            match block {
                Block::Equation(eq) if !eq.numbered && eq.rows.len() == 1 => {
                    let row = eq.rows.first()?;
                    tex.push(row.tex.clone());
                    measured.push(row.clone());
                }
                Block::Par(body) => match body.as_slice() {
                    [Inline::Math(one)] => {
                        displays = false;
                        tex.push(formula(one).rows.first()?.tex.clone());
                    }
                    _ => return None,
                },
                _ => return None,
            }
        }
        if tex.is_empty() || tex.len() > 3 {
            return None;
        }
        whole.rows.push(EquationRow {
            tex: match tex.as_slice() {
                [left, sign, right] => format!("{left} &{sign} {right}"),
                all => all.join(" &"),
            },
            numbered: number.is_some(),
            number: number.as_deref().map(tagged),
            ..Default::default()
        });
        numbers.extend(number);
        last = measured;
    }
    if let [one] = whole.rows.as_mut_slice() {
        if numbers.is_empty() {
            let several = displays && one.tex.contains(" &") && !one.tex.contains("\\begin");
            if !several {
                return None;
            }
            whole.numbered = false;
            *one = side_by_side(&last);
        }
        one.tex = one.tex.replace(" &", " ");
        whole.number = one.number.take();
    } else if numbers.is_empty() {
        return None;
    } else {
        whole.per_row = true;
    }
    Some(whole)
}

/// An equation in a figure of its own kind, only there to be counted.
fn counted(
    word: &str,
    label: &mut Option<String>,
    numbered: bool,
    body: &[Block],
    moved: &mut HashSet<String>,
) -> Option<Block> {
    let word = word.to_lowercase();
    let called = ["eq", "gl", "éq", "ec", "formel", "formula"]
        .iter()
        .any(|w| word.starts_with(w));
    if !called {
        return None;
    }
    let one = match body {
        [Block::Align(_, inner)] => inner,
        body => body,
    };
    let [Block::Equation(eq)] = one else {
        return None;
    };
    let mut eq = eq.clone();
    eq.numbered |= numbered;
    if let Some(label) = label.take() {
        moved.insert(label.clone());
        eq.label.get_or_insert(label);
    }
    Some(Block::Equation(eq))
}

/// Walks through the numbers as LaTeX will count them.
#[derive(Default)]
struct Count {
    /// `2.3` rather than `7`.
    dotted: bool,
    section: usize,
    letter: Option<char>,
    last: usize,
    /// The letter of the last number, if it had one.
    sub: Option<char>,
    /// All typed numbers.
    all: HashSet<String>,
    /// Typed numbers and the labels of their equations.
    typed: HashMap<String, String>,
    /// Labels made here.
    made: Vec<String>,
    taken: HashSet<String>,
}

impl Count {
    fn new(body: &mut [Block]) -> Self {
        let mut count = Self::default();
        let (mut dotted, mut all) = (0, 0);
        each_equation(body, &mut |eq| {
            count.taken.extend(eq.label.clone());
            count
                .taken
                .extend(eq.rows.iter().filter_map(|r| r.label.clone()));
            for number in numbers(eq) {
                count.all.extend(tag_of(Some(number)).map(str::to_string));
                all += 1;
                dotted += usize::from(bare_number(number).contains(['.', '-', '–']));
            }
        });
        count.dotted = 2 * dotted > all;
        count
    }

    fn blocks(&mut self, blocks: &mut [Block]) {
        for block in blocks {
            match block {
                Block::Heading {
                    level: 1,
                    numbered: true,
                    ..
                } => {
                    self.section += 1;
                    self.letter = self.letter.map(|c| char::from((c as u8).saturating_add(1)));
                    if self.dotted || self.letter.is_some() {
                        self.last = 0;
                    }
                }
                Block::AppendixStart => {
                    self.section = 0;
                    self.letter = Some('@');
                }
                Block::Equation(eq) => self.equation(eq),
                other => {
                    for body in inner(other) {
                        self.blocks(body);
                    }
                }
            }
        }
    }

    fn equation(&mut self, eq: &mut Equation) {
        if !eq.numbered {
            return;
        }
        if eq.per_row {
            for row in eq.rows.iter_mut().filter(|r| r.numbered) {
                self.number(&mut row.number, &mut row.label);
            }
        } else {
            self.number(&mut eq.number, &mut eq.label);
        }
    }

    fn number(&mut self, number: &mut Option<String>, label: &mut Option<String>) {
        let Some(tag) = tag_of(number.as_deref()).map(str::to_string) else {
            self.sub = None;
            let bare = number.as_deref().map(bare_number).unwrap_or_default();
            let digits = bare.trim_end_matches(|c: char| c.is_ascii_lowercase());
            let digits = digits.rsplit(['.', '-']).next().unwrap_or_default();
            match digits.trim_start_matches(char::is_alphabetic).parse() {
                Ok(n) => self.last = n,
                Err(_) if number.is_none() => self.last += 1,
                Err(_) => {}
            }
            return;
        };
        let next = self.last + 1;
        let is = |tag: &str, n: usize| match self.letter {
            _ if tag.contains(['-', '–']) => {
                let section = self.letter.map(String::from);
                let section = section.unwrap_or_else(|| self.section.to_string());
                let rest = tag.strip_prefix(section.as_str());
                let rest = rest.and_then(|r| r.strip_prefix(['-', '–']));
                self.dotted && rest.is_some_and(|r| r == n.to_string())
            }
            Some(letter) => tag == format!("{letter}.{n}") || tag == format!("{letter}{n}"),
            None if self.dotted => tag == format!("{}.{n}", self.section),
            None => tag == n.to_string(),
        };
        // `4a`, `4b`
        let sub = tag.chars().last().filter(char::is_ascii_lowercase);
        let stem = sub.map_or("", |_| &tag[..tag.len() - 1]);
        let first = sub == Some('a') && is(stem, next) && self.all.contains(&format!("{stem}b"));
        let after = self.sub.map(|c| char::from((c as u8).saturating_add(1)));
        let further = sub.is_some() && sub == after && is(stem, self.last);
        let same = is(&tag, next) || first || further;
        if same {
            // LaTeX comes to the same number.
            self.last += usize::from(!further);
            *number = Some(format!("({tag})"));
        }
        self.sub = sub.filter(|_| same);
        let name = match kind(&tag) {
            Some(Kind::Count) => format!("eq:{}", tag.replace(['\'', '′', '*'], "-prime")),
            _ if tag.chars().all(|c| c.is_ascii_alphanumeric()) => format!("eq:{tag}"),
            _ => format!("eq:mark{}", self.made.len() + 1),
        };
        if label.is_none() && !self.taken.contains(&name) {
            self.taken.insert(name.clone());
            self.made.push(name.clone());
            *label = Some(name);
        }
        if let Some(label) = label {
            // Used twice, a number says nothing about which one is meant.
            let twice = self.typed.insert(tag.clone(), label.clone()).is_some();
            if twice {
                self.typed.insert(tag, String::new());
            }
        }
    }
}

fn numbers(eq: &Equation) -> Vec<&str> {
    let rows = eq.rows.iter().filter(|r| eq.per_row && r.numbered);
    let rows = rows.filter_map(|r| r.number.as_deref());
    let whole = eq.number.as_deref().filter(|_| !eq.per_row);
    rows.chain(whole).collect()
}

fn bare_number(number: &str) -> &str {
    tag_of(Some(number)).unwrap_or(number.trim_matches(|c| "()[]".contains(c)))
}

pub fn each_equation(blocks: &mut [Block], f: &mut dyn FnMut(&mut Equation)) {
    for block in blocks {
        if let Block::Equation(eq) = block {
            f(eq);
        }
        for body in inner(block) {
            each_equation(body, f);
        }
    }
}

fn each_text(blocks: &mut [Block], f: &mut dyn FnMut(&mut Inlines)) {
    for block in blocks {
        match block {
            Block::Par(body) | Block::Heading { body, .. } => inside(body, f),
            Block::Figure(figure) => {
                if let Some(caption) = &mut figure.caption {
                    inside(caption, f);
                }
            }
            Block::Theorem(theorem) => {
                if let Some(name) = &mut theorem.name {
                    inside(name, f);
                }
            }
            _ => {}
        }
        for body in inner(block) {
            each_text(body, f);
        }
    }
}

fn inside(body: &mut Inlines, f: &mut dyn FnMut(&mut Inlines)) {
    for inline in body.iter_mut() {
        match inline {
            Inline::Strong(b) | Inline::Emph(b) | Inline::Colored(_, b) | Inline::Quoted(b) => {
                inside(b, f);
            }
            Inline::Footnote { body, .. } => each_text(body, f),
            _ => {}
        }
    }
    f(body);
}

struct Mentions {
    labels: HashMap<String, String>,
    used: HashSet<String>,
    /// Labels of equations, whatever the paper has them on.
    moved: HashSet<String>,
    /// The paper has lists with items `(1)`, `(2)`.
    lists: bool,
    /// A list of references starts with `[1]`.
    cited: bool,
    /// Equations have numbers like `[1]`.
    square: bool,
    /// Second labels of equations.
    aliases: HashMap<String, String>,
    /// The list that is open has numbers without round brackets.
    bare: bool,
}

/// Words that a number in brackets after them belongs to.
const NOUNS: &[&str] = &[
    "eq",
    "eqs",
    "eqn",
    "eqns",
    "equation",
    "equations",
    "formula",
    "formulas",
    "formulae",
    "relation",
    "relations",
    "system",
    "inequality",
    "inequalities",
    "identity",
    "identities",
    "condition",
    "conditions",
    "constraint",
    "constraints",
    "expression",
    "expressions",
    "gleichung",
    "gleichungen",
    "gl",
    "gln",
    "glg",
    "formel",
    "formeln",
    "éq",
    "équation",
    "équations",
    "relación",
    "ecuación",
    "ecuaciones",
    "ec",
    "equazione",
    "equazioni",
    "equação",
    "equações",
];

/// Words that a number in brackets after them belongs to, but no equation.
const OTHERS: &[&str] = &[
    "figure",
    "figures",
    "fig",
    "figs",
    "table",
    "tables",
    "tab",
    "step",
    "steps",
    "case",
    "cases",
    "item",
    "items",
    "column",
    "columns",
    "col",
    "panel",
    "stage",
    "phase",
    "section",
    "sections",
    "sec",
    "theorem",
    "lemma",
    "axiom",
    "rule",
    "ref",
    "refs",
    "reference",
    "references",
    "part",
    "parts",
    "point",
    "points",
    "line",
    "lines",
    "footnote",
    "note",
    "schritt",
    "tabelle",
    "abbildung",
    "abb",
    "satz",
    "figura",
    "tabla",
    "tableau",
    "étape",
    "cas",
    "reaction",
    "reactions",
    "scheme",
    "model",
    "models",
    "specification",
    "question",
    "questions",
    "hypothesis",
    "are",
    "were",
    "is",
    "was",
    "either",
    "has",
    "have",
    "had",
];

impl Mentions {
    fn text(&mut self, body: &mut Inlines) {
        let mut before = String::new();
        // The last thing was a reference, or a word that joins the next to it.
        let mut listed = false;
        let mut out = Vec::with_capacity(body.len());
        for inline in std::mem::take(body) {
            match inline {
                Inline::Text(text) => self.split(&text, &mut before, &mut listed, &mut out),
                Inline::Ref(mut r) => {
                    if let Some(label) = self.aliases.get(&r.label) {
                        r.label = label.clone();
                    }
                    if self.moved.contains(&r.label) {
                        r.target = RefTarget::Equation;
                    }
                    before.push('\u{fffc}');
                    listed = r.target == RefTarget::Equation;
                    out.push(Inline::Ref(r));
                }
                // By `$(star)$`.
                Inline::Math(tex) => {
                    let label = in_brackets(&tex).filter(|b| kind(b) == Some(Kind::Sign));
                    match label.and_then(|b| self.label(b)) {
                        Some(label) => out.push(reference(label)),
                        None => out.push(Inline::Math(tex)),
                    }
                    before.push('\u{fffc}');
                    listed = false;
                }
                other => {
                    before.push(match other {
                        Inline::NoBreakSpace | Inline::Break => ' ',
                        _ => '\u{fffc}',
                    });
                    listed = false;
                    out.push(other);
                }
            }
        }
        *body = out;
    }

    fn label(&mut self, number: &str) -> Option<String> {
        let label = self.labels.get(number).filter(|l| !l.is_empty())?;
        self.used.insert(label.clone());
        Some(label.clone())
    }

    fn split(&mut self, text: &str, before: &mut String, listed: &mut bool, out: &mut Inlines) {
        let lists = self.lists || is_enumeration(text);
        let mut rest = text;
        let mut done = String::new();
        while let Some(open) = number_start(rest, before) {
            let (head, tail) = rest.split_at(open);
            before.push_str(head);
            done.push_str(head);
            let opening = tail.chars().next().map_or(1, char::len_utf8);
            let close = match tail.chars().next() {
                Some('(') => Some(')'),
                Some('（') => Some('）'),
                Some('[') => Some(']'),
                _ => None,
            };
            let (bare, length) = match close {
                Some(close) => match tail[opening..].split_once(close) {
                    Some((bare, _)) => (bare, bare.len() + opening + close.len_utf8()),
                    None => ("", opening),
                },
                None => {
                    let end = tail.find(|c: char| !(c.is_alphanumeric() || c == '.'));
                    let bare = tail[..end.unwrap_or(tail.len())].trim_end_matches('.');
                    (bare, bare.len())
                }
            };
            let joined = *listed && is_joint(head);
            let word = last_word(before).filter(|_| before.ends_with([' ', '\u{a0}', '~']));
            let fits = match (close, kind(bare)) {
                (_, None) => false,
                (Some(')' | '）'), _) => {
                    joined || is_cue(before, lists) || before.ends_with(['式', '程'])
                }
                // Where works have such numbers, `Kramers' formula [6]` cites one
                // and only `Eq. [6]` does not.
                (Some(']'), Some(Kind::Count)) if self.cited => {
                    joined && self.bare
                        || word.as_deref().is_some_and(is_equation)
                            && before.trim_end().ends_with('.')
                }
                // No equation of this paper looks like that.
                (Some(']'), _) if !self.square => false,
                // `Eq. 2`, `Eqs. [1] and [2]`
                (_, Some(Kind::Count)) => {
                    joined && self.bare || word.as_deref().is_some_and(is_equation)
                }
                _ => false,
            };
            let Some(label) = fits.then(|| self.label(bare)).flatten() else {
                *listed = false;
                let skip = if close.is_some() { opening } else { length };
                before.push_str(&tail[..skip]);
                done.push_str(&tail[..skip]);
                rest = &tail[skip..];
                continue;
            };
            if let Some(word) = word.filter(|_| !joined) {
                let several = word.ends_with('s') || word.ends_with('n') || word.ends_with('e');
                self.bare = !matches!(close, Some(')' | '）')) && several;
            }
            *listed = true;
            // `Eq. (1)` stays on one line.
            let noun = last_word(before).is_some_and(|w| NOUNS.contains(&w.as_str()));
            if noun && done.ends_with(' ') {
                done.pop();
                push(out, &mut done);
                out.push(Inline::NoBreakSpace);
            }
            push(out, &mut done);
            out.push(reference(label));
            before.push('\u{fffc}');
            rest = &tail[length..];
        }
        if !rest.is_empty() {
            *listed = *listed && is_joint(rest);
        }
        before.push_str(rest);
        done.push_str(rest);
        push(out, &mut done);
    }
}

fn push(out: &mut Inlines, text: &mut String) {
    if !text.is_empty() {
        out.push(Inline::Text(std::mem::take(text)));
    }
}

fn reference(label: String) -> Inline {
    Inline::Ref(ir::Ref {
        label,
        target: RefTarget::Equation,
        supplement: Vec::new(),
        custom: true,
        page: false,
        part: false,
    })
}

/// What stands between the members of `(1), (2) and (3)`.
/// Where the next thing in `text` starts that can be a number.
fn number_start(text: &str, before: &str) -> Option<usize> {
    let mut last = before.chars().last();
    text.char_indices().find_map(|(at, c)| {
        let inside = last.is_some_and(|l| l.is_alphanumeric() || ".,-".contains(l));
        last = Some(c);
        ("([（".contains(c) || c.is_ascii_digit() && !inside).then_some(at)
    })
}

fn is_joint(text: &str) -> bool {
    let joint = text.trim().trim_start_matches(',').trim();
    matches!(
        joint,
        "" | "and"
            | "or"
            | "to"
            | "und"
            | "bis"
            | "et"
            | "y"
            | "e"
            | "–"
            | "-"
            | "—"
            | "&"
            | "with"
    )
}

fn last_word(before: &str) -> Option<String> {
    let word = before
        .trim_end()
        .rsplit([' ', '\u{a0}', '(', '\n'])
        .next()?;
    let word = word.trim_end_matches('.').to_lowercase();
    (!word.is_empty()).then_some(word)
}

/// Whether a number in brackets after `before` is that of an equation, as in
/// `by (1)`. `lists`: such numbers count other things too.
fn is_cue(before: &str, lists: bool) -> bool {
    if !before.ends_with([' ', '\u{a0}', '~']) {
        return false;
    }
    let Some(word) = last_word(before) else {
        return false;
    };
    let word = word.rsplit(['\'', '’']).next().unwrap_or(&word);
    if NOUNS.contains(&word) {
        return true;
    }
    // `Smith (2)`, but not the first word of a sentence.
    let before = before.trim_end();
    let start = before.rfind([' ', '\u{a0}', '(', '\'', '’']);
    let (ahead, raw) = before.split_at(start.unwrap_or(0));
    let raw = raw.trim_start_matches(|c: char| !c.is_alphanumeric());
    let first = ahead.trim_end().is_empty() || ahead.trim_end().ends_with(['.', '!', '?', ':']);
    let name = !first && raw.starts_with(char::is_uppercase);
    !lists && !name && word.chars().all(char::is_alphabetic) && !OTHERS.contains(&word)
}

/// `We (1) read the data, (2) sort it and (3) print it.`
fn is_enumeration(text: &str) -> bool {
    let parts: Vec<&str> = text.split('(').collect();
    parts.windows(2).any(|pair| {
        let number = |part: &str| {
            part.split_once(')')
                .and_then(|(n, _)| n.parse::<u32>().ok())
        };
        let [a, b] = pair else { return false };
        let (Some(a_number), Some(b_number)) = (number(a), number(b)) else {
            return false;
        };
        let between = a.split_once(')').map_or("", |(_, rest)| rest);
        b_number == a_number + 1 && !is_joint(between) && {
            let end = between.trim_end();
            let end = ["and", "or", "und", "et", "y"]
                .iter()
                .find_map(|w| end.strip_suffix(w))
                .unwrap_or(end);
            end.trim_end().ends_with([',', ';'])
        }
    })
}

/// Whether the paper has a list of works that the author numbered `[1]`.
fn has_typed_works(blocks: &[Block]) -> bool {
    let starts = |body: &Inlines| matches!(body.first(), Some(Inline::Text(t)) if t.trim_start().starts_with("[1] "));
    blocks.iter().any(|block| match block {
        Block::Par(body) => starts(body),
        Block::Align(_, inner) | Block::Boxed(inner) => has_typed_works(inner),
        _ => false,
    })
}

fn has_lists(blocks: &mut [Block]) -> bool {
    blocks.iter_mut().any(|block| {
        matches!(block, Block::List(list) if list.pattern.as_deref() == Some("(1)"))
            || inner(block).into_iter().any(|b| has_lists(b))
    })
}
