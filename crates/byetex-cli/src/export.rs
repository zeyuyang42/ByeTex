//! `byetex export`: Typst → LaTeX in a journal's class.
//!
//! A LaTeX paper goes through Typst: the converter writes a Typst project into
//! a temporary folder, and that is exported.

mod latex;

use std::path::{Path, PathBuf};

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

    /// Overwrite files in an output folder that is not empty.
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
    };
    let is_latex = input
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("tex") || e.eq_ignore_ascii_case("ltx"));
    let export = if is_latex {
        latex::export(&input, &mut options)?
    } else {
        byetex_export::export(&input, &options).map_err(|error| with_package_help(error, &input))?
    };

    write_file(&target, export.tex.as_bytes())?;
    for asset in &export.assets {
        write_file(&out.join(&asset.path), &asset.data)?;
    }
    for warning in &export.warnings {
        eprintln!("note: {warning}");
    }
    println!("{}", target.display());
    Ok(())
}

/// Packages are never downloaded, so a missing one needs a word on how to get it.
fn with_package_help(error: byetex_export::Error, input: &Path) -> anyhow::Error {
    let text = error.to_string();
    let missing = text
        .split_once("package not found (searched for @")
        .and_then(|(_, rest)| rest.split_once(')'))
        .map(|(package, _)| package.replacen(':', "/", 1));
    match missing {
        Some(package) => anyhow::anyhow!(
            "{text}\n\nbyetex does not download packages. Typst does: run `typst compile {}` once \
             and export again. Or put the package into packages/{package}/ beside the paper.",
            input.display()
        ),
        None => error.into(),
    }
}

fn write_file(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    std::fs::write(path, data).with_context(|| format!("writing {}", path.display()))
}
