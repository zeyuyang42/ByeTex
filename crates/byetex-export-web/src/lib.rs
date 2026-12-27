//! The exporter as a WebAssembly module with a plain C interface.
//!
//! The module imports nothing. A message, in either direction, is a list of
//! parts, each a 32-bit little-endian length and then that many bytes. The page
//! calls [`reserve`], writes the request there, calls [`run`], and reads the
//! answer at [`answer`]; the lengths come back from `run` and [`journals`].
//!
//! Request: journal id, date (`2026-05-04`), main file, then path and data of
//! every file. Answer: `ok`, the LaTeX, the number of warnings, the warnings,
//! then path and data of every asset; or `error`, the kind (`typst`, `io`,
//! `journal`), and one part per message.

use std::cell::RefCell;
use std::io::Read;
use std::sync::LazyLock;

use byetex_export::{Bytes, Error, Project};

/// Typst's own fonts, unpacked on first use; see `build.rs`.
static FONTS: LazyLock<Vec<Bytes>> = LazyLock::new(|| {
    let packed: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/fonts.br"));
    let mut all = Vec::new();
    let mut fonts = Vec::new();
    let unpacked = brotli_decompressor::Decompressor::new(packed, 1 << 16).read_to_end(&mut all);
    let mut rest = &all[..];
    while unpacked.is_ok() {
        let Some(font) = part(&mut rest) else { break };
        fonts.push(Bytes::new(font.to_vec()));
    }
    fonts
});

thread_local! {
    static REQUEST: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static ANSWER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Room for a request of `len` bytes.
#[no_mangle]
pub extern "C" fn reserve(len: usize) -> *mut u8 {
    REQUEST.with_borrow_mut(|request| {
        *request = vec![0; len];
        request.as_mut_ptr()
    })
}

/// Where the last answer is. After a crash it holds the reason.
#[no_mangle]
pub extern "C" fn answer() -> *const u8 {
    ANSWER.with_borrow(|answer| answer.as_ptr())
}

#[no_mangle]
pub extern "C" fn answer_len() -> usize {
    ANSWER.with_borrow(|answer| answer.len())
}

/// Exports the paper in the request and returns the length of the answer.
#[no_mangle]
pub extern "C" fn run() -> usize {
    std::panic::set_hook(Box::new(|info| {
        let mut parts = Parts::default();
        parts.text("error").text("crash").text(&info.to_string());
        reply(parts.0);
    }));
    let request = REQUEST.with_borrow_mut(std::mem::take);
    let answer = handle(&request);
    // Keeps what the next journal can use again, but not for ever.
    comemo::evict(3);
    reply(answer)
}

/// Id, name, publisher and class file of every journal, four parts each.
#[no_mangle]
pub extern "C" fn journals() -> usize {
    let mut parts = Parts::default();
    for j in byetex_export::journals::all() {
        parts
            .text(j.id)
            .text(j.name)
            .text(j.publisher)
            .text(j.class);
    }
    reply(parts.0)
}

fn reply(answer: Vec<u8>) -> usize {
    let len = answer.len();
    ANSWER.with_borrow_mut(|slot| *slot = answer);
    len
}

/// Answers one request.
pub fn handle(request: &[u8]) -> Vec<u8> {
    let mut out = Parts::default();
    let result = match parse(request) {
        Some((journal, project)) => byetex_export::export_project(project, &journal),
        None => Err(Error::Io("request".into(), "damaged".into())),
    };
    match result {
        Ok(export) => {
            out.text("ok").text(&export.tex);
            out.text(&export.warnings.len().to_string());
            for warning in &export.warnings {
                out.text(warning);
            }
            for asset in &export.assets {
                out.text(&asset.path).bytes(&asset.data);
            }
        }
        Err(Error::Typst(lines)) => {
            out.text("error").text("typst");
            for line in &lines {
                out.text(line);
            }
        }
        Err(e @ Error::Io(..)) => {
            out.text("error").text("io").text(&e.to_string());
        }
        Err(e @ Error::UnknownJournal(_)) => {
            out.text("error").text("journal").text(&e.to_string());
        }
    }
    out.0
}

fn parse(mut request: &[u8]) -> Option<(String, Project)> {
    let journal = text(&mut request)?;
    let date = text(&mut request)?;
    let mut project = Project {
        main: text(&mut request)?,
        fonts: FONTS.clone(),
        today: day(&date),
        ..Project::default()
    };
    while !request.is_empty() {
        let path = text(&mut request)?;
        let data = part(&mut request)?.to_vec();
        project.files.insert(path, data);
    }
    Some((journal, project))
}

fn day(date: &str) -> Option<(i32, u8, u8)> {
    let mut parts = date.splitn(3, '-');
    Some((
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ))
}

/// Takes the next part off the front of a message.
fn part<'a>(message: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (len, rest) = message.split_first_chunk::<4>()?;
    let (data, rest) = rest.split_at_checked(u32::from_le_bytes(*len) as usize)?;
    *message = rest;
    Some(data)
}

fn text(message: &mut &[u8]) -> Option<String> {
    String::from_utf8(part(message)?.to_vec()).ok()
}

#[derive(Default)]
struct Parts(Vec<u8>);

impl Parts {
    fn bytes(&mut self, data: &[u8]) -> &mut Self {
        self.0.extend_from_slice(&(data.len() as u32).to_le_bytes());
        self.0.extend_from_slice(data);
        self
    }

    fn text(&mut self, text: &str) -> &mut Self {
        self.bytes(text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fonts_are_all_there() {
        assert_eq!(FONTS.len(), 17);
    }

    #[test]
    fn a_request_and_its_answer() {
        let mut request = Parts::default();
        request.text("ieee").text("2026-05-04").text("a.typ");
        request.text("a.typ").text("= One\nHello.");
        let answer = handle(&request.0);
        let mut rest = &answer[..];
        assert_eq!(text(&mut rest).as_deref(), Some("ok"));
        assert!(text(&mut rest).unwrap().contains("\\section*{One}"));

        let answer = handle(b"\x09\x00\x00\x00short");
        let mut rest = &answer[..];
        assert_eq!(text(&mut rest).as_deref(), Some("error"));
    }
}
