//! Puts lost passages back into the model.

use std::ops::Range;

use super::compare::Text;
use super::{copies, extras, model, weight, Compared, Extra, Lost, Part, Printed, State};
use crate::ir::{Block, Inline, Inlines, Paper};

/// Where a passage belongs.
#[derive(Debug, PartialEq, Eq)]
enum Spot {
    /// A paragraph of its own behind a block: the way to that block,
    /// and how many display equations come between.
    Behind(Vec<(usize, usize)>, usize),
    /// A paragraph of the abstract, behind this one.
    Abstract(Vec<(usize, usize)>),
    /// In a line, behind so many of its letters and digits.
    Within { line: usize, letters: usize },
}

/// Puts back what the pages print and the model lacks, where its place is
/// clear. Says what it did in the warnings.
pub fn mend(paper: &mut Paper) {
    let printed = std::mem::take(&mut paper.printed);
    if !printed.pieces.is_empty() {
        mend_with(paper, &printed);
    }
    paper.printed = printed;
}

/// The model, line by line and word by word.
fn text_of(paper: &Paper) -> (Vec<model::Line>, Text) {
    let lines = model::lines(paper);
    let mut text = Text::default();
    for (at, line) in lines.iter().enumerate() {
        text.push(&line.text, at, false);
    }
    (lines, text)
}

/// Drops second copies of a paragraph, and tells about other words that the
/// pages do not print.
fn settle_extras(paper: &mut Paper, printed: &Printed) {
    // Every copy that goes may leave others in another place.
    for _ in 0..8 {
        let (lines, other) = text_of(paper);
        let compared = printed.compare(&other);
        let extras = extras(printed, &lines, &other, &compared);
        let copy = extras
            .iter()
            .filter(|e| e.repeated)
            .find_map(|e| copies::find(paper, &lines, &other, e));
        let Some(copy) = copy else {
            tell_extras(paper, &extras);
            return;
        };
        let title = copy.is_title();
        let dropped = copy.drop(paper);
        paper.warnings.push(format!(
            "This paragraph came out twice, but the paper prints it once; the second copy has \
             been dropped: “{}”.",
            start_of(&dropped)
        ));
        if title {
            copies::drop_title(paper);
        }
    }
}

fn start_of(text: &str) -> String {
    let start: String = text.chars().take(100).collect();
    let more = if start.len() < text.len() { "…" } else { "" };
    start + more
}

fn tell_extras(paper: &mut Paper, extras: &[Extra]) {
    for extra in extras.iter().rev() {
        let start = start_of(&extra.text);
        let warning = if !extra.repeated {
            format!(
                "These words are in the LaTeX, but the paper does not print them; please check \
                 whether they should be there: “{start}”."
            )
        // Longer ones are looked for in the finished LaTeX.
        } else if extra.text.split_whitespace().count() < super::repeats::PASSAGE {
            format!(
                "These words stand twice in the LaTeX, but once in the paper; please check them: \
                 “{start}”."
            )
        } else {
            continue;
        };
        paper.warnings.push(warning);
    }
}

fn mend_with(paper: &mut Paper, printed: &Printed) {
    settle_extras(paper, printed);
    let (lines, other) = text_of(paper);
    let compared = printed.compare(&other);
    let mut put = Vec::new();
    let mut seen: Vec<Range<usize>> = Vec::new();
    // From the end, so that places before stay as they are.
    for lost in printed.lost(&compared, true).iter().rev() {
        for range in paragraphs(printed, &compared, lost).into_iter().rev() {
            // Two losses in one paragraph.
            if seen.contains(&range) {
                continue;
            }
            seen.push(range.clone());
            let Some(spot) = spot(printed, &compared, &other, &lines, &range) else {
                continue;
            };
            let body = styled(printed, &compared.text, range.clone());
            let text = crate::lower::front::text::plain(&body);
            let first = &printed.pieces[compared.text.words[range.start].piece];
            let done = match &spot {
                Spot::Behind(path, skip) => {
                    let block = match first.part {
                        Part::Heading => heading(paper, body),
                        _ => Block::Par(body),
                    };
                    behind(&mut paper.body, path, *skip, block)
                }
                Spot::Abstract(path) => {
                    behind(&mut paper.front.abstract_, path, 0, Block::Par(body))
                }
                Spot::Within { line, letters } => within(paper, &lines[*line], *letters, body),
            };
            if done {
                put.push(text);
            }
        }
    }
    put.reverse();
    for text in put {
        paper.warnings.push(format!(
            "A passage that was lost while reading the paper has been put back as plain text; \
             please check it, formulas above all: “{text}”."
        ));
    }
}

/// The passage paragraph by paragraph, with the words around it that belong to
/// it but are found somewhere else by chance.
fn paragraphs(printed: &Printed, compared: &Compared, lost: &Lost) -> Vec<Range<usize>> {
    let Compared { text, states, .. } = compared;
    let free = |i: usize| !matches!(states[i], State::At(_));
    let unit = |i: usize| printed.unit(text, i);
    let mut out = Vec::new();
    let Range { start, end } = lost.words;
    let whole = (start == 0 || unit(start - 1) != unit(start)) && unit(end) != unit(end - 1);
    if whole && (start..end).all(|i| unit(i) == unit(start)) {
        out.push(start..end);
        return out;
    }
    let mut at = lost.words.start;
    while at < lost.words.end {
        let mut range = at..at + 1;
        while range.start > 0 && free(range.start - 1) && unit(range.start - 1) == unit(at) {
            range.start -= 1;
        }
        while range.end < states.len() && free(range.end) && unit(range.end) == unit(at) {
            range.end += 1;
        }
        at = range.end.max(at + 1);
        // Not the number of the next heading, nor a word that is there.
        let gone = |i: &usize| {
            matches!(states[*i], State::Lost | State::Elsewhere | State::Again)
                && weight(&text.words[*i].shown) > 0
        };
        if range.clone().any(|i| gone(&i)) {
            out.push(range);
        }
    }
    out
}

fn piece_of(text: &Text, word: usize) -> usize {
    text.words[word].piece
}

/// A heading like the ones around it, without the number it had.
fn heading(paper: &Paper, mut body: Inlines) -> Block {
    let level = paper.body.iter().find_map(|b| match b {
        Block::Heading { level, .. } => Some(*level),
        _ => None,
    });
    // The class decides how a heading looks.
    while let [Inline::Strong(_) | Inline::Emph(_)] = body.as_slice() {
        if let Some(Inline::Strong(b) | Inline::Emph(b)) = body.pop() {
            body = b;
        }
    }
    let mut numbered = false;
    if let Some(Inline::Text(t)) = body.first_mut() {
        if let Some((number, rest)) = t.split_once(char::is_whitespace) {
            numbered = weight(number) == 0
                && number.ends_with(|c: char| c == '.' || c == ')' || c.is_ascii_digit());
            if numbered {
                *t = rest.trim_start().to_string();
            }
        }
    }
    Block::Heading {
        level: level.unwrap_or(1),
        body,
        label: None,
        numbered,
        count: Vec::new(),
    }
}

fn spot(
    printed: &Printed,
    compared: &Compared,
    other: &Text,
    lines: &[model::Line],
    range: &Range<usize>,
) -> Option<Spot> {
    let Compared { text, states, .. } = compared;
    let piece = |i: usize| &printed.pieces[text.words[i].piece];
    let first = piece(range.start);
    if first.part == Part::Code || range.clone().any(|i| piece(i).flow != first.flow) {
        return None;
    }
    // A formula or a reference that is lost, too, cannot be told from here.
    let near = |i: &usize| piece(*i).flow == first.flow;
    let at = |i: usize| match states[i] {
        State::At(place) => Some((i, place)),
        _ => None,
    };
    let left = (0..range.start).rev().filter(near).find_map(at);
    let right = (range.end..states.len()).filter(near).find_map(at);
    let between = piece_of(text, left?.0)..piece_of(text, range.start);
    let skip = printed
        .displays
        .iter()
        .filter(|d| (between.start + 1..=between.end).contains(*d));
    let skip = skip.count();
    let line = |place: usize| other.words[other.of[place]].piece;
    let (from, before) = left?;
    let above = line(before);
    // Of the title page, only the abstract has a place of its own.
    let abstract_ = lines[above].place == model::Where::Front && !lines[above].path.is_empty();
    if lines[above].place != model::Where::Body && !abstract_ || lines[above].soft {
        return None;
    }
    let unit = |i: usize| printed.unit(text, i);
    // Letters of a line up to the end of a word of it.
    let offset = |place: usize| {
        let word = &other.words[other.of[place]];
        let start = other.words.iter().find(|w| w.piece == word.piece);
        word.at.end - start.map_or(0, |w| w.at.start)
    };
    let below = right.map(|(i, place)| (i, line(place)));
    if unit(from) == unit(range.start) {
        // The words go on in the same line, or that was its end.
        let follows = below.is_none_or(|(_, l)| l >= above);
        return (from + 1 == range.start && follows).then(|| Spot::Within {
            line: above,
            letters: offset(before),
        });
    }
    if abstract_ {
        // Not key words or an address, which have places of their own.
        let words: Vec<&str> = text.words[range.clone()]
            .iter()
            .map(|w| w.shown.as_str())
            .collect();
        let path = &lines[above].path;
        let prose = weight(&words.join(" ")) >= 12 && first.part == Part::Text;
        return (prose && path.len() == 1).then(|| Spot::Abstract(path.clone()));
    }
    let Some((_, below)) = below else {
        // The last words of the paper.
        let path = &lines[above].path;
        return (first.flow == 0 && path.len() == 1).then(|| Spot::Behind(path.clone(), skip));
    };
    if lines[below].place != model::Where::Body || below <= above {
        return None;
    }
    let (a, b) = (&lines[above].path, &lines[below].path);
    let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (x, y) = (a.get(same)?, b.get(same)?);
    // Between two blocks of one list, with at most a figure between them.
    (x.0 == y.0 && x.0 != model::NOTE && y.1 > x.1 && y.1 - x.1 <= 3 + skip)
        .then(|| Spot::Behind(a[..=same].to_vec(), skip))
}

/// The words with the look they have on the page, and the formulas and
/// references among them.
pub(super) fn styled(printed: &Printed, text: &Text, range: Range<usize>) -> Inlines {
    let piece = |word: usize| text.words[word].piece;
    let (mut from, mut to) = (piece(range.start), piece(range.end - 1) + 1);
    let unit = printed.pieces[from].unit;
    let made = |i: usize| {
        let piece = &printed.pieces[i];
        piece.part == Part::Made && piece.unit == unit
    };
    let mut cut = 0;
    // The words before are there, in the same piece.
    if range.start > 0 && piece(range.start - 1) == from {
        cut = printed.pieces[from]
            .text
            .find(text.words[range.start].shown.as_str())
            .unwrap_or(0);
    } else {
        while from > 0 && made(from - 1) {
            from -= 1;
        }
    }
    let mut end = usize::MAX;
    if range.end < text.words.len() && piece(range.end) == to - 1 {
        let last = &printed.pieces[to - 1].text;
        end = last
            .rfind(text.words[range.end].shown.as_str())
            .unwrap_or(last.len());
    } else {
        while to < printed.pieces.len() && made(to) {
            to += 1;
        }
    }
    let mut runs: Vec<(Look, String)> = Vec::new();
    let mut last: Option<&super::Piece> = None;
    for (i, piece) in printed.pieces.iter().enumerate().take(to).skip(from) {
        if !(piece.part.is_text() || piece.part == Part::Made) {
            continue;
        }
        let start = if i == from { cut } else { 0 };
        let end = if i + 1 == to {
            end.min(piece.text.len())
        } else {
            piece.text.len()
        };
        let Some(shown) = piece.text.get(start..end) else {
            continue;
        };
        // A formula that is known in LaTeX.
        let formula = printed
            .formula(i)
            .filter(|f| from <= f.pieces.start && f.pieces.end <= to)
            .and_then(|f| Some((f.pieces.start, f.tex.as_ref()?)));
        let look = match formula {
            Some(_) => Look::Formula,
            None => Look::Words(piece.bold, piece.italic && piece.part.is_text()),
        };
        let broken = last.is_some_and(|l| l.text.ends_with('\u{ad}'));
        let level = last.is_some_and(|l| (l.y - piece.y).abs() < l.size * 0.6);
        let gap = last.map_or(0.0, |l| piece.x.start - l.x.end);
        let apart = !broken && last.is_some() && !(level && gap < piece.size * 0.12);
        if let Some((start, tex)) = formula {
            if i == start || i == from {
                if let Some((_, run)) = runs.last_mut().filter(|_| apart) {
                    if !run.ends_with(char::is_whitespace) {
                        run.push(' ');
                    }
                }
                runs.push((look, tex.clone()));
            }
            last = Some(piece);
            continue;
        }
        if !runs.last().is_some_and(|r| r.0 == look) {
            runs.push((look, String::new()));
        }
        if let Some((_, run)) = runs.last_mut() {
            if apart && !run.ends_with(char::is_whitespace) {
                run.push(' ');
            }
            run.push_str(&shown.replace('\u{ad}', ""));
        }
        last = Some(piece);
    }
    let count = runs.len();
    runs.into_iter()
        .enumerate()
        .map(|(i, (look, run))| {
            let Look::Words(bold, italic) = look else {
                return Inline::Math(run);
            };
            let run: String = if count == 1 {
                run.trim().to_string()
            } else if i == 0 {
                run.trim_start().to_string()
            } else {
                run
            };
            let mut out = Inline::Text(run);
            if italic {
                out = Inline::Emph(vec![out]);
            }
            if bold {
                out = Inline::Strong(vec![out]);
            }
            out
        })
        .collect()
}

/// How a run of words is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    /// Bold, and italic.
    Words(bool, bool),
    Formula,
}

fn list_at<'a>(body: &'a mut Vec<Block>, path: &[(usize, usize)]) -> Option<&'a mut Vec<Block>> {
    let mut list = body;
    for pair in path.windows(2) {
        let block = list.get_mut(pair[0].1)?;
        list = model::children(block).into_iter().nth(pair[1].0)?;
    }
    Some(list)
}

fn behind(body: &mut Vec<Block>, path: &[(usize, usize)], skip: usize, block: Block) -> bool {
    let Some(mut at) = path.last().map(|p| p.1 + 1) else {
        return false;
    };
    match list_at(body, path).filter(|list| at <= list.len()) {
        Some(list) => {
            for _ in 0..skip {
                let next = list[at..].iter().take(3);
                match next
                    .map(|b| matches!(b, Block::Equation(_)))
                    .position(|e| e)
                {
                    Some(i) => at += i + 1,
                    None => break,
                }
            }
            list.insert(at, block);
            true
        }
        None => false,
    }
}

/// Only into paragraphs, whose lines are what they say.
fn within(paper: &mut Paper, line: &model::Line, letters: usize, words: Inlines) -> bool {
    let Some(&(_, at)) = line.path.last() else {
        return false;
    };
    let body = match line.place {
        model::Where::Front => &mut paper.front.abstract_,
        _ => &mut paper.body,
    };
    let list = list_at(body, &line.path);
    let Some(Block::Par(body)) = list.and_then(|l| l.get_mut(at)) else {
        return false;
    };
    let mut left = letters;
    let mut words = Some(words);
    insert(body, &mut left, &mut words);
    words.is_none()
}

/// Puts the words behind the given number of letters.
fn insert(body: &mut Inlines, left: &mut usize, words: &mut Option<Inlines>) {
    let mut at = 0;
    while at < body.len() && words.is_some() {
        let mut cut = None;
        match &mut body[at] {
            Inline::Text(t) => {
                for (i, c) in t.char_indices() {
                    if *left == 0 && c.is_whitespace() {
                        cut = Some(i);
                        break;
                    }
                    *left = left.saturating_sub(count(c));
                }
            }
            Inline::Code(t) => *left = left.saturating_sub(t.chars().map(count).sum()),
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
            | Inline::Jump { body: b, .. } => insert(b, left, words),
            _ => {}
        }
        if let (Some(cut), Inline::Text(t)) = (cut, &mut body[at]) {
            let rest = t.split_off(cut);
            let mut more = words.take().unwrap_or_default();
            more.insert(0, Inline::Text(" ".into()));
            more.push(Inline::Text(rest));
            body.splice(at + 1..at + 1, more);
            return;
        }
        at += 1;
    }
}

/// Letters that a character stands for, as they are counted in [`Text`].
fn count(c: char) -> usize {
    super::compare::letters(&c.to_string()).count()
}
