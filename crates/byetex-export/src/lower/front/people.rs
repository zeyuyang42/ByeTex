//! Authors and affiliations while they are being put together.

use std::ops::Range;

use super::text::{self, fold, squeeze, GAP};
use super::words;
use crate::ir::{self, Affiliation, Author, Block, Inline, Inlines};

/// An author as found, before marks and affiliations are matched.
#[derive(Debug, Clone, Default)]
pub struct Person {
    pub author: Author,
    /// Marks behind the name: `1`, `a`, `*`.
    pub marks: Vec<String>,
    /// Named behind another one: `(gemeinsam mit Cid Dee)`.
    pub joined: bool,
}

/// The authors and affiliations collected so far.
#[derive(Debug, Clone, Default)]
pub struct People {
    pub persons: Vec<Person>,
    pub affiliations: Vec<Affiliation>,
    /// The marks or keys that each affiliation goes by.
    pub ids: Vec<Vec<String>>,
    /// Which affiliation the page puts below which authors.
    pub groups: Vec<(std::ops::Range<usize>, usize)>,
    /// E-mails that fit nobody.
    pub open: Vec<String>,
    /// Lines about people that can be read once everybody is known.
    pub later: Vec<String>,
    /// What only the old page needs.
    pub asides: Vec<String>,
    /// Notes that speak of several of them.
    pub notes: Vec<Vec<Inline>>,
    /// Hosts at which everybody is `first.last`.
    pub patterns: Vec<String>,
    /// The places came as rows that each have an e-mail.
    pub rows: bool,
    /// Affiliations that became part of another one.
    pub gone: Vec<usize>,
    /// Marks whose e-mail or note has been read.
    pub spent: Vec<String>,
}

impl People {
    /// Adds an affiliation, or finds the same one again.
    pub fn affiliation(&mut self, affiliation: Affiliation, ids: Vec<String>) -> usize {
        if let Some(i) = self.affiliations.iter().position(|a| *a == affiliation) {
            // Two entries with keys of their own stay two.
            if ids.is_empty() || self.ids[i].is_empty() {
                self.ids[i].extend(ids);
                return i;
            }
        }
        self.affiliations.push(affiliation);
        self.ids.push(ids);
        self.affiliations.len() - 1
    }

    /// The affiliation that goes by `key`.
    pub fn find(&self, key: &str) -> Option<usize> {
        let key = key.trim();
        self.ids
            .iter()
            .position(|ids| ids.iter().any(|id| id == key))
    }

    /// Matches the marks behind names with affiliations and symbols. Returns
    /// the marks that mean nothing we know.
    pub fn link(&mut self) -> Vec<String> {
        let mut open = Vec::new();
        for i in 0..self.persons.len() {
            // Only a letter, the one that the page puts before the place.
            let loose = self.persons[i].author.affiliations.is_empty();
            for mark in std::mem::take(&mut self.persons[i].marks) {
                match self.find(&mark) {
                    Some(a) => {
                        let list = &mut self.persons[i].author.affiliations;
                        if !list.contains(&a) {
                            list.push(a);
                        }
                    }
                    None if loose && self.nth(&mark).is_some() => {
                        let nth = self.nth(&mark);
                        self.persons[i].author.affiliations.extend(nth);
                    }
                    // `¹²` without a comma.
                    None if mark.len() > 1 && mark.chars().all(|c| c.is_ascii_digit()) => {
                        for c in mark.chars() {
                            let found = self.find(&c.to_string());
                            self.persons[i].author.affiliations.extend(found);
                        }
                    }
                    None => open.push(mark),
                }
            }
        }
        open
    }

    /// `b` or `2` for the second affiliation, if none has a mark of its own.
    fn nth(&self, mark: &str) -> Option<usize> {
        if self.ids.iter().any(|ids| !ids.is_empty()) {
            return None;
        }
        let first = mark.chars().next().filter(|_| mark.len() == 1)?;
        let at = match first {
            'a'..='z' => first as usize - 'a' as usize,
            '1'..='9' => first as usize - '1' as usize,
            _ => return None,
        };
        (at < self.affiliations.len()).then_some(at)
    }

    /// Names first, then `Dr. Ann Bee, North College, ann@x.org`: whoever is
    /// listed twice is one person.
    pub fn once(&mut self) {
        let key = |p: &Person| {
            let name = words::without_title(&p.author.name);
            let bare: Vec<&str> = name
                .split_whitespace()
                .filter(|w| !words::is_degree(w))
                .collect();
            fold(&bare.join(" ").replace(',', ""))
        };
        let keys: Vec<String> = self.persons.iter().map(key).collect();
        let first = |i: usize| {
            let same = keys[..i].iter().position(|k| *k == keys[i]);
            same.filter(|_| keys[i].contains(' ')).unwrap_or(i)
        };
        let first: Vec<usize> = (0..keys.len()).map(first).collect();
        if first.iter().enumerate().all(|(i, f)| i == *f) {
            return;
        }
        let place = |i: usize| (0..first[i]).filter(|&o| first[o] == o).count();
        let places: Vec<usize> = (0..keys.len()).map(place).collect();
        let mut kept: Vec<Person> = Vec::new();
        for (i, person) in std::mem::take(&mut self.persons).into_iter().enumerate() {
            if first[i] == i {
                kept.push(person);
                continue;
            }
            let old = &mut kept[places[i]];
            old.joined &= person.joined;
            old.marks.extend(person.marks);
            let (old, new) = (&mut old.author, person.author);
            old.email = old.email.take().or(new.email);
            old.orcid = old.orcid.take().or(new.orcid);
            old.url = old.url.take().or(new.url);
            old.note = old.note.take().or(new.note);
            old.membership = old.membership.take().or(new.membership);
            old.corresponding |= new.corresponding;
            old.equal_contribution |= new.equal_contribution;
            for a in new.affiliations {
                if !old.affiliations.contains(&a) {
                    old.affiliations.push(a);
                }
            }
        }
        self.persons = kept;
        for (who, a) in std::mem::take(&mut self.groups) {
            let mut to: Vec<usize> = who.map(|i| places[i]).collect();
            to.sort_unstable();
            to.dedup();
            let (from, end) = match (to.first(), to.last()) {
                (Some(from), Some(end)) => (*from, end + 1),
                _ => continue,
            };
            if end - from == to.len() {
                self.groups.push((from..end, a));
            } else {
                self.groups.extend(to.into_iter().map(|i| (i..i + 1, a)));
            }
        }
    }

    /// Takes an affiliation out, whoever had it.
    pub fn remove(&mut self, at: usize) {
        self.affiliations.remove(at);
        self.ids.remove(at);
        for person in &mut self.persons {
            let list = &mut person.author.affiliations;
            list.retain(|&a| a != at);
            list.iter_mut().filter(|a| **a > at).for_each(|a| *a -= 1);
        }
        self.groups.retain(|(_, a)| *a != at);
        for (_, a) in self.groups.iter_mut().filter(|(_, a)| *a > at) {
            *a -= 1;
        }
    }

    /// Matches just one affiliation with the authors who carry its mark.
    pub fn link_only(&mut self, a: usize) {
        for person in &mut self.persons {
            let hit = person.marks.iter().any(|m| self.ids[a].contains(m));
            if hit && !person.author.affiliations.contains(&a) {
                person.author.affiliations.push(a);
            }
        }
    }

    /// Authors without an affiliation take that of another one with their mark.
    pub fn share(&mut self) {
        for i in 0..self.persons.len() {
            if !self.persons[i].author.affiliations.is_empty() {
                continue;
            }
            let marks = self.persons[i].marks.clone();
            let same = self.persons.iter().find(|p| {
                !p.author.affiliations.is_empty()
                    && p.marks.iter().any(|m| !is_symbol(m) && marks.contains(m))
            });
            if let Some(found) = same.map(|p| p.author.affiliations.clone()) {
                self.persons[i].author.affiliations = found;
            }
        }
    }

    /// Gives each address to the author it belongs to. Returns those that fit
    /// nobody.
    pub fn mails(&mut self, mails: Vec<String>, only: Option<usize>) -> Vec<String> {
        let mut open = Vec::new();
        for mail in mails {
            let local = fold(mail.split('@').next().unwrap_or_default());
            let best = self
                .persons
                .iter()
                .enumerate()
                .filter(|(_, p)| p.author.email.is_none())
                .filter(|(_, p)| only.is_none_or(|a| p.author.affiliations.contains(&a)))
                .map(|(i, p)| (name_score(&p.author.name, &local), i))
                .filter(|(score, _)| *score > 0)
                .max_by_key(|(score, i)| (*score, std::cmp::Reverse(*i)));
            match best {
                Some((_, i)) => self.persons[i].author.email = Some(mail),
                None => open.push(mail),
            }
        }
        // `ann@x.org` and only one `A. Bee`
        open.retain(|mail| {
            let local = fold(mail.split('@').next().unwrap_or_default());
            let first = local.chars().next();
            let whole = local.len() > 2 && local.chars().all(char::is_alphabetic);
            let mut fits = self.persons.iter_mut().filter(|p| {
                let name = p.author.name.split([',', '(']).next().unwrap_or_default();
                let mut initials = name.split_whitespace().filter(|w| w.ends_with('.'));
                let given = initials.next().and_then(|w| fold(w).chars().next());
                given.is_some() && given == first
            });
            match (fits.next(), fits.next()) {
                (Some(one), None) if whole && one.author.email.is_none() => {
                    one.author.email = Some(mail.clone());
                    false
                }
                _ => true,
            }
        });
        // Nothing in common with any name: go by order if the numbers fit.
        let free: Vec<usize> = (0..self.persons.len())
            .filter(|&i| {
                let author = &self.persons[i].author;
                author.email.is_none() && only.is_none_or(|a| author.affiliations.contains(&a))
            })
            .collect();
        if !open.is_empty() && open.len() == free.len() {
            for (i, mail) in free.into_iter().zip(open.drain(..)) {
                self.persons[i].author.email = Some(mail);
            }
        }
        open
    }

    /// `Email: ann@x.org (Bee), cid@x.org (Dee)` in the note of one of them.
    pub fn share_mails(&mut self, at: usize) {
        let Some(note) = &self.persons[at].author.note else {
            return;
        };
        let line = squeeze(&text::plain(note));
        let (mails, _) = words::emails(&line);
        if mails.len() < 2 || line.contains('{') {
            return;
        }
        let mut left = line.clone();
        let mut owners = Vec::new();
        for mail in &mails {
            let Some((before, after)) = left.split_once(mail.as_str()) else {
                return;
            };
            let named = after
                .trim_start()
                .strip_prefix('(')
                .and_then(|a| a.split_once(')'));
            let local = fold(mail.split('@').next().unwrap_or_default());
            let fits = |p: &Person| match named {
                Some((who, _)) => refers(who, &p.author.name),
                None => name_score(&p.author.name, &local) > 0,
            };
            let mut all = (0..self.persons.len()).filter(|&i| fits(&self.persons[i]));
            let (Some(one), None) = (all.next(), all.next()) else {
                return;
            };
            if owners.contains(&one) || self.persons[one].author.email.is_some() {
                return;
            }
            owners.push(one);
            left = format!("{before}{}", named.map_or(after, |(_, rest)| rest));
        }
        for (one, mail) in owners.into_iter().zip(mails) {
            self.persons[one].author.email = Some(mail);
        }
        let left = super::page::without_empty(&left);
        self.persons[at].author.note = Some(vec![Inline::Text(left)]);
    }

    /// Reads `AB, 0000-0001-…; CD, 0000-0002-…`. Returns whether everybody
    /// was found.
    pub fn ids_by_name(&mut self, line: &str) -> bool {
        let mut listed: Vec<(String, String)> = words::orcids(line).collect();
        // `0000-0001-… (A.B.), 0000-0002-… (C.D.)`
        let named = |t: &str| t.split_whitespace().any(|w| !only_filler(w));
        let starts: Vec<usize> = listed.iter().filter_map(|(id, _)| line.find(id)).collect();
        if starts.len() == listed.len() && listed.first().is_some_and(|(_, b)| !named(b)) {
            let ends = starts.iter().skip(1).copied().chain([line.len()]);
            for ((id, name), (from, to)) in listed.iter_mut().zip(starts.iter().zip(ends)) {
                let after = line.get(from + id.len()..to).unwrap_or_default();
                *name = after.replace(['(', ')', '[', ']'], " ");
            }
        }
        let mut all = !listed.is_empty();
        for (id, name) in listed {
            let mut named = self
                .persons
                .iter_mut()
                .filter(|p| refers(&name, &p.author.name));
            match (named.next(), named.next()) {
                (Some(person), None) => person.author.orcid = Some(id),
                _ => all = false,
            }
        }
        all
    }

    /// The same address in a second language, under the same number. The
    /// class has room for one; the other is kept as a comment.
    fn translated(&mut self) {
        for at in 1..self.affiliations.len() {
            let line = describe(&self.affiliations[at]);
            let same = self.ids[..at].iter().enumerate().any(|(i, ids)| {
                let other = describe(&self.affiliations[i]);
                !ids.is_empty()
                    && self.ids[at].iter().any(|id| ids.contains(id))
                    && is_latin(&other) != is_latin(&line)
            });
            if same {
                self.asides.push(line);
                self.ids[at].clear();
                self.gone.push(at);
            }
        }
    }

    /// `North College` in one place and `Department of History, North College,
    /// Oslo` in another are the same; the longer one tells all.
    pub fn fuller(&mut self) {
        let line = |a: &Affiliation| format!(" {} ", super::text::tokens(&describe(a)).join(" "));
        for at in (0..self.affiliations.len()).rev() {
            let short = line(&self.affiliations[at]);
            let longer: Vec<usize> = (0..self.affiliations.len())
                .filter(|&o| {
                    let long = line(&self.affiliations[o]);
                    o != at && long.len() > short.len() && long.contains(&short)
                })
                .collect();
            let here = |p: &Person| p.author.affiliations.contains(&at);
            let both = |p: &Person| longer.iter().any(|o| p.author.affiliations.contains(o));
            let own = self.persons.iter().any(here);
            if own && self.persons.iter().all(|p| !here(p) || both(p)) {
                self.remove(at);
            }
        }
    }

    /// Affiliations without any author.
    pub fn unused(&self) -> Vec<usize> {
        (0..self.affiliations.len())
            .filter(|i| {
                !self
                    .persons
                    .iter()
                    .any(|p| p.author.affiliations.contains(i))
            })
            .collect()
    }

    /// Decides who works where, for what the page prints without marks. When
    /// several addresses stand below several names, nobody can tell; all of
    /// them share the addresses as they are printed. Returns whether every
    /// address has its authors for sure.
    pub fn settle(&mut self) -> bool {
        let mut sure = true;
        self.translated();
        // `¹ann@x.org` below `¹North College`: the mark leads to both.
        for mark in std::mem::take(&mut self.spent) {
            if !self.ids.iter().any(|ids| ids.contains(&mark)) {
                for person in &mut self.persons {
                    person.marks.retain(|m| *m != mark);
                }
            }
        }
        let before: Vec<bool> = self
            .persons
            .iter()
            .map(|p| p.marks.iter().any(|m| !is_symbol(m)))
            .collect();
        self.link();
        self.units_in_houses();
        let groups = std::mem::take(&mut self.groups);
        let mut done: Vec<std::ops::Range<usize>> = Vec::new();
        for (who, _) in &groups {
            if done.contains(who) {
                continue;
            }
            done.push(who.clone());
            let places: Vec<usize> = groups
                .iter()
                .filter(|(w, _)| w == who)
                .map(|(_, a)| *a)
                .collect();
            let free: Vec<usize> = who
                .clone()
                .filter(|&i| {
                    !before.get(i).copied().unwrap_or(true)
                        && self.persons[i].author.affiliations.is_empty()
                })
                .collect();
            if free.is_empty() {
                self.both_houses(who, &places, &before);
                continue;
            }
            let mine = if places.len() == 1 || who.len() == 1 {
                places
            } else {
                sure = false;
                let all: Vec<String> = places
                    .iter()
                    .map(|&a| describe(&self.affiliations[a]))
                    .collect();
                self.affiliations.push(Affiliation {
                    institution: all.join("; "),
                    ..Default::default()
                });
                self.ids.push(Vec::new());
                self.gone.extend(places);
                vec![self.affiliations.len() - 1]
            };
            for i in free {
                self.persons[i].author.affiliations = mine.clone();
            }
        }
        // One address without a mark serves those who have none.
        let mut unused = self.unused();
        unused.retain(|a| !self.gone.contains(a));
        let free: Vec<usize> = (0..self.persons.len())
            .filter(|&i| self.persons[i].author.affiliations.is_empty())
            .collect();
        let all_free = free.len() == self.persons.len() && unused.len() == self.affiliations.len();
        if self.rows && all_free && unused.len() > 1 {
            // Each row has somebody's e-mail: in order if the numbers fit, or
            // as the marks of the page say.
            if free.len() == unused.len() {
                for (person, at) in self.persons.iter_mut().zip(unused.drain(..)) {
                    person.author.affiliations.push(at);
                }
            }
        } else if !unused.is_empty() && !free.is_empty() {
            let mine = if unused.len() == 1 || free.len() == 1 {
                unused.clone()
            } else {
                let all: Vec<String> = unused
                    .iter()
                    .map(|&a| describe(&self.affiliations[a]))
                    .collect();
                self.affiliations.push(Affiliation {
                    institution: all.join("; "),
                    ..Default::default()
                });
                self.ids.push(Vec::new());
                self.gone.extend(unused.clone());
                vec![self.affiliations.len() - 1]
            };
            sure &= free.len() == self.persons.len() && unused.len() == 1;
            for i in free {
                self.persons[i].author.affiliations = mine.clone();
            }
            unused.clear();
        }
        self.drop_gone();
        // `Ann Bee (with Cid Dee), North College`: the place of Ann Bee.
        for i in 1..self.persons.len() {
            let before = &self.persons[..i];
            let host = before.iter().rev().find(|p| !p.joined);
            let same =
                host.is_some_and(|h| h.author.affiliations == self.persons[i].author.affiliations);
            if self.persons[i].joined && self.persons[i].marks.is_empty() && same {
                self.persons[i].author.affiliations.clear();
            }
        }
        sure && unused.is_empty()
            && self
                .persons
                .iter()
                .all(|p| p.joined || !p.author.affiliations.is_empty())
    }

    /// `Old Museum` in the notes on the names and `North College` below them, in
    /// lines without marks: they have both, unless the one is in the other.
    fn both_houses(&mut self, who: &std::ops::Range<usize>, places: &[usize], marked: &[bool]) {
        let [place] = places else { return };
        let line = |a: usize| text::tokens(&describe(&self.affiliations[a]));
        let new = line(*place);
        let known = |i: usize| {
            let own = &self.persons[i].author.affiliations;
            own.iter().any(|&a| {
                let old = line(a);
                !self.ids[a].is_empty()
                    || new.iter().all(|w| old.contains(w))
                    || old.iter().all(|w| new.contains(w))
            })
        };
        // `Partners: North College` are not hers.
        let said = describe(&self.affiliations[*place]);
        let sure = words::is_house(&said) && !said.contains(':');
        if !sure
            || who
                .clone()
                .any(|i| marked.get(i) != Some(&false) || known(i))
        {
            return;
        }
        for i in who.clone() {
            self.persons[i].author.affiliations.push(*place);
        }
    }

    /// `Department of Rivets` in the note on a name, `Harbour University` below
    /// it: the note does not say all, and the house is that of everybody above.
    fn units_in_houses(&mut self) {
        // `Associate Professor, Department of Rivets, Senior Member`: the unit,
        // and what else it says of the person.
        let split = |line: &str| -> Option<(String, Vec<String>)> {
            let person = |p: &&str| words::beside_place(p).is_some() || words::is_membership(p);
            let parts = line.split([',', ';']).map(str::trim);
            let parts = parts.filter(|p| !p.is_empty() && !words::says_corresponding(p));
            let (about, left): (Vec<&str>, Vec<&str>) = parts.partition(person);
            let about = about.into_iter().map(str::to_string).collect();
            match left.as_slice() {
                [unit] if words::is_part_of_house(unit) => Some((unit.to_string(), about)),
                _ => None,
            }
        };
        let line = |a: usize| describe(&self.affiliations[a]);
        let mut found = Vec::new();
        for (at, person) in self.persons.iter().enumerate() {
            let own = &person.author.affiliations;
            if own.iter().any(|&a| !self.ids[a].is_empty()) {
                continue;
            }
            let units: Option<Vec<_>> = own.iter().map(|&a| split(&line(a))).collect();
            let mut below = self.groups.iter().filter(|(who, _)| who.contains(&at));
            let (Some(units), Some((_, house)), None) = (units, below.next(), below.next()) else {
                continue;
            };
            let house = line(*house);
            if !own.is_empty() && split(&house).is_none() {
                found.push((at, units, house));
            }
        }
        for (at, units, house) in found {
            let mut whole = Vec::new();
            for (unit, about) in units {
                let place = words::affiliation(&format!("{unit}, {house}"));
                whole.push(self.affiliation(place, Vec::new()));
                for said in about {
                    super::guard::add_note(&mut self.persons[at].author, &said);
                }
            }
            let old = std::mem::replace(&mut self.persons[at].author.affiliations, whole);
            self.gone.extend(old);
        }
        let used = |a: &usize| {
            self.persons
                .iter()
                .any(|p| p.author.affiliations.contains(a))
        };
        let gone = std::mem::take(&mut self.gone);
        self.gone = gone.into_iter().filter(|a| !used(a)).collect();
    }

    /// Removes the affiliations that went into another one.
    fn drop_gone(&mut self) {
        let mut gone = std::mem::take(&mut self.gone);
        gone.sort_unstable();
        gone.dedup();
        for at in gone.into_iter().rev() {
            self.affiliations.remove(at);
            self.ids.remove(at);
            for person in &mut self.persons {
                let list = &mut person.author.affiliations;
                list.retain(|a| *a != at);
                for a in list.iter_mut().filter(|a| **a > at) {
                    *a -= 1;
                }
            }
        }
    }

    /// Moves everything into the front matter. Returns whether every address
    /// has its authors for sure.
    pub fn finish(mut self, front: &mut ir::Front) -> bool {
        front.thanks.append(&mut self.notes);
        let sure = self.settle();
        for i in self.unused() {
            let line = describe(&self.affiliations[i]);
            front.unplaced.push(vec![Inline::Text(line)]);
        }
        let open = std::mem::take(&mut self.open);
        front
            .unplaced
            .extend(open.into_iter().map(|m| vec![Inline::Text(m)]));
        for line in std::mem::take(&mut self.asides) {
            if !front.asides.contains(&line) {
                front.asides.push(line);
            }
        }
        front.affiliations = self.affiliations;
        front.authors = self.persons.into_iter().map(|p| p.author).collect();
        sure
    }
}

/// Whether some words speak of this person: `J. Doe`, `Doe`, `J.D.`.
pub fn refers(text: &str, name: &str) -> bool {
    if words::mentions(text, name) {
        return true;
    }
    let capitals = |s: &str| -> String { s.chars().filter(|c| c.is_uppercase()).collect() };
    let bare = words::without_title(name.split(", ").next().unwrap_or(name));
    let bare: Vec<&str> = bare
        .split_whitespace()
        .filter(|w| !words::is_degree(w))
        .collect();
    let initials = capitals(&bare.join(" "));
    let part = |letters: &str| {
        // `M.-B.S.` for Mary-Beth St. Clair
        let mut rest = letters.chars().peekable();
        if rest.peek().copied() != initials.chars().next() {
            return false;
        }
        for c in initials.chars() {
            rest.next_if_eq(&c);
        }
        rest.peek().is_none()
    };
    initials.chars().count() >= 2
        && text
            .split(|c: char| c.is_whitespace() || ",;&/".contains(c))
            .any(|w| {
                let letters: String = w.chars().filter(|c| c.is_alphabetic()).collect();
                letters.chars().count() >= 2
                    && letters.chars().all(char::is_uppercase)
                    && part(&letters)
            })
}

/// `Ann Bee (North College, UK), Cid Dee (South College)`
pub fn bracketed(line: &str) -> Option<Vec<(String, String)>> {
    let line = match words::head_prefix(line) {
        Some((words::Head::Names, at)) => &line[at..],
        _ => line,
    };
    let line = line.strip_prefix("By ").unwrap_or(line);
    if let Some(all) = han_list(line) {
        return all
            .into_iter()
            .map(|(name, place)| Some((name, place?)))
            .collect();
    }
    // `Ann Bee (with Cid Dee)` works nowhere yet.
    if together(&[Inline::Text(line.to_string())]).is_some() {
        return None;
    }
    let mut out = Vec::new();
    let mut rest = line.trim().trim_end_matches('.');
    while !rest.is_empty() {
        let (name, more) = rest.split_once(" (")?;
        let (place, more) = more.split_once(')')?;
        let name = name.trim_start_matches([',', ';', '&', ' ', '|', '·', '•', '/']);
        let joint = AND
            .iter()
            .find_map(|w| name.strip_prefix(w)?.strip_prefix(' '));
        let name = joint.unwrap_or(name).trim();
        // `Ann Bee, Cid Dee (North College)`
        let all = name.replace(", and ", ", ").replace(" and ", ", ");
        let all = all.replace(" & ", ", ");
        let all: Vec<&str> = all.split(", ").filter(|n| !n.is_empty()).collect();
        let full = |n: &&str| words::is_name(n) && n.contains(' ');
        // `Ann Bee (ann@x.org)`: a person as others write her.
        let only = |p: &str| p.contains('@') && only_filler(&words::emails(p).1);
        if only(place) || !(words::is_name(name) || all.len() > 1 && all.iter().all(full)) {
            return None;
        }
        let several = all.len() > 1 && all.iter().all(full);
        for name in if several { all } else { vec![name] } {
            out.push((name.to_string(), place.trim().to_string()));
        }
        rest = more.trim();
    }
    // `Ann Bee (São Miguel), Cid Dee (Aarfluss)`: everybody's town.
    let town = |p: &String| is_latin(p) && p.starts_with(char::is_uppercase);
    if out.len() > 1
        && out
            .iter()
            .all(|(n, p)| town(p) && is_latin(n) && n.contains(' '))
    {
        return Some(out);
    }
    let sure = |p: &String| words::is_place(p) || words::is_firm(p);
    let place = |p: &String| sure(p) || p.contains(", ");
    (out.iter().any(|(_, p)| sure(p)) && out.iter().all(|(_, p)| place(p))).then_some(out)
}

/// `◯ 田中太郎、鈴木花子(東海大学)、佐藤次郎 (網重工株式会社)`: a circle for
/// whoever gives the talk, and a place for all since the last one.
pub fn han_list(line: &str) -> Option<Vec<(String, Option<String>)>> {
    let signs = |c: char| c.is_whitespace() || "◯○〇◎●*＊∗".contains(c);
    let line = line.replace('（', "(").replace('）', ")");
    let han = line.chars().filter(|c| words::is_east_asian(*c)).count();
    if han * 2 < line.chars().filter(|c| c.is_alphabetic()).count() || !line.contains('(') {
        return None;
    }
    let mut depth = 0;
    let parts = line.split(|c: char| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        depth == 0 && matches!(c, '、' | '，' | ',' | '・' | ';')
    });
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    let mut open = 0;
    for part in parts {
        let part = part.trim_matches(signs);
        let (name, place) = match part.split_once('(') {
            Some((name, place)) => (name.trim(), Some(place.strip_suffix(')')?.trim())),
            None => (part, None),
        };
        if name.is_empty() || name.chars().count() > 12 || name.contains(['(', ')', '@', ':']) {
            return None;
        }
        out.push((name.to_string(), place.map(str::to_string)));
        if let Some(place) = place.filter(|p| !p.is_empty()) {
            for (_, free) in &mut out[open..] {
                free.get_or_insert(place.to_string());
            }
            open = out.len();
        }
    }
    let places = out.iter().filter_map(|(_, p)| p.as_ref());
    places
        .clone()
        .any(|p| words::is_place(p) || words::is_firm(p) || p.contains("株"))
        .then_some(out)
}

/// Reads names and places in running text: `By A. Bee of the Old Museum and
/// C. Dee, North College`. Only if every part is one or the other.
pub fn byline(line: &str) -> Option<Vec<(String, String)>> {
    shared(line)
        .or_else(|| run_on(line))
        .or_else(|| lodged(line))
}

/// `Moe, Lind and Aas`: names of one word, the last behind an `and`.
pub fn is_family_list(line: &str) -> bool {
    let words = |t: &str| t.trim().split(' ').map(str::to_string).collect::<Vec<_>>();
    let mut parts: Vec<Vec<String>> = line.split(", ").map(words).collect();
    let Some(last) = parts.pop() else {
        return false;
    };
    let one = |w: &String| words::is_name(w) && !words::is_place(w) && !w.ends_with('.');
    let [a, and, b] = last.as_slice() else {
        return false;
    };
    AND.contains(&and.as_str())
        && !parts.is_empty()
        && parts.iter().all(|p| p.len() == 1 && one(&p[0]))
        && one(a)
        && one(b)
}

/// What one person's part of a signed line says, as places in the line.
pub struct Signed {
    pub name: Range<usize>,
    pub posts: Vec<Range<usize>>,
    pub town: Option<Range<usize>>,
}

/// How law reviews sign: `Von Wiss. Mitarbeiterin Dr. Ann Bee, LL.M. (Oslo),
/// Bonn, und Richter am Amtsgericht Cid Dee, Trier`. Each with the town, and
/// somebody with a post or a title, or with `von` in front.
pub fn signed(line: &str) -> Option<Vec<Signed>> {
    let by = [
        "von ",
        "by ",
        "par ",
        "di ",
        "por ",
        "door ",
        "report by ",
        "written by ",
        "essay by ",
        "a report by ",
        "prepared by ",
        "bericht von ",
        "af ",
        "av ",
    ];
    let mut at = line.len() - line.trim_start().len();
    let start = |w: &&str| {
        line.get(at..at + w.len())
            .is_some_and(|t| t.to_lowercase() == *w)
    };
    let by = by.iter().find(|w| start(w)).map(|w| w.len());
    at += by.unwrap_or(0);
    let mut sure = by.is_some();
    let mut out = Vec::new();
    let end = line.trim_end().len();
    while at < end {
        let rest = &line[at..end];
        let joint = [
            ", und ", ", and ", " und ", " and ", " et ", " y ", " e ", "; ", " / ",
        ];
        let cut = joint
            .iter()
            .filter_map(|w| Some((rest.find(w)?, w.len())))
            .min_by_key(|&(at, len)| (at, usize::MAX - len));
        // `Ann Bee, Engineer, Cid Dee, Technician`
        let commas = rest.match_indices(", ").map(|(at, _)| at);
        let after_role = commas.into_iter().find(|&at| {
            let before = rest[..at].rsplit(", ").next().unwrap_or_default();
            let next = rest[at + 2..].split(", ").next().unwrap_or_default();
            before.len() < at
                && words::is_role(before)
                && next.contains(' ')
                && words::is_name(next)
                && !words::is_place(next)
                && !words::is_role(next)
        });
        let cut = match (after_role, cut) {
            (Some(at), Some((other, _))) if other < at => cut,
            (Some(at), _) => Some((at, 2)),
            _ => cut,
        };
        let (len, next) = cut.map_or((rest.len(), rest.len()), |(at, len)| (at, at + len));
        let several = !out.is_empty();
        let (one, titled) = signature(line, at..at + len, several)?;
        sure |= titled;
        out.push(one);
        at += next;
    }
    (sure && !out.is_empty()).then_some(out)
}

/// `Dr. Ann Bee, LL.M. (Oslo), Notarin, Bonn`: the name with the degrees, the
/// posts and the town, and whether a title or a post is told.
///
/// Of `several` one may also have a house: `Lecturer, North College, Oslo`.
fn signature(line: &str, range: Range<usize>, several: bool) -> Option<(Signed, bool)> {
    // Commas outside of brackets
    let mut parts: Vec<Range<usize>> = Vec::new();
    let mut depth = 0;
    let mut from = range.start;
    for (at, c) in line[range.clone()].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(from..range.start + at);
                from = range.start + at + 1;
            }
            _ => {}
        }
    }
    parts.push(from..range.end);
    for part in &mut parts {
        let text = &line[part.clone()];
        part.start += text.len() - text.trim_start().len();
        part.end = part.start + text.trim().len();
        part.start += of_both(text.trim()).len();
    }
    let text = |r: &Range<usize>| &line[r.clone()];
    let (first, rest) = parts.split_first()?;
    let bare = words::without_title(text(first));
    let only = bare.split(" (").next().unwrap_or(bare);
    if !only.contains(' ') || !words::is_name(text(first)) || words::is_place(only) {
        return None;
    }
    let lodged = (1..rest.len()).find(|&at| {
        let said = text(&rest[at]);
        words::is_place(said) && !words::is_role(said)
    });
    if let Some(at) = lodged.filter(|_| several) {
        if rest[..at].iter().all(|p| words::is_role(text(p))) {
            let one = Signed {
                name: first.clone(),
                posts: rest[..at].to_vec(),
                town: Some(rest[at].start..rest[rest.len() - 1].end),
            };
            return Some((one, true));
        }
    }
    if let [own] = rest {
        if words::is_own_house(text(own)) {
            let one = Signed {
                name: first.clone(),
                posts: Vec::new(),
                town: Some(own.clone()),
            };
            return Some((one, true));
        }
    }
    // `Ann Bee, Dachwerk, Bonn` has the house in front of the town.
    let town = rest.last().filter(|r| is_town(text(r)));
    let house = rest.len().checked_sub(2).map(|at| &rest[at]).filter(|r| {
        let said = text(r);
        let (degree, _) = said.split_once(" (").unwrap_or((said, ""));
        let person = words::is_given(said) && said.contains(' ');
        let post = words::is_post(said) || words::is_work(said) || words::is_degree(degree);
        // `freelance cartographer, Lindach` as `Independent scholar, Lindach`
        let own = words::is_independent(said) || words::is_place(said);
        let post = post && !own;
        !person
            && !post
            && (said.starts_with(char::is_uppercase) || own)
            && said.split(' ').count() < 7
    });
    let (town, left) = match (town, house) {
        (Some(town), Some(house)) => (Some(house.start..town.end), 2),
        (Some(town), None) => (Some(town.clone()), 1),
        _ => (None, 0),
    };
    let rest = &rest[..rest.len() - left];
    let mut name = first.clone();
    let mut posts: Vec<Range<usize>> = Vec::new();
    for part in rest {
        let said = text(part);
        // `LL.M. (Harvard)`
        let (degree, school) = said.split_once(" (").unwrap_or((said, ""));
        if posts.is_empty() && words::is_degree(degree) && school.is_empty() {
            name.end = part.end;
        } else if words::is_degree(degree) || words::is_post(said) || words::is_work(said) {
            posts.push(part.clone());
        } else {
            return None;
        }
    }
    // Without a town the posts tell that this is somebody's signature.
    if town.is_none() && posts.is_empty() {
        return None;
    }
    let own =
        house.is_some_and(|h| words::is_place(text(h)) && text(h).starts_with(char::is_lowercase));
    let titled = bare != text(first) || !posts.is_empty() || own;
    Some((Signed { name, posts, town }, titled))
}

/// One word, or a name that only towns have: `Bad Aibling`, `Halle a. d. S.`
/// The word in `Ann Bee, Notarin, und Cid Dee, Anwalt, beide Lindach`
pub fn of_both(text: &str) -> &str {
    const WORDS: &[&str] = &[
        "beide in ",
        "beide ",
        "alle ",
        "both at ",
        "both of ",
        "both ",
        "all at ",
        "all of ",
        "tous deux à ",
        "ambos de ",
        "entrambi ",
    ];
    let word = WORDS.iter().find(|w| text.starts_with(*w));
    word.map_or("", |w| &text[..w.len()])
}

pub fn is_town(text: &str) -> bool {
    const FIRST: &[&str] = &[
        "Bad", "Sankt", "St.", "St", "Den", "Port", "New", "San", "Santa", "Los", "Las", "La",
        "Le", "Saint", "Groß", "Klein", "Alt", "Neu", "Burg", "Hann.",
    ];
    let words: Vec<&str> = text.split(' ').collect();
    let named = |w: &str| {
        w.starts_with(char::is_uppercase)
            && w.chars().count() > 2
            && w.chars().skip(1).any(char::is_lowercase)
            && w.chars()
                .all(|c| c.is_alphabetic() || matches!(c, '-' | '/' | '’' | '\''))
    };
    match words.as_slice() {
        [one] => {
            named(one) && !words::is_degree(one) && !words::is_post(one) && !words::is_work(one)
        }
        [first, one] => FIRST.contains(first) && named(one),
        [one, small, ..] => {
            named(one)
                && matches!(*small, "am" | "a." | "an" | "im" | "i." | "ob" | "upon")
                && words.len() < 5
        }
        _ => false,
    }
}

/// `Ann Bee, Cid Dee y Eva Fox, North College, Oslo`: one place for all.
fn shared(line: &str) -> Option<Vec<(String, String)>> {
    let line = squeeze(line);
    let person = |p: &str| words::is_name(p) && p.contains(' ') && !words::is_place(p);
    let mut names: Vec<String> = Vec::new();
    let mut rest = line.as_str();
    loop {
        let (part, after) = rest.split_once(", ")?;
        rest = after;
        if person(part) && !AND.iter().any(|w| part.contains(&format!(" {w} "))) {
            names.push(part.to_string());
            continue;
        }
        let last = AND
            .iter()
            .flat_map(|w| {
                let word = format!(" {w} ");
                let cuts: Vec<_> = part
                    .match_indices(&word)
                    .map(|(at, w)| (part[..at].to_string(), part[at + w.len()..].to_string()))
                    .collect();
                cuts
            })
            .find(|(a, b)| person(a) && person(b));
        let (a, b) = last?;
        names.extend([a, b]);
        break;
    }
    let mut others = rest.split([',', '&']).map(str::trim);
    let one = words::is_place(rest)
        && rest.split_whitespace().count() <= 14
        && !rest.contains(['@', ':', ';'])
        && !rest.ends_with('.')
        && !others.any(person);
    one.then(|| names.into_iter().map(|n| (n, rest.to_string())).collect())
}

/// `and` between two names.
pub const AND: [&str; 22] = [
    "and", "und", "et", "&", "y", "e", "og", "och", "en", "a", "i", "és", "ja", "ve", "și", "и",
    "і", "та", "και", "eta", "ir", "un",
];

/// `Ann Bee in Graz`, as old journals have it.
fn in_town(line: &str) -> Option<(String, String)> {
    let line = squeeze(line);
    let mut by = [" in ", " aus "].into_iter();
    let (name, town) = by.find_map(|w| line.split_once(w))?;
    let word = |w: &str| w.starts_with(char::is_uppercase) && w.chars().all(char::is_alphabetic);
    let fits = words::is_name(name)
        && name.contains(' ')
        && !name.contains([',', '&'])
        && !words::is_place(name)
        && word(town);
    fits.then(|| (name.to_string(), town.to_string()))
}

/// `Cid Dee, South University and Roof Institute`: one person.
fn lodged(line: &str) -> Option<Vec<(String, String)>> {
    let line = squeeze(line);
    // `Ann Bee / North College`
    let by = [" / ", " - "];
    let by = by.into_iter().find(|w| line.matches(w).count() == 1);
    let (name, mut place) = line.split_once(by.unwrap_or(", "))?;
    // `Ann Bee, Ph.D., Town Archive, Oslo, ann@x.org`
    while let Some((degree, rest)) = place.split_once(", ") {
        if !words::is_degree(degree) {
            break;
        }
        place = rest;
    }
    let mail = place.rsplit_once([',', ' ']).map(|(_, last)| last.trim());
    let mail = mail.filter(|m| words::emails(m).0 == [*m]);
    if let Some(mail) = mail {
        place = place[..place.len() - mail.len()].trim_end_matches([',', ' ']);
    }
    let person = |p: &str| words::is_name(p) && p.contains(' ') && !words::is_place(p);
    let mut others = place.split([',', '&']).flat_map(|p| p.split(" and "));
    let one = person(name)
        && words::is_place(place)
        && place.split_whitespace().count() <= 14
        && !place.contains(['@', ':', ';'])
        && !place.ends_with('.')
        && !others.any(|p| person(p.trim()));
    let place = match mail {
        Some(mail) => format!("{place} ({mail})"),
        None => place.to_string(),
    };
    one.then(|| vec![(name.to_string(), place)])
}

fn run_on(line: &str) -> Option<Vec<(String, String)>> {
    let line = squeeze(line);
    if let Some(found) = bracketed(&line) {
        return Some(found);
    }
    // `Ann Bee (ann@x.org), North College, Oslo`
    if let Some((name, rest)) = line.split_once(" (") {
        if let Some((mail, place)) = rest.split_once("), ") {
            let one = words::is_name(name) && name.contains(' ') && !mail.contains(' ');
            let short = place.split_whitespace().count() <= 14 && !place.contains('@');
            if one && short && mail.contains('@') && place.starts_with(char::is_uppercase) {
                return Some(vec![(name.to_string(), format!("{place} ({mail})"))]);
            }
        }
    }
    // `By …`, `Written by …`
    let (first, rest) = line.split_once(' ')?;
    let two = rest.split_once(' ').filter(|(second, _)| {
        words::head(&format!("{first} {second}")) == Some(words::Head::Names)
    });
    let headed = two.is_some() || words::head(first) == Some(words::Head::Names);
    let rest = two.map_or(rest, |(_, rest)| rest);
    let mut rest = if headed {
        rest.to_string()
    } else {
        line.clone()
    };
    let joint = [" and ", " und ", " et "]
        .iter()
        .find(|w| rest.contains(**w));
    let joint = joint.unwrap_or(&" and ").to_string();
    for word in [
        " with an appendix by ",
        " mit einem Anhang von ",
        " and ",
        " und ",
        " et ",
        " sowie ",
        "; ",
    ] {
        rest = rest.replace(word, " and ");
    }
    // `A. J. Pemberton, Kite and String Ltd., United Kingdom`
    if let Some((name, place)) = rest.split_once(", ") {
        let others = place.replace(" and ", ", ");
        let other = |p: &str| words::is_name(p.trim()) && p.trim().contains(' ');
        let company = place.split([',', ' ']).any(|w| {
            matches!(
                w.trim_end_matches('.').to_lowercase().as_str(),
                "ltd" | "inc" | "gmbh" | "llc" | "corp" | "co" | "plc" | "ag" | "srl"
            )
        });
        let one = company && others.split(',').filter(|p| other(p)).count() <= 1;
        if one && place.contains(" and ") && words::is_name(name) && name.contains(' ') {
            return Some(vec![(name.to_string(), place.replace(" and ", &joint))]);
        }
    }
    let mut out: Vec<(String, String)> = Vec::new();
    let rest = rest.replace(" and ", ", & ");
    for part in rest.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let next = part.starts_with("& ");
        let part = part.trim_start_matches("& ");
        // `A. Bee, North College, Isle of Dee`: the town is no person.
        let town = !next && out.last().is_some_and(|(_, place)| !place.is_empty());
        if words::is_name(part) && !town {
            out.push((part.to_string(), String::new()));
            continue;
        }
        // `Ann Bee, Ph.D.` has no place yet.
        if let Some((name, _)) = out.last_mut().filter(|(_, p)| p.is_empty()) {
            if words::is_degree(part) && !next {
                name.push_str(&format!(", {part}"));
                continue;
            }
        }
        // `Exam Results in Secondary School` is a title.
        let within = headed
            || words::is_name(part.split(" in ").next().unwrap_or_default()) && line.contains(',');
        let cut = [
            " of the ",
            " of ",
            " at ",
            " from ",
            " in ",
            " aus ",
            " vom ",
            " von der ",
            " de l’",
            " de la ",
            " à ",
        ]
        .iter()
        .filter(|w| within || **w != " in ")
        .filter_map(|w| {
            let (name, place) = part.split_once(w)?;
            let fits =
                words::is_name(name) && name.contains(' ') && place.starts_with(char::is_uppercase);
            fits.then(|| (name.to_string(), place.to_string()))
        })
        .next();
        match (cut, out.last_mut()) {
            (Some(found), _) => out.push(found),
            (None, Some(_)) if next => return None,
            (None, Some((_, place))) => {
                if !place.is_empty() {
                    place.push_str(", ");
                }
                place.push_str(part);
            }
            (None, None) => return None,
        }
    }
    // `Ann Bee and Cid Dee, North College`: both work there.
    if let Some(((_, place), before)) = out.split_last_mut() {
        if words::is_place(place) && before.iter().all(|(_, p)| p.is_empty()) {
            for (_, other) in before {
                other.clone_from(place);
            }
        }
    }
    let placed = out.iter().any(|(_, place)| !place.is_empty());
    let good = out.iter().all(|(name, place)| {
        name.contains(' ') && place.split_whitespace().count() <= 14 && !place.ends_with('.')
    });
    (placed && good).then_some(out)
}

/// Whether text is in Latin letters.
pub fn is_latin(text: &str) -> bool {
    let mut letters = text.chars().filter(|c| c.is_alphabetic());
    letters.all(|c| (c as u32) < 0x250 || (0x1E00..0x1F00).contains(&(c as u32)))
}

/// People with their degrees and places, each as the lines of an address:
/// `Prof A. Bee, PhD (North College), a@x.org; Dr C. Dee (Old Museum)`.
pub fn placed(line: &str) -> Option<Vec<Vec<String>>> {
    let mut out = Vec::new();
    for part in line.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let (name, rest) = part.split_once(" (")?;
        let (place, rest) = rest.split_once(')')?;
        let (first, degrees) = name.split_once(", ").unwrap_or((name, ""));
        let short = |d: &str| {
            words::is_degree(d)
                || !d.contains(' ')
                    && (2..=8).contains(&d.chars().count())
                    && d.chars().filter(|c| c.is_uppercase()).count() >= 2
        };
        let fits = words::is_name(first)
            && words::without_title(first).contains(' ')
            && degrees.split(", ").all(|d| d.is_empty() || short(d));
        if !fits {
            return None;
        }
        let mut lines = vec![name.to_string(), place.to_string()];
        let (mails, more) = words::emails(rest);
        if more.chars().any(char::is_alphanumeric) {
            return None;
        }
        lines.extend(mails);
        out.push(lines);
    }
    (!out.is_empty()).then_some(out)
}

/// An affiliation on one line.
pub fn describe(a: &Affiliation) -> String {
    [
        a.department.as_deref(),
        Some(a.institution.as_str()),
        a.address.as_deref(),
        a.city.as_deref(),
        a.region.as_deref(),
        a.postcode.as_deref(),
        a.country.as_deref(),
    ]
    .into_iter()
    .flatten()
    .filter(|p| !p.is_empty())
    .collect::<Vec<_>>()
    .join(", ")
}

/// How well an address fits a name.
/// How well what stands before the `@` fits a name, from 0 to 1.
pub fn fits_mail(name: &str, local: &str) -> f64 {
    match name_score(name, local) {
        0 => 0.0,
        s if s >= 10 => 1.0,
        _ => 0.6,
    }
}

pub fn name_score(name: &str, local: &str) -> usize {
    if let Some(score) = by_consonants(name, local) {
        return score;
    }
    let words: Vec<String> = fold(name)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    let pieces: Vec<&str> = local
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let mut score = 0;
    for word in words.iter().filter(|w| w.len() > 2) {
        // `brandstätter` is `brandstaetter` or `brandstatter` in an address.
        let loose = |s: &str| s.replace("ae", "a").replace("oe", "o").replace("ue", "u");
        if local.contains(word.as_str()) || loose(local).contains(&loose(word)) {
            score += 10 + word.len();
        } else if pieces.iter().any(|p| p.len() > 2 && word.starts_with(p)) {
            score += 5;
        }
    }
    let initials: String = words.iter().filter_map(|w| w.chars().next()).collect();
    if score == 0 && initials.len() > 1 && pieces.first() == Some(&initials.as_str()) {
        score = 3;
    }
    // `bo.ek` and `yli`: short names count when they stand there in full.
    if score == 0 && words.len() > 1 {
        let whole = pieces
            .iter()
            .filter(|p| p.len() == 2 && words.iter().any(|w| w == *p));
        let last = words.last().map(String::as_str).unwrap_or_default();
        let first: String = words[0].chars().take(1).collect();
        let joined = [format!("{first}{last}"), format!("{last}{first}")];
        if whole.count() > 0 || last.len() == 2 && joined.iter().any(|j| j == local) {
            score = 12;
        }
    }
    // Telling apart people of one family.
    if score > 0 {
        if let (Some(w), Some(p)) = (words.first(), pieces.first()) {
            if w.chars().next() == p.chars().next() {
                score += 1;
            }
        }
    }
    score
}

/// `ليلى الحمداني` and `l.hamdani`: Arabic, Persian and Hebrew write no short
/// vowels, so only the consonants can be compared.
fn by_consonants(name: &str, local: &str) -> Option<usize> {
    const LETTERS: &str = "بb تt ثt جj حh خk دd ذd رr زz سs شs صs ضd طt ظz غg فf قq كk لl مm نn \
        هh پp چc ژz گg کk בb גg דd הh זz חh טt כk ךk לl מm םm נn ןn סs פp ףp צz ץz קk רr שs תt";
    let sound = |c: char| {
        let mut pairs = LETTERS.split_whitespace().map(|p| p.chars());
        pairs.find_map(|mut p| (p.next() == Some(c)).then(|| p.next()).flatten())
    };
    if !name.chars().any(|c| sound(c).is_some()) {
        return None;
    }
    let bones = |word: &str| -> String {
        let mut out = String::new();
        for c in word.chars() {
            let c = sound(c).unwrap_or(c);
            let kept = c.is_ascii_alphabetic() && !"aeiouyw".contains(c);
            // `sh`, `kh`, `th`: the h is part of the sound before.
            let second = c == 'h' && out.ends_with(['s', 'k', 't', 'd', 'g', 'c']);
            if kept && !second && !out.ends_with(c) {
                out.push(c);
            }
        }
        out
    };
    let words: Vec<String> = name
        .split_whitespace()
        .map(|w| bones(w.strip_prefix("ال").unwrap_or(w)))
        .collect();
    let mut score = 0;
    for piece in local.split(|c: char| !c.is_alphanumeric()) {
        let piece = bones(piece.strip_prefix("al").unwrap_or(piece));
        if piece.len() > 1 && words.contains(&piece) {
            score += 10 + piece.len();
        }
    }
    Some(score)
}

pub fn is_symbol(mark: &str) -> bool {
    !mark.is_empty() && mark.chars().all(is_symbol_char)
}

pub fn is_symbol_char(c: char) -> bool {
    matches!(
        c,
        '*' | '∗'
            | '⁎'
            | '＊'
            | '†'
            | '‡'
            | '§'
            | '◇'
            | '♣'
            | '♠'
            | '♥'
            | '¶'
            | '‖'
            | '#'
            | '✉'
            | '⋆'
            | '★'
            | '✝'
            | '♦'
            | '♯'
            | '☯'
            | '¤'
            | '◊'
            | '⋄'
            | '♢'
            | '○'
            | '●'
            | '◦'
            | '∥'
            | '⊥'
            | '☆'
            | '△'
            | '▲'
            | '□'
            | '■'
            | '✦'
            | '✻'
    )
}

/// `Ann Bee (she/her)` holds a name and a remark.
fn without_pronouns(name: &str) -> (String, Option<String>) {
    const FIRST: &[&str] = &[
        "she", "he", "they", "ze", "xe", "elle", "il", "iel", "ella", "él", "sie", "er", "ela",
        "ele", "any",
    ];
    let found = name.match_indices('(').find_map(|(from, _)| {
        let to = from + name[from..].find(')')?;
        let inside = name[from + 1..to].trim();
        let first = inside.split(['/', ' ']).next()?.to_lowercase();
        let fits = FIRST.contains(&first.as_str()) && inside.contains('/') && inside.len() < 24;
        fits.then(|| (from, to, inside.to_string()))
    });
    match found {
        Some((from, to, inside)) => {
            let rest = format!("{}{}", name[..from].trim_end(), &name[to + 1..]);
            (rest, Some(inside))
        }
        None => (name.to_string(), None),
    }
}

/// The marks in a superscript: `1,2`, `a, *`, `1*`.
pub fn marks_of(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in text.split([',', '，', '、', ';', ' ', '\u{a0}', '(', ')']) {
        if let Some(all) = mark_range(part) {
            out.extend(all);
            continue;
        }
        let mut word = String::new();
        // `2a)` is `2` and `a)`, `2a` may be one.
        let ends = part.as_ptr() as usize - text.as_ptr() as usize + part.len();
        let digits = part.trim_end_matches(|c: char| c.is_ascii_lowercase());
        let two = text[ends..].starts_with(')')
            && part.len() == digits.len() + 1
            && !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit());
        if two {
            out.push(digits.to_string());
            out.push(part[digits.len()..].to_string());
            continue;
        }
        for c in part.chars() {
            if is_symbol_char(c) {
                if !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                let c = if matches!(c, '∗' | '⁎' | '＊') {
                    '*'
                } else {
                    c
                };
                match out.last_mut() {
                    Some(last) if last.starts_with(c) => last.push(c),
                    _ => out.push(c.to_string()),
                }
            } else {
                word.push(c);
            }
        }
        if !word.is_empty() {
            out.push(word);
        }
    }
    out
}

/// `1–3` is 1, 2 and 3.
fn mark_range(text: &str) -> Option<Vec<String>> {
    let (from, to) = text.split_once(['–', '-'])?;
    let digits = |s: &str| matches!(s.len(), 1 | 2) && s.bytes().all(|b| b.is_ascii_digit());
    if digits(from) && digits(to) {
        let (from, to): (u8, u8) = (from.parse().ok()?, to.parse().ok()?);
        return (from < to && to < 30).then(|| (from..=to).map(|n| n.to_string()).collect());
    }
    match (from.as_bytes(), to.as_bytes()) {
        ([a @ b'a'..=b'z'], [b @ b'a'..=b'z']) if a < b => {
            Some((*a..=*b).map(|c| char::from(c).to_string()).collect())
        }
        _ => None,
    }
}

/// `Ann Bee (a), Cid Dee (a, c)`: marks in brackets, raised.
fn in_brackets(text: &str) -> String {
    let small = |m: &str| {
        let mut chars = m.trim().chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => SCRIPTS.chars().skip(1).step_by(2).any(|s| s == c),
            _ => false,
        }
    };
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(" (") {
        out.push_str(before);
        rest = after;
        match after.split_once(')') {
            Some((marks, more)) if marks.split(',').all(small) => {
                for (n, mark) in marks.split(',').enumerate() {
                    let up = SCRIPTS.chars().collect::<Vec<_>>();
                    let up = up
                        .chunks(2)
                        .find(|p| p[1..].iter().any(|c| mark.trim() == c.to_string()));
                    if n > 0 {
                        out.push(',');
                    }
                    out.extend(up.and_then(|p| p.first()));
                }
                rest = more;
            }
            _ => out.push_str(" ("),
        }
    }
    out.push_str(rest);
    out
}

const SCRIPTS: &str = "⁰0¹1²2³3⁴4⁵5⁶6⁷7⁸8⁹9ᵃaᵇbᶜcᵈdᵉeᶠfᵍg";

/// `²` is 2.
pub fn small_digit(c: char) -> Option<char> {
    let mut all = SCRIPTS.chars();
    while let (Some(small), Some(large)) = (all.next(), all.next()) {
        if small == c {
            return large.is_ascii_digit().then_some(large);
        }
    }
    None
}

/// The plain digit or letter of a Unicode superscript.
pub fn unscript(c: char) -> Option<char> {
    let mut chars = SCRIPTS.chars();
    while let (Some(from), Some(to)) = (chars.next(), chars.next()) {
        if from == c {
            return Some(to);
        }
    }
    None
}

/// The word between the last two names.
fn is_and(text: &str) -> bool {
    matches!(
        text.to_lowercase().as_str(),
        "and"
            | "and/et"
            | "et/and"
            | "und"
            | "sowie"
            | "et"
            | "y"
            | "e"
            | "og"
            | "och"
            | "en"
            | "with"
            | "dan"
            | "és"
            | "ve"
            | "ja"
            | "și"
            | "и"
            | "та"
            | "và"
            | "και"
            | "eta"
            | "&"
    )
}

/// A name without what is left of the addresses and icons beside it.
fn tidy(name: &str) -> String {
    let mut name = squeeze(name);
    for empty in [
        "(ORCID: )",
        "(ORCID )",
        "(ORCID)",
        "[ORCID]",
        "ORCID:",
        "()",
        "( )",
        "[]",
        "<>",
        "(,",
        "✉",
    ] {
        name = name.replace(empty, "");
    }
    let name = squeeze(&name);
    // The word before a number that has gone to its own field.
    let bare = name.trim_end_matches(['.', ':', ' ']);
    match bare.rsplit_once(' ') {
        Some((before, "ORCID" | "ORCiD" | "orcid" | "iD")) => tidy(before),
        _ => name,
    }
}

/// `FRCX` after `PhD`: one more degree, even if we do not know it.
fn goes_on(person: &Person, text: &str) -> bool {
    let behind = person.author.name.rsplit_once(", ").map(|(_, d)| d);
    let short = |max: usize| (2..=max).contains(&text.chars().count()) && !text.contains(' ');
    let capitals = |n: usize| text.chars().take(n).filter(|c| c.is_uppercase()).count() == n;
    behind.is_some_and(words::is_degree) && short(8) && text.chars().skip(1).any(char::is_uppercase)
        || person.author.name.contains(' ') && short(6) && capitals(2)
}

/// What a line of authors is made of.
enum Piece {
    Text(String),
    Mark(String),
    Note(Vec<Block>),
    /// The name of a footnote that several persons share.
    Key(String),
    Email(String),
    Orcid(String),
    Url(String),
    End,
}

/// Reads a line of authors: names with their marks, footnotes and links.
pub fn persons(body: &[Inline]) -> Vec<Person> {
    if let Some(all) = han_list(&squeeze(&text::plain(body))) {
        let person = |(name, _)| {
            let mut person = Person::default();
            person.author.name = name;
            person
        };
        return all.into_iter().map(person).collect();
    }
    let together = together(body);
    let body = together.as_ref().map_or(body, |(list, _)| list);
    let mut all = inverted(body).unwrap_or_else(|| listed(body));
    if let Some((_, first)) = together {
        all.iter_mut().skip(first).for_each(|p| p.joined = true);
    }
    // `Ann Bee (corresponding author)`
    let alone = all.len() == 1;
    for author in all.iter_mut().map(|p| &mut p.author) {
        if let Some((name, town)) = in_town(&author.name).filter(|_| alone) {
            author.name = name;
            author
                .note
                .get_or_insert(vec![Inline::Text(format!("in {town}"))]);
        }
        // `Ann Bee and the Fjord Watch Volunteers`
        if let Some(group) = author
            .name
            .strip_prefix("the ")
            .filter(|g| words::is_group(g))
        {
            author.name = group.to_string();
        }
        if let Some((name, said)) = author.name.split_once(" (") {
            // `Ann Bee (4471102)`: the number of a student.
            let id = said.trim_end_matches(')');
            let number = id.len() >= 4 && id.bytes().all(|b| b.is_ascii_digit());
            if (number || words::is_person_code(id)) && said.len() > id.len() {
                author.name = name.to_string();
                continue;
            }
            if words::says_corresponding(said) && said.ends_with(')') {
                author.name = name.to_string();
                author.corresponding = true;
                continue;
            }
            // `Ann Bee (photographs)`: what she did, and not where.
            if is_part_done(id) && said.len() > id.len() {
                let part = vec![Inline::Text(id.to_string())];
                author.name = name.to_string();
                author.note.get_or_insert(part);
            }
        }
    }
    all
}

/// `text`, `photographs and maps`: words in small letters behind a name.
pub fn is_part_done(said: &str) -> bool {
    let small = |w: &str| w.chars().all(|c| c.is_lowercase() || c == '-');
    let list: Vec<&str> = said.split_whitespace().collect();
    (1..=4).contains(&list.len())
        && list.iter().all(|w| small(w) && w.chars().count() > 1)
        && list.iter().any(|w| w.chars().count() > 3)
        && !words::is_place(said)
        && !words::is_degree(said)
}

/// `Ann Bee (gemeinsam mit Cid Dee und Eva Fox)`: a list of names like any
/// other, and how many stand before the words. `None` when nobody is told this
/// way.
fn together(body: &[Inline]) -> Option<(Inlines, usize)> {
    #[derive(Default)]
    struct State {
        found: bool,
        inside: bool,
        after_text: bool,
    }
    fn open(body: &mut Inlines, state: &mut State) {
        for inline in body {
            match inline {
                Inline::Text(t) => {
                    if let Some(at) = words::together(t.as_str()).filter(|_| !state.found) {
                        let first = t[..at.start].trim().is_empty() && !state.after_text;
                        state.inside = t[at.clone()].contains('(');
                        t.replace_range(at, if first { "" } else { ", " });
                        state.found = true;
                    }
                    if let Some(at) = t.find(')').filter(|_| state.inside) {
                        t.replace_range(at..=at, "");
                        state.inside = false;
                    }
                    state.after_text |= !t.trim().is_empty();
                }
                Inline::Strong(b)
                | Inline::Emph(b)
                | Inline::SmallCaps(b)
                | Inline::Underline(b)
                | Inline::Colored(_, b) => open(b, state),
                _ => {}
            }
        }
    }
    let plain = text::plain_no_marks(body);
    let at = words::together(&plain)?;
    let before = listed(&[Inline::Text(plain[..at.start].to_string())]).len();
    let mut out = joined(body);
    let mut state = State::default();
    open(&mut out, &mut state);
    let names = listed(&out);
    let whole = |p: &Person| words::is_name(&p.author.name) && p.author.name.trim().contains(' ');
    let fits = state.found && !state.inside && names.len() > before && names.iter().all(whole);
    fits.then_some((out, before))
}

/// Texts that follow each other as one.
pub fn joined(body: &[Inline]) -> Inlines {
    let mut out = Inlines::new();
    for inline in body {
        match (out.last_mut(), inline) {
            (Some(Inline::Text(a)), Inline::Text(b)) => a.push_str(b),
            (Some(Inline::Text(a)), Inline::NoBreakSpace) => a.push(' '),
            (_, Inline::NoBreakSpace) => out.push(Inline::Text(" ".into())),
            _ => out.push(inline.clone()),
        }
    }
    out
}

/// `Bee, Ann; Dee, Cid` and `Bee, A., Dee, C. D.`: the family name first.
/// Every class wants it last.
fn inverted(body: &[Inline]) -> Option<Vec<Person>> {
    let text = text::plain_no_marks(body);
    if !text.contains(',') || text.contains(':') || text::count(&text) > 90 {
        return None;
    }
    let turn = |mut family: Person, given: Person| {
        let mut name = given.author.name.trim().to_string();
        name.push(' ');
        name.push_str(&family.author.name);
        family.author.name = name;
        family.marks.extend(given.marks);
        let (a, b) = (&mut family.author, given.author);
        a.email = a.email.take().or(b.email);
        a.orcid = a.orcid.take().or(b.orcid);
        a.note = a.note.take().or(b.note);
        a.url = a.url.take().or(b.url);
        family
    };
    if text.contains(';') {
        let parts = text::split(body, &|c| c == ';', false);
        let parts: Vec<_> = parts.into_iter().filter(|p| !text::is_blank(p)).collect();
        let mut out = Vec::new();
        for part in &parts {
            let mut two = listed(part).into_iter();
            let (Some(family), Some(given), None) = (two.next(), two.next(), two.next()) else {
                return None;
            };
            let short = |p: &Person| p.author.name.split_whitespace().count() <= 3;
            // `Ann Bee, Cid Dee; Eve Fay, Gil Hay` are four.
            let whole = |p: &Person| p.author.name.contains(' ');
            if whole(&family) && whole(&given) && words::is_given(&family.author.name) {
                return None;
            }
            let part = turn(family.clone(), given.clone());
            if !short(&family)
                || !short(&given)
                || words::is_degree(&given.author.name)
                || !words::is_name(&part.author.name)
            {
                return None;
            }
            out.push(part);
        }
        return (out.len() > 1).then_some(out);
    }
    // `Bee, A., Dee, C. D.`
    let all = listed(body);
    // `Bee, Ann`
    if let [family, given] = all.as_slice() {
        let last = given.author.name.as_str();
        let first = last.split_whitespace().next().unwrap_or_default();
        let one = turn(family.clone(), given.clone());
        if words::is_given(first)
            && last.split_whitespace().count() <= 2
            && family.author.name.split_whitespace().count() == 1
            && !words::is_given(&family.author.name)
            && family.marks.is_empty()
            && family.author.note.is_none()
            && words::is_name(&one.author.name)
        {
            return Some(vec![one]);
        }
    }
    let initials = |p: &Person| {
        let name = &p.author.name;
        !name.is_empty()
            && name
                .split([' ', '-'])
                .all(|w| w.ends_with('.') && w.chars().filter(|c| c.is_alphabetic()).count() <= 2)
    };
    let pairs = all.chunks(2);
    let fits = all.len() >= 2
        && pairs.clone().all(|p| match p {
            [family, given] => !initials(family) && initials(given),
            _ => false,
        });
    fits.then(|| {
        pairs
            .filter_map(|p| match p {
                [family, given] => Some(turn(family.clone(), given.clone())),
                _ => None,
            })
            .collect()
    })
}

/// `Ann #smallcaps[Bee] y Cid #smallcaps[Dee]` without the small capitals.
fn in_one_style(body: &[Inline]) -> Inlines {
    fn open(body: &[Inline], out: &mut Inlines) {
        for inline in body {
            match inline {
                Inline::SmallCaps(b) => open(b, out),
                _ => out.push(inline.clone()),
            }
        }
    }
    let mut out = Inlines::new();
    open(body, &mut out);
    joined(&out)
}

fn listed(body: &[Inline]) -> Vec<Person> {
    let mut pieces = Vec::new();
    match body.iter().any(|i| matches!(i, Inline::SmallCaps(_))) {
        true => cut(&in_one_style(body), &mut pieces),
        false => cut(body, &mut pieces),
    }
    let mut out: Vec<Person> = Vec::new();
    let mut current = Person::default();
    let mut name = String::new();
    let mut flush = |name: &mut String, current: &mut Person| {
        let text = tidy(name);
        let (text, pronouns) = without_pronouns(&text);
        if let Some(pronouns) = pronouns {
            current
                .author
                .note
                .get_or_insert(vec![Inline::Text(pronouns)]);
        }
        let text = text
            .trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '|' | '・' | '･'));
        // `Σπύρος Αγγελινάρας / Spyros Angelinaras`
        let both = text.split_once('/').and_then(|(a, b)| {
            let (a, b) = (a.trim(), b.trim());
            let one = words::is_name(a) && words::is_name(b) && is_latin(a) != is_latin(b);
            one.then(|| format!("{a} ({b})"))
        });
        let text = both.as_deref().unwrap_or(text);
        if is_and(text) {
            // `#h(1em) and #h(1em)` between two names.
            if let Some(last) = out.last_mut() {
                last.marks.append(&mut current.marks);
            }
        } else if words::is_degree(text)
            || words::is_membership(text)
            || out.last().is_some_and(|p| goes_on(p, text))
        {
            if let Some(last) = out.last_mut() {
                last.author.name.push_str(&format!(", {text}"));
                last.marks.append(&mut current.marks);
                let (old, new) = (&mut last.author, &mut current.author);
                old.note = old.note.take().or(new.note.take());
                old.email = old.email.take().or(new.email.take());
                old.orcid = old.orcid.take().or(new.orcid.take());
            }
        } else if !text.is_empty() {
            let mut person = std::mem::take(current);
            person.author.name = text.to_string();
            out.push(person);
        } else if let Some(last) = out.last_mut() {
            // A mark or note that came after the comma.
            last.marks.append(&mut current.marks);
            if last.author.note.is_none() {
                last.author.note = current.author.note.take();
            }
            last.author.email = last.author.email.take().or(current.author.email.take());
            last.author.orcid = last.author.orcid.take().or(current.author.orcid.take());
        }
        name.clear();
        *current = Person::default();
    };
    let start = pieces
        .iter()
        .find(|p| !matches!(p, Piece::Text(t) if t.trim().is_empty()));
    // `Jane Doe,¹ Ravi Menon,²`: the mark follows the comma.
    if !matches!(start, Some(Piece::Mark(_))) {
        for at in 1..pieces.len() {
            if matches!(pieces[at], Piece::Mark(_) | Piece::Note(_))
                && matches!(pieces[at - 1], Piece::End)
            {
                pieces.swap(at - 1, at);
            }
        }
    }
    let mut pieces = pieces.into_iter().peekable();
    while let Some(piece) = pieces.next() {
        match piece {
            // `Ann Bee¹ Email: ann@x.org`
            Piece::Text(t)
                if matches!(pieces.peek(), Some(Piece::Email(_)))
                    && words::head_prefix(&t).is_some_and(|(what, at)| {
                        what == words::Head::Contact && t[at..].trim().is_empty()
                    }) => {}
            Piece::Text(mut t) => {
                // `Ann Bee Email: ann@x.org`
                if matches!(pieces.peek(), Some(Piece::Email(_))) {
                    let end = t.trim_end_matches([':', ' ']).len();
                    let word = t[..end].rsplit(' ').next().unwrap_or_default();
                    if end < t.len() && words::head(word) == Some(words::Head::Contact) {
                        t.truncate(end - word.len());
                    }
                }
                // `Jane Doe¹ Ravi Menon²`: a mark ends a name, too, and so does a
                // note behind a whole name.
                let noted = current.author.note.is_some() && name.trim().contains(' ');
                if (!current.marks.is_empty() || noted)
                    && !name.trim().is_empty()
                    && t.chars().filter(|c| c.is_alphabetic()).count() > 3
                    && !words::is_degree(&t)
                {
                    flush(&mut name, &mut current);
                }
                name.push_str(&t);
            }
            Piece::Mark(m) => current.marks.extend(marks_of(&m)),
            Piece::Key(k) => current.marks.push(k),
            Piece::Email(m) => current.author.email = Some(m),
            Piece::Orcid(o) => current.author.orcid = Some(o),
            Piece::Url(u) => current.author.url = Some(u),
            Piece::Note(body) => {
                let line = text::footnote_text(&body);
                match &mut current.author.note {
                    Some(note) => {
                        // Two notes are two sentences.
                        let ended = text::plain(note).trim_end().ends_with(['.', '!', '?', ';']);
                        note.push(Inline::Text(if ended { " " } else { ". " }.into()));
                        note.extend(line);
                    }
                    slot => *slot = Some(line),
                }
            }
            Piece::End => flush(&mut name, &mut current),
        }
    }
    flush(&mut name, &mut current);
    out
}

fn cut(body: &[Inline], out: &mut Vec<Piece>) {
    for inline in body {
        match inline {
            Inline::Text(t) => cut_text(t, out),
            Inline::NoBreakSpace => out.push(Piece::Text(" ".into())),
            Inline::Break => out.push(Piece::End),
            Inline::Strong(b)
            | Inline::Emph(b)
            | Inline::SmallCaps(b)
            | Inline::Underline(b)
            | Inline::Overline(b)
            | Inline::Turned(_, b)
            | Inline::Colored(_, b)
            | Inline::Highlight(_, b) => cut(b, out),
            Inline::Super(b) => {
                let mark = match b.as_slice() {
                    [Inline::Math(tex)] => math_mark(tex),
                    _ => text::plain(b),
                };
                let id = words::orcid(&mark);
                match b.iter().find(|i| matches!(i, Inline::Footnote { .. })) {
                    // `[0000-0002-…]` behind the name, as in LNCS.
                    None if id.is_some() => {
                        let id = id.unwrap_or_default();
                        let more = mark.replace(&id, "").replace(['[', ']', '(', ')'], "");
                        if !squeeze(&more).is_empty() {
                            out.push(Piece::Mark(more));
                        }
                        out.push(Piece::Orcid(id));
                    }
                    Some(note) => cut(std::slice::from_ref(note), out),
                    None => out.push(Piece::Mark(mark)),
                }
            }
            Inline::Math(m) => match raised(m).or(Some(math_mark(m)).filter(|m| is_symbol(m))) {
                Some(mark) => out.push(Piece::Mark(mark)),
                None => out.push(Piece::Text(m.clone())),
            },
            Inline::Footnote { body, label, .. } => {
                out.push(Piece::Note(body.clone()));
                out.extend(label.clone().map(|l| Piece::Key(format!("note {l}"))));
            }
            Inline::FootnoteRef(label) => out.push(Piece::Key(format!("note {label}"))),
            Inline::Link { url, body } => {
                let text = text::plain(body);
                if let Some(id) = words::orcid(url) {
                    out.push(Piece::Orcid(id));
                    // The name itself, not the sign of ORCID behind it.
                    if words::is_name(&text) && text.trim().chars().count() > 3 {
                        cut(body, out);
                    }
                } else if let Some(mail) = url.strip_prefix("mailto:") {
                    out.push(Piece::Email(mail.to_string()));
                    if !text.contains('@') && words::is_name(&text) {
                        cut(body, out);
                    }
                } else {
                    out.push(Piece::Url(url.clone()));
                    cut(body, out);
                }
            }
            Inline::Code(t) => cut_text(t, out),
            _ => {}
        }
    }
}

/// `$dagger$` in place of the sign.
pub fn sign_in_maths(tex: &str) -> Option<Inlines> {
    let tex = tex.trim();
    if !tex.starts_with('\\') || tex.contains([' ', '^', '_', '{']) {
        return None;
    }
    let mark = math_mark(tex);
    is_symbol(&mark).then(|| vec![Inline::Text(mark)])
}

/// Names and marks that were typed as maths, `$"Ann Bee"^(1, *)$`, as the text
/// they are. `parts` are the words that stand in formulas.
pub fn unmath(tex: &str, parts: &[Inlines]) -> Option<Inlines> {
    const STYLES: &[&str] = &["text", "mathrm", "textrm", "mathit", "mathbf", "mathsf"];
    let mut rest = tex.trim();
    let mut out = Inlines::new();
    let mut word = Inlines::new();
    // The end of a group in braces that `text` begins with.
    fn group(text: &str) -> Option<(&str, &str)> {
        let mut depth = 0;
        for (at, c) in text.char_indices() {
            depth += i32::from(c == '{') - i32::from(c == '}');
            if depth == 0 {
                return (c == '}').then(|| (&text[1..at], &text[at + 1..]));
            }
        }
        None
    }
    let mut marks = 0;
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix('^') {
            let (mark, after) = match after.chars().next()? {
                '{' => group(after)?,
                '\\' => {
                    let end = after[1..]
                        .find(|c: char| !c.is_ascii_alphabetic())
                        .map_or(after.len(), |e| e + 1);
                    after.split_at(end)
                }
                c => after.split_at(c.len_utf8()),
            };
            let mark = raised(&format!("^{{{mark}}}"))?;
            // Whoever carries it is a word of a name, or nobody.
            let name = squeeze(&text::plain(&word));
            let last = name.split(' ').next_back().unwrap_or_default();
            let named = last.chars().count() > 1
                && last.chars().next().is_some_and(char::is_alphabetic)
                && !last.chars().all(char::is_lowercase);
            if !name.is_empty() && !named && !name.ends_with([',', '.', '&']) {
                return None;
            }
            out.append(&mut word);
            out.push(Inline::Super(vec![Inline::Text(mark)]));
            marks += 1;
            rest = after;
            continue;
        }
        let styled = rest.strip_prefix('\\').and_then(|r| {
            let after = STYLES.iter().find_map(|s| r.strip_prefix(s))?;
            after.starts_with('{').then(|| group(after))?
        });
        if let Some((inner, after)) = styled {
            let part = inner
                .strip_prefix(ir::MATH_PART)
                .and_then(|n| n.strip_suffix(ir::MATH_PART_END));
            match part {
                Some(n) => word.extend(parts.get(n.parse::<usize>().ok()?)?.iter().cloned()),
                None if inner.contains(['\\', '$', '^', '_', '{']) => return None,
                None => word.push(Inline::Text(inner.to_string())),
            }
            rest = after;
            continue;
        }
        let space = ["{}", "\\hspace{0pt}", "\\,", "\\;", "\\ "];
        if let Some(space) = space.iter().find(|s| rest.starts_with(**s)) {
            if space.len() == 2 && *space != "{}" {
                word.push(Inline::Text(" ".into()));
            }
            rest = &rest[space.len()..];
            continue;
        }
        match c {
            '\u{200b}' | '\u{200d}' | '\u{2060}' => {}
            '~' => word.push(Inline::Text(" ".into())),
            ' ' | ',' => word.push(Inline::Text(c.to_string())),
            _ => return None,
        }
        rest = &rest[c.len_utf8()..];
    }
    out.append(&mut word);
    (marks > 0).then_some(out)
}

/// The mark in maths that is nothing but raised: `$""^1$`, `$zws^(a, *)$`.
pub fn raised(tex: &str) -> Option<String> {
    let (base, mark) = tex.trim().split_once('^')?;
    let mut base = base.to_string();
    // Whatever carries the exponent must be empty.
    for empty in [
        "\\text",
        "\\mathrm",
        "\\hspace{0pt}",
        "\\",
        "\u{200b}",
        "~",
        "{",
        "}",
    ] {
        base = base.replace(empty, "");
    }
    let mark = math_mark(mark);
    let fits = base.trim().is_empty()
        && !mark.is_empty()
        && mark.split(',').all(|m| {
            m.chars().count() <= 3 && m.chars().all(|c| c.is_alphanumeric() || is_symbol_char(c))
        });
    fits.then_some(mark)
}

/// `^{1}`, `{}^{*}`, `^\dagger` as a plain mark.
pub fn math_mark(tex: &str) -> String {
    let mut tex = tex.to_string();
    // The style of a mark says nothing: `^{\mathrm{a}, *}`.
    while let Some(at) = tex.find("\\textcolor") {
        let end = tex[at..].find("}{").map_or(tex.len(), |e| at + e + 1);
        tex.replace_range(at..end, "");
    }
    for style in [
        "\\mathrm", "\\mathbf", "\\mathit", "\\mathsf", "\\textrm", "\\text",
    ] {
        tex = tex.replace(&format!("{style}{{"), "{");
    }
    let tex = tex
        .replace("\\dagger", "†")
        .replace("\\ddagger", "‡")
        .replace("\\Diamond", "◇")
        .replace("\\diamond", "◇")
        .replace("\\bigstar", "★")
        .replace("\\clubsuit", "♣")
        .replace("\\spadesuit", "♠")
        .replace("\\heartsuit", "♥")
        .replace("\\S", "§")
        .replace("\\P", "¶")
        .replace("\\ast", "*")
        .replace("\\star", "*");
    tex.chars()
        .filter(|c| !matches!(c, '{' | '}' | '^' | '\\' | ' '))
        .collect()
}

fn cut_text(text: &str, out: &mut Vec<Piece>) {
    // `(ann@x.org), Cid Dee (…)`: the address of the one before the comma.
    if let Some((before, (mail, after))) = text
        .split_once('(')
        .and_then(|(b, rest)| Some((b, rest.split_once(')')?)))
    {
        if mail.contains('@') && words::emails(mail).0 == [mail] {
            cut_text(before, out);
            out.push(Piece::Email(mail.to_string()));
            cut_text(after, out);
            return;
        }
    }
    let (mails, text) = if text.contains('@') {
        words::emails(text)
    } else {
        (Vec::new(), text.to_string())
    };
    // `, Cid Dee (0000-…)`: what stands before it ends the one above.
    if let Some(id) = words::orcid(&text) {
        if let Some((before, after)) = text.split_once(&id) {
            cut_text(before, out);
            out.push(Piece::Orcid(id.clone()));
            cut_text(after, out);
            out.extend(mails.into_iter().map(Piece::Email));
            return;
        }
    }
    // `Ann Bee @annbee`
    let handle = |w: &&str| w.len() > 2 && w.starts_with('@') && !w.contains('.');
    let handles: Vec<&str> = text.split_whitespace().filter(handle).collect();
    for word in &handles {
        out.push(Piece::Note(vec![Block::Par(vec![Inline::Text(
            word.to_string(),
        )])]));
    }
    let kept = handles.iter().fold(text.clone(), |t, w| t.replace(w, ""));
    // `Kenta YAMAMOTO　　Aoi SASAKI`
    let latin = kept.contains(|c: char| c.is_ascii_alphabetic());
    let kept = match latin || kept.contains("\u{3000}\u{3000}") {
        true => kept
            .replace("\u{3000}\u{3000}", &GAP.to_string())
            .replace('\u{3000}', &GAP.to_string()),
        false => kept,
    };
    // Set apart by commas, semicolons, dots, gaps or the word `and`.
    let mut text = format!(" {kept} ");
    for word in [
        "and", "AND", "und", "UND", "et", "ET", "with", "&", "and/et", "et/and",
    ] {
        text = text.replace(&format!(" {word} "), &format!(" {GAP} "));
    }
    for word in [
        "y", "e", "og", "och", "en", "a", "i", "és", "ja", "ve", "și", "и", "і", "та", "И", "Y",
        "dan", "và", "και", "eta", "dhe", "ir", "un",
    ] {
        // These also stand inside names, as in `Ortega y Gasset`.
        let at = format!(" {word} ");
        if let Some((before, after)) = text.clone().split_once(&at) {
            let left = before
                .rsplit([',', ';', '·', '•', '|', '\n', GAP])
                .next()
                .unwrap_or_default();
            let right = after.split([',', ';', '·', '•', '|', '\n', GAP]).next();
            let words = |s: &str| s.split_whitespace().count();
            // `Ann Bee, MSc og Cid Dee`
            let degree = words::is_degree(left.trim());
            if (words(left) != 1 || degree) && words(right.unwrap_or_default()) != 1 {
                text = format!("{before} {GAP} {after}");
            }
        }
    }
    // `ANN BEE - CID DEE`
    for by in [" - ", " – ", " — "] {
        let full =
            |t: &str| t.trim().is_empty() || t.trim().contains(' ') && words::is_name(t.trim());
        if text.contains(by) && text.split([GAP, ',']).flat_map(|p| p.split(by)).all(full) {
            text = text.replace(by, &format!(" {GAP} "));
        }
    }
    let mut chars: Vec<char> = in_brackets(&text).chars().collect();
    chars.remove(0);
    chars.pop();
    // `Ann Bee ^1`, typed as in other languages
    let mut at = 0;
    while at + 1 < chars.len() {
        if chars[at] == '^' && chars[at + 1].is_ascii_digit() {
            chars.remove(at);
            while at > 0 && chars[at - 1] == ' ' {
                chars.remove(at - 1);
                at -= 1;
            }
        }
        at += 1;
    }
    // `林知夏、阿依古丽·买买提`: the dot is part of a name.
    let far = |c: Option<&char>| c.is_some_and(|&c| words::is_east_asian(c));
    let other = chars
        .iter()
        .any(|&c| matches!(c, '、' | '，' | ',' | ';' | GAP));
    let dots = chars.iter().filter(|c| matches!(c, '·' | '・')).count();
    let long = chars
        .split(|c| matches!(c, '·' | '・'))
        .any(|p| p.iter().filter(|c| c.is_alphabetic()).count() > 3);
    let inner = |i: usize| {
        i > 0 && far(chars.get(i - 1)) && far(chars.get(i + 1)) && (other || dots == 1 && long)
    };
    let mut word = String::new();
    let push = |word: &mut String, out: &mut Vec<Piece>| {
        if !word.is_empty() {
            out.push(Piece::Text(std::mem::take(word)));
        }
    };
    for (i, &c) in chars.iter().enumerate() {
        let next = chars.get(i + 1);
        if matches!(c, '·' | '・') && inner(i) {
            word.push(c);
        } else if matches!(
            c,
            ',' | ';' | '·' | '•' | '|' | GAP | '，' | '、' | '،' | '؛' | '\n'
        ) {
            push(&mut word, out);
            out.push(Piece::End);
        } else if is_symbol_char(c) {
            push(&mut word, out);
            // `Ann Bee**` has one mark, not two.
            match out.last_mut() {
                Some(Piece::Mark(m)) if i > 0 && chars[i - 1] == c && m.ends_with(c) => m.push(c),
                _ => out.push(Piece::Mark(c.to_string())),
            }
        } else if let Some(d) = unscript(c) {
            push(&mut word, out);
            out.push(Piece::Mark(d.to_string()));
        } else if c.is_ascii_digit()
            && (word.ends_with(char::is_alphabetic) || word.is_empty())
            && next.is_none_or(|n| !n.is_ascii_digit())
        {
            // `Jane Doe1`, set without a superscript.
            push(&mut word, out);
            out.push(Piece::Mark(c.to_string()));
        } else {
            word.push(c);
        }
    }
    push(&mut word, out);
    out.extend(mails.into_iter().map(Piece::Email));
}

/// Fits a note to its author: an affiliation, an address, or real remarks.
pub fn read_note(person: &mut Person, people_affiliations: &mut Vec<(Affiliation, String)>) {
    let Some(note) = person.author.note.take() else {
        return;
    };
    let mut mails = Vec::new();
    let mut line = String::new();
    for inline in &note {
        if let Inline::Link { url, .. } = inline {
            if let Some(mail) = url.strip_prefix("mailto:") {
                mails.push(mail.to_string());
                continue;
            }
        }
        line.push_str(&text::plain(std::slice::from_ref(inline)));
    }
    // `Ann Bee is a lecturer at the School of Economics; ann@x.org`
    let (_, bare) = words::emails(&line);
    let places: Vec<bool> = (words::sentences(&bare).iter())
        .map(|s| words::is_place(s))
        .collect();
    let one = places.first() == Some(&true) || places.iter().filter(|p| **p).count() == 1;
    // `Ann Bee teaches music at North School`
    let mut verbs = bare.match_indices(' ').map(|(at, _)| at).filter(|&at| {
        let verb = bare[at + 1..].split(' ').next().unwrap_or_default();
        words::WORKS.contains(&verb)
    });
    let named = verbs
        .next()
        .filter(|&at| one && at < 60 && refers(&bare[..at], &person.author.name));
    if let Some(place) = named.and_then(|at| words::works_at(&bare[at + 1..])) {
        people_affiliations.push((words::affiliation(&place), String::new()));
        let mail = words::emails(&line).0.into_iter().next();
        person.author.email = person.author.email.take().or(mail);
        let bare = super::page::without_empty(&bare).replace(" .", ".");
        let mut bare = bare.trim_end_matches([';', ',', '.', ':', ' ']);
        // `… Leeds, UK. Email:` without what it held.
        if let Some((before, word)) = bare.rsplit_once(['.', ';', ',']) {
            if words::head(word.trim()).is_some() {
                bare = before.trim_end_matches([';', ',', '.', ' ']);
            }
        }
        person.author.note = Some(vec![Inline::Text(bare.to_string())]);
        return;
    }
    // His place has been read out of the sentence.
    if words::works_at(&line).is_some() {
        person.author.note = Some(note);
        return;
    }
    let (found, rest) = words::emails(&line);
    // `North College, 12 Moat, E-Mail: ann@x.org (Korrespondenz)`
    let rest = match rest.trim_end_matches(['.', ' ']).rsplit_once('(') {
        Some((before, inside))
            if inside.ends_with(')')
                && inside.split_whitespace().count() < 4
                && words::says_corresponding(inside) =>
        {
            person.author.corresponding = true;
            before.trim_end().to_string()
        }
        _ => rest,
    };
    let rest = super::page::without_empty(&rest);
    let rest = match rest
        .trim_end_matches([':', ' '])
        .rsplit_once([',', ';', '.'])
    {
        Some((before, word)) if words::head(word.trim()) == Some(words::Head::Contact) => {
            before.trim_end().to_string()
        }
        _ => rest,
    };
    mails.extend(found);
    if person.author.email.is_none() && !mails.is_empty() {
        // `{a.bee, c.dee}@x.org` below each of the two
        let own = |m: &String| {
            let local = fold(m.split('@').next().unwrap_or_default());
            name_score(&person.author.name, &local) > 0
        };
        let at = mails.iter().position(own).unwrap_or(0);
        person.author.email = Some(mails.remove(at));
    } else if mails
        .iter()
        .any(|m| person.author.email.as_ref() != Some(m))
    {
        person.author.note = Some(note);
        return;
    }
    if words::says_corresponding(&rest) {
        person.author.corresponding = true;
    }
    if words::says_equal(&rest) {
        person.author.equal_contribution = true;
    }
    let rest = match words::orcid(&rest) {
        Some(id) if person.author.orcid.is_none() => {
            let mut left = rest.replace(&id, "");
            for word in [
                "https://orcid.org/",
                "orcid.org/",
                "ORCID iD",
                "ORCID",
                "ORCiD",
                "Orcid",
            ] {
                left = left.replace(word, "");
            }
            person.author.orcid = Some(id);
            // `Uniwersytet; e-mail: ; : .` without what they held.
            let parts = left.split(';').map(str::trim);
            let said = |p: &&str| p.chars().any(char::is_alphanumeric) && !only_filler(p);
            parts.filter(said).collect::<Vec<_>>().join("; ")
        }
        _ => rest,
    };
    // `E-mail address: a@b.org (A. Bee)`, as Elsevier's notes end.
    let rest = match rest.trim_end_matches(['.', ' ']).rsplit_once('(') {
        Some((before, inside))
            if person.author.email.is_some()
                && inside.ends_with(')')
                && refers(inside, &person.author.name) =>
        {
            before.trim_end().to_string()
        }
        _ => rest,
    };
    // The parts that say more than who to write to.
    let mut left = Vec::new();
    let mut told = false;
    for sentence in words::sentences(&rest) {
        let sentence = sentence.trim().trim_end_matches(['.', ':', ',', ';', ' ']);
        // `Address for correspondence: …; email:`
        let whole = sentence;
        let sentence = match words::head_prefix(sentence) {
            Some((_, at)) => {
                let sentence = sentence[at..].trim();
                match sentence.rsplit_once(';') {
                    Some((place, word)) if words::head(word).is_some() => place.trim(),
                    _ => sentence,
                }
            }
            None => sentence,
        };
        if sentence.is_empty() {
            continue;
        }
        if words::says_equal(sentence) {
            // The flag says it.
            continue;
        }
        // `To whom enquiries should be sent: a@x.org, +1 555 0100`
        if words::says_corresponding(sentence) && sentence.split_whitespace().count() < 16 {
            let number = sentence
                .rsplit([',', ':'])
                .next()
                .unwrap_or_default()
                .trim();
            let digits = number.chars().filter(char::is_ascii_digit).count();
            if digits > 6 && !number.contains(char::is_alphabetic) {
                left.push(number.to_string());
                continue;
            }
        }
        // Thanks, helpers and mistakes stay together, whatever they name.
        if words::tells(whole) || words::is_vita(whole) {
            told = true;
            left.push(whole.to_string());
            continue;
        }
        let post = words::post_at(sentence);
        let sentence = post.map_or(sentence, |(_, place)| place);
        if let Some((post, _)) = post {
            left.push(post.to_string());
        }
        let lodged = words::is_place(sentence) && !words::says_thanks(sentence)
            || words::is_firm(sentence)
            || person.author.email.is_some() && words::is_address(sentence);
        if lodged
            && !words::is_status(sentence)
            && sentence.split_whitespace().count() <= 16
            && !(told && words::is_plain_talk(sentence))
        {
            people_affiliations.push((words::affiliation(sentence), String::new()));
        } else if !only_filler(sentence) {
            left.push(whole.to_string());
        }
    }
    if !left.is_empty() {
        let mut line = left.join(". ");
        if rest.trim_end().ends_with('.') {
            line.push('.');
        }
        person.author.note = Some(vec![Inline::Text(line)]);
    }
}

/// Whether only words are left that the class prints itself.
pub fn only_filler(text: &str) -> bool {
    text::tokens(text).iter().all(|t| {
        words::FILLER.contains(&t.as_str())
            || matches!(
                t.as_str(),
                "correspondante" | "autrice" | "a" | "the" | "for" | "for2" | "first" | "co"
            )
    }) || (words::says_corresponding(text) || words::says_equal(text)) && text::count(text) <= 8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Inline {
        Inline::Text(s.into())
    }

    #[test]
    fn a_line_of_authors() {
        let line = vec![
            t("Aurélie "),
            Inline::SmallCaps(vec![t("Desrochers-Lévêque")]),
            Inline::Super(vec![t("1")]),
            t(", Gaëtan "),
            Inline::SmallCaps(vec![t("Kermorvan")]),
            Inline::Super(vec![t("2")]),
            t(" et Zoé "),
            Inline::SmallCaps(vec![t("Thiébaut")]),
            Inline::Super(vec![t("1,*")]),
        ];
        let found = persons(&line);
        let names: Vec<_> = found.iter().map(|p| p.author.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Aurélie Desrochers-Lévêque",
                "Gaëtan Kermorvan",
                "Zoé Thiébaut"
            ]
        );
        assert_eq!(found[2].marks, ["1", "*"]);
    }

    #[test]
    fn marks_in_maths() {
        assert_eq!(raised("^{1,2}").as_deref(), Some("1,2"));
        assert_eq!(raised("\\text{}^\\dagger").as_deref(), Some("†"));
        assert_eq!(raised("n^2"), None);
        assert_eq!(raised("^{\\text{circle}}"), None);
    }

    #[test]
    fn plain_strings() {
        let names = |s: &str| -> Vec<String> {
            persons(&[t(s)])
                .into_iter()
                .map(|p| p.author.name)
                .collect()
        };
        assert_eq!(
            names("Jane Doe, John Roe and Max Moe"),
            ["Jane Doe", "John Roe", "Max Moe"]
        );
        assert_eq!(
            names("Jane Doe, Jr., John Roe, PhD"),
            ["Jane Doe, Jr.", "John Roe, PhD"]
        );
        assert_eq!(names("Jane Doe¹, John Roe²"), ["Jane Doe", "John Roe"]);
        assert_eq!(names("Jane Doe¹ John Roe²"), ["Jane Doe", "John Roe"]);
        assert_eq!(names("Anne et Max"), ["Anne", "Max"]);
    }

    #[test]
    fn addresses_find_their_author() {
        let mut people = People {
            persons: persons(&[t("Liisbet Kask, Duarte Figueira, Agnes Reinhold")]),
            ..Default::default()
        };
        let open = people.mails(
            ["reinhold@x.org", "kask@x.org", "df@x.org"]
                .map(String::from)
                .to_vec(),
            None,
        );
        assert!(open.is_empty());
        assert_eq!(
            people.persons[0].author.email.as_deref(),
            Some("kask@x.org")
        );
        assert_eq!(people.persons[1].author.email.as_deref(), Some("df@x.org"));
        assert_eq!(
            people.persons[2].author.email.as_deref(),
            Some("reinhold@x.org")
        );
    }
}
