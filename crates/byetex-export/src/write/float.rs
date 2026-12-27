//! Figures, pictures and algorithms.

use super::Writer;
use crate::ir::{Algorithm, Figure, FigureKind, Graphic, Size};

impl Writer<'_> {
    pub(super) fn figure(&mut self, figure: &Figure, out: &mut String) {
        let env = match figure.kind {
            FigureKind::Table => "table",
            _ => "figure",
        };
        let star = if figure.wide && self.journal.columns > 1 {
            "*"
        } else {
            ""
        };
        self.in_float = true;
        let mut caption = match &figure.caption {
            Some(caption) => format!("\\caption{{{}}}\n", self.inlines(caption)),
            None => String::new(),
        };
        if let Some(label) = &figure.label {
            caption.push_str(&format!("\\label{{{}}}\n", self.label(label)));
        }
        let mut body = String::new();
        for block in &figure.body {
            match block {
                crate::ir::Block::Graphic(g) => {
                    let g = self.graphic(g);
                    body.push_str(&g);
                    body.push('\n');
                }
                crate::ir::Block::Table(t) => {
                    let t = self.table(t);
                    body.push_str(&t);
                }
                other => {
                    let other = self.blocks(std::slice::from_ref(other));
                    body.push_str(&other);
                }
            }
        }
        self.in_float = false;
        let above = env == "table" && self.journal.caption_above_table;
        let (first, second) = if above {
            (caption, body)
        } else {
            (body, caption)
        };
        out.push_str(&format!(
            "\\begin{{{env}{star}}}[tbp]\n\\centering\n{first}{second}\\end{{{env}{star}}}\n\n"
        ));
    }

    pub(super) fn graphic(&mut self, graphic: &Graphic) -> String {
        self.used_assets.insert(graphic.asset);
        let width = match graphic.width {
            Some(Size::Relative(f)) => format!("width={:.3}\\linewidth", f.min(1.0)),
            Some(Size::Points(pt)) => {
                self.need("adjustbox");
                format!("width={pt:.1}bp,max width=\\linewidth")
            }
            None => "width=\\linewidth".to_string(),
        };
        let command = if matches!(graphic.width, Some(Size::Points(_))) {
            "adjustimage"
        } else {
            ""
        };
        let path = &self.paper.assets[graphic.asset].path;
        if command.is_empty() {
            format!("\\includegraphics[{width}]{{{path}}}")
        } else {
            format!("\\{command}{{{width}}}{{{path}}}")
        }
    }

    pub(super) fn algorithm(&mut self, algorithm: &Algorithm, out: &mut String) {
        self.need("algorithm");
        self.need("algpseudocode");
        out.push_str("\\begin{algorithm}\n");
        if let Some(caption) = &algorithm.caption {
            let caption = self.inlines(caption);
            out.push_str(&format!("\\caption{{{caption}}}\n"));
        }
        if let Some(label) = &algorithm.label {
            out.push_str(&format!("\\label{{{}}}\n", self.label(label)));
        }
        out.push_str(&format!(
            "\\begin{{algorithmic}}{}\n",
            if algorithm.line_numbers { "[1]" } else { "" }
        ));
        for (depth, line) in &algorithm.lines {
            let line = self.inlines(line);
            out.push_str(&format!(
                "\\State \\hspace{{{:.1}em}}{line}\n",
                *depth as f64 * 1.5
            ));
        }
        out.push_str("\\end{algorithmic}\n\\end{algorithm}\n\n");
    }
}
