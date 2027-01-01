//! LaTeX that LaTeX itself would not read: a brace or an environment without
//! its other half. The grammar makes something of everything, so without this
//! nobody hears of it.

use crate::emit::brace_balanced_end;
use crate::front::command;

#[derive(Debug, Default)]
pub(crate) struct Broken {
    /// Where an argument begins that is never closed, and its command. LaTeX
    /// stops at it.
    pub stops: Option<(usize, String)>,
    /// What it only complains about.
    pub notes: Vec<String>,
}

pub(crate) const VERBATIM: &[&str] = &[
    "verbatim",
    "verbatim*",
    "Verbatim",
    "Verbatim*",
    "BVerbatim",
    "LVerbatim",
    "lstlisting",
    "minted",
    "comment",
    "filecontents",
    "filecontents*",
    "alltt",
];

pub(crate) const DEFINITIONS: &[&str] = &[
    "newcommand",
    "renewcommand",
    "providecommand",
    "DeclareRobustCommand",
    "newcommandx",
    "newenvironment",
    "renewenvironment",
    "NewDocumentCommand",
    "RenewDocumentCommand",
    "NewDocumentEnvironment",
    "def",
    "gdef",
    "edef",
    "xdef",
    "newtheorem",
];

pub(crate) fn find(text: &str) -> Broken {
    let mut broken = Broken::default();
    // Open braces, with the command they belong to.
    let mut braces: Vec<(usize, Option<String>)> = Vec::new();
    let mut environments: Vec<(usize, String)> = Vec::new();
    let mut defined = String::new();
    let mut extra = None;
    // The command right in front, for a brace.
    let mut last: Option<String> = None;
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'%' => {
                at = text[at..].find('\n').map_or(text.len(), |len| at + len);
                continue;
            }
            b'{' => braces.push((at, last.take())),
            b'}' => {
                // `\frac{a}{b}`: the next one belongs to the same command.
                last = match braces.pop() {
                    Some((_, command)) => command,
                    None => {
                        extra.get_or_insert(at);
                        None
                    }
                };
            }
            b'\\' => {
                let end = command_end(text, at);
                let name = &text[at + 1..end];
                at = end;
                last = name
                    .starts_with(|c: char| c.is_ascii_alphabetic())
                    .then(|| name.into());
                if let Some(end) = verbatim_argument(text, name, at) {
                    at = end;
                } else if DEFINITIONS.contains(&name) {
                    let end = definition(text, at);
                    defined.push_str(&text[at..end]);
                    at = end;
                } else if name == "iffalse" {
                    at = after_fi(text, at);
                } else if name == "begin" || name == "end" {
                    let Some(end) = brace_balanced_end(bytes, at) else {
                        continue;
                    };
                    let env = text[at + 1..end - 1].trim();
                    at = end;
                    if name == "begin" {
                        let close = format!("\\end{{{env}}}");
                        if VERBATIM.contains(&env) {
                            at = text[at..]
                                .find(&close)
                                .map_or(at, |len| at + len + close.len());
                        } else {
                            environments.push((end, env.into()));
                        }
                    } else if env == "document" {
                        break;
                    } else if let Some(open) = environments.iter().rposition(|(_, e)| e == env) {
                        for (at, inner) in environments.drain(open..).skip(1) {
                            broken.environment(text, at, &inner);
                        }
                    }
                }
                continue;
            }
            // No argument stands in the next paragraph.
            b'\n'
                if text[at + 1..]
                    .trim_start_matches([' ', '\t', '\r'])
                    .starts_with('\n') =>
            {
                last = None;
            }
            b' ' | b'\t' | b'\n' | b'\r' | b']' => {}
            b'[' => {
                // An option stands between the command and its argument.
                if let (true, Some(len)) = (last.is_some(), text[at..].find(']')) {
                    if !text[at..at + len].contains(['{', '}', '\n']) {
                        at += len;
                    }
                }
            }
            _ => last = None,
        }
        at += 1;
    }
    for (at, env) in environments {
        // An abbreviation such as `\ee` can close it.
        if env != "document" && !defined.contains(&format!("\\end{{{env}}}")) {
            broken.environment(text, at, &env);
        }
    }
    if let Some(at) = extra {
        let line = line_of(text, at);
        let note =
            format!("line {line}: this brace closes nothing; the text around it may be damaged");
        broken.notes.insert(0, note);
    }
    if let Some((at, command)) = braces.into_iter().next() {
        match command {
            Some(command) => broken.stops = Some((line_of(text, at), command)),
            None => broken.notes.insert(0, format!(
                "line {}: the brace that opens here is never closed; the text from here on may be damaged",
                line_of(text, at)
            )),
        }
    }
    broken
}

impl Broken {
    fn environment(&mut self, text: &str, at: usize, env: &str) {
        self.notes.push(format!(
            "line {}: \\begin{{{env}}} has no \\end{{{env}}}; the text from here on may be damaged",
            line_of(text, at)
        ));
    }
}

/// Behind `\name`, or behind the character that `\` escapes.
fn command_end(text: &str, at: usize) -> usize {
    match command(text, at) {
        "" => at + 1 + text[at + 1..].chars().next().map_or(0, char::len_utf8),
        name => at + 1 + name.len(),
    }
}

fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// Behind the argument of a command in which `%`, `\` and braces are text.
pub(crate) fn verbatim_argument(text: &str, name: &str, mut at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if matches!(name, "url" | "nolinkurl" | "href" | "path") && bytes.get(at) == Some(&b'{') {
        return brace_balanced_end(bytes, at);
    }
    if !matches!(name, "verb" | "lstinline" | "mintinline" | "path") {
        return None;
    }
    if bytes.get(at) == Some(&b'*') {
        at += 1;
    }
    if name != "verb" && bytes.get(at) == Some(&b'[') {
        at += text[at..].find(']')? + 1;
    }
    if name == "mintinline" {
        at = brace_balanced_end(bytes, at)?;
    }
    if name != "verb" && bytes.get(at) == Some(&b'{') {
        return brace_balanced_end(bytes, at);
    }
    let delimiter = text[at..].chars().next().filter(|c| !c.is_whitespace())?;
    let start = at + delimiter.len_utf8();
    let len = text[start..].find(delimiter)?;
    Some(start + len + delimiter.len_utf8())
}

/// Behind a definition: the name, options and parameters, and all groups.
/// Stays in front of a group that is never closed.
pub(crate) fn definition(text: &str, mut at: usize) -> usize {
    let bytes = text.as_bytes();
    loop {
        let rest = text[at..].trim_start();
        let next = text.len() - rest.len();
        at = match rest.bytes().next() {
            Some(b'{') => match brace_balanced_end(bytes, next) {
                Some(end) => end,
                None => return next,
            },
            Some(b'[') => match rest.find(']') {
                Some(len) => next + len + 1,
                None => return next,
            },
            Some(b'#' | b'*' | b'0'..=b'9') => next + 1,
            // `\def\x`, but not the command behind `\newcommand{\x}{y}`.
            Some(b'\\') if !text[..next].trim_end().ends_with('}') => command_end(text, next),
            _ => return at,
        };
    }
}

/// Behind the `\fi` of an `\iffalse`, whose text is not read.
fn after_fi(text: &str, from: usize) -> usize {
    let mut depth = 1;
    let mut at = from;
    while let Some(len) = text[at..].find('\\') {
        let end = command_end(text, at + len);
        let name = &text[at + len + 1..end];
        at = end;
        match name {
            "fi" => depth -= 1,
            "iff" => {}
            name if name.starts_with("if") => depth += 1,
            _ => {}
        }
        if depth == 0 {
            return at;
        }
    }
    from
}
