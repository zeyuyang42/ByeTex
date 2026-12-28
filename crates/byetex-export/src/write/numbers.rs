//! Equation numbers: what LaTeX will count, held against what the paper prints.
//!
//! The class counts by itself wherever it comes to the same number. Where it
//! does not, the counter is set, its form is changed, or, for a number that
//! stands alone, a `\tag` is given.

use super::zones::Zone;
use super::Writer;

/// The state of LaTeX's equation counter, as the file so far leaves it.
#[derive(Debug, Default)]
pub(super) struct Counter {
    value: usize,
    lead: Lead,
    /// Starts again with every section (1) or subsection (2).
    resets: usize,
    /// All numbers in the order of the file, for [`super::Known`].
    pub(super) wanted: Vec<Option<String>>,
}

/// What stands before the count in `\theequation`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Lead {
    #[default]
    None,
    /// `2.` or `2.1.`, and how it is written.
    Sections {
        level: usize,
        sep: String,
        style: Style,
    },
    /// `S`
    Letters(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    /// `\thesection`: digits, and letters in the appendix.
    Own,
    Digits,
    Letters,
}

/// How an equation comes to its number.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// After these lines, by counting.
    Counted(String),
    Tagged,
}

impl Counter {
    fn next(&self, at: &Sections) -> Option<String> {
        Some(format!("{}{}", at.printed(&self.lead)?, self.value + 1))
    }
}

/// The section counters.
struct Sections {
    counts: [u64; 3],
    zone: Zone,
}

impl Sections {
    fn letter(&self) -> Option<String> {
        let at = u8::try_from(self.counts[0].checked_sub(1)?).ok()?;
        (at < 26).then(|| char::from(b'A' + at).to_string())
    }

    fn printed(&self, lead: &Lead) -> Option<String> {
        let Lead::Sections { level, sep, style } = lead else {
            return Some(match lead {
                Lead::Letters(letters) => letters.clone(),
                _ => String::new(),
            });
        };
        let mut out = match style {
            Style::Own => self.zone.label(self.counts[0]),
            Style::Digits => self.counts[0].to_string(),
            Style::Letters => self.letter()?,
        };
        if *level == 2 {
            out.push_str(&format!(".{}", self.counts[1]));
        }
        Some(out + sep)
    }

    /// The form of a number that has the number of this section in it.
    fn lead_of(&self, number: &str) -> Option<Lead> {
        let own = matches!(self.zone, Zone::Own(_));
        let styles = match own {
            // `S1.2`
            true => [(Style::Own, 1), (Style::Own, 2), (Style::Digits, 1)],
            false => [(Style::Letters, 1), (Style::Digits, 1), (Style::Digits, 2)],
        };
        styles.into_iter().find_map(|(style, level)| {
            if self.counts[0] == 0 || style == Style::Letters && self.zone != Zone::Letters {
                return None;
            }
            let bare = Lead::Sections {
                level,
                sep: String::new(),
                style,
            };
            let rest = number.strip_prefix(&self.printed(&bare)?)?;
            let count = rest.trim_start_matches(['.', '-', '–']);
            let sep = rest[..rest.len() - count.len()].to_string();
            let fits = is_count(count)
                && sep.chars().count() <= 1
                && (style == Style::Letters || !sep.is_empty());
            fits.then_some(Lead::Sections { level, sep, style })
        })
    }
}

fn is_count(text: &str) -> bool {
    !text.is_empty() && text.len() < 6 && text.chars().all(|c| c.is_ascii_digit())
}

/// `(Eq. 3)`, `[3]`, `3.` → `3`.
pub(super) fn bare(number: &str) -> &str {
    let bare = number.trim().trim_matches(|c| "()[]".contains(c));
    let last = bare.rsplit([' ', '\u{a0}']).next().unwrap_or(bare);
    let bare = match last.starts_with(|c: char| c.is_ascii_digit()) {
        true => last,
        false => bare,
    };
    match bare.strip_suffix('.') {
        Some(count) if is_count(count) => count,
        _ => bare,
    }
}

impl Writer<'_> {
    fn sections(&self) -> Sections {
        Sections {
            counts: self.counts,
            zone: self.zones.zone.clone(),
        }
    }

    /// Whether `\section` steps its counter; some classes have no numbers there.
    fn counts_sections(&self) -> bool {
        self.journal.section_numbers.is_none() || self.refers_to_sections || self.known.sections
    }

    pub(super) fn new_section(&mut self, level: usize) {
        if level <= self.numbers.resets && self.counts_sections() {
            self.numbers.value = 0;
        }
    }

    /// Whether `\thesection` is a Roman number.
    fn roman_sections(&self) -> bool {
        matches!(self.journal.class, "IEEEtran" | "revtex4-2")
    }

    /// The lines that make equations count within sections.
    fn within(&mut self, level: usize, sep: &str, style: Style) -> String {
        let name = ["section", "subsection"][level - 1];
        let mut out = format!("\\numberwithin{{equation}}{{{name}}}\n");
        if style != Style::Own || sep != "." {
            out.push_str(&form(level, sep, style));
        }
        self.numbers.resets = level;
        self.numbers.lead = Lead::Sections {
            level,
            sep: sep.to_string(),
            style,
        };
        out
    }

    /// In the preamble, where the paper counts by section.
    pub(super) fn numbers_by_section(&mut self, level: usize, sep: &str) -> String {
        if self.journal.section_numbers.is_some() {
            // The headings have to show what the equations are counted by.
            self.refers_to_sections = true;
            self.deepest_section = self.deepest_section.max(level);
        }
        let style = match self.roman_sections() {
            true => Style::Digits,
            false => Style::Own,
        };
        self.within(level, sep, style)
    }

    /// Goes right after `\appendix`; `sep` is what stands behind its letter.
    pub(super) fn numbers_in_appendix(&mut self, sep: Option<&str>) -> String {
        let by_letter = |sep: &str| Lead::Sections {
            level: 1,
            sep: sep.to_string(),
            style: Style::Letters,
        };
        match self.journal.class {
            "elsarticle" => {
                self.numbers.lead = by_letter(".");
                self.numbers.resets = 1;
                self.numbers.value = 0;
                return String::new();
            }
            "aastex631" | "mnras" => {
                self.numbers.lead = by_letter("");
                self.numbers.value = 0;
                if self.journal.class == "mnras" {
                    self.numbers.resets = 1;
                }
                return String::new();
            }
            "revtex4-2" => {
                if self.counts_sections() {
                    self.numbers.resets = self.numbers.resets.max(1);
                    if self.numbers.lead == Lead::None {
                        // It prints `\thesection`.
                        self.numbers.lead = Lead::Sections {
                            level: 1,
                            sep: String::new(),
                            style: Style::Own,
                        };
                    }
                }
                return String::new();
            }
            _ => {}
        }
        match sep {
            Some(sep) if self.numbers.lead == Lead::None && self.counts_sections() => {
                self.within(1, sep, Style::Own)
            }
            _ => String::new(),
        }
    }

    /// Takes the next number of the paper and says how LaTeX gets there.
    pub(super) fn number(&mut self, number: Option<&str>, may_set: bool) -> Way {
        let number = number.map(bare);
        let at = self.numbers.wanted.len();
        self.numbers.wanted.push(number.map(str::to_string));
        let counted = |w: &mut Self| {
            w.numbers.value += 1;
            Way::Counted(String::new())
        };
        let Some(number) = number else {
            return counted(self);
        };
        let sections = self.sections();
        let due = self.numbers.next(&sections);
        if due.as_deref() == Some(number) {
            return counted(self);
        }
        // Said again, or a stranger among the others.
        let later = self.known.numbers.get(at + 1).cloned().flatten();
        if !may_set || later.is_some() && later == due {
            return Way::Tagged;
        }
        let digits = number.trim_end_matches(|c: char| c.is_ascii_digit());
        let count = &number[digits.len()..];
        let Some(value) = count.parse::<usize>().ok().filter(|_| is_count(count)) else {
            return Way::Tagged;
        };
        let mut out = String::new();
        let now = sections.printed(&self.numbers.lead);
        if now.as_deref() != Some(digits) {
            let mut lead = sections.lead_of(number).filter(|_| self.counts_sections());
            if let Some(Lead::Sections { style, .. }) = &mut lead {
                if *style == Style::Digits
                    && self.zones.zone == Zone::Main
                    && !self.roman_sections()
                {
                    *style = Style::Own;
                }
            }
            let lead = lead.unwrap_or_else(|| match digits {
                "" => Lead::None,
                letters => Lead::Letters(letters.to_string()),
            });
            if later.is_none() && matches!(lead, Lead::Letters(_)) {
                return Way::Tagged;
            }
            out = self.change(lead);
            if at == 0 && self.zones.zone == Zone::Main {
                // All numbers are like that, so it belongs in the preamble.
                std::mem::take(&mut out)
                    .lines()
                    .for_each(|l| self.define(l));
            }
        }
        if self.numbers.value + 1 != value {
            let before = value.saturating_sub(1);
            out.insert_str(0, &format!("\\setcounter{{equation}}{{{before}}}\n"));
        }
        self.numbers.value = value;
        Way::Counted(out)
    }

    /// Gives the numbers another form from here on.
    fn change(&mut self, lead: Lead) -> String {
        let mut out = String::new();
        if let Lead::Sections { level, sep, style } = &lead {
            if self.numbers.resets != *level {
                return self.within(*level, sep, *style);
            }
            out = form(*level, sep, *style);
        } else {
            let within = match self.numbers.resets {
                0 => None,
                1 => Some("section"),
                _ => Some("subsection"),
            };
            if let Some(within) = within {
                out.push_str(&format!("\\counterwithout{{equation}}{{{within}}}\n"));
                self.numbers.resets = 0;
            }
            if out.is_empty() || lead != Lead::None {
                let letters = match &lead {
                    Lead::Letters(letters) => self.text(letters),
                    _ => String::new(),
                };
                out.push_str(&format!(
                    "\\gdef\\theequation{{{letters}\\arabic{{equation}}}}\n"
                ));
            }
        }
        self.numbers.lead = lead;
        out
    }
}

/// Global, since the first equation of its kind may stand in a theorem.
fn form(level: usize, sep: &str, style: Style) -> String {
    let section = match style {
        Style::Own => "\\thesection",
        Style::Digits => "\\arabic{section}",
        Style::Letters => "\\Alph{section}",
    };
    let below = match (level, style) {
        (2, Style::Own) => {
            return format!(
                "\\gdef\\theequation{{\\thesubsection{}\\arabic{{equation}}}}\n",
                dash(sep)
            )
        }
        (2, _) => ".\\arabic{subsection}",
        _ => "",
    };
    let sep = dash(sep);
    format!("\\gdef\\theequation{{{section}{below}{sep}\\arabic{{equation}}}}\n")
}

fn dash(sep: &str) -> String {
    sep.replace('–', "--")
}
