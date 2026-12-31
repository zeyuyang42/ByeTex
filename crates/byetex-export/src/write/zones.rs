//! Numbers of sections, figures and tables that the class would not give them
//! by itself: `S1`, `A.1`, `2.3`, or `1` once more in the supplement.

use std::collections::{BTreeMap, HashMap};

use super::Writer;
use crate::ir::{Algorithm, Block, Figure, FigureKind, Numerals, Series};

/// How the sections here are counted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) enum Zone {
    #[default]
    Main,
    /// After `\appendix`.
    Letters,
    Own(Series),
}

impl Zone {
    /// The number of a section as the author's PDF prints it.
    pub(super) fn label(&self, section: u64) -> String {
        let (prefix, numerals) = match self {
            Self::Main => ("", Numerals::Arabic),
            Self::Letters => ("", Numerals::Letters),
            Self::Own(series) => (series.prefix.as_str(), series.numerals),
        };
        let number = match numerals {
            Numerals::Letters if (1..=26).contains(&section) => {
                char::from(b'A' + section as u8 - 1).to_string()
            }
            Numerals::Roman => super::block::roman(section),
            _ => section.to_string(),
        };
        format!("{prefix}{number}")
    }

    /// The same as LaTeX code.
    pub(super) fn code(&self) -> String {
        match self {
            Self::Main => "\\arabic{section}".into(),
            Self::Letters => "\\Alph{section}".into(),
            Self::Own(series) => {
                format!(
                    "{}\\{}{{section}}",
                    series.prefix,
                    series.numerals.command()
                )
            }
        }
    }
}

/// What stands between the number of the section and that of a float, where
/// floats are counted by section.
#[derive(Debug, Clone, Copy, Default)]
struct Bound {
    main: Option<&'static str>,
    after: Option<&'static str>,
}

/// Where a counter of LaTeX's stands.
#[derive(Debug, Clone, Default)]
struct Count {
    last: u64,
    /// The look of its number where that is not the class's own.
    look: Option<String>,
    /// The class has changed it meanwhile.
    changed: bool,
    /// Starts anew in each section.
    within: bool,
    /// The section that it was last used in.
    section: usize,
    word: String,
}

#[derive(Debug, Default)]
pub(super) struct Zones {
    pub(super) zone: Zone,
    /// A new way of counting for the section that is next.
    next: Option<Series>,
    /// Sections of the main part, and all of them.
    main: u64,
    all: usize,
    /// The class's own `\appendix` has been called.
    appendix: bool,
    /// Something in the paper goes back to the first way of counting.
    returns: bool,
    bounds: BTreeMap<String, Bound>,
    counts: BTreeMap<String, Count>,
    /// Labels of sections that stand behind the main part.
    places: HashMap<String, Zone>,
}

/// The counter of a figure, before LaTeX's name for it is known.
/// The float around lines of pseudocode, for counting.
pub(super) fn float_of(algorithm: &Algorithm) -> Figure {
    Figure {
        kind: FigureKind::Other("Algorithm".into()),
        word: algorithm.word.clone(),
        body: Vec::new(),
        caption: algorithm.caption.clone(),
        label: algorithm.label.clone(),
        numbered: algorithm.numbered,
        number: algorithm.number.clone(),
        wide: false,
        placement: crate::ir::Placement::Here,
        panels: Vec::new(),
        panel_columns: 0,
        sided: false,
        letters: crate::ir::Letters::Lower,
        room: 0.0,
    }
}

fn key(figure: &Figure) -> String {
    match &figure.kind {
        FigureKind::Table => "table".into(),
        FigureKind::Image => "figure".into(),
        FigureKind::Code => figure.word.to_lowercase(),
        FigureKind::Other(word) => word.to_lowercase(),
    }
}

/// `Supplementary Figure`, `Extended Data Fig.`: another series.
pub(super) fn is_other_series(word: &str) -> bool {
    let word = word.to_lowercase();
    [
        "suppl",
        "extended",
        "online",
        "additional",
        "append",
        "anhang",
        "annex",
    ]
    .iter()
    .any(|w| word.contains(w))
}

type Shown = (Zone, u64, String);

fn walk(
    blocks: &[Block],
    zone: &mut Zone,
    section: &mut u64,
    found: &mut BTreeMap<String, Vec<Shown>>,
    places: &mut HashMap<String, Zone>,
) {
    for block in blocks {
        match block {
            Block::AppendixStart => (*zone, *section) = (Zone::Letters, 0),
            Block::Series(series) => (*zone, *section) = (Zone::Own(series.clone()), 0),
            Block::Heading {
                level,
                numbered: true,
                count,
                label,
                ..
            } => {
                if *level == 1 {
                    *section = count.first().copied().unwrap_or(*section + 1);
                }
                if let (Some(label), false) = (label, *zone == Zone::Main) {
                    places.insert(label.clone(), zone.clone());
                }
            }
            Block::Figure(figure) => {
                if let Some(number) = figure.number.clone().filter(|_| has_number(figure)) {
                    let shown = (zone.clone(), *section, number);
                    found.entry(key(figure)).or_default().push(shown);
                }
            }
            Block::Algorithm(algorithm) => {
                let figure = float_of(algorithm);
                if let Some(number) = figure.number.clone().filter(|_| has_number(&figure)) {
                    let shown = (zone.clone(), *section, number);
                    found.entry(key(&figure)).or_default().push(shown);
                }
            }
            Block::Align(_, inner) | Block::Boxed(inner) | Block::Quote { body: inner, .. } => {
                walk(inner, zone, section, found, places);
            }
            Block::Theorem(t) => walk(&t.body, zone, section, found, places),
            Block::List(list) => {
                for item in &list.items {
                    walk(&item.body, zone, section, found, places);
                }
            }
            _ => {}
        }
    }
}

/// Whether LaTeX counts it.
fn has_number(figure: &Figure) -> bool {
    figure.numbered && (figure.caption.is_some() || figure.label.is_some())
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

fn bound(shown: &[Shown], main: bool) -> Option<&'static str> {
    let mut of = shown.iter().filter(|s| (s.0 == Zone::Main) == main);
    let first = of.next()?;
    let other = of.clone().any(|s| (&s.0, s.1) != (&first.0, first.1));
    [".", "-", "–", ""].into_iter().find(|sign| {
        // `A1` in the only appendix may just as well be a sign before a number.
        let sure = !sign.is_empty() || (!main && other && first.0 == Zone::Letters);
        sure && std::iter::once(first)
            .chain(of.clone())
            .all(|(zone, at, number)| {
                let rest = number.strip_prefix(&zone.label(*at));
                rest.and_then(|r| r.strip_prefix(sign))
                    .is_some_and(is_digits)
            })
    })
}

impl Zones {
    pub(super) fn new(body: &[Block]) -> Self {
        let mut found = BTreeMap::new();
        let mut places = HashMap::new();
        walk(body, &mut Zone::Main, &mut 0, &mut found, &mut places);
        let bounds = found.iter().map(|(key, shown)| {
            let bound = Bound {
                main: bound(shown, true),
                after: bound(shown, false),
            };
            (key.clone(), bound)
        });
        let plain = |b: &Block| matches!(b, Block::Series(s) if s.prefix.is_empty());
        Self {
            bounds: bounds.collect(),
            places,
            returns: body.iter().any(plain),
            ..Self::default()
        }
    }

    /// Where the section with this label stands.
    pub(super) fn place(&self, label: &str) -> &Zone {
        self.places.get(label).unwrap_or(&Zone::Main)
    }

    fn has_own(&self) -> bool {
        self.places.values().any(|z| matches!(z, Zone::Own(_)))
    }
}

impl Writer<'_> {
    /// The class's own numbers, to come back to.
    fn keep_main(&mut self) -> String {
        let mut out = String::new();
        if self.zones.zone != Zone::Main {
            return out;
        }
        self.zones.main = self.counts[0];
        if self.zones.returns {
            out.push_str("\\let\\mainsection\\thesection\\let\\mainsubsection\\thesubsection\n");
        }
        if self.journal.class == "revtex4-2" && self.zones.has_own() {
            out.push_str(
                "\\makeatletter\\let\\mainhang\\@hangfrom@section\\let\\mainformat\\@sectioncntformat\\makeatother\n",
            );
        }
        out
    }

    pub(super) fn start_appendix(&mut self) -> String {
        let mut out = self.keep_main();
        self.counts = [0; 3];
        self.zones.zone = Zone::Letters;
        self.zones.appendix = true;
        out.push_str(self.journal.appendix);
        out.push('\n');
        if self.journal.class == "elsarticle" {
            for env in ["figure", "table"] {
                self.zones.counts.entry(env.into()).or_default().changed = true;
            }
        }
        out.push_str(&self.theorems_in_appendix());
        let sep = self.appendix_sep.clone();
        let equations = self.numbers_in_appendix(sep.as_deref());
        out.push_str(equations.trim_end());
        out
    }

    pub(super) fn start_series_of_sections(&mut self, series: &Series) {
        self.zones.next = Some(series.clone());
    }

    /// Changes the way of counting before the heading that needs it.
    pub(super) fn count_section(&mut self, level: usize, count: &[u64]) -> String {
        if level != 1 {
            return String::new();
        }
        self.zones.all += 1;
        let Some(series) = self.zones.next.take() else {
            return String::new();
        };
        let mut out = self.keep_main();
        self.counts = [0; 3];
        self.refers_to_sections = true;
        let main = self.zones.main;
        let first = count.first().copied().unwrap_or(1);
        let back = series.prefix.is_empty()
            && series.numerals != Numerals::Letters
            && main > 0
            && first > main;
        let class = self.journal.class;
        if self.zones.appendix && class == "IEEEtran" {
            out.push_str("\\makeatletter\\let\\section\\@IEEEappendixsavesection\\makeatother\n");
        }
        if self.zones.appendix && class == "revtex4-2" {
            out.push_str(
                "\\makeatletter\\let\\@hangfrom@section\\mainhang\\let\\@sectioncntformat\\mainformat\\makeatother\n",
            );
        }
        if back {
            self.counts[0] = first - 1;
            self.zones.zone = Zone::Main;
            out.push_str(&format!(
                "\\setcounter{{section}}{{{}}}\n\
                 \\let\\thesection\\mainsection\\let\\thesubsection\\mainsubsection\n",
                first - 1
            ));
            if class == "IEEEtran" {
                out.push_str("\\def\\thesectiondis{\\thesection.}\n");
            }
            out.push_str(&self.theorems_in_appendix());
            return out;
        }
        self.zones.zone = Zone::Own(series);
        let code = self.zones.zone.code();
        out.push_str(&format!(
            "\\setcounter{{section}}{{0}}\n\\renewcommand{{\\thesection}}{{{code}}}\n"
        ));
        if self.known.hyperref {
            out.push_str(&format!("\\def\\theHsection{{appendix.{code}}}\n"));
        }
        let subs = "\\renewcommand{\\thesubsection}{\\thesection.\\arabic{subsection}}\n\
                    \\renewcommand{\\thesubsubsection}{\\thesubsection.\\arabic{subsubsection}}\n";
        match class {
            "IEEEtran" => {
                out.push_str(subs);
                out.push_str(
                    "\\def\\thesectiondis{\\thesection.}\\def\\thesubsectiondis{\\thesubsection.}\
                     \\def\\thesubsubsectiondis{\\thesubsubsection.}\n",
                );
            }
            "worlddev" => out.push_str(
                "\\titleformat{\\section}[block]{\\normalfont\\filcenter}{\\thesection. }{0pt}{\\secformat}\n",
            ),
            "revtex4-2" => {
                out.push_str(subs);
                out.push_str(
                    "\\makeatletter\\let\\p@subsection\\@empty\\let\\p@subsubsection\\@empty\\makeatother\n",
                );
            }
            _ => {}
        }
        out.push_str(&self.theorems_in_appendix());
        out
    }

    /// These classes print figures and tables after the text.
    pub(super) fn floats_last(&self) -> bool {
        matches!(self.journal.class, "apa7" | "ascelike" | "worlddev")
    }

    /// Gives a command another meaning, also from inside a float.
    fn set(&self, name: &str, meaning: &str) -> String {
        match self.floats_last() {
            true => format!("\\gdef\\{name}{{{meaning}}}\n"),
            false => format!("\\renewcommand{{\\{name}}}{{{meaning}}}\n"),
        }
    }

    /// The word of one caption among others with another word, for the inside
    /// of its float.
    pub(super) fn word_inside(&self, env: &str, figure: &Figure) -> String {
        let word = figure.word.trim();
        let own = matches!(env, "figure" | "table")
            && has_number(figure)
            && !is_other_series(word)
            && super::preamble::is_own_word(word, self.lang(), env)
            && super::preamble::float_word(&self.paper.body, env).is_none();
        if !own {
            return String::new();
        }
        let name = crate::tex::escape(word);
        match self.journal.class {
            "acmart" => format!("\\captionsetup{{name={{{name}}}}}\n"),
            "mnras" => {
                format!("\\makeatletter\\def\\fnum@{env}{{{name} \\the{env}}}\\makeatother\n")
            }
            _ => format!("\\renewcommand{{\\{env}name}}{{{name}}}\n"),
        }
    }

    /// Brings the counter of a float to the number that the paper prints.
    pub(super) fn count_float(&mut self, env: &str, figure: &Figure) -> String {
        let mut out = String::new();
        let class = self.journal.class;
        // nature.cls counts its figures all by itself.
        let by_class = class == "nature" && env == "figure";
        if by_class || !has_number(figure) {
            return out;
        }
        let always = super::preamble::float_word(&self.paper.body, env).unwrap_or_default();
        let bounds = self.zones.bounds.get(&key(figure)).copied();
        let bounds = bounds.unwrap_or_default();
        let zone = self.zones.zone.clone();
        let new = !self.zones.counts.contains_key(env);
        let all = self.zones.all;
        let mut count = self.zones.counts.remove(env).unwrap_or_default();
        if new {
            count.word = always;
        }
        if count.within && count.section != all {
            count.last = 0;
        }
        count.section = all;
        let word = figure.word.trim();
        if !word.is_empty()
            && word != count.word
            && (is_other_series(word) || is_other_series(&count.word))
            && self.word_inside(env, figure).is_empty()
            && matches!(env, "figure" | "table")
        {
            let name = self.text(word);
            // The words of this class are not in a command.
            out.push_str(&match class {
                "mnras" => {
                    format!("\\makeatletter\\def\\fnum@{env}{{{name} \\the{env}}}\\makeatother\n")
                }
                _ => self.set(&format!("{env}name"), &name),
            });
            count.word = word.to_string();
        }
        let Some(number) = figure.number.clone() else {
            count.last += 1;
            self.zones.counts.insert(env.into(), count);
            return out;
        };
        let main = zone == Zone::Main;
        let sign = if main { bounds.main } else { bounds.after };
        // Printed at the end of the paper, where sections are over.
        let sign = sign.filter(|_| !self.floats_last());
        let digits = number.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let (prefix, digits) = number.split_at(digits);
        let due = count.last + 1;
        let counter = |numerals: Numerals| format!("\\{}{{{env}}}", numerals.command());
        let letter = number.bytes().next().filter(|_| number.len() == 1);
        let letter = letter
            .filter(u8::is_ascii_uppercase)
            .map(|b| u64::from(b - b'A') + 1);
        let letters = Some(counter(Numerals::Letters));
        let (look, n) = match digits.parse::<u64>() {
            Ok(n) if sign.is_some() => {
                let sign = sign.unwrap_or_default();
                let look = format!("{}{sign}{}", zone.code(), counter(Numerals::Arabic));
                (Some(look), n)
            }
            Ok(n) if prefix.is_empty() => (None, n),
            Ok(n) => {
                let prefix = self.text(prefix);
                (Some(format!("{prefix}{}", counter(Numerals::Arabic))), n)
            }
            // Tables in Roman numbers are a matter of the class.
            Err(_) if number == super::block::roman(due) && count.look != letters => {
                let own = (env == "algorithm").then(|| counter(Numerals::Roman));
                (own, due)
            }
            Err(_) if letter.is_some_and(|n| n == 1 || n == due) => {
                (letters, letter.unwrap_or(due))
            }
            Err(_) if number.chars().all(|c| "IVXL".contains(c)) => {
                let n = crate::lower::block::count_of(&number);
                (None, n.first().copied().unwrap_or(due))
            }
            Err(_) => (Some(self.text(&number)), due),
        };
        if sign.is_some() && !count.within {
            let line = format!("\\counterwithin{{{env}}}{{section}}");
            match main {
                true => self.define(&line),
                false => out.push_str(&format!("{line}\n")),
            }
            count.within = true;
            count.changed = true;
        } else if sign.is_none() && count.within {
            out.push_str(&format!("\\counterwithout{{{env}}}{{section}}\n"));
            count.within = false;
            count.changed = true;
        }
        self.refers_to_sections |= sign.is_some();
        let again = n < due && n != due;
        if look != count.look || count.changed {
            let own = match (&look, self.journal.class) {
                (Some(look), _) => look.clone(),
                (None, "IEEEtran" | "revtex4-2") if env == "table" => counter(Numerals::Roman),
                (None, _) => counter(Numerals::Arabic),
            };
            let line = self.set(&format!("the{env}"), &own);
            match main && sign.is_some() {
                true => self.define(line.trim_end()),
                false => out.push_str(&line),
            }
        }
        if n != due {
            out.push_str(&format!(
                "\\setcounter{{{env}}}{{{}}}\n",
                n.saturating_sub(1)
            ));
        }
        if again && !count.within && self.known.hyperref {
            // Links go by these names, each of which has to be there once.
            out.push_str(&format!("\\gdef\\theH{env}{{{all}.\\arabic{{{env}}}}}\n"));
        }
        count.changed = false;
        count.look = look;
        count.last = n;
        self.zones.counts.insert(env.into(), count);
        out
    }
}
