//! `byetex export`: Typst → LaTeX in a journal's class.
//!
//! A LaTeX paper goes through Typst: the converter writes a Typst project into
//! a temporary folder, and that is exported.

mod latex;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{bail, Context, Result};

const EXAMPLES: &str = "Examples:
  byetex export paper.typ --journal ieee      # writes paper-ieee/paper.tex
  byetex export paper.typ -j elsevier-5p -o submission/
  byetex export old.tex -j prb                # from one journal to another
  byetex export --list";

#[derive(clap::Args, Debug)]
#[command(after_help = EXAMPLES)]
pub struct Args {
    /// The paper: a `.typ` file, or a `.tex` file to move between journals.
    #[arg(required_unless_present = "list")]
    input: Option<PathBuf>,

    /// The journal to write for; `--list` has all names.
    #[arg(long, short, default_value = "ieee")]
    journal: String,

    /// Output folder. Defaults to `<stem>-<journal>/` beside the input.
    #[arg(long, short)]
    out: Option<PathBuf>,

    /// Folder that paths like `/figures/a.png` in the paper start from.
    /// Defaults to the folder of the paper.
    #[arg(long)]
    root: Option<PathBuf>,

    /// Extra folder with packages, as `preview/<name>/<version>/`.
    /// Packages that Typst has downloaded are found without it; byetex itself
    /// downloads nothing.
    #[arg(long, value_name = "DIR")]
    package_path: Option<PathBuf>,

    /// Write into an output folder that is not empty. What you have changed
    /// there by hand, in the `.tex` for instance, is lost.
    #[arg(long)]
    force: bool,

    /// List the journals and stop.
    #[arg(long)]
    list: bool,
}

pub fn run(args: Args) -> Result<()> {
    if args.list {
        for j in byetex_export::journals::all() {
            println!("{:<16} {} ({}, {}.cls)", j.id, j.name, j.publisher, j.class);
        }
        return Ok(());
    }
    let input = args.input.expect("clap requires it");
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .context("the input needs a file name")?
        .to_string();
    let out = args
        .out
        .unwrap_or_else(|| input.with_file_name(format!("{stem}-{}", args.journal)));
    if !args.force && out.read_dir().is_ok_and(|mut d| d.next().is_some()) {
        bail!(
            "{} is not empty; pass --force to write into it",
            out.display()
        );
    }

    let target = out.join(format!("{stem}.tex"));
    if let (Ok(a), Ok(b)) = (target.canonicalize(), input.canonicalize()) {
        if a == b {
            bail!(
                "this would overwrite {}; choose another output folder",
                input.display()
            );
        }
    }

    let mut options = byetex_export::Options {
        root: args.root,
        journal: args.journal,
        package_path: args.package_path,
        own: None,
        forgiving: false,
    };
    let is_latex = input
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("tex") || e.eq_ignore_ascii_case("ltx"));
    // LaTeX prints a paper with a reference that leads nowhere.
    options.forgiving = is_latex;
    let progress = Progress::start();
    let export = if is_latex {
        latex::export(&input, &mut options)?
    } else {
        byetex_export::export(&input, &options)?
    };

    drop(progress);

    let sources = match is_latex {
        true => originals(&input, &export.inputs),
        false => export.inputs.clone(),
    };
    let names = export.assets.iter().map(|a| out.join(&a.path));
    for path in std::iter::once(target.clone()).chain(names) {
        if is_one_of(&path, &sources) {
            bail!(
                "this would overwrite {}, which belongs to your paper; choose another output \
                 folder with -o",
                path.display()
            );
        }
    }

    write_file(&target, export.tex.as_bytes())?;
    for asset in &export.assets {
        write_file(&out.join(&asset.path), &asset.data)?;
    }
    for warning in &export.warnings {
        eprintln!("note: {warning}");
    }
    println!("{}", target.display());
    let name = match stem.contains(|c: char| !c.is_alphanumeric() && !"-_.".contains(c)) {
        true => format!("\"{stem}.tex\""),
        false => format!("{stem}.tex"),
    };
    let notes = match export.warnings.len() {
        0 => String::new(),
        1 => "read the note above, then ".into(),
        n => format!("read the {n} notes above, then "),
    };
    eprintln!(
        "next: {notes}run `latexmk -pdf {name}` in {} to build the PDF, and compare it with that of your paper",
        out.display()
    );
    Ok(())
}

/// The files of a LaTeX paper. What the exporter reads are copies of them in a
/// temporary folder, around `main.typ`.
fn originals(input: &Path, read: &[PathBuf]) -> Vec<PathBuf> {
    let beside = input.parent().unwrap_or(Path::new(""));
    let main = read.iter().find(|p| p.ends_with("main.typ"));
    let folder = main.and_then(|m| m.parent());
    let copies = read.iter().filter_map(|p| p.strip_prefix(folder?).ok());
    let mut out: Vec<PathBuf> = copies.map(|p| beside.join(p)).collect();
    out.push(input.to_path_buf());
    out
}

fn is_one_of(path: &Path, files: &[PathBuf]) -> bool {
    // What does not exist cannot be overwritten.
    let Ok(path) = path.canonicalize() else {
        return false;
    };
    files
        .iter()
        .any(|f| f.canonicalize().is_ok_and(|f| f == path))
}

/// Says that a long paper is still being read. Stops when dropped.
struct Progress(Option<(mpsc::Sender<()>, std::thread::JoinHandle<()>)>);

impl Progress {
    fn start() -> Self {
        let (stop, stopped) = mpsc::channel();
        let thread = std::thread::Builder::new().spawn(move || {
            let wait = |secs| {
                let end = stopped.recv_timeout(Duration::from_secs(secs));
                end == Err(mpsc::RecvTimeoutError::Timeout)
            };
            if !wait(3) {
                return;
            }
            eprintln!("reading the paper; a long one can take a minute or two …");
            while wait(30) {
                eprintln!("still reading …");
            }
        });
        Self(thread.ok().map(|thread| (stop, thread)))
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        if let Some((stop, thread)) = self.0.take() {
            drop(stop);
            // Nothing of it comes between what follows.
            let _ = thread.join();
        }
    }
}

fn write_file(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    std::fs::write(path, data).with_context(|| format!("writing {}", path.display()))
}
