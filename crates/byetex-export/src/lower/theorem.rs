//! Theorems, however the author made them.
//!
//! Typst has no theorem element. Papers build them from figures of a custom
//! kind or from plain blocks, and print the heading themselves: "**Theorem 3**
//! (Name)**.** …". The class prints that heading in LaTeX, so it is read here,
//! taken off the text and turned into a word, a number and a name.

use crate::ir::{Align, Block, Inline, Inlines, Theorem};

/// Environment family by the word that names it, in the languages papers use.
const WORDS: &[(&str, &[&str])] = &[
    (
        "theorem",
        &[
            "theorem",
            "thm",
            "satz",
            "théorème",
            "theoreme",
            "teorema",
            "stelling",
            "sats",
            "sætning",
            "twierdzenie",
            "věta",
            "теорема",
            "θεώρημα",
            "定理",
        ],
    ),
    (
        "lemma",
        &[
            "lemma",
            "hilfssatz",
            "lemme",
            "lema",
            "lemat",
            "лемма",
            "λήμμα",
            "引理",
            "補題",
        ],
    ),
    (
        "corollary",
        &[
            "corollary",
            "korollar",
            "folgerung",
            "corollaire",
            "corolario",
            "corollario",
            "corolário",
            "gevolg",
            "wniosek",
            "důsledek",
            "следствие",
            "推论",
            "系",
        ],
    ),
    (
        "proposition",
        &[
            "proposition",
            "prop",
            "proposición",
            "proposizione",
            "proposição",
            "propositie",
            "предложение",
            "утверждение",
            "命题",
            "命題",
        ],
    ),
    (
        "conjecture",
        &[
            "conjecture",
            "vermutung",
            "conjetura",
            "congettura",
            "гипотеза",
            "猜想",
        ],
    ),
    (
        "definition",
        &[
            "definition",
            "définition",
            "definición",
            "definizione",
            "definição",
            "definitie",
            "definice",
            "definicja",
            "определение",
            "ορισμός",
            "定义",
            "定義",
        ],
    ),
    (
        "example",
        &[
            "example",
            "beispiel",
            "exemple",
            "ejemplo",
            "esempio",
            "exemplo",
            "voorbeeld",
            "przykład",
            "пример",
            "例",
        ],
    ),
    (
        "remark",
        &[
            "remark",
            "bemerkung",
            "anmerkung",
            "remarque",
            "observación",
            "osservazione",
            "observação",
            "opmerking",
            "uwaga",
            "замечание",
            "注",
        ],
    ),
    ("axiom", &["axiom", "axiome", "axioma", "аксиома"]),
    (
        "claim",
        &["claim", "behauptung", "affirmation", "afirmación"],
    ),
    (
        "assumption",
        &[
            "assumption",
            "annahme",
            "voraussetzung",
            "supuesto",
            "предположение",
            "假设",
        ],
    ),
    (
        "hypothesis",
        &[
            "hypothesis",
            "hypothese",
            "hypothèse",
            "hipótesis",
            "ipotesi",
        ],
    ),
    ("notation", &["notation", "notación", "notazione"]),
    (
        "property",
        &["property", "eigenschaft", "propriété", "propiedad"],
    ),
    ("observation", &["observation", "beobachtung"]),
    ("fact", &["fact", "tatsache", "fait"]),
    ("result", &["result", "ergebnis", "résultat", "resultado"]),
    ("problem", &["problem", "problème", "problema"]),
    (
        "exercise",
        &["exercise", "aufgabe", "exercice", "ejercicio"],
    ),
    ("note", &["note", "notiz"]),
    ("condition", &["condition", "bedingung"]),
    ("criterion", &["criterion", "kriterium", "critère"]),
    ("question", &["question", "frage"]),
    ("construction", &["construction", "konstruktion"]),
    ("postulate", &["postulate", "postulat"]),
    ("principle", &["principle", "prinzip", "principe"]),
];

const PROOFS: &[&str] = &[
    "proof",
    "beweis",
    "beweisskizze",
    "démonstration",
    "demonstration",
    "preuve",
    "demostración",
    "prueba",
    "dimostrazione",
    "demonstração",
    "prova",
    "bewijs",
    "bevis",
    "dowód",
    "důkaz",
    "доказательство",
    "απόδειξη",
    "证明",
    "証明",
    "beweisidee",
    "skizze des beweises",
    "esquisse de preuve",
    "esquisse de la preuve",
    "esquisse de la démonstration",
    "idée de la preuve",
    "idée de la démonstration",
    "esbozo de la demostración",
    "esbozo de la prueba",
    "idea de la demostración",
    "schizzo della dimostrazione",
    "idea della dimostrazione",
    "idea of proof",
    "idea of the proof",
    "sketch of proof",
    "sketch of the proof",
];

/// The environment family a word stands for: `Satz` → `theorem`.
pub fn family(word: &str) -> Option<&'static str> {
    let word = word.trim().to_lowercase();
    if PROOFS.contains(&word.as_str()) {
        return Some("proof");
    }
    WORDS
        .iter()
        .find(|(_, words)| words.contains(&word.as_str()))
        .map(|(family, _)| *family)
}

/// An environment name for a word without a family.
pub fn slug(word: &str) -> String {
    let plain = |c: char| match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        c => c,
    };
    let name: String = word
        .to_lowercase()
        .chars()
        .map(plain)
        .filter(char::is_ascii_alphabetic)
        .collect();
    if name.is_empty() {
        "statement".into()
    } else {
        name
    }
}

/// What a printed heading says.
#[derive(Debug, Default)]
pub struct Head {
    pub word: String,
    pub number: Option<String>,
    pub name: Option<Inlines>,
}

/// Reads "Theorem 3 (Name)." off the front of `blocks`. `known` is the word
/// when it is already certain that this is a theorem; otherwise the heading
/// has to be set off from the text by its style.
pub fn take_head(blocks: &mut Vec<Block>, known: Option<&str>) -> Option<Head> {
    let first = first_par(blocks)?;
    // Labels in front of the heading say nothing.
    let labels = |i: &&Inline| matches!(i, Inline::Anchor(n) if !n.starts_with("byetex-"));
    let labels = first.iter().take_while(labels).count();
    if labels > 0 && labels < first.len() {
        let mut labels: Vec<Inline> = first.drain(..labels).collect();
        let head = take_head(blocks, known).filter(|_| !blocks.is_empty());
        match (first_par(blocks), &head) {
            (Some(first), _) => {
                first.splice(..0, labels);
            }
            (None, _) => blocks.insert(0, Block::Par(std::mem::take(&mut labels))),
        }
        return head;
    }
    let chars = plain(first, false);
    let sign = |c: char| {
        c.is_whitespace()
            || c == super::front::text::GAP
            || matches!(c, '\u{25a0}'..='\u{25ff}' | '\u{2b00}'..='\u{2bff}')
            || "•‣⋄⋆★☆§\u{fe0e}\u{fe0f}".contains(c)
    };
    let mut at = skip(&chars, 0, sign);
    if chars.get(at).is_some_and(|(c, _)| *c == ATOM) && starts_with_sign(first) {
        at = skip(&chars, at + 1, sign);
    }
    // "2.1. Definition." and "(2.1) Definition."
    let in_front = number_in_front(&chars, at);
    if let Some((_, end)) = &in_front {
        at = *end;
    }

    let rest: String = chars[at..].iter().map(|(c, _)| *c).collect();
    let lower = rest.to_lowercase();
    let styled = chars.get(at).is_some_and(|(_, styled)| *styled);
    let word = match known {
        Some(word) if !word.is_empty() && lower.starts_with(&word.to_lowercase()) => {
            Some(rest.chars().take(word.chars().count()).collect::<String>())
        }
        _ => {
            let word: String = rest.chars().take_while(|c| c.is_alphabetic()).collect();
            let fits = family(&word).is_some_and(|f| f != "proof");
            (fits && (styled || known.is_some())).then_some(word)
        }
    };
    // "**@main** (restated)**.**": word and number come from the reference.
    let whole = reference_at(first, at).filter(|_| word.is_none() && (styled || known.is_some()));
    let whole = whole.and_then(|r| {
        let word = super::front::text::plain(&r.supplement);
        let word = word.trim().to_string();
        let named = known.is_some_and(|k| k.eq_ignore_ascii_case(&word));
        let fits = named || family(&word).is_some_and(|f| f != "proof");
        fits.then(|| (word, number_of(r)))
    });
    if let Some((word, number)) = whole {
        return finish_head(blocks, &chars, word, Some(number), at + 1, known);
    }
    let Some(word) = word else {
        // The heading came from a show rule; only the name may be left.
        known?;
        let Some((name, end)) = bracketed(&chars, at) else {
            // Only the full stop, unless it is `...` or `.5`.
            let end = skip(&chars, at, is_separator);
            let dots = chars[at..end].iter().filter(|(c, _)| *c == '.').count();
            let spaced = chars.get(end).is_none_or(|(c, _)| c.is_whitespace());
            if end == at || dots > 1 || !spaced {
                return None;
            }
            *first = rest_of(first, skip(&chars, end, char::is_whitespace));
            drop_empty(blocks);
            return Some(Head::default());
        };
        let stop = skip(&chars, end, is_separator);
        let mark: String = chars[name.0..name.1].iter().map(|(c, _)| *c).collect();
        // "(a) Under …" is a list, "(X, d) is …" the text.
        let next = skip(&chars, stop, char::is_whitespace);
        let set_off = stop > end || chars.get(next).is_some_and(|(_, styled)| *styled);
        if !styled && (!set_off || is_first_mark(&mark)) {
            return None;
        }
        let end = stop;
        let name = plain_name(slice(first, name.0, name.1));
        *first = rest_of(first, end);
        drop_empty(blocks);
        return Some(Head {
            name: Some(name),
            ..Default::default()
        });
    };
    at += word.chars().count();
    if chars.get(at).is_some_and(|(c, _)| c.is_alphanumeric()) {
        return None;
    }

    let after_word = at;
    at = skip(&chars, at, char::is_whitespace);
    let (number, end) = match in_front {
        Some((number, _)) => (Some(number), after_word),
        None => match (number(&chars, at), reference_at(first, at)) {
            // The number of the statement that is said once more.
            ((None, _), Some(r)) if r.supplement.is_empty() && !r.page => {
                (Some(number_of(r)), at + 1)
            }
            (read, _) => read,
        },
    };
    at = if number.is_some() { end } else { after_word };
    finish_head(blocks, &chars, word, number, at, known)
}

/// What the first item of a list may have in its brackets.
fn is_first_mark(mark: &str) -> bool {
    ["a", "A", "i", "I", "1"].contains(&mark.trim())
}

/// Whether the text of a statement begins with these words in brackets.
pub fn begins_with_name(body: &[Block], name: &[Inline]) -> bool {
    let mut body: Vec<Block> = body.iter().take(1).cloned().collect();
    let Some(first) = first_par(&mut body) else {
        return false;
    };
    let chars = plain(first, false);
    let Some((range, _)) = bracketed(&chars, skip(&chars, 0, char::is_whitespace)) else {
        return false;
    };
    let same = |c: &[(char, bool)]| c.iter().map(|(c, _)| *c).collect::<String>();
    same(&chars[range.0..range.1]) == same(&plain(name, false))
}

/// What follows the number: a name in brackets and the full stop.
fn finish_head(
    blocks: &mut Vec<Block>,
    chars: &[(char, bool)],
    word: String,
    number: Option<String>,
    mut at: usize,
    known: Option<&str>,
) -> Option<Head> {
    let first = first_par(blocks)?;
    let start = skip(chars, 0, char::is_whitespace);
    let styled = chars.get(start).is_some_and(|(_, styled)| *styled);
    let numbered = number.is_some();
    let mut separated = false;
    let end = skip(chars, at, |c| c == '.' || c == ':');
    if end > at {
        separated = true;
        at = end;
    }
    let mut name = None;
    let start = skip(chars, at, char::is_whitespace);
    if let Some((range, end)) = bracketed(chars, start) {
        // "Theorem 2. (a) Under … (b) If …" begins a list.
        let mark: String = chars[range.0..range.1].iter().map(|(c, _)| *c).collect();
        let is_mark = is_first_mark(&mark);
        // "Definition. (We write …)" is text, not a name.
        let next = skip(chars, end, char::is_whitespace);
        let of = |i: usize| chars.get(i).copied().unwrap_or((' ', false));
        let title = of(start + 1).0.is_uppercase()
            && of(next).0.is_uppercase()
            && range.1 - range.0 <= 60
            && !matches!(of(range.1 - 1).0, '.' | '!' | '?');
        let closes = chars.get(next).is_none_or(|(c, _)| is_separator(*c))
            || of(start).1
            // In front of a statement in italics.
            || of(next).1 && numbered
            || title
            || !separated;
        if closes && !is_mark {
            name = Some(plain_name(slice(first, range.0, range.1)));
            at = end;
        }
    }
    // `*Proof* _the main claim_: They …`, where the word is known.
    if name.is_none() && !separated && known.is_some() {
        if let Some(end) = plain_styled_name(chars, start) {
            name = Some(plain_name(slice(first, start, end)));
            at = end;
        }
    }
    // ". —" takes two rounds.
    for _ in 0..2 {
        let start = skip(chars, at, char::is_whitespace);
        let end = skip(chars, start, is_separator);
        if end > start {
            separated = true;
            at = end;
        }
    }
    let ends_here = chars.get(at).is_none_or(|(_, s)| !*s || known.is_some());
    // "**Example selection.** We chose …" is a run-in heading.
    if known.is_none() && !(numbered || separated && ends_here || name.is_some()) {
        return None;
    }
    if known.is_none() && !numbered && !separated {
        return None;
    }
    // "Theorem 1 says that …" begins the text of a remark.
    let next = chars.get(skip(chars, at, char::is_whitespace));
    let goes_on = next.is_some_and(|(c, own)| c.is_lowercase() && !own);
    if goes_on && !separated && name.is_none() && (!styled || known.is_none()) {
        return None;
    }
    let body = rest_of(first, at);
    *first = body;
    drop_empty(blocks);
    Some(Head { word, number, name })
}

/// Where a name without brackets ends that begins here: a few words in a style
/// of their own, in front of a full stop or of plain text.
fn plain_styled_name(chars: &[(char, bool)], start: usize) -> Option<usize> {
    let run = chars[start.min(chars.len())..]
        .iter()
        .take_while(|(c, styled)| *styled || c.is_whitespace())
        .count();
    let mut end = start + run;
    while end > start && (chars[end - 1].0.is_whitespace() || is_separator(chars[end - 1].0)) {
        end -= 1;
    }
    let words = &chars[start..end];
    let sentence = words
        .windows(2)
        .any(|w| matches!(w[0].0, '.' | '!' | '?' | '。') && w[1].0.is_whitespace());
    // `#smallcaps[Contract]$(e)$` goes on.
    let next = chars.get(start + run).map(|(c, _)| *c);
    let closed = end < start + run || next.is_some_and(is_separator);
    (!words.is_empty() && words.len() <= 80 && !sentence && closed && next.is_some())
        .then_some(end)
}

/// The reference that is the character at this place.
fn reference_at(body: &[Inline], mut at: usize) -> Option<&crate::ir::Ref> {
    for inline in body {
        let size = len(inline);
        if at >= size {
            at -= size;
            continue;
        }
        return match inline {
            Inline::Ref(r) => Some(r),
            Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b) | Inline::Colored(_, b) => {
                reference_at(b, at)
            }
            _ => None,
        };
    }
    None
}

/// Stands for the number until all statements are known; see [`finish`].
fn number_of(r: &crate::ir::Ref) -> String {
    format!("@{}", r.label)
}

/// Gives statements that are said once more the numbers they had; `@label`
/// stays where a reference can print it.
pub fn finish(paper: &mut crate::ir::Paper) {
    let mut numbers = std::collections::HashMap::new();
    each(&mut paper.body, &mut |t| {
        if let (Some(label), Some(number)) = (&t.label, &t.number) {
            if !number.starts_with('@') {
                numbers.insert(label.clone(), number.clone());
            }
        }
    });
    each(&mut paper.body, &mut call_proof);
    each(&mut paper.body, &mut |t| {
        if let Some(label) = t.number.as_ref().and_then(|n| n.strip_prefix('@')) {
            let number = numbers.get(label);
            // One with a label of its own is referred to by a plain number.
            if t.label.is_some() || number.is_none() {
                t.number = number.cloned();
            }
        }
    });
}

/// A label by itself goes to the front of the paragraph below it.
pub fn with_labels(blocks: Vec<Block>) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::with_capacity(blocks.len());
    for mut block in blocks {
        let label = |i: &Inline| matches!(i, Inline::Anchor(n) if !n.starts_with("byetex-"));
        let alone =
            matches!(out.last(), Some(Block::Par(p)) if !p.is_empty() && p.iter().all(label));
        if let (Block::Par(p), true) = (&mut block, alone) {
            if let Some(Block::Par(labels)) = out.pop() {
                p.splice(..0, labels);
            }
        }
        out.push(block);
    }
    out
}

/// Where "Example 1" and "Example 3" are figures with captions, "Example 2"
/// with a text in it and a caption is one, too.
pub fn as_their_kind(
    paper: &mut crate::ir::Paper,
    numbers: &std::collections::HashMap<String, String>,
) {
    use crate::ir::{Figure, FigureKind};
    let floats: std::collections::HashSet<String> = paper
        .body
        .iter()
        .filter_map(|b| match b {
            Block::Figure(Figure {
                kind: FigureKind::Other(_),
                caption: Some(_),
                numbered: true,
                word,
                ..
            }) => Some(word.to_lowercase()),
            _ => None,
        })
        .collect();
    if floats.is_empty() {
        return;
    }
    for block in &mut paper.body {
        let Block::Theorem(t) = block else { continue };
        let caption = t.name.as_ref().map(|n| super::front::text::plain(n));
        let printed = caption.and_then(|c| numbers.get(&c));
        if !floats.contains(&t.word.to_lowercase())
            || printed.is_none()
            || printed != t.number.as_ref()
        {
            continue;
        }
        *block = Block::Figure(Figure {
            kind: FigureKind::Other(t.word.clone()),
            word: std::mem::take(&mut t.word),
            body: std::mem::take(&mut t.body),
            caption: t.name.take(),
            label: t.label.take(),
            numbered: true,
            number: t.number.take(),
            wide: false,
            placement: crate::ir::Placement::Here,
            panels: Vec::new(),
            panel_columns: 0,
            sided: false,
            letters: crate::ir::Letters::Lower,
            room: 0.0,
        });
    }
}

/// The label of an empty figure that no statement took: `\ref` has nothing to
/// count there, so the words of the page stand in the reference.
pub fn place_empty(
    paper: &mut crate::ir::Paper,
    empty: &std::collections::HashMap<String, String>,
    numbers: &std::collections::HashMap<String, String>,
) {
    if empty.is_empty() {
        return;
    }
    let mut taken = std::collections::HashSet::new();
    each(&mut paper.body, &mut |t| {
        taken.extend(t.label.clone());
        let inside = t.body.iter().flat_map(|b| match b {
            Block::Par(p) => p.as_slice(),
            _ => &[],
        });
        taken.extend(inside.filter_map(|i| match i {
            Inline::Anchor(name) => Some(name.clone()),
            _ => None,
        }));
    });
    super::front::text::visit(&mut paper.body, &mut |line| {
        for inline in line.iter_mut() {
            let Inline::Ref(r) = inline else { continue };
            let (Some(_), Some(number)) = (empty.get(&r.label), numbers.get(&r.label)) else {
                continue;
            };
            if taken.contains(&r.label) || r.page {
                continue;
            }
            let mut body = std::mem::take(&mut r.supplement);
            if !body.is_empty() {
                body.push(Inline::Text(" ".into()));
            }
            body.push(Inline::Text(number.clone()));
            *inline = Inline::Jump {
                label: r.label.clone(),
                body,
            };
        }
    });
}

/// The name of a proof takes the place of the word: "of Theorem 3", which stood
/// behind it, needs it back.
fn call_proof(t: &mut Theorem) {
    let Some(name) = t.name.as_mut().filter(|_| t.kind == "proof") else {
        return;
    };
    let text = super::front::text::plain(name).to_lowercase();
    let mut words = text.split(|c: char| !c.is_alphabetic());
    let said = ["証明", "证明", "證明", "증명"]
        .iter()
        .any(|w| text.contains(w));
    if said || words.any(|w| family(w) == Some("proof")) || text.trim().is_empty() {
        return;
    }
    let word = if t.word.is_empty() { "Proof" } else { &t.word };
    let first = text.split([' ', '\u{a0}']).next().unwrap_or_default();
    if ABOUT.contains(&first) {
        name.insert(0, Inline::Text(format!("{word} ")));
    } else {
        name.insert(0, Inline::Text(format!("{word} (")));
        name.push(Inline::Text(")".into()));
    }
}

fn each(blocks: &mut [Block], f: &mut dyn FnMut(&mut Theorem)) {
    for block in blocks {
        match block {
            Block::Theorem(t) => {
                f(t);
                each(&mut t.body, f);
            }
            Block::Align(_, inner) | Block::Boxed(inner) | Block::Quote { body: inner, .. } => {
                each(inner, f);
            }
            Block::Figure(figure) => each(&mut figure.body, f),
            Block::List(list) => list.items.iter_mut().for_each(|i| each(&mut i.body, f)),
            Block::Grid(grid) => grid.cells.iter_mut().for_each(|c| each(&mut c.body, f)),
            _ => {}
        }
    }
}

/// Reads "Proof." or "Proof of Theorem 3." off the front of `blocks`. Returns
/// what to print instead of the class's own word.
pub(super) fn take_proof_head(blocks: &mut Vec<Block>) -> Option<Option<Inlines>> {
    let first = first_par(blocks)?;
    let chars = plain(first, false);
    let start = skip(&chars, 0, char::is_whitespace);
    if !chars.get(start).is_some_and(|(_, styled)| *styled) {
        return None;
    }
    let end = (start..chars.len())
        .find(|&i| {
            // "**Proof of Theorem** @main**.**"
            let inside = chars[i].0 == ATOM
                && chars.get(i + 1).is_some_and(|(_, styled)| *styled)
                && chars[start..i].iter().any(|(c, _)| c.is_whitespace());
            !chars[i].1 && !chars[i].0.is_whitespace() && !inside
        })
        .unwrap_or(chars.len());
    let text: String = chars[start..end].iter().map(|(c, _)| *c).collect();
    let lower = text.to_lowercase();
    let word = PROOFS.iter().find(|w| {
        lower.strip_prefix(*w).is_some_and(|rest| {
            let mut rest = rest.trim_start_matches([' ', '\u{a0}']).chars();
            match rest.next() {
                None => true,
                Some(c) if is_separator(c) || c == '(' => true,
                // "Proof of Theorem 3", not "Proof of concept".
                Some(_) => is_about(&lower[w.len()..]),
            }
        })
    })?;
    let mut stop = end;
    // The separator may be set in plain type.
    let sep = skip(
        &chars,
        skip(&chars, stop, char::is_whitespace),
        is_separator,
    );
    if sep > skip(&chars, stop, char::is_whitespace) {
        stop = sep;
    }
    let mut name_end = end;
    let blank = |c: char| c.is_whitespace() || c == super::front::text::GAP;
    while name_end > start && (is_separator(chars[name_end - 1].0) || blank(chars[name_end - 1].0))
    {
        name_end -= 1;
    }
    let plain_word = *word == "proof" && name_end - start == word.chars().count();
    let name = (!plain_word).then(|| unstyled(slice(first, start, name_end)));
    // Running straight on in the same style is not a heading.
    let closed = stop > name_end || end == chars.len() || name_end < end;
    if !closed {
        return None;
    }
    *first = rest_of(first, stop);
    drop_empty(blocks);
    Some(name)
}

/// Words between "Proof" and what it proves.
const ABOUT: &[&str] = &[
    "of", "von", "de", "du", "des", "der", "del", "di", "for", "zu", "to",
];

/// " of Theorem 3", " of the main result".
fn is_about(rest: &str) -> bool {
    let rest = rest.trim();
    // `定理 1 の証明`
    if ["の証明", "的证明", "的證明", "の略証", "의 증명"]
        .iter()
        .any(|end| rest.ends_with(end))
    {
        return true;
    }
    let mut words = rest.split([' ', '\u{a0}']);
    let first = words.next().unwrap_or_default();
    let first = first.trim_end_matches(is_separator);
    let sketch = ["sketch", "outline", "(sketch)"].contains(&first);
    if !ABOUT.contains(&first) && !sketch {
        return false;
    }
    // The atom stands for a live reference.
    rest.contains(ATOM)
        || rest.contains(|c: char| c.is_ascii_digit())
        || words.any(|w| family(w.trim_matches(|c: char| !c.is_alphabetic())).is_some())
        || sketch
}

/// Turns the body of one block into a theorem or a proof, if that is what it
/// is. The end of the block is the end of the statement.
pub fn from_block(mut blocks: Vec<Block>) -> Result<Theorem, Vec<Block>> {
    if let Some(name) = take_proof_head(&mut blocks) {
        strip_qed(&mut blocks);
        return Ok(proof(name, blocks));
    }
    if let Some((head, label)) = take_bar(None, &mut blocks) {
        return Ok(Theorem {
            label,
            ..statement(head, unbox(blocks))
        });
    }
    // A box with a title bar: the bar holds the heading.
    if has_title_bar(&blocks) {
        let mut flat = unbox(blocks.clone());
        if let Some(head) = take_head(&mut flat, None) {
            return Ok(statement(head, flat));
        }
    }
    let first = blocks.first().cloned();
    match take_head(&mut blocks, None) {
        // Only the heading stands in this block: its text comes next.
        Some(_) if blocks.is_empty() => Err(first.into_iter().collect()),
        Some(head) => Ok(statement(head, blocks)),
        None => Err(blocks),
    }
}

/// The bar of a box that was read as a statement of its own: "**Definition 1:
/// Quantifier rank**" above the text. Returns its number and the name.
pub fn take_bar(word: Option<&str>, blocks: &mut Vec<Block>) -> Option<(Head, Option<String>)> {
    let filled = |b: &&Block| !super::figure::is_blank(b);
    let at = blocks.iter().position(|b| filled(&b))?;
    let mut bar = &blocks[at];
    while let Block::Boxed(inner) = bar {
        let [one] = inner.as_slice() else { return None };
        bar = one;
    }
    let Block::Theorem(t) = bar else { return None };
    let same = word.is_none_or(|w| w.trim_end_matches('.').eq_ignore_ascii_case(&t.word));
    if !same || t.number.is_none() || !blocks[at + 1..].iter().any(|b| filled(&b)) {
        return None;
    }
    let name = match (&t.name, t.body.as_slice()) {
        (name, []) => name.clone(),
        // A title is short, set off as a whole and no sentence.
        (None, [Block::Par(title)]) => {
            let words = super::front::text::plain(title);
            let bold = title.iter().all(|i| match i {
                Inline::Strong(_) | Inline::Math(_) | Inline::Colored(..) => true,
                Inline::Text(t) => t.trim().is_empty(),
                _ => false,
            });
            let short = super::figure::words_inline(title) <= 15;
            if !bold || !short || words.trim_end().ends_with('.') {
                return None;
            }
            Some(set_off(title.clone()))
        }
        _ => return None,
    };
    let head = Head {
        word: t.word.clone(),
        number: t.number.clone(),
        name,
    };
    let label = t.label.clone();
    blocks.drain(..=at);
    // The space between the frame and the text makes no quotation.
    if let [Block::Quote {
        body,
        attribution: None,
    }] = blocks.as_mut_slice()
    {
        *blocks = std::mem::take(body);
    }
    Some((head, label))
}

/// Statements that follow each other in one block: each runs to the next.
pub fn several(blocks: Vec<Block>) -> Result<Vec<Block>, Vec<Block>> {
    let head = |block: &Block| {
        let mut one = vec![block.clone()];
        let head = take_head(&mut one, None).filter(|h| h.number.is_some())?;
        Some((head, one))
    };
    let mut heads: Vec<Option<(Head, Vec<Block>)>> = blocks
        .iter()
        .map(|b| matches!(b, Block::Par(_)).then(|| head(b)).flatten())
        .collect();
    let named = heads.iter().flatten().count();
    if named < 2 || heads[0].is_none() {
        return Err(blocks);
    }
    let mut out: Vec<(Head, Vec<Block>)> = Vec::new();
    for (block, head) in blocks.into_iter().zip(heads.iter_mut()) {
        match (head.take(), out.last_mut()) {
            (Some(head), _) => out.push(head),
            (None, Some((_, body))) => body.push(block),
            (None, None) => {}
        }
    }
    let statements = out.into_iter().map(|(h, body)| statement(h, body));
    Ok(statements.map(Block::Theorem).collect())
}

/// Whether a few words in a box of their own come first.
pub fn has_title_bar(blocks: &[Block]) -> bool {
    matches!(blocks, [Block::Boxed(title), _, ..]
        if matches!(title.as_slice(), [Block::Par(p)] if super::figure::words_inline(p) <= 15))
}

/// The boxes among `blocks` opened.
pub fn unbox(blocks: Vec<Block>) -> Vec<Block> {
    let open = |block| match block {
        Block::Boxed(inner) => inner,
        other => vec![other],
    };
    blocks.into_iter().flat_map(open).collect()
}

fn proof(name: Option<Inlines>, body: Vec<Block>) -> Theorem {
    Theorem {
        kind: "proof".into(),
        word: "Proof".into(),
        name,
        label: None,
        numbered: false,
        number: None,
        italic: false,
        body,
    }
}

fn statement(head: Head, mut body: Vec<Block>) -> Theorem {
    let kind = family(&head.word).map_or_else(|| slug(&head.word), str::to_string);
    let italic = upright(&mut body);
    Theorem {
        kind,
        word: head.word,
        name: head.name.map(inked),
        label: None,
        numbered: head.number.is_some(),
        number: head.number,
        italic,
        body,
    }
}

/// Takes the labels that a paragraph, or the text of a statement, begins with.
fn leading_labels(block: &mut Block) -> Vec<String> {
    let first = match block {
        Block::Par(p) => p,
        Block::Theorem(t) => match t.body.first_mut() {
            Some(Block::Par(p)) => p,
            _ => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    let label = |i: &Inline| match i {
        Inline::Anchor(name) if !name.starts_with("byetex-") => Some(name.clone()),
        _ => None,
    };
    let labels: Vec<String> = first.iter().map_while(label).collect();
    first.drain(..labels.len());
    labels
}

/// Statements made by hand carry their label on something unseen beside them,
/// which may have got into the next paragraph: each goes to the statement
/// whose number the references print.
pub fn take_labels(blocks: &mut Vec<Block>, numbers: &std::collections::HashMap<String, String>) {
    for at in 0..blocks.len() {
        let mut rest = Vec::new();
        for label in leading_labels(&mut blocks[at]) {
            let number = numbers.get(&label);
            let places = [Some(at), at.checked_sub(1), Some(at + 1)];
            let own = places.into_iter().flatten().find(|i| {
                matches!(blocks.get(*i), Some(Block::Theorem(t))
                    if t.number.is_some() && t.number.as_ref() == number)
            });
            match own.map(|i| &mut blocks[i]) {
                Some(Block::Theorem(t)) if t.label.is_none() => t.label = Some(label),
                Some(Block::Theorem(t)) => {
                    let label = Inline::Anchor(label);
                    match t.body.last_mut() {
                        Some(Block::Par(p)) => p.push(label),
                        _ => t.body.push(Block::Par(vec![label])),
                    }
                }
                _ => rest.push(Inline::Anchor(label)),
            }
        }
        let first = match &mut blocks[at] {
            Block::Theorem(t) => t.body.first_mut(),
            block => Some(block),
        };
        if let Some(Block::Par(p)) = first {
            p.splice(..0, rest);
        }
    }
    blocks.retain(|b| !matches!(b, Block::Par(p) if p.is_empty()));
}

/// Finds theorems and proofs written straight into the text, without a block
/// of their own.
pub fn in_flow(blocks: Vec<Block>) -> Vec<Block> {
    // "**Hypothesis 1** is confirmed": then so is "**Hypothesis 3**: with …".
    let discussed: Vec<String> = blocks.iter().filter_map(talked_about).collect();
    let mut out = Vec::with_capacity(blocks.len());
    let mut rest: std::collections::VecDeque<Block> = blocks.into();
    while let Some(block) = rest.pop_front() {
        if !matches!(block, Block::Par(_)) {
            out.push(block);
            continue;
        }
        let mut one = vec![block];
        let saved = one.clone();
        if let Some(name) = take_proof_head(&mut one) {
            // The proof runs to its end mark; without one we cannot tell.
            if !strip_qed(&mut one) {
                let end = rest
                    .iter()
                    .take_while(|b| !matches!(b, Block::Heading { .. } | Block::Theorem(_)))
                    .position(ends_with_qed);
                let Some(end) = end else {
                    out.extend(saved);
                    continue;
                };
                one.extend(rest.drain(..=end));
                strip_qed(&mut one);
            }
            out.push(Block::Theorem(proof(name, one)));
            continue;
        }
        match take_head(&mut one, None) {
            // Without a number, "Remark." may be a run-in heading for pages.
            Some(head)
                if head.number.is_some()
                    && (is_emph(&one) || !discussed.contains(&head.word.to_lowercase())) =>
            {
                // The heading stood in a block of its own.
                let next = rest.iter().position(|b| !super::figure::is_blank(b));
                if let (true, Some(at)) = (one.is_empty(), next) {
                    if matches!(rest[at], Block::Par(_) | Block::List(_) | Block::Boxed(_)) {
                        out.extend(rest.drain(..at));
                        one = unbox(rest.pop_front().into_iter().collect());
                    }
                }
                let italic = is_emph(&one);
                while rest.front().is_some_and(|b| match b {
                    Block::Equation(_) => true,
                    Block::List(list) => italic && list.items.iter().all(|i| is_emph(&i.body)),
                    _ => false,
                }) {
                    let same_par =
                        matches!(rest.front(), Some(Block::Equation(eq)) if !eq.ends_par);
                    one.extend(rest.pop_front());
                    let goes_on = rest.front().is_some_and(|b| match italic {
                        true => is_emph(std::slice::from_ref(b)),
                        false => {
                            let own_head = take_proof_head(&mut vec![b.clone()]).is_some()
                                || take_head(&mut vec![b.clone()], None).is_some();
                            same_par && matches!(b, Block::Par(_)) && !own_head
                        }
                    });
                    if goes_on {
                        one.extend(rest.pop_front());
                    }
                }
                out.push(Block::Theorem(statement(head, one)));
            }
            _ => out.extend(saved),
        }
    }
    out
}

/// The word of a statement with a number, set in bold, that begins a sentence.
fn talked_about(block: &Block) -> Option<String> {
    let Block::Par(body) = block else {
        return None;
    };
    let chars = plain(body, false);
    let bold = matches!(body.first(), Some(Inline::Strong(_)));
    let word: String = chars.iter().map(|(c, _)| *c).collect();
    let word: String = word.chars().take_while(|c| c.is_alphabetic()).collect();
    if !bold || !family(&word).is_some_and(|f| f != "proof") {
        return None;
    }
    let at = skip(&chars, word.chars().count(), char::is_whitespace);
    let (Some(_), end) = number(&chars, at) else {
        return None;
    };
    let next = chars.get(skip(&chars, end, char::is_whitespace))?;
    (next.0.is_lowercase() && !next.1).then(|| word.to_lowercase())
}

/// Set in italics as a whole, but for maths and the like.
fn is_emph(blocks: &[Block]) -> bool {
    matches!(blocks.last(), Some(Block::Par(p)) if matches!(p.first(), Some(Inline::Emph(_)))
    && p.iter().all(|i| match i {
        Inline::Text(t) => !t.chars().any(char::is_alphabetic),
        _ => true,
    }))
}

/// The class sets the body in its own style, so italics that cover all of it
/// go. Says whether the author's own style was italic; without any words it is
/// taken to be.
pub fn upright(blocks: &mut [Block]) -> bool {
    if !blocks.iter().all(all_italic) {
        return false;
    }
    set_upright(blocks);
    true
}

fn all_italic(block: &Block) -> bool {
    let Block::Par(p) = block else { return true };
    p.iter().all(|i| match i {
        Inline::Text(t) => !t.chars().any(char::is_alphabetic),
        Inline::Strong(b) => matches!(b.as_slice(), [Inline::Emph(_)]),
        _ => true,
    })
}

fn set_upright(blocks: &mut [Block]) {
    for block in blocks {
        if let Block::List(list) = block {
            for item in &mut list.items {
                if item.body.iter().all(all_italic) {
                    set_upright(&mut item.body);
                }
            }
        } else if let Block::Par(p) = block {
            let mut out = Vec::new();
            for inline in std::mem::take(p) {
                match inline {
                    Inline::Emph(b) => out.extend(b),
                    other => out.push(other),
                }
            }
            *p = super::inline::tidy(out);
        }
    }
}

/// Ask for the text or the picture form of the sign before them.
const SELECTORS: [char; 2] = ['\u{fe0e}', '\u{fe0f}'];

const QED: &[&str] = &[
    "∎", "◻", "□", "■", "▪", "◼", "⬜", "◀", "◁", "◂", "◄", "☐", "▢", "⊓⊔", "◽", "◾",
];
const QED_TEX: &[&str] = &[
    "square",
    "blacksquare",
    "Box",
    "Diamond",
    "qed",
    "qedsymbol",
    "QED",
    "ballot",
    "blacklozenge",
    "lozenge",
    "Square",
    "CheckedBox",
    "whitesquare",
    "blacktriangleleft",
    "triangleleft",
];

/// Whether a line starts with an ornament that became a formula, as the
/// triangles of LIPIcs do.
fn starts_with_sign(body: &[Inline]) -> bool {
    let first = body
        .iter()
        .find(|i| !matches!(i, Inline::Text(t) if t.trim().is_empty()));
    match first {
        Some(Inline::Math(tex)) => {
            let core = tex.trim().trim_start_matches('\\');
            matches!(
                core,
                "blacktriangleright" | "triangleright" | "bullet" | "diamond"
            ) || QED_TEX.contains(&core)
        }
        Some(Inline::Colored(_, b) | Inline::Strong(b) | Inline::Emph(b)) => starts_with_sign(b),
        _ => false,
    }
}

/// The end mark behind the last sentence as a piece of its own.
pub fn apart(body: &Inlines) -> Option<Inlines> {
    let (Inline::Text(last), before) = body.split_last()? else {
        return None;
    };
    let text = last.trim_end().trim_end_matches(SELECTORS);
    let sign = QED.iter().find(|q| text.ends_with(**q))?;
    let said = text.strip_suffix(sign)?;
    let set_off = said.ends_with(char::is_whitespace) && said.trim_end().ends_with(['.', '!', '?']);
    set_off.then(|| {
        let mut parts = before.to_vec();
        parts.push(Inline::Text(said.trim_end().to_string()));
        parts.push(Inline::Text(sign.to_string()));
        parts
    })
}

pub fn is_qed(inline: &Inline) -> bool {
    match inline {
        // A sign that had to be drawn stands in the formula as a part of it.
        Inline::Math(tex) if tex.contains(crate::ir::MATH_PART) => class_off(tex.trim())
            .strip_prefix("\\vcenter{\\hbox{")
            .and_then(|rest| rest.strip_suffix("}}"))
            .and_then(|rest| rest.strip_prefix(crate::ir::MATH_PART))
            .and_then(|rest| rest.strip_suffix(crate::ir::MATH_PART_END))
            .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit())),
        Inline::Math(tex) => is_qed_tex(tex),
        Inline::Text(t) => {
            let t = t.trim().trim_end_matches(SELECTORS);
            QED.contains(&t) || without_qed_words(t) == Some("")
        }
        Inline::Strong(b) | Inline::Emph(b) | Inline::Colored(_, b) => {
            matches!(b.as_slice(), [one] if is_qed(one))
        }
        Inline::Graphic(g) => matches!(g.width, Some(crate::ir::Size::Points(w)) if w < 14.0),
        _ => false,
    }
}

/// A sign that says nothing by itself, such as `⋆` or `▪`.
fn is_ornament(inline: &Inline) -> bool {
    match inline {
        Inline::Math(tex) => {
            let tex = tex.replace("\\scriptstyle", "");
            let core = class_off(tex.trim()).trim_matches(['{', '}', ' ']);
            let core = core.strip_prefix("\\text{").unwrap_or(core);
            core.starts_with("\\ding{")
                || core.strip_prefix('\\').is_some_and(|name| {
                    name.chars().all(|c| c.is_ascii_alphabetic())
                        && !super::math::symbols::is_letter(name)
                        && !matches!(name, "infty" | "ell" | "emptyset" | "varnothing" | "hbar")
                        // Logicians end with it, and the class cannot.
                        && !matches!(name, "dashv" | "triangle" | "triangleleft" | "lhd")
                })
        }
        Inline::Text(t) => {
            let mut chars = t.trim().trim_end_matches(SELECTORS).chars();
            matches!(
                (chars.next(), chars.next()),
                (Some('\u{2190}'..='\u{2bff}'), None)
            )
        }
        Inline::Strong(b) | Inline::Emph(b) | Inline::Colored(_, b) => {
            matches!(b.as_slice(), [one] if is_ornament(one))
        }
        _ => false,
    }
}

/// What stands before `Q.E.D.` at the end of `text`, in the author's language.
fn without_qed_words(text: &str) -> Option<&str> {
    let words = [
        "q.e.d.",
        "qed",
        "qed.",
        "c.q.d.",
        "c.q.f.d.",
        "cqfd",
        "w.z.b.w.",
        "ч.т.д.",
    ];
    words.iter().find_map(|w| {
        let mut at = text.len();
        for c in w.chars().rev() {
            // `q. e. d.`
            if w.contains('.') {
                at = text[..at].trim_end().len();
            }
            let last = text[..at].chars().next_back()?;
            if !last.to_lowercase().eq(c.to_lowercase()) {
                return None;
            }
            at -= last.len_utf8();
        }
        let rest = &text[..at];
        (!rest.ends_with(char::is_alphanumeric)).then(|| rest.trim_end())
    })
}

/// An end mark in any size and colour.
fn is_qed_tex(tex: &str) -> bool {
    const LOOK: &[&str] = &[
        "mathop",
        "mathbin",
        "mathrel",
        "mathord",
        "ensuremath",
        "displaystyle",
        "textstyle",
        "scriptstyle",
        "scriptscriptstyle",
        "small",
        "tiny",
        "footnotesize",
        "scriptsize",
    ];
    let mut tex = tex.to_string();
    for command in [
        "\\textcolor[HTML]{",
        "\\textcolor{",
        "\\color{",
        "\\color[HTML]{",
    ] {
        while let Some(at) = tex.find(command) {
            let end = tex[at + command.len()..].find('}');
            let Some(end) = end else { break };
            tex.replace_range(at..at + command.len() + end + 1, "");
        }
    }
    let parts = tex.split(|c: char| "\\{}$ ".contains(c));
    let mut core = parts.filter(|p| !p.is_empty() && !LOOK.contains(p));
    let first = core.next();
    core.next().is_none() && first.is_some_and(|c| QED_TEX.contains(&c) || QED.contains(&c))
}

/// What stands in `\mathbin{…}` and the like.
fn class_off(tex: &str) -> &str {
    ["\\mathbin{", "\\mathord{", "\\mathrel{", "\\mathop{"]
        .iter()
        .find_map(|class| tex.strip_prefix(class)?.strip_suffix('}'))
        .unwrap_or(tex)
}

fn ends_with_qed(block: &Block) -> bool {
    strip_qed(&mut vec![block.clone()])
}

/// Removes the author's end mark; `proof` prints its own.
pub fn strip_qed(blocks: &mut Vec<Block>) -> bool {
    let Some(last) = blocks.last_mut() else {
        return false;
    };
    let (found, empty) = match last {
        Block::Par(body) => {
            let found = strip_qed_inline(body);
            (found, body.is_empty())
        }
        Block::Align(Align::Right | Align::Center, inner) => {
            let found = strip_qed(inner);
            (found, inner.is_empty())
        }
        Block::List(list) => match list.items.last_mut() {
            Some(item) => (strip_qed(&mut item.body), false),
            None => (false, false),
        },
        Block::Graphic(g) => {
            let small = matches!(g.width, Some(crate::ir::Size::Points(w)) if w < 14.0);
            (small, small)
        }
        Block::Equation(eq) => match eq.rows.last_mut() {
            Some(row) => {
                let found = QED_TEX.iter().find_map(|q| {
                    let rest = row.tex.trim_end().strip_suffix(q)?.strip_suffix('\\')?;
                    Some(rest.trim_end().to_string())
                });
                let found = found.or_else(|| {
                    // `{\scriptstyle\blacksquare}`
                    let tex = row.tex.trim_end();
                    let at = tex.ends_with('}').then(|| tex.rfind('{'))??;
                    is_qed_tex(&tex[at..]).then(|| tex[..at].trim_end().to_string())
                });
                let hit = found.is_some();
                if let Some(rest) = found {
                    let rest = rest.trim_end_matches("\\quad").trim_end_matches("\\qquad");
                    row.tex = rest.trim_end().to_string();
                }
                (hit, false)
            }
            None => (false, false),
        },
        _ => (false, false),
    };
    if empty {
        blocks.pop();
    }
    found
}

fn take_qed_words(inline: &mut Inline) -> Option<String> {
    match inline {
        Inline::Text(t) => {
            let rest = without_qed_words(t.trim_end())?.len();
            let words = t[rest..].trim().to_string();
            t.truncate(rest);
            Some(words)
        }
        Inline::Emph(b) | Inline::Strong(b) | Inline::Colored(_, b) => {
            take_qed_words(b.last_mut()?)
        }
        _ => None,
    }
}

/// The signs of logicians that end a proof, also with what is proved below.
fn take_end_sign(body: &mut Inlines) -> Option<Inlines> {
    const SIGNS: [&str; 4] = ["⊣", "\\dashv", "\\lhd", "\\triangleleft"];
    let end = body
        .iter()
        .rposition(|i| !matches!(i, Inline::Text(t) if t.trim().is_empty()))?;
    let at = match &body[end] {
        Inline::Sub(_) => end.checked_sub(1)?,
        _ => end,
    };
    let mut before = super::front::text::plain(&body[..at]);
    if let Inline::Text(t) = &body[at] {
        before.push_str(t.trim_end().trim_end_matches(SIGNS[0]));
    }
    if before
        .trim_end_matches([' ', '\u{a0}'])
        .ends_with(char::is_alphanumeric)
    {
        return None;
    }
    let sign = match &mut body[at] {
        Inline::Math(tex) if SIGNS.contains(&class_off(tex.trim())) => body[at].clone(),
        Inline::Text(t) => {
            let rest = t.trim_end().strip_suffix(SIGNS[0])?.len();
            t.truncate(rest);
            Inline::Text(SIGNS[0].into())
        }
        _ => return None,
    };
    let below = body.drain(at + 1..=end).collect::<Vec<_>>();
    let keep = match &body[at] {
        Inline::Text(t) => at + usize::from(!t.is_empty()),
        _ => at,
    };
    body.truncate(keep);
    if let Some(Inline::Text(t)) = body.last_mut() {
        t.truncate(
            t.trim_end_matches([' ', crate::lower::algorithm::FILL])
                .len(),
        );
    }
    Some([vec![sign], below].concat())
}

/// Takes `Q.E.D.` or `⊣` off the end of a proof.
pub fn take_end_words(blocks: &mut Vec<Block>) -> Option<Inlines> {
    let (words, empty) = match blocks.last_mut()? {
        Block::Par(body) => {
            let words = match take_qed_words(body.last_mut()?) {
                Some(words) => vec![Inline::Text(words)],
                None => take_end_sign(body)?,
            };
            let blank = super::front::text::plain(body).trim().is_empty();
            (
                words,
                blank && !body.iter().any(|i| matches!(i, Inline::Math(_))),
            )
        }
        Block::Align(Align::Right, inner) => {
            let words = take_end_words(inner)?;
            (words, inner.is_empty())
        }
        _ => return None,
    };
    if empty {
        blocks.pop();
    }
    Some(words)
}

fn strip_qed_inline(body: &mut Inlines) -> bool {
    // Word joiners hold the mark to the last word.
    let space = |c: char| c.is_whitespace() || c == '\u{2060}';
    let blank = |i: &Inline| match i {
        Inline::Text(t) => t.trim_matches(space).is_empty(),
        Inline::Break | Inline::NoBreakSpace => true,
        _ => false,
    };
    let end = body.iter().rposition(|i| !blank(i)).map_or(0, |i| i + 1);
    // Any other sign alone behind the last sentence is an end mark, too.
    let before = body.iter().take(end.saturating_sub(1)).rfind(|i| !blank(i));
    let closed = matches!(before, Some(Inline::Text(t))
        if t.trim_end_matches(|c: char| c.is_whitespace() || c == super::front::text::GAP)
            .ends_with(['.', '!', '?', '。']));
    let Some(last) = end.checked_sub(1).and_then(|i| body.get_mut(i)) else {
        return false;
    };
    // Words are printed as they are.
    if take_qed_words(&mut last.clone()).is_some() || take_end_sign(&mut body.clone()).is_some() {
        return true;
    }
    let last = &mut body[end - 1];
    let found = if is_qed(last) || closed && is_ornament(last) {
        body.truncate(end - 1);
        true
    } else {
        match last {
            Inline::Text(t) => {
                let text = t.trim_end().trim_end_matches(SELECTORS);
                let found = QED.iter().find_map(|q| text.strip_suffix(q));
                match found {
                    Some(rest) => {
                        *t = rest.trim_end().to_string();
                        true
                    }
                    None => false,
                }
            }
            Inline::Emph(b) | Inline::Strong(b) => strip_qed_inline(b),
            _ => false,
        }
    };
    if found {
        while body.last().is_some_and(blank) {
            body.pop();
        }
        if let Some(Inline::Text(t)) = body.last_mut() {
            *t = t.trim_end_matches(space).to_string();
        }
    }
    found
}

// Character positions in marked-up text. Anything that is not text counts as
// one character, so that a cut never splits a formula or a reference.

const ATOM: char = '\u{fffc}';

/// The characters of `body` and whether each is set off by its style.
fn plain(body: &[Inline], styled: bool) -> Vec<(char, bool)> {
    let mut out = Vec::new();
    for inline in body {
        match inline {
            Inline::Text(t) => out.extend(t.chars().map(|c| (c, styled))),
            Inline::Break | Inline::NoBreakSpace => out.push((' ', styled)),
            Inline::Strong(b)
            | Inline::Emph(b)
            | Inline::SmallCaps(b)
            | Inline::Underline(b)
            | Inline::Overline(b)
            | Inline::Turned(_, b)
            | Inline::Highlight(_, b)
            | Inline::Colored(_, b) => out.extend(plain(b, true)),
            Inline::Math(tex) => {
                let mut chars = tex.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => out.push((c, styled)),
                    _ => out.push((ATOM, styled)),
                }
            }
            _ => out.push((ATOM, styled)),
        }
    }
    out
}

fn len(inline: &Inline) -> usize {
    match inline {
        Inline::Text(t) => t.chars().count(),
        Inline::Strong(b)
        | Inline::Emph(b)
        | Inline::SmallCaps(b)
        | Inline::Underline(b)
        | Inline::Overline(b)
        | Inline::Turned(_, b)
        | Inline::Highlight(_, b)
        | Inline::Colored(_, b) => b.iter().map(len).sum(),
        _ => 1,
    }
}

/// The characters `from..to`, with their markup.
pub fn slice(body: &[Inline], from: usize, to: usize) -> Inlines {
    let mut out = Vec::new();
    let mut at = 0;
    for inline in body {
        let size = len(inline);
        let (start, end) = (at, at + size);
        at = end;
        if end <= from && size > 0 || start >= to {
            continue;
        }
        if start >= from && end <= to {
            out.push(inline.clone());
            continue;
        }
        let (a, b) = (from.saturating_sub(start), to.min(end) - start);
        let cut = |b_: &Inlines| slice(b_, a, b);
        let part = match inline {
            Inline::Text(t) => Inline::Text(t.chars().skip(a).take(b - a).collect()),
            Inline::Strong(x) => Inline::Strong(cut(x)),
            Inline::Emph(x) => Inline::Emph(cut(x)),
            Inline::SmallCaps(x) => Inline::SmallCaps(cut(x)),
            Inline::Underline(x) => Inline::Underline(cut(x)),
            Inline::Overline(x) => Inline::Overline(cut(x)),
            Inline::Turned(angle, x) => Inline::Turned(*angle, cut(x)),
            Inline::Highlight(c, x) => Inline::Highlight(*c, cut(x)),
            Inline::Colored(c, x) => Inline::Colored(*c, cut(x)),
            other => other.clone(),
        };
        out.push(part);
    }
    super::inline::tidy(out)
}

/// Everything from `from` on; left-over empty markup goes.
fn rest_of(body: &[Inline], from: usize) -> Inlines {
    let chars = plain(body, false);
    let from = skip(&chars, from, char::is_whitespace);
    let mut out = slice(body, from, usize::MAX);
    out.retain(|i| match i {
        Inline::Strong(b) | Inline::Emph(b) => !b.is_empty(),
        _ => true,
    });
    super::inline::tidy(out)
}

/// A name in one style all through takes the class's style.
fn plain_name(name: Inlines) -> Inlines {
    match name.as_slice() {
        [Inline::Strong(_) | Inline::Emph(_) | Inline::SmallCaps(_) | Inline::Colored(..)] => {
            unstyled(name)
        }
        _ => name,
    }
}

/// A title without the bold letters of its bar.
fn set_off(title: Inlines) -> Inlines {
    let mut out = Vec::new();
    for inline in title {
        match inline {
            Inline::Strong(b) | Inline::Colored(_, b) => out.extend(set_off(b)),
            other => out.push(other),
        }
    }
    super::inline::tidy(out)
}

/// White letters are for a dark bar; on the page nobody would see them.
pub fn inked(name: Inlines) -> Inlines {
    const COLOR: &str = "\\textcolor[HTML]{";
    let light = |c: &str| {
        let part = |at: usize| u8::from_str_radix(c.get(at..at + 2)?, 16).ok();
        [0, 2, 4]
            .iter()
            .all(|at| part(*at).is_some_and(|v| v >= 0xd0))
    };
    let mut out = Vec::new();
    for inline in name {
        match inline {
            Inline::Colored(c, b) if c.r.min(c.g).min(c.b) >= 0xd0 => out.extend(inked(b)),
            Inline::Colored(c, b) => out.push(Inline::Colored(c, inked(b))),
            Inline::Strong(b) => out.push(Inline::Strong(inked(b))),
            Inline::Emph(b) => out.push(Inline::Emph(inked(b))),
            Inline::Math(mut tex) => {
                let mut from = 0;
                while let Some(at) = tex[from..].find(COLOR).map(|at| at + from) {
                    let color = at + COLOR.len();
                    if tex
                        .get(color..color + 7)
                        .is_some_and(|c| c.ends_with('}') && light(c))
                    {
                        // The braces of what is coloured stay.
                        tex.replace_range(at..color + 7, "");
                        from = at;
                    } else {
                        from = color;
                    }
                }
                out.push(Inline::Math(tex));
            }
            other => out.push(other),
        }
    }
    super::inline::tidy(out)
}

/// Takes the outer style off a heading.
fn unstyled(body: Inlines) -> Inlines {
    let mut out = Vec::new();
    for inline in body {
        match inline {
            Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b) | Inline::Colored(_, b) => {
                out.extend(unstyled(b))
            }
            Inline::Ref(mut r) => {
                r.supplement = unstyled(r.supplement);
                out.push(Inline::Ref(r));
            }
            other => out.push(other),
        }
    }
    super::inline::tidy(out)
}

fn skip(chars: &[(char, bool)], from: usize, f: impl Fn(char) -> bool) -> usize {
    let mut at = from;
    while chars.get(at).is_some_and(|(c, _)| f(*c)) {
        at += 1;
    }
    at
}

fn is_separator(c: char) -> bool {
    matches!(c, '.' | ':' | '—' | '–' | '-' | '。' | '：')
}

/// `(…)` at `at`: the range inside, and where it ends.
fn bracketed(chars: &[(char, bool)], at: usize) -> Option<((usize, usize), usize)> {
    let close = match chars.get(at)?.0 {
        '(' => ')',
        '[' => ']',
        '（' => '）',
        _ => return None,
    };
    let open = chars[at].0;
    let mut depth = 0;
    for (i, (c, _)) in chars.iter().enumerate().skip(at) {
        if *c == open {
            depth += 1;
        } else if *c == close {
            depth -= 1;
            if depth == 0 {
                return Some(((at + 1, i), i + 1));
            }
        }
    }
    None
}

/// The number of "2.1. Definition" or "(2.1) Definition", and where the word
/// starts.
fn number_in_front(chars: &[(char, bool)], at: usize) -> Option<(String, usize)> {
    let open = chars.get(at)?.0 == '(';
    let (text, end) = number(chars, at + usize::from(open));
    let text = text.filter(|t| t.starts_with(|c: char| c.is_ascii_digit()) || t.contains('.'))?;
    let end = skip(chars, end, |c| c == '.' || open && c == ')');
    let start = skip(chars, end, char::is_whitespace);
    // The word has to be a heading of its own.
    let word = chars[start..].iter().take_while(|(c, _)| c.is_alphabetic());
    let word: String = word.map(|(c, _)| *c).collect();
    let fits = chars.get(start)?.1 && family(&word).is_some_and(|f| f != "proof");
    (start > end && fits && word.starts_with(char::is_uppercase)).then_some((text, start))
}

/// `3`, `2.1`, `A.4`, `IV`, `3'`, `A`. Letters only count next to an end, so
/// that "Theorem A holds" is not one.
fn number(chars: &[(char, bool)], at: usize) -> (Option<String>, usize) {
    let mut end = at;
    let mut text = String::new();
    while let Some((c, _)) = chars.get(end) {
        let fits = c.is_ascii_digit()
            || c.is_ascii_uppercase()
            || matches!(c, '\'' | '′' | '*')
            || matches!(c, '.' | '-')
                && !text.is_empty()
                && chars.get(end + 1).is_some_and(|(n, _)| {
                    n.is_ascii_digit()
                        || n.is_ascii_uppercase() && *c == '.' && {
                            // "Theorem 1.Let" is a missing space, not a number.
                            !chars
                                .get(end + 2)
                                .is_some_and(|(m, _)| m.is_ascii_lowercase())
                        }
                })
            || c.is_ascii_lowercase() && text.ends_with(|c: char| c.is_ascii_digit());
        if !fits {
            break;
        }
        text.push(*c);
        end += 1;
    }
    let closed = chars.get(end).is_none_or(|(c, _)| !c.is_alphanumeric());
    let fine = text.chars().any(|c| c.is_ascii_digit())
        || !text.is_empty()
            && text.chars().count() <= 4
            && chars
                .get(end)
                .is_none_or(|(c, _)| is_separator(*c) || *c == '(' || *c == ' ');
    if closed && fine {
        (Some(text), end)
    } else {
        (None, at)
    }
}

fn first_par(blocks: &mut [Block]) -> Option<&mut Inlines> {
    match blocks.first_mut()? {
        Block::Par(p) => Some(p),
        Block::Align(_, inner) => first_par(inner),
        _ => None,
    }
}

fn drop_empty(blocks: &mut Vec<Block>) {
    let empty = match blocks.first_mut() {
        Some(Block::Par(p)) => p.is_empty(),
        Some(Block::Align(_, inner)) => {
            drop_empty(inner);
            inner.is_empty()
        }
        _ => false,
    };
    if empty {
        blocks.remove(0);
    }
}
