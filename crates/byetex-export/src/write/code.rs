//! Code listings: every character as it is, whatever the line length.

use super::Writer;

impl Writer<'_> {
    pub(super) fn code(&mut self, text: &str, numbered: bool, out: &mut String) {
        let text = text.trim_end_matches('\n');
        if self.in_argument || self.in_table {
            let code = self.code_lines(text);
            out.push_str(&code);
            out.push_str("\n\n");
            return;
        }
        self.need("fancyvrb");
        if text.contains(['\'', '`']) {
            self.need("upquote");
        }
        let longest = longest(text);
        let page = self.page();
        let line = if self.wide { page.text } else { page.line };
        let margin = if numbered { 18.0 } else { 0.0 };
        let room = |size: f64| (line - margin) / (page.typewriter * size);
        let mut options = Vec::new();
        let size = [
            (page.sizes[1], "small"),
            (page.sizes[2], "footnotesize"),
            (page.sizes[3], "scriptsize"),
        ]
        .into_iter()
        .find(|(size, _)| longest <= room(*size));
        // Broken lines would mix up what stands in columns.
        let small = [7.0, 6.0, 5.0].into_iter().find(|s| longest <= room(*s));
        let small = small.filter(|_| size.is_none() && in_columns(text));
        let broken = size.is_none() && small.is_none();
        match size {
            Some((_, name)) => options.push(format!("fontsize=\\{name}")),
            None if small.is_some() => {
                let size = small.unwrap_or_default();
                let skip = size + 1.0;
                options.push(format!(
                    "fontsize=\\fontsize{{{size}}}{{{skip}}}\\selectfont"
                ));
            }
            None => {
                self.need("fvextra");
                options.push("fontsize=\\footnotesize".into());
                options.push("breaklines".into());
                // Without the marks at the line ends, the code stays copyable.
                self.define("\\fvset{breakanywheresymbolpre={},breakaftersymbolpre={}}");
                // "Anywhere" could cut a character of several bytes in two.
                options.push(if text.is_ascii() {
                    "breakanywhere".into()
                } else {
                    "breakafter={/_.,;:=(}".into()
                });
            }
        }
        // Broken lines are set in boxes, whose text this class centres in floats.
        if broken && self.in_float && self.journal.class.starts_with("revtex") {
            self.define(
                "\\makeatletter\n\\newcommand{\\leftlines}{\\appdef\\@parboxrestore{\\raggedright}}\n\\makeatother",
            );
            options.push("formatcom=\\leftlines".into());
        }
        if text.contains('\t') {
            options.push("tabsize=4".into());
        }
        if numbered {
            options.push("numbers=left,numbersep=6pt,xleftmargin=18pt".into());
        }
        // Code about LaTeX can hold the end of its own environment.
        let mut name = "Verbatim".to_string();
        while text.contains(&format!("\\end{{{name}}}")) {
            name.push('X');
        }
        if name != "Verbatim" {
            self.define(&format!(
                "\\DefineVerbatimEnvironment{{{name}}}{{Verbatim}}{{}}"
            ));
        }
        out.push_str(&format!(
            "\\begin{{{name}}}[{}]\n{text}\n\\end{{{name}}}\n\n",
            options.join(",")
        ));
    }

    /// Whether a listing in columns fits across the page only.
    pub(super) fn has_wide_code(&self, figure: &crate::ir::Figure) -> bool {
        let page = self.page();
        figure.body.iter().any(|b| match b {
            crate::ir::Block::Code { text, .. } => {
                let width = longest(text) * page.typewriter;
                width * 6.0 > page.line && width * 7.0 <= page.text && in_columns(text)
            }
            _ => false,
        })
    }

    /// Code where a verbatim environment cannot go: footnotes, cells,
    /// captions.
    fn code_lines(&mut self, text: &str) -> String {
        let lines: Vec<String> = text
            .lines()
            .map(|line| {
                let line = line.replace('\t', "    ");
                let code = line.trim_start();
                let indent = "~".repeat(line.len() - code.len());
                let code = crate::tex::code(code);
                format!("\\texttt{{{indent}{code}}}")
            })
            .collect();
        if self.in_table && lines.len() > 1 {
            self.need("makecell");
            return format!("\\makecell[l]{{{}}}", lines.join(" \\\\ "));
        }
        format!("\\par\\noindent {}\\par", lines.join("\\\\\n"))
    }
}

/// Letters of a typewriter in the longest line.
fn longest(text: &str) -> f64 {
    let width = |c: char| match c {
        '\t' => 4.0,
        c if c.is_ascii() => 1.0,
        c => super::measure::em(c).max(0.5) / 0.5,
    };
    let lines = text.lines().map(|l| l.chars().map(width).sum::<f64>());
    lines.fold(0.0, f64::max)
}

/// Whether spaces set most lines in columns, as in two records side by side.
fn in_columns(text: &str) -> bool {
    let mut starts = std::collections::BTreeMap::new();
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    for line in &lines {
        let (mut spaces, mut begun) = (0, false);
        for (x, c) in line.chars().enumerate() {
            if c == ' ' {
                spaces += 1;
                continue;
            }
            if begun && spaces > 1 {
                *starts.entry(x).or_insert(0) += 1;
            }
            (spaces, begun) = (0, true);
        }
    }
    let most = starts.into_values().max().unwrap_or(0);
    most > 2 && most * 2 >= lines.len()
}
