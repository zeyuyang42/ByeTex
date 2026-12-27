//! Code listings: every character as it is, whatever the line length.

use super::Writer;
use crate::tex;

impl Writer<'_> {
    /// Code within a line. Long names and paths may break after a sign.
    pub(super) fn breakable_code(&mut self, code: &str) -> String {
        let signs = ['_', '/', '.', ':', ',', '(', '=', '-', '\\'];
        if self.in_table || code.split(' ').all(|word| word.chars().count() < 22) {
            return tex::code(code);
        }
        let mut out = String::new();
        for part in code.split_inclusive(signs) {
            let text = tex::code(part);
            // Not within `::`, nor before the end.
            if !out.is_empty() && !part.starts_with(signs) {
                out.push_str("\\allowbreak ");
            }
            out.push_str(&text);
        }
        out
    }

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
        for c in text.chars().filter(|c| !c.is_ascii()) {
            self.printable(c);
        }

        let longest = text
            .lines()
            .map(|l| {
                l.chars()
                    .map(|c| match c {
                        '\t' => 4.0,
                        c if c.is_ascii() => 1.0,
                        c => super::measure::em(c).max(0.5) / 0.5,
                    })
                    .sum::<f64>()
            })
            .fold(0.0, f64::max);
        let page = self.page();
        let margin = if numbered { 18.0 } else { 0.0 };
        let room = |size: f64| (page.line - margin) / (page.typewriter * size);
        let mut options = Vec::new();
        let size = [
            (page.sizes[1], "small"),
            (page.sizes[2], "footnotesize"),
            (page.sizes[3], "scriptsize"),
        ]
        .into_iter()
        .find(|(size, _)| longest <= room(*size));
        match size {
            Some((_, name)) => options.push(format!("fontsize=\\{name}")),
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

    /// Code where a verbatim environment cannot go: footnotes, cells,
    /// captions.
    fn code_lines(&mut self, text: &str) -> String {
        let lines: Vec<String> = text
            .lines()
            .map(|line| {
                let line = line.replace('\t', "    ");
                let code = line.trim_start();
                let indent = "~".repeat(line.len() - code.len());
                let code = self.text(code).replace("  ", " ~");
                format!("\\texttt{{{indent}{code}}}")
            })
            .collect();
        if self.in_table && lines.len() > 1 {
            self.need("makecell");
            return format!("\\makecell[l]{{{}}}", lines.join(" \\\\ "));
        }
        format!("\\par\\noindent {}\\par", lines.join("\\\\\n"))
    }

    /// Makes sure pdfLaTeX can print `c` when it stands in code.
    fn printable(&mut self, c: char) {
        let command = self.text(&c.to_string());
        if command.contains(c) || command.is_empty() {
            return;
        }
        let command = if command.starts_with('$') {
            format!("\\ensuremath{{{}}}", command.trim_matches('$'))
        } else {
            command
        };
        self.define(&format!(
            "\\DeclareUnicodeCharacter{{{:04X}}}{{{command}}}",
            c as u32
        ));
    }
}
