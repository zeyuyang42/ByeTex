//! Arabic, Persian, Hebrew and the like. pdfLaTeX has no fonts for them on
//! every system and does not join letters, so Typst draws each word whole.
//! Words stay apart: a line can end between them. The same goes for scripts
//! whose letters change with their neighbours, such as Devanagari, and for a
//! letter with marks that LaTeX cannot make.

use std::ops::Range;

use unicode_normalization::char::is_combining_mark;

/// A letter of a script that runs from right to left.
pub fn is_rtl(c: char) -> bool {
    matches!(c, '\u{0590}'..='\u{08ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}')
}

/// Whether the main language runs from right to left.
pub fn is_language(lang: &str) -> bool {
    let lang = lang.split(['-', '_']).next().unwrap_or_default();
    matches!(
        lang,
        "ar" | "fa" | "he" | "iw" | "ur" | "ps" | "sd" | "ug" | "yi" | "dv" | "ckb"
    )
}

/// Whether the letters of a word have to be drawn together.
pub fn is_shaped(c: char) -> bool {
    matches!(c, '\u{900}'..='\u{dff}' | '\u{f00}'..='\u{fff}' | '\u{1800}'..='\u{18af}')
}

/// The length of the piece that begins `text` and is drawn as one, if any: a
/// word of a script with joined letters, or one letter with its marks. `raw`
/// is for text that is not escaped later, where every loose mark counts.
fn piece(text: &str, raw: bool) -> Option<usize> {
    let mut chars = text.char_indices().peekable();
    let (_, first) = chars.next()?;
    let joins = |c: char| matches!(c, '\u{200c}' | '\u{200d}');
    if is_shaped(first) {
        let rest = |c: &char| !(is_shaped(*c) || is_combining_mark(*c) || joins(*c));
        return Some(text.find(|c| rest(&c)).unwrap_or(text.len()));
    }
    if is_rtl(first) || is_combining_mark(first) || !first.is_alphanumeric() && first != '◌' {
        return None;
    }
    let mut marks = Vec::new();
    let mut end = first.len_utf8();
    let mut tied = false;
    // The vowel of Thai and Lao that has its ring on the letter before.
    let part = |c: char| is_combining_mark(c) || matches!(c, '\u{e33}' | '\u{eb3}');
    while let Some((at, c)) = chars.next_if(|(_, c)| part(*c) || tied) {
        // These hold two letters together, as in `t͡s`.
        tied = matches!(c, '\u{35c}'..='\u{362}' | '\u{17d2}' | '\u{1039}')
            || tied && is_combining_mark(c);
        marks.push(c);
        end = at + c.len_utf8();
    }
    (!marks.is_empty() && crate::tex::needs_drawing(first, &marks, raw)).then_some(end)
}

/// The stretches of a text that are drawn: those from right to left, and the
/// pieces of other scripts.
fn drawn(text: &str, main: bool, raw: bool) -> Vec<Range<usize>> {
    let mut out = runs(text, main);
    let mut next = 0;
    let mut pieces = Vec::new();
    for (at, _) in text.char_indices() {
        if at < next || out.iter().any(|r| r.contains(&at)) {
            continue;
        }
        if let Some(len) = piece(&text[at..], raw) {
            pieces.push(at..at + len);
            next = at + len;
        }
    }
    out.extend(pieces);
    out.sort_by_key(|r| r.start);
    out
}

/// The stretches of a text that run from right to left, with the numbers and
/// marks inside them. `main` is for papers in such a language, where the marks
/// behind a stretch belong to it.
fn runs(text: &str, main: bool) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut open: Option<Range<usize>> = None;
    for (at, c) in text.char_indices() {
        if is_rtl(c) {
            let start = open.as_ref().map_or(at, |r| r.start);
            open = Some(start..at + c.len_utf8());
        } else if c.is_alphabetic() || matches!(c, '{' | '}' | '\\' | '$') {
            out.extend(open.take());
        }
    }
    out.extend(open);
    for run in &mut out {
        // The closing bracket of a pair that opened inside, and vowel signs.
        while let Some(c) = text[run.end..].chars().next() {
            let opening = match c {
                ')' => '(',
                ']' => '[',
                '»' => '«',
                '”' => '“',
                _ => '\0',
            };
            let inside = &text[run.clone()];
            let owed = inside.matches(opening).count() > inside.matches(c).count();
            let mark = main && matches!(c, '.' | ',' | ':' | ';' | '!' | '?' | '…');
            if !(owed || mark || matches!(c, '\u{200c}' | '\u{200d}')) {
                break;
            }
            run.end += c.len_utf8();
        }
    }
    out
}

/// The words of a run.
pub fn words(run: &str) -> impl Iterator<Item = &str> {
    run.split_whitespace()
}

/// The words in all string literals of a debug text.
pub fn words_in_debug(debug: &str, main: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut literal: Option<String> = None;
    let mut chars = debug.chars();
    while let Some(c) = chars.next() {
        let Some(text) = &mut literal else {
            if c == '"' {
                literal = Some(String::new());
            }
            continue;
        };
        match c {
            '"' => {
                collect(text, main, false, &mut out);
                literal = None;
            }
            '\\' => match chars.next() {
                Some('n' | 'r' | 't') => text.push(' '),
                Some('u') => {
                    let code: String = chars.by_ref().take_while(|c| *c != '}').collect();
                    let code = u32::from_str_radix(code.trim_start_matches('{'), 16).ok();
                    text.extend(code.and_then(char::from_u32));
                }
                other => text.extend(other),
            },
            c => text.push(c),
        }
    }
    out
}

/// Adds the words of `text` that are not in `out` yet.
pub fn collect(text: &str, main: bool, raw: bool, out: &mut Vec<String>) {
    for run in drawn(text, main, raw) {
        for word in words(&text[run]) {
            if !out.iter().any(|w| w == word) {
                out.push(word.to_string());
            }
        }
    }
}

/// `text` with every run replaced by what `print` makes of it.
pub fn replace(
    text: &str,
    main: bool,
    raw: bool,
    mut print: impl FnMut(&str) -> Option<String>,
) -> String {
    let mut out = String::new();
    let mut from = 0;
    for run in drawn(text, main, raw) {
        if let Some(done) = print(&text[run.clone()]) {
            out.push_str(&text[from..run.start]);
            out.push_str(&done);
            from = run.end;
        }
    }
    out.push_str(&text[from..]);
    out
}

/// `tex` without the letters inside `\rtlword{5}{…}`, which are never set.
pub fn without_words(tex: &str) -> String {
    let mut tex = tex.to_string();
    for command in ["\\rtlword{", "\\drawnword{"] {
        let mut parts = tex.split(command);
        let mut out = parts.next().unwrap_or_default().to_string();
        for part in parts {
            let rest = part.split_once("}{").and_then(|(_, r)| r.split_once('}'));
            out.push_str(rest.map_or(part, |(_, rest)| rest));
        }
        tex = out;
    }
    tex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_keep_numbers_and_brackets() {
        let found = |t: &str, main| -> Vec<String> {
            runs(t, main)
                .into_iter()
                .map(|r| t[r].to_string())
                .collect()
        };
        assert_eq!(found("The word سلام, in 2020", false), ["سلام"]);
        assert_eq!(found("a «שלום 12 (עולם)» b", false), ["שלום 12 (עולם)"]);
        assert_eq!(found("سلام عليكم.", true), ["سلام عليكم."]);
        assert_eq!(found("x سلام y سلام", false).len(), 2);
    }

    #[test]
    fn debug_text_gives_the_same_words() {
        let text = "می\u{200c}خواهم \"سلام\"".to_string();
        let all = words_in_debug(&format!("{:?}", vec![text.clone()]), false);
        let mut direct = Vec::new();
        collect(&text, false, false, &mut direct);
        assert_eq!(all, direct);
    }

    #[test]
    fn drawn_words_need_no_letters() {
        let tex = "a \\rtlword{5}{سلام} b";
        assert_eq!(without_words(tex), "a  b");
    }
}
