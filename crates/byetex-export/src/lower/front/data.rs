//! From template arguments to the title page.

use typst::diag::SourceResult;
use typst::foundations::{Datetime, StyleChain, Value};
use typst::introspection::SplitLocator;

use super::call::Call;
use super::people::{self, People, Person};
use super::text::{self, plain, squeeze};
use super::words::{self, Role};
use super::{lower_blocks, lower_inlines};
use crate::ir::{self, Affiliation, Inline, Inlines};
use crate::lower::Ctx;

/// An argument with its content lowered.
#[derive(Debug, Clone)]
pub enum Data {
    None,
    Bool(bool),
    Num(i64),
    Text(Inlines),
    Date(String),
    List(Vec<Data>),
    Map(Vec<(String, Data)>),
}

impl Data {
    pub fn read(
        ctx: &mut Ctx,
        value: &Value,
        locator: &mut SplitLocator,
        styles: StyleChain,
    ) -> SourceResult<Self> {
        Ok(match value {
            Value::Bool(b) => Self::Bool(*b),
            Value::Int(n) => Self::Num(*n),
            Value::Float(n) => Self::text(&n.to_string()),
            Value::Str(s) => Self::text(s.as_str()),
            Value::Symbol(s) => Self::text(s.get()),
            Value::Label(l) => Self::text(l.resolve().as_str()),
            Value::Datetime(date) => Self::Date(long_date(date)),
            Value::Content(content) => {
                let mut line = lower_inlines(ctx, content, locator, styles)?;
                text::visit_inlines(&mut line, &mut text::free_notes);
                Self::Text(line)
            }
            Value::Array(array) => Self::List(
                array
                    .iter()
                    .map(|v| Self::read(ctx, v, locator, styles))
                    .collect::<SourceResult<_>>()?,
            ),
            Value::Dict(dict) => Self::Map(
                dict.iter()
                    .map(|(k, v)| Ok((k.to_string(), Self::read(ctx, v, locator, styles)?)))
                    .collect::<SourceResult<_>>()?,
            ),
            Value::Args(args) => Self::List(
                args.items
                    .iter()
                    .map(|a| Self::read(ctx, &a.value.v, locator, styles))
                    .collect::<SourceResult<_>>()?,
            ),
            _ => Self::None,
        })
    }

    /// `(zh: "王小明", en: "Xiao-Ming Wang")`: the same thing twice.
    fn languages(&self) -> bool {
        matches!(self, Self::Map(m) if !m.is_empty() && m.iter().all(|(k, _)| words::is_language(k)))
    }

    /// Of several languages the one in Latin letters, and the others.
    fn latin_first(self) -> (Self, Vec<Self>) {
        let Self::Map(parts) = self else {
            return (self, Vec::new());
        };
        let mut all: Vec<Self> = parts.into_iter().map(|(_, v)| v).collect();
        all.retain(|d| !d.is_empty());
        let at = all.iter().position(|d| people::is_latin(&d.plain()));
        if all.is_empty() {
            return (Self::None, all);
        }
        (all.remove(at.unwrap_or(0)), all)
    }

    fn text(s: &str) -> Self {
        Self::Text(vec![Inline::Text(s.to_string())])
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::None => true,
            Self::Text(t) => text::is_blank(t),
            Self::List(l) => l.iter().all(Self::is_empty),
            Self::Map(m) => m.iter().all(|(_, v)| v.is_empty()),
            _ => false,
        }
    }

    /// All text in it, parts set apart by commas.
    pub fn plain(&self) -> String {
        match self {
            Self::None | Self::Bool(_) => String::new(),
            Self::Num(n) => n.to_string(),
            Self::Text(t) => squeeze(&plain(t)),
            Self::Date(d) => d.clone(),
            Self::List(l) => join(l.iter().map(Self::plain)),
            Self::Map(m) => join(m.iter().map(|(_, v)| v.plain())),
        }
    }

    pub fn inlines(self) -> Inlines {
        match self {
            Self::Text(t) => t,
            other => {
                let text = other.plain();
                if text.is_empty() {
                    Vec::new()
                } else {
                    vec![Inline::Text(text)]
                }
            }
        }
    }
}

fn join(parts: impl Iterator<Item = String>) -> String {
    parts
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn long_date(date: &Datetime) -> String {
    match (date.day(), date.month(), date.year()) {
        (Some(d), Some(m), Some(y)) => {
            let month = MONTHS.get(usize::from(m).saturating_sub(1)).unwrap_or(&"");
            format!("{month} {d}, {y}")
        }
        _ => String::new(),
    }
}

/// Fills the title page from a call. Thanks are left to the caller, which
/// knows where the template prints them; it also learns whether every address
/// has its authors for sure.
pub fn fill(
    ctx: &mut Ctx,
    call: &Call,
    locator: &mut SplitLocator,
    styles: StyleChain,
    front: &mut ir::Front,
) -> SourceResult<(Vec<Inlines>, bool)> {
    let mut authors = None;
    let mut houses: Vec<(String, Data)> = Vec::new();
    let mut units: Vec<(String, Data)> = Vec::new();
    let mut others = String::new();
    let mut mails = Vec::new();
    let mut corresponding = Data::None;
    let mut thanks = Vec::new();
    // A second language comes after the first one.
    let mut args: Vec<&(String, Value)> = call.args.iter().collect();
    args.sort_by_key(|(name, _)| words::is_translation(name));
    for (name, value) in args {
        if let Some(place) = event_field(name) {
            let data = Data::read(ctx, value, locator, styles)?;
            event(front, place, data);
            continue;
        }
        let Some(role) = words::role(name) else {
            if is_unit_key(name) && matches!(value, Value::Str(_) | Value::Content(_)) {
                units.push((name.clone(), Data::read(ctx, value, locator, styles)?));
            }
            continue;
        };
        if role == Role::Abstract && words::is_plain_summary(name) {
            // The page prints it under a heading of its own.
            continue;
        }
        if role == Role::Abstract {
            let mut more = abstracts(ctx, value, locator, styles)?;
            if !front.abstract_.is_empty() {
                let word = words::abstract_word(name);
                if let Some(ir::Block::Par(body)) = more.first_mut() {
                    body.insert(0, Inline::Text(" ".into()));
                    body.insert(0, Inline::Strong(vec![Inline::Text(word)]));
                }
            }
            front.abstract_.append(&mut more);
            continue;
        }
        let data = Data::read(ctx, value, locator, styles)?;
        if data.is_empty() {
            continue;
        }
        match role {
            Role::Title if !front.title.is_empty() => {
                if front.translated.is_empty() && words::is_translation(name) {
                    front.translated = text::unstyled(data.inlines());
                }
            }
            Role::Title if data.languages() => {
                let Data::Map(parts) = data else { continue };
                let parts = parts.into_iter().map(|(_, v)| v.inlines());
                let mut parts = parts.filter(|t| !text::is_blank(t));
                front.title = parts.next().unwrap_or_default();
                front.translated = text::unstyled(parts.next().unwrap_or_default());
            }
            Role::Title => {
                // `title: (main: …, sub: …)` or one title per language.
                match data {
                    Data::Map(parts) => {
                        for (key, value) in parts {
                            if front.title.is_empty() {
                                front.title = value.inlines();
                            } else if key.contains("sub") {
                                front.subtitle = value.inlines();
                            }
                        }
                    }
                    Data::List(mut parts) if !parts.is_empty() => {
                        front.title = parts.remove(0).inlines();
                        if let Some(sub) = parts.into_iter().next() {
                            front.subtitle = sub.inlines();
                        }
                    }
                    data => front.title = data.inlines(),
                }
            }
            Role::Subtitle => front.subtitle = data.inlines(),
            Role::Authors if authors.is_none() => authors = Some(data),
            Role::Authors if words::is_translation(name) => {
                let texts = |d: &Data| matches!(d, Data::Text(_));
                if texts(&data) || matches!(&data, Data::List(l) if l.iter().all(texts)) {
                    others = data.plain();
                }
            }
            // `at-university: false` is a switch.
            Role::Affiliations if matches!(data, Data::Bool(_) | Data::None) => {}
            Role::Affiliations => houses.push((name.clone(), data)),
            Role::Keywords if front.keywords.is_empty() => front.keywords = keywords(data),
            Role::Date => front.date = parts_of_date(&data).unwrap_or_else(|| data.inlines()),
            Role::Email => mails.extend(words::emails(&data.plain()).0),
            Role::Corresponding => corresponding = data,
            Role::Thanks | Role::Note => match data {
                Data::List(items) => thanks.extend(items.into_iter().map(Data::inlines)),
                data => thanks.push(data.inlines()),
            },
            _ => {}
        }
    }

    let study = houses.iter().any(|(key, _)| is_study(key));
    if study {
        authors.iter_mut().for_each(students);
    }
    let mut affiliations = one_house(houses, units);
    if let Some(authors) = authors.as_ref().filter(|_| affiliations.is_empty()) {
        // `address: (a: "North College", b: …)`, by whatever name.
        let mut keys = Vec::new();
        short_keys(authors, &mut keys);
        for (name, value) in &call.args {
            let fits = matches!(value, Value::Dict(_) | Value::Array(_));
            if keys.is_empty() || !fits || words::role(name).is_some() {
                continue;
            }
            let data = Data::read(ctx, value, locator, styles)?;
            let place = |d: &Data| words::is_place(&d.plain());
            let table = match &data {
                Data::Map(rows) => {
                    rows.iter().any(|(_, d)| place(d))
                        && rows.iter().all(|(key, _)| keys.contains(key))
                }
                Data::List(rows) => {
                    !rows.is_empty()
                        && rows.iter().all(place)
                        && (1..=rows.len()).all(|i| keys.contains(&i.to_string()))
                }
                _ => false,
            };
            if table {
                affiliations = data;
                break;
            }
        }
    }
    let mut people = People::default();
    // `authors: (list, affiliations)`, taken apart by the template.
    if let Some(Data::List(parts)) = &authors {
        if let [list, table] = parts.as_slice() {
            let is_list = matches!(list, Data::List(l) if l.iter().all(|p| matches!(p, Data::Map(_)))
                && !l.is_empty());
            if is_list && matches!(table, Data::Map(_) | Data::List(_)) && affiliations.is_empty() {
                affiliations = table.clone();
                authors = Some(list.clone());
            }
        }
    }
    table(&mut people, affiliations);
    let school = match people.affiliations.as_slice() {
        [house] if study => Some(house.clone()),
        _ => None,
    };
    // What is laid out by hand is read as it stands on the page.
    let lines = |d: &Data| matches!(d, Data::Text(t) if text::split(t, &|_| false, true).len() > 1);
    if let Some(authors) = authors.filter(|a| !lines(a)) {
        crowd(&mut people, authors);
    }
    // `(id: "*", name: "Corresponding author: a@x.org")` among the places.
    for at in (0..people.affiliations.len()).rev() {
        let line = people::describe(&people.affiliations[at]);
        // `corr`, `a`: a mark that found no place is none.
        let mark = line.len() <= 4 && line.chars().all(|c| c.is_ascii_lowercase());
        if mark {
            for person in &mut people.persons {
                let author = &mut person.author;
                author.corresponding |=
                    line.starts_with("cor") && author.affiliations.contains(&at);
            }
            people.remove(at);
            continue;
        }
        if !words::says_corresponding(&line) || words::is_place(&line) {
            continue;
        }
        let (found, _) = words::emails(&line);
        let who: Vec<usize> = (0..people.persons.len())
            .filter(|&i| people.persons[i].author.affiliations.contains(&at))
            .collect();
        for &i in &who {
            people.persons[i].author.corresponding = true;
        }
        if let ([one], [mail]) = (who.as_slice(), found.as_slice()) {
            let slot = &mut people.persons[*one].author.email;
            *slot = slot.take().or(Some(mail.clone()));
        } else {
            mails.extend(found);
        }
        people.remove(at);
    }
    if let Some(school) = school {
        in_town(&mut people, &school);
    }
    people.share();
    notes(&mut people);
    for line in std::mem::take(&mut people.later) {
        if !people.ids_by_name(&line) {
            front.unplaced.push(vec![Inline::Text(line)]);
        }
    }
    mails.append(&mut people.open);
    let mut open = people.mails(mails, None);
    correspondence(&mut people, corresponding, &mut open);
    let sure = people.finish(front);
    front.others = others;
    front
        .unplaced
        .extend(open.into_iter().map(|m| vec![Inline::Text(m)]));
    Ok((thanks, sure))
}

/// `(name: …, location: [Lorne, Norway])` beside `university: …`: the town is
/// where the school of these authors stands.
fn in_town(people: &mut People, school: &ir::Affiliation) {
    for at in 1..people.affiliations.len() {
        let own = &people.affiliations[at];
        let said = people::describe(own);
        let town = own.department.is_none()
            && !words::is_place(&said)
            && !words::is_firm(&said)
            && !said.contains(|c: char| c.is_ascii_digit())
            && (own.country.is_some() || words::is_country(&said));
        if !town || school.city.is_some() {
            continue;
        }
        let city = own.city.clone().or(Some(own.institution.clone()));
        people.affiliations[at] = ir::Affiliation {
            city: city.filter(|c| !c.is_empty()),
            country: own.country.clone().or(school.country.clone()),
            ..school.clone()
        };
    }
}

/// `department: …`, `faculty: …` beside the university.
fn is_unit_key(key: &str) -> bool {
    !words::is_helper(key)
        && (field(key) == Some(Field::Department) || key.eq_ignore_ascii_case("college"))
        && !["section", "group", "unit", "division"].contains(&key.to_lowercase().as_str())
}

/// `(year: "2024", month: "May", day: 17)`, in the order of a date.
fn parts_of_date(data: &Data) -> Option<Inlines> {
    let Data::Map(fields) = data else { return None };
    let part = |key: &str| {
        let found = fields.iter().find(|(k, _)| k.eq_ignore_ascii_case(key));
        let text = found.map(|(_, d)| d.plain()).unwrap_or_default();
        Some(text.trim().to_string()).filter(|t| !t.is_empty())
    };
    let (year, month) = (part("year")?, part("month")?);
    if fields.len() > 3 || fields.len() == 3 && part("day").is_none() {
        return None;
    }
    // `2024-05-17`
    let number = |t: &String| t.chars().all(|c| c.is_ascii_digit());
    let text = match part("day") {
        Some(day) if number(&month) => format!("{year}-{month:0>2}-{day:0>2}"),
        None if number(&month) => format!("{month}/{year}"),
        Some(day) => format!("{day} {month} {year}"),
        None => format!("{month} {year}"),
    };
    Some(vec![Inline::Text(text)])
}

/// An argument with the name of a school.
fn is_study(key: &str) -> bool {
    let key = key.to_lowercase();
    [
        "univ",
        "uniw",
        "uczelni",
        "college",
        "school",
        "hochschule",
        "hogeschool",
        "ateneo",
    ]
    .iter()
    .any(|w| key.contains(w))
}

/// `(name: …, student-id: …, company: …)`: he writes as a student of the
/// school, whoever pays him.
fn students(data: &mut Data) {
    match data {
        Data::List(all) => all.iter_mut().for_each(students),
        Data::Map(fields) => {
            let is = |key: &str| {
                let key = key.to_lowercase();
                ["student", "matric", "matrik", "course", "studies"]
                    .iter()
                    .any(|w| key.contains(w))
            };
            if fields.iter().any(|(key, _)| is(key)) {
                let firm = |key: &str| ["company", "employer", "firm"].contains(&key);
                fields.retain(|(key, _)| !firm(&key.to_lowercase()));
            }
        }
        _ => {}
    }
}

/// `university: …, college: …, institute: …, department: …`: several arguments
/// for the parts of one address.
fn one_house(mut houses: Vec<(String, Data)>, mut units: Vec<(String, Data)>) -> Data {
    for (_, data) in houses.iter_mut().chain(&mut units) {
        if data.languages() {
            *data = std::mem::replace(data, Data::None).latin_first().0;
        }
    }
    let line = |d: &Data| matches!(d, Data::Text(_)) && !d.plain().contains('@');
    let tells = |d: &Data| words::is_place(&d.plain()) || words::is_unit(&d.plain());
    let all_lines = houses.iter().all(|(_, d)| line(d));
    if !all_lines || houses.len() < 2 && units.is_empty() {
        let list = houses.iter().rposition(|(_, d)| !line(d));
        let at = list.or(houses.len().checked_sub(1));
        return at.map_or(Data::None, |at| houses.swap_remove(at).1);
    }
    // Whoever works for a firm while he studies writes as a student.
    if houses.iter().any(|(key, _)| is_study(key)) {
        houses.retain(|(key, _)| {
            !matches!(field(key), Some(Field::Institution)) || {
                let key = key.to_lowercase();
                !["company", "employer", "firm"].contains(&key.as_str())
            }
        });
    }
    let Some(top) = houses
        .iter()
        .position(|(key, _)| is_study(key))
        .or((!houses.is_empty()).then_some(0))
    else {
        return Data::None;
    };
    let (_, house) = houses.remove(top);
    units.retain(|(_, d)| line(d) && tells(d));
    let small = houses.into_iter().chain(units).rev();
    let mut parts: Vec<(String, Data)> = small.map(|(_, d)| ("department".into(), d)).collect();
    if parts.is_empty() {
        return house;
    }
    parts.push(("institution".into(), house));
    Data::List(vec![Data::Map(parts)])
}

/// The conference and what belongs to it, by the name of the argument.
pub fn event_field(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase().replace('_', "-");
    let name = name.strip_prefix("acm-").unwrap_or(&name);
    match name {
        "conference" | "event" => Some("name"),
        // `event-long-title`, `conference-location`
        _ if name.starts_with("event-") || name.starts_with("conference-") => {
            match name.split_once('-')?.1 {
                "title" | "name" | "long-title" | "full-title" | "full-name" => Some("name"),
                "short-title" | "short-name" | "short" | "acronym" | "abbreviation" => {
                    Some("short")
                }
                "date" | "dates" => Some("date"),
                "location" | "place" | "venue" | "city" => Some("place"),
                "year" => Some("year"),
                _ => None,
            }
        }
        "doi" => Some("doi"),
        "isbn" => Some("isbn"),
        "journal" | "journal-name" => Some("journal"),
        "year" | "copyright-year" => Some("year"),
        _ => None,
    }
}

fn event(front: &mut ir::Front, field: &str, data: Data) {
    let slot = front.event.get_or_insert_with(ir::Event::default);
    match (field, data) {
        ("name", Data::Map(parts)) => {
            for (key, value) in parts {
                let value = value.plain();
                match key.as_str() {
                    "name" | "title" | "long" | "full" => slot.name = value,
                    "short" | "abbreviation" | "acronym" => slot.short = value,
                    "date" | "dates" => slot.date = value,
                    "venue" | "location" | "place" | "city" => slot.place = value,
                    "year" => slot.year = value,
                    "doi" => slot.doi = value,
                    "isbn" => slot.isbn = value,
                    _ => {}
                }
            }
        }
        ("journal", data) => slot.journal = data.plain(),
        ("doi", data) => slot.doi = data.plain(),
        ("isbn", data) => slot.isbn = data.plain(),
        ("year", data) if slot.year.is_empty() => slot.year = data.plain(),
        ("short", data) if slot.short.is_empty() => {
            let text = squeeze(&data.plain());
            // `Workshop on Small Space (WSS 2026)`
            let parts = text.strip_suffix(')').and_then(|t| t.rsplit_once(" ("));
            let Some((name, short)) = parts.filter(|(_, s)| super::text::tokens(s).len() <= 3)
            else {
                slot.short = text;
                return;
            };
            if slot.name.is_empty() {
                slot.name = name.to_string();
            }
            let year = short.split_whitespace().last().unwrap_or_default();
            if slot.year.is_empty() && year.len() == 4 && words::date(year).is_some() {
                slot.year = year.to_string();
            }
            slot.short = short.to_string();
        }
        ("date", data) => slot.date = data.plain(),
        ("place", data) => slot.place = data.plain(),
        // `event: [Draft version, 2 May 2025]`
        ("name", data) if words::is_kind_of_text(&data.plain()) => {}
        ("name", data) => super::venue::named(slot, &data.plain()),
        _ => {}
    }
    let licence = super::venue::apart(slot);
    if *slot == ir::Event::default() {
        front.event = None;
    }
    if let Some(line) = licence.filter(|l| !l.is_empty()) {
        front.asides.push(line);
    }
}

/// The abstract as blocks. Several, by language or part, follow each other.
fn abstracts(
    ctx: &mut Ctx,
    value: &Value,
    locator: &mut SplitLocator,
    styles: StyleChain,
) -> SourceResult<Vec<ir::Block>> {
    Ok(match value {
        Value::Content(content) => lower_blocks(ctx, content, locator, styles)?,
        Value::Str(s) => s
            .as_str()
            .split("\n\n")
            .map(squeeze)
            .filter(|p| !p.is_empty())
            .map(|p| text::par(&p))
            .collect(),
        Value::Array(items) => {
            let mut out = Vec::new();
            // `("de", "Deutsch", […])`: which language it is.
            let name = |v: &Value| {
                matches!(v, Value::Str(s) if s.split_whitespace().count() < 3
                && !s.as_str().ends_with(['.', '!', '?', '…']))
            };
            let code = |v: &Value| matches!(v, Value::Str(s) if words::is_language(s));
            let row = items.iter().any(code) && !items.iter().all(name);
            for item in items.iter().filter(|v| !row || !name(v)) {
                out.extend(abstracts(ctx, item, locator, styles)?);
            }
            out
        }
        Value::Dict(parts) => {
            let mut out = Vec::new();
            for (key, part) in parts.iter() {
                let code = matches!(part, Value::Str(s) if words::is_language(s));
                if matches!(key.as_str(), "lang" | "language" | "locale" | "code") && code {
                    continue;
                }
                let mut blocks = abstracts(ctx, part, locator, styles)?;
                // `(background: …, methods: …)` keeps its headings.
                if !matches!(key.as_str(), "body" | "content" | "text" | "title" | "lang")
                    && (key.chars().count() > 3 || words::is_part(key.as_str()))
                {
                    if let Some(ir::Block::Par(body)) = blocks.first_mut() {
                        body.insert(0, Inline::Strong(vec![Inline::Text(capital(key) + ".")]));
                        body.insert(1, Inline::Text(" ".into()));
                    }
                }
                out.extend(blocks);
            }
            out
        }
        _ => Vec::new(),
    })
}

pub fn capital(word: &str) -> String {
    let word = word.replace(['-', '_'], " ");
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Keywords, one by one, from a list or a line.
pub fn keywords(data: Data) -> Vec<Inlines> {
    match data {
        Data::List(items) => items.into_iter().flat_map(keywords_item).collect(),
        // The page tells those of the other languages.
        data if data.languages() => match data {
            Data::Map(items) => items
                .into_iter()
                .next()
                .map_or(Vec::new(), |(_, v)| keywords(v)),
            _ => Vec::new(),
        },
        Data::Map(items) => items.into_iter().flat_map(|(_, v)| keywords(v)).collect(),
        data => keyword_line(data.inlines()),
    }
}

fn keywords_item(data: Data) -> Vec<Inlines> {
    match data {
        Data::List(_) | Data::Map(_) => keywords(data),
        data => {
            let item = data.inlines();
            (!text::is_blank(&item))
                .then_some(item)
                .into_iter()
                .collect()
        }
    }
}

pub fn keyword_line(line: Inlines) -> Vec<Inlines> {
    let all = plain(&line);
    // `μέλι, θυμάρι / honey, thyme`: the same words twice.
    if let Some((first, second)) = all.split_once(" / ") {
        let count = |s: &str| s.split([',', ';']).count();
        let twice = count(first) > 1
            && count(first) == count(second)
            && !second.contains(" / ")
            && super::people::is_latin(first) != super::people::is_latin(second);
        if twice {
            return keyword_line(vec![Inline::Text(first.to_string())]);
        }
    }
    // The strongest mark in use separates them.
    let marks: &[char] = if all.matches(';').count() == 1 && all.matches(',').count() > 2 {
        // `grass, wind, pasture; sheep`
        &[',', ';']
    } else if all.contains(';') {
        &[';']
    } else if all.contains(['؛', '；']) {
        &['؛', '；']
    } else if all.contains(['·', '•', '|', '∙']) {
        &['·', '•', '|', '∙']
    } else if all.contains(['⋄', '◊', '◆', '■', '∗', '‣']) {
        &['⋄', '◊', '◆', '■', '∗', '‣']
    } else if all.matches(" / ").count() > 1 && !all.contains(',') {
        &['/']
    } else if all.matches(" – ").count() + all.matches(" — ").count() > 1 && !all.contains(',')
    {
        &['–', '—']
    } else if all.split_whitespace().all(|w| w.starts_with('#')) {
        &['#', ' ']
    } else if !all.contains([',', '、']) && all.matches(". ").count() > 1 {
        // `Alimentação escolar. Feira livre. Ceará.`
        &['.']
    } else {
        &[',', '，', '、', '،', '\n', text::GAP]
    };
    let words: Vec<Inlines> = text::split(&line, &|c| marks.contains(&c), true)
        .into_iter()
        .map(|k| text::trim(k, &[',', ';', '.', '—', '–', ':', '：']))
        .filter(|k| !text::is_blank(k))
        .collect();
    // Bold as a whole, which the class decides.
    let set = |k: &Inlines| matches!(k.as_slice(), [Inline::Strong(_)]);
    if words.iter().all(set) {
        return words.into_iter().map(text::unstyled).collect();
    }
    words
}

/// The affiliation table: a list, or a dictionary by key.
fn table(people: &mut People, data: Data) {
    match data {
        Data::None | Data::Bool(_) => {}
        Data::List(items) => {
            for (i, item) in items.into_iter().enumerate() {
                let mut ids = Vec::new();
                if let Data::Map(fields) = &item {
                    const IDS: &[&str] = &[
                        "id", "key", "number", "num", "mark", "label", "symbol", "index", "ref",
                        "short", "tag", "nr", "no", "idx", "n",
                    ];
                    ids.extend(
                        fields
                            .iter()
                            .filter(|(key, _)| IDS.contains(&key.as_str()))
                            .map(|(_, value)| value.plain()),
                    );
                }
                // `("1", "University of X")`.
                let item = match item {
                    Data::List(mut pair)
                        if pair.len() == 2 && pair[0].plain().chars().count() <= 3 =>
                    {
                        ids.push(pair.remove(0).plain());
                        pair.remove(0)
                    }
                    item => item,
                };
                if ids.is_empty() {
                    let line = item.plain();
                    let (mark, rest) = super::page::leading_mark(&line);
                    if let Some(mark) = mark {
                        people.affiliation(words::affiliation(&rest), vec![mark]);
                        continue;
                    }
                    ids.push((i + 1).to_string());
                }
                if let Some(affiliation) = one_affiliation(people, item) {
                    people.affiliation(affiliation, ids);
                }
            }
        }
        Data::Map(fields) => {
            let is_one = fields.iter().any(|(key, value)| {
                field(key).is_some() && !matches!(value, Data::Map(_) | Data::List(_))
            });
            if is_one {
                if let Some(a) = one_affiliation(people, Data::Map(fields)) {
                    people.affiliation(a, Vec::new());
                }
                return;
            }
            for (key, value) in fields {
                if let Some(a) = one_affiliation(people, value) {
                    people.affiliation(a, vec![key]);
                }
            }
        }
        data => {
            // Several lines, or one for everybody.
            let lines = text::split(&data.inlines(), &|_| false, true);
            super::page::affiliation_lines(people, lines);
        }
    }
}

/// Parts of an affiliation given one by one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Department,
    Institution,
    Address,
    City,
    Region,
    Postcode,
    Country,
}

fn field(key: &str) -> Option<Field> {
    let key: String = key
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    Some(match key.as_str() {
        "department" | "dept" | "departments" | "division" | "group" | "lab" | "laboratory"
        | "faculty" | "fakultät" | "abteilung" | "département" | "departamento"
        | "subdepartment" | "institut" | "unit" | "section" | "fachbereich" | "faculté"
        | "faculdade" | "facultad" | "dipartimento" | "wydział" | "katedra" | "кафедра"
        | "факультет" | "avdeling" | "institutt" | "wydzial" | "fakulta" | "facoltà"
        | "facolta" | "tiedekunta" | "tanszék" | "faculteit" | "vakgroep" => Field::Department,
        "institution"
        | "organization"
        | "organisation"
        | "org"
        | "name"
        | "university"
        | "company"
        | "institute"
        | "affiliation"
        | "school"
        | "universität"
        | "université"
        | "universidad"
        | "institución"
        | "organizations"
        | "employer"
        | "full"
        | "text"
        | "body"
        | "value"
        | "inst"
        | "uni"
        | "univ"
        | "college"
        | "hochschule"
        | "hospital"
        | "firm"
        | "workplace"
        | "einrichtung"
        | "établissement"
        | "etablissement"
        | "università"
        | "universita"
        | "universidade"
        | "universiteit"
        | "universitet"
        | "uniwersytet"
        | "uczelnia"
        | "univerzita"
        | "yliopisto"
        | "egyetem"
        | "istituzione"
        | "instituição"
        | "instituicao"
        | "institucion"
        | "университет"
        | "организация"
        | "вуз" => Field::Institution,
        "address" | "addr" | "street" | "streetaddress" | "adresse" | "addressline"
        | "dirección" => Field::Address,
        "city" | "town" | "location" | "place" | "stadt" | "ville" | "ciudad" | "ort" => {
            Field::City
        }
        "region" | "state" | "province" | "stateprovince" => Field::Region,
        "postcode" | "zip" | "zipcode" | "postalcode" | "plz" => Field::Postcode,
        "postal" | "postaladdress" => Field::Address,
        "country" | "land" | "pays" | "país" | "nation" => Field::Country,
        _ => return None,
    })
}

/// Reads one affiliation, whatever its shape.
/// `[North College \\ Oslo]`: commas stand for the ends of the lines.
fn in_one_line(data: &Data) -> String {
    let Data::Text(body) = data else {
        return data.plain();
    };
    let mut out = String::new();
    for line in text::split(body, &|_| false, true) {
        let line = squeeze(&plain(&line));
        // `Department of \\ Botany`
        let word = out.rsplit(' ').next().unwrap_or_default();
        let open = word.starts_with(char::is_lowercase) && word.chars().count() < 5;
        let small = line.starts_with(|c: char| !c.is_uppercase() && !c.is_ascii_digit());
        if !out.is_empty() && !line.is_empty() {
            let closed = out.ends_with([',', ';', ':']) || open || small;
            out.push_str(if closed { " " } else { ", " });
        }
        out.push_str(&line);
    }
    out
}

fn one_affiliation(people: &mut People, data: Data) -> Option<Affiliation> {
    match data {
        Data::Map(fields) => {
            let mut out = Affiliation::default();
            let mut spare = Vec::new();
            for (key, value) in fields {
                if value.is_empty() || matches!(value, Data::Bool(_)) {
                    continue;
                }
                let text = in_one_line(&value);
                let add = |slot: &mut Option<String>| match slot {
                    Some(old) => old.push_str(&format!(", {text}")),
                    None => *slot = Some(text.clone()),
                };
                match field(&key) {
                    Some(Field::Department) => add(&mut out.department),
                    Some(Field::Institution) if out.institution.is_empty() => {
                        out.institution = text
                    }
                    Some(Field::Institution) => add(&mut out.department),
                    Some(Field::Address) => add(&mut out.address),
                    Some(Field::City) => add(&mut out.city),
                    Some(Field::Region) => add(&mut out.region),
                    Some(Field::Postcode) => add(&mut out.postcode),
                    Some(Field::Country) => add(&mut out.country),
                    None if text.contains('@') || text.starts_with("http") => {}
                    None if text.chars().count() > 3 => spare.push(text),
                    None => {}
                }
            }
            // `(dept: "Fruit Lab", house: "North College")`
            if out.institution.is_empty() && out.department.is_some() {
                if let Some(at) = spare.iter().position(|s| words::is_place(s)) {
                    out.institution = spare.remove(at);
                }
            }
            if out.institution.is_empty() {
                out.institution = match out.department.take() {
                    Some(department) => department,
                    None => spare.join(", "),
                };
            }
            // Unit and house in one string.
            if out.department.is_none() && out.institution.contains(", ") && has_place(&out) {
                let split = words::affiliation(&out.institution);
                if split.department.is_some() && !has_place(&split) {
                    out.department = split.department;
                    out.institution = split.institution;
                }
            }
            tidy_place(&mut out);
            (!people::describe(&out).is_empty()).then_some(out)
        }
        Data::List(parts) => {
            if let Some(row) = address_row(people, &parts) {
                return Some(row);
            }
            let line = Data::List(parts).plain();
            (!line.is_empty()).then(|| words::affiliation(&line))
        }
        data => {
            // Its members' addresses may stand behind it.
            let (mails, line) = words::emails(&in_one_line(&data));
            people.open.extend(mails);
            let line = super::page::without_empty(&line);
            let line = line.trim_matches(|c: char| c.is_whitespace() || ";,".contains(c));
            (!line.is_empty()).then(|| words::affiliation(line))
        }
    }
}

fn has_place(a: &Affiliation) -> bool {
    a.address.is_some() || a.city.is_some() || a.region.is_some() || a.country.is_some()
}

/// Takes `Oslo, Norway` in one field apart.
fn tidy_place(a: &mut Affiliation) {
    let line = match (&a.city, &a.address) {
        (Some(city), _) => city.clone(),
        (None, Some(address)) if a.country.is_none() => address.clone(),
        _ => {
            // A whole address may sit in the name.
            if a.country.is_none() && a.department.is_none() && a.institution.contains(", ") {
                *a = words::affiliation(&a.institution);
            }
            return;
        }
    };
    if a.country.is_some() || a.region.is_some() || a.postcode.is_some() {
        return;
    }
    let mut parts: Vec<&str> = line.split(", ").map(str::trim).collect();
    let mut out = Affiliation::default();
    if parts.len() < 2 && !parts.first().is_some_and(|p| words::is_country(p)) {
        return;
    }
    if parts.last().is_some_and(|p| words::is_country(p)) {
        out.country = parts.pop().map(str::to_string);
    }
    words::place(&parts, &mut out);
    if a.city.is_some() {
        if let Some(more) = out.address.take() {
            a.address = Some(match a.address.take() {
                Some(old) => format!("{old}, {more}"),
                None => more,
            });
        }
    } else {
        a.address = out.address;
    }
    a.city = out.city;
    a.region = out.region;
    a.postcode = out.postcode;
    a.country = out.country;
}

/// All authors, whatever shape the list has.
fn crowd(people: &mut People, data: Data) {
    if data.languages() {
        // The same people once more, in other letters.
        let (first, others) = data.latin_first();
        let before = people.persons.len();
        crowd(people, first);
        let [one] = &mut people.persons[before..] else {
            return;
        };
        let others: Vec<String> = others.iter().map(Data::plain).collect();
        if !others.is_empty() && one.author.note.is_none() {
            one.author.note = Some(vec![Inline::Text(others.join(", "))]);
        }
        return;
    }
    match data {
        Data::Map(fields) => {
            if group(&fields).is_some() {
                person(people, fields);
                return;
            }
            if fields.iter().any(|(key, _)| is_name_key(key)) {
                person(people, fields);
                return;
            }
            // Keyed by name, or by an id that stands for a record.
            for (key, value) in fields {
                match value {
                    Data::Map(mut fields) => {
                        if !fields.iter().any(|(k, _)| is_name_key(k)) {
                            fields.insert(0, ("name".into(), Data::text(&key)));
                        }
                        person(people, fields);
                    }
                    Data::None | Data::Bool(_) => {
                        person(people, vec![("name".into(), Data::text(&key))])
                    }
                    value if value.plain().contains('@') && !matches!(value, Data::List(_)) => {
                        person(
                            people,
                            vec![("name".into(), Data::text(&key)), ("email".into(), value)],
                        )
                    }
                    // By what they do: `editors: (record, record)`.
                    Data::List(items)
                        if !items.is_empty()
                            && items.iter().all(|i| {
                                matches!(i, Data::Map(f) if f.iter().any(|(k, _)| is_name_key(k)))
                            }) =>
                    {
                        crowd(people, Data::List(items));
                    }
                    value => person(
                        people,
                        vec![
                            ("name".into(), Data::text(&key)),
                            ("affiliation".into(), value),
                        ],
                    ),
                }
            }
        }
        Data::List(mut items) => {
            whole_names(&mut items);
            // `(("Jane Doe", "Acme"), ("Max Moe", "Univ. of X"))`: one of
            // them tells what the second entries are.
            let tuple = |d: &Data| match d {
                Data::List(l) => l.len() >= 2 && l.iter().all(|p| matches!(p, Data::Text(_))),
                _ => false,
            };
            let tells = |d: &Data| match d {
                Data::List(l) => l.get(1).is_some_and(|p| !words::is_name(&p.plain())),
                _ => false,
            };
            if items.iter().all(tuple) && items.iter().any(tells) {
                for item in items {
                    if let Data::List(parts) = item {
                        record(people, parts);
                    }
                }
                return;
            }
            // `("Jane Doe", "Univ. of X", "jane@x.org")` for a single author.
            if items.len() > 1
                && items.iter().all(|i| matches!(i, Data::Text(_)))
                && items[1..].iter().any(|i| {
                    let text = i.plain();
                    text.contains('@') || words::is_place(&text)
                })
                && words::is_name(&items[0].plain())
            {
                record(people, items);
                return;
            }
            for item in items {
                match item {
                    Data::Map(fields) => {
                        if fields.iter().any(|(key, _)| is_name_key(key)) {
                            person(people, fields);
                        } else {
                            crowd(people, Data::Map(fields));
                        }
                    }
                    Data::List(parts) => {
                        let nested = !shared(&parts) && parts.iter().all(is_who);
                        if nested && !parts.is_empty() {
                            crowd(people, Data::List(parts));
                        } else {
                            record(people, parts);
                        }
                    }
                    Data::Text(line) => names(people, &line),
                    _ => {}
                }
            }
        }
        Data::Text(line) => names(people, &line),
        _ => {}
    }
}

/// `(("Jane", "Doe", "1"), ("Max", "Moe", "2"))`: the first two of each make
/// the name.
fn whole_names(items: &mut [Data]) {
    let halves = |d: &Data| -> Option<(String, String)> {
        let Data::List(parts) = d else { return None };
        match parts.as_slice() {
            [Data::Text(_), Data::Text(_), ..] => {
                let (a, b) = (squeeze(&parts[0].plain()), squeeze(&parts[1].plain()));
                let fits = |t: &str| {
                    let t = t.trim_end_matches('.');
                    !t.is_empty() && !t.contains(['@', ',']) && words::is_name(t)
                };
                let whole = format!("{a} {b}");
                (fits(&a) && fits(&b) && !words::is_place(&whole)).then_some((a, b))
            }
            _ => None,
        }
    };
    let found: Option<Vec<_>> = items.iter().map(halves).collect();
    let Some(found) = found.filter(|f| !f.is_empty()) else {
        return;
    };
    // `("Jane Doe", "Red Kite")` has the whole name in front.
    let single = found.iter().filter(|(a, _)| !a.contains(' ')).count();
    let long = (items.iter()).all(|i| matches!(i, Data::List(p) if p.len() > 2));
    if single * 2 <= found.len() || found.len() < 2 && !long {
        return;
    }
    for (item, (a, b)) in items.iter_mut().zip(found) {
        if let Data::List(parts) = item {
            parts.splice(..2, [Data::text(&format!("{a} {b}"))]);
        }
    }
}

/// `("東海大学工学部", "543-0001", "東海市中央町1-2", "taro@x.org")`: one address
/// by its parts, and somebody's e-mail.
fn address_row(people: &mut People, parts: &[Data]) -> Option<Affiliation> {
    let code = |t: &str| {
        t.chars().filter(char::is_ascii_digit).count() >= 4
            && t.chars().all(|c| c.is_ascii_digit() || c == '-')
    };
    let lines: Vec<String> = parts.iter().map(Data::plain).collect();
    let mail = lines.iter().position(|l| l.contains('@'))?;
    let first = lines
        .first()
        .filter(|l| !l.contains('@') && !l.is_empty())?;
    let (mut found, rest) = words::emails(&lines[mail]);
    if found.len() != 1 || !people::only_filler(&rest) {
        return None;
    }
    people.open.append(&mut found);
    people.rows = true;
    let rest: Vec<&str> = (lines.iter().enumerate().skip(1))
        .filter(|(at, l)| *at != mail && !l.is_empty())
        .map(|(_, l)| l.as_str())
        .collect();
    let (codes, rest): (Vec<&str>, Vec<&str>) = rest.into_iter().partition(|l| code(l));
    let line = |all: Vec<&str>| (!all.is_empty()).then(|| all.join(", "));
    Some(Affiliation {
        institution: first.clone(),
        postcode: line(codes),
        address: line(rest),
        ..Default::default()
    })
}

/// Authors written as text.
fn names(people: &mut People, line: &Inlines) {
    if let Some(found) = people::han_list(&squeeze(&plain(line))) {
        for (name, place) in found {
            let place = place.map(|p| people.affiliation(words::affiliation(&p), Vec::new()));
            let mut person = Person::default();
            person.author.name = name;
            person.author.affiliations.extend(place);
            people.persons.push(person);
        }
        return;
    }
    // Lines below the names may give affiliations and addresses.
    let lines = text::split(line, &|_| false, true);
    let mut found: Vec<Person> = Vec::new();
    // Those above the last address, and that address.
    let mut open: Option<(usize, String)> = None;
    let home = |people: &mut People, open: Option<(usize, String)>| {
        let Some((from, text)) = open.filter(|(_, t)| !t.is_empty()) else {
            return;
        };
        let a = people.affiliation(words::affiliation(&text), Vec::new());
        for person in &mut people.persons[from..] {
            person.author.affiliations.push(a);
        }
    };
    for line in lines {
        let plain = squeeze(&plain(&line));
        if plain.is_empty() {
            continue;
        }
        let below = !found.is_empty() || open.is_some();
        // `¹Institute`: the mark is no part of the word.
        let parts = super::page::marked_parts(&line);
        let place = words::is_place(&plain)
            || (parts.iter()).any(|(_, p)| words::is_place(&super::text::plain(p)))
            // `Glenavon, UK` below the university
            || text::count(&plain) <= 5 && super::tags::ends_in_country(&plain);
        // `Budapest Institute \\ for Language Science`: no name begins so.
        let goes_on = open.as_ref().is_some_and(|(_, t)| !t.is_empty())
            && plain.starts_with(char::is_lowercase)
            && !words::is_name(&plain)
            && !plain.contains('@');
        if let (true, Some((_, text))) = (goes_on, open.as_mut()) {
            text.push(' ');
            text.push_str(&plain);
            continue;
        }
        if !below || !place && !plain.contains('@') {
            home(people, open.take());
            found.extend(people::persons(&line));
            continue;
        }
        if !found.is_empty() {
            home(people, open.take());
            open = Some((people.persons.len(), String::new()));
            people.persons.append(&mut found);
        }
        // `¹ North College` under `Ann Bee¹`
        let carried = |mark: &Option<String>| {
            let known = |m: &String| people.persons.iter().any(|p| p.marks.contains(m));
            mark.as_ref().is_some_and(known)
        };
        if parts.iter().all(|(mark, _)| carried(mark)) {
            for (mark, part) in parts {
                let (mails, rest) = words::emails(&squeeze(&super::text::plain(&part)));
                people.mails(mails, None);
                let rest = squeeze(&rest);
                if words::is_place(&rest) {
                    people.affiliation(words::affiliation(&rest), mark.into_iter().collect());
                }
            }
            continue;
        }
        let (mails, rest) = words::emails(&plain);
        people.mails(mails, None);
        let rest = squeeze(&rest);
        if let Some((_, text)) = open.as_mut().filter(|_| !rest.is_empty()) {
            if !text.is_empty() {
                text.push_str(", ");
            }
            text.push_str(&rest);
        }
    }
    home(people, open);
    people.persons.append(&mut found);
}

/// A tuple: name first, then affiliation, address or marks in any order.
fn record(people: &mut People, mut parts: Vec<Data>) {
    if shared(&parts) {
        // `(("Jane Doe", "Max Moe"), "Univ. of X")`
        let Data::List(names) = parts.remove(0) else {
            return;
        };
        for name in names {
            let mut own = vec![name];
            // One address is not everybody's.
            own.extend(parts.iter().filter(|p| !p.plain().contains('@')).cloned());
            record(people, own);
        }
        let mails = parts.iter().flat_map(|p| words::emails(&p.plain()).0);
        let open = people.mails(mails.collect(), None);
        people.open.extend(open);
        return;
    }
    let mut fields = Vec::new();
    // Of several flags only the page tells which is which.
    let flags = parts.iter().filter(|p| matches!(p, Data::Bool(_))).count();
    let parts: Vec<Data> = parts
        .into_iter()
        .filter(|p| flags < 2 || !matches!(p, Data::Bool(_)))
        .collect();
    for (i, part) in parts.into_iter().enumerate() {
        let text = part.plain();
        let key = if i == 0 {
            "name"
        } else if text.contains('@') {
            "email"
        } else if words::orcid(&text).is_some() {
            "orcid"
        } else if matches!(part, Data::Bool(_)) {
            "corresponding"
        } else {
            "affiliation"
        };
        fields.push((key.to_string(), part));
    }
    person(people, fields);
}

/// Somebody, or a list of them: `("Jane Doe", (1, 2))` is one.
fn is_who(data: &Data) -> bool {
    match data {
        Data::Map(_) => true,
        Data::List(parts) => parts.first().is_some_and(is_who),
        Data::Text(_) => words::is_name(&data.plain()),
        _ => false,
    }
}

/// A list of names, and behind it what is true of all of them.
fn shared(parts: &[Data]) -> bool {
    let name = |d: &Data| matches!(d, Data::Text(_)) && words::is_name(&d.plain());
    let [Data::List(names), rest @ ..] = parts else {
        return false;
    };
    let other = |d: &Data| match d {
        Data::Text(_) => !name(d),
        Data::List(l) => !l.iter().any(is_who),
        Data::Num(_) => true,
        _ => false,
    };
    !names.is_empty() && names.iter().all(name) && !rest.is_empty() && rest.iter().all(other)
}

/// What may stand for a place in the data of the authors: `a`, `1,2`.
fn short_keys(data: &Data, keys: &mut Vec<String>) {
    match data {
        Data::Map(fields) => fields.iter().for_each(|(_, d)| short_keys(d, keys)),
        Data::List(parts) => parts.iter().for_each(|d| short_keys(d, keys)),
        Data::Num(n) => keys.push(n.to_string()),
        Data::Text(_) => {
            let text = data.plain();
            let parts = text.split([',', ';', ' ']).map(str::trim);
            if text.split(' ').all(|p| p.chars().count() <= 8) {
                keys.extend(parts.filter(|p| !p.is_empty()).map(str::to_string));
            }
        }
        _ => {}
    }
}

/// `(names: ("Jane Doe", "Max Moe"), institute: "Univ. of X")`: where the
/// names are.
fn group(fields: &[(String, Data)]) -> Option<usize> {
    let name = |d: &Data| matches!(d, Data::Text(_)) && words::is_name(&d.plain());
    fields.iter().position(|(key, value)| {
        let key = key.to_lowercase();
        let many = matches!(
            key.as_str(),
            "authors" | "members" | "people" | "names" | "who"
        );
        let names = match value {
            // `name: ("Doe", "Jane")` has no spaces.
            Data::List(l) if many || l.iter().any(|p| p.plain().contains(' ')) => l,
            _ => return false,
        };
        !names.is_empty()
            && names.iter().all(name)
            && fields.len() > 1
            && (many || is_name_key(&key))
    })
}

fn is_name_key(key: &str) -> bool {
    matches!(
        key.to_lowercase().replace(['-', '_', ' '], "").as_str(),
        "name"
            | "fullname"
            | "author"
            | "nom"
            | "nombre"
            | "names"
            | "first"
            | "last"
            | "given"
            | "family"
            | "firstname"
            | "lastname"
            | "givenname"
            | "familyname"
            | "surname"
            | "givennames"
            | "vorname"
            | "nachname"
            | "prénom"
            | "prenom"
            | "forename"
            | "literal"
    )
}

fn person(people: &mut People, mut fields: Vec<(String, Data)>) {
    if let Some(at) = group(&fields) {
        let Data::List(names) = fields.remove(at).1 else {
            return;
        };
        // One address is not everybody's.
        let one = |d: &Data| matches!(d, Data::Text(_)) && d.plain().contains('@');
        let mut mails = Vec::new();
        fields.retain(|(_, value)| {
            let mail = names.len() > 1 && one(value) && !words::is_place(&value.plain());
            if mail {
                mails.extend(words::emails(&value.plain()).0);
            }
            !mail
        });
        for name in names {
            let mut own = vec![("name".to_string(), name)];
            own.extend(fields.iter().cloned());
            person(people, own);
        }
        let open = people.mails(mails, None);
        people.open.extend(open);
        return;
    }
    let mut who = Person::default();
    let (mut whole, mut given, mut family) = (Vec::new(), String::new(), String::new());
    let mut house = None;
    let mut parts = Vec::new();
    let mut places = Vec::new();
    for (key, value) in fields {
        let flat = key.to_lowercase().replace(['-', '_', ' '], "");
        if value.is_empty() {
            continue;
        }
        match flat.as_str() {
            "first" | "given" | "firstname" | "givenname" | "givennames" | "vorname" | "prénom"
            | "prenom" | "forename"
                if !matches!(value, Data::Bool(_)) =>
            {
                given = value.plain();
                continue;
            }
            "last" | "family" | "lastname" | "familyname" | "surname" | "nachname" => {
                family = value.plain();
                continue;
            }
            // `name: (given: …, family: …)`.
            _ if is_name_key(&flat) && !matches!(value, Data::Bool(_)) => {
                match value {
                    Data::Map(inner) => {
                        for (key, value) in inner {
                            match key.to_lowercase().as_str() {
                                "last" | "family" | "surname" => family = value.plain(),
                                _ => given = squeeze(&format!("{given} {}", value.plain())),
                            }
                        }
                    }
                    // `name: ("Ann", "Bee")`
                    Data::List(halves) if halves.iter().all(|h| !h.plain().contains(' ')) => {
                        let halves: Vec<String> = halves.iter().map(Data::plain).collect();
                        whole = vec![Inline::Text(squeeze(&halves.join(" ")))];
                    }
                    value => whole = value.inlines(),
                }
                continue;
            }
            _ => {}
        }
        match words::role(&key) {
            Some(Role::Email) => {
                let text = value.plain();
                let (found, _) = words::emails(&text);
                who.author.email = found.into_iter().next().or(Some(text));
            }
            Some(Role::Orcid) => {
                let text = value.plain();
                who.author.orcid = words::orcid(&text).or(Some(text));
            }
            // `site: "North College"` is where somebody works.
            Some(Role::Url) if words::is_place(&value.plain()) => places.push((key, value)),
            Some(Role::Url) => {
                let url = match &value {
                    Data::Text(t) => t.iter().find_map(|i| match i {
                        Inline::Link { url, .. } => Some(url.clone()),
                        _ => None,
                    }),
                    _ => None,
                };
                who.author.url = url.or_else(|| Some(value.plain()));
            }
            Some(Role::Corresponding) => {
                who.author.corresponding = !matches!(value, Data::Bool(false));
                let (found, _) = words::emails(&value.plain());
                if who.author.email.is_none() {
                    who.author.email = found.into_iter().next();
                }
            }
            Some(Role::Equal) => {
                who.author.equal_contribution = !matches!(value, Data::Bool(false))
            }
            Some(Role::Note | Role::Thanks) if !matches!(value, Data::Bool(_) | Data::Num(_)) => {
                who.author.note = Some(value.inlines());
            }
            Some(Role::Affiliations) => places.push((key, value)),
            // `fn: [Die Autorin ist Notarin.]`
            _ if matches!(
                flat.as_str(),
                "fn" | "foot"
                    | "fussnote"
                    | "fußnote"
                    | "stern"
                    | "star"
                    | "nota"
                    | "notapie"
                    | "noot"
                    | "voetnoot"
                    | "fotnote"
                    | "fotnot"
                    | "przypis"
                    | "remarks"
                    | "about"
            ) && text::count(&value.plain()) > 2 =>
            {
                who.author.note = Some(value.inlines());
            }
            _ if matches!(
                flat.as_str(),
                "degree"
                    | "degrees"
                    | "credentials"
                    | "qualification"
                    | "qualifications"
                    | "suffix"
            ) =>
            {
                let suffix = value.inlines();
                match &mut who.author.note {
                    Some(note) => {
                        note.push(Inline::Text(", ".into()));
                        note.extend(suffix);
                    }
                    slot => *slot = Some(suffix),
                }
            }
            _ if field(&key).is_some() => parts.push((key, value)),
            // `at: "a,b"`, `ref: 1`: any name will do for a known key.
            _ if is_known(people, &value) => places.push((key, value)),
            _ if matches!(flat.as_str(), "marks" | "mark" | "symbol" | "symbols") => {
                who.marks.extend(people::marks_of(&value.plain()));
            }
            // Elsevier: the first author with `id: "a"` tells the address.
            Some(_) | None
                if matches!(flat.as_str(), "id" | "key" | "ref" | "group")
                    && value.plain().chars().count() <= 3 =>
            {
                who.marks.push(value.plain());
            }
            // `house: "North College"`, whatever the template calls it.
            _ if !matches!(value, Data::Map(_) | Data::List(_)) && {
                let text = value.plain();
                words::is_place(&text)
                    && !words::is_status(&text)
                    && !words::says_thanks(&text)
                    && super::text::tokens(&text).len() <= 12
            } =>
            {
                house.get_or_insert(value);
            }
            _ => {}
        }
    }
    let has = |parts: &[(String, Data)], one: fn(&Field) -> bool| {
        parts.iter().any(|(k, _)| field(k).is_some_and(|f| one(&f)))
    };
    // Alone, the page shows it better.
    let unit = has(&parts, |f| matches!(f, Field::Department))
        && !has(&parts, |f| matches!(f, Field::Institution));
    if let Some(house) = house.filter(|_| unit) {
        parts.push(("institution".into(), house));
    }
    // The name may carry marks or a footnote of its own.
    let named = if whole.is_empty() {
        vec![Inline::Text(squeeze(&format!("{given} {family}")))]
    } else {
        whole
    };
    let whole = squeeze(&text::plain_no_marks(&named));
    let mut found = people::persons(&named);
    if found.len() == 1 {
        let one = found.remove(0);
        who.author.name = one.author.name;
        who.marks.extend(one.marks);
        who.author.note = who.author.note.or(one.author.note);
        who.author.email = who.author.email.or(one.author.email);
        who.author.orcid = who.author.orcid.or(one.author.orcid);
        who.author.url = who.author.url.or(one.author.url);
    } else {
        who.author.name = whole;
    }
    if who.author.name.is_empty() {
        return;
    }

    // `department`, `organization`, `location` side by side make one address.
    if !parts.is_empty() {
        let simple = |d: &Data| matches!(d, Data::Text(_));
        for (key, value) in std::mem::take(&mut places) {
            if simple(&value) && people.find(&value.plain()).is_none() {
                parts.push((key, value));
            } else {
                places.push((key, value));
            }
        }
        // `address: "Department of X, University of Y"` is all there is.
        let line = Data::Map(parts.clone()).plain();
        let affiliation = if parts.len() == 1 {
            Some(words::affiliation(&line))
        } else {
            one_affiliation(people, Data::Map(parts))
        };
        if let Some(a) = affiliation {
            let a = people.affiliation(a, Vec::new());
            who.author.affiliations.push(a);
        }
    }
    for (_, value) in places {
        for a in resolve(people, value, &mut who) {
            if !who.author.affiliations.contains(&a) {
                who.author.affiliations.push(a);
            }
        }
    }
    people.persons.push(who);
}

/// Lines that each end with their country are as many addresses.
fn are_addresses(lines: &[String]) -> bool {
    let end = |l: &String| l.rsplit_once(", ").map(|(_, c)| c.trim().to_lowercase());
    let ends: Vec<Option<String>> = lines.iter().map(end).collect();
    let country = |l: &String| super::tags::ends_in_country(l);
    lines.len() > 1
        && ends.iter().all(Option::is_some)
        && (lines.iter().all(country) || ends.iter().all(|e| *e == ends[0]))
}

/// `("a", "corr")`: a word among the keys of places.
fn says_contact(data: &Data) -> bool {
    let words = ["cor", "corr", "corresponding", "contact"];
    matches!(data, Data::Text(_)) && words.contains(&data.plain().as_str())
}

/// Whether a value holds nothing but keys of the affiliation table.
fn is_known(people: &People, data: &Data) -> bool {
    match data {
        Data::Num(n) => people.find(&n.to_string()).is_some(),
        Data::Text(_) => {
            let line = data.plain();
            let mut marks = line
                .split([',', '，', '、', ';', ' '])
                .filter(|m| !m.is_empty())
                .peekable();
            marks.peek().is_some() && marks.all(|m| people.find(m).is_some())
        }
        Data::List(items) => {
            let known = |i: &Data| is_known(people, i);
            items.iter().any(known) && items.iter().all(|i| known(i) || says_contact(i))
        }
        _ => false,
    }
}

/// The affiliations that an author's entry means: numbers, keys, text or
/// whole records.
fn resolve(people: &mut People, data: Data, who: &mut Person) -> Vec<usize> {
    match data {
        Data::None | Data::Bool(_) | Data::Date(_) => Vec::new(),
        Data::Num(n) => {
            let known = people.find(&n.to_string());
            known.into_iter().collect()
        }
        Data::Map(fields) => {
            let mails: Vec<String> = fields
                .iter()
                .filter(|(key, _)| words::role(key) == Some(Role::Email))
                .flat_map(|(_, value)| words::emails(&value.plain()).0)
                .collect();
            // A group address of the institute belongs to its members.
            if who.author.email.is_none() {
                let mut one = People {
                    persons: vec![who.clone()],
                    ..Default::default()
                };
                let single = mails.len() == 1;
                let left = one.mails(mails, None);
                if left.is_empty() || !single {
                    who.author.email = one.persons.remove(0).author.email;
                }
            }
            one_affiliation(people, Data::Map(fields))
                .map(|a| people.affiliation(a, Vec::new()))
                .into_iter()
                .collect()
        }
        Data::List(items) => {
            let known = |people: &People, d: &Data| {
                matches!(d, Data::Num(_) | Data::Map(_) | Data::List(_))
                    || people.find(&d.plain()).is_some()
            };
            let texts = items.iter().filter(|d| !known(people, d)).count();
            // Several organisations, or the lines of one address?
            let lines: Vec<String> = items.iter().map(Data::plain).collect();
            let several = texts < 2
                || lines.iter().all(|l| words::is_place(l))
                    && !(words::is_unit_only(&lines[0]) && !words::is_unit_only(&lines[1]));
            if several {
                items
                    .into_iter()
                    .flat_map(|item| resolve(people, item, who))
                    .collect()
            } else {
                one_affiliation(people, Data::List(items))
                    .map(|a| people.affiliation(a, Vec::new()))
                    .into_iter()
                    .collect()
            }
        }
        Data::Text(body) => {
            let line = squeeze(&plain(&body));
            if let Some(i) = people.find(&line) {
                return vec![i];
            }
            if says_contact(&Data::Text(body.clone())) {
                who.author.corresponding = true;
                return Vec::new();
            }
            // `1,2` or `inst1, inst2`.
            let marks: Vec<String> = line
                .split([',', '，', '、', ';', ' '])
                .map(str::trim)
                .filter(|m| !m.is_empty())
                .map(str::to_string)
                .collect();
            let known: Vec<usize> = marks.iter().filter_map(|m| people.find(m)).collect();
            if known.len() == marks.len() {
                return known;
            }
            if marks
                .iter()
                .all(|m| people.find(m).is_some() || people::is_symbol(m))
            {
                who.marks
                    .extend(marks.into_iter().filter(|m| people::is_symbol(m)));
                return known;
            }
            // `a,1`: a place, and the number of a note.
            let short = |m: &String| m.trim_end_matches(')').chars().count() <= 2;
            if marks.len() > known.len() && !known.is_empty() && marks.iter().all(short) {
                let others = marks.into_iter().filter(|m| people.find(m).is_none());
                who.marks.extend(others);
                return known;
            }
            // `1☯*`, or `delta-kran` for two keys.
            let marks = people::marks_of(&line.replace("\\bigstar", "★").replace("\\star", "*"));
            let fits = |m: &String| people.find(m).is_some() || people::is_symbol(m);
            if marks.iter().all(fits) {
                let known = marks.iter().filter_map(|m| people.find(m)).collect();
                who.marks
                    .extend(marks.into_iter().filter(|m| people::is_symbol(m)));
                return known;
            }
            let keys: Vec<Option<usize>> = line
                .split(['-', '+', '/', '&', '_'])
                .map(|m| people.find(m))
                .collect();
            if keys.len() > 1 && keys.iter().all(Option::is_some) {
                return keys.into_iter().flatten().collect();
            }
            let (mails, rest) = words::emails(&line);
            if who.author.email.is_none() {
                who.author.email = mails.into_iter().next();
            }
            if squeeze(&rest).is_empty() || line.chars().all(|c| c.is_ascii_digit()) {
                return Vec::new();
            }
            let lines: Vec<String> = text::split(&body, &|_| false, true)
                .iter()
                .map(|l| squeeze(&plain(l)).trim_end_matches(',').to_string())
                .filter(|l| !l.is_empty())
                .collect();
            if are_addresses(&lines) {
                let lines = lines.iter().map(|l| words::emails(l).1);
                return lines
                    .map(|l| people.affiliation(words::affiliation(&l), Vec::new()))
                    .collect();
            }
            // Lines of one address.
            let (_, rest) = words::emails(&lines.join(", "));
            vec![people.affiliation(words::affiliation(&rest), Vec::new())]
        }
    }
}

/// `We thank … Authors: Ann Bee, North College (ann@x.org) & Cid Dee, South
/// College.` in the note of one of them tells where all of them work.
fn everybody(people: &mut People) {
    if people.persons.len() < 2 {
        return;
    }
    for at in 0..people.persons.len() {
        let said = people.persons[at].author.note.as_ref();
        let said = said.map(|n| squeeze(&plain(n))).unwrap_or_default();
        let mut names: Vec<(usize, usize, usize)> = Vec::new();
        for (i, person) in people.persons.iter().enumerate() {
            let name = person.author.name.split([',', '(']).next();
            let name = squeeze(name.unwrap_or_default());
            let found = said.rfind(&name).filter(|_| name.contains(' '));
            names.extend(found.map(|at| (at, at + name.len(), i)));
        }
        names.sort_unstable();
        if names.len() < people.persons.len() {
            continue;
        }
        // Nothing but `Authors:` stands between the last sentence and them.
        let before = said[..names[0].0].trim_end();
        let label = before.strip_suffix(':').map(|b| {
            let from = b.rfind(['.', ';']).map_or(0, |i| i + 1);
            (from, b[from..].split_whitespace().count())
        });
        let cut = match label {
            Some((from, 1..=3)) => from,
            None if before.is_empty() || before.ends_with(['.', ';']) => before.len(),
            _ => continue,
        };
        let ends = names.iter().skip(1).map(|n| n.0).chain([said.len()]);
        let parts: Vec<(usize, Vec<String>, String)> = names
            .iter()
            .zip(ends)
            .map(|(&(_, from, who), to)| {
                let (mails, rest) = words::emails(&said[from..to]);
                let rest = super::page::without_empty(&rest);
                let rest = rest.trim_matches(|c: char| {
                    c.is_whitespace() || matches!(c, ',' | ';' | '&' | '.' | ':' | '–' | '—')
                });
                let rest = rest.strip_suffix(" and").unwrap_or(rest);
                (who, mails, rest.trim_end_matches([',', ' ']).to_string())
            })
            .collect();
        let whole = |(_, mails, rest): &(usize, Vec<String>, String)| {
            mails.len() < 2 && words::is_place(rest) && words::sentences(rest).len() == 1
        };
        if !parts.iter().all(whole) {
            continue;
        }
        for (who, mails, rest) in parts {
            let place = people.affiliation(words::affiliation(&rest), Vec::new());
            let author = &mut people.persons[who].author;
            if !author.affiliations.contains(&place) {
                author.affiliations.push(place);
            }
            author.email = author.email.take().or(mails.into_iter().next());
        }
        let left = said[..cut].trim();
        let note = &mut people.persons[at].author.note;
        *note = (!left.is_empty()).then(|| vec![Inline::Text(left.to_string())]);
        return;
    }
}

/// Reads what the notes behind the names say.
pub fn notes(people: &mut People) {
    everybody(people);
    for i in 0..people.persons.len() {
        for mark in people.persons[i].marks.clone() {
            if mark == "✉" {
                people.persons[i].author.corresponding = true;
            }
        }
        people.share_mails(i);
        // `Ann Bee holds the chair of …; Cid Dee is a fellow. We thank …`
        let said = people.persons[i].author.note.as_ref();
        let said = said.map(|n| squeeze(&plain(n))).unwrap_or_default();
        let about = |p: &people::Person| {
            said.contains(squeeze(&p.author.name).as_str())
                || said.contains(words::without_title(
                    p.author.name.split(", ").next().unwrap_or_default(),
                ))
        };
        if text::count(&said) > 12 && people.persons.iter().filter(|p| about(p)).count() > 1 {
            people.notes.extend(people.persons[i].author.note.take());
            continue;
        }
        let mut found = Vec::new();
        people::read_note(&mut people.persons[i], &mut found);
        for (affiliation, _) in found {
            let whole = people::describe(&affiliation);
            if let Some(place) = words::of_all(&whole) {
                let a = people.affiliation(words::affiliation(place), Vec::new());
                for person in &mut people.persons {
                    if !person.author.affiliations.contains(&a) {
                        person.author.affiliations.push(a);
                    }
                }
                continue;
            }
            let line = super::layout::letters(&people::describe(&affiliation));
            let given = people.persons[i].author.affiliations.iter().any(|&a| {
                super::layout::letters(&people::describe(&people.affiliations[a])) == line
            });
            if !given {
                let a = people.affiliation(affiliation, Vec::new());
                people.persons[i].author.affiliations.push(a);
            }
        }
    }
    lodge(people);
}

/// What stands in the note of somebody without a place is the place, if it
/// looks like one.
fn lodge(people: &mut People) {
    if !people.groups.is_empty() || !people.affiliations.is_empty() && people.persons.is_empty() {
        return;
    }
    let note = |p: &people::Person| {
        let free = p.author.affiliations.is_empty() && p.marks.iter().all(|m| people::is_symbol(m));
        let line = p
            .author
            .note
            .as_ref()
            .filter(|_| free)
            .map(|n| squeeze(&plain(n)));
        line
    };
    let mut found: Vec<Option<String>> = people.persons.iter().map(note).collect();
    // `Huttenet` alone says it only beside the places of others.
    let homes = people
        .persons
        .iter()
        .any(|p| !p.author.affiliations.is_empty());
    let homes = homes || found.iter().flatten().any(|l| words::is_lodging(l));
    for line in &mut found {
        let word = |l: &&mut String| homes && words::is_one_name(l);
        if line
            .as_mut()
            .is_some_and(|l| words::is_vita(l) || !words::is_lodging(l) && !word(&l))
        {
            *line = None;
        }
    }
    for (at, line) in found.into_iter().enumerate() {
        if let Some(line) = line {
            let line = line.trim_end_matches('.');
            let a = people.affiliation(words::affiliation(line), Vec::new());
            people.persons[at].author.affiliations.push(a);
            people.persons[at].author.note = None;
        }
    }
}

/// `corresponding-author: "Jane Doe"`, `"jane@x.org"` or a record.
fn correspondence(people: &mut People, data: Data, open: &mut Vec<String>) {
    if data.is_empty() {
        return;
    }
    let line = data.plain();
    let folded = text::fold(&line);
    let (mails, _) = words::emails(&line);
    let mut hit = false;
    for person in &mut people.persons {
        let named = folded.contains(&text::fold(&person.author.name));
        let mailed = person
            .author
            .email
            .as_ref()
            .is_some_and(|m| mails.contains(m));
        if named || mailed {
            person.author.corresponding = true;
            hit = true;
            if named && person.author.email.is_none() {
                person.author.email = mails.first().cloned();
            }
        }
    }
    if !hit {
        open.extend(people.mails(mails, None));
        if open.is_empty() {
            if let Some(person) = people.persons.iter_mut().find(|p| {
                p.author
                    .email
                    .as_ref()
                    .is_some_and(|m| line.contains(m.as_str()))
            }) {
                person.author.corresponding = true;
            }
        }
    }
}
