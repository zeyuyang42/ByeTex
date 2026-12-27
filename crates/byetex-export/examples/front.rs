//! `cargo run -p byetex-export --example front -- paper.typ…`: prints the title
//! page as we understand it, and how the body begins and ends.
use byetex_export::ir::{Block, Inline};
use byetex_export::lower::front::text::{block_text, plain, squeeze};

fn line(body: &[Inline]) -> String {
    let notes = body
        .iter()
        .filter(|i| matches!(i, Inline::Footnote { .. }))
        .count();
    let text = squeeze(&plain(body));
    if notes > 0 {
        format!("{text} [+{notes} footnotes]")
    } else {
        text
    }
}

fn short(block: &Block) -> String {
    let kind = format!("{block:?}");
    let kind = kind.split(['(', ' ', '{']).next().unwrap_or_default();
    let text: String = squeeze(&block_text(block)).chars().take(110).collect();
    format!("{kind}: {text}")
}

/// With `--words`: everything up to the first section, for counting words.
fn words(paper: &byetex_export::ir::Paper) {
    let f = &paper.front;
    println!("{}\n{}", line(&f.title), line(&f.subtitle));
    for a in &f.authors {
        println!("{} {:?} {:?}", a.name, a.email, a.orcid);
        println!("{}", a.note.as_deref().map(line).unwrap_or_default());
    }
    for a in &f.affiliations {
        for part in [
            &a.department,
            &Some(a.institution.clone()),
            &a.address,
            &a.city,
            &a.region,
            &a.postcode,
            &a.country,
        ] {
            println!("{}", part.as_deref().unwrap_or_default());
        }
    }
    f.abstract_
        .iter()
        .for_each(|b| println!("{}", block_text(b)));
    for l in f
        .keywords
        .iter()
        .chain([&f.date])
        .chain(&f.thanks)
        .chain(&f.unplaced)
    {
        println!("{}", line(l));
    }
    for block in &paper.body {
        if matches!(block, Block::Heading { .. }) {
            break;
        }
        println!("{}", block_text(block));
    }
}

fn main() {
    let only_words = std::env::args().any(|a| a == "--words");
    for path in std::env::args().skip(1).filter(|a| a != "--words") {
        println!("==== {path}");
        let paper = match byetex_export::read(path.as_ref(), &Default::default()) {
            Ok(paper) => paper,
            Err(err) => {
                println!("ERROR {err}");
                continue;
            }
        };
        if only_words {
            words(&paper);
            continue;
        }
        let f = &paper.front;
        println!("title: {}", line(&f.title));
        if !f.subtitle.is_empty() {
            println!("subtitle: {}", line(&f.subtitle));
        }
        for a in &f.authors {
            println!(
                "author: {} {:?} mail={} orcid={} url={}{}{} note={}",
                a.name,
                a.affiliations,
                a.email.as_deref().unwrap_or("-"),
                a.orcid.as_deref().unwrap_or("-"),
                a.url.as_deref().unwrap_or("-"),
                if a.corresponding { " CORR" } else { "" },
                if a.equal_contribution { " EQUAL" } else { "" },
                a.note.as_deref().map(line).unwrap_or_default(),
            );
        }
        for (i, a) in f.affiliations.iter().enumerate() {
            println!(
                "aff {i}: dep={:?} inst={:?} addr={:?} city={:?} reg={:?} zip={:?} country={:?}",
                a.department, a.institution, a.address, a.city, a.region, a.postcode, a.country
            );
        }
        for b in &f.abstract_ {
            println!("abstract {}", short(b));
        }
        let words: Vec<_> = f.keywords.iter().map(|k| line(k)).collect();
        println!("keywords: {}", words.join(" | "));
        if !f.date.is_empty() {
            println!("date: {}", line(&f.date));
        }
        for t in &f.thanks {
            println!("thanks: {}", line(t));
        }
        for t in &f.unplaced {
            println!("unplaced: {}", line(t));
        }
        for b in paper.body.iter().take(3) {
            println!("  body {}", short(b));
        }
        for b in paper.body.iter().rev().take(2).rev() {
            println!("  ...  {}", short(b));
        }
        for w in &paper.warnings {
            println!("  warn {w}");
        }
        for b in &paper.bib {
            println!("  bib {} ({} bytes)", b.name, b.text.len());
        }
    }
}
