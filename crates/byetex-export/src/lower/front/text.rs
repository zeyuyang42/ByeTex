//! Small tools for looking at and changing lowered text.

use crate::ir::{self, Block, Inline, Inlines};

/// Stands for a wide gap in a line while the title page is read, because
/// authors are often set apart by nothing but space.
pub const GAP: char = '\u{e0f1}';

/// The words of some text, with a line break or gap as a space.
pub fn plain(body: &[Inline]) -> String {
    let mut out = String::new();
    push_plain(body, &mut out, true);
    out
}

/// Like [`plain`], without superscripts and footnotes.
pub fn plain_no_marks(body: &[Inline]) -> String {
    let mut out = String::new();
    push_plain(body, &mut out, false);
    squeeze(&out)
}

fn push_plain(body: &[Inline], out: &mut String, marks: bool) {
    for inline in body {
        match inline {
            Inline::Text(t) => out.extend(t.chars().map(|c| if c == GAP { ' ' } else { c })),
            Inline::Break | Inline::NoBreakSpace => out.push(' '),
            Inline::Strong(b)
            | Inline::Emph(b)
            | Inline::SmallCaps(b)
            | Inline::Underline(b)
            | Inline::Overline(b)
            | Inline::Turned(_, b)
            | Inline::Strike(b)
            | Inline::Sub(b)
            | Inline::Colored(_, b)
            | Inline::Highlight(_, b)
            | Inline::Quoted(b)
            | Inline::Link { body: b, .. }
            | Inline::Jump { body: b, .. } => push_plain(b, out, marks),
            Inline::Super(b) => {
                if marks {
                    push_plain(b, out, marks);
                }
            }
            // `$dot$` between two keywords
            Inline::Math(t) if t.trim() == "\\cdot" => out.push('·'),
            Inline::Math(t) if t.trim() == "\\bullet" => out.push('•'),
            Inline::Code(t) | Inline::Math(t) => out.push_str(t),
            Inline::Footnote { .. }
            | Inline::FootnoteRef(_)
            | Inline::Ref(_)
            | Inline::Cite(_)
            | Inline::Anchor(_)
            | Inline::Graphic(_) => {}
            Inline::Stack(lines) => {
                out.push_str(&lines.iter().map(|l| plain(l)).collect::<Vec<_>>().join(" "));
            }
            Inline::Held(b) => out.push_str(&b.iter().map(block_text).collect::<String>()),
            Inline::Blank { .. } => {}
        }
    }
}

/// The words of a line, with superscripts as words of their own.
pub fn words(body: &[Inline]) -> Vec<String> {
    let mut spaced = body.to_vec();
    visit_inlines(&mut spaced, &mut |line| {
        let old = std::mem::take(line);
        for inline in old {
            let is_mark = matches!(inline, Inline::Super(_));
            if is_mark {
                line.push(Inline::Text(" ".into()));
            }
            line.push(inline);
            if is_mark {
                line.push(Inline::Text(" ".into()));
            }
        }
    });
    tokens(&plain(&spaced))
}

/// The words of a block, like [`words`].
pub fn block_words(block: &Block) -> Vec<String> {
    let mut out = Vec::new();
    visit_lines(&mut vec![block.clone()], &mut |body| {
        out.extend(words(body))
    });
    out
}

/// One space between words, none at the ends.
pub fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Lower-case words made of letters and digits.
pub fn tokens(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// How many words a line has; two signs of Chinese or Japanese are one.
pub fn count(text: &str) -> usize {
    let sign = |c: &char| ('\u{3040}'..='\u{9FFF}').contains(c);
    let signs = text.chars().filter(sign).count();
    if signs < 4 {
        return tokens(text).len();
    }
    let rest: String = text
        .chars()
        .map(|c| if sign(&c) { ' ' } else { c })
        .collect();
    signs / 2 + tokens(&rest).len()
}

/// Lower case, without accents: for comparing names with e-mail addresses.
pub fn fold(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    text.nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .flat_map(|c| match c {
            'ø' => vec!['o'],
            'ł' => vec!['l'],
            'đ' | 'ð' => vec!['d'],
            'ı' => vec!['i'],
            'ß' => vec!['s', 's'],
            'æ' => vec!['a', 'e'],
            'œ' => vec!['o', 'e'],
            'þ' => vec!['t', 'h'],
            c => vec![c],
        })
        .collect()
}

/// Whether nothing would be printed.
pub fn is_blank(body: &[Inline]) -> bool {
    body.iter().all(|i| match i {
        Inline::Text(t) => t.chars().all(|c| c.is_whitespace() || c == GAP),
        Inline::Break | Inline::NoBreakSpace | Inline::Anchor(_) => true,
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
        | Inline::Link { body: b, .. } => is_blank(b),
        _ => false,
    })
}

/// Cuts text at every place where `cut` says so for a character of plain text
/// or where a line ends. Markup around a cut is closed and opened again.
pub fn split(body: &[Inline], cut: &dyn Fn(char) -> bool, at_breaks: bool) -> Vec<Inlines> {
    let mut parts: Vec<Inlines> = vec![Vec::new()];
    for inline in body {
        let pieces: Vec<Inlines> = match inline {
            Inline::Text(t) => t
                .split(cut)
                .map(|s| {
                    if s.is_empty() {
                        Vec::new()
                    } else {
                        vec![Inline::Text(s.to_string())]
                    }
                })
                .collect(),
            Inline::Break if at_breaks => vec![Vec::new(), Vec::new()],
            Inline::Strong(b) => rewrap(b, cut, at_breaks, Inline::Strong),
            Inline::Emph(b) => rewrap(b, cut, at_breaks, Inline::Emph),
            Inline::SmallCaps(b) => rewrap(b, cut, at_breaks, Inline::SmallCaps),
            Inline::Colored(c, b) => {
                let c = *c;
                rewrap(b, cut, at_breaks, move |b| Inline::Colored(c, b))
            }
            other => vec![vec![other.clone()]],
        };
        let mut pieces = pieces.into_iter();
        if let (Some(last), Some(first)) = (parts.last_mut(), pieces.next()) {
            last.extend(first);
        }
        parts.extend(pieces);
    }
    parts
}

fn rewrap(
    body: &[Inline],
    cut: &dyn Fn(char) -> bool,
    at_breaks: bool,
    wrap: impl Fn(Inlines) -> Inline,
) -> Vec<Inlines> {
    split(body, cut, at_breaks)
        .into_iter()
        .map(|p| if p.is_empty() { p } else { vec![wrap(p)] })
        .collect()
}

/// Trims spaces and the given characters off both ends.
pub fn trim(mut body: Inlines, extra: &[char]) -> Inlines {
    trim_start(&mut body, extra);
    trim_end(&mut body, extra);
    body
}

pub fn trim_start(body: &mut Inlines, extra: &[char]) {
    let strip = |c: char| c.is_whitespace() || c == GAP || extra.contains(&c);
    while let Some(first) = body.first_mut() {
        match first {
            Inline::Text(t) => {
                *t = t.trim_start_matches(strip).to_string();
                if !t.is_empty() {
                    return;
                }
            }
            Inline::Break | Inline::NoBreakSpace => {}
            Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b) | Inline::Colored(_, b) => {
                trim_start(b, extra);
                if !b.is_empty() {
                    return;
                }
            }
            _ => return,
        }
        body.remove(0);
    }
}

pub fn trim_end(body: &mut Inlines, extra: &[char]) {
    let strip = |c: char| c.is_whitespace() || c == GAP || extra.contains(&c);
    while let Some(last) = body.last_mut() {
        match last {
            Inline::Text(t) => {
                *t = t.trim_end_matches(strip).to_string();
                if !t.is_empty() {
                    return;
                }
            }
            Inline::Break | Inline::NoBreakSpace => {}
            Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b) | Inline::Colored(_, b) => {
                trim_end(b, extra);
                if !b.is_empty() {
                    return;
                }
            }
            _ => return,
        }
        body.pop();
    }
}

/// Text on one line: breaks become spaces, runs of spaces one.
pub fn one_line(body: Inlines) -> Inlines {
    let body = body
        .into_iter()
        .map(|i| match i {
            Inline::Break => Inline::Text(" ".into()),
            Inline::Strong(b) => Inline::Strong(one_line(b)),
            Inline::Emph(b) => Inline::Emph(one_line(b)),
            Inline::Colored(c, b) => Inline::Colored(c, one_line(b)),
            i => i,
        })
        .collect();
    let mut body = super::super::inline::tidy(body);
    for inline in &mut body {
        if let Inline::Text(t) = inline {
            let mut out = String::with_capacity(t.len());
            for c in t.chars() {
                let c = if c == '\n' || c == GAP { ' ' } else { c };
                if c != ' ' || !out.ends_with(' ') {
                    out.push(c);
                }
            }
            *t = out;
        }
    }
    body
}

/// Removes markup that covers all of the text: how a title looks is the
/// class's business.
pub fn unstyled(body: Inlines) -> Inlines {
    let mut body = unbold(body);
    while body.len() == 1 {
        match body.pop() {
            Some(
                Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b) | Inline::Colored(_, b),
            ) => body = b,
            Some(other) => return vec![other],
            None => break,
        }
    }
    body
}

/// Takes bold off every part of a line.
pub fn regular(body: Inlines) -> Inlines {
    body.into_iter()
        .flat_map(|inline| match inline {
            Inline::Strong(b) => regular(b),
            Inline::Emph(b) => vec![Inline::Emph(regular(b))],
            other => vec![other],
        })
        .collect()
}

/// Whether a line has bold text only.
pub fn is_bold(body: &[Inline]) -> bool {
    body.iter().any(|i| matches!(i, Inline::Strong(_)))
        && body.iter().all(|i| match i {
            Inline::Strong(_)
            | Inline::Math(_)
            | Inline::NoBreakSpace
            | Inline::Break
            | Inline::Anchor(_) => true,
            Inline::Text(t) => t.trim().is_empty(),
            _ => false,
        })
}

/// Takes bold off a line that has no other text.
pub fn unbold(body: Inlines) -> Inlines {
    if !is_bold(&body) {
        return body;
    }
    let mut out = Inlines::new();
    for inline in body {
        match inline {
            Inline::Strong(b) => out.extend(b),
            other => out.push(other),
        }
    }
    crate::lower::inline::tidy(out)
}

/// Calls `f` on every run of text in `blocks`, inside out.
pub fn visit(blocks: &mut Vec<Block>, f: &mut dyn FnMut(&mut Inlines)) {
    visit_lines(blocks, &mut |body| visit_inlines(body, f));
}

/// Calls `f` on every line of text in `blocks`: paragraphs, captions, cells.
pub fn visit_lines(blocks: &mut Vec<Block>, f: &mut dyn FnMut(&mut Inlines)) {
    for block in blocks.iter_mut() {
        visit_block(block, f);
    }
    // Whatever was only a marker leaves no empty paragraph behind.
    blocks.retain(|b| !matches!(b, Block::Par(body) if body.is_empty()));
}

pub fn visit_block(block: &mut Block, f: &mut dyn FnMut(&mut Inlines)) {
    match block {
        Block::Heading { body, .. } | Block::Par(body) => f(body),
        Block::List(list) => {
            for item in &mut list.items {
                visit_lines(&mut item.body, f);
            }
        }
        Block::Terms(items) | Block::Pairs(items) => {
            for (term, body) in items {
                f(term);
                visit_lines(body, f);
            }
        }
        Block::Quote { body, attribution } => {
            visit_lines(body, f);
            if let Some(who) = attribution {
                f(who);
            }
        }
        Block::Figure(figure) => {
            visit_lines(&mut figure.body, f);
            if let Some(caption) = &mut figure.caption {
                f(caption);
            }
            for panel in &mut figure.panels {
                visit_lines(&mut panel.body, f);
                if let Some(caption) = &mut panel.caption {
                    f(caption);
                }
            }
        }
        Block::Table(table) => {
            for cell in table.rows.iter_mut().flat_map(|r| &mut r.cells) {
                visit_lines(&mut cell.body, f);
            }
        }
        Block::Theorem(theorem) => {
            if let Some(name) = &mut theorem.name {
                f(name);
            }
            visit_lines(&mut theorem.body, f);
        }
        Block::Algorithm(algorithm) => {
            if let Some(caption) = &mut algorithm.caption {
                f(caption);
            }
            for line in &mut algorithm.lines {
                f(&mut line.body);
                if let Some(aside) = &mut line.aside {
                    f(aside);
                }
            }
        }
        Block::Grid(grid) => {
            for cell in &mut grid.cells {
                visit_lines(&mut cell.body, f);
            }
        }
        Block::Align(_, body) | Block::Boxed(body) => visit_lines(body, f),
        Block::Bibliography { title: Some(title) } => f(title),
        Block::References(items) => {
            for item in items {
                f(&mut item.body);
            }
        }
        _ => {}
    }
}

pub fn visit_inlines(body: &mut Inlines, f: &mut dyn FnMut(&mut Inlines)) {
    for inline in body.iter_mut() {
        match inline {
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
            | Inline::Jump { body: b, .. } => visit_inlines(b, f),
            Inline::Footnote { body, .. } => visit(body, f),
            Inline::Stack(lines) => lines.iter_mut().for_each(|l| visit_inlines(l, f)),
            _ => {}
        }
    }
    f(body);
}

/// Moves notes at the end of a link or of emphasis behind it, where all that
/// read a title page look for them.
pub fn free_notes(body: &mut Inlines) {
    let mut out = Inlines::new();
    for mut inline in std::mem::take(body) {
        let mut notes = Inlines::new();
        if let Inline::Strong(b)
        | Inline::Emph(b)
        | Inline::SmallCaps(b)
        | Inline::Underline(b)
        | Inline::Colored(_, b)
        | Inline::Highlight(_, b)
        | Inline::Link { body: b, .. } = &mut inline
        {
            while matches!(b.last(), Some(Inline::Footnote { .. })) {
                notes.extend(b.pop());
            }
            if b.is_empty() && !notes.is_empty() {
                out.extend(notes.into_iter().rev());
                continue;
            }
        }
        out.push(inline);
        out.extend(notes.into_iter().rev());
    }
    *body = out;
}

/// The words of a block, for finding out whether they are printed elsewhere.
pub fn block_text(block: &Block) -> String {
    let mut out = String::new();
    let mut copy = vec![block.clone()];
    visit_lines(&mut copy, &mut |body| {
        out.push_str(&plain(body));
        out.push(' ');
    });
    out
}

/// A text paragraph.
pub fn par(text: &str) -> Block {
    Block::Par(vec![Inline::Text(text.to_string())])
}

/// Everything a footnote says, on one line.
pub fn footnote_text(body: &[Block]) -> ir::Inlines {
    one_line(super::super::inline::flatten(body.to_vec()))
}
