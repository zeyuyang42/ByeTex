//! Reads a LaTeX paper as LaTeX would see it: inputs inlined, macros expanded, every
//! token still knowing its line. Used by `scan` and `check`.
//!
//! Deliberately shares nothing with the converter. `check` judges the converter's
//! output too, and a shared mistake would look like agreement.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use anyhow::{Context, Result};

// ── source text ──────────────────────────────────────────────────────────────

/// All of the paper's text in reading order, comments removed.
#[derive(Default)]
pub(crate) struct Source {
    pub text: String,
    pub files: Vec<String>,
    /// (byte offset, file, line) at the start of every kept line.
    starts: Vec<(usize, usize, u32)>,
    /// Inputs that do not exist, and where they were asked for.
    pub missing: Vec<(String, u32)>,
    pub dir: PathBuf,
}

impl Source {
    pub fn read(main: &Path) -> Result<Source> {
        let dir = main.parent().unwrap_or(Path::new("")).to_path_buf();
        let mut s = Source {
            dir: dir.clone(),
            ..Default::default()
        };
        let text = read_lossy(main).with_context(|| format!("reading {}", main.display()))?;
        s.add(main, &text, 0);
        Ok(s)
    }

    pub fn locate(&self, pos: u32) -> (String, u32) {
        let i = self.starts.partition_point(|s| s.0 <= pos as usize);
        match i.checked_sub(1).map(|i| self.starts[i]) {
            Some((_, f, line)) => (self.files[f].clone(), line),
            None => (String::new(), 0),
        }
    }

    fn add(&mut self, path: &Path, text: &str, depth: usize) {
        let file = self.files.len();
        let name = path.strip_prefix(&self.dir).unwrap_or(path);
        self.files.push(name.display().to_string());
        for (n, line) in text.lines().enumerate() {
            let code = strip_comment(line);
            if code.len() < line.len() && code.trim().is_empty() {
                continue; // a comment line is not a paragraph break
            }
            let mut rest = code;
            self.starts.push((self.text.len(), file, n as u32 + 1));
            while let Some((before, target, after)) = next_input(rest) {
                self.text.push_str(before);
                let found = [
                    self.dir.clone(),
                    path.parent().unwrap_or(Path::new("")).into(),
                ]
                .iter()
                .flat_map(|d| [d.join(format!("{target}.tex")), d.join(&target)])
                .find(|p| p.is_file());
                match found {
                    Some(p) if depth < 20 => {
                        if let Ok(t) = read_lossy(&p) {
                            self.add(&p, &t, depth + 1);
                        }
                    }
                    _ => self.missing.push((target, self.text.len() as u32)),
                }
                self.starts.push((self.text.len(), file, n as u32 + 1));
                rest = after;
            }
            self.text.push_str(rest);
            self.text.push('\n');
        }
    }
}

fn read_lossy(p: &Path) -> std::io::Result<String> {
    Ok(String::from_utf8_lossy(&fs::read(p)?).into_owned())
}

fn strip_comment(line: &str) -> &str {
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        match c {
            '\\' => escaped = !escaped,
            '%' if !escaped => return &line[..i],
            _ => escaped = false,
        }
    }
    line
}

/// (text before, file name, text after) of the first `\input`-like command.
fn next_input(s: &str) -> Option<(&str, String, &str)> {
    let mut from = 0;
    while let Some(at) = s[from..].find('\\').map(|i| i + from) {
        let name_len = s[at + 1..]
            .bytes()
            .take_while(u8::is_ascii_alphabetic)
            .count();
        let after = &s[at + 1 + name_len..];
        let group = |t: &str| -> Option<(String, usize)> {
            let lead = t.len() - t.trim_start().len();
            let t = t.trim_start().strip_prefix('{')?;
            let end = t.find('}')?;
            Some((t[..end].trim().to_string(), lead + end + 2))
        };
        let hit = match &s[at + 1..at + 1 + name_len] {
            "input" | "include" | "subfile" => group(after).or_else(|| {
                let t = after.strip_prefix(' ')?.trim_start();
                let n = t.find(char::is_whitespace).unwrap_or(t.len());
                (n > 0).then(|| (t[..n].to_string(), after.len() - t.len() + n))
            }),
            "import" | "subimport" => group(after).and_then(|(d, n)| {
                let (f, m) = group(&after[n..])?;
                Some((format!("{}/{f}", d.trim_end_matches('/')), n + m))
            }),
            _ => None,
        };
        if let Some((name, n)) = hit.filter(|(f, _)| !f.contains(['#', '\\']) && !f.is_empty()) {
            return Some((&s[..at], name, &after[n..]));
        }
        from = at + 1 + name_len.max(s[at + 1..].chars().next().map_or(0, char::len_utf8));
    }
    None
}

// ── tokens ───────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tok {
    Cmd(Rc<str>),
    /// A command kept from before it was redefined (`\let\old\phi`): never expanded.
    Prim(Rc<str>),
    Char(char),
    Open,
    Close,
    Sup,
    Sub,
    Dollar,
    Amp,
    Space,
    Par,
    Param(u8),
}

#[derive(Clone, Debug)]
pub(crate) struct T {
    pub tok: Tok,
    pub pos: u32,
    depth: u8,
}

impl T {
    pub fn cmd(&self) -> Option<&str> {
        match &self.tok {
            Tok::Cmd(c) | Tok::Prim(c) => Some(c),
            _ => None,
        }
    }
    pub fn is(&self, c: char) -> bool {
        self.tok == Tok::Char(c)
    }
}

const VERBATIM: &[&str] = &[
    "verbatim",
    "Verbatim",
    "lstlisting",
    "minted",
    "comment",
    "filecontents",
];

pub(crate) fn tokenize(s: &str, package: bool) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    let mut at_letter = package;
    let mut i = 0;
    while let Some(c) = s[i..].chars().next() {
        let pos = i as u32;
        i += c.len_utf8();
        let tok = match c {
            '\\' => {
                let n = s[i..]
                    .bytes()
                    .take_while(|b| b.is_ascii_alphabetic() || (at_letter && *b == b'@'))
                    .count();
                let name = if n > 0 {
                    &s[i..i + n]
                } else {
                    s[i..]
                        .chars()
                        .next()
                        .map_or("", |c| &s[i..i + c.len_utf8()])
                };
                i += name.len();
                if n > 0 {
                    i += s[i..]
                        .bytes()
                        .take_while(|b| *b == b' ' || *b == b'\t')
                        .count();
                }
                match name {
                    "makeatletter" => at_letter = true,
                    "makeatother" => at_letter = package,
                    "verb" => {
                        if let Some(d) = s[i..].chars().next() {
                            let from = i + d.len_utf8();
                            i = s[from..].find(d).map_or(i, |e| from + e + d.len_utf8());
                        }
                        continue;
                    }
                    "begin" => {
                        let env = s[i..]
                            .strip_prefix('{')
                            .and_then(|r| r.split('}').next())
                            .unwrap_or("");
                        if VERBATIM.contains(&env.trim_end_matches('*')) {
                            let end = format!("\\end{{{env}}}");
                            i = s[i..].find(&end).map_or(s.len(), |e| i + e + end.len());
                            continue;
                        }
                    }
                    _ => {}
                }
                Tok::Cmd(name.into())
            }
            '{' => Tok::Open,
            '}' => Tok::Close,
            '^' => Tok::Sup,
            '_' => Tok::Sub,
            '$' => Tok::Dollar,
            '&' => Tok::Amp,
            '#' => match s[i..].bytes().next() {
                Some(d @ b'1'..=b'9') => {
                    i += 1;
                    Tok::Param(d - b'0')
                }
                _ => continue,
            },
            '~' => Tok::Space,
            c if c.is_whitespace() => {
                let ws = &s[i - c.len_utf8()..];
                let n = ws.len() - ws.trim_start().len();
                i = i - c.len_utf8() + n;
                if ws[..n].matches('\n').count() > 1 {
                    Tok::Par
                } else {
                    Tok::Space
                }
            }
            c => Tok::Char(c),
        };
        out.push(T { tok, pos, depth: 0 });
    }
    out
}

/// Back to LaTeX, for showing to a reader.
pub(crate) fn to_tex(toks: &[T]) -> String {
    let mut s = String::new();
    for (i, t) in toks.iter().enumerate() {
        match &t.tok {
            Tok::Cmd(c) | Tok::Prim(c) => {
                s.push('\\');
                s.push_str(c);
                let next_letter = matches!(toks.get(i + 1).map(|t| &t.tok), Some(Tok::Char(c)) if c.is_alphabetic());
                if next_letter && c.ends_with(|c: char| c.is_ascii_alphabetic()) {
                    s.push(' ');
                }
            }
            Tok::Char(c) => s.push(*c),
            Tok::Open => s.push('{'),
            Tok::Close => s.push('}'),
            Tok::Sup => s.push('^'),
            Tok::Sub => s.push('_'),
            Tok::Dollar => s.push('$'),
            Tok::Amp => s.push('&'),
            Tok::Space | Tok::Par => s.push(' '),
            Tok::Param(n) => s.push_str(&format!("#{n}")),
        }
    }
    s
}

// ── reading arguments ────────────────────────────────────────────────────────

pub(crate) fn skip_space(t: &[T], i: &mut usize) {
    while matches!(t.get(*i).map(|t| &t.tok), Some(Tok::Space | Tok::Par)) {
        *i += 1;
    }
}

/// Index of the `Close` matching the `Open` at `i` (or the end).
fn close_of(t: &[T], i: usize) -> usize {
    let mut depth = 0;
    for (k, x) in t.iter().enumerate().skip(i) {
        match x.tok {
            Tok::Open => depth += 1,
            Tok::Close => {
                depth -= 1;
                if depth == 0 {
                    return k;
                }
            }
            _ => {}
        }
    }
    t.len()
}

/// A `{group}` or a single token.
pub(crate) fn arg<'a>(t: &'a [T], i: &mut usize) -> &'a [T] {
    skip_space(t, i);
    match t.get(*i).map(|t| &t.tok) {
        Some(Tok::Open) => {
            let end = close_of(t, *i);
            let inner = &t[*i + 1..end];
            *i = (end + 1).min(t.len());
            inner
        }
        Some(_) => {
            *i += 1;
            &t[*i - 1..*i]
        }
        None => &[],
    }
}

/// Only a `{group}`; a bare token is left alone.
pub(crate) fn group<'a>(t: &'a [T], i: &mut usize) -> Option<&'a [T]> {
    let mut k = *i;
    skip_space(t, &mut k);
    if t.get(k)?.tok != Tok::Open {
        return None;
    }
    *i = k;
    Some(arg(t, i))
}

/// `[optional]`, if present.
pub(crate) fn opt<'a>(t: &'a [T], i: &mut usize) -> Option<&'a [T]> {
    let mut k = *i;
    skip_space(t, &mut k);
    if !t.get(k)?.is('[') {
        return None;
    }
    let (start, mut depth) = (k + 1, 0);
    for (e, x) in t.iter().enumerate().skip(start) {
        match x.tok {
            Tok::Open => depth += 1,
            Tok::Close => depth -= 1,
            Tok::Char(']') if depth == 0 => {
                *i = e + 1;
                return Some(&t[start..e]);
            }
            _ => {}
        }
        if depth < 0 {
            break;
        }
    }
    None
}

fn star(t: &[T], i: &mut usize) {
    if t.get(*i).is_some_and(|t| t.is('*')) {
        *i += 1;
    }
}

pub(crate) fn plain(t: &[T]) -> String {
    t.iter()
        .filter_map(|t| match t.tok {
            Tok::Char(c) => Some(c),
            Tok::Sub => Some('_'),
            Tok::Space | Tok::Par => Some(' '),
            _ => None,
        })
        .collect::<String>()
        .trim()
        .to_string()
}

// ── macros ───────────────────────────────────────────────────────────────────

#[derive(Clone, Default)]
pub(crate) struct Macro {
    params: usize,
    default: Option<Vec<T>>,
    star: bool,
    pub body: Vec<T>,
    /// Defined by the paper itself rather than a style file next to it.
    pub own: bool,
    pub uses: usize,
    /// A form this reader does not follow.
    pub opaque: bool,
}

#[derive(Default)]
struct Macros {
    cmds: HashMap<Rc<str>, Macro>,
    envs: HashMap<String, (Macro, Vec<T>)>,
    flags: HashMap<String, bool>,
    /// Flags the text depends on, and where first.
    asked: Vec<(String, bool, u32)>,
}

/// What this reader looks for by name; a style file's restyling must not hide it.
const KEEP: &[&str] = &[
    "part",
    "chapter",
    "section",
    "subsection",
    "subsubsection",
    "paragraph",
    "subparagraph",
    "caption",
    "captionof",
    "cite",
    "citep",
    "citet",
    "ref",
    "eqref",
    "label",
    "footnote",
    "item",
    "title",
    "author",
    "maketitle",
    "begin",
    "end",
    "includegraphics",
    "bibliography",
    "input",
    "date",
    "text",
    "frac",
    "tag",
    "url",
    "href",
    "appendix",
    "today",
];
const KEEP_ENVS: &[&str] = &[
    "document",
    "abstract",
    "figure",
    "table",
    "tabular",
    "equation",
    "align",
    "itemize",
    "enumerate",
    "thebibliography",
];

impl Macros {
    fn define(&mut self, name: &T, m: Macro) {
        if let Some(n) = name.cmd().filter(|n| !KEEP.contains(n)) {
            self.cmds.insert(n.into(), m);
        }
    }

    /// Record every definition in `t` and return what is left.
    fn harvest(&mut self, t: Vec<T>, own: bool) -> Vec<T> {
        let mut out = Vec::with_capacity(t.len());
        let mut i = 0;
        while i < t.len() {
            let at = i;
            i += 1;
            let Some(name) = t[at].cmd() else {
                out.push(t[at].clone());
                continue;
            };
            match name {
                // What a drawing defines stays inside it.
                "begin" if PICTURES.contains(&plain(arg(&t, &mut { i })).as_str()) => {
                    let env = plain(arg(&t, &mut { i }));
                    let end = (i..t.len())
                        .find(|&k| t[k].cmd() == Some("end") && plain(arg(&t, &mut (k + 1))) == env)
                        .unwrap_or(t.len());
                    out.extend_from_slice(&t[at..end]);
                    i = end;
                }
                "newcommand"
                | "renewcommand"
                | "providecommand"
                | "DeclareRobustCommand"
                | "DeclareMathOperator" => {
                    star(&t, &mut i);
                    let target = arg(&t, &mut i);
                    let params = opt(&t, &mut i)
                        .and_then(|a| plain(a).parse().ok())
                        .unwrap_or(0);
                    let default = opt(&t, &mut i).map(<[T]>::to_vec);
                    let mut body = arg(&t, &mut i).to_vec();
                    if name == "DeclareMathOperator" {
                        let mk = |tok| T {
                            tok,
                            pos: 0,
                            depth: 0,
                        };
                        body.insert(0, mk(Tok::Open));
                        body.insert(0, mk(Tok::Cmd("operatorname".into())));
                        body.push(mk(Tok::Close));
                    }
                    if let Some(n) = target.iter().find(|t| t.cmd().is_some()) {
                        let known = n.cmd().is_some_and(|c| self.cmds.contains_key(c));
                        if !(name == "providecommand" && known) {
                            self.define(
                                n,
                                Macro {
                                    params,
                                    default,
                                    body,
                                    own,
                                    ..Default::default()
                                },
                            );
                        }
                    }
                }
                "def" | "gdef" | "edef" | "xdef" => {
                    skip_space(&t, &mut i);
                    let Some(n) = t.get(i).cloned() else { break };
                    i += 1;
                    let (mut params, mut opaque) = (0, false);
                    while let Some(x) = t.get(i).filter(|x| x.tok != Tok::Open) {
                        match x.tok {
                            Tok::Param(_) => params += 1,
                            _ => opaque = true,
                        }
                        i += 1;
                    }
                    let body = arg(&t, &mut i).to_vec();
                    self.define(
                        &n,
                        Macro {
                            params,
                            body,
                            own,
                            opaque,
                            ..Default::default()
                        },
                    );
                }
                "let" => {
                    skip_space(&t, &mut i);
                    let Some(n) = t.get(i).cloned() else { break };
                    i += 1;
                    skip_space(&t, &mut i);
                    if t.get(i).is_some_and(|x| x.is('=')) {
                        i += 1;
                        skip_space(&t, &mut i);
                    }
                    let Some(v) = t.get(i).cloned() else { break };
                    i += 1;
                    let m = match v.cmd() {
                        Some(c) if self.cmds.contains_key(c) => Macro {
                            own,
                            uses: 0,
                            ..self.cmds[c].clone()
                        },
                        Some(c) => Macro {
                            body: vec![T {
                                tok: Tok::Prim(c.into()),
                                ..v.clone()
                            }],
                            own,
                            ..Default::default()
                        },
                        None => Macro {
                            body: vec![v],
                            own,
                            ..Default::default()
                        },
                    };
                    self.define(&n, m);
                }
                "NewDocumentCommand" | "RenewDocumentCommand" | "ProvideDocumentCommand" => {
                    let target = arg(&t, &mut i);
                    let spec = plain(arg(&t, &mut i));
                    let body = arg(&t, &mut i).to_vec();
                    let params = spec.chars().filter(|c| "mo".contains(*c)).count();
                    let m = Macro {
                        params,
                        default: spec.starts_with('o').then(Vec::new),
                        opaque: spec.chars().any(|c| !"mo ".contains(c))
                            || spec.trim_start_matches('o').contains('o'),
                        body,
                        own,
                        ..Default::default()
                    };
                    if let Some(n) = target.first() {
                        self.define(n, m);
                    }
                }
                "DeclarePairedDelimiter" => {
                    let target = arg(&t, &mut i);
                    let mut body = arg(&t, &mut i).to_vec();
                    body.push(T {
                        tok: Tok::Param(1),
                        pos: 0,
                        depth: 0,
                    });
                    body.extend_from_slice(arg(&t, &mut i));
                    // The optional argument is only a size.
                    let m = Macro {
                        params: 2,
                        default: Some(vec![]),
                        star: true,
                        body,
                        own,
                        ..Default::default()
                    };
                    let shift = |x: &mut T| {
                        if x.tok == Tok::Param(1) {
                            x.tok = Tok::Param(2)
                        }
                    };
                    let mut m = m;
                    m.body.iter_mut().for_each(shift);
                    if let Some(n) = target.first() {
                        self.define(n, m);
                    }
                }
                "newenvironment" | "renewenvironment" => {
                    star(&t, &mut i);
                    let env = plain(arg(&t, &mut i));
                    let params = opt(&t, &mut i)
                        .and_then(|a| plain(a).parse().ok())
                        .unwrap_or(0);
                    let default = opt(&t, &mut i).map(<[T]>::to_vec);
                    let body = arg(&t, &mut i).to_vec();
                    let end = arg(&t, &mut i).to_vec();
                    if !KEEP_ENVS.contains(&env.as_str()) {
                        self.envs.insert(
                            env,
                            (
                                Macro {
                                    params,
                                    default,
                                    body,
                                    own,
                                    ..Default::default()
                                },
                                end,
                            ),
                        );
                    }
                }
                "newif" => {
                    if let Some(c) = t.get(i).and_then(T::cmd) {
                        self.flags.insert(c.to_string(), false);
                        i += 1;
                    }
                }
                _ => {
                    let flag = [("true", true), ("false", false)]
                        .iter()
                        .find_map(|(s, v)| Some((format!("if{}", name.strip_suffix(s)?), *v)))
                        .filter(|(f, _)| self.flags.contains_key(f));
                    match flag {
                        Some((f, v)) => {
                            self.flags.insert(f, v);
                        }
                        None => out.push(t[at].clone()),
                    }
                }
            }
        }
        out
    }

    fn expand(&mut self, t: &[T]) -> Vec<T> {
        const TOO_DEEP: u8 = 60;
        const TOO_LONG: usize = 5_000_000;
        let mut stack: Vec<T> = t.iter().rev().cloned().collect();
        let mut out = Vec::with_capacity(t.len());
        while let Some(x) = stack.pop() {
            let Tok::Cmd(name) = &x.tok else {
                out.push(x);
                continue;
            };
            if x.depth >= TOO_DEEP || out.len() > TOO_LONG || stack.len() > TOO_LONG {
                out.push(x);
                continue;
            }
            if let Some(m) = self.cmds.get_mut(name).filter(|m| !m.opaque) {
                m.uses += 1;
                let m = m.clone();
                substitute(&m, &mut stack, &x, &m.body);
                continue;
            }
            match &**name {
                "begin" | "end" => {
                    let env = peek_group(&stack);
                    match self.envs.get(&env).cloned() {
                        Some((m, end)) => {
                            pop_arg(&mut stack);
                            if &**name == "begin" {
                                substitute(&m, &mut stack, &x, &m.body);
                            } else {
                                push_body(&mut stack, &end, &x, &[]);
                            }
                        }
                        None => out.push(x),
                    }
                }
                "ifstrempty" | "ifblank" => {
                    let (a, yes, no) = (
                        pop_arg(&mut stack),
                        pop_arg(&mut stack),
                        pop_arg(&mut stack),
                    );
                    let empty = a.iter().all(|t| t.tok == Tok::Space);
                    stack.extend(if empty { yes } else { no }.into_iter().rev());
                }
                f if f == "iftrue" || f == "iffalse" || self.flags.contains_key(f) => {
                    let yes = f == "iftrue" || self.flags.get(f) == Some(&true);
                    if self.flags.contains_key(f) && !self.asked.iter().any(|a| a.0 == f) {
                        self.asked.push((f.to_string(), yes, x.pos));
                    }
                    let (then, other) = self.branches(&mut stack);
                    stack.extend(if yes { then } else { other }.into_iter().rev());
                }
                _ => out.push(x),
            }
        }
        out
    }

    /// Take the two branches of a conditional off the stack.
    fn branches(&self, stack: &mut Vec<T>) -> (Vec<T>, Vec<T>) {
        let (mut then, mut other, mut depth, mut in_else) = (vec![], vec![], 0, false);
        while let Some(x) = stack.pop() {
            match x.cmd() {
                Some("fi") if depth == 0 => break,
                Some("fi") => depth -= 1,
                Some("else") if depth == 0 => {
                    in_else = true;
                    continue;
                }
                Some(c)
                    if self.flags.contains_key(c)
                        || [
                            "if",
                            "ifx",
                            "ifnum",
                            "ifdim",
                            "ifodd",
                            "ifcase",
                            "ifmmode",
                            "iftrue",
                            "iffalse",
                            "ifdefined",
                        ]
                        .contains(&c) =>
                {
                    depth += 1
                }
                _ => {}
            }
            if in_else { &mut other } else { &mut then }.push(x);
        }
        (then, other)
    }
}

fn pop_space(stack: &mut Vec<T>) {
    while matches!(stack.last().map(|t| &t.tok), Some(Tok::Space)) {
        stack.pop();
    }
}

fn pop_arg(stack: &mut Vec<T>) -> Vec<T> {
    pop_space(stack);
    let Some(first) = stack.pop() else {
        return vec![];
    };
    if first.tok != Tok::Open {
        return vec![first];
    }
    let (mut out, mut depth) = (vec![], 1);
    while let Some(x) = stack.pop() {
        match x.tok {
            Tok::Open => depth += 1,
            Tok::Close => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            break;
        }
        out.push(x);
    }
    out
}

fn pop_opt(stack: &mut Vec<T>) -> Option<Vec<T>> {
    let start = stack.iter().rposition(|t| t.tok != Tok::Space)?;
    if !stack[start].is('[') {
        return None;
    }
    let mut depth = 0;
    for k in (0..start).rev() {
        match stack[k].tok {
            Tok::Open => depth += 1,
            Tok::Close => depth -= 1,
            Tok::Char(']') if depth == 0 => {
                let inner = stack[k + 1..start].iter().rev().cloned().collect();
                stack.truncate(k);
                return Some(inner);
            }
            _ => {}
        }
        if depth < 0 {
            break;
        }
    }
    None
}

fn peek_group(stack: &[T]) -> String {
    let mut it = stack.iter().rev().skip_while(|t| t.tok == Tok::Space);
    if it.next().map(|t| &t.tok) != Some(&Tok::Open) {
        return String::new();
    }
    it.take_while(|t| t.tok != Tok::Close)
        .filter_map(|t| {
            if let Tok::Char(c) = t.tok {
                Some(c)
            } else {
                None
            }
        })
        .collect()
}

fn substitute(m: &Macro, stack: &mut Vec<T>, call: &T, body: &[T]) {
    let mut args = Vec::with_capacity(m.params);
    if m.star && stack.last().is_some_and(|t| t.is('*')) {
        stack.pop();
    }
    for k in 0..m.params {
        args.push(match &m.default {
            Some(d) if k == 0 => pop_opt(stack).unwrap_or_else(|| d.clone()),
            _ => pop_arg(stack),
        });
    }
    push_body(stack, body, call, &args);
}

fn push_body(stack: &mut Vec<T>, body: &[T], call: &T, args: &[Vec<T>]) {
    for x in body.iter().rev() {
        match x.tok {
            Tok::Param(n) => stack.extend(
                args.get(n as usize - 1)
                    .into_iter()
                    .flatten()
                    .rev()
                    .cloned(),
            ),
            _ => stack.push(T {
                tok: x.tok.clone(),
                pos: call.pos,
                depth: call.depth + 1,
            }),
        }
    }
}

// ── the paper ────────────────────────────────────────────────────────────────

pub(crate) struct Equation {
    pub toks: Vec<T>,
    pub pos: u32,
    /// Where it closes.
    pub end: u32,
}

pub(crate) struct Heading {
    pub level: usize,
    pub title: Vec<T>,
    pub pos: u32,
}

/// A run of prose: a paragraph, caption, list item or algorithm line.
#[derive(Default)]
pub(crate) struct Block {
    pub words: Vec<(String, u32)>,
}

#[derive(Default)]
pub(crate) struct Paper {
    pub src: Source,
    pub class: Option<String>,
    pub packages: Vec<String>,
    pub macros: BTreeMap<String, Macro>,
    pub equations: Vec<Equation>,
    pub headings: Vec<Heading>,
    pub blocks: Vec<Block>,
    pub cites: Vec<(String, u32)>,
    pub graphics: Vec<(String, u32)>,
    pub numbers: Vec<(String, u32)>,
    /// (environment, where) for every environment that is not plain text.
    pub envs: Vec<(String, u32)>,
    pub bib: Vec<(String, u32)>,
    pub graphic_dirs: Vec<String>,
    /// `\newif` flags the text depends on: name, value, where first.
    pub flags: Vec<(String, bool, u32)>,
}

pub(crate) const PICTURES: &[&str] = &[
    "tikzpicture",
    "pgfpicture",
    "picture",
    "tikzcd",
    "forest",
    "pspicture",
    "axis",
];
const MATH_ENVS: &[&str] = &[
    "equation",
    "align",
    "gather",
    "multline",
    "eqnarray",
    "displaymath",
    "math",
    "flalign",
    "alignat",
    "dmath",
];
const TABLES: &[&str] = &["tabular", "tabularx", "tabulary", "longtable", "tblr"];

/// Commands whose first N arguments are settings, not content.
fn settings(cmd: &str) -> usize {
    match cmd {
        "label" | "ref" | "eqref" | "cref" | "Cref" | "autoref" | "pageref" | "nameref"
        | "vref" | "labelcref" | "vspace" | "hspace" | "bibliographystyle" | "color"
        | "textcolor" | "colorbox" | "hypersetup" | "url" | "href" | "scalebox" | "rotatebox"
        | "raisebox" | "cline" | "parbox" | "pagestyle" | "thispagestyle" | "captionsetup"
        | "tikzset" | "lstset" | "sisetup" | "nocite" | "input" | "include" | "rowcolor"
        | "cellcolor" | "columncolor" | "pagenumbering" | "pdfbookmark" | "hyperlink"
        | "hypertarget" | "bibitem" | "usepackage" | "theoremstyle" | "SetKwInput"
        | "graphicspath" | "captionof" => 1,
        "setlength" | "addtolength" | "setcounter" | "addtocounter" | "fcolorbox" | "resizebox"
        | "rule" | "multicolumn" | "multirow" | "markboth" | "fontsize" | "newtheorem"
        | "newcolumntype" | "algrenewcommand" | "algnewcommand" | "titleformat" => 2,
        "definecolor" | "addcontentsline" | "crefname" | "Crefname" => 3,
        _ => 0,
    }
}

impl Paper {
    pub fn read(main: &Path) -> Result<Paper> {
        let src = Source::read(main)?;
        let mut p = Paper::default();
        let mut m = Macros::default();
        let toks = tokenize(&src.text, false);

        let mut i = 0;
        while i < toks.len() {
            i += 1;
            match toks[i - 1].cmd() {
                Some("documentclass") => {
                    opt(&toks, &mut i);
                    p.class = Some(plain(arg(&toks, &mut i)));
                }
                Some("usepackage" | "RequirePackage") => {
                    opt(&toks, &mut i);
                    let names = plain(arg(&toks, &mut i));
                    p.packages.extend(
                        names
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty()),
                    );
                }
                _ => {}
            }
        }
        let local = p
            .class
            .iter()
            .map(|c| format!("{c}.cls"))
            .chain(p.packages.iter().map(|k| format!("{k}.sty")));
        for file in local.collect::<Vec<_>>() {
            if let Ok(text) = read_lossy(&src.dir.join(file)) {
                let code: String = text
                    .lines()
                    .map(|l| format!("{}\n", strip_comment(l)))
                    .collect();
                m.harvest(tokenize(&code, true), false);
            }
        }
        let toks = m.harvest(toks, true);

        let edge = |cmd: &str| {
            toks.windows(3)
                .position(|w| w[0].cmd() == Some(cmd) && w[1].tok == Tok::Open && w[2].is('d'))
                .filter(|i| plain(arg(&toks, &mut (i + 1))) == "document")
        };
        let start = edge("begin");
        let body = &toks[start.map_or(0, |s| s + 11)
            ..edge("end")
                .unwrap_or(toks.len())
                .max(start.map_or(0, |s| s + 11))];
        for (i, t) in toks[..start.unwrap_or(0)].iter().enumerate() {
            match t.cmd() {
                Some("title") => {
                    let mut k = i + 1;
                    opt(&toks, &mut k);
                    let title = m.expand(arg(&toks, &mut k));
                    p.walk(&title);
                    p.flush();
                }
                Some("graphicspath") => {
                    let a = arg(&toks, &mut (i + 1));
                    let mut k = 0;
                    while let Some(d) = group(a, &mut k) {
                        p.graphic_dirs.push(plain(d));
                    }
                }
                _ => {}
            }
        }
        let body = m.expand(body);
        p.walk(&body);
        p.flush();
        p.flags = m.asked;
        p.macros = m
            .cmds
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        p.src = src;
        Ok(p)
    }

    /// An equation as the author typed it, so it can be searched for.
    pub fn typed(&self, e: &Equation) -> String {
        let s = self
            .src
            .text
            .get(e.pos as usize..e.end as usize)
            .unwrap_or("");
        let s = s
            .trim_start_matches('$')
            .trim_start_matches("\\(")
            .trim_start_matches("\\[");
        let s = if s.trim().is_empty() {
            to_tex(&e.toks)
        } else {
            s.to_string()
        };
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn flush(&mut self) {
        if !self.blocks.last().is_some_and(|b| b.words.is_empty()) {
            self.blocks.push(Block::default());
        }
    }

    fn equation(&mut self, toks: &[T], pos: u32, close: Option<&T>) {
        if toks.iter().any(|t| !matches!(t.tok, Tok::Space | Tok::Par)) {
            self.equations.push(Equation {
                toks: toks.to_vec(),
                pos,
                end: close.map_or(pos, |t| t.pos),
            });
        }
    }

    fn walk(&mut self, t: &[T]) {
        let mut word = String::new();
        let mut i = 0;
        if self.blocks.is_empty() {
            self.flush();
        }
        while i < t.len() {
            let x = &t[i];
            i += 1;
            if let Tok::Char(c) = x.tok {
                if c.is_ascii_alphabetic() {
                    word.push(c.to_ascii_lowercase());
                    continue;
                }
            }
            if matches!(x.cmd(), Some("-" | "/")) {
                continue; // a hyphenation hint does not end the word
            }
            self.end_word(&mut word, x.pos);
            match &x.tok {
                Tok::Par => self.flush(),
                Tok::Dollar => {
                    let display = t.get(i).is_some_and(|n| n.tok == Tok::Dollar);
                    let start = i + display as usize;
                    let mut depth = 0;
                    let end = (start..t.len())
                        .find(|&k| {
                            match t[k].tok {
                                Tok::Open => depth += 1,
                                Tok::Close => depth -= 1,
                                _ => {}
                            }
                            depth <= 0 && t[k].tok == Tok::Dollar
                        })
                        .unwrap_or(t.len());
                    self.equation(&t[start.min(end)..end], x.pos, t.get(end));
                    i = end + 1 + display as usize;
                }
                Tok::Cmd(c) | Tok::Prim(c) => i = self.command(c, t, i, x.pos),
                _ => {}
            }
        }
        self.end_word(&mut word, t.last().map_or(0, |t| t.pos));
    }

    fn end_word(&mut self, word: &mut String, pos: u32) {
        let w = std::mem::take(word);
        if is_prose(&w) {
            if let Some(b) = self.blocks.last_mut() {
                b.words.push((w, pos));
            }
        }
    }

    /// Handle `\c` whose arguments start at `i`; returns where to go on.
    fn command(&mut self, c: &str, t: &[T], mut i: usize, pos: u32) -> usize {
        let until = |close: &str| {
            (i..t.len())
                .find(|&k| t[k].cmd() == Some(close))
                .unwrap_or(t.len())
        };
        match c {
            "[" | "(" => {
                let end = until(if c == "[" { "]" } else { ")" });
                self.equation(&t[i..end], pos, t.get(end));
                return end + 1;
            }
            "ensuremath" => {
                let a = arg(t, &mut i);
                self.equation(a, pos, None);
            }
            "begin" => return self.environment(t, i, pos),
            "end" => {
                arg(t, &mut i);
                self.flush();
            }
            "part" | "chapter" | "section" | "subsection" | "subsubsection" => {
                star(t, &mut i);
                opt(t, &mut i);
                let title = arg(t, &mut i);
                self.flush();
                let level = match c {
                    "part" => 0,
                    "chapter" | "section" => 1,
                    "subsection" => 2,
                    _ => 3,
                };
                self.headings.push(Heading {
                    level,
                    title: title.to_vec(),
                    pos,
                });
                self.walk(title);
                self.blocks.last_mut().unwrap().words.clear(); // checked as a heading
            }
            "caption" | "title" => {
                star(t, &mut i);
                opt(t, &mut i);
                let a = arg(t, &mut i);
                self.flush();
                self.walk(a);
                self.flush();
            }
            "item" | "\\" | "State" | "STATE" => self.flush(),
            "includegraphics" | "includesvg" => {
                star(t, &mut i);
                opt(t, &mut i);
                opt(t, &mut i);
                self.graphics.push((plain(arg(t, &mut i)), pos));
            }
            "bibliography" | "addbibresource" => {
                opt(t, &mut i);
                for b in plain(arg(t, &mut i)).split(',') {
                    self.bib.push((b.trim().to_string(), pos));
                }
            }
            // Accents: the letter belongs to a word this reader does not spell out.
            "'" | "\"" | "`" | "^" | "~" | "=" | "." | "u" | "v" | "H" | "c" | "k" | "r" | "b"
            | "d" | "t" => {
                arg(t, &mut i);
            }
            _ if c.to_ascii_lowercase().contains("cite")
                && !matches!(c, "nocite" | "citestyle" | "citetext") =>
            {
                star(t, &mut i);
                while opt(t, &mut i).is_some() {}
                if let Some(keys) = group(t, &mut i) {
                    for k in plain(keys)
                        .split(',')
                        .map(str::trim)
                        .filter(|k| !k.is_empty())
                    {
                        self.cites.push((k.to_string(), pos));
                    }
                }
            }
            _ => {
                for _ in 0..settings(c) {
                    while opt(t, &mut i).is_some() {}
                    arg(t, &mut i);
                }
            }
        }
        i
    }

    fn environment(&mut self, t: &[T], mut i: usize, pos: u32) -> usize {
        let name = plain(arg(t, &mut i));
        let base = name.trim_end_matches('*');
        let end = || {
            let mut depth = 0;
            for k in i..t.len() {
                let delta = match t[k].cmd() {
                    Some("begin") => 1,
                    Some("end") => -1,
                    _ => continue,
                };
                if plain(arg(t, &mut (k + 1))) == name {
                    depth += delta;
                    if depth < 0 {
                        return k;
                    }
                }
            }
            t.len()
        };
        if MATH_ENVS.contains(&base) {
            let e = end();
            if base == "alignat" {
                arg(t, &mut i);
            }
            self.equation(&t[i.min(e)..e], pos, t.get(e));
            return e;
        }
        self.envs.push((base.to_string(), pos));
        if PICTURES.contains(&base) || base == "thebibliography" {
            return end();
        }
        self.flush();
        if TABLES.contains(&base) {
            let e = end();
            opt(t, &mut i);
            if matches!(name.as_str(), "tabular*" | "tabularx" | "tabulary") {
                arg(t, &mut i);
            }
            arg(t, &mut i);
            let start = i.min(e);
            self.table_numbers(&t[start..e]);
            return start;
        }
        i
    }

    /// Decimals in table cells. Whole numbers also occur in spans and widths.
    fn table_numbers(&mut self, t: &[T]) {
        let mut i = 0;
        while i < t.len() {
            if let Some(c) = t[i].cmd() {
                let n = settings(c);
                i += 1;
                for _ in 0..n {
                    while opt(t, &mut i).is_some() {}
                    arg(t, &mut i);
                }
                continue;
            }
            let run: String = t[i..]
                .iter()
                .map_while(|t| {
                    if let Tok::Char(c) = t.tok {
                        Some(c)
                    } else {
                        None
                    }
                })
                .collect();
            let len = run.chars().count();
            let is_length = t.get(i + len).and_then(T::cmd).is_some_and(|c| {
                c.ends_with("width")
                    || c.ends_with("height")
                    || c.ends_with("skip")
                    || c.ends_with("sep")
            });
            if !is_length {
                self.numbers
                    .extend(decimals(&run).into_iter().map(|n| (n, t[i].pos)));
            }
            i += len.max(1);
        }
    }
}

/// Words worth comparing. Short ones are mostly notation, and Typst's `@tab:x` prints
/// "Table" by itself.
pub(crate) fn is_prose(word: &str) -> bool {
    word.len() >= 5
        && !matches!(
            word,
            "table"
                | "tables"
                | "figure"
                | "figures"
                | "section"
                | "sections"
                | "equation"
                | "equations"
                | "appendix"
                | "theorem"
                | "lemma"
                | "proposition"
                | "corollary"
                | "definition"
                | "remark"
                | "assumption"
                | "algorithm"
                | "chapter"
                | "example"
        )
}

/// `12.34` standing alone: not part of a version, a name or a length.
pub(crate) fn decimals(s: &str) -> Vec<String> {
    let c: Vec<char> = s.chars().collect();
    let (mut out, mut i) = (vec![], 0);
    while i < c.len() {
        if !c[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < c.len()
            && (c[i].is_ascii_digit()
                || (c[i] == '.' && c.get(i + 1).is_some_and(char::is_ascii_digit)))
        {
            i += 1;
        }
        let n: String = c[start..i].iter().collect();
        let unit: String = c[i..]
            .iter()
            .take(3)
            .take_while(|c| c.is_ascii_alphabetic())
            .collect();
        let before = start.checked_sub(1).map(|k| c[k]);
        if n.matches('.').count() == 1
            && !before.is_some_and(|b| b.is_alphanumeric() || b == '.' || b == '_')
            && !["pt", "em", "ex", "cm", "mm", "in", "bp", "fr"].contains(&unit.as_str())
        {
            out.push(n);
        }
    }
    out
}

/// Paper files that `\usepackage`-style names could refer to.
pub(crate) fn find_graphic(p: &Paper, name: &str) -> Option<PathBuf> {
    let exts = [
        "", ".pdf", ".png", ".jpg", ".jpeg", ".eps", ".svg", ".PDF", ".PNG", ".JPG", ".ps",
    ];
    let dirs: HashSet<PathBuf> = std::iter::once(p.src.dir.clone())
        .chain(p.graphic_dirs.iter().map(|d| p.src.dir.join(d)))
        .collect();
    dirs.iter()
        .flat_map(|d| exts.iter().map(move |e| d.join(format!("{name}{e}"))))
        .find(|f| f.is_file())
}
