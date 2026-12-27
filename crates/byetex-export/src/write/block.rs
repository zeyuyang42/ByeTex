//! Block-level printing.

use super::Writer;
use crate::ir::{Align, Block, Equation, List, Theorem};
use crate::journals::Citations;

const SECTIONS: &[&str] = &[
    "section",
    "subsection",
    "subsubsection",
    "paragraph",
    "subparagraph",
];

impl Writer<'_> {
    pub fn blocks(&mut self, blocks: &[Block]) -> String {
        let mut out = String::new();
        for block in blocks {
            self.block(block, &mut out);
        }
        out
    }

    fn block(&mut self, block: &Block, out: &mut String) {
        match block {
            Block::Heading {
                level,
                body,
                label,
                numbered,
            } => {
                let command = SECTIONS[level.saturating_sub(1).min(SECTIONS.len() - 1)];
                let star = if *numbered { "" } else { "*" };
                let body = self.inlines(body);
                out.push_str(&format!("\\{command}{star}{{{body}}}"));
                if let Some(label) = label {
                    out.push_str(&format!("\n\\label{{{}}}", self.label(label)));
                }
                out.push_str("\n\n");
            }
            Block::AppendixStart => out.push_str("\\appendix\n\n"),
            Block::Par(body) => {
                let body = self.inlines(body);
                out.push_str(body.trim());
                out.push_str("\n\n");
            }
            Block::List(list) => self.list(list, out),
            Block::Terms(items) => {
                out.push_str("\\begin{description}\n");
                for (term, body) in items {
                    let term = self.inlines(term);
                    let body = self.blocks(body);
                    out.push_str(&format!("\\item[{{{term}}}] {}\n", body.trim()));
                }
                out.push_str("\\end{description}\n\n");
            }
            Block::Quote { body, attribution } => {
                let body = self.blocks(body);
                out.push_str(&format!("\\begin{{quote}}\n{}\n", body.trim()));
                if let Some(who) = attribution {
                    let who = self.inlines(who);
                    out.push_str(&format!("\n\\hfill--- {who}\n"));
                }
                out.push_str("\\end{quote}\n\n");
            }
            Block::Code { text, .. } => {
                out.push_str(&format!(
                    "\\begin{{verbatim}}\n{text}\n\\end{{verbatim}}\n\n"
                ));
            }
            Block::Equation(eq) => self.equation(eq, out),
            Block::Figure(figure) => self.figure(figure, out),
            Block::Algorithm(algorithm) => self.algorithm(algorithm, out),
            Block::Table(table) => {
                let table = self.table(table);
                out.push_str(&format!("\\begin{{center}}\n{table}\\end{{center}}\n\n"));
            }
            Block::Graphic(graphic) => {
                let graphic = self.graphic(graphic);
                out.push_str(&format!(
                    "\\begin{{center}}\n{graphic}\n\\end{{center}}\n\n"
                ));
            }
            Block::Theorem(theorem) => self.theorem(theorem, out),
            Block::Align(align, body) => {
                let env = match align {
                    Align::Left => "flushleft",
                    Align::Center => "center",
                    Align::Right => "flushright",
                };
                let body = self.blocks(body);
                out.push_str(&format!(
                    "\\begin{{{env}}}\n{}\n\\end{{{env}}}\n\n",
                    body.trim()
                ));
            }
            Block::Boxed(body) => {
                let body = self.blocks(body);
                out.push_str(&body);
            }
            Block::Rule => out.push_str("\\noindent\\hrulefill\n\n"),
            Block::PageBreak => {}
            Block::References(items) => {
                // Typed entries tell natbib neither author nor year.
                if let Citations::Natbib { author_year: true } = self.journal.citations {
                    self.define("\\setcitestyle{numbers,square}");
                }
                out.push_str(&format!("\\begin{{thebibliography}}{{{}}}\n", items.len()));
                for item in items {
                    let body = self.inlines(&item.body);
                    let label = match &item.label {
                        Some(label) => format!("[{{{}}}]", self.text(label)),
                        None => String::new(),
                    };
                    out.push_str(&format!(
                        "\\bibitem{label}{{{}}} {}\n",
                        item.key,
                        body.trim()
                    ));
                }
                out.push_str("\\end{thebibliography}\n\n");
            }
            Block::Bibliography { .. } => {
                let bib = self.bibliography();
                out.push_str(&bib);
            }
        }
    }

    fn list(&mut self, list: &List, out: &mut String) {
        let env = if list.ordered { "enumerate" } else { "itemize" };
        out.push_str(&format!("\\begin{{{env}}}\n"));
        for item in &list.items {
            let body = self.blocks(&item.body);
            out.push_str("\\item ");
            if let Some(label) = &item.label {
                out.push_str(&format!("\\label{{{}}}", self.label(label)));
            }
            out.push_str(body.trim());
            out.push('\n');
        }
        out.push_str(&format!("\\end{{{env}}}\n\n"));
    }

    fn equation(&mut self, eq: &Equation, out: &mut String) {
        // Text runs on around an equation, so no blank line before it.
        while out.ends_with("\n\n") {
            out.pop();
        }
        let label = match &eq.label {
            Some(label) => format!("\\label{{{}}}", self.label(label)),
            None => String::new(),
        };
        let star = if eq.numbered { "" } else { "*" };
        let rows: Vec<_> = eq.rows.iter().map(|r| r.tex.as_str()).collect();
        let body = if rows.len() > 1 || rows.iter().any(|r| r.contains('&')) {
            format!(
                "\\begin{{aligned}}\n{}\n\\end{{aligned}}",
                rows.join(" \\\\\n")
            )
        } else {
            rows.join("")
        };
        out.push_str(&format!(
            "\\begin{{equation{star}}}{label}\n{body}\n\\end{{equation{star}}}\n"
        ));
    }

    fn theorem(&mut self, theorem: &Theorem, out: &mut String) {
        let env = &theorem.kind;
        self.theorems.insert(env.clone(), theorem.word.clone());
        if env == "proof" {
            self.need("amsthm");
        }
        let name = match &theorem.name {
            Some(name) => format!("[{{{}}}]", self.inlines(name)),
            None => String::new(),
        };
        let label = match &theorem.label {
            Some(label) => format!("\\label{{{}}}", self.label(label)),
            None => String::new(),
        };
        let body = self.blocks(&theorem.body);
        out.push_str(&format!(
            "\\begin{{{env}}}{name}{label}\n{}\n\\end{{{env}}}\n\n",
            body.trim()
        ));
    }
}
