//! `byetex check`: does this Typst still say what the LaTeX says?
//!
//! It works on any Typst, whoever wrote it, and never edits anything. What it cannot
//! read it counts as unread: never as right, never as wrong.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::Value;

use crate::maths::{self, Sig, Verdict};
use crate::tex::{decimals, is_prose, Paper};

#[derive(Serialize, Debug, Clone)]
pub struct Problem {
    /// compile, heading, text, citation, figure, table number, leaked LaTeX, or for
    /// equations: missing, symbols, script, fraction, brackets, order.
    pub kind: &'static str,
    pub file: String,
    pub line: u32,
    /// The LaTeX (or the text) this is about.
    pub latex: String,
    pub note: String,
    /// How often this exact problem occurs; the location is the first.
    pub times: usize,
}

#[derive(Serialize, Debug, Default, Clone, Copy)]
pub struct Tally {
    pub total: usize,
    pub found: usize,
}

#[derive(Serialize, Debug, Default)]
pub struct Equations {
    pub total: usize,
    pub same: usize,
    /// Not comparable: they use something `check` cannot read.
    pub unread: usize,
}

#[derive(Serialize, Debug, Default)]
pub struct Report {
    pub compiles: bool,
    pub equations: Equations,
    pub headings: Tally,
    /// Paragraphs, captions and list items whose words are all there.
    pub text: Tally,
    pub citations: Tally,
    pub figures: Tally,
    pub table_numbers: Tally,
    /// What stood in the way of reading the unread equations.
    pub unreadable: Vec<String>,
    pub problems: Vec<Problem>,
}

pub fn check(tex: &Path, typ: &Path) -> Result<Report> {
    let paper = Paper::read(tex)?;
    let out = Written::read(typ)?;
    let mut r = Report::default();
    match query(typ)? {
        Ok(elements) => {
            r.compiles = true;
            headings(&paper, &elements, &out, &mut r);
            equations(&paper, &elements, &mut r);
        }
        Err(stderr) => {
            let first = stderr
                .lines()
                .find(|l| l.starts_with("error"))
                .unwrap_or("typst failed");
            let at = stderr
                .lines()
                .find_map(|l| l.split_once("─ ").map(|x| x.1.trim()))
                .unwrap_or("");
            let mut at = at.splitn(3, ':');
            r.problems.push(Problem {
                kind: "compile",
                file: at.next().unwrap_or("").into(),
                line: at.next().and_then(|l| l.parse().ok()).unwrap_or(0),
                latex: String::new(),
                note: format!("{first} (headings and equations were not checked)"),
                times: 1,
            });
        }
    }
    text(&paper, &out, &mut r);
    citations(&paper, &out, &mut r);
    figures(&paper, &out, &mut r);
    table_numbers(&paper, &out, &mut r);
    // `\GB` only escapes a G; a leak is a command the paper itself uses.
    for l in out
        .leaks
        .into_iter()
        .filter(|l| paper.src.text.contains(&l.latex))
    {
        match r
            .problems
            .iter_mut()
            .find(|p| p.kind == l.kind && p.latex == l.latex)
        {
            Some(p) => p.times += 1,
            None => r.problems.push(l),
        }
    }
    Ok(r)
}

fn problem(p: &Paper, kind: &'static str, pos: u32, latex: String, note: String) -> Problem {
    let (file, line) = p.src.locate(pos);
    Problem {
        kind,
        file,
        line,
        latex,
        note,
        times: 1,
    }
}

// ── the Typst side ───────────────────────────────────────────────────────────

/// Every heading and equation of the finished document, after its functions have run.
fn query(typ: &Path) -> Result<std::result::Result<Vec<Value>, String>> {
    let dir = typ
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let out = Command::new("typst")
        .current_dir(dir)
        .arg("query")
        .arg(typ.file_name().context("not a file")?)
        .arg("selector(heading).or(math.equation)")
        .output()
        .context("running `typst` (is it installed?)")?;
    if !out.status.success() {
        return Ok(Err(String::from_utf8_lossy(&out.stderr).into_owned()));
    }
    Ok(Ok(
        serde_json::from_slice(&out.stdout).context("reading typst's answer")?
    ))
}

/// The Typst source, split into what the checks need.
#[derive(Default)]
struct Written {
    code: String,
    words: Vec<String>,
    leaks: Vec<Problem>,
}

impl Written {
    fn read(typ: &Path) -> Result<Written> {
        let mut w = Written::default();
        let mut queue: Vec<PathBuf> = vec![typ.to_path_buf()];
        let mut seen = HashSet::new();
        while let Some(f) = queue.pop() {
            if !seen.insert(f.clone()) {
                continue;
            }
            let text = match fs::read_to_string(&f) {
                Ok(t) => t,
                Err(e) if f == typ => {
                    return Err(e).with_context(|| format!("reading {}", f.display()))
                }
                Err(_) => continue,
            };
            let name = f
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let from = w.code.len();
            w.scan(&text, &name);
            let dir = f.parent().unwrap_or(Path::new(""));
            let more: Vec<_> = w.code[from..]
                .split('"')
                .filter(|s| s.ends_with(".typ"))
                .map(|s| dir.join(s))
                .collect();
            queue.extend(more);
        }
        Ok(w)
    }

    fn scan(&mut self, text: &str, file: &str) {
        let c: Vec<char> = text.chars().collect();
        let (mut i, mut line, mut in_str, mut in_math) = (0, 1, false, false);
        let mut word = String::new();
        while i < c.len() {
            let start = i;
            let next = c.get(i + 1).copied().unwrap_or(' ');
            let run = |from: usize, ok: fn(&char) -> bool| {
                c[from.min(c.len())..].iter().take_while(|c| ok(c)).count()
            };
            match c[i] {
                '\\' => {
                    let double = next == '\\';
                    let from = i + 1 + double as usize;
                    let n = run(from, char::is_ascii_alphabetic);
                    // `"\n"` is an escape, not a command.
                    if n >= 2 && (double || !in_str) {
                        let cmd: String = c[from..from + n].iter().collect();
                        self.leaks.push(Problem {
                            kind: "leaked LaTeX",
                            file: file.into(),
                            line,
                            latex: format!("\\{cmd}"),
                            note: "a LaTeX command left in the Typst".into(),
                            times: 1,
                        });
                        i = from + n;
                    } else {
                        i += 2;
                    }
                }
                '"' => {
                    in_str = !in_str;
                    i += 1;
                }
                '/' if !in_str && next == '/' && (i == 0 || c[i - 1] != ':') => {
                    i += run(i, |c| *c != '\n');
                    self.end_word(&mut word);
                    continue;
                }
                '/' if !in_str && next == '*' => {
                    i += 2;
                    while i < c.len() && !(c[i - 1] == '*' && c[i] == '/') {
                        line += (c[i] == '\n') as u32;
                        i += 1;
                    }
                    i += 1;
                    continue;
                }
                '`' if !in_str => {
                    let ticks = run(i, |c| *c == '`');
                    i += ticks;
                    if ticks != 2 {
                        while i < c.len() && run(i, |c| *c == '`') < ticks {
                            line += (c[i] == '\n') as u32;
                            i += 1;
                        }
                        i += ticks;
                    }
                }
                '$' if !in_str => {
                    in_math = !in_math;
                    i += 1;
                }
                '#' if !in_str && next.is_alphabetic() => {
                    i += 1 + run(i + 1, |c| {
                        c.is_alphanumeric() || matches!(c, '_' | '-' | '.')
                    });
                }
                '@' | '<' if !in_str && next.is_alphanumeric() => {
                    i += 1 + run(i + 1, |c| {
                        c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.' | '/' | '>' | '+')
                    });
                }
                x => {
                    line += (x == '\n') as u32;
                    i += 1;
                    if x.is_ascii_alphabetic() && !in_math {
                        word.push(x.to_ascii_lowercase());
                        self.code.push(x);
                        continue;
                    }
                }
            }
            self.end_word(&mut word);
            self.code.extend(&c[start..i.min(c.len())]);
        }
        self.end_word(&mut word);
        self.code.push('\n');
    }

    fn end_word(&mut self, word: &mut String) {
        let w = std::mem::take(word);
        if is_prose(&w) {
            self.words.push(w);
        }
    }
}

// ── the checks ───────────────────────────────────────────────────────────────

fn letters(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// The words of a heading as Typst shows them, without its equations.
fn shown(v: &Value, out: &mut String) {
    match v {
        Value::Array(a) => a.iter().for_each(|x| shown(x, out)),
        Value::String(s) => out.push_str(s),
        Value::Object(o) if o.get("func").and_then(Value::as_str) != Some("equation") => {
            ["text", "body", "child", "children"]
                .iter()
                .filter_map(|k| o.get(*k))
                .for_each(|x| shown(x, out));
        }
        _ => {}
    }
}

fn headings(p: &Paper, elements: &[Value], out: &Written, r: &mut Report) {
    let have: HashSet<String> = elements
        .iter()
        .filter(|e| e["func"] == "heading")
        .map(|e| {
            let mut s = String::new();
            shown(&e["body"], &mut s);
            letters(&s)
        })
        .collect();
    let source = letters(&out.code);
    for h in &p.headings {
        let title = heading_text(&h.title);
        let want = letters(&title);
        if want.is_empty() {
            continue;
        }
        r.headings.total += 1;
        if have.contains(&want) || (want.len() > 8 && source.contains(&want)) {
            r.headings.found += 1;
        } else {
            r.problems.push(problem(
                p,
                "heading",
                h.pos,
                title,
                "no such heading".into(),
            ));
        }
    }
}

/// A title without its equations, labels and commands.
pub(crate) fn heading_text(t: &[crate::tex::T]) -> String {
    use crate::tex::{arg, opt, Tok};
    let (mut s, mut i, mut math) = (String::new(), 0, false);
    while i < t.len() {
        i += 1;
        match &t[i - 1].tok {
            Tok::Dollar => math = !math,
            _ if math => {}
            Tok::Char(c) => s.push(*c),
            Tok::Space | Tok::Par => s.push(' '),
            Tok::Cmd(c) if &**c == "texorpdfstring" => {
                let shown = heading_text(arg(t, &mut i));
                s.push_str(&shown);
                arg(t, &mut i);
            }
            Tok::Cmd(c)
                if matches!(&**c, "label" | "vspace" | "hspace" | "ref" | "footnote")
                    || c.contains("cite") =>
            {
                opt(t, &mut i);
                arg(t, &mut i);
            }
            _ => {}
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn equations(p: &Paper, elements: &[Value], r: &mut Report) {
    let have: Vec<Sig> = elements
        .iter()
        .filter(|e| e["func"] == "equation")
        .map(|e| maths::from_typst(&e["body"]))
        .filter(|s| !s.is_empty() || !s.unknown.is_empty())
        .collect();
    let (at, want): (Vec<usize>, Vec<Sig>) = p
        .equations
        .iter()
        .map(|e| maths::from_latex(&e.toks))
        .enumerate()
        .filter(|(_, s)| !s.is_empty() || !s.unknown.is_empty())
        .unzip();
    let mut unreadable = BTreeSet::new();
    let mut seen: HashMap<(String, String), usize> = HashMap::new();
    for ((i, w), v) in at.into_iter().zip(&want).zip(maths::pair(&want, &have)) {
        let same = matches!(v, Verdict::Same);
        if !w.has_letters() && w.unknown.is_empty() {
            continue; // `$100$` or `$\to$` may be plain text now
        }
        r.equations.total += 1;
        if same && w.unknown.is_empty() {
            r.equations.same += 1;
            continue;
        }
        let theirs = match &v {
            Verdict::Differs(_, Some(j)) => Some(&have[*j]),
            _ => None,
        };
        let unknown: Vec<&String> = w
            .unknown
            .iter()
            .chain(theirs.iter().flat_map(|s| &s.unknown))
            .collect();
        if !unknown.is_empty() {
            r.equations.unread += 1;
            unreadable.extend(unknown.into_iter().cloned());
            continue;
        }
        let (kind, note) = match v {
            Verdict::Differs((kind, note), _) => (
                kind,
                format!(
                    "{note}. Typst shows: {}",
                    clip(&theirs.map(Sig::show).unwrap_or_default(), 120)
                ),
            ),
            _ => ("missing", "not found in the Typst".to_string()),
        };
        let e = &p.equations[i];
        let tex = clip(&p.typed(e), 160);
        match seen.get(&(tex.clone(), note.clone())) {
            Some(&k) => r.problems[k].times += 1,
            None => {
                seen.insert((tex.clone(), note.clone()), r.problems.len());
                r.problems.push(problem(p, kind, e.pos, tex, note));
            }
        }
    }
    r.unreadable = unreadable.into_iter().collect();
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    s.chars().take(max - 1).chain(['…']).collect()
}

/// Prose is compared by neighbouring long words, so a reworded or dropped stretch
/// shows and markup does not.
fn text(p: &Paper, out: &Written, r: &mut Report) {
    const GAP: usize = 3;
    let single: HashSet<&str> = out.words.iter().map(String::as_str).collect();
    // Counted, so a phrase the paper repeats must be repeated.
    let mut pairs: HashMap<(&str, &str), usize> = HashMap::new();
    for w in out.words.windows(2) {
        *pairs.entry((&w[0], &w[1])).or_insert(0) += 1;
    }
    for b in p.blocks.iter().filter(|b| !b.words.is_empty()) {
        r.text.total += 1;
        let w: Vec<&str> = b.words.iter().map(|w| w.0.as_str()).collect();
        let mut there = vec![w.len() == 1 && single.contains(w[0]); w.len()];
        for k in 1..w.len() {
            if let Some(n) = pairs.get_mut(&(w[k - 1], w[k])).filter(|n| **n > 0) {
                *n -= 1;
                there[k - 1] = true;
                there[k] = true;
            }
        }
        let (mut i, mut ok) = (0, true);
        while i < w.len() {
            let n = (i..w.len()).take_while(|&k| !there[k]).count();
            // Short runs come from line-by-line layouts; only absent words count there.
            let absent = w[i..i + n].iter().filter(|x| !single.contains(*x)).count();
            if n >= GAP || absent >= 2 {
                ok = false;
                r.problems.push(problem(
                    p,
                    "text",
                    b.words[i].1,
                    clip(&w[i..i + n].join(" … "), 120),
                    format!("{n} words in a row not found"),
                ));
            }
            i += n.max(1);
        }
        r.text.found += ok as usize;
    }
}

fn cited(code: &str, key: &str) -> bool {
    code.match_indices(key).any(|(i, _)| {
        let before = code[..i].chars().next_back();
        let mut after = code[i + key.len()..].chars();
        let (a, b) = (after.next().unwrap_or(' '), after.next().unwrap_or(' '));
        matches!(before, Some('@' | '<' | '"'))
            && !(a.is_alphanumeric() || matches!(a, '_' | '-' | ':'))
            && !(a == '.' && b.is_alphanumeric())
    })
}

fn citations(p: &Paper, out: &Written, r: &mut Report) {
    let mut seen = HashSet::new();
    for (key, pos) in p.cites.iter().filter(|(k, _)| seen.insert(k.clone())) {
        r.citations.total += 1;
        // Typst labels allow fewer characters, so `Lia+25` may have become `Lia-25`.
        let legal = |c: char| c.is_alphanumeric() || "_-:.".contains(c);
        let found = cited(&out.code, key)
            || ["-", "_", ""]
                .iter()
                .any(|r| cited(&out.code, &key.replace(|c| !legal(c), r)));
        if found {
            r.citations.found += 1;
        } else {
            r.problems.push(problem(
                p,
                "citation",
                *pos,
                key.clone(),
                "never cited in the Typst".into(),
            ));
        }
    }
}

fn stem(path: &str) -> &str {
    let name = path.trim().rsplit('/').next().unwrap_or("");
    match name.rsplit_once('.') {
        Some((s, e))
            if (2..=4).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphabetic()) =>
        {
            s
        }
        _ => name,
    }
}

fn figures(p: &Paper, out: &Written, r: &mut Report) {
    let have: HashSet<&str> = out.code.split('"').map(stem).collect();
    let mut seen = HashSet::new();
    for (g, pos) in p
        .graphics
        .iter()
        .filter(|(g, _)| seen.insert(stem(g).to_string()))
    {
        r.figures.total += 1;
        if have.contains(stem(g)) {
            r.figures.found += 1;
        } else {
            r.problems.push(problem(
                p,
                "figure",
                *pos,
                g.clone(),
                "this picture is not used".into(),
            ));
        }
    }
}

fn table_numbers(p: &Paper, out: &Written, r: &mut Report) {
    let mut have: HashMap<String, usize> = HashMap::new();
    for n in decimals(&out.code) {
        *have.entry(n).or_insert(0) += 1;
    }
    for (n, pos) in &p.numbers {
        r.table_numbers.total += 1;
        match have.get_mut(n).filter(|k| **k > 0) {
            Some(k) => {
                *k -= 1;
                r.table_numbers.found += 1;
            }
            None => r.problems.push(problem(
                p,
                "table number",
                *pos,
                n.clone(),
                "not in the Typst this often".into(),
            )),
        }
    }
}
