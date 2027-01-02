//! Title page: who wrote what, by role.
//!
//! Three sources, in order of trust: the arguments of the template call
//! ([`call`], [`data`]), `set document(…)`, and what the paper prints before
//! its first section ([`page`]). What went into the front matter leaves the
//! body; what the template printed around it is the class's job; the rest
//! stays, as [`ir::Front::unplaced`].

mod block;
pub mod call;
mod data;
mod doubts;
mod guard;
mod heading;
mod judge;
mod kinds;
pub mod layout;
mod owned;
pub mod page;
pub mod people;
mod proof;
mod reader;
mod rows;
mod short;
pub mod shown;
mod signs;
mod tags;
pub mod text;
mod venue;
mod who;
mod wording;
pub mod words;

use typst::diag::SourceResult;
use typst::foundations::{Content, StyleChain, Value};
use typst::introspection::SplitLocator;
use typst::model::DocumentInfo;

use self::call::Call;
pub use self::guard::labelled;
use self::page::{Item, Lines, What};
use self::reader::Known;
use self::shown::Shown;
use self::tags::Tag;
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
    introduced: bool,
    pub runs: Vec<Run>,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            open: true,
            headings: 0,
            introduced: false,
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

    /// Whether the title page is over for certain.
    pub fn in_text(&self) -> bool {
        self.headings >= 2 || self.introduced || !self.open
    }

    /// The third real heading ends the watch: title and subtitle may be two.
    pub fn heading(&mut self, body: &[Inline]) {
        let word = plain(body);
        let small = word.to_lowercase();
        self.introduced |= ["introdu", "einleitung", "einführung", "введение"]
            .iter()
            .any(|w| small.contains(w));
        if words::lead(&word).is_none() && words::head(&word).is_none() {
            self.headings += 1;
            self.open = self.headings < 3;
        }
    }
}

/// Works out the title page and returns it with the paper's own text.
pub fn resolve(
    ctx: &mut Ctx,
    captured: &Captured<'_>,
    info: &DocumentInfo,
    mut parts: Parts,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<(ir::Front, Vec<Block>)> {
    ctx.watch.open = false;
    let runs = std::mem::take(&mut ctx.watch.runs);
    let mut front = ir::Front::default();

    let mut thanks = Vec::new();
    let mut told = Vec::new();
    let mut said = Vec::new();
    let mut linked = false;
    for call in &captured.calls {
        // The best call decides; others only fill what it left open.
        let before = (front.title.is_empty(), front.authors.is_empty());
        let mut next = ir::Front::default();
        let (more, sure) = data::fill(ctx, call, locator, styles, &mut next)?;
        if before == (true, true) || before.0 && !next.title.is_empty() {
            thanks = more;
            linked = sure;
            let texts = arguments(call);
            told = texts.iter().map(|t| tokens(t)).collect();
            told.retain(|words: &Vec<String>| !words.is_empty());
            said = texts;
            let old = std::mem::replace(&mut front, next);
            if front.authors.is_empty() {
                front.authors = old.authors;
                front.affiliations = old.affiliations;
            }
        } else if better_houses(&front, &next) {
            // The template knows the university, the paper only gives a town.
            front.authors = next.authors;
            front.affiliations = next.affiliations;
        }
    }
    let mut running = None;
    for (name, value) in captured.calls.iter().flat_map(|c| &c.args) {
        if running.is_none() && words::is_short_title_key(name) {
            let line = squeeze(&data::Data::read(ctx, value, locator, styles)?.plain());
            let shown = short::heads(&captured.pages.layout().print);
            running = Some(line).filter(|l| short::shows(&shown, l));
        }
    }
    // A page with the whole title before the chapter that has a template.
    let mut chapter = None;
    if let Some(title) = info.title.as_ref().filter(|_| !front.title.is_empty()) {
        let own = plain(&front.title);
        let [whole, part] = [title.as_str(), &own].map(layout::letters);
        let layout = captured.pages.layout();
        let first = whole != part && layout.page_of(title) == Some(0);
        let longer = !part.is_empty()
            && whole.len() > part.len()
            && whole.windows(part.len()).any(|w| w == part);
        if first && whole.len() > 11 && (longer || layout.page_of(&own).is_some_and(|p| p > 0)) {
            chapter = Some(own);
            front.title.clear();
            front.subtitle.clear();
        }
    }
    let by_template = !front.title.is_empty();
    if let Some(own) = chapter {
        // The template's page belongs to the text.
        let own = layout::letters(&own);
        let at = parts.before.iter().rposition(|b| match b {
            Block::Par(_) | Block::Heading { .. } => layout::letters(&all_text(b)) == own,
            _ => false,
        });
        if let Some(at) = at.filter(|at| *at > 0) {
            let mut rest = parts.before.split_off(at);
            let level = parts.body.iter().filter_map(heading_level).min();
            if let Some(Block::Par(body)) = rest.first_mut() {
                rest[0] = Block::Heading {
                    level: level.map_or(1, |l| l.saturating_sub(1).max(1)),
                    body: std::mem::take(body),
                    label: None,
                    numbered: true,
                    count: Vec::new(),
                };
            }
            rest.append(&mut parts.body);
            parts.body = rest;
        }
    }
    let trusted = captured
        .calls
        .iter()
        .any(|c| c.args.iter().any(|(name, _)| name == shown::ALL_SHOWN));

    let Parts {
        mut before,
        mut body,
        mut after,
        ..
    } = parts;
    let mut hidden = shown::Hidden::default();
    for blocks in [&mut before, &mut after] {
        text::visit(blocks, &mut text::free_notes);
    }
    // A template may set footnotes where Typst never prints them.
    for blocks in [&mut before, &mut after] {
        text::visit(blocks, &mut |line| {
            line.retain(|i| match i {
                Inline::Footnote { body, .. } => {
                    let said = plain(&text::footnote_text(body));
                    // The safety net tells the words that Typst lost.
                    let seen = captured.pages.prints(&said);
                    hidden.notes += usize::from(!seen);
                    seen
                }
                _ => true,
            });
        });
    }
    parts_of_abstract(&mut body);
    highlights_page(&mut before);
    highlights_page(&mut body);
    dates_as_lists(&mut before);
    dates_as_lists(&mut body);
    let called = heading::Told {
        title: info.title.as_deref(),
        authors: &info.author,
    };
    heading::typed_sections(&mut body, by_template && !front.title.is_empty());
    heading::people_as_lines(&mut body, &info.author);
    title_in_box(&mut body, &runs, &called);
    let end = front_end(&body);
    // The first headings may be the title and its second half.
    let headings = body
        .iter()
        .enumerate()
        .filter(|(_, b)| matches!(b, Block::Heading { .. } | Block::Align(..)));
    let next = headings
        .map(|(at, _)| at)
        .find(|at| *at > end && front_end(&body[*at..]) == 0 && subtitled(&body[*at..]) == 0);
    let next = next.unwrap_or(body.len()).max(end).min(end + 40);
    for blocks in [&mut before[..], &mut body[..next]] {
        marks_in_maths(blocks, &ctx.math_parts);
        notes_apart(blocks);
        family_first(blocks, &info.author);
        one_family_first(blocks);
    }
    // `= My paper` with the names below it, whatever level the sections have
    let title = match by_template {
        false => heading::title(&body, end, &before, &runs, &called),
        true => None,
    };
    let sections_below = title.as_ref().is_some_and(|t| t.sections_below);
    let first = !by_template && (title.is_some() || info.title.is_none());
    let lone = title.is_some();
    let end = if lone {
        let from = end + 1 + subtitled(&body[end + 1..]);
        from + front_end(&body[from..])
    } else {
        end
    };
    let foreign = heading::foreign(&body, end);
    let foreign: Vec<Block> = body.drain(end..end + foreign).collect();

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
    let mut authors = split_names(&info.author);
    if !trusted {
        shown::keep_back(&mut front, &shown, &mut hidden);
        shown::titles(&mut front, &shown);
        authors = shown::names(authors, &shown, &mut hidden);
    }

    let translated = std::mem::take(&mut front.translated);
    let given = proof::Given::of(&front, info);
    let layout = captured.pages.layout();
    let usual = Some(layout.usual).filter(|u| *u > 0.0);
    let known = Known {
        date: squeeze(&plain(&front.date)),
        told: front.authors.iter().map(|a| a.name.clone()).collect(),
        title: info.title.as_deref().unwrap_or_default().to_string(),
        authors,
        anonymous: shown.anonymous && front.authors.is_empty(),
        heading_title: match lone {
            true => body[..end].iter().find_map(heading_level),
            // A template prints no section above the paper.
            false if first => {
                let named = |b: &&Block| words::lead(&all_text(b)).is_none();
                let mut all = before.iter().filter(named).filter_map(heading_level);
                all.next().filter(|_| all.next().is_none())
            }
            false => None,
        },
        template: by_template,
        closed: end < body.len(),
        usual: usual.or(usual_size(&runs)).unwrap_or(10.0),
        foreign: {
            let language = layout.print.language(info.locale.unwrap_or_default());
            !language.rfc_3066().starts_with("en")
        },
    };
    for block in &mut body[..end] {
        text::visit_block(block, &mut |line| {
            text::visit_inlines(line, &mut text::free_notes)
        });
    }
    // With a complete template call the author's text holds no title page,
    // unless the call stands in it: `#show: style`, then `#frontmatter(…)`.
    let titled = |name: &Inlines| {
        let name = text::words(name);
        let blocks = body[..end].iter();
        name.len() > 1 && blocks.map(text::block_words).any(|w| contains(&w, &name))
    };
    let whole = by_template && !front.abstract_.is_empty() && !titled(&front.title);
    let mut lines = Lines::default();
    lines.add(&before, false, &runs);
    // `#align(right)[Ann Bee \ North College]` as the first line of the text
    let signed = whole
        && front.affiliations.is_empty()
        && body[..end]
            .iter()
            .position(|b| !text::block_words(b).is_empty())
            .is_some_and(|at| {
                let words = text::block_words(&body[at]);
                let name = |a: &ir::Author| contains(&words, &tokens(&a.name));
                words.len() <= 25 && front.authors.iter().any(name)
            });
    let whole = whole && !signed;
    if !whole {
        lines.add(&body[..end], true, &runs);
    }
    let mut items = lines.items;
    let sample = body[end..].iter().find_map(|b| match b {
        Block::Par(line) => Some(plain(line)).filter(|t| tokens(t).len() > 7),
        _ => None,
    });
    reader::locate(&mut items, layout, sample.as_deref());
    reader::tidy(&mut items);
    front.signs = signs::read(&mut items);
    rows::columns(&mut items);
    rows::split(&mut items, usual.unwrap_or(10.0));
    reader::beside_a_date(&mut items, &known);
    // `date: [Worked example]`: a date only because the template says so.
    if words::date(&known.date).is_none() && !known.date.is_empty() {
        // A title that the paper sets itself stands in its text.
        let own = captured.calls.first().is_some_and(|c| !c.has_body);
        items.retain(|i| i.from_body && !own || i.text().trim() != known.date);
    }
    // `T. Tanaka, H. Suzuki and J. Sato` below the names in their own letters
    let words_of = |t: &str| -> Vec<String> {
        let mut words = tokens(t);
        words.retain(|w| !people::AND.contains(&w.as_str()));
        words
    };
    let others = words_of(&std::mem::take(&mut front.others));
    let again = items.iter().position(|i| {
        !i.from_body && !others.is_empty() && i.line().is_some() && words_of(&i.text()) == others
    });
    let others = again.and_then(|at| match items.remove(at).what {
        What::Line(line) => Some(text::one_line(line.body)),
        _ => None,
    });
    let mut owned = owned::take(&mut items, &mut body);
    owned.extend(owned::notes(&mut items));
    let raw: Vec<Vec<Inlines>> = items.iter().map(with_notes).collect();
    let reading = reader::read(&mut front, &mut items, &known, linked);
    let start = reading.start;
    date_as_printed(&mut front, &items, &reading.tags);
    if front.authors.is_empty() && !known.anonymous {
        // `Ann Bee, North College` where nobody looks for names
        let mut lines: Vec<Item> = Vec::new();
        let mut from = Vec::new();
        for (at, item) in items[..start].iter().enumerate() {
            let text = item.text();
            if !item.used && words::is_place(&text) && people::byline(&text).is_some() {
                lines.push(item.clone());
                from.push(at);
            }
        }
        reader::people_at_end(&mut front, &mut lines, &known);
        for (line, at) in lines.into_iter().zip(from) {
            items[at].used |= line.used;
        }
    }
    if whole {
        // `#footnote(numbering: "*")[Both authors …]` before the first word
        let from = body.iter().position(|b| match b {
            Block::Par(line) => !text::plain_no_marks(line).trim().is_empty(),
            _ => true,
        });
        let from = from.unwrap_or(0);
        for block in &mut body[..from] {
            let Block::Par(line) = block else { continue };
            line.retain(|inline| {
                let Inline::Footnote {
                    body, label: None, ..
                } = inline
                else {
                    return true;
                };
                let note = text::footnote_text(body);
                printed.push(squeeze(&plain(&note)));
                hanging(&mut front, note, layout);
                false
            });
        }
    }
    // A note on the paper as a whole hangs on nothing.
    let titled_here = !front.title.is_empty();
    for (at, item) in items.iter_mut().enumerate().filter(|_| titled_here) {
        let notes = item.line().map(|l| {
            l.body.iter().filter_map(|i| match i {
                Inline::Footnote { body, .. } => Some(text::footnote_text(body)),
                _ => None,
            })
        });
        let notes: Vec<Inlines> = notes.into_iter().flatten().collect();
        if notes.is_empty() || !item.text().trim().is_empty() {
            if at >= start {
                break;
            }
            continue;
        }
        if at < start && item.used {
            continue;
        }
        front.thanks.extend(notes);
        item.used = true;
    }
    // `Index Terms--Lamps, fog.` with the note on the manuscript right behind it
    if let Some(mut last) = front.keywords.pop() {
        let about = |note: &Inlines| {
            let text = plain(note);
            words::history(&text).is_some() || who::tells(&front, &text)
        };
        let mut notes = Vec::new();
        while let Some(Inline::Footnote { body, label, .. }) = last.last() {
            let note = text::footnote_text(body);
            if label.is_some() || !about(&note) {
                break;
            }
            last.pop();
            notes.push(note);
        }
        front.keywords.push(last);
        front.thanks.extend(notes);
    }
    for note in std::mem::take(&mut front.thanks) {
        match guard::owner_of(&front, &plain(&note), layout) {
            Some(_) => hanging(&mut front, note, layout),
            None => front.thanks.push(note),
        }
    }
    if front.abstract_.is_empty() {
        let here = items.get(start).filter(|i| i.from_body);
        let from = here.map_or(end, |i| i.top);
        let _ = closing_abstract(&mut front, &mut body, from, &known, layout, &runs)
            || closing_abstract(&mut front, &mut after, 0, &known, layout, &runs);
    }
    // `Ingeborg Bee (Graz)` above, the whole address below the text.
    let towns = front.affiliations.iter().all(|a| {
        let line = people::describe(a);
        !words::is_place(&line) && !words::is_house(&line) && tokens(&line).len() <= 3
    });
    let above = match towns {
        true => std::mem::take(&mut front.affiliations),
        false => Vec::new(),
    };
    let whose: Vec<Vec<usize>> = front
        .authors
        .iter()
        .map(|a| a.affiliations.clone())
        .collect();
    if front.affiliations.is_empty() && !front.anonymous {
        for author in &mut front.authors {
            author.affiliations.clear();
        }
        let from = items
            .get(start)
            .filter(|i| i.from_body)
            .map_or(end, |i| i.top);
        if !address_list(&mut front, &mut body, from + 1)
            && !address_list(&mut front, &mut after, 0)
            && !below_text(&mut front, &mut body, from, &reading.marks)
        {
            signature(&mut front, &mut body, from, &known, layout, &runs);
            if front.affiliations.is_empty() {
                // The template may sign below the text and its references.
                after.insert(0, Block::Par(Vec::new()));
                signature(&mut front, &mut after, 0, &known, layout, &runs);
                after.remove(0);
            }
        }
    }
    sign_at_end(&mut front, &mut body, &reading.marks);
    if front.affiliations.is_empty() && !above.is_empty() {
        front.affiliations = above;
        for (author, ids) in front.authors.iter_mut().zip(whose) {
            author.affiliations = ids;
        }
    }
    owned::give(&mut front, owned);
    front.thanks.extend(others);
    name_as_subtitle(&mut front);
    contacts(&mut front, &mut items[..start]);
    page::translations(&mut front, &mut items[..start], &reading);
    if !translated.is_empty() {
        page::second_title(&mut front, &mut items[..start], translated);
    }
    front.abstract_.extend(heading::as_text(foreign));
    count_out(&mut front);
    let titled = !front.title.is_empty();
    fall_back(&mut front, info, &known);
    if front.authors.is_empty() && (hidden.any_author() || known.anonymous) {
        front.authors.push(shown::nobody(None));
        front.anonymous = true;
    }
    front.anonymous |= front.authors.iter().any(|a| shown::says_anonymous(&a.name));
    if front.anonymous {
        front.hidden = std::mem::take(&mut hidden.names);
    }
    if let Some(warning) = hidden.warning(front.anonymous) {
        ctx.warn(warning);
    }
    if titled && !by_template && front.authors.is_empty() {
        ctx.warn("The title page names no authors; please add them.");
    } else if reading.doubt {
        ctx.warn(
            "The names and addresses on the title page can be read in two ways; please check them.",
        );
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
    who::read(&mut front);
    bare_contacts(&mut front);
    guard::check(&mut front, layout, &reading.marks);
    guard::homes(&mut front);
    proof::check(&mut front, &given, layout);
    hidden_fields(&mut front);
    for at in 0..front.authors.len() {
        // Only the old society wants to know.
        let name = front.authors[at].name.clone();
        let cut = name
            .match_indices(", ")
            .find(|(i, _)| words::is_membership(&name[i + 2..]));
        if let Some((cut, _)) = cut {
            front.authors[at].name.truncate(cut);
            front.authors[at].membership = Some(name[cut + 2..].to_string());
        }
    }
    // `Kontakt: ann@x.org` was found with the address.
    let own_word = front.wording.corresponding.take();
    front.wording = wording::read(&front, &printed);
    front.wording.corresponding = front.wording.corresponding.take().or(own_word);

    for note in thanks {
        // Printed below the paper, it is already in the body.
        let words = tokens(&plain(&note));
        let on_page = before
            .iter()
            .any(|b| contains(&tokens(&all_text(b)), &words));
        let known = front.thanks.iter().any(|t| tokens(&plain(t)) == words);
        // `A. Bee is with North College`, which the classes print themselves.
        let own = words::is_with(&plain(&note)).is_some_and(|(_, place)| {
            let place = tokens(place);
            front
                .affiliations
                .iter()
                .any(|a| contains(&tokens(&people::describe(a)), &place))
        });
        let known = known || coverage(&words, &front_texts(&front)) >= words.len();
        if on_page && !known && !own && !words.is_empty() {
            front.thanks.push(text::one_line(note));
        }
    }

    // Lines of a table that the page helped to read.
    let known = front_texts(&front);
    let equal = front.authors.iter().any(|a| a.equal_contribution);
    let writes = front.authors.iter().any(|a| a.corresponding);
    front.unplaced.retain(|line| {
        let text = plain(line);
        let words = text::words(line);
        coverage(&words, &known) < words.len()
            && !(equal && words::says_equal(&text) || writes && words::says_corresponding(&text))
    });

    let kept = leftovers(&mut front, &mut items, &reading, &told, by_template);
    for line in std::mem::take(&mut front.unplaced) {
        if !old_text(&mut front, &line) {
            front.unplaced.push(line);
        }
    }
    let mut all: Vec<String> = [&before, &body, &after]
        .into_iter()
        .flatten()
        .map(all_text)
        .collect();
    // What stays in the text; the title page itself does not.
    let taken = items[..start]
        .iter()
        .rposition(|i| i.from_body)
        .map(|at| items[at].top)
        .filter(|_| !whole && (titled || !front.abstract_.is_empty()));
    let mut stays: Vec<String> = match taken {
        Some(top) => body.iter().skip(top + 1).map(all_text).collect(),
        None => all.clone(),
    };
    stays.extend(items[start..].iter().map(Item::text));
    // What the template sets above the text goes, unless `kept` has it.
    let top = taken.map_or(0, |top| top + 1);
    let mut goes_on: Vec<String> = body.iter().skip(top).chain(&after).map(all_text).collect();
    goes_on.extend(items[start..].iter().map(Item::text));
    bare_date(&mut front);
    lost(&mut front, &items[..start], &kept, &stays);
    unowned(&mut front);
    more_mails(&mut front, &raw[..start.min(raw.len())]);
    homeless_mails(&mut front, &items[..start]);
    once(&mut front);
    asides_of_abstract(&mut front);
    let below = std::mem::take(&mut front.page);
    front.page = page_lines(
        &raw[..start.min(raw.len())],
        &reading.tags,
        &front,
        &kept,
        &goes_on,
    );
    front.page.extend(below);
    addresses_again(&mut front);
    who::from_page(&mut front);
    statements(&mut front);
    let printed = front_texts(&front);
    all.extend(printed.iter().map(|words| words.concat()));
    let mut others = layout.others(&all);
    // A page of small pages, or one big drawing: no line is of a title page, and its
    // text reaches into what would be the margins. That is no small print.
    if front.authors.is_empty() && front.page.is_empty() && others.len() > 8 {
        others.clear();
    }
    for line in others {
        let line = furniture(&line);
        let words = tokens(&line);
        if words.is_empty() || coverage(&words, &printed) >= words.len() {
            continue;
        }
        if old_text(&mut front, &vec![Inline::Text(line.clone())]) {
            continue;
        }
        let mails = words::emails(&line).0;
        let asks = words::says_corresponding(&line) && words.len() <= 14;
        if asks && !mails.is_empty() && contact(&mut front, mails) {
            continue;
        }
        if words::says_thanks(&line) && words.len() > 4 {
            front.thanks.push(vec![Inline::Text(line)]);
        } else {
            aside(&mut front, &line);
        }
    }

    // The classes print the steps one by one.
    front.history.sort_by_key(|step| step.stage as u8);

    let mut text = kept;
    if !whole {
        take_out(&mut body, &items, start);
        let used = items[..start]
            .iter()
            .rposition(|i| i.from_body)
            .map(|at| items[at].top);
        body = match used {
            Some(top) if titled || !front.abstract_.is_empty() => {
                // The rest of the last block that we took something from.
                let tail: Vec<Item> = items[start..]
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
    // `= The chapter` below a cover page with a fuller title stays a section.
    let first = body.iter().find_map(|b| match b {
        Block::Heading { level, .. } => Some(*level),
        _ => None,
    });
    if sections_below && titled && first != Some(1) {
        raise_headings(&mut body);
    }
    if by_template {
        // Addresses at the end of the paper, as the AMS sets them.
        let mut printed = front_texts(&front);
        printed.extend(["url", "homepage", "website", "email", "address"].map(tokens));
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
        // `Received 3 May 2024` at the end, which the title page has now
        let mut dates: Vec<Vec<String>> = front.lines.iter().map(|l| tokens(l)).collect();
        dates.push(tokens(&plain(&front.date)));
        after.retain(|block| {
            let words = text::block_words(block);
            if words.len() > 2 && dates.contains(&words) {
                return false;
            }
            !own.iter().any(|t| contains(&words, t)) || coverage(&words, &printed) < words.len()
        });
    }
    body.extend(after);
    body.retain(|b| !matches!(b, Block::Par(line) if line.is_empty()));
    without_rules(&mut body);
    clean(&mut front, &mut body);
    // The small print at the foot of the first page.
    body.retain(|block| {
        let Block::Par(line) = block else {
            return true;
        };
        let told = words::is_permission(&squeeze(&plain(line)));
        if told {
            let lines = text::split(line, &|_| false, true);
            front
                .asides
                .extend(lines.iter().map(|l| squeeze(&plain(l))));
        }
        !told
    });
    for line in venue::read(&mut front) {
        if !front.asides.contains(&line) {
            front.asides.push(line);
        }
    }
    guard::no_people(&mut front);
    guard::one_place_each(&mut front);
    guard::loose_mails(&mut front);
    second_mails(&mut front);
    school_of_cover(&mut front);
    // `I agree that this version is checked …` says nothing of the paper.
    let thanks = std::mem::take(&mut front.thanks);
    for line in thanks {
        let said = squeeze(&plain(&line));
        match words::is_declaration(&said) {
            true => aside(&mut front, &said),
            false => front.thanks.push(line),
        }
    }
    guard::once(&mut front);
    guard::school_once(&mut front, captured.pages.layout());
    front.running = running;
    for line in front.unplaced.iter_mut().chain(&mut front.thanks) {
        half_bracket(line);
    }
    if let Some(last) = front.keywords.last_mut() {
        half_bracket(last);
    }
    if let Some(warning) = doubts::warning(&front, captured.pages.layout(), &reading.marks) {
        ctx.warn(warning);
    }
    short::read(&mut front.authors, &captured.pages.layout().print);
    Ok((front, body))
}

/// Whether a further call has the same authors, and houses for them where the
/// first one has none.
fn better_houses(front: &ir::Front, next: &ir::Front) -> bool {
    let names = |f: &ir::Front| {
        f.authors
            .iter()
            .map(|a| tokens(&a.name))
            .collect::<Vec<_>>()
    };
    let house = |a: &ir::Affiliation| {
        a.department.is_some() || a.institution.as_str() != "" && words::is_place(&a.institution)
    };
    !front.authors.is_empty()
        && names(front) == names(next)
        && !front.affiliations.iter().any(house)
        && next.affiliations.iter().any(house)
        && next.authors.iter().all(|a| !a.affiliations.is_empty())
}

/// Whether a note begins with what somebody is.
fn begins_with_role(text: &str) -> bool {
    let first = words::sentences(text.trim_start()).first().copied();
    let first = first.unwrap_or_default();
    let start: String = first.chars().take(60).collect();
    first.starts_with(char::is_alphabetic)
        && (words::says_corresponding(&start) || words::says_equal(&start))
}

/// `¹ North College * Equal contribution. † Corresponding author`: each note
/// is a line of its own.
fn notes_apart(blocks: &mut [Block]) {
    // Where a sign after a space begins such a note.
    let sign_at = |text: &str, after: &str| -> Option<usize> {
        let mut before = 'x';
        for (at, c) in text.char_indices() {
            let sign = people::is_symbol_char(c) || c == '#';
            // `a) Author to whom correspondence should be addressed`
            let letter = c.is_ascii_lowercase() && text[at + 1..].starts_with(')');
            if (sign || letter) && (before.is_whitespace() || at == 0) {
                let rest = match letter {
                    true => &text[at + 2..],
                    false => text[at..].trim_start_matches(c),
                };
                if begins_with_role(&format!("{rest}{after}")) {
                    return Some(at);
                }
            }
            before = c;
        }
        None
    };
    for block in blocks {
        text::visit_block(block, &mut |line| {
            let all = plain(line);
            if !words::says_corresponding(&all) && !words::says_equal(&all) {
                return;
            }
            let mut rest = std::mem::take(line);
            let mut out = Inlines::new();
            while !rest.is_empty() {
                let inline = rest.remove(0);
                let before = plain(&out);
                let fresh = before.trim().is_empty()
                    || matches!(out.last(), Some(Inline::Break))
                    || before.trim_end().ends_with(people::is_symbol_char);
                let ends = before.ends_with(char::is_whitespace) || before.ends_with(['.', ';']);
                let after = plain(&rest);
                match inline {
                    Inline::Text(t) => {
                        match sign_at(&t, &after).filter(|at| *at > 0 || ends && !fresh) {
                            Some(at) => {
                                out.push(Inline::Text(t[..at].trim_end().to_string()));
                                out.push(Inline::Break);
                                let c = t[at..].chars().next().map_or(0, char::len_utf8);
                                let run = match t[at + c..].starts_with(')') {
                                    true => c + 1,
                                    false => {
                                        let after = t[at..].trim_start_matches(&t[at..at + c]);
                                        t[at..].len() - after.len()
                                    }
                                };
                                out.push(Inline::Text(t[at..at + run].to_string()));
                                rest.insert(0, Inline::Text(t[at + run..].to_string()));
                            }
                            None => out.push(Inline::Text(t)),
                        }
                    }
                    Inline::Super(b) => {
                        let mark = plain(&b);
                        let mark = mark.trim();
                        let sign = mark.chars().count() <= 3
                            && !mark.contains(|c: char| c.is_ascii_digit());
                        if sign && ends && !fresh && begins_with_role(&after) {
                            out.push(Inline::Break);
                        }
                        out.push(Inline::Super(b));
                    }
                    inline => out.push(inline),
                }
            }
            *line = out;
        });
    }
}

/// `$"Ann Bee"^1$`, `Ann Bee $""^("a", *)$`: names and marks as text.
fn marks_in_maths(blocks: &mut [Block], parts: &[Inlines]) {
    for block in blocks {
        text::visit_block(block, &mut |line| {
            text::visit_inlines(line, &mut |line| {
                if !line.iter().any(|i| matches!(i, Inline::Math(_))) {
                    return;
                }
                let mut out = Inlines::new();
                let mut rest = std::mem::take(line).into_iter();
                while let Some(inline) = rest.next() {
                    let Inline::Math(tex) = &inline else {
                        out.push(inline);
                        continue;
                    };
                    // `$dagger$ Equal contribution.`, but not `the symbol
                    // $star$ stands for`.
                    let before = plain(&out);
                    let starts = before.is_empty()
                        || !before.ends_with(' ')
                        || before.trim_end().ends_with(['.', ',', ';', ')'])
                        || begins_with_role(&plain(rest.as_slice()));
                    let sign = people::sign_in_maths(tex).filter(|_| starts);
                    let text = sign.or_else(|| people::unmath(tex, parts));
                    out.extend(text.unwrap_or_else(|| vec![inline]));
                }
                *line = out;
            });
        });
    }
}

/// A note that hangs on nothing in the source. On the page its mark stands
/// behind some names.
fn hanging(front: &mut ir::Front, note: Inlines, layout: &layout::Layout) {
    let text = squeeze(&plain(&note));
    let lines = layout.lines();
    // `#footnote(numbering: _ => "1")[…]`: the page has the mark of the note
    // behind one of the names.
    if let Some(author) = guard::owner_of(front, &text, layout) {
        let author = &mut front.authors[author];
        if words::says_corresponding(&text) {
            author.corresponding = true;
            author.email = author.email.take().or(words::emails(&text).0.pop());
            return;
        }
        if author.note.is_none() {
            author.note = Some(note);
            return;
        }
    }
    let mark = |name: &str| {
        lines.iter().find_map(|line| {
            let line = squeeze(line);
            let rest = &line[line.find(name)? + name.len()..];
            let mark = rest.trim_start().chars().next();
            mark.filter(|c| people::is_symbol_char(*c))
        })
    };
    let marks: Vec<Option<char>> = front.authors.iter().map(|a| mark(&a.name)).collect();
    let with = |c: &char| marks.iter().filter(|m| **m == Some(*c)).count();
    let mut shared = marks.iter().flatten().copied().filter(|c| with(c) > 1);
    if words::says_equal(&text) && !front.authors.iter().any(|a| a.equal_contribution) {
        let shared = shared.next();
        let all = shared.is_none() && marks.iter().all(Option::is_none);
        if shared.is_some() || all && front.authors.len() == 2 {
            for (author, mark) in front.authors.iter_mut().zip(&marks) {
                author.equal_contribution = all || *mark == shared;
            }
            return;
        }
    }
    let mut owners = marks.iter().enumerate().filter(|(_, m)| m.is_some());
    if let (Some((at, _)), None) = (owners.next(), owners.next()) {
        let author = &mut front.authors[at];
        if words::says_corresponding(&text) {
            author.corresponding = true;
            author.email = author.email.take().or(words::emails(&text).0.pop());
            return;
        }
        if author.note.is_none() {
            author.note = Some(note);
            return;
        }
    }
    front.thanks.push(note);
}

/// `Bee, Ann`, where the document knows her as Ann Bee.
fn family_first(blocks: &mut [Block], authors: &[ecow::EcoString]) {
    let mut turned = Vec::new();
    for name in authors {
        for (at, _) in name.match_indices(' ') {
            let (given, family) = (name[..at].trim(), name[at..].trim());
            if !given.is_empty() && !family.is_empty() {
                turned.push((format!("{family}, {given}"), format!("{given} {family}")));
            }
        }
    }
    if turned.is_empty() {
        return;
    }
    for block in blocks {
        text::visit_block(block, &mut |line| {
            text::visit_inlines(line, &mut |line| {
                for inline in line {
                    let Inline::Text(text) = inline else { continue };
                    for (from, to) in &turned {
                        if text.contains(from) {
                            *text = text.replace(from.as_str(), to);
                        }
                    }
                }
            });
        });
    }
}

/// `Bee, Ann¹` on a line of its own, whoever the document says it is.
fn one_family_first(blocks: &mut [Block]) {
    let all: String = blocks.iter().map(text::block_text).collect();
    let mails = words::emails(&all).0.join(" ").to_lowercase();
    let word = |w: &str| {
        w.starts_with(char::is_uppercase)
            && w.chars().count() > 1
            && w.chars()
                .all(|c| c.is_alphabetic() || matches!(c, '-' | '’' | '\'' | '.'))
    };
    for block in blocks {
        text::visit_block(block, &mut |line| {
            let whole = text::squeeze(&text::plain_no_marks(line));
            let Some((family, given)) = whole.split_once(", ") else {
                return;
            };
            let marked = line
                .iter()
                .any(|i| matches!(i, Inline::Super(_) | Inline::Footnote { .. }));
            let known = words::is_given(given.split(' ').next().unwrap_or_default());
            let mailed = family.chars().count() > 3 && mails.contains(&family.to_lowercase());
            let turned = format!("{given} {family}");
            let fits = word(family)
                && given.split(' ').all(word)
                && given.split(' ').count() <= 2
                && (marked || known || mailed)
                && !words::is_given(family)
                && !words::is_place(family)
                && !words::is_place(given)
                && !words::is_country(given)
                && !words::is_degree(given)
                && words::is_name(&turned);
            if !fits {
                return;
            }
            *line = people::joined(line);
            text::visit_inlines(line, &mut |line| {
                for inline in line {
                    if let Inline::Text(text) = inline {
                        *text = text.replace(&whole, &turned);
                    }
                }
            });
        });
    }
}

/// The size most of these were set in.
fn usual_size(runs: &[Run]) -> Option<f64> {
    let mut sizes: Vec<(f64, usize)> = Vec::new();
    for run in runs {
        let weight = run.text.len();
        match sizes.iter_mut().find(|(s, _)| (*s - run.size).abs() < 0.05) {
            Some((_, w)) => *w += weight,
            None => sizes.push((run.size, weight)),
        }
    }
    sizes.into_iter().max_by_key(|(_, w)| *w).map(|(s, _)| s)
}

/// Index of the first section heading; words like `Abstract` do not count.
/// `*1. Introduction.* Umbrellas have ribs.`: a section without a heading.
fn runs_in(line: &Inlines) -> bool {
    let first = line
        .iter()
        .find(|i| !matches!(i, Inline::Anchor(_)) && !text::is_blank(std::slice::from_ref(i)));
    let Some(Inline::Strong(head) | Inline::Emph(head) | Inline::SmallCaps(head)) = first else {
        return false;
    };
    let head = plain(head);
    let bare = head.trim().trim_start_matches(['§', ' ']);
    let Some(rest) = ["1", "I"].iter().find_map(|n| bare.strip_prefix(n)) else {
        return false;
    };
    let name = rest.trim_start_matches(['.', ')', ' ', '\u{a0}', '\u{2002}', '\u{2003}']);
    name.len() < rest.len()
        && name.starts_with(char::is_uppercase)
        && tokens(name).len() <= 8
        && !name.contains([',', '@'])
        && !words::is_place(name)
        && (rest.starts_with('.') || !words::is_name(name))
}

/// `== Background` under `Abstract`, with the sections of the paper one level
/// above: these headings are words in bold.
fn parts_of_abstract(blocks: &mut [Block]) {
    // Without the word: a box, or lower headings before the first section.
    let mut inner = 0;
    let top = |b: &Block| matches!(b, Block::Heading { .. });
    let first = blocks.iter().position(top).unwrap_or(blocks.len());
    for block in &mut blocks[..first] {
        if let Block::Boxed(own) | Block::Align(_, own) = block {
            let parts = own.iter().filter_map(|b| match b {
                Block::Heading { body, .. } => Some(words::is_part(&plain(body))),
                _ => None,
            });
            let parts: Vec<bool> = parts.collect();
            if parts.len() >= 3 && parts.iter().all(|p| *p) {
                in_bold(own);
                inner += 1;
            }
        }
    }
    if inner > 0 {
        return;
    }
    let level = |b: &Block| match b {
        Block::Heading { level, .. } => Some(*level),
        _ => None,
    };
    let Some(first) = blocks.iter().position(|b| level(b).is_some()) else {
        return;
    };
    // The word itself may be the heading above them.
    let word =
        |b: &Block| words::lead(&text::block_words(b).join(" ")) == Some(words::Lead::Abstract);
    let first = first + usize::from(word(&blocks[first]));
    let above = blocks[..first].iter().rev();
    let mut above = above.filter(|b| !tokens(&text::block_text(b)).is_empty());
    let Some(own) = blocks.get(first).and_then(level) else {
        return;
    };
    let more = (first..blocks.len()).find(|&i| level(&blocks[i]).is_some_and(|l| l < own));
    let Some(end) = more.filter(|_| own > 1 && above.next().is_some_and(word)) else {
        return;
    };
    let part = |b: &Block| match b {
        Block::Heading { body, .. } => words::is_part(&plain(body)),
        _ => true,
    };
    if !blocks[first..end].iter().all(part) {
        return;
    }
    in_bold(&mut blocks[first..end]);
}

/// Elsevier's page of highlights repeats the title and the names between the
/// word and its list: the list goes back below the word.
fn highlights_page(blocks: &mut Vec<Block>) {
    let line = |b: &Block| match b {
        Block::Par(line) | Block::Heading { body: line, .. } => Some(squeeze(&plain(line))),
        _ => None,
    };
    let Some(at) = blocks
        .iter()
        .position(|b| line(b).is_some_and(|l| tokens(&l) == ["highlights"]))
    else {
        return;
    };
    let near = blocks.iter().skip(at + 1).take(8);
    let near = near.take_while(|b| match line(b) {
        Some(l) => tokens(&l).len() <= 60 && words::lead(&l).is_none(),
        None => !matches!(b, Block::Table(_) | Block::Figure(_)),
    });
    let list = near
        .enumerate()
        .find(|(_, b)| matches!(b, Block::List(_)))
        .map(|(n, _)| at + 1 + n);
    if let Some(list) = list.filter(|n| *n > at + 1) {
        let list = blocks.remove(list);
        blocks.insert(at + 1, list);
    }
}

/// `[12. März 2026]` is the twelfth item of a list to Typst.
fn dates_as_lists(blocks: &mut [Block]) {
    for block in blocks {
        match block {
            Block::Align(_, inner) | Block::Boxed(inner) => dates_as_lists(inner),
            Block::Table(_) => {}
            Block::List(list) if list.ordered && list.items.len() == 1 => {
                let number = list.items[0].number.unwrap_or(list.start);
                let [Block::Par(line)] = list.items[0].body.as_mut_slice() else {
                    continue;
                };
                let text = format!("{number}. {}", plain(line));
                let dated = tokens(&text).len() <= 4 && words::date(&text).is_some();
                // `2025. március 4.` in Hungarian
                let day = (1..=31).contains(&number) || (1900..2100).contains(&number);
                let day = day && !line.is_empty();
                if dated && day && !plain(line).starts_with(|c: char| c.is_ascii_digit()) {
                    let mut line = std::mem::take(line);
                    line.insert(0, Inline::Text(format!("{number}. ")));
                    *block = Block::Par(line);
                }
            }
            _ => {}
        }
    }
}

/// Headings as words in bold before their text.
fn in_bold(blocks: &mut [Block]) {
    for at in 0..blocks.len() {
        let Block::Heading { body, .. } = &blocks[at] else {
            continue;
        };
        let mut line = text::trim(text::unstyled(body.clone()), &['.', ':']);
        line.push(Inline::Text(".".into()));
        let mut line = vec![Inline::Strong(line)];
        if let Some(Block::Par(next)) = blocks.get_mut(at + 1) {
            line.push(Inline::Text(" ".into()));
            line.append(next);
        }
        blocks[at] = Block::Par(line);
    }
}

fn front_end(blocks: &[Block]) -> usize {
    fn is_section(block: &Block) -> bool {
        match block {
            Block::Heading { body, level, .. } => {
                *level > 0
                    && words::head(&plain(body)).is_none()
                    && !matches!(
                        words::lead(&plain(body)),
                        Some(words::Lead::Abstract | words::Lead::Keywords | words::Lead::Other)
                    )
            }
            Block::AppendixStart | Block::Series(_) | Block::Bibliography { .. } => true,
            Block::Align(_, inner) => inner.iter().any(is_section),
            Block::Par(line) => {
                let words = plain(line);
                // "Introduction" alone on a line, in any style.
                runs_in(line) || words::is_section(&words) && words.trim().len() > 4
            }
            _ => false,
        }
    }
    let ends = |at: usize| is_section(&blocks[at]) && !heading::names_author(blocks, at);
    (0..blocks.len())
        .find(|&at| ends(at))
        .unwrap_or(blocks.len())
}

/// A box over the text that holds the title as a heading, with the names below
/// it, is the head of the page and no section in a box.
fn title_in_box(body: &mut Vec<Block>, runs: &[Run], told: &heading::Told) {
    let Some(at) = body.iter().position(|b| !tokens(&all_text(b)).is_empty()) else {
        return;
    };
    let Block::Boxed(inner) = &body[at] else {
        return;
    };
    if front_end(inner) == inner.len() {
        return;
    }
    let mut open = body.clone();
    open.splice(at..=at, inner.iter().cloned());
    let end = front_end(&open);
    if heading::title(&open, end, &[], runs, told).is_some() {
        *body = open;
    }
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
    // `Corresponding author: ann@x.org` in a note whose mark leads nowhere
    let notes = std::mem::take(&mut front.thanks);
    for note in notes {
        let fits = |m: &Vec<String>| {
            let local = m.first().and_then(|m| m.split('@').next());
            let local = local.filter(|_| m.len() == 1);
            let mut names = front.authors.iter().map(|a| &a.name);
            local.is_some_and(|l| names.any(|n| people::fits_mail(n, l) > 0.6))
        };
        let mails = page::contact(&note).filter(fits);
        if !mails.is_some_and(|m| contact(front, m)) {
            front.thanks.push(note);
        }
    }
    // The same in a note on the title
    let title = std::mem::take(&mut front.title);
    for inline in title {
        let mails = match &inline {
            Inline::Footnote { body, .. } => {
                page::contact(&text::footnote_text(body)).filter(|m| m.len() == 1)
            }
            _ => None,
        };
        let owned = mails.is_some_and(|m| {
            let local = m[0].split('@').next().unwrap_or_default();
            let mut names = front.authors.iter().map(|a| &a.name);
            let one = front.authors.len() == 1;
            (one || names.any(|n| people::fits_mail(n, local) > 0.6)) && contact(front, m.clone())
        });
        if !owned {
            front.title.push(inline);
        }
    }
    let lines = std::mem::take(&mut front.unplaced);
    for line in lines {
        let found = page::contact(&line);
        // The address of a group belongs to none of its members.
        let group = found.as_ref().is_some_and(|m| m.len() == 1) && front.authors.len() > 1;
        let known = found.is_some_and(|mails| contact(front, mails));
        if !known && group {
            front.thanks.push(line);
        } else if !known {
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
            joined: false,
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

/// The university at the head of a thesis, whose author has no place yet.
fn school_of_cover(front: &mut ir::Front) {
    let [author] = front.authors.as_mut_slice() else {
        return;
    };
    let thesis = |line: &String| {
        words::is_supervision(line)
            || words::is_declaration(line)
            || words::is_thesis(line)
            || words::is_kind_of_thesis(&tokens(line))
    };
    let free = author.affiliations.is_empty() && front.affiliations.is_empty();
    if !free || !front.page.iter().chain(&front.asides).any(thesis) {
        return;
    }
    let school = front.page.iter().take(4).find(|line| {
        let words = tokens(line);
        let names = ["univers", "uniwers", "hochschul", "politecn", "politech"];
        // `PhD thesis in Law, University of Tarn` is a remark on the work.
        let works = ["thes", "thès", "tesi", "tese", "dissert", "arbeit"];
        let head = tokens(line.split(',').next().unwrap_or_default());
        (2..=10).contains(&words.len())
            && head.iter().any(|w| names.iter().any(|n| w.starts_with(n)))
            && !words.iter().any(|w| works.iter().any(|n| w.starts_with(n)))
            && words::is_place(line)
            && !thesis(line)
            && !words::is_part_of_thesis(line)
            && !line.contains([':', ';', '/', '@'])
            && !line.contains(|c: char| c.is_ascii_digit())
    });
    if let Some(school) = school {
        front.affiliations.push(words::affiliation(school));
        author.affiliations.push(0);
    }
}

/// A second address of somebody who has one goes with it.
fn second_mails(front: &mut ir::Front) {
    let printed = front.page.iter().cloned();
    let lines = front.unplaced.iter().chain(&front.thanks).map(|l| plain(l));
    let mut found: Vec<String> = Vec::new();
    for mail in printed.chain(lines).flat_map(|l| words::emails(&l).0) {
        if !found.contains(&mail) {
            found.push(mail);
        }
    }
    let said: Vec<String> = front
        .authors
        .iter()
        .flat_map(|a| a.note.iter().map(|n| plain(n)))
        .collect();
    found.retain(|m| {
        let own = front.authors.iter().any(|a| a.email.as_deref() == Some(m));
        !own && !said.iter().any(|n| n.contains(m.as_str()))
    });
    for mail in found {
        let local = mail.split('@').next().unwrap_or_default();
        // `jdoe@` may be an adviser's, `jado@` being Jane Doe's.
        let fits = |a: &&mut ir::Author| {
            let own = a.email.as_deref().and_then(|m| m.split('@').next());
            own.is_some_and(|own| own.eq_ignore_ascii_case(local))
        };
        let mut owners: Vec<&mut ir::Author> = front.authors.iter_mut().filter(fits).collect();
        let [owner] = owners.as_mut_slice() else {
            continue;
        };
        let note = owner.note.get_or_insert_default();
        if !note.is_empty() {
            note.push(Inline::Text(" ".into()));
        }
        note.push(Inline::Text(mail.clone()));
        let only = |line: &Inlines| {
            let (all, rest) = words::emails(&plain(line));
            all == [mail.clone()] && tokens(&rest).is_empty()
        };
        front.unplaced.retain(|l| !only(l));
        front.thanks.retain(|l| !only(l));
    }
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

/// `Correspondence … to Ann Bee (ann@x.org). The authors declare no conflicts of
/// interest. The study was funded by …`: whoever is written to has a field, and
/// what else the line says is still to be read on the page.
fn statements(front: &mut ir::Front) {
    let mut found: Vec<String> = Vec::new();
    // What is only told is not printed.
    let mut asides = std::mem::take(&mut front.asides);
    let mut printed = front_texts(front);
    for line in &front.page {
        let asks = |s: &str| words::says_corresponding(s) || s.contains('@');
        let all = words::sentences(line);
        let Some(last) = all.iter().rposition(|s| asks(s)) else {
            continue;
        };
        let says = |s: &&str| {
            let list = tokens(s);
            let small = s.split_whitespace();
            let small = small.filter(|w| w.starts_with(char::is_lowercase)).count();
            let new = coverage(&list, &printed) * 2 < list.len();
            list.len() > 4 && small > 2 && new && words::history(s).is_none()
        };
        let more: Vec<&str> = all[last + 1..].iter().map(|s| s.trim()).collect();
        let more: Vec<&str> = more.into_iter().filter(says).collect();
        if more.is_empty() {
            continue;
        }
        for aside in &mut asides {
            for sentence in &more {
                *aside = squeeze(&aside.replace(sentence, "").replace(" . ", " "));
            }
        }
        let more = more.iter().map(|s| s.trim_end_matches('.'));
        let text = more.collect::<Vec<_>>().join(". ") + ".";
        printed.push(tokens(&text));
        found.push(text);
    }
    asides.retain(|a| !tokens(a).is_empty());
    front.asides = asides;
    let notes = found.into_iter().map(|t| vec![Inline::Text(t)]);
    front.thanks.extend(notes);
}

/// What stands in the name or in a field of its own needs no note.
fn once(front: &mut ir::Front) {
    let notes = std::mem::take(&mut front.thanks);
    let printed = front_texts(front);
    let new = |l: &Inlines| !said_with_label(l, &printed);
    front.thanks = notes.into_iter().filter(new).collect();
    // `Funding: Supported by …` below the one author who has this note.
    let notes = front.authors.iter().filter_map(|a| a.note.as_ref());
    let notes: Vec<Vec<String>> = notes.map(|n| text::words(n)).collect();
    front.thanks.retain(|line| {
        let words = text::words(line);
        let label = plain(line)
            .split_once(':')
            .map_or(0, |(l, _)| tokens(l).len());
        let rest = words.get(label.min(3)..).unwrap_or_default();
        !notes
            .iter()
            .any(|n| !n.is_empty() && (*n == words || n == rest))
    });
    for author in &mut front.authors {
        let name = tokens(&author.name);
        // `Ann Bee in Graz`, who works at the University of Graz
        let homes = author.affiliations.iter();
        let homes = homes.filter_map(|&a| front.affiliations.get(a));
        let lines: Vec<String> = homes.map(people::describe).collect();
        let homes = tokens(&lines.join(" "));
        let known = |n: &Inlines| {
            let words = text::words(n);
            if lines.iter().any(|l| tokens(l) == words) {
                return true;
            }
            words.iter().all(|w| name.contains(w))
                || matches!(words.as_slice(), [word, town] if word == "in" && homes.contains(town))
        };
        if author.note.as_ref().is_some_and(known) {
            author.note = None;
        }
    }
    // `Now at South College` among the places is a note.
    for at in (0..front.affiliations.len()).rev() {
        let line = people::describe(&front.affiliations[at]);
        let whose = |a: &ir::Author| a.affiliations.contains(&at);
        let alone = |a: &ir::Author| whose(a) && a.affiliations.len() == 1;
        // `Members of the X Study Group are listed in the Supplement`
        let list = words::is_list_of_members(&line);
        if !list && (!words::is_status(&line) || front.authors.iter().any(alone)) {
            continue;
        }
        if !front.authors.iter().any(whose) {
            continue;
        }
        front.affiliations.remove(at);
        for author in &mut front.authors {
            if whose(author) {
                let said = author.note.as_ref().map(|n| tokens(&plain(n)));
                if !said.is_some_and(|s| contains(&s, &tokens(&line))) {
                    let note = author.note.get_or_insert_with(Vec::new);
                    if !note.is_empty() {
                        note.push(Inline::Text(". ".into()));
                    }
                    note.push(Inline::Text(line.as_str().into()));
                }
            }
            author.affiliations.retain(|a| *a != at);
            for a in author.affiliations.iter_mut().filter(|a| **a > at) {
                *a -= 1;
            }
        }
    }
    // `O. Bee, North College, Oslo` at the end of the paper
    let names: Vec<String> = front.authors.iter().map(|a| a.name.clone()).collect();
    for a in &mut front.affiliations {
        for field in [Some(&mut a.institution), a.department.as_mut()] {
            let Some(line) = field else { continue };
            let Some((who, rest)) = line.split_once(", ") else {
                continue;
            };
            let last = |n: &&String| {
                let own = tokens(n);
                // `Bee Widgets, Inc.` of Ann Bee is a house.
                let all = tokens(who);
                let only = all.iter().all(|w| w.chars().count() < 3 || own.contains(w));
                let ends = own.last().is_some_and(|l| all.last() == Some(l));
                let named = only && own.last().is_some_and(|l| all.contains(l));
                (ends || named) && people::refers(who, n)
            };
            if !words::is_place(who) && names.iter().any(|n| last(&n)) {
                *line = rest.to_string();
            }
        }
    }
    addresses_again(front);
}

/// `Authors' addresses: Ann Bee, North College, ann@x.org; …` below the page
/// that has them all.
fn addresses_again(front: &mut ir::Front) {
    let names: Vec<String> = front.authors.iter().map(|a| squeeze(&a.name)).collect();
    let mut thanks = std::mem::take(&mut front.thanks);
    // `North College, Oslo, Norway` there, without the town below the names
    let lines: Vec<String> = thanks.iter().map(|n| squeeze(&plain(n))).collect();
    for line in lines.iter().chain(&front.asides).chain(&front.page) {
        if words::emails(line).0.is_empty() {
            continue;
        }
        for place in &mut front.affiliations {
            let (None, Some(land)) = (&place.city, &place.country) else {
                continue;
            };
            let town = line
                .split_once(&format!("{}, ", place.institution))
                .and_then(|(_, rest)| rest.split_once(&format!(", {land}")))
                .map(|(town, _)| town)
                .filter(|t| tokens(t).len() <= 4 && !t.contains(['@', ';', ':', '.']));
            place.city = town.map(str::to_string);
        }
    }
    let printed = front_texts(front);
    let new = |line: &str| {
        let words: Vec<String> = tokens(line)
            .into_iter()
            .filter(|w| !words::FILLER.contains(&w.as_str()))
            .filter(|w| !matches!(w.as_str(), "contact" | "information" | "s"))
            .collect();
        let named = names.iter().filter(|n| line.contains(n.as_str())).count();
        named == 0 || words::emails(line).0.is_empty() || coverage(&words, &printed) < words.len()
    };
    thanks.retain(|note| new(&plain(note)));
    front.asides.retain(|line| new(line));
    front.thanks = thanks;
}

/// A printed line and the footnotes that hang on it.
fn with_notes(item: &Item) -> Vec<Inlines> {
    let Some(line) = item.line() else {
        return Vec::new();
    };
    let mut all = vec![line.body.clone()];
    text::visit_inlines(&mut line.body.clone(), &mut |body| {
        all.extend(body.iter().filter_map(|i| match i {
            Inline::Footnote { body, .. } => Some(text::footnote_text(body)),
            _ => None,
        }));
    });
    all
}

/// The lines of the title page that do not go on in the text.
fn page_lines(
    raw: &[Vec<Inlines>],
    tags: &[Tag],
    front: &ir::Front,
    kept: &[Block],
    stays: &[String],
) -> Vec<String> {
    let keywords: Vec<String> = front.keywords.iter().map(|k| plain(k)).collect();
    let abstract_: Vec<String> = front.abstract_.iter().flat_map(text::block_words).collect();
    let there = stays.iter().cloned().chain(kept.iter().map(all_text));
    let there: String = there.map(|t| tokens(&t).concat()).collect();
    let mut out: Vec<String> = Vec::new();
    for (lines, tag) in raw.iter().zip(tags) {
        if matches!(tag, Tag::Abstract | Tag::Body) {
            continue;
        }
        for mut line in lines.iter().cloned() {
            // Formulas are written anew, and marks are no words.
            text::visit_inlines(&mut line, &mut |b| {
                b.retain(|i| !matches!(i, Inline::Math(_)));
            });
            let line = squeeze(&text::plain_no_marks(&line));
            let words = tokens(&line).concat();
            let line = match words::lead_prefix(&line) {
                Some((_, len)) => line.get(len..).unwrap_or(&line).to_string(),
                None => line,
            };
            let label = *tag == Tag::Keywords && {
                // `Keywords and phrases toast, butter`
                let words = tokens(&line);
                let own = |w: &&String| keywords.iter().any(|k| tokens(k).contains(w));
                let last = words.iter().rposition(|w| !own(&w));
                last.is_none_or(|at| at < 6)
            };
            // Formulas in the abstract are written in another way.
            let all = tokens(&line);
            let summary = all.len() > 30
                && all.iter().filter(|w| abstract_.contains(*w)).count() * 10 >= all.len() * 9;
            // The classes say who it is.
            let writes = front.authors.iter().any(|a| a.corresponding)
                && words::says_corresponding(&line)
                && {
                    let (mails, rest) = words::emails(&line);
                    let own = |m: &String| {
                        let mut all = front.authors.iter().filter_map(|a| a.email.as_ref());
                        all.any(|e| e == m)
                    };
                    let rest = tokens(&rest);
                    // `Correspondence to Dr A. Bee`: no class prints the title.
                    let title = |w: &String| {
                        ["dr", "prof", "professor", "mr", "ms", "mrs"].contains(&w.as_str())
                    };
                    rest.len() <= 8
                        && !rest.iter().any(title)
                        && !line.contains(": ")
                        && mails.iter().all(own)
                };
            // `© The authors.`: the words alone may stand anywhere.
            let there = there.contains(&words) && !line.starts_with('©');
            let known = summary || writes || words::lead(&line).is_some() || there;
            if !words.is_empty() && !label && !known && !out.contains(&line) {
                out.push(line);
            }
        }
    }
    out
}

/// Printed addresses that found nobody are told, whatever happened to their
/// lines.
fn homeless_mails(front: &mut ir::Front, items: &[Item]) {
    // `The author can be reached at ann@x.org` among the thanks
    if let [author] = front.authors.as_mut_slice() {
        let says = |l: &&Inlines| plain(l).to_lowercase().contains("author");
        let told = front.thanks.iter().filter(says);
        let mut mails = told.flat_map(|l| words::emails(&plain(l)).0);
        if let (None, Some(mail), None) = (&author.email, mails.next(), mails.next()) {
            author.email = Some(mail);
        }
    }
    // `Correspondence … to Ann Bee, North College. Email: ann@x.org`
    for note in &front.thanks {
        let note = plain(note);
        let parts = words::sentences(&note);
        let Some(from) = parts.iter().rposition(|s| words::says_corresponding(s)) else {
            continue;
        };
        let part = parts[from..].join(" ");
        let mails = words::emails(&part).0;
        let [mail] = mails.as_slice() else {
            continue;
        };
        let part = part.to_lowercase();
        let mut named = front
            .authors
            .iter_mut()
            .filter(|a| part.contains(&a.name.to_lowercase()));
        if let (Some(author), None) = (named.next(), named.next()) {
            if author.email.is_none() {
                author.email = Some(mail.clone());
                author.corresponding = true;
            }
        }
    }
    let mut known: Vec<String> = front.asides.clone();
    known.extend(front.unplaced.iter().chain(&front.thanks).map(|l| plain(l)));
    for author in &front.authors {
        known.extend(author.email.clone());
        known.extend(author.note.as_ref().map(|n| plain(n)));
    }
    let mut known = known.join("\n").to_lowercase();
    for item in items.iter().filter(|i| i.used) {
        // `¹ann@x.org` is no other address.
        let Some(text) = item.line().map(|l| text::plain_no_marks(&l.body)) else {
            continue;
        };
        // `[first].[last]@x.org`
        if ["]@", "}@", ">@"].iter().any(|p| text.contains(p)) {
            continue;
        }
        for mail in words::emails(&text).0 {
            if !known.contains(&mail.to_lowercase()) {
                known.push_str(&mail.to_lowercase());
                front.asides.push(mail);
            }
        }
    }
}

/// `(ann@x.org, office@x.org)` behind one name: the classes take one address,
/// the others become a note on her.
fn more_mails(front: &mut ir::Front, lines: &[Vec<Inlines>]) {
    let own: Vec<String> = (front.authors.iter())
        .filter_map(|a| a.email.as_ref().map(|m| m.to_lowercase()))
        .collect();
    for line in lines.iter().flatten() {
        let (mut mails, _) = page::line_mails(line);
        mails.dedup();
        let known = |m: &String| own.contains(&m.to_lowercase());
        let (known, more): (Vec<String>, Vec<String>) = mails.into_iter().partition(known);
        let ([one], false) = (known.as_slice(), more.is_empty()) else {
            continue;
        };
        let whose = |a: &&mut ir::Author| {
            a.email
                .as_ref()
                .is_some_and(|m| m.eq_ignore_ascii_case(one))
        };
        let mut found = front.authors.iter_mut().filter(whose);
        let (Some(author), None) = (found.next(), found.next()) else {
            continue;
        };
        let note = author.note.get_or_insert_with(Vec::new);
        let said = plain(note);
        for mail in more.iter().filter(|m| !said.contains(m.as_str())) {
            if !note.is_empty() {
                note.push(Inline::Text("; ".into()));
            }
            note.push(Inline::Text(mail.clone()));
        }
        // Told as nobody's, or with the whole line.
        let printed = front_texts(&ir::Front {
            asides: Vec::new(),
            ..front.clone()
        });
        front
            .unplaced
            .retain(|l| !more.contains(&squeeze(&plain(l))));
        front.asides.retain(|line| {
            let words = tokens(line);
            !more.iter().any(|m| line.contains(m.as_str()))
                || coverage(&words, &printed) < words.len()
        });
    }
}

/// A template that is given the first of September may print `September 2023`:
/// the page's own words are the date, not the value behind them.
fn date_as_printed(front: &mut ir::Front, items: &[Item], tags: &[Tag]) {
    let given = plain(&front.date);
    let Some(year) = words::date(&given) else {
        return;
    };
    // `30 de Junio de 2025`, `Last updated: 30 / 06 / 2025` for a date that the
    // template wrote itself
    let digits = |t: &str| -> Vec<u32> {
        let parts = t.split(|c: char| !c.is_ascii_digit());
        parts.filter_map(|p| p.parse().ok()).collect()
    };
    let numbers = digits(&given);
    let typed = items.iter().any(|i| i.text().contains(given.trim()));
    let same_day = |text: &str| {
        let there = digits(text);
        !typed
            && numbers.len() == 2
            && text.chars().count() <= 80
            && numbers.iter().all(|n| there.contains(n))
    };
    let line = |(item, tag): (&Item, &Tag)| {
        let body = &item.line().filter(|_| *tag == Tag::Date)?.body;
        let text = squeeze(&plain(body));
        let same = words::date(&text) == Some(year) && words::history(&text).is_none();
        let short = tokens(&text).len() <= tokens(&given).len();
        (same && short || same_day(&text)).then(|| body.clone())
    };
    let all: Vec<Inlines> = items.iter().zip(tags).filter_map(line).collect();
    let said = |l: &Inlines| tokens(&plain(l)) == tokens(&given);
    if let ([one], false) = (all.as_slice(), all.iter().any(said)) {
        front.date = text::one_line(one.clone());
    }
    // `Abgabedatum: 1.9.2026`, `Lorne, den 01.09.2026`, `09.2026`
    let month = (1..=12).find(|m| given.starts_with(data::MONTHS[*m as usize - 1]));
    let (true, [day, _], Some(month)) = (all.is_empty() && !typed, &numbers[..], month) else {
        return;
    };
    let year = year as u32;
    let printed = items.iter().find_map(|item| {
        let text = squeeze(&item.text());
        let from = text.find(|c: char| c.is_ascii_digit())?;
        let (lead, date) = text.split_at(from);
        let there = digits(date);
        let whole = [
            [*day, month, year],
            [month, *day, year],
            [year, month, *day],
        ];
        let fits =
            whole.iter().any(|w| *w == there[..]) || lead.is_empty() && there == [month, year];
        let bare = !date.contains(|c: char| c.is_alphabetic());
        (fits && bare && tokens(lead).len() <= 8).then(|| date.trim().to_string())
    });
    if let Some(date) = printed {
        front.date = vec![Inline::Text(date)];
    }
}

/// `(JEL J23, J31)` read from its first word on: the bracket that is left closes
/// nothing.
fn half_bracket(line: &mut Inlines) {
    let text = plain(line);
    let text = text.trim_end();
    let count = |c: char| text.matches(c).count();
    if text.ends_with(')') && count(')') == count('(') + 1 {
        let bare = text.len() - 1;
        let more = text[..bare].ends_with(')');
        if !more {
            text::trim_end(line, &[')']);
        }
    }
}

/// `Kontakt: ann@x.org`, whose address is the author's e-mail by now: the word
/// alone says who is written to.
fn bare_contacts(front: &mut ir::Front) {
    let word = |note: &Inlines| {
        let text = plain(note);
        let text = text.trim_matches(|c: char| !c.is_alphanumeric());
        let contact = matches!(words::head(text), Some(words::Head::Contact));
        (contact && tokens(text).len() <= 3).then(|| text.to_string())
    };
    for author in &mut front.authors {
        let found = author.note.as_ref().and_then(word);
        let Some(word) = found.filter(|_| author.email.is_some()) else {
            continue;
        };
        author.note = None;
        author.corresponding = true;
        front.wording.corresponding.get_or_insert(word);
    }
    if front.authors.iter().any(|a| a.email.is_some()) {
        front.thanks.retain(|n| word(n).is_none());
    }
}

/// `_Dated: May 3, 2026_` as the date alone.
fn bare_date(front: &mut ir::Front) {
    // `date: (received: "4 June", accepted: "2 July")` in the call
    let steps: Vec<String> = front.history.iter().flat_map(|s| tokens(&s.date)).collect();
    let date = tokens(&plain(&front.date));
    if !steps.is_empty() && date.iter().all(|word| steps.contains(word)) {
        front.date.clear();
    }
    // `*Date:* May 2026`
    if let [Inline::Emph(word) | Inline::Strong(word), rest @ ..] = front.date.as_slice() {
        let word = squeeze(&plain(word)).to_lowercase();
        if !rest.is_empty() && ["date:", "dated:", "datum:", "fecha:"].contains(&word.as_str()) {
            front.date = text::trim(rest.to_vec(), &[]);
        }
    }
    for word in ["Dated: ", "Date: ", "Datum: ", "Fecha: "] {
        // `_Dated: May 3, 2026_`
        if let [Inline::Emph(all) | Inline::Strong(all)] = front.date.as_mut_slice() {
            front.date = std::mem::take(all);
        }
        if let Some(Inline::Text(t)) = front.date.first_mut() {
            if let Some(rest) = t.strip_prefix(word) {
                *t = rest.to_string();
            }
        }
    }
}

/// `We show …. © 2026 The Authors` in one line: the abstract is no aside.
fn asides_of_abstract(front: &mut ir::Front) {
    let summary: Vec<String> = front.abstract_.iter().flat_map(text::block_words).collect();
    for aside in front.asides.iter_mut().filter(|a| tokens(a).len() > 12) {
        let parts = words::sentences(aside).into_iter();
        let own = |s: &&str| {
            let words = tokens(s);
            words.len() < 5 || !words.iter().all(|w| summary.contains(w))
        };
        let left: Vec<&str> = parts.filter(own).collect();
        *aside = left.join(". ");
    }
    front.asides.retain(|a| !a.trim().is_empty());
}

/// Footnotes on the title are thanks; how the title looks is not our matter.
fn settle(front: &mut ir::Front) {
    bare_date(front);
    mails_in_places(front);
    notes_on_several(front);
    one_long_note(front);
    // `(Received 3 June; accepted 14 August)` is no date of the paper.
    if old_text(front, &front.date.clone()) {
        front.date.clear();
    }
    // `2020 Mathematics Subject Classification. 78A10. Key words. Snow, light.`
    // in a note on the first page, as AMS journals have it.
    let mut found = Vec::new();
    for note in std::mem::take(&mut front.thanks) {
        let parts = page::split_leads(note.clone());
        let kind = |p: &Inlines| page::lead(&page::Line::of(p.clone()));
        let known = |p: &Inlines| {
            matches!(kind(p), Some((words::Lead::Keywords, _))) || words::is_codes(&plain(p))
        };
        if !front.keywords.is_empty() || parts.is_empty() || !parts.iter().all(known) {
            front.thanks.push(note);
            continue;
        }
        for part in parts {
            match kind(&part) {
                Some((words::Lead::Keywords, rest)) => found.extend(data::keyword_line(rest)),
                _ => front.unplaced.push(text::trim(part, &[])),
            }
        }
    }
    if front.keywords.is_empty() {
        front.keywords = found;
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
    let kept = text::one_line(kept);
    front.title = crate::lower::inline::tidy(text::regular(kept));
    // Such a note may hang on the title.
    one_long_note(front);
    front.subtitle = {
        let subtitle = std::mem::take(&mut front.subtitle);
        text::one_line(text::unstyled(uncolored(subtitle)))
    };
    // `― In Two Parts ―`
    let dashes = ['—', '–', '―'];
    let line = plain(&front.subtitle);
    if line.trim().starts_with(dashes) && line.trim().ends_with(dashes) {
        front.subtitle = text::trim(std::mem::take(&mut front.subtitle), &dashes);
    }
    // A line below the title that turned out to be the subtitle.
    let above = [text::words(&front.title), text::words(&front.subtitle)];
    front.thanks.retain(|note| {
        let words = text::words(note);
        words.len() < 3 || !above.iter().any(|t| contains(t, &words))
    });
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
        Inline::Link { url, body } => kept.push(Inline::Link {
            url,
            body: inner(body),
        }),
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
pub fn coverage(words: &[String], texts: &[Vec<String>]) -> usize {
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

/// A place where none of the authors works, though they have others: the
/// sponsor, or the short form of an address in a footnote.
fn unowned(front: &mut ir::Front) {
    // `North College` below the name, the whole address in the footnote.
    let lines = front.affiliations.iter();
    let lines: Vec<String> = lines
        .map(|a| format!(" {} ", tokens(&people::describe(a)).join(" ")))
        .collect();
    for author in &mut front.authors {
        let all = author.affiliations.clone();
        let line = |at: usize| lines.get(at).map(String::as_str).unwrap_or_default();
        author.affiliations.retain(|&at| {
            let longer = |&o: &usize| line(o).len() > line(at).len() && line(o).contains(line(at));
            !all.iter().any(longer)
        });
    }
    let used: Vec<bool> = (0..front.affiliations.len())
        .map(|at| front.authors.iter().any(|a| a.affiliations.contains(&at)))
        .collect();
    if !used.contains(&true) {
        return;
    }
    let new = |at: usize| used.iter().take(at).filter(|u| **u).count();
    for author in &mut front.authors {
        author.affiliations.iter_mut().for_each(|a| *a = new(*a));
    }
    let mut kept = used.iter();
    let all = std::mem::take(&mut front.affiliations);
    let (own, other): (Vec<_>, Vec<_>) = all
        .into_iter()
        .partition(|_| kept.next().copied().unwrap_or(true));
    front.affiliations = own;
    let mut known: Vec<String> = front.asides.iter().flat_map(|a| tokens(a)).collect();
    known.extend(
        front
            .affiliations
            .iter()
            .flat_map(|a| tokens(&people::describe(a))),
    );
    for line in other.iter().map(people::describe) {
        let new = |w: &String| w.chars().count() > 2 && w != "and" && !known.contains(w);
        if tokens(&line).iter().any(new) {
            aside(front, &line);
        }
    }
}

/// A web address that nothing printed has as a whole, whatever its words.
fn is_new_link(line: &str, printed: &[Vec<String>]) -> bool {
    let words = tokens(line);
    line.contains("://")
        && !line.contains(' ')
        && !line.contains("orcid.org")
        && !printed
            .iter()
            .any(|t| t.windows(words.len().max(1)).any(|w| w == words))
}

/// `A. Bee is with North College. C. Dee is with the Lamp Institute.`, all of
/// which stands in the fields: the classes write such sentences themselves.
pub fn says_where(front: &ir::Front, line: &str) -> bool {
    let (mails, rest) = words::emails(line);
    let own = |m: &String| front.authors.iter().any(|a| a.email.as_ref() == Some(m));
    let parts: Vec<&str> = words::sentences(&rest)
        .into_iter()
        .filter(|s| !tokens(s).is_empty())
        .collect();
    let places: Vec<String> = front.affiliations.iter().map(people::describe).collect();
    let printed = front_texts(front);
    let known = |s: &&str| {
        let Some((names, place)) = words::is_with(s) else {
            let words = tokens(s);
            let dates = words::history(s).is_some_and(|(before, steps)| {
                tokens(&before).len() <= 1 && steps.iter().all(|s| front.history.contains(s))
            });
            return dates || coverage(&words, &printed) >= words.len();
        };
        let place = tokens(place);
        // `(e-mail:`
        let over = s.split_once('(').map(|(_, t)| tokens(t).len());
        names_all(front, names)
            && over.unwrap_or(0) <= 3
            && places.iter().any(|p| {
                let there = tokens(p);
                place.iter().all(|w| there.contains(w))
            })
    };
    let says = parts.iter().any(|s| words::is_with(s).is_some());
    says && mails.iter().all(own) && parts.iter().all(known)
}

/// Lines that were read, but of which more than a word is nowhere now: they
/// stay as comments, because no word of the title page may get lost.
fn lost(front: &mut ir::Front, items: &[Item], kept: &[Block], body: &[String]) {
    let mut seen = front.clone();
    // How the old layout wants to be cited names everybody again.
    seen.asides.retain(|a| !words::is_citation(a));
    // An address of nobody is printed nowhere.
    let mut at = 0;
    seen.affiliations.retain(|_| {
        at += 1;
        front
            .authors
            .iter()
            .any(|a| a.affiliations.contains(&(at - 1)))
    });
    let mut bag: std::collections::HashSet<String> =
        front_texts(&seen).into_iter().flatten().collect();
    bag.extend(front.unplaced.iter().flat_map(|l| text::words(l)));
    bag.extend(kept.iter().flat_map(text::block_words));
    for step in &front.history {
        bag.extend(tokens(&step.word));
    }
    if let Some(e) = &front.event {
        bag.extend(
            [&e.year, &e.doi, &e.isbn, &e.journal]
                .into_iter()
                .flat_map(|t| tokens(t)),
        );
    }
    let all = bag.iter().map(String::as_str).collect::<Vec<_>>().join(" ");
    for item in items.iter().filter(|i| i.used && i.line().is_some()) {
        let line = item.text();
        if words::lead(&line).is_some() || words::head(&line).is_some() {
            continue;
        }
        // `* Correspondence: a@b.org; Tel.: +1-555-0100`
        let digits = |t: &str| t.chars().filter(char::is_ascii_digit).collect::<String>();
        let calls = line
            .split([';', ','])
            .map(str::trim)
            .filter(|p| words::is_phone(p));
        let calls: Vec<String> = calls.map(str::to_string).collect();
        let mut whole = false;
        for call in &calls {
            let number = digits(call);
            if !front_texts(&seen)
                .iter()
                .any(|t| digits(&t.concat()).contains(&number))
            {
                // `Corresponding author. ann@x.org, +00 555 0100`
                if tokens(&line).len() <= 16 {
                    aside(front, &squeeze(&line));
                    whole = true;
                    break;
                }
                aside(front, call.trim_end_matches('.'));
            }
        }
        if whole {
            continue;
        }
        // Without marks and without the word in front.
        let inlines = item.line().map(|l| l.body.clone()).unwrap_or_default();
        let bare = squeeze(&text::plain_no_marks(&inlines));
        let from = words::lead_prefix(&bare).map(|(_, at)| at);
        let from = from
            .or(words::head_prefix(&bare).map(|(_, at)| at))
            .unwrap_or(0);
        if says_where(front, &bare) {
            continue;
        }
        let words: Vec<String> = tokens(bare.get(from..).unwrap_or(&bare));
        let unmarked = |w: &str| {
            let sign = |c: char| !c.is_alphabetic() || ('Ⓐ'..='ⓩ').contains(&c);
            let bare = w.trim_matches(sign);
            bare.chars().count() > 2 && all.contains(bare)
        };
        if is_new_link(&bare, &front_texts(front)) && !front.asides.contains(&bare) {
            aside(front, &bare);
            continue;
        }
        let missing: Vec<&String> = words
            .iter()
            .filter(|w| w.chars().count() > 2 || w.parse::<u32>().is_ok_and(|n| n > 9))
            .filter(|w| !words::FILLER.contains(&w.as_str()) && !bag.contains(*w))
            .filter(|w| !all.contains(w.as_str()) && !unmarked(w))
            .filter(|w| !calls.iter().any(|c| c.to_lowercase().contains(w.as_str())))
            .collect();
        let equal = words::says_equal(&line) || words::says_corresponding(&line);
        let few = if equal { 3 } else { 1 };
        if missing.len() > few {
            let joined = words.concat();
            if body.iter().any(|b| tokens(b).concat().contains(&joined)) {
                continue;
            }
            aside(front, &squeeze(&line));
        }
    }
}

fn heading_level(block: &Block) -> Option<usize> {
    match block {
        Block::Heading { level, .. } => Some(*level),
        Block::Align(_, inner) => inner.iter().find_map(heading_level),
        _ => None,
    }
}

/// `Dahl, Bo` right below the title is the author who is told of further down,
/// and `Bachelor's Thesis` no part of the title.
fn name_as_subtitle(front: &mut ir::Front) {
    let words = |t: &str| {
        let mut all = tokens(t);
        all.sort();
        all
    };
    let own = words(&plain(&front.subtitle));
    let same = |a: &ir::Author| {
        let all = tokens(&a.name);
        words(&a.name) == own || all.len() > own.len() && words(&all[1..].join(" ")) == own
    };
    // `Bakalářská práce` is what kind of work it is.
    let kind = words::is_kind_of_thesis(&tokens(&plain(&front.subtitle)));
    if kind || own.len() > 1 && front.authors.iter().any(same) {
        front.subtitle.clear();
    }
}

/// Whether a smaller heading stands right below the title: `=== In Two Parts`.
fn subtitled(rest: &[Block]) -> usize {
    fn blank(b: &&Block) -> bool {
        matches!(b, Block::Par(p) if matches!(p.as_slice(), [Inline::Anchor(_)]))
    }
    // `#align(center)[== In Two Parts]`, alone or above the names
    fn open(b: Option<&Block>) -> Option<&Block> {
        match b {
            Some(Block::Align(_, inner)) => inner.iter().find(|b| !blank(b)),
            found => found,
        }
    }
    let skip = rest.iter().take_while(blank).count();
    let Some(Block::Heading {
        level,
        body,
        numbered,
        ..
    }) = open(rest.get(skip))
    else {
        return 0;
    };
    let word = plain(body);
    if *level < 2 || words::is_section(&word) || words::lead(&word).is_some() {
        return 0;
    }
    let next = rest[skip + 1..].iter().find(|b| !blank(b));
    let known = |b: &Block| words::lead(&plain_heading(b)).is_some();
    let below = match open(next) {
        Some(b @ Block::Heading { level: l, .. }) => {
            let at = rest[skip + 1..]
                .iter()
                .position(|b| !blank(&b))
                .unwrap_or(0);
            known(b) || l < level || heading::is_person(rest, skip + 1 + at)
        }
        Some(Block::Par(_) | Block::Align(..) | Block::Boxed(_) | Block::Quote { .. }) => {
            // `== Snails` with its text, and `== Worms` further below
            let long = |b: &&Block| {
                let mut lines = Lines::default();
                lines.add(std::slice::from_ref(*b), true, &[]);
                lines.items.iter().any(|i| tokens(&i.text()).len() > 25)
            };
            let more = rest[skip + 1..].iter().any(|b| {
                matches!(b, Block::Heading { level: l, numbered: n, .. }
                    if l == level && n == numbered && !known(b))
            });
            !(more && next.is_some_and(|b| long(&b) && words::lead_prefix(&all_text(b)).is_none()))
        }
        _ => false,
    };
    match below {
        true => skip + 1,
        false => 0,
    }
}

fn plain_heading(block: &Block) -> String {
    match block {
        Block::Heading { body, .. } => plain(body),
        _ => String::new(),
    }
}

/// Every text in the front matter, as words.
fn front_texts(front: &ir::Front) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    for line in [
        &front.title,
        &front.subtitle,
        &front.translated,
        &front.date,
    ] {
        out.push(text::words(line));
    }
    for a in &front.authors {
        for field in [
            Some(&a.name),
            a.email.as_ref(),
            a.orcid.as_ref(),
            a.url.as_ref(),
            a.membership.as_ref(),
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
    if let Some(e) = &front.event {
        out.extend([&e.name, &e.short, &e.place, &e.date].map(|t| tokens(t)));
    }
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

/// Finds a place for all that is left on the title page: codes stay with the
/// keywords, headed texts and pictures open the body, thanks go to the
/// title, and what only the old layout needs is kept as a comment.
fn leftovers(
    front: &mut ir::Front,
    items: &mut [Item],
    reading: &reader::Reading,
    told: &[Vec<String>],
    by_template: bool,
) -> Vec<Block> {
    let mut printed = front_texts(front);
    let mut out: Vec<Block> = Vec::new();
    let mut at = 0;
    while at < items.len() {
        let item = &items[at];
        // Below the title page, the paper's text goes on.
        if item.from_body && at >= reading.start {
            break;
        }
        let tag = reading.tags[at];
        let from = at;
        at += 1;
        if item.used {
            continue;
        }
        let item_own = item.from_body;
        let line = match &item.what {
            What::Line(line) => line.clone(),
            What::Block(Block::Rule) => continue,
            // The versions of the old text, with their dates.
            What::Block(block @ Block::Table(_)) if is_versions(block) => {
                aside(front, &squeeze(&text::block_text(block)));
                continue;
            }
            What::Block(block) => {
                // A picture beside the abstract; others may be a journal's sign.
                // One with a caption is the paper's whoever prints it.
                let named = matches!(block, Block::Figure(f) if f.caption.is_some());
                let own = !by_template || item.from_body || tag == Tag::Abstract || named || {
                    let words = text::block_words(block);
                    let sure = coverage(&words, &printed);
                    let given = coverage(&words, told);
                    !words.is_empty() && sure < words.len() && given * 10 >= words.len() * 6
                };
                if own {
                    out.push(block.clone());
                }
                continue;
            }
        };
        let words = text::words(&line.body);
        let known = coverage(&words, &printed) >= words.len();
        let known = known && !is_new_link(&squeeze(&plain(&line.body)), &printed);
        // The rest of the paragraph, or the text below the heading.
        let end = match tag {
            Tag::Extra | Tag::Codes | Tag::Keywords | Tag::Abstract => {
                reader::run_end(items, &reading.tags, from)
            }
            _ => {
                let more = items[at..].iter().zip(&reading.tags[at..]);
                let more = more.take_while(|(i, t)| {
                    i.par == item.par && **t == tag && !i.used && i.line().is_some()
                });
                at + more.count()
            }
        };
        let run: Vec<Item> = items[from..end]
            .iter()
            .filter(|i| !i.used)
            .cloned()
            .collect();
        if tag == Tag::Extra {
            at = end;
            // `Article history:` and its dates
            let lines = || run.iter().filter_map(Item::line);
            let named = lines().next().and_then(page::lead);
            let dates = named.is_some_and(|(_, rest)| text::is_blank(&rest))
                && run.len() > 1
                && lines().count() == run.len()
                && lines()
                    .skip(1)
                    .all(|l| words::history(&squeeze(&plain(&l.body))).is_some());
            if dates {
                let from = front.lines.len();
                for line in lines().skip(1) {
                    old_text(front, &line.body);
                }
                // As it stood there
                let whole = lines().map(|l| squeeze(&plain(&l.body)));
                front.lines.truncate(from);
                front.lines.push(whole.collect::<Vec<_>>().join(" "));
                continue;
            }
            // `ACM Reference Format:` tells how the old layout wants to be
            // cited.
            if lines()
                .next()
                .is_some_and(|l| words::is_citation(&plain(&l.body)))
            {
                let line = run.iter().map(Item::text).collect::<Vec<_>>().join(" ");
                aside(front, &squeeze(&line));
                continue;
            }
            extra(front, &mut out, &run, &printed);
            continue;
        }
        let mut body = Inlines::new();
        for (n, item) in run.iter().enumerate() {
            if n > 0 {
                body.push(joint(item));
            }
            match &item.what {
                What::Line(line) => body.extend(line.body.clone()),
                What::Block(block) => body.push(Inline::Text(text::block_text(block))),
            }
        }
        let apart = item.set_off || body.iter().all(|i| matches!(i, Inline::Emph(_)));
        let mut notes = Vec::new();
        let mut kept = Vec::new();
        for inline in body {
            take_notes(inline, &mut kept, &mut notes);
        }
        for note in notes {
            let words = text::words(&note);
            if coverage(&words, &printed) < words.len() {
                printed.push(words);
                front.thanks.push(note);
            }
        }
        let body = text::trim(kept, &[]);
        let words = text::words(&body);
        at = end;
        if known && words.len() == text::words(&line.body).len()
            || words.is_empty()
            || said_with_label(&body, &printed)
            || coverage(&words, &printed) >= words.len()
                && !is_new_link(&squeeze(&plain(&body)), &printed)
        {
            continue;
        }
        // `Funding information`, whose text has found its place.
        let line = plain(&body);
        let below = items
            .get(end)
            .is_some_and(|i| i.used && reading.tags.get(end) == Some(&tag));
        if below && (words::lead(&line).is_some() || words::head(&line).is_some()) {
            continue;
        }
        // `Klíčová slova` and the words that the template was given
        let rest = item.line().and_then(page::lead).map(|(_, rest)| rest);
        if let Some(rest) = rest.filter(|_| tag == Tag::Keywords) {
            let mut words = text::words(&rest);
            words.extend(run.iter().skip(1).flat_map(|i| tokens(&i.text())));
            if coverage(&words, &printed) >= words.len() {
                continue;
            }
        }
        printed.push(words.clone());
        if let Some(note) = hidden_link(&body).filter(|_| tag != Tag::Codes) {
            // Below the abstract it stands where the text begins.
            match reading.tags[..from].contains(&Tag::Abstract) {
                true => out.push(Block::Par(note)),
                false => front.thanks.push(note),
            }
            continue;
        }
        match tag {
            Tag::Codes | Tag::Keywords => front.unplaced.push(body),
            _ if old_text(front, &body) => {}
            // `[Author names removed for peer review]`
            _ if words::says_removed(&line) => aside(front, &squeeze(&line)),
            Tag::Date if front.date.is_empty() && words::date(&plain(&body)).is_some() => {
                front.date = text::one_line(body);
                // `(Version of 2 May 2026)`
                if let [Inline::Text(t)] = front.date.as_mut_slice() {
                    let bare = t.trim().strip_prefix('(').and_then(|t| t.strip_suffix(')'));
                    if let Some(bare) = bare.filter(|b| !b.contains(['(', ')'])) {
                        *t = bare.to_string();
                    }
                }
            }
            Tag::Note | Tag::Abstract | Tag::Title | Tag::Subtitle
                if !words::is_licence(&plain(&body))
                    && !(tag == Tag::Abstract && words::is_prose(&line)) =>
            {
                front.thanks.push(text::one_line(body));
            }
            _ if words::is_dedication(&line) || words::is_prose(&line) && of_authors(&line) => {
                front.thanks.push(text::one_line(body))
            }
            // The author's own words, not the journal's
            _ if words::is_prose(&line)
                && (!by_template || item_own || coverage(&words, told) >= words.len()) =>
            {
                let mut blocks = vec![Block::Par(body)];
                if apart {
                    blocks = vec![Block::Quote {
                        body: blocks,
                        attribution: None,
                    }];
                }
                out.append(&mut blocks);
            }
            // The meeting and the holder of the rights stand below it.
            _ if words::is_permission(&line)
                || body
                    .split(|i| matches!(i, Inline::Break))
                    .any(|l| words::names_meeting(&plain(l))) =>
            {
                for line in body.split(|i| matches!(i, Inline::Break)) {
                    aside(front, &squeeze(&plain(line)));
                }
            }
            _ => aside(front, &squeeze(&plain(&named_cites(body)))),
        }
    }
    out
}

/// `The remaining authors are responsible for any errors.`
fn of_authors(line: &str) -> bool {
    const WHO: &[&str] = &[
        "authors", "autoren", "auteurs", "autores", "autori", "auteurs",
    ];
    tokens(line).iter().any(|w| WHO.contains(&w.as_str()))
}

/// `Chapter summary. We show …`: a label before what stands elsewhere.
fn said_with_label(body: &Inlines, printed: &[Vec<String>]) -> bool {
    let line = plain(body);
    let Some((label, rest)) = line.split_once(['.', ':', '—']) else {
        return false;
    };
    let rest = tokens(rest);
    // In one piece: `E-mails: ann@x.org (A.B.), …` only repeats scattered words.
    tokens(label).len() <= 3 && rest.len() >= 12 && printed.iter().any(|t| contains(t, &rest))
}

/// `Code: https://…` for a line that only says `Code` and leads there: on paper,
/// or in a comment, the address would be lost.
fn hidden_link(body: &Inlines) -> Option<Inlines> {
    let mut links = Vec::new();
    text::visit_inlines(&mut body.clone(), &mut |line| {
        links.extend(line.iter().filter_map(|i| match i {
            Inline::Link { url, .. } if url.starts_with("http") => Some(url.clone()),
            _ => None,
        }));
    });
    let [url] = links.as_slice() else {
        return None;
    };
    let line = squeeze(&plain(body));
    let line = line.trim_matches(|c: char| !c.is_alphanumeric() && !"()".contains(c));
    let bare = url.split("://").nth(1)?.trim_end_matches('/');
    let host = bare.split('/').next()?;
    // `arXiv: 2503.01234` says where to look.
    let last = bare.rsplit('/').next()?;
    let known = ["doi.org", "orcid.org", "creativecommons.org", "crossmark"];
    if line.is_empty()
        || tokens(line).len() > 8
        || line.contains(host)
        || line.contains(last)
        || known.iter().any(|k| host.contains(k))
        || words::is_licence(line)
    {
        return None;
    }
    let link = Inline::Link {
        url: url.clone(),
        body: vec![Inline::Text(url.clone())],
    };
    Some(vec![Inline::Text(format!("{line}: ")), link])
}

/// `v2 | 2025-10-19 | second year of data`: a small table of dates.
fn is_versions(block: &Block) -> bool {
    let words = text::block_words(block);
    let line = text::block_text(block);
    let first = |w: &str| {
        let number = w.trim_start_matches(['v', 'V']);
        number.len() < w.len() && number.starts_with(|c: char| c.is_ascii_digit())
    };
    words.len() <= 80
        && (line.split_whitespace().filter(|w| first(w)).count() > 1
            || line.to_lowercase().contains("version"))
        && words
            .iter()
            .any(|w| w.len() == 4 && (w.starts_with("19") || w.starts_with("20")))
}

/// A comment has no references: `[bee2020]` says what stood there.
fn named_cites(mut body: Inlines) -> Inlines {
    for inline in &mut body {
        if let Inline::Cite(cite) = inline {
            let keys: Vec<&str> = cite.items.iter().map(|i| i.key.as_str()).collect();
            *inline = Inline::Text(format!("[{}]", keys.join(", ")));
        }
    }
    body
}

/// A header or footer without its page number; empty if nothing else is there.
fn furniture(line: &str) -> String {
    let number = |c: char| c.is_ascii_digit() || c.is_whitespace() || "|–—-•·".contains(c);
    let bare = line.trim_matches(number);
    let word = bare
        .split(|c: char| !c.is_alphabetic())
        .any(|w| w.chars().count() >= 3);
    let words = tokens(bare);
    // `Page 1 of 9`
    let page = words.len() <= 4
        && words.iter().all(|w| {
            ["page", "of", "seite", "von", "sur"].contains(&w.as_str()) || w.parse::<u32>().is_ok()
        });
    // A footnote that reaches down here, but not `40th Conference on …`.
    let first = line.split(' ').next().unwrap_or_default();
    let first = first.trim_start_matches(|c: char| c.is_ascii_digit());
    let nth = ["st", "nd", "rd", "th"].contains(&first);
    let note = !nth
        && line.starts_with(|c: char| c.is_ascii_digit())
        && line
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .starts_with(char::is_alphabetic);
    if !word || page || note || words.len() > 60 {
        return String::new();
    }
    // `Accepted May, 2024 1` ends in the number of the page.
    let line = line.trim();
    let year = |t: &str| t.len() == 4 && t.starts_with(['1', '2']) && t.parse::<u32>().is_ok();
    match line.rsplit_once(' ') {
        Some((rest, "1")) if rest.split(' ').next_back().is_some_and(year) => rest.to_string(),
        _ => line.to_string(),
    }
}

/// `Yours sincerely,`
fn is_bow(text: &str) -> bool {
    tokens(text).len() <= 4 && text.trim_end().ends_with(',')
}

/// `Authors' addresses` at the end: for each of them the name, the place and
/// the e-mail.
fn address_list(front: &mut ir::Front, body: &mut Vec<Block>, from: usize) -> bool {
    let label = |b: &Block| match b {
        Block::Heading { body, .. } => words::is_address_list(&plain(body)),
        Block::Par(p) => words::is_address_list(&plain(p)),
        _ => false,
    };
    let last = body.len().saturating_sub(2 * front.authors.len() + 6);
    let Some(at) = (last.max(from)..body.len()).find(|&i| label(&body[i])) else {
        return false;
    };
    let mut end = at + 1;
    let mut found: Vec<(usize, String)> = Vec::new();
    let mut said = vec![squeeze(&all_text(&body[at]))];
    for block in &body[at + 1..] {
        let Block::Par(p) = block else { break };
        if !p.is_empty() {
            for line in text::split(p, &|_| false, true) {
                let line = squeeze(&plain(&line));
                let bare = words::without_title(&line);
                let whose = front.authors.iter().position(|a| {
                    let rest = bare.strip_prefix(a.name.as_str());
                    rest.is_some_and(|r| r.starts_with([',', ':']))
                });
                let Some(whose) = whose.filter(|w| found.iter().all(|(o, _)| o != w)) else {
                    return false;
                };
                let mut place = bare[front.authors[whose].name.len() + 1..].trim();
                // `Ann Bee, M.A., North College`
                while let Some((degree, rest)) = place.split_once(", ") {
                    if !words::is_degree(degree) {
                        break;
                    }
                    place = rest.trim_start();
                }
                found.push((whose, place.to_string()));
                said.push(line.clone());
            }
        }
        end += 1;
    }
    if found.is_empty() || found.len() != front.authors.len() {
        return false;
    }
    let read: Vec<(usize, Vec<String>, String)> = found
        .into_iter()
        .map(|(whose, line)| {
            let (mails, rest) = page::line_mails(&[Inline::Text(line)]);
            (whose, mails, rest)
        })
        .collect();
    let place = |(_, _, place): &(usize, Vec<String>, String)| words::is_place(place);
    if read.iter().any(|(_, _, place)| place.trim().is_empty()) || !read.iter().any(place) {
        return false;
    }
    let mut people = people::People::default();
    for (whose, mails, place) in read {
        let place = words::affiliation(place.trim_matches([' ', '.', ',', ';']));
        let place = people.affiliation(place, Vec::new());
        let author = &mut front.authors[whose];
        author.affiliations = vec![place];
        author.email = author.email.take().or(mails.into_iter().next());
    }
    front.affiliations = people.affiliations;
    front.page.extend(said);
    let first = match at > 0 && matches!(body[at - 1], Block::Rule) {
        true => at - 1,
        false => at,
    };
    body.drain(first..end);
    true
}

/// `*Summary.* The article describes …` below the text of a paper that has no
/// abstract above it.
fn closing_abstract(
    front: &mut ir::Front,
    body: &mut Vec<Block>,
    from: usize,
    known: &Known,
    layout: &layout::Layout,
    runs: &[Run],
) -> bool {
    let leads = |b: &Block| {
        if !matches!(b, Block::Par(_) | Block::Align(..) | Block::Boxed(_)) {
            return None;
        }
        let mut lines = Lines::default();
        lines.add(std::slice::from_ref(b), true, runs);
        let line = lines.items.iter().find_map(Item::line)?;
        page::lead(line).map(|(what, _)| what)
    };
    let is = |b: &Block, what: words::Lead| leads(b) == Some(what);
    let last = (from + 1..body.len()).rev().find(|&i| {
        is(&body[i], words::Lead::Abstract)
            && body[from..i]
                .iter()
                .any(|b| matches!(b, Block::Heading { .. }))
    });
    let Some(first) = last else { return false };
    let mut end = first + 1;
    if tokens(&all_text(&body[first])).len() < 8
        && matches!(body.get(end), Some(Block::Par(p)) if tokens(&plain(p)).len() > 15)
    {
        end += 1;
    }
    while body.get(end).is_some_and(|b| leads(b).is_some()) {
        end += 1;
    }
    // More text of the section goes on below it.
    let text = |b: &Block| match b {
        Block::Heading { .. } | Block::Bibliography { .. } => Some(false),
        Block::Par(p) if tokens(&plain(p)).len() > 40 => Some(true),
        _ => None,
    };
    if body[end..].iter().find_map(text) == Some(true) {
        return false;
    }
    let mut lines = Lines::default();
    lines.add(&body[first..end], true, runs);
    let mut items = lines.items;
    reader::locate(&mut items, layout, None);
    let mut found = ir::Front {
        title: front.title.clone(),
        authors: front.authors.clone(),
        ..Default::default()
    };
    let reading = reader::read(&mut found, &mut items, known, true);
    let words: usize = found
        .abstract_
        .iter()
        .map(|b| tokens(&all_text(b)).len())
        .sum();
    if words < 15 || reading.start < items.len() || !found.unplaced.is_empty() {
        return false;
    }
    front.abstract_ = found.abstract_;
    if front.keywords.is_empty() {
        front.keywords = found.keywords;
    }
    let first = match first > 0 && matches!(body[first - 1], Block::Rule) {
        true => first - 1,
        false => first,
    };
    body.drain(first..end);
    true
}

/// Addresses and notes below the text that go by the marks of the authors.
fn below_text(
    front: &mut ir::Front,
    body: &mut Vec<Block>,
    from: usize,
    marks: &[Vec<String>],
) -> bool {
    let is_end = |b: &Block| match b {
        Block::Bibliography { .. } | Block::Rule => true,
        Block::Par(p) => p.is_empty() || matches!(p.as_slice(), [Inline::Anchor(_)]),
        _ => false,
    };
    let is_marked = |b: &Block| match b {
        Block::Par(p) => page::marked_parts(p).iter().all(|(m, _)| m.is_some()),
        _ => false,
    };
    // Also above the bibliography or an acknowledgement.
    let tail = body.len().saturating_sub(8).max(from + 1);
    let Some(last) = (tail..body.len())
        .rev()
        .find(|&i| !is_end(&body[i]) && is_marked(&body[i]))
    else {
        return false;
    };
    let mut first = last;
    while first > tail && !is_end(&body[first - 1]) && is_marked(&body[first - 1]) {
        first -= 1;
    }
    let lines: Vec<Inlines> = body[first..=last]
        .iter()
        .filter_map(|b| match b {
            Block::Par(p) => Some(text::split(p, &|_| false, true)),
            _ => None,
        })
        .flatten()
        .filter(|l| !text::is_blank(l))
        .collect();
    if !reader::marked_at_end(front, &lines, marks) {
        return false;
    }
    if first > 0 && matches!(body[first - 1], Block::Rule) {
        first -= 1;
    }
    body.drain(first..=last);
    true
}

/// `∗ ann@x.org` as the last line, and one author above has the star: it is
/// hers, as it would be on the title page.
fn sign_at_end(front: &mut ir::Front, body: &mut Vec<Block>, marks: &[Vec<String>]) {
    let is_end = |b: &Block| match b {
        Block::Bibliography { .. } | Block::Rule => true,
        Block::Par(p) => p.is_empty() || matches!(p.as_slice(), [Inline::Anchor(_)]),
        _ => false,
    };
    let Some(last) = body.iter().rposition(|b| !is_end(b)) else {
        return;
    };
    let Block::Par(line) = &body[last] else {
        return;
    };
    if marks.len() != front.authors.len() || text::count(&plain(line)) > 24 {
        return;
    }
    let mut line = line.clone();
    // `$ast$ ann@x.org`
    if let Some(Inline::Math(tex)) = line.first() {
        let sign = people::math_mark(tex);
        if people::is_symbol(&sign) {
            line[0] = Inline::Super(vec![Inline::Text(sign)]);
        }
    }
    let mut parts = page::marked_parts(&line);
    let Some((Some(mark), part)) = parts.pop().filter(|_| parts.is_empty()) else {
        return;
    };
    let mut whose = (0..marks.len()).filter(|&i| marks[i].contains(&mark));
    let (Some(at), None) = (whose.next(), whose.next()) else {
        return;
    };
    if !people::is_symbol(&mark) {
        return;
    }
    let author = &mut front.authors[at];
    let (mails, rest) = words::emails(&plain(&part));
    let contact = words::says_corresponding(&rest)
        || rest.trim().is_empty()
        || words::head(rest.trim().trim_end_matches([':', ' '])) == Some(words::Head::Contact);
    match mails.as_slice() {
        [mail] if contact && author.email.as_ref().is_none_or(|m| m == mail) => {
            author.email = Some(mail.clone());
            author.corresponding = true;
        }
        [] if !rest.trim().is_empty() && author.note.is_none() => author.note = Some(part),
        _ => return,
    }
    front.page.push(squeeze(&all_text(&body[last])));
    body.remove(last);
    // The line that set it apart
    if last > 0 && last == body.len() && matches!(body[last - 1], Block::Rule) {
        body.pop();
    }
}

/// Names, addresses and dates below the text, as letters and the AMS have
/// them.
fn signature(
    front: &mut ir::Front,
    body: &mut Vec<Block>,
    from: usize,
    known: &Known,
    layout: &layout::Layout,
    runs: &[Run],
) {
    let is_end = |b: &Block| match b {
        Block::Bibliography { .. } | Block::Rule => true,
        Block::Par(p) => p.is_empty() || matches!(p.as_slice(), [Inline::Anchor(_)]),
        _ => false,
    };
    let Some(last) = body
        .iter()
        .rposition(|b| !is_end(b))
        .filter(|at| *at > from)
    else {
        return;
    };
    // `2020 Mathematics Subject Classification: 18C15` below the address
    let codes = |b: &Block| match b {
        Block::Par(p) => {
            let text = plain(p);
            words::lead_prefix(text.trim()).is_some_and(|(_, at)| {
                let rest = text.trim()[at..].trim_matches([':', '.', ' ']);
                rest.contains(|c: char| c.is_ascii_digit()) && !rest.contains('@')
            })
        }
        _ => false,
    };
    let last = (from + 1..=last)
        .rev()
        .find(|&at| !is_end(&body[at]) && !codes(&body[at]));
    let Some(last) = last else { return };
    // The whole block has to be about people.
    let mut found: Option<(Vec<Item>, usize)> = None;
    for first in (from + 1..=last).rev().take(6) {
        let mut lines = Lines::default();
        lines.add(&body[first..=last], true, runs);
        let mut items = lines.items;
        reader::locate(&mut items, layout, None);
        let mut place = false;
        let fits = items.iter().all(|i| {
            let Some(line) = i.line() else { return false };
            let text = i.text();
            let mail = text.contains('@');
            // `Let G be a group.` is no address.
            // `which, solved for v, is up to a convention` goes on with the text.
            if text.starts_with(char::is_lowercase) && tokens(&text).len() > 5 && !mail {
                return false;
            }
            let here = words::is_place(&text) && !words::is_plain_talk(&text)
                || words::is_street(&text)
                || tags::ends_in_country(&text);
            place |= here;
            let names = people::persons(&line.body);
            let name = !names.is_empty()
                && names
                    .iter()
                    .all(|p| words::is_name(&p.author.name) && p.author.name.contains(' '));
            // `Bee, A. (1995) The Art of Toast.`
            let listed = text
                .split('(')
                .skip(1)
                .any(|p| p.get(4..5) == Some(")") && p[..4].bytes().all(|b| b.is_ascii_digit()));
            // `[3] Lab manual, 2025.`
            let listed = listed || text.starts_with('[') || is_work(&line.body);
            let short = tokens(&text).len() <= 16 && line.heading.is_none() && !listed;
            short && (mail || here || name || is_bow(&text) || words::history(&text).is_some())
        });
        if !fits {
            break;
        }
        if place {
            found = Some((items, first));
        }
    }
    let Some((_, mut first)) = found else {
        return;
    };
    // `S/2/1  Salt office, quarterly ledgers` below other lines of its kind is
    // the last entry of a list, and nobody works there.
    let of_people = |blocks: &[Block]| {
        blocks.iter().map(all_text).any(|text| {
            let whose = |a: &ir::Author| text.contains(a.name.as_str());
            text.contains('@') || front.authors.iter().any(whose)
        })
    };
    let listed = |b: &Block| match b {
        Block::Par(line) => {
            let text = plain(line);
            let text = text.trim();
            let short = (1..=16).contains(&tokens(text).len());
            short && !text.ends_with(['.', '!', '?', ':', ',']) && !is_bow(text)
        }
        _ => false,
    };
    let housed = |from: usize| {
        let mut rest = body[from..=last].iter().map(all_text);
        from <= last && rest.any(|t| words::is_place(&t)) && of_people(&body[from..=last])
    };
    while first <= last {
        let before = body[..first].iter().rev();
        let before = before.skip_while(|b| matches!(b, Block::Par(p) if p.is_empty()));
        let entry = before.take(1).any(|b| {
            // What follows may be somebody's address without this line.
            let own = of_people(&body[first..=first]);
            listed(b) && !own && (!of_people(&body[first..=last]) || housed(first + 1))
        });
        if !entry {
            break;
        }
        first += 1;
    }
    if !of_people(&body[first..=last]) && body[first..=last].iter().all(is_end) {
        return;
    }
    let mut lines = Lines::default();
    lines.add(&body[first..=last], true, runs);
    let mut items = lines.items;
    reader::locate(&mut items, layout, None);
    let mut label = None;
    // `About the authors` says nothing without them.
    let over = body[..first].iter().rposition(|b| !is_end(b));
    if let Some(at) = over.filter(|&at| words::is_address_list(&all_text(&body[at]))) {
        first = at;
        label = Some(squeeze(&all_text(&body[at])));
    } else if let Some(at) = over {
        // `City Archive, box 7.` is all that `Archival Sources` has to say.
        let of_people = items.iter().any(|i| {
            let text = i.text();
            let whose = |a: &ir::Author| text.contains(a.name.as_str());
            text.contains('@') || front.authors.iter().any(whose)
        });
        if matches!(body[at], Block::Heading { .. }) && !of_people {
            return;
        }
    }
    let (mut rest, mut items): (Vec<Item>, Vec<Item>) = items
        .drain(..)
        .partition(|i| is_bow(&i.text()) && !words::is_place(&i.text()));
    match in_turn(front, &mut items) {
        Some(true) => {}
        // Nobody can tell who works where: the lines stay as they are.
        Some(false) => return,
        None => reader::people_at_end(front, &mut items, known),
    }
    // `Prof. Dr. Ann Bee, North College`: what no field takes is told.
    if items.iter().all(|i| i.used) {
        front.page.extend(label);
    }
    let read = items.iter().filter(|i| i.used);
    front.page.extend(read.map(|i| squeeze(&i.text())));
    rest.extend(items.into_iter().filter(|i| !i.used));
    let rest = restore(&rest);
    let mut left = Vec::new();
    for block in rest {
        match &block {
            Block::Par(line) if old_text(front, line) => {}
            _ => left.push(block),
        }
    }
    body.splice(first..=last, left);
}

/// Addresses without a name below the text of several authors, a paragraph
/// each, in the order of the names, as the AMS has them.
fn in_turn(front: &mut ir::Front, items: &mut [Item]) -> Option<bool> {
    let count = front.authors.len();
    let texts: Vec<String> = items.iter().map(|i| squeeze(&i.text())).collect();
    let named = |t: &String| {
        let t = &words::emails(t).1;
        let name = |a: &ir::Author| words::mentions(t, &a.name);
        front.authors.iter().any(name)
    };
    if count < 2 || texts.iter().any(named) {
        return None;
    }
    let mut places: Vec<(usize, String)> = Vec::new();
    let mut mails = Vec::new();
    for (item, text) in items.iter().zip(&texts) {
        let (found, rest) = words::emails(text);
        let rest = squeeze(&page::without_empty(&rest));
        mails.extend(found);
        let bare = rest.trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':'));
        if bare.is_empty() || people::only_filler(bare) || words::head(bare).is_some() {
            continue;
        }
        match places.last_mut().filter(|(par, _)| *par == item.par) {
            Some((_, place)) => *place = format!("{place}, {bare}"),
            None => places.push((item.par, bare.to_string())),
        }
    }
    if places.len() < 2 || !places.iter().all(|(_, p)| words::is_place(p)) {
        return None;
    }
    if places.len() != count {
        return Some(false);
    }
    let mut people = people::People::default();
    for (author, (_, place)) in front.authors.iter().zip(places) {
        let place = people.affiliation(words::affiliation(&place), Vec::new());
        let mut author = author.clone();
        author.affiliations = vec![place];
        people.persons.push(people::Person {
            author,
            marks: Vec::new(),
            joined: false,
        });
    }
    if !people.mails(mails, None).is_empty() {
        return Some(false);
    }
    front.affiliations = people.affiliations;
    front.authors = people.persons.into_iter().map(|p| p.author).collect();
    items.iter_mut().for_each(|i| i.used = true);
    Some(true)
}

/// `Bee, A. _The Art of Toast_. Oslo, 1999.`, `Bee, A. Toast. London, UK.`
fn is_work(line: &[Inline]) -> bool {
    let text = plain(line);
    let text = text.trim();
    if text.contains('@') {
        return false;
    }
    let end = text.trim_end_matches(['.', ')']);
    let year = end.rsplit([' ', '\u{a0}', '(']).next().unwrap_or_default();
    let year = year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit());
    let mut rest = line.iter().skip(1);
    let title = rest.any(|i| matches!(i, Inline::Emph(_) | Inline::Quoted(_)));
    // The family name, then initials, then a sentence.
    let turned = text.split_once(", ").is_some_and(|(name, rest)| {
        let mut words = rest.split([' ', '\u{a0}']);
        let initial = |w: &str| {
            let mut letters = w.trim_end_matches(',').chars();
            letters.next().is_some_and(char::is_uppercase) && letters.next() == Some('.')
        };
        name.split(' ').count() <= 3
            && words.next().is_some_and(initial)
            && words.any(|w| w.ends_with('.') && !initial(w))
    });
    turned || title && year
}

/// `(Words: 71)` below the abstract is for the editor.
fn count_out(front: &mut ir::Front) {
    let Some(Block::Par(body)) = front.abstract_.last_mut() else {
        return;
    };
    let Some(Inline::Text(t)) = body.last_mut() else {
        return;
    };
    let end = t.trim_end();
    let at = end.rfind(['(', '[', '\n']).unwrap_or(0);
    let last = &end[at..];
    let words = tokens(last);
    let count = words.len() <= 4
        && words.iter().any(|w| w.starts_with("word"))
        && words.iter().any(|w| w.chars().all(|c| c.is_ascii_digit()));
    if count {
        let line = last
            .trim_matches(['(', ')', '[', ']', '\n', ' '])
            .to_string();
        let whole = at == 0;
        t.truncate(at);
        *body = text::trim(std::mem::take(body), &[]);
        if whole && body.is_empty() {
            front.abstract_.pop();
        }
        aside(front, &line);
    }
}

/// Keywords, codes and dates that stand in a note on the title.
fn hidden_fields(front: &mut ir::Front) {
    let mut kept = Vec::new();
    for note in std::mem::take(&mut front.thanks) {
        let line = plain(&note);
        let at = |from: usize, words: &[&str]| {
            let lower = line.to_lowercase();
            if lower.len() != line.len() {
                return None;
            }
            words
                .iter()
                .filter_map(|w| lower[from..].find(w).map(|at| (from + at, w.len())))
                .min()
        };
        let Some((start, len)) = at(0, &["keywords:", "key words:", "keywords and phrases:"])
        else {
            kept.push(note);
            continue;
        };
        if !front.keywords.is_empty() {
            kept.push(note);
            continue;
        }
        let rest = &line[start + len..];
        let end = rest.find(". ").map_or(rest.len(), |at| at + 1);
        front.keywords = data::keyword_line(vec![Inline::Text(rest[..end].trim().to_string())]);
        for part in [&line[..start], &rest[end..]] {
            let part = part.trim();
            let bare = part.trim_start_matches(|c: char| !c.is_alphanumeric());
            if bare.is_empty() {
                continue;
            }
            let part = vec![Inline::Text(bare.to_string())];
            if words::is_codes(bare) {
                front.unplaced.push(part);
            } else {
                kept.push(part);
            }
        }
    }
    front.thanks = kept;
}

fn aside(front: &mut ir::Front, line: &str) {
    // `[iii]`: the sign of a note.
    let sign = line.chars().count() <= 6 && line.starts_with(['[', '(']);
    if sign && line.ends_with([']', ')']) {
        return;
    }
    // `Electronic mail` alone, whose address went to its author
    if matches!(words::head(line), Some(words::Head::Contact)) {
        return;
    }
    if !front.asides.iter().any(|a| a == line) {
        front.asides.push(line.to_string());
    }
}

/// Highlights, a statement of significance, a summary in plain words: a
/// headed text of its own before the introduction.
fn extra(front: &mut ir::Front, out: &mut Vec<Block>, run: &[Item], printed: &[Vec<String>]) {
    let Some(line) = run.first().and_then(Item::line) else {
        return;
    };
    let (mut head, rest) = match page::lead(line) {
        Some((_, rest)) => (page::lead_word(line, &rest), rest),
        None if line.heading.is_some() => (squeeze(&plain(&line.body)), Vec::new()),
        None => (String::new(), line.body.clone()),
    };
    let mut blocks = Vec::new();
    if !text::is_blank(&rest) {
        blocks.push(Block::Par(rest));
    }
    blocks.extend(restore(&run[1..]));
    if head.is_empty() && tags::is_motto(run) {
        blocks = motto(run);
    }
    let words: Vec<String> = blocks.iter().flat_map(text::block_words).collect();
    if words.is_empty() || coverage(&words, printed) >= words.len() {
        return;
    }
    if head.ends_with('.') {
        head.pop();
    }
    // Elsevier's classes have a command for them.
    if let ("highlights", [Block::List(list)]) =
        (head.to_lowercase().trim_end_matches(':'), &blocks[..])
    {
        let item = |i: &ir::ListItem| match i.body.as_slice() {
            [Block::Par(line)] => Some(line.clone()),
            _ => None,
        };
        let items: Option<Vec<Inlines>> = list.items.iter().map(item).collect();
        if let Some(items) = items.filter(|i| i.len() > 1) {
            let mut line = vec![Inline::Strong(vec![Inline::Text(head)])];
            for item in items {
                line.push(Inline::Break);
                line.extend(item);
            }
            front.unplaced.push(line);
            return;
        }
    }
    if !head.is_empty() {
        out.push(Block::Heading {
            level: 1,
            body: vec![Inline::Text(head)],
            label: None,
            numbered: false,
            count: Vec::new(),
        });
    }
    out.append(&mut blocks);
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

/// Verses keep their lines, and who wrote them stands to the right.
fn motto(run: &[Item]) -> Vec<Block> {
    let mut lines = run.iter().filter_map(Item::line).map(|l| l.body.clone());
    let source = lines.next_back().unwrap_or_default();
    let mut verses = Inlines::new();
    for line in lines {
        if !verses.is_empty() {
            verses.push(Inline::Break);
        }
        verses.extend(line);
    }
    let source = Block::Align(ir::Align::Right, vec![Block::Par(source)]);
    vec![Block::Quote {
        body: vec![Block::Par(verses), source],
        attribution: None,
    }]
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

/// `Manuscript received …. This work was supported by …. (Corresponding author:
/// A. Bee.) A. Bee and B. Ek are with North College (e-mail: …).` in one note:
/// what has a field goes there.
fn one_long_note(front: &mut ir::Front) {
    if front.authors.is_empty() || front.authors.iter().any(|a| !a.affiliations.is_empty()) {
        return;
    }
    let with = |note: &Inlines, front: &ir::Front| {
        let line = squeeze(&plain(note));
        let mut parts = words::sentences(&line).into_iter();
        parts.any(|s| words::is_with(s).is_some_and(|(names, _)| names_all(front, names)))
    };
    // `Ann Bee¹` with `A. Bee and C. Dee are with …` at the foot of the page
    for at in 0..front.authors.len() {
        let note = front.authors[at].note.take();
        match note {
            Some(note) if with(&note, front) => front.thanks.push(note),
            note => front.authors[at].note = note,
        }
    }
    for at in (0..front.thanks.len()).rev() {
        if with(&front.thanks[at], front) {
            long_note(front, at);
        }
    }
}

fn long_note(front: &mut ir::Front, at: usize) {
    let line = squeeze(&plain(&front.thanks[at])).replace(".) ", ".). ");
    let mut left: Vec<&str> = Vec::new();
    for sentence in words::sentences(&line) {
        let sentence = sentence.trim();
        let with = words::is_with(sentence).filter(|(names, _)| names_all(front, names));
        if let Some((names, place)) = with {
            let place = words::affiliation(place);
            let spot = front.affiliations.iter().position(|a| *a == place);
            let spot = spot.unwrap_or_else(|| {
                front.affiliations.push(place);
                front.affiliations.len() - 1
            });
            let mut mails = words::emails(sentence).0;
            let whose = front
                .authors
                .iter_mut()
                .filter(|a| words::mentions(names, &a.name));
            let mut whose: Vec<&mut ir::Author> = whose.collect();
            let fits = mails.len() == whose.len();
            for author in &mut whose {
                if !author.affiliations.contains(&spot) {
                    author.affiliations.push(spot);
                }
                if fits && author.email.is_none() {
                    author.email = Some(mails.remove(0));
                } else if fits {
                    mails.remove(0);
                }
            }
            continue;
        }
        let bare = sentence.trim_matches(['(', ')', '.', ' ']);
        if bare.is_empty() {
            continue;
        }
        let writes = words::says_corresponding(bare)
            && tokens(bare).len() <= 12
            && front
                .authors
                .iter()
                .any(|a| a.corresponding && words::mentions(bare, &a.name));
        if writes {
            continue;
        }
        let dated = vec![Inline::Text(sentence.to_string())];
        if words::history(sentence).is_some() && old_text(front, &dated) {
            continue;
        }
        left.push(sentence);
    }
    match left.is_empty() {
        true => drop(front.thanks.remove(at)),
        false => {
            let text = left.join(". ");
            let end = if text.ends_with(['.', ')']) { "" } else { "." };
            front.thanks[at] = vec![Inline::Text(format!("{text}{end}"))];
        }
    }
}

/// `A. Bee and B. Ek`, all of them authors.
fn names_all(front: &ir::Front, names: &str) -> bool {
    let list = names.replace(" and ", ", ").replace(" & ", ", ");
    let mut list = list.split(',').map(str::trim).filter(|n| !n.is_empty());
    let all = tokens(names).len() <= 4 && names.to_lowercase().contains("authors");
    all || list.all(|n| front.authors.iter().any(|a| words::mentions(n, &a.name)))
}

/// `Sections 1 and 2 are by A. Bee, the others by C. Dee.` behind one name
/// tells of both.
fn notes_on_several(front: &mut ir::Front) {
    for at in 0..front.authors.len() {
        let said = front.authors[at].note.as_ref();
        let said = said.map(|n| squeeze(&plain(n))).unwrap_or_default();
        let named = |a: &ir::Author| words::mentions(&said, &a.name);
        let several = front.authors.iter().filter(|a| named(a)).count() > 1;
        if text::count(&said) > 12 && several && named(&front.authors[at]) {
            front.thanks.extend(front.authors[at].note.take());
        }
    }
}

/// `house: [North College \\ ann@x.org]`: the e-mail is no part of the place.
fn mails_in_places(front: &mut ir::Front) {
    for at in 0..front.affiliations.len() {
        let here = |a: &ir::Author| a.affiliations.contains(&at);
        let line = people::describe(&front.affiliations[at]);
        let (mails, _) = words::emails(&line);
        let known: Vec<String> = front
            .authors
            .iter()
            .filter_map(|a| a.email.clone())
            .collect();
        let mut who = front.authors.iter_mut().filter(|a| here(a));
        let (first, second) = (who.next(), who.next());
        let missing: Vec<&String> = mails.iter().filter(|m| !known.contains(m)).collect();
        match (first, second, missing.as_slice()) {
            _ if mails.is_empty() => continue,
            (_, _, []) => {}
            (Some(one), None, [mail]) if one.email.is_none() => one.email = Some(mail.to_string()),
            _ => continue,
        }
        let place = &mut front.affiliations[at];
        let bare = |text: &str| {
            let rest = words::emails(text).1;
            let rest = rest.trim_matches(|c: char| c.is_whitespace() || ",;:()<>".contains(c));
            page::without_empty(&squeeze(rest))
        };
        let fields = [
            &mut place.department,
            &mut place.address,
            &mut place.city,
            &mut place.region,
            &mut place.postcode,
            &mut place.country,
        ];
        for field in fields {
            if let Some(text) = field.take() {
                let text = if text.contains('@') {
                    bare(&text)
                } else {
                    text
                };
                *field = Some(text).filter(|t| !t.is_empty());
            }
        }
        let house = bare(&place.institution);
        if place.institution.contains('@') && !house.is_empty() {
            place.institution = house;
        }
    }
}

/// Takes what only the old journal or layout wants to have printed: `Received
/// 3 June 2025`, `Submission #142`, `Doctoral thesis, extended chapter`.
fn old_text(front: &mut ir::Front, line: &Inlines) -> bool {
    let line = squeeze(&plain(&named_cites(line.clone())).replace(text::GAP, " "));
    if let Some((before, found)) = words::history(&line) {
        let said = !matches!(
            before.to_lowercase().as_str(),
            "manuscript" | "paper" | "article" | "artykuł"
        );
        if said && !before.is_empty() && !front.asides.contains(&before) {
            front.asides.push(before);
        }
        for step in found {
            if !front.history.contains(&step) {
                front.history.push(step);
            }
        }
        // `… accepted 20 February 2024. The associate editor was E. Marchetti.`
        let more: Vec<&str> = words::sentences(&line)
            .into_iter()
            .skip(1)
            .filter(|s| words::is_sentence(s) && words::history(s).is_none())
            .collect();
        let mut dates = line.as_str();
        if let Some(at) = more.first().and_then(|m| line.find(m)) {
            dates = line[..at].trim_end();
            let rest = line[at..].to_string();
            front.thanks.push(vec![Inline::Text(rest)]);
        }
        if !front.lines.iter().any(|l| l == dates) {
            front.lines.push(dates.to_string());
        }
        return true;
    }
    let part = words::is_part_of_thesis(&line);
    let old = !part && words::is_kind_of_text(&line) || words::submission(&line).is_some();
    if old && !front.asides.contains(&line) {
        front.asides.push(line);
    }
    old
}

/// Drops lines drawn between paragraphs: they are part of the old layout.
fn without_rules(blocks: &mut Vec<Block>) {
    crate::lower::blank::answers(blocks);
    // Except the one between the premises of an argument and its conclusion.
    let kept = lines_of_arguments(blocks);
    let mut at = 0;
    blocks.retain_mut(|block| {
        at += 1;
        match block {
            Block::Rule => kept.contains(&(at - 1)),
            Block::Align(_, inner) => {
                crate::lower::blank::sign_here(inner);
                without_rules(inner);
                !inner.is_empty()
            }
            _ => true,
        }
    });
}

/// Makes one list of premises that stand in a box each, and finds the lines
/// under them.
fn lines_of_arguments(blocks: &mut [Block]) -> Vec<usize> {
    let is_mark = |b: &Block| match b {
        Block::Par(p) => p
            .iter()
            .all(|i| matches!(i, Inline::Anchor(name) if name.starts_with("byetex-"))),
        _ => false,
    };
    let is_argument = |b: &Block| match b {
        Block::List(l) => {
            !l.items.is_empty()
                && l.items.iter().all(|i| {
                    let mark = i.mark.as_deref().unwrap_or_default();
                    mark.starts_with('(') && mark.contains(|c: char| c.is_ascii_uppercase())
                })
        }
        _ => false,
    };
    let is_conclusion = |b: &Block| match b {
        Block::Par(p) => match p.first() {
            Some(Inline::Text(t)) => t.trim_start().starts_with('∴'),
            Some(Inline::Math(tex)) => tex.trim_start().starts_with("\\therefore"),
            _ => false,
        },
        _ => false,
    };
    let mut lines = Vec::new();
    let mut last: Option<usize> = None;
    let mut line = None;
    for at in 0..blocks.len() {
        if is_mark(&blocks[at]) {
            continue;
        }
        if matches!(blocks[at], Block::Rule) {
            line = Some(at);
            continue;
        }
        let argument = is_argument(&blocks[at]);
        match (last, line) {
            (_, Some(line)) if argument || is_conclusion(&blocks[at]) => lines.push(line),
            (Some(first), None) if argument => {
                if let Block::List(more) = &mut blocks[at] {
                    let more = std::mem::take(&mut more.items);
                    if let Block::List(list) = &mut blocks[first] {
                        list.items.extend(more);
                    }
                }
                // An empty paragraph goes with the marks.
                blocks[at] = Block::Par(vec![Inline::Anchor("byetex-list".into())]);
                continue;
            }
            _ => {}
        }
        last = argument.then_some(at);
        line = None;
    }
    lines
}

/// Takes the marks of the title page out again.
fn clean(front: &mut ir::Front, body: &mut Vec<Block>) {
    let mut sweep = |line: &mut Inlines| {
        line.retain(|i| !matches!(i, Inline::Anchor(name) if name.starts_with("byetex-") && name != crate::lower::HANGS));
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
            Some(Block::Par(next)) if next.len() > 1 && matches!(next[0], Inline::Strong(_))
                || at > 0 && !text::is_bold(next));
        let short = text::block_words(&front.abstract_[at]).len() <= 40;
        if let (Block::Par(body), false) = (&mut front.abstract_[at], title && short) {
            *body = text::unbold(std::mem::take(body));
        }
    }
    text::visit(body, &mut sweep);
    text::visit(&mut front.abstract_, &mut sweep);
    for line in [
        &mut front.title,
        &mut front.subtitle,
        &mut front.translated,
        &mut front.date,
    ] {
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
    let again = std::mem::replace(&mut ctx.numbers.again, true);
    let out = ctx.lenient(|ctx| ctx.plain_inlines(content, locator, styles));
    ctx.numbers.again = again;
    ctx.forget(nodes);
    ctx.open = open;
    Ok(out.unwrap_or_default())
}

fn lower_blocks(
    ctx: &mut Ctx,
    content: &Content,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<Vec<Block>> {
    let (nodes, open) = (ctx.nodes.len(), std::mem::take(&mut ctx.open));
    let again = std::mem::replace(&mut ctx.numbers.again, true);
    let out = ctx.lenient(|ctx| ctx.blocks(content, locator, styles));
    ctx.numbers.again = again;
    ctx.forget(nodes);
    ctx.open = open;
    Ok(out.unwrap_or_default())
}
