//! A last look at the finished file: an environment that nothing defines would
//! stop LaTeX.

/// What LaTeX, the classes and the packages that we load bring.
const KNOWN: &[&str] = &[
    "CCSXML",
    "CJK",
    "IEEEkeywords",
    "LaTeXdescription",
    "Verbatim",
    "abstract",
    "acknowledgement",
    "acknowledgments",
    "acks",
    "adjustbox",
    "affiliations",
    "algorithm",
    "algorithmic",
    "align",
    "alignat",
    "aligned",
    "alignedat",
    "array",
    "bmatrix",
    "Bmatrix",
    "Vmatrix",
    "cases",
    "center",
    "description",
    "document",
    "enumerate",
    "equation",
    "figure",
    "flushleft",
    "flushright",
    "framed",
    "frontmatter",
    "gather",
    "gathered",
    "highlights",
    "itemize",
    "keyword",
    "keywords",
    "longtable",
    "matrix",
    "minipage",
    "multline",
    "name",
    "pmatrix",
    "proof",
    "quotation",
    "quote",
    "sloppypar",
    "smallmatrix",
    "split",
    "subequations",
    "subfigure",
    "table",
    "tabular",
    "tabularx",
    "teaserfigure",
    "thebibliography",
    "titlepage",
    "tocentry",
    "verbatim",
    "vmatrix",
    "wrapfigure",
    "threeparttable",
    "landscape",
    "multicols",
    "significance",
    "sidewaystable",
];

/// Definitions for the environments in `text` that `preamble` lacks. LaTeX uses
/// them only if nothing else brought the name.
pub(super) fn missing(preamble: &str, text: &str, theirs: &[&str]) -> String {
    let mut names: Vec<&str> = Vec::new();
    let mut code: Option<&str> = None;
    for line in text.lines() {
        let begun = line.split("\\begin{").skip(1);
        let mut begun = begun.filter_map(|part| part.split('}').next());
        code = code.or_else(|| begun.find(|env| env.starts_with("Verbatim")));
        if let Some(env) = code {
            code = code.filter(|_| !line.contains(&format!("\\end{{{env}}}")));
            continue;
        }
        for part in line.split("\\begin{").skip(1) {
            let name = part.split('}').next().unwrap_or_default();
            let plain = name.trim_end_matches('*');
            // `newfloat` brings the starred form too, but only later.
            let float = preamble
                .lines()
                .any(|l| l.contains("FloatingEnvironment[") && l.contains(&format!("{{{plain}}}")));
            let known = KNOWN.contains(&plain) || theirs.contains(&name) || float;
            if !known && !names.contains(&name) && !preamble.contains(&format!("{{{name}}}")) {
                names.push(name);
            }
        }
    }
    let mut out = String::new();
    for name in names {
        let mut word = name.trim_end_matches('*').to_string();
        if let Some(first) = word.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        out.push_str(&format!(
            "\\ifcsname {name}\\endcsname\\else\\newenvironment{{{name}}}[1][]%\n  \
             {{\\par\\medskip\\noindent\\textbf{{{word}}}\\if\\relax#1\\relax\\else\\ (#1)\\fi\\textbf{{.}} }}{{\\par\\medskip}}\\fi\n"
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::missing;

    #[test]
    fn only_what_nobody_defines() {
        let text = "\\begin{proof}\\end{proof}\n\\begin{Note*}[A]\nB.\n\\end{Note*}\n\\begin{claim}\\end{claim}\n\
                    \\begin{Verbatim}\n\\begin{odd}\n\\end{Verbatim}\n\\begin{lemma}\\end{lemma}";
        let out = missing("\\newtheorem{claim}{Claim}", text, &["lemma"]);
        assert_eq!(out.matches("\\ifcsname").count(), 1, "{out}");
        assert!(out.starts_with("\\ifcsname Note*\\endcsname\\else\\newenvironment{Note*}"));
        assert!(out.contains("\\textbf{Note}"), "{out}");
        assert_eq!(missing("", "\\begin{table*}", &[]), "");
        let float = "\\DeclareFloatingEnvironment[name=Esempio]{esempio}";
        assert_eq!(missing(float, "\\begin{esempio*}[tp]", &[]), "");
    }
}
