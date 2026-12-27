//! Formulas: packages, environments, long lines, numbers.

use super::Writer;
use crate::ir::{Block, Break, BreakKind, Equation, EquationRow, Inline, MATH_PART, MATH_PART_END};

/// Commands that amsmath and amssymb do not have → the package that does.
const PACKAGES: &[(&str, &str, &[&str])] = &[
    ("mathrsfs", "", &["mathscr"]),
    ("cancel", "", &["cancel", "bcancel", "xcancel"]),
    ("nicefrac", "", &["nicefrac"]),
    ("xcolor", "", &["textcolor"]),
    ("pifont", "", &["ding"]),
    ("yhmath", "", &["wideparen"]),
    ("scalerel", "", &["bigtimes"]),
    (
        "mathtools",
        "",
        &[
            "underbracket",
            "overbracket",
            "xRightarrow",
            "xLeftarrow",
            "xleftrightarrow",
            "xLeftrightarrow",
            "xmapsto",
            "xhookrightarrow",
            "xhookleftarrow",
            "xrightleftharpoons",
            "xleftrightharpoons",
        ],
    ),
    (
        "esint",
        "",
        &[
            "oiint",
            "varointclockwise",
            "ointctrclockwise",
            "fint",
            "sqint",
        ],
    ),
    (
        "wasysym",
        "nointegrals",
        &[
            "astrosun",
            "female",
            "male",
            "CIRCLE",
            "varhexagon",
            "pentagon",
        ],
    ),
    (
        "stmaryrd",
        "",
        &[
            "llbracket",
            "rrbracket",
            "llparenthesis",
            "rrparenthesis",
            "lbag",
            "rbag",
            "obar",
            "obslash",
            "olessthan",
            "ogreaterthan",
            "boxast",
            "boxbar",
            "boxbox",
            "boxbslash",
            "boxcircle",
            "bindnasrepma",
            "interleave",
            "biginterleave",
            "sslash",
            "talloblong",
            "bigsqcap",
            "subsetplus",
            "supsetplus",
            "mapsfrom",
            "longmapsfrom",
            "Mapsto",
            "Mapsfrom",
            "Longmapsto",
            "Longmapsfrom",
            "leftarrowtriangle",
            "rightarrowtriangle",
            "leftrightarrowtriangle",
            "lightning",
        ],
    ),
];

/// Commands that need a line in the preamble.
const DEFINITIONS: &[(&str, &str)] = &[
    // Blackboard 1, small calligraphic and slanted sans letters, from fonts
    // that every TeX installation has.
    (
        "mathbbm",
        "\\DeclareMathAlphabet{\\mathbbm}{U}{fplmbb}{m}{n}",
    ),
    (
        "mathpzc",
        "\\DeclareMathAlphabet{\\mathpzc}{OT1}{pzc}{m}{it}",
    ),
    (
        "mathsfit",
        "\\DeclareMathAlphabet{\\mathsfit}{T1}{cmss}{m}{sl}\n\
         \\SetMathAlphabet{\\mathsfit}{bold}{T1}{cmss}{bx}{sl}",
    ),
    (
        "bigtimes",
        "\\DeclareMathOperator*{\\bigtimes}{\\scalerel*{\\times}{\\textstyle\\sum}}",
    ),
    (
        "iddots",
        "\\providecommand{\\iddots}{\\mathinner{\\mkern1mu\\raise1pt\\hbox{.}\\mkern2mu\
         \\raise4pt\\hbox{.}\\mkern2mu\\raise7pt\\vbox{\\kern7pt\\hbox{.}}\\mkern1mu}}",
    ),
];

/// How the paper numbers its equations.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Numbering {
    /// `(2.3)`: restarts in every section (level 1) or subsection (level 2).
    main: Option<usize>,
    /// The appendix alone does so; `true` if a dot stands between.
    appendix: Option<bool>,
}

impl Writer<'_> {
    /// Finishes maths from the model: fills in text-level parts and loads the
    /// packages it needs.
    pub fn math(&mut self, tex: &str) -> String {
        let mut out = String::with_capacity(tex.len());
        let mut rest = tex;
        while let Some((before, after)) = rest.split_once(MATH_PART) {
            out.push_str(before);
            let (index, tail) = after.split_once(MATH_PART_END).unwrap_or((after, ""));
            let paper = self.paper;
            if let Some(part) = index
                .parse()
                .ok()
                .and_then(|i: usize| paper.math_parts.get(i))
            {
                let part = self.inlines(part);
                out.push_str(&part);
            }
            rest = tail;
        }
        out.push_str(rest);
        self.load_for(&out);
        out
    }

    fn load_for(&mut self, tex: &str) {
        for name in commands(tex) {
            for (package, options, names) in PACKAGES {
                if names.contains(&name) {
                    self.need_with(package, options);
                }
            }
            if name.starts_with("up") && !matches!(name, "uparrow" | "uplus" | "upsilon") {
                let known = !name.starts_with("upharpoon") && name != "upuparrows";
                if known {
                    self.need("upgreek");
                }
            }
            for (command, line) in DEFINITIONS {
                if *command == name {
                    self.define(line);
                }
            }
        }
    }

    pub(super) fn equation(&mut self, eq: &Equation, out: &mut String) {
        if eq.rows.is_empty() {
            return;
        }
        // Text runs on around an equation, so no blank line before it.
        while out.ends_with("\n\n") {
            out.pop();
        }
        if self.in_table {
            let tex = self.math(&crate::lower::math::in_line(eq));
            out.push_str(&format!("${tex}$\n"));
            return;
        }
        let limit = if self.journal.columns > 1 {
            COLUMN
        } else {
            PAGE
        };
        if eq.per_row && eq.numbered && eq.rows.len() > 1 {
            self.numbered_rows(eq, limit, out);
            return;
        }

        let mut numbered = eq.numbered;
        let mut head = String::new();
        if let Some(label) = &eq.label {
            head = format!("\\label{{{}}}", self.label(label));
        }
        if let Some(tag) = eq.number.as_deref().filter(|_| numbered).and_then(tag) {
            head = format!("\\tag{{{}}}{head}", self.tag(tag));
        } else if !numbered && !head.is_empty() {
            // Something may refer to it all the same.
            head.clear();
        }
        let (body, env) = match eq.rows.as_slice() {
            [row] => {
                let room = if numbered { limit - NUMBER } else { limit };
                match broken(row, room) {
                    Some(lines) => (surround("split", &lines), "equation"),
                    None => (row.tex.clone(), "equation"),
                }
            }
            rows => {
                let (lines, columns) = spread(rows, limit);
                let inner = match columns {
                    0 => "gathered",
                    1 => "split",
                    _ => "aligned",
                };
                if numbered {
                    (surround(inner, &lines), "equation")
                } else {
                    let env = if columns == 0 { "gather" } else { "align" };
                    (lines.join(" \\\\\n"), env)
                }
            }
        };
        let body = self.math(&body);
        if head.contains("\\tag") {
            numbered = true;
        }
        let star = if numbered { "" } else { "*" };
        out.push_str(&format!(
            "\\begin{{{env}{star}}}{head}\n{body}\n\\end{{{env}{star}}}\n"
        ));
    }

    /// Rows with numbers of their own.
    fn numbered_rows(&mut self, eq: &Equation, limit: u32, out: &mut String) {
        let columns = eq.rows.iter().map(|r| points(&r.tex)).max().unwrap_or(0);
        let mut label = eq.label.clone();
        // `(1a)`, `(1b)`, …
        let letters = eq
            .rows
            .iter()
            .filter(|r| r.numbered)
            .all(|r| r.number.as_deref().and_then(sub_number).is_some());
        let mut lines = Vec::new();
        for row in &eq.rows {
            let mut parts = match columns {
                0 => vec![row.tex.clone()],
                _ => broken_aligned(row, limit.saturating_sub(NUMBER))
                    .unwrap_or_else(|| vec![row.tex.clone()]),
            };
            let count = parts.len();
            for (i, part) in parts.iter_mut().enumerate() {
                if !row.numbered || i + 1 < count {
                    part.push_str(" \\notag");
                    continue;
                }
                let own = row
                    .label
                    .clone()
                    .or_else(|| if letters { None } else { label.take() });
                if let Some(own) = own {
                    part.push_str(&format!(" \\label{{{}}}", self.label(&own)));
                }
            }
            lines.extend(parts);
        }
        let env = if columns == 0 { "gather" } else { "align" };
        let body = self.math(&lines.join(" \\\\\n"));
        let mut text = format!("\\begin{{{env}}}\n{body}\n\\end{{{env}}}\n");
        if letters {
            let label = match label {
                Some(label) => format!("\\label{{{}}}", self.label(&label)),
                None => String::new(),
            };
            text = format!("\\begin{{subequations}}{label}\n{text}\\end{{subequations}}\n");
        }
        out.push_str(&text);
    }

    fn tag(&mut self, tag: &str) -> String {
        let mut out = String::new();
        for c in tag.chars() {
            match crate::lower::math::symbols::symbol(c) {
                Some(tex) if !c.is_ascii() || c == '*' => out.push_str(&format!("${tex}$")),
                _ => {
                    let text = self.text(&c.to_string());
                    out.push_str(&text);
                }
            }
        }
        out
    }

    /// Looks at all equation numbers and picks the LaTeX way to get them.
    pub(super) fn number_equations(&mut self) {
        let mut seen = Seen::default();
        seen.blocks(&self.paper.body);
        let numbering = seen.decide();
        self.equation_numbers = numbering;
        if let Some(level) = numbering.main {
            let within = if level == 1 { "section" } else { "subsection" };
            self.define(&format!("\\numberwithin{{equation}}{{{within}}}"));
        }
    }

    /// Goes right after `\appendix`.
    pub(super) fn appendix_numbers(&self) -> &'static str {
        match self.equation_numbers {
            Numbering {
                main: None,
                appendix: Some(true),
            } => "\\numberwithin{equation}{section}\n\n",
            Numbering {
                main: None,
                appendix: Some(false),
            } => {
                "\\numberwithin{equation}{section}\n\
                 \\renewcommand{\\theequation}{\\thesection\\arabic{equation}}\n\n"
            }
            _ => "",
        }
    }
}

/// Room for a formula, in thousandths of an em.
const COLUMN: u32 = 25_000;
const PAGE: u32 = 36_000;
/// Room for the number next to it.
const NUMBER: u32 = 2_500;

/// Names of the commands in a piece of LaTeX.
fn commands(tex: &str) -> Vec<&str> {
    tex.split('\\')
        .skip(1)
        .map(|part| {
            let end = part
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(part.len());
            &part[..end]
        })
        .filter(|name| !name.is_empty())
        .collect()
}

fn surround(env: &str, lines: &[String]) -> String {
    format!(
        "\\begin{{{env}}}\n{}\n\\end{{{env}}}",
        lines.join(" \\\\\n")
    )
}

/// Alignment points of a row, not counting those inside inner arrays.
fn points(tex: &str) -> usize {
    top_level_points(tex).len()
}

fn top_level_points(tex: &str) -> Vec<usize> {
    let mut depth = 0i32;
    let mut out = Vec::new();
    let bytes = tex.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                if tex[i..].starts_with("\\begin{") {
                    depth += 1;
                } else if tex[i..].starts_with("\\end{") {
                    depth -= 1;
                }
                i += 1;
            }
            b'{' => depth += 1,
            b'}' => depth -= 1,
            b'&' if depth == 0 => out.push(i),
            _ => {}
        }
        i += 1;
    }
    out
}

/// Prints rows, breaking the ones that are too long. Also returns the largest
/// number of alignment points.
fn spread(rows: &[EquationRow], limit: u32) -> (Vec<String>, usize) {
    let columns = rows.iter().map(|r| points(&r.tex)).max().unwrap_or(0);
    let mut lines = Vec::new();
    for row in rows {
        match if columns == 1 {
            broken_aligned(row, limit)
        } else {
            None
        } {
            Some(parts) => lines.extend(parts),
            None => lines.push(row.tex.clone()),
        }
    }
    (lines, columns)
}

/// A long row with one alignment point: everything after it wraps.
fn broken_aligned(row: &EquationRow, limit: u32) -> Option<Vec<String>> {
    if row.width <= limit {
        return None;
    }
    let point = match top_level_points(&row.tex)[..] {
        [point] => point,
        _ => return None,
    };
    let start = point + 1;
    // The first break after `&` is where the right side begins.
    let left = row
        .breaks
        .iter()
        .find(|b| row.tex[start..b.at.max(start)].trim().is_empty() && b.at >= start)
        .map_or(row.width / 4, |b| b.width);
    let breaks: Vec<Break> = row
        .breaks
        .iter()
        .filter(|b| b.at > start && !row.tex[start..b.at].trim().is_empty())
        .copied()
        .collect();
    let lines = fold(row, start, left, &breaks, limit.saturating_sub(left));
    if lines.len() < 2 {
        return None;
    }
    let mut out = Vec::new();
    for (i, (kind, line)) in lines.into_iter().enumerate() {
        out.push(match (i, kind) {
            (0, _) => format!("{}&{line}", &row.tex[..point]),
            (_, BreakKind::Relation | BreakKind::Comma) => format!("&{line}"),
            _ => format!("&\\quad {line}"),
        });
    }
    Some(out)
}

/// Breaks a long one-line formula, for `split`.
fn broken(row: &EquationRow, limit: u32) -> Option<Vec<String>> {
    if row.width <= limit || row.breaks.is_empty() {
        return None;
    }
    let relation = row
        .breaks
        .iter()
        .find(|b| b.kind == BreakKind::Relation)
        .copied();
    let clause = row.breaks.iter().find(|b| b.kind == BreakKind::Clause);
    let late = |b: &Break| b.width > limit * 9 / 20;
    let lines: Vec<String> = match relation {
        // Everything lines up at the first relation.
        Some(first) if !late(&first) && clause.is_none_or(|c| c.at > first.at) => {
            let after: Vec<Break> = row
                .breaks
                .iter()
                .filter(|b| b.at > first.at)
                .copied()
                .collect();
            fold(row, first.at, first.width, &after, limit - first.width)
                .into_iter()
                .enumerate()
                .map(|(i, (kind, line))| match (i, kind) {
                    (0, _) => format!("{} &{line}", row.tex[..first.at].trim()),
                    (_, BreakKind::Relation | BreakKind::Comma) => format!("&{line}"),
                    _ => format!("&\\quad {line}"),
                })
                .collect()
        }
        _ => fold(row, 0, 0, &row.breaks, limit.saturating_sub(1000))
            .into_iter()
            .enumerate()
            .map(|(i, (kind, line))| match (i, kind) {
                (0, _) | (_, BreakKind::Clause | BreakKind::Comma) => format!("& {line}"),
                _ => format!("&\\quad {line}"),
            })
            .collect(),
    };
    (lines.len() > 1).then_some(lines)
}

/// Fills lines of the given width from `start` on, breaking at the best kind of
/// place that fits. Returns each line with the kind of break before it.
fn fold(
    row: &EquationRow,
    start: usize,
    offset: u32,
    breaks: &[Break],
    room: u32,
) -> Vec<(BreakKind, String)> {
    let (lines, last) = fill(row, start, offset, breaks, room);
    if last < room / 4 {
        // A lone word on the last line: spread the text more evenly.
        for part in [17, 14, 11] {
            let (even, last) = fill(row, start, offset, breaks, room * part / 20);
            if even.len() == lines.len() && last >= room / 4 {
                return even;
            }
        }
    }
    lines
}

/// The lines, and the width of the last one.
fn fill(
    row: &EquationRow,
    start: usize,
    offset: u32,
    breaks: &[Break],
    room: u32,
) -> (Vec<(BreakKind, String)>, u32) {
    let mut lines = Vec::new();
    let mut from = start;
    let mut done = offset;
    let mut kind = BreakKind::Relation;
    loop {
        if row.width.saturating_sub(done) <= room {
            break;
        }
        let ahead: Vec<&Break> = breaks.iter().filter(|b| b.at > from).collect();
        let fits: Vec<&&Break> = ahead
            .iter()
            .filter(|b| b.width.saturating_sub(done) <= room && b.width > done + room / 6)
            .collect();
        // Outer places first; if nothing fits, the nearest place after.
        let next = [
            BreakKind::Clause,
            BreakKind::Comma,
            BreakKind::Relation,
            BreakKind::Binary,
            BreakKind::Inner,
        ]
        .iter()
        .find_map(|k| fits.iter().rev().find(|b| b.kind == *k).map(|b| ***b))
        .or_else(|| ahead.first().map(|b| **b));
        let Some(next) = next else { break };
        lines.push((kind, row.tex[from..next.at].trim().to_string()));
        from = next.at;
        done = next.width;
        kind = next.kind;
    }
    let mut last = row.tex[from..].trim();
    if kind == BreakKind::Clause {
        last = unspaced(last);
    }
    lines.push((kind, last.to_string()));
    for (kind, line) in &mut lines {
        if *kind == BreakKind::Clause {
            *line = unspaced(line).to_string();
        }
    }
    (lines, row.width.saturating_sub(done))
}

/// Without the wide space that set it apart on the line.
fn unspaced(line: &str) -> &str {
    let line = line.trim();
    let line = line.strip_prefix("\\qquad").unwrap_or(line).trim_start();
    line.strip_prefix("\\quad").unwrap_or(line).trim_start()
}

/// The digits and the letter of `(3b)`.
fn sub_number(number: &str) -> Option<(&str, char)> {
    let bare = number.trim_matches(|c| "()[]".contains(c));
    let letter = bare.chars().last().filter(char::is_ascii_lowercase)?;
    let digits = bare.strip_suffix(letter)?;
    let digits = digits.trim_end_matches(['.', '-']);
    let ok = digits.chars().any(|c| c.is_ascii_digit())
        && digits.chars().all(|c| c.is_ascii_digit() || c == '.');
    ok.then_some((digits, letter))
}

/// A number that is a mark rather than a count, e.g. `(⋆)`.
fn tag(number: &str) -> Option<&str> {
    let bare = number.trim().trim_matches(|c| "()[]".contains(c));
    (!bare.is_empty() && !bare.chars().any(|c| c.is_ascii_digit())).then_some(bare)
}

/// Where in a list of blocks a run of `(1a)`, `(1b)`, … starts and ends.
pub(super) fn lettered_runs(blocks: &[Block]) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut open: Option<(usize, usize, &str, char)> = None;
    for (i, block) in blocks.iter().enumerate() {
        let Block::Equation(eq) = block else {
            // Text may stand between, a heading may not.
            if matches!(block, Block::Heading { .. }) {
                if let Some((from, to, ..)) = open.take() {
                    runs.push((from, to));
                }
            }
            continue;
        };
        if !eq.numbered || eq.per_row {
            continue;
        }
        let number = eq.number.as_deref().and_then(sub_number);
        match (&mut open, number) {
            (Some((_, to, digits, letter)), Some((d, l)))
                if *digits == d && u32::from(l) == u32::from(*letter) + 1 =>
            {
                *to = i;
                *letter = l;
            }
            _ => {
                if let Some((from, to, ..)) = open.take() {
                    runs.push((from, to));
                }
                if let Some((digits, 'a')) = number {
                    open = Some((i, i, digits, 'a'));
                }
            }
        }
    }
    if let Some((from, to, ..)) = open {
        runs.push((from, to));
    }
    runs.retain(|(from, to)| from < to);
    runs
}

/// Equation numbers next to the section numbers they stand under.
#[derive(Default)]
struct Seen {
    section: usize,
    subsection: usize,
    in_appendix: bool,
    /// Numbered like the section, like the subsection, some other way.
    main: [usize; 3],
    /// With a dot, without, some other way.
    appendix: [usize; 3],
}

impl Seen {
    fn blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            match block {
                Block::Heading {
                    level,
                    numbered: true,
                    ..
                } => match level {
                    1 => {
                        self.section += 1;
                        self.subsection = 0;
                    }
                    2 => self.subsection += 1,
                    _ => {}
                },
                Block::AppendixStart => {
                    self.in_appendix = true;
                    self.section = 0;
                }
                Block::Equation(eq) if eq.numbered => {
                    if eq.per_row {
                        for row in &eq.rows {
                            self.number(row.number.as_deref());
                        }
                    } else {
                        self.number(eq.number.as_deref());
                    }
                }
                Block::List(list) => list.items.iter().for_each(|i| self.blocks(&i.body)),
                Block::Quote { body, .. } | Block::Align(_, body) | Block::Boxed(body) => {
                    self.blocks(body);
                }
                Block::Theorem(theorem) => self.blocks(&theorem.body),
                Block::Figure(figure) => self.blocks(&figure.body),
                Block::Par(body) => {
                    for inline in body {
                        if let Inline::Footnote { body, .. } = inline {
                            self.blocks(body);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn number(&mut self, number: Option<&str>) {
        let Some(number) = number else { return };
        let bare = number.trim_matches(|c| "()[]".contains(c));
        let bare = bare.trim_end_matches(|c: char| c.is_ascii_lowercase());
        if self.in_appendix {
            let letter = char::from(b'A' + (self.section.clamp(1, 26) - 1) as u8);
            let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
            let slot = match bare.strip_prefix(letter) {
                Some(rest) if rest.strip_prefix('.').is_some_and(digits) => 0,
                Some(rest) if digits(rest) => 1,
                _ => 2,
            };
            self.appendix[slot] += 1;
            return;
        }
        let parts: Vec<Option<usize>> = bare.split('.').map(|p| p.parse().ok()).collect();
        let slot = match parts[..] {
            [Some(a), Some(_)] if a == self.section => 0,
            [Some(a), Some(b), Some(_)] if (a, b) == (self.section, self.subsection) => 1,
            _ => 2,
        };
        self.main[slot] += 1;
    }

    fn decide(&self) -> Numbering {
        let best = |counts: [usize; 3]| {
            let most = counts.iter().copied().max().unwrap_or(0);
            (most > 0)
                .then(|| counts.iter().position(|&c| c == most))
                .flatten()
                .filter(|&i| i < 2)
        };
        Numbering {
            main: best(self.main).map(|i| i + 1),
            appendix: best(self.appendix).map(|i| i == 0),
        }
    }
}
