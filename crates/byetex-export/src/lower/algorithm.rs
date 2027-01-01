//! Pseudocode.
//!
//! Authors set it as lines with breaks, as rows of a grid, or as nested
//! lists, and make the indents with space. While its body is lowered,
//! [`Ctx::pseudocode`] is on and horizontal space leaves marks in the text;
//! [`read`] turns those into lines with a depth and takes them out again.
//!
//! [`Ctx::pseudocode`]: super::Ctx::pseudocode

use crate::ir::{AlgorithmLine, Block, Inline, Inlines, Step};

/// A tenth of an em of indent.
pub const INDENT: char = '\u{e000}';
/// Space that pushes the rest to the right margin.
pub const FILL: char = '\u{e001}';
/// The line starts with a number of its own, which stands between two of these.
const NUMBERED: char = '\u{e002}';

/// The mark for a line with this number.
pub fn number(n: u64) -> Inline {
    Inline::Text(format!("{NUMBERED}{n}{NUMBERED}"))
}

pub fn is_number(inline: &Inline) -> bool {
    matches!(inline, Inline::Text(t) if t.starts_with(NUMBERED) && t.ends_with(NUMBERED))
}

pub fn indent(em: f64) -> String {
    let steps = (em * 10.0).round().clamp(0.0, 400.0) as usize;
    std::iter::repeat_n(INDENT, steps).collect()
}

/// Puts an indent before every line of `blocks`.
pub fn shift(blocks: &mut [Block], em: f64) {
    for block in blocks {
        match block {
            Block::Par(body) => {
                let mut out = vec![Inline::Text(indent(em))];
                for inline in std::mem::take(body) {
                    let broke = matches!(inline, Inline::Break);
                    out.push(inline);
                    if broke {
                        out.push(Inline::Text(indent(em)));
                    }
                }
                *body = out;
            }
            Block::Align(_, inner) | Block::Boxed(inner) => shift(inner, em),
            Block::List(list) => {
                for item in &mut list.items {
                    shift(&mut item.body, em);
                }
            }
            _ => {}
        }
    }
}

struct Line {
    indent: f64,
    number: Option<u64>,
    body: Inlines,
}

struct Count {
    next: u64,
    /// The items of inner lists are counted with the others.
    through: bool,
}

/// What stands before the first line of an item.
#[derive(Clone, Copy)]
struct Item<'a> {
    mark: &'a str,
    /// Inside another item with a mark.
    inner: bool,
}

/// The lines of an algorithm, and whether they are numbered. `None` when the
/// body holds something that is not a line.
pub fn read(blocks: &[Block]) -> Option<(Vec<AlgorithmLine>, bool)> {
    let mut lines = Vec::new();
    let mut items = Vec::new();
    numbers_of(blocks, &mut items);
    let through = items
        .windows(2)
        .all(|w| w[0].is_some() && w[1] == w[0].map(|n| n + 1));
    let mut count = Count { next: 1, through };
    collect(blocks, 0.0, None, &mut count, &mut lines)?;
    if lines.iter().all(|l| l.number.is_none()) {
        // The author may go on from an earlier one.
        if let Some(first) = lines.iter().find_map(|l| typed_number(&l.body)) {
            let mut again = Vec::new();
            count.next = first;
            collect(blocks, 0.0, None, &mut count, &mut again)?;
            if again.iter().filter(|l| l.number.is_some()).count() > 1 {
                lines = again;
            }
        }
    }
    lines.retain(|l| !l.body.is_empty());
    if lines.len() < 2 {
        return None;
    }
    let numbers = lines.iter().any(|l| l.number.is_some());

    // Indents come in all sizes; what counts is their order.
    let mut steps: Vec<f64> = Vec::new();
    let counted = lines.iter().filter(|l| l.number.is_some()).count();
    // Numbers in a few inner lists only say nothing about the others.
    let few = counted * 2 < lines.len();
    let mut sorted: Vec<f64> = lines
        .iter()
        .filter(|l| few || l.number.is_some() == numbers)
        .map(|l| l.indent)
        .collect();
    sorted.sort_by(f64::total_cmp);
    // Lines without a number have steps of their own only further in.
    let mut others: Vec<f64> = lines.iter().map(|l| l.indent).collect();
    others.sort_by(f64::total_cmp);
    let last = sorted.last().copied().unwrap_or(0.0);
    sorted.extend(others.into_iter().filter(|i| *i > last));
    for indent in sorted {
        if steps.last().is_none_or(|last| indent - last > 0.35) {
            steps.push(indent);
        }
    }
    let depth = |indent: f64| steps.iter().filter(|s| **s < indent - 0.35).count();
    let lines = lines
        .into_iter()
        .map(|line| {
            let (body, aside) = split_aside(line.body);
            AlgorithmLine {
                step: Step::Plain,
                depth: depth(line.indent),
                numbered: line.number.is_some(),
                number: line.number,
                body,
                aside,
            }
        })
        .collect();
    Some((lines, numbers))
}

fn collect(
    blocks: &[Block],
    base: f64,
    mut item: Option<Item>,
    count: &mut Count,
    out: &mut Vec<Line>,
) -> Option<()> {
    let within = item.is_some();
    for block in blocks {
        match block {
            Block::Par(body) => {
                for part in body.split(|i| matches!(i, Inline::Break)) {
                    // The number belongs to the first line only.
                    let empty = part.iter().all(
                        |i| matches!(i, Inline::Text(t) if t.trim_matches([' ', INDENT]).is_empty()),
                    );
                    let item = if empty { None } else { item.take() };
                    out.push(line(part, base, item, count));
                }
            }
            Block::List(list) => {
                for item in &list.items {
                    let from = out.len();
                    let mark = item.mark.as_deref().filter(|_| list.ordered || within);
                    let own = Item {
                        mark: mark.unwrap_or_default(),
                        inner: within,
                    };
                    collect(&item.body, base, mark.map(|_| own), count, out)?;
                    // Only what comes first in an item is on its level.
                    let nested = item.body.iter().position(|b| matches!(b, Block::List(_)));
                    if let Some(n) = nested {
                        let inner = lines_in(&item.body[n..]);
                        let end = out.len();
                        for line in &mut out[from.max(end.saturating_sub(inner))..] {
                            line.indent += 1.5;
                        }
                    }
                }
            }
            Block::Align(_, inner) | Block::Boxed(inner) => {
                collect(inner, base, item.take(), count, out)?
            }
            Block::Equation(eq) => {
                let tex: Vec<_> = eq.rows.iter().map(|r| r.tex.replace('&', "")).collect();
                let body = [Inline::Math(format!(
                    "\\displaystyle {}",
                    tex.join(" \\quad ")
                ))];
                out.push(line(&body, base + 1.0, item.take(), count));
            }
            Block::Code { text, numbered, .. } => {
                for (i, code) in text.lines().enumerate() {
                    let body = code.trim_start();
                    let indent = (code.len() - body.len()) as f64 * 0.5;
                    let mut body = vec![Inline::Code(body.to_string())];
                    if *numbered {
                        body.insert(0, number(i as u64 + 1));
                    }
                    out.push(line(&body, base + indent, item.take(), count));
                }
            }
            Block::Rule => {}
            _ => return None,
        }
    }
    Some(())
}

/// The numbers of all items in the order of the lines.
fn numbers_of(blocks: &[Block], out: &mut Vec<Option<u64>>) {
    for block in blocks {
        match block {
            Block::Align(_, inner) | Block::Boxed(inner) => numbers_of(inner, out),
            Block::List(list) => {
                for item in &list.items {
                    if list.ordered {
                        out.push(item.mark.as_deref().and_then(counted));
                    }
                    numbers_of(&item.body, out);
                }
            }
            _ => {}
        }
    }
}

/// How many lines a list makes.
fn lines_in(blocks: &[Block]) -> usize {
    let mut lines = Vec::new();
    let mut count = Count {
        next: 1,
        through: false,
    };
    match collect(blocks, 0.0, None, &mut count, &mut lines) {
        Some(()) => lines.len(),
        None => 0,
    }
}

fn line(part: &[Inline], base: f64, item: Option<Item>, count: &mut Count) -> Line {
    let mut body = part.to_vec();
    let mut indent = base + take_indent(&mut body);
    let mut number = None;
    plain_number(&mut body, count.next);
    if let Some(Inline::Text(text)) = body.first_mut() {
        let set = text.strip_prefix(NUMBERED);
        if let Some((digits, rest)) = set.and_then(|t| t.split_once(NUMBERED)) {
            number = digits.parse().ok();
            *text = rest.to_string();
        } else if let Some(rest) = after_number(text, count.next) {
            *text = rest;
            number = Some(count.next);
        }
        indent += take_indent(&mut body);
    }
    // Marks further in are plain space.
    clean(&mut body);
    let mut body = super::inline::tidy(body);
    if let Some(item) = item.filter(|item| number.is_none() && !item.mark.trim().is_empty()) {
        // The class counts 1, 2, 3; any other mark is text of the author.
        match counted(item.mark).filter(|_| !item.inner || count.through) {
            Some(n) => number = Some(n),
            None => {
                body.insert(0, Inline::Text(format!("{} ", item.mark.trim())));
                body = super::inline::tidy(body);
            }
        }
    }
    if let Some(n) = number {
        count.next = n + 1;
    }
    Line {
        indent,
        number,
        body,
    }
}

/// What `3.` or `(3)` counts.
fn counted(mark: &str) -> Option<u64> {
    let digits = mark.trim().trim_matches(['(', ')', '.', ':', '[', ']']);
    let plain = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit());
    digits.parse().ok().filter(|_| plain)
}

/// The number at the start of a line that nobody else has numbered.
fn typed_number(body: &[Inline]) -> Option<u64> {
    let first = body.first()?;
    if let Inline::Text(text) = first {
        let digits = text.chars().take_while(char::is_ascii_digit).count();
        let n = text[..digits].parse().ok().filter(|_| digits <= 3)?;
        return after_number(text, n).map(|_| n);
    }
    line_number(std::slice::from_ref(first))
}

/// What `03`, `L3:` or a gray `3` counts, if that is all there is.
pub fn line_number(body: &[Inline]) -> Option<u64> {
    let text = match body {
        [Inline::Math(tex)] => tex.clone(),
        _ => super::front::text::plain(body),
    };
    let text = text.replace(INDENT, "").replace(NUMBERED, " ");
    let text = text.trim().trim_end_matches([':', '.', ')', '|']);
    let digits = text.trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == '(');
    let short = text.len() - digits.len() <= 1 && (1..=3).contains(&digits.len());
    let fits = short && digits.chars().all(|c| c.is_ascii_digit());
    digits.parse().ok().filter(|_| fits)
}

/// Takes the look off the number of a line.
fn plain_number(body: &mut Inlines, due: u64) {
    let (first, rest) = match body.as_slice() {
        [] | [Inline::Text(_) | Inline::Math(_), ..] => return,
        [first, rest @ ..] => (first, rest),
    };
    let apart = match rest.first() {
        Some(Inline::Text(t)) => t.starts_with([' ', '\u{a0}', '\u{2003}', INDENT]),
        _ => false,
    };
    if apart && line_number(std::slice::from_ref(first)) == Some(due) {
        body[0] = number(due);
    }
}

/// Removes `3:`, `3.` or `3 ` when 3 is the number that is due.
fn after_number(text: &str, due: u64) -> Option<String> {
    let text = text.trim_start();
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 || text[..digits].parse() != Ok(due) {
        return None;
    }
    let rest = &text[digits..];
    let end = rest.trim_start_matches([':', '.', ')', '|']);
    let marked = end.len() < rest.len();
    let spaced = end.is_empty() || end.starts_with([' ', '\u{a0}', INDENT]);
    (marked && spaced || end.starts_with(INDENT)).then(|| end.to_string())
}

fn take_indent(body: &mut Inlines) -> f64 {
    let mut steps = 0;
    while let Some(Inline::Text(text)) = body.first_mut() {
        let rest = text.trim_start_matches([INDENT, ' ', '\u{a0}']);
        steps += text.chars().filter(|c| *c == INDENT).count()
            - rest.chars().filter(|c| *c == INDENT).count();
        *text = rest.to_string();
        if !text.is_empty() {
            break;
        }
        body.remove(0);
    }
    steps as f64 / 10.0
}

/// Takes left-over marks out of text that is not pseudocode after all.
pub fn clean(body: &mut Inlines) {
    for inline in body {
        match inline {
            Inline::Text(t) => {
                if t.contains([INDENT, NUMBERED]) {
                    let mut out = String::with_capacity(t.len());
                    for c in t.chars() {
                        match c {
                            INDENT if out.ends_with(' ') => {}
                            INDENT => out.push(' '),
                            NUMBERED if out.is_empty() => {}
                            NUMBERED => out.push(' '),
                            c => out.push(c),
                        }
                    }
                    *t = out;
                }
            }
            Inline::Strong(b)
            | Inline::Emph(b)
            | Inline::SmallCaps(b)
            | Inline::Underline(b)
            | Inline::Overline(b)
            | Inline::Turned(_, b)
            | Inline::Colored(_, b) => clean(b),
            _ => {}
        }
    }
}

/// [`clean`] for whole blocks; the right-margin mark becomes a space.
pub fn clean_blocks(blocks: &mut [Block]) {
    for block in blocks {
        match block {
            Block::Par(body) => {
                clean(body);
                for inline in body {
                    if let Inline::Text(t) = inline {
                        *t = t.replace(FILL, " ");
                    }
                }
            }
            Block::Align(_, inner) | Block::Boxed(inner) => clean_blocks(inner),
            Block::List(list) => {
                for item in &mut list.items {
                    clean_blocks(&mut item.body);
                }
            }
            _ => {}
        }
    }
}

/// Splits a line at the space that pushes the rest to the right.
fn split_aside(body: Inlines) -> (Inlines, Option<Inlines>) {
    let mut left = Vec::new();
    let mut right: Option<Inlines> = None;
    for inline in body {
        if let Inline::Text(text) = &inline {
            if let Some((a, b)) = text.split_once(FILL) {
                let b = b.replace(FILL, " ");
                match &mut right {
                    Some(right) => right.push(Inline::Text(format!("{a} {b}"))),
                    None => {
                        left.push(Inline::Text(a.to_string()));
                        right = Some(vec![Inline::Text(b)]);
                    }
                }
                continue;
            }
        }
        match &mut right {
            Some(right) => right.push(inline),
            None => left.push(inline),
        }
    }
    let tidy = super::inline::tidy;
    let right = right.map(tidy).filter(|r| !r.is_empty());
    (tidy(left), right)
}
