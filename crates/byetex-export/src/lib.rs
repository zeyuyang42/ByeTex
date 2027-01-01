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
pub mod net;
mod own;
pub mod rtl;
pub mod tex;
pub mod world;
pub mod write;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub use own::Own;
pub use typst::foundations::Bytes;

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
    /// The class of the paper, if it was LaTeX before. Exported to the same
    /// journal it keeps its options.
    pub own: Option<Own>,
    /// Go on when only the pages of the paper fail in Typst, and tell why. For
    /// papers that were LaTeX before, which runs with a reference that leads
    /// nowhere.
    pub forgiving: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            root: None,
            journal: "ieee".into(),
            package_path: None,
            own: None,
            forgiving: false,
        }
    }
}

/// A paper whose files are in memory, for places without a disk.
#[derive(Debug, Clone, Default)]
pub struct Project {
    /// Every file by its path from the project root, with forward slashes.
    /// Packages are in `packages/preview/<name>/<version>/`.
    pub files: BTreeMap<String, Vec<u8>>,
    /// Path of the main file.
    pub main: String,
    /// Font files to fall back on, after those among the files.
    pub fonts: Vec<Bytes>,
    /// Year, month and day. Needed where there is no clock.
    pub today: Option<(i32, u8, u8)>,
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
    /// The files on disk that were read, which nobody should write to.
    pub inputs: Vec<PathBuf>,
}

/// Why an export could not start or finish.
#[derive(Debug)]
pub enum Error {
    /// The input could not be read.
    Io(PathBuf, String),
    /// Typst itself rejects the paper: the place and the message of each error,
    /// and its hints on lines of their own.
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
    let mut world = world::ExportWorld::new(input, options)?;
    let mut paper = read_world(&world, options.forgiving)?;
    paper.own = options.own.clone();
    paper.inputs = world.inputs();
    Ok(paper)
}

fn read_world(world: &world::ExportWorld, forgiving: bool) -> Result<ir::Paper, Error> {
    with_deep_stack(|| {
        let mut paper = engine::evaluate(world, forgiving)?;
        lower::headings::finish(&mut paper);
        lower::equations::finish(&mut paper);
        lower::bib::finish(&mut paper);
        net::mend(&mut paper);
        Ok(paper)
    })
}

/// Deeply nested papers recurse deeply, here and in the compiler.
#[cfg(not(target_arch = "wasm32"))]
fn with_deep_stack<T: Send>(run: impl FnOnce() -> Result<T, Error> + Send) -> Result<T, Error> {
    let internal = |why: String| Error::Typst(vec![why]);
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn_scoped(scope, run)
            .map_err(|e| internal(e.to_string()))?
            .join()
            .unwrap_or_else(|_| Err(internal("internal error while reading the paper".into())))
    })
}

/// No threads here; the stack is set when the module is linked.
#[cfg(target_arch = "wasm32")]
fn with_deep_stack<T>(run: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    run()
}

/// Exports a Typst paper as LaTeX.
pub fn export(input: &Path, options: &Options) -> Result<Export, Error> {
    let journal = journal(&options.journal)?;
    Ok(write::write(&read(input, options)?, journal))
}

/// Exports a paper that is in memory.
pub fn export_project(project: Project, journal_id: &str) -> Result<Export, Error> {
    let journal = journal(journal_id)?;
    let world = world::ExportWorld::in_memory(project)?;
    Ok(write::write(&read_world(&world, false)?, journal))
}

fn journal(id: &str) -> Result<&'static journals::Journal, Error> {
    journals::find(id).ok_or_else(|| Error::UnknownJournal(id.into()))
}
