//! The whole title page at once. [`tags::read`] weighs every line and the one
//! before it, so it cannot see that a title ends in a colon, that the names
//! are elsewhere, or that an address holds the name of an author. Here whole
//! readings are compared: the best one explains all lines together, and a line
//! changes its role only if the page as a whole reads clearly better.

use super::kinds;
use super::page::Item;
use super::reader::Known;
use super::tags::{self, Look, Tag};
use super::text::tokens;
use super::{people, words};

/// The roles that a line may change into. What has a word of its own, a mark
/// or an e-mail is told by that and not weighed again.
const ROLES: &[Tag] = &[
    Tag::Title,
    Tag::Subtitle,
    Tag::Names,
    Tag::Place,
    Tag::Label,
];

/// By how much a reading must be better than the one it replaces.
const MARGIN: f64 = 2.0;

/// What each line says by itself, whatever its role.
struct Line {
    /// The people it would name, in small letters
    persons: Vec<String>,
    /// All of them look like people: 1; none: 0
    person: f64,
    /// Its words say that it is an organisation or an address.
    house: bool,
    /// `Grupo de Óptica, Universidad …`: not even the first part is a person.
    headless: bool,
    /// Words that only a title or a sentence has between others
    link: bool,
    /// `WP 17`, `No. 3`: something with a number
    counted: bool,
    /// Papers, reports or a series
    series: bool,
    /// Nothing about it may change.
    fixed: bool,
    words: Vec<String>,
}

struct Page<'a> {
    items: &'a [Item],
    looks: &'a [Look],
    known: &'a Known,
    sure: Option<std::ops::Range<usize>>,
    above: bool,
    lines: Vec<Line>,
}

fn is_house(text: &str) -> bool {
    // `Grupo de Óptica, Universidad de Lorne`
    const TEAMS: &[&str] = &[
        "group",
        "team",
        "section",
        "network",
        "consortium",
        "grupo",
        "groupe",
        "gruppe",
        "gruppo",
        "groep",
        "equipo",
        "équipe",
        "sección",
        "seção",
        "sezione",
        "sektion",
        "abteilung",
        "arbeitsgruppe",
        "forschungsgruppe",
        "forskergruppe",
        "zespół",
        "skupina",
        "группа",
    ];
    let first = tokens(text).into_iter().next().unwrap_or_default();
    TEAMS.contains(&first.as_str())
        || words::is_place(text)
        || words::is_unit(text)
        || words::is_house(text)
        || words::is_firm(text)
        || words::is_group(text)
}

/// The words with one space between them, in small letters.
fn spaced(text: &str) -> String {
    tokens(text).join(" ")
}

/// `By Ann Bee`, `von Ann Bee`
fn says_by(text: &str) -> bool {
    let first = text.split_whitespace().next().unwrap_or_default();
    let first = first.trim_end_matches(':').to_lowercase();
    [
        "by", "von", "par", "por", "di", "door", "av", "af", "przez", "od",
    ]
    .contains(&first.as_str())
}

fn line(item: &Item, look: &Look) -> Line {
    let text = look.text.trim();
    let all = item.line().map(|l| people::persons(&l.body));
    let all = all.unwrap_or_default();
    let name = |p: &people::Person| {
        let name = p.author.name.split([',', '(']).next().unwrap_or_default();
        name.trim().to_string()
    };
    let one = |p: &people::Person| {
        let name = name(p);
        // `Tarn Papers in Hydrology`: no name of a person has such a word.
        const NONE: &[&str] = &[
            "in", "of", "for", "on", "and", "the", "im", "für", "dans", "sur",
        ];
        if name.split(' ').any(|w| NONE.contains(&w)) {
            return 0.0;
        }
        let bare = words::without_title(&name);
        let several = bare.contains(' ') && bare.split(' ').count() <= 5;
        match words::is_name(bare) && !is_house(&name) {
            true if several && words::is_given(bare) => 1.2,
            true if several => 1.0,
            true => 0.4,
            false => 0.0,
        }
    };
    let sum: f64 = all.iter().map(one).sum();
    let person = match all.is_empty() {
        true => 0.0,
        false => sum / all.len() as f64,
    };
    let headless = is_house(text) && all.first().is_none_or(|p| one(p) < 0.9);
    let small = |w: &str| {
        const LINK: &[&str] = &[
            "is", "are", "was", "how", "why", "what", "when", "who", "their", "its", "between",
            "under", "from", "with", "without", "through", "against", "after", "before", "beyond",
            "into", "über", "zwischen", "ihre", "wie", "warum", "entre", "comment", "pourquoi",
            "chez", "dans", "sobre", "cómo", "como", "tra", "tussen",
        ];
        LINK.contains(&w)
    };
    let list = tokens(text);
    let link = list.iter().skip(1).any(|w| small(w)) && !look.with && !look.byline;
    let numbers = list.windows(2).any(|w| {
        matches!(
            w[0].as_str(),
            "no" | "nr"
                | "wp"
                | "dp"
                | "vol"
                | "n"
                | "nº"
                | "№"
                | "paper"
                | "heft"
                | "issue"
                | "band"
                | "bd"
                | "tome"
                | "nummer"
                | "numero"
                | "número"
                | "zeszyt"
                | "report"
        ) && w[1].starts_with(|c: char| c.is_ascii_digit())
    });
    // `Discussion Papers of the Tarn Centre, No. 31`
    const SERIES: &[&str] = &[
        "papers",
        "series",
        "preprints",
        "reports",
        "hefte",
        "schriften",
        "mitteilungen",
        "berichte",
        "quarterly",
        "bulletin",
        "schriftenreihe",
        "cahiers",
        "cuadernos",
        "quaderni",
        "cadernos",
        "skrifter",
        "zeszyty",
        "sešity",
        "труды",
    ];
    let series = list.iter().any(|w| SERIES.contains(&w.as_str()));
    let fixed = item.line().is_none_or(|l| l.heading.is_some())
        || look.lead.is_some()
        || look.head.is_some()
        || look.mark.is_some()
        || look.marked
        || look.mail
        || look.orcid
        || look.anonymous
        || look.byline && (says_by(text) || person > 1.0)
        || look.signed
        || look.known_names
        || words::is_led(text)
        || look.with
        || look.long
        || look.prose
        || look.thanks
        || look.licence
        || look.epigraph
        || look.dedication
        || look.date
        || look.section
        || look.running
        || item.row.is_some()
        || text.is_empty();
    Line {
        persons: all.iter().map(|p| spaced(&name(p))).collect(),
        person,
        house: is_house(text) || look.country || look.street || look.post,
        headless,
        link,
        counted: numbers,
        series,
        fixed,
        words: list.into_iter().filter(|w| w.chars().count() > 3).collect(),
    }
}

impl Page<'_> {
    /// How well a reading explains the page: line by line, and as a whole.
    fn score(&self, tags: &[Tag]) -> f64 {
        let lines = tags::score(
            self.items,
            self.looks,
            self.known,
            self.sure.as_ref(),
            self.above,
            tags,
        );
        lines - self.faults(tags)
    }

    fn same_par(&self, a: usize, b: usize) -> bool {
        self.items[a].par == self.items[b].par && self.items[a].cell == self.items[b].cell
    }

    fn alike(&self, a: usize, b: usize) -> bool {
        let italic = |i: usize| tags::line_italic(&self.items[i]);
        tags::alike(&self.items[a], &self.items[b]) && italic(a) == italic(b)
    }

    /// What a reading leaves unexplained.
    fn faults(&self, tags: &[Tag]) -> f64 {
        let mut sum = 0.0;
        let titled: Vec<&String> = (0..tags.len())
            .filter(|&i| matches!(tags[i], Tag::Title | Tag::Subtitle))
            .flat_map(|i| &self.lines[i].words)
            .collect();
        let with = |t: Tag| (0..tags.len()).filter(move |&i| tags[i] == t);
        let named: Vec<usize> = with(Tag::Names).collect();
        let title: Vec<usize> = with(Tag::Title).collect();
        let first = title.first().copied();
        let next = |i: usize| (i + 1..tags.len()).find(|&n| self.items[n].line().is_some());
        // A title that is not at its end
        if let Some(n) = title.last().copied().and_then(next) {
            let last = title[title.len() - 1];
            let on = matches!(tags[n], Tag::Title | Tag::Subtitle);
            if !on && is_open(&self.looks[last].text) {
                sum += 7.0;
            }
        }
        for i in 0..tags.len() {
            let Some(n) = next(i) else { continue };
            let (a, b) = (tags[i], tags[n]);
            if a == b || !self.same_par(i, n) || !self.alike(i, n) {
                continue;
            }
            // One paragraph in one look is the title, or an address.
            let elsewhere = named
                .iter()
                .any(|&o| o != i && o != n && !self.same_par(o, i));
            let pair = |x: Tag, y: Tag| (a, b) == (x, y) || (a, b) == (y, x);
            let weak = self.lines[n].person < 1.0;
            let title = weak
                && (a == Tag::Title && b != Tag::Subtitle
                    || matches!(a, Tag::Label | Tag::Subtitle) && b == Tag::Names);
            if title && elsewhere {
                sum += 5.0;
            }
            let bare = |i: usize| !self.lines[i].counted && self.lines[i].person < 1.2;
            let street = pair(Tag::Label, Tag::Place) || pair(Tag::Subtitle, Tag::Place);
            if street && bare(i) && bare(n) {
                sum += 3.0;
            }
        }
        // People, and how sure one can be of them
        let strength = |i: usize| self.lines[i].person;
        let known: Vec<&String> = named.iter().flat_map(|&i| &self.lines[i].persons).collect();
        let strongest = named.iter().copied().map(strength).fold(0.0, f64::max);
        let weakest = named
            .iter()
            .copied()
            .filter(|&i| !self.lines[i].fixed)
            .map(strength)
            .fold(f64::INFINITY, f64::min);
        for i in 0..tags.len() {
            let line = &self.lines[i];
            let people = line.person >= 1.0 && !line.house && !line.link;
            let several = line.persons.len() > 1;
            // Two words of the title in a name or in an address
            let shared = line.words.iter().filter(|w| titled.contains(w)).count();
            let own = matches!(tags[i], Tag::Names | Tag::Place) && !line.fixed;
            if own && !line.house && shared > 1 {
                // The title once more, or some of its words
                sum += match shared == line.words.len() {
                    true => 12.0,
                    false => 3.0,
                };
            }
            match tags[i] {
                Tag::Names if !line.fixed => {
                    // A house among people, words of a sentence, a number
                    if line.headless && named.len() > 1 {
                        sum += 9.0;
                    }
                    if line.link {
                        sum += 4.0;
                    }
                    // `Notation and Conventions`, where others are people
                    if line.person < 0.5 && strongest >= 1.0 && !line.house {
                        sum += 6.0;
                    }
                    if line.series {
                        sum += 12.0;
                    }
                    let digit = |p: &String| p.contains(|c: char| c.is_ascii_digit());
                    if line.counted || line.persons.iter().any(digit) {
                        sum += 4.0;
                    }
                    let ones = line.persons.iter().filter(|p| !p.contains(' ')).count();
                    if line.persons.len() > 2 && ones > 0 && ones < line.persons.len() {
                        sum += 2.5;
                    }
                }
                Tag::Place => {
                    // `Philippa Rook` where an address could stand
                    if people && weakest < line.person {
                        sum += 4.0;
                    }
                    let holds = |p: &&&String| {
                        p.contains(' ') && spaced(&self.looks[i].text).contains(p.as_str())
                    };
                    if !self.looks[i].with && known.iter().any(|p| holds(&p)) {
                        sum += 5.0;
                    }
                    // `Notation and Conventions`
                    let joint = self.looks[i].text.contains(" and ");
                    if joint && !line.house {
                        sum += 3.0;
                    }
                    if line.counted {
                        sum += 4.0;
                    }
                    if line.series {
                        sum += 6.0;
                    }
                    if people && several {
                        sum += 4.0;
                    }
                    if kinds::is_other_title(self.items, self.looks, tags, i) {
                        sum += 10.0;
                    }
                }
                // A person in the middle of a title
                Tag::Title if people && line.person > 1.0 && title.len() > 1 => sum += 8.0,
                Tag::Title
                    if first.is_some_and(|f| f < i && self.items[f].par != self.items[i].par)
                        && people =>
                {
                    sum += 8.0;
                }
                // Somebody whom the reading leaves out, while it has weaker names
                Tag::Subtitle | Tag::Label if people && first.is_some_and(|f| i != f) => {
                    if several && !self.looks[i].old {
                        sum += 4.0;
                    }
                    if several && weakest < line.person {
                        sum += 4.0;
                    }
                }
                _ => {}
            }
        }
        if named.is_empty() && first.is_some() {
            sum += 3.0;
            // `The Eelmouth Sluice Collective` over an address
            let group = |i: usize| words::is_group(&self.looks[i].text);
            if with(Tag::Subtitle).any(group) && with(Tag::Place).next().is_some() {
                sum += 8.0;
            }
        }
        if first.is_none() {
            sum += 20.0;
        }
        sum + self.listed_twice(tags, &named)
    }

    /// A cover with a publisher, and the same people again below, each over an
    /// address: then the first address is none of theirs.
    fn listed_twice(&self, tags: &[Tag], named: &[usize]) -> f64 {
        let near = |i: usize, n: usize| {
            self.items[n].cell == self.items[i].cell
                && (self.items[n].cell.is_some() || self.items[n].par <= self.items[i].par + 1)
        };
        let place = |i: usize| {
            (i + 1..tags.len())
                .take_while(|&n| near(i, n) && tags[n] != Tag::Names)
                // By its own words: no reading gets better by hiding it.
                .find(|&n| tags[n] == Tag::Place || self.lines[n].house)
        };
        let own: Vec<usize> = named
            .iter()
            .copied()
            .filter(|&i| self.lines[i].persons.len() == 1 && place(i).is_some())
            .collect();
        let again = |p: &String, from: usize| {
            own.iter()
                .any(|&i| i > from && self.lines[i].persons.contains(p))
        };
        let mut sum = 0.0;
        for (i, tag) in tags.iter().enumerate() {
            if *tag != Tag::Place {
                continue;
            }
            let above: Vec<&String> = named
                .iter()
                .filter(|&&n| n < i && self.lines[n].person >= 1.0)
                .flat_map(|&n| &self.lines[n].persons)
                .collect();
            if !above.is_empty() && above.iter().all(|p| p.contains(' ') && again(p, i)) {
                sum += 10.0;
            }
        }
        sum
    }
}

/// Whether a title cannot end here.
fn is_open(text: &str) -> bool {
    let text = text.trim_end();
    let last = text.split_whitespace().last().unwrap_or_default();
    let small = last.starts_with(char::is_lowercase) && super::proof::is_small_word(last)
        || last.chars().count() > 1
            && !last.chars().any(char::is_lowercase)
            && super::proof::is_small_word(&last.to_lowercase());
    text.ends_with([':', ',', '–', '—', '-', '：']) || small
}

/// Looks for the reading that explains the page best, from the one that was
/// found line by line.
pub fn read(
    items: &[Item],
    looks: &[Look],
    known: &Known,
    sure: Option<std::ops::Range<usize>>,
    above: bool,
    tags: &mut [Tag],
) {
    let lines: Vec<Line> = items.iter().zip(looks).map(|(i, l)| line(i, l)).collect();
    let page = Page {
        items,
        looks,
        known,
        sure,
        above,
        lines,
    };
    let block = |t: Tag| ROLES.contains(&t) || matches!(t, Tag::Note | Tag::Date);
    let end = tags.iter().position(|t| !block(*t)).unwrap_or(tags.len());
    if end > 60 || !tags[..end].contains(&Tag::Title) {
        return;
    }
    let told = |i: usize| page.sure.as_ref().is_some_and(|r| r.contains(&i));
    let free = |i: usize, t: &[Tag]| {
        !page.lines[i].fixed && !told(i) && (ROLES.contains(&t[i]) || t[i] == Tag::Note)
    };
    let mut now = page.score(tags);
    if std::env::var("BYETEX_TAGS").is_ok() {
        eprintln!("cell-judge {now} {:?}", &tags[..end]);
    } //DBG
    for _ in 0..12 {
        // One line, or all of a paragraph that have the same role, or two
        // neighbours that change places
        let mut best: Option<(f64, Vec<Tag>)> = None;
        let mut weigh = |new: Vec<Tag>| {
            let score = page.score(&new);
            if score > now + MARGIN && best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, new));
            }
        };
        for i in 0..end {
            if !free(i, tags) {
                continue;
            }
            let run = (i..end)
                .take_while(|&n| page.same_par(i, n) && tags[n] == tags[i])
                .count();
            for &role in ROLES.iter().filter(|r| **r != tags[i]) {
                let mut one = tags.to_vec();
                one[i] = role;
                for &other in ROLES {
                    let next = (i + 1..end).find(|&n| items[n].line().is_some());
                    if let Some(n) = next.filter(|&n| free(n, tags) && tags[n] != other) {
                        let mut two = one.clone();
                        two[n] = other;
                        weigh(two);
                    }
                }
                if run > 1 {
                    let mut all = tags.to_vec();
                    all[i..i + run].fill(role);
                    weigh(all);
                }
                weigh(one);
            }
        }
        let Some((score, new)) = best else { break };
        if std::env::var("BYETEX_TAGS").is_ok() {
            eprintln!(
                "cell-judge {score} faults {} {:?}",
                page.faults(&new),
                &new[..end]
            );
        } //DBG
        now = score;
        tags.copy_from_slice(&new);
    }
}
