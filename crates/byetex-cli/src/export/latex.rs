//! A LaTeX paper as input: converted as `byetex convert --project` does it,
//! then exported.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use byetex_core::project::{
    materialize_project, plan_for_export, ExportPlan, ProjectError, ProjectPlan,
};
use byetex_core::read::read_source;
use byetex_core::{Category, Severity, Warning};
use byetex_export::{Error, Export, Options, Own};

pub fn export(input: &Path, options: &mut Options) -> Result<Export> {
    if byetex_export::journals::find(&options.journal).is_none() {
        return Err(Error::UnknownJournal(options.journal.clone()).into());
    }
    let source = match read_source(input) {
        Ok(source) => source,
        // It names the file itself.
        Err(e) if e.kind() == ErrorKind::InvalidData => bail!("{e}"),
        Err(e) => return Err(e).with_context(|| format!("reading {}", input.display())),
    };
    let name = input.file_name().unwrap_or_default().to_string_lossy();
    if !source.contains("\\documentclass") && !source.contains("\\documentstyle") {
        bail!("{name} has no \\documentclass; pass the main file of the paper");
    }
    let ExportPlan {
        plan,
        notes,
        source,
        origin,
    } = match plan_for_export(input, false) {
        Err(ProjectError::Broken(what)) => bail!("{what}"),
        plan => plan.with_context(|| format!("converting {}", input.display()))?,
    };
    let project = tempfile::tempdir().context("making a temporary folder")?;
    let base = match options.root.take() {
        Some(root) => root,
        None => common_folder(input, &plan),
    };
    materialize_project(&plan, project.path(), &base, true)
        .with_context(|| format!("converting {}", input.display()))?;

    let mut notes: Vec<String> = notes
        .into_iter()
        .map(|n| match n.starts_with("line ") {
            true => format!("{name}, {n}"),
            false => format!("{name}: {n}"),
        })
        .collect();
    notes.extend(told(&plan.warnings, &source, &name));
    options.own = Some(Own {
        class: origin.class,
        options: origin.options,
        lines: origin.lines,
    });
    match byetex_export::export(&project.path().join("main.typ"), options) {
        Ok(mut export) => {
            export.warnings.splice(0..0, notes);
            Ok(export)
        }
        Err(Error::Typst(errors)) => {
            // What was dropped before is often why.
            for note in notes {
                eprintln!("note: {note}");
            }
            let error = errors.first().map(String::as_str).unwrap_or_default();
            Err(rejected(input, &source, &name, error, &plan.main_typst))
        }
        Err(e) => Err(e.into()),
    }
}

/// The smallest folder that holds the paper and its pictures: LaTeX reads
/// `../figs/a.png` without being asked twice.
fn common_folder(input: &Path, plan: &ProjectPlan) -> PathBuf {
    let parent = match input.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let Ok(mut base) = parent.canonicalize() else {
        return parent.into();
    };
    for asset in &plan.assets {
        while asset.source.is_absolute() && !asset.source.starts_with(&base) && base.pop() {}
    }
    base
}

/// One sentence with the place in the LaTeX file, if we can find it.
fn rejected(input: &Path, source: &str, name: &str, error: &str, typst: &str) -> anyhow::Error {
    let mut what = error;
    let mut place = String::new();
    if let Some((line, message)) = error
        .strip_prefix("main.typ:")
        .and_then(|rest| rest.split_once(": "))
    {
        what = message;
        let text = line
            .parse::<usize>()
            .ok()
            .and_then(|n| typst.lines().nth(n.saturating_sub(1)));
        // Only now is it worth converting again with the source map.
        let span = text.and_then(|text| {
            let plan = plan_for_export(input, true).ok()?.plan;
            byetex_core::resolve_error_line(&plan.source_map, text)
        });
        if let Some(at) = span.and_then(|(start, _)| line_of(source, start)) {
            place = format!(" at line {at} of {name}");
        }
    }
    let what = what.lines().next().unwrap_or_default().trim();
    let what = what.trim_end_matches('.');
    anyhow!("the paper could not be converted: Typst stops{place} with \"{what}\"")
}

fn line_of(source: &str, byte: usize) -> Option<usize> {
    let before = source.get(..byte)?;
    Some(before.matches('\n').count() + 1)
}

/// The converter's warnings, equal ones once with all their lines.
fn told(warnings: &[Warning], source: &str, name: &str) -> Vec<String> {
    let mut found: Vec<(String, Vec<usize>)> = Vec::new();
    for warning in warnings {
        if warning.severity == Severity::Info {
            continue;
        }
        // The journal's class and what the paper uses decide about packages.
        if matches!(&warning.category, Category::UnsupportedCommand { name } if name.starts_with("usepackage:"))
        {
            continue;
        }
        let what = describe(warning);
        // A warning from an included file or a macro counts its lines there.
        let start = warning.range.byte_start as usize;
        let here = !warning.snippet.is_empty()
            && source
                .get(start..)
                .is_some_and(|rest| rest.starts_with(&warning.snippet));
        let line = here.then(|| line_of(source, start)).flatten();
        let at = match found.iter().position(|(w, _)| *w == what) {
            Some(at) => at,
            None => {
                found.push((what, Vec::new()));
                found.len() - 1
            }
        };
        let lines = &mut found[at].1;
        lines.extend(line.filter(|l| !lines.contains(l)));
    }
    found
        .into_iter()
        .map(|(what, lines)| match lines.as_slice() {
            [] => format!("{name}: {what}"),
            [one] => format!("{name}, line {one}: {what}"),
            [first @ .., last] => {
                let mut list: Vec<String> = first.iter().take(5).map(usize::to_string).collect();
                if first.len() > 5 {
                    list.push("…".into());
                }
                format!("{name}, lines {} and {last}: {what}", list.join(", "))
            }
        })
        .collect()
}

fn describe(warning: &Warning) -> String {
    let left_out = |what: &str, name: &str| format!("{what} {name} is not known and left out");
    match &warning.category {
        Category::UnsupportedCommand { name } => left_out("the command", name),
        Category::UnsupportedEnvironment { name } => left_out("the environment", name),
        Category::CustomMacro { name }
        | Category::UnknownPackage { name }
        | Category::DropOnly { name } => format!("{name}: {}", warning.message),
        Category::NeedsManualReview { reason } if warning.message.is_empty() => reason.clone(),
        _ => warning.message.clone(),
    }
}
