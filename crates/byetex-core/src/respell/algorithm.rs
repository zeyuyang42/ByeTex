//! algorithm2e, whose blocks are arguments, as the lines of algpseudocode.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::front::{command, group, optional, skip_space};

/// The body of a float in algorithm2e, or nothing if it is another package's.
pub(super) fn body(text: &str) -> Option<String> {
    let known = ["\\;", "\\KwIn", "\\KwData", "\\KwResult", "\\SetAlgoLined", "\\SetKw"];
    if text.contains("\\begin{algorithmic}") || !known.iter().any(|c| text.contains(c)) {
        return None;
    }
    let mut lines = Lines::default();
    lines.block(text);
    Some(format!(
        "{}\\begin{{algorithmic}}{} \\end{{algorithmic}}",
        lines.head, lines.out
    ))
}

#[derive(Default)]
struct Lines {
    /// Caption and label.
    head: String,
    out: String,
    /// The statement so far.
    line: String,
    /// `\SetKwInOut{Input}{input}`.
    fields: BTreeMap<String, String>,
    /// `\SetKwFunction{Find}{find}`.
    functions: BTreeMap<String, String>,
}

impl Lines {
    fn flush(&mut self) {
        let line = std::mem::take(&mut self.line);
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !line.is_empty() {
            let _ = write!(self.out, " \\State {line}");
        }
    }

    fn block(&mut self, text: &str) {
        let mut at = 0;
        while let Some(c) = text[at..].chars().next() {
            if c != '\\' {
                self.line.push(c);
                at += c.len_utf8();
                continue;
            }
            let name = command(text, at);
            if name.is_empty() {
                let next = text[at + 1..].chars().next();
                at += 1 + next.map_or(0, char::len_utf8);
                match next {
                    Some(';') => self.flush(),
                    Some(next) => {
                        self.line.push('\\');
                        self.line.push(next);
                    }
                    None => {}
                }
                continue;
            }
            let start = at;
            at += 1 + name.len();
            self.command(text, name, start, &mut at);
        }
        self.flush();
    }

    fn command(&mut self, text: &str, name: &str, start: usize, at: &mut usize) {
        let arg = |at: &mut usize| {
            let inside = group(text, at).map(|r| text[r].trim().to_string());
            inside.unwrap_or_default()
        };
        // `\uIf` ends without a word, `\lIf` stands on one line.
        let bare = name.strip_prefix('l').filter(|n| starts_block(n));
        if let Some(name) = bare {
            let name = name.trim_start_matches('l');
            let condition = match name {
                "Else" => String::new(),
                _ => arg(at),
            };
            let what = arg(at);
            self.flush();
            let words = match name {
                "Else" => "\\textbf{else} ".to_string(),
                "If" => format!("\\textbf{{if}} {condition} \\textbf{{then}} "),
                "ElseIf" => format!("\\textbf{{else if}} {condition} \\textbf{{then}} "),
                "While" => format!("\\textbf{{while}} {condition} \\textbf{{do}} "),
                _ => format!("\\textbf{{for}} {condition} \\textbf{{do}} "),
            };
            self.line = format!("{words}{what}");
            return;
        }
        match name.strip_prefix('u').unwrap_or(name) {
            "caption" | "label" => {
                let _ = optional(text, at);
                let _ = arg(at);
                self.head.push_str(&text[start..*at]);
            }
            name @ ("KwIn" | "KwData" | "KwInput" | "KwOut" | "KwResult" | "KwOutput") => {
                let what = arg(at);
                self.flush();
                let word = match name {
                    "KwData" => "Data:",
                    "KwResult" => "Result:",
                    "KwIn" | "KwInput" => "Input:",
                    _ => "Output:",
                };
                self.line = format!("\\textbf{{{word}}} {what}");
                self.flush();
            }
            "For" | "ForEach" | "ForAll" | "ForPar" => self.nested(text, at, "For"),
            "While" => self.nested(text, at, "While"),
            "Repeat" => {
                let until = arg(at);
                let what = arg(at);
                self.flush();
                self.out.push_str(" \\Repeat");
                self.block(&what);
                let _ = write!(self.out, " \\Until{{{until}}}");
            }
            "If" => {
                let condition = arg(at);
                let what = arg(at);
                self.flush();
                let _ = write!(self.out, " \\If{{{condition}}}");
                self.block(&what);
                self.end_if(text, *at);
            }
            "eIf" => {
                let (condition, yes, no) = (arg(at), arg(at), arg(at));
                self.flush();
                let _ = write!(self.out, " \\If{{{condition}}}");
                self.block(&yes);
                self.out.push_str(" \\Else");
                self.block(&no);
                self.out.push_str(" \\EndIf");
            }
            "ElseIf" => {
                let condition = arg(at);
                let what = arg(at);
                let _ = write!(self.out, " \\ElsIf{{{condition}}}");
                self.block(&what);
                self.end_if(text, *at);
            }
            "Else" => {
                let what = arg(at);
                self.out.push_str(" \\Else");
                self.block(&what);
                self.out.push_str(" \\EndIf");
            }
            "Return" | "KwRet" => {
                self.flush();
                self.line.push_str("\\textbf{return} ");
                if group(text, &mut at.clone()).is_some() {
                    let what = arg(at);
                    self.line.push_str(&what);
                    // `\Return{x}` ends its line also without `\;`.
                    skip_space(text, at);
                    if !text[*at..].starts_with("\\;") {
                        self.flush();
                    }
                }
            }
            "Begin" => {
                let what = arg(at);
                self.block(&what);
            }
            "tcp" | "tcc" => {
                *at += usize::from(text[*at..].starts_with('*'));
                let _ = optional(text, at);
                let what = arg(at);
                let _ = write!(self.line, " $\\triangleright$ {what}");
            }
            "SetKwInOut" | "SetKwInput" | "SetKwData" => {
                let (field, word) = (arg(at), arg(at));
                self.fields.insert(field, word);
            }
            "SetKwFunction" => {
                let (name, word) = (arg(at), arg(at));
                self.functions.insert(name, word);
            }
            name if name.starts_with("SetK") || name.starts_with("SetAlgo") => {
                while group(text, at).is_some() {}
            }
            "DontPrintSemicolon" | "PrintSemicolon" | "LinesNumbered" | "LinesNotNumbered"
            | "BlankLine" | "Indp" | "Indm" | "SetNoFillComment" | "centering" | "small"
            | "footnotesize" | "RestyleAlgo" | "nl" | "ShowLn" => {
                if name == "RestyleAlgo" {
                    let _ = arg(at);
                }
            }
            _ => {
                if let Some(word) = self.fields.get(name).cloned() {
                    let what = arg(at);
                    let word = word.trim_end_matches(':');
                    self.flush();
                    self.line = format!("\\textbf{{{word}:}} {what}");
                    self.flush();
                } else if let Some(word) = self.functions.get(name).cloned() {
                    let what = arg(at);
                    let _ = write!(self.line, "\\texttt{{{word}}}({what})");
                } else {
                    self.line.push_str(&text[start..*at]);
                }
            }
        }
    }

    fn nested(&mut self, text: &str, at: &mut usize, word: &str) {
        let mut arg = || group(text, at).map(|r| &text[r]).unwrap_or_default().trim();
        let (condition, what) = (arg(), arg());
        self.flush();
        let _ = write!(self.out, " \\{word}{{{condition}}}");
        self.block(what);
        let _ = write!(self.out, " \\End{word}");
    }

    /// Ends an `\If` unless an `\Else` follows.
    fn end_if(&mut self, text: &str, mut at: usize) {
        skip_space(text, &mut at);
        let next = if text[at..].starts_with('\\') { command(text, at) } else { "" };
        if !matches!(next, "Else" | "uElse" | "ElseIf" | "uElseIf") {
            self.out.push_str(" \\EndIf");
        }
    }
}

fn starts_block(name: &str) -> bool {
    matches!(name, "If" | "Else" | "ElseIf" | "For" | "ForEach" | "ForAll" | "While")
}

#[cfg(test)]
mod tests {
    use super::body;

    #[test]
    fn blocks_become_lines() {
        let text = "[t]\\caption{A}\\label{a}\\KwIn{$x$}\n$y \\leftarrow 0$\\;\n\
                    \\ForEach{$s$}{\\If{$a$}{b\\;}\\Else{c\\;}}\\Return{$y$}";
        assert_eq!(
            body(text.strip_prefix("[t]").unwrap()).unwrap(),
            "\\caption{A}\\label{a}\\begin{algorithmic} \\State \\textbf{Input:} $x$ \
             \\State $y \\leftarrow 0$ \\For{$s$} \\If{$a$} \\State b \\Else \\State c \\EndIf \
             \\EndFor \\State \\textbf{return} $y$ \\end{algorithmic}"
        );
        assert_eq!(body("\\caption{A}\\begin{algorithmic}\\State x\\end{algorithmic}"), None);
    }
}
