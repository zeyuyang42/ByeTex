//! Typst → LaTeX in a journal's own class.
//!
//! The paper is *evaluated* by the Typst compiler, not read as text, so
//! functions, loops, imported templates and computed tables have already run by
//! the time we see it. The pipeline is:
//!
//! 1. [`world`] loads the project (files, fonts, local packages).
//! 2. [`engine`] runs the compiler with our own rule table: structural elements
//!    (headings, figures, equations, references, citations, …) have no built-in
//!    rule, so they reach us as real elements after the user's show rules ran.
//! 3. [`lower`] turns those elements into the neutral paper model in [`ir`].
//! 4. [`write`] prints the model as LaTeX for one of the [`journals`].
//!
//! The export never panics on a paper that Typst itself accepts: anything
//! without a LaTeX equivalent is drawn as a vector PDF or reported in
//! [`Export::warnings`].

pub mod engine;
pub mod ir;
pub mod journals;
pub mod lower;
pub mod tex;
pub mod world;
pub mod write;

use std::path::{Path, PathBuf};

/// What to export and how.
#[derive(Debug, Clone)]
pub struct Options {
    /// Project root. Defaults to the input file's directory.
    pub root: Option<PathBuf>,
    /// Journal id, see [`journals::all`].
    pub journal: String,
    /// Where `@preview`/`@local` packages are looked up, before the standard
    /// Typst directories. Nothing is ever downloaded.
    pub package_path: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            root: None,
            journal: "ieee".into(),
            package_path: None,
        }
    }
}

/// A file that belongs next to the `.tex` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    /// Path relative to the output directory, with forward slashes.
    pub path: String,
    pub data: Vec<u8>,
}

/// The finished export.
#[derive(Debug, Clone)]
pub struct Export {
    pub tex: String,
    pub assets: Vec<Asset>,
    /// Things a person should look at, in plain words.
    pub warnings: Vec<String>,
}

/// Why an export could not start or finish.
#[derive(Debug)]
pub enum Error {
    /// The input could not be read.
    Io(PathBuf, String),
    /// Typst itself rejects the paper; one line per diagnostic.
    Typst(Vec<String>),
    /// No such journal.
    UnknownJournal(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(path, err) => write!(f, "cannot read {}: {err}", path.display()),
            Self::Typst(errs) => {
                write!(f, "Typst cannot compile this paper:\n{}", errs.join("\n"))
            }
            Self::UnknownJournal(id) => write!(
                f,
                "unknown journal `{id}`; known: {}",
                journals::all().map(|j| j.id).collect::<Vec<_>>().join(", ")
            ),
        }
    }
}

impl std::error::Error for Error {}

/// Reads a Typst paper into the neutral model.
pub fn read(input: &Path, options: &Options) -> Result<ir::Paper, Error> {
    let world = world::ExportWorld::new(input, options)?;
    // Deeply nested papers recurse deeply, here and in the compiler.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn_scoped(scope, || {
                let mut paper = engine::evaluate(&world)?;
                lower::bib::finish(&mut paper);
                Ok(paper)
            })
            .map_err(|e| Error::Io(input.to_path_buf(), e.to_string()))?
            .join()
            .unwrap_or_else(|_| {
                Err(Error::Typst(vec![
                    "internal error while reading the paper".into()
                ]))
            })
    })
}

/// Exports a Typst paper as LaTeX.
pub fn export(input: &Path, options: &Options) -> Result<Export, Error> {
    let journal = journals::find(&options.journal)
        .ok_or_else(|| Error::UnknownJournal(options.journal.clone()))?;
    let paper = read(input, options)?;
    Ok(write::write(&paper, journal))
}
