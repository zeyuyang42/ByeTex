//! Lines of a title page that look like people or addresses and are neither:
//! the word over a note, the title in a second language, whoever helped, and
//! the publisher of a cover whose people come again with their own addresses.

use super::page::Item;
use super::tags::{Look, Tag};
use super::text::tokens;
use super::{people, words};

/// `Nota de los autores`, `Hinweis der Autorin`, `About the author`.
pub fn is_note_label(text: &str) -> bool {
    const NOTE: &[&str] = &[
        "note",
        "notes",
        "about",
        "nota",
        "notas",
        "sobre",
        "acerca",
        "hinweis",
        "hinweise",
        "anmerkung",
        "anmerkungen",
        "über",
        "ueber",
        "zur",
        "zum",
        "zu",
        "information",
        "informationen",
        "informations",
        "información",
        "informações",
        "informazioni",
        "informacja",
        "informacje",
        "remarque",
        "remarques",
        "à",
        "propos",
        "notice",
        "opmerking",
        "noot",
        "over",
        "merknad",
        "bemærkning",
        "om",
        "note",
        "sull",
        "sulla",
        "sugli",
        "sui",
        "o",
        "od",
        "poznámka",
        "nota",
        "об",
        "от",
        "сведения",
        "примечание",
        "biographical",
        "biography",
        "statement",
        "acknowledgment",
        "angaben",
    ];
    const WHO: &[&str] = &[
        "author",
        "authors",
        "autor",
        "autoren",
        "autorin",
        "autorinnen",
        "verfasser",
        "verfasserin",
        "verfassern",
        "verfasserinnen",
        "auteur",
        "auteurs",
        "autrice",
        "autrices",
        "auteure",
        "auteures",
        "autora",
        "autores",
        "autoras",
        "autore",
        "autori",
        "autorki",
        "autorze",
        "autorce",
        "autorów",
        "autorach",
        "autorka",
        "autora",
        "autorek",
        "forfatter",
        "forfatteren",
        "forfatterne",
        "författare",
        "författaren",
        "författarna",
        "tekijä",
        "autorech",
        "autorovi",
        "автор",
        "автора",
        "авторов",
        "авторе",
        "авторах",
        "yazar",
    ];
    const BETWEEN: &[&str] = &[
        "the", "of", "from", "by", "on", "to", "de", "del", "della", "degli", "delle", "la", "los",
        "las", "les", "le", "des", "du", "l", "dell", "der", "die", "das", "den", "dem", "van",
        "von", "zu", "do", "da", "dos", "das", "el", "fra", "från", "til", "till", "s", "o", "od",
        "for", "en", "à", "propos", "a",
    ];
    let line = text.trim().trim_end_matches([':', '.', ' ']);
    let list = tokens(&line.replace(['’', '\''], " "));
    let is = |all: &[&str], w: &String| all.contains(&w.as_str());
    (2..=6).contains(&list.len())
        && !line.contains([',', '@', ';'])
        && list.iter().any(|w| is(NOTE, w))
        && list.iter().any(|w| is(WHO, w))
        && list
            .iter()
            .all(|w| is(NOTE, w) || is(WHO, w) || is(BETWEEN, w))
}

/// Tells such lines from people and addresses.
pub fn read(items: &mut [Item], looks: &[Look], tags: &mut [Tag]) {
    told_in_turn(items, looks, tags);
    no_address(items, looks, tags);
    labels(items, looks, tags);
    other_titles(items, looks, tags);
    helpers(looks, tags);
    listed_again(items, looks, tags);
}

/// `Discussant: Cid Dee, Old Museum`, `Data and code: Harbour Archive`,
/// `Winner of the Tarn University Essay Prize`: the first words say that this
/// is something else.
fn is_headed(text: &str) -> bool {
    const PRIZE: &[&str] = &[
        "winner",
        "winning",
        "awarded",
        "finalist",
        "shortlisted",
        "recipient",
        "laureate",
        "lauréat",
        "lauréate",
        "ganador",
        "ganadora",
        "vincitore",
        "vincitrice",
        "preisträger",
        "preisträgerin",
        "ausgezeichnet",
        "premiado",
        "premiada",
    ];
    if let Some((head, said)) = text.split_once(": ") {
        let all = tokens(head);
        let short = head.chars().filter(|c| c.is_alphabetic()).count() < 4;
        return !short
            && all.len() <= 4
            && !said.trim().is_empty()
            && !words::is_place(head)
            && !words::is_firm(head)
            && !(head.contains(' ') && words::is_name(head))
            && !head.contains(|c: char| c.is_ascii_digit());
    }
    // `Being the Sixth Harbour College Lecture`, `Version for the Old Museum`
    const FIRST: &[&str] = &["version", "being", "draft", "revised", "slides", "handout"];
    const LAST: &[&str] = &[
        "lecture",
        "lectures",
        "prize",
        "award",
        "awards",
        "medal",
        "conference",
        "symposium",
        "colloquium",
        "anniversary",
        "festschrift",
    ];
    let all = tokens(text);
    let is = |w: Option<&String>, list: &[&str]| w.is_some_and(|w| list.contains(&w.as_str()));
    is(all.first(), PRIZE) || all.len() > 2 && (is(all.first(), FIRST) || is(all.last(), LAST))
}

/// Lines with the name of a house in them that say something else than where
/// somebody works.
fn no_address(items: &[Item], looks: &[Look], tags: &mut [Tag]) {
    let title: Vec<usize> = (0..tags.len()).filter(|&i| tags[i] == Tag::Title).collect();
    let words = |i: usize| tokens(looks[i].text.trim());
    let named = |tags: &[Tag], i: usize| tags[..i].contains(&Tag::Names);
    for at in 0..tags.len() {
        let free = matches!(
            tags[at],
            Tag::Place | Tag::Names | Tag::Contact | Tag::Subtitle
        );
        if !free || items[at].line().is_none() {
            continue;
        }
        let text = looks[at].text.trim();
        // The text uses the short forms, so the reader needs them.
        if is_legend(text) {
            tags[at] = Tag::Note;
            continue;
        }
        if is_source(text) && (named(tags, at) || tags[at] == Tag::Subtitle) {
            tags[at] = Tag::Label;
            continue;
        }
        if tags[at] == Tag::Subtitle || looks[at].mark.is_some() || looks[at].mail {
            continue;
        }
        // `Bee: North College`
        let head = tokens(text.split(": ").next().unwrap_or_default());
        let person = (0..tags.len())
            .any(|i| i != at && tags[i] == Tag::Names && head.iter().any(|h| words(i).contains(h)));
        if tags[at] == Tag::Place && looks[at].head.is_none() && !person && is_headed(text) {
            tags[at] = Tag::Label;
            continue;
        }
        // The title once more, over the text on the next page
        let own = words(at);
        let again = |t: usize| t + 1 < at && own.len() > 1 && words(t) == own;
        let titled = |t: &usize| matches!(tags[*t], Tag::Title | Tag::Subtitle);
        // and in one line what stands in two on the first
        let whole: Vec<String> = (0..at).filter(titled).flat_map(words).collect();
        let joined = own.len() > 3 && whole == own;
        if joined || (0..at).filter(titled).any(again) {
            tags[at] = Tag::Label;
            continue;
        }
        // `Ann Bee is a curator at the Old Museum.` says where she works.
        let of_person = (0..tags.len()).any(|i| {
            let name = words(i);
            i != at && tags[i] == Tag::Names && name.iter().any(|n| n.len() > 3 && own.contains(n))
        });
        if tags[at] == Tag::Place && !of_person && says_something(text) {
            tags[at] = Tag::Note;
            continue;
        }
        // `Night Shifts at the Institute of Technology` between title and names
        let above = at > 0 && tags[at - 1] == Tag::Title;
        let below = tags[at + 1..].iter().position(|t| *t == Tag::Names);
        let housed = below.is_some_and(|n| tags[at + 1 + n..].contains(&Tag::Place));
        if tags[at] == Tag::Place && above && housed && tells_of_house(text) {
            tags[at] = Tag::Subtitle;
        }
    }
    // A line that comes back below the second title belongs to the first one.
    for at in 1..tags.len() {
        let own = words(at);
        if tags[at] != Tag::Place || tags[at - 1] != Tag::Title || own.len() < 4 {
            continue;
        }
        let again = (at + 1..tags.len()).find(|&i| tags[i] == Tag::Place && words(i) == own);
        let below = |i: usize| title.iter().any(|&t| t < at && words(t) == words(i - 1));
        if let Some(again) = again.filter(|&i| below(i)) {
            tags[at] = Tag::Subtitle;
            tags[again] = Tag::Label;
        }
    }
}

/// `Abbreviations: HCA = Harbour City Archive; LM = Lorne Museum`, or the same
/// with colons: what short forms stand for.
pub fn is_legend(text: &str) -> bool {
    const LEGEND: &[&str] = &[
        "abbreviation",
        "abkürzung",
        "abbreviazion",
        "abréviation",
        "abreviatur",
        "abreviaç",
        "sigle",
        "sigla",
        "siglen",
        "skrót",
        "förkortning",
        "forkortels",
        "afkorting",
        "zkratk",
        "сокращени",
        "kısaltma",
        "lyhenteet",
        "legend",
        "legende",
        "légende",
        "leyenda",
        "notation",
    ];
    let head = text.split([':', '.']).next().unwrap_or_default();
    let list = tokens(head);
    let headed = head.len() < text.len()
        && (1..=3).contains(&list.len())
        && list.iter().any(|w| LEGEND.iter().any(|l| w.starts_with(l)));
    let is_short = |w: &str| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        let large = w.chars().filter(|c| c.is_uppercase()).count();
        (2..=7).contains(&w.chars().count()) && large > 1 && large * 2 > w.chars().count()
    };
    // `Ann Bee (ORCID: …); Cid Dee (ORCID: …)` explains nothing.
    const IDS: &[&str] = &[
        "ORCID", "ID", "MAIL", "EMAIL", "TEL", "URL", "DOI", "ISNI", "FAX",
    ];
    let keys = |sign: &str| {
        let before = text.match_indices(sign).map(|(at, _)| &text[..at]);
        let last = before.filter_map(|b| b.split_whitespace().last());
        let last = last.filter(|w| is_short(w));
        let bare = last.map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()));
        let mut all: Vec<String> = bare.map(|w| w.replace('-', "").to_uppercase()).collect();
        all.retain(|w| !IDS.contains(&w.as_str()));
        all.sort_unstable();
        all.dedup();
        all.len()
    };
    // `TNM – Tarn Net Museum; …`: the first letters of what follows
    let spelt = text.split(';').all(|part| {
        part.split_once(" – ").is_some_and(|(key, long)| {
            let first = long.split_whitespace().filter_map(|w| w.chars().next());
            let first: String = first.filter(|c| c.is_uppercase()).collect();
            key.trim() == first && first.chars().count() > 1
        })
    });
    let contact = text.contains('@') || text.contains("://");
    headed
        || spelt
        || keys(" = ") > 0
        || text.matches(" = ").count() > 1
        || !contact && keys(": ") > 1
}

/// `from The Organ Works of Casimir Holm`, `aus: Lampen im Regen`, `Chapter 3 of
/// A Study of Brass`: the larger work.
pub fn is_source(text: &str) -> bool {
    const FROM: &[&str] = &[
        "from ",
        "aus ",
        "aus: ",
        "tiré de ",
        "tirée de ",
        "tiré d’",
        "extrait de ",
        "extrait d’",
        "extrait du ",
        "extraído de ",
        "extraída de ",
        "tratto da ",
        "tratta da ",
        "estratto da ",
        "taken from ",
        "excerpted from ",
        "uit ",
        "uit: ",
        "ur ",
    ];
    const PART: &[&str] = &[
        "chapter",
        "kapitel",
        "chapitre",
        "capítulo",
        "capitolo",
        "rozdział",
        "hoofdstuk",
        "part",
        "teil",
        "partie",
        "parte",
    ];
    let bare = text.trim_start_matches(['(', '[']);
    let from = FROM.iter().find_map(|f| bare.strip_prefix(f));
    let house = |t: &str| words::is_place(t) || words::is_country(t);
    // `aus Lindach` is where somebody comes from, `taken from` never is.
    let taken = !["from ", "aus ", "uit ", "ur "]
        .iter()
        .any(|f| bare.starts_with(f));
    if from.is_some_and(|r| taken || !house(r) || r.contains(|c: char| c.is_ascii_digit())) {
        return true;
    }
    let list = tokens(bare);
    let [part, number, of, _, ..] = list.as_slice() else {
        return false;
    };
    let counted = number.bytes().all(|b| b.is_ascii_digit())
        || number.chars().all(|c| "ivxlc".contains(c))
        || [
            "one", "two", "three", "four", "five", "six", "seven", "eight",
        ]
        .contains(&number.as_str());
    let of = [
        "of", "from", "aus", "von", "des", "der", "de", "du", "di", "da", "del", "z", "uit",
    ]
    .contains(&of.as_str());
    PART.contains(&part.as_str()) && counted && of
}

/// `Manuscripts in the Harbour City Archive are cited by folio.`
fn says_something(text: &str) -> bool {
    const VERBS: &[&str] = &[
        "is", "are", "was", "were", "has", "have", "wird", "werden", "wurde", "wurden", "ist",
        "sind", "sont", "est", "fut", "son", "fueron", "sono", "è", "são", "foi", "foram", "fue",
    ];
    const WHO: &[&str] = &[
        "author",
        "authors",
        "autor",
        "autorin",
        "autoren",
        "auteur",
        "auteurs",
        "autrice",
        "autora",
        "autores",
        "autore",
        "autori",
        "verfasser",
        "verfasserin",
        "both",
        "beide",
        "he",
        "she",
        "they",
        "er",
        "sie",
        "il",
        "elle",
        "we",
        "i",
    ];
    let list = tokens(text);
    let first: Vec<&str> = text.split_whitespace().take(2).collect();
    let small = text.split_whitespace();
    let small = small.filter(|w| w.starts_with(char::is_lowercase)).count();
    text.ends_with('.')
        && (words::is_sentence(text) || small > 3 && !text.contains(','))
        && list.iter().skip(1).any(|w| VERBS.contains(&w.as_str()))
        && !list.iter().any(|w| WHO.contains(&w.as_str()))
        && !words::is_given(&first.join(" "))
}

/// `Night Shifts at the Institute of Technology`: what is told of a house, and
/// not the house. `Research Group at the University of X` is one.
fn tells_of_house(text: &str) -> bool {
    const AT: &[&str] = &[
        " at the ",
        " in the ",
        " in a ",
        " of the ",
        " an der ",
        " im ",
        " am ",
        " in der ",
        " in einem ",
        " in einer ",
        " à l’",
        " à la ",
        " au ",
        " dans ",
        " en la ",
        " en el ",
        " en un ",
        " nella ",
        " nell’",
        " na ",
        " no ",
    ];
    let cut = AT.iter().filter_map(|a| text.find(a)).min();
    cut.is_some_and(|at| {
        let head = &text[..at];
        !is_somewhere(head) && !words::is_given(head) && !head.contains(',')
    })
}

/// `Bee: North College (bee@x.org); Dee: Old Museum`: a note that tells of each
/// in turn, whatever the houses in it look like.
fn told_in_turn(items: &[Item], looks: &[Look], tags: &mut [Tag]) {
    let mut names: Vec<String> = Vec::new();
    for at in 0..tags.len() {
        if tags[at] == Tag::Names {
            let all = items[at].line().map(|l| people::persons(&l.body));
            let all = all.unwrap_or_default();
            names.extend(all.iter().filter_map(|p| tokens(&p.author.name).pop()));
        }
        let text = &looks[at].text;
        let free = matches!(tags[at], Tag::Place | Tag::Contact | Tag::Label);
        if !free || names.len() < 2 || !text.contains(':') {
            continue;
        }
        let labels = text.match_indices(": ").filter(|(colon, _)| {
            let last = tokens(&text[..*colon]).pop();
            last.is_some_and(|w| names.contains(&w))
        });
        if labels.count() > 1 {
            tags[at] = Tag::Note;
        }
    }
}

fn is_imprint_word(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "publisher",
        "publishers",
        "published by",
        "printed by",
        "printer",
        "imprint",
        "impressum",
        "verlag",
        "herausgeber",
        "herausgeberin",
        "éditeur",
        "imprimeur",
        "uitgever",
        "drukker",
        "editora",
        "editorial",
        "editore",
        "wydawca",
        "utgiver",
        "utgivare",
        "udgiver",
        "vydavatel",
        "nakladatel",
        "издатель",
    ];
    let word = text.trim().trim_end_matches(':').to_lowercase();
    WORDS.contains(&word.as_str())
}

fn labels(items: &[Item], looks: &[Look], tags: &mut [Tag]) {
    let free = |t: Tag| {
        matches!(
            t,
            Tag::Names | Tag::Place | Tag::Contact | Tag::Subtitle | Tag::Note | Tag::Label
        )
    };
    for at in 0..tags.len() {
        if !free(tags[at]) || items[at].line().is_none() {
            continue;
        }
        let text = looks[at].text.trim();
        if is_note_label(text) {
            tags[at] = Tag::Label;
            continue;
        }
        // `Publisher` over a house and its street
        if is_imprint_word(text) {
            let par = items[at].par;
            let run = (at..tags.len()).take_while(|&i| items[i].par == par && free(tags[i]));
            for i in run.collect::<Vec<_>>() {
                tags[i] = Tag::Label;
            }
            continue;
        }
        // `Informacja o autorce. Doktorantka w Zakładzie Pedagogiki.`
        let run_in = [". ", ": ", " — ", " – "]
            .iter()
            .filter_map(|s| text.split_once(s))
            .any(|(word, _)| is_note_label(word));
        if run_in && matches!(tags[at], Tag::Names | Tag::Place | Tag::Contact) {
            tags[at] = Tag::Note;
        }
    }
}

/// `Titel in englischer Sprache: …`, `English title: …`
fn names_a_title(text: &str) -> bool {
    const TITLE: &[&str] = &[
        "title",
        "titel",
        "titre",
        "título",
        "titulo",
        "titolo",
        "tytuł",
        "tittel",
        "název",
        "название",
        "başlık",
        "otsikko",
    ];
    text.split_once(':').is_some_and(|(word, rest)| {
        let list = tokens(word);
        (1..=5).contains(&list.len())
            && !rest.trim().is_empty()
            && list.iter().any(|w| TITLE.contains(&w.as_str()))
    })
}

/// Whether the words before the first colon or full stop could be somebody or
/// a house.
pub fn is_somewhere(text: &str) -> bool {
    let text = text.trim();
    words::is_place(text)
        || words::is_unit(text)
        || words::is_house(text)
        || words::is_firm(text)
        || words::is_street(text)
        || words::is_address(text)
        || words::is_country(text)
        || words::is_independent(text)
        || words::is_post(text)
        || words::head(text).is_some()
        || words::lead(text).is_some()
        || words::is_kind_of_text(text)
}

fn script(text: &str) -> Option<bool> {
    let first = text.chars().find(|c| c.is_alphabetic())?;
    Some(first.is_ascii() || ('\u{c0}'..='\u{24f}').contains(&first))
}

/// Whether a line says the title once more in a second language, where an
/// address could stand.
pub fn is_other_title(items: &[Item], looks: &[Look], tags: &[Tag], at: usize) -> bool {
    let look = &looks[at];
    let text = look.text.trim();
    let said = look.mark.is_some() || look.marked || look.mail || look.orcid || look.byline;
    if said || look.country || look.street || items[at].line().is_none() {
        return false;
    }
    let first = [": ", ". ", "? ", "! ", " : "]
        .iter()
        .filter_map(|s| text.split_once(s).map(|(a, _)| a))
        .min_by_key(|a| a.len());
    let parted = first.is_some_and(|f| {
        let list: Vec<&str> = f.split_whitespace().collect();
        list.len() > 1
            && list
                .iter()
                .skip(1)
                .any(|w| w.starts_with(char::is_lowercase))
            && !f.contains([',', '@'])
            && !is_somewhere(f)
            && !words::is_name(f)
    });
    // `Reeds and rent` ends in a word that is no name.
    let last = text.split_whitespace().last().unwrap_or_default();
    let common = last.chars().count() > 3 && last.chars().all(char::is_lowercase);
    let joint = [" and ", " und ", " et ", " y ", " e ", " en ", " i "];
    let phrase = common
        && joint.iter().any(|w| text.contains(w))
        && !text.contains([',', '@'])
        && !is_somewhere(text)
        && !words::is_role(text)
        && !words::is_post(text);
    if parted || phrase {
        return true;
    }
    let main: String = (0..tags.len())
        .filter(|&i| matches!(tags[i], Tag::Title | Tag::Subtitle))
        .map(|i| looks[i].text.clone() + " ")
        .collect();
    let foreign = match (script(&main), script(text)) {
        (Some(a), Some(b)) if a != b => true,
        _ => words::language(&main)
            .zip(words::language(text))
            .is_some_and(|(a, b)| a != b),
    };
    // `Tides in Narrow Bays`, `The Song of the Radiators in University Buildings`
    let list: Vec<&str> = text.split_whitespace().collect();
    let small = list
        .iter()
        .skip(1)
        .any(|w| w.starts_with(char::is_lowercase));
    let article = ["The", "A", "An", "On", "How", "Why"].contains(list.first().unwrap_or(&""));
    let house = is_somewhere(text) && !(article && list.len() > 5);
    foreign && list.len() > 2 && small && !text.contains(',') && !house && !words::is_name(text)
}

/// `English title: …` in front of it
fn other_titles(items: &[Item], looks: &[Look], tags: &mut [Tag]) {
    for at in 0..tags.len() {
        let free = matches!(tags[at], Tag::Place | Tag::Names) && items[at].line().is_some();
        let below = || {
            tags[at] == Tag::Place
                && tags[..at].contains(&Tag::Abstract)
                && is_other_title(items, looks, tags, at)
        };
        if free && (names_a_title(looks[at].text.trim()) || below()) {
            tags[at] = Tag::Label;
        }
    }
}

/// A heading of its own below the names or the summary, such as `Notation` over
/// a list of signs: a part of the paper that the template sets, and no note on
/// the title.
pub fn own_parts(items: &[Item], looks: &[Look], tags: &mut [Tag]) {
    let headed = |i: usize| items[i].line().is_some_and(|l| l.heading.is_some());
    let said = |i: usize| looks[i].lead.is_some() || looks[i].head.is_some();
    let mut at = 0;
    while at < tags.len() {
        let above = &tags[..at];
        let below = above.contains(&Tag::Title)
            && (above.contains(&Tag::Abstract) || above.contains(&Tag::Names));
        let loose = matches!(
            tags[at],
            Tag::Note | Tag::Label | Tag::Place | Tag::Abstract
        );
        if !(below && loose && headed(at) && !said(at) && !looks[at].part) {
            at += 1;
            continue;
        }
        let run = (at + 1..tags.len()).take_while(|&i| {
            let own = matches!(tags[i], Tag::Abstract | Tag::Note | Tag::Label | Tag::Extra);
            own && !headed(i) && !said(i) && !looks[i].mail
        });
        let end = at + 1 + run.count();
        if end > at + 1 {
            tags[at..end].fill(Tag::Extra);
        }
        at = end;
    }
}

/// `With contributions by Ann Bee` names none of the authors if somebody else
/// is said to have made the paper.
fn helpers(looks: &[Look], tags: &mut [Tag]) {
    let help = |i: usize| {
        let text = looks[i].text.trim();
        words::together(text).is_some_and(|r| r.start == 0 && r.end > 0)
    };
    let other = (0..tags.len()).any(|i| {
        !help(i) && (tags[i] == Tag::Names || super::proof::credit(&looks[i].text).is_some())
    });
    for at in 0..tags.len() {
        if other && tags[at] == Tag::Names && help(at) && looks[at].text.contains(" by ") {
            tags[at] = Tag::Label;
        }
    }
}

/// A cover names the people, and further down each of them comes again over an
/// address: they are read there. Without this, a cover would give the first of
/// them whatever stands between the two lists.
fn listed_again(items: &[Item], looks: &[Look], tags: &mut [Tag]) {
    let persons = |i: usize| -> Vec<String> {
        let all = items[i].line().map(|l| people::persons(&l.body));
        let all = all.unwrap_or_default();
        all.iter()
            .map(|p| tokens(&p.author.name).join(" "))
            .collect()
    };
    let housed = |i: usize| {
        let near = |n: usize| {
            items[n].cell == items[i].cell
                && (items[n].cell.is_some() || items[n].par <= items[i].par + 1)
        };
        (i + 1..tags.len())
            .take_while(|&n| near(n) && tags[n] != Tag::Names)
            .any(|n| tags[n] == Tag::Place)
    };
    let own: Vec<(usize, String)> = (0..tags.len())
        .filter(|&i| tags[i] == Tag::Names && housed(i))
        .filter_map(|i| Some((i, persons(i).pop().filter(|_| persons(i).len() == 1)?)))
        .collect();
    let bare = |i: usize| {
        let look = &looks[i];
        tags[i] == Tag::Names && !look.marked && !look.mail && !look.orcid && !housed(i)
    };
    let again: Vec<usize> = (0..tags.len())
        .filter(|&i| bare(i))
        .filter(|&i| {
            let all = persons(i);
            let below = |p: &String| p.contains(' ') && own.iter().any(|(n, o)| *n > i && o == p);
            !all.is_empty() && all.iter().all(below)
        })
        .collect();
    // All of them, or the first list says more.
    let above: Vec<String> = again.iter().flat_map(|&i| persons(i)).collect();
    if own.iter().all(|(_, o)| above.contains(o)) {
        for i in again {
            tags[i] = Tag::Label;
        }
    }
}
