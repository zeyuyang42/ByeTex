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
    let lists = paper.body.iter().filter(|b| title(b).is_some()).count();
    let mut lists = if lists > 1 { Some((0, 0)) } else { None };
    let mut at = 0;
    while at < paper.body.len() {
        if title(&paper.body[at]).is_some() {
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

/// The words over a reference list: a heading, or a line that looks like one.
fn title(block: &Block) -> Option<&Inlines> {
    let body = match block {
        Block::Heading { body, .. } => body,
        Block::Par(line) => match line.as_slice() {
            [Inline::Strong(body) | Inline::SmallCaps(body) | Inline::Underline(body)] => body,
            [Inline::Text(t)] if t.chars().all(|c| !c.is_lowercase()) => line,
            _ => return None,
        },
        Block::Align(_, inner) => match inner.as_slice() {
            [one @ Block::Par(_)] => return title(one),
            _ => return None,
        },
        _ => return None,
    };
    names_a_list(body).then_some(body)
}

fn names_a_list(body: &Inlines) -> bool {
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

/// Whether figures of this kind are the entries of a list. `bibitem` is what
/// our own LaTeX → Typst converter writes.
fn is_entry(kind: &str) -> bool {
    let kind = kind.to_lowercase().replace(['-', '_', ' '], "");
    let stem = kind
        .trim_end_matches("entry")
        .trim_end_matches("item")
        .trim_end_matches("figure");
    matches!(
        stem,
        "bib" | "biblio" | "bibliography" | "ref" | "refs" | "reference" | "cite" | "citation"
    )
}

/// Figures with one entry each, cited by `@label`.
fn items(paper: &mut ir::Paper) {
    let mut keys: HashMap<String, ()> = HashMap::new();
    let mut body: Vec<Block> = Vec::with_capacity(paper.body.len());
    for block in std::mem::take(&mut paper.body) {
        match block {
            Block::Figure(ir::Figure {
                kind: ir::FigureKind::Other(kind),
                body: inner,
                label,
                caption,
                ..
            }) if is_entry(&kind) && (caption.is_none() || inner.is_empty()) => {
                let count = keys.len() + 1;
                let old = label.unwrap_or_else(|| format!("ref{count}"));
                let entry = Reference {
                    key: old.clone(),
                    label: None,
                    body: match caption {
                        Some(caption) => caption,
                        None => entry_text(inner),
                    },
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

/// `[@a, @b]` and `[@a, p. 3]`: the brackets come with `\cite`.
pub fn join_cites(line: &mut Inlines) {
    let is_cite =
        |i: Option<&Inline>| matches!(i, Some(Inline::Cite(c)) if c.form == ir::CiteForm::Normal);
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
        // "[@a, p. 3]"
        let note = match line.get(end + 1) {
            Some(Inline::Text(t)) => t
                .split_once(']')
                .map(|(note, _)| note.to_string())
                .filter(|n| n.starts_with(',') && is_place(n[1..].trim())),
            _ => None,
        };
        if let (Some(note), Some(Inline::Cite(cite))) = (note, line.get_mut(end)) {
            if let Some(
                item @ ir::CiteItem {
                    supplement: None, ..
                },
            ) = cite.items.last_mut()
            {
                item.supplement = Some(vec![Inline::Text(note[1..].trim().to_string())]);
                if let Some(Inline::Text(t)) = line.get_mut(end + 1) {
                    t.replace_range(..note.len(), "");
                }
            }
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

/// An entry without the label that the author printed before it.
fn entry_text(blocks: Vec<Block>) -> Inlines {
    if let [Block::List(list)] = blocks.as_slice() {
        if let [item] = list.items.as_slice() {
            return crate::lower::inline::flatten(item.body.clone());
        }
    }
    let body = crate::lower::inline::flatten(blocks);
    match labelled(&body) {
        Some((_, rest, true)) => rest,
        _ => body,
    }
}

/// Splits `[12] A. Author, …` into its label and the rest, and says whether
/// this can only be a label. Raised numbers and `(12)` may be something else.
fn labelled(body: &Inlines) -> Option<(String, Inlines, bool)> {
    // Anchors may stand before the label or in it.
    let is_anchor = |i: &Inline| matches!(i, Inline::Anchor(_));
    let mut anchors: Inlines = Vec::new();
    let mut rest: Inlines = Vec::new();
    for inline in body {
        let near = rest
            .iter()
            .all(|i| matches!(i, Inline::Text(t) if !t.contains([']', ')'])));
        match inline {
            i if is_anchor(i) && near => anchors.push(i.clone()),
            i => rest.push(i.clone()),
        }
    }
    let mut rest = crate::lower::inline::tidy(rest);
    let whole = |text: &str| -> Option<String> {
        let text = text.trim();
        let inner = text.strip_prefix('[')?.strip_suffix(']')?;
        fits(inner).then(|| inner.trim().to_string())
    };
    let (label, sure) = match rest.first_mut()? {
        Inline::Text(start) => {
            let text = start.trim_start();
            let (open, close) = if text.starts_with('(') {
                ('(', ')')
            } else {
                ('[', ']')
            };
            let (label, after) = text.strip_prefix(open)?.split_once(close)?;
            let (label, after) = (label.trim().to_string(), after.trim_start().to_string());
            let number = label.chars().all(|c| c.is_ascii_digit());
            if !fits(&label) || open == '(' && !number {
                return None;
            }
            *start = after;
            (label, open == '[')
        }
        Inline::Super(b) => {
            let label = text::plain(b).trim().to_string();
            if label.is_empty() || !label.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            rest.remove(0);
            (label, false)
        }
        Inline::Strong(b) | Inline::Emph(b) | Inline::Colored(_, b) => {
            let label = whole(&text::plain(b))?;
            rest.remove(0);
            (label, true)
        }
        _ => return None,
    };
    if let Some(Inline::Text(t)) = rest.first_mut() {
        *t = t.trim_start().to_string();
    }
    rest.retain(|i| !matches!(i, Inline::Text(t) if t.is_empty()));
    anchors.extend(rest);
    Some((label, anchors, sure))
}

fn fits(label: &str) -> bool {
    let label = label.trim();
    !label.is_empty()
        && label.chars().count() <= 24
        && label.chars().any(char::is_alphanumeric)
        && !label.contains('[')
}

/// Whether nothing but a label stands in `body`.
fn is_alone(body: &Inlines) -> bool {
    body.iter().all(|i| matches!(i, Inline::Anchor(_)))
}

/// The rows of a table that has a label in its first column and an entry in
/// its second.
fn rows(table: &ir::Table) -> Option<Vec<(String, Inlines, bool)>> {
    let row = |row: &ir::Row| {
        let [label, entry] = row.cells.as_slice() else {
            return None;
        };
        let label = crate::lower::inline::flatten(label.body.clone());
        let (label, mut anchors, sure) = labelled(&label)?;
        if !is_alone(&anchors) {
            return None;
        }
        anchors.extend(crate::lower::inline::flatten(entry.body.clone()));
        Some((label, anchors, sure))
    };
    table.rows.iter().map(row).collect()
}

/// Reads the labelled list below the heading at `at`. Where there are several,
/// `lists` holds how many came before and where the last one ended.
fn typed(paper: &mut ir::Paper, at: usize, lists: &mut Option<(usize, usize)>) {
    let end = paper.body[at + 1..]
        .iter()
        .position(|b| {
            matches!(
                b,
                Block::Heading { .. } | Block::AppendixStart | Block::Series(_)
            )
        })
        .map_or(paper.body.len(), |i| at + 1 + i);
    // Each entry with its label; `sure` when the labels stand in brackets.
    let mut entries: Vec<(String, Inlines)> = Vec::new();
    let mut sure = true;
    let mut next = at + 1;
    // The label of an entry that stands in front of it.
    let mut names: Inlines = Vec::new();
    while next < end {
        let known = entries.len();
        match &paper.body[next] {
            Block::Par(body) if body.iter().all(|i| matches!(i, Inline::Anchor(_))) => {
                names.extend(body.iter().cloned());
                next += 1;
                continue;
            }
            Block::Par(body) => {
                let lines = text::split(body, &|_| false, true);
                let lines: Vec<_> = lines.iter().filter(|l| !l.is_empty()).collect();
                let read: Vec<_> = lines.iter().filter_map(|l| labelled(l)).collect();
                if read.is_empty() || !lines.first().is_some_and(|l| labelled(l).is_some()) {
                    break;
                }
                // A line without a label goes on with the entry above it.
                for line in lines {
                    match (labelled(line), entries.last_mut()) {
                        (Some((label, body, own)), _) => {
                            sure &= own;
                            entries.push((label, body));
                        }
                        (None, Some((_, last))) => {
                            last.push(Inline::Text(" ".into()));
                            last.extend(line.iter().cloned());
                        }
                        (None, None) => return,
                    }
                }
                let alone = read.len() == 1 && is_alone(&read[0].1);
                if alone {
                    // A grid: the label in one cell, the entry in the next.
                    match (paper.body.get(next + 1), entries.last_mut()) {
                        (Some(Block::Par(body)), Some(last)) if next + 1 < end => {
                            last.1.extend(body.iter().cloned());
                            next += 1;
                        }
                        _ => return,
                    }
                }
            }
            // Packages set each entry as a grid of its own.
            Block::Table(table) => {
                let Some(read) = rows(table) else { break };
                for (label, body, own) in read {
                    sure &= own;
                    entries.push((label, body));
                }
            }
            Block::Terms(items) | Block::Pairs(items) if entries.is_empty() => {
                let mut read = Vec::new();
                for (term, body) in items {
                    let Some((label, mut anchors, own)) = labelled(term) else {
                        break;
                    };
                    if !is_alone(&anchors) {
                        break;
                    }
                    sure &= own;
                    anchors.extend(crate::lower::inline::flatten(body.clone()));
                    read.push((label, anchors));
                }
                if read.len() < items.len() {
                    break;
                }
                entries = read;
                next += 1;
                break;
            }
            Block::List(list) if list.ordered => {
                let first = list.items.first().and_then(|i| i.mark.as_deref());
                let bracket = |m: &str| m.trim_start().starts_with('[');
                let own = list.pattern.as_deref().or(first).is_some_and(bracket);
                let mut read = Vec::new();
                for (i, item) in list.items.iter().enumerate() {
                    let marked = item.mark.as_deref().and_then(|m| {
                        let digits = m.trim_matches(|c: char| !c.is_ascii_digit());
                        digits.parse::<u64>().ok()
                    });
                    let number = item.number.or(marked).unwrap_or(list.start + i as u64);
                    let mut body = crate::lower::inline::flatten(item.body.clone());
                    if let Some(label) = &item.label {
                        body.insert(0, Inline::Anchor(label.clone()));
                    }
                    read.push((number.to_string(), body));
                }
                // Another list counts from one again.
                let due = (entries.len() + 1).to_string();
                if !entries.is_empty() && read.first().is_none_or(|(n, _)| *n != due) {
                    break;
                }
                sure &= own;
                entries.extend(read);
            }
            _ => break,
        }
        if let Some((_, body)) = entries.get_mut(known) {
            body.splice(..0, names.drain(..));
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
    let missed = paper.body[next.min(end)..end]
        .iter()
        .any(|b| matches!(b, Block::Par(body) if labelled(body).is_some_and(|l| l.2)));
    if entries.is_empty() || missed {
        return;
    }
    // `(1)` before the entries, and in the text where it is no equation.
    let round = paper.body[at + 1..next]
        .iter()
        .all(|b| matches!(b, Block::Par(body) if text::plain(body).trim_start().starts_with('(')));
    let equations = paper.body.iter().any(
        |b| matches!(b, Block::Equation(eq) if eq.numbered || eq.per_row && eq.rows.iter().any(|r| r.numbered)),
    );
    let count = entries.len();
    let mut met: Vec<u64> = Vec::new();
    let (mut cited, mut raised) = (false, 0);
    text::visit(&mut paper.body[..at].to_vec(), &mut |line| {
        cited |= line.iter().any(
            |i| matches!(i, Inline::Text(t) if groups(t, &labels).iter().any(|g| g.1.is_some())),
        );
        raised += (0..line.len())
            .filter(|&i| raised_keys(line, i, &labels).is_some())
            .count();
        for inline in line.iter() {
            let Inline::Text(t) = inline else { continue };
            for (_, keys) in round_groups(t, &labels) {
                for (key, _) in keys.into_iter().flatten() {
                    let n = key.trim_start_matches("ref").parse().unwrap_or(0);
                    if !met.contains(&n) {
                        met.push(n);
                    }
                }
            }
        }
    });
    // As in Science: `(1, 2)`, counted in the order of the text.
    let in_order = met.len() >= 3
        && 3 * met.len() >= 2 * count
        && met.iter().enumerate().all(|(i, n)| *n == i as u64 + 1);
    let round = lists.is_none()
        && !equations
        && (round && !met.is_empty() || in_order && !cited && raised == 0);
    // Raised numbers cite only in papers that do not cite in brackets.
    let raised = !cited && raised > 0 && 3 * raised >= entries.len();
    // `1.` is a label only when the text cites by it.
    if !sure && !cited && !raised && !round {
        return;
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
    if let (Some(first), Some(body)) = (list.first_mut(), title(&paper.body[at])) {
        let words = text::plain(body);
        first.title = (!is_reference_word(words.trim())).then(|| body.clone());
    }
    // The class prints its own heading.
    paper.body.splice(at..next, [Block::References(list)]);
    let mut link = |line: &mut Inlines| {
        // `[#link(<r1>)[1]]`: the citation is the link.
        for inline in line.iter_mut() {
            if let Inline::Jump { label, body } = inline {
                if let ([Inline::Cite(cite)], true) = (body.as_slice(), anchors.contains(label)) {
                    *inline = Inline::Cite(cite.clone());
                    continue;
                }
                let words = text::plain(body);
                let bare = words.trim_matches(['[', ']']);
                if anchors.contains(label) && labels.contains_key(bare) {
                    *inline = Inline::Text(words);
                }
            }
        }
        if raised {
            for i in 0..line.len() {
                if let Some(keys) = raised_keys(line, i, &labels) {
                    line[i] = cite(keys);
                    if let Some(Inline::Text(before)) = i.checked_sub(1).map(|i| &mut line[i]) {
                        if !before.ends_with(char::is_whitespace) {
                            before.push(' ');
                        }
                    }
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
                match keys {
                    Some(keys) => line.push(cite(keys)),
                    None if round => {
                        line.extend(round_groups(&words, &labels).into_iter().map(
                            |(words, keys)| match keys {
                                Some(keys) => cite(keys),
                                None => Inline::Text(words),
                            },
                        ));
                    }
                    None => line.push(Inline::Text(words)),
                }
            }
        }
    };
    let Some((count, from)) = lists else {
        everywhere(paper, &mut link);
        drop_anchors(paper, &anchors);
        return;
    };
    let mut chapter: Vec<Block> = paper.body.drain(*from..at).collect();
    text::visit(&mut chapter, &mut link);
    let len = chapter.len();
    paper.body.splice(*from..*from, chapter);
    (*count, *from) = (*count + 1, *from + len + 1);
}

/// Takes the places out of a list that nothing points at any more.
fn drop_anchors(paper: &mut ir::Paper, anchors: &[String]) {
    let mut used: Vec<String> = Vec::new();
    everywhere(paper, &mut |line| {
        used.extend(line.iter().filter_map(|i| match i {
            Inline::Jump { label, .. } => Some(label.clone()),
            Inline::Ref(r) => Some(r.label.clone()),
            _ => None,
        }));
    });
    for block in &mut paper.body {
        if let Block::References(list) = block {
            for entry in list {
                entry.body.retain(
                    |i| !matches!(i, Inline::Anchor(a) if anchors.contains(a) && !used.contains(a)),
                );
            }
        }
    }
}

type Keys = Vec<(String, Option<Inlines>)>;

/// The entries that a raised `1,2` at `at` cites. In `m²` it is a power.
fn raised_keys(line: &Inlines, at: usize, labels: &HashMap<String, String>) -> Option<Keys> {
    let Inline::Super(body) = line.get(at)? else {
        return None;
    };
    let before = match line.get(at.checked_sub(1)?)? {
        Inline::Text(t) => t.trim_end(),
        Inline::Strong(_) | Inline::Emph(_) | Inline::Quoted(_) => "word",
        _ => return None,
    };
    let word = before.chars().rev().take_while(|c| c.is_alphabetic());
    let closes = before.ends_with(['.', ',', ';', ')', '”', '"', '»', '’', ':']);
    if !closes && word.count() < 3 {
        return None;
    }
    let text = text::plain(body);
    let text = text.trim().trim_start_matches('[').trim_end_matches(']');
    let found = keys(text, labels)?;
    found
        .iter()
        .all(|(_, note)| note.is_none())
        .then_some(found)
}

/// Splits text at `[1, 3–5]`; such a part comes with the keys it cites.
fn groups(text: &str, labels: &HashMap<String, String>) -> Vec<(String, Option<Keys>)> {
    let mut out: Vec<(String, Option<Keys>)> = Vec::new();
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

/// Where in a work: `p. 12`, `Ch. 3`, `Theorem 2`.
fn is_place(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "p",
        "pp",
        "s",
        "page",
        "pages",
        "seite",
        "ch",
        "chap",
        "chapter",
        "kap",
        "kapitel",
        "sec",
        "sect",
        "section",
        "abschn",
        "abschnitt",
        "§",
        "§§",
        "thm",
        "theorem",
        "satz",
        "lemma",
        "prop",
        "proposition",
        "cor",
        "corollary",
        "def",
        "definition",
        "eq",
        "eqs",
        "fig",
        "table",
        "tab",
        "vol",
        "bd",
        "no",
        "nr",
        "art",
        "f",
        "fol",
        "col",
        "chap",
        "cap",
        "pág",
        "págs",
        "n",
        "appendix",
        "app",
        "th",
        "théorème",
        "теорема",
        "с",
        "гл",
        "remark",
        "example",
    ];
    let word = text
        .split(['.', ' ', '\u{a0}', '~'])
        .next()
        .unwrap_or_default();
    let word = word.trim_end_matches(|c: char| c.is_ascii_digit());
    WORDS.contains(&word.to_lowercase().as_str()) && text.chars().any(|c| c.is_ascii_digit())
}

/// Cuts a text at citations such as `(3)` and `(1, 4–6)` behind a word. `we
/// ask (1) whether` and `Eq. (2)` are something else.
fn round_groups(text: &str, labels: &HashMap<String, String>) -> Vec<(String, Option<Keys>)> {
    const OTHER: &[&str] = &[
        "and",
        "or",
        "eq.",
        "eqs.",
        "equation",
        "equations",
        "in",
        "by",
        "from",
        "of",
        "to",
        "with",
        "step",
        "steps",
        "case",
        "cases",
        "table",
        "figure",
        "fig.",
        "rule",
        "level",
        "type",
        "class",
        "group",
        "phase",
        "stage",
        "model",
        "models",
        "constraint",
        "is",
        "are",
    ];
    let mut out: Vec<(String, Option<Keys>)> = Vec::new();
    let mut done = 0;
    let mut from = 0;
    while let Some(open) = text[from..].find('(').map(|i| i + from) {
        from = open + 1;
        let Some(close) = text[open..].find(')').map(|i| i + open) else {
            break;
        };
        let before = &text[..open];
        let word = before.split_whitespace().next_back().unwrap_or_default();
        let after = text[close + 1..].trim_start();
        let digits = text[open + 1..close]
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ',' | ' ' | '-' | '–'));
        let cites = digits
            && before.ends_with([' ', '\u{a0}'])
            && word.ends_with(|c: char| c.is_alphanumeric() || matches!(c, ')' | '”' | '%'))
            && !OTHER.contains(&word.to_lowercase().as_str())
            && !after.starts_with(['=', '(']);
        if let (true, Some(keys)) = (cites, keys(&text[open + 1..close], labels)) {
            out.push((text[done..open].to_string(), None));
            out.push((String::new(), Some(keys)));
            done = close + 1;
            from = done;
        }
    }
    if done < text.len() {
        out.push((text[done..].to_string(), None));
    }
    out
}

fn keys(inside: &str, labels: &HashMap<String, String>) -> Option<Keys> {
    let mut out: Keys = Vec::new();
    for part in inside.split([',', ';']) {
        let part = part.trim();
        if let Some(key) = labels.get(part) {
            out.push((key.clone(), None));
            continue;
        }
        if let (Some((_, note)), true) = (out.last_mut(), is_place(part)) {
            let line = note.get_or_insert_with(Vec::new);
            let gap = if line.is_empty() { "" } else { ", " };
            line.push(Inline::Text(format!("{gap}{part}")));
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
            out.push((labels.get(&n.to_string())?.clone(), None));
        }
    }
    Some(out)
}
