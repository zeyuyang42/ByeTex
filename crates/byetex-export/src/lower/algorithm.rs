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
/// The line starts with a number of its own.
pub const NUMBERED: char = '\u{e002}';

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
    numbered: bool,
    body: Inlines,
}

/// The lines of an algorithm, and whether they are numbered. `None` when the
/// body holds something that is not a line.
pub fn read(blocks: &[Block]) -> Option<(Vec<AlgorithmLine>, bool)> {
    let mut lines = Vec::new();
    let mut next = 1;
    collect(blocks, 0.0, false, &mut next, &mut lines)?;
    lines.retain(|l| !l.body.is_empty());
    if lines.len() < 2 {
        return None;
    }
    let numbers = lines.iter().any(|l| l.numbered);

    // Indents come in all sizes; what counts is their order.
    let mut steps: Vec<f64> = Vec::new();
    let mut sorted: Vec<f64> = lines
        .iter()
        .filter(|l| l.numbered == numbers)
        .map(|l| l.indent)
        .collect();
    sorted.sort_by(f64::total_cmp);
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
                numbered: line.numbered,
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
    numbered: bool,
    next: &mut u64,
    out: &mut Vec<Line>,
) -> Option<()> {
    for block in blocks {
        match block {
            Block::Par(body) => {
                for part in body.split(|i| matches!(i, Inline::Break)) {
                    out.push(line(part, base, numbered, next));
                }
            }
            Block::List(list) => {
                for item in &list.items {
                    let from = out.len();
                    let own = list.ordered || numbered;
                    collect(&item.body, base, own, next, out)?;
                    // Only what comes first in an item is on its level.
                    let nested = item.body.iter().position(|b| matches!(b, Block::List(_)));
                    if let Some(n) = nested {
                        let inner = count(&item.body[n..]);
                        let end = out.len();
                        for line in &mut out[from.max(end.saturating_sub(inner))..] {
                            line.indent += 1.5;
                        }
                    }
                }
            }
            Block::Align(_, inner) | Block::Boxed(inner) => {
                collect(inner, base, numbered, next, out)?
            }
            Block::Equation(eq) => {
                let tex: Vec<_> = eq.rows.iter().map(|r| r.tex.replace('&', "")).collect();
                out.push(Line {
                    indent: base + 1.0,
                    numbered,
                    body: vec![Inline::Math(format!(
                        "\\displaystyle {}",
                        tex.join(" \\quad ")
                    ))],
                });
            }
            Block::Code { text, .. } => {
                for line in text.lines() {
                    let body = line.trim_start();
                    let indent = (line.len() - body.len()) as f64 * 0.5;
                    out.push(Line {
                        indent: base + indent,
                        numbered,
                        body: vec![Inline::Code(body.to_string())],
                    });
                }
            }
            Block::Rule => {}
            _ => return None,
        }
    }
    Some(())
}

/// How many lines a list makes.
fn count(blocks: &[Block]) -> usize {
    let mut lines = Vec::new();
    match collect(blocks, 0.0, false, &mut 1, &mut lines) {
        Some(()) => lines.len(),
        None => 0,
    }
}

fn line(part: &[Inline], base: f64, mut numbered: bool, next: &mut u64) -> Line {
    let mut body = part.to_vec();
    let mut indent = base + take_indent(&mut body);
    plain_number(&mut body, *next);
    if let Some(Inline::Text(text)) = body.first_mut() {
        if let Some(rest) = text.strip_prefix(NUMBERED) {
            *text = rest.to_string();
            numbered = true;
            *next += 1;
        } else if let Some(rest) = after_number(text, *next) {
            *text = rest;
            numbered = true;
            *next += 1;
        }
        indent += take_indent(&mut body);
    }
    // Marks further in are plain space.
    clean(&mut body);
    Line {
        indent,
        numbered,
        body: super::inline::tidy(body),
    }
}

/// What `03`, `L3:` or a gray `3` counts, if that is all there is.
pub fn line_number(body: &[Inline]) -> Option<u64> {
    let text = match body {
        [Inline::Math(tex)] => tex.clone(),
        _ => super::front::text::plain(body),
    };
    let text = text.replace([INDENT, NUMBERED], "");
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
        body[0] = Inline::Text(NUMBERED.to_string());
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
                            NUMBERED => {}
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
