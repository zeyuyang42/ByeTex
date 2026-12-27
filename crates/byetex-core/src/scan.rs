//! `byetex scan`: what is in this paper, and what will need care. Read-only.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::Result;
use serde::Serialize;

use crate::check::heading_text;
use crate::maths;
use crate::tex::{find_graphic, to_tex, Paper, PICTURES};

#[derive(Serialize, Debug)]
pub struct Section {
    pub level: usize,
    pub title: String,
    pub file: String,
    pub line: u32,
    /// From this heading to the next.
    pub equations: usize,
    pub tables: usize,
    pub figures: usize,
}

#[derive(Serialize, Debug)]
pub struct MacroUse {
    pub name: String,
    pub uses: usize,
    pub definition: String,
}

#[derive(Serialize, Debug)]
pub struct Care {
    pub what: String,
    pub file: String,
    pub line: u32,
}

#[derive(Serialize, Debug)]
pub struct Scan {
    pub class: Option<String>,
    pub files: Vec<String>,
    pub packages: Vec<String>,
    pub outline: Vec<Section>,
    pub equations: usize,
    pub tables: usize,
    pub figures: usize,
    pub algorithms: usize,
    pub citations: usize,
    pub bibliography: Vec<String>,
    /// The paper's own macros that its text uses, most used first.
    pub macros: Vec<MacroUse>,
    pub care: Vec<Care>,
}

pub fn scan(tex: &Path) -> Result<Scan> {
    let p = Paper::read(tex)?;
    let is_table = |e: &str| e.starts_with("tabular") || e == "longtable" || e == "tblr";
    let tables: Vec<u32> = p
        .envs
        .iter()
        .filter(|e| is_table(&e.0))
        .map(|e| e.1)
        .collect();
    let equations: Vec<u32> = p.equations.iter().map(|e| e.pos).collect();
    let figures: Vec<u32> = p.graphics.iter().map(|g| g.1).collect();

    let mut outline = vec![];
    for (i, h) in p.headings.iter().enumerate() {
        let end = p.headings.get(i + 1).map_or(u32::MAX, |n| n.pos);
        let within = |v: &[u32]| v.iter().filter(|x| (h.pos..end).contains(x)).count();
        let (file, line) = p.src.locate(h.pos);
        outline.push(Section {
            level: h.level,
            title: heading_text(&h.title),
            file,
            line,
            equations: within(&equations),
            tables: within(&tables),
            figures: within(&figures),
        });
    }

    let mut care: Vec<(u32, String)> = vec![];
    care.extend(
        p.src
            .missing
            .iter()
            .map(|(f, pos)| (*pos, format!("missing file: {f}"))),
    );
    care.extend(
        p.envs
            .iter()
            .filter(|e| PICTURES.contains(&e.0.as_str()))
            .map(|(e, pos)| (*pos, format!("picture drawn in LaTeX: {e}"))),
    );
    for (g, pos) in &p.graphics {
        match find_graphic(&p, g) {
            None => care.push((*pos, format!("missing graphic: {g}"))),
            Some(f) => {
                let ext = f
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_ascii_lowercase();
                if !["pdf", "png", "jpg", "jpeg", "svg", "gif", "webp"].contains(&ext.as_str()) {
                    care.push((*pos, format!("Typst cannot show .{ext}: {g}")));
                }
            }
        }
    }
    care.extend(
        p.flags
            .iter()
            .map(|(f, v, pos)| (*pos, format!("\\{f} is {v}: only that branch is printed"))),
    );
    let mut unread = BTreeSet::new();
    for e in &p.equations {
        for u in maths::from_latex(&e.toks).unknown {
            if unread.insert(u.clone()) {
                care.push((e.pos, format!("equation command `check` cannot read: {u}")));
            }
        }
    }
    let mut bibliography = vec![];
    for (b, pos) in &p.bib {
        let name = if b.ends_with(".bib") {
            b.clone()
        } else {
            format!("{b}.bib")
        };
        if !p.src.dir.join(&name).is_file() {
            care.push((*pos, format!("missing bibliography: {name}")));
        }
        bibliography.push(name);
    }
    care.sort_by_key(|c| c.0);

    let mut macros: Vec<MacroUse> = p
        .macros
        .iter()
        .filter(|(_, m)| m.own && m.uses > 0)
        .map(|(n, m)| MacroUse {
            name: format!("\\{n}"),
            uses: m.uses,
            definition: to_tex(&m.body),
        })
        .collect();
    macros.sort_by(|a, b| b.uses.cmp(&a.uses).then_with(|| a.name.cmp(&b.name)));

    let cites: BTreeSet<&String> = p.cites.iter().map(|c| &c.0).collect();
    Ok(Scan {
        class: p.class.clone(),
        files: p.src.files.clone(),
        packages: p.packages.clone(),
        outline,
        equations: equations.len(),
        tables: tables.len(),
        figures: figures.len(),
        algorithms: p
            .envs
            .iter()
            .filter(|e| e.0 == "algorithm" || e.0 == "algorithm2e")
            .count(),
        citations: cites.len(),
        bibliography,
        macros,
        care: care
            .into_iter()
            .map(|(pos, what)| {
                let (file, line) = p.src.locate(pos);
                Care { what, file, line }
            })
            .collect(),
    })
}
