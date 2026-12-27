//! `byetex scan`: what is in this paper, and what will need care.

use byetex_core::scan::scan;
use std::fs;

#[test]
fn a_scan_lists_the_paper_and_its_difficulties() {
    let d = tempfile::tempdir().unwrap();
    fs::write(
        d.path().join("main.tex"),
        "\\documentclass[10pt]{article}\n\\usepackage{amsmath,tikz}\n\\newcommand{\\R}{\\mathbb{R}}\n\\newcommand{\\unused}{x}\\newif\\ifshort\n\
         \\begin{document}\n\\section{Intro}\nText $x \\in \\R$. % \\section{No}\n\\input{sub}\n\\input{gone}\n\
         \\begin{tikzpicture}\\draw (0,0);\\end{tikzpicture}\n\\includegraphics{missing-fig}\n\\bibliography{refs}\\ifshort a\\else b\\fi\n\\end{document}\n",
    )
    .unwrap();
    fs::write(d.path().join("sub.tex"), "\\section{Method}\n\\subsection{Data}\n\\[a\\]\n\\begin{table}\\begin{tabular}{l}1\\end{tabular}\\end{table}\\cite{a,b}\n").unwrap();
    let s = scan(&d.path().join("main.tex")).unwrap();
    assert_eq!(s.class.as_deref(), Some("article"));
    assert_eq!(s.files, ["main.tex", "sub.tex"]);
    let o: Vec<_> = s
        .outline
        .iter()
        .map(|h| (h.level, h.title.as_str(), h.file.as_str(), h.line))
        .collect();
    assert_eq!(
        o,
        [
            (1, "Intro", "main.tex", 6),
            (1, "Method", "sub.tex", 1),
            (2, "Data", "sub.tex", 2)
        ]
    );
    assert_eq!(s.outline[2].equations, 1);
    assert_eq!((s.equations, s.tables, s.citations), (2, 1, 2));
    assert_eq!(
        s.macros
            .iter()
            .map(|m| (m.name.as_str(), m.uses))
            .collect::<Vec<_>>(),
        [("\\R", 1)]
    );
    let care: Vec<_> = s.care.iter().map(|c| (c.what.as_str(), c.line)).collect();
    assert!(care.contains(&("missing file: gone", 9)), "{care:?}");
    assert!(
        care.contains(&("\\ifshort is false: only that branch is printed", 12)),
        "{care:?}"
    );
    assert!(
        care.contains(&("picture drawn in LaTeX: tikzpicture", 10)),
        "{care:?}"
    );
    assert!(
        care.contains(&("missing graphic: missing-fig", 11)),
        "{care:?}"
    );
}
