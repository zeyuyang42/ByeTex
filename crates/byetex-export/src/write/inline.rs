//! Text-level printing.

use super::Writer;
use crate::ir::{CiteForm, Inline, Ref, RefTarget};
use crate::journals::Citations;
use crate::tex;

impl Writer<'_> {
    pub fn inlines(&mut self, body: &[Inline]) -> String {
        let mut out = String::new();
        for inline in body {
            self.inline(inline, &mut out);
        }
        out
    }

    fn wrap(&mut self, command: &str, body: &[Inline], out: &mut String) {
        let body = self.inlines(body);
        out.push_str(&format!("\\{command}{{{body}}}"));
    }

    fn inline(&mut self, inline: &Inline, out: &mut String) {
        match inline {
            Inline::Text(text) => {
                if is_long_formula(out) && text.starts_with(|c: char| c == '(' || c.is_uppercase())
                {
                    out.push_str("\\allowbreak ");
                }
                let text = self.text(text);
                out.push_str(&text);
            }
            // `\\\\` would end the row.
            Inline::Break if self.in_table => out.push_str("\\newline\n"),
            Inline::Break => out.push_str(" \\\\\n"),
            Inline::NoBreakSpace => out.push('~'),
            Inline::Strong(b) => self.wrap("textbf", b, out),
            Inline::Emph(b) => self.wrap("emph", b, out),
            Inline::SmallCaps(b) => self.wrap("textsc", b, out),
            Inline::Underline(b) => self.wrap("underline", b, out),
            Inline::Strike(b) => {
                // `ulem` is not in every TeX installation.
                self.define(
                    "\\newcommand{\\sout}[1]{\\leavevmode\\rlap{\\rule[0.5ex]{\\widthof{#1}}{0.4pt}}#1}",
                );
                self.need("calc");
                self.wrap("sout", b, out)
            }
            Inline::Sub(b) => self.wrap("textsubscript", b, out),
            Inline::Super(b) => self.wrap("textsuperscript", b, out),
            Inline::Colored(c, b) => {
                self.need("xcolor");
                let body = self.inlines(b);
                out.push_str(&format!(
                    "\\textcolor[HTML]{{{:02X}{:02X}{:02X}}}{{{body}}}",
                    c.r, c.g, c.b
                ));
            }
            Inline::Highlight(b) => {
                let body = self.inlines(b);
                out.push_str(&body);
            }
            Inline::Code(code) => {
                let code = self.breakable_code(code);
                out.push_str(&format!("\\texttt{{{code}}}"));
            }
            Inline::Quoted(b) => {
                let body = self.inlines(b);
                out.push_str(&format!("``{body}''"));
            }
            // `$$` would open a display.
            Inline::Math(tex) if tex.trim().is_empty() => {}
            Inline::Math(math) => {
                let math = self.math(math);
                out.push_str(&format!("${math}$"));
            }
            Inline::Ref(r) => self.reference(r, out),
            Inline::Cite(cite) => {
                let keys: Vec<_> = cite.items.iter().map(|i| i.key.as_str()).collect();
                let command = match (self.journal.citations, cite.form) {
                    (_, CiteForm::Hidden) => "nocite",
                    (Citations::Numeric, _) => "cite",
                    (Citations::Natbib { .. }, CiteForm::Prose) => "citet",
                    (Citations::Natbib { .. }, CiteForm::Author) => "citeauthor",
                    (Citations::Natbib { .. }, CiteForm::Year) => "citeyear",
                    (Citations::Natbib { .. }, _) => "citep",
                };
                let note = match cite.items.last().and_then(|i| i.supplement.as_ref()) {
                    Some(note) => format!("[{}]", self.inlines(note)),
                    None => String::new(),
                };
                out.push_str(&format!("\\{command}{note}{{{}}}", keys.join(",")));
            }
            Inline::Link { url, body } => {
                self.need("hyperref");
                let body = self.inlines(body);
                out.push_str(&format!("\\href{{{}}}{{{body}}}", tex::url(url)));
            }
            Inline::Jump { label, body } => {
                self.need("hyperref");
                let body = self.inlines(body);
                out.push_str(&format!("\\hyperref[{}]{{{body}}}", self.label(label)));
            }
            Inline::Anchor(label) => {
                out.push_str(&format!("\\phantomsection\\label{{{}}}", self.label(label)));
            }
            Inline::Footnote { body, label } => {
                let outer = std::mem::replace(&mut self.in_argument, true);
                let held = std::mem::take(&mut self.held_notes);
                let body = self.blocks(body);
                self.held_notes = held;
                self.in_argument = outer;
                let body = if self.notes_take_paragraphs() {
                    body.trim().to_string()
                } else {
                    // `\par` would end the command's argument.
                    body.trim()
                        .replace("\n\n", "\n\\endgraf\n")
                        .replace("\\par\n", "\\endgraf\n")
                        .replace("\\par\\", "\\endgraf\\")
                };
                if self.in_float || self.in_table {
                    // LaTeX loses the text of notes in floats and tables.
                    let label = label.as_ref().map(|l| self.label(l));
                    let label = label.map(|l| format!("\\label{{{l}}}")).unwrap_or_default();
                    self.held_notes.push(format!("{}{label}", body.trim()));
                    out.push_str("\\footnotemark{}");
                    return;
                }
                let label = match label {
                    Some(label) => format!("\\label{{{}}}", self.label(label)),
                    None => String::new(),
                };
                // REVTeX writes notes to a file, where these would fall apart.
                let written = self.journal.class == "revtex4-2";
                let body = match body.contains("\\begin{") || body.contains("\\endgraf") {
                    true if written => format!("\\unexpanded{{{body}}}"),
                    _ => body,
                };
                out.push_str(&format!("\\footnote{{{label}{}}}", body.trim()));
            }
            Inline::FootnoteRef(label) => {
                out.push_str(&format!("\\footnotemark[\\ref{{{}}}]", self.label(label)));
            }
            Inline::Held(blocks) => {
                let blocks = self.blocks(blocks);
                out.push_str(blocks.trim());
            }
            Inline::Graphic(graphic) => {
                let graphic = self.graphic(graphic);
                out.push_str(&graphic);
            }
        }
    }

    fn reference(&mut self, r: &Ref, out: &mut String) {
        let words = self.journal.words;
        let house = match (&r.target, r.custom) {
            (_, true) => None,
            (RefTarget::Figure(crate::ir::FigureKind::Image), _) => words.figure,
            (RefTarget::Figure(crate::ir::FigureKind::Table), _) => words.table,
            (RefTarget::Heading { .. }, _) => words.section,
            (RefTarget::Equation, _) => words.equation,
            _ => None,
        };
        let word = match house {
            Some(word) => word.to_string(),
            None => self.inlines(&r.supplement),
        };
        if !word.is_empty() {
            out.push_str(&word);
            out.push('~');
        }
        let label = self.label(&r.label);
        let command = match r.target {
            _ if r.page => "pageref",
            RefTarget::Equation => "eqref",
            _ => "ref",
        };
        out.push_str(&format!("\\{command}{{{label}}}"));
    }
}

/// Whether the text ends in a long word with an index at its end, like the
/// first half of a chemical formula. TeX would not break it.
fn is_long_formula(out: &str) -> bool {
    let word = out.rsplit([' ', '\n']).next().unwrap_or_default();
    word.len() > 60 && word.ends_with('}') && word.matches("\\textsubscript").count() > 1
}
