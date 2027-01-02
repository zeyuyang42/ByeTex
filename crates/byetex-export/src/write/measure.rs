//! Rough text widths, to choose between a plain table, a wrapped one and a
//! wide one. Good to about a tenth; nothing depends on more.

use crate::ir::{Block, Inline};

/// Widths of the letters from space to `~` in hundredths of an em, from
/// Computer Modern; Times is a little narrower.
#[rustfmt::skip]
const WIDTHS: [u8; 95] = [
    33, 28, 50, 83, 50, 83, 78, 28, 39, 39, 50, 78, 28, 33, 28, 50, 50, 50, 50, 50, 50, 50, 50,
    50, 50, 50, 28, 28, 78, 78, 78, 47, 78, 75, 71, 72, 76, 68, 65, 78, 75, 36, 51, 78, 62, 92,
    75, 78, 68, 78, 74, 56, 72, 75, 75, 103, 75, 75, 61, 28, 50, 28, 61, 78, 28, 50, 56, 44, 56,
    44, 31, 50, 56, 28, 31, 53, 28, 83, 56, 50, 56, 53, 39, 39, 39, 56, 53, 72, 53, 53, 44, 50,
    28, 50, 61,
];

/// Width of a character in ems of a serif font.
pub fn em(c: char) -> f64 {
    match c {
        ' '..='~' => {
            let at = (c as usize).saturating_sub(32);
            WIDTHS.get(at).map_or(0.5, |w| f64::from(*w) / 100.0)
        }
        '\u{300}'..='\u{36f}' => 0.0,
        '\u{1100}'..='\u{11ff}' | '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7ff}' => 1.0,
        '\u{f900}'..='\u{ffef}' | '—' => 1.0,
        '±' | '×' | '−' | '≤' | '≥' | '≈' | '→' => 0.78,
        c if c.is_uppercase() => 0.74,
        _ => 0.53,
    }
}

/// How much wider bold letters are.
pub const BOLD: f64 = 1.15;

/// Width of a text on one line in ems.
pub fn text(text: &str) -> f64 {
    text.chars().map(em).sum()
}

/// Width of LaTeX maths: commands count as one letter, braces as nothing.
pub fn math(tex: &str) -> f64 {
    let mut width = 0.0;
    let mut small = 0;
    let mut chars = tex.chars().peekable();
    // Whether a term ended.
    let mut ends = false;
    while let Some(c) = chars.next() {
        let scale = if small > 0 { 0.7 } else { 1.0 };
        match c {
            '\\' => {
                let mut name = String::new();
                while chars.peek().is_some_and(char::is_ascii_alphabetic) {
                    name.extend(chars.next());
                }
                // `\textcolor[HTML]{FFFFFF}{…}`: the colour takes no room.
                if matches!(name.as_str(), "color" | "textcolor") {
                    chars.by_ref().find(|c| *c == '}');
                    continue;
                }
                width += scale
                    * match name.as_str() {
                        "" => {
                            chars.next();
                            0.2
                        }
                        "quad" => 1.0,
                        "qquad" => 2.0,
                        "text" | "textup" | "allowbreak" | "mathrm" | "mathbf" | "mathcal"
                        | "mathbb" | "operatorname" | "left" | "right" | "bm" | "boldsymbol"
                        | "mathit" | "mathsf" | "frac" | "displaystyle" | "hat" | "bar"
                        | "tilde" | "overline" => 0.0,
                        "times" | "pm" | "leq" | "geq" | "approx" | "le" | "ge" | "to"
                        | "rightarrow" | "in" | "cdot" => 1.2,
                        "mid" => 0.85,
                        "vdash" | "rightsquigarrow" => 1.3,
                        "log" | "exp" | "max" | "min" | "sin" | "cos" | "lim" => 1.4,
                        _ => 0.6,
                    };
            }
            '{' => small += i32::from(small > 0),
            '}' => small = (small - 1).max(0),
            '^' | '_' => small = 1,
            '=' | '<' | '>' | '+' => width += 1.2 * scale,
            // With space around it between two terms.
            '-' if ends && small == 0 => width += 1.2,
            '-' => width += 0.78 * scale,
            ' ' | '&' => {}
            c => {
                width += em(c) * scale;
                if small == 1 {
                    small = 0;
                }
            }
        }
        if small == 1 && !matches!(c, '^' | '_') {
            small = 0;
        }
        if c != ' ' {
            ends = c.is_alphanumeric() || matches!(c, '\\' | '}' | ')' | ']');
        }
    }
    width
}

pub fn inlines(body: &[Inline]) -> f64 {
    let mut widest: f64 = 0.0;
    let mut line = 0.0;
    for inline in body {
        match inline {
            Inline::Break => {
                widest = widest.max(line);
                line = 0.0;
            }
            other => line += inline_width(other),
        }
    }
    widest.max(line)
}

fn inline_width(inline: &Inline) -> f64 {
    match inline {
        Inline::Text(t) => text(t),
        Inline::Strong(b) => inlines(b) * BOLD,
        Inline::Sub(b) | Inline::Super(b) => inlines(b) * 0.7,
        Inline::SmallCaps(b) => inlines(b) * 1.2,
        Inline::Emph(b)
        | Inline::Underline(b)
        | Inline::Overline(b)
        | Inline::Strike(b)
        | Inline::Colored(_, b)
        | Inline::Highlight(_, b)
        | Inline::Quoted(b)
        | Inline::Link { body: b, .. }
        | Inline::Jump { body: b, .. } => inlines(b),
        Inline::Code(t) => t.chars().count() as f64 * 0.525,
        Inline::Math(tex) => math(tex),
        Inline::Ref(r) => inlines(&r.supplement) + 1.2,
        Inline::Cite(c) => 1.6 * c.items.len() as f64,
        Inline::NoBreakSpace => 0.3,
        Inline::Turned(..) => 1.1,
        Inline::Footnote { .. } | Inline::FootnoteRef(_) => 0.4,
        // A picture knows its size better than we do.
        Inline::Stack(lines) => lines.iter().map(|l| inlines(l)).fold(0.0, f64::max),
        Inline::Held(_) => 0.0,
        Inline::Blank { width, .. } => width.unwrap_or(100.0) / 10.0,
        Inline::Graphic(g) => match g.width {
            Some(crate::ir::Size::Points(p)) => p / 10.0,
            _ => 8.0,
        },
        Inline::Break | Inline::Anchor(_) => 0.0,
    }
}

/// Lines that a cell takes in a column of this width in ems.
pub fn lines(body: &[Block], width: f64) -> f64 {
    let wrapped = |w: f64| (w / width.max(1.0)).ceil().max(1.0);
    let one = |block: &Block| match block {
        Block::Par(p) => p
            .split(|i| matches!(i, Inline::Break))
            .map(|line| wrapped(inlines(line)))
            .sum(),
        Block::Align(_, inner) | Block::Boxed(inner) => lines(inner, width),
        Block::List(list) => list.items.iter().map(|i| lines(&i.body, width - 2.0)).sum(),
        other => wrapped(cell(std::slice::from_ref(other)).0),
    };
    body.iter().map(one).sum::<f64>().max(1.0)
}

/// Width of a cell set on one line, and whether it has to be a paragraph.
pub fn cell(body: &[Block]) -> (f64, bool) {
    match body {
        [] => (0.0, false),
        [Block::Par(p)] => (inlines(p), false),
        [Block::Graphic(g)] => match g.width {
            Some(crate::ir::Size::Points(p)) => (p / 10.0, false),
            _ => (8.0, false),
        },
        [Block::Align(_, inner)] => cell(inner),
        [Block::Equation(eq)] => (eq.rows.iter().map(|r| math(&r.tex)).sum(), false),
        [Block::Code { text, .. }] => (
            text.lines()
                .map(|l| l.chars().count() as f64 * 0.525)
                .fold(0.0, f64::max),
            false,
        ),
        [one] => (inside(one), true),
        many => (
            many.iter()
                .map(|b| cell(std::slice::from_ref(b)).0)
                .fold(0.0, f64::max),
            true,
        ),
    }
}

/// How wide a block made of other blocks would like to be.
fn inside(block: &Block) -> f64 {
    let widest = |bodies: &mut dyn Iterator<Item = &[Block]>| {
        bodies.map(|body| cell(body).0).fold(0.0, f64::max)
    };
    match block {
        Block::List(list) => widest(&mut list.items.iter().map(|i| i.body.as_slice())) + 2.0,
        Block::Terms(terms) | Block::Pairs(terms) => terms
            .iter()
            .map(|(term, body)| inlines(term) + 1.0 + cell(body).0)
            .fold(0.0, f64::max),
        Block::Quote { body, .. } | Block::Boxed(body) => cell(body).0,
        Block::Figure(figure) => cell(&figure.body).0,
        Block::Theorem(theorem) => cell(&theorem.body).0,
        Block::Table(table) => {
            let mut columns = vec![0.0_f64; table.columns.len()];
            for part in table.rows.iter().flat_map(|r| &r.cells) {
                if let Some(width) = columns.get_mut(part.x) {
                    *width = width.max(cell(&part.body).0 + 1.2);
                }
            }
            columns.iter().sum()
        }
        Block::Heading { body, .. } => inlines(body),
        _ => 8.0,
    }
}
