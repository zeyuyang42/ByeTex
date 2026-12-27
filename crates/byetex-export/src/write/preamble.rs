//! Class line, packages, definitions.

use super::Writer;

impl Writer<'_> {
    pub(super) fn finish_preamble(&mut self) -> String {
        self.need("amsmath");
        self.need("amssymb");
        self.need("graphicx");
        self.need_with("fontenc", "T1");
        let journal = self.journal;
        let options = if journal.options.is_empty() {
            String::new()
        } else {
            format!("[{}]", journal.options)
        };
        let mut out = format!("\\documentclass{options}{{{}}}\n", journal.class);
        // hyperref wants to come last, cleveref after it; amsmath first.
        let rank = |name: &str| match name {
            "fontenc" => 0,
            "amsmath" => 1,
            "amssymb" => 2,
            "amsthm" => 3,
            "hyperref" => 98,
            _ => 50,
        };
        let mut packages: Vec<_> = self.packages.iter().collect();
        packages.sort_by_key(|(name, _)| (rank(name), name.to_string()));
        for (name, options) in packages {
            if options.is_empty() {
                out.push_str(&format!("\\usepackage{{{name}}}\n"));
            } else {
                out.push_str(&format!("\\usepackage[{options}]{{{name}}}\n"));
            }
        }
        for (env, word) in &self.theorems {
            if !journal.theorems.contains(&env.as_str()) && env != "proof" {
                out.push_str(&format!("\\newtheorem{{{env}}}{{{word}}}\n"));
            }
        }
        for line in &self.preamble {
            out.push_str(line);
            out.push('\n');
        }
        out
    }
}
