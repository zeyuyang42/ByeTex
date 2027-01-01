//! Reading a `.tex`, `.bib` or `.bbl` file. Old ones are not in UTF-8.

use std::io;
use std::path::Path;

/// The text of a file. What is not UTF-8 is taken for Latin-1, as Windows
/// writes it, unless the file names another encoding for `inputenc`.
pub fn read_source(path: &Path) -> io::Result<String> {
    let text = decode(std::fs::read(path)?).map_err(|encoding| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "{} is in the encoding {encoding}, which ByeTex does not read; save it as UTF-8",
                path.display()
            ),
        )
    })?;
    Ok(if path.extension().is_some_and(|e| e == "tex") {
        before_endinput(text)
    } else {
        text
    })
}

/// What LaTeX reads of a file: nothing behind the line with `\endinput`. One in a
/// definition or behind a condition may never be reached.
fn before_endinput(mut text: String) -> String {
    let (mut at, mut depth) = (0, 0);
    while let Some(found) = text[at..].find(['\\', '{', '}', '%']) {
        at += found;
        match text.as_bytes()[at] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            b'%' => {
                at += text[at..].find('\n').unwrap_or(text.len() - at);
                continue;
            }
            _ => {
                let name = crate::front::command(&text, at);
                let end = at + 1 + name.len();
                let after = text[end..].trim_start();
                let waits = ["\\fi", "\\else"].iter().any(|c| after.starts_with(c));
                if name == "endinput" && depth == 0 && !waits {
                    text.truncate(at);
                    return text;
                }
                let next = text[end..].chars().next().filter(|_| name.is_empty());
                at = end + next.map_or(0, char::len_utf8);
                continue;
            }
        }
        at += 1;
    }
    text
}

pub(crate) fn is_utf8(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|bytes| std::str::from_utf8(&bytes).is_ok())
}

/// The name of the encoding when it is none we know.
fn decode(bytes: Vec<u8>) -> Result<String, String> {
    let bytes = match String::from_utf8(bytes) {
        Ok(text) => return Ok(text),
        Err(e) => e.into_bytes(),
    };
    let encoding = input_encoding(&bytes).unwrap_or_default();
    match encoding.as_str() {
        "latin1" | "latin9" | "ansinew" | "cp1252" => Ok(bytes.iter().map(|b| latin(*b)).collect()),
        // Nothing said, or said wrongly: keep all that is UTF-8.
        "" | "utf8" | "utf8x" | "ascii" => {
            let mut text = String::with_capacity(bytes.len());
            for chunk in bytes.utf8_chunks() {
                text.push_str(chunk.valid());
                text.extend(chunk.invalid().iter().map(|b| latin(*b)));
            }
            Ok(text)
        }
        _ => Err(encoding),
    }
}

/// `koi8-r` in `\usepackage[koi8-r]{inputenc}`, not behind a `%`.
fn input_encoding(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    text.lines().find_map(|line| {
        let before = line[..line.find("{inputenc}")?].trim_end();
        if before.contains('%') {
            return None;
        }
        let options = before.strip_suffix(']')?;
        let name = options[options.rfind('[')? + 1..].split(',').next_back()?;
        Some(name.trim().to_string())
    })
}

/// A byte of Windows-1252, which is Latin-1 with letters for its controls.
fn latin(byte: u8) -> char {
    const WINDOWS: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9F => WINDOWS[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}
