//! Papers without a title block: `= My paper`, then names, then the text.
//!
//! The first heading may as well be the first section. What stands above and
//! below it decides, together with what the document calls itself.

use super::page::{self, Item, Lines};
use super::text::{self, plain, squeeze, tokens};
use super::{front_end, layout, people, subtitled, usual_size, words, Run};
use crate::ir::{self, Block, Inline};

/// What the document says about itself.
pub struct Told<'a> {
    pub title: Option<&'a str>,
    pub authors: &'a [ecow::EcoString],
}

pub struct Title {
    /// The sections were written one level below the title.
    pub sections_below: bool,
}

/// `*Early Lamps*` and `*Late Fog*`, each over its text, in a paper without any
/// heading: sections, though they may look like names. `titled` says that the
/// title stands elsewhere.
pub fn typed_sections(body: &mut Vec<Block>, titled: bool) {
    if body.iter().any(|b| super::heading_level(b).is_some()) {
        return;
    }
    let full: Vec<usize> = (0..body.len()).filter(|&i| !nothing(&body[i])).collect();
    let mut found = Vec::new();
    let mut names = false;
    let mut before = None;
    for (n, &at) in full.iter().enumerate() {
        let above = before.replace(at);
        if n == 0 && !titled {
            continue;
        }
        let (line, text) = match bold_opening(&body[at]) {
            Some((line, rest)) => (line, plain(&rest)),
            None => {
                let line = super::super::headings::bold_line(&body[at]);
                let next = full.get(n + 1).map(|&i| &body[i]);
                let (Some(line), Some(Block::Par(next))) = (line, next) else {
                    continue;
                };
                (line, plain(next))
            }
        };
        let name = squeeze(&plain(&line));
        let text = squeeze(&text);
        // A part of the abstract, or what somebody is told to have done
        let part = above.is_some_and(|i| words::lead(&super::all_text(&body[i])).is_some());
        let last = tokens(&name).pop().unwrap_or_default();
        let life = words::is_name(&name) && tokens(&text).contains(&last);
        let prose = tokens(&text).len() > 4
            && text.ends_with(['.', '!', '?', '…', '”', '"', '»', ')'])
            && !text.contains('@')
            && !(tokens(&text).len() < 20 && words::is_place(&text))
            && super::super::headings::bold_line(&Block::Par(vec![Inline::Text(text.clone())]))
                .is_none();
        let known = words::lead(&name).is_some() || words::head(&name).is_some();
        if part || life || known || !prose || words::is_place(&name) {
            if part || life {
                return;
            }
            continue;
        }
        // The author's numbers are read later, and tell of the levels.
        if name.starts_with(|c: char| c.is_ascii_digit()) {
            return;
        }
        names |= words::is_name(&name);
        found.push(at);
    }
    if found.len() < 2 || !names {
        return;
    }
    for at in found.into_iter().rev() {
        let heading = |body| Block::Heading {
            level: 1,
            body,
            label: None,
            numbered: false,
            count: Vec::new(),
        };
        if let Some((line, rest)) = bold_opening(&body[at]) {
            body[at] = Block::Par(rest);
            body.insert(at, heading(line));
        } else if let Some(line) = super::super::headings::bold_line(&body[at]) {
            body[at] = heading(line);
        }
    }
}

/// `*Early Lamps* \\ The town …`: the bold line and the rest.
fn bold_opening(block: &Block) -> Option<(Vec<Inline>, Vec<Inline>)> {
    let Block::Par(line) = block else { return None };
    let mut parts = text::split(line, &|_| false, true).into_iter();
    let first = Block::Par(text::trim(parts.next()?, &[]));
    let mut rest = Vec::new();
    for part in parts.filter(|p| !text::is_blank(p)) {
        if !rest.is_empty() {
            rest.push(Inline::Text(" ".into()));
        }
        rest.extend(text::trim(part, &[]));
    }
    let line = super::super::headings::bold_line(&first)?;
    (!rest.is_empty()).then_some((line, rest))
}

/// Whether two titles are one, or one is the other without its subtitle.
fn related(a: &str, b: &str) -> bool {
    let [a, b] = [a, b].map(layout::letters);
    let (long, short) = if a.len() < b.len() { (b, a) } else { (a, b) };
    !short.is_empty()
        && (long == short
            || short.len() >= 8 && (long.starts_with(&short) || long.ends_with(&short)))
}

fn nothing(block: &Block) -> bool {
    matches!(block, Block::Par(p) if matches!(p.as_slice(), [Inline::Anchor(_)]))
        || tokens(&text::block_text(block)).is_empty()
}

/// `(Version of 2 May)` may stand above or below.
fn aside(text: &str) -> bool {
    words::is_version(text)
        || words::history(text).is_some()
        || words::date(text).is_some() && tokens(text).len() < 6
        || words::is_kind_of_text(text)
        || text.starts_with('(') && text.ends_with(')') && tokens(text).len() < 8
}

/// Whether a line names somebody.
fn names(item: &Item) -> bool {
    item.line().is_some_and(|l| {
        let mut body = l.body.clone();
        page::without_head(&mut body);
        let found = people::persons(&body);
        let line = plain(&l.body);
        let first = line.split(text::GAP).next().unwrap_or_default();
        !found.is_empty() && found.iter().all(|p| words::is_name(&p.author.name))
            || people::byline(first).is_some()
    })
}

/// `Ann Bee, Red Kite, Oslo`: a name at the start.
fn starts_with_name(item: &Item) -> bool {
    let line = item.text();
    let first = line.split(text::GAP).next().unwrap_or_default();
    let start = first.split([',', '(', '–', '—', ';', ':']).next();
    let start = start
        .and_then(|s| s.split(" at ").next())
        .unwrap_or_default();
    words::is_name(start) && !words::is_place(start)
}

/// The lines of these blocks, without what only separates them.
fn lines_of(blocks: &[Block], runs: &[Run]) -> Vec<Item> {
    let mut lines = Lines::default();
    lines.add(blocks, true, runs);
    lines.items.retain(|i| i.line().is_some());
    lines.items
}

/// Whether the heading `body[at]` is the title of the paper.
pub fn title(
    body: &[Block],
    at: usize,
    before: &[Block],
    runs: &[Run],
    told: &Told,
) -> Option<Title> {
    let mut over: Vec<Block> = body[..at].to_vec();
    // The heading may stand in the middle of the page with the names.
    let (heading, mut rest, centered) = match body.get(at)? {
        Block::Align(align, inner) => {
            let first = inner
                .iter()
                .position(|b| matches!(b, Block::Heading { .. }))
                .unwrap_or(0);
            over.extend_from_slice(&inner[..first]);
            let rest = inner.get(first + 1..).unwrap_or_default().to_vec();
            (inner.get(first)?, rest, *align != ir::Align::Left)
        }
        found => (found, Vec::new(), false),
    };
    let Block::Heading {
        body: line,
        level,
        numbered,
        ..
    } = heading
    else {
        return None;
    };
    let word = squeeze(&text::plain_no_marks(line));
    if words::is_section(&word) || words::lead(&word).is_some() || word.is_empty() {
        return None;
    }
    rest.extend_from_slice(&body[at + 1..]);
    let below = &rest[subtitled(&rest)..];
    let end = front_end(below);

    let same = told.title.is_some_and(|t| related(t, &word));
    // The next headings, to see what a section looks like here.
    let next: Vec<(usize, bool, String)> = below[end..]
        .iter()
        .flat_map(|b| match b {
            Block::Align(_, inner) => inner.iter().collect::<Vec<_>>(),
            b => vec![b],
        })
        .filter_map(|b| match b {
            Block::Heading {
                level,
                numbered,
                body,
                ..
            } => Some((*level, *numbered, squeeze(&plain(body)))),
            _ => None,
        })
        .collect();
    let back = |t: &str| words::head(t).is_some() || words::lead(t).is_some();
    let deeper = next.first().is_some_and(|(l, ..)| l > level);
    let alone = !next
        .iter()
        .any(|(l, _, t)| l <= level && !(same || back(t)));
    let sections_below = deeper && (alone || same);
    // Set in another way than the sections below.
    let apart = next
        .iter()
        .any(|(l, n, _)| l == level && (centered || *n && !numbered));

    over.retain(|b| !nothing(b) && !aside(&squeeze(&text::block_text(b))));
    let found = |yes: bool| yes.then_some(Title { sections_below });
    let usual = usual_size(runs).unwrap_or(10.0);
    let above = lines_of(&over, runs);
    let talk = |i: &Item| words::is_sentence(&i.text());
    let large = |i: &Item| i.line().is_some_and(|l| l.size > usual * 1.25);
    let long = above.iter().any(|i| tokens(&i.text()).len() > 60);
    if same {
        // Only a cover page or a motto stands above it.
        return found(!long && over.iter().all(|b| !matches!(b, Block::Heading { .. })));
    }
    // The title that the document knows is printed somewhere above.
    let printed = told.title.is_some_and(|t| {
        let t = layout::letters(t);
        let all = before.iter().chain(&over);
        let shown = |b: &Block| layout::letters(&super::all_text(b));
        t.len() > 3 && all.map(shown).any(|b| b.windows(t.len()).any(|w| w == t))
    });
    if printed || long || above.iter().any(|i| talk(i) || large(i)) {
        return None;
    }
    let count = tokens(&word).len();
    if count < if apart || sections_below { 1 } else { 3 } {
        return None;
    }

    let lines = lines_of(&below[..end], &[]);
    let skip = lines.iter().take_while(|i| aside(&i.text())).count().min(3);
    let lines = &lines[skip..];
    let author = |i: &Item| {
        let words = tokens(&i.text());
        words.len() <= 40
            && told
                .authors
                .iter()
                .any(|a| super::contains(&words, &tokens(a)) && !tokens(a).is_empty())
    };
    let labelled = lines.iter().any(|i| {
        matches!(
            i.line().and_then(page::lead),
            Some((words::Lead::Abstract, _))
        )
    });
    let opening = next.first().is_some_and(|(.., t)| words::is_section(t));

    if !above.is_empty() {
        // The authors over their title
        let first = above.iter().take(3);
        let named = first.clone().any(names) || first.clone().any(starts_with_name);
        let people = above
            .iter()
            .all(|i| names(i) || author(i) || words::is_place(&i.text()) || i.text().contains('@'));
        return found(named && (apart || people && (sections_below || labelled || opening)));
    }
    if sections_below && *level == 1 && told.title.is_none() {
        return found(true);
    }
    let first = lines.first();
    let near = lines.iter().take_while(|i| !talk(i)).take(6);
    let named = near.clone().any(names) || near.clone().any(starts_with_name);
    if apart && first.is_some_and(|i| !talk(i)) && named {
        return found(true);
    }
    if lines.iter().any(author) || labelled && opening {
        return found(true);
    }
    if (labelled || opening) && (named || apart || sections_below) {
        return found(true);
    }
    // The first line below is a list of names, and an address or an abstract
    // is not far.
    found(
        first.is_some_and(names)
            && lines[1..].iter().take(8).any(|i| {
                let text = i.text();
                text.contains('@')
                    || words::is_place(&text)
                    || i.line().and_then(page::lead).is_some()
            }),
    )
}

/// Names that were typed as headings below the title become lines of text.
pub fn people_as_lines(blocks: &mut [Block], authors: &[ecow::EcoString]) {
    // `Ann Bee, North College` at the end of the paper
    let from = blocks.len().saturating_sub(12);
    let bios: Vec<Vec<char>> = blocks[from..]
        .iter()
        .flat_map(|b| lines_of(std::slice::from_ref(b), &[]))
        .map(|i| i.text())
        .filter(|t| tokens(t).len() <= 60 && (words::is_place(t) || t.contains('@')))
        .map(|t| layout::letters(words::without_title(&t)))
        .collect();
    let mut title = false;
    let mut at = 0;
    while at < blocks.len() {
        let Block::Heading { body, level, .. } = &blocks[at] else {
            at += 1;
            continue;
        };
        let name = layout::letters(&text::plain_no_marks(body));
        let known = *level > 1
            && authors
                .iter()
                .any(|a| a.contains(' ') && layout::letters(a) == name);
        let told = *level > 1 && name.len() > 5 && bios.iter().any(|b| b.starts_with(&name));
        if known || told && is_whole_name(body) || is_person(blocks, at) {
            if let Block::Heading { body, .. } = &mut blocks[at] {
                blocks[at] = Block::Par(std::mem::take(body));
            }
        } else if words::lead(&plain(body)).is_none() {
            if title && subtitled(&blocks[at..]) == 0 {
                return;
            }
            title = true;
        }
        at += 1;
    }
}

fn is_whole_name(body: &[Inline]) -> bool {
    let name = squeeze(&text::plain_no_marks(body));
    words::is_name(&name) && name.contains(' ') && !words::is_section(&name)
}

pub fn is_person(blocks: &[Block], at: usize) -> bool {
    names_author(blocks, at) || row_of_names(blocks, at)
}

/// `=== Ann Bee`, `=== Cid Dee`, and nothing in between
fn row_of_names(blocks: &[Block], at: usize) -> bool {
    let row = blocks[at..].iter().filter(|b| !nothing(b));
    let row = row.take_while(|b| match b {
        Block::Heading {
            body, level: 2.., ..
        } => is_whole_name(body),
        _ => false,
    });
    row.count() > 1
}

/// `=== Ann Bee` over an address or an abstract: who wrote the paper, not a
/// section of it.
pub fn names_author(blocks: &[Block], at: usize) -> bool {
    let Some(Block::Heading {
        body,
        level,
        numbered: false,
        ..
    }) = blocks.get(at)
    else {
        return false;
    };
    let name = squeeze(&text::plain_no_marks(body));
    let people = people::persons(body);
    let person = |p: &people::Person| words::is_name(&p.author.name) && p.author.name.contains(' ');
    if *level < 2 || name.is_empty() || people.is_empty() || !people.iter().all(person) {
        return false;
    }
    let address = |text: &str| words::is_place(text) || text.contains('@');
    // `=== Ann Bee #footnote[North College]`
    let noted = body.iter().any(|i| match i {
        Inline::Footnote { body, .. } => address(&plain(&text::footnote_text(body))),
        _ => false,
    });
    let below = blocks[at + 1..].iter().filter(|b| !nothing(b)).take(4);
    // `=== In Two Parts` over `by Ann Bee and Cid Dee, Oslo`
    let first = below
        .clone()
        .next()
        .map(|b| lines_of(std::slice::from_ref(b), &[]));
    let first = first
        .and_then(|l| l.first().map(Item::text))
        .unwrap_or_default();
    let by = |n: usize| first.split(' ').take(n).collect::<Vec<_>>().join(" ");
    if [1, 2]
        .iter()
        .any(|n| words::head(&by(*n)) == Some(words::Head::Names))
    {
        return false;
    }
    noted
        || below
            .take_while(|b| names_author_or_line(b))
            .any(|b| match b {
                Block::Heading { body, .. } => words::lead(&plain(body)).is_some(),
                b => {
                    let text = squeeze(&text::block_text(b));
                    let short = tokens(&text).len() <= 40;
                    short && address(&text) || words::lead_prefix(&text).is_some()
                }
            })
}

/// A block that may stand between the names and the text.
fn names_author_or_line(block: &Block) -> bool {
    match block {
        Block::Heading { body, .. } => {
            let name = squeeze(&text::plain_no_marks(body));
            words::is_name(&name) || words::lead(&name).is_some()
        }
        // An abstract without its word may stand over the keywords.
        _ => true,
    }
}

/// How many blocks from `body[at]` on are the title and the abstract once more
/// in another language: `== The Borrowed Drill` with a paragraph in English,
/// above `= Einleitung`.
pub fn foreign(body: &[Block], at: usize) -> usize {
    let Some(Block::Heading {
        body: line,
        level,
        numbered,
        ..
    }) = body.get(at)
    else {
        return 0;
    };
    let word = plain(line);
    let next = body[at + 1..]
        .iter()
        .position(|b| matches!(b, Block::Heading { .. }));
    let Some(next) = next.map(|n| at + 1 + n) else {
        return 0;
    };
    let Block::Heading {
        level: below,
        numbered: counted,
        body: name,
        ..
    } = &body[next]
    else {
        return 0;
    };
    let apart = below < level || *counted && !numbered || words::is_section(&plain(name));
    if !apart || words::is_section(&word) || words::head(&word).is_some() {
        return 0;
    }
    let text = &body[at + 1..next];
    let long = |b: &&Block| tokens(&text::block_text(b)).len() > 15;
    let plain_text = text.iter().all(|b| matches!(b, Block::Par(_)));
    let count = text.iter().filter(long).count();
    // The paper's own language, from the text above and below
    let own = |b: &Block| match b {
        Block::Par(p) if tokens(&plain(p)).len() > 15 => Some(words::language(&plain(p))),
        _ => None,
    };
    let above = body[..at].iter().rev().find_map(own);
    let after = body[next..].iter().find_map(own);
    let here = text.iter().find_map(own).flatten();
    let other =
        here.is_some() && above.is_some_and(|l| l != here) && after.is_some_and(|l| l != here);
    match plain_text && (1..=3).contains(&count) && other {
        true => next - at,
        false => 0,
    }
}

/// These blocks as they stand in an abstract: the title in bold.
pub fn as_text(blocks: Vec<Block>) -> impl Iterator<Item = Block> {
    blocks.into_iter().filter_map(|b| match b {
        Block::Heading { body, .. } => Some(Block::Par(vec![Inline::Strong(text::unstyled(body))])),
        b if nothing(&b) => None,
        b => Some(b),
    })
}
