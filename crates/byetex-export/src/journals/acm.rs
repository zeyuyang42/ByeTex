//! acmart. What only ACM can fill in (rights, DOI, conference) and the paper
//! does not say stays visible, with a TODO.

use super::parts::Note;
use super::{parts, word, Citations, Journal, Words, BASE};
use crate::ir::{Event, Inline, Inlines, Stage};
use crate::lower::front::words;
use crate::write::Writer;

const ACM: Journal = Journal {
    publisher: "ACM",
    class: "acmart",
    bib_style: "ACM-Reference-Format",
    citations: Citations::Natbib { author_year: false },
    provides: &[
        "amsmath",
        "amsthm",
        "booktabs",
        "caption",
        "float",
        "geometry",
        "graphicx",
        "hyperref",
        "microtype",
        "natbib",
        "setspace",
        "textcase",
        "xcolor",
    ],
    // newtxmath defines these symbols itself.
    clashes: &["amssymb", "amsfonts", "times"],
    theorems: &[
        "theorem",
        "conjecture",
        "proposition",
        "lemma",
        "corollary",
        "example",
        "definition",
    ],
    words: Words {
        figure: word("Figure", "Figure"),
        table: word("Table", "Table"),
        section: word("Section", "Section"),
        equation: word("Equation", "Equation"),
    },
    front,
    ..BASE
};

pub static JOURNALS: &[Journal] = &[
    Journal {
        id: "acm",
        name: "ACM journals, small format (JACM, TODS, TOPLAS, PACMPL, …)",
        options: "acmsmall",
        ..ACM
    },
    Journal {
        id: "acm-large",
        name: "ACM journals, large format (PACMHCI, POMACS, …)",
        options: "acmlarge",
        ..ACM
    },
    Journal {
        id: "acm-tog",
        name: "ACM Transactions on Graphics",
        options: "acmtog",
        columns: 2,
        ..ACM
    },
    Journal {
        id: "acm-sigconf",
        name: "ACM conferences (SIGCONF)",
        options: "sigconf",
        columns: 2,
        ..ACM
    },
    Journal {
        id: "acm-sigplan",
        name: "ACM SIGPLAN conferences",
        options: "sigplan",
        columns: 2,
        ..ACM
    },
    Journal {
        id: "acm-review",
        name: "ACM manuscript for review, one column with line numbers",
        options: "manuscript,review",
        ..ACM
    },
];

fn front(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::new();
    let short = parts::short_title(w, 60).map_or(String::new(), |s| format!("[{s}]"));
    let (title, notes) = without_notes(parts::plain(&front.title));
    let title = w.inlines(&title);
    let mut title = w.keep_case(title);
    // The class sets a colon of its own between the two.
    if !front.subtitle.is_empty() {
        let bare = title.trim_end_matches([' ', '}']);
        if bare.ends_with(':') {
            let end = title.split_off(bare.len());
            title.pop();
            title.push_str(&end);
        }
    }
    out.push_str(&format!("\\title{short}{{{title}}}\n"));
    for note in notes {
        let note = w.blocks(&note);
        out.push_str(&format!("\\titlenote{{{}}}\n", note.trim()));
    }
    let (subtitle, notes) = without_notes(parts::plain(&front.subtitle));
    let subtitle = w.inlines(&subtitle);
    let subtitle = w.keep_case(subtitle);
    if !subtitle.is_empty() {
        out.push_str(&format!("\\subtitle{{{subtitle}}}\n"));
        for note in notes {
            let note = w.blocks(&note);
            out.push_str(&format!("\\subtitlenote{{{}}}\n", note.trim()));
        }
    }
    // Authors stand three in a row, unless one has too long an address.
    let two_columns = matches!(w.journal.id, "acm-sigconf" | "acm-sigplan");
    let count = front.authors.len();
    let addresses = front.authors.iter().filter_map(|a| a.email.as_ref());
    let long = addresses
        .map(|e| crate::write::width_of(e))
        .fold(0.0, f64::max)
        * 9.0;
    if two_columns && long > 150.0 && (count == 3 || count > 4) {
        let line = "\\settopmatter{authorsperrow=2} % makes room for the longest address\n";
        out.push_str(line);
    }
    out.push('\n');
    // Three stand in a row, where a long address runs into the next one.
    let row = ["sigconf", "sigplan"].contains(&w.journal.options);
    let third = row && front.authors.len() > 2 && front.authors.len() != 4;
    let long = |m: &String| m.chars().count() > 33;
    if third && front.authors.iter().flat_map(|a| &a.email).any(long) {
        out.push_str(
            "\\settopmatter{authorsperrow=2} % an e-mail address is wider than a third of the page\n",
        );
    }
    let say = parts::Say {
        corresponding: true,
        url: true,
        ..Default::default()
    };
    let notes = parts::notes_behind(w, say, 0, false);
    for (author, notes) in front.authors.iter().zip(notes) {
        let name = w.name(&author.name);
        out.push_str(&format!("\\author{{{}}}\n", name));
        for note in notes {
            out.push_str(&match note {
                Note::New(_, text) => format!("\\authornote{{{text}}}\n"),
                Note::Again(n) => format!("\\authornotemark[{n}]\n"),
            });
        }
        if let Some(orcid) = &author.orcid {
            out.push_str(&format!("\\orcid{{{}}}\n", w.text(orcid)));
        }
        for &i in &author.affiliations {
            if let Some(a) = front.affiliations.get(i) {
                out.push_str(&affiliation(w, a));
            }
        }
        if author.affiliations.is_empty() {
            // ACM insists on an affiliation for every author.
            no_country(w);
            out.push_str("\\affiliation{\\nocountry} % TODO: institution, city and country\n");
        }
        if let Some(email) = &author.email {
            out.push_str(&format!("\\email{{{}}}\n", w.text(email)));
        }
        out.push('\n');
    }
    if front.authors.len() > 2 {
        let short = parts::surnames(w);
        out.push_str(&format!("\\renewcommand{{\\shortauthors}}{{{short}}}\n\n"));
    }
    let steps: Vec<(String, String)> = front
        .history
        .iter()
        .filter(|s| s.stage != Stage::Published)
        .map(|s| (w.text(&s.word), w.text(&s.date)))
        .collect();
    for note in parts::notes(w) {
        // The class adds the full stop.
        let note = without_steps(note, &steps);
        if note.is_empty() {
            continue;
        }
        out.push_str(&format!("\\thanks{{{}}}\n", note.trim_end_matches('.')));
    }
    if front.anonymous {
        w.option("anonymous");
    }
    out.push_str(&parts::history(w));
    if let Some(number) = front.asides.iter().find_map(|l| words::submission(l)) {
        out.push_str(&format!("\\acmSubmissionID{{{number}}}\n"));
    }
    let (concepts, mut rest) = concepts(&front.unplaced);
    // A paper that was in this class before brings such lines along.
    let own = w.paper.own.as_ref();
    let brings = |command: &str| {
        own.is_some_and(|own| own.lines(w.journal).any(|line| line.contains(command)))
    };
    let has_concepts = brings("\\ccsdesc");
    if !(brings("\\acmConference") || brings("\\acmJournal")) {
        let event = front.event.clone().unwrap_or_default();
        out.push_str(&rights(w, &event));
        // The class prints these lines itself.
        rest.retain(|line| {
            let line = parts::text_of(line).replace(['‘', '’'], "'");
            ![&event.name, &event.short, &event.doi, &event.isbn]
                .iter()
                .any(|e| !e.is_empty() && line.contains(&e.replace(['‘', '’'], "'")))
                && !line.starts_with("ACM Reference Format")
                && !line.starts_with("Permission to make digital")
        });
    }
    out.push_str(&parts::abstract_env(w));
    if !has_concepts {
        out.push_str(if concepts.is_empty() {
            "% TODO: ACM asks for concepts. Choose them at https://dl.acm.org/ccs and paste the\n\
             % code from there, which looks like this:\n\
             % \\begin{CCSXML} ... \\end{CCSXML}\n\
             % \\ccsdesc[500]{Software and its engineering~Compilers}\n"
        } else {
            "% TODO: ACM also wants the CCSXML block of these concepts. Choose them again at\n\
             % https://dl.acm.org/ccs and paste the code from there in place of these lines.\n"
        });
    }
    for (weight, general, special) in concepts {
        let concept = [general, special].map(|c| w.text(&c));
        let concept = concept.join("~");
        let concept = concept.trim_end_matches('~');
        out.push_str(&format!("\\ccsdesc[{weight}]{{{concept}}}\n"));
    }
    // The class copies the keywords into the data of the PDF.
    out.push_str(&crate::tex::notes_off_bookmarks(&parts::keywords_command(
        w, ", ",
    )));
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::spelled(w, &rest));
    out
}

/// The class stops where a country is missing, and prints a comma for an empty
/// one.
fn no_country(w: &mut Writer) {
    w.define(
        "\\newcommand{\\nocountry}\
         {\\expandafter\\global\\csname @ACM@countrypresenttrue\\endcsname}",
    );
}

/// `by-nc` for `Creative Commons Attribution-NonCommercial 4.0`.
fn creative_commons(line: &str) -> Option<String> {
    let line = line.to_lowercase();
    let at = line
        .find("creative commons")
        .or_else(|| line.find("cc by"))?;
    let line = &line[at..];
    if line.contains("cc0") || !(line.contains("attribution") || line.contains("by")) {
        return None;
    }
    let mut kind = String::from("by");
    for (words, code) in [
        (["noncommercial", "non-commercial", "by-nc"], "-nc"),
        (["sharealike", "share alike", "-sa"], "-sa"),
        (["noderiv", "no deriv", "-nd"], "-nd"),
    ] {
        if words.iter().any(|w| line.contains(w)) {
            kind.push_str(code);
        }
    }
    Some(kind)
}

/// Splits `CHI '25, Conference on …` into the acronym and the name.
fn acronym(name: &str) -> Option<(String, String)> {
    let (short, rest) = name.split_once(", ")?;
    let (word, year) = short.trim().rsplit_once(' ')?;
    let year = year.trim_start_matches(['\'', '‘', '’']);
    let fits = !rest.is_empty()
        && word.chars().count() <= 14
        && word.chars().filter(|c| c.is_uppercase()).count() >= 2
        && matches!(year.len(), 2 | 4)
        && year.bytes().all(|b| b.is_ascii_digit());
    let year = if year.len() == 2 {
        format!("'{year}")
    } else {
        year.to_string()
    };
    fits.then(|| (format!("{word} {year}"), rest.to_string()))
}

/// `Received: 3 May; accepted: 4 June`, which the class prints on its own.
fn without_steps(note: String, steps: &[(String, String)]) -> String {
    let mut rest = note.clone();
    let mut last = 0;
    for (word, date) in steps {
        let Some(at) = rest.find(date.as_str()).filter(|_| !date.is_empty()) else {
            return note;
        };
        let head = rest[..at].trim_end_matches([':', ' ', '~']);
        let small = head.to_lowercase();
        let Some(from) = small
            .ends_with(&word.to_lowercase())
            .then(|| head.len().checked_sub(word.len()))
            .flatten()
            .filter(|from| !word.is_empty() && rest.is_char_boundary(*from))
        else {
            return note;
        };
        rest.replace_range(from..at + date.len(), "");
        last = from;
    }
    if steps.is_empty() || last > rest.len() {
        return note;
    }
    // Nothing but the marks between them may be left, or whole sentences.
    let left = rest.trim_matches(|c: char| c.is_whitespace() || ".,;:/|·•–-".contains(c));
    left.to_string()
}

/// What ACM prints below the first column about rights and the conference.
fn rights(w: &mut Writer, event: &Event) -> String {
    let front = &w.paper.front;
    let lines = front
        .asides
        .iter()
        .cloned()
        .chain(front.unplaced.iter().map(parts::text_of));
    let licence = lines.into_iter().find_map(|line| creative_commons(&line));
    let mut out = match licence {
        Some(kind) => format!(
            "\\makeatletter\\def\\@ACM@copyright@check@cc{{}}\\makeatother \
             % older versions of the class refuse the licence\n\
             \\setcopyright{{cc}}\n\\setcctype{{{kind}}}\n"
        ),
        None => "\\setcopyright{acmlicensed} % TODO: ACM's rights form says which\n".into(),
    };
    if event.year.is_empty() {
        out.push_str("% \\copyrightyear{} \\acmYear{} % TODO: the year, unless it is this one\n");
    } else {
        let year = w.text(&event.year);
        out.push_str(&format!("\\copyrightyear{{{year}}}\n\\acmYear{{{year}}}\n"));
    }
    let journal = ["acmsmall", "acmlarge", "acmtog"]
        .iter()
        .any(|o| w.journal.options.contains(o));
    if journal {
        out.push_str(
            "% \\acmJournal{TODS} % TODO: the journal's short name, then \\acmVolume{}, \\acmNumber{},\n\
             % \\acmArticle{}, \\acmMonth{} and \\received{}\n",
        );
    }
    // The class says `In Proceedings of` itself.
    let mut name = event.name.trim_start_matches("Proceedings of ").to_string();
    let mut event = event.clone();
    if let (true, Some((short, rest))) = (event.short.is_empty(), acronym(&name)) {
        (event.short, name) = (short, rest);
        if let (true, Some((rest, place))) = (event.place.is_empty(), name.rsplit_once(", ")) {
            (name, event.place) = (rest.to_string(), place.to_string());
        }
    }
    // The class prints the short name in brackets behind the long one.
    let same = |t: &str| t.replace(['‘', '’'], "'");
    if let Some((long, rest)) = name.trim_end().rsplit_once(" (") {
        let short = rest.strip_suffix(')').map(same);
        if !event.short.is_empty() && short == Some(same(&event.short)) {
            name = long.to_string();
        }
    }
    // A journal needs no conference, so it gets no sample of one either.
    let known = !name.is_empty() || !event.short.is_empty();
    let whole = known && !event.date.is_empty() && !event.place.is_empty();
    if whole || !journal {
        let mut date = event.date.clone();
        if !date.is_empty() && !date.contains(&event.year) {
            date = format!("{date}, {}", event.year);
        }
        let mut gap = false;
        let mut field = |w: &mut Writer, value: &str, sample: &str| {
            gap |= value.is_empty();
            w.text(if value.is_empty() { sample } else { value })
        };
        // The class's own samples stand in for what is missing.
        let short = match (event.short.is_empty(), name.is_empty()) {
            (true, false) => w.text(&name),
            _ => field(w, &event.short, "Conference acronym 'XX"),
        };
        let name = field(w, &name, "Conference title");
        let date = field(w, &date, "Month 00–00, 0000");
        let place = field(w, &event.place, "City, Country");
        let todo = if gap { " % TODO: fill the gaps" } else { "" };
        out.push_str(&format!(
            "\\acmConference[{short}]{{{name}}}{{{date}}}{{{place}}}{todo}\n"
        ));
        out.push_str(&match event.isbn.as_str() {
            "" => "\\acmISBN{978-x-xxxx-xxxx-x/YY/MM} % TODO: from ACM's rights form\n".to_string(),
            isbn => format!("\\acmISBN{{{}}}\n", w.text(isbn)),
        });
    }
    out.push_str(&match event.doi.trim_start_matches("https://doi.org/") {
        "" => "\\acmDOI{10.1145/nnnnnnn.nnnnnnn} % TODO: from ACM's rights form\n\n".to_string(),
        doi => format!("\\acmDOI{{{}}}\n\n", w.text(doi)),
    });
    out
}

/// ACM's concepts with their weight, and the lines that are none.
fn concepts(lines: &[Inlines]) -> (Vec<(u16, String, String)>, Vec<Inlines>) {
    let mut found = Vec::new();
    let mut rest = Vec::new();
    for line in lines {
        let text = parts::text_of(line);
        let bare = text.trim();
        // `[500]Computer systems~Widgets`, as given to the template.
        if bare.starts_with("[500]") || bare.starts_with("[300]") || bare.starts_with("[100]") {
            for part in bare.split('[').filter(|p| !p.is_empty()) {
                let (weight, concept) = part.split_once(']').unwrap_or(("500", part));
                let (general, special) = concept.split_once('~').unwrap_or((concept, ""));
                let special = special.trim_matches([' ', ';', '.']);
                let weight = weight.parse().unwrap_or(500);
                found.push((weight, general.trim().into(), special.into()));
            }
            continue;
        }
        let head = bare.to_lowercase();
        let Some(list) = head
            .starts_with("ccs concepts")
            .then(|| bare.get("ccs concepts".len()..))
            .flatten()
            .map(|l| l.trim_start_matches([' ', ':', '.', '—']))
            .filter(|l| !l.is_empty())
        else {
            rest.push(line.clone());
            continue;
        };
        let mut emph = String::new();
        parts::emphasised(line, &mut emph);
        for part in list.split('•').filter(|p| !p.trim().is_empty()) {
            let part = part.trim_matches([' ', ';', '.']);
            let (general, specials) = part.split_once('→').unwrap_or((part, ""));
            for special in specials.split(';') {
                let special = special.trim();
                let weight = if !special.is_empty() && emph.contains(special) {
                    300
                } else {
                    500
                };
                found.push((weight, general.trim().into(), special.into()));
            }
        }
    }
    (found, rest)
}

/// The class stops at `\footnote` inside of a title.
pub fn without_notes(line: Inlines) -> (Inlines, Vec<Vec<crate::ir::Block>>) {
    let mut notes = Vec::new();
    let mut out = Vec::new();
    for inline in line {
        match inline {
            Inline::Footnote { body: note, .. } => notes.push(note),
            Inline::Link { url, body } => {
                let (body, own) = without_notes(body);
                out.push(Inline::Link { url, body });
                notes.extend(own);
            }
            Inline::Emph(body) => {
                let (body, own) = without_notes(body);
                out.push(Inline::Emph(body));
                notes.extend(own);
            }
            Inline::Strong(body) => {
                let (body, own) = without_notes(body);
                out.push(Inline::Strong(body));
                notes.extend(own);
            }
            other => out.push(other),
        }
    }
    (out, notes)
}

/// A town and the postal code before or behind it.
fn split_postcode(town: &str) -> Option<(&str, String)> {
    let code = |w: &&str| {
        w.contains(|c: char| c.is_ascii_digit())
            && (w.chars()).all(|c| c.is_ascii_digit() || c.is_ascii_uppercase() || c == '-')
    };
    let words: Vec<&str> = town.split(' ').collect();
    let before = words.iter().take_while(|w| code(w)).count();
    // `5700 XX Marnewater`
    let dutch = words.len() > 2
        && before == 1
        && words[0].len() == 4
        && words[1].len() == 2
        && words[1].bytes().all(|b| b.is_ascii_uppercase());
    let before = before + usize::from(dutch);
    let behind = words.iter().rev().take_while(|w| code(w)).count();
    let (name, found) = match (before, behind) {
        (1..=2, 0) => {
            let found = words[..before].join(" ");
            (town.get(found.len() + 1..)?, found)
        }
        (0, 1..=2) => {
            let found = words[words.len() - behind..].join(" ");
            (town.get(..town.len() - found.len() - 1)?, found)
        }
        _ => return None,
    };
    let digits = found.chars().filter(char::is_ascii_digit).count();
    let bare = !name.contains(|c: char| c.is_ascii_digit()) && !name.trim().is_empty();
    (bare && digits >= 2 && found.len() >= 4).then_some((name, found))
}

fn affiliation(w: &mut Writer, a: &crate::ir::Affiliation) -> String {
    let mut out = String::new();
    let mut institution = a.institution.as_str();
    let mut country = a.country.as_deref();
    let mut city = a.city.as_deref();
    if country.is_none() && a.city.is_none() {
        // `ETH Zurich, Zurich, Switzerland` in one string.
        if let Some((rest, last)) = institution.rsplit_once(", ") {
            if words::is_country(last) {
                institution = rest;
                country = Some(last);
            } else if !words::is_place(last) && !words::is_unit(last) {
                institution = rest;
                city = Some(last);
            }
        }
    }
    // `North University, Coastal Data Group` goes from the large to the small.
    let mut department = a.department.as_deref();
    if let (None, Some((house, unit))) = (department, institution.rsplit_once(", ")) {
        if words::is_small(unit) {
            department = Some(unit);
            institution = house;
        }
    }
    // `000025 Town, High Street, 8`; the class has given up `\streetaddress`,
    // so the street is told at the top.
    if let Some((town, _)) = city.and_then(|c| c.split_once(", ")) {
        city = Some(town);
    }
    // `Speech Group, Fernhill Audio, Leeds`: a house, or a street without number
    let house = a
        .address
        .as_deref()
        .filter(|p| !p.contains(|c: char| c.is_ascii_digit()));
    let whole = house.map(|h| format!("{institution}, {h}"));
    if let Some(whole) = whole
        .as_deref()
        .filter(|_| !words::is_street(a.address.as_deref().unwrap_or_default()))
    {
        institution = whole;
    }
    // `0371 Oslo`, `Cambridge CB2 1TN`, `MA 02139`
    let mut postcode = a.postcode.clone();
    let mut region = a.region.as_deref();
    for slot in [&mut city, &mut region] {
        if let (None, Some((name, code))) = (&postcode, slot.and_then(split_postcode)) {
            postcode = Some(code);
            *slot = Some(name);
        }
    }
    let mut field = |w: &mut Writer, name: &str, value: Option<&str>| {
        if let Some(value) = value.filter(|v| !v.is_empty()) {
            let value = w.text(value);
            out.push_str(&format!("  \\{name}{{{}}}\n", w.keep_case(value)));
        }
    };
    field(w, "department", department);
    field(w, "institution", Some(institution));
    field(w, "city", city);
    field(w, "state", region);
    field(w, "postcode", postcode.as_deref());
    match country {
        Some(country) => {
            field(w, "country", Some(country));
            if w.paper.cjk.is_some() && !country.is_ascii() && w.need("etoolbox") {
                // The class expands the name to see whether it is empty.
                w.define(
                    "\\pretocmd\\country{\\noexpandarg}{}{}\\apptocmd\\country{\\fullexpandarg}{}{}",
                );
            }
            format!("\\affiliation{{%\n{out}}}\n")
        }
        None => {
            no_country(w);
            format!("\\affiliation{{%\n{out}  \\nocountry % TODO: \\country{{}}\n}}\n")
        }
    }
}
