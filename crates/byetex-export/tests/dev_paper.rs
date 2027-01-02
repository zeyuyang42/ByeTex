//! The trial paper, end to end up to the `.tex`.

use byetex_export::ir::{Block, Inline, RefTarget};
use byetex_export::{export, read, Options};

const PAPER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/dev/paper.typ");

#[test]
fn structure_survives_evaluation() {
    let paper = read(PAPER.as_ref(), &Options::default()).unwrap();
    let headings: Vec<_> = paper
        .body
        .iter()
        .filter_map(|b| match b {
            Block::Heading { level, label, .. } => {
                Some((*level, label.clone().unwrap_or_default()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(headings[0], (1, "intro".to_string()));
    assert_eq!(headings[2], (2, "iteration".to_string()));
    // The template's title block is not part of the paper's text.
    assert!(matches!(paper.body[0], Block::Heading { .. }));
    // The table filled by a loop has all its rows.
    let rows = paper.body.iter().filter_map(|b| match b {
        Block::Figure(f) if f.label.as_deref() == Some("rates") => match &f.body[0] {
            Block::Table(t) => Some(t.rows.len()),
            _ => None,
        },
        _ => None,
    });
    assert_eq!(rows.sum::<usize>(), 6);
}

#[test]
fn references_know_their_target() {
    let paper = read(PAPER.as_ref(), &Options::default()).unwrap();
    let mut targets = Vec::new();
    let inner = paper.body.iter().flat_map(|b| match b {
        Block::Theorem(t) => t.body.as_slice(),
        _ => &[],
    });
    for block in paper.body.iter().chain(inner) {
        if let Block::Par(body) = block {
            for inline in body {
                if let Inline::Ref(r) = inline {
                    targets.push((r.label.clone(), r.target.clone()));
                }
            }
        }
    }
    assert!(targets.contains(&("setup".into(), RefTarget::Heading { level: 1 })));
    assert!(targets.contains(&("step".into(), RefTarget::Equation)));
    assert!(targets.contains(&("main".into(), RefTarget::Theorem("theorem".into()))));
}

#[test]
fn writes_live_latex() {
    let out = export(PAPER.as_ref(), &Options::default()).unwrap();
    for needle in [
        "\\documentclass[journal]{IEEEtran}",
        "\\section{Problem setup}\n\\label{setup}",
        "\\eqref{step}",
        "\\begin{theorem}[Convergence]\\label{main}",
        "\\cite{robbins}",
        "\\bibliography{refs}",
    ] {
        assert!(out.tex.contains(needle), "missing {needle}\n{}", out.tex);
    }
    assert!(out.assets.iter().any(|a| a.path == "refs.bib"));
    assert!(out.assets.iter().any(|a| a.path == "figures/curve.pdf"));
}
