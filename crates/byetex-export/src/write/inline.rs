//! Text-level printing.

use super::preamble::is_own_word;
use super::Writer;
use crate::ir::{Cite, CiteForm, CiteItem, Color, FigureKind, Inline, Ref, RefTarget};
use crate::journals::Citations;
use crate::tex;

/// Words after which a full stop does not end the sentence.
const ABBREVIATIONS: &[&str] = &[
    "e.g", "i.e", "cf", "vs", "al", "fig", "figs", "eq", "eqs", "sec", "secs", "sect", "ref",
    "refs", "no", "nos", "vol", "ch", "chap", "app", "approx", "resp", "viz", "z.b", "d.h", "vgl",
    "bzw", "abb", "tab", "gl", "kap", "p", "pp", "s", "thm", "prop", "def", "p. ex", "dr", "prof",
];

/// Words an author types before a bare number.
const REFERENCE_WORDS: &[&str] = &[
    "fig",
    "figs",
    "figure",
    "figures",
    "abb",
    "abbildung",
    "abbildungen",
    "figura",
    "figuras",
    "tab",
    "tabs",
    "table",
    "tables",
    "tabelle",
    "tabellen",
    "tableau",
    "tableaux",
    "tabla",
    "tablas",
    "sec",
    "secs",
    "sect",
    "sects",
    "section",
    "sections",
    "subsection",
    "subsections",
    "abschnitt",
    "abschnitte",
    "abschnitten",
    "abschn",
    "kapitel",
    "kap",
    "sección",
    "secciones",
    "chapter",
    "chapters",
    "§",
    "§§",
    "appendix",
    "appendices",
    "app",
    "anhang",
    "annexe",
    "apéndice",
    "eq",
    "eqs",
    "eqn",
    "eqns",
    "equation",
    "equations",
    "gleichung",
    "gleichungen",
    "gl",
    "éq",
    "équation",
    "équations",
    "ecuación",
    "ecuaciones",
    "formula",
    "formulas",
    "theorem",
    "theorems",
    "thm",
    "lemma",
    "lemmas",
    "lemmata",
    "corollary",
    "corollaries",
    "proposition",
    "propositions",
    "prop",
    "props",
    "definition",
    "definitions",
    "def",
    "example",
    "examples",
    "remark",
    "remarks",
    "conjecture",
    "assumption",
    "assumptions",
    "claim",
    "satz",
    "théorème",
    "teorema",
    "algorithm",
    "algorithms",
    "alg",
    "algorithmus",
    "listing",
    "listings",
    "code",
    "program",
    "scheme",
    "schemes",
    "panel",
    "panels",
    "note",
    "footnote",
    "step",
    "steps",
    "line",
    "lines",
    "item",
    "items",
    "case",
    "cases",
];

/// Whether a visible citation of `key` is among these.
/// Whether a citation that prints the authors gives a title too, as styles
/// with notes do.
fn has_title(shown: &[Inline]) -> bool {
    shown.iter().any(|i| match i {
        Inline::Emph(b) => !crate::lower::front::text::plain(b).contains("al."),
        Inline::Quoted(_) => true,
        Inline::Text(t) => t.contains(['“', '„', '«']),
        _ => false,
    })
}

fn cites(body: &[Inline], key: &str) -> bool {
    body.iter().any(|inline| {
        matches!(inline, Inline::Cite(cite)
            if cite.form != CiteForm::Hidden && cite.items.iter().any(|item| item.key == key))
    })
}

/// The rest of a phrase: up to the first longer piece of text.
fn nearby(body: &[Inline]) -> &[Inline] {
    let far = |i: &Inline| matches!(i, Inline::Text(t) if t.chars().count() > 12);
    &body[..body.iter().position(far).unwrap_or(body.len())]
}

impl Writer<'_> {
    pub fn inlines(&mut self, body: &[Inline]) -> String {
        let before = self.before.take().unwrap_or_default();
        let free = set_free(body, self.raises_citations());
        let body = free.as_deref().unwrap_or(body);
        let mut out = String::new();
        let mut skip = false;
        for (i, inline) in body.iter().enumerate() {
            let next = match body.get(i + 1) {
                Some(Inline::Text(t)) => t.as_str(),
                _ => "",
            };
            if let Inline::Cite(cite) = inline {
                self.cited_later = cite
                    .items
                    .iter()
                    .all(|item| cites(nearby(&body[i + 1..]), &item.key));
            }
            match inline {
                Inline::Text(text) if std::mem::take(&mut skip) => {
                    let text = text.strip_prefix(')').unwrap_or(text);
                    self.inline(&Inline::Text(text.to_string()), &before, &mut out);
                }
                Inline::Ref(r) => {
                    let at = out.len();
                    self.reference(r, &before, next, &mut out);
                    // The number brings its own parentheses.
                    let own = out.get(at..).is_some_and(|r| r.starts_with("\\eqref"));
                    if own && out[..at].ends_with('(') && next.starts_with(')') {
                        out.remove(at - 1);
                        skip = true;
                    }
                }
                _ => self.inline(inline, &before, &mut out),
            }
        }
        // A bracket after `\\`, `\item` and the like would be read as an option.
        if out.starts_with('[') && before.is_empty() {
            out.insert_str(0, "{}");
        }
        out
    }

    /// Whether the class prints citations as raised numbers.
    fn raises_citations(&self) -> bool {
        let aip = ["apl", "jap", "jcp", "rsi", "pof", "pop"];
        matches!(self.journal.class, "achemso" | "nature" | "spie")
            || self.journal.id == "rsc"
            || aip.contains(&self.journal.id)
    }

    /// Prints the inside of some markup, which goes on with the sentence.
    pub(super) fn nested(&mut self, body: &[Inline], before: &str, out: &str) -> String {
        let tail = |s: &str| -> String {
            let mut last: Vec<char> = s.chars().rev().take(40).collect();
            last.reverse();
            last.into_iter().collect()
        };
        let context = format!("{}{}", tail(before), tail(out));
        // Even an empty context says that this is no paragraph of its own.
        self.before = Some(if context.is_empty() {
            " ".into()
        } else {
            context
        });
        let one = std::mem::replace(&mut self.one_paragraph, true);
        let text = self.inlines(body);
        self.one_paragraph = one;
        text
    }

    /// A section title: no line breaks, and maths with a plain twin for the
    /// PDF bookmarks. Footnotes are kept out of the running head.
    pub fn heading(&mut self, body: &[Inline]) -> (String, String) {
        let body = crate::journals::parts::uncolored(body);
        let mut bare = body.to_vec();
        let (mut notes, mut long) = (false, false);
        crate::lower::front::text::visit_inlines(&mut bare, &mut |line| {
            let all = line.len();
            line.retain(|i| match i {
                Inline::Footnote { body, .. } => {
                    long |= !body.iter().all(|b| matches!(b, crate::ir::Block::Par(_)));
                    false
                }
                i => !matches!(i, Inline::FootnoteRef(_)),
            });
            notes |= line.len() < all;
        });
        let option = if notes {
            format!("[{{{}}}]", self.heading_text(&bare))
        } else {
            String::new()
        };
        self.marks_only = long;
        let text = self.heading_text(&body);
        self.marks_only = false;
        (option, text)
    }

    fn heading_text(&mut self, body: &[Inline]) -> String {
        let around = std::mem::replace(&mut self.roman, false);
        self.in_heading = true;
        let one = std::mem::replace(&mut self.one_paragraph, true);
        let mut text = String::new();
        for inline in body {
            let part = match inline {
                Inline::Break => " ".to_string(),
                _ => {
                    let mut part = String::new();
                    self.inline(inline, &text.clone(), &mut part);
                    part
                }
            };
            text.push_str(&part);
        }
        self.roman = around;
        self.in_heading = false;
        self.one_paragraph = one;
        let text = self.keep_case(text).trim().to_string();
        if self.known.hyperref && tex::has_stacked_accents(&text) {
            let words = crate::journals::parts::text_of(&body.to_vec());
            let plain = words.replace(['\\', '{', '}', '%', '#', '&', '$', '_', '^', '~'], " ");
            return format!("\\texorpdfstring{{{text}}}{{{plain}}}");
        }
        text
    }

    fn wrap(&mut self, command: &str, body: &[Inline], before: &str, out: &mut String) {
        let around = std::mem::replace(&mut self.roman, false);
        let body = self.nested(body, before, out);
        self.roman = around;
        if !body.is_empty() {
            out.push_str(&format!("\\{command}{{{body}}}"));
        }
    }

    /// Highlighted words that may run over several lines.
    fn marked(&mut self, c: Color, body: &str) -> String {
        // The plain package cannot take accents before version 3.
        let package = match body.is_ascii() {
            true => "soul",
            false => "soulutf8",
        };
        let loading = |package: &str| {
            format!(
                "\\IfFileExists{{{package}.sty}}{{\\usepackage{{{package}}}}}{{}}\n\
                 \\providecommand{{\\hl}}[1]{{#1}}\n\\providecommand{{\\sethlcolor}}[1]{{}}"
            )
        };
        let (plain, wide) = (loading("soul"), loading("soulutf8"));
        match self.preamble.iter().position(|l| *l == plain) {
            Some(at) if package == "soulutf8" => self.preamble[at] = wide,
            Some(_) => {}
            None if self.preamble.contains(&wide) => {}
            None => self.define(&loading(package)),
        }
        let color = format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b);
        // The first colour is the usual one.
        let first = "\\definecolor{marker}{HTML}{";
        let usual = format!("{first}{color}}}\n\\sethlcolor{{marker}}");
        if !self.preamble.iter().any(|l| l.starts_with(first)) {
            self.define(&usual);
        }
        if self.preamble.contains(&usual) {
            return format!("\\hl{{{body}}}");
        }
        self.define(&format!(
            "\\definecolor{{marker{color}}}{{HTML}}{{{color}}}"
        ));
        format!("{{\\sethlcolor{{marker{color}}}\\hl{{{body}}}}}")
    }

    /// Writes `$_2$` or `$^{-1}$` if the index is a number and looks the same
    /// in a formula.
    fn index(&self, text: &str, below: bool, before: &str, out: &mut String) -> bool {
        let Some(tex) = index_figures(text) else {
            return false;
        };
        let context = if out.is_empty() { before } else { out.as_str() };
        let letters = context
            .chars()
            .rev()
            .take_while(|c| c.is_alphabetic())
            .count();
        // Not a mark at the start of a line or a note after a word.
        let hangs = match context.chars().last() {
            Some(')' | ']' | '}' | '$' | '%' | '°') => true,
            Some(c) if c.is_ascii_digit() => true,
            Some(c) if c.is_alphabetic() => below || letters < 4,
            _ => false,
        };
        let sans = self.in_table && self.journal.class.starts_with("cas-");
        let plain = self.roman && !self.italic && !sans && hangs;
        if !plain && !text.contains('−') {
            return false;
        }
        let sign = if below { '_' } else { '^' };
        let tex = match tex.chars().count() {
            1 => format!("{sign}{tex}"),
            _ => format!("{sign}{{{tex}}}"),
        };
        if !out.ends_with('$') || out.ends_with("\\$") {
            out.push_str(&format!("${tex}$"));
            return true;
        }
        // Goes on with the formula before it.
        let inner = out[..out.len() - 1].rsplit('$').next().unwrap_or_default();
        let other = if below { '^' } else { '_' };
        let simple = inner.ends_with(|c: char| c.is_ascii_alphanumeric())
            && !inner.contains(['_', '^', ' ']);
        let join = match inner.starts_with(other) {
            true => "{}",
            false if simple => "",
            false => return false,
        };
        out.pop();
        out.push_str(&format!("{join}{tex}$"));
        true
    }

    fn inline(&mut self, inline: &Inline, before: &str, out: &mut String) {
        match inline {
            Inline::Text(text) => {
                if is_long_formula(out) && text.starts_with(|c: char| c == '(' || c.is_uppercase())
                {
                    out.push_str("\\allowbreak ");
                    self.stiff = true;
                }
                let tied = match self.in_table {
                    true => None,
                    false => tie_units(text),
                };
                let mut text = self.text(tied.as_deref().unwrap_or(text));
                if self.bold {
                    text = bold_signs(&text);
                }
                // The end of one piece and the start of the next can meet in
                // a ligature or run into a command's option.
                match (out.chars().last(), text.chars().next()) {
                    (Some('`'), Some('`')) | (Some('\''), Some('\'')) => text.insert_str(0, "\\,"),
                    (Some('-'), Some('-')) => text.insert_str(0, "{}"),
                    (_, Some('[' | '*')) if out.trim_end().ends_with("\\\\") => {
                        text.insert_str(0, "{}")
                    }
                    _ => {}
                }
                // `cm²` as the author typed it.
                let mut rest = text.as_str();
                while let Some((at, below)) =
                    [("\\textsubscript{", true), ("\\textsuperscript{", false)]
                        .iter()
                        .filter_map(|(c, below)| Some((rest.find(c)?, *below)))
                        .min()
                {
                    out.push_str(&rest[..at]);
                    let Some((command, tail)) = rest[at..].split_once('}') else {
                        rest = &rest[at..];
                        break;
                    };
                    let figures = command.split_once('{').map_or("", |c| c.1);
                    if !self.index(figures, below, before, out) {
                        out.push_str(command);
                        out.push('}');
                    }
                    rest = tail;
                }
                out.push_str(rest);
            }
            Inline::Break if self.in_table => out.push_str("\\newline\n"),
            Inline::Break => {
                let len = out.trim_end().len();
                out.truncate(len);
                // A break with nothing before it is an error in LaTeX.
                if !out.is_empty() && !out.ends_with("\\\\") {
                    out.push_str(" \\\\\n");
                }
            }
            Inline::NoBreakSpace => out.push('~'),
            Inline::Strong(b) if self.bold => {
                let body = self.nested(b, before, out);
                out.push_str(&body);
            }
            Inline::Strong(b) => {
                let around = std::mem::replace(&mut self.bold, !self.in_heading);
                let from = out.len();
                self.wrap("textbf", b, before, out);
                self.bold = around;
                let whole = out[from..]
                    .strip_prefix("\\textbf{{\\boldmath$")
                    .and_then(|t| t.strip_suffix("$}}"))
                    .filter(|t| !t.contains('$'))
                    .map(|t| format!("\\textbf{{\\boldmath${t}$}}"));
                if let Some(whole) = whole {
                    out.replace_range(from.., &whole);
                }
            }
            Inline::Emph(b) => {
                let around = std::mem::replace(&mut self.italic, true);
                self.wrap("emph", b, before, out);
                self.italic = around;
            }
            Inline::SmallCaps(b) => self.wrap("textsc", b, before, out),
            Inline::Underline(b) => self.wrap("underline", b, before, out),
            Inline::Overline(b) => {
                let body = self.nested(b, before, out);
                if !body.is_empty() {
                    out.push_str(&format!("$\\overline{{\\mbox{{{body}}}}}$"));
                }
            }
            Inline::Turned(angle, b) => {
                self.need("graphicx");
                let body = self.nested(b, before, out);
                out.push_str(&format!("\\rotatebox{{{angle}}}{{{body}}}"));
            }
            Inline::Strike(b) => {
                // `ulem` is not in every TeX installation.
                self.define(
                    "\\DeclareRobustCommand{\\sout}[1]{\\leavevmode\\rlap{\\rule[0.5ex]{\\widthof{#1}}{0.4pt}}#1}",
                );
                self.need("calc");
                self.wrap("sout", b, before, out)
            }
            // `m$^{-1}$` rather than `m\textsuperscript{$-1$}`.
            Inline::Sub(b) | Inline::Super(b) if lone_math(b).is_some() && !out.ends_with('$') => {
                let sign = if matches!(inline, Inline::Sub(_)) {
                    '_'
                } else {
                    '^'
                };
                let inner = self.nested(b, before, out);
                let inner = inner.trim_matches('$');
                out.push_str(&format!("${sign}{{{inner}}}$"));
            }
            Inline::Sub(b) | Inline::Super(b)
                if matches!(b.as_slice(), [Inline::Text(t)]
                    if self.index(t, matches!(inline, Inline::Sub(_)), before, out)) => {}
            Inline::Sub(b) => self.wrap("textsubscript", b, before, out),
            Inline::Super(b) => self.wrap("textsuperscript", b, before, out),
            Inline::Colored(c, b) => {
                let body = self.nested(b, before, out);
                if !self.on_fill && is_light(*c) {
                    out.push_str(&body);
                    return;
                }
                let color = self.color(*c);
                out.push_str(&format!("\\textcolor{{{color}}}{{{body}}}"));
            }
            Inline::Highlight(c, b) => {
                let body = self.nested(b, before, out);
                // A coloured box does not break over lines.
                let long = crate::write::measure::math(&body) > 15.0;
                if long && !only_words(&body) {
                    self.warn("Highlighting of longer passages is left out where they hold more than words.");
                    out.push_str(&body);
                    return;
                }
                self.need("xcolor");
                if long {
                    out.push_str(&self.marked(*c, &body));
                    return;
                }
                self.define(
                    "\\DeclareRobustCommand{\\highlight}[2]{{\\setlength{\\fboxsep}{1pt}\\colorbox[HTML]{#1}{#2}}}",
                );
                out.push_str(&format!(
                    "\\highlight{{{:02X}{:02X}{:02X}}}{{{body}}}",
                    c.r, c.g, c.b
                ));
            }
            Inline::Code(code) => {
                let inner = code.trim_start_matches(' ');
                let deep = code.len() - inner.len();
                let code = if deep > 0 && out.ends_with("\\\\\n") {
                    // Plain spaces get lost there.
                    out.push_str(&format!("\\hspace*{{{:.1}em}}", deep as f64 * 0.525));
                    inner
                } else {
                    code.as_str()
                };
                let code = self.code_text(code);
                out.push_str(&format!("\\texttt{{{code}}}"));
            }
            Inline::Quoted(b) => {
                let (open, close) = match self.lang() {
                    "de" | "cs" | "sk" | "sl" => ("„", "“"),
                    "fr" => ("«~", "~»"),
                    "es" | "it" | "pt" => ("«", "»"),
                    "pl" | "ro" | "hu" => ("„", "”"),
                    "sv" | "fi" => ("”", "”"),
                    _ => ("``", "''"),
                };
                let body = self.nested(b, before, out);
                let gap = |a: bool| if a { "\\," } else { "" };
                out.push_str(&format!(
                    "{open}{}{body}{}{close}",
                    gap(open.ends_with('`') && body.starts_with('`')),
                    gap(close.starts_with('\'') && body.ends_with('\'')),
                ));
            }
            // `$$` would open a display.
            Inline::Math(tex) if tex.trim().is_empty() => {}
            // The bookmarks need it in plain letters.
            Inline::Math(math) if self.in_heading && self.known.hyperref => {
                let math = self.math(math);
                let plain = tex::plain_math(&math);
                out.push_str(&format!("\\texorpdfstring{{${math}$}}{{{plain}}}"));
            }
            Inline::Math(math) => {
                let wide = self
                    .narrow
                    .is_some_and(|room| super::math::sticks_out(math, room));
                let mut math = self.inline_math(math);
                if wide && math.starts_with('$') {
                    self.need("adjustbox");
                    math = format!("\\adjustbox{{max width=\\linewidth}}{{{math}}}");
                }
                let math = &math;
                if !math.is_empty() {
                    // `$$` would open a display.
                    if math.starts_with('$') && out.ends_with('$') && !out.ends_with("\\$") {
                        out.push_str("{}");
                    }
                    out.push_str(math);
                }
            }
            Inline::Ref(r) => self.reference(r, before, "", out),
            Inline::Cite(cite) => self.cite(cite, before, out),
            Inline::Link { url, body } => self.link(url, body, before, out),
            Inline::Jump { label, body } => {
                let body = self.nested(body, before, out);
                self.targets.insert(label.clone());
                let label = self.label(label);
                if self.exists(&label) && self.need("hyperref") {
                    out.push_str(&format!("\\hyperref[{label}]{{{body}}}"));
                } else {
                    out.push_str(&body);
                }
            }
            Inline::Anchor(label) => {
                if self.known.targets.contains(label) || self.known.labels.is_none() {
                    self.need("hyperref");
                    // Captions and headings are also written to files.
                    let protect = match self.in_argument || self.in_heading || self.one_paragraph {
                        true => "\\protect",
                        false => "",
                    };
                    let label = self.label(label);
                    out.push_str(&format!("{protect}\\phantomsection\\label{{{label}}}"));
                }
            }
            Inline::Footnote {
                body,
                label,
                number,
                bare,
            } => {
                // Typst swallows the space before a note.
                if out.ends_with(' ') && !out.ends_with("\\ ") {
                    out.truncate(out.trim_end_matches(' ').len());
                }
                let outer = std::mem::replace(&mut self.in_argument, true);
                let held = std::mem::take(&mut self.held_notes);
                let marks_only = std::mem::take(&mut self.marks_only);
                let protect = if self.in_heading { "\\protect" } else { "" };
                let body = self.blocks(body);
                self.marks_only = marks_only;
                self.held_notes = held;
                self.in_argument = outer;
                if *bare && (self.in_float || self.in_table || marks_only || self.in_heading) {
                    out.push_str(&format!(" {}", body.trim()));
                    return;
                }
                let body = if self.notes_take_paragraphs() && !self.one_paragraph {
                    body.trim().to_string()
                } else {
                    tex::one_paragraph(&body)
                };
                // REVTeX marks the notes of a float with letters of its own.
                if self.in_float && self.journal.class == "revtex4-2" {
                    let label = label.as_ref().map(|l| self.label(l));
                    let label = label.map(|l| format!("\\label{{{l}}}")).unwrap_or_default();
                    self.table_notes.push(format!("{}{label}", body.trim()));
                    let n = self.table_notes.len();
                    out.push_str(&format!("{protect}\\footnotemark[{n}]"));
                    return;
                }
                if let Some(n) = number.filter(|_| self.paper.counts_notes) {
                    // The class may count those of the title page as well.
                    if self.next_note != Some(n) && n > 0 && !self.in_argument {
                        out.push_str(&format!("\\setcounter{{footnote}}{{{}}}", n - 1));
                    }
                    self.next_note = Some(n + 1);
                }
                if self.in_float || self.in_table || marks_only {
                    // LaTeX loses the text of notes in floats and tables.
                    let label = label.as_ref().map(|l| self.label(l));
                    let label = label.map(|l| format!("\\label{{{l}}}")).unwrap_or_default();
                    let note = format!("{}{label}", body.trim());
                    self.held_notes.push(note);
                    out.push_str(&format!("{protect}\\footnotemark{{}}"));
                    return;
                }
                let label = match label {
                    Some(label) => format!("\\label{{{}}}", self.label(label)),
                    None => String::new(),
                };
                if *bare {
                    self.define(
                        "\\newcommand{\\asidenote}[1]{{\\renewcommand{\\thefootnote}{}\\footnotetext{#1}}} % beside the text in the original",
                    );
                    out.push_str(&format!("{protect}\\asidenote{{{label}{}}}", body.trim()));
                    return;
                }
                // REVTeX writes notes to a file, where these would fall apart.
                let written = self.journal.class == "revtex4-2";
                let body = match body.contains("\\begin{") || body.contains("\\endgraf") {
                    true if written => format!("\\unexpanded{{{body}}}"),
                    _ => body,
                };
                out.push_str(&format!("{protect}\\footnote{{{label}{}}}", body.trim()));
            }
            Inline::FootnoteRef(label) => {
                out.push_str(&format!(
                    "\\textsuperscript{{\\ref{{{}}}}}",
                    self.label(label)
                ));
            }
            Inline::Stack(lines) => {
                let lines: Vec<String> = lines
                    .iter()
                    .map(|line| self.inlines(line).trim().to_string())
                    .collect();
                out.push_str(&format!(
                    "\\begin{{tabular}}[t]{{@{{}}l@{{}}}}{}\\end{{tabular}}",
                    lines.join("\\\\ ")
                ));
            }
            Inline::Held(blocks) => {
                let blocks = self.blocks(blocks);
                out.push_str(blocks.trim());
            }
            Inline::Graphic(graphic) => {
                let graphic = self.graphic(graphic);
                out.push_str(&graphic);
            }
            Inline::Blank { width, dots } => {
                // A cell or an argument may have no width to fill.
                let tight = self.in_table || self.in_argument;
                let width = match width {
                    None if !tight => None,
                    None => Some(self.line_width() * 0.3),
                    Some(w) => Some(w.min(self.line_width() * 0.9)),
                };
                out.push_str(&match (width, dots) {
                    (None, false) => "\\hrulefill".to_string(),
                    (None, true) => "\\dotfill".to_string(),
                    (Some(w), false) => format!("\\rule{{{w:.0}bp}}{{0.4pt}}"),
                    (Some(w), true) => format!("\\makebox[{w:.0}bp]{{\\dotfill}}"),
                });
                // A command takes the letters after it.
                if width.is_none() {
                    out.push_str("{}");
                }
            }
        }
    }

    /// Whether some `\label` with this name gets printed.
    fn exists(&self, label: &str) -> bool {
        self.known
            .labels
            .as_ref()
            .is_none_or(|labels| labels.contains(label))
    }

    fn link(&mut self, url: &str, body: &[Inline], before: &str, out: &mut String) {
        let plain = match body {
            [] => Some(url),
            [Inline::Text(t) | Inline::Code(t)] => Some(t.as_str()),
            _ => None,
        };
        let bare = |s: &str| {
            let s = s.trim().trim_end_matches('/');
            ["https://", "http://", "mailto:", "www."]
                .iter()
                .fold(s, |s, p| s.strip_prefix(p).unwrap_or(s))
                .to_string()
        };
        if !self.need("hyperref") {
            let body = self.nested(body, before, out);
            out.push_str(&body);
            return;
        }
        // In the argument of `\multicolumn` it would end the cell.
        let table = self.in_table;
        let address = |url: &str| match tex::url(url) {
            url if table => url.replace('&', "\\&"),
            url => url,
        };
        let target = address(url);
        match plain {
            // Addresses fall apart on their way to the bookmarks.
            Some(text) if self.in_heading && (text == url || bare(text) == bare(url)) => {
                let shown = tex::code(bare(text).as_str());
                let shown = match text == url && !url.starts_with("mailto:") {
                    true => tex::code(text),
                    false => shown,
                };
                out.push_str(&format!("\\href{{{target}}}{{\\texttt{{{shown}}}}}"));
            }
            // The address itself, or a part of it that must be able to break.
            Some(text)
                if bare(text) == bare(url)
                    || !text.trim().contains(' ') && looks_like_url(text) =>
            {
                if text.chars().count() > 30 {
                    self.need("xurl");
                }
                if text == url {
                    out.push_str(&format!("\\url{{{target}}}"));
                } else {
                    let shown = address(text);
                    out.push_str(&format!("\\href{{{target}}}{{\\nolinkurl{{{shown}}}}}"));
                }
            }
            _ => {
                let body = self.nested(body, before, out);
                out.push_str(&format!("\\href{{{target}}}{{{body}}}"));
            }
        }
    }

    /// The name of a colour, defined in the preamble unless xcolor has it.
    fn color(&mut self, c: Color) -> String {
        self.need("xcolor");
        let known = match (c.r, c.g, c.b) {
            (0, 0, 0) => "black",
            (255, 255, 255) => "white",
            (255, 0, 0) => "red",
            (0, 255, 0) => "green",
            (0, 0, 255) => "blue",
            _ => "",
        };
        if !known.is_empty() {
            return known.into();
        }
        let at = match self.colors.iter().position(|x| *x == c) {
            Some(at) => at,
            None => {
                self.colors.push(c);
                self.colors.len() - 1
            }
        };
        let hue = hue(c);
        let same = self.colors[..at].iter().filter(|x| self::hue(**x) == hue);
        let name = match same.count() {
            0 => format!("text{hue}"),
            n => format!("text{hue}{}", n + 1),
        };
        self.define(&format!(
            "\\definecolor{{{name}}}{{HTML}}{{{:02X}{:02X}{:02X}}}",
            c.r, c.g, c.b
        ));
        name
    }

    /// `\url{…}` for an address.
    pub fn url(&mut self, url: &str) -> String {
        let mut out = String::new();
        self.link(url, &[], " ", &mut out);
        out
    }

    fn cite(&mut self, cite: &Cite, before: &str, out: &mut String) {
        let keys = |items: &[CiteItem]| -> String {
            let keys: Vec<&str> = items.iter().map(|i| i.key.as_str()).collect();
            keys.join(",")
        };
        let (natbib, author_year) = match self.journal.citations {
            // Entries typed by the author tell natbib neither names nor years.
            Citations::Natbib { author_year } => (true, author_year && !self.paper.bib.is_empty()),
            Citations::Numeric => (false, false),
        };
        // Numeric styles seldom tell natbib who the authors are.
        let named =
            natbib && (author_year || self.journal.cites_names) && !self.paper.bib.is_empty();
        if natbib {
            self.need_with("natbib", self.journal.natbib);
        }
        let shown = |w: &mut Self, item: &CiteItem| -> String {
            let text = w.nested(&item.shown, before, "x");
            text.trim().to_string()
        };
        match cite.form {
            CiteForm::Hidden => {
                let safe = if self.in_float { "\\protect" } else { "" };
                out.push_str(&format!("{safe}\\nocite{{{}}}", keys(&cite.items)));
                return;
            }
            CiteForm::Full => {
                let mut texts = Vec::new();
                for item in &cite.items {
                    texts.push(shown(self, item));
                }
                out.push_str(&texts.join("; "));
                let safe = if self.in_float { "\\protect" } else { "" };
                out.push_str(&format!("{safe}\\nocite{{{}}}", keys(&cite.items)));
                return;
            }
            CiteForm::Author | CiteForm::Year if named => {
                let command = if cite.form == CiteForm::Author {
                    "citeauthor"
                } else {
                    "citeyear"
                };
                for (i, item) in cite.items.iter().enumerate() {
                    out.push_str(if i > 0 { ", " } else { "" });
                    out.push_str(&format!("\\{command}{{{}}}", item.key));
                }
                return;
            }
            CiteForm::Author | CiteForm::Year => {
                let mut texts = Vec::new();
                for item in &cite.items {
                    texts.push(shown(self, item));
                }
                out.push_str(&texts.join(", "));
                // The number leads to the entry. `Knuth (1984)` in two halves
                // needs it once.
                let (gap, command) = if self.cited_later {
                    (
                        "",
                        if self.in_float {
                            "protect\\nocite"
                        } else {
                            "nocite"
                        },
                    )
                } else {
                    ("~", "cite")
                };
                out.push_str(&format!("{gap}\\{command}{{{}}}", keys(&cite.items)));
                return;
            }
            CiteForm::Prose
                if !named || !author_year && cite.items.iter().any(|i| has_title(&i.shown)) =>
            {
                for (i, item) in cite.items.iter().enumerate() {
                    out.push_str(if i > 0 { ", " } else { "" });
                    let names = shown(self, item);
                    if !names.is_empty() {
                        out.push_str(&names);
                        out.push('~');
                    }
                    let note = self.note(item, before, out);
                    out.push_str(&format!("\\cite{note}{{{}}}", item.key));
                }
                return;
            }
            CiteForm::Prose | CiteForm::Normal => {}
        }

        // Live numbers.
        self.need("hyperref");
        // Neighbours without a page number share one command.
        let mut runs: Vec<&[CiteItem]> = Vec::new();
        let mut from = 0;
        for (i, item) in cite.items.iter().enumerate() {
            if item.supplement.is_some() {
                if from < i {
                    runs.push(&cite.items[from..i]);
                }
                runs.push(&cite.items[i..=i]);
                from = i + 1;
            }
        }
        if from < cite.items.len() {
            runs.push(&cite.items[from..]);
        }
        let mut prose =
            cite.form == CiteForm::Prose || (author_year && in_sentence(&format!("{before}{out}")));
        if author_year && cite.form == CiteForm::Normal {
            // `see Ref. [3]` is `see Knuth (1984)` in this style.
            for word in ["Ref.", "Refs.", "Reference", "References"] {
                let text = out.trim_end_matches(['~', ' ', '\n']);
                let cut = text.strip_suffix(word).map(str::len);
                let alone = |at: &usize| out[..*at].ends_with([' ', '\n', '(']) || *at == 0;
                if let (true, Some(at)) = (text.len() < out.len(), cut.filter(alone)) {
                    out.truncate(at);
                    prose = true;
                    break;
                }
            }
        }
        // Names and a year are long: a line may end before them.
        if !prose && !author_year {
            tie(out);
        }
        let several = author_year && !prose && runs.len() > 1;
        let command = match (natbib, prose) {
            (true, true) => "citet",
            (true, false) if several => "citealp",
            (true, false) if author_year => "citep",
            _ => "cite",
        };
        let mut parts = Vec::new();
        for run in runs {
            let note = match run {
                [item] => self.note(item, before, out),
                _ => String::new(),
            };
            parts.push(format!("\\{command}{note}{{{}}}", keys(run)));
        }
        if several {
            out.push_str(&format!("\\citetext{{{}}}", parts.join("; ")));
        } else {
            out.push_str(&parts.join(", "));
        }
    }

    /// `[p.~5]`, or nothing.
    fn note(&mut self, item: &CiteItem, before: &str, out: &str) -> String {
        match &item.supplement {
            Some(note) => {
                let note = self.nested(note, before, out);
                // Pages stay with their number.
                let note = [
                    "p. ", "pp. ", "S. ", "Sec. ", "Ch. ", "ch. ", "chap. ", "Thm. ",
                ]
                .iter()
                .fold(note, |note, p| match note.strip_prefix(p) {
                    Some(rest) => format!("{}~{rest}", p.trim_end()),
                    None => note,
                });
                format!("[{}]", tex::optional(&note))
            }
            None => String::new(),
        }
    }

    fn reference(&mut self, r: &Ref, before: &str, next: &str, out: &mut String) {
        self.targets.insert(r.label.clone());
        let label = self.label(&r.label);
        if !self.exists(&label) {
            self.warn(format!(
                "The reference to “{}” has no target in the LaTeX file.",
                r.label
            ));
        }
        let context = format!("{before}{out}");
        let start = at_start(&context);
        let supplement = self.nested(&r.supplement, before, out);
        let bracket = next.starts_with(')') && !r.page;
        let typed = typed_word(&context, &supplement)
            || bracket && r.target == RefTarget::Equation && typed_before_bracket(&context);

        let words = self.journal.words;
        let own_series = matches!(self.zones.place(&r.label), super::zones::Zone::Own(_));
        let in_letters = *self.zones.place(&r.label) == super::zones::Zone::Letters;
        let said = crate::lower::front::text::plain(&r.supplement);
        let house = match &r.target {
            _ if r.page || self.lang() != "en" => None,
            // `Derivation of (3)` alone says little.
            RefTarget::Equation if self.in_heading => None,
            // `Extended Data Fig. 1`, `Appendix S1`
            RefTarget::Figure(_) if super::zones::is_other_series(&supplement) => None,
            // `Map 1`
            RefTarget::Figure(FigureKind::Image) if is_own_word(&said, "en", "figure") => None,
            RefTarget::Figure(FigureKind::Table) if is_own_word(&said, "en", "table") => None,
            RefTarget::Heading { .. } | RefTarget::Appendix { .. }
                if own_series && !supplement.eq_ignore_ascii_case("section") =>
            {
                None
            }
            RefTarget::Figure(FigureKind::Image) => words.figure,
            RefTarget::Figure(FigureKind::Table) => words.table,
            // `Sekcia 1`, in a paper that does not say its language.
            RefTarget::Heading { .. } if !is_section_word(&said) => None,
            RefTarget::Heading { .. } => words.section,
            // Called a section by the paper.
            RefTarget::Appendix { .. }
                if supplement.eq_ignore_ascii_case("section")
                    && !(self.journal.appendix_word && in_letters) =>
            {
                words.section
            }
            RefTarget::Equation => words.equation,
            _ => None,
        };
        // `((3), Table 1)` is hard to read, so the word stays there.
        let first =
            context.ends_with('(') && r.target == RefTarget::Equation && !next.starts_with(')');
        let house = house.map(|w| if start || first { w.start } else { w.mid });
        // An equation number alone looks like a list item at the start of a
        // sentence.
        let lonely = start && r.target == RefTarget::Equation && !r.page;
        // A bare `(1b)` looks like the number of an equation.
        let bare =
            supplement.is_empty() && !r.custom && context.ends_with('(') && !r.page && !r.part;
        let bare =
            bare && (r.target == RefTarget::Figure(FigureKind::Image) || self.is_part(&r.label));
        let word = if typed && !r.custom {
            String::new()
        } else if bare && self.lang() == "en" {
            house
                .or(words.figure.map(|w| w.mid))
                .unwrap_or("Figure")
                .to_string()
        } else if r.custom && !(supplement.is_empty() && lonely) {
            supplement
        } else if supplement.is_empty() && !lonely {
            String::new()
        } else {
            match house {
                Some(word) => word.to_string(),
                None if supplement.is_empty() => match self.lang() {
                    "de" => "Gleichung",
                    "fr" => "Équation",
                    "es" => "Ecuación",
                    "it" => "Equazione",
                    "pt" => "Equação",
                    "ru" => "Уравнение",
                    "vi" => "Phương trình",
                    "uk" => "Рівняння",
                    _ => "Equation",
                }
                .to_string(),
                None if start => capital(&supplement),
                None => supplement,
            }
        };
        if matches!(
            r.target,
            RefTarget::Heading { .. } | RefTarget::Appendix { .. }
        ) {
            self.refers_to_sections = true;
            if let RefTarget::Heading { level } | RefTarget::Appendix { level } = r.target {
                self.deepest_section = self.deepest_section.max(level);
            }
        }
        // Some classes print the word themselves.
        let sign = self.paper.section_sign
            && matches!(r.target, RefTarget::Heading { .. })
            && !word.contains('§')
            && !context.trim_end_matches([' ', '~']).ends_with('§')
            // Typed as it is, word and number.
            && !(typed && r.supplement.is_empty() && !r.custom)
            && !r.page;
        let word = match word.as_str() {
            _ if !sign => word,
            "" => "§".to_string(),
            // Elsewhere the class has its own look of the numbers.
            _ if self.journal.class != "article" => word,
            _ => format!("{word}~§"),
        };
        let by_class = matches!(r.target, RefTarget::Appendix { .. }) && self.journal.appendix_word;
        let by_class = by_class && in_letters && !r.page;
        if by_class && word_is_appendix(&word) {
            // `\ref` prints it.
        } else if !word.is_empty() {
            out.push_str(&word);
            if !word.ends_with(['~', '(', '§']) {
                out.push('~');
            }
        } else if typed {
            tie(out);
        }
        if by_class {
            // `appendix Appendix A`
            let before = out.trim_end_matches([' ', '~']);
            let at = before.rfind([' ', '~', '(', '\n']).map_or(0, |i| i + 1);
            if at > 0 && word_is_appendix(&before[at..]) {
                out.truncate(at);
            }
        }
        let command = match r.target {
            _ if r.page => "pageref",
            _ if r.part => {
                self.define("\\MakeRobust\\subref % for captions");
                "subref"
            }
            RefTarget::Equation => "eqref",
            _ => "ref",
        };
        if command == "eqref" {
            self.need("amsmath");
        }
        out.push_str(&format!("\\{command}{{{label}}}"));
    }
}

/// Whether it is English for a part of the paper.
fn is_section_word(word: &str) -> bool {
    let word = word.to_lowercase();
    let word = word.trim_matches([' ', '.', '\u{a0}']);
    let known = ["sec", "chap", "part", "appendi", "paragraph", "§"];
    word.is_empty() || word == "ch" || known.iter().any(|k| word.contains(k))
}

/// The formula that is all there is.
fn lone_math(body: &[Inline]) -> Option<&str> {
    match body {
        [Inline::Math(math)] if !math.contains('$') => Some(math),
        _ => None,
    }
}

/// What people call a colour.
fn hue(c: Color) -> &'static str {
    let [r, g, b] = [c.r, c.g, c.b].map(i32::from);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let span = max - min;
    if span < 24 {
        return "gray";
    }
    let sixth = if max == r {
        (g - b) * 60 / span
    } else if max == g {
        120 + (b - r) * 60 / span
    } else {
        240 + (r - g) * 60 / span
    };
    match sixth.rem_euclid(360) {
        15..=44 => "orange",
        45..=69 => "yellow",
        70..=164 => "green",
        165..=199 => "cyan",
        200..=259 => "blue",
        260..=329 => "purple",
        _ => "red",
    }
}

fn word_is_appendix(word: &str) -> bool {
    let word = word.to_lowercase();
    [
        "appendix",
        "app.",
        "section",
        "anhang",
        "annexe",
        "annex",
        "anexo",
        "附錄",
        "附录",
        "付録",
        "apéndice",
        "apêndice",
        "appendice",
        "приложение",
        "phụ lục",
        "§",
        "",
    ]
    .iter()
    .any(|w| word.trim_end_matches('~') == *w)
}

fn capital(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) if first.is_lowercase() => first.to_uppercase().chain(chars).collect(),
        _ => word.to_string(),
    }
}

/// Citations that stand raised or tight behind a word or a full stop, as fits
/// raised numbers: in brackets they need a space and come before the stop.
fn set_free(body: &[Inline], raises: bool) -> Option<Vec<Inline>> {
    let raised = |i: &Inline| match i {
        Inline::Super(inner) => {
            let between = |i: &Inline| match i {
                Inline::Cite(_) => true,
                Inline::Text(t) => t.chars().all(|c| c == ',' || c.is_whitespace()),
                _ => false,
            };
            inner.iter().all(between) && inner.iter().any(is_citation)
        }
        _ => false,
    };
    let tight = |i: usize| {
        i > 0
            && !raises
            && (is_citation(&body[i]) || raised(&body[i]))
            && match &body[i - 1] {
                Inline::Text(t) => t.chars().last().is_some_and(is_closed),
                Inline::Emph(_) | Inline::Strong(_) | Inline::Quoted(_) | Inline::Math(_) => true,
                _ => false,
            }
    };
    if !(0..body.len()).any(|i| tight(i) || raised(&body[i])) {
        return None;
    }
    let mut out: Vec<Inline> = Vec::new();
    // Punctuation that goes behind the citation.
    let mut stop: Option<char> = None;
    for (i, inline) in body.iter().enumerate() {
        if tight(i) {
            let next = match body.get(i + 1) {
                Some(Inline::Text(t)) => Some(t.as_str()),
                Some(Inline::Break) | None => Some(""),
                _ => None,
            };
            match out.last_mut() {
                Some(Inline::Text(t)) => {
                    stop = next.and_then(|next| take_stop(t, next));
                    t.push(' ');
                }
                _ => out.push(Inline::Text(" ".into())),
            }
        }
        match inline {
            Inline::Super(inner) if raised(inline) => {
                let mut cites = inner.iter().filter_map(|i| match i {
                    Inline::Cite(cite) => Some(cite.clone()),
                    _ => None,
                });
                out.extend(cites.next().map(|mut all| {
                    all.items.extend(cites.flat_map(|c| c.items));
                    Inline::Cite(all)
                }));
            }
            Inline::Text(t) => match stop.take() {
                Some(stop) => out.push(Inline::Text(format!("{stop}{t}"))),
                None => out.push(inline.clone()),
            },
            _ => out.push(inline.clone()),
        }
        if let Some(stop) = stop.filter(|_| !matches!(body.get(i + 1), Some(Inline::Text(_)))) {
            out.push(Inline::Text(stop.to_string()));
        }
        if !matches!(body.get(i + 1), Some(Inline::Text(_))) {
            stop = None;
        }
    }
    Some(out)
}

fn is_citation(inline: &Inline) -> bool {
    matches!(inline, Inline::Cite(cite) if cite.form == CiteForm::Normal)
}

/// The end of a word, of a number or of something in brackets.
fn is_closed(c: char) -> bool {
    let cjk = ('\u{2e80}'..='\u{9fff}').contains(&c) || ('\u{ac00}'..='\u{ffef}').contains(&c);
    c.is_alphanumeric() && !cjk || ".,;:!?)]”’»%".contains(c)
}

/// Takes the full stop or comma off the end of `text`, if the sentence ends
/// there and not an abbreviation.
fn take_stop(text: &mut String, next: &str) -> Option<char> {
    let stop = text.chars().last().filter(|c| ".,;:".contains(*c))?;
    let bare = &text[..text.len() - 1];
    let word = last_word(bare);
    let word_ends = bare
        .chars()
        .last()
        .is_some_and(|c| c.is_alphanumeric() || ")]”’»%".contains(c));
    let goes_on = next.trim_start().starts_with(char::is_lowercase);
    let one = word.chars().count() < 2 || ABBREVIATIONS.contains(&word.as_str());
    if !word_ends
        || stop == '.' && (goes_on || one)
        || !next.starts_with([' ', '\n']) && !next.is_empty()
    {
        return None;
    }
    text.pop()
}

/// `40 000` and `12 cm` with ties for the spaces.
fn tie_units(text: &str) -> Option<String> {
    const UNITS: &[&str] = &[
        "%", "‰", "°C", "°F", "K", "nm", "µm", "μm", "mm", "cm", "dm", "m", "km", "mg", "µg", "μg",
        "g", "kg", "t", "ns", "µs", "μs", "ms", "s", "min", "h", "Hz", "kHz", "MHz", "GHz", "THz",
        "meV", "eV", "keV", "MeV", "GeV", "TeV", "mV", "V", "kV", "mA", "µA", "μA", "mW", "W",
        "kW", "MW", "GW", "kWh", "Pa", "hPa", "kPa", "MPa", "GPa", "bar", "N", "kN", "J", "kJ",
        "MJ", "mol", "mmol", "mM", "µM", "μM", "nM", "dB", "mT", "T", "Ω", "kΩ", "ml", "mL", "µL",
        "μL", "L", "ha", "pt", "px", "kB", "MB", "GB", "TB", "€", "$", "£",
    ];
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let mut out = String::with_capacity(text.len());
    let (mut rest, mut hit) = (text, false);
    while let Some(at) = rest.find(' ') {
        let (before, after) = (&rest[..at], &rest[at + 1..]);
        out.push_str(before);
        let last = out
            .rsplit([' ', '\u{a0}', '(', '[', '–', '-', '−', '~', '±'])
            .next();
        let last = last.unwrap_or_default();
        let next = after
            .split([' ', '\u{a0}', ')', ']', ';'])
            .next()
            .unwrap_or_default();
        let next = next.trim_end_matches(['.', ',', ':', '?', '!']);
        let unit = next
            .split(['/', '·', '⁻', '²', '³'])
            .next()
            .unwrap_or_default();
        let whole = next.split([',', '.']).next().unwrap_or_default();
        let group = digits(whole) && whole.len() == 3 && digits(last) && last.len() < 4;
        let tied = group || UNITS.contains(&unit) && last.ends_with(|c: char| c.is_ascii_digit());
        hit |= tied;
        out.push(if tied { '\u{a0}' } else { ' ' });
        rest = after;
    }
    out.push_str(rest);
    hit.then_some(out)
}

/// Turns the space at the end into a tie.
fn tie(out: &mut String) {
    let len = out.trim_end_matches([' ', '\n']).len();
    if len > 0 && len < out.len() && !out[..len].ends_with(['~', '\\']) {
        out.truncate(len);
        out.push('~');
    }
}

/// The last word before the end of the text, in lower case.
fn last_word(text: &str) -> String {
    text.trim_end_matches([' ', '\n', '~'])
        .rsplit([' ', '\n', '~', '(', '{', '['])
        .next()
        .unwrap_or_default()
        .to_lowercase()
}

/// Whether a sentence begins here.
fn at_start(context: &str) -> bool {
    let text = context.trim_end_matches([' ', '\n', '~', '`', '„', '“', '\'']);
    if text.is_empty() {
        // Inside markup without anything before it, or a new paragraph.
        return true;
    }
    match text.chars().last() {
        Some('.') => {
            let word = last_word(text);
            let word = word.trim_end_matches('.');
            let initial = word.chars().count() == 1 && word.chars().all(char::is_alphabetic);
            !ABBREVIATIONS.contains(&word) && !initial
        }
        Some('?' | '!') => true,
        _ => text.ends_with("\\\\"),
    }
}

/// Whether the author already typed the word that goes before the number.
fn typed_word(context: &str, supplement: &str) -> bool {
    if !context.ends_with([' ', '\n', '~', '§']) && !context.ends_with("\\,") {
        return false;
    }
    // `We print a table. @t shows`: the word belongs to another sentence.
    if at_start(context) || context.trim_end_matches(' ').ends_with("\n\n") {
        return false;
    }
    let word = last_word(context.trim_end_matches("\\,"));
    let word = word.trim_end_matches('.');
    // `l'équation`
    let word = word.rsplit(['\'', '’']).next().unwrap_or(word);
    if word.is_empty() {
        return false;
    }
    let same = supplement.trim_end_matches(['.', '~', ' ']).to_lowercase();
    REFERENCE_WORDS.contains(&word)
        || (!same.is_empty()
            && word
                .strip_prefix(same.as_str())
                .is_some_and(|end| matches!(end, "" | "s" | "n" | "en" | "es")))
}

/// The same for equations in `Eqs. (@a) and (@b)`: the word stands before the
/// bracket, or before the first of several. `the theorem (Theorem 3)` is what
/// the page says.
fn typed_before_bracket(context: &str) -> bool {
    let Some(mut before) = context.strip_suffix('(') else {
        return false;
    };
    loop {
        let word = last_word(before.trim_end_matches([' ', '~', '\n']));
        let word = word.trim_end_matches('.');
        if EQUATION_WORDS.contains(&word.rsplit(['\'', '’']).next().unwrap_or(word)) {
            return !at_start(before) || before.ends_with('~');
        }
        let list = before.trim_end_matches([' ', '~', '\n']);
        let list = [
            "and", "or", "to", "und", "bis", "et", "ou", "y", "e", "--", ",",
        ]
        .iter()
        .find_map(|and| list.strip_suffix(and));
        let Some(list) = list else { return false };
        let list = list.trim_end_matches([' ', '~', '\n', ',']);
        let one = list
            .strip_suffix('}')
            .and_then(|l| Some(&l[..l.rfind("\\eqref{")?]).filter(|b| !l[b.len()..].contains('}')));
        match one {
            Some(rest) => before = rest,
            None => return false,
        }
    }
}

/// Words for an equation, in the languages papers use.
const EQUATION_WORDS: &[&str] = &[
    "eq",
    "eqs",
    "eqn",
    "eqns",
    "equation",
    "equations",
    "gl",
    "gln",
    "gleichung",
    "gleichungen",
    "éq",
    "éqs",
    "équation",
    "équations",
    "ec",
    "ecs",
    "ecuación",
    "ecuaciones",
    "equazione",
    "equazioni",
    "equação",
    "equações",
    "formula",
    "formulas",
    "formulae",
    "formel",
    "formeln",
];

/// Whether a citation is a part of speech here, as in `shown by [3]`.
fn in_sentence(context: &str) -> bool {
    const BEFORE: &[&str] = &[
        "in",
        "by",
        "of",
        "from",
        "see",
        "following",
        "to",
        "und",
        "von",
        "in",
        "bei",
        "nach",
        "dans",
        "par",
        "de",
        "en",
        "por",
        "según",
        "selon",
        "with",
        "cf.",
        "also",
    ];
    if !context.ends_with([' ', '\n', '~']) {
        return context.is_empty();
    }
    let word = last_word(context);
    (at_start(context) && !context.trim().is_empty()) || BEFORE.contains(&word.as_str())
}

fn looks_like_url(text: &str) -> bool {
    let text = text.trim();
    text.contains("://")
        || text.starts_with("www.")
        || text.starts_with("10.")
        || text.to_lowercase().starts_with("doi:")
        || (text.contains('.') && text.contains('/') && !text.contains('('))
        || (text.contains('@') && text.contains('.'))
}

/// Whether the text ends in a long word with an index at its end, like the
/// first half of a chemical formula. TeX would not break it.
fn is_long_formula(out: &str) -> bool {
    let word = out.rsplit([' ', '\n']).next().unwrap_or_default();
    let short = word.matches("$_").count();
    let long = word.matches("\\textsubscript").count();
    word.len() + short * 12 > 40 && word.ends_with(['}', '$']) && short + long > 1
}

/// `−2`, `0.05`, `2+` or `−` as they stand in an index.
fn index_figures(text: &str) -> Option<String> {
    let sign = ['−', '-', '+'];
    let bare = text.strip_prefix(sign).unwrap_or(text);
    let bare = match bare.len() == text.len() {
        true => text.strip_suffix(sign).unwrap_or(text),
        false => bare,
    };
    let digit = |c: char| c.is_ascii_digit();
    let number = bare.starts_with(digit)
        && bare.ends_with(digit)
        && bare.chars().all(|c| digit(c) || c == '.' || c == ',');
    (number || bare.is_empty() && !text.is_empty())
        .then(|| text.replace('−', "-").replace(',', "{,}"))
}

/// Signs and numbers that only maths can print are as bold as the words.
fn bold_signs(text: &str) -> String {
    let mut out = String::new();
    let (mut open, mut last) = (false, ' ');
    for c in text.chars() {
        match c {
            '$' if last != '\\' => {
                out.push_str(if open { "$}" } else { "{\\boldmath$" });
                open = !open;
            }
            _ => out.push(c),
        }
        last = c;
    }
    out
}

/// White and its neighbours, which were meant for a dark background.
fn is_light(c: Color) -> bool {
    let sum = 299 * u32::from(c.r) + 587 * u32::from(c.g) + 114 * u32::from(c.b);
    sum > 225_000
}

/// Whether LaTeX text holds nothing but words and signs.
fn only_words(tex: &str) -> bool {
    let mut chars = tex.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' if !matches!(chars.next(), Some('%' | '&' | '#' | '_' | '$')) => return false,
            '{' | '}' | '$' | '\n' => return false,
            _ => {}
        }
    }
    true
}
