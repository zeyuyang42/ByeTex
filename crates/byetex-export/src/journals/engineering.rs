//! Aerospace, civil and optical engineering.

use super::{parts, word, Citations, Journal, Words, BASE};
use crate::write::Writer;

const WORDS: Words = Words {
    figure: word("Fig.", "Figure"),
    table: word("Table", "Table"),
    section: word("Section", "Section"),
    equation: word("Eq.", "Equation"),
};

pub static JOURNALS: &[Journal] = &[
    Journal {
        id: "aiaa",
        name: "AIAA conference papers",
        publisher: "AIAA",
        class: "aiaa-tc",
        bib_style: "aiaa",
        provides: &[
            "array", "fancyhdr", "graphicx", "ifthen", "lastpage", "overcite", "setspace",
        ],
        clashes: &["cite", "natbib"],
        words: WORDS,
        front: aiaa,
        ..BASE
    },
    Journal {
        id: "asce",
        name: "ASCE journals (civil engineering), manuscript",
        publisher: "ASCE",
        class: "ascelike",
        options: "Journal",
        // The class names its style itself.
        bib_style: "",
        citations: Citations::Natbib { author_year: true },
        natbib: "round",
        provides: &["lineno", "setspace"],
        words: WORDS,
        front: asce,
        ..BASE
    },
    Journal {
        id: "spie",
        name: "SPIE proceedings",
        publisher: "SPIE",
        class: "spie",
        bib_style: "spiebib",
        provides: &["cite", "ifthen"],
        clashes: &["amsthm", "natbib"],
        theorems: &["theorem", "lemma", "definition"],
        words: WORDS,
        front: spie,
        ..BASE
    },
];

fn aiaa(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::new();
    let title = parts::title(w);
    let funding = parts::notes_thanks(w);
    out.push_str(&format!("\\title{{{title}{funding}}}\n"));
    let mut blocks = Vec::new();
    for group in parts::groups(&front.authors) {
        let names: Vec<String> = group
            .iter()
            .map(|a| {
                let thanks = parts::thanks(w, a, parts::Say::ALL);
                // The command would swallow the space after it.
                let end = if thanks.is_empty() { "" } else { "{}" };
                format!("{}{thanks}{end}", w.name(&a.name))
            })
            .collect();
        let mut block = parts::enumerate(w, &names);
        let places: Vec<String> = group[0]
            .affiliations
            .iter()
            .map(|&i| w.affiliation(i))
            .collect();
        for place in places {
            block.push_str(&format!("\\\\\n  {{\\normalsize\\itshape {place}}}"));
        }
        blocks.push(block);
    }
    out.push_str(&format!(
        "\\author{{%\n  {}}}\n",
        blocks.join("\n  \\and\n  ")
    ));
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::abstract_env(w));
    if let Some(keywords) = parts::keywords(w, ", ") {
        let word = w.keywords_word();
        out.push_str(&format!("\\noindent\\textbf{{{word}:}} {keywords}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn asce(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::new();
    let short = parts::short_authors(w);
    out.push_str(&format!("\\NameTag{{{short}}}\n"));
    let title = parts::title(w);
    out.push_str(&format!("\\title{{{title}}}\n"));
    let mut names = Vec::new();
    let notes = parts::notes(w);
    let funding: String = notes
        .iter()
        .map(|n| format!("\\textsuperscript{{,}}\\thanks{{{n}}}"))
        .collect();
    for author in &front.authors {
        let mut say: Vec<String> = author
            .affiliations
            .iter()
            .map(|&i| parts::stop(&w.affiliation(i)))
            .collect();
        say.extend(parts::remarks(w, author, parts::Say::ALL));
        let note = if say.is_empty() {
            String::new()
        } else {
            format!("\\thanks{{{}}}", say.join(" "))
        };
        names.push(format!("{}{note}", w.name(&author.name)));
    }
    out.push_str(&format!(
        "\\author{{{}{funding}}}\n\\maketitle\n\n",
        names.join(" \\and\n")
    ));
    out.push_str(&parts::abstract_env(w));
    if let Some(keywords) = parts::keywords(w, ", ") {
        out.push_str(&format!("\\KeyWords{{{keywords}}}\n\n"));
    }
    out.push_str(&parts::unplaced(w));
    out
}

fn spie(w: &mut Writer) -> String {
    let paper = w.paper;
    let front = &paper.front;
    let mut out = String::new();
    let title = parts::title(w);
    // The class's own title font has no accented letters.
    let title = if title.is_ascii() {
        title
    } else {
        format!("\\fontsize{{16pt}}{{19.2pt}}\\normalfont\\bfseries {title}")
    };
    out.push_str(&format!("\\title{{{title}}}\n"));
    let names: Vec<String> = front
        .authors
        .iter()
        .map(|a| {
            let marks = parts::letters(a);
            let mark = if marks.is_empty() {
                marks
            } else {
                format!("\\supit{{{marks}}}")
            };
            format!("{}{mark}", w.name(&a.name))
        })
        .collect();
    let mut block = parts::enumerate(w, &names);
    if !front.affiliations.is_empty() {
        let places: Vec<String> = (0..front.affiliations.len())
            .map(|i| format!("\\supit{{{}}}{}", parts::letter(i), w.affiliation(i)))
            .collect();
        block.push_str(&format!("\n\\skiplinehalf\n{}", places.join("; \\\\\n")));
    }
    out.push_str(&format!("\\author{{{block}}}\n"));
    let mut info = Vec::new();
    for author in &front.authors {
        let notes = parts::remarks(w, author, parts::Say::ALL);
        if !notes.is_empty() {
            let name = w.text(&parts::initials(&author.name));
            info.push(format!("{name}: {}", notes.join(" ")));
        }
    }
    info.extend(parts::notes(w));
    if !info.is_empty() {
        out.push_str(&format!("\\authorinfo{{{}}}\n", info.join("\\\\\n")));
    }
    out.push_str("\\maketitle\n\n");
    out.push_str(&parts::abstract_env(w));
    out.push_str(&parts::keywords_command(w, ", "));
    out.push('\n');
    out.push_str(&parts::unplaced(w));
    out
}
