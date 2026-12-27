//! Title page: who wrote what, by role.
//!
//! Three sources, in order of trust: the arguments of the template call
//! ([`call`], [`data`]), `set document(…)`, and what the paper prints before
//! its first section ([`page`]). What went into the front matter leaves the
//! body; what the template printed around it is the class's job; the rest
//! stays, as [`ir::Front::unplaced`].

pub mod call;
mod data;
mod page;
mod people;
pub mod shown;
pub mod text;
mod venue;
mod wording;
pub mod words;

use typst::diag::SourceResult;
use typst::foundations::{Content, StyleChain, Value};
use typst::introspection::SplitLocator;
use typst::model::DocumentInfo;

use self::call::Call;
use self::page::{Item, Known, Lines, What};
use self::shown::Shown;
use self::text::{plain, squeeze, tokens};
use super::block::Parts;
use super::{Captured, Ctx};
use crate::ir::{self, Block, Inline, Inlines};

/// Marks in the block list, put there while the title page is lowered and
/// removed at the end of [`resolve`]: a new grid cell, the end of a grid, the
/// ends of a padded or framed block.
pub const CELL: &str = "byetex-cell";
pub const CELLS_END: &str = "byetex-cells-end";
pub const BOX_OPEN: &str = "byetex-box-open";
pub const BOX_CLOSE: &str = "byetex-box-close";

/// Text as it was set, with its size.
#[derive(Debug, Clone)]
pub struct Run {
    pub text: String,
    pub size: f64,
    pub bold: bool,
}

/// What lowering notes down for us until the first sections have begun.
#[derive(Debug)]
pub struct Watch {
    pub open: bool,
    headings: usize,
    pub runs: Vec<Run>,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            open: true,
            headings: 0,
            runs: Vec::new(),
        }
    }
}

impl Watch {
    /// Nothing but the title page so far.
    pub fn before_headings(&self) -> bool {
        self.open && self.headings == 0
    }

    /// A mark for the block list, while the title page is being read.
    pub fn mark(&self, out: &mut Vec<Block>, name: &str) {
        if self.open {
            out.push(Block::Par(vec![Inline::Anchor(name.to_string())]));
        }
    }

    /// The second real heading ends the watch: the first may be the title.
    pub fn heading(&mut self, body: &[Inline]) {
        if words::lead(&plain(body)).is_none() {
            self.headings += 1;
            self.open = self.headings < 2;
        }
    }
}

/// Works out the title page and returns it with the paper's own text.
pub fn resolve(
    ctx: &mut Ctx,
    captured: &Captured<'_>,
    info: &DocumentInfo,
    parts: Parts,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<(ir::Front, Vec<Block>)> {
    ctx.watch.open = false;
    let runs = std::mem::take(&mut ctx.watch.runs);
    let mut front = ir::Front::default();

    let mut thanks = Vec::new();
    let mut told = Vec::new();
    let mut said = Vec::new();
    for call in &captured.calls {
        // The best call decides; others only fill what it left open.
        let before = (front.title.is_empty(), front.authors.is_empty());
        let mut next = ir::Front::default();
        let more = data::fill(ctx, call, locator, styles, &mut next)?;
        if before == (true, true) || before.0 && !next.title.is_empty() {
            thanks = more;
            let texts = arguments(call);
            told = texts.iter().map(|t| tokens(t)).collect();
            told.retain(|words: &Vec<String>| !words.is_empty());
            said = texts;
            let old = std::mem::replace(&mut front, next);
            if front.authors.is_empty() {
                front.authors = old.authors;
                front.affiliations = old.affiliations;
            }
        }
    }
    let by_template = !front.title.is_empty();
    let trusted = captured
        .calls
        .iter()
        .any(|c| c.args.iter().any(|(name, _)| name == shown::ALL_SHOWN));

    let Parts {
        before,
        mut body,
        mut after,
        ..
    } = parts;
    let end = front_end(&body);
    let lone = lone_heading(&body, end) && !by_template && info.title.is_none();
    let end = if lone {
        end + 1 + front_end(&body[end + 1..])
    } else {
        end
    };

    let mut printed = wording::lines(&before);
    if !(by_template && !front.abstract_.is_empty()) {
        printed.extend(wording::lines(&body[..end]));
    }

    if trusted {
        // Nothing is printed here, but these are the paper's own words.
        said.retain(|t| words::says_equal(t) && t.split_whitespace().count() <= 40);
        printed.append(&mut said);
    }

    let shown = Shown::new(
        &[&before, &body[..end], &after],
        &body[end..],
        &captured.pages,
    );
    let mut hidden = shown::Hidden::default();
    let mut authors = split_names(&info.author);
    if !trusted {
        shown::keep_back(&mut front, &shown, &mut hidden);
        authors = shown::names(authors, &shown, &mut hidden);
    }

    let known = Known {
        title: info.title.as_deref().unwrap_or_default().to_string(),
        authors,
        anonymous: shown.anonymous && front.authors.is_empty(),
        closed: end < body.len(),
        heading_title: lone,
        template: by_template,
        text_size: page::usual_size(&runs),
    };
    // With a complete template call the author's text holds no title page.
    let whole = by_template && !front.abstract_.is_empty();
    let mut lines = Lines::default();
    lines.add(&before, false, &runs);
    if !whole {
        lines.add(&body[..end], true, &runs);
    }
    let mut items = lines.items;
    let start = page::read(&mut front, &mut items, &known);
    contacts(&mut front, &mut items[..start]);
    page::translations(&mut front, &mut items[..start]);
    let titled = !front.title.is_empty();
    fall_back(&mut front, info, &known);
    if front.authors.is_empty() && (hidden.any_author() || known.anonymous) {
        front.authors.push(shown::nobody(None));
        front.anonymous = true;
    }
    front.anonymous |= front.authors.iter().any(|a| shown::says_anonymous(&a.name));
    if let Some(warning) = hidden.warning(front.anonymous) {
        ctx.warn(warning);
    }
    if titled && !by_template && front.authors.is_empty() {
        ctx.warn("The title page names no authors; please add them.");
    }
    if front.title.is_empty() {
        ctx.warn("No title was found; please fill in \\title and check the authors.");
    }
    if let (true, Some(about)) = (front.abstract_.is_empty(), &info.description) {
        // A full abstract, not a line for search engines or a copy of the text.
        let words = tokens(about);
        let copied = body.iter().any(|b| contains(&text::block_words(b), &words));
        if words.len() >= 30 && !copied {
            front.abstract_.push(text::par(&squeeze(about)));
        }
    }
    settle(&mut front);
    front.wording = wording::read(&front, &printed);

    for note in thanks {
        // Printed below the paper, it is already in the body.
        let words = tokens(&plain(&note));
        let on_page = before
            .iter()
            .any(|b| contains(&tokens(&all_text(b)), &words));
        let known = front.thanks.iter().any(|t| tokens(&plain(t)) == words);
        if on_page && !known && !words.is_empty() {
            front.thanks.push(text::one_line(note));
        }
    }

    let kept = leftovers(ctx, &mut front, &mut items, start, &told, by_template);
    for line in std::mem::take(&mut front.unplaced) {
        if !old_text(&mut front, &line) {
            front.unplaced.push(line);
        }
    }
    let mut text = kept;
    if !whole {
        take_out(&mut body, &items, start);
        let used = items[..start]
            .iter()
            .rposition(|i| i.from_body && (i.used || i.above))
            .map(|at| (at, items[at].top));
        body = match used {
            Some((at, top)) if titled || !front.abstract_.is_empty() => {
                // The rest of the last block that we took something from.
                let tail: Vec<Item> = items[at + 1..]
                    .iter()
                    .filter(|i| i.from_body && i.top == top && !i.used)
                    .cloned()
                    .collect();
                text.extend(restore(&tail));
                text.extend(body.drain(top + 1..));
                text
            }
            _ => {
                text.append(&mut body);
                text
            }
        };
    } else {
        text.append(&mut body);
        body = text;
    }
    if lone && titled {
        raise_headings(&mut body);
    }
    if by_template {
        // Addresses at the end of the paper, as the AMS sets them.
        let printed = front_texts(&front);
        let own: Vec<Vec<String>> = front
            .affiliations
            .iter()
            .map(|a| tokens(&a.institution))
            .chain(
                front
                    .authors
                    .iter()
                    .flat_map(|a| &a.email)
                    .map(|m| tokens(m)),
            )
            .filter(|t| !t.is_empty())
            .collect();
        after.retain(|block| {
            let words = text::block_words(block);
            !own.iter().any(|t| contains(&words, t)) || coverage(&words, &printed) < words.len()
        });
    }
    body.extend(after);
    body.retain(|b| !matches!(b, Block::Par(line) if line.is_empty()));
    without_rules(&mut body);
    clean(&mut front, &mut body);
    let rights = venue::read(&mut front);
    if !rights.is_empty() {
        let list = shortened(rights.join("; "));
        ctx.warn(format!(
            "The publisher's text about rights is left out: {list}"
        ));
    }
    Ok((front, body))
}

fn shortened(list: String) -> String {
    if list.chars().count() > 200 {
        list.chars().take(200).collect::<String>() + "…"
    } else {
        list
    }
}

/// Index of the first section heading; words like `Abstract` do not count.
fn front_end(blocks: &[Block]) -> usize {
    fn is_section(block: &Block) -> bool {
        match block {
            Block::Heading { body, level, .. } => {
                *level > 0
                    && !matches!(
                        words::lead(&plain(body)),
                        Some(words::Lead::Abstract | words::Lead::Keywords | words::Lead::Other)
                    )
            }
            Block::AppendixStart | Block::Bibliography { .. } => true,
            Block::Align(_, inner) => inner.iter().any(is_section),
            _ => false,
        }
    }
    blocks.iter().position(is_section).unwrap_or(blocks.len())
}

/// Whether the first heading is the title: `= My paper` above `== Section`s.
fn lone_heading(body: &[Block], at: usize) -> bool {
    let levels: Vec<usize> = body
        .iter()
        .flat_map(|b| match b {
            Block::Align(_, inner) => inner.iter().collect::<Vec<_>>(),
            b => vec![b],
        })
        .filter_map(|b| match b {
            Block::Heading { level, .. } => Some(*level),
            _ => None,
        })
        .collect();
    let prose = body[..at].iter().any(|b| {
        !matches!(b, Block::Par(p) if matches!(p.as_slice(), [Inline::Anchor(_)]))
            && !tokens(&text::block_text(b)).is_empty()
    });
    !prose
        && levels.first() == Some(&1)
        && levels.iter().filter(|l| **l == 1).count() == 1
        && levels.contains(&2)
}

/// Sections were written one level down because the title took the first.
fn raise_headings(body: &mut Vec<Block>) {
    for block in body.iter_mut() {
        if let Block::Heading { level, count, .. } = block {
            if *level > 1 && !count.is_empty() {
                count.remove(0);
            }
            *level = level.saturating_sub(1).max(1);
        }
    }
    text::visit(body, &mut |line| {
        for inline in line {
            if let Inline::Ref(r) = inline {
                if let ir::RefTarget::Heading { level } | ir::RefTarget::Appendix { level } =
                    &mut r.target
                {
                    *level = level.saturating_sub(1).max(1);
                }
            }
        }
    });
}

/// `set document(author: "A, B and C")` names three people.
fn split_names(names: &[ecow::EcoString]) -> Vec<String> {
    names
        .iter()
        .flat_map(|n| people::persons(&[Inline::Text(n.to_string())]))
        .map(|p| p.author.name)
        .filter(|n| !n.is_empty())
        .collect()
}

/// `Contact: ann@x.org` on a line of its own belongs to one of the authors.
fn contacts(front: &mut ir::Front, items: &mut [Item]) {
    for item in items.iter_mut().filter(|i| !i.used) {
        item.used = item
            .line()
            .and_then(|line| page::contact(&line.body))
            .is_some_and(|mails| contact(front, mails));
    }
    let lines = std::mem::take(&mut front.unplaced);
    for line in lines {
        let known = page::contact(&line).is_some_and(|mails| contact(front, mails));
        if !known {
            front.unplaced.push(line);
        }
    }
}

/// Whether all of these addresses found their authors.
fn contact(front: &mut ir::Front, mut mails: Vec<String>) -> bool {
    mails.retain(|m| !front.authors.iter().any(|a| a.email.as_ref() == Some(m)));
    let mut crowd = people::People::default();
    for author in std::mem::take(&mut front.authors) {
        crowd.persons.push(people::Person {
            author,
            marks: Vec::new(),
        });
    }
    let one = mails.first().filter(|_| mails.len() == 1).cloned();
    let open = crowd.mails(mails, None);
    for person in &mut crowd.persons {
        // Whoever is to be contacted, if that needs saying.
        person.author.corresponding |= one.is_some() && person.author.email == one;
    }
    front.authors = crowd.persons.into_iter().map(|p| p.author).collect();
    open.is_empty()
}

/// Metadata of the PDF, for what is still missing.
fn fall_back(front: &mut ir::Front, info: &DocumentInfo, known: &Known) {
    if front.title.is_empty() && !known.title.is_empty() {
        front.title = vec![Inline::Text(known.title.clone())];
    }
    if front.authors.is_empty() {
        front.authors = known
            .authors
            .iter()
            .map(|name| ir::Author {
                name: name.clone(),
                ..Default::default()
            })
            .collect();
    }
    if front.keywords.is_empty() {
        front.keywords = info
            .keywords
            .iter()
            .flat_map(|k| data::keyword_line(vec![Inline::Text(k.to_string())]))
            .collect();
    }
}

/// Footnotes on the title are thanks; how the title looks is not our matter.
fn settle(front: &mut ir::Front) {
    for word in ["Dated: ", "Dated ", "Date: ", "Datum: ", "Fecha: "] {
        if let Some(Inline::Text(t)) = front.date.first_mut() {
            if let Some(rest) = t.strip_prefix(word) {
                *t = rest.to_string();
            }
        }
    }
    // `(Received 3 June; accepted 14 August)` is no date of the paper.
    if old_text(front, &front.date.clone()) {
        front.date.clear();
    }
    // `[500]Computer systems~Widgets`, ACM's classes, printed after the keywords.
    let mut classes = Vec::new();
    for keyword in &mut front.keywords {
        let [Inline::Text(t), rest @ ..] = &mut keyword[..] else {
            continue;
        };
        if let Some(at) = t.find("[500]").or(t.find("[300]")) {
            let mut tail = vec![Inline::Text(t.split_off(at))];
            tail.extend(rest.iter().cloned());
            t.truncate(t.trim_end().len());
            keyword.truncate(1);
            classes.push(tail);
        }
    }
    front.unplaced.extend(classes);
    front.keywords.retain(|k| !text::is_blank(k));
    let title = std::mem::take(&mut front.title);
    let mut kept = Vec::new();
    for inline in text::unstyled(uncolored(text::trim(title, &[]))) {
        take_notes(inline, &mut kept, &mut front.thanks);
    }
    front.title = text::one_line(kept);
    front.subtitle = {
        let subtitle = std::mem::take(&mut front.subtitle);
        text::one_line(text::unstyled(uncolored(subtitle)))
    };
}

/// Colours are up to the class; without them, the words join again.
fn uncolored(body: Inlines) -> Inlines {
    crate::lower::inline::tidy(crate::journals::parts::uncolored(&body))
}

fn take_notes(inline: Inline, kept: &mut Inlines, notes: &mut Vec<Inlines>) {
    let mut inner = |body: Inlines| {
        let mut out = Vec::new();
        for i in body {
            take_notes(i, &mut out, notes);
        }
        out
    };
    match inline {
        Inline::Footnote { body, .. } => notes.push(text::footnote_text(&body)),
        Inline::Strong(b) => kept.push(Inline::Strong(inner(b))),
        Inline::Emph(b) => kept.push(Inline::Emph(inner(b))),
        Inline::Super(b) => {
            // The mark of a hand-made note.
            let b = inner(b);
            if !b.is_empty() && !people::is_symbol(&squeeze(&plain(&b))) {
                kept.push(Inline::Super(b));
            }
        }
        other => kept.push(other),
    }
}

/// Every text among the arguments of a call.
fn arguments(call: &Call) -> Vec<String> {
    fn walk(value: &Value, out: &mut Vec<String>) {
        let text = match value {
            Value::Str(s) => s.to_string(),
            Value::Content(c) => c.plain_text().to_string(),
            Value::Int(n) => n.to_string(),
            Value::Array(items) => {
                items.iter().for_each(|v| walk(v, out));
                return;
            }
            Value::Dict(items) => {
                items.iter().for_each(|(_, v)| walk(v, out));
                return;
            }
            _ => return,
        };
        out.push(text);
    }
    let mut out = Vec::new();
    for (_, value) in &call.args {
        walk(value, &mut out);
    }
    out
}

/// All words of a block with its footnotes.
fn all_text(block: &Block) -> String {
    let mut out = text::block_text(block);
    let mut copy = vec![block.clone()];
    text::visit(&mut copy, &mut |line| {
        for inline in line {
            if let Inline::Footnote { body, .. } = inline {
                for block in body.iter() {
                    out.push_str(&text::block_text(block));
                }
            }
        }
    });
    out
}

fn contains(words: &[String], part: &[String]) -> bool {
    part.is_empty() || words.windows(part.len()).any(|w| w == part)
}

/// How many of `words` are found, in order, in the given texts. Long texts
/// only count when three words in a row agree.
fn coverage(words: &[String], texts: &[Vec<String>]) -> usize {
    let mut at = 0;
    let mut found = 0;
    while at < words.len() {
        let mut best = 0;
        for text in texts {
            for start in 0..text.len() {
                let len = text[start..]
                    .iter()
                    .zip(&words[at..])
                    .take_while(|(a, b)| a == b)
                    .count();
                if len >= 3 || len == text.len() || len > 0 && text.len() <= 12 {
                    best = best.max(len);
                }
            }
        }
        if best > 0 {
            found += best;
            at += best;
            continue;
        }
        let word = words[at].as_str();
        let mark = word.len() == 1 || word.len() <= 2 && word.chars().all(|c| c.is_ascii_digit());
        if mark || words::FILLER.contains(&word) {
            found += 1;
        }
        at += 1;
    }
    found
}

/// Every text in the front matter, as words.
fn front_texts(front: &ir::Front) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    for line in [&front.title, &front.subtitle, &front.date] {
        out.push(text::words(line));
    }
    for a in &front.authors {
        for field in [
            Some(&a.name),
            a.email.as_ref(),
            a.orcid.as_ref(),
            a.url.as_ref(),
        ] {
            out.extend(field.map(|f| tokens(f)));
        }
        out.extend(a.note.as_ref().map(|n| text::words(n)));
    }
    out.extend(
        front
            .affiliations
            .iter()
            .map(|a| tokens(&people::describe(a))),
    );
    out.extend(front.asides.iter().map(|a| tokens(a)));
    for step in &front.history {
        out.push(tokens(&step.date));
        out.extend(words::STAGES.iter().map(|(w, _)| vec![w.to_string()]));
    }
    out.extend(front.abstract_.iter().map(text::block_words));
    for line in front.keywords.iter().chain(&front.thanks) {
        out.push(text::words(line));
    }
    out.retain(|t| !t.is_empty());
    out
}

/// Deals with what is left on the title page. Text goes to `unplaced`; other
/// blocks are returned for the start of the body.
fn leftovers(
    ctx: &mut Ctx,
    front: &mut ir::Front,
    items: &mut [Item],
    start: usize,
    told: &[Vec<String>],
    by_template: bool,
) -> Vec<Block> {
    let printed = front_texts(front);
    let last_used = items[..start].iter().rposition(|i| i.used || i.above);
    let mut out = Vec::new();
    let mut open: Option<(usize, Inlines)> = None;
    let mut dropped = Vec::new();
    // A run-in heading that waits for its text.
    let mut heading: Option<Inlines> = None;
    let mut unplaced: Vec<Inlines> = Vec::new();
    for (at, item) in items.iter_mut().enumerate() {
        // Below the title page, the paper's text goes on.
        if item.from_body && last_used.is_none_or(|last| at > last) {
            break;
        }
        if item.used {
            continue;
        }
        let mut texts: Vec<(Inlines, bool)> = Vec::new();
        match &item.what {
            What::Line(line) => {
                let mut notes = Vec::new();
                let mut body = Vec::new();
                for inline in line.body.clone() {
                    if by_template && !item.from_body {
                        take_notes(inline, &mut body, &mut notes);
                    } else {
                        body.push(inline);
                    }
                }
                texts.push((body, true));
                texts.extend(notes.into_iter().map(|n| (n, false)));
            }
            What::Block(Block::Rule) => {}
            What::Block(block) => {
                let own = !by_template || item.from_body || {
                    let words = text::block_words(block);
                    let sure = coverage(&words, &printed);
                    let given = coverage(&words, told);
                    !words.is_empty() && sure < words.len() && given * 10 >= words.len() * 6
                };
                if own {
                    match block {
                        // A list of highlights reads well as text, too.
                        Block::List(list) if by_template => {
                            let mut all = Inlines::new();
                            for entry in &list.items {
                                if !all.is_empty() {
                                    all.push(Inline::Break);
                                }
                                let line = super::inline::flatten(entry.body.clone());
                                all.extend(text::one_line(line));
                            }
                            texts.push((all, false));
                        }
                        block => out.push(block.clone()),
                    }
                }
            }
        }
        for (body, in_line) in texts {
            let body = text::trim(body, &[]);
            let words = text::words(&body);
            if by_template && !item.from_body {
                let lead = match &item.what {
                    What::Line(line) if in_line => page::lead(line),
                    _ => None,
                };
                let (own, words) = match lead {
                    Some((_, rest)) => (true, text::words(&rest)),
                    None => (false, words),
                };
                if own && words.is_empty() {
                    heading = Some(body);
                    continue;
                }
                if words.is_empty() || coverage(&words, &printed) >= words.len() {
                    heading = None;
                    continue;
                }
                let mut both = printed.clone();
                both.extend(told.iter().cloned());
                if coverage(&words, told) == 0 || coverage(&words, &both) * 10 < words.len() * 6 {
                    dropped.push(squeeze(&plain(&body)));
                    continue;
                }
            } else if text::is_blank(&body) {
                continue;
            }
            // Lines of one paragraph stay together.
            match &mut open {
                Some((par, line)) if *par == item.par && in_line => {
                    line.push(joint(item));
                    line.extend(body);
                }
                // Below a block that stays, so that the order is kept.
                _ if item.from_body && in_line && !out.is_empty() => {
                    unplaced.extend(open.take().map(|(_, line)| line));
                    out.push(Block::Par(body));
                }
                _ => {
                    unplaced.extend(open.take().map(|(_, line)| line));
                    let mut line = heading
                        .take()
                        .map(|mut h| {
                            h.push(Inline::Text(" ".into()));
                            h
                        })
                        .unwrap_or_default();
                    line.extend(body);
                    open = Some((item.par, line));
                }
            }
        }
    }
    unplaced.extend(open.take().map(|(_, line)| line));
    front.unplaced.extend(unplaced);
    // A licence is the author's choice, wherever it is printed.
    dropped.retain(|line| {
        let licence = line.contains("Creative Commons");
        if licence {
            front.asides.push(line.clone());
        }
        !licence
    });
    if !dropped.is_empty() {
        dropped.dedup();
        let list = shortened(dropped.join("; "));
        ctx.warn(format!(
            "Words that only the paper's template prints on the title page are left out: {list}"
        ));
    }
    out
}

/// What joins a line to the one before it in its paragraph.
fn joint(item: &Item) -> Inline {
    if item.glued {
        Inline::Text(" ".into())
    } else {
        Inline::Break
    }
}

/// Removes what was used from the text below the title page.
fn take_out(body: &mut [Block], items: &[Item], start: usize) {
    let mut tops: Vec<usize> = items[start..]
        .iter()
        .filter(|i| i.from_body && i.used)
        .map(|i| i.top)
        .collect();
    tops.dedup();
    for top in tops {
        let rest: Vec<Item> = items
            .iter()
            .filter(|i| i.from_body && i.top == top && !i.used)
            .cloned()
            .collect();
        if let Some(block) = body.get_mut(top) {
            let mut rest = restore(&rest);
            *block = match (rest.pop(), rest.is_empty()) {
                (Some(one), true) => one,
                (Some(last), false) => {
                    rest.push(last);
                    Block::Align(ir::Align::Left, rest)
                }
                // The block keeps its place in the count.
                (None, _) => Block::Par(Vec::new()),
            };
        }
    }
}

/// Turns lines back into paragraphs.
fn restore(items: &[Item]) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut last = None;
    for item in items {
        match &item.what {
            What::Line(line) => {
                if let (Some(Block::Par(body)), true) = (out.last_mut(), last == Some(item.par)) {
                    body.push(joint(item));
                    body.extend(line.body.clone());
                } else {
                    out.push(Block::Par(line.body.clone()));
                }
                last = Some(item.par);
            }
            What::Block(block) => {
                out.push(block.clone());
                last = None;
            }
        }
    }
    out
}

/// Takes what only the old journal or layout wants to have printed: `Received
/// 3 June 2025`, `Submission #142`, `Doctoral thesis, extended chapter`.
fn old_text(front: &mut ir::Front, line: &Inlines) -> bool {
    let line = squeeze(&plain(line).replace(text::GAP, " "));
    if let Some((before, found)) = words::history(&line) {
        if !before.is_empty() && !front.asides.contains(&before) {
            front.asides.push(before);
        }
        for step in found {
            if !front.history.contains(&step) {
                front.history.push(step);
            }
        }
        return true;
    }
    let old = words::is_kind_of_text(&line) || words::submission(&line).is_some();
    if old && !front.asides.contains(&line) {
        front.asides.push(line);
    }
    old
}

/// Drops lines drawn between paragraphs: they are part of the old layout.
fn without_rules(blocks: &mut Vec<Block>) {
    blocks.retain_mut(|block| match block {
        Block::Rule => false,
        Block::Align(_, inner) => {
            without_rules(inner);
            !inner.is_empty()
        }
        _ => true,
    });
}

/// Takes the marks of the title page out again.
fn clean(front: &mut ir::Front, body: &mut Vec<Block>) {
    let mut sweep = |line: &mut Inlines| {
        line.retain(|i| !matches!(i, Inline::Anchor(name) if name.starts_with("byetex-")));
        for inline in line.iter_mut() {
            if let Inline::Text(t) = inline {
                if t.contains(text::GAP) {
                    *t = t.replace(text::GAP, " ");
                }
            }
        }
    };
    // An abstract set in bold as a whole: the class does that, or does not.
    for at in 0..front.abstract_.len() {
        // Except for the title over an abstract in a second language.
        let title = matches!(front.abstract_.get(at + 1),
            Some(Block::Par(next)) if next.len() > 1 && matches!(next[0], Inline::Strong(_)));
        let short = text::block_words(&front.abstract_[at]).len() <= 40;
        if let (Block::Par(body), false) = (&mut front.abstract_[at], title && short) {
            *body = text::unbold(std::mem::take(body));
        }
    }
    text::visit(body, &mut sweep);
    text::visit(&mut front.abstract_, &mut sweep);
    for line in [&mut front.title, &mut front.subtitle, &mut front.date] {
        text::visit_inlines(line, &mut sweep);
    }
    for line in front
        .keywords
        .iter_mut()
        .chain(&mut front.thanks)
        .chain(&mut front.unplaced)
        .chain(front.authors.iter_mut().filter_map(|a| a.note.as_mut()))
    {
        text::visit_inlines(line, &mut sweep);
    }
    front.unplaced.retain(|l| !text::is_blank(l));
    front.thanks.retain(|l| !text::is_blank(l));
}

/// Lowers an argument to text. The template prints it as well, so what the
/// compiler is told about its elements must not count twice.
fn lower_inlines(
    ctx: &mut Ctx,
    content: &Content,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<Inlines> {
    let (nodes, open) = (ctx.nodes.len(), std::mem::take(&mut ctx.open));
    let out = ctx.plain_inlines(content, locator, styles);
    ctx.nodes.truncate(nodes);
    ctx.open = open;
    out
}

fn lower_blocks(
    ctx: &mut Ctx,
    content: &Content,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<Vec<Block>> {
    let (nodes, open) = (ctx.nodes.len(), std::mem::take(&mut ctx.open));
    let out = ctx.blocks(content, locator, styles);
    ctx.nodes.truncate(nodes);
    ctx.open = open;
    out
}
