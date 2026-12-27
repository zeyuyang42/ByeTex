//! Prints the neutral model as LaTeX.

mod block;
pub(crate) use block::has_graphic;
mod class;
mod code;
mod float;
mod inline;
mod math;
mod measure;
mod preamble;
mod table;
mod theorem;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::ir::{self, Paper};
use crate::journals::Journal;
use crate::{tex, Asset, Export};

/// Shared state while printing one paper for one journal.
pub struct Writer<'a> {
    pub paper: &'a Paper,
    pub journal: &'a Journal,
    /// Packages to load → options.
    packages: BTreeMap<String, String>,
    /// Extra preamble lines, in order, each once.
    preamble: Vec<String>,
    theorem_plan: theorem::Plan,
    /// Typst label → LaTeX label.
    labels: HashMap<String, String>,
    used_assets: BTreeSet<usize>,
    warnings: Vec<String>,
    /// How deep we are in lists, floats and the like.
    in_float: bool,
    in_table: bool,
    in_list: usize,
    /// How deep we are in numbered lists.
    in_enum: usize,
    /// Inside a box, which floats cannot leave.
    in_box: bool,
    /// Inside a command's argument, where verbatim text breaks.
    in_argument: bool,
    /// The float being printed spans both columns.
    wide: bool,
    /// Share of the line the current panel takes.
    panel: Option<f64>,
    /// Footnotes waiting for the end of the float or table they stand in.
    held_notes: Vec<String>,
    equation_numbers: math::Numbering,
}

pub fn write(paper: &Paper, journal: &Journal) -> Export {
    let mut w = Writer {
        paper,
        journal,
        packages: BTreeMap::new(),
        preamble: Vec::new(),
        theorem_plan: theorem::Plan::new(&paper.body, journal.class, journal.theorems),
        labels: HashMap::new(),
        used_assets: BTreeSet::new(),
        warnings: paper.warnings.clone(),
        in_float: false,
        in_table: false,
        in_list: 0,
        in_enum: 0,
        in_box: false,
        in_argument: false,
        wide: false,
        panel: None,
        held_notes: Vec::new(),
        equation_numbers: Default::default(),
    };
    w.name_labels();
    w.number_equations();
    let front = (journal.front)(&mut w);
    let body = w.blocks(&paper.body);
    let has_bib = paper
        .body
        .iter()
        .any(|b| matches!(b, ir::Block::Bibliography { .. }));
    let tail = if has_bib || paper.bib.is_empty() {
        String::new()
    } else {
        w.bibliography()
    };
    let preamble = w.finish_preamble();

    let tex = format!("{preamble}\n\\begin{{document}}\n\n{front}{body}{tail}\\end{{document}}\n");
    let mut assets: Vec<Asset> = w
        .used_assets
        .iter()
        .map(|&i| Asset {
            path: paper.assets[i].path.clone(),
            data: paper.assets[i].data.clone(),
        })
        .collect();
    assets.extend(paper.bib.iter().map(|b| Asset {
        path: b.name.clone(),
        data: b.text.clone().into_bytes(),
    }));
    Export {
        tex,
        assets,
        warnings: w.warnings,
    }
}

impl Writer<'_> {
    /// Loads a package, unless the class does.
    pub fn need(&mut self, package: &str) {
        self.need_with(package, "");
    }

    pub fn need_with(&mut self, package: &str, options: &str) {
        if !self.journal.provides.contains(&package) {
            let slot = self.packages.entry(package.to_string()).or_default();
            if slot.is_empty() {
                *slot = options.to_string();
            }
        }
    }

    /// Adds a preamble line once.
    pub fn define(&mut self, line: &str) {
        if !self.preamble.iter().any(|l| l == line) {
            self.preamble.push(line.to_string());
        }
    }

    pub fn warn(&mut self, message: impl Into<String>) {
        let message = message.into();
        if !self.warnings.contains(&message) {
            self.warnings.push(message);
        }
    }

    /// Escapes plain text.
    pub fn text(&mut self, text: &str) -> String {
        tex::escape(text)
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

    /// The LaTeX name of a label.
    pub fn label(&self, name: &str) -> String {
        self.labels
            .get(name)
            .cloned()
            .unwrap_or_else(|| tex::label(name))
    }

    fn name_labels(&mut self) {
        // Labels keep their Typst names wherever LaTeX can take them.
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
        format!(
            "\\bibliographystyle{{{}}}\n\\bibliography{{{}}}\n\n",
            self.journal.bib_style,
            files.join(",")
        )
    }
}
