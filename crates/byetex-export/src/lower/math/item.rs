//! The pieces of a formula, and how they are put next to each other.

use typst::math::{Limits, MathSize};
use unicode_math_class::MathClass;

use super::{symbols::Alphabet, units};
use crate::ir::{Break, BreakKind, Color};

/// Room a piece takes around the baseline, in em of the text size. Rough: good
/// enough to pick delimiter sizes and to see that a line is too long.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Extent {
    pub width: f32,
    pub up: f32,
    pub down: f32,
}

/// Height of the maths axis.
pub const AXIS: f32 = 0.25;

impl Extent {
    pub fn new(width: f32, up: f32, down: f32) -> Self {
        Self { width, up, down }
    }

    pub fn beside(&mut self, other: Extent) {
        self.width += other.width;
        self.up = self.up.max(other.up);
        self.down = self.down.max(other.down);
    }

    /// Reach on the taller side of the axis.
    pub fn reach(&self, unit: f32) -> f32 {
        (self.up - AXIS * unit).max(self.down + AXIS * unit)
    }
}

pub fn scale(size: MathSize) -> f32 {
    match size {
        MathSize::Display | MathSize::Text => 1.0,
        MathSize::Script => 0.7,
        MathSize::ScriptScript => 0.5,
    }
}

/// How `\text` content is styled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextLook {
    pub bold: bool,
    pub italic: bool,
    pub sans: bool,
    pub mono: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    Tex(String),
    /// Letters that share one alphabet command.
    Letters {
        alphabet: Alphabet,
        bold: bool,
        tex: String,
    },
    /// Words. `plain` is what the author wrote, `tex` its LaTeX.
    Text {
        look: TextLook,
        plain: String,
        tex: String,
        before: bool,
        after: bool,
        /// Stands alone on the line: a word, not a name.
        prose: bool,
    },
    /// `\operatorname`; starred only where limits are at stake.
    Operator {
        tex: String,
        star: bool,
    },
}

/// What TeX does with `_` and `^` after a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Native {
    /// Beside it.
    Beside,
    /// Large operator: above and below in display style if `true`.
    Operator(bool),
    /// Always above and below, like `\underbrace`.
    Stacked,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub body: Body,
    pub class: MathClass,
    pub rclass: MathClass,
    pub limits: Limits,
    pub native: Native,
    /// Typst keeps source spaces next to it.
    pub spaced: bool,
    pub size: MathSize,
    pub color: Option<Color>,
    /// Forms that carry their own size, so no `\displaystyle` is needed.
    pub sized: Option<(String, String)>,
    pub extent: Extent,
    /// Already has a superscript, subscript.
    pub scripts: (bool, bool),
    /// A bare prime symbol.
    pub primes: usize,
    /// The character, for a bare symbol.
    pub symbol: Option<char>,
    /// Inside `mid(…)`.
    pub middle: bool,
    /// Inside `stretch(…)`.
    pub stretched: bool,
    /// How long the author wants an arrow, in em.
    pub length: f32,
    /// Scripts that belong to nothing, as in `""^b`.
    pub bare: bool,
    /// Where a formula may break inside its brackets.
    pub breaks: Vec<Break>,
}

impl Item {
    pub fn new(body: Body, class: MathClass, size: MathSize, color: Option<Color>) -> Self {
        Self {
            body,
            class,
            rclass: class,
            limits: Limits::Never,
            native: Native::Beside,
            spaced: false,
            size,
            color,
            sized: None,
            extent: Extent::new(0.5, 0.7, 0.2),
            scripts: (false, false),
            primes: 0,
            symbol: None,
            middle: false,
            stretched: false,
            length: 0.0,
            bare: false,
            breaks: Vec::new(),
        }
    }

    pub fn tex(&self) -> String {
        match &self.body {
            Body::Tex(tex) => tex.clone(),
            Body::Letters {
                alphabet,
                bold,
                tex,
            } => {
                let inner = match alphabet {
                    Alphabet::Default => tex.clone(),
                    other => format!("{}{{{tex}}}", other.command()),
                };
                // Script fonts have no bold letters.
                let single = matches!(alphabet, Alphabet::Scr | Alphabet::CalSmall);
                if *bold && single {
                    format!("\\pmb{{{inner}}}")
                } else if *bold {
                    format!("\\boldsymbol{{{inner}}}")
                } else {
                    inner
                }
            }
            Body::Text {
                look,
                plain,
                tex,
                before,
                after,
                prose,
            } => words(*look, plain, tex, (*before, *after), *prose),
            Body::Operator { tex, star } => {
                format!("\\operatorname{}{{{tex}}}", if *star { "*" } else { "" })
            }
        }
    }
}

/// Words in their style.
pub fn worded(look: TextLook, tex: &str) -> String {
    let command = match look {
        TextLook { mono: true, .. } => "\\texttt",
        TextLook { sans: true, .. } => "\\textsf",
        TextLook { italic: true, .. } => "\\textit",
        TextLook { bold: true, .. } => return format!("\\textbf{{{tex}}}"),
        _ => "\\text",
    };
    match look.bold && !look.mono {
        true => format!("\\textbf{{{command}{{{tex}}}}}"),
        false => format!("{command}{{{tex}}}"),
    }
}

/// Words with a look of their own among others; spaces stay outside.
fn styled(look: TextLook, tex: &str) -> String {
    let bare = tex.trim();
    let start = tex.len() - tex.trim_start().len();
    if bare.is_empty() {
        return tex.to_string();
    }
    let (before, after) = (&tex[..start], &tex[start + bare.len()..]);
    format!("{before}{}{after}", worded(look, bare))
}

/// Whether this is a unit in upright letters.
fn is_unit(item: &Item) -> bool {
    match &item.body {
        Body::Text { look, plain, .. } => *look == TextLook::default() && units::is_unit(plain),
        Body::Letters {
            alphabet: Alphabet::Rm,
            bold: false,
            tex,
        } => units::is_unit(tex),
        _ => false,
    }
}

fn words(
    look: TextLook,
    plain: &str,
    tex: &str,
    (before, after): (bool, bool),
    prose: bool,
) -> String {
    let word = !(before || after || prose)
        && !plain.is_empty()
        && !plain.ends_with([',', '.'])
        && plain.starts_with(|c: char| c.is_ascii_alphanumeric())
        && plain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ",.".contains(c));
    if look == TextLook::default() && units::is_unit(plain) {
        return format!("\\mathrm{{{}}}", plain.replace(' ', "\\,"));
    }
    let command = match look {
        TextLook { mono: true, .. } => "\\mathtt",
        TextLook { sans: true, .. } => "\\mathsf",
        TextLook { bold: true, .. } => "\\mathbf",
        TextLook { italic: true, .. } => "\\mathit",
        _ => "\\mathrm",
    };
    let space = |on: bool| if on { " " } else { "" };
    if tex.trim().is_empty() {
        return "\\ ".to_string();
    }
    // In a statement in italics `\textsf` slants, `\mathsf` does not.
    let letters = !plain.is_empty() && plain.chars().all(|c| c.is_ascii_alphabetic());
    if letters && look.sans && !look.mono {
        let space = |on: bool| if on { "\\ " } else { "" };
        let name = match look.bold {
            true => format!("\\boldsymbol{{\\mathsf{{{tex}}}}}"),
            false => format!("\\mathsf{{{tex}}}"),
        };
        return format!("{}{name}{}", space(before), space(after));
    }
    if word && look.bold && look.italic && !look.mono {
        return format!("\\boldsymbol{{\\mathit{{{tex}}}}}");
    }
    match word {
        true => format!("{command}{{{tex}}}"),
        false => worded(look, &format!("{}{tex}{}", space(before), space(after))),
    }
}

/// A formula before spacing.
#[derive(Debug, Clone)]
pub enum Raw {
    Item(Box<Item>),
    /// A space in the source.
    Space,
    Skip {
        em: f32,
        weak: bool,
    },
    Break,
    Align,
    Mark(super::walk::Mark),
    /// A label on this row, as row-numbering packages write them.
    Label(String),
    /// Something invisible, e.g. `metadata`.
    Marker,
}

impl Raw {
    pub fn item(&self) -> Option<&Item> {
        match self {
            Raw::Item(item) => Some(item),
            _ => None,
        }
    }
}

/// A finished piece of maths.
#[derive(Debug, Clone, Default)]
pub struct Group {
    pub tex: String,
    pub extent: Extent,
    /// Number of visible pieces.
    pub len: usize,
    /// Starts with a sign that wants something on its left.
    pub dangling: bool,
    /// Ends in a relation or operator, which wants something on its right.
    pub open: bool,
    /// The piece, when there is just one.
    pub only: Option<Box<Item>>,
    pub breaks: Vec<Break>,
    /// Places in running text where a line could end but TeX sees none.
    pub soft: Vec<(usize, u32)>,
    /// The next piece may start a new line.
    pub pause: bool,
    pub last_class: Option<MathClass>,
    /// Ends in something like `\mathrm{s}^{-1}`.
    pub unit: bool,
    /// Ends in something tall, such as a fraction or grown brackets.
    pub after_tall: bool,
    /// Among the letters behind a quantifier.
    pub bound: bool,
}

impl Group {
    /// The formula with `\allowbreak` where a line of running text could not
    /// hold it otherwise.
    pub fn breakable(&self) -> String {
        /// A piece this wide, in thousandths of an em, still fits most lines.
        const PIECE: u32 = 8_000;
        let mut points: Vec<(u32, usize, bool)> = Vec::new();
        points.extend(self.soft.iter().map(|&(at, width)| (width, at, true)));
        points.extend(self.breaks.iter().filter_map(|b| match b.kind {
            BreakKind::Relation | BreakKind::Binary | BreakKind::Inner | BreakKind::Deep => {
                Some((b.width, b.at, false))
            }
            _ => None,
        }));
        points.push((milli(self.extent.width), self.tex.len(), false));
        points.sort_unstable();
        let mut chosen = Vec::new();
        let mut start = 0;
        let mut last = None;
        for (width, at, soft) in points {
            if width.saturating_sub(start) > PIECE {
                if let Some((width, at)) = last.take() {
                    chosen.push(at);
                    start = width;
                }
            }
            if !soft {
                (start, last) = (width, None);
            } else if width > start + 1_000 {
                last = Some((width, at));
            }
        }
        let mut tex = self.tex.clone();
        for at in chosen.into_iter().rev() {
            if !tex.is_char_boundary(at) {
                continue;
            }
            let (before, after) = tex.split_at(at);
            let gap = if after.starts_with(|c: char| c.is_ascii_alphabetic()) {
                " "
            } else {
                ""
            };
            let apart = if before.ends_with("\\,") { "" } else { " " };
            tex = format!("{before}{apart}\\allowbreak{gap}{after}");
        }
        tex
    }

    /// As the argument of `_` or `^`.
    pub fn script(&self) -> String {
        // `90^\circ`: the degree sign is raised already.
        if self.tex == "{}^\\circ" {
            return "\\circ".to_string();
        }
        let mut chars = self.tex.chars();
        let single = matches!((chars.next(), chars.next()), (Some(c), None)
            if c.is_ascii_alphanumeric() || c == '*' || c == '+' || c == '-');
        if single || SAFE.contains(&self.tex.as_str()) {
            self.tex.clone()
        } else {
            format!("{{{}}}", self.tex)
        }
    }
}

/// Commands that are a single token for TeX, so `x_\alpha` works.
const SAFE: &[&str] = &[
    "\\alpha",
    "\\beta",
    "\\gamma",
    "\\delta",
    "\\epsilon",
    "\\varepsilon",
    "\\zeta",
    "\\eta",
    "\\theta",
    "\\vartheta",
    "\\iota",
    "\\kappa",
    "\\lambda",
    "\\mu",
    "\\nu",
    "\\xi",
    "\\pi",
    "\\rho",
    "\\sigma",
    "\\tau",
    "\\upsilon",
    "\\phi",
    "\\varphi",
    "\\chi",
    "\\psi",
    "\\omega",
    "\\Gamma",
    "\\Delta",
    "\\Theta",
    "\\Lambda",
    "\\Xi",
    "\\Pi",
    "\\Sigma",
    "\\Phi",
    "\\Psi",
    "\\Omega",
    "\\infty",
    "\\star",
    "\\dagger",
    "\\ddagger",
    "\\circ",
    "\\perp",
    "\\top",
    "\\bot",
    "\\ell",
    "\\partial",
    "\\nabla",
    "\\prime",
];

/// What surrounds a group.
#[derive(Debug, Clone, Copy)]
pub struct Env {
    pub size: MathSize,
    pub color: Option<Color>,
}

/// A bar with room on both sides separates: `{x | x > 0}`, `KL(p || q)`,
/// `e ::= x | e e`.
pub fn separators(raw: &mut [Raw]) {
    // Brackets that no `lr` pairs leave the author's `mid` to stand alone.
    let gaps = super::walk::middle_gaps(raw);
    for (piece, gaps) in raw.iter_mut().zip(gaps) {
        let Raw::Item(item) = piece else { continue };
        let tex = match item.symbol {
            _ if gaps != (true, true) => continue,
            Some('|') if item.middle => "\\mid",
            Some('‖') if item.middle => "\\parallel",
            _ => continue,
        };
        item.body = Body::Tex(tex.into());
        item.symbol = None;
    }
    separator(raw, '|', "\\mid");
    separator(raw, '‖', "\\parallel");
}

fn separator(raw: &mut [Raw], sign: char, tex: &str) {
    let mut depth = 0i32;
    let mut bars = Vec::new();
    // `⟨ g | g² = 1 ⟩` is a presentation, `⟨ ψ | φ ⟩` a product: chevrons that
    // no `lr` pairs do not count around a relation.
    let chevrons = |i: &Item| matches!(i.symbol, Some('⟨' | '⟩'));
    let relation = |r: &Raw| {
        r.item()
            .is_some_and(|i| i.class == MathClass::Relation && i.symbol != Some('⊥'))
    };
    let open = sign == '|' && raw.iter().any(relation);
    for (i, piece) in raw.iter().enumerate() {
        let Some(item) = piece.item() else { continue };
        match item.class {
            _ if open && chevrons(item) => {}
            MathClass::Opening if item.rclass == MathClass::Opening => depth += 1,
            MathClass::Closing => depth -= 1,
            _ if depth == 0 && item.symbol == Some(sign) && item.scripts == (false, false) => {
                bars.push(i);
            }
            _ => {}
        }
    }
    let room = |i: Option<usize>| {
        i.and_then(|i| raw.get(i))
            .is_some_and(|r| matches!(r, Raw::Space))
    };
    if !bars
        .iter()
        .all(|&i| room(i.checked_sub(1)) && room(Some(i + 1)))
    {
        return;
    }
    // `| x | = | y |` has bars around something.
    let operand = |class: Option<MathClass>| {
        class.is_some_and(|c| {
            !matches!(
                c,
                MathClass::Relation | MathClass::Binary | MathClass::Punctuation | MathClass::Fence
            )
        })
    };
    let several = bars.len() > 1;
    let between = |i: &usize| {
        let before = raw[..*i].iter().rev().find_map(|r| r.item());
        let after = raw[i + 1..].iter().find_map(|r| r.item());
        // Beside a bar `⊥` is a formula, not a relation.
        let falsum = |i: Option<&Item>| i.is_some_and(|i| i.symbol == Some('⊥'));
        (falsum(before) || operand(before.map(|b| b.rclass).filter(|c| *c != MathClass::Unary)))
            && (falsum(after) || operand(after.map(|a| a.class)))
    };
    if several && !bars.iter().all(between) {
        return;
    }
    for bar in bars {
        if let Raw::Item(item) = &mut raw[bar] {
            item.body = Body::Tex(tex.into());
            item.class = MathClass::Relation;
            item.rclass = MathClass::Relation;
            item.symbol = None;
        }
    }
}

/// Joins pieces: spaces words apart, merges letters, switches size and colour
/// where a piece departs from its surroundings.
pub fn finish(mut raw: Vec<Raw>, env: Env) -> Group {
    if env.size >= MathSize::Text {
        separators(&mut raw);
    }
    let mut tokens = tokens(raw);
    colons(&mut tokens);
    if env.size >= MathSize::Text {
        ordinary(&mut tokens);
    }
    let compact = env.size <= MathSize::Script;

    let mut out = Group::default();
    let visible: Vec<&Item> = tokens.iter().filter_map(|t| t.raw.item()).collect();
    out.len = visible.len();
    out.dangling = visible.first().is_some_and(|i| {
        i.class == MathClass::Relation
            || i.class == MathClass::Binary
            || matches!(i.symbol, Some('+' | '−' | '-'))
    });
    if let [one] = visible.as_slice() {
        if tokens.len() == 1 {
            out.only = Some(Box::new((*one).clone()));
        }
    }

    out.open = visible
        .last()
        .is_some_and(|i| matches!(i.rclass, MathClass::Relation | MathClass::Binary));

    // The bracket of `⟨j|` has no partner, so nothing after it is inside.
    let mut open = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        let Some(item) = token.raw.item() else {
            continue;
        };
        if item.class == MathClass::Closing {
            open.pop();
        } else if item.rclass == MathClass::Opening {
            open.push(i);
        }
    }

    let mut depth = 0usize;
    let mut i = 0;
    // What TeX takes the last piece for, in display and text style.
    let mut before: Option<(MathClass, MathClass)> = None;
    while i < tokens.len() {
        // A stretch of pieces with the same size and colour.
        let key = match &tokens[i].raw {
            Raw::Item(item) => (item.size, item.color),
            _ => (env.size, env.color),
        };
        let mut j = i + 1;
        while j < tokens.len() {
            match &tokens[j].raw {
                Raw::Item(item) if (item.size, item.color) != key => break,
                _ => j += 1,
            }
        }
        // Trailing spacing belongs outside.
        while j > i + 1
            && matches!(tokens[j - 1].raw, Raw::Skip { .. })
            && key != (env.size, env.color)
        {
            j -= 1;
        }
        let whole = i == 0 && j == tokens.len();
        let mut part = Group::default();
        for (at, token) in tokens.iter().enumerate().take(j).skip(i) {
            let before = depth;
            write(&mut part, token, compact, &mut depth);
            if open.contains(&at) {
                depth = before;
            }
        }
        let mut tex = part.tex;
        // Braces make an ordinary symbol of what they hold, whose spaces to
        // both sides are gone.
        let mut boxed = key.0 != env.size && !(whole && key.1 == env.color) || key.1 != env.color;
        if key.0 != env.size {
            let sized = match &tokens[i].raw {
                Raw::Item(item) if j == i + 1 => match (&item.sized, key.0) {
                    (Some((display, _)), MathSize::Display) => Some(display.clone()),
                    (Some((_, text)), MathSize::Text) => Some(text.clone()),
                    _ => None,
                },
                _ => None,
            };
            tex = match sized {
                Some(tex) => tex,
                None => {
                    let command = match key.0 {
                        MathSize::Display => "\\displaystyle",
                        MathSize::Text => "\\textstyle",
                        MathSize::Script => "\\scriptstyle",
                        MathSize::ScriptScript => "\\scriptscriptstyle",
                    };
                    if whole && key.1 == env.color {
                        format!("{command} {tex}")
                    } else {
                        format!("{{{command} {tex}}}")
                    }
                }
            };
            part.breaks.clear();
            part.soft.clear();
        }
        if key.1 != env.color {
            tex = coloured(&tex, key.1);
            // `\textcolor` makes an ordinary symbol of whatever it holds.
            if let (Raw::Item(item), true) = (&tokens[i].raw, j == i + 1) {
                let command = match item.class {
                    MathClass::Relation => "\\mathrel",
                    MathClass::Binary => "\\mathbin",
                    _ => "",
                };
                if !command.is_empty() {
                    tex = format!("{command}{{{tex}}}");
                    boxed = false;
                }
            }
            part.breaks.clear();
            part.soft.clear();
        }
        let taken = |class| if boxed { MathClass::Normal } else { class };
        let first = tokens[i].raw.item().map(|i| (i.class, taken(i.class)));
        let small = key.0 <= MathSize::Script;
        if let (Some((left, l)), Some((right, r)), false) = (before, first, small) {
            let lost = gap(left, right) - gap(l, r);
            let room = match lost {
                0.26.. => "\\;",
                0.2.. => "\\:",
                0.1.. => "\\,",
                _ => "",
            };
            if !room.is_empty() {
                glue(&mut out.tex, room, true);
                out.extent.width += lost;
            }
        }
        before = tokens[j - 1]
            .raw
            .item()
            .map(|i| (i.rclass, taken(i.rclass)));
        let space = tokens[i].space || matches!(tokens[i].raw, Raw::Skip { .. });
        glue(&mut out.tex, &tex, space);
        let at = out.tex.len() - tex.len();
        let start = milli(out.extent.width);
        out.soft
            .extend(part.soft.iter().map(|(a, w)| (a + at, w + start)));
        for b in part.breaks {
            out.breaks.push(Break {
                at: b.at + at,
                width: b.width + milli(out.extent.width),
                kind: b.kind,
            });
        }
        out.extent.beside(part.extent);
        i = j;
    }
    out
}

pub fn coloured(tex: &str, color: Option<Color>) -> String {
    let c = color.unwrap_or(Color { r: 0, g: 0, b: 0 });
    format!(
        "\\textcolor[HTML]{{{:02X}{:02X}{:02X}}}{{{tex}}}",
        c.r, c.g, c.b
    )
}

fn milli(em: f32) -> u32 {
    (em.max(0.0) * 1000.0) as u32
}

/// A piece with its final surroundings.
struct Token {
    raw: Raw,
    /// Print a space before it.
    space: bool,
    /// Width of the gap TeX puts before it.
    gap: f32,
    /// A `+` or `-` that stands between two things, or a relation.
    infix: Option<BreakKind>,
}

/// For each piece whether nothing follows that it could join to what is before.
/// A sign between two things is an ordinary symbol for TeX then.
fn lone(raw: &[Raw]) -> Vec<bool> {
    let mut lone = vec![true; raw.len()];
    let mut end = true;
    for (i, piece) in raw.iter().enumerate().rev() {
        lone[i] = end;
        match piece {
            Raw::Space | Raw::Skip { .. } => {}
            Raw::Item(item) => {
                end = matches!(
                    item.class,
                    MathClass::Relation
                        | MathClass::Binary
                        | MathClass::Closing
                        | MathClass::Punctuation
                );
            }
            _ => end = true,
        }
    }
    lone
}

/// Works out the spacing the way Typst does.
fn tokens(raw: Vec<Raw>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(raw.len());
    let mut last: Option<usize> = None;
    let mut space = false;
    // After a space of zero.
    let mut tight = false;
    let lone = lone(&raw);
    let mut raw = raw.into_iter().enumerate().peekable();
    while let Some((at, piece)) = raw.next() {
        match piece {
            Raw::Space => space = last.is_some() && !tight,
            Raw::Skip { em: 0.0, .. } => {
                space = false;
                tight = true;
            }
            Raw::Break | Raw::Align | Raw::Label(_) | Raw::Marker | Raw::Mark(_) => {}
            Raw::Skip { em, weak } => {
                if weak {
                    // TeX leaves the same thin gap here by itself.
                    let bare = match last.map(|i| &out[i].raw) {
                        None => true,
                        Some(Raw::Item(prev)) => {
                            matches!(
                                prev.rclass,
                                MathClass::Opening
                                    | MathClass::Relation
                                    | MathClass::Binary
                                    | MathClass::Punctuation
                                    | MathClass::Large
                            ) && em < 0.3
                        }
                        _ => false,
                    };
                    if bare {
                        space = false;
                        continue;
                    }
                    if let Some(Token {
                        raw:
                            Raw::Skip {
                                em: prev,
                                weak: true,
                            },
                        ..
                    }) = out.last_mut()
                    {
                        *prev = prev.max(em);
                        continue;
                    }
                    // `\quad \,` is just a wide space.
                    // So is the author's own `\,` before a differential.
                    let room = em.min(0.9);
                    let wide = |t: &Token| matches!(t.raw, Raw::Skip { em, .. } if em >= room);
                    if out.last().is_some_and(wide) {
                        continue;
                    }
                }
                space = false;
                // `quad quad`
                if let (Some(Raw::Skip { em: prev, .. }), true) =
                    (out.last_mut().map(|t| &mut t.raw), em > 0.9)
                {
                    if *prev > 0.9 && *prev + em < 3.1 {
                        *prev += em;
                        continue;
                    }
                }
                out.push(Token {
                    raw: Raw::Skip { em, weak },
                    space: true,
                    gap: 0.0,
                    infix: None,
                });
                last = Some(out.len() - 1);
            }
            Raw::Item(mut item) => {
                let unit = is_unit(&item);
                if let Body::Text { prose, .. } = &mut item.body {
                    let called = raw.peek().and_then(|(_, r)| r.item()).is_some_and(|next| {
                        next.class == MathClass::Opening || next.class == MathClass::Fence
                    });
                    // `CH_3 "COOH"` goes on with the same word.
                    let glued = !space
                        && last
                            .and_then(|i| out[i].raw.item())
                            .is_some_and(|p| p.scripts != (false, false) && !starts_anew(p.rclass));
                    *prose = item.size >= MathSize::Text && !called && !glued && !unit;
                    item.spaced &= !tight;
                }
                let prev = last.and_then(|i| out[i].raw.item());
                let called = raw
                    .peek()
                    .and_then(|(_, r)| r.item())
                    .is_some_and(|next| next.class == MathClass::Opening);
                if called && (space || prev.is_none_or(|p| starts_anew(p.rclass))) {
                    function(&mut item);
                }
                // `+` and `-` are infix when something precedes them.
                let before = out[..last.map_or(0, |i| i + 1)]
                    .iter()
                    .rev()
                    .find_map(|t| t.raw.item());
                let after_operand = match before {
                    Some(p) => matches!(
                        p.rclass,
                        MathClass::Normal
                            | MathClass::Alphabetic
                            | MathClass::Closing
                            | MathClass::Fence
                            | MathClass::Unary
                    ),
                    // `& quad + c`
                    None => last.is_some(),
                };
                if item.class == MathClass::Vary {
                    let class = if after_operand {
                        MathClass::Binary
                    } else {
                        MathClass::Normal
                    };
                    item.class = class;
                    item.rclass = class;
                }
                let script = item.size <= MathSize::Script;
                let gap = match prev {
                    _ if std::mem::take(&mut tight) => 0.0,
                    None => 0.0,
                    // `"and" star in.not S`: TeX leaves no gap here.
                    Some(Item {
                        body: Body::Text { .. },
                        ..
                    }) if item.class == MathClass::Binary && lone[at] => 0.0,
                    Some(p) => gap(p.rclass, item.class) * f32::from(u8::from(!script)),
                };
                let mut wide = prev.is_some_and(|p| p.spaced) || item.spaced;
                // Signs in scripts stand close.
                let close = script
                    && prev.is_some_and(|p| {
                        matches!(
                            p.rclass,
                            MathClass::Relation | MathClass::Binary | MathClass::Punctuation
                        )
                    });
                let inside = prev.is_some_and(|p| p.rclass == MathClass::Opening)
                    || matches!(item.class, MathClass::Closing | MathClass::Punctuation);
                // So does a bar between two things: `⟨"fs" | ρ⟩`.
                let sign = match item.class {
                    MathClass::Relation | MathClass::Binary => script,
                    _ => item.symbol == Some('|') && matches!(raw.peek(), Some((_, Raw::Space))),
                };
                let close = close || sign && prev.is_some_and(is_unit);
                wide = wide && space && gap == 0.0 && !close && !inside;
                if wide {
                    let mut done = false;
                    // `5 "GHz"`, `"mol" "K"`, `"kg" "m"^(-3)`
                    let made = match &item.body {
                        Body::Tex(t) => t.strip_prefix("\\mathrm{"),
                        _ => None,
                    };
                    let raised = made.is_some() && prev.is_some_and(is_unit);
                    // `#box[5 #$"GHz"$]`: the unit is a formula of its own.
                    let made = made
                        .and_then(|t| t.split_once('}'))
                        .is_some_and(|(name, _)| units::is_unit(name));
                    let thin = raised
                        || (made || is_unit(&item))
                            && prev.is_some_and(|p| {
                                is_unit(p)
                                    // `h^(-1) "Mpc"`
                                    || p.scripts != (false, false)
                                    || matches!(&p.body, Body::Tex(t)
                                    if t.ends_with(|c: char| c.is_ascii_digit()))
                            });
                    space &= !thin;
                    if thin {
                        // As a space of its own, below.
                    } else if let (Body::Text { before, tex, .. }, false) = (&mut item.body, unit) {
                        *before = !tex.starts_with(' ');
                        done = true;
                    } else if let Some(Token {
                        raw: Raw::Item(prev),
                        ..
                    }) = last.and_then(|i| out.get_mut(i))
                    {
                        // A unit has no words that could carry the space.
                        let unit = is_unit(prev);
                        if let Body::Text { after, tex, .. } = &mut prev.body {
                            if prev.scripts == (false, false) && !unit {
                                *after = !tex.ends_with(' ');
                                done = true;
                            }
                        }
                    }
                    if !done {
                        out.push(Token {
                            raw: Raw::Skip {
                                em: if thin { 0.1667 } else { 0.333 },
                                weak: false,
                            },
                            space: thin,
                            gap: 0.0,
                            infix: None,
                        });
                    }
                }
                if merge(&mut out, &item, space)
                    || prefix(&mut out, &item)
                    || join(&mut out, &item, space)
                {
                    space = false;
                    continue;
                }
                if degree(&mut out, &item) {
                    space = false;
                    continue;
                }
                if item.primes > 0 && !script {
                    // On the line TeX has only a big low one.
                    item.body = Body::Tex(format!("{{}}{}", "'".repeat(item.primes)));
                }
                let prev = last.and_then(|i| out.get(i)).and_then(|t| t.raw.item());
                let pretty = match prev {
                    None => false,
                    Some(p) => pretty(p, &item, space),
                };
                let infix = match item.class {
                    MathClass::Relation if prev.is_some() => Some(BreakKind::Relation),
                    // A sum breaks before its terms do.
                    MathClass::Binary
                        if prev.is_some()
                            && matches!(item.symbol, Some('×' | '⋅' | '·' | '∗' | '∘' | '⊗')) =>
                    {
                        Some(BreakKind::Factor)
                    }
                    MathClass::Binary if prev.is_some() => Some(BreakKind::Binary),
                    _ => None,
                };
                if after_operand && infix.is_some() && item.symbol == Some('△') {
                    // An ordinary symbol for LaTeX.
                    item.body = Body::Tex("\\mathbin{\\triangle}".into());
                }
                if let (true, None, Body::Tex(tex)) = (item.bare, prev, &mut item.body) {
                    // Nothing before it: `$^*$`.
                    *tex = tex.trim_start_matches("{}").to_string();
                }
                // `∇ ⋅ u` is one thing.
                let infix = infix.filter(|_| prev.is_none_or(|p| p.symbol != Some('∇')));
                let gap = if wide { 0.3 } else { gap };
                out.push(Token {
                    raw: Raw::Item(item),
                    space: pretty,
                    gap,
                    infix,
                });
                last = Some(out.len() - 1);
                space = false;
            }
        }
    }
    while matches!(
        out.last(),
        Some(Token {
            raw: Raw::Skip { weak: true, .. },
            ..
        })
    ) {
        out.pop();
    }
    // Only a comma inside a number has to be kept from making room.
    for at in 0..out.len() {
        let inside = out.get(at + 1).and_then(|t| t.raw.item()).is_some_and(
            |i| matches!(&i.body, Body::Tex(t) if t.starts_with(|c: char| c.is_ascii_digit())),
        );
        if let (Raw::Item(item), false) = (&mut out[at].raw, inside) {
            if matches!(&item.body, Body::Tex(t) if t == "{,}") {
                item.body = Body::Tex(",".into());
            }
        }
        if quantity(&out, at) {
            if let Raw::Item(item) = &mut out[at].raw {
                if let Body::Text { prose, .. } = &mut item.body {
                    *prose = false;
                }
            }
        }
    }
    out
}

/// `"Nu" = 3`: a word that is an operand is a quantity, not prose.
fn quantity(tokens: &[Token], at: usize) -> bool {
    use MathClass::*;
    let class = |t: &Token| t.raw.item().map(|i| i.rclass);
    let Some(Body::Text { look, plain, .. }) = tokens[at].raw.item().map(|i| &i.body) else {
        return false;
    };
    let before = at.checked_sub(1).and_then(|i| tokens.get(i)).map(class);
    let after = tokens.get(at + 1).map(class);
    if !plain.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    // `bold("Per")` is a name wherever it stands.
    if *look != TextLook::default() {
        return true;
    }
    (before.is_some() || after.is_some())
        && before.is_none_or(|c| matches!(c, Some(Relation | Binary | Unary | Opening)))
        && after.is_none_or(|c| matches!(c, Some(Relation | Binary | Closing)))
}

/// Whether something new begins after a piece of this class.
fn starts_anew(class: MathClass) -> bool {
    use MathClass::*;
    matches!(
        class,
        Opening | Relation | Binary | Vary | Punctuation | Large
    )
}

/// `"diag"(x)`: a word with an argument is a function.
fn function(item: &mut Item) {
    let Body::Text { look, plain, .. } = &item.body else {
        return;
    };
    if *look != TextLook::default()
        || plain.len() < 2
        || !plain.chars().all(|c| c.is_ascii_alphabetic())
    {
        return;
    }
    item.body = match super::symbols::operator(plain) {
        Some((command, _)) => Body::Tex(command.into()),
        None => Body::Operator {
            tex: plain.clone(),
            star: false,
        },
    };
    item.class = MathClass::Large;
    item.rclass = MathClass::Large;
    item.spaced = false;
}

/// Gap between two pieces, in em.
fn gap(l: MathClass, r: MathClass) -> f32 {
    use MathClass::*;
    match (l, r) {
        (_, Punctuation) => 0.0,
        (Punctuation, _) => 0.167,
        (Opening, _) | (_, Closing) => 0.0,
        (Relation, Relation) => 0.0,
        (Relation, _) | (_, Relation) => 0.278,
        (Binary, _) | (_, Binary) => 0.222,
        (Large, Opening | Fence) => 0.0,
        (Large, _) | (_, Large) => 0.167,
        _ => 0.0,
    }
}

/// `\mathrm{R}` followed by `\mathrm{E}` is `\mathrm{RE}`.
fn merge(out: &mut [Token], item: &Item, space: bool) -> bool {
    let Some(Token {
        raw: Raw::Item(prev),
        ..
    }) = out.last_mut()
    else {
        return false;
    };
    if prev.scripts != (false, false) || (prev.size, prev.color) != (item.size, item.color) {
        return false;
    }
    let (
        Body::Letters {
            alphabet: a,
            bold: ab,
            tex: at,
        },
        Body::Letters {
            alphabet: b,
            bold: bb,
            tex: bt,
        },
    ) = (&mut prev.body, &item.body)
    else {
        return false;
    };
    // Letters that belong together stand together in the source, except in
    // chemistry: `upright(C O_2)`.
    let apart = space && (*a != Alphabet::Rm || at == "d" || bt == "d");
    if *a != *b || *ab != *bb || *a == Alphabet::Default || apart || item.scripts != (false, false)
    {
        return false;
    }
    glue(at, bt, false);
    prev.extent.beside(item.extent);
    prev.symbol = None;
    true
}

/// `\mathrm{C}` before `\mathrm{O}_2` makes `\mathrm{CO}_2`.
fn prefix(out: &mut [Token], item: &Item) -> bool {
    let Some(Token {
        raw: Raw::Item(prev),
        ..
    }) = out.last_mut()
    else {
        return false;
    };
    let (
        Body::Letters {
            alphabet: Alphabet::Rm,
            bold: false,
            tex: first,
        },
        Body::Tex(tex),
    ) = (&prev.body, &item.body)
    else {
        return false;
    };
    let Some(rest) = tex.strip_prefix("\\mathrm{") else {
        return false;
    };
    let letters = rest.split_once('}').is_some_and(|(name, after)| {
        name.chars().all(|c| c.is_ascii_alphanumeric()) && after.starts_with(['_', '^'])
    });
    if !letters
        || first == "d"
        || !first.chars().all(|c| c.is_ascii_alphanumeric())
        || prev.scripts != (false, false)
        || (prev.size, prev.color) != (item.size, item.color)
    {
        return false;
    }
    let mut whole = item.clone();
    whole.body = Body::Tex(format!("\\mathrm{{{first}{rest}"));
    whole.extent.beside(prev.extent);
    **prev = whole;
    true
}

/// `"if" "possible"` is one text.
fn join(out: &mut [Token], item: &Item, space: bool) -> bool {
    let Some(Token {
        raw: Raw::Item(prev),
        ..
    }) = out.last_mut()
    else {
        return false;
    };
    if prev.scripts != (false, false)
        || (prev.size, prev.color) != (item.size, item.color)
        || item.size < MathSize::Text
    {
        return false;
    }
    let (
        Body::Text {
            look: a,
            plain,
            tex,
            prose,
            ..
        },
        Body::Text {
            look: b,
            plain: next_plain,
            tex: next_tex,
            prose: next_prose,
            ..
        },
    ) = (&mut prev.body, &item.body)
    else {
        return false;
    };
    if !*next_prose || a != b && !*prose {
        return false;
    }
    // `#[some *bold* words]`
    let styled = (a != b).then(|| {
        if *a != TextLook::default() {
            *tex = styled(*a, tex);
            *a = TextLook::default();
        }
        match b {
            b if *b == TextLook::default() => next_tex.clone(),
            b => styled(*b, next_tex),
        }
    });
    let next_tex = styled.as_ref().unwrap_or(next_tex);
    *prose = true;
    if space && !tex.ends_with(' ') && !next_tex.starts_with(' ') {
        plain.push(' ');
        tex.push(' ');
    }
    plain.push_str(next_plain);
    tex.push_str(next_tex);
    prev.extent.beside(item.extent);
    true
}

/// `G ""_a ""^b` reads `G_a{}^b`.
fn first_index(out: &mut [Token], item: &Item) -> bool {
    let Some(Token {
        raw: Raw::Item(prev),
        ..
    }) = out.last_mut()
    else {
        return false;
    };
    let scripts = item.tex();
    let Some(scripts) = scripts.strip_prefix("{}") else {
        return false;
    };
    let letter = prev.symbol.is_some_and(char::is_alphanumeric)
        && matches!(prev.class, MathClass::Normal | MathClass::Alphabetic);
    if !letter || prev.scripts != (false, false) || prev.primes > 0 || prev.color != item.color {
        return false;
    }
    prev.body = Body::Tex(format!("{}{scripts}", prev.tex()));
    prev.scripts = item.scripts;
    prev.symbol = None;
    prev.extent.beside(item.extent);
    true
}

/// A degree sign is a superscript of what it follows, and so is a stray prime.
fn degree(out: &mut [Token], item: &Item) -> bool {
    if item.bare {
        return first_index(out, item);
    }
    let raised = match &item.body {
        Body::Tex(tex) if item.symbol.is_some() => tex.strip_prefix("{}"),
        _ => None,
    };
    if raised.is_none() && item.primes == 0 {
        return false;
    }
    let low = raised.is_some_and(|r| r.starts_with('_'));
    let Some(Token {
        raw: Raw::Item(prev),
        ..
    }) = out.last_mut()
    else {
        return false;
    };
    // `y^(prime prime)`
    if prev.primes > 0 && item.primes > 0 && matches!(&prev.body, Body::Tex(t) if t == "\\prime") {
        prev.primes += item.primes;
        return true;
    }
    // `z prime.double prime`
    if let (Body::Tex(tex), 1..) = (&mut prev.body, item.primes) {
        if tex.ends_with('\'') {
            tex.push_str(&"'".repeat(item.primes));
            return true;
        }
    }
    if (if low { prev.scripts.1 } else { prev.scripts.0 })
        || matches!(
            prev.rclass,
            MathClass::Relation | MathClass::Binary | MathClass::Opening | MathClass::Punctuation
        )
        || matches!(prev.body, Body::Text { .. })
    {
        return false;
    }
    let mut tex = prev.tex();
    match raised {
        Some(raised) => tex.push_str(raised),
        None => tex.push_str(&"'".repeat(item.primes)),
    }
    prev.body = Body::Tex(tex);
    if low {
        prev.scripts.1 = true;
    } else {
        prev.scripts.0 = true;
    }
    prev.symbol = None;
    prev.extent.width += 0.3;
    true
}

/// TeX takes `!` for a closing sign, which has no gap after `=`, and ends a line
/// after the `\leq` of `(M, \leq, 0)`. In braces they are signs like letters.
fn ordinary(tokens: &mut [Token]) {
    use MathClass::*;
    for i in 0..tokens.len() {
        let near = |t: Option<&Token>| t.and_then(|t| t.raw.item()).map(|i| (i.class, i.rclass));
        let before = i.checked_sub(1).and_then(|i| near(tokens.get(i)));
        let after = near(tokens.get(i + 1));
        let Raw::Item(item) = &mut tokens[i].raw else {
            continue;
        };
        let tex = item.tex();
        if let Some(scripts) = tex.strip_prefix('!').filter(|t| !t.starts_with('=')) {
            if matches!(before, Some((_, Relation | Binary | Punctuation))) {
                item.body = Body::Tex(format!("{{!}}{scripts}"));
            }
        } else if item.class == Relation
            && item.symbol.is_some()
            && item.scripts == (false, false)
            && matches!(after, Some((Punctuation | Closing, _)))
            && !matches!(before, None | Some((_, Opening)))
        {
            item.body = Body::Tex(format!("{{{tex}}}"));
        }
    }
}

/// `f : A → B` reads `f \colon A \to B`.
fn colons(tokens: &mut [Token]) {
    let symbol = |t: &Token| t.raw.item().and_then(|i| i.symbol);
    let arrows: Vec<usize> = (0..tokens.len())
        .filter(|&i| {
            matches!(
                symbol(&tokens[i]),
                Some('→' | '↪' | '↠' | '↣' | '⟶' | '⇀' | '⇉')
            )
        })
        .collect();
    let colons: Vec<usize> = (0..tokens.len())
        .filter(|&i| symbol(&tokens[i]) == Some(':'))
        .collect();
    let [colon] = colons[..] else { return };
    // `Γ ⊢ e : σ → τ` gives a type, not a map.
    if tokens.iter().any(|t| matches!(symbol(t), Some('⊢' | '⊨'))) {
        return;
    }
    if !arrows.iter().any(|&a| a > colon) || colon == 0 {
        return;
    }
    if tokens[colon]
        .raw
        .item()
        .is_some_and(|i| i.size <= MathSize::Script)
    {
        return;
    }
    if let Raw::Item(item) = &mut tokens[colon].raw {
        item.body = Body::Tex("\\colon".into());
        item.class = MathClass::Punctuation;
        item.rclass = MathClass::Punctuation;
        tokens[colon].infix = None;
        tokens[colon].space = false;
    }
}

/// Whether to print a space in the source between two pieces.
fn pretty(prev: &Item, item: &Item, space: bool) -> bool {
    use MathClass::*;
    let compact = item.size <= MathSize::Script;
    let (l, r) = (prev.rclass, item.class);
    let short = |i: &Item| matches!(&i.body, Body::Tex(t) if t.len() == 1);
    let command = |i: &Item| matches!(&i.body, Body::Tex(t) if t.starts_with('\\') && t.len() > 2);
    if r == Punctuation || matches!(&item.body, Body::Tex(t) if t == "{,}") {
        return l == Relation && !compact && !item.tex().starts_with([',', '{', ';']);
    }
    if l == Opening {
        return !compact && command(prev);
    }
    // `-x`, `c?(x)`
    let sign = |i: &Item| i.class != Binary && matches!(i.symbol, Some('−' | '±' | '∓'));
    let call = r == Opening && prev.symbol == Some('?') && item.tex().starts_with('(');
    if sign(prev) && !matches!(r, Relation | Binary) || call {
        return false;
    }
    if matches!(l, Relation | Binary) || matches!(r, Relation | Binary) {
        let sign = if matches!(r, Relation | Binary) {
            item
        } else {
            prev
        };
        return !(compact && short(sign));
    }
    let slash = |i: &Item| i.symbol == Some('/');
    if slash(prev) || slash(item) {
        return false;
    }
    if l == Punctuation {
        // `0,91` is one number.
        let digits = |i: &Item| matches!(&i.body, Body::Tex(t) if t.starts_with(|c: char| c.is_ascii_digit()));
        return !compact && (space || !digits(item));
    }
    // `\int_a^b (f + g)`
    let named = prev.native != Native::Operator(true) && !prev.tex().contains("int");
    if l == Large && !named && prev.scripts != (false, false) {
        return true;
    }
    // `\left( … \right) \left( … \right)`
    if item.tex().starts_with("\\middle")
        || item.tex().starts_with("\\left") && prev.tex().contains("\\right")
    {
        return true;
    }
    let bar = |i: &Item| i.symbol == Some('|') && i.class == Fence;
    if bar(prev) || bar(item) {
        return space && !compact;
    }
    if r == Closing {
        return !compact && command(item) && item.scripts == (false, false)
            || matches!(&item.body, Body::Tex(t) if t.starts_with("\\r") && !compact);
    }
    if prev.tex() == "\\mathrm{d}" && r != Large {
        return false;
    }
    if l == Large || r == Large {
        return !(l == Large && matches!(r, Opening | Fence));
    }
    if matches!(&item.body, Body::Tex(t) if t == "(" || t == "[") && !prev.spaced {
        return false;
    }
    let plain = |i: &Item| {
        matches!(&i.body, Body::Tex(t) | Body::Letters { alphabet: Alphabet::Default, bold: false, tex: t }
            if t.len() == 1 || t.chars().all(|c| c.is_ascii_digit()))
    };
    space && !(plain(prev) && plain(item))
}

fn write(out: &mut Group, token: &Token, compact: bool, depth: &mut usize) {
    match &token.raw {
        Raw::Skip { em, .. } => {
            let tex = skip(*em);
            // A word such as `for` stays with what follows.
            let word = || {
                let last = out.breaks.last().filter(|b| b.kind == BreakKind::Clause);
                last.is_some_and(|b| lone_word(&out.tex[b.at..]))
            };
            if *em > 0.9 && *depth == 0 && !word() {
                out.breaks.push(Break {
                    at: out.tex.len(),
                    width: milli(out.extent.width),
                    kind: BreakKind::Clause,
                });
            }
            // `x \,|\, y`
            let sign = matches!(
                out.last_class,
                Some(MathClass::Relation | MathClass::Binary | MathClass::Unary)
            ) || out.tex.ends_with(['|', '/', '?', '!', '+', '-']);
            glue(&mut out.tex, &tex, *em > 0.3 || (tex == "\\," && !sign));
            out.extent.width += em;
            // Between a number and its unit, but not before a differential.
            out.pause = *em > 0.12 && out.last_class.is_some();
        }
        Raw::Item(item) => {
            let mut comma = false;
            if item.class == MathClass::Closing {
                *depth = depth.saturating_sub(1);
            }
            let tex = item.tex();
            let word = matches!(&item.body, Body::Text { before: true, .. });
            let digits = tex.starts_with(|c: char| c.is_ascii_digit());
            // `1,5` is one number.
            let decimal = out
                .tex
                .strip_suffix(',')
                .is_some_and(|t| t.ends_with(|c: char| c.is_ascii_digit()));
            if digits && decimal && !token.space {
                let end = out.tex.len();
                out.breaks.retain(|b| b.at != end);
            }
            let unit = |t: &str| t.starts_with("\\mathrm{") || t.starts_with("\\text{");
            let units = token.space && unit(&tex) && out.unit;
            let pause = units
                || match out.last_class {
                    Some(MathClass::Punctuation) => {
                        out.tex.ends_with([',', ';', '.']) && (token.space || !digits)
                    }
                    _ => out.pause && tex != "\\mathrm{d}",
                };
            if !compact && (pause || word) && !out.tex.is_empty() {
                out.soft.push((out.tex.len(), milli(out.extent.width)));
            }
            out.pause = matches!(&item.body, Body::Text { after: true, .. });
            let closed = out.last_class == Some(MathClass::Closing);
            out.last_class = Some(item.rclass);
            out.unit = unit(&tex);
            out.extent.width += token.gap;
            if let (Some(kind), false) = (token.infix, compact) {
                let product = matches!(item.symbol, Some('⋅' | '·' | '×' | '∘' | '⊗' | '∗'));
                let kind = match kind {
                    kind if *depth == 0 => kind,
                    _ if *depth > 1 || product => BreakKind::Deep,
                    _ => BreakKind::Inner,
                };
                if !out.tex.is_empty() {
                    out.breaks.push(Break {
                        at: out.tex.len(),
                        width: milli(out.extent.width),
                        kind,
                    });
                }
            }
            // The bar of `\left\{ x \middle| … \right\}`
            let middle = tex.contains("\\middle") && !tex.contains("\\left");
            if middle && !compact && *depth == 0 {
                out.breaks.push(Break {
                    at: out.tex.len(),
                    width: milli(out.extent.width),
                    kind: BreakKind::Relation,
                });
            }
            // `∀ x, y : …`
            match item.symbol {
                Some('∀' | '∃' | '∄') => out.bound = true,
                Some(c) if c != ',' && item.class == MathClass::Punctuation => out.bound = false,
                Some(':' | '.' | '|') => out.bound = false,
                _ if matches!(item.class, MathClass::Opening | MathClass::Fence) => {
                    out.bound = false;
                }
                _ => {}
            }
            if item.class == MathClass::Punctuation && !compact && !out.bound && *depth < 2 {
                comma = true;
            }
            // `\left( … \right) \exp( … )`
            let tall = |e: Extent| e.up + e.down > 1.5;
            let inside = *depth == 1 && item.class == MathClass::Large;
            let factor = (*depth == 0 || inside)
                && !compact
                && token.infix.is_none()
                && (out.after_tall && matches!(item.class, MathClass::Large | MathClass::Opening)
                    || closed
                        && (tex.starts_with("\\frac")
                            || matches!(item.class, MathClass::Large | MathClass::Opening)));
            if factor {
                out.breaks.push(Break {
                    at: out.tex.len(),
                    width: milli(out.extent.width),
                    kind: match *depth {
                        0 => BreakKind::Factor,
                        _ => BreakKind::Argument,
                    },
                });
            }
            out.after_tall =
                tall(item.extent) && !matches!(item.rclass, MathClass::Large | MathClass::Opening);
            let after_skip = out.tex.ends_with("quad") || out.tex.ends_with("\\enspace");
            let hugged = out
                .tex
                .strip_suffix("\\,")
                .is_some_and(|t| !t.is_empty() && !t.ends_with([' ', '-', '+', '/']));
            glue(&mut out.tex, &tex, token.space || after_skip || hugged);
            if !compact && *depth == 0 {
                let from = out.tex.len() - tex.len();
                let before = milli(out.extent.width);
                out.breaks.extend(item.breaks.iter().map(|b| Break {
                    at: from + b.at,
                    width: before + b.width,
                    kind: b.kind,
                }));
            }
            out.extent.beside(item.extent);
            if item.rclass == MathClass::Opening && !middle {
                *depth += 1;
            }
            if comma {
                out.breaks.push(Break {
                    at: out.tex.len(),
                    width: milli(out.extent.width),
                    kind: match *depth {
                        0 => BreakKind::Comma,
                        _ => BreakKind::Argument,
                    },
                });
            }
        }
        _ => {}
    }
}

/// Whether a piece is a wide space and a word, and nothing else.
fn lone_word(tex: &str) -> bool {
    let tex = tex.trim();
    let word = ["\\text{", "\\textup{"].iter().find_map(|command| {
        let (space, rest) = tex.split_once(command)?;
        let space = space.trim();
        let wide = space.starts_with("\\quad")
            || space.starts_with("\\qquad")
            || space.starts_with("\\hspace{");
        (wide && !space.contains(' '))
            .then_some(rest)?
            .strip_suffix('}')
    });
    word.is_some_and(|w| w.trim().chars().all(char::is_alphabetic))
}

/// Appends, keeping `\alpha` and a letter apart.
pub fn glue(out: &mut String, tex: &str, space: bool) {
    let command = out.rfind('\\').is_some_and(|i| {
        i + 1 < out.len() && out[i + 1..].bytes().all(|b| b.is_ascii_alphabetic())
    });
    let letter = tex.starts_with(|c: char| c.is_ascii_alphabetic());
    if !out.is_empty() && ((space && !out.ends_with(' ')) || (command && letter)) {
        out.push(' ');
    }
    out.push_str(tex);
}

/// The space command for a width, as close as LaTeX has one.
pub fn skip(em: f32) -> String {
    const NAMED: &[(f32, &str)] = &[
        (0.1667, "\\,"),
        (0.2222, "\\:"),
        (0.2778, "\\;"),
        (0.3333, "\\ "),
        (0.5, "\\enspace"),
        (1.0, "\\quad"),
        (2.0, "\\qquad"),
        (3.0, "\\qquad\\quad"),
        (-0.1667, "\\!"),
    ];
    for (width, name) in NAMED {
        if (em - width).abs() < 0.02 {
            return (*name).to_string();
        }
    }
    let text = format!("{em:.3}");
    format!(
        "\\hspace{{{}em}}",
        text.trim_end_matches('0').trim_end_matches('.')
    )
}
