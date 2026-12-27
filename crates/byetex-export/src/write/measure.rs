//! Rough text widths, to choose between a plain table, a wrapped one and a
//! wide one. Good to about a tenth; nothing depends on more.

use crate::ir::{Block, Inline};

/// Width of a character in ems of a serif font.
pub fn em(c: char) -> f64 {
    match c {
        'i' | 'j' | 'l' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | 'I' => 0.28,
        'f' | 't' | 'r' | '(' | ')' | '[' | ']' | '-' | '/' | ' ' => 0.36,
        'm' | 'w' | 'M' | 'W' | '%' | '@' | '—' => 0.85,
        '\u{300}'..='\u{36f}' => 0.0,
        '\u{1100}'..='\u{11ff}' | '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7ff}' => 1.0,
        '\u{f900}'..='\u{ffef}' => 1.0,
        c if c.is_uppercase() => 0.72,
        _ => 0.5,
    }
}

pub fn text(text: &str) -> f64 {
    text.chars().map(em).sum()
}

/// Width of LaTeX maths: commands count as one letter, braces as nothing.
pub fn math(tex: &str) -> f64 {
    let mut width = 0.0;
    let mut small = 0;
    let mut chars = tex.chars().peekable();
    while let Some(c) = chars.next() {
        let scale = if small > 0 { 0.7 } else { 1.0 };
        match c {
            '\\' => {
                let mut name = String::new();
                while chars.peek().is_some_and(char::is_ascii_alphabetic) {
                    name.extend(chars.next());
                }
                width += scale
                    * match name.as_str() {
                        "" => {
                            chars.next();
                            0.2
                        }
                        "quad" => 1.0,
                        "qquad" => 2.0,
                        "text" | "mathrm" | "mathbf" | "mathcal" | "mathbb" | "operatorname"
                        | "left" | "right" | "bm" | "boldsymbol" | "mathit" | "mathsf" | "frac"
                        | "displaystyle" | "hat" | "bar" | "tilde" | "overline" => 0.0,
                        "times" | "pm" | "leq" | "geq" | "approx" | "le" | "ge" | "to"
                        | "rightarrow" | "in" | "cdot" => 1.2,
                        "log" | "exp" | "max" | "min" | "sin" | "cos" | "lim" => 1.4,
                        _ => 0.6,
                    };
            }
            '{' => small += i32::from(small > 0),
            '}' => small = (small - 1).max(0),
            '^' | '_' => small = 1,
            '=' | '<' | '>' | '+' => width += 1.2 * scale,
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
        Inline::Strong(b) => inlines(b) * 1.1,
        Inline::Sub(b) | Inline::Super(b) => inlines(b) * 0.7,
        Inline::Emph(b)
        | Inline::SmallCaps(b)
        | Inline::Underline(b)
        | Inline::Strike(b)
        | Inline::Colored(_, b)
        | Inline::Highlight(b)
        | Inline::Quoted(b)
        | Inline::Link { body: b, .. }
        | Inline::Jump { body: b, .. } => inlines(b),
        Inline::Code(t) => t.chars().count() as f64 * 0.525,
        Inline::Math(tex) => math(tex),
        Inline::Ref(r) => inlines(&r.supplement) + 1.2,
        Inline::Cite(c) => 1.6 * c.items.len() as f64,
        Inline::NoBreakSpace => 0.3,
        Inline::Footnote { .. } | Inline::FootnoteRef(_) => 0.4,
        // A picture knows its size better than we do.
        Inline::Held(_) => 0.0,
        Inline::Graphic(g) => match g.width {
            Some(crate::ir::Size::Points(p)) => p / 10.0,
            _ => 8.0,
        },
        Inline::Break | Inline::Anchor(_) => 0.0,
    }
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
        many => (
            many.iter()
                .map(|b| match b {
                    Block::List(l) => {
                        l.items.iter().map(|i| cell(&i.body).0).fold(0.0, f64::max) + 2.0
                    }
                    other => cell(std::slice::from_ref(other)).0,
                })
                .fold(0.0, f64::max),
            true,
        ),
    }
}
