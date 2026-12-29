//! What the lines of pseudocode do.
//!
//! Packages print an algorithm as words in bold and indents. The keywords and
//! the indents say where a loop starts and where it ends, so that it can be
//! written with the commands of LaTeX. Where they do not agree, all lines stay
//! as they are.

use super::front::text::{plain, visit};
use crate::ir::{Algorithm, AlgorithmLine, Block, Inline, Inlines, Loop, Step};

/// Reads the steps of all algorithms in a paper.
pub fn settle(parts: &mut [&mut Vec<Block>]) {
    let mut found = false;
    for blocks in parts.iter_mut() {
        algorithms(blocks, &mut |_| found = true);
    }
    if !found {
        return;
    }
    // Where the text speaks of line 4, line 4 has to stay that.
    let mut cited = false;
    for blocks in parts.iter_mut() {
        visit(blocks, &mut |body| cited |= cites_line(&plain(body)));
    }
    for blocks in parts.iter_mut() {
        algorithms(blocks, &mut |algorithm| {
            let lines = std::mem::take(&mut algorithm.lines);
            algorithm.lines = read(lines, cited && algorithm.line_numbers);
        });
    }
}

fn algorithms(blocks: &mut [Block], f: &mut dyn FnMut(&mut Algorithm)) {
    for block in blocks {
        match block {
            Block::Algorithm(algorithm) => f(algorithm),
            Block::Align(_, inner) | Block::Boxed(inner) => algorithms(inner, f),
            Block::Figure(figure) => {
                algorithms(&mut figure.body, f);
                for panel in &mut figure.panels {
                    algorithms(&mut panel.body, f);
                }
            }
            Block::Grid(grid) => {
                for cell in &mut grid.cells {
                    algorithms(&mut cell.body, f);
                }
            }
            _ => {}
        }
    }
}

/// See [`crate::ir::Paper::counts_notes`].
pub fn notes(paper: &mut crate::ir::Paper) {
    const NOTE: &[&str] = &[
        "note",
        "notes",
        "footnote",
        "footnotes",
        "fn",
        "fn.",
        "n.",
        "nn.",
        "fußnote",
        "fußnoten",
        "anm.",
        "nota",
        "notas",
        "note de bas de page",
    ];
    let mut counts = false;
    visit(&mut paper.body, &mut |body| {
        counts |= cites(&plain(body), NOTE);
    });
    paper.counts_notes = counts;
}

/// "line 4", "Lines 3–5".
fn cites_line(text: &str) -> bool {
    cites(text, &["line", "lines", "zeile", "zeilen"])
}

fn cites(text: &str, words: &[&str]) -> bool {
    let text = text.to_lowercase();
    words.iter().any(|word| {
        text.match_indices(word).any(|(at, _)| {
            let before = text[..at].chars().next_back();
            let rest = text[at + word.len()..].trim_start_matches([' ', '\u{a0}']);
            rest.len() < text.len() - at - word.len()
                && before.is_none_or(|c| !c.is_alphanumeric())
                && rest.starts_with(|c: char| c.is_ascii_digit())
        })
    })
}

fn read(lines: Vec<AlgorithmLine>, fixed: bool) -> Vec<AlgorithmLine> {
    let mut lines: Vec<_> = lines.into_iter().map(comment).collect();
    if !fixed {
        lines = join_comments(lines);
    }
    in_and_out(&mut lines, fixed);
    let seen: Vec<Seen> = lines.iter().map(see).collect();
    match nest(&lines, &seen) {
        Some(nested) => nested,
        None => {
            for (line, seen) in lines.iter_mut().zip(seen) {
                if let Seen::Return(rest) = seen {
                    (line.step, line.body) = (Step::Return, rest);
                }
            }
            lines
        }
    }
}

/// A comment at the margin on a line of its own belongs to the line before.
fn join_comments(lines: Vec<AlgorithmLine>) -> Vec<AlgorithmLine> {
    let mut out: Vec<AlgorithmLine> = Vec::with_capacity(lines.len());
    for line in lines {
        match out.last_mut() {
            Some(last) if line.body.is_empty() && line.aside.is_some() && last.aside.is_none() => {
                last.aside = line.aside;
            }
            _ => out.push(line),
        }
    }
    out
}

/// Takes the comment off a line, and the sign in front of it.
fn comment(mut line: AlgorithmLine) -> AlgorithmLine {
    if line.aside.is_none() && !line.body.is_empty() {
        for i in 0..line.body.len() {
            // A line that is only a comment stays where it is.
            if let Some(at) = sign(&line.body[i], i == 0) {
                let mut rest = line.body.split_off(i);
                if let (Inline::Text(text), true) = (&mut rest[0], at > 0) {
                    line.body.push(Inline::Text(text[..at].to_string()));
                    *text = text[at..].to_string();
                }
                line.aside = Some(rest);
                line.body = super::inline::tidy(line.body);
                break;
            }
        }
    }
    line.aside = line.aside.map(bare_comment).filter(|a| !a.is_empty());
    line
}

const SIGNS: &[char] = &['▷', '▹', '⊳', '►', '▸', '▶', '▻'];

fn is_sign(tex: &str) -> bool {
    // A gray sign is wrapped in commands.
    let bare = tex.split(['{', '}']).map(str::trim);
    let mut bare = bare.filter(|part| {
        let look = [
            "\\mathbin",
            "\\mathrel",
            "\\mathord",
            "\\textcolor",
            "\\color",
        ];
        !part.is_empty()
            && !look.iter().any(|l| part.starts_with(l))
            && !(part.len() == 6 && part.chars().all(|c| c.is_ascii_hexdigit()))
            && !(part.starts_with("text") && part.chars().all(char::is_alphanumeric))
    });
    let signs = [
        "\\triangleright",
        "\\rhd",
        "\\vartriangleright",
        "\\blacktriangleright",
    ];
    bare.next().is_some_and(|part| signs.contains(&part)) && bare.next().is_none()
}

/// Where a comment starts in `inline`.
fn sign(inline: &Inline, first: bool) -> Option<usize> {
    match inline {
        Inline::Math(tex) if !first && is_sign(tex) => Some(0),
        Inline::Text(text) => {
            let slashes = text.match_indices("//").map(|(at, _)| at);
            let slashes = slashes.filter(|at| match text[..*at].chars().next_back() {
                Some(before) => before.is_whitespace(),
                None => true,
            });
            let at = slashes.chain(text.find(SIGNS)).min()?;
            (!first || !text[..at].trim().is_empty()).then_some(at)
        }
        Inline::Emph(b) | Inline::Colored(_, b) if !first => {
            (sign(b.first()?, false) == Some(0)).then_some(0)
        }
        _ => None,
    }
}

/// A comment without its sign and its style: the package has its own.
fn bare_comment(mut body: Inlines) -> Inlines {
    loop {
        body = super::inline::tidy(body);
        match body.as_mut_slice() {
            [Inline::Emph(inner) | Inline::Colored(_, inner)] => body = std::mem::take(inner),
            [Inline::Math(tex), ..] if is_sign(tex) => {
                body.remove(0);
            }
            // The color ends at a formula and starts again.
            [Inline::Emph(inner) | Inline::Colored(_, inner), ..] => {
                *inner = bare_comment(std::mem::take(inner));
                if !inner.is_empty() {
                    break;
                }
                body.remove(0);
            }
            [Inline::Text(text), ..] => {
                let rest = text.trim_start();
                let rest = ["//", "/*", "#", "%"]
                    .iter()
                    .find_map(|s| rest.strip_prefix(s))
                    .or_else(|| rest.strip_prefix(SIGNS));
                let Some(rest) = rest else { break };
                *text = rest.trim_start().to_string();
            }
            _ => break,
        }
    }
    if let Some(Inline::Text(text)) = body.last_mut() {
        if let Some(rest) = text.trim_end().strip_suffix("*/") {
            *text = rest.trim_end().to_string();
        }
    }
    body
}

/// Reads the lines before the first step that say what goes in and out.
fn in_and_out(lines: &mut [AlgorithmLine], fixed: bool) {
    let mut words: (Option<String>, Option<String>) = (None, None);
    for line in lines {
        let Some((lead, bold)) = lead(&line.body) else {
            // More of the same.
            if line.numbered || words == (None, None) {
                break;
            }
            continue;
        };
        let word: String = lead.chars().take_while(|c| c.is_alphabetic()).collect();
        let after = lead[word.len()..].trim_start();
        let lower = word.to_lowercase();
        let input = ["input", "inputs", "require", "requires", "data", "given"];
        let output = [
            "output", "outputs", "ensure", "ensures", "result", "returns",
        ];
        let slot = if input.contains(&lower.as_str()) {
            &mut words.0
        } else if output.contains(&lower.as_str()) {
            &mut words.1
        } else if line.numbered || words == (None, None) {
            break;
        } else {
            continue;
        };
        let colon = after.starts_with(':');
        let same = slot.as_ref().is_none_or(|w| w.eq_ignore_ascii_case(&word));
        if !(bold || colon) || !same || fixed && line.numbered {
            break;
        }
        let mut first = word.chars();
        let word: String = first
            .next()
            .into_iter()
            .flat_map(char::to_uppercase)
            .chain(first)
            .collect();
        *slot = Some(word.clone());
        let mut body = after_lead(&line.body, word.len());
        if let Some(Inline::Text(text)) = body.first_mut() {
            *text = text.trim_start_matches([':', ' ']).to_string();
        }
        line.body = super::inline::tidy(body);
        line.step = match input.contains(&lower.as_str()) {
            true => Step::Input(word),
            false => Step::Output(word),
        };
        line.depth = 0;
    }
}

/// A line as its keywords have it.
#[derive(Debug, Clone)]
enum Seen {
    Plain,
    Open(Loop, Inlines),
    Routine(Loop, Inlines, Inlines),
    ElseIf(Inlines),
    Else(Inlines),
    Until(Inlines),
    Return(Inlines),
    /// Of what, when it says so.
    End(Option<Loop>),
}

fn see(line: &AlgorithmLine) -> Seen {
    if !matches!(line.step, Step::Plain) {
        return Seen::Plain;
    }
    let all = plain(&line.body).to_lowercase();
    let all = all.trim().trim_end_matches([';', '.', ':']);
    let end = match all.replace([' ', '\u{a0}'], "").as_str() {
        "end" => Some(None),
        "endfor" | "endforeach" | "endforall" => Some(Some(Loop::For)),
        "endwhile" => Some(Some(Loop::While)),
        "endif" | "fi" => Some(Some(Loop::If)),
        "endloop" => Some(Some(Loop::Endless)),
        "endprocedure" => Some(Some(Loop::Procedure)),
        "endfunction" => Some(Some(Loop::Function)),
        _ => None,
    };
    if let (Some(end), true) = (end, math(&line.body).is_empty()) {
        return Seen::End(end);
    }
    let Some((lead, bold)) = lead(&line.body) else {
        return Seen::Plain;
    };
    // Longer ones first.
    let words = [
        "else if",
        "elseif",
        "elsif",
        "elif",
        "else",
        "for all",
        "forall",
        "foreach",
        "for",
        "while",
        "loop",
        "repeat",
        "until",
        "if",
        "procedure",
        "function",
        "return",
    ];
    let lower = lead.to_lowercase();
    let word = words.into_iter().find(|w| {
        lower
            .strip_prefix(w)
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric()))
    });
    let Some(word) = word else {
        return Seen::Plain;
    };
    let rest = super::inline::tidy(after_lead(&line.body, word.len()));
    let (body, closed) = without_end(rest.clone());
    // Plain words can be prose: "if" needs its "then".
    let sure = bold || closed;
    match word {
        "return" => Seen::Return(rest),
        "else" if bold || body.is_empty() => Seen::Else(body),
        "loop" if bold || body.is_empty() => Seen::Open(Loop::Endless, body),
        "repeat" if body.is_empty() => Seen::Open(Loop::Repeat, body),
        "until" => Seen::Until(rest),
        _ if !sure || body.is_empty() => Seen::Plain,
        // "if a then b" is a step of its own.
        _ if goes_on(&body) => Seen::Plain,
        "else if" | "elseif" | "elsif" | "elif" => Seen::ElseIf(body),
        "if" => Seen::Open(Loop::If, body),
        "while" => Seen::Open(Loop::While, body),
        "for" => Seen::Open(Loop::For, body),
        "for all" | "forall" => Seen::Open(Loop::ForAll, body),
        "foreach" => {
            let mut each = vec![Inline::Text("each ".into())];
            each.extend(body);
            Seen::Open(Loop::For, super::inline::tidy(each))
        }
        "procedure" | "function" if bold => {
            let of = match word {
                "function" => Loop::Function,
                _ => Loop::Procedure,
            };
            match signature(body) {
                Some((name, args)) => Seen::Routine(of, name, args),
                None => Seen::Plain,
            }
        }
        _ => Seen::Plain,
    }
}

/// The words at the start of a line, and whether they are set off by style.
fn lead(body: &[Inline]) -> Option<(String, bool)> {
    let mut out = String::new();
    for inline in body {
        match styled(inline) {
            Some(text) => out.push_str(&text),
            None => match inline {
                Inline::Text(t) if t.trim().is_empty() && !out.is_empty() => out.push(' '),
                Inline::NoBreakSpace if !out.is_empty() => out.push(' '),
                Inline::Text(t) if out.is_empty() => return Some((t.clone(), false)),
                Inline::Text(t) => {
                    // The colon of "**Input**: x".
                    out.push_str(&t[..t.len() - t.trim_start_matches([':', ' ']).len()]);
                    break;
                }
                _ => break,
            },
        }
    }
    (!out.is_empty()).then_some((out, true))
}

/// The text of a run in bold or italics.
fn styled(inline: &Inline) -> Option<String> {
    match inline {
        Inline::Strong(b) | Inline::Emph(b) | Inline::Colored(_, b) | Inline::Underline(b) => b
            .iter()
            .map(|i| match i {
                Inline::Text(t) => Some(t.clone()),
                Inline::NoBreakSpace => Some(" ".into()),
                other => styled(other),
            })
            .collect(),
        _ => None,
    }
}

/// `body` without its first `len` bytes; the rest of a keyword's run is plain.
fn after_lead(body: &[Inline], mut len: usize) -> Inlines {
    let mut out = Vec::new();
    for inline in body {
        if len == 0 {
            out.push(inline.clone());
            continue;
        }
        let text = match inline {
            Inline::Text(t) => t.clone(),
            Inline::NoBreakSpace => " ".into(),
            other => styled(other).unwrap_or_default(),
        };
        // White space between runs counts once.
        let text = match inline {
            Inline::Text(t) if t.trim().is_empty() => " ".into(),
            _ => text,
        };
        let cut = len.min(text.len());
        len -= cut;
        if cut < text.len() {
            out.push(Inline::Text(
                text.get(cut..).unwrap_or_default().to_string(),
            ));
        }
    }
    out
}

/// Takes `do`, `then` or a colon off the end.
fn without_end(mut body: Inlines) -> (Inlines, bool) {
    let mut found = false;
    loop {
        body = super::inline::tidy(body);
        let Some(last) = body.last_mut() else { break };
        if let Some(text) = styled(last) {
            let word = text.trim().trim_end_matches(':').trim_end().to_lowercase();
            if !["do", "then", ""].contains(&word.as_str()) {
                break;
            }
            body.pop();
            found = true;
            continue;
        }
        let Inline::Text(text) = last else { break };
        let trimmed = text.trim_end();
        let rest = trimmed.strip_suffix(':').or_else(|| {
            ["do", "then"].iter().find_map(|w| {
                let rest = trimmed.strip_suffix(w)?;
                (rest.is_empty() || rest.ends_with([' ', '\u{a0}'])).then_some(rest)
            })
        });
        let Some(rest) = rest else { break };
        *text = rest.to_string();
        found = true;
    }
    (body, found)
}

/// Whether a `then` or `do` stands before the end.
fn goes_on(body: &[Inline]) -> bool {
    body.iter().any(|i| {
        let bold = styled(i).is_some_and(|t| ["do", "then"].contains(&t.trim()));
        bold || matches!(i, Inline::Text(t) if t.split([' ', '\u{a0}']).any(|w| w == "then"))
    })
}

/// Name and arguments of `Pour(v, x)`.
fn signature(body: Inlines) -> Option<(Inlines, Inlines)> {
    let mut name = Vec::new();
    let mut args = Vec::new();
    let mut inside = false;
    for inline in body {
        match inline {
            Inline::Text(text) if !inside => match text.split_once('(') {
                Some((before, after)) => {
                    name.push(Inline::Text(before.to_string()));
                    args.push(Inline::Text(after.to_string()));
                    inside = true;
                }
                None => name.push(Inline::Text(text)),
            },
            Inline::Math(tex) if !inside => {
                let inner = tex.trim().strip_prefix('(')?;
                inside = true;
                args.push(Inline::Math(inner.to_string()));
            }
            Inline::SmallCaps(inner) if !inside => name.extend(inner),
            other if inside => args.push(other),
            other => name.push(other),
        }
    }
    let name = super::inline::tidy(name);
    if inside {
        args = super::inline::tidy(args);
        match args.last_mut()? {
            Inline::Text(t) | Inline::Math(t) => {
                *t = t.trim_end().strip_suffix(')')?.trim_end().to_string();
            }
            _ => return None,
        }
        // The brackets have to be a pair.
        let shape: String = plain(&args) + &math(&args);
        let mut open = 0i32;
        for c in shape.chars() {
            open += i32::from(c == '(') - i32::from(c == ')');
            if open < 0 {
                return None;
            }
        }
        args.retain(|i| !matches!(i, Inline::Text(t) | Inline::Math(t) if t.is_empty()));
    }
    (!name.is_empty() && plain(&name).chars().count() < 60).then_some((name, args))
}

fn math(body: &[Inline]) -> String {
    let tex = body.iter().filter_map(|i| match i {
        Inline::Math(tex) => Some(tex.as_str()),
        _ => None,
    });
    tex.collect()
}

struct Open {
    of: Loop,
    depth: usize,
    /// It has a line that ends it.
    shown: bool,
    /// Depth of the lines inside, once there is one.
    inner: Option<usize>,
}

/// The lines with their blocks opened and closed. `None` when the keywords
/// and the indents do not agree.
fn nest(lines: &[AlgorithmLine], seen: &[Seen]) -> Option<Vec<AlgorithmLine>> {
    let family = |of: Loop| if of == Loop::ForAll { Loop::For } else { of };
    let deeper = |i: usize| {
        lines
            .get(i + 1)
            .is_some_and(|next| next.depth > lines[i].depth)
    };
    let ends = |of: Option<Loop>| {
        let hit = |s: &&Seen| matches!(s, Seen::End(end) if *end == of);
        seen.iter().filter(hit).count()
    };
    let opened = |of: Loop| {
        let hit =
            |s: &&Seen| matches!(s, Seen::Open(o, _) | Seen::Routine(o, ..) if family(*o) == of);
        seen.iter().filter(hit).count()
    };
    let kinds = [
        Loop::For,
        Loop::While,
        Loop::Endless,
        Loop::If,
        Loop::Procedure,
        Loop::Function,
    ];
    let mut shown = Vec::new();
    if ends(None) > 0 {
        let all: usize = kinds.iter().map(|k| opened(*k)).sum();
        if ends(None) + kinds.iter().map(|k| ends(Some(*k))).sum::<usize>() != all {
            return None;
        }
        shown.extend(kinds);
    } else {
        for kind in kinds {
            match (ends(Some(kind)), opened(kind)) {
                (0, _) => {}
                (a, b) if a == b => shown.push(kind),
                _ => return None,
            }
        }
    }
    let untils = seen.iter().filter(|s| matches!(s, Seen::Until(_))).count();
    let repeats = untils == opened(Loop::Repeat);

    let mut out: Vec<AlgorithmLine> = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    let mut outer: Option<usize> = None;
    let close = |of: Loop, shown: bool| AlgorithmLine {
        step: Step::Close { of, shown },
        numbered: shown,
        ..AlgorithmLine::default()
    };
    for (i, (line, seen)) in lines.iter().zip(seen).enumerate() {
        if matches!(line.step, Step::Input(_) | Step::Output(_)) {
            out.push(line.clone());
            continue;
        }
        let depth = line.depth;
        // Blocks without a line at their end stop where the indent does.
        while let Some(top) = stack.last() {
            if depth > top.depth {
                break;
            }
            let goes_on = depth == top.depth
                && match seen {
                    Seen::Else(_) | Seen::ElseIf(_) => top.of == Loop::If,
                    Seen::Until(_) => top.of == Loop::Repeat,
                    _ => false,
                };
            if top.shown || goes_on {
                if depth < top.depth {
                    return None;
                }
                break;
            }
            if top.of == Loop::Repeat {
                return None;
            }
            out.push(close(top.of, false));
            stack.pop();
        }
        if let Seen::End(of) = seen {
            let top = stack.pop()?;
            if !top.shown || of.is_some_and(|of| of != family(top.of)) {
                return None;
            }
            out.push(AlgorithmLine {
                aside: line.aside.clone(),
                ..close(top.of, true)
            });
            continue;
        }
        let mut new = AlgorithmLine {
            depth: 0,
            ..line.clone()
        };
        let top = stack.last_mut();
        let on = |of: Loop| {
            top.as_ref()
                .is_some_and(|top| top.of == of && top.depth == depth)
        };
        let step = match seen {
            Seen::Else(rest) if on(Loop::If) => Some((Step::Else, rest)),
            Seen::ElseIf(rest) if on(Loop::If) => Some((Step::ElseIf, rest)),
            Seen::Until(rest) if repeats && on(Loop::Repeat) => Some((Step::Until, rest)),
            _ => None,
        };
        if let Some((step, rest)) = step {
            if matches!(step, Step::Until) {
                stack.pop();
            } else if let Some(top) = top {
                top.inner = None;
            }
            (new.step, new.body) = (step, rest.clone());
            out.push(new);
            continue;
        }
        let inner = match top {
            Some(top) => top.inner.get_or_insert(depth),
            None => outer.get_or_insert(depth),
        };
        let extra = depth.saturating_sub(*inner);
        let block = |of: Loop| {
            let shown = shown.contains(&family(of));
            let whole = shown || deeper(i);
            let fits = of != Loop::Repeat || repeats;
            (whole && fits).then_some(shown)
        };
        let opens = match seen {
            Seen::Open(of, rest) => block(*of).map(|shown| (*of, shown, Step::Open(*of), rest)),
            Seen::Routine(of, name, args) => {
                block(*of).map(|shown| (*of, shown, Step::Routine(*of, name.clone()), args))
            }
            _ => None,
        };
        if let Some((of, shown, step, rest)) = opens {
            // The commands of a block cannot be moved to the right.
            if extra > 0 {
                return None;
            }
            (new.step, new.body) = (step, rest.clone());
            stack.push(Open {
                of,
                depth,
                shown,
                inner: None,
            });
        } else {
            new.depth = extra;
            if let Seen::Return(rest) = seen {
                (new.step, new.body) = (Step::Return, rest.clone());
            }
        }
        out.push(new);
    }
    while let Some(top) = stack.pop() {
        if top.shown || top.of == Loop::Repeat {
            return None;
        }
        out.push(close(top.of, false));
    }
    Some(out)
}
