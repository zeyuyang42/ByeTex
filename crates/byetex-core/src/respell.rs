//! Commands of one journal class in the body of a paper, said in plain LaTeX.
//!
//! Only for `byetex-export`: the paper goes on to a class that has its own
//! words for these things. Lines keep their numbers.

mod algorithm;

use std::fmt::Write as _;
use std::path::Path;

use crate::front::{command, group, optional, skip_space, without_comments};

/// What [`respell`] needs from the preamble when it reads an included file.
#[derive(Debug, Clone, Default)]
pub(crate) struct Names {
    /// `\newproof{pf}{Proof}`.
    proofs: Vec<String>,
    /// The class hides the authors, and what else acmart would hide.
    pub(crate) anonymous: bool,
}

pub(crate) fn respell(source: &str, names: &mut Names) -> String {
    let clean = without_comments(source);
    let text = clean.as_str();
    let mut out = String::with_capacity(source.len());
    // Everything up to here is in `out`.
    let mut done = 0;
    let mut at = 0;
    while let Some(found) = text[at..].find('\\') {
        let start = at + found;
        let name = command(text, start);
        at = start + 1 + name.len();
        if name.is_empty() {
            // `\\` and `\%`.
            at += text[at..].chars().next().map_or(0, char::len_utf8);
            continue;
        }
        if name == "verb" {
            let mut rest = text[at..].chars();
            if let Some(mark) = rest.next() {
                at += mark.len_utf8();
                at += text[at..].find(mark).unwrap_or(0);
            }
            continue;
        }
        let mut end = at;
        let Some(new) = plain(text, name, &mut end, names) else {
            at = end;
            continue;
        };
        out.push_str(&source[done..start]);
        out.push_str(&new);
        let lost = text[start..end].matches('\n').count();
        let kept = new.matches('\n').count();
        out.extend(std::iter::repeat_n('\n', lost.saturating_sub(kept)));
        done = end;
        at = end;
    }
    out.push_str(&source[done..]);
    out
}

/// The plain words for the command at `at`, which moves behind it.
fn plain(text: &str, name: &str, at: &mut usize, names: &mut Names) -> Option<String> {
    let before = *at;
    let arg = |at: &mut usize| group(text, at).map(|r| text[r].trim().to_string());
    match name {
        "begin" | "end" => {
            let env = arg(at)?;
            if names.anonymous && name == "begin" && matches!(env.as_str(), "acks" | "anonsuppress") {
                let close = format!("\\end{{{env}}}");
                *at = text[*at..].find(&close).map_or(text.len(), |p| *at + p + close.len());
                return Some(String::new());
            }
            let new = environment(text, &env, name == "begin", at, names);
            if new.is_none() && name == "begin" && is_verbatim(&env) {
                let close = format!("\\end{{{env}}}");
                *at += text[*at..].find(&close).unwrap_or(0);
            }
            return new;
        }
        "IEEEPARstart" | "lettrine" | "dropcap" => {
            let _ = optional(text, at);
            let first = arg(at);
            let rest = arg(at);
            if let (Some(first), Some(rest)) = (first, rest) {
                return Some(format!("{first}{rest}"));
            }
        }
        "lowercase" | "uppercase" | "MakeLowercase" | "MakeUppercase" => {
            return Some(String::new());
        }
        "anon" if names.anonymous => {
            let instead = optional(text, at).map(|r| text[r].to_string());
            let _ = arg(at)?;
            return Some(instead.unwrap_or_else(|| "ANONYMIZED".into()));
        }
        "colrule" => return Some("\\midrule".into()),
        "botrule" => return Some("\\bottomrule".into()),
        // revtex: words for the reference list before a key, `*[See ]key`.
        "cite" | "onlinecite" | "citep" | "citet" | "footcite" => {
            let options = *at;
            while optional(text, at).is_some() {}
            let options = text[options..*at].to_string();
            let keys = arg(at)?;
            if name != "onlinecite" && !keys.contains(['*', '[']) {
                *at = before;
                return None;
            }
            let bare = |key: String| {
                let mut key = key.trim_start_matches('*');
                while let Some(end) = key.strip_prefix('[').and_then(|k| k.find(']')) {
                    key = key[end + 2..].trim_start_matches('*').trim();
                }
                key.to_string()
            };
            let keys: Vec<String> = crate::front::list(&keys, &[","]).into_iter().map(bare).collect();
            let name = if name == "onlinecite" { "cite" } else { name };
            return Some(format!("\\{name}{options}{{{}}}", keys.join(",")));
        }
        "label" if arg(at).is_some_and(|key| key.trim().is_empty()) => {
            return Some(String::new());
        }
        "bibitem" => {
            let _ = optional(text, at);
            if arg(at).is_some_and(|key| key.trim().is_empty()) {
                return Some(String::new());
            }
            *at = before;
            return None;
        }
        "endinput" => {
            *at = text.len();
            return Some(String::new());
        }
        "AtBeginDocument" | "AtEndDocument" | "hyphenation" | "markright" => {
            let _ = group(text, at);
            return Some(String::new());
        }
        name if name.starts_with("ifCLASS") => {
            // Nobody but the class knows; what most papers are is assumed.
            let holds = matches!(name, "ifCLASSINFOpdf" | "ifCLASSOPTIONjournal");
            return conditional(text, at, holds);
        }
        "appendices" => return Some("\\appendix ".into()),
        "ackname" => return Some("Acknowledgments".into()),
        "discintname" => return Some("Disclosure of Interests".into()),
        "qed" | "qedhere" | "linenumbers" | "nolinenumbers" | "modulolinenumbers" | "balance"
        | "IEEEpeerreviewmaketitle" | "IEEEoverridecommandlockouts" | "IEEEtriggercmd"
        | "raggedend" | "flushend" => {
            let _ = optional(text, at);
            return Some(String::new());
        }
        // Glue: `\hskip 1em plus 0.5em minus 0.4em\relax`.
        "hskip" | "leftskip" | "rightskip" | "parfillskip" => {
            let lines = text[*at..*at + glue(&text[*at..])].matches('\n').count();
            *at += glue(&text[*at..]);
            return Some(format!(" {}", "\n".repeat(lines)));
        }
        "IEEEtriggeratref" | "printcredits" | "restylefloat" => {
            let _ = optional(text, at);
            let _ = group(text, at);
            return Some(String::new());
        }
        "newdefinition" => return Some("\\newtheorem".into()),
        "newproof" => {
            if let (Some(env), Some(_)) = (arg(at), arg(at)) {
                names.proofs.push(env);
                return Some(String::new());
            }
        }
        // `\spnewtheorem{name}[counter]{Name}{\bfseries}{\itshape}`.
        "spnewtheorem" => {
            let star = text[*at..].starts_with('*');
            *at += usize::from(star);
            let env = arg(at);
            let counter = optional(text, at).map(|r| text[r].to_string());
            let word = arg(at);
            let _ = (arg(at), arg(at));
            if let (Some(env), Some(word)) = (env, word) {
                let star = if star { "*" } else { "" };
                let counter = counter.map(|c| format!("[{c}]")).unwrap_or_default();
                return Some(format!("\\newtheorem{star}{{{env}}}{counter}{{{word}}}"));
            }
        }
        // A heading that is only there for its word.
        "section" | "subsection" | "subsubsection" | "paragraph" => {
            let title = arg(at)?;
            if matches!(title.as_str(), "\\ackname" | "\\discintname") {
                let word = plain(text, &title[1..], &mut 0, names)?;
                return Some(format!("\\{name}*{{{word}}}"));
            }
        }
        "subref" => {
            let star = text[*at..].starts_with('*');
            *at += usize::from(star);
            return Some("\\ref".into());
        }
        "subfloat" | "subfigure" | "subtable" => {
            if let Some(panel) = panel(text, at) {
                return Some(panel);
            }
        }
        _ => {}
    }
    *at = before;
    None
}

/// How long the glue at the start of `text` is, `1em plus 0.5em minus 0.4em\relax`.
fn glue(text: &str) -> usize {
    let mut rest = text.trim_start_matches(['=', ' ']);
    let mut end = 0;
    loop {
        let number = rest.trim_start_matches(|c: char| c.is_ascii_digit() || "+-. \n\t".contains(c));
        let unit = number.trim_start_matches('\\');
        let letters = unit.len() - unit.trim_start_matches(|c: char| c.is_ascii_alphabetic()).len();
        // A register is a whole word, a unit has two letters.
        let letters = if unit.len() < number.len() { letters } else { letters.min(2) };
        if letters == 0 {
            return end;
        }
        rest = &unit[letters..];
        end = text.len() - rest.len();
        let more = rest.trim_start();
        match more.strip_prefix("plus").or_else(|| more.strip_prefix("minus")) {
            Some(more) => rest = more,
            None => break,
        }
    }
    let more = rest.trim_start();
    match more.strip_prefix("\\relax") {
        Some(more) => text.len() - more.len(),
        None => end,
    }
}

/// One side of `\if… a \else b \fi`, behind the condition.
fn conditional(text: &str, at: &mut usize, holds: bool) -> Option<String> {
    let start = *at;
    let mut depth = 0;
    let mut middle = None;
    let mut from = start;
    while let Some(found) = text[from..].find('\\') {
        let here = from + found;
        let name = command(text, here);
        from = here + 1 + name.len().max(1);
        while !text.is_char_boundary(from) {
            from += 1;
        }
        match name {
            "else" if depth == 0 => middle = Some(here),
            "fi" if depth == 0 => {
                *at = from;
                let side = match (holds, middle) {
                    (true, middle) => &text[start..middle.unwrap_or(here)],
                    (false, Some(middle)) => &text[middle + "\\else".len()..here],
                    (false, None) => "",
                };
                return Some(side.to_string());
            }
            "fi" => depth -= 1,
            name if name.starts_with("if") && name != "iff" => depth += 1,
            _ => {}
        }
    }
    None
}

fn is_verbatim(env: &str) -> bool {
    let env = env.trim_end_matches('*');
    matches!(env, "verbatim" | "Verbatim" | "lstlisting" | "minted" | "comment")
}

fn environment(
    text: &str,
    env: &str,
    begins: bool,
    at: &mut usize,
    names: &Names,
) -> Option<String> {
    let side = if begins { "begin" } else { "end" };
    match env {
        "acknowledgments" | "acknowledgements" | "acks" | "ack" | "IEEEacknowledgments" => {
            Some(match begins {
                true => "\\section*{Acknowledgments} ".into(),
                false => String::new(),
            })
        }
        "credits" | "widetext" | "ruledtabular" | "appendices" | "appendix" | "sloppypar" => {
            let starts_appendix = begins && env.starts_with("append");
            Some(if starts_appendix { "\\appendix ".into() } else { String::new() })
        }
        "algorithm" | "algorithm*" | "algorithm2e" | "algorithm2e*" if begins => {
            let options = optional(text, at).map(|r| format!("[{}]", &text[r]));
            let len = text[*at..].find(&format!("\\end{{{env}}}"))?;
            let body = algorithm::body(&text[*at..*at + len])?;
            *at += len;
            Some(format!("\\begin{{algorithm}}{}{body}", options.unwrap_or_default()))
        }
        "algorithm2e" | "algorithm2e*" => Some("\\end{algorithm}".into()),
        "teaserfigure" => Some(format!("\\{side}{{figure*}}")),
        "sidewaysfigure" | "sidewaystable" | "sidewaysfigure*" | "sidewaystable*" => {
            let env = env.trim_start_matches("sideways");
            Some(format!("\\{side}{{{env}}}"))
        }
        "IEEEproof" => Some(format!("\\{side}{{proof}}")),
        "IEEEeqnarray" | "IEEEeqnarray*" => {
            if begins {
                let _ = optional(text, at);
                let _ = group(text, at);
            }
            let star = if env.ends_with('*') { "*" } else { "" };
            Some(format!("\\{side}{{eqnarray{star}}}"))
        }
        "IEEEeqnarraybox" | "IEEEeqnarraybox*" => {
            if begins {
                let _ = optional(text, at);
                let _ = group(text, at);
            }
            Some(format!("\\{side}{{aligned}}"))
        }
        env if names.proofs.iter().any(|p| p == env) => Some(format!("\\{side}{{proof}}")),
        _ => None,
    }
}

/// `\subfloat[Caption]{\includegraphics[width=…]{…}\label{…}}` as the
/// environment of subcaption.
fn panel(text: &str, at: &mut usize) -> Option<String> {
    let mut caption = optional(text, at).map(|r| text[r].to_string());
    // `\subfloat[For the list][Caption]`.
    if let Some(second) = optional(text, at) {
        caption = Some(text[second].to_string());
    }
    let body = text[group(text, at)?].to_string();
    let share = |body: &str| {
        let from = body.find("width=")? + "width=".len();
        let len = body[from..].find([',', ']'])?;
        Some(body[from..from + len].trim().to_string())
    };
    let width = share(&body).unwrap_or_else(|| "0.45\\textwidth".into());
    let image = match share(&body) {
        Some(width) => body.replacen(&format!("width={width}"), "width=\\linewidth", 1),
        None => body,
    };
    let mut out = format!("\\begin{{subfigure}}{{{width}}}{image}");
    // The label may stand in the caption or in the body.
    let _ = write!(out, "\\caption{{{}}}", caption.unwrap_or_default());
    if let Some(start) = image.find("\\label{") {
        let mut end = start + "\\label".len();
        if group(&image, &mut end).is_some() {
            let label = image[start..end].to_string();
            out = out.replacen(&label, "", 1);
            out.push_str(&label);
        }
    }
    out.push_str("\\end{subfigure}");
    Some(out)
}

/// Takes a label out of the title it stands in, `\section{\label{a}Title}` →
/// `\section{Title}\label{a}`, where it names the section and not a word.
/// Every byte only moves, so positions behind it stay right.
pub(crate) fn labels_behind_titles(source: &str) -> String {
    const TITLES: [&str; 6] =
        ["chapter", "section", "subsection", "subsubsection", "paragraph", "caption"];
    let mut out = source.to_string();
    let mut at = 0;
    while let Some(found) = out[at..].find("\\label") {
        let label = at + found;
        at = label + "\\label".len();
        let mut label_end = at;
        let line = out[..label].rfind('\n').map_or(0, |p| p + 1);
        let commented = without_comments(&out[line..label]).trim_end().len();
        let commented = commented < out[line..label].trim_end().len();
        if commented || group(&out, &mut label_end).is_none() {
            continue;
        }
        // The title that is open here, in this paragraph.
        let from = out[..label].rfind("\n\n").map_or(0, |p| p + 2);
        let title = out[from..label]
            .match_indices('\\')
            .map(|(p, _)| from + p)
            .filter(|p| TITLES.contains(&command(&out, *p)))
            .filter_map(|p| {
                let mut end = p + 1 + command(&out, p).len();
                end += usize::from(out[end..].starts_with('*'));
                let _ = optional(&out, &mut end);
                let inside = group(&out, &mut end)?;
                let label_is_inside = inside.start <= label && label_end <= inside.end;
                label_is_inside.then_some(end)
            })
            .next_back();
        let Some(end) = title else {
            continue;
        };
        let moved = format!("{}{}", &out[label_end..end], &out[label..label_end]);
        out.replace_range(label..end, &moved);
        at = end;
    }
    out
}

/// Puts included files that hold a part of the title page in their place, on
/// one line, so that the lines of the main file keep their numbers.
pub(crate) fn with_title_page(source: &str, base: &Path) -> String {
    let clean = without_comments(source);
    let mut out = String::with_capacity(source.len());
    let mut done = 0;
    let mut at = 0;
    while let Some(found) = clean[at..].find('\\') {
        let start = at + found;
        let name = command(&clean, start);
        at = start + 1 + name.len().max(1);
        while !clean.is_char_boundary(at) {
            at += 1;
        }
        if !matches!(name, "input" | "include") {
            continue;
        }
        let mut end = start + 1 + name.len();
        skip_space(&clean, &mut end);
        let Some(file) = group(&clean, &mut end) else {
            continue;
        };
        let file = clean[file].trim();
        let path = base.join(file);
        let read = |p: &Path| crate::read::read_source(p).ok();
        let content = read(&path.with_file_name(format!(
            "{}.tex",
            path.file_name().unwrap_or_default().to_string_lossy()
        )))
        .or_else(|| read(&path));
        let Some(content) = content.map(|c| without_comments(&c)) else {
            continue;
        };
        let title_page = ["\\title", "\\author", "\\begin{abstract}", "\\institute", "\\maketitle"];
        if !title_page.iter().any(|c| content.contains(c)) {
            continue;
        }
        out.push_str(&source[done..start]);
        // It ends this file, not the paper.
        let content = content.split("\\endinput").next().unwrap_or_default();
        let paragraphs: Vec<String> = content
            .replace("\r\n", "\n")
            .split("\n\n")
            .map(|p| p.replace('\n', " "))
            .collect();
        out.push_str(&paragraphs.join("\\par "));
        done = end;
        at = end;
    }
    out.push_str(&source[done..]);
    out
}

#[cfg(test)]
mod tests {
    use super::{respell, Names};

    fn spelled(source: &str) -> String {
        respell(source, &mut Names::default())
    }

    #[test]
    fn class_commands_become_plain_latex() {
        assert_eq!(spelled("\\IEEEPARstart{S}{onar} arrays"), "Sonar arrays");
        assert_eq!(
            spelled("\\begin{acks}\nThanks.\n\\end{acks}"),
            "\\section*{Acknowledgments} \nThanks.\n"
        );
        assert_eq!(
            spelled("\\subsubsection{\\ackname} Funded."),
            "\\subsubsection*{Acknowledgments} Funded."
        );
        assert_eq!(
            spelled("\\newproof{pf}{Proof}\n\\begin{pf}\nx\n\\end{pf}"),
            "\n\\begin{proof}\nx\n\\end{proof}"
        );
        assert_eq!(
            spelled("\\spnewtheorem{claim}{Claim}{\\bfseries}{\\itshape}"),
            "\\newtheorem{claim}{Claim}"
        );
    }

    #[test]
    fn what_only_the_old_class_needs_goes() {
        assert_eq!(spelled("a\\hskip 1em plus\n 0.5em minus 0.4em\\relax b"), "a \n b");
        assert_eq!(spelled("a\\hskip-2pt\\foo"), "a \\foo");
        assert_eq!(
            spelled("\\ifCLASSOPTIONcompsoc x\\ifnum1=1 z\\fi\\else y\\fi w"),
            " y w"
        );
        assert_eq!(spelled("\\hyphenation{op-tical}a\\endinput b"), "a");
        assert_eq!(
            spelled("\\onlinecite{[][{, and more}]wit,*[See ]bire}, \\cite[p.~2]{a}"),
            "\\cite{wit,bire}, \\cite[p.~2]{a}"
        );
        assert_eq!(spelled("\\section{}\n\\label{}\\label{a}"), "\\section{}\n\\label{a}");
    }

    #[test]
    fn lines_and_everything_else_stay() {
        let source = "% \\qed\n\\verb|\\qed| \\\\ \\'e \\%\n\\begin{verbatim}\n\\qed\n\\end{verbatim}\n";
        assert_eq!(spelled(source), source);
        let source = "\\IEEEPARstart{S}\n{onar}\nx";
        assert_eq!(spelled(source).matches('\n').count(), 2);
    }

    #[test]
    fn labels_leave_titles() {
        for (from, to) in [
            ("\\section{\\label{a}Title} x", "\\section{Title}\\label{a} x"),
            (
                "\\caption[s]{A {\\bf b} c.\\label{t}}\n\\end",
                "\\caption[s]{A {\\bf b} c.}\\label{t}\n\\end",
            ),
            ("\\section{T}\\label{a}", "\\section{T}\\label{a}"),
            ("\\caption{x", "\\caption{x"),
        ] {
            assert_eq!(super::labels_behind_titles(from), to);
        }
    }

    #[test]
    fn a_subfloat_is_a_subfigure() {
        assert_eq!(
            spelled("\\subfloat[An image]{\\includegraphics[width=0.4\\textwidth]{a.png}\\label{fig:a}}"),
            "\\begin{subfigure}{0.4\\textwidth}\\includegraphics[width=\\linewidth]{a.png}\
             \\caption{An image}\\label{fig:a}\\end{subfigure}"
        );
    }
}
