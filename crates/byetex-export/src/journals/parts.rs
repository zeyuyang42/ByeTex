//! Title-page pieces that many classes share.

use crate::ir::{Affiliation, Author, Inline, Inlines};
use crate::write::Writer;

/// Without bold type around everything: how titles look is up to the class.
pub fn plain(body: &Inlines) -> Inlines {
    let blank = |i: &Inline| match i {
        Inline::Text(t) => t.trim().is_empty(),
        Inline::Break | Inline::NoBreakSpace => true,
        _ => false,
    };
    let bold = |i: &Inline| matches!(i, Inline::Strong(_));
    if !body.iter().any(bold) || !body.iter().all(|i| bold(i) || blank(i)) {
        return body.clone();
    }
    let mut out = Vec::new();
    for inline in body {
        match inline {
            Inline::Strong(inner) => out.extend(inner.iter().cloned()),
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
    w.keep_case(title)
}

/// A running title of at most `max` characters, `None` when the full one fits.
pub fn short_title(w: &mut Writer, max: usize) -> Option<String> {
    let mut plain = String::new();
    words(&w.paper.front.title, &mut plain);
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if plain.chars().count() <= max {
        return None;
    }
    if let Some((head, _)) = plain.split_once(": ") {
        if head.contains(' ') && head.chars().count() <= max {
            let head = w.text(head);
            return Some(w.keep_case(head));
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

fn words(body: &Inlines, out: &mut String) {
    for inline in body {
        match inline {
            Inline::Text(t) | Inline::Code(t) => out.push_str(t),
            Inline::Break | Inline::NoBreakSpace => out.push(' '),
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
        "ten", "ter", "zu", "bin", "al", "el",
    ];
    if let Some((family, given)) = name.split_once(',') {
        return (given.trim().into(), family.trim().into());
    }
    let parts: Vec<&str> = name.split_whitespace().collect();
    let mut at = parts.len().saturating_sub(1);
    if at > 0 && matches!(parts[at], "Jr." | "Jr" | "Sr." | "II" | "III" | "IV") {
        at -= 1;
    }
    while at > 1 && PARTICLES.contains(&parts[at - 1]) {
        at -= 1;
    }
    (parts[..at].join(" "), parts[at..].join(" "))
}

/// `A. M. Turing`.
pub fn initials(name: &str) -> String {
    let (given, family) = split_name(name);
    let given: Vec<String> = given
        .split_whitespace()
        .map(|part| {
            part.split('-')
                .filter_map(|p| p.chars().next())
                .map(|c| format!("{c}."))
                .collect::<Vec<_>>()
                .join("-")
        })
        .collect();
    format!("{} {family}", given.join(" ")).trim().to_string()
}

/// Authors for a running head: `A. Turing and G. Hopper`, `A. Turing et al.`
pub fn short_authors(w: &mut Writer) -> String {
    let and = and(w);
    let names: Vec<String> = w
        .paper
        .front
        .authors
        .iter()
        .map(|a| initials(&a.name))
        .collect();
    let line = match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} {and} {two}"),
        [one, ..] => format!("{one} et al."),
    };
    let line = w.text(&line);
    w.keep_case(line)
}

/// The word `and` in the paper's language.
pub fn and(w: &Writer) -> &'static str {
    match w.lang() {
        "de" => "und",
        "fr" => "et",
        "es" => "y",
        "it" | "pt" => "e",
        "nl" => "en",
        _ => "and",
    }
}

/// `A, B, and C`.
pub fn enumerate(w: &Writer, items: &[String]) -> String {
    let and = and(w);
    match items {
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
        Some(body) => format!("\\begin{{abstract}}\n{body}\n\\end{{abstract}}\n\n"),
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
    let known = ["correspond", "korrespond"]
        .iter()
        .any(|k| noted.contains(k));
    let mail = author.email.as_deref().filter(|_| say.email);
    let mail = mail.map(email).filter(|m| !noted.contains(m));
    if author.corresponding && say.corresponding && !known {
        let word = match w.lang() {
            "de" => "Korrespondenz",
            "fr" => "Auteur correspondant",
            "es" => "Autor de correspondencia",
            _ => "Corresponding author",
        };
        out.push(match mail {
            Some(mail) => format!("{word}: {mail}."),
            None => format!("{word}."),
        });
    } else if let Some(mail) = mail {
        out.push(format!("E-mail: {mail}."));
    }
    if author.equal_contribution && !noted.contains("equal") {
        out.push("Contributed equally.".into());
    }
    if let Some(orcid) = author.orcid.as_deref().filter(|_| say.orcid) {
        out.push(format!("ORCID: {}.", w.text(orcid)));
    }
    if let Some(url) = author.url.as_deref().filter(|_| say.url) {
        out.push(format!("{}.", w.url(url)));
    }
    out
}

/// Ends a sentence that lacks its full stop.
pub fn stop(text: &str) -> String {
    let text = text.trim();
    if text.ends_with(['.', '!', '?']) {
        text.to_string()
    } else {
        format!("{text}.")
    }
}

/// An address in typewriter type that may break. It is not a link, because
/// some classes read author commands before hyperref is ready.
pub fn email(address: &str) -> String {
    format!("\\texttt{{{}}}", crate::tex::code(address.trim()))
}

/// `\thanks{…}` with everything in [`remarks`], or nothing.
pub fn thanks(w: &mut Writer, author: &Author, say: Say) -> String {
    let remarks = remarks(w, author, say);
    if remarks.is_empty() {
        String::new()
    } else {
        format!("\\thanks{{{}}}", remarks.join(" "))
    }
}

/// Funding and acknowledgement notes, one string each.
pub fn funding(w: &mut Writer) -> Vec<String> {
    let paper = w.paper;
    paper
        .front
        .thanks
        .iter()
        .map(|t| w.inlines(&plain(t)))
        .filter(|t| !t.is_empty())
        .collect()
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
    keywords(w, ", ").map_or(String::new(), |k| {
        format!("\\noindent\\textbf{{{word}:}} {k}\n\n")
    })
}

/// `notes` and what there is to say about each author as paragraphs, for
/// classes without footnotes on the title page.
pub fn spelled_notes(w: &mut Writer, mut notes: Vec<String>, say: Say) -> String {
    for author in &w.paper.front.authors {
        let rest = remarks(w, author, say);
        if !rest.is_empty() {
            let name = w.name(&author.name);
            notes.push(format!("{name}: {}", rest.join(" ")));
        }
    }
    notes
        .iter()
        .map(|n| format!("\\noindent {n}\n\n"))
        .collect()
}

/// Title-page text without a role, as paragraphs.
pub fn unplaced(w: &mut Writer) -> String {
    let paper = w.paper;
    let mut out = String::new();
    for text in &paper.front.unplaced {
        let text = w.inlines(text);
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

/// Funding notes, then the date for classes that have no place for one.
pub fn notes(w: &mut Writer) -> Vec<String> {
    let mut out = funding(w);
    let date = date(w);
    if !date.is_empty() {
        out.push(match w.lang() {
            // `This version: June 2026` says what it is.
            "en" if !date.contains(':') => format!("Manuscript dated {}", stop(&date)),
            _ => stop(&date),
        });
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
