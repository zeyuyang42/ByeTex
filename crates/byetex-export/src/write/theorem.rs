//! Theorem environments, numbered the way the author's PDF numbers them.
//!
//! The model knows the number each theorem shows. From these we work out the
//! scheme (which environments share a counter, whether it restarts in each
//! section), declare it, and correct the few numbers that do not follow it.

use std::collections::BTreeMap;

use super::zones::Zone;
use super::Writer;
use crate::ir::{Block, Inline, Theorem};

/// What the whole paper needs, worked out before anything is printed.
#[derive(Debug, Default)]
pub struct Plan {
    class: &'static str,
    /// Class options that set the scheme.
    pub options: Vec<&'static str>,
    /// Environments that the class defines, where their words are the author's.
    pub(super) theirs: &'static [&'static str],
    /// Environments in order of appearance.
    envs: Vec<Env>,
    /// The class's environment whose counter all use.
    base: Option<&'static str>,
    /// 0: counted through the paper, 1: by section, 2: by subsection.
    within: usize,
    /// Per theorem in document order.
    uses: Vec<Use>,
    /// Theorems printed so far.
    next: usize,
    /// Some proof is an environment, which ends with the sign of the class.
    pub(super) proofs: bool,
    /// Some theorem stands in the appendix.
    in_appendix: bool,
}

#[derive(Debug)]
struct Env {
    name: String,
    word: String,
    kind: String,
    numbered: bool,
    /// Environment whose counter this one uses.
    base: usize,
    /// Environment that it is counted within, as in "Claim 3.1" in Theorem 3.
    under: Option<usize>,
    /// Some statement of this kind is in italics, some is not.
    italic: bool,
    upright: bool,
    style: usize,
}

#[derive(Debug, Clone, Default)]
struct Use {
    env: usize,
    /// The word and number that the reader sees.
    shown: (String, Option<String>),
    fix: Fix,
}

#[derive(Debug, Clone, Default, PartialEq)]
enum Fix {
    #[default]
    None,
    /// The counter jumps to this value.
    Set(u64),
    /// The number is not one the counter can print.
    Tag(String),
}

enum Event {
    /// Level and, where known, the number.
    Section(usize, Option<u64>),
    /// Sections count in another way from here.
    Zone(Zone),
    Theorem {
        env: usize,
        number: Option<String>,
    },
}

const DEFINITIONS: &[&str] = &[
    "definition",
    "example",
    "assumption",
    "axiom",
    "condition",
    "problem",
    "exercise",
    "question",
    "notation",
    "construction",
    "criterion",
];
const REMARKS: &[&str] = &["remark", "note", "observation", "fact", "claim"];

/// Formulas alone do not tell whether a statement is in italics.
fn has_words(body: &[Block]) -> bool {
    fn said(i: &Inline) -> bool {
        match i {
            Inline::Text(t) => t.contains(char::is_alphabetic),
            Inline::Emph(b) | Inline::Strong(b) | Inline::Quoted(b) => b.iter().any(said),
            _ => false,
        }
    }
    body.iter()
        .any(|b| matches!(b, Block::Par(p) if p.iter().any(said)))
}

/// Order in which the styles are declared.
fn style(kind: &str) -> usize {
    if DEFINITIONS.contains(&kind) {
        1
    } else if REMARKS.contains(&kind) {
        2
    } else {
        0
    }
}

impl Plan {
    /// `theirs` are the environments the class defines and counts itself.
    pub fn new(body: &[Block], class: &'static str, theirs: &'static [&'static str]) -> Self {
        let mut plan = Self {
            class,
            theirs,
            ..Self::default()
        };
        let theirs_too = |name: &str| theirs.contains(&name);
        let mut events = Vec::new();
        plan.collect(body, &mut events);
        let italics = plan.envs.iter().any(|e| style(&e.kind) == 0 && e.italic);
        for env in &mut plan.envs {
            env.style = match style(&env.kind) {
                // Upright only where the author makes the difference.
                0 if italics && !env.italic => 1,
                1 | 2 if env.italic && !env.upright => 0,
                style => style,
            };
        }
        // These two classes can count as the paper does.
        let flexible = matches!(class, "acmart" | "llncs");
        let find = |plan: &Self, theirs: &[&str]| {
            let counted: Vec<usize> = (0..plan.envs.len())
                .filter(|&e| {
                    let env = &plan.envs[e];
                    env.numbered && env.under.is_none() && !theirs.contains(&env.name.as_str())
                })
                .collect();
            let simple = class == "llncs";
            let mut best = (usize::MAX, 0, vec![0; plan.envs.len()]);
            for within in 0..if simple { 2 } else { 3 } {
                let groups = groupings(&counted, plan.envs.len());
                for groups in groups.into_iter().take(if simple { 2 } else { usize::MAX }) {
                    let fixes = simulate(&events, &groups, &counted, within);
                    let wrong = cost(&events, &fixes, &groups, &counted);
                    if wrong < best.0 {
                        best = (wrong, within, groups);
                    }
                }
            }
            (counted, best)
        };
        let theirs: &[&str] = if flexible { &[] } else { plan.theirs };
        let (mut counted, mut best) = find(&plan, theirs);
        if best.0 > 0 {
            let under = nested(&events, &best.2, plan.envs.len());
            if under.iter().any(Option::is_some) {
                for (env, under) in plan.envs.iter_mut().zip(under) {
                    env.under = under.filter(|_| env.numbered);
                    // The class's own has a counter of its own.
                    if class == "llncs" && env.under.is_some() && theirs_too(&env.name) {
                        env.name.push_str("env");
                    }
                }
                (counted, best) = find(&plan, theirs);
            }
        }
        let (wrong, within, groups) = best;
        let shared = counted.windows(2).all(|p| groups[p[0]] == groups[p[1]]);
        match class {
            // The class counts all of them together by section, and leaves
            // alone what the paper defines first.
            "acmart" => {
                let reworded = plan.envs.iter().any(|e| plan.is_reworded(&e.name, &e.word));
                let own = counted
                    .iter()
                    .any(|&e| !plan.theirs.contains(&plan.envs[e].name.as_str()));
                // `Corollary 3.4.1` hangs on Theorem 3.4.
                let own = own || plan.envs.iter().any(|e| e.under.is_some());
                let other = own || wrong > 0 || within != 1 || !shared;
                if reworded || !counted.is_empty() && other {
                    plan.theirs = &[];
                    // The class's own ones count by a `theorem` of its own.
                    plan.options.push("acmthm=false");
                }
            }
            "llncs" => {
                let used = plan
                    .envs
                    .iter()
                    .any(|e| e.numbered && plan.theirs.contains(&e.name.as_str()));
                if used && within == 1 {
                    plan.options.push("envcountsect");
                }
                if used && shared && counted.len() > 1 {
                    plan.options.push("envcountsame");
                }
            }
            _ => {}
        }
        plan.within = within;
        for (used, fix) in plan
            .uses
            .iter_mut()
            .zip(simulate(&events, &groups, &counted, within))
        {
            // Where the class counts lemmas its own way, a claim that goes on
            // with the paper's joint number stands alone with it.
            let joint = plan
                .envs
                .iter()
                .enumerate()
                .any(|(e, env)| env.numbered && env.under.is_none() && !counted.contains(&e));
            used.fix = match fix {
                Fix::Set(_) if joint => Fix::None,
                fix => fix,
            };
        }
        // The counter belongs to the environment that is declared first.
        for e in 0..plan.envs.len() {
            plan.envs[e].base = counted
                .iter()
                .copied()
                .filter(|&o| groups[o] == groups[e])
                .min_by_key(|&o| (plan.envs[o].style, plan.envs[o].kind != "theorem", o))
                .filter(|_| counted.contains(&e))
                .unwrap_or(e);
        }
        // acmart hangs what the paper lacks on a counter of this name.
        if class == "acmart" && plan.theirs.is_empty() {
            let main = |e: usize| plan.envs[e].name == "theorem";
            if let Some(main) = counted.iter().copied().find(|&e| main(e)) {
                for &e in counted.iter().filter(|&&e| groups[e] == groups[main]) {
                    plan.envs[e].base = main;
                }
            }
        }
        // All of them count as the class's `theorem` then.
        if plan.options.contains(&"envcountsame") {
            plan.base = Some("theorem");
        }
        plan
    }

    /// Whether `2.1` stands for the first theorem of section 2.
    pub fn by_section(&self) -> bool {
        let dotted = |u: &Use| {
            let number = u.shown.1.as_deref().unwrap_or_default();
            number.contains('.') && !number.starts_with('@') && self.envs[u.env].under.is_none()
        };
        (self.within > 0 || self.uses.iter().any(dotted)) && self.envs.iter().any(|e| e.numbered)
    }

    fn base(&self, env: &Env) -> &str {
        match self.base {
            Some(base) if env.numbered && env.under.is_none() => base,
            _ => &self.envs[env.base].name,
        }
    }

    fn collect(&mut self, blocks: &[Block], events: &mut Vec<Event>) {
        for block in blocks {
            match block {
                Block::Heading {
                    level,
                    numbered: true,
                    count,
                    ..
                } => events.push(Event::Section(
                    *level,
                    level.checked_sub(1).and_then(|i| count.get(i)).copied(),
                )),
                Block::AppendixStart => events.push(Event::Zone(Zone::Letters)),
                Block::Series(series) => events.push(Event::Zone(Zone::Own(series.clone()))),
                Block::Theorem(t) if t.kind == "proof" => {
                    self.proofs = true;
                    self.collect(&t.body, events);
                }
                Block::Theorem(t) => {
                    let env = self.env(t);
                    events.push(Event::Theorem {
                        env,
                        number: t.number.clone().filter(|_| t.numbered),
                    });
                    self.uses.push(Use {
                        env,
                        shown: (t.word.clone(), t.number.clone()),
                        fix: Fix::None,
                    });
                    if events.iter().any(|e| matches!(e, Event::Zone(_))) {
                        self.in_appendix = true;
                    }
                    self.collect(&t.body, events);
                }
                Block::Align(_, inner) | Block::Boxed(inner) => self.collect(inner, events),
                Block::Quote { body, .. } => self.collect(body, events),
                Block::Figure(figure) => {
                    self.collect(&figure.body, events);
                    for panel in &figure.panels {
                        self.collect(&panel.body, events);
                    }
                }
                Block::Grid(grid) => {
                    for cell in &grid.cells {
                        self.collect(&cell.body, events);
                    }
                }
                Block::List(list) => {
                    for item in &list.items {
                        self.collect(&item.body, events);
                    }
                }
                Block::Terms(items) | Block::Pairs(items) => {
                    for (_, body) in items {
                        self.collect(body, events);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.envs.iter().map(|e| e.name.as_str())
    }

    /// Whether the class has this environment, but with another word.
    fn is_reworded(&self, name: &str, word: &str) -> bool {
        self.theirs.contains(&name) && !word.trim().eq_ignore_ascii_case(name)
    }

    fn env(&mut self, t: &Theorem) -> usize {
        let same = |e: &Env| e.word == t.word && e.numbered == t.numbered;
        if let Some(found) = self.envs.iter().position(same) {
            let words = has_words(&t.body);
            self.envs[found].italic |= t.italic && words;
            self.envs[found].upright |= !t.italic && words;
            return found;
        }
        // Two words of one family need two names.
        let mut name = t.kind.clone();
        if !t.numbered && self.envs.iter().any(|e| e.name == name) {
            name.push('*');
        }
        // llncs prints no numbers for claims.
        let class_numbers = !(self.class == "llncs" && name == "claim");
        if self.theirs.contains(&name.as_str()) && t.numbered != class_numbers {
            name.push_str(if t.numbered { "env" } else { "*" });
        }
        let fixed = !matches!(self.class, "acmart" | "llncs") && self.is_reworded(&name, &t.word);
        if fixed || self.envs.iter().any(|e| e.name == name) {
            name = crate::lower::theorem::slug(&t.word);
        }
        if super::class::is_taken(self.class, &name) {
            name.push_str("env");
        }
        while self.envs.iter().any(|e| e.name == name) {
            name.push('x');
        }
        let words = has_words(&t.body);
        self.envs.push(Env {
            name,
            word: t.word.clone(),
            kind: t.kind.clone(),
            numbered: t.numbered,
            base: 0,
            under: None,
            italic: t.italic && (words || style(&t.kind) == 0),
            upright: !t.italic && words,
            style: 0,
        });
        self.envs.len() - 1
    }
}

/// Ways to share counters among the environments, simplest first: each its
/// own, all one, then everything in between.
fn groupings(counted: &[usize], total: usize) -> Vec<Vec<usize>> {
    let own: Vec<usize> = (0..total).collect();
    let Some(&first) = counted.first() else {
        return vec![own];
    };
    let mut one = own.clone();
    for &e in counted {
        one[e] = first;
    }
    let mut out = vec![one, own.clone()];
    if counted.len() <= 7 {
        // All set partitions, grown one environment at a time.
        let mut partial = vec![own];
        for (i, &e) in counted.iter().enumerate().skip(1) {
            let mut more = Vec::new();
            for groups in &partial {
                more.push(groups.clone());
                let mut hosts: Vec<usize> = counted[..i].iter().map(|&o| groups[o]).collect();
                hosts.sort_unstable();
                hosts.dedup();
                for host in hosts {
                    let mut joined = groups.clone();
                    joined[e] = host;
                    more.push(joined);
                }
            }
            partial = more;
        }
        out.extend(partial);
    }
    out
}

/// The environments that are counted within another one: "Claim 3.1" is the
/// first after Theorem 3. The counters are those that `groups` share.
fn nested(events: &[Event], groups: &[usize], total: usize) -> Vec<Option<usize>> {
    let mut found: Vec<Option<Option<usize>>> = vec![None; total];
    // The last number of each group, and how many of each kind came since.
    let mut last: BTreeMap<usize, (&str, BTreeMap<usize, u64>)> = BTreeMap::new();
    for event in events {
        let Event::Theorem {
            env,
            number: Some(shown),
        } = event
        else {
            continue;
        };
        if shown.starts_with('@') {
            continue;
        }
        let mut host = None;
        for (group, (number, since)) in &mut last {
            if *group == groups[*env]
                && total > 1
                && groups.iter().filter(|g| *g == group).count() == 1
            {
                continue;
            }
            let count = since.entry(*env).or_default();
            if *shown == format!("{number}.{}", *count + 1) {
                *count += 1;
                host = Some(*group);
            }
        }
        found[*env] = match found[*env] {
            None => Some(host),
            Some(before) if before == host => Some(host),
            _ => Some(None),
        };
        if host.is_none() {
            last.insert(groups[*env], (shown, BTreeMap::new()));
        }
    }
    found.into_iter().map(Option::flatten).collect()
}

/// What a scheme leaves to correct. A number it cannot print at all says
/// nothing about whose counter it shares.
fn cost(events: &[Event], fixes: &[Fix], groups: &[usize], counted: &[usize]) -> usize {
    let used = events.iter().filter_map(|e| match e {
        Event::Theorem { env, .. } => Some(*env),
        _ => None,
    });
    used.zip(fixes)
        .map(|(env, fix)| match fix {
            Fix::None => 0,
            Fix::Tag(again) if again.starts_with('@') => 0,
            Fix::Set(_) => 2,
            Fix::Tag(_) => {
                let shares = counted
                    .iter()
                    .any(|&o| o != env && groups[o] == groups[env]);
                2 + usize::from(shares)
            }
        })
        .sum()
}

/// Counts through the paper as LaTeX would and says what to correct.
fn simulate(events: &[Event], groups: &[usize], counted: &[usize], within: usize) -> Vec<Fix> {
    let mut section = 0u64;
    let mut subsection = 0u64;
    let mut zone = Zone::Main;
    let mut counters: BTreeMap<usize, u64> = BTreeMap::new();
    let mut fixes = Vec::new();
    for event in events {
        match event {
            Event::Section(1, number) => {
                section = number.unwrap_or(section + 1);
                subsection = 0;
                if within > 0 {
                    counters.clear();
                }
            }
            Event::Section(2, number) => {
                subsection = number.unwrap_or(subsection + 1);
                if within > 1 {
                    counters.clear();
                }
            }
            Event::Section(..) => {}
            Event::Zone(next) => {
                zone = next.clone();
                section = 0;
                if within > 0 {
                    counters.clear();
                }
            }
            Event::Theorem { env, number } => {
                let (Some(shown), true) = (number, counted.contains(env)) else {
                    fixes.push(Fix::None);
                    continue;
                };
                let counter = counters.entry(groups[*env]).or_default();
                *counter += 1;
                let mut prefix = String::new();
                if within > 0 {
                    prefix = zone.label(section) + ".";
                }
                if within > 1 {
                    prefix.push_str(&format!("{subsection}."));
                }
                fixes.push(if *shown == format!("{prefix}{counter}") {
                    Fix::None
                } else {
                    match shown.strip_prefix(&prefix).and_then(|n| n.parse().ok()) {
                        Some(n) => {
                            *counter = n;
                            Fix::Set(n)
                        }
                        None => Fix::Tag(shown.clone()),
                    }
                });
            }
        }
    }
    fixes
}

impl Writer<'_> {
    /// What the class writes over a proof, in small letters.
    fn word_of_proof(&self) -> Option<&'static str> {
        let lang = if self.translates() { self.lang() } else { "en" };
        Some(match lang {
            "en" => "proof",
            "fr" => "démonstration",
            "de" => "beweis",
            "es" => "demostración",
            "it" => "dimostrazione",
            "pt" => "demonstração",
            _ => return None,
        })
    }

    /// `\newtheorem` lines for everything in use.
    pub(super) fn theorem_definitions(&mut self) -> String {
        let plan = &self.theorem_plan;
        let class = plan.theirs;
        let mut order: Vec<&Env> = plan
            .envs
            .iter()
            .filter(|e| !class.contains(&e.name.as_str()))
            .collect();
        order.sort_by_key(|e| {
            let base = self.journal.class == "acmart" && e.name == "theorem";
            (e.under.is_some(), !base, e.style, plan.base(e) != e.name)
        });
        let mut out = String::new();
        if self.journal.class == "llncs" {
            // babel brings the class's own words at the start.
            for env in plan.envs.iter().filter(|e| class.contains(&&*e.name)) {
                if self.paper.lang != "en" || plan.is_reworded(&env.name, &env.word) {
                    let word = crate::tex::escape(&env.word);
                    out.push_str(&format!(
                        "\\AtBeginDocument{{\\renewcommand{{\\{}name}}{{{word}}}}}\n",
                        env.name
                    ));
                }
            }
        }
        let mut current = 0;
        for env in order {
            let style = env.style;
            let loaded =
                self.packages.contains_key("amsthm") || self.journal.provides.contains(&"amsthm");
            if style != current && loaded {
                let name = match self.journal.class {
                    "acmart" => ["acmplain", "acmdefinition", "acmdefinition"][style],
                    _ => ["plain", "definition", "remark"][style],
                };
                out.push_str(&format!("\\theoremstyle{{{name}}}\n"));
                current = style;
            }
            if style != current && self.journal.class == "jmlr" {
                let font = if style == 0 { "it" } else { "up" };
                out.push_str(&format!("\\theorembodyfont{{\\{font}shape}}\n"));
                current = style;
            }
            let (name, word) = (&env.name, crate::tex::escape(&env.word));
            let base = plan.base(env);
            if self.journal.class == "llncs" {
                let host = env.under.map(|host| plan.base(&plan.envs[host]));
                out.push_str(&springer(env, base, host, plan.within));
            } else if !env.numbered && !self.takes_amsthm() {
                out.push_str(&format!(
                    "\\newenvironment{{{name}}}[1][]{{\\par\\medskip\\noindent\\textbf{{{word}}}%\n  \
                     \\ifx\\relax#1\\relax\\else\\ (#1)\\fi\\textbf{{.}} }}{{\\par\\medskip}}\n"
                ));
            } else if !env.numbered {
                out.push_str(&format!("\\newtheorem*{{{name}}}{{{word}}}\n"));
            } else if let Some(host) = env.under {
                let host = plan.base(&plan.envs[host]);
                // The class's lemmas have no counter of their own.
                let shared = self.journal.class == "spie" && class.contains(&host);
                let host = if shared { "theorem" } else { host };
                out.push_str(&format!("\\newtheorem{{{name}}}{{{word}}}[{host}]\n"));
            } else if base != name {
                out.push_str(&format!("\\newtheorem{{{name}}}[{base}]{{{word}}}\n"));
            } else if plan.within > 0 {
                let unit = ["", "section", "subsection"][plan.within];
                out.push_str(&format!("\\newtheorem{{{name}}}{{{word}}}[{unit}]\n"));
                out.push_str(&number_format(name, plan.within, "\\arabic{section}"));
            } else {
                out.push_str(&format!("\\newtheorem{{{name}}}{{{word}}}\n"));
            }
        }
        for env in plan.envs.iter().filter(|e| {
            self.journal.class == "llncs" && plan.is_reworded(&e.name.replace('*', ""), &e.word)
        }) {
            // The class knows its environments by their English names only.
            if class.contains(&env.name.as_str()) {
                let word = crate::tex::escape(&env.word);
                out.push_str(&format!("\\def\\{}name{{{word}}}\n", env.name));
            }
        }
        out
    }

    /// Theorem numbers by section follow the new numbers of sections.
    pub(super) fn theorems_in_appendix(&self) -> String {
        let plan = &self.theorem_plan;
        if plan.within == 0 || !plan.in_appendix {
            return String::new();
        }
        let section = self.zones.zone.code();
        plan.envs
            .iter()
            .enumerate()
            .filter(|(i, e)| {
                plan.class != "llncs"
                    && e.numbered
                    && e.under.is_none()
                    && e.base == *i
                    && !plan.theirs.contains(&e.name.as_str())
            })
            .map(|(_, e)| number_format(&e.name, plan.within, &section))
            .collect()
    }

    /// A statement where no environment can stand.
    fn typed_theorem(&mut self, theorem: &Theorem, out: &mut String) {
        let mut head = theorem.word.clone();
        if let Some(number) = theorem.number.as_ref().filter(|_| theorem.numbered) {
            head = format!("{head} {number}");
        }
        let (word, again) = head.split_once(" @").unwrap_or((&head, ""));
        let mut head = self.text(word.trim());
        if !again.is_empty() {
            head = format!("{head}~\\ref{{{}}}", self.label(again));
        }
        if let Some(name) = &theorem.name {
            head = format!("{head} ({})", self.inlines(name));
        }
        let command = match theorem.kind.as_str() {
            "proof" => "textit",
            _ => "textbf",
        };
        let body = self.blocks(&theorem.body);
        out.push_str(&format!("\\{command}{{{head}.}} {}\n\n", body.trim()));
    }

    pub(super) fn theorem(&mut self, theorem: &Theorem, out: &mut String) {
        if self.in_table || self.in_argument {
            return self.typed_theorem(theorem, out);
        }
        // One that the plan has not met has no environment.
        let shown = (theorem.word.clone(), theorem.number.clone());
        let plan = &self.theorem_plan;
        let same = |u: &&Use| u.shown == shown;
        let ahead = plan.uses.iter().skip(plan.next).position(|u| same(&u));
        let planned = ahead
            .map(|i| i + plan.next)
            .or_else(|| plan.uses.iter().position(|u| same(&u)));
        if theorem.kind != "proof" && planned.is_none() {
            return self.typed_theorem(theorem, out);
        }
        let ams = self.takes_amsthm();
        if ams {
            self.need("amsthm");
        }
        // The heading is a box, which leaves little of a narrow line to the
        // words after it.
        let long = |name: &Vec<Inline>| super::measure::inlines(name) > 10.0;
        if ams && self.journal.columns > 1 && theorem.name.as_ref().is_some_and(long) {
            self.define("\\setlength{\\emergencystretch}{3em} % for lines with long words");
        }
        // "Preuve", where the class says "Démonstration".
        let word = Some(theorem.word.trim()).filter(|w| {
            theorem.kind == "proof"
                && crate::lower::theorem::family(w) == Some("proof")
                && !w.starts_with(char::is_lowercase)
                && self
                    .word_of_proof()
                    .is_some_and(|own| own != w.to_lowercase())
        });
        let own = word.map(|w| vec![Inline::Text(w.to_string())]);
        let name = match theorem.name.as_ref().or(own.as_ref()) {
            Some(name) => {
                let one = std::mem::replace(&mut self.one_paragraph, true);
                let name = self.inlines(name);
                self.one_paragraph = one;
                let name = name.trim_end_matches(['~', ' ']).to_string();
                let name = match theorem.kind.as_str() {
                    "proof" => name.strip_suffix(':').map_or(name.clone(), str::to_string),
                    _ => name,
                };
                // The class ends its heading with a full stop.
                let bare = name.strip_suffix('.').filter(|n| !n.ends_with('.'));
                let name = bare.map(str::to_string).unwrap_or(name);
                if name.contains(']') {
                    format!("[{{{name}}}]")
                } else {
                    format!("[{name}]")
                }
            }
            None => String::new(),
        };
        // The proofs of these classes take no other heading, or only one in
        // brackets.
        let titled = matches!(self.journal.class, "jmlr" | "llncs") && theorem.kind == "proof";
        let titled = titled && !name.is_empty();
        if titled {
            self.define(
                "\\newenvironment{proofof}[1]{\\renewcommand{\\proofname}{#1}\\begin{proof}}{\\end{proof}}",
            );
        }
        let label = match &theorem.label {
            Some(label) => format!("\\label{{{}}}", self.label(label)),
            None => String::new(),
        };
        // `\newtheorem{a}[b]` prints `\theb`; llncs makes a `\thea`.
        let mut printed = None;
        let mut looks = style(&theorem.kind);
        let (env, fix) = if theorem.kind == "proof" {
            ("proof".to_string(), Fix::None)
        } else {
            let plan = &mut self.theorem_plan;
            let at = planned.unwrap_or_default();
            let used = plan.uses.get(at).cloned().unwrap_or_default();
            plan.next = at + 1;
            match plan.envs.get(used.env) {
                Some(env) => {
                    looks = env.style;
                    let base = plan.base(env).to_string();
                    printed = (plan.class != "llncs").then(|| base.clone());
                    let fix = match used.fix {
                        Fix::Set(n) => {
                            out.push_str(&format!(
                                "\\setcounter{{{base}}}{{{}}}\n",
                                n.saturating_sub(1)
                            ));
                            Fix::None
                        }
                        fix => fix,
                    };
                    (env.name.clone(), fix)
                }
                None => (theorem.kind.clone(), Fix::None),
            }
        };
        let kind = theorem.kind.as_str();
        let italic = kind != "proof" && looks < if ams { 1 } else { 2 };
        let around = std::mem::replace(&mut self.italic, italic);
        let mut inner = theorem.body.clone();
        if let Some(Block::Par(line)) = inner.first() {
            if let [Inline::Graphic(graphic)] = line.as_slice() {
                // It would run on in the line of the heading.
                inner[0] = Block::Graphic(graphic.clone());
            }
        }
        let ends = match env == "proof" && (ams || self.journal.class == "llncs") {
            true => crate::lower::theorem::take_end_words(&mut inner),
            false => None,
        };
        let mut body = self.blocks(&inner);
        self.italic = around;
        body.truncate(body.trim_end().len());
        if let (Some(words), true) = (&ends, ams) {
            let words = self.inlines(words);
            body.insert_str(0, &format!("\\renewcommand{{\\qedsymbol}}{{{words}}}%\n"));
        }
        if env == "proof" && !ams {
            match self.journal.class {
                "llncs" => match ends {
                    Some(words) => body.push_str(&format!("\\hfill {}", self.inlines(&words))),
                    None => body.push_str("\\qed"),
                },
                "mnras" | "spie" => {
                    self.need("amssymb");
                    // babel knows the word in other languages.
                    let word = if self.lang() == "en" || !self.translates() {
                        "Proof"
                    } else {
                        "\\proofname"
                    };
                    self.define(&format!(
                        "\\renewenvironment{{proof}}[1][{word}]\n  \
                         {{\\par\\noindent\\textit{{#1.}} }}{{\\hspace*{{\\fill}}$\\square$\\par}}"
                    ));
                }
                _ => {}
            }
        }
        // Lists of LaTeX's kind keep the heading in one box, which no line can
        // break, or run on in its line.
        let first = body.trim_start().strip_prefix("\\begin{");
        let first = first.and_then(|b| b.split('}').next());
        let list = first.is_some_and(|env| {
            let runs = ["equation", "align", "gather", "multline", "figure", "table"];
            !runs.contains(&env.trim_end_matches('*'))
        });
        let gap = if list
            || matches!(
                inner.first(),
                Some(Block::List(_) | Block::Terms(_) | Block::Pairs(_))
            ) {
            "\\leavevmode"
        } else {
            ""
        };
        let (env, name) = match titled {
            true => {
                let heading = theorem.name.as_deref().unwrap_or_default();
                (
                    "proofof".to_string(),
                    format!("{{{}}}", self.inlines(heading)),
                )
            }
            false => (env, name),
        };
        let text = format!(
            "\\begin{{{env}}}{name}{label}{gap}\n{}\n\\end{{{env}}}\n",
            body.trim_start()
        );
        match fix {
            Fix::Tag(tag) => {
                let tag = match tag.strip_prefix('@') {
                    Some(label) => format!("\\ref{{{}}}", self.label(label)),
                    None => self.text(&tag),
                };
                let counter = printed.as_deref().unwrap_or(&env);
                out.push_str(&format!(
                    "{{\\renewcommand{{\\the{counter}}}{{{tag}}}%\n{text}}}\n\n"
                ));
            }
            _ => {
                out.push_str(&text);
                out.push('\n');
            }
        }
    }
}

/// A definition for llncs, in the looks of its own ones.
fn springer(env: &Env, base: &str, host: Option<&str>, within: usize) -> String {
    let (name, word) = (&env.name, crate::tex::escape(&env.word));
    let looks = [
        "{\\bfseries}{\\itshape}",
        "{\\bfseries}{\\rmfamily}",
        "{\\itshape}{\\rmfamily}",
    ][env.style.min(2)];
    if !env.numbered {
        format!("\\spnewtheorem*{{{name}}}{{{word}}}{looks}\n")
    } else if let Some(host) = host {
        format!("\\spnewtheorem{{{name}}}{{{word}}}[{host}]{looks}\n")
    } else if base != name {
        format!("\\spnewtheorem{{{name}}}[{base}]{{{word}}}{looks}\n")
    } else if within > 0 {
        let line = format!("\\spnewtheorem{{{name}}}{{{word}}}[section]{looks}\n");
        format!("{line}{}", number_format(name, 1, "\\thesection"))
    } else {
        format!("\\spnewtheorem{{{name}}}{{{word}}}{looks}\n")
    }
}

/// Classes that print section numbers in Roman still get `2.1` here.
fn number_format(env: &str, within: usize, section: &str) -> String {
    let sub = if within > 1 {
        "\\arabic{subsection}."
    } else {
        ""
    };
    format!("\\renewcommand{{\\the{env}}}{{{section}.{sub}\\arabic{{{env}}}}}\n")
}
