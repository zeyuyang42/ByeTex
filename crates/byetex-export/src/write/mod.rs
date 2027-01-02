//! Prints the neutral model as LaTeX.

mod block;
pub(crate) use block::{has_graphic, roman};
mod class;
mod code;
mod float;
mod guard;
mod inline;
mod math;
mod measure;
mod numbers;
mod place;
mod preamble;
mod table;
mod theorem;
mod zones;

pub(crate) use math::rule_width;
pub(crate) use measure::inlines as text_width;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::ir::{self, Paper};
use crate::journals::{Citations, Journal};
use crate::{tex, Asset, Export};
pub use measure::text as width_of;

/// Shared state while printing one paper for one journal.
pub struct Writer<'a> {
    pub paper: &'a Paper,
    pub journal: &'a Journal,
    /// Packages to load → options.
    packages: BTreeMap<String, String>,
    /// Class options on top of the journal's own.
    options: Vec<String>,
    /// Lines right after the packages.
    pub setup: Vec<String>,
    /// Extra preamble lines, in order, each once.
    preamble: Vec<String>,
    theorem_plan: theorem::Plan,
    /// Title-page commands for classes that read them before the document.
    title_block: String,
    /// Typst label → LaTeX label.
    labels: HashMap<String, String>,
    used_assets: BTreeSet<usize>,
    /// The word that algorithms are called by where the text has got to.
    algorithm_word: String,
    warnings: Vec<String>,
    /// Lines of the old title page that the new one lacks.
    pub told: Vec<String>,
    /// How deep we are in lists, floats and the like.
    in_float: bool,
    in_table: bool,
    /// Share of the line that a cell has, and how much its pictures shrink.
    cell_room: Option<(f64, f64)>,
    /// The background is coloured, so white text can be read.
    on_fill: bool,
    in_list: usize,
    /// How deep we are in numbered lists.
    in_enum: usize,
    /// Inside a box, which floats cannot leave.
    in_box: bool,
    /// Inside a command's argument, where verbatim text breaks.
    in_argument: bool,
    /// The float being printed spans both columns.
    wide: bool,
    /// By how much the pictures of a figure give way for it to fit the page.
    shrink: f64,
    /// The same for the pictures next to each other in a row of panels.
    row_scale: f64,
    /// On the title page an address stands as it is in an argument, and is
    /// compared with the old page.
    long_words: bool,
    /// The width that the author's page has for the pictures here.
    theirs: f64,
    /// Share of the line the current panel takes.
    panel: Option<f64>,
    /// The same for formulas, which have to know their line in every box.
    column: f64,
    /// Width in em of a column so narrow that formulas may stick out of it.
    narrow: Option<f64>,
    /// Footnotes waiting for the end of the float or table they stand in.
    held_notes: Vec<String>,
    /// Whether two pictures side by side go across the page.
    pairs_span: std::cell::OnceCell<bool>,
    /// In a row of a table below its head.
    in_body: bool,
    /// Notes that go below the table they are in.
    table_notes: Vec<String>,
    numbers: numbers::Counter,
    /// Equations of the appendix count by its letter, followed by this.
    appendix_sep: Option<String>,
    series: math::Series,
    /// The text around is in italics, as in most theorems.
    italic: bool,
    /// The text around is bold.
    bold: bool,
    /// The text around is upright and of normal weight, and the class has the
    /// same digits in formulas.
    roman: bool,
    in_heading: bool,
    /// Inside an argument that ends with its paragraph.
    one_paragraph: bool,
    /// Notes here only leave their mark; their text follows.
    marks_only: bool,
    /// The number that LaTeX gives the next footnote, where that counts.
    next_note: Option<u64>,
    /// Parts of headings that no change of case may touch.
    caseless: Vec<String>,
    /// Some reference prints a section number.
    refers_to_sections: bool,
    /// The lowest level of heading among them.
    deepest_section: usize,
    /// Section numbers as LaTeX will count them.
    counts: [u64; 3],
    zones: zones::Zones,
    /// Some text has a long part that cannot be broken.
    stiff: bool,
    /// Labels that running text points at.
    targets: HashSet<String>,
    /// What stands before the text being printed, when that is a part of a
    /// sentence, e.g. the inside of `\emph`.
    before: Option<String>,
    /// The work now cited is cited again in the same paragraph.
    cited_later: bool,
    known: Known,
    /// Colours of text, in the order of their names.
    colors: Vec<crate::ir::Color>,
    /// Languages of foreign words, by babel's names.
    languages: BTreeSet<&'static str>,
    /// So few of them that switching the font will do.
    few_foreign: bool,
}

/// What a first pass over the paper found out, for decisions that depend on
/// text printed later.
#[derive(Debug, Default)]
struct Known {
    /// LaTeX labels that exist; `None` during the first pass.
    labels: Option<HashSet<String>>,
    targets: HashSet<String>,
    hyperref: bool,
    /// The numbers of the equations.
    numbers: Vec<Option<String>>,
    /// Sections have numbers, though the class prints none by itself.
    sections: bool,
    /// Lines of the old title page that a note has now.
    noted: Vec<String>,
}

pub fn write(paper: &Paper, journal: &Journal) -> Export {
    let own = crate::journals::parts::stray_notes(paper, journal);
    let paper = own.as_ref().unwrap_or(paper);
    let mut first = Writer::new(paper, journal, Known::default());
    let text = first.document();
    let told = crate::journals::parts::with_told(paper, &first.told);
    let (paper, noted) = match &told {
        Some((paper, noted)) => (paper, noted.clone()),
        None => (paper, Vec::new()),
    };
    let known = Known {
        noted,
        labels: Some(
            text.split("\\label{")
                .skip(1)
                .filter_map(|rest| rest.split_once('}'))
                .map(|(label, _)| label.to_string())
                .collect(),
        ),
        hyperref: first.packages.contains_key("hyperref") || journal.provides.contains(&"hyperref"),
        targets: first.targets,
        numbers: first.numbers.wanted,
        sections: first.refers_to_sections,
    };
    let mut w = Writer::new(paper, journal, known);
    let mut tex = w.document();
    tell_doubled(&mut w, &tex);
    tell_missing(&mut w, &mut tex);
    tell_mails(&mut w, &tex);
    tell_notes(&mut w, &mut tex);
    tell_links(&mut w, &mut tex);
    tell_edges(&mut w, &tex);
    tell_names(&mut w, &tex);

    let mut assets: Vec<Asset> = w
        .used_assets
        .iter()
        .filter_map(|&i| paper.assets.get(i))
        .map(|a| Asset {
            path: a.path.clone(),
            data: a.data.clone(),
        })
        .collect();
    assets.extend(paper.bib.iter().map(|b| {
        let text = w.bib_text(&b.text);
        Asset {
            path: b.name.clone(),
            data: match journal.class {
                "ascelike" => with_fields(
                    &wrapped_urls(&text),
                    &[("phdthesis", "address"), ("mastersthesis", "address")],
                )
                .into_bytes(),
                _ if journal.bib_style == "rsc" => with_fields(
                    &text,
                    &[("article", "pages"), ("techreport", "institution")],
                )
                .into_bytes(),
                "acmart" => undated(&text).into_bytes(),
                _ => text.into_bytes(),
            },
        }
    }));
    Export {
        tex,
        assets,
        warnings: w.warnings,
        inputs: paper.inputs.clone(),
    }
}

/// Says which addresses went with a link that has no place in the class.
fn tell_links(w: &mut Writer, tex: &mut String) {
    let lost = crate::net::lost_links(w.paper, tex);
    if lost.is_empty() {
        return;
    }
    let one = |(words, url): &(String, String)| match words.as_str() {
        words if words.is_empty() || words == url => tex::one_line(url),
        words => format!("{words}: {}", tex::one_line(url)),
    };
    let lost: Vec<String> = lost.iter().map(one).collect();
    let lines: String = lost
        .iter()
        .map(|l| format!("% A link of the original: {l}\n"))
        .collect();
    w.warn(format!(
        "These links have no place in the LaTeX; their addresses are in a comment at the top of \
         the .tex: {}.",
        lost.join("; ")
    ));
    tex.insert_str(0, &lines);
}

/// Says which footnotes the pages have lost themselves.
fn tell_notes(w: &mut Writer, tex: &mut String) {
    let lost = crate::net::lost_notes(w.paper, tex);
    if lost.is_empty() {
        return;
    }
    // An address that nobody can see in the paper is not ours to publish.
    let one = |n: &String| {
        let words = n.split_whitespace().map(|word| match word.contains('@') {
            true => "[an e-mail address]",
            false => word,
        });
        words.collect::<Vec<_>>().join(" ")
    };
    let lost: Vec<String> = lost.iter().map(one).collect();
    w.warn(format!(
        "Typst prints the marks of these footnotes, but not their text, so they are only in a \
         comment at the top of the .tex; please add what you want printed: “{}”.",
        lost.join("”; “")
    ));
    let lines = lost.iter();
    let lines = lines.map(|n| format!("% A footnote that Typst does not print: {n}\n"));
    tex.insert_str(0, &lines.collect::<String>());
}

/// Says what belongs to the pages or to the PDF and not to the text.
fn tell_edges(w: &mut Writer, tex: &str) {
    let mut lost = crate::net::lost_edges(w.paper, tex);
    if !lost.is_empty() {
        let rest = lost.len().saturating_sub(4);
        lost.truncate(4);
        let more = match rest {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        w.warn(format!(
            "The journal prints its own running heads and page numbers, so these lines at the edge \
             or in the background of your pages are left out: “{}”{more}. If one of them has to \
             stay, put it into the text.",
            lost.join("”; “")
        ));
    }
    let attached = &w.paper.printed.attached;
    if !attached.is_empty() {
        w.warn(format!(
            "These files are attached to your PDF, which LaTeX does not do here; please send them \
             to the journal yourself: {}.",
            attached.join(", ")
        ));
    }
}

/// Says where the name of a hidden author is left, in the description of a
/// picture or in an address.
fn tell_names(w: &mut Writer, tex: &str) {
    for name in &w.paper.front.hidden {
        let Some(line) = crate::net::line_with(w.paper, tex, name) else {
            continue;
        };
        w.warn(format!(
            "This paper is anonymous, but the name “{name}” is still in the .tex, where a reader \
             of your PDF does not see it: “{line}”. Please take it out."
        ));
    }
}

/// Says which e-mail addresses are at most in a comment.
fn tell_mails(w: &mut Writer, tex: &str) {
    let lost = crate::net::lost_mails(w.paper, tex);
    if !lost.is_empty() {
        w.warn(format!(
            "These e-mail addresses of the paper are not in the LaTeX, unless in a comment; \
             please add them to their authors: {}.",
            lost.join(", ")
        ));
    }
}

/// Says which passages stand in the LaTeX again.
fn tell_doubled(w: &mut Writer, tex: &str) {
    for text in crate::net::doubled(w.paper, tex) {
        let words: Vec<&str> = text.split_whitespace().collect();
        let start = words[..words.len().min(12)].join(" ");
        let more = if words.len() > 12 { " …" } else { "" };
        w.warn(format!(
            "This passage of {} words stands twice in the LaTeX, but once on the paper's pages; \
             please check whether one of them can go: “{start}{more}”.",
            words.len()
        ));
    }
}

/// Says which words of the paper's pages did not get into the LaTeX.
fn tell_missing(w: &mut Writer, tex: &mut String) {
    let missing = crate::net::missing(w.paper, tex);
    if missing.is_empty() {
        return;
    }
    let mut lines = String::from("% On the paper's pages, but not in this file:\n");
    let mut told = Vec::new();
    for lost in &missing {
        lines.push_str(&format!("% Page {}: {}\n", lost.page, lost.text));
        let words: Vec<&str> = lost.text.split_whitespace().collect();
        let start = words[..words.len().min(12)].join(" ");
        let more = if words.len() > 12 { " …" } else { "" };
        let after = match lost.after.as_str() {
            "" => String::new(),
            after => format!(", after “{after}”"),
        };
        told.push(format!("“{start}{more}” (page {}{after})", lost.page));
    }
    let rest = told.len().saturating_sub(6);
    told.truncate(6);
    let mut told = told.join("; ");
    if rest > 0 {
        told.push_str(&format!("; and {rest} more"));
    }
    w.warn(format!(
        "Words that the paper prints did not get into the LaTeX. Please put them in by hand; they \
         are in a comment at the top of the .tex, too: {told}."
    ));
    tex.insert_str(0, &lines);
}

/// `(\eqref{a}, \eqref{b})` → `(\ref{a}, \ref{b})`, `(\eqref{a})` →
/// `\eqref{a}`: the author's parentheses are the ones around the number.
pub fn without_double_parens(text: &str) -> String {
    const OPEN: &str = "(\\eqref{";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(OPEN) {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let list = from[1..].split_once(')').map_or("", |(list, _)| list);
        let only_numbers = !list.contains('\n')
            && list.split("\\eqref{").skip(1).all(|part| {
                part.split_once('}').is_some_and(|(_, between)| {
                    let between = between.trim_matches([' ', '~', ',', '-', '–', ';']);
                    matches!(between, "" | "and" | "or" | "to")
                })
            });
        if !only_numbers || out.ends_with('\\') {
            out.push_str(OPEN);
            rest = &from[OPEN.len()..];
            continue;
        }
        if list.matches("\\eqref{").count() == 1 {
            out.push_str(list);
        } else {
            out.push_str(&format!("({})", list.replace("\\eqref{", "\\ref{")));
        }
        rest = &from[list.len() + 2..];
    }
    out + rest
}

/// For a style that prints addresses as mere text, where `#` and `%` stop LaTeX.
fn wrapped_urls(bib: &str) -> String {
    let line = |line: &str| match line
        .strip_prefix("  url = {")
        .and_then(|l| l.trim_end_matches(',').strip_suffix('}'))
    {
        Some(url) if !url.contains('\\') => format!("  url = {{\\url{{{url}}}}},"),
        _ => line.to_string(),
    };
    let lines: Vec<String> = bib.split('\n').map(line).collect();
    lines.join("\n")
}

/// Adds fields as empty ones where they are missing: some bibliography styles
/// stop at an entry without them.
fn with_fields(bib: &str, needed: &[(&str, &str)]) -> String {
    let entry = |entry: &str| {
        let Some((kind, _)) = entry.split_once('{') else {
            return entry.to_string();
        };
        let kind = kind.trim_start_matches('@');
        let mut entry = entry.to_string();
        for (_, field) in needed.iter().filter(|(k, _)| *k == kind) {
            if entry.contains(&format!("\n  {field} = ")) {
                continue;
            }
            if let Some(at) = entry.find(",\n") {
                entry.insert_str(at + 1, &format!("\n  {field} = {{}},"));
            }
        }
        entry
    };
    let entries: Vec<String> = bib.split("\n@").map(entry).collect();
    entries.join("\n@")
}

/// Says that an entry has no year, in the words of ACM's style. The style
/// does so itself, but LaTeX stops at its label once two undated entries of
/// the same authors get letters.
fn undated(bib: &str) -> String {
    let entry = |entry: &str| {
        let has = |field: &str| entry.contains(&format!("\n  {field} = "));
        let kind = entry.split('{').next().unwrap_or_default();
        let kind = kind.trim_start_matches('@').to_lowercase();
        let whole = !matches!(kind.as_str(), "string" | "preamble" | "comment");
        match entry.find(",\n") {
            Some(at) if whole && !["year", "date", "crossref", "xdata"].into_iter().any(has) => {
                let (head, rest) = entry.split_at(at + 1);
                format!("{head}\n  year = {{[n. d.]}},{rest}")
            }
            _ => entry.to_string(),
        }
    };
    let entries: Vec<String> = bib.split("\n@").map(entry).collect();
    // A single one gets no letter.
    let changed = entries.iter().filter(|e| e.contains("{[n. d.]}")).count();
    if changed > 1 {
        entries.join("\n@")
    } else {
        bib.to_string()
    }
}

/// A heading that runs into its paragraph is set when that starts. If a Chinese
/// character starts it, the CJK package takes the heading for one, too.
fn with_run_in_headings(text: &str, class: &str, family: &str) -> String {
    let mut out = Vec::new();
    let mut after = false;
    for line in text.lines() {
        let display = line.starts_with("\\subsection")
            && !matches!(
                class,
                "nature" | "amsart" | "amsproc" | "aomart" | "ijmart" | "smfart"
            );
        let level = line.trim_start_matches("\\sub").trim_start_matches("sub");
        let heading = line.starts_with("\\sub") || line.starts_with("\\paragraph");
        if heading
            && !display
            && ["section", "\\paragraph", "paragraph"]
                .iter()
                .any(|h| level.starts_with(h))
        {
            after = true;
        } else if after && !line.is_empty() && !line.starts_with("\\label") {
            after = false;
            if line.starts_with(|c| tex::in_cjk(family, c)) {
                out.push(format!("\\leavevmode {line}"));
                continue;
            }
        }
        out.push(line.to_string());
    }
    let end = if text.ends_with('\n') { "\n" } else { "" };
    out.join("\n") + end
}

/// The LaTeX names of labels that are no longer apart once their accents are
/// gone. A label that LaTeX can take as it is keeps its name.
fn unique_labels(names: &[String]) -> HashMap<String, String> {
    let (kept, changed): (Vec<&String>, Vec<&String>) =
        names.iter().partition(|name| tex::label(name) == **name);
    let mut taken: HashSet<String> = kept.into_iter().cloned().collect();
    let mut out = HashMap::new();
    for name in changed {
        if out.contains_key(name) {
            continue;
        }
        let plain = tex::label(name);
        let mut own = plain.clone();
        let mut n = 2;
        while !taken.insert(own.clone()) {
            own = format!("{plain}-{n}");
            n += 1;
        }
        if own != plain {
            out.insert(name.clone(), own);
        }
    }
    out
}

const PLACE: char = '\u{e002}';

impl<'a> Writer<'a> {
    fn new(paper: &'a Paper, journal: &'a Journal, known: Known) -> Self {
        Self {
            paper,
            journal,
            packages: BTreeMap::new(),
            options: Vec::new(),
            setup: Vec::new(),
            preamble: Vec::new(),
            title_block: String::new(),
            theorem_plan: theorem::Plan::new(&paper.body, journal.class, journal.theorems),
            labels: unique_labels(&paper.labels),
            used_assets: BTreeSet::new(),
            algorithm_word: String::new(),
            warnings: paper.warnings.clone(),
            told: Vec::new(),
            in_float: false,
            in_table: false,
            cell_room: None,
            on_fill: false,
            in_list: 0,
            in_enum: 0,
            in_box: false,
            in_argument: false,
            wide: false,
            shrink: 1.0,
            row_scale: 1.0,
            long_words: false,
            theirs: paper.column_width,
            panel: None,
            column: 1.0,
            narrow: None,
            held_notes: Vec::new(),
            pairs_span: Default::default(),
            in_body: false,
            table_notes: Vec::new(),
            numbers: Default::default(),
            appendix_sep: None,
            series: Default::default(),
            italic: false,
            bold: false,
            roman: false,
            in_heading: false,
            one_paragraph: false,
            marks_only: false,
            // Behind a title page without notes they start at 1.
            next_note: (paper.front.thanks.is_empty()
                && paper.front.authors.iter().all(|a| a.note.is_none()))
            .then_some(1),
            caseless: Vec::new(),
            refers_to_sections: false,
            deepest_section: 0,
            counts: [0; 3],
            zones: zones::Zones::new(&paper.body),
            stiff: false,
            targets: HashSet::new(),
            before: None,
            cited_later: false,
            known,
            colors: Vec::new(),
            languages: BTreeSet::new(),
            few_foreign: false,
        }
    }

    /// The whole `.tex` file.
    fn document(&mut self) -> String {
        let paper = self.paper;
        self.number_equations();
        for option in self.theorem_plan.options.clone() {
            self.option(option);
        }
        self.refers_to_sections |= self.theorem_plan.by_section() || self.paper.names_sections;
        // Titles and abstracts are copied into forms: no fine tuning there.
        let clean = |text: String| text.replace("-\\hspace{0pt}", "-");
        // Most of it goes into the arguments of commands.
        self.one_paragraph = true;
        let mut front = clean((self.journal.front)(self));
        self.one_paragraph = false;
        self.title_block = clean(std::mem::take(&mut self.title_block));
        let ordered = order(&paper.body, self.journal);
        let mut body = ordered.as_slice();
        if let Some(teaser) = self.teaser(body) {
            front = front.replacen("\\maketitle\n", &format!("{teaser}\\maketitle\n"), 1);
            body = &body[1..];
        }
        // Some classes have the title page in the preamble.
        let printed = format!("{}\n{front}", self.title_block);
        let old = crate::journals::parts::old_text(self, &printed);
        let blocks = self.arrange(body);
        let front = old + &front + self.below_title(&blocks);
        self.roman = !matches!(self.journal.class, "IEEEtran" | "nature");
        self.long_words = true;
        let body = self.blocks(&blocks);
        self.long_words = false;
        self.roman = false;
        let has_bib = paper
            .body
            .iter()
            .any(|b| matches!(b, ir::Block::Bibliography { .. }));
        let tail = if has_bib || paper.bib.is_empty() {
            String::new()
        } else {
            self.bibliography()
        };
        if !self.targets.is_empty() || !paper.bib.is_empty() {
            // Makes references and citations live, and long addresses in the
            // bibliography breakable.
            self.need("hyperref");
        }
        let mut text = without_double_parens(&format!("{front}{body}{tail}"));
        text = with_one_list(&text);
        if !cites(&text) && !cites(&self.title_block) && !self.caseless.iter().any(|t| cites(t)) {
            text = without_empty_list(&text);
        }
        if let Some(family) = paper.cjk.filter(|_| self.need("CJKutf8")) {
            text = with_run_in_headings(&text, self.journal.class, family);
            if self.journal.class == "achemso" {
                // The class prints the title page before the text starts.
                self.setup.push(format!(
                    "\\AddToHook{{begindocument/before}}{{\\CJK{{UTF8}}{{{family}}}}}"
                ));
            } else {
                let elsewhere = paper.bib.iter().any(|b| tex::has_cjk(&b.text, family))
                    || tex::has_cjk(&self.title_block, family)
                    || matches!(self.lang(), "zh" | "ja" | "ko");
                let scoped = (!elsewhere).then(|| tex::scoped_cjk(&text, family));
                text = scoped.flatten().unwrap_or_else(|| {
                    // Some classes print captions or addresses at the very end.
                    self.setup.push(
                        "\\AddToHook{enddocument/afterlastpage}{\\endCJK} % closes \\CJK below"
                            .into(),
                    );
                    format!(
                        "\\CJK{{UTF8}}{{{family}}} % sets the Chinese and Japanese characters\n\n{text}"
                    )
                });
            }
        }
        // A few words do without babel, which would bring its own words for
        // figures and tables into the class.
        let foreign = tex::count_foreign(&text) + tex::count_foreign(&self.title_block);
        self.few_foreign = self.lang() == "en" && (1..=30).contains(&foreign);
        let mut preamble = self.finish_preamble(&text);
        let mut theirs = self.theorem_plan.theirs.to_vec();
        if self.journal.class == "achemso" {
            theirs.extend(["scheme", "chart", "graph"]);
        }
        let missing = guard::missing(&preamble, &text, &theirs);
        if !missing.is_empty() {
            preamble.truncate(preamble.trim_end().len());
            preamble.push_str(&format!("\n{missing}"));
        }
        let whole = format!("{preamble}\n\\begin{{document}}\n\n{text}\\end{{document}}\n");
        if self.few_foreign {
            tex::foreign_by_encoding(&whole)
        } else {
            whole
        }
    }
}

/// Whether any work is cited, in the text or out of it (`\\nocite`).
fn cites(text: &str) -> bool {
    text.split('\\').skip(1).any(|part| {
        let name = part.split(|c: char| !c.is_ascii_alphabetic()).next();
        name.is_some_and(|n| n.contains("cite") || n.contains("Cite"))
    })
}

/// BibTeX makes one list: the last one has all works.
fn with_one_list(text: &str) -> String {
    let lists = |line: &str| line.starts_with("\\bibliography{");
    let mut left = text.lines().filter(|l| lists(l)).count();
    if left < 2 {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        if left == 1 || !line.starts_with("\\bibliography") {
            out.push_str(line);
        }
        left -= usize::from(lists(line) && left > 1);
    }
    out
}

/// A list without works stops BibTeX, and LaTeX in some classes. The author
/// may cite something later.
fn without_empty_list(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut told = false;
    for line in text.split_inclusive('\n') {
        if line.starts_with("\\bibliography") {
            if !told {
                out.push_str("% No work is cited yet. With the first \\cite, take in:\n");
                told = true;
            }
            out.push_str("% ");
        }
        out.push_str(line);
    }
    out
}

/// The appendices before the references, where the journal wants that, and
/// IEEE's acknowledgment between the two.
fn order(body: &[ir::Block], journal: &Journal) -> Vec<ir::Block> {
    use ir::Block;
    let mut body = body.to_vec();
    let list = |b: &Block| matches!(b, Block::Bibliography { .. } | Block::References(_));
    let Some(at) = body.iter().position(list) else {
        return body;
    };
    let appendix = body[at..]
        .iter()
        .any(|b| matches!(b, Block::AppendixStart | Block::Series(_)));
    // Lists by chapter stay in their chapters.
    let several = body.iter().filter(|b| list(b)).count() > 1;
    if !journal.references_last || !appendix || several {
        return body;
    }
    let mut from = at;
    if journal.class == "IEEEtran" {
        let last = body[..at]
            .iter()
            .rposition(|b| matches!(b, Block::Heading { .. }));
        if let Some(Block::Heading {
            body: title,
            numbered: false,
            ..
        }) = last.map(|i| &body[i])
        {
            let title = crate::journals::parts::text_of(title).to_lowercase();
            if title.starts_with("acknowledg") {
                from = last.unwrap_or(at);
            }
        }
    }
    let moved: Vec<Block> = body.drain(from..=at).collect();
    body.extend(moved);
    body
}

impl Writer<'_> {
    /// ACM's picture across the page between the authors and the abstract.
    fn teaser(&mut self, body: &[ir::Block]) -> Option<String> {
        if self.journal.class != "acmart" || self.journal.columns < 2 {
            return None;
        }
        let Some(ir::Block::Figure(figure)) = body.first() else {
            return None;
        };
        if !figure.wide || figure.kind != ir::FigureKind::Image || figure.caption.is_none() {
            return None;
        }
        let text = self.blocks(&body[..1]);
        let (_, inside) = text.trim_end().split_once("\\centering\n")?;
        let inside = inside.strip_suffix("\\end{figure*}")?;
        Some(format!(
            "\\begin{{teaserfigure}}\n\\centering\n{inside}\\end{{teaserfigure}}\n"
        ))
    }

    /// Loads a package, unless the class does. False when the class cannot
    /// live with it; the caller then has to do without.
    pub fn need(&mut self, package: &str) -> bool {
        self.need_with(package, "")
    }

    pub fn need_with(&mut self, package: &str, options: &str) -> bool {
        if !self.can(package) {
            return false;
        }
        if !self.journal.provides.contains(&package) {
            let options = match (package, options) {
                // Links stay live without coloured boxes around them.
                ("hyperref", "") => "hidelinks",
                _ => options,
            };
            let slot = self.packages.entry(package.to_string()).or_default();
            if slot.is_empty() {
                *slot = options.to_string();
            }
        }
        true
    }

    /// Whether the class lives with a package.
    pub fn can(&self, package: &str) -> bool {
        !self.journal.clashes.contains(&package)
    }

    /// Adds a class option.
    pub fn option(&mut self, option: &str) {
        if !self.options.iter().any(|o| o == option) {
            self.options.push(option.to_string());
        }
    }

    /// Adds a preamble line once.
    pub fn define(&mut self, line: &str) {
        if !self.preamble.iter().any(|l| l == line) {
            self.preamble.push(line.to_string());
        }
    }

    /// Title-page commands that the class reads before `\begin{document}`.
    pub fn title_block(&mut self, text: &str) {
        self.title_block.push_str(text);
        self.title_block.push('\n');
    }

    /// Primary language subtag of the paper.
    pub fn lang(&self) -> &str {
        match self.paper.lang.split(['-', '_']).next() {
            Some(lang) if !lang.is_empty() => lang,
            _ => "en",
        }
    }

    /// The word `Keywords` in the paper's language.
    pub(crate) fn keywords_word(&self) -> String {
        if let (true, Some(own)) = (self.lang() != "en", &self.paper.front.wording.keywords) {
            return own.clone();
        }
        match self.lang() {
            "de" => "Schlagwörter",
            "fr" => "Mots-clés",
            "es" => "Palabras clave",
            "it" => "Parole chiave",
            "pt" => "Palavras-chave",
            "ca" => "Paraules clau",
            "nl" => "Trefwoorden",
            "pl" => "Słowa kluczowe",
            "cs" => "Klíčová slova",
            "sv" => "Nyckelord",
            "da" => "Nøgleord",
            "tr" => "Anahtar kelimeler",
            "ru" => "Ключевые слова",
            "vi" => "Từ khóa",
            "uk" => "Ключові слова",
            "el" => "Λέξεις-κλειδιά",
            "zh" => "关键词",
            "ja" => "キーワード",
            _ => "Keywords",
        }
        .to_string()
    }

    /// Whether the class sets some section titles in capitals.
    pub(crate) fn shouts(&self) -> bool {
        matches!(
            self.journal.class,
            "aastex631"
                | "acmart"
                | "ascelike"
                | "mnras"
                | "spie"
                | "amsart"
                | "amsproc"
                | "aomart"
                | "smfart"
                | "apa7"
                | "ijmart"
                | "philosophersimprint"
                | "revtex4-2"
                | "tufte-handout"
                | "worlddev"
        )
    }

    /// The name of an author.
    pub fn name(&mut self, name: &str) -> String {
        let name = self.text(name);
        self.keep_case(name)
    }

    /// Text that the class may turn into capitals.
    pub(crate) fn keep_case(&mut self, text: String) -> String {
        if !self.shouts() {
            return text;
        }
        let text = match self.paper.cjk {
            Some(family) => tex::keep_case(&text, family),
            None => text,
        };
        // A command by its name keeps whatever it stands for.
        let raw = matches!(
            self.journal.class,
            "aastex631" | "ascelike" | "mnras" | "spie"
        );
        tex::caseless(&text, raw, &mut self.caseless)
    }

    /// Defines what [`Self::keep_case`] took out.
    fn caseless_parts(&mut self) {
        for (i, part) in self.caseless.iter().enumerate() {
            let why = match i {
                0 => " % kept as it is in headings that the class sets in capitals",
                _ => "",
            };
            self.setup.push(format!(
                "\\DeclareRobustCommand{{{}}}{{{part}}}{why}",
                tex::caseless_name(i)
            ));
        }
    }

    /// The script of the paper's language, unless it is Latin.
    pub(crate) fn script(&self) -> Option<tex::Script> {
        tex::Script::of_language(self.lang())
    }

    /// Whether a note tells this line of the old title page.
    pub fn is_noted(&self, line: &String) -> bool {
        self.known.noted.contains(line)
    }

    pub fn warn(&mut self, message: impl Into<String>) {
        let message = message.into();
        if !self.warnings.contains(&message) {
            self.warnings.push(message);
        }
    }

    /// Escapes plain text.
    pub fn text(&mut self, text: &str) -> String {
        let (text, drawn) = self.without_drawn(text);
        let text = with_breaks(&self.escaped(&text), self.long_words);
        Self::with_drawn(text, drawn)
    }

    /// Escapes code for `\texttt`.
    fn code_text(&self, text: &str) -> String {
        let (text, drawn) = self.without_drawn(text);
        Self::with_drawn(tex::code(&text), drawn)
    }

    /// Some words are pictures: a sign holds their place.
    fn without_drawn(&self, text: &str) -> (String, Vec<String>) {
        let mut drawn = Vec::new();
        let main = crate::rtl::is_language(self.lang());
        let text = crate::rtl::replace(text, main, false, |run| {
            drawn.push(self.drawn_words(run)?);
            Some(PLACE.to_string())
        });
        (text, drawn)
    }

    fn with_drawn(mut text: String, drawn: Vec<String>) -> String {
        for run in drawn {
            text = text.replacen(PLACE, &run, 1);
        }
        text
    }

    /// A stretch of text from right to left, if all its words were drawn.
    fn drawn_words(&self, run: &str) -> Option<String> {
        let glyphs = self.paper.glyphs.as_ref()?;
        let mut words = Vec::new();
        for word in crate::rtl::words(run) {
            let at = glyphs.words.iter().position(|w| w == word)?;
            let page = glyphs.chars.len() + at + 1;
            // The words themselves are for whoever edits the paper.
            let command = if word.contains(crate::rtl::is_rtl) {
                "rtlword"
            } else {
                "drawnword"
            };
            words.push(format!(
                "\\{command}{{{page}}}{{{}}}",
                word.replace(['%', '#', '&'], "")
            ));
        }
        Some(match words.as_slice() {
            [word] => word.clone(),
            _ => format!("\\rtltext{{{}}}", words.join(" ")),
        })
    }

    /// A bibliography file with words from right to left as in the text.
    fn bib_text(&self, text: &str) -> String {
        // A comma behind a name belongs to BibTeX.
        crate::rtl::replace(text, false, true, |run| {
            Some(format!("{{{}}}", self.drawn_words(run)?))
        })
    }

    fn escaped(&mut self, text: &str) -> String {
        let mut text = tex::escape(text);
        if self.journal.babel && self.can("babel") {
            let (marked, used) = tex::foreign_words(&text, self.script());
            text = marked;
            self.languages.extend(used);
        }
        if self.lang() == "en" {
            return text;
        }
        // „So“ reads better than „So``.
        text = text.replace("``", "“").replace("''", "”");
        if self.lang() == "fr" {
            // These marks never start a line.
            for mark in ["»", ";", ":", "!", "?"] {
                text = text.replace(&format!(" {mark}"), &format!("~{mark}"));
            }
            text = text.replace("« ", "«~");
        }
        text
    }

    /// An affiliation on one line.
    pub fn affiliation(&mut self, index: usize) -> String {
        let Some(a) = self.paper.front.affiliations.get(index) else {
            return String::new();
        };
        let parts = [
            a.department.as_ref(),
            Some(&a.institution),
            a.address.as_ref(),
            a.city.as_ref(),
            a.region.as_ref(),
            a.postcode.as_ref(),
            a.country.as_ref(),
        ];
        let line: Vec<&str> = parts
            .into_iter()
            .flatten()
            .map(String::as_str)
            .filter(|p| !p.is_empty())
            .collect();
        self.text(&line.join(", "))
    }

    /// The LaTeX name of a label. Typst names stay as they are wherever LaTeX
    /// can take them.
    pub fn label(&self, name: &str) -> String {
        self.labels
            .get(name)
            .cloned()
            .unwrap_or_else(|| tex::label(name))
    }

    pub fn bibliography(&mut self) -> String {
        let files: Vec<_> = self
            .paper
            .bib
            .iter()
            .map(|b| {
                b.name
                    .rsplit_once('.')
                    .map_or(b.name.as_str(), |(s, _)| s)
                    .to_string()
            })
            .collect();
        if let Citations::Natbib { .. } = self.journal.citations {
            self.need_with("natbib", self.journal.natbib);
        }
        let style = match self.journal.bib_style {
            "" => String::new(),
            style => format!("\\bibliographystyle{{{style}}}\n"),
        };
        format!("{style}\\bibliography{{{}}}\n\n", files.join(","))
    }
}

/// An e-mail address, a path or a number of a register that is longer than half
/// a narrow line, with places to break after its signs.
fn address(word: &str) -> Option<String> {
    const SIGNS: &str = "@/._:-=?&";
    let bare = word.trim_end();
    let long = bare.chars().count() >= 26;
    // Words joined by hyphens are none, however long.
    let inner = bare.trim_end_matches(['.', ',', ';', ':', ')']);
    let joints = inner.matches(['.', '/']).count();
    let compound = !inner.contains(['@', '_']) && joints < 2;
    let odd = bare.contains(['{', '}', '$', '~']) || bare.replace("\\_", "").contains('\\');
    if !long || odd || compound || bare.matches(|c| SIGNS.contains(c)).count() < 2 {
        return None;
    }
    let mut out = String::with_capacity(word.len() + 40);
    let chars: Vec<char> = word.chars().collect();
    let mut last = 0;
    for (i, c) in chars.iter().enumerate() {
        out.push(*c);
        let left = bare.chars().count().saturating_sub(i + 1);
        let next = chars.get(i + 1).is_some_and(|c| c.is_alphanumeric());
        let number = i > 0 && chars[i - 1].is_ascii_digit() && *c == '.';
        let number = number && chars.get(i + 1).is_some_and(char::is_ascii_digit);
        if SIGNS.contains(*c) && next && !number && i + 1 - last > 2 && left > 2 {
            out.push_str("\\allowbreak{}");
            last = i + 1;
        }
    }
    (last > 0).then_some(out)
}

/// Places where a very long word may end a line: after the strokes of
/// `glass/ITO/perovskite/Au`, and inside the parts of `cluster‑randomised`.
/// LaTeX does not divide `2-phenylcyclopropanecarboxylic` but at its hyphen.
fn with_breaks(text: &str, in_body: bool) -> String {
    const HYPHEN: char = '\u{2011}';
    if !text.contains(['/', '-', '·', '@', '.', '_', HYPHEN]) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for word in text.split_inclusive([' ', '~', '\n']) {
        let start = out.len();
        let long = word.trim_end().chars().count() >= 14;
        let strokes = word.matches('/').count();
        // Full stops are for numbers here: `Ru(0.8)/CoFeB(1.0)/MgO(1.1)`.
        let number = |at: usize| word[..at].ends_with(|c: char| c.is_ascii_digit());
        let plain = !word.contains(['\\', '{', ':'])
            && word
                .trim_end()
                .trim_end_matches('.')
                .match_indices('.')
                .all(|(at, _)| number(at));
        if long && plain && strokes >= 2 {
            let head = word.trim_start_matches('/');
            out.push_str(&word[..word.len() - head.len()]);
            out.push_str(&head.replace('/', "/\\allowbreak "));
        } else if long && word.contains(HYPHEN) {
            // The words on both sides can be hyphenated, but not cut here.
            out.push_str(&word.replace(HYPHEN, "\u{2011}\\nobreak\\hspace{0pt}"));
        } else if long && word.contains('·') && !word.contains('{') {
            // `25.1/(1·230000·0.167)` and `0.41·√(25.1/…)`, typed as text.
            for (i, part) in word.split('·').enumerate() {
                let inside = !out[start..].matches('$').count().is_multiple_of(2);
                out.push_str(match (i, inside) {
                    (0, _) => "",
                    (_, true) => "·",
                    (_, false) => "·\\allowbreak ",
                });
                out.push_str(part);
            }
        } else if let Some(address) = address(word).filter(|_| in_body) {
            out.push_str(&address);
        } else if long && plain && word.contains('-') {
            let mut parts = word.split('-');
            out.push_str(parts.next().unwrap_or_default());
            for part in parts {
                // Names keep whole.
                let letters = part.chars().take_while(|c| c.is_lowercase()).count();
                out.push_str(if letters > 14 { "-\\hspace{0pt}" } else { "-" });
                out.push_str(part);
            }
        } else {
            out.push_str(word);
        }
    }
    out
}
