//! Does the reading fit the page? Title pages come in forms that nobody has
//! thought of. Where what was read cannot be all of what the page says, or the
//! page says something else, the author is told once, with the line.

use super::guard::{behind, notes, parted, without_numbers_of_notes, Said};
use super::layout::{letters, Layout};
use super::proof::has_link;
use super::text::{plain, squeeze, tokens};
use super::{people, words};
use crate::ir;

/// What is wrong and the line that shows it.
type Doubt = Option<(String, String)>;

/// The one warning for the author, if there is a reason for it.
pub fn warning(front: &ir::Front, layout: &Layout, marks: &[Vec<String>]) -> Option<String> {
    if front.anonymous || front.authors.is_empty() {
        return None;
    }
    let page = Page::new(front, layout, marks);
    let (what, line) = page
        .stray_names()
        .or_else(|| page.not_a_person())
        .or_else(|| page.not_a_place())
        .or_else(|| page.homeless())
        .or_else(|| page.half_a_place())
        .or_else(|| page.other_marks())
        .or_else(|| page.open_marks())
        .or_else(|| page.all_everywhere())
        .or_else(|| page.far_away())
        .or_else(|| page.nobodys())
        .or_else(|| page.mail_of_another())?;
    let line = squeeze(&line);
    let short: String = line.chars().take(90).collect();
    let dots = if short.len() < line.len() { "…" } else { "" };
    Some(format!(
        "Check the authors: could not tell {what}: “{}{dots}”.",
        short.trim_end()
    ))
}

struct Page<'a> {
    front: &'a ir::Front,
    layout: &'a Layout,
    places: Vec<String>,
    /// The marks behind each name, and what stands behind a mark.
    carried: Vec<Vec<String>>,
    said: Vec<Said>,
}

/// Whether anything in a line says that somebody works or lives there.
fn has_place(text: &str) -> bool {
    words::is_place(text)
        || words::is_firm(text)
        || words::is_house(text)
        || words::is_street(text)
        || words::is_independent(text)
        || super::tags::ends_in_country(text)
        || people::is_town(text)
}

/// `Discussion Papers of the Tarn Centre, No. 31`, `Essay Prize`
fn is_series(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "papers",
        "series",
        "prize",
        "award",
        "lecture",
        "schriften",
        "cahiers",
        "quaderni",
        "cuadernos",
        "reihe",
        "volume",
        "report",
        "issn",
        "isbn",
        "doi",
    ];
    let own = tokens(text);
    let number = own.windows(2).any(|w| {
        matches!(
            w[0].as_str(),
            "no" | "nr" | "vol" | "report" | "paper" | "heft"
        ) && w[1].bytes().all(|b| b.is_ascii_digit())
    });
    number || own.iter().any(|w| WORDS.contains(&w.as_str()))
}

/// `Department of Riveting`, `Aeroelasticity Branch`: nobody knows of what.
fn is_part(text: &str) -> bool {
    const FIRST: &[&str] = &[
        "depart", "dept", "dépar", "facult", "fakult", "facul", "divis", "abteil", "lehrst",
        "chair",
    ];
    let own = tokens(text);
    let first = own
        .first()
        .is_some_and(|w| FIRST.iter().any(|f| w.starts_with(f)));
    let last = own
        .last()
        .is_some_and(|w| matches!(w.as_str(), "branch" | "division" | "section"));
    // `Departamento de Geografia da UFVE`
    let short = |w: &str| w.chars().count() > 2 && w.chars().all(char::is_uppercase);
    words::is_unit_only(text)
        && (first || last)
        && !text.split(' ').any(short)
        && !words::is_firm(text)
}

/// A full name with at least two words.
fn is_person(text: &str) -> bool {
    words::is_name(text) && text.contains(' ') && !has_place(text)
}

fn is_number(mark: &str) -> bool {
    mark.chars().all(|c| c.is_ascii_alphanumeric())
}

impl<'a> Page<'a> {
    fn new(front: &'a ir::Front, layout: &'a Layout, marks: &[Vec<String>]) -> Self {
        let all = front.authors.iter().map(|a| behind(layout, &a.name));
        let mut carried: Vec<Vec<String>> = all.map(Option::unwrap_or_default).collect();
        without_numbers_of_notes(&mut carried, marks);
        let said = parted(notes(layout).0, &carried);
        Self {
            front,
            layout,
            places: front.affiliations.iter().map(people::describe).collect(),
            carried,
            said,
        }
    }

    /// All words of the places and the notes
    fn fields(&self) -> Vec<String> {
        let notes = self.front.authors.iter().filter_map(|a| a.note.as_ref());
        let notes = self.front.thanks.iter().chain(notes).map(|n| plain(n));
        let all = notes.chain(self.places.iter().cloned());
        all.flat_map(|t| tokens(&t)).collect()
    }

    /// The line of the page that has these words, or the words.
    fn line(&self, text: &str) -> String {
        let start: Vec<char> = letters(text).into_iter().take(24).collect();
        let start: String = start.into_iter().collect();
        let has = |l: &String| {
            let l: String = letters(l).into_iter().collect();
            !start.is_empty() && l.contains(&start)
        };
        self.layout
            .lines()
            .into_iter()
            .find(has)
            .unwrap_or_else(|| text.to_string())
    }

    /// `Cid Dee and Eva Fox, Faculty of Business`: names in an address, in the
    /// subtitle or in a line that no field took.
    fn stray_names(&self) -> Doubt {
        for place in &self.places {
            let known = |a: &ir::Author| {
                a.name.contains(' ') && a.name.len() > 6 && place.contains(a.name.as_str())
            };
            let named = self.front.authors.iter().any(known)
                || words::says_with(place)
                || [" are with ", " is with "]
                    .iter()
                    .any(|w| place.contains(w));
            let first = place.split(", ").next().unwrap_or(place);
            let pair = [" and ", " & ", " und ", " et ", " y ", " e "]
                .iter()
                .find_map(|w| first.split_once(w));
            let pair = pair.is_some_and(|(a, b)| is_person(a) && is_person(b));
            if named || pair {
                return Some((
                    "whether this is a place or also names people".into(),
                    self.line(place),
                ));
            }
        }
        // `M. Troadec est à l'Université de Mérac`
        let short = |a: &ir::Author| {
            let mut words = a.name.split(' ');
            let first = words.next().and_then(|w| w.chars().next());
            let last = words.next_back().filter(|w| w.chars().count() > 3);
            first.zip(last).map(|(f, l)| format!("{f}. {l}"))
        };
        let shorts: Vec<String> = self.front.authors.iter().filter_map(short).collect();
        if let Some(place) = self
            .places
            .iter()
            .find(|p| shorts.iter().any(|s| p.contains(s)))
        {
            return Some((
                "whether this is a place or also names people".into(),
                self.line(place),
            ));
        }
        // Names that only a comment holds
        let told = self.front.asides.iter().find(|line| {
            let list = people::persons(&[ir::Inline::Text((*line).clone())]);
            let new = |p: &people::Person| {
                let name = &p.author.name;
                is_person(name)
                    && !self
                        .front
                        .authors
                        .iter()
                        .any(|a| words::mentions(name, &a.name))
            };
            !list.is_empty()
                && tokens(line).len() <= 4 * list.len()
                && !has_link(line)
                && !words::is_led(line)
                && list.iter().all(new)
                && (list.iter())
                    .all(|p| p.author.name.split(' ').next().is_some_and(words::is_given))
        });
        if let Some(line) = told {
            return Some(("whether these are authors".into(), line.clone()));
        }
        // `Museum of Nets, Maëlle Troadec, Lorne College`
        let given = |p: &str| {
            is_person(p) && !has_link(p) && p.split(' ').next().is_some_and(words::is_given)
        };
        let inside = |p: &&String| p.split([',', ';']).map(str::trim).any(given);
        if let Some(place) = self.places.iter().find(inside) {
            return Some((
                "whether this is a place or also names people".into(),
                self.line(place),
            ));
        }
        let title = plain(&self.front.title);
        if title.trim_end().ends_with(':') && self.front.subtitle.is_empty() {
            return Some(("where the title ends".into(), title));
        }
        let sub = plain(&self.front.subtitle).replace("\\cdot", "·");
        let sub = sub.replace(['$', '\\'], "");
        // `Íñigo Arrieta · Nayra Quispe · Concepción Núñez`
        let apart: Vec<&str> = sub
            .split([',', ';', '·', '•', '|'])
            .map(str::trim)
            .collect();
        let short = |p: &&str| (2..5).contains(&p.split(' ').count()) && !has_link(p);
        let named = apart.iter().filter(|p| is_person(p)).count();
        if apart.len() > 2 && apart.iter().all(short) && named * 3 >= apart.len() * 2 {
            return Some(("whether these are authors or part of the title".into(), sub));
        }
        let list = people::persons(&self.front.subtitle);
        let all = |p: &people::Person| is_person(&p.author.name);
        let given =
            |p: &people::Person| p.author.name.split(' ').next().is_some_and(words::is_given);
        let sure = list.len() > 2 || list.iter().any(given);
        if list.len() > 1 && list.iter().all(all) && !has_link(&sub) && sure {
            return Some(("whether these are authors or part of the title".into(), sub));
        }
        None
    }

    fn not_a_person(&self) -> Doubt {
        let title = tokens(&plain(&self.front.title));
        let odd = |a: &&ir::Author| {
            let own = tokens(&a.name);
            let of_title = own.len() > 2
                && title.windows(own.len()).any(|w| w == own)
                && !words::is_group(&a.name);
            let odd = a
                .name
                .contains(|c: char| c.is_ascii_digit() || ":;=@".contains(c));
            // `Kenniscentrum Water`, `NOISE BARRIERS`, `Publisher` among others
            let single = !a.name.contains(' ')
                && self.front.authors.iter().any(|o| o.name.contains(' '))
                && !a.name.chars().any(words::is_east_asian);
            let town = people::is_town(&a.name) && !words::is_group(&a.name);
            let bare = words::without_title(&a.name);
            let house = !words::is_name(bare) && !words::is_group(bare) && words::is_place(bare);
            of_title || odd || single || town || own.len() > 1 && house
        };
        let one = self.front.authors.iter().find(odd)?;
        Some(("whether this is an author".into(), one.name.clone()))
    }

    /// Words of the title, a list of abbreviations or a sentence as an address
    fn not_a_place(&self) -> Doubt {
        let title = tokens(&plain(&self.front.title));
        let sub = tokens(&plain(&self.front.subtitle));
        for place in &self.places {
            let own = tokens(place);
            let long = |w: &[String]| w.iter().filter(|w| w.chars().count() > 3).count() > 1;
            let copied = own
                .windows(3)
                .any(|w| long(w) && (title.windows(3).chain(sub.windows(3))).any(|t| t == w));
            let long = own.len() > 3;
            // `Banca Centrale di Valdoria` is one in a language of its own.
            let small = |w: &&str| w.chars().count() > 3 && w.starts_with(char::is_lowercase);
            let talk = place.split(' ').filter(small).count() > 2 || own.len() > 14;
            let label = place
                .split_once(": ")
                .is_some_and(|(head, _)| !head.contains('('));
            let torn = place.starts_with('(') && !place.ends_with(')')
                || [" and", " und", " et", " of", " &"]
                    .iter()
                    .any(|w| place.ends_with(w));
            let odd = place.contains('=')
                || torn
                || label
                || words::is_thesis(place)
                || words::is_led(place)
                || words::is_kind_of_text(place)
                || words::says_corresponding(place)
                || is_series(place)
                || long && words::is_sentence(place)
                || long && !has_place(place) && talk;
            if copied || odd {
                return Some(("whether this is an address".into(), self.line(place)));
            }
        }
        None
    }

    /// `Aeroelasticity Branch` without its house, `Donostia, Spain` alone where
    /// the others have an institution; `North College; Net Systems AS` for all
    fn half_a_place(&self) -> Doubt {
        let authors = &self.front.authors;
        for (at, place) in self.places.iter().enumerate() {
            let whose = authors.iter().filter(|a| a.affiliations.contains(&at));
            let count = whose.clone().count();
            let only = whose.clone().all(|a| a.affiliations.len() == 1) && count > 0;
            let house = |p: &str| words::is_house(p) || words::is_firm(p);
            let others = self.places.iter().any(|p| house(p));
            let halves = [" · ", "; "].iter().any(|s| {
                let parts: Vec<&str> = place.split(s).collect();
                parts.len() > 1 && parts.iter().all(|p| has_place(p))
            });
            // `Harbour University, Museum of Nets`: neither is part of the other.
            let large = |p: &&str| {
                let p = p.to_lowercase();
                [
                    "universi",
                    "hochschul",
                    "polytechn",
                    "museum",
                    "gmbh",
                    " ltd",
                    " inc",
                ]
                .iter()
                .any(|w| p.contains(w))
            };
            let halves = halves || place.split(", ").filter(large).count() > 1;
            if count > 1 && halves {
                return Some(("who belongs to which institution".into(), self.line(place)));
            }
            let unit = is_part(place);
            let town = !house(place) && !words::is_independent(place) && place.contains(", ");
            let town = town
                && place
                    .split(", ")
                    .all(|p| people::is_town(p) || words::is_country(p));
            if others && (only && unit || town) {
                return Some(("which institution this belongs to".into(), self.line(place)));
            }
        }
        None
    }

    /// `∗` behind a name, and no line that begins with it; `1` before two
    fn open_marks(&self) -> Doubt {
        // The text of a note in a floating block is on no page, and told.
        let printed = self.layout.print.swallowed.is_empty();
        let fields = self.fields();
        for (author, own) in self.front.authors.iter().zip(&self.carried) {
            let told = author.corresponding || author.equal_contribution || author.note.is_some();
            for mark in own {
                let all: Vec<&Said> = self.said.iter().filter(|s| s.mark == *mark).collect();
                // `⋄` between the names is no mark, and neither is one that all have.
                let usual = mark.chars().all(|c| "*†‡§¶".contains(c));
                let of_all =
                    self.carried.len() > 1 && self.carried.iter().all(|o| o.contains(mark));
                let mail = author.email.is_some();
                let other = |s: &&Said| {
                    let (mails, _) = words::emails(&s.text);
                    let known = |m: &String| {
                        let own = |a: &ir::Author| a.email.as_ref() == Some(m);
                        self.front.authors.iter().any(own)
                    };
                    !mails.is_empty() && !mails.iter().any(known)
                };
                // Nor is what stands there in any field.
                let unread = |s: &&Said| {
                    let own = tokens(&s.text);
                    let found = own.iter().filter(|w| fields.contains(w)).count();
                    found * 2 <= own.len()
                };
                let lost = printed && all.iter().all(unread) && !told && !mail && !of_all
                    || all.iter().any(other) && !mail;
                if usual && lost {
                    return Some((
                        format!("what the mark {mark} says about {}", author.name),
                        self.line(&author.name),
                    ));
                }
                let role =
                    |s: &&&Said| words::says_corresponding(&s.text) && !words::is_place(&s.text);
                let place = |s: &&&Said| words::is_place(&s.text);
                let both = all.iter().any(|s| role(&s)) && all.iter().any(|s| place(&s));
                if is_number(mark) && both {
                    return Some((
                        format!("what the mark {mark} says about {}", author.name),
                        self.line(&author.name),
                    ));
                }
            }
        }
        None
    }

    /// A note of the title page that stands only at the end of the paper
    fn far_away(&self) -> Doubt {
        let notes = self.front.authors.iter().filter_map(|a| a.note.as_ref());
        let line = self
            .front
            .thanks
            .iter()
            .chain(notes)
            .map(|n| plain(n))
            .find(|n| {
                let far = |s: &&str| self.layout.page_of(s).is_none_or(|p| p > 1);
                let talk = words::is_sentence(n) || n.contains('@') || n.contains("://");
                let role = words::says_corresponding(n) || words::says_equal(n);
                self.layout.pages > 2
                    && !talk
                    && !role
                    && !n.trim().is_empty()
                    && n.split(['.', ';', ':'])
                        .filter(|s| !s.trim().is_empty())
                        .all(|s| far(&s))
            })?;
        Some(("whether this is about them".into(), line))
    }

    /// One of them has no place, the others do.
    fn homeless(&self) -> Doubt {
        let authors = &self.front.authors;
        if authors.iter().all(|a| a.affiliations.is_empty()) {
            return None;
        }
        let none = |a: &&ir::Author| a.affiliations.is_empty() && !words::is_group(&a.name);
        let one = authors.iter().find(none)?;
        Some((
            format!("which institution belongs to {}", one.name),
            self.line(&one.name),
        ))
    }

    /// The marks of the page say something else than the fields.
    fn other_marks(&self) -> Doubt {
        let authors = &self.front.authors;
        let what = |mark: &String| self.said.iter().find(|s| s.mark == *mark);
        for (author, own) in authors.iter().zip(&self.carried) {
            for mark in own {
                let Some(said) = what(mark) else { continue };
                let text = squeeze(&said.text);
                let first = words::sentences(&text).first().copied().unwrap_or("");
                let role = words::says_corresponding(first) && !author.corresponding
                    || words::says_equal(first) && !author.equal_contribution;
                let role = role && author.email.is_none() && author.note.is_none();
                // Its place belongs to others alone.
                let here = letters(&text);
                let whose = |p: &String| {
                    let p = letters(p);
                    p.len() > 8 && here.starts_with(&p[..p.len().min(40)])
                };
                let at = self.places.iter().position(whose);
                let other = is_number(mark)
                    && at.is_some_and(|at| {
                        !author.affiliations.contains(&at)
                            && authors.iter().any(|a| a.affiliations.contains(&at))
                    });
                if role || other {
                    return Some((
                        format!("whether this is about {}", author.name),
                        format!("{mark} {text}"),
                    ));
                }
            }
        }
        // `a`, `b` behind the names, and both have the same.
        let numbers = |own: &[String]| -> Vec<String> {
            let mut all: Vec<String> = own.iter().filter(|m| is_number(m)).cloned().collect();
            all.sort();
            all
        };
        for (i, one) in authors.iter().enumerate() {
            for (j, two) in authors.iter().enumerate().skip(i + 1) {
                let (a, b) = (numbers(&self.carried[i]), numbers(&self.carried[j]));
                let same = one.affiliations == two.affiliations && one.affiliations.len() > 1;
                if same && !a.is_empty() && !b.is_empty() && a != b {
                    return Some((
                        format!("which institutions belong to {}", one.name),
                        self.line(&one.name),
                    ));
                }
            }
        }
        None
    }

    /// Several institutions, and everybody has all of them, without a mark.
    fn all_everywhere(&self) -> Doubt {
        let authors = &self.front.authors;
        let first = &authors[0].affiliations;
        let all = authors.len() > 1
            && first.len() > 1
            && authors.iter().all(|a| a.affiliations == *first)
            && self
                .carried
                .iter()
                .all(|own| !own.iter().any(|m| is_number(m)));
        all.then(|| {
            (
                "who belongs to which institution".into(),
                self.line(&self.places[first[0]]),
            )
        })
    }

    /// An address or an e-mail below the names that only a comment holds
    fn nobodys(&self) -> Doubt {
        let mut cursor = 0;
        let authors = &self.front.authors;
        let last = authors.last()?;
        let names = self.layout.spot(&last.name, &mut cursor)?;
        let below = |line: &str| {
            let spot = self.layout.spot(line, &mut 0);
            spot.is_some_and(|s| s.page == names.page && s.y.start > names.y.start + 1.0)
        };
        let mut known: Vec<String> = self.places.iter().flat_map(|p| tokens(p)).collect();
        for a in &self.front.authors {
            known.extend(tokens(&a.name));
            known.extend(a.email.iter().flat_map(|m| tokens(m)));
            known.extend(a.note.iter().flat_map(|n| tokens(&plain(n))));
        }
        // `Chair of Energy Finance` as a note on the paper
        let notes = self.front.thanks.iter().map(|n| squeeze(&plain(n)));
        if let Some(line) = notes
            .into_iter()
            .find(|n| is_part(n) && tokens(n).len() < 9)
        {
            return Some(("who belongs to this".into(), line));
        }
        let mails = |line: &str| {
            let (mails, _) = words::emails(line);
            let known = |m: &String| authors.iter().any(|a| a.email.as_ref() == Some(m));
            (!mails.is_empty(), mails.iter().any(known))
        };
        let line = self.front.asides.iter().find(|line| {
            let (has_mail, its) = mails(line);
            let own = tokens(line);
            let new = own
                .iter()
                .filter(|w| w.len() > 2 && !known.contains(w))
                .count();
            own.len() <= 20
                && new * 2 > own.len()
                && !words::is_sentence(line)
                && !words::is_kind_of_text(line)
                && !words::is_thesis(line)
                && !words::is_led(line)
                && !words::names_meeting(line)
                && !words::is_version(line)
                && !words::is_status(line)
                && !is_series(line)
                && !its
                && !(line.contains(": ") && !has_mail)
                && (has_mail || words::is_place(line) && words::is_house(line))
                && below(line)
        })?;
        Some(("who belongs to this".into(), line.clone()))
    }

    fn mail_of_another(&self) -> Doubt {
        let authors = &self.front.authors;
        for (i, one) in authors.iter().enumerate() {
            let Some(mail) = &one.email else { continue };
            let local = super::text::fold(mail.split('@').next().unwrap_or_default());
            let fits = |a: &ir::Author| people::name_score(&a.name, &local);
            let other = |(j, a): (usize, &ir::Author)| i != j && a.email.is_none() && fits(a) > 2;
            if fits(one) == 0 && authors.iter().enumerate().any(other) {
                return Some(("whose e-mail address this is".into(), mail.clone()));
            }
        }
        None
    }
}
