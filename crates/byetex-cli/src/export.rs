//! `byetex export`: Typst → LaTeX in a journal's class.
//!
//! A LaTeX paper goes through Typst: the converter writes a Typst project into
//! a temporary folder, and that is exported.

mod latex;

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

#[derive(clap::Args, Debug)]
pub struct Args {
    /// The paper: a `.typ` file, or a `.tex` file to move between journals.
    #[arg(required_unless_present = "list")]
    input: Option<PathBuf>,

    /// Journal to write for; see `--list`.
    #[arg(long, short, default_value = "ieee")]
    journal: String,

    /// Output folder. Defaults to `<stem>-<journal>/` beside the input.
    #[arg(long, short)]
    out: Option<PathBuf>,

    /// Project root for absolute paths in the paper. Defaults to its folder.
    #[arg(long)]
    root: Option<PathBuf>,

    /// Extra folder to look up `@preview` and `@local` packages in. The
    /// standard Typst folders are always searched; nothing is downloaded.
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
        byetex_export::export(&input, &options)?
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

fn write_file(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    std::fs::write(path, data).with_context(|| format!("writing {}", path.display()))
}
