//! Reference lists that the author typed.

use std::collections::HashMap;

use super::{ascii, everywhere, text};
use crate::ir::{self, Block, Inline, Inlines, Reference};

/// Words over a reference list.
const HEADINGS: &[&str] = &[
    "references",
    "reference",
    "bibliography",
    "works cited",
    "literature",
    "literature cited",
    "cited literature",
    "literatur",
    "literaturverzeichnis",
    "quellen",
    "quellenverzeichnis",
    "références",
    "bibliographie",
    "références bibliographiques",
    "referencias",
    "bibliografía",
    "referencias bibliográficas",
    "bibliografia",
    "riferimenti bibliografici",
    "referências",
    "literatuur",
    "referenser",
    "referencer",
    "literature references",
    "references and notes",
    "reference list",
    "литература",
    "список литературы",
    "библиография",
    "references cited",
    "referências bibliográficas",
    "参考文献",
    "tài liệu tham khảo",
];

/// Whether a title just means `References`.
pub fn is_reference_word(title: &str) -> bool {
    HEADINGS.contains(&title.to_lowercase().as_str())
}

/// Turns labelled lists into live ones. Lists without labels stay as text.
pub fn references(paper: &mut ir::Paper) {
    items(paper);
    // By chapter, each list counts from one again.
    let lists = paper.body.iter().filter(|b| is_heading(b)).count();
    let mut lists = if lists > 1 { Some((0, 0)) } else { None };
    let mut at = 0;
    while at < paper.body.len() {
        if is_heading(&paper.body[at]) {
            match paper.body.get(at + 1) {
                // The class prints its own heading over the list.
                Some(Block::Bibliography { title: None } | Block::References(_)) => {
                    let heading = paper.body.remove(at);
                    if let (Block::Heading { body, .. }, Some(Block::Bibliography { title })) =
                        (heading, paper.body.get_mut(at))
                    {
                        *title = Some(body);
                    }
                }
                _ if paper.bib.is_empty() => typed(paper, at, &mut lists),
                _ => {}
            }
        }
        at += 1;
    }
}

fn is_heading(block: &Block) -> bool {
    let Block::Heading { body, .. } = block else {
        return false;
    };
    let words = text::plain(body).to_lowercase();
    let words = words.trim_start_matches(|c: char| !c.is_alphabetic());
    // "References for Chapter 3".
    let about = [
        " for ", " to ", " of ", " zu ", " zum ", " pour ", " du ", " del ", " к ",
    ];
    let end = about.iter().filter_map(|a| words.find(a)).min();
    let words = words[..end.unwrap_or(words.len())].trim_end_matches(|c: char| !c.is_alphabetic());
    HEADINGS.contains(&words)
}

/// Figures of the kind `bibitem`, as our own LaTeX → Typst converter writes
/// them, cited by `@label`.
fn items(paper: &mut ir::Paper) {
    let mut keys: HashMap<String, ()> = HashMap::new();
    let mut body: Vec<Block> = Vec::with_capacity(paper.body.len());
    for block in std::mem::take(&mut paper.body) {
        match block {
            Block::Figure(ir::Figure {
                kind: ir::FigureKind::Other(kind),
                body: inner,
                label,
                caption: None,
                ..
            }) if kind == "bibitem" => {
                let count = keys.len() + 1;
                let old = label.unwrap_or_else(|| format!("ref{count}"));
                let entry = Reference {
                    key: old.clone(),
                    label: None,
                    body: crate::lower::inline::flatten(inner),
                    title: None,
                };
                keys.insert(old, ());
                match body.last_mut() {
                    Some(Block::References(list)) => list.push(entry),
                    _ => body.push(Block::References(vec![entry])),
                }
            }
            other => body.push(other),
        }
    }
    paper.body = body;
    if keys.is_empty() {
        return;
    }
    everywhere(paper, &mut |line| {
        for inline in line.iter_mut() {
            if let Inline::Ref(r) = inline {
                if keys.contains_key(&r.label) {
                    let note = Some(std::mem::take(&mut r.supplement));
                    *inline = cite(vec![(
                        r.label.clone(),
                        note.filter(|n| r.custom && !n.is_empty()),
                    )]);
                }
            }
        }
        join_cites(line);
    });
}

fn cite(items: Vec<(String, Option<Inlines>)>) -> Inline {
    Inline::Cite(ir::Cite {
        items: items
            .into_iter()
            .map(|(key, supplement)| ir::CiteItem {
                key,
                supplement,
                shown: Vec::new(),
            })
            .collect(),
        form: ir::CiteForm::Normal,
    })
}

/// `[@a, @b]` around bare numbers: the brackets come with `\cite`.
fn join_cites(line: &mut Inlines) {
    let is_cite = |i: Option<&Inline>| matches!(i, Some(Inline::Cite(_)));
    let mut at = 0;
    while at < line.len() {
        let opens = matches!(&line[at], Inline::Text(t) if t.ends_with('['));
        if !opens || !is_cite(line.get(at + 1)) {
            at += 1;
            continue;
        }
        let mut end = at + 1;
        while is_cite(line.get(end + 2))
            && matches!(&line[end + 1], Inline::Text(t) if matches!(t.trim(), "," | ";" | ""))
        {
            end += 2;
        }
        if matches!(line.get(end + 1), Some(Inline::Text(t)) if t.starts_with(']')) {
            let mut all = Vec::new();
            for inline in line.drain(at + 1..=end) {
                if let Inline::Cite(mut c) = inline {
                    all.append(&mut c.items);
                }
            }
            line.insert(
                at + 1,
                Inline::Cite(ir::Cite {
                    items: all,
                    form: ir::CiteForm::Normal,
                }),
            );
            if let Some(Inline::Text(t)) = line.get_mut(at) {
                t.pop();
            }
            if let Some(Inline::Text(t)) = line.get_mut(at + 2) {
                t.remove(0);
            }
        }
        at += 2;
    }
}

/// Splits `[12] A. Author, …` into its label and the rest.
fn labelled(body: &Inlines) -> Option<(String, Inlines)> {
    // An anchor may stand before the label.
    let first = body.iter().position(|i| !matches!(i, Inline::Anchor(_)))?;
    let Inline::Text(start) = &body[first] else {
        return None;
    };
    let (label, rest) = start.trim_start().strip_prefix('[')?.split_once(']')?;
    let label = label.trim();
    let fits = !label.is_empty()
        && label.chars().count() <= 24
        && label.chars().any(char::is_alphanumeric)
        && !label.contains('[');
    if !fits {
        return None;
    }
    let mut out = body.clone();
    out[first] = Inline::Text(rest.trim_start().to_string());
    out.retain(|i| !matches!(i, Inline::Text(t) if t.is_empty()));
    Some((label.to_string(), out))
}

/// Reads the labelled list below the heading at `at`. Where there are several,
/// `lists` holds how many came before and where the last one ended.
fn typed(paper: &mut ir::Paper, at: usize, lists: &mut Option<(usize, usize)>) {
    let end = paper.body[at + 1..]
        .iter()
        .position(|b| matches!(b, Block::Heading { .. } | Block::AppendixStart))
        .map_or(paper.body.len(), |i| at + 1 + i);
    // Each entry with its label; `sure` when the labels stand in brackets.
    let mut entries: Vec<(String, Inlines)> = Vec::new();
    let mut sure = true;
    let mut next = at + 1;
    while next < end {
        match &paper.body[next] {
            Block::Par(body) => {
                let lines = text::split(body, &|_| false, true);
                let read: Vec<_> = lines.iter().filter_map(labelled).collect();
                if read.is_empty() || read.len() < lines.len() {
                    break;
                }
                let alone = read.len() == 1 && read[0].1.is_empty();
                entries.extend(read);
                if alone {
                    // A grid: the label in one cell, the entry in the next.
                    match (paper.body.get(next + 1), entries.last_mut()) {
                        (Some(Block::Par(body)), Some(last)) if next + 1 < end => {
                            last.1 = body.clone();
                            next += 1;
                        }
                        _ => return,
                    }
                }
            }
            Block::List(list) if list.ordered && entries.is_empty() => {
                sure = list.pattern.as_deref().is_some_and(|p| p.starts_with('['));
                for (i, item) in list.items.iter().enumerate() {
                    let number = item.number.unwrap_or(list.start + i as u64);
                    let mut body = crate::lower::inline::flatten(item.body.clone());
                    if let Some(label) = &item.label {
                        body.insert(0, Inline::Anchor(label.clone()));
                    }
                    entries.push((number.to_string(), body));
                }
                next += 1;
                break;
            }
            _ => break,
        }
        next += 1;
    }
    let mut labels: HashMap<String, String> = HashMap::new();
    for (label, _) in &entries {
        let list = match lists {
            Some((n @ 1.., _)) => format!("{}-", *n + 1),
            _ => String::new(),
        };
        let key = format!("ref{list}{}", ascii(label, "-_.:+"));
        if labels.insert(label.clone(), key).is_some() {
            return;
        }
    }
    // Labels further down: some entries have a shape that we cannot read.
    let missed = paper.body[next..end]
        .iter()
        .any(|b| matches!(b, Block::Par(body) if labelled(body).is_some()));
    if entries.is_empty() || missed {
        return;
    }
    if !sure {
        // `1.` is a label only when the text cites by it.
        let mut cited = false;
        text::visit(&mut paper.body[..at].to_vec(), &mut |line| {
            cited |= line.iter().any(
                |i| matches!(i, Inline::Text(t) if groups(t, &labels).iter().any(|g| g.1.is_some())),
            );
        });
        if !cited {
            return;
        }
    }

    let anchors: Vec<String> = entries
        .iter()
        .flat_map(|(_, body)| body)
        .filter_map(|i| match i {
            Inline::Anchor(name) => Some(name.clone()),
            _ => None,
        })
        .collect();
    let mut list = entries
        .into_iter()
        .enumerate()
        .map(|(i, (label, body))| Reference {
            key: labels.get(&label).cloned().unwrap_or_default(),
            label: (label != (i + 1).to_string()).then_some(label),
            body,
            title: None,
        })
        .collect::<Vec<_>>();
    if let (Some(first), Block::Heading { body, .. }) = (list.first_mut(), &paper.body[at]) {
        let words = text::plain(body);
        first.title = (!is_reference_word(words.trim())).then(|| body.clone());
    }
    // The class prints its own heading.
    paper.body.splice(at..next, [Block::References(list)]);
    let mut link = |line: &mut Inlines| {
        // `[#link(<r1>)[1]]`: the citation is the link.
        for inline in line.iter_mut() {
            if let Inline::Jump { label, body } = inline {
                let words = text::plain(body);
                let bare = words.trim_matches(['[', ']']);
                if anchors.contains(label) && labels.contains_key(bare) {
                    *inline = Inline::Text(words);
                }
            }
        }
        let mut out: Inlines = Vec::with_capacity(line.len());
        for inline in line.drain(..) {
            match (out.last_mut(), inline) {
                (Some(Inline::Text(a)), Inline::Text(b)) => a.push_str(&b),
                (_, inline) => out.push(inline),
            }
        }
        for inline in out {
            let Inline::Text(words) = inline else {
                line.push(inline);
                continue;
            };
            for (words, keys) in groups(&words, &labels) {
                line.push(match keys {
                    Some(keys) => cite(keys.into_iter().map(|k| (k, None)).collect()),
                    None => Inline::Text(words),
                });
            }
        }
    };
    let Some((count, from)) = lists else {
        everywhere(paper, &mut link);
        return;
    };
    let mut chapter: Vec<Block> = paper.body.drain(*from..at).collect();
    text::visit(&mut chapter, &mut link);
    let len = chapter.len();
    paper.body.splice(*from..*from, chapter);
    (*count, *from) = (*count + 1, *from + len + 1);
}

/// Splits text at `[1, 3–5]`; such a part comes with the keys it cites.
fn groups(text: &str, labels: &HashMap<String, String>) -> Vec<(String, Option<Vec<String>>)> {
    let mut out: Vec<(String, Option<Vec<String>>)> = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let close = rest[open..].find(']').map(|i| i + open);
        let Some(close) = close else { break };
        match keys(&rest[open + 1..close], labels) {
            Some(keys) => {
                plain.push_str(&rest[..open]);
                if !plain.is_empty() {
                    out.push((std::mem::take(&mut plain), None));
                }
                out.push((String::new(), Some(keys)));
                rest = &rest[close + 1..];
            }
            None => {
                plain.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    plain.push_str(rest);
    if !plain.is_empty() {
        out.push((plain, None));
    }
    out
}

fn keys(inside: &str, labels: &HashMap<String, String>) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for part in inside.split([',', ';']) {
        let part = part.trim();
        if let Some(key) = labels.get(part) {
            out.push(key.clone());
            continue;
        }
        let (from, to) = part.split_once(['–', '-', '—'])?;
        let (from, to) = (
            from.trim().parse::<u32>().ok()?,
            to.trim().parse::<u32>().ok()?,
        );
        if to <= from || to - from > 200 {
            return None;
        }
        for n in from..=to {
            out.push(labels.get(&n.to_string())?.clone());
        }
    }
    Some(out)
}
