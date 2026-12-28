//! Every equation has the number that the paper prints, and every reference
//! shows the number of its equation.
//!
//! `fixtures/numbers/cases.txt` has the ways authors number equations,
//! `wanted.txt` what Typst prints for them. The LaTeX is counted here the way
//! LaTeX does; `fixtures/numbers/pages.py` looks at real pages instead.

use std::collections::{BTreeMap, HashMap};

use byetex_export::{export, Options};

const CASES: &str = include_str!("fixtures/numbers/cases.txt");
const WANTED: &str = include_str!("fixtures/numbers/wanted.txt");
const JOURNALS: &[&str] = &["ieee", "acm-sigconf", "prl", "elsevier", "lncs"];

fn cases() -> Vec<(String, String)> {
    let mut parts = HashMap::new();
    let mut out = Vec::new();
    for chunk in CASES.split("@@ ").skip(1) {
        let (head, text) = chunk.split_once('\n').unwrap();
        let (kind, rest) = head.split_once(' ').unwrap();
        let (name, uses) = rest.split_once(':').unwrap_or((rest, ""));
        if kind == "part" {
            parts.insert(name, text);
            continue;
        }
        let (first, rest): (Vec<&str>, Vec<&str>) =
            uses.split_whitespace().partition(|u| *u == "head");
        let text_of = |names: Vec<&str>| names.iter().map(|n| parts[n]).collect::<String>();
        out.push((
            name.to_string(),
            format!("{}{text}{}", text_of(first), text_of(rest)),
        ));
    }
    out
}

/// LaTeX's counters.
#[derive(Default)]
struct Latex<'a> {
    journal: &'a str,
    section: usize,
    subsection: usize,
    equation: usize,
    parent: Option<(String, usize, String)>,
    appendix: bool,
    /// `\theequation`
    form: String,
    /// The forms outside of the open environments.
    outer: Vec<String>,
    resets: usize,
    numbers: BTreeMap<String, Vec<String>>,
    labels: HashMap<String, String>,
}

impl Latex<'_> {
    fn number(&self) -> String {
        let letter = |n: usize, from: u8| char::from(from + n as u8 - 1).to_string();
        let own = match (self.appendix, self.journal) {
            (true, _) if self.section > 0 => letter(self.section, b'A'),
            (true, _) => String::new(),
            (false, "ieee" | "prl") => ["", "I", "II", "III", "IV", "V"][self.section].into(),
            _ => self.section.to_string(),
        };
        let mut out = self
            .form
            .replace("\\thesubsection", &format!("{own}.{}", self.subsection))
            .replace("\\thesection", &own)
            .replace("\\arabic{section}", &self.section.to_string())
            .replace("\\arabic{subsection}", &self.subsection.to_string())
            .replace("\\arabic{equation}", &self.equation.to_string());
        if out.contains("\\Alph{section}") {
            out = out.replace("\\Alph{section}", &letter(self.section, b'A'));
        }
        if let Some((parent, ..)) = &self.parent {
            out = out.replace("\\theparentequation", parent);
            if out.contains("\\alph{equation}") {
                out = out.replace("\\alph{equation}", &letter(self.equation, b'a'));
            }
        }
        out
    }

    fn everywhere(&mut self, form: String) {
        self.outer.iter_mut().for_each(|f| f.clone_from(&form));
        self.form = form;
    }

    fn step(&mut self) -> String {
        self.equation += 1;
        self.number()
    }

    fn read(&mut self, tex: &str, sections_count: bool) {
        self.form = "\\arabic{equation}".into();
        let mut rest = tex;
        while let Some(at) = rest.find('\\') {
            rest = &rest[at..];
            let argument = |command: &str| -> Option<&str> {
                let inner = rest.strip_prefix(command)?;
                let mut depth = 0;
                let end = inner.find(|c| {
                    depth += i32::from(c == '{') - i32::from(c == '}');
                    c == '}' && depth < 0
                })?;
                Some(&inner[..end])
            };
            let environment = ["equation", "align", "gather"].into_iter().find(|e| {
                rest.starts_with(&format!("\\begin{{{e}}}"))
                    || rest.starts_with(&format!("\\begin{{{e}*}}"))
            });
            if let Some(name) = environment {
                let end = rest.find(&format!("\\end{{{name}")).unwrap();
                self.display(name, &rest[..end]);
                rest = &rest[end + 1..];
            } else if rest.starts_with("\\section{") && sections_count {
                self.section += 1;
                self.subsection = 0;
                if self.resets > 0 {
                    self.equation = 0;
                }
            } else if rest.starts_with("\\subsection{") && sections_count {
                self.subsection += 1;
                if self.resets > 1 {
                    self.equation = 0;
                }
            } else if rest.starts_with("\\appendi") {
                self.appendix = true;
                self.section = 0;
                if self.journal == "elsevier" {
                    self.equation = 0;
                    self.resets = 1;
                    self.form = "\\Alph{section}.\\arabic{equation}".into();
                } else if self.journal == "prl" {
                    self.resets = 1;
                    if self.form == "\\arabic{equation}" {
                        self.form = "\\thesection\\arabic{equation}".into();
                    }
                }
            } else if let Some(name) = argument("\\numberwithin{equation}{") {
                self.resets = 1 + usize::from(name == "subsection");
                self.everywhere(format!("\\the{name}.\\arabic{{equation}}"));
            } else if argument("\\counterwithout{equation}{").is_some() {
                self.resets = 0;
                self.everywhere("\\arabic{equation}".into());
            } else if let Some(form) = argument("\\gdef\\theequation{") {
                self.everywhere(form.into());
                rest = &rest[form.len()..];
            } else if let Some(form) = argument("\\renewcommand{\\theequation}{") {
                self.form = form.into();
                rest = &rest[form.len()..];
            } else if let Some(value) = argument("\\setcounter{equation}{") {
                self.equation = value.parse().unwrap();
            } else if let Some(value) = argument("\\setcounter{section}{") {
                self.section = value.parse().unwrap();
            } else if let Some(after) = rest.strip_prefix("\\refstepcounter{equation}") {
                let number = self.step();
                if let Some(label) = after.strip_prefix("\\label{") {
                    let label = label.split('}').next().unwrap();
                    self.labels.insert(label.into(), number.clone());
                }
                // The formula stands before its number.
                let before = &tex[..tex.len() - rest.len()];
                let marker = before.rsplit_once("\\mathrm{").unwrap().1;
                self.numbers.insert(marker[..2].into(), vec![number]);
            } else if rest.starts_with("\\begin{subequations}") {
                let parent = self.step();
                let form = "\\theparentequation\\alph{equation}".to_string();
                let outer = std::mem::replace(&mut self.form, form);
                self.parent = Some((parent, self.equation, outer));
                self.equation = 0;
            } else if rest.starts_with("\\end{subequations}") {
                let (_, equation, form) = self.parent.take().unwrap();
                self.equation = equation;
                self.form = form;
            } else if rest.starts_with("\\begin{document}") {
                // No group.
            } else if rest.starts_with("\\begin{") {
                self.outer.push(self.form.clone());
            } else if rest.starts_with("\\end{") {
                self.form = self.outer.pop().unwrap_or(self.form.clone());
            }
            rest = &rest[1..];
        }
    }

    fn display(&mut self, name: &str, text: &str) {
        let starred = text.starts_with(&format!("\\begin{{{name}*}}"));
        let rows: Vec<&str> = match name {
            "equation" => vec![text],
            _ => text.split("\\\\\n").collect(),
        };
        let mut numbers = Vec::new();
        for row in rows {
            let tag = row.split_once("\\tag{").map(|(_, t)| {
                let end = t.find(['}', '\n']).unwrap();
                let tag = t[..end].replace("$\\star", "*").replace("$\\ast", "*");
                tag.replace("\\dagger", "†")
                    .replace("\\ddagger", "‡")
                    .replace('$', "")
            });
            let number = match tag {
                Some(tag) => tag,
                None if starred || row.contains("\\notag") => continue,
                None => self.step(),
            };
            if let Some((_, label)) = row.split_once("\\label{") {
                let label = label.split('}').next().unwrap();
                self.labels.insert(label.into(), number.clone());
            }
            numbers.push(number);
        }
        for part in text.split("\\mathrm{").skip(1) {
            let marker = part.split('}').next().unwrap();
            if marker.len() == 2 {
                self.numbers.insert(marker.into(), numbers.clone());
            }
        }
    }

    /// `RR1 Eq.~\eqref{a};` → the numbers in it.
    fn references(&self, tex: &str) -> BTreeMap<String, Vec<String>> {
        let mut text = tex.to_string();
        for (label, number) in &self.labels {
            for command in ["eqref", "ref"] {
                text = text.replace(&format!("\\{command}{{{label}}}"), &format!(" ({number}) "));
            }
        }
        let mut out = BTreeMap::new();
        for mark in ["RR", "SS", "UU", "VV"] {
            for part in text.split(mark).skip(1) {
                let (Some(digit), Some((body, _))) = (part.chars().next(), part.split_once(';'))
                else {
                    continue;
                };
                let words = body[1..].split(|c: char| c.is_whitespace() || "(),~–".contains(c));
                let words = words.flat_map(|w| w.split("--")).filter(|w| {
                    w.contains(|c: char| c.is_ascii_digit())
                        || matches!(*w, "A" | "B" | "C" | "LP" | "*" | "†" | "‡")
                        || !w.is_empty() && w.chars().all(|c| "ivx".contains(c))
                });
                let words = words.map(|w| w.trim_matches(['.', '[', ']']).to_string());
                out.insert(format!("{mark}{digit}"), words.collect());
            }
        }
        out
    }
}

fn wanted(line: &str) -> BTreeMap<String, Vec<String>> {
    let items = line.split_whitespace().filter_map(|i| i.split_once('='));
    items
        .map(|(key, numbers)| {
            let numbers = numbers.split(',').filter(|n| !n.is_empty());
            (key.to_string(), numbers.map(String::from).collect())
        })
        .collect()
}

#[test]
fn equations_have_the_numbers_of_the_paper() {
    let wanted_lines: HashMap<&str, &str> =
        WANTED.lines().filter_map(|l| l.split_once(": ")).collect();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    let (mut wrong, mut seen) = (Vec::new(), 0);
    for (name, source) in cases() {
        // Packages are not part of the repository.
        if source.contains("@preview/") {
            continue;
        }
        std::fs::write(&path, &source).unwrap();
        let line = wanted_lines[name.as_str()];
        for journal in JOURNALS {
            let options = Options {
                journal: (*journal).into(),
                ..Options::default()
            };
            let tex = export(&path, &options).unwrap().tex;
            let tex = tex.replace("\\text{", "\\mathrm{");
            let mut latex = Latex {
                journal,
                ..Latex::default()
            };
            latex.read(
                &tex,
                *journal != "prl" || tex.contains("\\setcounter{secnumdepth}"),
            );
            let mut found = latex.references(&tex);
            found.append(&mut latex.numbers.clone());
            for (key, wanted) in wanted(line) {
                seen += 1;
                let found = found.get(&key).cloned().unwrap_or_default();
                if found != wanted {
                    wrong.push(format!("{name} {journal} {key}: {wanted:?}, not {found:?}"));
                }
            }
        }
    }
    assert!(seen > 4000, "{seen}");
    assert!(
        wrong.is_empty(),
        "{} of {seen}:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
