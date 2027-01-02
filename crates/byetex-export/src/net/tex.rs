//! The words that a LaTeX file prints or tells in its comments.

/// Commands whose arguments are not text.
const SILENT: &[&str] = &[
    "label",
    "ref",
    "eqref",
    "pageref",
    "autoref",
    "cref",
    "Cref",
    "nameref",
    "includegraphics",
    "hspace",
    "vspace",
    "setlength",
    "addtolength",
    "setcounter",
    "addtocounter",
    "usepackage",
    "documentclass",
    "bibliographystyle",
    "bibliography",
    "color",
    "definecolor",
    "textcolor",
    "cmidrule",
    "cline",
    "rule",
    "raisebox",
    "parbox",
    "adjustbox",
    "resizebox",
    "input",
    "hypertarget",
    "hyperlink",
];

/// Commands besides `\text…` that change the look of a part of a word.
const JOINS: &[&str] = &[
    "emph",
    "underline",
    "uline",
    "mbox",
    "hbox",
    "ce",
    "MakeUppercase",
    "MakeLowercase",
    "hl",
    "sout",
    "overline",
    "enquote",
];

/// Environments whose option is a place, not a title.
const FLOATS: &[&str] = &["figure", "table", "listing", "algorithm", "wrapfigure"];

/// Environments that hold one formula.
const FORMULAS: &[&str] = &[
    "equation",
    "align",
    "gather",
    "multline",
    "alignat",
    "flalign",
    "eqnarray",
    "displaymath",
    "math",
    "dmath",
    "subequations",
];

const VERBATIM: &[&str] = &["verbatim", "lstlisting", "Verbatim", "minted", "alltt"];

/// The running text, and by itself what is in formulas and comments.
#[derive(Debug, Default)]
pub struct Words {
    pub text: String,
    pub aside: String,
}

pub fn words(tex: &str) -> Words {
    let mut out = Words::default();
    let mut rest = tex;
    while let Some(c) = rest.chars().next() {
        match c {
            '%' => {
                let line = rest.find('\n').unwrap_or(rest.len());
                out.aside.push_str(&rest[1..line]);
                out.aside.push('\n');
                rest = &rest[line..];
            }
            '$' => {
                let open = if rest.starts_with("$$") { "$$" } else { "$" };
                rest = formula(&rest[open.len()..], open, &mut out);
            }
            '\\' => rest = command(&rest[1..], &mut out),
            '{' | '}' => {
                // The next argument of a command, or `city={Oslo}`.
                if rest.starts_with("}{") || c == '{' && out.text.ends_with('=') {
                    out.text.push(' ');
                }
                rest = &rest[1..];
            }
            '~' | '&' | '[' | ']' => {
                out.text.push(' ');
                rest = &rest[1..];
            }
            c => {
                out.text.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out
}

/// Puts a formula aside, up to its end.
fn formula<'t>(rest: &'t str, end: &str, out: &mut Words) -> &'t str {
    let mut from = 0;
    while let Some(at) = rest[from..].find(end).map(|i| from + i) {
        if end.starts_with('$') && rest[..at].ends_with('\\') {
            from = at + end.len();
            continue;
        }
        let inner = words(&rest[..at].replace('$', " "));
        // `H$_2$O` is a word.
        if rest.starts_with(['_', '^']) {
            out.text.push_str(inner.text.trim());
            return &rest[at + end.len()..];
        }
        out.aside.push_str(&inner.text);
        out.aside.push(' ');
        out.aside.push_str(&inner.aside);
        out.aside.push('\n');
        out.text.push(' ');
        return &rest[at + end.len()..];
    }
    // Not a formula after all.
    rest
}

/// What stands between braces, and what follows.
fn braced(rest: &str) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    let mut quoted = false;
    for (at, c) in rest.char_indices() {
        match c {
            _ if quoted => quoted = false,
            '\\' => quoted = true,
            '{' => depth += 1,
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some((&rest[1..at], &rest[at + 1..]));
                }
            }
            _ if depth == 0 => return None,
            _ => {}
        }
    }
    None
}

/// Skips `*`, `[…]`, and one `{…}`; returns that.
fn argument(mut rest: &str) -> (&str, &str) {
    rest = rest.strip_prefix('*').unwrap_or(rest);
    while let Some(more) = rest.strip_prefix('[') {
        match more.find(']') {
            Some(at) => rest = &more[at + 1..],
            None => return ("", rest),
        }
    }
    braced(rest).unwrap_or(("", rest))
}

/// Whether a command cites. `\acmcite` and `\IEEEcompsocitemizethanks` have text.
fn is_cite(name: &str) -> bool {
    name.contains("cite") && name != "acmcite" && !name.contains("itemize")
}

/// Reads a command; `rest` is what follows the backslash.
fn command<'t>(rest: &'t str, out: &mut Words) -> &'t str {
    let len = rest
        .find(|c: char| !c.is_ascii_alphabetic() && c != '@')
        .unwrap_or(rest.len());
    let (name, after) = rest.split_at(len);
    match name {
        "" => {
            let Some(c) = rest.chars().next() else {
                return rest;
            };
            let after = &rest[c.len_utf8()..];
            match c {
                '(' => return formula(after, "\\)", out),
                '[' => return formula(after, "\\]", out),
                '\\' => {
                    out.text.push(' ');
                    // `\\[2pt]`
                    if after.starts_with('[') {
                        return after.find(']').map_or(after, |at| &after[at + 1..]);
                    }
                }
                ' ' | ',' | ';' | ':' | '!' | '/' | '\n' => {
                    if c != ',' && c != '!' && c != '/' {
                        out.text.push(' ');
                    }
                }
                '%' | '&' | '#' | '_' | '$' | '{' | '}' => out.text.push(c),
                // An accent: its letter follows.
                _ => {}
            }
            after
        }
        "begin" | "end" => {
            out.text.push('\n');
            let Some((env, body)) = braced(after) else {
                return after;
            };
            let plain = env.trim_end_matches('*');
            if name == "begin" && FORMULAS.contains(&plain) {
                return formula(body, &format!("\\end{{{env}}}"), out);
            }
            if name == "begin" && (VERBATIM.contains(&plain) || crate::tex::is_code(plain)) {
                let end = format!("\\end{{{env}}}");
                if let Some(at) = body.find(&end) {
                    out.text.push_str(&body[..at]);
                    out.text.push('\n');
                    return &body[at + end.len()..];
                }
            }
            // Columns, widths and the like, also after `[t]`.
            let mut body = body;
            if let Some((option, rest)) = body.strip_prefix('[').and_then(|b| b.split_once(']')) {
                if name == "begin" && (rest.starts_with('{') || FLOATS.contains(&plain)) {
                    out.aside.push_str(option);
                    out.aside.push('\n');
                    body = rest;
                }
            }
            while let Some((columns, rest)) = braced(body).filter(|_| name == "begin") {
                out.aside.push_str(columns);
                out.aside.push('\n');
                body = rest;
            }
            body
        }
        "ss" | "o" | "O" | "ae" | "AE" | "oe" | "OE" | "l" | "L" | "i" | "j" => {
            out.text.push_str(match name {
                "o" => "ø",
                "O" => "Ø",
                "ae" => "æ",
                "AE" => "Æ",
                "oe" => "œ",
                "OE" => "Œ",
                "l" => "ł",
                "L" => "Ł",
                name => name,
            });
            after.trim_start_matches(' ')
        }
        "url" | "href" | "path" => {
            let (url, after) = argument(after);
            // With `\href`, the text comes after the address.
            if name == "href" {
                out.aside.push_str(url);
                out.aside.push('\n');
            } else {
                out.text.push_str(url);
            }
            after
        }
        "accentover" | "rtlword" | "drawnword" => argument(after).1,
        // Read aloud, not printed.
        "Description" => {
            let (spoken, after) = argument(after);
            out.aside.push_str(&words(spoken).text);
            out.aside.push('\n');
            out.text.push(' ');
            after
        }
        "verb" | "lstinline" => {
            let mark = after.chars().next().filter(|c| !c.is_whitespace());
            let inner = mark.and_then(|m| {
                let close = if m == '{' { '}' } else { m };
                after[m.len_utf8()..].split_once(close)
            });
            match inner {
                Some((code, after)) => {
                    out.text.push_str(code);
                    after
                }
                None => after,
            }
        }
        _ if SILENT.contains(&name) || is_cite(name) => {
            // Words before and after a citation: `\cite[see][p. 3]{key}`.
            let mut more = after;
            while let Some((note, rest)) = more
                .strip_prefix('[')
                .filter(|_| is_cite(name))
                .and_then(|m| m.split_once(']'))
            {
                out.aside.push_str(&words(note).text);
                out.aside.push('\n');
                more = rest;
            }
            out.text.push(' ');
            argument(more).1
        }
        _ => {
            // `\textbf{a}b` is one word, `Bee\inst{1}` is not.
            let joins = name.starts_with("text") || JOINS.contains(&name);
            if !(joins && after.starts_with('{')) {
                out.text.push(' ');
            }
            // A short form for heads of pages: `\section[One]{One}`
            let short = after.strip_prefix('[').and_then(|a| a.split_once("]{"));
            let same = |(s, l): &(&str, &str)| {
                !s.is_empty() && l.starts_with(s.trim_end_matches("\\ldots").trim_end())
            };
            if let Some((short, long)) = short.filter(same) {
                out.aside.push_str(short);
                out.aside.push('\n');
                out.text.push(' ');
                return long;
            }
            // `\lineskip=8pt`
            match after.strip_prefix('=') {
                Some(value) => {
                    value.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '.')
                }
                None => after,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(tex: &str) -> String {
        words(tex)
            .text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn text_is_told_from_commands() {
        assert_eq!(
            text("\\section{One \\emph{t}wo}\\label{sec:x} a~b\\\\[2pt] c"),
            "One two a b c"
        );
        assert_eq!(
            text("see~\\cite[p.~3]{knuth} and \\ref{fig} \\& 5\\,\\%"),
            "see and & 5%"
        );
        assert_eq!(text("a \\Description{of b} c"), "a c");
        assert_eq!(text("caf\\'e \\o re na\\\"{\\i}ve"), "cafe øre naive");
        assert_eq!(text("H$_2$O and $_{x}$ \\ce{CO2}"), "H_2O and _x CO2");
        assert_eq!(
            text("\\href{http://x.org}{here} \\url{y.org}"),
            "here y.org"
        );
        assert_eq!(
            text("{city={Oslo}, country={Norway}}"),
            "city= Oslo, country= Norway"
        );
    }

    #[test]
    fn formulas_and_comments_are_set_aside() {
        let all = words("a $x \\text{ if } y$ b % told\n\\begin{equation}z\\end{equation}c 5\\$");
        assert_eq!(
            all.text.split_whitespace().collect::<Vec<_>>(),
            ["a", "b", "c", "5$"]
        );
        assert!(all.aside.contains("if") && all.aside.contains("told") && all.aside.contains('z'));
    }

    #[test]
    fn environments_have_no_text_of_their_own() {
        assert_eq!(
            text("a \\begin{CJK}{UTF8}{min}北見\\end{CJK} b"),
            "a 北見 b"
        );
        assert_eq!(text("\\begin{lemma}[Zorn] c\\end{lemma}"), "Zorn c");
        assert_eq!(
            text("\\begin{figure}[htbp]\\fbox{\\parbox{\\dimexpr\\linewidth-2\\fboxsep}{\\lineskip=8pt a}}\\end{figure}"),
            "a"
        );
        assert_eq!(text("\\acmConference[A b]{A b}{May} c"), "A b May c");
        assert_eq!(text("\\adjustbox{max width=\\linewidth}{$x$} b"), "b");
        assert_eq!(
            text("\\begin{tabular}[t]{@{}l@{}}Punu\\\\ Puno\\end{tabular}"),
            "Punu Puno"
        );
    }

    #[test]
    fn broken_input_is_read_to_the_end() {
        for tex in [
            "\\",
            "$",
            "\\begin",
            "\\begin{equation}",
            "{",
            "\\cite[",
            "\\verb",
            "\\href{a",
        ] {
            words(tex);
        }
    }
}
