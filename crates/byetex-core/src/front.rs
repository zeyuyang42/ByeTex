//! The title page of a LaTeX paper as data, for moving it to another journal.
//!
//! The emitter prints a title page that looks like the original. Another class
//! wants to know who works where, who is the corresponding author and what is a
//! footnote. [`take`] reads that from the commands of the five big classes and
//! blanks them in the source without moving anything else, so that every other
//! position stays valid. The fields are appended as LaTeX behind the paper,
//! each after a mark, go through the converter with everything else, and
//! [`Front::finish`] collects them again as a call that Typst can evaluate.

use std::fmt::Write as _;
use std::ops::Range;

/// What only makes sense in the class the paper was written for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Origin {
    pub class: String,
    pub options: Vec<String>,
    /// Preamble lines such as `\acmConference{…}` or `\journal{…}`, in LaTeX.
    pub lines: Vec<String>,
}

/// Families of classes that share their title-page commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Ieee,
    Acm,
    Aps,
    Elsevier,
    Llncs,
}

impl Family {
    fn of(class: &str) -> Option<Self> {
        Some(match class {
            c if c.starts_with("IEEEtran") => Self::Ieee,
            "acmart" => Self::Acm,
            c if c.starts_with("revtex4") || c.starts_with("aastex") => Self::Aps,
            "elsarticle" => Self::Elsevier,
            "llncs" => Self::Llncs,
            _ => return None,
        })
    }
}

#[derive(Debug, Default, PartialEq)]
struct Author {
    /// LaTeX.
    name: String,
    /// Indices into [`Front::places`].
    places: Vec<usize>,
    /// Marks still to be looked up: `inst1`, `2`, `*`.
    marks: Vec<String>,
    email: Option<String>,
    orcid: Option<String>,
    url: Option<String>,
    corresponding: bool,
    /// LaTeX.
    notes: Vec<String>,
}

#[derive(Debug, Default, PartialEq)]
struct Place {
    marks: Vec<String>,
    /// Field name and LaTeX; one field `name` when it is only a line of text.
    fields: Vec<(&'static str, String)>,
}

/// The title page, all texts in LaTeX.
#[derive(Debug, Default, PartialEq)]
pub struct Front {
    title: String,
    subtitle: String,
    authors: Vec<Author>,
    places: Vec<Place>,
    /// Addresses of which we don't know the owner.
    emails: Vec<String>,
    abstract_: String,
    keywords: Vec<String>,
    date: String,
    thanks: Vec<String>,
    /// Lines such as `PACS: 47.56.+r`.
    codes: Vec<String>,
    /// What was left out on purpose, in plain words.
    pub notes: Vec<String>,
}

/// Starts each field behind the paper.
const MARK: &str = "BYETEXFIELD";

/// Whether the class prints the paper without its authors.
pub(crate) fn is_anonymous(source: &str) -> bool {
    class_line(&without_comments(source)).is_some_and(|(class, options)| {
        let hides = match class.as_str() {
            "acmart" => "anonymous",
            "elsarticle" => "doubleblind",
            _ => return false,
        };
        options
            .iter()
            .any(|o| o == hides || o.replace(' ', "") == format!("{hides}=true"))
    })
}

/// Reads the class line, and the title page if the class is one of the five.
/// The returned source has the same length up to `\end{document}`.
pub fn take(source: &str) -> (String, Option<Front>, Origin) {
    let clean = without_comments(source);
    let mut origin = Origin::default();
    if let Some((class, options)) = class_line(&clean) {
        origin.class = class;
        origin.options = options;
    }
    let Some(family) = Family::of(&origin.class) else {
        return (source.to_string(), None, origin);
    };
    let mut reader = Reader {
        text: &clean,
        family,
        front: Front::default(),
        origin,
        blank: Vec::new(),
        open_authors: 0,
        group: 0,
        corrs: Vec::new(),
        footnotes: Vec::new(),
        author_notes: Vec::new(),
    };
    reader.read();
    reader.settle();
    let Reader {
        mut front,
        origin,
        blank,
        ..
    } = reader;
    if is_anonymous(source) && !front.authors.is_empty() {
        front.places.clear();
        front.emails.clear();
        front.authors = vec![Author {
            name: "Anonymous Author(s)".into(),
            ..Default::default()
        }];
        front.notes.push(
            "the class prints this paper without its authors, so their names, addresses and \
             e-mails are left out; picture files are passed on as they are, with their metadata"
                .into(),
        );
    }
    if front == Front::default() {
        return (source.to_string(), None, origin);
    }
    let mut body: Vec<u8> = source.as_bytes().to_vec();
    for range in blank {
        for byte in &mut body[range] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    }
    let mut body = String::from_utf8(body).unwrap_or_else(|_| source.to_string());
    let tail = front.fields();
    let end = body.rfind("\\end{document}").unwrap_or(body.len());
    let mut appended = String::new();
    for (i, field) in tail.iter().enumerate() {
        let _ = write!(appended, "\n\n{MARK}{i}X {field}");
    }
    let _ = write!(appended, "\n\n{MARK}{}X\n\n", tail.len());
    body.insert_str(end, &appended);
    (body, Some(front), origin)
}

impl Front {
    /// Every text that has to go through the converter, in a fixed order.
    fn fields(&self) -> Vec<&str> {
        let mut out = vec![
            self.title.as_str(),
            &self.subtitle,
            &self.abstract_,
            &self.date,
        ];
        for author in &self.authors {
            out.push(&author.name);
            out.extend(author.notes.iter().map(String::as_str));
        }
        for place in &self.places {
            out.extend(place.fields.iter().map(|(_, v)| v.as_str()));
        }
        for list in [&self.keywords, &self.thanks, &self.codes] {
            out.extend(list.iter().map(String::as_str));
        }
        out
    }

    /// Takes the converted fields off the end of `typst` and puts the title
    /// page in front, as a call that names every part.
    pub fn finish(&self, typst: &str) -> String {
        let Some(at) = typst.find(&format!("{MARK}0X")) else {
            return typst.to_string();
        };
        let (body, tail) = typst.split_at(at);
        let mut values = Vec::new();
        let mut rest = tail;
        for i in 0..self.fields().len() {
            let open = format!("{MARK}{i}X");
            let close = format!("{MARK}{}X", i + 1);
            let start = rest.find(&open).map_or(0, |p| p + open.len());
            let end = rest.find(&close).unwrap_or(rest.len());
            values.push(rest.get(start..end).unwrap_or_default().trim().to_string());
            rest = rest.get(end..).unwrap_or_default();
        }
        let mut values = values.into_iter();
        let mut next = || values.next().unwrap_or_default();

        let mut out = String::from(
            "#let paper(codes: none, ..front, body) = {\n  if codes != none { codes; parbreak() }\n  \
             front.named().at(\"thanks\", default: ()).join(parbreak())\n  parbreak()\n  body\n}\n\
             #show: paper.with(\n  byetex-shown: true,\n",
        );
        let content = |out: &mut String, name: &str, value: &str| {
            if !value.is_empty() {
                let _ = writeln!(out, "  {name}: [\n{value}\n],");
            }
        };
        content(&mut out, "title", &next());
        content(&mut out, "subtitle", &next());
        content(&mut out, "abstract", &next());
        content(&mut out, "date", &next());
        out.push_str("  authors: (\n");
        for author in &self.authors {
            let _ = write!(out, "    (name: [{}]", next());
            for (i, _) in author.notes.iter().enumerate() {
                let open = if i == 0 { ", note: [" } else { " " };
                let _ = write!(out, "{open}{}", next());
            }
            if !author.notes.is_empty() {
                out.push(']');
            }
            for (key, value) in [
                ("email", &author.email),
                ("orcid", &author.orcid),
                ("url", &author.url),
            ] {
                if let Some(value) = value {
                    let _ = write!(out, ", {key}: {}", string(value));
                }
            }
            if author.corresponding {
                out.push_str(", corresponding: true");
            }
            if !author.places.is_empty() {
                out.push_str(", affiliations: (");
                for place in &author.places {
                    let _ = write!(out, "\"{}\", ", place + 1);
                }
                out.push(')');
            }
            out.push_str("),\n");
        }
        out.push_str("  ),\n  affiliations: (\n");
        for (i, place) in self.places.iter().enumerate() {
            let _ = write!(out, "    (id: \"{}\"", i + 1);
            for (key, _) in &place.fields {
                let _ = write!(out, ", {key}: [{}]", next());
            }
            out.push_str("),\n");
        }
        out.push_str("  ),\n");
        let mut list = |out: &mut String, name: &str, count: usize| {
            if count > 0 {
                let _ = write!(out, "  {name}: (");
                for _ in 0..count {
                    let _ = write!(out, "[{}], ", next());
                }
                out.push_str("),\n");
            }
        };
        list(&mut out, "keywords", self.keywords.len());
        list(&mut out, "thanks", self.thanks.len());
        if !self.codes.is_empty() {
            let _ = writeln!(out, "  codes: [{}],", next());
        }
        if !self.emails.is_empty() {
            let all: Vec<String> = self.emails.iter().map(|m| string(m)).collect();
            let _ = writeln!(out, "  emails: ({},),", all.join(", "));
        }
        out.push_str(")\n");
        out.push_str(body.trim_end());
        out.push('\n');
        out
    }
}

/// A Typst string literal.
fn string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The source with comments as spaces, at its old length.
pub(crate) fn without_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut escaped = false;
    let mut comment = false;
    for c in source.chars() {
        if c == '\n' {
            comment = false;
        } else if c == '%' && !escaped {
            comment = true;
        }
        if comment {
            (0..c.len_utf8()).for_each(|_| out.push(' '));
        } else {
            out.push(c);
        }
        escaped = c == '\\' && !escaped;
    }
    out
}

fn class_line(text: &str) -> Option<(String, Vec<String>)> {
    let at = text.find("\\documentclass")? + "\\documentclass".len();
    let mut cursor = at;
    let options = optional(text, &mut cursor);
    let class = group(text, &mut cursor)?;
    let options = options.map(|r| list(&text[r], &[","])).unwrap_or_default();
    Some((text[class].trim().to_string(), options))
}

pub(crate) fn skip_space(text: &str, at: &mut usize) {
    while text[*at..].starts_with(|c: char| c.is_whitespace()) {
        *at += text[*at..].chars().next().map_or(1, char::len_utf8);
    }
}

/// The inside of `{…}` at the cursor, which moves behind it.
pub(crate) fn group(text: &str, at: &mut usize) -> Option<Range<usize>> {
    delimited(text, at, '{', '}')
}

/// The inside of `[…]` at the cursor, if there is one.
pub(crate) fn optional(text: &str, at: &mut usize) -> Option<Range<usize>> {
    delimited(text, at, '[', ']')
}

pub(crate) fn delimited(
    text: &str,
    at: &mut usize,
    open: char,
    close: char,
) -> Option<Range<usize>> {
    let mut start = *at;
    skip_space(text, &mut start);
    if !text[start..].starts_with(open) {
        return None;
    }
    let from = start + 1;
    let mut depth = 0usize;
    let mut escaped = false;
    for (i, c) in text[from..].char_indices() {
        if !escaped {
            if c == close && depth == 0 {
                *at = from + i + 1;
                return Some(from..from + i);
            }
            match c {
                '{' => depth += 1,
                '}' => depth = depth.checked_sub(1)?,
                _ => {}
            }
        }
        escaped = c == '\\' && !escaped;
    }
    None
}

/// The command name at `at`, without its backslash.
pub(crate) fn command(text: &str, at: usize) -> &str {
    let rest = &text[at + 1..];
    let end = rest
        .find(|c: char| !c.is_ascii_alphabetic() && c != '@')
        .unwrap_or(rest.len());
    &rest[..end]
}

/// Splits outside of braces at any of `marks`.
fn split<'a>(text: &'a str, marks: &[&str]) -> Vec<&'a str> {
    let mut out = Vec::new();
    let (mut start, mut depth, mut at) = (0, 0i32, 0);
    while at < text.len() {
        let rest = &text[at..];
        if depth == 0 {
            // `\and` is no beginning of `\android`.
            let mark = marks.iter().find(|m| {
                rest.starts_with(**m)
                    && !(m.starts_with('\\')
                        && m.ends_with(|c: char| c.is_ascii_alphabetic())
                        && rest[m.len()..].starts_with(|c: char| c.is_ascii_alphabetic()))
            });
            if let Some(mark) = mark {
                out.push(&text[start..at]);
                at += mark.len();
                start = at;
                continue;
            }
        }
        let c = rest.chars().next().unwrap_or(' ');
        match c {
            '\\' => at += 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
            '{' => (depth, at) = (depth + 1, at + 1),
            '}' => (depth, at) = (depth - 1, at + 1),
            c => at += c.len_utf8(),
        }
    }
    out.push(&text[start..]);
    out
}

/// Like [`split`], trimmed and without empty parts.
pub(crate) fn list(text: &str, marks: &[&str]) -> Vec<String> {
    split(text, marks)
        .into_iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

/// A command found inside some text.
struct Found {
    optional: Option<String>,
    value: String,
}

/// Cuts every `\name[…]{…}` out of `text`.
fn cut(text: &mut String, name: &str) -> Vec<Found> {
    let mut out = Vec::new();
    let mut from = 0;
    let needle = format!("\\{name}");
    while let Some(at) = text[from..].find(&needle).map(|p| p + from) {
        let mut end = at + needle.len();
        if text[end..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            from = end;
            continue;
        }
        let optional = optional(text, &mut end).map(|r| text[r].to_string());
        let value = group(text, &mut end).map(|r| text[r].trim().to_string());
        out.push(Found {
            optional,
            value: value.unwrap_or_default(),
        });
        text.replace_range(at..end, "");
        from = at;
    }
    out
}

/// Text without the commands that only say how it looks.
fn unstyled(text: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        if !rest.starts_with('\\') {
            let c = rest.chars().next().unwrap_or(' ');
            out.push(if c == '~' { ' ' } else { c });
            at += c.len_utf8();
            continue;
        }
        let name = command(text, at);
        let mut end = at + 1 + name.len();
        match name {
            "textit" | "textbf" | "textsc" | "textrm" | "textsf" | "textup" | "textmd" | "emph"
            | "mbox" | "uppercase" | "MakeUppercase" | "MakeLowercase" | "protect" => {
                if let Some(inner) = group(text, &mut end) {
                    out.push_str(&unstyled(&text[inner]));
                }
            }
            "tiny" | "scriptsize" | "footnotesize" | "small" | "normalsize" | "large" | "Large"
            | "LARGE" | "huge" | "Huge" | "it" | "bf" | "sc" | "rm" | "sf" | "em" | "itshape"
            | "bfseries" | "scshape" | "normalfont" | "centering" | "raggedright"
            | "nolinebreak" | "nobreak" | "newline" | "linebreak" | "unskip" | "hfill" | "par" => {
                skip_space(text, &mut end);
                out.push(' ');
            }
            "hspace" | "vspace" => {
                if text[end..].starts_with('*') {
                    end += 1;
                }
                let _ = group(text, &mut end);
            }
            "" => {
                // `\\` ends a line, `\,` is a space, the rest is a character.
                let c = text[end..].chars().next();
                end += c.map_or(0, char::len_utf8);
                match c {
                    Some('\\') => {
                        let _ = optional(text, &mut end);
                        out.push(' ');
                    }
                    Some(' ' | ',' | '/' | ';' | '\n') => out.push(' '),
                    _ => out.push_str(&text[at..end]),
                }
            }
            _ => out.push_str(&text[at..end]),
        }
        at = end;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Letters and digits in lower case, accents and markup left out: `Wr\'obel`
/// is `wrobel`.
fn key(text: &str) -> String {
    unstyled(text)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Mail addresses in `text`, `{a,b}@c.org` as two.
fn emails(text: &str) -> Vec<String> {
    let text = text.replace("\\{", "{").replace("\\}", "}");
    let text = text
        .replace("\\_", "_")
        .replace("\\@", "@")
        .replace('~', " ");
    // Places to break, which `byetex export` writes.
    let text = text
        .replace("\\allowbreak{}", "")
        .replace("\\allowbreak ", "");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find('@').map(|p| p + from) {
        let host: String = text[at + 1..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || matches!(c, '.' | '-'))
            .collect();
        from = at + 1 + host.len();
        let host = host.trim_end_matches('.');
        let before = text[..at].trim_end();
        let names: Vec<String> = match before.strip_suffix('}') {
            Some(inner) => {
                let open = inner.rfind('{').map_or(0, |p| p + 1);
                list(&inner[open..].replace([';', '|'], ","), &[","])
            }
            None => {
                let start = before
                    .rfind(|c: char| !(c.is_alphanumeric() || "._+-'".contains(c)))
                    .map_or(0, |p| {
                        p + before[p..].chars().next().map_or(1, char::len_utf8)
                    });
                vec![before[start..].to_string()]
            }
        };
        if host.contains('.') {
            out.extend(
                names
                    .iter()
                    .filter(|n| !n.is_empty())
                    .map(|n| format!("{n}@{host}")),
            );
        }
    }
    out
}

/// A web address as the reader sees it.
fn address(text: &str) -> String {
    text.trim()
        .replace("\\_", "_")
        .replace("\\%", "%")
        .replace("\\#", "#")
        .replace("\\~{}", "~")
        .replace("\\~", "~")
}

fn says_corresponding(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains("correspond") || text.contains("contact")
}

struct Reader<'a> {
    text: &'a str,
    family: Family,
    front: Front,
    origin: Origin,
    blank: Vec<Range<usize>>,
    /// Authors before this one have their affiliation.
    open_authors: usize,
    /// The first of the authors who shared the last affiliation.
    group: usize,
    /// `\cortext[mark]{text}`.
    corrs: Vec<(String, String)>,
    /// `\fntext[mark]{text}`.
    footnotes: Vec<(String, String)>,
    /// ACM's `\authornote`s in order, for `\authornotemark[1]`.
    author_notes: Vec<String>,
}

impl Reader<'_> {
    /// Walks over the preamble and the title page.
    fn read(&mut self) {
        let text = self.text;
        let start = text.find("\\begin{document}").unwrap_or(0);
        let end = text[start..]
            .match_indices('\\')
            .map(|(at, _)| at + start)
            .find(|at| {
                matches!(
                    command(text, *at),
                    "section" | "chapter" | "part" | "IEEEPARstart" | "appendix" | "bibliography"
                )
            })
            .unwrap_or(text.len());
        let mut at = text.find("\\documentclass").unwrap_or(0);
        // A missing brace closes at the end of the paper, behind the title page.
        while let Some(next) = text.get(at..end).and_then(|t| t.find('\\')).map(|p| p + at) {
            let name = command(text, next);
            let mut after = next + 1 + name.len();
            if name.is_empty() {
                // An escaped character.
                at = after + text[after..].chars().next().map_or(0, char::len_utf8);
                continue;
            }
            if text[after..].starts_with('*') {
                after += 1;
            }
            let done = self.command(name, next, &mut after);
            if done {
                self.blank.push(next..after);
            }
            at = after;
        }
    }

    /// Reads one command. Returns whether it is dealt with and goes away.
    fn command(&mut self, name: &str, start: usize, at: &mut usize) -> bool {
        let text = self.text;
        // What is only defined here is not said here.
        if matches!(
            name,
            "newcommand" | "renewcommand" | "providecommand" | "DeclareRobustCommand"
        ) {
            let word = group(text, at).map(|r| text[r].trim().to_string());
            let word = word.unwrap_or_else(|| {
                skip_space(text, at);
                let word = text[*at..].starts_with('\\').then(|| command(text, *at));
                let word = word.unwrap_or_default();
                *at += 1 + word.len();
                format!("\\{word}")
            });
            while optional(text, at).is_some() {}
            let _ = group(text, at);
            return matches!(word.as_str(), "\\shortauthors" | "\\shorttitle");
        }
        if matches!(name, "def" | "gdef" | "edef") {
            if let Some(open) = text[*at..].find('{') {
                *at += open;
                let _ = group(text, at);
            }
            return false;
        }
        if name == "begin" {
            return self.environment(start, at);
        }
        if name == "end" {
            let env = group(text, at).map(|r| text[r].trim().to_string());
            return env.as_deref() == Some("frontmatter");
        }
        let before = *at;
        let first = optional(text, at);
        let first = first.map(|r| text[r].trim().to_string());
        if self.nullary(name) {
            *at = before;
            return true;
        }
        if name == "authornotemark" {
            let which = first.and_then(|n| n.parse::<usize>().ok()).unwrap_or(1);
            let note = self.author_notes.get(which.wrapping_sub(1)).cloned();
            if let (Some(note), Some(author)) = (note, self.front.authors.last_mut()) {
                author.notes.push(note);
            }
            return true;
        }
        let known = self.unary(name, first.as_deref(), at, start);
        if !known {
            *at = before;
        }
        known
    }

    /// Commands without arguments that only the old class needs.
    fn nullary(&mut self, name: &str) -> bool {
        match name {
            "maketitle"
            | "IEEEoverridecommandlockouts"
            | "IEEEpeerreviewmaketitle"
            | "IEEEmaketitle"
            | "IEEEdisplaynontitleabstractindextext"
            | "noaffiliation" => {
                if name == "noaffiliation" {
                    self.open_authors = self.front.authors.len();
                }
                true
            }
            _ => false,
        }
    }

    fn unary(&mut self, name: &str, opt: Option<&str>, at: &mut usize, start: usize) -> bool {
        let text = self.text;
        const CLASS_LINES: &[&str] = &[
            "acmJournal",
            "acmVolume",
            "acmNumber",
            "acmArticle",
            "acmArticleSeq",
            "acmYear",
            "acmMonth",
            "acmDOI",
            "acmISBN",
            "acmPrice",
            "acmSubmissionID",
            "acmBadge",
            "acmBadgeR",
            "acmBadgeL",
            "setcopyright",
            "copyrightyear",
            "citestyle",
            "settopmatter",
            "setcctype",
            "ccsdesc",
            "journal",
            "preprint",
            "IEEEpubid",
        ];
        if CLASS_LINES.contains(&name) {
            if group(text, at).is_none() {
                return false;
            }
            self.origin.lines.push(text[start..*at].to_string());
            return true;
        }
        match name {
            "acmConference" => {
                for _ in 0..3 {
                    let _ = group(text, at);
                }
                self.origin.lines.push(text[start..*at].to_string());
                return true;
            }
            "markboth" => {
                let _ = group(text, at);
                let _ = group(text, at);
                let line = format!("\\AtBeginDocument{{{}}}", &text[start..*at]);
                self.origin.lines.push(line);
                return true;
            }
            _ => {}
        }
        let mut probe = *at;
        let Some(inner) = group(text, &mut probe) else {
            return false;
        };
        let value = text[inner.clone()].trim().to_string();
        let ieee = self.family == Family::Ieee;
        let last = self.front.authors.last_mut();
        match name {
            "title" => self.title(value),
            "subtitle" => self.front.subtitle = self.plain_line(value),
            "titlenote" | "subtitlenote" => self.front.thanks.push(value),
            "titlerunning" | "authorrunning" | "shorttitle" | "shortauthors" | "toctitle"
            | "tocauthor" | "authorsaddresses" | "revised" | "accepted"
            | "published" | "acmBooktitle" | "editor" | "IEEEaftertitletext"
            | "IEEEspecialpapernotice" => {}
            "received" => self.origin.lines.push(text[start..probe].to_string()),
            // Its parts are read one by one.
            "IEEEtitleabstractindextext" => {
                self.blank.push(probe - 1..probe);
                *at = inner.start;
                return true;
            }
            "author" => match self.family {
                Family::Ieee => self.ieee_authors(value),
                Family::Llncs => self.llncs_authors(value),
                _ => {
                    // The way of the standard classes also works in these.
                    for name in split(&value, &["\\and", "\\And", "\\AND"]) {
                        self.author(name.to_string(), opt);
                    }
                }
            },
            "institute" if self.family == Family::Llncs => self.institutes(value),
            "affiliation" | "address" | "additionalaffiliation" => self.affiliation(value, opt),
            "email" | "ead" if opt == Some("url") => {
                if let Some(author) = last {
                    author.url = Some(address(&value));
                }
            }
            "email" | "ead" => {
                let mut found = emails(&value);
                if let (Some(author), [_, ..]) = (last, found.as_slice()) {
                    if author.email.is_none() {
                        author.email = Some(found.remove(0));
                    }
                    author.corresponding |= opt.is_some_and(says_corresponding);
                }
                self.front.emails.extend(found);
            }
            "orcid" => {
                if let Some(author) = last {
                    author.orcid = Some(address(&value));
                }
            }
            "homepage" => {
                if let Some(author) = last {
                    author.url = Some(address(&value));
                }
            }
            "authornote" => {
                self.author_notes.push(value.clone());
                if let Some(author) = last {
                    author.notes.push(value);
                }
            }
            "altaffiliation" => {
                if let Some(author) = last {
                    let before = opt.map(|o| format!("{o} ")).unwrap_or_default();
                    author.notes.push(format!("{before}{value}"));
                }
            }
            "collaboration" => self.front.thanks.push(value),
            "thanks" => match (self.family, last) {
                (Family::Aps, Some(author)) => author.notes.push(value),
                _ => self.front.thanks.push(value),
            },
            "cortext" => self.corrs.push((opt.unwrap_or_default().into(), value)),
            "fntext" => self
                .footnotes
                .push((opt.unwrap_or_default().into(), value)),
            "tnotetext" | "nonumnote" => self.front.thanks.push(value),
            "date" => {
                if !matches!(value.as_str(), "" | "\\today") {
                    self.front.date = value;
                }
            }
            "keywords" | "IEEEkeywords" => self.keywords(&value),
            "pacs" => self.front.codes.push(format!("PACS: {value}")),
            "abstract" => self.front.abstract_ = value,
            "IEEEcompsocitemizethanks" if ieee => {}
            _ => return false,
        }
        *at = probe;
        true
    }

    fn environment(&mut self, start: usize, at: &mut usize) -> bool {
        let text = self.text;
        let Some(name) = group(text, at).map(|r| text[r].trim().to_string()) else {
            return false;
        };
        if name == "frontmatter" {
            return true;
        }
        let known = matches!(
            name.as_str(),
            "abstract"
                | "keyword"
                | "keywords"
                | "IEEEkeywords"
                | "CCSXML"
                | "highlights"
                | "graphicalabstract"
        );
        let close = format!("\\end{{{name}}}");
        let Some(len) = text[*at..].find(&close).filter(|_| known) else {
            return false;
        };
        let body = text[*at..*at + len].trim().to_string();
        *at += len + close.len();
        match name.as_str() {
            "abstract" => {
                let mut body = body;
                for found in cut(&mut body, "keywords") {
                    self.keywords(&found.value);
                }
                // `\small` or a repeated heading of the author's own.
                let body = body.trim_start_matches("\\noindent").trim();
                self.front.abstract_ = body.to_string();
            }
            "CCSXML" => self.origin.lines.push(text[start..*at].to_string()),
            "highlights" => self.front.notes.push(
                "the highlights are left out; most journals ask for them in a file of their own"
                    .into(),
            ),
            "graphicalabstract" => self
                .front
                .notes
                .push("the graphical abstract is left out".into()),
            _ => self.keywords(&body),
        }
        true
    }

    fn plain_line(&self, value: String) -> String {
        unstyled(&value)
    }

    fn title(&mut self, mut value: String) {
        for name in ["thanks", "footnote"] {
            for note in cut(&mut value, name) {
                self.front.thanks.push(note.value);
            }
        }
        for name in ["tnoteref", "titlenotemark", "footnotemark"] {
            cut(&mut value, name);
        }
        self.front.title = unstyled(&value);
    }

    fn keywords(&mut self, value: &str) {
        let mut value = value.to_string();
        for name in ["PACS", "MSC", "JEL"] {
            let needle = format!("\\{name}");
            if let Some(at) = value.find(&needle) {
                let mut end = at + needle.len();
                let year = optional(&value, &mut end).map(|r| value[r].to_string());
                let stop = value[end..].find("\\PACS").or(value[end..].find("\\MSC"));
                let stop = stop.map_or(value.len(), |p| p + end);
                let codes = list(&value[end..stop], &["\\sep", ","]).join(", ");
                let year = year.map(|y| format!(" ({y})")).unwrap_or_default();
                self.front.codes.push(format!("{name}{year}: {codes}"));
                value.replace_range(at..stop, "");
            }
        }
        let marks: &[&str] = if value.contains("\\sep") || value.contains("\\and") {
            &["\\sep", "\\and", "$\\cdot$", "\\textperiodcentered"]
        } else if value.contains("$\\cdot$") {
            &["$\\cdot$"]
        } else if value.contains(';') {
            &[";"]
        } else {
            &[","]
        };
        let words = list(&value, marks);
        let count = words.len();
        self.front
            .keywords
            .extend(words.into_iter().enumerate().map(|(i, w)| {
                if i + 1 == count {
                    w.trim_end_matches('.').to_string()
                } else {
                    w
                }
            }));
    }

    /// `\author[a,b]{Name\corref{cor1}\fnref{fn1}}` and its relatives.
    fn author(&mut self, mut value: String, opt: Option<&str>) {
        let mut author = Author::default();
        for name in ["corref", "cormark"] {
            for mark in cut(&mut value, name) {
                author.corresponding = true;
                let mark = mark.optional.unwrap_or(mark.value);
                author.marks.push(format!("cor:{mark}"));
            }
        }
        for name in ["fnref", "fnmark"] {
            for mark in cut(&mut value, name) {
                let marks = list(&mark.optional.unwrap_or(mark.value), &[","]);
                author
                    .marks
                    .extend(marks.into_iter().map(|m| format!("fn:{m}")));
            }
        }
        for name in ["thanks", "footnote", "authornote"] {
            for note in cut(&mut value, name) {
                author.notes.push(note.value);
            }
        }
        for orcid in cut(&mut value, "orcidlink") {
            author.orcid = Some(orcid.value);
        }
        if let Some(opt) = opt {
            author.marks.extend(list(opt, &[","]));
        }
        author.name = unstyled(&value);
        if !author.name.is_empty() {
            self.front.authors.push(author);
        }
    }

    fn affiliation(&mut self, value: String, opt: Option<&str>) {
        let place = match self.family {
            Family::Acm => acm_place(&value),
            Family::Elsevier => elsevier_place(&value),
            _ => line_place(&value),
        };
        let marks: Vec<String> = opt.map(|o| list(o, &[","])).unwrap_or_default();
        let labelled = self.family == Family::Elsevier && !marks.is_empty();
        let index = self.place(Place { marks, ..place });
        if labelled {
            return;
        }
        let authors = &mut self.front.authors;
        let count = authors.len();
        // Everyone since the last affiliation shares this one, and the next
        // ones until another author comes.
        if self.open_authors < count {
            self.group = self.open_authors;
        }
        for author in authors.iter_mut().skip(self.group) {
            if !author.places.contains(&index) {
                author.places.push(index);
            }
        }
        self.open_authors = count;
    }

    /// Adds a place, or finds it when it is there already.
    fn place(&mut self, place: Place) -> usize {
        let same = |p: &Place| p.fields == place.fields && p.marks == place.marks;
        match self.front.places.iter().position(same) {
            Some(at) => at,
            None => {
                self.front.places.push(place);
                self.front.places.len() - 1
            }
        }
    }

    fn llncs_authors(&mut self, value: String) {
        for mut part in list(&value, &["\\and"]) {
            let mut author = Author::default();
            for inst in cut(&mut part, "inst") {
                author.marks.extend(list(&inst.value, &[","]));
            }
            for name in ["orcidID", "orcidlink"] {
                for orcid in cut(&mut part, name) {
                    author.orcid = Some(orcid.value);
                }
            }
            for name in ["thanks", "fnmsep", "footnote"] {
                for note in cut(&mut part, name) {
                    if !note.value.is_empty() {
                        author.notes.push(note.value);
                    }
                }
            }
            for name in ["email"] {
                for mail in cut(&mut part, name) {
                    author.email = emails(&mail.value).into_iter().next();
                }
            }
            author.name = unstyled(&part);
            if !author.name.is_empty() {
                self.front.authors.push(author);
            }
        }
    }

    fn institutes(&mut self, value: String) {
        for (i, mut part) in list(&value, &["\\and"]).into_iter().enumerate() {
            let mut mails = Vec::new();
            for mail in cut(&mut part, "email") {
                mails.extend(emails(&mail.value));
            }
            for (name, at) in [("mailsa", 0), ("mailsb", 0)] {
                let _ = at;
                cut(&mut part, name);
            }
            let urls = cut(&mut part, "url");
            let lines = place_lines(&part);
            let index = self.front.places.len();
            self.front.places.push(Place {
                marks: vec![(i + 1).to_string()],
                fields: vec![("name", lines.join(", "))],
            });
            let mark = (i + 1).to_string();
            let here: Vec<usize> = (0..self.front.authors.len())
                .filter(|&a| {
                    let marks = &self.front.authors[a].marks;
                    marks.first() == Some(&mark) || marks.is_empty() && index == 0
                })
                .collect();
            self.share_mails(mails, &here);
            if let ([one], [url]) = (here.as_slice(), urls.as_slice()) {
                self.front.authors[*one].url = Some(address(&url.value));
            } else {
                for url in urls {
                    if let Some(place) = self.front.places.last_mut() {
                        let _ = write!(place.fields[0].1, ", {}", url.value);
                    }
                }
            }
        }
    }

    /// One address per person in order, or a list for everybody.
    fn share_mails(&mut self, mails: Vec<String>, who: &[usize]) {
        let free: Vec<usize> = who
            .iter()
            .copied()
            .filter(|&a| self.front.authors[a].email.is_none())
            .collect();
        if mails.len() == free.len() {
            for (mail, a) in mails.into_iter().zip(free) {
                self.front.authors[a].email = Some(mail);
            }
            return;
        }
        // One address for a whole institute goes to the first author there,
        // unless it has the name of another one.
        let lone = mails.len() == 1;
        for mail in mails {
            let user = mail.split('@').next().unwrap_or_default().to_lowercase();
            let named = who.iter().copied().any(|a| {
                let name = self.front.authors[a].name.to_lowercase();
                let last = name.split([' ', '~']).next_back().unwrap_or_default();
                last.len() > 2 && user.contains(last)
            });
            match free.first() {
                Some(&a) if lone && !named => self.front.authors[a].email = Some(mail),
                _ => self.front.emails.push(mail),
            }
        }
    }

    fn ieee_authors(&mut self, mut value: String) {
        cut(&mut value, "IEEEmembership");
        let thanks: Vec<String> = cut(&mut value, "thanks")
            .into_iter()
            .map(|t| t.value)
            .collect();
        let computer: Vec<String> = cut(&mut value, "IEEEcompsocitemizethanks")
            .into_iter()
            .flat_map(|t| list(&t.value, &["\\IEEEcompsocthanksitem"]))
            .collect();
        if value.contains("\\IEEEauthorblockN") {
            for block in list(&value, &["\\and"]) {
                self.ieee_block(block);
            }
        } else {
            for name in names(&value) {
                self.front.authors.push(marked_author(&name));
            }
        }
        for note in thanks.into_iter().chain(computer) {
            self.ieee_note(note);
        }
    }

    /// `\IEEEauthorblockN{names}\IEEEauthorblockA{lines}`, perhaps several.
    fn ieee_block(&mut self, mut block: String) {
        let people = cut(&mut block, "IEEEauthorblockN");
        let places = cut(&mut block, "IEEEauthorblockA");
        let first = self.front.authors.len();
        for people in &people {
            for name in names(&people.value) {
                self.front.authors.push(marked_author(&name));
            }
        }
        let here: Vec<usize> = (first..self.front.authors.len()).collect();
        let mut mails = Vec::new();
        for place in &places {
            // Each mark starts an address.
            for part in split(&place.value, &["\\IEEEauthorrefmark"]) {
                let mut at = 0;
                let marked = place.value.contains("\\IEEEauthorrefmark");
                let mark = marked.then(|| group(part, &mut at)).flatten();
                let mark = mark.map(|r| part[r].trim().to_string());
                let mut lines = Vec::new();
                for line in place_lines(&part[at..]) {
                    let found = emails(&line);
                    if found.is_empty() {
                        lines.push(line);
                    } else {
                        mails.extend(found);
                    }
                }
                let (orcids, lines): (Vec<String>, Vec<String>) =
                    lines.into_iter().partition(|l| l.contains("0000-"));
                if let ([one], [orcid]) = (here.as_slice(), orcids.as_slice()) {
                    self.front.authors[*one].orcid = Some(orcid.clone());
                }
                if lines.is_empty() {
                    continue;
                }
                let index = self.place(Place {
                    marks: mark.clone().into_iter().collect(),
                    fields: vec![("name", lines.join(", "))],
                });
                if mark.is_none() {
                    for &a in &here {
                        self.front.authors[a].places.push(index);
                    }
                }
            }
        }
        self.share_mails(mails, &here);
    }

    /// `A and B are with X (e-mail: …).`, or a remark.
    fn ieee_note(&mut self, note: String) {
        for sentence in sentences(&note) {
            let is_with = [" is with ", " are with ", " was with ", " were with "]
                .iter()
                .find_map(|w| sentence.split_once(w));
            let mails = emails(&sentence);
            // In another language it is `A. Otto und U. Kern: Institut A, Ort`.
            let is_with = is_with.or_else(|| {
                let (who, place) = sentence.split_once(": ")?;
                let low = place.to_lowercase();
                let about_work = ["contribut", "equal", "gleich", "support", "author", "autor"];
                let address = place.contains(',') && !about_work.iter().any(|w| low.contains(w));
                address.then_some((who, place))
            });
            if let Some((who, place)) = is_with {
                let who = self.named(who);
                if !who.is_empty() {
                    let end = ["(e-mail", "(email", "(E-mail", "(Email", "e-mail:", "E-mail:"]
                        .iter()
                        .filter_map(|w| place.find(w))
                        .min()
                        .unwrap_or(place.len());
                    let place = place[..end].trim().trim_start_matches("the ");
                    let place = place.trim_end_matches(['.', ',', ';', ' ']);
                    for place in place.split(", and also with ") {
                        let place = place.trim_start_matches("the ");
                        let index = self.place(Place {
                            marks: Vec::new(),
                            fields: vec![("name", unstyled(place))],
                        });
                        for &a in &who {
                            self.front.authors[a].places.push(index);
                        }
                    }
                    self.share_mails(mails, &who);
                    continue;
                }
            }
            if says_corresponding(&sentence) {
                let who = self.named(&sentence);
                if !who.is_empty() {
                    for a in who {
                        self.front.authors[a].corresponding = true;
                    }
                    continue;
                }
            }
            let dated = ["Manuscript ", "Digital Object Identifier", "Date of "];
            if dated.iter().any(|w| sentence.starts_with(w)) {
                self.front
                    .notes
                    .push(format!("a note for the old journal is left out: {sentence}"));
            } else if !sentence.is_empty() {
                self.front.thanks.push(sentence);
            }
        }
    }

    /// Authors whose family name is in `text`.
    fn named(&self, text: &str) -> Vec<usize> {
        let words: Vec<String> = text
            .split([' ', '~', ',', '\n', ';', ':', '('])
            .map(key)
            .filter(|w| !w.is_empty())
            .collect();
        (0..self.front.authors.len())
            .filter(|&a| {
                let name = &self.front.authors[a].name;
                let family = name.split_whitespace().last().map(key);
                family.is_some_and(|f| words.contains(&f))
            })
            .collect()
    }

    /// Looks up the marks when everything has been read.
    fn settle(&mut self) {
        let front = &mut self.front;
        for author in &mut front.authors {
            for mark in std::mem::take(&mut author.marks) {
                let note = |list: &[(String, String)], mark: &str| {
                    list.iter()
                        .find(|(m, _)| m == mark || m.is_empty())
                        .map(|(_, text)| text.clone())
                };
                if let Some(mark) = mark.strip_prefix("cor:") {
                    // `Corresponding author. Tel.: …` says more than the mark.
                    if let Some(text) = note(&self.corrs, mark) {
                        let bare = key(&text);
                        let known = ["correspondingauthor", "principalcorrespondingauthor"];
                        if !known.contains(&bare.as_str()) {
                            author.notes.push(text);
                        }
                    }
                } else if let Some(mark) = mark.strip_prefix("fn:") {
                    author.notes.extend(note(&self.footnotes, mark));
                } else {
                    let at = front.places.iter().position(|p| p.marks.contains(&mark));
                    author.places.extend(at);
                }
            }
        }
        // One address for everybody needs no marks.
        if front.authors.iter().all(|a| a.places.is_empty()) && front.places.len() == 1 {
            for author in &mut front.authors {
                author.places.push(0);
            }
        }
        for author in &mut front.authors {
            // The class or the exporter says it again.
            let corr = |n: &String| {
                let bare = key(n);
                bare == "correspondingauthor" || bare == "correspondence"
            };
            author.corresponding |= author.notes.iter().any(corr);
            author.notes.retain(|n| !corr(n));
        }
        if !front.codes.is_empty() {
            front.codes = vec![front.codes.join("; ")];
        }
    }
}

/// A name that may carry its marks: `Ada One\IEEEauthorrefmark{1}`.
fn marked_author(name: &str) -> Author {
    let mut name = name.to_string();
    let mut author = Author::default();
    for mark in cut(&mut name, "IEEEauthorrefmark") {
        author.marks.extend(list(&mark.value, &[","]));
    }
    // `1\textsuperscript{st} Given Name`, from the class's own template.
    if name.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
        if let Some(at) = name.find('}') {
            name.replace_range(..=at, "");
        }
    }
    for orcid in cut(&mut name, "orcidlink") {
        author.orcid = Some(orcid.value);
    }
    author.name = unstyled(&name);
    author
}

/// `A, B, and C` one by one.
fn names(text: &str) -> Vec<String> {
    let flat = text.replace('~', " ").replace(['\n', '\t'], " ");
    let flat = flat.replace("\\\\", ", ");
    let mut out: Vec<String> = Vec::new();
    for part in list(
        &flat,
        &[",", " and ", " und ", " et ", " y ", " e ", "\\and"],
    ) {
        let part = part.strip_prefix("and ").unwrap_or(&part).trim();
        // `Jr.` belongs to the name before it.
        let suffix = matches!(part, "Jr." | "Jr" | "Sr." | "II" | "III");
        match out.last_mut() {
            Some(last) if suffix => {
                let _ = write!(last, " {part}");
            }
            _ if !unstyled(part).is_empty() => out.push(part.to_string()),
            _ => {}
        }
    }
    out
}

/// The lines of an address, plain and without empty ones.
fn place_lines(text: &str) -> Vec<String> {
    split(text, &["\\\\", "\\newline"])
        .into_iter()
        .map(|l| {
            let mut l = l.to_string();
            let mut at = 0;
            if l.starts_with('[') && optional(&l, &mut at).is_some() {
                l.replace_range(..at, "");
            }
            unstyled(&l)
        })
        .map(|l| l.trim_matches([',', ';', ' ']).to_string())
        .filter(|l| !l.is_empty())
        .fold(Vec::new(), |mut lines: Vec<String>, line| {
            match lines.last_mut() {
                // Broken in the middle of a name: "School of Electrical and".
                Some(last) if [" and", " of", " for", " \\&"].iter().any(|w| last.ends_with(w)) => {
                    last.push(' ');
                    last.push_str(&line);
                }
                _ => lines.push(line),
            }
            lines
        })
}

fn line_place(value: &str) -> Place {
    Place {
        marks: Vec::new(),
        fields: vec![("name", place_lines(value).join(", "))],
    }
}

/// `\institution{…}\city{…}\country{…}`.
fn acm_place(value: &str) -> Place {
    let mut rest = value.to_string();
    let mut fields = Vec::new();
    for (command, field) in [
        ("department", "department"),
        ("institution", "name"),
        ("streetaddress", "street"),
        ("city", "city"),
        ("state", "state"),
        ("postcode", "postcode"),
        ("country", "country"),
        ("position", ""),
    ] {
        let found: Vec<String> = cut(&mut rest, command)
            .into_iter()
            .map(|f| unstyled(&f.value))
            .filter(|v| !v.is_empty() && v != "\\relax")
            .collect();
        if !found.is_empty() && !field.is_empty() {
            fields.push((field, found.join(", ")));
        }
    }
    if fields.is_empty() {
        return line_place(value);
    }
    Place {
        marks: Vec::new(),
        fields,
    }
}

/// `organization={…}, city={…}`, or a line of text.
fn elsevier_place(value: &str) -> Place {
    let mut fields: Vec<(&'static str, String)> = Vec::new();
    for part in list(value, &[","]) {
        let Some((name, text)) = part.split_once('=') else {
            continue;
        };
        let field = match name.trim() {
            "organization" => "name",
            "addressline" => "street",
            "city" => "city",
            "postcode" => "postcode",
            "state" => "state",
            "country" => "country",
            _ => continue,
        };
        let text = text.trim();
        let text = text.strip_prefix('{').unwrap_or(text);
        let text = unstyled(text.strip_suffix('}').unwrap_or(text));
        let text = text.trim_matches([',', ' ']);
        if !text.is_empty() {
            fields.push((field, text.to_string()));
        }
    }
    // The template's own empty fields, `organization={}`, are no place.
    if fields.is_empty() && !value.contains("organization=") {
        return line_place(value);
    }
    Place {
        marks: Vec::new(),
        fields,
    }
}

/// Splits a note into sentences, but not after `K.` or `Univ.` of an address:
/// the next sentence has to begin like one that IEEE notes are made of.
fn sentences(note: &str) -> Vec<String> {
    let note = note.replace('~', " ");
    let note = note.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    let mut start = 0;
    let mut from = 0;
    while let Some(at) = note[from..].find(". ").map(|p| p + from) {
        let next = &note[at + 2..];
        let begins = ["Manuscript", "This ", "The ", "Corresponding", "Digital", "Date "]
            .iter()
            .any(|w| next.starts_with(w))
            || next
                .find(" with ")
                .and_then(|p| next.get(..p))
                .is_some_and(|who| {
                    let verb = [" is", " are", " was", " were"];
                    let who = verb.iter().find_map(|v| who.strip_suffix(v));
                    // Only names: `J. Doe and K. Roe`.
                    who.is_some_and(|who| {
                        who.split(' ')
                            .all(|w| w == "and" || w.starts_with(|c: char| !c.is_lowercase()))
                    })
                });
        let initial = note[..at]
            .rsplit([' ', '.'])
            .next()
            .is_some_and(|w| w.chars().count() < 2);
        if begins && !initial {
            out.push(note[start..=at].to_string());
            start = at + 2;
        }
        from = at + 2;
    }
    out.push(note[start..].to_string());
    out.retain(|s| !s.trim().is_empty());
    out
}
