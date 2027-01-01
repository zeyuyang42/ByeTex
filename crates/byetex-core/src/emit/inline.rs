//! Inline wrapping, font-switch groups, raw/listing & textcolor emission, extracted from emit.rs (pure code motion).

use std::fmt::Write;

use crate::ir::Node;

use super::{
    color_command_parts, color_from_model_spec, consume_trailing_inline_space, environment_name,
    first_curly_group, named_color, typst_string_escape, Emitter,
};

/// True if `s` (ignoring trailing whitespace) ends with an *unterminated* Typst
/// reference: an `@` followed by one or more label-continuation characters, with
/// no closing `]` supplement and no whitespace after. Such a ref greedily
/// absorbs a following `_` into its label name (Typst labels accept
/// `A-Za-z0-9_-:.`), which breaks an emph shorthand whose closing `_` is glued
/// to it. `@ex[p.5]` (supplement) and `@ex .` (space-separated) are safe → false.
fn ends_with_open_ref(s: &str) -> bool {
    let is_label = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.');
    let mut saw_label = false;
    for c in s.trim_end().chars().rev() {
        if is_label(c) {
            saw_label = true;
        } else {
            return saw_label && c == '@';
        }
    }
    false
}

impl<'a> Emitter<'a> {
    /// Emit a typographic-logo command (`\LaTeX`, `\TeX`, etc.) as plain text.
    /// LaTeX users normally write `\LaTeX{}` so the empty group blocks LaTeX
    /// from swallowing the following space. tree-sitter parses that `{}` as a
    /// `curly_group` child of the command — when we see it, the caller's
    /// intent was to preserve the following space, so we do.
    pub(in crate::emit) fn emit_logo(&mut self, node: Node<'_>, name: &str) -> usize {
        self.out.push_str(name);
        // If the generic_command has any `curly_group` child, the user wrote
        // `\LaTeX{}` (or `\LaTeX{x}`) and the space-eating safeguard is in
        // place. Otherwise consume the trailing space, matching LaTeX.
        if first_curly_group(node).is_some() {
            return node.end_byte();
        }
        consume_trailing_inline_space(self.src, node.end_byte())
    }

    /// `\hologo{Name}` / `\Hologo{Name}` → plain text logo string.
    pub(in crate::emit) fn emit_hologo(&mut self, node: Node<'_>) -> usize {
        if let Some(arg) = first_curly_group(node) {
            let id = self
                .src
                .get(arg.start_byte() + 1..arg.end_byte() - 1)
                .unwrap_or("")
                .trim();
            let text = match id {
                "TeX" => "TeX",
                "LaTeX" | "LaTeX2e" => "LaTeX",
                "LaTeX2" => "LaTeX2",
                "eTeX" => "eTeX",
                "pdfTeX" => "pdfTeX",
                "pdfLaTeX" => "pdfLaTeX",
                "XeTeX" => "XeTeX",
                "XeLaTeX" => "XeLaTeX",
                "LuaTeX" => "LuaTeX",
                "LuaLaTeX" => "LuaLaTeX",
                "BibTeX" => "BibTeX",
                "BibTeX8" => "BibTeX8",
                "biber" => "Biber",
                "ConTeXt" => "ConTeXt",
                "METAPOST" => "METAPOST",
                "METAFONT" => "METAFONT",
                other => other,
            };
            self.out.push_str(text);
            return node.end_byte();
        }
        self.warn_unsupported_command(node);
        node.end_byte()
    }

    /// Find the first `curly_group` child of `node` and render its inner
    /// content wrapped between `left` and `right`. Falls back to dropping
    /// the command if no argument is present.
    pub(in crate::emit) fn emit_inline_wrap(
        &mut self,
        node: Node<'_>,
        left: &str,
        right: &str,
    ) -> usize {
        if let Some(arg) = first_curly_group(node) {
            let content = self.render_curly_group_content(arg);
            // Move whitespace that sits just inside the group OUTSIDE the wrap
            // markers. Typst's `_`/`*` emphasis shorthands require a word
            // boundary at the closing marker, so `\textit{correct }word` must
            // become `_correct_ word`, not `_correct _word` (closing `_` after a
            // space → never closes → `unclosed delimiter`, corpus 2605.31567).
            // Harmless for the `#super[...]` / `#align(center)[...]` wraps too.
            let raw = self
                .src
                .get(arg.start_byte() + 1..arg.end_byte().saturating_sub(1))
                .unwrap_or("");
            let lead = &raw[..raw.len() - raw.trim_start().len()];
            let trail = &raw[raw.trim_end().len()..];
            let mid = content.trim();
            self.out.push_str(lead);
            if mid.is_empty() {
                // Whitespace-only (or empty) content — emit it once, no markers.
                if lead.is_empty() {
                    self.out.push_str(trail);
                }
            } else {
                // Typst's `*`/`_` shorthands are delimiters ONLY at a word
                // boundary: a marker glued between two word chars is a literal
                // `*`/`_`, not a toggle. So `\textbf{N}eural` -> `*N*eural`
                // leaves the opening `*` unclosed (corpus 2606.12406, which
                // bolds single letters to coin acronyms). When either marker
                // would glue to an adjacent alphanumeric, fall back to the
                // boundary-independent function form `#strong[...]`/`#emph[...]`.
                // (`lead` is already in `self.out`; if it was non-empty the
                // buffer now ends in whitespace, so `lead_glue` is false.)
                let emph_fn = match (left, right) {
                    ("*", "*") => Some("strong"),
                    ("_", "_") => Some("emph"),
                    _ => None,
                };
                let is_word = |c: char| c.is_alphanumeric();
                let lead_glue = self.out.chars().next_back().is_some_and(is_word);
                let trail_glue = trail.is_empty()
                    && self.src[node.end_byte()..]
                        .chars()
                        .next()
                        .is_some_and(is_word);
                // A closing `_` glued to a content-final Typst `@ref` is absorbed
                // into the label name (`_… @ex_` → reference to label `ex_`), so
                // the opening `_` never closes → `unclosed delimiter` (corpus
                // gh-dzwaneveld-tudelft-thesis, gh-maurovm-thesis-template). `*`
                // is NOT a valid label char, so strong is unaffected — only guard
                // the emph (`_`) marker. The outer boundary here is clean, so the
                // alphanumeric heuristic alone misses it; the absorber is the ref
                // INSIDE the content.
                let ref_absorbs = right == "_" && ends_with_open_ref(mid);
                match emph_fn {
                    // In a table cell the per-cell escape pass would turn `*…*`
                    // into literal `\*…\*`; the function form survives it.
                    Some(name) if lead_glue || trail_glue || ref_absorbs || self.in_table_cell => {
                        let _ = write!(self.out, "#{name}[{mid}]");
                    }
                    _ => {
                        self.out.push_str(left);
                        self.out.push_str(mid);
                        self.out.push_str(right);
                    }
                }
                self.out.push_str(trail);
                // A function-form wrap (`#f[...]`) directly followed by `(` is
                // parsed by Typst as a call chain (`#smallcaps[X](Y)`), pulling
                // `(Y)` into code context where an inner `#raw(...)` is invalid
                // (corpus 2605.31584). End the expression with a zero-width space
                // so the `(` stays literal markup.
                if trail.is_empty()
                    && self.out.ends_with(']')
                    && self.src[node.end_byte()..].starts_with('(')
                {
                    self.out.push('\u{200B}');
                }
            }
        }
        node.end_byte()
    }

    /// A `{\bf ...}` / `{\em ...}` group: the first child is a declarative
    /// font switch that scopes to the rest of the group. Emit the remaining
    /// content wrapped in Typst markup, dropping the (pure-grouping) braces.
    /// Returns the group's end byte (the whole group is consumed).
    pub(in crate::emit) fn emit_font_switch_group(
        &mut self,
        node: Node<'_>,
        switch_end: usize,
        wrap: (&str, &str),
    ) -> usize {
        let content_end = node.end_byte().saturating_sub(1); // exclude the `}`
        if content_end > switch_end {
            let rest = self.src[switch_end..content_end].to_string();
            let rendered = self.render_in_sub_emitter(&rest, false, false);
            let rendered = rendered.trim();
            // Cells are escaped afterwards, so markup has to be a function there.
            let wrap = match wrap.0 {
                "*" if self.in_table_cell => ("#strong[", "]"),
                "_" if self.in_table_cell => ("#emph[", "]"),
                _ => wrap,
            };
            if !rendered.is_empty() {
                self.out.push_str(wrap.0);
                self.out.push_str(rendered);
                self.out.push_str(wrap.1);
            }
        }
        node.end_byte()
    }

    /// `\texttt{X}` → `#raw("X")` (Typst's function form of inline raw text).
    /// We deliberately avoid the `` `…` `` literal syntax so that the
    /// surrounding output's backtick handling — see
    /// [`post_process_typography`] — can safely escape stray source
    /// backticks without breaking us.
    pub(in crate::emit) fn emit_inline_raw(&mut self, node: Node<'_>) -> usize {
        if let Some(arg) = first_curly_group(node) {
            let content = self
                .src
                .get(arg.start_byte() + 1..arg.end_byte() - 1)
                .unwrap_or("")
                .trim();
            // `\texttt{\textit{X}}` / `\texttt{\textbf{X}}`: a nested font switch
            // wrapping the WHOLE argument would otherwise be emitted as a literal
            // `\textit{X}` string. Peel the wrappers, render monospace, and apply
            // the style via `#text(...)`.
            let (plain, italic, bold) = peel_mono_font_styles(content);
            let Some(plain) = plain_characters(plain) else {
                // Macros, formulas, colours: read it as LaTeX.
                let content = self.render_curly_group_content(arg);
                let _ = write!(
                    self.out,
                    "#text(font: \"DejaVu Sans Mono\")[{}]",
                    content.trim()
                );
                return node.end_byte();
            };
            // Escape only the characters Typst's string literal must
            // escape; everything else (including `_`, `*`, `#`) stays
            // literal because `#raw(...)` doesn't reparse the content.
            let escaped = plain.replace('\\', "\\\\").replace('"', "\\\"");
            if italic || bold {
                let mut style = String::new();
                if bold {
                    style.push_str("weight: \"bold\"");
                }
                if italic {
                    if !style.is_empty() {
                        style.push_str(", ");
                    }
                    style.push_str("style: \"italic\"");
                }
                let _ = write!(self.out, "#text({})[#raw(\"{}\")]", style, escaped);
            } else {
                let _ = write!(self.out, "#raw(\"{}\")", escaped);
            }
        }
        node.end_byte()
    }

    /// `\begin{lstlisting}[options]...code...\end{lstlisting}` → `#raw("...", block: true)`.
    /// tree-sitter-latex gives lstlisting a `listing_environment` node kind with a
    /// `source_code` child containing the raw code (including any `[options]` prefix
    /// since the listing grammar declares no structured options field).
    pub(in crate::emit) fn emit_listing_environment(&mut self, node: Node<'_>) -> usize {
        let mut cursor = node.walk();
        let raw = match node
            .children(&mut cursor)
            .find(|c| c.kind() == "source_code")
        {
            Some(cn) => self.src[cn.start_byte()..cn.end_byte()].to_string(),
            None => return node.end_byte(),
        };

        // The source_code span begins with the `[key=val,…]` that the grammar
        // does not parse as a field.
        let mut at = 0;
        let options = crate::front::optional(&raw, &mut at).map(|r| raw[r].to_string());
        let options = options.unwrap_or_default();
        let lang = code_option(&options, "language")
            .map(|v| v.trim_matches(['{', '}']).to_lowercase())
            .filter(|v| !v.is_empty());
        self.push_code(
            raw[at..].trim_start_matches('\n'),
            &options,
            lang.as_deref(),
        );
        node.end_byte()
    }

    /// `\begin{minted}[options]{python}…\end{minted}`, which the parser takes for text.
    pub(in crate::emit) fn emit_minted_environment(&mut self, node: Node<'_>) -> usize {
        let source = &self.src[node.start_byte()..node.end_byte()];
        let mut at = "\\begin{minted}".len();
        let options = crate::front::optional(source, &mut at).map(|r| source[r].to_string());
        let lang = crate::front::group(source, &mut at).map(|r| source[r].to_lowercase());
        let end = source
            .rfind("\\end{")
            .map_or(source.len(), |end| end.max(at));
        let code = source[at..end].trim_matches('\n').to_string();
        self.push_code(&code, &options.unwrap_or_default(), lang.as_deref());
        node.end_byte()
    }

    fn push_code(&mut self, code: &str, options: &str, lang: Option<&str>) {
        let code = match code_option(options, "escapeinside") {
            Some(signs) => self.without_escapes(code, &signs),
            None => code.to_string(),
        };
        let _ = write!(
            self.out,
            "\n#raw(\"{}\", block: true",
            typst_string_escape(&code).replace('\n', "\\n")
        );
        if let Some(lang) = lang.filter(|lang| !lang.is_empty()) {
            let _ = write!(self.out, ", lang: \"{}\"", typst_string_escape(lang));
        }
        self.out.push_str(")\n");
    }

    /// `escapeinside=@@` lets LaTeX into the code: `@$\size$@` prints what it says.
    fn without_escapes(&mut self, code: &str, signs: &str) -> String {
        let signs = signs.trim();
        let (open, close) = match signs.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            Some(both) => both.split_once("}{").unwrap_or_else(|| halves(both)),
            None => halves(signs),
        };
        let (mut out, mut rest) = (String::new(), code);
        while let Some((before, (tex, after))) = rest
            .split_once(open)
            .filter(|_| !open.is_empty())
            .and_then(|(before, from)| Some((before, from.split_once(close)?)))
        {
            let text = self.render_in_sub_emitter(tex, false, true);
            out.push_str(before);
            out.push_str(&text.trim().replace(['$', '\\'], ""));
            rest = after;
        }
        out + rest
    }

    /// Emit a `\begin{verbatim}…\end{verbatim}` environment as a `#raw` block.
    /// tree-sitter-latex parses verbatim content as a `comment` child between the
    /// `begin` and `end` nodes — extract the source between them verbatim
    /// (preserving indentation; only the surrounding line breaks are trimmed).
    pub(in crate::emit) fn emit_verbatim_environment(&mut self, node: Node<'_>) -> usize {
        let mut cursor = node.walk();
        let mut start = node.start_byte();
        let mut end_pos = node.end_byte();
        for c in node.children(&mut cursor) {
            match c.kind() {
                "begin" => start = c.end_byte(),
                "end" => end_pos = c.start_byte(),
                _ => {}
            }
        }
        let mut code = self.src.get(start..end_pos).unwrap_or("");
        // fancyvrb's options stand behind the name.
        if environment_name(node, self.src).is_some_and(|env| env.contains("Verbatim")) {
            if let Some(options) = code.trim_start_matches([' ', '\t']).strip_prefix('[') {
                code = options.find(']').map_or(code, |len| &options[len + 1..]);
            }
        }
        let code = code.trim_matches('\n');
        let escaped = code
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n");
        let _ = write!(self.out, "\n#raw(\"{}\", block: true)\n", escaped);
        node.end_byte()
    }

    /// Emit just the body of `\textrm{X}` etc. — strips the command, keeps `X`.
    pub(in crate::emit) fn emit_inline_unwrap(&mut self, node: Node<'_>) -> usize {
        if let Some(arg) = first_curly_group(node) {
            let content = self.render_curly_group_content(arg);
            self.out.push_str(&content);
            return node.end_byte();
        }
        // AST-sibling fallback: tree-sitter-latex places the required {content}
        // as a sibling of the generic_command node when an optional [...] arg is
        // present (e.g. \makecell[l]{content}). Walk past the command end, skip
        // any [...] group, then consume the first {content} found in the source.
        let bytes = self.src.as_bytes();
        let mut i = node.end_byte();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        // Skip optional [...]
        if i < bytes.len() && bytes[i] == b'[' {
            i += 1;
            let mut depth = 0i32;
            while i < bytes.len() {
                match bytes[i] {
                    b'[' => {
                        depth += 1;
                        i += 1;
                    }
                    b']' if depth == 0 => {
                        i += 1;
                        break;
                    }
                    b']' => {
                        depth -= 1;
                        i += 1;
                    }
                    _ => {
                        i += 1;
                    }
                }
            }
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
        }
        if i < bytes.len() && bytes[i] == b'{' {
            let content_start = i + 1;
            i += 1;
            let mut depth = 1i32;
            while i < bytes.len() {
                match bytes[i] {
                    b'\\' if i + 1 < bytes.len() => {
                        i += 2;
                        continue;
                    }
                    b'{' => {
                        depth += 1;
                        i += 1;
                    }
                    b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            let content_text = &self.src[content_start..i];
                            i += 1;
                            let rendered = self.render_in_sub_emitter(content_text, false, false);
                            self.out.push_str(rendered.trim());
                            self.skip_until = self.skip_until.max(i);
                            return i;
                        }
                        i += 1;
                    }
                    _ => {
                        i += 1;
                    }
                }
            }
        }
        node.end_byte()
    }

    /// `\textcolor{c}{x}` → `#text(fill: c)[x]`; `\colorbox{bg}{x}` →
    /// `#highlight(fill: bg)[x]` (tree-sitter routes both through the
    /// `color_reference` node). The colour resolves from the `\definecolor`
    /// table, then a built-in xcolor name, then an inline `[model]{spec}`; an
    /// unresolvable colour falls back to plain content (never breaks compile).
    pub(in crate::emit) fn emit_textcolor(&mut self, node: Node<'_>) -> usize {
        // `\color{name}` is the *switch* form (vs `\textcolor{name}{content}`):
        // it has only the colour group and no content — the affected text is a
        // sibling. ByeTex doesn't track the stateful colour change, so drop the
        // switch; otherwise the lone `{name}` group below is mistaken for the
        // content and the colour name (e.g. an unresolvable `bgcolorAlt!90!fgcolor`
        // blend) leaks as body text.
        let head = self.src.get(node.start_byte()..node.end_byte()).unwrap_or("");
        if head.trim_start().starts_with("\\color")
            && !head.trim_start().starts_with("\\colorbox")
        {
            return self.emit_groups_from(node, 1);
        }
        // The content is the second `{…}` group; render via the AST for nested
        // markup.
        let mut cursor = node.walk();
        let content_node = node
            .children(&mut cursor)
            .filter(|c| c.kind().starts_with("curly_group"))
            .take(2)
            .last();
        let content = match content_node {
            Some(c) => self.render_curly_group_content(c),
            None => return node.end_byte(),
        };

        let text = self
            .src
            .get(node.start_byte()..node.end_byte())
            .unwrap_or("");
        let trimmed = text.trim_start();
        let (wrapper, cmd) = if trimmed.starts_with("\\colorbox") {
            ("#highlight(fill: ", "\\colorbox")
        } else {
            ("#text(fill: ", "\\textcolor")
        };
        let (model, groups) = color_command_parts(text, cmd);
        let color = groups
            .first()
            .and_then(|a| self.resolve_color_arg(model.as_deref(), a));

        match color {
            Some(c) => {
                let _ = write!(self.out, "{wrapper}{c})[{content}]");
            }
            None => self.out.push_str(&content),
        }
        self.emit_groups_from(node, 2)
    }

    /// Writes the groups behind the first `takes`, which are no arguments.
    fn emit_groups_from(&mut self, node: Node<'_>, takes: usize) -> usize {
        let mut cursor = node.walk();
        let groups = node
            .children(&mut cursor)
            .filter(|c| c.kind().starts_with("curly_group"));
        let surplus: Vec<Node<'_>> = groups.skip(takes).collect();
        self.emit_neighbours(&surplus, node.end_byte())
    }

    /// Resolve a colour arg to a Typst colour expression: an inline `[model]`
    /// spec, else a `\definecolor`-harvested custom name, else a built-in xcolor
    /// name. `None` if unresolvable (caller drops the colour).
    pub(in crate::emit) fn resolve_color_arg(
        &self,
        model: Option<&str>,
        arg: &str,
    ) -> Option<String> {
        let arg = arg.trim();
        match model {
            Some(m) => color_from_model_spec(m, arg),
            None => self
                .colors
                .get(arg)
                .cloned()
                .or_else(|| named_color(arg).map(|s| s.to_string())),
        }
    }

    /// `\textcolor{c}{x}` in math mode → `#text(fill: c)[$x$]` (the inline-math
    /// content carries the colour). Unresolvable colour → content only.
    pub(in crate::emit) fn emit_math_textcolor(&mut self, node: Node<'_>) -> usize {
        let mut cursor = node.walk();
        let content_node = node
            .children(&mut cursor)
            .find(|c| c.kind() == "curly_group");
        let inner = match content_node {
            Some(cnode) => self.render_math_group(cnode).trim().to_string(),
            None => return node.end_byte(),
        };
        let text = self
            .src
            .get(node.start_byte()..node.end_byte())
            .unwrap_or("");
        let (model, groups) = color_command_parts(text, "\\textcolor");
        let color = groups
            .first()
            .and_then(|a| self.resolve_color_arg(model.as_deref(), a));
        match color {
            Some(c) => {
                let _ = write!(self.out, "#text(fill: {c})[${inner}$]");
            }
            None => self.out.push_str(&inner),
        }
        node.end_byte()
    }
}

/// Peel whole-argument `\textit{…}` / `\emph{…}` / `\textbf{…}` wrappers off a
/// `\texttt` argument, accumulating italic/bold. Returns the innermost plain
/// text plus the accumulated styles. Only peels when a wrapper spans the ENTIRE
/// (trimmed) argument — a partial `a\textit{b}c` is left untouched.
fn peel_mono_font_styles(s: &str) -> (&str, bool, bool) {
    let mut cur = s.trim();
    let (mut italic, mut bold) = (false, false);
    loop {
        let mut peeled = false;
        for (cmd, is_italic) in [("\\textit{", true), ("\\emph{", true), ("\\textbf{", false)] {
            if let Some(rest) = cur.strip_prefix(cmd) {
                if let Some(inner) = rest.strip_suffix('}') {
                    if braces_balanced(inner) {
                        cur = inner.trim();
                        if is_italic {
                            italic = true;
                        } else {
                            bold = true;
                        }
                        peeled = true;
                        break;
                    }
                }
            }
        }
        if !peeled {
            return (cur, italic, bold);
        }
    }
}

/// The characters that `s` prints in a typewriter font: `a\_b` is `a_b`. `None`
/// when there is more to it than characters.
fn plain_characters(s: &str) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            '{' | '}' => {}
            '$' => return None,
            '~' => out.push(' '),
            '%' => {
                let line = rest.find('\n').map_or(rest.len(), |len| len + 1);
                rest = rest[line..].trim_start();
            }
            c if c.is_whitespace() => {
                rest = rest.trim_start();
                out.push(' ');
            }
            '\\' => {
                let len = rest
                    .find(|c: char| !c.is_ascii_alphabetic())
                    .unwrap_or(rest.len());
                let len = len.max(rest.chars().next().map_or(0, char::len_utf8));
                let name = &rest[..len];
                rest = &rest[len..];
                out.push_str(match name {
                    "_" | "%" | "&" | "#" | "$" | "{" | "}" | " " => name,
                    "textunderscore" => "_",
                    "textbackslash" => "\\",
                    "textasciitilde" => "~",
                    "textasciicircum" => "^",
                    "textless" => "<",
                    "textgreater" => ">",
                    "textbar" => "|",
                    "textquotesingle" => "'",
                    "textquotedbl" => "\"",
                    "textasciigrave" => "`",
                    "textbraceleft" | "lbrace" => "{",
                    "textbraceright" | "rbrace" => "}",
                    "textdollar" => "$",
                    "slash" => "/",
                    "-" | "/" | "allowbreak" | "protect" | "relax" => "",
                    // An accent on nothing is the character.
                    "~" | "^" if rest.starts_with("{}") => name,
                    _ => return None,
                });
                if name.starts_with(|c: char| c.is_ascii_alphabetic()) {
                    rest = rest.trim_start();
                }
            }
            c => out.push(c),
        }
    }
    Some(out)
}

/// True if every `{` in `s` has a matching `}` (escaped `\{`/`\}` ignored) — used
/// to confirm a leading `\cmd{` wrapper's closing brace is the final char.
fn braces_balanced(s: &str) -> bool {
    let mut depth = 0i32;
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2, // skip an escaped char (`\{`, `\}`, `\\`)
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    depth == 0
}

/// The value of `key=…` among the options of a listing.
fn code_option(options: &str, key: &str) -> Option<String> {
    crate::front::list(options, &[","]).iter().find_map(|o| {
        Some(
            o.strip_prefix(key)?
                .trim_start()
                .strip_prefix('=')?
                .trim()
                .to_string(),
        )
    })
}

fn halves(signs: &str) -> (&str, &str) {
    let middle = signs.char_indices().nth(signs.chars().count() / 2).map_or(0, |(at, _)| at);
    signs.split_at(middle)
}
