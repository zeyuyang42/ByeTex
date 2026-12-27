//! `byetex scan` and `byetex check`: printed for an agent, so short and with locations.

use std::path::{Path, PathBuf};

use anyhow::Result;
use byetex_core::{check, project, scan};

#[derive(clap::Args, Debug)]
pub struct ScanArgs {
    /// The paper's main .tex file, or its folder.
    tex: PathBuf,
    /// Print everything as JSON.
    #[arg(long)]
    json: bool,
}

#[derive(clap::Args, Debug)]
pub struct CheckArgs {
    /// The paper's main .tex file, or its folder.
    tex: PathBuf,
    /// The Typst file to verify.
    typ: PathBuf,
    /// Print the full report as JSON.
    #[arg(long)]
    json: bool,
    /// Problems to print; the counts always cover all of them. 0 prints all.
    #[arg(long, default_value_t = 40)]
    max: usize,
}

fn entry(tex: &Path) -> Result<PathBuf> {
    Ok(if tex.is_dir() {
        project::detect_entry_file(tex)?
    } else {
        tex.to_path_buf()
    })
}

pub fn scan(a: ScanArgs) -> Result<()> {
    let s = scan::scan(&entry(&a.tex)?)?;
    if a.json {
        println!("{}", serde_json::to_string_pretty(&s)?);
        return Ok(());
    }
    println!(
        "class {}; files: {}",
        s.class.as_deref().unwrap_or("?"),
        s.files.join(", ")
    );
    println!(
        "{} equations, {} tables, {} figures, {} algorithms, {} cited works; bibliography: {}",
        s.equations,
        s.tables,
        s.figures,
        s.algorithms,
        s.citations,
        if s.bibliography.is_empty() {
            "none".into()
        } else {
            s.bibliography.join(", ")
        }
    );
    println!("\nOUTLINE");
    let several = s.files.len() > 1;
    for h in &s.outline {
        let mut has = vec![];
        for (n, what) in [(h.equations, "eq"), (h.tables, "tab"), (h.figures, "fig")] {
            if n > 0 {
                has.push(format!("{n} {what}"));
            }
        }
        let at = if several {
            format!("{}:{}", h.file, h.line)
        } else {
            h.line.to_string()
        };
        println!(
            "{at:>5} {}{}  {}",
            "  ".repeat(h.level.saturating_sub(1)),
            h.title,
            has.join(", ")
        );
    }
    if !s.macros.is_empty() {
        println!("\nMACROS USED");
        for m in &s.macros {
            println!("{:>5}x {} = {}", m.uses, m.name, m.definition);
        }
    }
    println!(
        "\nNEEDS CARE{}",
        if s.care.is_empty() {
            ": nothing found"
        } else {
            ""
        }
    );
    for c in &s.care {
        println!("  {}:{} {}", c.file, c.line, c.what);
    }
    Ok(())
}

pub fn check(a: CheckArgs) -> Result<()> {
    let r = check::check(&entry(&a.tex)?, &a.typ)?;
    let wrong = !r.problems.is_empty();
    if a.json {
        println!("{}", serde_json::to_string_pretty(&r)?);
    } else {
        let e = &r.equations;
        let t = |t: check::Tally| format!("{}/{}", t.found, t.total);
        if r.compiles {
            println!(
                "equations {}/{} same{}; headings {}",
                e.same,
                e.total,
                if e.unread > 0 {
                    format!(", {} not readable", e.unread)
                } else {
                    String::new()
                },
                t(r.headings)
            );
        } else {
            println!("DOES NOT COMPILE: equations and headings not checked");
        }
        println!(
            "paragraphs {}; citations {}; figures {}; table numbers {}",
            t(r.text),
            t(r.citations),
            t(r.figures),
            t(r.table_numbers)
        );
        if !r.unreadable.is_empty() {
            println!("not readable, compare by eye: {}", r.unreadable.join(" "));
        }
        let max = if a.max == 0 { usize::MAX } else { a.max };
        for p in r.problems.iter().take(max) {
            let times = if p.times > 1 {
                format!(" (×{})", p.times)
            } else {
                String::new()
            };
            println!(
                "{}:{} [{}]{times} {}\n    {}",
                p.file, p.line, p.kind, p.latex, p.note
            );
        }
        if r.problems.len() > max {
            println!("… {} more; --max 0 prints all", r.problems.len() - max);
        }
        println!(
            "{}",
            if wrong {
                "PROBLEMS FOUND"
            } else {
                "OK: nothing wrong found"
            }
        );
    }
    if wrong {
        std::process::exit(1);
    }
    Ok(())
}
