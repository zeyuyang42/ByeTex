//! What each journal's class wants.
//!
//! A [`Journal`] is data plus one function, [`Journal::front`], that prints the
//! title page in that class's own commands. Journals that share a class share
//! the function.

use crate::write::Writer;

mod ieee;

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
    /// BibTeX style file, without extension.
    pub bib_style: &'static str,
    pub citations: Citations,
    /// Packages the class loads itself, so that we don't load them again.
    pub provides: &'static [&'static str],
    /// The class defines `theorem`, `lemma`, …; everything it defines is listed.
    pub theorems: &'static [&'static str],
    /// Words the class wants before a number; `None` keeps the author's.
    pub words: Words,
    /// Table captions go above the table.
    pub caption_above_table: bool,
    /// Prints everything between `\begin{document}` and the first section,
    /// and may add to the preamble.
    pub front: fn(&mut Writer) -> String,
}

/// Reference words in the journal's house style.
#[derive(Debug, Clone, Copy, Default)]
pub struct Words {
    pub figure: Option<&'static str>,
    pub table: Option<&'static str>,
    pub section: Option<&'static str>,
    /// `Some("")` prints just `(3)`.
    pub equation: Option<&'static str>,
}

/// Every journal, in the order `--list` prints them.
pub fn all() -> impl Iterator<Item = &'static Journal> {
    ieee::JOURNALS.iter()
}

pub fn find(id: &str) -> Option<&'static Journal> {
    all().find(|j| j.id.eq_ignore_ascii_case(id))
}
