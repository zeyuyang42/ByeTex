//! Captions that the author typed and numbered by hand, and the places in the
//! text that name a figure or table by its number.

use std::collections::{HashMap, HashSet};

use super::bib::everywhere;
use super::block::count_of;
use super::front::text;
use super::headings::next_in_list;
use super::theorem::slice;
use crate::ir::{self, Block, Figure, FigureKind, Inline, Inlines, Ref, RefTarget};

const FIGURE: &[&str] = &[
    "figure",
    "figures",
    "fig.",
    "figs.",
    "fig",
    "abbildung",
    "abbildungen",
    "abb.",
    "figura",
    "figuras",
    "figure",
    "рисунок",
    "рис.",
    "рисунке",
];
const TABLE: &[&str] = &[
    "table",
    "tables",
    "tab.",
    "tabelle",
    "tabellen",
    "tableau",
    "tableaux",
    "tabla",
    "tablas",
    "tabela",
    "tabelas",
    "tabella",
    "tabelle",
    "таблица",
    "таблице",
    "табл.",
];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Sort {
    Figure,
    Table,
}

impl Sort {
    fn of(kind: &FigureKind) -> Option<Self> {
        match kind {
            FigureKind::Image => Some(Self::Figure),
            FigureKind::Table => Some(Self::Table),
            _ => None,
        }
    }

    fn named(word: &str) -> Option<Self> {
        let word = word.to_lowercase();
        if FIGURE.contains(&word.as_str()) {
            Some(Self::Figure)
        } else {
            TABLE.contains(&word.as_str()).then_some(Self::Table)
        }
    }

    fn kind(self) -> FigureKind {
        match self {
            Self::Figure => FigureKind::Image,
            Self::Table => FigureKind::Table,
        }
    }
}

/// `printed`: the numbers of the figures in the author's PDF by their captions.
pub fn finish(paper: &mut ir::Paper, printed: &HashMap<String, String>) {
    notes_inside(&mut paper.body);
    let failed = captions(&mut paper.body);
    notes(&mut paper.body);
    link(paper, printed, &failed);
    sides(paper);
}

const LEFT: &[&str] = &[
    "left",
    "links",
    "linke",
    "linken",
    "linkes",
    "gauche",
    "izquierda",
    "izquierdo",
    "esquerda",
    "esquerdo",
    "sinistra",
    "vänster",
    "venstre",
    "lewy",
    "lewej",
    "lewo",
    "слева",
    "левый",
    "левая",
    "sol",
    "solda",
    "soldaki",
    "bal",
    "balra",
];
const RIGHT: &[&str] = &[
    "right",
    "rechts",
    "rechte",
    "rechten",
    "rechtes",
    "droite",
    "derecha",
    "derecho",
    "direita",
    "direito",
    "destra",
    "höger",
    "høyre",
    "højre",
    "prawy",
    "prawej",
    "prawo",
    "справа",
    "правый",
    "правая",
    "sağ",
    "sağda",
    "sağdaki",
    "jobb",
    "jobbra",
];

/// Finds the figures whose pictures are told apart by their side.
fn sides(paper: &mut ir::Paper) {
    fn says(text: &str, words: &[&str]) -> bool {
        let text = text.to_lowercase();
        let mut all = text.split(|c: char| !c.is_alphanumeric());
        // Chinese and Japanese do not part their words.
        let sign = if words == LEFT { '左' } else { '右' };
        all.any(|w| words.contains(&w)) || text.contains(sign)
    }
    // `(@fig, left)`, "on the left of @fig".
    let mut near: HashSet<String> = HashSet::new();
    text::visit(&mut paper.body, &mut |line| {
        for (i, inline) in line.iter().enumerate() {
            let Inline::Ref(r) = inline else { continue };
            let before = match i.checked_sub(1).map(|i| &line[i]) {
                Some(Inline::Text(t)) => {
                    let part: Vec<char> = t.chars().rev().take(30).collect();
                    part.into_iter().rev().collect()
                }
                _ => String::new(),
            };
            let after: String = match line.get(i + 1) {
                Some(Inline::Text(t)) => t.chars().take(30).collect(),
                _ => String::new(),
            };
            let around = format!("{before} | {after}");
            if says(&around, LEFT) || says(&around, RIGHT) {
                near.insert(r.label.clone());
            }
        }
    });
    let sided = |f: &Figure| {
        let caption = f
            .caption
            .as_ref()
            .map(|c| text::plain(c))
            .unwrap_or_default();
        says(&caption, LEFT) && says(&caption, RIGHT)
            || f.label.as_ref().is_some_and(|l| near.contains(l))
    };
    for block in &mut paper.body {
        if let Block::Figure(figure) = block {
            figure.sided = figure.panels.len() > 1 && sided(figure);
        }
    }
}

/// Words that begin the note below a table or a picture.
const NOTES: &[&str] = &[
    "note",
    "notes",
    "source",
    "sources",
    "data source",
    "abbreviations",
    "quelle",
    "quellen",
    "anmerkung",
    "anmerkungen",
    "legende",
    "abkürzungen",
    "nota",
    "notas",
    "note de lecture",
    "fuente",
    "fuentes",
    "fonte",
    "fonti",
    "remarque",
    "lecture",
    "abréviations",
    "abreviaturas",
    "примечание",
    "примечания",
    "источник",
];

/// Whether a line below `figure` explains it: `Notes. Standard errors in …`,
/// `Source: …`, `* p < 0.05`.
fn is_note(line: &Inlines, figure: &Figure) -> bool {
    let words = text::plain(line);
    let words = words.trim_start();
    let has_footnote = line.iter().any(|i| matches!(i, Inline::Footnote { .. }));
    if has_footnote || words.chars().count() > 900 {
        return false;
    }
    if words.starts_with(['*', '∗', '†', '‡']) {
        return figure.kind == FigureKind::Table;
    }
    // `¹ In kilograms.` under a table with a `¹` in it.
    if let Some(mark) = line.iter().find_map(raised_mark) {
        let first = line.iter().find(|i| !matches!(i, Inline::Anchor(_)));
        let leads = first.is_some_and(|i| raised_mark(i).is_some());
        if leads && figure.kind == FigureKind::Table && has_mark(figure, &mark) {
            return true;
        }
    }
    let Some(end) = words.find(['.', ':']) else {
        return false;
    };
    let first = words[..end].to_lowercase();
    // `Notes. The authors declare no competing interest.` ends a paper.
    NOTES.contains(&first.as_str()) && !words.to_lowercase().contains("author")
}

/// Whether a line in small print under `figure` can belong to it.
pub fn is_small_print(line: &Inlines, figure: &Figure) -> bool {
    let words = text::plain(line);
    let has_note = figure.body.len() > 1;
    let own = matches!(line.first(), Some(Inline::Strong(_))) || words.contains('@');
    figure.kind == FigureKind::Table
        && figure.caption.is_some()
        && !has_note
        && !own
        && words.chars().count() <= 600
        && words.contains(char::is_alphabetic)
        && !line
            .iter()
            .any(|i| matches!(i, Inline::Footnote { .. } | Inline::Graphic(_)))
        && !words.to_lowercase().contains("author")
        && typed(line).is_none()
}

/// The `1` of a raised 1, in text or in maths.
fn raised_mark(inline: &Inline) -> Option<String> {
    let mark = match inline {
        Inline::Super(b) => text::plain(b),
        Inline::Math(tex) => {
            let bare = tex.trim_start_matches(|c: char| "{} ".contains(c));
            let bare = bare.trim_start_matches("\\hspace{0pt}");
            let raised = bare.strip_prefix('^')?;
            raised.trim_matches(['{', '}', ' ']).to_string()
        }
        _ => return None,
    };
    let mark = mark.trim().to_string();
    (1..=3).contains(&mark.chars().count()).then_some(mark)
}

/// Whether a table or its caption has this raised mark.
fn has_mark(figure: &Figure, mark: &str) -> bool {
    fn within(line: &Inlines, mark: &str) -> bool {
        line.iter().any(|inline| {
            raised_mark(inline).is_some_and(|m| m.split(',').any(|m| m.trim() == mark))
                || match inline {
                    Inline::Strong(b) | Inline::Emph(b) | Inline::Colored(_, b) => within(b, mark),
                    Inline::Math(tex) => {
                        let ends = [format!("^{mark}"), format!("^{{{mark}}}")];
                        ends.iter().any(|e| tex.trim_end().ends_with(e.as_str()))
                    }
                    _ => false,
                }
        })
    }
    let mut found = figure.caption.as_ref().is_some_and(|c| within(c, mark));
    for block in &figure.body {
        let Block::Table(table) = block else { continue };
        let cells = table.rows.iter().flat_map(|r| &r.cells);
        let mut lines = cells.flat_map(|c| &c.body).filter_map(self::line);
        found |= lines.any(|l| within(l, mark));
    }
    found
}

/// "_Note._ Standard errors in …" inside a float reads like a statement of
/// the text, but it only explains the table.
fn notes_inside(body: &mut [Block]) {
    for block in body {
        match block {
            Block::Figure(figure) => {
                notes_inside(&mut figure.body);
                let blocks = figure.body.iter_mut().flat_map(|block| match block {
                    Block::Align(_, inner) | Block::Boxed(inner) => inner.iter_mut(),
                    other => std::slice::from_mut(other).iter_mut(),
                });
                for block in blocks {
                    let note = match block {
                        Block::Theorem(t) if !t.numbered && t.name.is_none() => t,
                        _ => continue,
                    };
                    let word = note.word.to_lowercase();
                    let Some(Block::Par(line)) = note.body.first_mut() else {
                        continue;
                    };
                    if !NOTES.contains(&word.as_str()) {
                        continue;
                    }
                    let head = Inline::Emph(vec![Inline::Text(format!("{}.", note.word))]);
                    line.splice(0..0, [head, Inline::Text(" ".into())]);
                    let body = std::mem::take(&mut note.body);
                    *block = match <[Block; 1]>::try_from(body) {
                        Ok([only]) => only,
                        Err(several) => Block::Align(crate::ir::Align::Left, several),
                    };
                }
            }
            Block::Align(_, inner) | Block::Boxed(inner) => notes_inside(inner),
            _ => {}
        }
    }
}

/// A note typed below a float goes with it: the float will move.
fn notes(body: &mut Vec<Block>) {
    let mut out: Vec<Block> = Vec::with_capacity(body.len());
    for block in std::mem::take(body) {
        if let (Some(Block::Figure(f)), Some(note)) = (out.last_mut(), line(&block)) {
            let has_note = f.body.len() > usize::from(f.panels.is_empty());
            let more = has_note && f.kind == FigureKind::Table;
            if f.caption.is_some() && (!has_note || more) && is_note(note, f) {
                let note = note.clone();
                f.body.push(Block::Par(note));
                continue;
            }
        }
        out.push(block);
    }
    *body = out;
}

/// `Table 2. Results` at the front of a line: what it names, the number and
/// the characters before the title.
struct Typed {
    sort: Sort,
    /// Empty where it is only a short form.
    word: String,
    number: u64,
    len: usize,
}

fn typed(line: &Inlines) -> Option<Typed> {
    let words = text::plain(line);
    let start = words.len() - words.trim_start().len();
    let rest = &words[start..];
    let end = rest.find([' ', '\u{a0}', '\u{202f}'])?;
    let sort = Sort::named(&rest[..end]).filter(|_| rest.starts_with(char::is_uppercase))?;
    let after = rest[end..].trim_start();
    let size = after
        .find(|c: char| !c.is_ascii_digit() && !"IVX".contains(c))
        .unwrap_or(after.len());
    let number = single(&after[..size])?;
    let behind = &after[size..];
    let title = behind.trim_start_matches(['.', ':', '|', '—', '–', ')', ' ', '\u{a0}']);
    let len = words.len() - title.len();
    let closed = behind.starts_with(['.', ':', '|']) || {
        // `*Table 1* Results`.
        let set_off = match line.iter().find(|i| !matches!(i, Inline::Anchor(_))) {
            Some(Inline::Strong(b) | Inline::SmallCaps(b)) => {
                let label = text::plain(b);
                words[..len].trim() == label.trim()
            }
            _ => false,
        };
        set_off || behind.trim_start().starts_with(['—', '–', '|'])
    };
    (closed && title.chars().any(char::is_alphabetic)).then(|| Typed {
        sort,
        word: match &rest[..end] {
            word if word.ends_with('.') || word.chars().nth(1).is_some_and(char::is_uppercase) => {
                String::new()
            }
            word => word.to_string(),
        },
        number,
        len: words[..len].chars().count(),
    })
}

/// `*Table 2*` on a line of its own, its title on the next one: one caption.
fn join_labels(blocks: &mut Vec<Block>) {
    let mut at = 0;
    while at + 2 < blocks.len() {
        let label = line(&blocks[at]).map(|l| text::plain(l).trim().to_string());
        let label = label.unwrap_or_default();
        let named = label.split_once([' ', '\u{a0}', '\u{202f}']);
        let named = named.is_some_and(|(word, number)| {
            word.starts_with(char::is_uppercase)
                && Sort::named(word).is_some()
                && single(number.trim().trim_end_matches(['.', ':'])).is_some()
        });
        let title = line(&blocks[at + 1]).filter(|t| {
            let words = text::plain(t);
            named && typed(t).is_none() && (1..=60).contains(&words.split_whitespace().count())
        });
        if let (Some(title), true) = (title, is_thing(&blocks[at + 2])) {
            let label = format!("{}. ", label.trim_end_matches(['.', ':']));
            let mut whole = vec![Inline::Text(label)];
            whole.extend(title.iter().cloned());
            blocks[at] = Block::Par(whole);
            blocks.remove(at + 1);
        }
        at += 1;
    }
}

fn single(number: &str) -> Option<u64> {
    match count_of(number).as_slice() {
        [n @ 1..=99] => Some(*n),
        _ => None,
    }
}

fn title(line: &Inlines, len: usize) -> Inlines {
    let mut title = slice(line, len, usize::MAX);
    // A caption all in italics is the author's way to set it off.
    while let [Inline::Emph(inner)] = title.as_slice() {
        title = inner.clone();
    }
    title
}

/// The line of a paragraph, also of one that stands in the middle.
fn line(block: &Block) -> Option<&Inlines> {
    match block {
        Block::Par(line) => Some(line),
        Block::Align(_, inner) => match inner.as_slice() {
            [one] => line(one),
            _ => None,
        },
        _ => None,
    }
}

/// Whether this is a caption that stayed text.
pub fn is_typed_caption(block: &Block) -> bool {
    line(block).is_some_and(|l| typed(l).is_some())
}

pub fn is_thing(block: &Block) -> bool {
    match block {
        Block::Table(_) | Block::Graphic(_) | Block::Boxed(_) | Block::Code { .. } => true,
        Block::Grid(grid) => grid.cells.iter().all(|c| c.body.iter().all(is_thing)),
        Block::Figure(f) => f.caption.is_none() && f.panels.is_empty() && !f.numbered,
        Block::Align(_, inner) => matches!(inner.as_slice(), [one] if is_thing(one)),
        _ => false,
    }
}

/// Makes floats of tables and pictures with a typed caption, where the numbers
/// are those that the class will print. Returns the sorts where they are not.
fn captions(body: &mut Vec<Block>) -> HashSet<Sort> {
    let is_caption = |b: &Block| line(b).is_some_and(|l| typed(l).is_some());
    let mut blocks: Vec<Block> = Vec::with_capacity(body.len());
    for block in std::mem::take(body) {
        match block {
            Block::Align(_, inner)
                if inner.iter().any(is_caption)
                    && inner.iter().any(is_thing)
                    && inner.iter().all(|b| is_caption(b) || is_thing(b)) =>
            {
                blocks.extend(inner);
            }
            other => blocks.push(other),
        }
    }
    join_labels(&mut blocks);
    // The caption that goes with each block, and the captions themselves.
    let mut owner: HashMap<usize, usize> = HashMap::new();
    let mut taken: HashSet<usize> = HashSet::new();
    let mut failed: HashSet<Sort> = HashSet::new();
    for (at, block) in blocks.iter().enumerate() {
        let Some(caption) = line(block).and_then(typed) else {
            continue;
        };
        let (above, below) = (at.checked_sub(1), Some(at + 1));
        let order = match caption.sort {
            Sort::Figure => [above, below],
            Sort::Table => [below, above],
        };
        let free = |i: &usize| !owner.contains_key(i) && blocks.get(*i).is_some_and(is_thing);
        match order.into_iter().flatten().find(free) {
            Some(thing) => {
                owner.insert(thing, at);
                taken.insert(at);
            }
            None => {
                failed.insert(caption.sort);
            }
        }
    }
    let mut count: HashMap<Sort, u64> = HashMap::new();
    let mut own: HashMap<Sort, u64> = HashMap::new();
    let mut hits: HashSet<usize> = HashSet::new();
    for (at, block) in blocks.iter().enumerate() {
        let (found, auto) = match (owner.get(&at), block) {
            (Some(caption), _) => (line(&blocks[*caption]).and_then(typed), None),
            (None, Block::Figure(f)) => (
                f.caption.as_ref().and_then(typed),
                Sort::of(&f.kind).filter(|_| f.numbered && f.caption.is_some()),
            ),
            _ => continue,
        };
        let Some(sort) = auto.or(found.as_ref().map(|t| t.sort)) else {
            continue;
        };
        let n = count.entry(sort).or_default();
        *n += 1;
        // The author counts the typed ones, the compiler the others.
        let own = own.entry(sort).or_default();
        *own += u64::from(auto.is_none());
        match found {
            Some(t) if t.sort == sort && (t.number == *n || t.number == *own) => {
                hits.insert(at);
            }
            Some(_) if auto.is_none() => {
                failed.insert(sort);
            }
            _ => {}
        }
    }
    let sort_at = |at: usize| match (owner.get(&at), &blocks[at]) {
        (Some(caption), _) => line(&blocks[*caption]).and_then(typed),
        (None, Block::Figure(f)) => f.caption.as_ref().and_then(typed),
        _ => None,
    };
    hits.retain(|at| sort_at(*at).is_some_and(|t| !failed.contains(&t.sort)));
    let gone: HashSet<usize> = hits
        .iter()
        .filter_map(|at| owner.get(at).copied())
        .collect();
    let lines: HashMap<usize, Inlines> = hits
        .iter()
        .filter_map(|at| Some((*at, line(&blocks[*owner.get(at)?])?.clone())))
        .collect();
    for (at, block) in blocks.into_iter().enumerate() {
        if gone.contains(&at) {
            continue;
        }
        if !hits.contains(&at) {
            body.push(block);
            continue;
        }
        body.push(match (lines.get(&at), block) {
            (Some(caption), block) => float(caption, block),
            (None, Block::Figure(mut f)) => {
                if let Some((caption, t)) = f.caption.as_ref().and_then(|c| Some((c, typed(c)?))) {
                    f.caption = Some(title(caption, t.len));
                    f.kind = t.sort.kind();
                    f.numbered = true;
                }
                Block::Figure(f)
            }
            (None, block) => block,
        });
    }
    failed
}

fn float(caption: &Inlines, mut thing: Block) -> Block {
    while let Block::Align(_, inner) = &mut thing {
        match inner.pop() {
            Some(one) => thing = one,
            None => break,
        }
    }
    let Some(t) = typed(caption) else {
        return thing;
    };
    let caption = Some(title(caption, t.len));
    if let Block::Figure(f) = thing {
        return Block::Figure(Figure {
            kind: t.sort.kind(),
            caption,
            numbered: true,
            number: Some(t.number.to_string()),
            ..f
        });
    }
    Block::Figure(Figure {
        kind: t.sort.kind(),
        word: t.word,
        body: vec![thing],
        caption,
        label: None,
        numbered: true,
        number: Some(t.number.to_string()),
        wide: false,
        placement: ir::Placement::Here,
        panels: Vec::new(),
        panel_columns: 0,
        sided: false,
        letters: ir::Letters::Lower,
        room: 0.0,
    })
}

/// `Table 1 shows` follows the number that the class prints, which may be `I`.
fn link(paper: &mut ir::Paper, printed: &HashMap<String, String>, failed: &HashSet<Sort>) {
    let mut places: HashMap<(Sort, u64), usize> = HashMap::new();
    let mut twice = failed.clone();
    let mut count: HashMap<Sort, u64> = HashMap::new();
    let mut labels: HashMap<usize, String> = HashMap::new();
    // The numbers that the compiler gave out: the text refers to those by
    // label, and only to typed ones by number.
    let mut made: HashSet<usize> = HashSet::new();
    for (at, block) in paper.body.iter().enumerate() {
        let Block::Figure(f) = block else { continue };
        labels.extend(f.label.clone().map(|label| (at, label)));
        let (Some(sort), Some(caption), true) = (Sort::of(&f.kind), &f.caption, f.numbered) else {
            continue;
        };
        let n = count.entry(sort).or_default();
        *n += 1;
        let own = printed.get(&text::plain(caption));
        let number = match (own, &f.number) {
            (Some(number), _) | (None, Some(number)) => single(number),
            (None, None) => Some(*n),
        };
        if own.is_some() {
            made.insert(at);
        }
        let Some(number) = number else { continue };
        match places.get(&(sort, number)) {
            Some(other) if made.contains(&at) == made.contains(other) => {
                twice.insert(sort);
            }
            Some(_) if made.contains(&at) => {}
            _ => {
                places.insert((sort, number), at);
            }
        }
    }
    places.retain(|(sort, _), _| !twice.contains(sort));
    if places.is_empty() {
        return;
    }
    let taken: HashSet<String> = labels.values().cloned().collect();
    let mut named = |sort: Sort, number: u64| -> Option<Inline> {
        let at = *places.get(&(sort, number))?;
        let label = labels.entry(at).or_insert_with(|| {
            let mut label = match sort {
                Sort::Figure => format!("fig-{number}"),
                Sort::Table => format!("tab-{number}"),
            };
            while taken.contains(&label) {
                label.push('x');
            }
            label
        });
        Some(Inline::Ref(Ref {
            label: label.clone(),
            target: RefTarget::Figure(sort.kind()),
            supplement: Vec::new(),
            custom: false,
            page: false,
            part: false,
        }))
    };
    everywhere(paper, &mut |line| {
        let mut out: Inlines = Vec::with_capacity(line.len());
        for i in 0..line.len() {
            let Inline::Text(t) = &line[i] else {
                out.push(line[i].clone());
                continue;
            };
            let after_cite = i > 0 && matches!(line[i - 1], Inline::Cite(_));
            let before_cite = matches!(line.get(i + 1), Some(Inline::Cite(_)));
            out.extend(named_in(t, after_cite, before_cite, &mut named));
        }
        *line = out;
    });
    for (at, label) in labels {
        if let Block::Figure(f) = &mut paper.body[at] {
            f.label = Some(label);
        }
    }
}

/// Cuts `Figures 2 and 3a` at its numbers.
fn named_in(
    text: &str,
    after_cite: bool,
    before_cite: bool,
    named: &mut dyn FnMut(Sort, u64) -> Option<Inline>,
) -> Inlines {
    let mut out: Inlines = Vec::new();
    let mut done = 0;
    let mut from = 0;
    while let Some((start, len, sort, number)) = next(text, from) {
        from = start + len;
        let rest = text[from..].trim_start();
        // `Figure 2 of [5]`, `Table 1 in their paper`.
        let foreign = after_cite && start < 16 && !super::headings::new_sentence(text)
            || before_cite && rest.chars().count() < 6
            || ["of ", "in ", "from ", "von ", "aus ", "de "]
                .iter()
                .any(|w| rest.starts_with(w));
        if foreign {
            continue;
        }
        let (mut start, mut len, mut number) = (start, len, number);
        while let Some(place) = named(sort, number) {
            out.push(Inline::Text(text[done..start].to_string()));
            out.push(place);
            done = start + len;
            from = done;
            match next_in_list(&text[done..]) {
                Some((gap, more, count)) if count.len() == 1 => {
                    (start, len, number) = (done + gap, more, count[0]);
                }
                _ => break,
            }
        }
    }
    if done < text.len() {
        out.push(Inline::Text(text[done..].to_string()));
    }
    out
}

/// The next number behind a word such as `Figure`: where it is and how long.
fn next(text: &str, from: usize) -> Option<(usize, usize, Sort, u64)> {
    for (at, c) in text[from..].char_indices() {
        let at = from + at;
        let digit = c.is_ascii_digit();
        if !digit && !"IVX".contains(c) {
            continue;
        }
        let before = &text[..at];
        let bare = before.trim_end_matches([' ', '\u{a0}', '\u{202f}']);
        if bare.len() == before.len() {
            continue;
        }
        let mut words = bare
            .rsplit(|c: char| c.is_whitespace() || matches!(c, '(' | '[' | '—' | '–' | '\u{a0}'));
        let word = words.next().unwrap_or_default();
        let Some(sort) = Sort::named(word) else {
            continue;
        };
        // Those are somewhere else.
        let kind = words.next().unwrap_or_default().to_lowercase();
        let elsewhere = [
            "suppl", "supp.", "support", "extended", "data", "their", "his", "her",
        ]
        .iter()
        .any(|w| kind.starts_with(w));
        let elsewhere = elsewhere || super::headings::in_other_work(before);
        if elsewhere || !digit && !(sort == Sort::Table && word.starts_with(char::is_uppercase)) {
            continue;
        }
        let len = text[at..]
            .find(|c: char| {
                if digit {
                    !c.is_ascii_digit()
                } else {
                    !"IVX".contains(c)
                }
            })
            .unwrap_or(text.len() - at);
        let mut rest = text[at + len..].chars();
        let (one, two) = (rest.next(), rest.next());
        let part = |c: char| c.is_ascii_lowercase();
        let whole = match one {
            Some('.' | '-' | '/' | '−') => !two.is_some_and(char::is_alphanumeric),
            Some('%') => false,
            // `Figure 2a`.
            Some(c) if part(c) => !two.is_some_and(char::is_alphanumeric),
            Some(c) => !c.is_alphanumeric(),
            None => true,
        };
        if let (true, Some(number)) = (whole, single(&text[at..at + len])) {
            return Some((at, len, sort, number));
        }
    }
    None
}
