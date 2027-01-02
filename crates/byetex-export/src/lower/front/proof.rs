//! Who and where, only with proof. A line of a title page becomes an author
//! or an affiliation when something says that it is one: its words, the
//! template that asked for it, a mark, or where it stands. Whatever has no
//! such proof is still printed, as a subtitle or as a note.

use std::ops::Range;

use super::layout::{letters, Layout, Spot};
use super::page::Item;
use super::reader::Known;
use super::tags::{self, Look, Tag};
use super::text::{self, plain, tokens};
use super::{guard, kinds, people, words};
use crate::ir;
use typst::model::DocumentInfo;

/// What the paper itself calls a name or an address: the arguments of its
/// template, and what `set document` says.
#[derive(Debug, Default)]
pub struct Given {
    names: Vec<Vec<char>>,
    places: Vec<Vec<char>>,
}

impl Given {
    pub fn of(front: &ir::Front, info: &DocumentInfo) -> Self {
        let names = front.authors.iter().map(|a| a.name.as_str());
        let names = names.chain(info.author.iter().map(|a| a.as_str()));
        let places = front.affiliations.iter().map(people::describe);
        Self {
            names: names.map(letters).filter(|n| !n.is_empty()).collect(),
            places: places.map(|p| letters(&p)).collect(),
        }
    }

    fn names(&self, name: &str) -> bool {
        let name = letters(words::without_title(name));
        let holds = |all: &Vec<char>| all.windows(name.len().max(1)).any(|w| w == name);
        !name.is_empty() && self.names.iter().any(holds)
    }

    fn places(&self, line: &str) -> bool {
        let line = letters(line);
        !line.is_empty() && self.places.contains(&line)
    }
}

/// How well something is proven to be the names of people.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Proof {
    Against,
    /// One word, or words that may be anything.
    Nothing,
    /// Has the shape of a name.
    Shape,
    Sure,
}

/// `Masonry Before the Machine`: no name of a person or a house has one.
pub fn has_link(text: &str) -> bool {
    const LINKS: &[&str] = &[
        "before", "after", "without", "between", "against", "during", "beyond", "under", "when",
        "how", "why", "into", "through", "toward", "towards", "versus", "vs", "its", "their", "is",
        "are", "was", "vor", "nach", "ohne", "zwischen", "gegen", "während", "wie", "warum", "als",
        "ist", "avant", "après", "sans", "entre", "contre", "pendant", "comment", "antes",
        "después", "sin", "contra", "durante", "como", "senza", "prima", "dopo", "fra", "come",
    ];
    // `Pflichten der Verleiher von Rollern`; `Ann van der Berg` is somebody.
    let all: Vec<&str> = text.split_whitespace().collect();
    let large = all.iter().filter(|w| w.starts_with(char::is_uppercase));
    let owned = large.count() > 2
        && all.windows(2).any(|w| {
            matches!(w[1], "der" | "des" | "of" | "the")
                && w[0].starts_with(char::is_uppercase)
                && !w[0].ends_with(['.', ','])
        });
    let mut words = all.into_iter().skip(1);
    owned || words.any(|w| LINKS.contains(&w.to_lowercase().as_str()) && w != "Vor" && w != "Vs")
}

/// `for Phonetics Today`, `für die Festschrift Brandl`
fn is_for(text: &str) -> bool {
    let first = text.split_whitespace().next().unwrap_or_default();
    ["for", "für", "pour", "para", "per", "voor", "för"].contains(&first)
        // `for the SNAIL Investigators`
        && !words::is_group(text.trim_end_matches(people::is_symbol_char))
}

fn name_proof(item: &Item, look: &Look, known: &Known) -> Proof {
    let Some(line) = item.line() else {
        return Proof::Nothing;
    };
    let persons = people::persons(&line.body);
    let told = |name: &str| {
        let name = letters(name);
        let holds = |all: &String| {
            let all = letters(all);
            !name.is_empty() && all.windows(name.len()).any(|w| w == name)
        };
        known.authors.iter().chain(&known.told).any(holds)
    };
    // `Words by Ann Bee`
    let credit = look.text.split_once(" by ").is_some_and(|(what, who)| {
        !what.contains(' ')
            && people::persons(&[ir::Inline::Text(who.to_string())])
                .iter()
                .all(|p| words::is_name(&p.author.name))
    });
    let said = credit
        || look.marked
        || look.known_names
        || look.mail
        || look.orcid
        || look.byline
        || look.signed
        || look.listed_name
        || look.anonymous
        || matches!(look.head, Some((words::Head::Names, _)));
    let has = |p: &people::Person| {
        let name = p.author.name.as_str();
        !p.marks.is_empty()
            || p.author.note.is_some()
            || p.author.email.is_some()
            || words::without_title(name) != name
            || name.split(", ").skip(1).any(words::is_degree)
            || told(name)
            || words::is_given(name) && name.contains(' ')
    };
    // `Anmerkung zu OLG Köln, Urteil vom 3.4.2023`
    if words::is_remark(&look.text) {
        return Proof::Against;
    }
    let small = look.text.trim_start().starts_with(char::is_lowercase);
    let east = look.text.chars().any(words::is_east_asian);
    if said || east || persons.iter().any(has) {
        Proof::Sure
    } else if is_for(&look.text) || has_link(&look.text) {
        Proof::Against
    } else if small || persons.is_empty() {
        Proof::Nothing
    } else if persons
        .iter()
        .all(|p| p.author.name.contains(' ') && words::is_name(&p.author.name))
    {
        Proof::Shape
    } else {
        Proof::Nothing
    }
}

/// Two persons or more, each with a first and a last name.
fn are_several(item: &Item) -> bool {
    let Some(line) = item.line() else {
        return false;
    };
    let all = people::persons(&line.body);
    let full = |p: &people::Person| {
        let name = &p.author.name;
        name.contains(' ')
            && name.split_whitespace().count() <= 4
            && words::is_name(name)
            && !has_link(name)
    };
    let joint = |w: &str| people::AND.contains(&w);
    let text = text::plain(&line.body);
    let joined = text.split_whitespace().any(joint)
        || all.iter().any(|p| !p.marks.is_empty())
        || all.iter().any(|p| words::is_given(&p.author.name));
    all.len() > 1 && all.iter().all(full) && joined
}

/// `Norsk Rørlab AS`, `WaterReach International, Regional Office Quay`
fn is_house_line(text: &str) -> bool {
    let first = text.split(", ").next().unwrap_or(text);
    let last = first.split(' ').next_back().unwrap_or_default();
    first.contains(' ')
        && (words::is_firm(first)
            || [
                "AS",
                "ASA",
                "AB",
                "Oy",
                "A/S",
                "BV",
                "NV",
                "SpA",
                "SA",
                "KG",
                "International",
            ]
            .contains(&last))
}

/// `Curso 2021/2022`, `Revision B`, `Mit 4 Abbildungen`
fn is_about_paper(text: &str) -> bool {
    let text = text.trim();
    !text.contains(',')
        && words::beside_place(text) == Some(words::Beside::Paper)
        && !words::is_occasion(text)
}

/// What can only be names, or only an address, whatever the type says.
fn surely(items: &[Item], looks: &[Look], tags: &mut [Tag], known: &Known, at: usize) {
    let Some(line) = items[at].line().filter(|l| l.heading.is_none()) else {
        return;
    };
    let text = looks[at].text.trim();
    let persons = people::persons(&line.body);
    if tags[at] == Tag::Names {
        // `a) Pan Yard, Port Sarre`, where somebody above carries the `a`
        let Some(mark) = &looks[at].mark else { return };
        let carried = (0..at).any(|i| {
            let line = items[i].line().filter(|_| tags[i] == Tag::Names);
            let all = line.map(|l| people::persons(&l.body)).unwrap_or_default();
            let own =
                |p: &people::Person| people::marks_of(mark).iter().any(|m| p.marks.contains(m));
            looks[i].mark.is_none() && all.iter().any(own)
        });
        if carried && !people::is_symbol(mark) {
            tags[at] = Tag::Place;
        }
        return;
    }
    let free = matches!(
        tags[at],
        Tag::Label | Tag::Place | Tag::Subtitle | Tag::Note
    );
    if !free || looks[at].mark.is_some() || known.anonymous {
        return;
    }
    // `mgr Ann Bee`, `Lect. univ. dr. Cid Dee`: nobody else has such a title.
    let titled = |p: &people::Person| {
        let name = p.author.name.split(", ").next().unwrap_or_default();
        let bare = words::without_title(name);
        bare != name && bare.contains(' ') && words::is_name(bare) && !words::is_place(bare)
    };
    let led = at > 0 && {
        let above = looks[at - 1].text.trim();
        above.ends_with(':') || words::is_led(above)
    };
    let free = !text.contains([':', '@']) && !words::is_led(text);
    let titled = free && !led && !persons.is_empty() && persons.iter().all(titled);
    // `Bee & Dee`, whom the data names in full
    let family = |t: &str| {
        let last = |n: &String| tokens(n).pop().unwrap_or_default();
        known.authors.iter().any(|n| last(n) == t)
    };
    let list = tokens(text);
    let count = list.iter().filter(|t| family(t)).count();
    let joint = |t: &String| family(t) || people::AND.contains(&t.as_str());
    let told = count > 1 && count == known.authors.len() && list.iter().all(joint);
    if titled || told {
        tags[at] = Tag::Names;
    } else if at > 0
        && matches!(tags[at], Tag::Subtitle | Tag::Label)
        && !text.contains([':', '·', '|'])
        && (tags[at - 1] == Tag::Names || credit(&looks[at - 1].text).is_some())
        && is_house_line(text)
        && !words::is_kind_of_text(text)
    {
        // `Norsk Rørlab AS` right below its people
        tags[at] = Tag::Place;
    }
}

/// No line ends with one of these unless the next goes on with it.
pub fn is_small_word(word: &str) -> bool {
    const SMALL: &[&str] = &[
        "the", "of", "and", "in", "on", "for", "to", "with", "from", "by", "at", "or", "a", "an",
        "der", "die", "das", "des", "den", "dem", "und", "von", "im", "zur", "zum", "für", "mit",
        "le", "la", "les", "de", "du", "et", "en", "dans", "pour", "el", "los", "las", "del", "y",
        "para", "por", "e", "do", "da", "dos", "das", "em", "o", "os", "il", "di", "della", "nel",
        "het", "een", "van", "w", "z", "na", "i", "och", "og", "av", "af",
    ];
    SMALL.contains(&word)
}

/// Settles the lines that can be nothing else, and finds who made the paper
/// where no line of names was seen. Returns whether a line was changed.
pub fn first(items: &mut [Item], looks: &[Look], tags: &mut [Tag], known: &Known) -> bool {
    for at in 0..tags.len() {
        surely(items, looks, tags, known, at);
    }
    kinds::read(items, looks, tags);
    for_whom(items, looks, tags);
    below_a_row(items, looks, tags);
    who_leads(items, looks, tags, known)
}

/// `Ann Bee, Cid Dee` over `Kestrel Water, North College`: two people and one
/// house, not two people with a house each.
fn below_a_row(items: &[Item], looks: &[Look], tags: &mut [Tag]) {
    let parts = |i: usize| -> Vec<&str> {
        let text = looks[i].text.as_str();
        let parts = text.split(", ").flat_map(|p| p.split(" and "));
        parts.map(str::trim).filter(|p| !p.is_empty()).collect()
    };
    let house = |t: &str| words::is_place(t) || words::is_firm(t);
    let full = |t: &&str| words::is_name(t) && t.contains(' ') && !house(t);
    for at in 1..tags.len() {
        let rows = tags[at] == Tag::Names && tags[at - 1] == Tag::Names;
        let bare = |i: usize| !looks[i].marked && !looks[i].mail && looks[i].head.is_none();
        if !rows || !bare(at) || !bare(at - 1) || items[at].cell != items[at - 1].cell {
            continue;
        }
        let (above, below) = (parts(at - 1), parts(at));
        let [first, rest @ ..] = below.as_slice() else {
            continue;
        };
        let named = words::is_given(first) || words::without_title(first) != *first;
        if above.len() > 1
            && above.iter().all(full)
            && !named
            && !rest.is_empty()
            && !rest.iter().any(|p| words::is_given(p))
            && rest.iter().any(|p| house(p))
        {
            tags[at] = Tag::Place;
        }
    }
}

/// `Prepared for:` over a client and his street in one cell: nobody of those
/// who wrote it.
fn for_whom(items: &[Item], looks: &[Look], tags: &mut [Tag]) {
    const FOR: &[&str] = &[
        "prepared for",
        "submitted to",
        "presented to",
        "client",
        "customer",
        "recipient",
        "commissioned by",
        "auftraggeber",
        "auftraggeberin",
        "kunde",
        "opdrachtgever",
        "oppdragsgiver",
        "uppdragsgivare",
        "commanditaire",
        "destinataire",
        "cliente",
        "comitente",
        "committente",
        "zleceniodawca",
        "objednatel",
        "zadavatel",
        "заказчик",
        "erstellt für",
        "préparé pour",
        "preparado para",
    ];
    for at in 0..tags.len() {
        let word = looks[at].text.trim().trim_end_matches(':').to_lowercase();
        if items[at].cell.is_none() || !FOR.contains(&word.as_str()) {
            continue;
        }
        for i in at..tags.len() {
            if items[i].cell != items[at].cell {
                break;
            }
            tags[i] = Tag::Label;
        }
    }
}

/// Lines of the page that were taken for names or addresses for want of
/// anything better, although the page has better ones.
pub fn lines(items: &[Item], looks: &[Look], tags: &mut [Tag], known: &Known) {
    let Some(title) = tags.iter().rposition(|t| *t == Tag::Title) else {
        return;
    };
    let style = |i: usize| {
        items[i]
            .line()
            .map(|l| (l.size, l.bold, tags::line_italic(&items[i])))
    };
    let unlike = |a: usize, b: usize| match (style(a), style(b)) {
        (Some(a), Some(b)) => (a.0 - b.0).abs() > 0.4 || a.1 != b.1 || a.2 != b.2,
        _ => false,
    };
    let free = |i: usize| items[i].cell.is_none() && looks[i].lead.is_none();
    let next = |at: usize| (at + 1..items.len()).find(|&i| items[i].line().is_some());
    // `Norsk Rørlab AS` in the head of a report, or below its people
    for at in 0..tags.len() {
        if tags[at] != Tag::Names {
            continue;
        }
        let count = |i: usize| {
            items[i]
                .line()
                .map_or(0, |l| people::persons(&l.body).len())
        };
        let rest = looks[at].text.split_once(", ").map_or("", |(_, r)| r);
        let alone = count(at) == 1 || words::is_place(rest) || words::is_firm(rest);
        let person = |i: usize| i != at && tags[i] == Tag::Names && !is_house_line(&looks[i].text);
        let others = (0..tags.len()).any(person);
        if alone && others && !looks[at].marked && is_house_line(&looks[at].text) {
            tags[at] = Tag::Place;
        }
    }
    // `Norsk Rørlab AS`, `Skarvdal` in the head of a sheet without any place
    let head = (0..title).find(|&at| {
        tags[at] == Tag::Label && items[at].cell.is_some() && is_house_line(&looks[at].text)
    });
    if let Some(at) = head.filter(|_| !tags.contains(&Tag::Place)) {
        tags[at] = Tag::Place;
        let below = at + 1 < title && items[at + 1].cell == items[at].cell;
        if below && tags[at + 1] == Tag::Label && people::is_town(looks[at + 1].text.trim()) {
            tags[at + 1] = Tag::Place;
        }
    }
    let names: Vec<(usize, Proof)> = (0..tags.len())
        .filter(|&i| tags[i] == Tag::Names)
        .map(|i| (i, name_proof(&items[i], &looks[i], known)))
        .collect();
    // `Ann Bee and Cid Dee` in larger type over their house
    if let Some(at) = next(title).filter(|&i| tags[i] == Tag::Subtitle && free(i)) {
        let sure = names.iter().any(|(_, p)| *p >= Proof::Shape);
        let below = next(at);
        let house = below.is_none_or(|n| {
            let firm = is_house_line(&looks[n].text);
            matches!(
                tags[n],
                Tag::Place | Tag::Contact | Tag::Date | Tag::Abstract
            ) || firm
        });
        if house
            && are_several(&items[at])
            && (!sure
                || below.is_some_and(|n| tags[n] == Tag::Names && is_house_line(&looks[n].text)))
        {
            tags[at] = Tag::Names;
            if let Some(n) = below.filter(|&n| tags[n] == Tag::Names) {
                tags[n] = Tag::Place;
            }
        }
    }
    // `dr hab. Ann Bee, prof. UZ` in larger type over the house
    if let Some(at) = next(title).filter(|&i| tags[i] == Tag::Subtitle && free(i)) {
        let line = items[at].line().map(|l| people::persons(&l.body));
        let titled = line.as_deref().is_some_and(|all| {
            let [one] = all else { return false };
            let name = one.author.name.split(", ").next().unwrap_or_default();
            let bare = words::without_title(name);
            bare != name && bare.contains(' ') && words::is_name(bare)
        });
        let below =
            next(at).is_some_and(|n| matches!(tags[n], Tag::Place | Tag::Contact | Tag::Note));
        if titled && below && !names.iter().any(|(_, p)| *p >= Proof::Shape) {
            tags[at] = Tag::Names;
        }
    }
    let names: Vec<(usize, Proof)> = (0..tags.len())
        .filter(|&i| tags[i] == Tag::Names)
        .map(|i| (i, name_proof(&items[i], &looks[i], known)))
        .collect();
    let labelled = |i: usize| looks[i].head.is_some_and(|(h, _)| h == words::Head::Names);
    let named = (0..tags.len()).any(|i| i > title && tags[i] == Tag::Names && labelled(i));
    let mut wrong: Vec<usize> = Vec::new();
    for &(at, _) in &names {
        let others = names
            .iter()
            .any(|(i, _)| *i != at && tags[*i] == Tag::Names);
        if free(at) && !looks[at].marked && !looks[at].mail && are_things(&looks[at].text, others) {
            wrong.push(at);
        } else if named && at < title && !labelled(at) && looks[at].lead.is_none() {
            // The house in the head of a sheet that says `Author: Ann Bee`
            let above =
                at > 0 && tags[at - 1] == Tag::Place && items[at - 1].cell == items[at].cell;
            tags[at] = match !above && tags.contains(&Tag::Place) {
                true => Tag::Label,
                false => Tag::Place,
            };
        }
    }
    for &(at, proof) in &names {
        let beside = at < title && title - at < 3 || next(title) == Some(at);
        if proof == Proof::Sure || !beside || !free(at) {
            continue;
        }
        let housed =
            |i: usize| next(i).is_some_and(|n| matches!(tags[n], Tag::Place | Tag::Contact));
        let better = names.iter().any(|&(i, p)| {
            i > title
                && i != at
                && (p > proof
                    || p == proof && (at < title || unlike(i, at)) && housed(i) && !housed(at))
        });
        // The page lists its people twice, in full and with their houses.
        let again = items[at].line().is_some_and(|l| {
            let all = people::persons(&l.body);
            let below = |p: &people::Person| {
                let last = p.author.name.split(' ').next_back().unwrap_or_default();
                let mut others = names.iter().filter(|(i, _)| *i != at);
                others.any(|(i, _)| tokens(&looks[*i].text).contains(&last.to_lowercase()))
            };
            // `Ann Bee and Cid Dee`, of whom only she is told more below
            let whole = |p: &people::Person| {
                let name = tokens(&p.author.name);
                let mut others = names.iter().filter(|(i, _)| *i != at);
                name.len() > 1
                    && others.any(|(i, _)| {
                        tokens(&looks[*i].text)
                            .windows(name.len())
                            .any(|w| w == name)
                    })
            };
            !all.is_empty() && (all.iter().all(below) || all.len() > 1 && all.iter().any(whole))
        });
        // `Henrike Vollbrecht` over `Samuel Bee`, both set alike
        let twin = proof == Proof::Shape
            && looks[at].count <= 3
            && names.iter().any(|&(i, p)| {
                let text = looks[i].text.trim();
                // `Port Sarre` may stand between the two.
                let near =
                    i == at + 1 || i == at + 2 && looks[at + 1].count <= 3 && !unlike(at + 1, at);
                near && p == Proof::Sure
                    && !unlike(i, at)
                    && !looks[i].byline
                    && looks[i].head.is_none()
                    && !text.contains([',', ':'])
                    && words::without_title(text) == text
            });
        // `Ann Bee` over `North College, Quay Street 3`, as good as the others
        let own = proof == Proof::Shape
            && at > title
            && looks[at].count <= 4
            && next(at).is_some_and(|n| tags[n] == Tag::Place && looks[n].place);
        if better && !again && !twin && !own || proof == Proof::Against {
            wrong.push(at);
        }
    }
    for (at, look) in looks.iter().enumerate() {
        let row = matches!(tags[at], Tag::Place | Tag::Names) && look.mark.is_none();
        // `Curso 2021/2022`, `Revision B`
        // `Compiled by Ann Bee`
        let made = tags[at] == Tag::Names && (look.byline || credit(&look.text).is_some());
        // `Field Notes` below the names, in the place of an address
        let kind = tags[at] == Tag::Place
            && items[at].cell.is_none()
            && (at == 0 || tags[at - 1] != Tag::Place)
            && tags.get(at + 1) != Some(&Tag::Place)
            && words::is_kind_line(&look.text);
        // `Obor: Historie`, `Lorne, podzim 2016`
        let label = tags[at] == Tag::Place
            && look.head.is_none()
            && items[at].cell.is_none()
            && look.text.split_once(": ").is_some_and(|(word, said)| {
                !word.contains([' ', ',', '.'])
                    && !words::is_place(word)
                    && !words::is_place(said)
                    && !words::is_firm(said)
            });
        let label = label || tags[at] == Tag::Place && words::is_imprint(&look.text);
        if row && !made && at != title && (kind || label || is_about_paper(&look.text)) {
            // Whoever led the work is printed, as far as there is room.
            let led = tags[at] == Tag::Place && words::is_led(&look.text);
            tags[at] = if led { Tag::Note } else { Tag::Label };
        }
    }
    // `Ann Bee`, `HIST 304`, `Dr. Dee`, `9 December`: she wrote it for him.
    let course = |t: &str| {
        let mut words = t.split(' ');
        let code = words.next().unwrap_or_default();
        (2..=5).contains(&code.len())
            && code.bytes().all(|b| b.is_ascii_uppercase())
            && words
                .next()
                .is_some_and(|w| w.starts_with(|c: char| c.is_ascii_digit()))
    };
    if let Some(at) = (0..tags.len()).find(|&i| course(&looks[i].text)) {
        let near = |i: usize| items[i].par == items[at].par && items[i].cell == items[at].cell;
        let mut people = names.iter().map(|(i, _)| *i).filter(|&i| near(i));
        let first = people.next();
        for i in people {
            let name = looks[i].text.trim();
            let titled = words::without_title(name) != name || name.starts_with("Professor ");
            if titled && first.is_some() {
                tags[i] = Tag::Label;
            }
        }
    }
    let mut below = names.iter().map(|(i, _)| *i).filter(|i| *i > title);
    let first = below.next();
    let last = below.next_back().or(first);
    for at in 0..tags.len() {
        let look = &looks[at];
        // Between the title and names that have their own places below.
        let above = tags[at] == Tag::Place
            && next(title) == Some(at)
            && free(at)
            && !look.country
            && look.head.is_none()
            // `North College`, `Ann Bee`, `Old Museum`, `Cid Dee`: over theirs
            && first.zip(last).is_some_and(|(f, l)| {
                let own = (l..tags.len()).any(|i| tags[i] == Tag::Place);
                f > at && own && f - at < 3
            });
        if above && !tags.contains(&Tag::Subtitle) {
            wrong.push(at);
            continue;
        }
        if tags[at] != Tag::Place || !free(at) || look.mark.is_some() || look.with || look.mail {
            continue;
        }
        let known = look.place || look.country || look.street || look.head.is_some();
        let against = is_for(&look.text) || !known && has_link(&look.text);
        if against || words::is_occasion(&look.text) {
            wrong.push(at);
        }
    }
    wrong.sort_unstable();
    wrong.dedup();
    for at in wrong {
        let title_like = !is_for(&looks[at].text) && !words::is_occasion(&looks[at].text);
        let under = at > title && at < title + 4;
        // `Report of the Harbour Committee`
        let report = tokens(&looks[at].text).first().is_some_and(|w| {
            [
                "report",
                "bericht",
                "rapport",
                "informe",
                "minutes",
                "protokoll",
            ]
            .contains(&w.as_str())
        });
        tags[at] = if report {
            Tag::Label
        } else if title_like && under && !tags.contains(&Tag::Subtitle) {
            Tag::Subtitle
        } else {
            Tag::Note
        };
    }
}

/// `Provenance, Damage, Repair` and `Local Knowledge, Law, and Liability on
/// the Lorne`: a row, but not of people.
fn are_things(text: &str, others: bool) -> bool {
    const AND: &[&str] = &[
        "and ", "& ", "und ", "et ", "y ", "e ", "og ", "och ", "en ", "i ", "ja ", "a ", "и ",
    ];
    let mut parts: Vec<&str> = text.split(", ").map(str::trim).collect();
    if let Some(last) = parts.pop() {
        let bare = AND
            .iter()
            .find_map(|w| last.strip_prefix(w))
            .unwrap_or(last);
        match bare.split_once(" and ").or(bare.split_once(" & ")) {
            Some((a, b)) => parts.extend([a, b]),
            None => parts.push(bare),
        }
    }
    let word = |p: &&str| p.chars().all(char::is_alphabetic) && p.chars().count() > 2;
    let words = parts.iter().filter(|p| word(p)).count();
    let plain = parts.iter().all(|p| {
        p.starts_with(char::is_uppercase)
            && !p.contains(['.', '@', '(', ';', ':'])
            && !words::is_place(p)
            && !words::is_firm(p)
            && !words::is_degree(p)
            && !words::is_country(p)
            && !words::is_group(p)
    });
    let last = parts.last().copied().unwrap_or_default();
    let link = |w: &str| {
        matches!(
            w,
            "on" | "of"
                | "for"
                | "the"
                | "in"
                | "at"
                | "from"
                | "to"
                | "with"
                | "im"
                | "auf"
                | "für"
                | "dans"
                | "sur"
                | "pour"
                | "en"
                | "sobre"
                | "nel"
                | "per"
                | "på"
                | "op"
        )
    };
    let tail = last.split(' ').skip(1).any(link);
    parts.len() > 2 && plain && (words == parts.len() && others || words > 0 && tail)
}

/// `Interviewed and edited by Ann Bee`, `Rapport udarbejdet af Ann Bee og Cid
/// Dee`: where the names begin.
pub fn credit(text: &str) -> Option<usize> {
    const BY: &[&str] = &[
        " by ", " af ", " av ", " von ", " par ", " por ", " door ", " przez ", " da ",
    ];
    const NOT: &[&str] = &[
        "supervised",
        "commissioned",
        "funded",
        "supported",
        "approved",
        "checked",
        "reviewed",
        "translated",
        "illustrated",
        "foreword",
        "afterword",
        "preface",
        "introduction",
        "appendix",
        "communicated",
        "sponsored",
        "published",
        "presented",
        "examined",
        "betreut",
        "herausgegeben",
        "gefördert",
        "dirigé",
        "dirigido",
        "dirigida",
        "drawings",
        "drawn",
        "photographs",
        "photographed",
        "photos",
        "illustrations",
        "pictures",
        "maps",
        "figures",
        "music",
        "zeichnungen",
        "bilder",
        "abbildungen",
        "fotos",
        "photographies",
        "dessins",
        "dibujos",
        "fotografías",
    ];
    let (at, by) = BY.iter().filter_map(|w| Some((text.find(w)?, w))).min()?;
    let (before, after) = (&text[..at], text[at + by.len()..].trim());
    let list = tokens(before);
    let last = before.split(' ').next_back().unwrap_or_default();
    // `udarbejdet af`, but not `Pflichten der Verleiher von Rollern`
    let done = list.len() == 1 || last.starts_with(char::is_lowercase);
    let people = people::persons(&[ir::Inline::Text(after.to_string())]);
    // `… by Ann Bee and Cid Dee, Bee Conservation Ltd, June 2016`
    let whole = |p: &people::Person| {
        let name = p.author.name.as_str();
        words::is_place(name) || words::is_firm(name) || words::date(name).is_some()
    };
    let count = people.iter().take_while(|p| !whole(p)).count();
    let behind = people[count..].iter().all(whole);
    let people = if behind {
        &people[..count]
    } else {
        &people[..]
    };
    let reports = [
        "report",
        "prepared",
        "rapport",
        "bericht",
        "informe",
        "relatório",
        "relazione",
        "raport",
        "gutachten",
        "advies",
        "erstellt",
    ];
    let long = list.first().is_some_and(|w| reports.contains(&w.as_str()));
    // `Report prepared for the Dean and Chapter by …`
    const MADE: &[&str] = &[
        "prepared",
        "written",
        "compiled",
        "opgesteld",
        "geschreven",
        "erstellt",
        "verfasst",
        "rédigé",
        "établi",
        "préparé",
        "elaborado",
        "redactado",
        "preparado",
        "redatto",
        "udarbejdet",
        "utarbeidet",
        "sporządzony",
    ];
    let done = done || long && list.iter().any(|w| MADE.contains(&w.as_str()));
    let named = |p: &people::Person| {
        let name = p.author.name.split(", ").next().unwrap_or_default();
        name.contains(' ') && words::is_name(name) && !words::is_place(name) && !has_link(name)
    };
    let fits = list.len() <= if long { 14 } else { 5 }
        && done
        && !list.iter().any(|w| NOT.contains(&w.as_str()))
        && !people.is_empty()
        && people.iter().all(named);
    fits.then_some(at + by.len())
}

/// `Coordinator: Ann Bee, North College` where the page names nobody else.
fn who_leads(items: &mut [Item], looks: &[Look], tags: &mut [Tag], known: &Known) -> bool {
    const WHO: &[&str] = &[
        "coordinator",
        "project coordinator",
        "project leader",
        "project lead",
        "principal investigator",
        "lead author",
        "contact",
        "contact person",
        "projektleitung",
        "projektleiter",
        "projektleiterin",
        "koordination",
        "coordinateur",
        "coordinatrice",
        "coordinador",
        "coordinadora",
        "coordenador",
        "coordenadora",
        "coordinatore",
        "responsable",
        "prosjektleder",
        "projektledare",
        "projectleider",
        "koordynator",
    ];
    if known.anonymous || !known.authors.is_empty() {
        return false;
    }
    // `Kenniscentrum Water, Oostwijk` below `Rapport …, opgesteld door Ann Bee`
    let weak = |i: usize| {
        if looks[i].byline || looks[i].text.trim_start().to_lowercase().starts_with("by ") {
            return false;
        }
        let name = looks[i].text.split(", ").next().unwrap_or_default();
        !words::is_given(name) && name_proof(&items[i], &looks[i], known) < Proof::Shape
            || !words::is_given(name) && kinds::is_somewhere(name)
    };
    let named: Vec<usize> = (0..tags.len()).filter(|&i| tags[i] == Tag::Names).collect();
    if !named.iter().all(|&i| weak(i)) {
        return false;
    }
    for at in 0..tags.len() {
        if !named.is_empty() && credit(&looks[at].text).is_none() {
            continue;
        }
        let text = looks[at].text.as_str();
        let label = text.split_once(':').is_some_and(|(word, rest)| {
            let name = rest.split(',').next().unwrap_or_default().trim();
            WHO.contains(&word.trim().to_lowercase().as_str())
                && words::is_name(name)
                && name.contains(' ')
        });
        let from = match label {
            true => text.find(':').map(|i| i + 1),
            false => credit(text),
        };
        let free = matches!(
            tags[at],
            Tag::Place | Tag::Note | Tag::Label | Tag::Contact | Tag::Subtitle
        );
        let Some(from) = from.filter(|_| free) else {
            continue;
        };
        if let super::page::What::Line(line) = &mut items[at].what {
            let all = text::plain(&line.body);
            let len = all.find(text[from..].trim()).unwrap_or(from);
            super::page::cut_start(&mut line.body, len);
            text::trim_start(&mut line.body, &[':', ' ']);
            line.body.insert(0, ir::Inline::Text("By: ".into()));
        }
        tags[at] = Tag::Names;
        for i in named {
            tags[i] = Tag::Place;
        }
        return true;
    }
    false
}

/// Takes the roles away from what cannot have them.
pub fn check(front: &mut ir::Front, given: &Given, layout: &Layout) {
    if front.anonymous || front.authors.is_empty() {
        return;
    }
    places(front, given, layout);
    persons(front, given, layout);
}

/// Words that no address has, wherever it stands.
fn is_no_place(line: &str, front: &ir::Front, layout: &Layout) -> bool {
    let line = line.trim();
    let count = |c: char| line.matches(c).count();
    let first = line.split_whitespace().next().unwrap_or_default();
    let small = first.chars().all(|c| c.is_lowercase() || c == '.');
    let sure = words::is_place(line) || words::is_firm(line);
    // `PL-2017-08).`, `0000-0000-3333-4444`, `v. 3`
    let bare = words::orcid(line).map_or(line.to_string(), |id| line.replace(&id, ""));
    let word = |w: &&str| w.chars().filter(|c| c.is_alphabetic()).count() > 2;
    let worded = bare
        .split(|c: char| c.is_whitespace() || matches!(c, '-' | '/' | '.' | ','))
        .any(|w| word(&w))
        || line.chars().any(words::is_east_asian);
    let part_of_name = front.authors.iter().any(|a| {
        let name = tokens(&a.name);
        let own = tokens(line);
        let within = own.len() < name.len().max(2) && own.iter().all(|w| name.contains(w));
        // `Marek Zawadzki`, who works at `Zawadzki`
        let count = |t: &str| layout.all(&letters(t)).count();
        !own.is_empty() && within && count(line) <= count(&a.name)
    });
    let title = |t: &ir::Inlines| {
        let (t, own) = (letters(&plain(t)), letters(line));
        // `Birkenau` may well be where somebody lives.
        let some = line.contains(' ') || t.len() == own.len();
        some && own.len() > 7 && t.windows(own.len()).any(|w| w == own)
    };
    count(')') > count('(')
        || kinds::is_legend(line)
        || line.ends_with(['?', '!'])
        || !worded && !sure
        || small && !sure && line.contains(' ')
        || words::is_sentence(line) && !sure
        || words::is_part_of_thesis(line)
        || words::is_occasion(line)
        || part_of_name && !sure
        || title(&front.title) && !sure
        || title(&front.subtitle)
}

/// Whether the words of a line alone say that it is an address.
fn says_place(a: &ir::Affiliation, line: &str) -> bool {
    a.country.is_some()
        || a.region.is_some()
        || a.postcode.is_some()
        || words::is_place(line)
        || words::is_unit(line)
        || words::is_house(line)
        || words::is_firm(line)
        || words::is_independent(line)
        || words::is_street(line)
        || words::is_address(line)
}

/// Letters that spell a line, wherever the page has them.
fn spots(layout: &Layout, line: &str) -> Vec<(Range<usize>, Spot)> {
    let part = letters(line);
    if part.len() < 2 {
        return Vec::new();
    }
    let all: Vec<_> = layout.all(&part).take(6).collect();
    all.into_iter()
        .filter_map(|r| Some((r.clone(), layout.look(r)?)))
        .collect()
}

fn places(front: &mut ir::Front, given: &Given, layout: &Layout) {
    let mut gone = vec![false; front.affiliations.len()];
    for at in 0..front.affiliations.len() {
        let who: Vec<usize> = (0..front.authors.len())
            .filter(|&i| front.authors[i].affiliations.contains(&at))
            .collect();
        if who.is_empty() {
            continue;
        }
        // `Ann Bee is a curator at the Old Museum.`
        if let [one] = who.as_slice() {
            let line = people::describe(&front.affiliations[at]);
            let name = front.authors[*one]
                .name
                .split(", ")
                .next()
                .unwrap_or_default();
            let rest = line.strip_prefix(words::without_title(name));
            let rest = rest.or_else(|| line.strip_prefix(name)).map(str::trim);
            if let Some(place) = rest.and_then(words::works_at) {
                front.affiliations[at] = words::affiliation(&place);
                guard::add_note(&mut front.authors[*one], &line);
            }
        }
        strip_codes(front, at, &who);
        strip_parts(front, at, &who);
        let line = people::describe(&front.affiliations[at]);
        if line.trim().is_empty() {
            gone[at] = true;
            continue;
        }
        let says = says_place(&front.affiliations[at], &line);
        let proven = || {
            says || given.places(&line)
                || who.iter().any(|&i| {
                    guard::is_marked_for(layout, &front.authors[i].name, &line)
                        || stands_by(front, layout, i, &line)
                })
        };
        let bare = words::orcid(&line).is_none() && line.contains(char::is_alphabetic);
        let told = bare && given.places(&line) && !line.contains(|c: char| c.is_ascii_digit());
        if told || !is_no_place(&line, front, layout) && proven() {
            continue;
        }
        gone[at] = true;
        match (who.as_slice(), words::is_post(&line)) {
            ([one], true) => guard::add_note(&mut front.authors[*one], &line),
            _ => front.thanks.push(vec![ir::Inline::Text(line)]),
        }
    }
    remove(front, &gone);
}

/// `s1948372, Oakmoor College`: the number of a person is no address.
fn strip_codes(front: &mut ir::Front, at: usize, who: &[usize]) {
    let line = people::describe(&front.affiliations[at]);
    let parts: Vec<&str> = line.split(", ").collect();
    let own = |p: &str| words::orcid(p).is_some() || words::is_person_code(p);
    // `D10115` at the end is that of a town.
    let last = parts.last().filter(|p| parts.len() > 1 && p.len() > 6);
    let codes: Vec<String> = [parts.first(), last]
        .into_iter()
        .flatten()
        .filter(|p| own(p))
        .map(|p| p.to_string())
        .collect();
    if codes.is_empty() {
        return;
    }
    let left: Vec<&str> = parts
        .into_iter()
        .filter(|p| !codes.iter().any(|c| c == p))
        .collect();
    front.affiliations[at] = words::affiliation(&left.join(", "));
    for code in codes {
        let author = &mut front.authors[who[0]];
        match words::orcid(&code) {
            Some(id) if author.orcid.is_none() || author.orcid.as_ref() == Some(&id) => {
                author.orcid = Some(id);
            }
            _ => {
                let told = format!("{}: {code}", author.name);
                front.asides.push(told);
            }
        }
    }
}

/// `Avocate au barreau de Lyon`, `Class of 2025` in an address: what somebody
/// is goes to his note, what the paper is to the comments.
fn strip_parts(front: &mut ir::Front, at: usize, who: &[usize]) {
    let line = people::describe(&front.affiliations[at]);
    let mut parts: Vec<&str> = Vec::new();
    let mut ends = Vec::new();
    let mut from = 0;
    for (i, sign) in line.match_indices([',', ';']) {
        // Not within brackets
        let open = line[..i].matches('(').count() > line[..i].matches(')').count();
        if !open && line[i + 1..].starts_with(' ') {
            parts.push(line[from..i].trim());
            ends.push(sign);
            from = i + 1;
        }
    }
    parts.push(line[from..].trim());
    ends.push("");
    let mut kept = String::new();
    let mut last = "";
    let mut posts: Vec<String> = Vec::new();
    let mut told: Vec<String> = Vec::new();
    // `B.A., North College`: where he studied.
    let mut school = false;
    // `Etxeberria Structural Consultants`: no post has the name of a person.
    let family: Vec<String> = front
        .authors
        .iter()
        .filter_map(|a| tokens(a.name.split([',', '(']).next()?).pop())
        .filter(|n| n.chars().count() > 2)
        .collect();
    let firm = |p: &str| {
        let list = tokens(p);
        list.len() > 1 && list.iter().any(|w| family.contains(w)) && !words::is_led(p)
    };
    for (n, part) in parts.iter().enumerate() {
        // `Petrolândia, PE, Brasil` is no engineer's.
        let state = part.chars().count() == 2 && part.chars().all(char::is_uppercase);
        // `M.C.L. (Granville), Institute of Law`
        let abroad = part
            .split_once(" (")
            .is_some_and(|(degree, _)| words::is_degree(degree));
        let degree = words::is_degree(part) && n > 0 && !state;
        let what = match words::beside_place(part) {
            _ if school || abroad => Some(words::Beside::Person),
            _ if state || firm(part) => None,
            what => what,
        };
        school = degree;
        match what {
            Some(words::Beside::Person) => posts.push(part.to_string()),
            Some(words::Beside::Paper) => told.push(part.to_string()),
            None => {
                if !kept.is_empty() {
                    kept.push_str(last);
                    kept.push(' ');
                }
                kept.push_str(part);
                last = ends[n];
            }
        }
    }
    if posts.is_empty() && told.is_empty() {
        return;
    }
    // `Professor at North College`, `Dean of the Faculty of Law`
    if let ("", [one], []) = (kept.as_str(), posts.as_slice(), told.as_slice()) {
        let of = || [" of the ", " of "].iter().find_map(|w| one.split_once(w));
        let of = || of().filter(|(_, p)| words::is_place(p) && !words::is_role(p));
        if let Some((_, place)) = words::post_at(one)
            .or_else(of)
            .filter(|_| !words::is_graduate(one))
        {
            kept = place.to_string();
        }
    }
    front.affiliations[at] = words::affiliation(&kept);
    // `J.D. Candidate, North College, Class of 2025; B.A., South College`: a
    // life in one line stays together.
    let whole = ends.contains(&";") && !kept.is_empty();
    let said = if whole {
        line.clone()
    } else {
        posts.join(", ")
    };
    if whole {
        told.clear();
    }
    match who {
        _ if posts.is_empty() => {}
        [one] => guard::add_note(&mut front.authors[*one], &said),
        _ => front.thanks.push(vec![ir::Inline::Text(said)]),
    }
    for line in told {
        front.thanks.push(vec![ir::Inline::Text(line)]);
    }
}

pub fn remove(front: &mut ir::Front, gone: &[bool]) {
    if !gone.contains(&true) {
        return;
    }
    let mut new = Vec::with_capacity(gone.len());
    let mut kept = 0;
    for g in gone {
        new.push((!g).then_some(kept));
        kept += usize::from(!g);
    }
    let mut at = 0;
    front.affiliations.retain(|_| {
        at += 1;
        !gone[at - 1]
    });
    for author in &mut front.authors {
        author.affiliations = author
            .affiliations
            .iter()
            .filter_map(|i| new.get(*i).copied().flatten())
            .collect();
    }
}

/// Whether a line stands where the address of an author does: under his name
/// with nothing foreign between them, or beside it.
fn stands_by(front: &ir::Front, layout: &Layout, author: usize, line: &str) -> bool {
    let names = spots(layout, &front.authors[author].name);
    let own = spots(layout, line.split(", ").next().unwrap_or(line));
    let known: String = super::front_texts(front)
        .iter()
        .flatten()
        .map(|w| letters(w).into_iter().collect::<String>())
        .collect();
    names.iter().any(|(who, name)| {
        own.iter().any(|(at, place)| {
            if name.page != place.page {
                return false;
            }
            let level = (name.y.start - place.y.start).abs() < 3.0;
            if level {
                return at.start >= who.end;
            }
            let near = place.y.start - name.y.end < 9.0 * name.size;
            // An address in a wide cell stands between the names above it.
            let gap = (place.x.start - name.x.end).max(name.x.start - place.x.end);
            let under =
                place.below(name) || place.y.start > name.y.start + 1.0 && gap < 4.0 * name.size;
            under && near && {
                let between = layout.prints.iter().filter(|p| {
                    p.page == name.page
                        && p.y > name.y.end + 2.0
                        && p.y < place.y.start - 2.0
                        && p.x.start < place.x.end.max(name.x.end)
                        && p.x.end > place.x.start.min(name.x.start)
                });
                between
                    .map(|p| letters(&p.text).into_iter().collect::<String>())
                    .all(|t| t.len() < 3 || known.contains(&t))
            }
        })
    })
}

/// Somebody whom neither the page nor the data name is none of the authors.
fn persons(front: &mut ir::Front, given: &Given, layout: &Layout) {
    let shown = |author: &ir::Author| {
        let sign = author.note.is_some()
            || author.orcid.is_some()
            || author.email.is_some()
            || author.corresponding
            || !author.affiliations.is_empty();
        let name = author.name.as_str();
        sign || words::is_group(name) || given.names(name) || !spots(layout, name).is_empty()
    };
    let known: Vec<bool> = front.authors.iter().map(shown).collect();
    if known.contains(&true) {
        let mut known = known.into_iter();
        front.authors.retain(|_| known.next().unwrap_or(true));
    }
}
