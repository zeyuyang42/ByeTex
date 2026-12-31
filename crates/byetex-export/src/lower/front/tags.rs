//! What each piece of a title page is. No rule decides alone: every piece
//! gets points for each role from its look, its place and its words, every
//! step from one piece to the next gets points for its order, and the reading
//! with the most points in total wins.

use super::page::{lead, Item, What};
use super::people;
use super::reader::Known;
use super::text::{self, fold, plain, squeeze, tokens};
use super::words::{self, Head, Lead};
use crate::ir::{Block, Inline};

/// The role of a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tag {
    /// The journal's name, the kind of text, a number, a web address.
    Label,
    Title,
    Subtitle,
    Names,
    Place,
    Contact,
    Date,
    /// A remark on authors or on the whole paper.
    Note,
    Abstract,
    Keywords,
    Codes,
    /// Another headed text, such as highlights.
    Extra,
    /// The paper's own text has begun.
    Body,
}

use Tag::*;

const TAGS: [Tag; 13] = [
    Label, Title, Subtitle, Names, Place, Contact, Date, Note, Abstract, Keywords, Codes, Extra,
    Body,
];

/// What can be told about a piece on its own.
#[derive(Debug, Clone, Default)]
pub struct Look {
    pub text: String,
    /// Number of words.
    pub count: usize,
    /// Size over that of ordinary text.
    pub ratio: f64,
    pub largest: bool,
    pub lead: Option<(Lead, bool)>,
    /// The word that says what comes after it, and whether it stands alone.
    pub head: Option<(Head, bool)>,
    /// Opens a part of a structured abstract.
    pub part: bool,
    /// Names with their places in one sentence.
    pub byline: bool,
    /// A post or a street, neither of which is a name.
    pub post: bool,
    /// `Anonymous Author(s)`
    pub anonymous: bool,
    /// A block in the middle of a sentence.
    pub inside: bool,
    pub street: bool,
    pub dedication: bool,
    /// `Received by the editors 3 May 2025`.
    pub dated: bool,
    /// Words of somebody else, or where they come from.
    pub epigraph: bool,
    /// The heading of the first section, typed by hand.
    pub section: bool,
    /// Where the paper stands in its journal.
    pub reference: bool,
    /// Next to another paragraph of prose.
    pub beside: bool,
    /// Where somebody is now, or what else is true of him.
    pub status: bool,
    pub orcid: bool,
    /// Names that carry marks, as in no title.
    pub marked: bool,
    /// How many places with marks of their own the line has.
    pub places: usize,
    /// The paragraph before `Introduction.` typed in bold.
    pub summary: bool,
    /// Set like the text of the paper.
    pub ordinary: bool,
    /// The text of the paper has begun: sentences set like it, and nothing
    /// else down to the first section.
    pub running: bool,
    /// A name below the same one in another script.
    pub again: bool,
    /// One of several names below the word `Authors`.
    pub listed_name: bool,
    /// One of several names that open blocks alike.
    pub twin: bool,
    /// Every name in it has initials.
    pub signed: bool,
    /// Set like the text of the paper, and how many paragraphs are.
    pub plain: usize,
    /// `plants | offices | random walk`: keywords without the word.
    pub listed: bool,
    /// From 0 to 1.
    pub names: f64,
    pub known_names: bool,
    pub place: bool,
    /// `A. Bee is with North College`
    pub with: bool,
    /// Such a sentence among others.
    pub long: bool,
    pub country: bool,
    pub mail: bool,
    /// Nothing but addresses and who they are for.
    pub only_mail: bool,
    pub date: bool,
    pub old: bool,
    /// The mark at its start.
    pub mark: Option<String>,
    /// Somebody above carries this mark, and it is no number.
    pub called: bool,
    pub prose: bool,
    /// Several sentences of ordinary text.
    pub talk: bool,
    pub thanks: bool,
    pub licence: bool,
    pub web: bool,
    pub codes: bool,
}

/// Points for a piece whose title is certain.
const SURE: f64 = 60.0;

/// The largest size at the top, where a title can be.
fn largest(items: &[Item]) -> f64 {
    let mut count = 0;
    let mut best: f64 = 0.0;
    for item in items {
        let Some(line) = item.line() else { continue };
        let words = tokens(&plain(&line.body)).len();
        let title = words <= 45 && lead(line).is_none();
        if title && (count <= 120 || !item.from_body) {
            best = best.max(line.size);
        }
        count += words;
    }
    best
}

pub fn looks(items: &[Item], known: &Known) -> Vec<Look> {
    let usual = known.usual.max(1.0);
    let top = largest(items);
    let told = if known.told.is_empty() {
        &known.authors
    } else {
        &known.told
    };
    let known_names: Vec<String> = told
        .iter()
        .map(|a| fold(&squeeze(a)))
        .filter(|a| !a.is_empty())
        .collect();
    // A sentence that is set like all others and tells nothing about the
    // authors.
    let ordinary = |item: &Item| {
        item.line().is_some_and(|l| {
            let text = plain(&l.body);
            let count = text::count(&text);
            let ends = text.trim_end().ends_with(['.', '?', ':', '!', '。']);
            (count >= 12 || count >= 2 && ends && !l.bold && !item.centered)
                && item.from_body
                && item.cell.is_none()
                && !set_off(item)
                && lead(l).is_none()
                && (l.size - usual).abs() < 0.05
                && words::head_prefix(&text).is_none()
                && leading_mark(&l.body).is_none()
                && !text.contains('@')
                && name_share(&l.body) < 0.6
                && !(count < 40 && (words::is_place(&text) || words::history(&text).is_some()))
                && !words::is_kind_of_text(&text)
                && !words::says_equal(&text)
        })
    };
    let long = |i: &&Item| ordinary(i) && text::count(&i.text()) >= 12;
    let long_count = items.iter().filter(long).count();
    let short_count = items.iter().filter(|i| ordinary(i)).count();
    // Without sections below, every sentence may be the paper's own.
    let plain_count = if known.closed {
        long_count
    } else {
        short_count
    };
    let signed = mottos(items, &known_names, top);
    let mut looks: Vec<Look> = items
        .iter()
        .enumerate()
        .map(|(at, item)| {
            let Some(line) = item.line() else {
                // `We show that` before a formula.
                let before = at
                    .checked_sub(1)
                    .map(|n| items[n].text())
                    .unwrap_or_default();
                let inside = text::count(&before) >= 6 && !before.ends_with(['.', '。', '!', '?']);
                return Look {
                    inside,
                    ..Look::default()
                };
            };
            let text = squeeze(&plain(&line.body));
            let count = text::count(&text);
            let found = lead(line);
            let source = is_source;
            let next = items.get(at + 1);
            let beside = next.filter(|n| n.par == item.par || n.boxes == item.boxes);
            let epigraph = count <= 60
                && (set_off(item) || count < 12)
                && found.is_none()
                && (source(item) && at > 0 || beside.is_some_and(source))
                || signed.iter().any(|run| run.contains(&at));
            let all = plain(&line.body);
            let head = match words::head(&all) {
                Some(head) => Some((head, true)),
                None => words::head_prefix(&all).map(|(head, _)| (head, false)),
            };
            let mut without = line.body.clone();
            super::page::without_head(&mut without);
            // `ORCID iDs: Ann Bee 0000-…; Cid Dee 0000-…` tells more of them.
            let ids = tokens(&text).first().is_some_and(|w| w == "orcid");
            // `S.-M. Ryu is with Daehan Automation, Seoul.`
            let parts = words::sentences(&text);
            let with = parts.len() == 1 && words::says_with(&text);
            // `Received 3 May. A. Bee is with North College. C. Dee is …`
            let long = parts.len() > 1 && parts.iter().any(|p| words::says_with(p));
            let names = if ids || with || long { 0.0 } else { name_share(&without) };
            // `By Suharto`
            let by = plain(&without) != all && words::is_name(plain(&without).trim());
            let names = if by && names > 0.0 { 1.0 } else { names };
            let marked = names > 0.9 && {
                let found = people::persons(&without);
                found.iter().any(|p| !p.marks.is_empty())
            };
            let own = super::page::marked_parts(&line.body);
            let own = own
                .iter()
                .filter(|(m, p)| m.is_some() && words::is_place(&plain(p)));
            let first = |i: &Item| {
                i.line()
                    .is_some_and(|l| opens_part(l) && !l.bold && starts_paper(&i.text()))
            };
            let unlabelled = |i: &Item| {
                i.line().is_some_and(|l| {
                    lead(l).is_none() && !opens_part(l) && tokens(&i.text()).len() >= 25
                })
            };
            // All in bold above ordinary text, as in Nature.
            let bold = |i: &Item| {
                let line = i.line().filter(|l| l.bold && lead(l).is_none());
                line.is_some() && words::is_talk(&i.text()) && tokens(&i.text()).len() >= 20
            };
            let below = |i: &Item| {
                let line = i
                    .line()
                    .filter(|l| !l.bold && lead(l).is_none() && l.size > usual * 0.95);
                i.from_body && line.is_some() && words::is_talk(&i.text())
            };
            let begins = below(item) && items[..at].iter().any(bold);
            let summary = next.is_some_and(|n| first(n) && unlabelled(item))
                || bold(item) && items[at + 1..].iter().any(below);
            // `Introduction:` over `Methods:` belongs to the abstract.
            let parted = opens_part(line)
                && next
                    .and_then(Item::line)
                    .is_some_and(|l| opens_part(l) && !starts_paper(&plain(&l.body)) && !l.bold);
            let opened = first(item) && at > 0 && unlabelled(&items[at - 1]);
            let orcid = words::orcid(&text).is_some() || words::orcids(&text).next().is_some();
            let (mails, rest) = super::page::line_mails(&line.body);
            // `²Institute of …`, set tight
            let rest = match line
                .body
                .iter()
                .position(|i| !text::is_blank(std::slice::from_ref(i)))
            {
                Some(at) if matches!(line.body[at], Inline::Super(_)) => {
                    super::page::line_mails(&line.body[at + 1..]).1
                }
                _ => rest,
            };
            let folded = fold(&text);
            let codes = words::is_codes(&text) && !text.ends_with('.')
                || found.as_ref().is_some_and(|_| words::is_codes(&text));
            Look {
                inside: false,
                ratio: line.size / usual,
                largest: line.size > 0.0 && (line.size - top).abs() < 0.05,
                part: opens_part(line),
                names,
                section: opened
                    || begins
                    || item.from_body && (runs_in(line) && !parted || words::is_salutation(&text))
                    || count <= 8
                        && (line.bold || line.size > usual * 1.05)
                        && words::is_section(&text)
                    // `1. Methods`, but not `3 Ways to Cook` over the paper.
                    || count <= 10
                        && line.bold
                        && item.from_body
                        && !item.centered
                        && line.size < usual * 1.3
                        && numbered_word(&text)
                        && names < 0.5
                        && !words::is_place(&text)
                        && !ends_in_country(&text),
                marked,
                places: own.count(),
                summary,
                again: false,
                listed_name: false,
                twin: false,
                signed: false,
                ordinary: ordinary(item),
                running: false,
                reference: words::is_reference(&text),
                beside: (at > 0 && ordinary(&items[at - 1]))
                    || items.get(at + 1).is_some_and(&ordinary),
                status: words::is_status(&super::page::leading_mark(&text).1),
                orcid,
                // `La Quebrada, Perú` below a name is no person.
                byline: !marked && people::byline(&text).is_some_and(|b| {
                    item.cell.is_none() || b.iter().any(|(_, p)| words::is_place(p))
                }),
                post: words::is_post(&text),
                // `— Anonymous, 1911` below a motto
                anonymous: super::shown::says_anonymous(&text) && count < 14 && !epigraph,
                street: !orcid && words::is_street(&rest),
                dedication: words::is_dedication(&text) || words::is_part_of_thesis(&text),
                dated: count < 40 && words::history(&text).is_some(),
                epigraph,
                // `Methods. We asked …` under `Abstract` is one of its parts.
                plain: match ordinary(item)
                    && !(opens_part(line) && under_word(&items[..at]))
                    && !under_word(&items[at.saturating_sub(1)..at])
                {
                    true => plain_count,
                    false => 0,
                },
                listed: is_listed(&text),
                head,
                known_names: known_names.iter().any(|n| folded.contains(n.as_str())),
                with: with || long,
                long,
                place: (with || item.town || !long && words::is_place(&rest)) && !is_web(&text),
                country: ends_in_country(&rest) && !words::names_meeting(&text),
                mail: !mails.is_empty(),
                only_mail: !mails.is_empty() && people::only_filler(&names_out(&rest)),
                date: words::is_version(&text)
                    || words::history(&text).is_some()
                    || in_town(&text)
                    // `2026年6月12日`
                    || text.contains('年') && text.chars().count() < 16 && words::date(&text).is_some(),
                old: words::is_kind_of_text(&text) && !words::is_part_of_thesis(&text)
                    || words::submission(&text).is_some()
                    || words::is_paper_number(&text)
                    || count <= 20 && words::names_meeting(&text)
                    || words::is_request(&text) && (!ordinary(item) || {
                        // Over the abstract no text has begun.
                        let mut below = items[at + 1..].iter().filter_map(Item::line);
                        below.any(|l| lead(l).is_some_and(|(what, _)| what == Lead::Abstract))
                    })
                    // `*CITATION* Bee, A. (2025). …`
                    || matches!(line.body.first(), Some(Inline::Strong(b))
                        if line.body.len() > 1 && words::is_about_text(&plain(b))),
                mark: leading_mark(&line.body),
                called: false,
                talk: count >= 20 && !text.contains('@') && words::is_talk(&text),
                prose: count >= 12
                    && names < 0.9
                    && (text.ends_with(['.', ':', '?', '!', '。'])
                        || text.contains(". ")
                        || count > 45),
                thanks: words::says_thanks(&text),
                // `© 2026 A. Bee, C. Dee` is how some journals name them.
                licence: words::is_licence(&text) && !(names > 0.9 && count < 40),
                web: is_web(&text),
                lead: found.map(|(what, rest)| (what, text::is_blank(&rest))),
                codes,
                text,
                count,
            }
        })
        .collect();
    // `& Dai` goes on with the list.
    for look in looks.iter_mut().filter(|l| l.count <= 4) {
        let joins = ["& ", "and ", "und ", "et "]
            .iter()
            .any(|w| look.text.starts_with(w));
        if joins && look.names > 0.3 {
            look.names = look.names.max(0.95);
        }
    }
    one_group(&mut looks);
    whole_abstract(items, &mut looks);
    romanised(items, &mut looks);
    below_word(items, &mut looks);
    // `Ann Bee (North College), Cid Dee (Huttenet)` may be long.
    for look in looks
        .iter_mut()
        .filter(|l| l.byline && (l.prose || l.count >= 45))
    {
        if people::bracketed(&look.text).is_some() {
            look.prose = false;
            look.plain = 0;
        }
    }
    openers(items, &mut looks);
    units(items, &mut looks);
    twins(items, &mut looks);
    beside(items, &mut looks);
    rows(items, &mut looks);
    under_names(items, known, &mut looks);
    led_to(items, &mut looks);
    roads(items, &mut looks);
    initials(&mut looks);
    running(items, known, &mut looks);
    called(items, &mut looks);
    looks
}

/// `* Lecturer, North College. I thank …` below the abstract.
fn called(items: &[Item], looks: &mut [Look]) {
    let mut marks: Vec<String> = Vec::new();
    for at in 0..items.len() {
        let look = &mut looks[at];
        let own = look.mark.as_ref().map(|m| m.replace('∗', "*"));
        look.called = own.is_some_and(|m| people::is_symbol(&m) && marks.contains(&m));
        if let Some(line) = items[at].line().filter(|_| look.marked) {
            marks.extend(
                people::persons(&line.body)
                    .into_iter()
                    .flat_map(|p| p.marks),
            );
        }
    }
}

/// Where the text begins without a heading: below the last piece of the title
/// page all is set like the rest of the text, and speaks in sentences.
fn running(items: &[Item], known: &Known, looks: &mut [Look]) {
    if let Some(start) = items.iter().position(|i| i.begins) {
        for look in &mut looks[start..] {
            look.running = true;
        }
        return;
    }
    let speaks = |at: usize| {
        let (item, look) = (&items[at], &looks[at]);
        let Some(line) = item.line() else {
            return !matches!(&item.what, What::Block(Block::Rule));
        };
        let about = look.known_names && look.count < 40
            || look.mail
            || look.mark.is_some()
            || look.old
            || look.dated
            || look.licence
            || look.reference
            || look.status
            || look.part
            || look.byline
            || words::says_equal(&look.text)
            || words::says_thanks(&look.text)
            || words::says_corresponding(&look.text);
        item.flush
            && line.heading.is_none()
            && look.lead.is_none()
            && look.head.is_none()
            && !about
            && words::is_sentence(&look.text)
    };
    let mut start = items.len();
    while start > 0 && items[start - 1].from_body && speaks(start - 1) {
        start -= 1;
    }
    // A paragraph is text as a whole or not at all, and a formula does not
    // begin it.
    while start > 0
        && start < items.len()
        && (items[start].par == items[start - 1].par || items[start].line().is_none())
    {
        start += 1;
    }
    if start == 0 || start >= items.len() {
        return;
    }
    // Below its word an abstract may look like this, too, and without the
    // word a single long paragraph above `Introduction`.
    let above = &looks[start - 1];
    let headed = matches!(above.lead, Some((what, bare)) if bare || what == Lead::Abstract)
        || matches!(above.head, Some((_, true)));
    let lines: Vec<usize> = (start..items.len())
        .filter(|&i| items[i].line().is_some())
        .collect();
    let long = known.closed && matches!(lines.as_slice(), [one] if looks[*one].count > 45);
    if headed || long {
        return;
    }
    for look in &mut looks[start..] {
        look.running = true;
    }
}

/// `The DEEP Collaboration` signs a paper that names nobody else above its
/// abstract.
fn one_group(looks: &mut [Look]) {
    const SURE: &[&str] = &["collaboration", "consortium", "kollaboration", "konsortium"];
    let end = looks.iter().position(|l| l.lead.is_some()).unwrap_or(0);
    let named = |l: &Look| l.names > 0.9 && l.count > 1 || l.byline || l.head.is_some();
    let group = |l: &Look| {
        l.count <= 7
            && words::is_group(&l.text)
            && tokens(&l.text)
                .last()
                .is_some_and(|w| SURE.contains(&w.as_str()))
    };
    // Among others it has to say so: `The DEEP Collaboration`.
    let others = looks[..end].iter().any(named);
    let group = |l: &Look| group(l) && (!others || l.text.trim().starts_with("The "));
    let mut found = looks[..end].iter_mut().filter(|l| group(l));
    if let (Some(one), None) = (found.next(), found.next()) {
        one.names = 1.0;
        one.signed = true;
        one.place = false;
    }
}

/// `Availability: …` and `Supplementary information: …` in one paragraph with
/// `Motivation: …` and `Results: …`, as in Bioinformatics.
fn whole_abstract(items: &[Item], looks: &mut [Look]) {
    const MORE: &[&str] = &[
        "availability",
        "availability and implementation",
        "implementation",
        "supplementary information",
        "supplementary data",
        "code availability",
        "database url",
    ];
    for at in 1..items.len() {
        let par = items[at].par;
        let above = (0..at).rev().take_while(|&i| items[i].par == par);
        let inside = above.filter(|&i| looks[i].part).count() > 1;
        let head = looks[at].text.split(':').next().unwrap_or_default();
        if inside && MORE.contains(&tokens(head).join(" ").as_str()) {
            looks[at].part = true;
            looks[at].old = false;
            looks[at].web = false;
            looks[at].licence = false;
        }
    }
}

/// `А. В. Крылова, П. С. Дорохов` can only be people, and then a line in
/// capitals without initials is not.
fn initials(looks: &mut [Look]) {
    let initial = |w: &str| {
        let letters: Vec<char> = w.chars().filter(|c| c.is_alphabetic()).collect();
        w.ends_with('.')
            && w.contains('.')
            && letters.len() <= 3
            && letters.iter().all(|c| c.is_uppercase())
    };
    let signed = |look: &Look| {
        let who = look.text.split([',', ';']).filter(|p| !p.trim().is_empty());
        let who: Vec<&str> = who.collect();
        look.names > 0.9 && who.iter().all(|p| p.split_whitespace().any(initial))
    };
    let shouts =
        |l: &Look| l.count >= 3 && is_shouted(&l.text) && !l.text.split_whitespace().any(initial);
    if !looks.iter().any(signed) {
        return;
    }
    let certain: Vec<bool> = looks.iter().map(signed).collect();
    for (look, signed) in looks.iter_mut().zip(certain) {
        if signed && look.count <= 60 {
            look.signed = true;
        } else if shouts(look) && !look.known_names && !look.marked && !look.byline {
            look.names = 0.0;
        }
    }
}

/// Under `Authors` one name after the other has its place below it.
fn below_word(items: &[Item], looks: &mut [Look]) {
    for at in 0..items.len() {
        if looks[at].head != Some((Head::Names, true)) {
            continue;
        }
        for next in at + 1..items.len() {
            let look = &looks[next];
            if items[next].par != items[at].par || look.head.is_some() || look.lead.is_some() {
                break;
            }
            let lodged = looks.get(next + 1).is_some_and(|l| l.place || l.country);
            looks[next].listed_name =
                looks[next].names > 0.9 && looks[next].count > 1 && !looks[next].place && lodged;
        }
    }
}

/// `Rio MINASE` in small type below 水無瀬 理緒
fn romanised(items: &[Item], looks: &mut [Look]) {
    let latin = |l: &Look| people::is_latin(&l.text);
    for at in 1..items.len() {
        let below = |i: usize| match (&items[at].spot, &items[i].spot) {
            (Some(b), Some(a)) => b.below(a) && b.size < a.size,
            _ => false,
        };
        let named = |l: &Look| l.names > 0.9 && l.count <= 5;
        let twin = |i: usize| named(&looks[i]) && !latin(&looks[i]) && below(i);
        looks[at].again = named(&looks[at]) && latin(&looks[at]) && (0..at).any(twin);
    }
}

/// `Kisumu Road` below `The Old Brewery` is nobody.
fn roads(items: &[Item], looks: &mut [Look]) {
    const KINDS: &[&str] = &[
        "road",
        "street",
        "avenue",
        "lane",
        "drive",
        "square",
        "court",
        "way",
        "boulevard",
        "terrace",
        "crescent",
        "highway",
        "park",
        "hill",
        "gate",
    ];
    for at in 1..items.len() {
        let above = &looks[at - 1];
        let near = items[at].par == items[at - 1].par;
        let lodged = above.place || above.street || above.country;
        let last = tokens(&looks[at].text).pop().unwrap_or_default();
        let look = &looks[at];
        if near && lodged && look.count <= 4 && !look.marked && KINDS.contains(&last.as_str()) {
            looks[at].names = 0.0;
            looks[at].street = true;
        } else if near && lodged && look.count <= 5 && look.country && !look.marked {
            // `Glenavon, UK` below `University of Glenavon`
            looks[at].names = 0.0;
        }
    }
}

/// `² Huttenet Collective` where a name has the mark 2 is no person.
fn led_to(items: &[Item], looks: &mut [Look]) {
    let mut marks: Vec<String> = Vec::new();
    for (item, look) in items.iter().zip(looks) {
        let Some(line) = item.line() else { continue };
        if look.names > 0.9 && look.mark.is_none() {
            let found = people::persons(&line.body).into_iter();
            marks.extend(found.flat_map(|p| p.marks));
        }
        let led = look.mark.as_ref().is_some_and(|m| marks.contains(m));
        if led && numbered(look) && look.names > 0.0 && look.count <= 16 && !look.mail {
            look.names = 0.0;
            look.place = true;
            look.marked = false;
        }
    }
}

/// `Port Sarre` in small type below a name in bold is no person.
fn under_names(items: &[Item], known: &Known, looks: &mut [Look]) {
    let mut at = 1;
    while at < items.len() {
        let (a, b) = (&items[at - 1], &items[at]);
        let sure = looks[at - 1].names > 0.9 && looks[at - 1].count > 1 && !looks[at - 1].place;
        let near = a.par == b.par && a.cell == b.cell && !alike(a, b);
        let lesser = match (a.line(), b.line()) {
            (Some(x), Some(y)) => y.size < x.size - 0.3 || x.bold && !y.bold && y.size <= x.size,
            _ => false,
        };
        if !(sure && near && lesser) {
            at += 1;
            continue;
        }
        let first = at;
        while at < items.len() && items[at].par == a.par && alike(&items[first], &items[at]) {
            let look = &mut looks[at];
            let bare = words::without_title(&look.text);
            let person = look.again
                || look.marked
                || look.known_names
                || look.byline
                || bare != look.text.trim()
                || words::is_given(bare)
                || known.authors.iter().any(|n| n == bare);
            let free = !look.mail && !look.date && !look.web && !look.post && !look.old;
            if look.names > 0.0 && look.count <= 8 && free && !person {
                look.names = 0.0;
                look.place = true;
            }
            at += 1;
        }
    }
}

/// `Ann Bee (North College)` over `Cid Dee (Huttenet)`: lines of one kind
/// tell the same things.
fn rows(items: &[Item], looks: &mut [Look]) {
    let cut = |at: usize, by: &str| {
        let (name, rest) = looks[at].text.split_once(by)?;
        let name = name.trim();
        let person = words::is_name(name) && name.contains(' ') && !words::is_place(name);
        // `Ann Bee (with Cid Dee)`
        let person =
            person && !(looks[at].names > 0.9 && words::together(&looks[at].text).is_some());
        (person && !rest.trim().is_empty() && looks[at].count <= 30).then_some(())
    };
    // `*Ann Bee*, Red Kite`: the name has a style of its own.
    let styled = |at: usize, by: &str| {
        let line = items[at].line().map(|l| l.body.as_slice());
        let first = match line {
            Some([Inline::Strong(b) | Inline::SmallCaps(b) | Inline::Emph(b), _, ..]) => plain(b),
            _ => return false,
        };
        let name = looks[at].text.split(by).next().unwrap_or_default();
        squeeze(&first) == name.trim()
    };
    let mailed = |at: usize, by: &str| {
        let name = looks[at].text.split(by).next().unwrap_or_default();
        let next = looks.get(at + 1).filter(|l| l.only_mail)?;
        let mail = words::emails(&next.text).0.into_iter().next()?;
        let local = fold(mail.split('@').next()?);
        (people::fits_mail(name, &local) >= 0.5).then_some(())
    };
    let sure = |at: usize| {
        let look = &looks[at];
        look.byline || look.place || look.mail || ends_in_country(look.text.trim_end_matches(')'))
    };
    let mut found = Vec::new();
    for by in [" (", " – ", " — ", " | ", " / ", " · ", ", "] {
        let all: Vec<usize> = (0..items.len())
            .filter(|&at| items[at].line().is_some_and(|l| l.heading.is_none()))
            .filter(|&at| looks[at].lead.is_none() && cut(at, by).is_some())
            .collect();
        // `#text(12pt)[Ann Bee] | Oslo`: the longer part tells the size.
        let near = |a: usize, b: usize| {
            let size = |i: usize| items[i].line().map_or(0.0, |l| l.size);
            alike(&items[a], &items[b])
                || by != ", "
                    && items[a].par == items[b].par
                    && (size(a) / size(b).max(1.0)).max(size(b) / size(a).max(1.0)) < 1.35
        };
        for run in all.chunk_by(|&a, &b| b == a + 1 && near(a, b)) {
            let known = run.iter().filter(|&&at| sure(at)).count();
            // Hardly anything but people stands in rows such as `Ann Bee | Oslo`.
            let sure = match by {
                ", " => known > 0 && known + 1 >= run.len(),
                _ => known > 0 || items[run[0]].from_body && run[0] > 0,
            };
            let sure = sure || run.len() > 1 && run.iter().all(|&at| styled(at, by));
            let alone = run.len() == 1
                && run[0] > 0
                && (styled(run[0], by) || mailed(run[0], by).is_some())
                && !looks[run[0]].prose
                && !looks[run[0]].text.contains("; ");
            if run.len() > 1 && sure || alone {
                found.extend(run.iter().copied());
            }
        }
    }
    for at in found {
        looks[at].byline = true;
    }
}

/// Several names in the same type, each with its lines below: none of them
/// is a subtitle or a remark.
fn twins(items: &[Item], looks: &mut [Look]) {
    let name = |at: usize| {
        let look = &looks[at];
        look.names > 0.9
            && (2..=5).contains(&look.count)
            && !look.place
            && !look.old
            && !look.text.contains(|c: char| c == ',' || c.is_ascii_digit())
    };
    // A letter is signed below its text.
    let text = |l: &Look| l.lead.is_some() || l.prose && !l.byline && l.count > 14;
    let end = looks.iter().position(text);
    let all: Vec<usize> = (0..end.unwrap_or(looks.len()).min(80))
        .filter(|&at| items[at].line().is_some_and(|l| l.heading.is_none()) && name(at))
        .collect();
    let below = |at: usize| {
        let next = items.get(at + 1).filter(|n| n.par == items[at].par);
        next.is_some_and(|n| n.line().is_some() && !name(at + 1))
    };
    let twin = |a: usize, b: usize| {
        let same = items[a].cell.is_some() == items[b].cell.is_some();
        a != b && same && below(b) && alike(&items[a], &items[b])
    };
    let found: Vec<usize> = all
        .iter()
        .copied()
        .filter(|&a| below(a) && all.iter().any(|&b| twin(a, b)))
        .collect();
    for at in found {
        looks[at].twin = true;
    }
    // `Ann Bee, Cid Dee` and in the same paragraph where they work
    for at in 1..end.unwrap_or(looks.len()).min(30) {
        let (look, next) = (&looks[at - 1], &looks[at]);
        let all = look.names > 0.9 && look.count <= 30 && !look.place && !look.old;
        let home = next.place || next.country || next.street;
        let home = home || next.only_mail || next.text.contains(|c: char| c.is_ascii_digit());
        let same = items[at].par == items[at - 1].par && items[at - 1].line().is_some();
        if all && home && same && !next.date && look.text.contains(' ') && !look.mail {
            looks[at - 1].twin = true;
        }
    }
}

/// `Suharto` over an address in a cell of its own, or on a line between
/// `Ann Bee` and `Cid Dee`: one word that is somebody's name.
fn openers(items: &[Item], looks: &mut [Look]) {
    let single = |l: &Look| {
        let free = !l.place && !l.country && !l.date && !l.old && !l.mail && l.mark.is_none();
        l.count == 1 && l.names > 0.0 && free && words::is_name(&l.text)
    };
    let mut found = Vec::new();
    for at in 0..items.len() {
        let cell = items[at].cell;
        let opens = cell.is_some() && (at == 0 || items[at - 1].cell != cell);
        let below = items
            .get(at + 1)
            .filter(|i| i.cell == cell && i.line().is_some());
        let home = |l: &Look| l.place || l.mail || l.country || words::is_firm(&l.text);
        if opens && single(&looks[at]) && below.is_some() && home(&looks[at + 1]) {
            found.push(at);
        }
    }
    let mut at = 0;
    while at < items.len() {
        let first = at;
        let named = |i: usize| {
            let full = looks[i].names > 0.9 && looks[i].count > 1 && !looks[i].place;
            items[i].line().is_some() && (full || single(&looks[i]))
        };
        // One list: each on a line of its own below the one before.
        let next = |i: usize| {
            let (a, b) = (&items[i - 1], &items[i]);
            let apart = a.par != b.par;
            let below = match (&a.spot, &b.spot) {
                (Some(a), Some(b)) => b.below(a),
                _ => true,
            };
            let start = first + 1;
            !b.glued && below && apart == (items[first].par != items[start].par)
        };
        while at < items.len()
            && named(at)
            && alike(&items[first], &items[at])
            && face(&items[first]) == face(&items[at])
            && (at == first || next(at))
        {
            at += 1;
        }
        let few: Vec<usize> = (first..at).filter(|&i| single(&looks[i])).collect();
        // Not `Ann Bee`, `Old Museum`, `Ghent`
        let inner = few.iter().all(|&i| i + 1 < at);
        if few.len() * 3 < at - first && inner && items[first].cell.is_none() {
            found.extend(few);
        }
        at = at.max(first + 1);
    }
    for at in found {
        looks[at].names = 1.0;
    }
}

/// `Vision Team` over `Red Kite Ltd.` is a part of the house, while `The KITE
/// Team` over `North College` may have written the paper.
fn units(items: &[Item], looks: &mut [Look]) {
    for at in 0..items.len().saturating_sub(1) {
        let (look, next) = (&looks[at], &looks[at + 1]);
        let house = next.place || words::is_firm(&next.text);
        let near = items[at].par == items[at + 1].par && items[at].cell == items[at + 1].cell;
        let alone = look.count <= 4 && !look.text.contains(',') && !look.text.starts_with("The ");
        // Somebody is named beside it.
        let from = at.saturating_sub(1);
        let named = |o: usize| {
            o != at
                && looks[o].names > 0.9
                && looks[o].count > 1
                && !words::is_group(&looks[o].text)
        };
        let named = (from..items.len()).any(named);
        // `Co-investigators` are people.
        let people = look.text.ends_with("ors");
        if house
            && near
            && alone
            && named
            && !people
            && words::is_group(&look.text)
            && !look.known_names
        {
            looks[at].names = 0.0;
            looks[at].place = true;
        }
    }
}

/// Cells next to each other are built alike: where the others have their
/// place of work, `INRAE Dijon` is one, too.
fn beside(items: &[Item], looks: &mut [Look]) {
    let mut cells: Vec<Vec<usize>> = Vec::new();
    for (at, item) in items.iter().enumerate() {
        if item.cell.is_none() || item.line().is_none() {
            continue;
        }
        match cells.last_mut() {
            Some(cell) if cell.last().is_some_and(|&b| items[b].cell == item.cell) => cell.push(at),
            _ => cells.push(vec![at]),
        }
    }
    // Without cells, each name opens its own piece.
    if cells.is_empty() {
        let line = |i: usize| items[i].line().is_some();
        let one = |i: usize| line(i) && looks[i].names > 0.9 && looks[i].count <= 5;
        let first = (0..items.len()).find(|&i| one(i)).unwrap_or(items.len());
        for at in (first..items.len()).take_while(|&i| line(i) && items[i].par == items[first].par)
        {
            match cells.last_mut() {
                Some(cell) if !one(at) => cell.push(at),
                _ => cells.push(vec![at]),
            }
        }
    }
    for cell in &cells {
        for (n, &at) in cell.iter().enumerate().skip(1) {
            let others = cells
                .iter()
                .filter(|c| c.len() == cell.len() && c[0] != cell[0]);
            let others: Vec<usize> = others.map(|c| c[n]).collect();
            let places = others.iter().filter(|&&o| looks[o].place).count();
            let named = looks[cell[0]].names > 0.9;
            let look = &looks[at];
            let free = look.count <= 8 && !look.mail && !look.date && !look.web && !look.post;
            if named && free && !look.place && !look.country && places * 2 > others.len() {
                looks[at].place = true;
                looks[at].names = 0.0;
            }
        }
    }
}

/// `**Methods.** We …`, `METHODS`: only words that are set apart.
fn opens_part(line: &super::page::Line) -> bool {
    if line.bold && words::is_part(&plain(&line.body)) {
        return true;
    }
    let first = line.body.iter().find(|i| match i {
        Inline::Text(t) => !t.trim().is_empty(),
        Inline::Anchor(_) => false,
        _ => true,
    });
    match first {
        Some(Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b)) => {
            words::is_part(&plain(b))
        }
        Some(Inline::Text(t)) => {
            let head = t.split([':', '.', '—', '–']).next().unwrap_or_default();
            let capitals =
                head.chars().any(char::is_alphabetic) && !head.chars().any(char::is_lowercase);
            (capitals || head.len() < t.len()) && words::is_part(head)
        }
        _ => false,
    }
}

/// Whether the word `Abstract` stood alone on a line above.
fn under_word(above: &[Item]) -> bool {
    let word = |i: &Item| i.line().and_then(lead);
    above
        .iter()
        .any(|i| matches!(word(i), Some((Lead::Abstract, rest)) if text::is_blank(&rest)))
}

/// The mark in front of a note or an address.
fn leading_mark(body: &[Inline]) -> Option<String> {
    let first = body
        .iter()
        .find(|i| !matches!(i, Inline::Text(t) if t.trim().is_empty()))?;
    if let Inline::Super(b) = first {
        let mark = squeeze(&plain(b));
        return (mark.chars().count() <= 5).then_some(mark);
    }
    super::page::leading_mark(&plain(body)).0
}

/// Whether what follows the first name is set in another way than it.
fn mixed(body: &[Inline]) -> bool {
    let word = |t: &str| {
        t.split_whitespace()
            .any(|w| w.starts_with(char::is_uppercase))
    };
    let styled = |i: &Inline| {
        matches!(
            i,
            Inline::Strong(_) | Inline::Emph(_) | Inline::SmallCaps(_)
        )
    };
    let mut parts = body
        .iter()
        .filter(|i| !text::is_blank(std::slice::from_ref(i)));
    parts.next().is_some_and(styled) && parts.any(|i| matches!(i, Inline::Text(t) if word(t)))
}

/// How the first letters of a line are set.
fn face(item: &Item) -> Option<std::mem::Discriminant<Inline>> {
    let line = item.line()?;
    let mut parts = line
        .body
        .iter()
        .filter(|i| !text::is_blank(std::slice::from_ref(i)));
    parts.next().map(std::mem::discriminant)
}

/// How much of a line is made of persons' names.
fn name_share(body: &[Inline]) -> f64 {
    let found = people::persons(body);
    if found.is_empty() {
        return 0.0;
    }
    // `Suharto` beside `Ann Bee` is a person, too.
    let full = |p: &people::Person| {
        let name = &p.author.name;
        name.contains(' ') && words::is_name(name)
    };
    // but `Old Mill House, Ghent` is a house in a town.
    let town = found.len() == 2 && plain(body).contains(", ");
    let led = leading_mark(body).is_some();
    // `Ann Bee | Nordlys, Oslo` is one of them with her house.
    let few = found.iter().filter(|p| full(p)).count() * 2 > found.len();
    let others = few && found.len() > 2 && !town && !led && !mixed(body);
    let last = |p: &people::Person| found.last().is_some_and(|l| std::ptr::eq(l, p));
    let own = |p: &people::Person| {
        let mail = p.author.email.as_deref().and_then(|m| m.split('@').next());
        mail.is_some_and(|m| people::fits_mail(&p.author.name, m) > 0.6)
    };
    let good = |p: &people::Person| {
        // `Ann Bee, Dr. phil.`
        let mut parts = p.author.name.split(", ");
        let first = parts.next().unwrap_or_default();
        let name = match parts.all(words::is_degree) {
            true => first,
            false => p.author.name.as_str(),
        };
        let count = name.split_whitespace().count();
        match words::is_name(name) {
            false if found.len() > 2 && words::is_group(name) => 1.0,
            true if count >= 2 || !p.marks.is_empty() => 1.0,
            // Nobody hangs a note on a town.
            true if others && !last(p) || p.author.note.is_some() || own(p) => 1.0,
            true if name.contains(['.', '-']) || found.len() > 2 => 0.7,
            true => 0.4,
            false => 0.0,
        }
    };
    found.iter().map(good).sum::<f64>() / found.len() as f64
}

/// A line without the names in brackets behind an address.
fn names_out(rest: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in rest.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            c if depth <= 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// `Horní Louky, 5. května 2026`, as letters have it.
fn in_town(text: &str) -> bool {
    text.split_once(", ").is_some_and(|(town, day)| {
        tokens(town).len() <= 3
            && !words::is_place(town)
            && !town.contains(|c: char| c.is_ascii_digit())
            && town.starts_with(char::is_uppercase)
            && tokens(day).len() <= 5
            && words::date(day).is_some()
    })
}

pub fn ends_in_country(text: &str) -> bool {
    let last = text.rsplit(',').next().unwrap_or_default();
    words::is_country(last.trim().trim_end_matches('.'))
}

/// `Introduction. Coffee contains`: the text of the paper, not of its abstract.
fn starts_paper(text: &str) -> bool {
    let head = text.split(['.', ':']).next().unwrap_or_default();
    words::is_section(head)
}

/// `2. Methods`
/// `*1. Introduction.* Let C be …`: a heading typed into the paragraph.
fn runs_in(line: &super::page::Line) -> bool {
    let (Some(Inline::Strong(b) | Inline::Emph(b)), true) =
        (line.body.first(), line.body.len() > 1)
    else {
        return false;
    };
    let head = plain(b);
    let head = head.trim();
    tokens(head).len() <= 8
        && head.ends_with(['.', ':'])
        && (numbered_word(head) || words::is_section(head.trim_end_matches(['.', ':'])))
        && !words::is_place(head)
        && !ends_in_country(head)
}

fn numbered_word(text: &str) -> bool {
    let rest = text.trim_start_matches(|c: char| c.is_ascii_digit());
    let number = text.len() - rest.len();
    (1..=2).contains(&number)
        && rest
            .trim_start_matches(['.', ' '])
            .starts_with(char::is_uppercase)
        && rest.starts_with(['.', ' '])
}

fn is_web(text: &str) -> bool {
    let lower = text.to_lowercase();
    let start = ["http", "www.", "doi", "arxiv", "issn", "isbn"];
    let host = |w: &str| {
        let end = w
            .trim_end_matches('/')
            .rsplit('.')
            .next()
            .unwrap_or_default();
        w.len() > 6
            && w.contains('.')
            && w.chars()
                .all(|c| c.is_ascii_alphanumeric() || "./-_".contains(c))
            && w.starts_with(|c: char| c.is_ascii_lowercase())
            && (2..=5).contains(&end.len())
            && end.chars().all(|c| c.is_ascii_lowercase())
    };
    start.iter().any(|w| lower.starts_with(w))
        || lower.contains("://")
        || !text.contains(' ') && host(text)
        || lower.contains("homepage")
        || lower.contains("doi.org/")
        || lower.contains("www.")
}

/// Points for one piece in one role.
/// At least three short parts, set apart by bars or dots.
fn is_listed(text: &str) -> bool {
    // `#cartography #uncertainty`
    if text.split_whitespace().count() > 1 && text.split_whitespace().all(|w| w.starts_with('#')) {
        return true;
    }
    ['|', '·', '•', '⋄'].iter().any(|m| {
        let parts: Vec<&str> = text.split(*m).map(str::trim).collect();
        parts.len() > 2
            && parts.iter().all(|p| {
                let small = p
                    .split_whitespace()
                    .skip(1)
                    .filter(|w| w.starts_with(char::is_lowercase));
                (1..=4).contains(&p.split_whitespace().count())
                    && !p.contains(|c: char| c.is_ascii_digit() || c == '@')
                    && (p.starts_with(char::is_lowercase) || small.count() > 0)
            })
    })
}

/// Whether a line tells whom to write to: not `Paper and Style in Private
/// Correspondence`.
fn calls(look: &Look) -> bool {
    let first: Vec<&str> = look.text.split_whitespace().take(5).collect();
    let near = |t: &str| words::says_corresponding(t);
    near(&look.text) && (look.mail || look.count > 12 || near(&first.join(" ")))
}

fn points(item: &Item, look: &Look, tag: Tag, known: &Known, sure: Option<bool>) -> f64 {
    let Some(line) = item.line() else {
        let What::Block(block) = &item.what else {
            return 0.0;
        };
        let small = matches!(block, Block::Rule | Block::Graphic(_));
        return match tag {
            _ if small => match tag {
                Body => -1.0,
                _ => 0.0,
            },
            // Hardly any title page has a formula of its own.
            Body if item.from_body && matches!(block, Block::Equation(_)) => {
                if look.inside || !item.boxes.is_empty() {
                    2.0
                } else {
                    25.0
                }
            }
            Body if item.from_body => 1.5,
            Body => -20.0,
            Abstract | Extra => 1.0,
            Label => -3.0,
            _ => -8.0,
        };
    };
    let words = look.count as f64;
    let flag = |on: bool, points: f64| if on { points } else { 0.0 };
    if let Some(title) = sure {
        return match (tag, title) {
            (Title, true) => SURE,
            (_, true) => 0.0,
            (Title, false) => -SURE,
            _ => points(item, look, tag, known, None),
        };
    }
    // Run-in headings speak for themselves.
    if let Some((what, _)) = look.lead {
        let fits = match what {
            Lead::Abstract => tag == Abstract,
            Lead::Keywords => tag == Keywords,
            Lead::Thanks => tag == Note,
            Lead::Other if look.codes => tag == Codes,
            Lead::Other => tag == Extra,
        };
        // At the end of a paper without sections there may be one, too.
        let late = !known.closed && matches!(what, Lead::Other | Lead::Thanks);
        return match (fits, tag) {
            (true, _) if late => 3.0,
            (true, _) => 12.0,
            (false, Body) if late => 0.0,
            _ => -6.0,
        };
    }
    if let Some((what, bare)) = look.head {
        let fits = match what {
            Head::Names => tag == Names && (bare || look.names > 0.0 || look.byline),
            Head::Place => tag == Place,
            Head::Contact => tag == Contact && (bare || look.mail),
            Head::Date => tag == Date && (bare || look.date),
        };
        if fits {
            return 9.0;
        }
        if bare {
            return if tag == Label { 0.0 } else { -6.0 };
        }
    }
    if look.anonymous && !look.old {
        return if tag == Names { 9.0 } else { -4.0 };
    }
    if look.section {
        return if tag == Body { 14.0 } else { -6.0 };
    }
    if look.running {
        return if tag == Body { 14.0 } else { -6.0 };
    }
    if look.epigraph {
        return if tag == Extra { 9.0 } else { -4.0 };
    }
    if look.with && !look.long {
        return if tag == Place { 9.0 } else { -4.0 };
    }
    if look.dedication || look.long {
        return if tag == Note { 9.0 } else { -4.0 };
    }
    // One such paragraph above the first section is a summary, several are
    // the paper.
    let own = look.plain > usize::from(known.closed);
    if look.listed {
        return if tag == Keywords { 7.0 } else { -3.0 };
    }
    let text = match tag {
        Body => 0.0,
        Abstract if known.closed && look.plain == 2 && (set_off(item) || !look.beside) => 0.0,
        _ if look.plain > 3 => 12.0,
        _ => flag(own, 7.0),
    };
    let bold = flag(line.bold, 1.0);
    let heading = line.heading.is_some();
    let size = if look.ratio > 0.0 {
        look.ratio.ln() / 1.3_f64.ln()
    } else {
        0.0
    };
    let contact = look.mail || look.web;
    let points = match tag {
        Title => {
            4.0 * size.clamp(-2.0, 2.5)
                + flag(look.largest, 3.0)
                + bold
                + flag(item.centered, 0.5)
                + flag(line.heading == Some(0), 12.0)
                + flag(known.heading_title.is_some() && line.heading == known.heading_title, 12.0)
                - flag(heading && known.heading_title.is_none() && line.heading != Some(0), 12.0)
                - flag(words > 30.0, (words - 30.0) * 0.3)
                - flag(look.known_names, 6.0)
                - flag(look.signed, 5.0)
                // The university over the title of a report.
                - flag(look.place && size < 0.5 && words <= 6.0, 3.0)
                - flag(look.names > 0.9 && size < 1.0 && look.mark.is_none(), 2.0)
                - flag(look.marked, 10.0)
                - flag(contact, 5.0)
                - flag(look.date && words < 8.0, 3.0)
                - flag(look.old && size < 1.0, 3.0)
                - flag(look.old && words < 4.0, 5.0)
                // `Working Paper No. 77`, even in the largest type.
                - flag(look.old && words < 8.0 && look.text.contains(|c: char| c.is_ascii_digit()), 9.0)
                - flag(look.reference, 5.0)
                - flag(look.licence, 5.0)
                - flag(look.prose, 3.0)
                - flag(words < 2.0, 2.0)
                - 1.0
        }
        Subtitle => {
            1.0 + flag(size > 0.1, 1.5) + flag(line.bold || line_italic(item), 0.5)
                - flag(look.names > 0.9, 2.5)
                - flag(look.signed, 3.0)
                - flag(look.known_names, 8.0)
                - flag(look.place, 2.0)
                - flag(look.country, 2.0)
                - flag(contact, 6.0)
                - flag(look.date, 4.0)
                - flag(look.old, 4.0)
                - flag(look.mark.is_some(), 3.0)
                - flag(look.licence || look.thanks, 4.0)
                - flag(look.prose, 3.0)
                - flag(words < 2.0, 2.0)
                - flag(words > 25.0, 4.0)
                - flag(known.template, 2.0)
        }
        Names => {
            flag(item.row == Some(true), 5.0) - flag(item.row == Some(false), 5.0) +
            look.names * 6.0 - 3.0 + flag(look.signed, 4.0)
                + flag(look.known_names, 7.0)
                + flag(look.twin, 4.0)
                // The template told who they are.
                - flag(!look.known_names && !known.told.is_empty(), 5.0)
                // `The X Team, North College` above the title of a report.
                - flag(
                    !look.known_names && known.authors.len() > 1 && look.place && size < 1.0,
                    8.0,
                )
                + flag(look.byline && (words < 45.0 || !look.prose), 8.0)
                - flag(look.talk, 9.0)
                + flag(look.mail && !look.only_mail && look.names > 0.9, 4.0)
                + flag(look.orcid && !look.only_mail && look.names > 0.9, 6.0)
                - flag(look.post, 4.0)
                - flag(look.place && look.names < 1.0 && !look.byline, 1.5)
                - flag(look.country && !look.byline, 1.5)
                - flag(look.only_mail, 4.0)
                - flag(look.date, 4.0)
                - flag(look.old, 3.0)
                - flag(look.web, 3.0)
                - flag(numbered(look), 3.0)
                - flag(look.prose, 3.0)
                - flag(look.licence || look.thanks, 4.0)
                - flag(heading, 6.0)
                - flag(size > 1.2, 1.5)
        }
        Place => {
            flag(look.place, 3.5)
                + flag(look.country, 2.5)
                + flag(numbered(look), 2.0)
                + flag(look.places > 1, 9.0)
                + flag(look.post, 3.0)
                - flag(look.marked, 6.0)
                - flag(look.talk && look.mark.is_none(), 9.0)
                + flag(look.street, 3.0)
                - flag(look.only_mail, 5.0)
                - flag(look.known_names && !look.place, 5.0)
                - flag(look.date && !look.place, 4.0)
                - flag(look.licence || look.thanks, 4.0)
                - flag(look.prose && !look.place, 2.0)
                - flag(look.prose && words > 45.0, 4.0)
                - flag(size > 0.8, 2.0)
                - flag(look.old && !look.place, 3.0)
                - flag(look.web, 2.0)
                - flag(words > 16.0 && !look.place, 2.0)
                - flag(heading, 6.0)
                - 0.8
        }
        Contact => {
            flag(look.mail, 3.0)
                + flag(look.only_mail, 3.0)
                + flag(calls(look) && words < 40.0, 3.0)
                + flag(look.orcid, 6.0)
                - flag(!look.mail && !look.orcid && !calls(look), 5.0)
                - flag(look.known_names && look.names > 0.5, 2.0)
                // `Cid Dee²(✉)[0000-…]` on a line of its own
                - flag(look.orcid && !look.mail && look.names > 0.9 && look.count > 1, 5.0)
                - flag(look.old || look.reference, 4.0)
                - flag(look.prose && words > 45.0, 5.0)
                - flag(look.licence, 3.0)
                - flag(heading, 6.0)
        }
        Date => {
            flag(look.date, 7.0)
                - 3.0
                - flag(words > 16.0, 3.0)
                - flag(look.thanks, 3.0)
                - flag(heading, 6.0)
        }
        Note => {
            flag(look.mark.as_deref().is_some_and(people::is_symbol), 3.0)
                + flag(words::says_equal(&look.text), 5.0)
                + flag(look.thanks && words < 90.0, 4.0)
                + flag(look.status, 5.0)
                + flag(
                    look.prose && size < -0.1 && words::says_corresponding(&look.text),
                    4.0,
                )
                + flag(
                    look.known_names && look.prose && size < -0.1 && !look.old && !look.reference,
                    5.0,
                )
                + flag(look.mark.is_some() && look.prose, 1.5)
                + flag(look.called && look.prose, 5.0)
                + flag(look.prose && size < -0.2, 0.5)
                - flag(look.largest && size > 0.5, 5.0)
                - flag(look.known_names && !look.prose, 3.0)
                - flag(words > 90.0, 3.0)
                - flag(heading, 6.0)
                - 1.0
        }
        Label => {
            flag(look.old, 6.0)
                + flag(look.web, 4.0)
                + flag(look.reference, 6.0)
                + flag(look.licence, 5.0)
                + flag(is_shouted(&look.text), 1.0)
                + flag(look.text.contains('·') && !look.mail, 0.5)
                - flag(look.known_names && !look.old && !look.reference, 4.0)
                - flag(size > 1.0 && (look.largest || words > 6.0), 2.0 * size)
                - flag(look.prose && !look.licence && !look.old && !look.reference, 4.0)
                - flag(look.names > 0.9, 1.0)
                - flag(look.signed && !look.old, 5.0)
                // Two or three words that can only be a person.
                - flag(look.names > 0.9 && !look.old && (2.0..5.0).contains(&words) && !line.bold, 4.0)
                - flag(look.mark.is_some() && !look.old, 2.0)
                - flag(words > 25.0 && !look.licence && !look.old, 3.0)
                - flag(look.orcid, 3.0)
                - flag(heading, 6.0)
        }
        Abstract => {
            flag(look.part, 5.0) + flag(look.summary, 9.0) - flag(look.places > 1, 6.0)
                + flag(look.prose, 2.0)
                + flag(words > 45.0, 2.0)
                + flag(look.plain == 1 && known.closed, 3.0)
                - flag(words < 8.0 && !look.part, 1.5)
                - flag(words < 4.0 && !look.part, 2.0)
                - flag(look.old || look.reference, 5.0)
                - flag(look.orcid, 5.0)
                - flag(look.largest && size > 0.5, 6.0)
                - flag(contact, 2.0)
                - flag(look.known_names && words < 40.0, 4.0)
                // `Ann Bee, Cid Dee`: no words of a summary
                - flag(look.names > 0.9 && !look.prose && !look.part && look.text.contains(','), 4.0)
                - flag(look.licence, 4.0)
                - flag(look.date && words < 12.0, 4.0)
                - flag(look.thanks && words < 60.0, 1.0)
                - flag(look.dated, 9.0)
                - flag(look.with, 12.0)
                - flag(heading, 6.0)
        }
        Keywords | Codes => {
            flag(tag == Codes && look.codes, 9.0)
                - flag(tag == Codes && !look.codes, 6.0)
                - flag(look.prose, 3.0)
                - flag(look.thanks && words >= 5.0, 6.0)
                - flag(size > 0.6, 4.0)
                - flag(contact, 3.0)
                - flag(look.known_names, 5.0)
                - flag(look.date, 3.0)
                - flag(heading, 6.0)
                - 1.0
        }
        Extra => {
            flag(look.prose, 1.0)
                - flag(contact, 2.0)
                - flag(look.known_names, 3.0)
                - flag(size > 0.6, 5.0)
        }
        Body => {
            flag(look.prose, 3.0) + flag(words > 45.0, 1.0) + flag(heading, 6.0)
                - flag(!item.from_body, 40.0)
                - flag(!look.prose && !heading, 1.0)
                - flag(look.known_names && words < 40.0, 6.0)
                - flag(look.thanks && size < -0.3 && words < 60.0, 3.0)
                - flag(line.size > 0.0 && size.abs() > 0.15, 2.0)
        }
    };
    points - text
}

/// Whether the page has a title page at all: a line that stands out as a
/// title does, or a word that only a title page has.
pub fn is_title_page(items: &[Item], looks: &[Look], tags: &[Tag], sure: bool) -> bool {
    let lead = |look: &Look| {
        matches!(look.lead, Some((Lead::Abstract | Lead::Keywords, _))) || look.anonymous
    };
    let mut lines = (0..items.len()).filter(|&i| tags[i] != Body);
    let people = || {
        (0..items.len()).any(|i| {
            matches!(tags[i], Place | Contact) && (looks[i].place || looks[i].mail)
                || tags[i] == Names && !looks[i].text.is_empty() && looks[i].marked
        })
    };
    sure || lines.any(|i| {
        let Some(line) = items[i].line() else {
            return lead(&looks[i]);
        };
        let title = tags[i] == Title
            && (looks[i].ratio > 1.5
                || looks[i].ratio > 1.15 && !looks[i].text.ends_with('.')
                || line.heading.is_some()
                || (line.bold || items[i].centered)
                    && (looks[i].count > 2 && !looks[i].text.ends_with('.') || people()));
        title || lead(&looks[i]) || !items[i].from_body
    }) || people()
}

pub fn line_italic(item: &Item) -> bool {
    item.spot.as_ref().is_some_and(|s| s.italic)
}

/// `1 University of X`, not `* Contact`.
fn numbered(look: &Look) -> bool {
    look.mark.as_deref().is_some_and(|m| !people::is_symbol(m))
}

/// Whether a line is all capitals.
fn is_shouted(text: &str) -> bool {
    text.chars().any(char::is_uppercase) && !text.chars().any(char::is_lowercase)
}

/// Where a role stands on the way down the page.
fn rank(tag: Tag) -> i32 {
    match tag {
        Label => 0,
        Title => 1,
        Subtitle => 2,
        Names | Place | Contact | Date | Note => 3,
        Abstract | Keywords | Codes | Extra => 4,
        Body => 5,
    }
}

/// Points for one role after another.
/// `above` when the names may stand over the title.
/// `Effects of Feeding Stations on Neighbours` below a title in Korean.
fn second_language(title: &Item, below: &Item) -> bool {
    let (title, below) = (title.text(), below.text());
    let long = below.split_whitespace().count() >= 4 && !below.contains([',', '@']);
    let other = match (words::language(&title), words::language(&below)) {
        (Some(a), Some(b)) => a != b,
        _ => people::is_latin(&title) != people::is_latin(&below),
    };
    long && other
}

/// A line of several words, smaller than the title above it and larger than
/// the text, or slanted: `Corn Measures and Local Authority, 1741–1768`.
fn between(title: &Look, below: &Item, look: &Look) -> bool {
    let smaller = look.ratio < title.ratio * 0.97;
    let larger = look.ratio > 1.1 || look.ratio > 1.02 && line_italic(below);
    let small = |w: &&str| w.starts_with(char::is_lowercase) && w.chars().count() > 1;
    // `Department of Snails, North College`
    let start = |n: usize| {
        let first: Vec<&str> = look.text.split_whitespace().take(n).collect();
        first.join(" ")
    };
    // `Department of Snails`: one such word is no sign.
    let words = look.text.split_whitespace().filter(small).count();
    let words = words + usize::from(look.text.contains(" and ")) * 2;
    smaller
        && larger
        && look.count >= 4
        && words >= 2
        && !(2..4).any(|n| words::is_place(&start(n)))
        && look.mark.is_none()
        && !look.country
        && !look.known_names
        && !look.mail
        && !look.signed
        && look.names < 0.5
}

/// The last line of the authors, and not `Research Article`.
fn is_author_line(look: &Look) -> bool {
    let said = look.place || look.country || look.mail || look.names > 0.9;
    said && !look.old && !look.text.contains('/') && !words::is_kind_of_text(&look.text)
}

/// `and Other Problems`, `A First Look`: what stands below a title and begins
/// like this is nobody, and no address.
fn goes_on(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    let first = words.first().copied().unwrap_or_default();
    // `with Ann Bee` is somebody.
    let next = words
        .get(1)
        .is_some_and(|w| w.starts_with(char::is_lowercase));
    let joins =
        ["and", "or", "on", "for", "from", "und", "et"].contains(&first) || first == "with" && next;
    let small = !text.contains([',', '@']) && words.len() > 2 && words.len() < 15;
    small && (joins || first == "A") && !words::is_firm(text)
}

fn step(from: (&Item, &Look, Tag), to: (&Item, &Look, Tag), above: bool) -> f64 {
    let ((a, la, before), (b, lb, after)) = (from, to);
    let near = a.par == b.par;
    let same_look = alike(a, b);
    let headed = lb.lead.is_some();
    match (before, after) {
        // A word alone opens what comes next.
        (x, y) if x == y && matches!(la.head, Some((_, true))) => 5.0,
        (Note, Note) if la.lead.is_some_and(|(_, bare)| bare) => 5.0,
        (Body, Body) => 0.5,
        (Body, _) => -100.0,
        // Below a heading there is what it announces.
        (Abstract, x)
            if x != Abstract
                && la.part
                && la.count <= 5
                && a.boxes == b.boxes
                && lb.lead.is_none() =>
        {
            -12.0
        }
        (x, y)
            if x != y
                && lb.lead.is_none()
                && lb.head.is_none()
                && la.lead.is_some_and(|(_, bare)| bare)
                && matches!(x, Abstract | Keywords | Codes | Extra | Note) =>
        {
            -9.0
        }
        (Title, Title) => {
            // A rule parts the title from what follows.
            if a.line().is_none() && b.line().is_some() {
                -4.0
            } else if same_look {
                2.0
            } else {
                -8.0
            }
        }
        (_, Title) => match rank(before) {
            0 => 0.0,
            3 if before == Date => -1.0,
            // A name like the one above it is no title.
            3 if before == Names && same_look && la.count <= 5 && lb.names > 0.9 => -12.0,
            3 if before == Names && above => -1.0,
            // The authors with their houses over a title that stands out.
            3 if lb.largest
                && lb.ratio > la.ratio * 1.25
                && b.par != a.par
                && is_author_line(la) =>
            {
                -1.0
            }
            3 => -5.0,
            _ if before == Codes => -0.5,
            _ => -12.0,
        },
        (Title | Subtitle, Subtitle) => {
            if matches!(lb.head, Some((words::Head::Names, true))) {
                // `by` alone on its line
                -12.0
            } else if before == Subtitle && !same_look {
                -6.0
            } else if before == Subtitle && near && la.names < 0.5 && !la.place && !lb.place {
                2.0
            } else if before == Title && lb.place && second_language(a, b) {
                6.0
            } else if before == Title && words::is_chapter(&lb.text) {
                // `Part II`, which over the title is a label.
                12.0
            } else if before == Title && !same_look && goes_on(&lb.text) {
                8.0
            } else if before == Title && between(la, b, lb) {
                3.5
            } else {
                0.0
            }
        }
        (_, Subtitle) => -12.0,
        // Text goes on under its heading.
        (Abstract, Abstract) if headed || lb.part => 0.0,
        // A summary in bold, and the paper under it without a heading.
        (Abstract, Abstract)
            if la.count >= 12 && la.lead.is_none() && set_off(a) && lb.plain > 0 && !near =>
        {
            -8.0
        }
        (Abstract, Abstract) => {
            if near || la.lead.is_some_and(|(_, bare)| bare) {
                4.0
            } else if same_look && a.from_body == b.from_body {
                1.5
            } else {
                -2.0
            }
        }
        (Extra | Keywords | Codes, _) if before == after && !headed => {
            if la.lead.is_some_and(|(_, bare)| bare) || near && before != Extra {
                5.0
            } else if near {
                2.0
            } else if before == Extra && a.boxes == b.boxes && !a.boxes.is_empty() {
                4.0
            } else if before == Extra && same_look && a.boxes == b.boxes {
                1.0
            } else {
                -3.0
            }
        }
        // Without its word, an abstract has to look like one.
        (_, Abstract) if !headed => match before {
            _ if lb.summary => 0.0,
            // `Question`, `Findings` in a box of key points.
            Extra if near && a.boxes == b.boxes && !a.boxes.is_empty() => -12.0,
            Names | Place | Contact | Date | Note | Title | Subtitle => {
                if lb.part {
                    0.0
                } else if set_off(b) {
                    1.0
                } else {
                    -2.0
                }
            }
            // `Word count: 5210` among the lines on the authors.
            Label if set_off(b) && lb.prose && la.count < 6 && la.text.contains(':') => 1.0,
            Label if set_off(b) && lb.prose => -1.0,
            _ => -4.0,
        },
        (_, Keywords | Codes | Extra) if !headed => {
            if lb.codes {
                0.0
            } else if lb.listed || after == Extra {
                -8.0
            } else {
                // However long the block is that would follow.
                -300.0
            }
        }
        (Abstract, Body) => {
            if near {
                -6.0
            } else if la.lead.is_some_and(|(_, bare)| bare) {
                -8.0
            } else if same_look {
                -1.0
            } else {
                1.5
            }
        }
        (_, Body) if near => -6.0,
        (_, Body) => {
            if rank(before) == 4 {
                0.0
            } else {
                -1.5
            }
        }
        (Title, Names) => 1.0,
        // In smaller type below a name stands where somebody works.
        (Names, Names) if smaller(a, b) && !lb.again => -5.0,
        (Names, Names) => {
            if near || same_look {
                0.5
            } else {
                -1.0
            }
        }
        // What stands under a name in another look is where they work.
        (Names, Place) => {
            if same_look && a.cell.is_none() {
                0.0
            } else {
                1.2
            }
        }
        (Place, Place) => {
            if near || same_look {
                1.0
            } else {
                0.0
            }
        }
        (Place, Names) => {
            if lb.listed_name {
                2.0
            } else if near && a.cell == b.cell && a.cell.is_some() {
                -3.5
            } else if near {
                -1.5
            } else {
                0.0
            }
        }
        (Label, Label) => 0.3,
        (_, Label) => match rank(before) {
            1 | 2 => -2.0,
            _ => -0.5,
        },
        _ => match rank(after) - rank(before) {
            // Notes at the foot of the abstract.
            d if d < 0 => match after {
                Names => -4.0,
                Place => -2.0,
                _ => -0.8,
            },
            0 => 0.0,
            d => -0.2 * f64::from(d - 1),
        },
    }
}

/// Whether the second piece is in smaller type.
fn smaller(a: &Item, b: &Item) -> bool {
    match (a.line(), b.line()) {
        (Some(a), Some(b)) => b.size > 0.0 && a.size - b.size > 0.3,
        _ => false,
    }
}

/// Whether two pieces are set alike.
pub fn alike(a: &Item, b: &Item) -> bool {
    match (a.line(), b.line()) {
        (Some(x), Some(y)) => {
            let size = (x.size - y.size).abs() < 0.05;
            let left = match (&a.spot, &b.spot) {
                (Some(p), Some(q)) if !a.centered && !b.centered && p.page == q.page => {
                    (p.x.start - q.x.start).abs() < 25.0 || a.par == b.par
                }
                _ => true,
            };
            let short = |l: &super::page::Line| tokens(&plain(&l.body)).len() < 30;
            let bold = x.bold == y.bold || !short(x) || !short(y);
            size && left && bold && a.boxes == b.boxes && a.centered == b.centered
        }
        _ => a.boxes == b.boxes,
    }
}

/// `— A keeper of lamps`
fn is_source(item: &Item) -> bool {
    let text = item.text();
    item.line().is_some()
        && text.starts_with(['—', '–', '―'])
        // `― In Two Parts ―` is a subtitle.
        && !text.ends_with(['—', '–', '―'])
        && text.chars().any(char::is_alphabetic)
}

/// Whether the last of these lines says whose words the others are.
pub fn is_motto(run: &[Item]) -> bool {
    let Some((last, above)) = run.split_last() else {
        return false;
    };
    let fits = |i: &Item| {
        i.line().is_some_and(|l| {
            let text = plain(&l.body);
            lead(l).is_none()
                && !l.bold
                && l.heading.is_none()
                && text::count(&text) <= 60
                && !text.contains(['@', '©'])
                // `Results: …` in a structured abstract
                && !matches!(l.body.first(), Some(Inline::Strong(_)))
        })
    };
    if !(1..=7).contains(&above.len()) || !run.iter().all(fits) {
        return false;
    }
    if is_source(last) {
        return true;
    }
    let verses = above.iter().map(Item::text).collect::<Vec<_>>().join(" ");
    let verses = verses.trim();
    let source = last.text();
    let source = source.trim();
    // Whoever said it has a capital, and few words.
    let few = text::count(source) <= 9
        && !words::is_sentence(source)
        && !words::is_place(source)
        && words::history(source).is_none()
        // `Registration: X 17`, `DOI: 10.0000/1`
        && !source.contains(':')
        && source
            .trim_start_matches(|c: char| !c.is_alphanumeric())
            .starts_with(char::is_uppercase);
    let quoted = verses.starts_with(['“', '„', '«', '"', '‘', '»'])
        && verses.ends_with(['”', '“', '»', '"', '’', '«']);
    let whole = quoted || verses.ends_with(['.', '!', '?', '…']) && words::is_sentence(verses);
    let small = verses
        .split_whitespace()
        .filter(|w| w.starts_with(char::is_lowercase))
        .count();
    let talk = small >= 3 && small * 2 >= text::count(verses) && !words::is_place(verses);
    let right = above.iter().all(|i| match (&i.spot, &last.spot) {
        (Some(a), Some(b)) => b.x.start > a.x.start + 3.0 * b.size && b.y.start > a.y.start,
        _ => false,
    });
    let slanted = |i: &Item| {
        i.line().is_some_and(|l| {
            let body = text::trim(l.body.clone(), &[]);
            !body.is_empty() && body.iter().all(|i| matches!(i, Inline::Emph(_)))
        })
    };
    let other = above.iter().all(slanted) && !slanted(last);
    let bracket = source.starts_with('(') && source.ends_with(')');
    few && talk && (whole || quoted)
        || few && talk && set_off(last) && right
        || few && talk && (other || bracket && whole)
}

/// Mottos: lines of one paragraph or of one box, the last of which names whose
/// words the others are. A name there is no author, so the authors must stand
/// elsewhere.
fn mottos(items: &[Item], known: &[String], top: f64) -> Vec<std::ops::Range<usize>> {
    let names = |i: &Item| {
        i.line()
            .is_some_and(|l| name_share(&l.body) > 0.9 && text::count(&plain(&l.body)) > 1)
    };
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    let mut at = 0;
    while at < items.len() {
        let first = &items[at];
        let par = |i: &&Item| i.par == first.par && i.line().is_some();
        let boxed = |i: &&Item| !i.boxes.is_empty() && i.boxes == first.boxes;
        let ends = [
            at + items[at..].iter().take_while(boxed).count(),
            at + items[at..].iter().take_while(par).count(),
        ];
        let found = ends.into_iter().find(|&end| {
            let run = &items[at..end.max(at)];
            let Some(last) = run.last() else {
                return false;
            };
            let small = run
                .iter()
                .filter_map(Item::line)
                .all(|l| l.size < top - 0.5);
            let source = fold(&squeeze(&last.text()));
            let one = known.iter().any(|k| source.contains(k.as_str()));
            let others = || !known.is_empty() || items[..at].iter().chain(&items[end..]).any(names);
            small && is_motto(run) && (is_source(last) || !one && (!names(last) || others()))
        });
        match found {
            Some(end) => {
                out.push(at..end);
                at = end;
            }
            None => at += 1,
        }
    }
    out
}

/// Whether a paragraph is set apart as abstracts are.
fn set_off(item: &Item) -> bool {
    item.set_off
}

/// The line that is clearly larger than all others.
pub fn by_far(items: &[Item], looks: &[Look]) -> Option<usize> {
    let size = |i: usize| items[i].line().map_or(0.0, |l| l.size);
    let fits = |&i: &usize| looks[i].count <= 45 && looks[i].count >= 1 && looks[i].lead.is_none();
    let best = (0..items.len())
        .filter(fits)
        .max_by(|&a, &b| size(a).total_cmp(&size(b)))?;
    let second = (0..items.len())
        .filter(|&i| i != best)
        .map(size)
        .fold(0.0, f64::max);
    // `Tags` alone could be anything.
    let far = if looks[best].count < 2 { 1.4 } else { 1.15 };
    let sure = size(best) > second * far && !looks[best].section && !looks[best].known_names;
    sure.then_some(best)
}

/// The best reading of the page. `sure` holds the pieces of a title that is
/// known word for word.
pub fn read(
    items: &[Item],
    looks: &[Look],
    known: &Known,
    sure: Option<std::ops::Range<usize>>,
    above: bool,
) -> Vec<Tag> {
    if items.is_empty() {
        return Vec::new();
    }
    let certain = |at: usize| sure.as_ref().map(|r| r.contains(&at));
    let first = |tag: Tag| match rank(tag) {
        0 | 1 => 0.0,
        3 => -2.0,
        2 => -12.0,
        4 if tag == Codes => 0.0,
        4 if tag == Abstract && looks[0].lead.is_none() => -6.0,
        4 => -2.0,
        _ => -3.0,
    };
    let mut best: Vec<f64> = TAGS
        .iter()
        .map(|&t| first(t) + points(&items[0], &looks[0], t, known, certain(0)))
        .collect();
    let mut from: Vec<[usize; TAGS.len()]> = vec![[0; TAGS.len()]];
    for at in 1..items.len() {
        let mut next = Vec::with_capacity(TAGS.len());
        let mut back = [0; TAGS.len()];
        for (n, &tag) in TAGS.iter().enumerate() {
            let own = points(&items[at], &looks[at], tag, known, certain(at));
            let here = (&items[at], &looks[at], tag);
            let (prev, score) = TAGS
                .iter()
                .enumerate()
                .map(|(p, &t)| {
                    (
                        p,
                        best[p] + step((&items[at - 1], &looks[at - 1], t), here, above),
                    )
                })
                .fold((0, f64::NEG_INFINITY), |a, b| if b.1 > a.1 { b } else { a });
            next.push(score + own);
            back[n] = prev;
        }
        best = next;
        from.push(back);
    }
    let mut at = (0..TAGS.len()).fold(0, |a, b| if best[b] > best[a] { b } else { a });
    let mut out = Vec::with_capacity(items.len());
    for back in from.iter().rev() {
        out.push(TAGS[at]);
        at = back[at];
    }
    out.reverse();
    out
}

/// How well the lines explain themselves in these roles, one after another.
pub fn score(
    items: &[Item],
    looks: &[Look],
    known: &Known,
    sure: Option<&std::ops::Range<usize>>,
    above: bool,
    tags: &[Tag],
) -> f64 {
    let certain = |at: usize| sure.map(|r| r.contains(&at));
    let own =
        (0..tags.len()).map(|at| points(&items[at], &looks[at], tags[at], known, certain(at)));
    let steps = (1..tags.len()).map(|at| {
        let before = (&items[at - 1], &looks[at - 1], tags[at - 1]);
        step(before, (&items[at], &looks[at], tags[at]), above)
    });
    own.sum::<f64>() + steps.sum::<f64>()
}
