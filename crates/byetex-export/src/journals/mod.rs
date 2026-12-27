//! What each journal's class wants.
//!
//! A [`Journal`] is data plus one function, [`Journal::front`], that prints the
//! title page in that class's own commands. Journals that share a class share
//! the function. Pieces that many title pages have in common are in [`parts`].
//!
//! Every entry here has been compiled with its real class. A venue whose class
//! is not part of TeX Live is left out rather than guessed.

use crate::write::Writer;

mod acm;
mod aps;
mod elsevier;
mod engineering;
mod general;
mod humanities;
mod ieee;
mod mathematics;
pub(crate) mod parts;
mod sciences;
mod springer;

/// How the class cites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Citations {
    /// `[1]`, through `\cite`.
    Numeric,
    /// natbib is loaded (by the class or by us): `\citep`, `\citet`.
    Natbib { author_year: bool },
}

/// One journal, or one family of journals that share a class.
pub struct Journal {
    /// What the user types after `--journal`.
    pub id: &'static str,
    pub name: &'static str,
    pub publisher: &'static str,
    pub class: &'static str,
    pub options: &'static str,
    /// Text columns on a page.
    pub columns: usize,
    /// BibTeX style file, without extension. Empty when the class picks one.
    pub bib_style: &'static str,
    pub citations: Citations,
    /// The numeric bibliography style also tells natbib who the authors are,
    /// so that `\citet` works.
    pub cites_names: bool,
    /// Options for natbib when we load it.
    pub natbib: &'static str,
    /// Packages the class loads itself, so that we don't load them again.
    pub provides: &'static [&'static str],
    /// Packages that break the class or are broken by it; never loaded.
    pub clashes: &'static [&'static str],
    /// Preamble lines this journal always wants, after the packages.
    pub setup: &'static [&'static str],
    /// The class defines `theorem`, `lemma`, …; everything it defines is listed.
    pub theorems: &'static [&'static str],
    /// Words the class wants before a number; `None` keeps the author's.
    pub words: Words,
    /// Table captions go above the table.
    pub caption_above_table: bool,
    /// The class leaves section numbers out. This line turns them on, for
    /// papers that refer to a section by its number.
    pub section_numbers: Option<&'static str>,
    /// Starts the appendices.
    pub appendix: &'static str,
    /// The appendices come before the list of references.
    pub references_last: bool,
    /// `\ref` to an appendix already prints the word `Appendix`.
    pub appendix_word: bool,
    /// babel may translate the class's fixed words.
    pub babel: bool,
    /// A line the class wants right after `\documentclass`.
    pub first: &'static str,
    /// Prints everything between `\begin{document}` and the first section,
    /// and may add to the preamble.
    pub front: fn(&mut Writer) -> String,
}

/// A plain two-sided `article`: what an entry says nothing about.
const BASE: Journal = Journal {
    id: "",
    name: "",
    publisher: "",
    class: "article",
    options: "",
    columns: 1,
    bib_style: "plain",
    citations: Citations::Numeric,
    cites_names: true,
    natbib: "",
    provides: &[],
    clashes: &[],
    setup: &[],
    theorems: &[],
    words: Words::KEEP,
    caption_above_table: true,
    section_numbers: None,
    appendix: "\\appendix",
    references_last: false,
    appendix_word: false,
    babel: true,
    first: "",
    front: general::article,
};

/// A reference word inside a sentence and at its start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Word {
    pub mid: &'static str,
    pub start: &'static str,
}

const fn word(mid: &'static str, start: &'static str) -> Option<Word> {
    Some(Word { mid, start })
}

/// Reference words in the journal's house style, for papers in English.
#[derive(Debug, Clone, Copy, Default)]
pub struct Words {
    pub figure: Option<Word>,
    pub table: Option<Word>,
    pub section: Option<Word>,
    /// An empty `mid` prints just `(3)`.
    pub equation: Option<Word>,
}

impl Words {
    /// The author's own words.
    pub const KEEP: Self = Self {
        figure: None,
        table: None,
        section: None,
        equation: None,
    };
}

/// Every journal, in the order `--list` prints them.
pub fn all() -> impl Iterator<Item = &'static Journal> {
    ieee::JOURNALS
        .iter()
        .chain(acm::JOURNALS)
        .chain(aps::JOURNALS)
        .chain(elsevier::JOURNALS)
        .chain(springer::JOURNALS)
        .chain(sciences::JOURNALS)
        .chain(engineering::JOURNALS)
        .chain(mathematics::JOURNALS)
        .chain(humanities::JOURNALS)
        .chain(general::JOURNALS)
}

pub fn find(id: &str) -> Option<&'static Journal> {
    all().find(|j| j.id.eq_ignore_ascii_case(id))
}
