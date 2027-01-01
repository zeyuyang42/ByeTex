//! Title-page pieces that many classes share.

use crate::ir::{Affiliation, Author, Inline, Inlines, Paper};
use crate::journals::Journal;
use crate::lower::front::words as names;
use crate::lower::front::{text, words};
use crate::write::Writer;

/// Without colours, and without bold type around everything: how titles look
/// is up to the class, and in capitals a colour's name is unknown.
pub fn plain(body: &[Inline]) -> Inlines {
    let body = uncolored(body);
    let blank = |i: &Inline| match i {
        Inline::Text(t) => t.trim().is_empty(),
        Inline::Break | Inline::NoBreakSpace => true,
        _ => false,
    };
    let bold = |i: &Inline| matches!(i, Inline::Strong(_));
    if !body.iter().any(bold) || !body.iter().all(|i| bold(i) || blank(i)) {
        return body;
    }
    let mut out = Vec::new();
    for inline in body {
        match inline {
            Inline::Strong(inner) => out.extend(inner),
            other => out.push(other),
        }
    }
    out
}

/// A line without the template's colours.
pub fn uncolored(body: &[Inline]) -> Inlines {
    let mut out = Vec::new();
    for inline in body {
        match inline {
            Inline::Colored(_, inner) | Inline::Highlight(_, inner) => {
                out.extend(uncolored(inner));
            }
            Inline::Strong(inner) => out.push(Inline::Strong(uncolored(inner))),
            Inline::Emph(inner) => out.push(Inline::Emph(uncolored(inner))),
            Inline::SmallCaps(inner) => out.push(Inline::SmallCaps(uncolored(inner))),
            other => out.push(other.clone()),
        }
    }
    out
}

/// Title with the subtitle after a colon.
pub fn title(w: &mut Writer) -> String {
    let front = &w.paper.front;
    let title = w.inlines(&plain(&front.title));
    let subtitle = w.inlines(&plain(&front.subtitle));
    let title = match (title.is_empty(), subtitle.is_empty()) {
        (_, true) => title,
        (true, false) => subtitle,
        _ if title.ends_with([':', '?', '!', '.']) => format!("{title} {subtitle}"),
        _ => format!("{title}: {subtitle}"),
    };
    let title = w.keep_case(title);
    // A title of its own, and not the second half of this one.
    // These classes break at a second line of the title; it is told instead.
    let one_line = ["israel", "quantum", "smf", "philosophers-imprint"].contains(&w.journal.id);
    match translated(w).filter(|_| !one_line) {
        Some(other) if !title.is_empty() => format!("{title} \\\\ {{\\large {other}}}"),
        _ => title,
    }
}

/// The title in the second language of the paper.
pub fn translated(w: &mut Writer) -> Option<String> {
    let line = plain(&w.paper.front.translated);
    let line = w.inlines(&line);
    (!line.is_empty()).then(|| w.keep_case(line))
}

/// What `\subtitle` prints: the subtitle, and below it the title in the second
/// language.
pub fn below_title(w: &mut Writer, subtitle: String) -> String {
    match translated(w) {
        Some(other) if subtitle.is_empty() => other,
        Some(other) => format!("{subtitle} \\\\ {other}"),
        None => subtitle,
    }
}

/// Most classes have the subtitle in the title, and many lose a `\footnote`
/// there or among the keywords, or stop at it: these notes go with those of
/// the title.
pub fn stray_notes(paper: &Paper, journal: &Journal) -> Option<Paper> {
    if matches!(journal.class, "acmart" | "llncs") {
        return None;
    }
    let (subtitle, mut notes) = super::acm::without_notes(paper.front.subtitle.clone());
    let mut keywords = Vec::new();
    for keyword in &paper.front.keywords {
        let (keyword, own) = super::acm::without_notes(keyword.clone());
        keywords.push(keyword);
        notes.extend(own);
    }
    if notes.is_empty() {
        return None;
    }
    let mut paper = paper.clone();
    paper.front.subtitle = subtitle;
    paper.front.keywords = keywords;
    let notes = notes.into_iter().map(crate::lower::inline::flatten);
    paper.front.thanks.extend(notes);
    Some(paper)
}

/// Dates, version lines and numbers that this class did not print, in a note
/// on its first page.
pub fn with_told(paper: &Paper, told: &[String]) -> Option<(Paper, Vec<String>)> {
    let about = |l: &&String| words::is_about_version(l) && !has_page(l);
    let lines: Vec<String> = told.iter().filter(about).cloned().collect();
    if lines.is_empty() {
        return None;
    }
    // `March 9, 2026` beside `Date: 09 March 2026`
    let words = |l: &str| -> Vec<String> {
        let split = l.to_lowercase();
        let split = split.split(|c: char| !c.is_alphanumeric());
        let bare = split.map(|w| w.trim_start_matches('0').to_string());
        bare.filter(|w| !w.is_empty()).collect()
    };
    let said_by = |at: usize, line: &String| {
        let own = words(line);
        lines.iter().enumerate().any(|(n, other)| {
            let other = words(other);
            own.iter().all(|w| other.contains(w)) && (other.len(), at) > (own.len(), n)
        })
    };
    // `(Received 3 June 2025)` needs no brackets in a note.
    let bare = |l: &String| {
        let inner = l.strip_prefix('(').and_then(|l| l.strip_suffix(')'));
        inner
            .filter(|l| !l.contains(['(', ')']))
            .unwrap_or(l)
            .to_string()
    };
    let ended = |l: String| match l.ends_with(['.', '!', '?', ')']) || lines.len() == 1 {
        true => l,
        false => format!("{l}."),
    };
    let note = lines
        .iter()
        .enumerate()
        .filter(|(at, line)| !said_by(*at, line))
        .map(|(_, line)| ended(bare(line)))
        .collect::<Vec<_>>()
        .join(" ");
    let mut paper = paper.clone();
    let note = with_links(note, &paper.printed.links);
    paper.front.thanks.push(note);
    crate::lower::front::labelled(&mut paper.front.thanks);
    Some((paper, lines))
}

/// `draft 4, 2026-07-30 1/3` runs through all pages with their numbers.
fn has_page(line: &str) -> bool {
    line.trim_end()
        .rsplit_once(' ')
        .is_some_and(|(before, last)| {
            let of = last.strip_prefix("1/").unwrap_or_default();
            let page = !of.is_empty() && of.len() <= 3 && of.chars().all(|c| c.is_ascii_digit());
            page && before.contains(|c: char| c.is_ascii_digit())
        })
}

/// A text with the links that the pages have on its words.
fn with_links(text: String, links: &[(String, String)]) -> Inlines {
    let found = links.iter().find_map(|(words, url)| {
        let at = text.find(words.as_str()).filter(|_| words.len() > 3)?;
        Some((at, words, url))
    });
    let Some((at, words, url)) = found else {
        return vec![Inline::Text(text)];
    };
    vec![
        Inline::Text(text[..at].to_string()),
        Inline::Link {
            url: url.clone(),
            body: vec![Inline::Text(words.clone())],
        },
        Inline::Text(text[at + words.len()..].to_string()),
    ]
}

/// A running title of at most `max` characters, `None` when the full one fits.
pub fn short_title(w: &mut Writer, max: usize) -> Option<String> {
    // The author's own
    let front = &w.paper.front;
    let own = front.asides.iter().find_map(|l| words::running(l));
    let own = own.or(front.running.as_deref());
    if let Some(own) = own.filter(|t| t.chars().count() <= max.max(60)) {
        let own = w.text(own);
        return Some(w.keep_case(own));
    }
    let mut plain = String::new();
    words(&with_indices(&w.paper.front.title), &mut plain);
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    // Capitals are about a third wider, and this class has one narrow line.
    let large = plain.chars().filter(|c| c.is_uppercase()).count();
    let max = match large * 2 > plain.chars().count() && w.journal.class == "llncs" {
        true => max * 3 / 4,
        false => max,
    };
    if plain.chars().count() <= max {
        // acmart keeps the subtitle out of the running head.
        let mut sub = String::new();
        words(&w.paper.front.subtitle, &mut sub);
        let whole = plain.chars().count() + 2 + sub.trim().chars().count();
        if !w.paper.front.translated.is_empty() && w.journal.class != "acmart" {
            // The class would take both titles.
            let sub = sub.split_whitespace().collect::<Vec<_>>().join(" ");
            let own = match sub.is_empty() || whole > max {
                true => plain,
                false => format!("{}: {sub}", plain.trim_end_matches(':')),
            };
            let own = w.text(&own);
            return Some(w.keep_case(own));
        }
        if sub.trim().is_empty() || whole <= max || w.journal.class == "acmart" {
            return None;
        }
        let head = w.text(plain.trim_end_matches(':'));
        return Some(w.keep_case(head));
    }
    if let Some((head, _)) = plain.split_once(": ") {
        // `Erratum to: …`
        let open = [" to", " on", " of", " zu", " à", " a"]
            .iter()
            .any(|w| head.ends_with(w));
        if head.contains(' ') && !open && head.chars().count() <= max {
            let head = w.text(head);
            return Some(w.keep_case(head));
        }
    }
    // `Shrinkage in multi-site trials` can end before `in`.
    const JOINTS: &[&str] = &[
        "for", "in", "with", "under", "from", "on", "by", "via", "using", "through", "at",
        "between", "after", "against", "without", "during", "within", "für", "nach", "ohne", "im",
        "mit", "bei", "unter", "von", "auf", "zur", "zum", "durch", "pour", "dans", "avec", "sur",
        "sous", "par", "para", "con", "en", "per", "nel", "nella",
    ];
    let list: Vec<&str> = plain.split(' ').collect();
    // Before `and` it would say something else: `after « est »` for `after
    // « est » and « pas »`.
    {
        let joints = JOINTS;
        for (i, word) in list.iter().enumerate().rev().filter(|(i, _)| *i >= 2) {
            let head = list[..i].join(" ");
            let whole = !head.ends_with([',', ':', ';', '-', '–', '—']);
            // `Learning` alone says too little.
            let len = head.chars().count();
            if joints.contains(word) && whole && len <= max && len * 5 >= max * 2 {
                let head = w.text(&head);
                return Some(w.keep_case(head));
            }
        }
    }
    let mut short = String::new();
    for word in plain.split(' ') {
        if short.chars().count() + word.chars().count() > max {
            break;
        }
        if !short.is_empty() {
            short.push(' ');
        }
        short.push_str(word);
    }
    if short.is_empty() {
        // Languages without spaces.
        short = plain.chars().take(max / 2).collect();
    }
    let short = w.text(short.trim_end_matches([',', ':', ';']));
    Some(format!("{}\\ldots", w.keep_case(short)))
}

/// The bare text of a line.
pub fn text_of(line: &Inlines) -> String {
    let mut out = String::new();
    words(line, &mut out);
    // Arrows between concepts are formulas in some templates.
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Everything in italics in a line.
pub fn emphasised(line: &Inlines, out: &mut String) {
    for inline in line {
        match inline {
            Inline::Emph(b) => {
                words(b, out);
                out.push(';');
            }
            Inline::Strong(b) | Inline::Colored(_, b) => emphasised(b, out),
            _ => {}
        }
    }
}

/// `Ta₂O₅`: the figures of a formula stay in a line that is only text.
fn with_indices(body: &Inlines) -> Inlines {
    let low = |t: &str| -> Option<String> {
        let digit = |c: char| c.to_digit(10).and_then(|d| char::from_u32(0x2080 + d));
        t.chars().map(digit).collect()
    };
    let text = |b: &Inlines| match b.as_slice() {
        [Inline::Text(t)] => Some(t.trim().to_string()),
        _ => None,
    };
    let mut out = Inlines::new();
    for inline in body {
        out.push(match inline {
            Inline::Sub(b) => match text(b).as_deref().and_then(low) {
                Some(t) => Inline::Text(t),
                None => inline.clone(),
            },
            Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b) => {
                Inline::Strong(with_indices(b))
            }
            other => other.clone(),
        });
    }
    out
}

fn words(body: &Inlines, out: &mut String) {
    for inline in body {
        match inline {
            Inline::Text(t) | Inline::Code(t) => out.push_str(t),
            Inline::Break | Inline::NoBreakSpace => out.push(' '),
            Inline::Math(math) if math.contains("arrow") => out.push('→'),
            Inline::Strong(b)
            | Inline::Emph(b)
            | Inline::SmallCaps(b)
            | Inline::Underline(b)
            | Inline::Overline(b)
            | Inline::Turned(_, b)
            | Inline::Quoted(b)
            | Inline::Colored(_, b)
            | Inline::Link { body: b, .. } => words(b, out),
            _ => {}
        }
    }
}

/// Given names and family name.
pub fn split_name(name: &str) -> (String, String) {
    const PARTICLES: &[&str] = &[
        "van", "von", "de", "der", "den", "del", "della", "di", "da", "dos", "du", "la", "le",
        "ten", "ter", "zu", "bin", "al", "el", "af", "av", "ould", "ibn", "Van", "Von", "De",
        "Del", "Della", "Di", "La", "El", "Al", "Ó", "Ní", "Mac", "'t", "‘t", "’t", "op", "Du",
        "Le", "Den", "Der", "Ten", "Ter", "Dos", "Da", "St.", "Lo", "DE", "LA", "VAN", "VON",
        "DER", "DEL", "DELLA", "DI", "DA", "DU", "LE", "DEN", "DOS", "EL", "LO", "Ben", "ben",
        "BEN", "Bin", "BIN", "Ibn", "Bint", "bint", "Abu", "abu", "Abou", "Aït", "Ait", "Ould",
        "Bou", "Dalla", "dalla", "Dal", "dal", "Dalle", "Degli", "degli", "Dei", "dei", "das",
        "Das", "do", "Do", "las", "los", "Las", "Los", "vom", "zum", "zur", "te", "Te", "Nic", "O",
        "Sidi", "ul", "ur", "Mc",
    ];
    if names::is_group(name) {
        return (String::new(), name.trim().into());
    }
    let name = names::without_title(name);
    // `沈 若溪` has the family in front.
    if name.chars().any(names::is_east_asian) && !name.starts_with(|c: char| c.is_ascii()) {
        let mut words = name
            .split_whitespace()
            .take_while(|w| !w.starts_with(['(', '（']));
        let family = words.next().unwrap_or(name).to_string();
        return (words.collect(), family);
    }
    // `Ann Bee, MD, PhD`, `Lin Yucheng (林宇澄)`
    let name = match name.split_once(" (") {
        Some((name, rest)) if rest.ends_with(')') => name,
        _ => name,
    };
    if let Some((family, given)) = name.split_once(',') {
        let (juniors, given): (Vec<&str>, Vec<&str>) =
            given.split(',').map(str::trim).partition(|d| is_junior(d));
        if given.iter().all(|d| is_degree(d)) {
            let (given, family) = split_name(family);
            let family = [family.as_str()].into_iter().chain(juniors);
            return (given, family.collect::<Vec<_>>().join(" "));
        }
        let given = given.join(", ");
        return (given.trim().into(), family.trim().into());
    }
    let mut parts: Vec<&str> = name.split_whitespace().collect();
    // `Ann Bee MD PhD`
    while parts.len() > 2
        && parts
            .last()
            .is_some_and(|w| is_degree(w) && names::is_degree(w) && !is_roman(w))
    {
        parts.pop();
    }
    let mut at = parts.len().saturating_sub(1);
    if at > 0 && is_junior(parts[at]) {
        at -= 1;
    }
    // `Agüero y Sáenz`
    if at > 2 && matches!(parts[at - 1], "y" | "i" | "e") {
        at -= 2;
    }
    while at > 1 && PARTICLES.contains(&parts[at - 1]) {
        at -= 1;
    }
    (parts[..at].join(" "), parts[at..].join(" "))
}

/// Which names start a new line, where a class ends none by itself.
pub fn name_breaks<'a>(authors: impl IntoIterator<Item = &'a Author>, most: usize) -> Vec<bool> {
    let mut used = 0;
    authors
        .into_iter()
        .map(|a| {
            let long = a.name.chars().count() + 2;
            let next = used > 0 && used + long > most;
            used = if next { long } else { used + long };
            next
        })
        .collect()
}

/// Splits text behind a comma or semicolon before a line gets longer than
/// `most`, for the classes that end no line of the authors' block by themselves.
pub fn in_lines(text: &str, most: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut used = 0;
    for part in text.split_inclusive([',', ';']) {
        let long = part.chars().count();
        if used > 0 && used + long > most {
            out.push(part.trim_start().to_string());
            used = 0;
        } else if let Some(line) = out.last_mut() {
            line.push_str(part);
        }
        used += long;
    }
    out
}

/// For classes that take the first byte of each name for its initial.
pub fn whole_initials(name: &str) -> String {
    let mut out = String::new();
    let mut start = true;
    let mut left = name.chars().peekable();
    while let Some(c) = left.next() {
        if start && c == '\\' {
            // A drawn letter: a command stays with what it is given.
            let mut group = String::from(c);
            let mut depth = 0i32;
            while let Some(c) = left.next_if(|c| depth > 0 || c.is_alphanumeric() || *c == '{') {
                depth += i32::from(c == '{') - i32::from(c == '}');
                group.push(c);
            }
            let alone = left.peek().is_none_or(|next| next.is_whitespace());
            out.push_str(&match alone && group.contains('{') {
                true => format!("{{{{{group}}}}}"),
                false if group.contains('{') => format!("{{{group}}}"),
                false => group,
            });
        } else if start && !c.is_ascii() {
            // The class takes the braces off a word that is all in braces.
            let alone = left.peek().is_none_or(|next| next.is_whitespace());
            out.push_str(&if alone {
                format!("{{{{{c}}}}}")
            } else {
                format!("{{{c}}}")
            });
        } else {
            out.push(c);
        }
        start = c.is_whitespace();
    }
    out
}

/// `A. M. Turing`, or whatever the paper itself makes of the name.
pub fn initials(author: &Author) -> String {
    let own = || initials_with(&author.name, author.email.as_deref());
    author.short.clone().unwrap_or_else(own)
}

/// Given names and family name, where all that may belong to the family name
/// does: nobody can tell from `Tomás Quiroga Lens`, but `Lens` alone is wrong
/// more often than `Quiroga Lens`.
fn split_with(name: &str, mail: Option<&str>) -> (Vec<String>, String) {
    let (given, family) = split_name(name);
    let mut given: Vec<String> = given.split_whitespace().map(String::from).collect();
    let mail = mail
        .and_then(|m| m.split_once('@'))
        .map(|(m, _)| crate::lower::front::text::fold(m));
    let has = |word: &str| {
        let word = crate::lower::front::text::fold(word);
        word.len() > 3 && mail.as_ref().is_some_and(|m| m.contains(&word))
    };
    // `Ann-Lena P. Bee`: whatever stands before an initial is a given name.
    let short =
        |w: &String| w.ends_with('.') || w.chars().filter(|c| c.is_alphabetic()).count() < 2;
    let from = given.iter().rposition(short).map_or(1, |at| at + 1).max(1);
    let more = given.iter().skip(from);
    let mut at = from + more.take_while(|w| names::is_middle(w)).count();
    // `i.echegoyen@…` belongs to `Íñigo Echegoyen Larrañaga`.
    if at == given.len() && at > 1 && has(&given[at - 1]) && !has(&given[at - 2]) && !has(&family) {
        at -= 1;
    }
    // `M. Elena Sotelo-Ruiz`: both her family names are in the last word.
    if at == 1 && given.len() == 2 && short(&given[0]) && family.contains('-') {
        at = 2;
    }
    let mut second = given.split_off(at.min(given.len()));
    second.push(family);
    (given, second.join(" "))
}

fn initials_with(name: &str, mail: Option<&str>) -> String {
    // Names in these scripts are short and have no initials.
    let bare = name
        .split([' ', '\u{a0}'])
        .take_while(|w| !w.starts_with(['(', '（']));
    let bare: Vec<&str> = bare.collect();
    if bare
        .iter()
        .any(|w| w.chars().any(crate::lower::front::words::is_east_asian))
    {
        return bare.concat();
    }
    // `Σ. Καραμπέτσου` is hard to find for who reads `Sofia Karampetsou`.
    if !bare.concat().contains(|c: char| c.is_ascii_alphabetic()) && name.contains(" (") {
        return name.to_string();
    }
    let (given, family) = split_with(name, mail);
    let given: Vec<String> = given
        .iter()
        .map(|part| {
            part.split('-')
                .filter_map(|p| p.chars().next())
                // `Eun-ji` is `E.-J.`
                .map(|c| format!("{}.", c.to_uppercase()))
                .collect::<Vec<_>>()
                .join("-")
        })
        .collect();
    format!("{} {family}", given.join(" ")).trim().to_string()
}

/// Authors for a running head: `A. Turing and G. Hopper`, `A. Turing et al.`
pub fn short_authors(w: &mut Writer) -> String {
    let and = and(w);
    let names: Vec<String> = w.paper.front.authors.iter().map(initials).collect();
    let line = match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} {and} {two}"),
        [one, ..] => format!("{one} et al."),
    };
    let line = w.text(&line);
    w.keep_case(line)
}

/// The family name for a running head.
pub fn surname(author: &Author) -> String {
    let Some(short) = &author.short else {
        return split_with(&author.name, author.email.as_deref()).1;
    };
    let words = short.split(' ');
    let family: Vec<&str> = words.skip_while(|w| w.ends_with('.')).collect();
    family.join(" ")
}

/// Family names for a running head: `Turing and Hopper`, `Turing et al.`
pub fn surnames(w: &mut Writer) -> String {
    let and = and(w);
    let authors = &w.paper.front.authors;
    let names: Vec<String> = authors.iter().map(surname).collect();
    let line = match names.as_slice() {
        [one, two] => format!("{one} {and} {two}"),
        [one, _, ..] => format!("{one} et al."),
        names => names.concat(),
    };
    w.name(&line)
}

/// The word `and` in the paper's language.
pub fn and(w: &Writer) -> &'static str {
    match w.lang() {
        "de" => "und",
        "fr" => "et",
        "es" => "y",
        "it" | "pt" => "e",
        "ca" | "pl" => "i",
        "nl" => "en",
        "cs" => "a",
        "sv" => "och",
        "da" => "og",
        "tr" => "ve",
        "ru" => "и",
        "vi" => "và",
        "uk" => "і",
        "el" => "και",
        "zh" => "和",
        "ja" => "と",
        _ => "and",
    }
}

/// The same where the class may turn it into capitals, which would take the
/// bytes of a Chinese character apart.
pub fn and_kept(w: &Writer) -> String {
    let and = and(w);
    match w.shouts() && matches!(w.lang(), "zh" | "ja") {
        true => format!("\\NoCaseChange{{{and}}}"),
        false => and.to_string(),
    }
}

/// `A, B, and C`.
pub fn enumerate(w: &Writer, items: &[String]) -> String {
    let and = and_kept(w);
    // `A. Bee, B. Ek, on behalf of the X Study Group`
    let group = |s: &String| {
        ["on behalf of ", "for the "]
            .iter()
            .any(|g| s.starts_with(g))
    };
    match items {
        [first @ .., last] if !first.is_empty() && group(last) => {
            format!("{}, {last}", enumerate(w, first))
        }
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} {and} {two}"),
        [first @ .., last] if and == "and" => format!("{}, and {last}", first.join(", ")),
        [first @ .., last] => format!("{} {and} {last}", first.join(", ")),
    }
}

/// Body of the abstract, `None` when the paper has none.
pub fn abstract_text(w: &mut Writer) -> Option<String> {
    let paper = w.paper;
    let body = w.blocks(&paper.front.abstract_);
    let body = body.trim();
    (!body.is_empty()).then(|| body.to_string())
}

/// `\begin{abstract} … \end{abstract}`, or nothing.
pub fn abstract_env(w: &mut Writer) -> String {
    match abstract_text(w) {
        Some(body) => {
            let word = abstract_word(w);
            format!("{word}\\begin{{abstract}}\n{body}\n\\end{{abstract}}\n\n")
        }
        None => String::new(),
    }
}

/// The paper's own word above the abstract, where babel has another.
pub fn abstract_word(w: &mut Writer) -> String {
    let own = w.paper.front.wording.abstract_.clone();
    let usual = match w.lang() {
        "en" => return String::new(),
        "de" => "Zusammenfassung",
        "fr" => "Résumé",
        "es" => "Resumen",
        "it" => "Sommario",
        "pt" => "Resumo",
        "ca" => "Resum",
        "nl" => "Samenvatting",
        "pl" => "Streszczenie",
        "cs" => "Abstrakt",
        "sv" => "Sammanfattning",
        "da" => "Resumé",
        "tr" => "Özet",
        "ru" => "Аннотация",
        "uk" => "Анотація",
        "el" => "Περίληψη",
        "vi" => "Tóm tắt",
        "zh" => "摘要",
        "ja" => "概要",
        _ => "",
    };
    match own.filter(|own| own != usual) {
        Some(own) => format!("\\renewcommand{{\\abstractname}}{{{}}}\n", w.text(&own)),
        None => String::new(),
    }
}

/// Keywords joined by `sep`, `None` when there are none.
pub fn keywords(w: &mut Writer, sep: &str) -> Option<String> {
    let paper = w.paper;
    let words: Vec<String> = paper
        .front
        .keywords
        .iter()
        .map(|k| w.inlines(k))
        .filter(|k| !k.is_empty())
        .collect();
    (!words.is_empty()).then(|| words.join(sep))
}

/// `\keywords{…}` or nothing.
pub fn keywords_command(w: &mut Writer, sep: &str) -> String {
    keywords(w, sep).map_or(String::new(), |k| format!("\\keywords{{{k}}}\n"))
}

/// `\begin{keywords} … \end{keywords}` or nothing.
pub fn keywords_env(w: &mut Writer, env: &str, sep: &str) -> String {
    keywords(w, sep).map_or(String::new(), |k| {
        format!("\\begin{{{env}}}\n{k}\n\\end{{{env}}}\n\n")
    })
}

/// A word of ours, for papers that do not bring their own; `None` in a
/// language we have no word for.
fn phrase(w: &Writer, words: &[(&str, &'static str)]) -> Option<&'static str> {
    let lang = w.lang();
    words
        .iter()
        .find(|(l, _)| *l == lang)
        .map(|(_, word)| *word)
}

/// What the paper calls its corresponding author.
pub fn corresponding(w: &mut Writer) -> String {
    let own = w.paper.front.wording.corresponding.as_deref();
    let word = own.or(our_corresponding(w)).unwrap_or("E-mail");
    w.text(word)
}

fn our_corresponding(w: &Writer) -> Option<&'static str> {
    phrase(
        w,
        &[
            ("en", "Corresponding author"),
            ("de", "Korrespondenz"),
            ("fr", "Auteur correspondant"),
            ("es", "Autor de correspondencia"),
            ("it", "Autore corrispondente"),
            ("pt", "Autor correspondente"),
            ("ca", "Autor de correspondència"),
            ("nl", "Corresponderend auteur"),
            ("pl", "Autor korespondencyjny"),
            ("cs", "Korespondenční autor"),
            ("sv", "Korresponderande författare"),
            ("da", "Korresponderende forfatter"),
            ("tr", "Sorumlu yazar"),
            ("ru", "Автор для переписки"),
            ("uk", "Автор для листування"),
            ("el", "Υπεύθυνος αλληλογραφίας"),
            ("zh", "通讯作者"),
            ("ja", "責任著者"),
        ],
    )
}

/// `Correspondence` and `Korrespondenz` say of nobody that it is him.
fn is_correspondence(word: &str) -> bool {
    let word = word.trim().to_lowercase();
    let noun = ["corresp", "korresp", "koresp", "corrisp"];
    noun.iter().any(|s| word.starts_with(s))
        && !word.contains(' ')
        && !["aut", "verf", "förf", "forf"]
            .iter()
            .any(|s| word.contains(s))
}

/// The same for a note: `Kontakt` of the paper needs the address behind it, or
/// the name where the class prints the address, and so does `Korrespondenz`.
pub fn contact(w: &mut Writer, author: &Author, address: bool) -> String {
    let own = w.paper.front.wording.corresponding.as_deref();
    let ours = our_corresponding(w);
    if is_correspondence(own.or(ours).unwrap_or_default()) {
        return match ours.filter(|o| !is_correspondence(o)) {
            Some(ours) => w.text(ours),
            None => {
                let word = corresponding(w);
                format!("{word}{} {}", colon(w), short_name(w, author))
            }
        };
    }
    let word = corresponding(w);
    let bare = own.is_some_and(|o| {
        words::head(o) == Some(words::Head::Contact) && !words::says_corresponding(o)
    });
    match author.email.as_deref().filter(|_| bare) {
        Some(mail) if address => format!("{word}{} {}", colon(w), email(mail)),
        Some(_) => format!("{word}{} {}", colon(w), short_name(w, author)),
        None => word,
    }
}

/// What the authors who contributed equally are said to have done.
fn equal(w: &mut Writer) -> Option<String> {
    let paper = w.paper;
    let ours = phrase(
        w,
        &[
            ("en", "Equal contribution"),
            ("de", "Gleicher Beitrag"),
            ("fr", "Contribution égale"),
            ("es", "Contribución equivalente"),
            ("it", "Contributo paritario"),
            ("pt", "Contribuição igual"),
            ("ca", "Contribució igual"),
            ("nl", "Gelijke bijdrage"),
            ("pl", "Równy wkład"),
            ("cs", "Rovný podíl"),
            ("sv", "Lika bidrag"),
            ("da", "Lige bidrag"),
            ("tr", "Eşit katkı"),
            ("ru", "Равный вклад"),
            ("uk", "Рівний внесок"),
            ("el", "Ισότιμη συνεισφορά"),
            ("zh", "同等贡献"),
            ("ja", "同等の貢献"),
        ],
    );
    let own = paper.front.wording.equal.as_deref();
    own.or(ours).map(|text| stop(&w.text(text)))
}

/// `E-mail: ` before an address, where the language says it like that.
pub fn mail_word(w: &Writer) -> &'static str {
    match w.lang() {
        "en" | "it" | "pl" | "cs" => "E-mail: ",
        "de" => "E-Mail: ",
        _ => "",
    }
}

/// A colon as the paper's language sets it.
pub fn colon(w: &Writer) -> &'static str {
    match w.lang() {
        "fr" => "~:",
        _ => ":",
    }
}

/// What is left to say about an author after the class's own commands.
#[derive(Debug, Clone, Copy, Default)]
pub struct Say {
    pub email: bool,
    pub orcid: bool,
    pub url: bool,
    pub corresponding: bool,
}

impl Say {
    pub const ALL: Self = Self {
        email: true,
        orcid: true,
        url: true,
        corresponding: true,
    };
}

/// Short sentences about one author, for a footnote.
pub fn remarks(w: &mut Writer, author: &Author, say: Say) -> Vec<String> {
    let mut out = Vec::new();
    let note = author.note.as_ref().map(|n| w.inlines(n));
    let noted = note.clone().unwrap_or_default().to_lowercase();
    if let Some(note) = note.filter(|n| !n.is_empty()) {
        out.push(stop(&note));
    }
    // An author's own note may say all this in full.
    let says = |phrase: &str| {
        let phrase = phrase.trim_end_matches('.').to_lowercase();
        !phrase.is_empty() && noted.contains(&phrase)
    };
    // A class that names the corresponding author gives the address there.
    let mail = say.email && (say.corresponding || !author.corresponding);
    let mail = author.email.as_deref().filter(|_| mail);
    let mail = mail.map(email).filter(|m| !noted.contains(m));
    let word = corresponding(w);
    let known = noted.contains("correspond") || noted.contains("korrespond") || says(&word);
    if author.corresponding && say.corresponding && !known {
        out.push(match mail {
            Some(mail) => format!("{word}{} {mail}.", colon(w)),
            None => format!("{}.", contact(w, author, true)),
        });
    } else if let Some(mail) = mail {
        out.push(format!("{}{mail}.", mail_word(w)));
    }
    if author.equal_contribution && !noted.contains("equal") {
        match equal(w) {
            Some(text) if !says(&text) => out.push(text),
            Some(_) => {}
            None => w.warn(
                "The mark for equal contributions is left out: the paper has no words for it.",
            ),
        }
    }
    if let Some(orcid) = author.orcid.as_deref().filter(|_| say.orcid) {
        out.push(format!("ORCID: {}.", w.text(orcid)));
    }
    if let Some(url) = author.url.as_deref().filter(|_| say.url) {
        out.push(format!("{}.", w.url(url)));
    }
    out
}

/// A note behind an author's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// The `n`th note of the title page.
    New(usize, String),
    /// The `n`th note, which stands behind another name as well.
    Again(usize),
}

/// Whether another author than the `i`th says the same.
fn is_shared(all: &[Vec<String>], i: usize, text: &String) -> bool {
    let mut others = all.iter().enumerate().filter(|(k, _)| *k != i);
    others.any(|(_, own)| own.contains(text))
}

/// Notes behind the names of all authors. What several authors share is one
/// note with one mark. `before` notes stand in front of them; with `one`,
/// everything about a single author goes into a single note.
pub fn notes_behind(w: &mut Writer, say: Say, before: usize, one: bool) -> Vec<Vec<Note>> {
    let authors = &w.paper.front.authors;
    let all: Vec<Vec<String>> = authors.iter().map(|a| remarks(w, a, say)).collect();
    let mut count = before;
    let mut seen: Vec<(&String, usize)> = Vec::new();
    let mut out = Vec::new();
    for (i, own) in all.iter().enumerate() {
        let (shared, single): (Vec<_>, Vec<_>) =
            own.iter().partition(|text| is_shared(&all, i, text));
        let mut single: Vec<String> = single.into_iter().cloned().collect();
        if one && !single.is_empty() {
            single = vec![single.join(" ")];
        }
        let mut notes = Vec::new();
        for text in single {
            count += 1;
            notes.push(Note::New(count, text));
        }
        for text in shared {
            match seen.iter().find(|(t, _)| *t == text) {
                Some((_, n)) => notes.push(Note::Again(*n)),
                None => {
                    count += 1;
                    seen.push((text, count));
                    notes.push(Note::New(count, text.clone()));
                }
            }
        }
        out.push(notes);
    }
    out
}

/// [`notes_behind`] as `\thanks{…}` and `\footnotemark[n]`, with `between`
/// to keep two marks apart.
pub fn thanks_behind(w: &mut Writer, say: Say, before: usize, between: &str) -> Vec<String> {
    let commands = |notes: &Vec<Note>| {
        let notes: Vec<String> = notes
            .iter()
            .map(|note| match note {
                Note::New(_, text) => format!("\\thanks{{{text}}}"),
                Note::Again(n) => format!("\\protect\\footnotemark[{n}]"),
            })
            .collect();
        notes.join(between)
    };
    let notes = notes_behind(w, say, before, true);
    notes.iter().map(commands).collect()
}

/// What each author has to say alone, and what several say together, with
/// their names: `A. Turing and G. Hopper: …`
pub fn own_and_shared(
    w: &mut Writer,
    authors: &[&Author],
    say: Say,
) -> (Vec<Vec<String>>, Vec<String>) {
    let all: Vec<Vec<String>> = authors.iter().map(|a| remarks(w, a, say)).collect();
    let mut shared: Vec<&String> = Vec::new();
    let mut single = vec![Vec::new(); all.len()];
    for (i, own) in all.iter().enumerate() {
        for text in own {
            if !is_shared(&all, i, text) {
                single[i].push(text.clone());
            } else if !shared.contains(&text) {
                shared.push(text);
            }
        }
    }
    let mut together = Vec::new();
    for text in shared {
        let mut names = Vec::new();
        for (author, own) in authors.iter().zip(&all) {
            if own.contains(text) {
                names.push(short_name(w, author));
            }
        }
        together.push(format!("{}{} {text}", enumerate(w, &names), colon(w)));
    }
    (single, together)
}

/// Both of [`own_and_shared`] with names, for classes without marks.
pub fn named_notes(w: &mut Writer, authors: &[&Author], say: Say) -> Vec<String> {
    let (single, shared) = own_and_shared(w, authors, say);
    let mut out = Vec::new();
    for (author, single) in authors.iter().zip(single) {
        if !single.is_empty() {
            let name = short_name(w, author);
            // `Corresponding author: A. Turing, …`, not a colon after a colon.
            let word = format!("{}{} ", corresponding(w), colon(w));
            let single = single.join(" ");
            out.push(match single.strip_prefix(&word) {
                Some(rest) => format!("{word}{name}, {rest}"),
                None => format!("{name}{} {single}", colon(w)),
            });
        }
    }
    out.extend(shared);
    out
}

/// [`named_notes`] about every author of the paper.
pub fn all_named_notes(w: &mut Writer, say: Say) -> Vec<String> {
    let authors: Vec<&Author> = w.paper.front.authors.iter().collect();
    named_notes(w, &authors, say)
}

/// `A. Turing`.
pub fn short_name(w: &mut Writer, author: &Author) -> String {
    w.name(&initials(author))
}

fn is_junior(text: &str) -> bool {
    matches!(text, "Jr." | "Jr" | "Sr." | "Sr" | "II" | "III" | "IV")
}

/// `III` belongs to the family name.
fn is_roman(word: &str) -> bool {
    word.chars().all(|c| matches!(c, 'I' | 'V'))
}

/// `MD`, `PhD, MPH`: no sentence.
fn is_degree(text: &str) -> bool {
    // `M. Sc.`
    let short = text.split(' ').all(|w| w.ends_with('.') && w.len() <= 4);
    if short && text.contains(' ') && names::is_degree(text) {
        return true;
    }
    let mut words = text.split([' ', ',']).filter(|w| !w.is_empty());
    let degree = |w: &str| {
        w.len() <= 6
            && w.chars().all(|c| c.is_ascii_alphabetic() || c == '.')
            && w.chars().filter(char::is_ascii_uppercase).count() >= 2
    };
    !text.is_empty() && words.all(degree)
}

/// Ends a sentence that lacks its full stop.
pub fn stop(text: &str) -> String {
    let text = text.trim();
    if text.ends_with(['.', '!', '?']) || is_degree(text) {
        text.to_string()
    } else {
        format!("{text}.")
    }
}

/// An address in typewriter type; a long one may break. It is not a link,
/// because some classes read author commands before hyperref is ready.
pub fn email(address: &str) -> String {
    let address = address.trim();
    if address.chars().count() <= 32 {
        format!("\\texttt{{{}}}", crate::tex::escape(address))
    } else {
        format!("\\texttt{{{}}}", crate::tex::code(address))
    }
}

/// Funding and acknowledgement notes, one string each.
pub fn funding(w: &mut Writer) -> Vec<String> {
    let paper = w.paper;
    paper
        .front
        .thanks
        .iter()
        .map(|t| note(w, t))
        .filter(|t| !t.is_empty())
        .collect()
}

/// A note about the paper as the class prints it.
pub fn note(w: &mut Writer, line: &Inlines) -> String {
    w.inlines(&plain(line))
}

/// `\thanks{…}` per funding note.
pub fn funding_thanks(w: &mut Writer) -> String {
    funding(w)
        .iter()
        .map(|t| format!("\\thanks{{{t}}}"))
        .collect()
}

/// Keywords as a paragraph, for classes that print none.
pub fn keywords_line(w: &mut Writer) -> String {
    let word = w.keywords_word();
    let colon = colon(w);
    keywords(w, ", ").map_or(String::new(), |k| {
        // Words in capitals hardly break.
        let long = |w: &str| w.len() > 7 && w.chars().all(|c| c.is_ascii_uppercase());
        let wide = k.split(|c: char| !c.is_alphanumeric()).any(long);
        loose_lines(format!("\\noindent\\textbf{{{word}{colon}}} {k}"), wide)
    })
}

/// A paragraph that may space its words out, where an address or the like
/// would else stick out.
fn loose_lines(text: String, wide: bool) -> String {
    match wide {
        true => format!("\\begin{{sloppypar}}\n{text}\n\\end{{sloppypar}}\n\n"),
        false => text + "\n\n",
    }
}

/// `notes` and what there is to say about each author as paragraphs, for
/// classes without footnotes on the title page.
pub fn spelled_notes(w: &mut Writer, mut notes: Vec<String>, say: Say) -> String {
    notes.extend(all_named_notes(w, say));
    notes
        .iter()
        .map(|n| loose_lines(format!("\\noindent {n}"), n.contains("\\texttt{")))
        .collect()
}

/// Title-page text without a role, as paragraphs.
pub fn unplaced(w: &mut Writer) -> String {
    let lines = w.paper.front.unplaced.clone();
    spelled(w, &lines)
}

/// Whether the new title page has all codes of `MSC 2020: 91A05, 91B26`.
fn has_codes(printed: &str, line: &str) -> bool {
    let word = |w: &&str| w.chars().filter(|c| c.is_alphanumeric()).count() > 1;
    let (_, line) = without_year(line);
    let all = line.split(|c: char| c.is_whitespace() || ",;:()".contains(c));
    let all: Vec<&str> = all.filter(word).collect();
    let coded: Vec<&str> = all
        .iter()
        .copied()
        .filter(|w| w.contains(|c: char| c.is_ascii_digit()))
        .collect();
    let wanted = if coded.is_empty() { all } else { coded };
    wanted.iter().all(|w| printed.contains(*w))
}

/// `MSC 2020: 91A05` and `AMS (2010) subject classification 91A05` without
/// the year, and the year.
fn without_year(line: &str) -> (Option<String>, String) {
    let mut year = None;
    let mut out: Vec<String> = Vec::new();
    for (at, word) in line.split_whitespace().enumerate() {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        let number = bare.trim_start_matches(char::is_alphabetic);
        let is_year = number.len() == 4
            && number.bytes().all(|b| b.is_ascii_digit())
            && (number.starts_with("19") || number.starts_with("20"));
        if at < 6 && year.is_none() && is_year {
            year = Some(number.to_string());
            let left = word.replace(number, "").replace("()", "");
            match out.last_mut() {
                Some(last) if !left.contains(char::is_alphanumeric) => last.push_str(&left),
                _ if !left.is_empty() => out.push(left),
                _ => {}
            }
            continue;
        }
        out.push(word.to_string());
    }
    (year, out.join(" "))
}

/// Elsevier's commands for codes among the keywords, and the other lines.
/// `braced` is how the newer class wants them.
pub fn elsevier_codes(w: &mut Writer, lines: Vec<Inlines>, braced: bool) -> (String, Vec<Inlines>) {
    const KINDS: &[(&str, &[&str])] = &[("JEL", JEL), ("MSC", MSC), ("PACS", PACS)];
    let mut out = String::new();
    let mut rest = Vec::new();
    for line in lines {
        let (year, text) = without_year(&text_of(&line));
        let found = KINDS
            .iter()
            .find_map(|(kind, heads)| Some((kind, behind_head(&text, heads)?)));
        let Some((kind, codes)) = found else {
            rest.push(line);
            continue;
        };
        let codes: Vec<String> = codes.split([',', ';']).map(|c| w.text(c.trim())).collect();
        let codes = codes.join(if braced { ", " } else { " \\sep " });
        let year = year.filter(|_| *kind == "MSC");
        // Without a year the class would say `2000 MSC`.
        let year = match year {
            Some(year) => format!("[{year}]"),
            None if *kind == "MSC" => "[]".to_string(),
            None => String::new(),
        };
        out.push_str(&match braced {
            true => format!("\\{kind}{year}{{{codes}}}\n"),
            false => format!("\\{kind}{year} {codes}\n"),
        });
    }
    (out, rest)
}

pub const JEL: &[&str] = &[
    "jel classification codes",
    "jel classifications",
    "jel classification",
    "jel codes",
    "jel code",
    "jel",
];
pub const PACS: &[&str] = &["pacs numbers", "pacs number", "pacs codes", "pacs"];
pub const MSC: &[&str] = &[
    "msc codes",
    "msc",
    "mathematics subject classifications",
    "mathematics subject classification",
    "ams subject classifications",
    "ams subject classification",
    "ams classification",
    "subject classification",
];

/// What stands behind one of these words, if that is how the line starts.
fn behind_head(text: &str, heads: &[&str]) -> Option<String> {
    let bare = text.trim_start_matches(|c: char| !c.is_alphabetic());
    let lower = bare.to_ascii_lowercase();
    let after = |h: &&&str| {
        let rest = lower.strip_prefix(**h);
        rest.is_some_and(|r| !r.starts_with(char::is_alphabetic))
    };
    let head = heads.iter().filter(after).map(|h| h.len()).max()?;
    let codes = bare.get(head..)?;
    let codes = codes.trim_matches([' ', ':', '.', ',', '—', '–', '-', '(', ')']);
    (!codes.is_empty()).then(|| codes.to_string())
}

/// Codes that a class has a command for, such as `MSC codes: 11A05`, and the
/// rest of [`unplaced`]. `heads` are in lower case.
pub fn codes(w: &mut Writer, heads: &[&str]) -> (Option<String>, String) {
    let paper = w.paper;
    let mut found = None;
    let mut rest = Vec::new();
    for line in &paper.front.unplaced {
        // `2020 Mathematics Subject Classification. 11A05`
        let text = without_year(&text_of(line)).1;
        match behind_head(&text, heads) {
            Some(code) if found.is_none() => found = Some(w.text(&code)),
            _ => rest.push(line.clone()),
        }
    }
    (found, spelled(w, &rest))
}

/// The points of a line that is headed `Highlights`.
pub fn highlights(line: &Inlines) -> Option<Vec<Inlines>> {
    let (Inline::Strong(head), rest) = line.split_first()? else {
        return None;
    };
    let head = text_of(head).to_lowercase();
    if !matches!(
        head.trim_end_matches([':', '.']),
        "highlights" | "key points"
    ) {
        return None;
    }
    let items: Vec<Inlines> = rest
        .split(|i| matches!(i, Inline::Break))
        .map(<[Inline]>::to_vec)
        .filter(|item| !text_of(item).is_empty())
        .collect();
    (items.len() > 1).then_some(items)
}

/// Lines as a list.
pub fn items_env(w: &mut Writer, env: &str, items: &[Inlines]) -> String {
    let items: Vec<String> = items
        .iter()
        .map(|item| format!("\\item {}\n", w.inlines(item).trim()))
        .collect();
    format!("\\begin{{{env}}}\n{}\\end{{{env}}}\n", items.concat())
}

/// Elsevier's highlights, and the other lines without a role.
pub fn elsevier_highlights(w: &mut Writer) -> (String, Vec<Inlines>) {
    let paper = w.paper;
    let mut out = String::new();
    let mut rest = Vec::new();
    for line in &paper.front.unplaced {
        match highlights(line) {
            Some(items) if out.is_empty() => {
                out = items_env(w, "highlights", &items);
                out.push('\n');
            }
            _ => rest.push(line.clone()),
        }
    }
    if out.is_empty() {
        out.push_str(
            "% TODO: Elsevier asks for \\begin{highlights} \\item ... \\end{highlights} here\n\n",
        );
    }
    (out, rest)
}

/// Lines as paragraphs.
pub fn spelled(w: &mut Writer, lines: &[Inlines]) -> String {
    let mut out = String::new();
    for text in lines {
        if let (Some(items), Some(head)) = (highlights(text), text.first()) {
            let word = w.inlines(std::slice::from_ref(head));
            out.push_str(&format!("\\noindent {}\n", word.trim()));
            out.push_str(&items_env(w, "itemize", &items));
            out.push('\n');
            continue;
        }
        let text = w.inlines(&uncolored(text));
        if !text.trim().is_empty() {
            out.push_str(&format!("\\noindent {}\n\n", text.trim()));
        }
    }
    out
}

/// The date, for classes with a `\date`.
pub fn date(w: &mut Writer) -> String {
    let paper = w.paper;
    w.inlines(&paper.front.date)
}

/// Notes about the whole paper.
pub fn notes(w: &mut Writer) -> Vec<String> {
    funding(w)
}

/// When the paper was received and accepted, for the classes that say it.
pub fn history(w: &mut Writer) -> String {
    use crate::ir::Stage;
    let steps = &w.paper.front.history;
    let mut out = String::new();
    for step in steps {
        let date = w.text(&step.date);
        out.push_str(&match (w.journal.class, step.stage) {
            ("acmart", Stage::Received) => format!("\\received{{{date}}}\n"),
            ("acmart", Stage::Revised) => format!("\\received[revised]{{{date}}}\n"),
            ("acmart", Stage::Accepted) => format!("\\received[accepted]{{{date}}}\n"),
            ("acmart", Stage::Published) => String::new(),
            (_, Stage::Received) => format!("\\received{{{date}}}\n"),
            (_, Stage::Revised) => format!("\\revised{{{date}}}\n"),
            (_, Stage::Accepted) => format!("\\accepted{{{date}}}\n"),
            (_, Stage::Published) => format!("\\published{{{date}}}\n"),
        });
    }
    out
}

/// What the title page had and `printed`, the new one, does not: as comments.
pub fn old_text(w: &mut Writer, printed: &str) -> String {
    let front = &w.paper.front;
    let mut lines = front.asides.clone();
    let there: std::collections::HashSet<String> = text::tokens(printed).into_iter().collect();
    // `\acmConference` and the like print a year of four digits and more.
    let shows = |w: &mut Writer, line: &str| {
        let words = text::tokens(&w.text(line));
        words.iter().all(|t| there.contains(t))
    };
    // `$star$ a@x.org`: a mark is no word.
    for at in (0..lines.len()).rev() {
        let sign = lines[at].strip_prefix('\\');
        let Some((_, rest)) = sign.and_then(|l| l.split_once(' ')) else {
            continue;
        };
        let rest = rest.trim().to_string();
        match shows(w, &rest) {
            true => drop(lines.remove(at)),
            false => lines[at] = rest,
        }
    }
    // One line is told as a whole, or not at all.
    for line in &front.lines {
        if !shows(w, line) {
            lines.retain(|l| !line.contains(l.as_str()));
            lines.push(line.clone());
        }
    }
    let straight = |t: &str| t.replace(['‘', '’'], "'");
    let told = |lines: &[String], part: &str| {
        let part = straight(part);
        lines.iter().any(|l| straight(l).contains(&part))
    };
    if printed.contains("\\acmSubmissionID{") {
        lines.retain(|l| words::submission(l).is_none());
    }
    for step in &front.history {
        if !printed.contains(&w.text(&step.date)) && !told(&lines, &step.date) {
            lines.push(format!("{} {}", step.word, step.date));
        }
    }
    for author in &front.authors {
        if let Some(orcid) = author.orcid.as_ref().filter(|o| !printed.contains(*o)) {
            lines.push(format!("{}, ORCID {orcid}", author.name));
        }
        if let Some(grade) = author.membership.as_ref() {
            if !printed.contains("\\IEEEmembership{") {
                lines.push(format!("{}, {grade}", author.name));
            }
        }
    }
    let codes = front.unplaced.iter().map(text_of);
    lines.extend(codes.filter(|l| words::is_codes(l) && !has_codes(printed, l)));
    let date = date(w);
    if !date.trim().is_empty() && !printed.contains(&date) {
        lines.push(text_of(&front.date));
    }
    if let Some(event) = &front.event {
        let before = lines.clone();
        let mut missing = |t: &&String| {
            // `Workshop on Scheduling (WAS 2025)` may be in two fields.
            let parts = t.trim_end().strip_suffix(')');
            let parts = parts.and_then(|t| t.rsplit_once(" ("));
            let parted = parts.is_some_and(|(name, short)| {
                let short = short.replace(['‘', '’'], "'");
                printed.contains(&w.text(name)) && printed.contains(&w.text(&short))
            });
            !t.is_empty() && !parted && !printed.contains(&w.text(t)) && !told(&before, t)
        };
        let place = [&event.name, &event.short, &event.date, &event.place];
        let left: Vec<&String> = place.into_iter().filter(&mut missing).collect();
        // Half a line would be hard to read, unless the page's own is told.
        let place = match left.is_empty() || told(&before, &event.date) {
            true => left,
            false => place.into_iter().filter(|p| !p.is_empty()).collect(),
        };
        let mut place: Vec<&str> = place.into_iter().map(String::as_str).collect();
        place.dedup();
        let year = event.year.as_str();
        if let Some(at) = place.iter().position(|p| *p == event.date) {
            if !year.is_empty() && !event.date.contains(year) {
                place.insert(at + 1, year);
            }
        }
        lines.extend(Some(place.join(", ")).filter(|p| !p.is_empty()));
        for (word, number) in [("DOI", &event.doi), ("ISBN", &event.isbn)] {
            if missing(&number) {
                lines.push(format!("{word} {number}"));
            }
        }
    }
    let mut more = untold(&format!("{printed}\n{}", lines.join("\n")), &front.page);
    if w.journal.class == "acmart" {
        // The class prints its own.
        more.retain(|l| !words::is_acm_text(l));
    }
    // `LAMP '26, March 2–3, Tromsø, Norway` below the permission, though the way
    // to cite the paper says it too
    let meets = |l: &&String| {
        let head: Vec<&str> = l.split(' ').take(3).collect();
        words::names_meeting(&head.join(" ")) && l.split(' ').count() <= 20
    };
    for line in front.page.iter().filter(meets) {
        let line = straight(line.trim_end_matches('.'));
        let other = |l: &&String| !words::is_citation(l);
        let own = lines.iter().chain(&more).filter(other);
        if !own.map(|l| straight(l)).any(|l| l.contains(&line)) {
            more.push(line);
        }
    }
    for line in more {
        if shows(w, &line) {
            continue;
        }
        // The page had both the way to cite it and the line on the meeting.
        lines.retain(|l| {
            !line.contains(l.as_str()) || words::names_meeting(l) && words::is_citation(&line)
        });
        lines.push(line);
    }
    // ACM has given up `\streetaddress`.
    for a in &front.affiliations {
        let street = a.city.as_deref().and_then(|c| c.split_once(", "));
        let streets = a.address.as_deref().into_iter().chain(street.map(|s| s.1));
        for street in streets.map(|s| s.replace('\n', " ")) {
            if !shows(w, &street) && !told(&lines, &street) {
                lines.push(street);
            }
        }
    }
    // The address it stood before went to its author.
    lines.retain(|l| words::head(l) != Some(words::Head::Contact));
    // What a longer line says too.
    for at in (0..lines.len()).rev() {
        let line = lines[at].trim_end_matches('.').to_string();
        let own = words::names_meeting(&line);
        let said = |(n, l): (usize, &String)| {
            n != at && l.contains(&line) && !(own && words::is_citation(l))
        };
        if lines[at].chars().count() > 6 && lines.iter().enumerate().any(said) {
            lines.remove(at);
        }
    }
    lines.retain(|l| {
        let own = words::running(l).map(|t| w.text(t));
        let shown = |t: String| {
            [format!("{{{t}}}"), format!("[{t}]")]
                .iter()
                .any(|t| printed.contains(t))
        };
        !own.is_some_and(shown)
    });
    // `\acmDOI{10.0000/1}` prints the whole address.
    let bare = printed
        .replace("\\allowbreak ", "")
        .replace("\\allowbreak{}", "");
    let number = |l: &str| {
        let rest = l
            .strip_prefix("https://doi.org/")
            .or(l.strip_prefix("ACM ISBN "));
        rest.is_some_and(|n| bare.contains(&format!("{{{}}}", n.trim())))
    };
    lines.retain(|l| !number(l));
    // acmart prints both from the data it is given.
    if w.journal.class == "acmart" {
        lines.retain(|l| {
            let bare = ["ACM Reference Format", "CCS Concepts"]
                .iter()
                .find_map(|label| l.strip_prefix(label));
            let own = [
                "in",
                "proceedings",
                "of",
                "the",
                "acm",
                "https",
                "doi",
                "org",
            ];
            let words = text::tokens(&w.text(bare.unwrap_or_default()));
            let has = |t: &String| own.contains(&t.as_str()) || there.contains(t);
            bare.is_none() || !words.iter().all(has)
        });
        lines.retain(|l| !words::is_acm_text(l));
    }
    // `\received{3 de junio}` has the date, if not the word.
    let dated = |w: &mut Writer, line: &str| {
        let steps = words::history(line).map(|(_, steps)| steps);
        steps.is_some_and(|s| s.iter().all(|s| printed.contains(&w.text(&s.date))))
    };
    w.told = lines.iter().filter(|l| !dated(w, l)).cloned().collect();
    lines.retain(|l| !w.is_noted(l) || !shows(w, l));
    if lines.is_empty() {
        return String::new();
    }
    w.warn(format!(
        "Not printed, because {} has no place for it on the title page, but kept as a comment \
         at the top of the .tex: {}.",
        w.journal.name,
        lines.join("; ").trim_end_matches('.')
    ));
    lines
        .iter()
        .map(|l| format!("% From the original title page: {}\n", l.replace('\n', " ")))
        .collect()
}

/// The lines of the old title page with a word that neither the new one nor a
/// comment has. The class's own labels need no comment.
fn untold(printed: &str, page: &[String]) -> Vec<String> {
    // `Si\textsubscript{3}N` is one word, `\author{Ann` is not.
    let mut joined = String::new();
    let mut chars = printed.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek().is_some_and(char::is_ascii_alphabetic) => {
                while chars.next_if(char::is_ascii_alphabetic).is_some() {}
            }
            '\\' | '{' | '}' | '$' | '_' | '^' => {}
            c => joined.push(c),
        }
    }
    let mut there = std::collections::HashSet::new();
    there.extend(text::tokens(&text::fold(printed)));
    there.extend(text::tokens(&text::fold(&joined)));
    let letters = |t: &str| -> String { t.chars().filter(|c| c.is_alphanumeric()).collect() };
    let mut flat = letters(&text::fold(&joined));
    let mut out = Vec::new();
    for line in page {
        // `Bee¹`, `Beeⓘ`: marks and icons are no letters.
        let mark = |c: char| matches!(c, '²' | '³' | '¹' | '\u{2070}'..='\u{209c}' | '\u{2460}'..='\u{24ff}');
        let line = &names::unmarked(line).replace(mark, " ");
        let line = &text::squeeze(line);
        let has = |word: &String| {
            let bare = word.trim_matches(|c: char| c.is_ascii_digit());
            there.contains(word)
                || names::LABELS.contains(&word.as_str())
                || word.chars().count() == 1
                || bare.chars().count() > 3 && flat.contains(bare)
                || word.chars().count() > 3 && flat.contains(word.as_str())
        };
        let words = text::tokens(&text::fold(line));
        // `The authors are with …` says it in other words.
        let whole = |w: &String| has(w) || words.len() >= 8 && w == "authors";
        // `© The authors.`, whose words stand anywhere
        let rights = line.starts_with('©') && !printed.contains(['©']) && words.len() < 6;
        if words.iter().all(whole) && !rights {
            continue;
        }
        // Of `Authors' addresses: …` only the label may be left.
        let label = line.split_once(':').filter(|(label, rest)| {
            text::tokens(label).len() <= 4 && text::tokens(&text::fold(rest)).iter().all(has)
        });
        let line = label.map_or(line.as_str(), |(label, _)| label);
        // Of a long note only the sentences from the first to the last loss.
        let mut from = 0;
        let mut parts = Vec::new();
        for (at, _) in line.match_indices(". ") {
            let last = line[from..at].rsplit(' ').next().unwrap_or_default();
            let next = line[at + 2..].chars().next();
            let opens = |c: char| c.is_uppercase() || c == '©';
            let short = ["Prof", "Univ", "Inst", "Dept", "Assoc", "Asst", "Abt"].contains(&last);
            if last.chars().count() > 3 && !short && next.is_some_and(opens) {
                parts.push(from..at + 1);
                from = at + 2;
            }
        }
        parts.push(from..line.len());
        let lost = |r: &std::ops::Range<usize>| {
            let words = text::tokens(&text::fold(&line[r.clone()]));
            !words.iter().all(has)
        };
        let first = parts.iter().position(lost).unwrap_or(0);
        let last = parts.iter().rposition(lost).unwrap_or(parts.len() - 1);
        let line = &line[parts[first].start..parts[last].end];
        flat.push_str(&letters(&text::fold(line)));
        there.extend(words);
        out.push(line.to_string());
    }
    out
}

/// `\thanks{…}` per note of [`notes`].
pub fn notes_thanks(w: &mut Writer) -> String {
    let wrap = |t: &String| format!("\\thanks{{{t}}}");
    notes(w).iter().map(wrap).collect()
}

/// Institution first or department first, on one line, without the country.
pub fn address_lines(w: &mut Writer, a: &Affiliation) -> Vec<String> {
    let place = [&a.city, &a.region, &a.postcode, &a.country];
    let place: Vec<&str> = place.iter().filter_map(|p| p.as_deref()).collect();
    let lines = [
        a.department.clone().unwrap_or_default(),
        a.institution.clone(),
        a.address.clone().unwrap_or_default(),
        place.join(", "),
    ];
    lines
        .iter()
        .filter(|l| !l.is_empty())
        .map(|l| w.text(l))
        .collect()
}

/// Runs of authors that share exactly the same affiliations.
pub fn groups(authors: &[Author]) -> Vec<Vec<&Author>> {
    let mut out: Vec<Vec<&Author>> = Vec::new();
    for author in authors {
        match out.last_mut() {
            Some(group) if group[0].affiliations == author.affiliations => group.push(author),
            _ => out.push(vec![author]),
        }
    }
    out
}

/// Whether some affiliation would be printed twice when each group of authors
/// prints its own.
pub fn shares(authors: &[Author]) -> bool {
    let mut seen = Vec::new();
    for group in groups(authors) {
        for i in &group[0].affiliations {
            if seen.contains(i) {
                return true;
            }
            seen.push(*i);
        }
    }
    false
}

/// `1,2`: the numbers of an author's affiliations.
pub fn marks(author: &Author) -> String {
    let marks: Vec<String> = author
        .affiliations
        .iter()
        .map(|i| (i + 1).to_string())
        .collect();
    marks.join(",")
}

/// `a,b` instead of `1,2`.
pub fn letters(author: &Author) -> String {
    let marks: Vec<String> = author.affiliations.iter().map(|i| letter(*i)).collect();
    marks.join(",")
}

pub fn letter(index: usize) -> String {
    match u8::try_from(index) {
        Ok(i) if i < 26 => char::from(b'a' + i).to_string(),
        _ => (index + 1).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_get_short() {
        for (name, mail, short) in [
            ("Ann Bee, MD, PhD", None, "A. Bee"),
            (
                "Prof. Dr.-Ing. Hannelore von der Aue",
                None,
                "H. von der Aue",
            ),
            ("Mary-Beth St. Clair, Sr.", None, "M.-B. St. Clair Sr."),
            ("George K. Papadakis MD PhD", None, "G. K. Papadakis"),
            ("Cassius P. Underhill III", None, "C. P. Underhill III"),
            ("Máire Ó Cinnéide", None, "M. Ó Cinnéide"),
            ("Pilar Agüero y Sáenz", None, "P. Agüero y Sáenz"),
            (
                "Íñigo Echegoyen Larrañaga",
                Some("i.echegoyen@x.org"),
                "Í. Echegoyen Larrañaga",
            ),
            ("沈 若溪 (SHEN Ruoxi)", None, "沈若溪"),
            ("Tomás Quiroga Lens", None, "T. Quiroga Lens"),
            ("Néstor Yáñez de la Hoz", None, "N. Yáñez de la Hoz"),
            ("Ann-Lena Britt P. Bee", None, "A.-L. B. P. Bee"),
            ("Alan Mathison Turing", None, "A. Mathison Turing"),
            ("Иван Петрович Сидоров", None, "И. П. Сидоров"),
            ("the Toast Consortium", None, "the Toast Consortium"),
        ] {
            assert_eq!(initials_with(name, mail), short, "{name}");
        }
    }
}
