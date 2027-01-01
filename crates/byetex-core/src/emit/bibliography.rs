//! Bibliography, citation & label-reference emission, extracted from emit.rs (pure code motion).

use std::collections::HashSet;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use crate::ir::Node;

use super::{
    extract_label_ref_keys_and_end, is_typst_label_char, range_of, sanitize_label_key, Emitter,
};
use crate::style_profile::{CiteMode, StyleProfile};
use crate::warnings::{Category, Severity, Warning};

impl<'a> Emitter<'a> {
    /// True when a `\bibliography{...}` directive is paired with a `.bib` that
    /// resolved on disk — its `#bibliography(.bib)` is the complete, canonical
    /// reference list, so any manual `\bibitem`/`thebibliography` entries are
    /// redundant and would collide with it. (corpus 2605.31440)
    pub(in crate::emit) fn bib_file_is_authoritative(&self) -> bool {
        self.has_bibtex_include && self.had_bib_file
    }

    /// Hidden anchors for every `\ref`/`\cref`-referenced key that has no
    /// resolving target — neither a `<key>` label already in the output nor a
    /// bibliography entry. Without these a reference to an undefined label
    /// (commented-out `\label`, dropped environment) leaves a dangling `@key`
    /// that aborts the Typst compile. See the call site in `finish()`.
    pub(in crate::emit) fn dangling_ref_anchors(&self) -> String {
        if self.referenced_labels.is_empty() {
            return String::new();
        }
        // Defined labels = every `<key>` already emitted into the body. The `>`
        // terminator makes this scan unambiguous; keys match the sanitized form
        // used by both `<key>` and `@key`.
        let chars: Vec<char> = self.out.chars().collect();
        let mut defined: HashSet<String> = HashSet::new();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '<' {
                let mut j = i + 1;
                while j < chars.len() && is_typst_label_char(chars[j]) {
                    j += 1;
                }
                if j > i + 1 && j < chars.len() && chars[j] == '>' {
                    defined.insert(chars[i + 1..j].iter().collect());
                    i = j + 1;
                    continue;
                }
            }
            i += 1;
        }
        let mut anchors = String::new();
        // Deterministic order for stable output.
        let mut missing: Vec<&String> = self
            .referenced_labels
            .iter()
            .filter(|k| !defined.contains(*k) && !self.bibliography_keys.contains(*k))
            .collect();
        missing.sort();
        for key in missing {
            let _ = write!(anchors, "\n#hide[#figure([]) <{}>]", key);
        }
        anchors
    }

    /// Close any in-flight `\bibitem{key}` by emitting `]) <key>` so the label
    /// attaches to the entry's `#figure[...]` wrapper.
    pub(in crate::emit) fn close_bibitem(&mut self) {
        if let Some(key) = self.pending_bibitem_key.take() {
            // Trim trailing whitespace so the closing bracket sits flush.
            while self.out.ends_with(' ') || self.out.ends_with('\n') {
                self.out.pop();
            }
            let _ = writeln!(self.out, "]) <{}>", key);
        }
    }

    /// `\begin{thebibliography}{99}...\bibitem{k} entry text...\end{thebibliography}`
    /// → numbered list with `<k>` labels per entry. The `{99}` width spec is
    /// dropped.
    pub(in crate::emit) fn emit_thebibliography(&mut self, env: Node<'_>) -> usize {
        // When a `\bibliography{...}` with a resolvable .bib is present, its
        // `#bibliography(.bib)` is the authoritative, complete reference list.
        // This manual list is then redundant and its `<key>` labels collide
        // with the .bib entries — drop it entirely. (corpus 2605.31440)
        if self.bib_file_is_authoritative() {
            return env.end_byte();
        }
        self.ensure_paragraph_break();
        let mut cursor = env.walk();
        // Skip begin/end. Also skip the leading curly_group_text (the width
        // spec like `{99}`) that lives right after `begin`.
        let mut seen_first_curly_after_begin = false;
        let body: Vec<Node<'_>> = env
            .children(&mut cursor)
            .filter(|c| {
                if matches!(c.kind(), "begin" | "end") {
                    return false;
                }
                if !seen_first_curly_after_begin
                    && matches!(
                        c.kind(),
                        "curly_group_text" | "curly_group" | "curly_group_word"
                    )
                {
                    seen_first_curly_after_begin = true;
                    return false;
                }
                true
            })
            .collect();
        if body.is_empty() {
            return env.end_byte();
        }
        let mut last = body[0].start_byte();
        for child in &body {
            let cs = child.start_byte();
            self.safe_copy(last, cs);
            last = self.emit_node(*child);
        }
        let end = body.last().unwrap().end_byte();
        self.safe_copy(last, end);
        // Close the final pending bibitem (no following bibitem to do it).
        self.close_bibitem();
        env.end_byte()
    }

    // ===== M4: refs, citations, floats =====

    pub(in crate::emit) fn emit_citation(&mut self, node: Node<'_>) -> usize {
        let is_nocite = node
            .child_by_field_name("command")
            .map(|c| &self.src[c.start_byte()..c.end_byte()])
            == Some("\\nocite");
        // Keys are inside `curly_group_text_list`, possibly with `,` separators.
        let mut keys = extract_citation_keys(node, self.src);
        if is_nocite {
            // `\nocite{*}` ("all entries") has no Typst equivalent and `*` is not
            // a real key — its placeholder `[cite: missing key `*`]` left a lone
            // `*` (an unclosed bold marker, corpus 2605.30843). Drop the wildcard;
            // any real `\nocite` keys still register via `#cite(form: none)`.
            self.cites_all |= keys.iter().any(|k| k == "*");
            keys.retain(|k| k != "*");
        }
        if keys.is_empty() {
            // `\nocite{*}` legitimately leaves nothing to emit — don't warn.
            if !is_nocite {
                self.warn_unsupported_command(node);
            }
            return node.end_byte();
        }

        // Natbib/biblatex citation forms (Unit 3) are only safe when a real
        // `#bibliography(.bib)` will render the entries: then `#cite(<key>,
        // form: ...)` resolves. When the entries are manual `#figure ... <key>`
        // labels (inlined `.bbl`, `thebibliography`, bare convert) `#cite`
        // aborts the compile, so we fall back to today's `@key`. Inside math
        // the `#cite(...)` function syntax is likewise unsafe.
        let use_forms = self.bib_will_render && !self.in_math;
        let command = if use_forms {
            node.child_by_field_name("command")
                .map(|c| self.src[c.start_byte()..c.end_byte()].to_string())
        } else {
            None
        };
        // Supplement (postnote `[...]`): tilde → space, attached to the last
        // key only. prenote (`\citep[see][p.5]{k}`) becomes leading words.
        //
        // The grammar binds the FIRST bracket to `prenote` and only the second
        // (optional) to `postnote`. But natbib semantics make a lone bracket
        // the *post*note (the page locator): `\citep[p.5]{k}`. So when only one
        // bracket is present we treat it as the supplement; a true prenote
        // exists only in the two-bracket form.
        let (prenote, postnote) = if use_forms {
            let first = brack_inner(node, "prenote", self.src);
            let second = brack_inner(node, "postnote", self.src);
            match (first, second) {
                (pre, Some(post)) => (pre, Some(post)),
                (Some(lone), None) => (None, Some(lone)),
                (None, None) => (None, None),
            }
        } else {
            (None, None)
        };

        // PR-3: validate each key against the harvested set of
        // available bibliography entries. Keys that aren't defined
        // would crash Typst with `label <key> does not exist` —
        // emit a plain-text placeholder instead and warn once.
        //
        // Skip validation entirely when the set is empty (legacy
        // bare-string convert calls with no base_dir to scan, or
        // papers with no bibliography at all). In that mode we
        // assume the user provided the right keys and preserve the
        // old behaviour.
        let mut missing: Vec<&str> = Vec::new();
        let mut typst_parts: Vec<String> = Vec::new();
        let last_idx = keys.len() - 1;
        for (i, raw_key) in keys.iter().enumerate() {
            let sanitized = sanitize_label_key(raw_key);
            // Two separate ways a `@key` can abort the whole Typst compile with
            // `label <key> does not exist`, and only the first was checked:
            //   1. the key is nowhere at all — a typo, or a `.bib` we never saw;
            //   2. the key exists in a `.bib` on disk, but NOTHING in the emitted
            //      document defines it, because no `#bibliography(...)` renders
            //      and no `\bibitem` anchor was written.
            // (2) is what `gh-maurovm-thesis-template` hits: the oxengthesis
            // class calls `\listofreferences`, which ByeTex does not support, so
            // the bibliography is dropped while `references.bib` still harvests
            // and every `\cite` sails through validation.
            //
            // Only the POSITIVE half of (2) is knowable here. `bib_will_render`
            // is a prepass flag over the top-level tree, so it says "yes" early
            // but never says "no": the bibliography command can live in an
            // `\input`ed file, or discover its `.bib` paths at emit time. Treating
            // a false flag as "nothing will define this" degraded every citation
            // in such a document to plain text beside a rendered reference list.
            // So a false flag means UNKNOWN, and the answer is deferred.
            let definitely_defined =
                self.bib_will_render || self.bib_anchor_keys.contains(&sanitized);
            if !self.bibliography_keys.is_empty() && !self.bibliography_keys.contains(&sanitized) {
                missing.push(raw_key.as_str());
                typst_parts.push(format!("[cite: missing key `{}`]", raw_key));
            } else if !self.bibliography_keys.is_empty() && !definitely_defined {
                typst_parts.push(format!(
                    "{}@{}",
                    super::DEFERRED_CITE_SENTINEL, sanitized
                ));
                self.deferred_cites.push(super::DeferredCite {
                    sanitized,
                    raw: raw_key.clone(),
                    warning: Warning {
                        range: range_of(node),
                        category: Category::NeedsManualReview {
                            reason: format!(
                                "\\cite{{{}}}: no bibliography is rendered, so the reference cannot resolve",
                                raw_key
                            ),
                        },
                        severity: Severity::Warning,
                        message: format!(
                            "cite key `{}` exists in a `.bib` but NO `#bibliography(...)` is emitted \
                             (the document's bibliography command is unsupported or was dropped), so \
                             `@{}` would abort the Typst compile — emitting plain text instead",
                            raw_key, raw_key
                        ),
                        snippet: self.src[node.start_byte()..node.end_byte()].to_string(),
                        suggested_skill: None,
                    },
                });
            } else if let Some(cmd) = command.as_deref() {
                // Supplement only on the last key.
                let supp = if i == last_idx {
                    postnote.as_deref()
                } else {
                    None
                };
                typst_parts.push(self.citation_token(cmd, &sanitized, supp));
            } else {
                typst_parts.push(format!("@{}", sanitized));
            }
        }
        for miss in &missing {
            self.warnings.push(Warning {
                range: range_of(node),
                category: Category::NeedsManualReview {
                    reason: format!("\\cite{{{}}}: key not found in any bibliography", miss),
                },
                severity: Severity::Warning,
                message: format!(
                    "cite key `{}` is not defined in any `.bib`/`.bbl` — emitting a plain-text placeholder",
                    miss
                ),
                snippet: self.src[node.start_byte()..node.end_byte()].to_string(),
                suggested_skill: None,
            });
        }
        let mut typst = typst_parts.join(" ");
        // `\citeyearpar` renders the year form wrapped in parentheses.
        //
        // Deferral never reaches here: `command` is `Some` only when `use_forms`
        // is set, which requires `bib_will_render` — and that already makes every
        // key `definitely_defined`. So the form path and the sentinel path are
        // mutually exclusive, and this block only has to consider `missing`.
        if let Some(cmd) = command.as_deref() {
            if missing.is_empty() {
                if normalize_cite_command(cmd) == "\\citeyearpar" {
                    typst = format!("({})", typst);
                }
                // A two-bracket natbib prenote (`\citep[see][p.5]{k}`) → the
                // prenote text as leading words before the citation token.
                if let Some(pre) = prenote.as_deref() {
                    typst = format!("{} {}", pre, typst);
                }
            }
        }
        self.push_cell_safe(&typst);
        // See `emit_label_reference` for why we sometimes append a separator
        // after `@key`. Same logic applies to citations.
        let end = node.end_byte();
        if let Some(&b) = self.src.as_bytes().get(end) {
            if matches!(b, b'-' | b'_' | b':' | b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z') {
                self.out.push(' ');
            }
        }
        node.end_byte()
    }

    /// Map one natbib/biblatex citation command + key to its Typst token,
    /// applying the optional supplement (postnote) to this key. Only called
    /// for defined keys when `use_forms` is true. `\citeyearpar`'s parenthesis
    /// wrapping is applied by the caller around the joined group, not here.
    fn citation_token(
        &self,
        command: &str,
        sanitized_key: &str,
        supplement: Option<&str>,
    ) -> String {
        let form = match normalize_cite_command(command) {
            // Textual / prose form.
            "\\citet" | "\\textcite" | "\\Cite" | "\\citealt" | "\\citealp" => Some("\"prose\""),
            "\\citeauthor" | "\\Citeauthor" => Some("\"author\""),
            "\\citeyear" | "\\citeyearR" | "\\citeyearpar" => Some("\"year\""),
            "\\nocite" => Some("none"),
            // Parenthetical and everything we don't specially map → `@key`.
            _ => None,
        };
        match form {
            None => match supplement {
                Some(s) => format!("@{}[{}]", sanitized_key, s),
                None => format!("@{}", sanitized_key),
            },
            Some(f) => match supplement {
                Some(s) => format!(
                    "#cite(<{}>, form: {}, supplement: [{}])",
                    sanitized_key, f, s
                ),
                None => format!("#cite(<{}>, form: {})", sanitized_key, f),
            },
        }
    }

    /// Append a reference/citation token, protecting it from the per-cell
    /// escaper when we're inside a table cell.
    ///
    /// `escape_text_cell` escapes `@` so a source `@` (an email in a cell) can't
    /// be read by Typst as a reference. That is right for source text and wrong
    /// for a token WE emitted — `[see Fig.~\@fig:a]` printed the reference as
    /// literal text and never resolved it (19 corpus papers, 258 occurrences).
    /// Marking here, at the one place that knows the token is ours, keeps both
    /// cases correct.
    fn push_cell_safe(&mut self, token: &str) {
        if self.in_table_cell {
            self.out.push(crate::emit::CELL_KEEP_SENTINEL);
            self.out.push_str(token);
            self.out.push(crate::emit::CELL_KEEP_SENTINEL);
        } else {
            self.out.push_str(token);
        }
    }

    pub(in crate::emit) fn emit_label_reference(&mut self, node: Node<'_>) -> usize {
        // `label_reference` children are `\ref`, `\eqref`, `\pageref` as the
        // first child (with the backslash literally in the kind), then the
        // curly group with the label(s).
        let mut cursor = node.walk();
        let first_kind = node
            .children(&mut cursor)
            .next()
            .map(|c| c.kind().to_string());
        let (raw_keys, end_after_brace) = match extract_label_ref_keys_and_end(node, self.src) {
            Some(x) => x,
            None => {
                self.warn_unsupported_command(node);
                return node.end_byte();
            }
        };
        // Sanitize each key independently — `sanitize_label_key` maps
        // non-[A-Za-z0-9_\-:.] chars (incl. commas) to `-`. By splitting
        // first and sanitizing per-key, `\cref{a,b}` → ["a", "b"] rather
        // than the old single-string "a-b" (Bug #45).
        let keys: Vec<String> = raw_keys
            .iter()
            .map(|k| sanitize_label_key(k))
            .filter(|k| !k.is_empty())
            .collect();
        if keys.is_empty() {
            self.warn_unsupported_command(node);
            return node.end_byte();
        }
        // Cover the truncated-grammar tail (`_objective}`) when a key
        // contains underscores — same as `\label{...}` handling above.
        self.skip_until = self.skip_until.max(end_after_brace);
        // Bug #24: inside math mode, a bare `@key` is parsed by Typst as
        // an identifier. Wrap in `#ref(<key>)` to escape math context.
        let in_math = self.in_math;
        // Fidelity backlog L6/§9: LaTeX's plain `\ref` renders the COUNTER ONLY
        // ("3") and `\eqref` the counter in parens ("(3)"), but Typst's `@key`
        // auto-prepends the target's supplement ("Figure 3" / "Equation 1"). On
        // the very common `Fig.~\ref{x}` / `Section~\ref{x}` idiom that produced
        // a double prefix ("Fig. Figure 3"). Suppress the supplement for exactly
        // those two commands; `\cref`/`\Cref`/`\autoref` DO print a prefix in
        // LaTeX, so they keep the bare `@key` and let Typst supply it.
        //
        // The empty-supplement SHORTHAND `@key[]` is used rather than the
        // `#ref(<key>, supplement: none)` function form (the earlier, reverted
        // attempt at this fix): the fn form broke on `\ref{x}(ii)` — Typst reads
        // `(ii)` as a CALL — and on the table-cell escaper mangling its `<`/`_`.
        // `@key[]` keeps the shorthand shape, so neither hazard can arise. In
        // math the fn form is unavoidable (a bare `@key` is an identifier there),
        // and it is safe because a math ref has no markup escaper over it.
        let base_cmd = first_kind
            .as_deref()
            .map(|k| k.strip_suffix('*').unwrap_or(k));
        // `\labelcref` is cleveref's no-prefix sibling of `\cref` — it prints the
        // bare counter, so it has the same defect. `\pageref`/`\cpageref` are page
        // numbers (handled separately) and `\nameref` prints a name, not a
        // counter; neither belongs here. `\vref` (varioref) is counter + "on page
        // N" and would also qualify, but ByeTex does not model its page half at
        // all — left out deliberately rather than half-converted.
        let strip_supplement = matches!(
            base_cmd,
            Some("\\ref") | Some("\\eqref") | Some("\\labelcref")
        );
        let fmt_key = |k: &str| match (in_math, strip_supplement) {
            (true, true) => format!("#ref(<{}>, supplement: none)", k),
            (true, false) => format!("#ref(<{}>)", k),
            (false, true) => format!("@{}[]", k),
            (false, false) => format!("@{}", k),
        };
        match first_kind.as_deref() {
            Some("\\eqref") => {
                self.needs_equation_numbering = true;
                // Wrap the full comma-separated list in one pair of parens —
                // `\eqref{a,b}` → `(@a[], @b[])`, matching LaTeX convention.
                let parts: Vec<String> = keys.iter().map(|k| fmt_key(k)).collect();
                let joined = format!("({})", parts.join(", "));
                self.push_cell_safe(&joined);
            }
            Some("\\pageref") => {
                // Typst doesn't have a direct equivalent; warn once and emit refs.
                let parts: Vec<String> = keys.iter().map(|k| fmt_key(k)).collect();
                let joined = parts.join(", ");
                self.push_cell_safe(&joined);
                self.warnings.push(Warning {
                    range: range_of(node),
                    category: Category::NeedsManualReview {
                        reason: "\\pageref has no direct Typst equivalent".to_string(),
                    },
                    severity: Severity::Info,
                    message: "rendered as a normal reference; page numbers are limited in Typst"
                        .to_string(),
                    snippet: self.src[node.start_byte()..node.end_byte()].to_string(),
                    suggested_skill: None,
                });
            }
            _ => {
                // Heuristic: prefix tells us what the ref targets. Apply
                // over all keys (any key matching triggers the flag).
                for k in &keys {
                    if k.starts_with("eq:") || k.starts_with("eqn:") {
                        self.needs_equation_numbering = true;
                    } else if !k.starts_with("fig:")
                        && !k.starts_with("tab:")
                        && !k.starts_with("thm:")
                        && !k.starts_with("lem:")
                        && !k.starts_with("cor:")
                        && !k.starts_with("def:")
                        && !k.starts_with("prop:")
                    {
                        self.needs_heading_numbering = true;
                    }
                }
                let parts: Vec<String> = keys.iter().map(|k| fmt_key(k)).collect();
                let joined = parts.join(", ");
                self.push_cell_safe(&joined);
            }
        }
        // Typst labels include `-`, `.`, `:`, etc. If the source has
        // `\ref{A}--\ref{B}` with no space between, Typst will glue the dashes
        // onto the label. Append an explicit space when the next source byte
        // would form an identifier-continuation character.
        //
        // A `.` is special: `@ref.ii` (a dot followed by more label chars, e.g.
        // `\Cref{def:shape_regular}.ii`) gets absorbed into the label, but a bare
        // `@ref.` before whitespace is just sentence punctuation Typst leaves
        // alone — so only guard `.` when another label char follows it. (Before
        // the IR label-normalization repaired the truncated node span, a stray
        // `_` at the old node end happened to trigger the alnum/`_` guard here;
        // now the span is correct and the `.`-glue case must be handled directly.)
        //
        // Decode the next CHAR (not byte) and reuse `is_typst_label_char` for the
        // whole predicate so the rule can't drift between ASCII and non-ASCII
        // label chars — and so `&str` slicing always lands on a char boundary
        // (review #7).
        //
        // The markup `@key[]` form is the ONE form that needs no guard: the `]`
        // ends the label and nothing can be appended to it, so guarding it only
        // injects a stray space (`\ref{a}--\ref{b}` → "1 –2"). Every other form
        // still needs it. In particular the math `#ref(...)` fn form must KEEP the
        // guard even though it ends in `)`: Typst continues a CODE expression
        // across a `.`, so `#ref(<a>, supplement: none).x` parses as a field
        // access and hard-errors with `ref does not have field "x"` — the tail
        // char of `self.out` is the wrong thing to key on (review finding #1).
        if !in_math && strip_supplement {
            return node.end_byte();
        }
        let end = node.end_byte();
        let mut rest = self.src[end..].chars();
        if let Some(c0) = rest.next() {
            let glues = if c0 == '.' {
                // A bare `@ref.` before whitespace is sentence punctuation Typst
                // ignores; only a `.` followed by another label char glues
                // (`@ref.ii`, e.g. `\Cref{def:shape_regular}.ii`).
                rest.next().is_some_and(is_typst_label_char)
            } else {
                is_typst_label_char(c0)
            };
            if glues {
                self.out.push(' ');
            }
        }
        node.end_byte()
    }

    /// Resolve every `DEFERRED_CITE_SENTINEL` pair now that the whole document
    /// has been emitted and it is finally known whether anything defines the key.
    ///
    /// Two definers, both only knowable at the end:
    ///   * `emitted_bibliography` — a real `#bibliography(...)` was written, from
    ///     wherever the command turned out to live (top level, an `\input`ed
    ///     file, or `discover_bib_files()`);
    ///   * `bib_anchor_keys` — a `\bibitem` wrote a literal `<key>` anchor.
    ///
    /// A key with neither becomes readable plain text (and only then does its
    /// warning fire), because `@key` with no anchor aborts the entire compile.
    pub(in crate::emit) fn resolve_deferred_cites(&mut self) {
        if self.deferred_cites.is_empty() {
            debug_assert!(
                !self.out.contains(super::DEFERRED_CITE_SENTINEL),
                "a deferred-cite sentinel is in the output with no record to resolve it"
            );
            return;
        }
        let bib_rendered = self.emitted_bibliography;
        let deferred = std::mem::take(&mut self.deferred_cites);
        let raw_of: std::collections::HashMap<&str, &str> = deferred
            .iter()
            .map(|d| (d.sanitized.as_str(), d.raw.as_str()))
            .collect();
        // The marker has no terminator, so the key's extent is recovered by
        // matching the keys we actually deferred — longest first, so `@foo` can
        // never be mistaken for the start of `@foobar`. Guessing an extent from
        // a "label character" class instead would mis-cut the unicode keys
        // `sanitize_label_key` deliberately preserves.
        let mut keys: Vec<&str> = raw_of.keys().copied().collect();
        keys.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
        let sent = super::DEFERRED_CITE_SENTINEL;
        let src = std::mem::take(&mut self.out);
        let mut out = String::with_capacity(src.len());
        let mut rest = src.as_str();
        while let Some(open) = rest.find(sent) {
            out.push_str(&rest[..open]);
            let after = &rest[open + sent.len_utf8()..];
            // `@` + one of the deferred keys is what the emit site wrote.
            let matched = after.strip_prefix('@').and_then(|body| {
                keys.iter()
                    .find(|k| body.starts_with(**k))
                    .map(|k| (*k, &body[k.len()..]))
            });
            let Some((key, tail)) = matched else {
                // Unreachable: the marker and the token are written by one
                // `format!`. If it ever happens, drop the marker rather than
                // ship a control character into the .typ.
                rest = after;
                continue;
            };
            if bib_rendered || self.bib_anchor_keys.contains(key) {
                out.push('@');
                out.push_str(key);
            } else {
                let _ = write!(out, "[cite: {}]", raw_of.get(key).copied().unwrap_or(key));
            }
            rest = tail;
        }
        out.push_str(rest);
        self.out = out;
        // Warn only for the keys that really did stay undefined.
        for d in deferred {
            if !bib_rendered && !self.bib_anchor_keys.contains(&d.sanitized) {
                self.warnings.push(d.warning);
            }
        }
    }

    /// The reference-list heading, or `None` to leave Typst's default.
    ///
    /// LaTeX names this section `\refname` in the article classes ("References")
    /// and `\bibname` in book/report ("Bibliography"). Typst always says
    /// "Bibliography", which is the book answer — wrong on 30 of 71 corpus
    /// papers. A document that redefines either name means it, so an explicit
    /// `\renewcommand` wins over the class convention.
    fn bibliography_title(&self) -> Option<String> {
        // Read the redefinition from the SOURCE rather than the macro table: a
        // zero-argument `\renewcommand{\refname}{...}` does not land there under
        // the name this would look up, and guessing the key form is how a silent
        // miss gets introduced.
        for name in ["refname", "bibname"] {
            for opener in [
                format!("\\renewcommand{{\\{name}}}{{"),
                format!("\\renewcommand*{{\\{name}}}{{"),
                format!("\\def\\{name}{{"),
            ] {
                let Some(at) = self.src.find(&opener) else { continue };
                if crate::emit::is_commented_out(self.src, at) {
                    continue;
                }
                let start = at + opener.len();
                let Some(close) = self.src.get(start..).and_then(|r| r.find('}')) else {
                    continue;
                };
                let v = self.src[start..start + close].trim();
                // Anything with markup is left to the class convention rather
                // than emitted raw into a heading.
                if !v.is_empty() && !v.contains('\\') {
                    return Some(v.to_string());
                }
            }
        }
        // Book/report keep Typst's default; everything else is an article.
        let book_like = self.doc_uses_chapter || self.project_uses_chapter;
        (!book_like).then(|| "References".to_string())
    }

    pub(in crate::emit) fn emit_bibliography(&mut self, node: Node<'_>) -> usize {
        let paths = extract_bib_paths(node, self.src);
        self.render_bibliography_from_paths(paths, node)
    }

    /// Discover `.bib` files anywhere under `base_dir` (recursively), returning
    /// their paths relative to `base_dir` (with the `.bib` extension). Fallback
    /// for `\printbibliography` when no `\addbibresource` path was collected —
    /// biblatex resources are commonly declared in a class/config file the
    /// prepass never sees. Sorted + capped for determinism.
    pub(in crate::emit) fn discover_bib_files(&self) -> Vec<String> {
        let Some(base) = self.base_dir.as_ref() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        collect_bib_files(base, base, 0, &mut out);
        out.sort();
        out
    }

    /// Render a `#bibliography(...)` from explicit `.bib` paths (shared by the
    /// bibtex `\bibliography{}` and the biblatex `\printbibliography` paths).
    pub(in crate::emit) fn render_bibliography_from_paths(
        &mut self,
        paths: Vec<String>,
        node: Node<'_>,
    ) -> usize {
        if paths.is_empty() {
            self.warn_unsupported_command(node);
            return node.end_byte();
        }
        // Typst allows exactly one `#bibliography` per document ("multiple
        // bibliographies are not yet supported" is a hard error), so a repeated
        // `\bibliography{}` / `\printbibliography` must be dropped instead of
        // making the whole project uncompilable (review finding #4).
        if self.emitted_bibliography {
            self.warnings.push(Warning {
                range: range_of(node),
                category: Category::NeedsManualReview {
                    reason: "repeated bibliography call: Typst supports only one #bibliography"
                        .to_string(),
                },
                severity: Severity::Warning,
                message: "the document renders its bibliography more than once; only the first \
                          call was emitted (Typst rejects multiple bibliographies)"
                    .to_string(),
                snippet: self.src[node.start_byte()..node.end_byte()].to_string(),
                suggested_skill: Some("byetex-bibliography".to_string()),
            });
            return node.end_byte();
        }
        let style = self.pending_bib_style.take();
        // Convention: append `.bib` if no extension supplied.
        let paths_with_ext: Vec<String> = paths
            .iter()
            .map(|p| {
                if p.contains('.') {
                    p.clone()
                } else {
                    format!("{}.bib", p)
                }
            })
            .collect();
        // Bug #27: Typst's `#bibliography` aborts when ANY listed path
        // doesn't resolve on disk. arXiv preprints frequently bundle
        // only a subset of the `.bib` files the LaTeX `\bibliography`
        // call lists (other entries may be from local TeX-distribution
        // paths). Filter to just the paths that resolve, emit a
        // `needs_manual_review` warning for the missing ones, and
        // skip the call entirely if NONE resolve.
        let mut kept: Vec<(String, String)> = Vec::new();
        let mut missing: Vec<String> = Vec::new();
        if let Some(ref base) = self.base_dir.clone() {
            for (raw, with_ext) in paths.iter().zip(paths_with_ext.iter()) {
                if let Some(source_path) = probe_bib_on_disk(base, raw) {
                    self.asset_refs.push(crate::AssetRef {
                        kind: crate::AssetKind::Bibliography,
                        typst_path: with_ext.clone(),
                        source_path,
                    });
                    kept.push((raw.clone(), with_ext.clone()));
                } else {
                    missing.push(with_ext.clone());
                }
            }
        } else {
            // No base_dir to probe — keep all paths as-is (legacy
            // bare-string convert call; the user is responsible for
            // file resolution).
            for (raw, with_ext) in paths.iter().zip(paths_with_ext.iter()) {
                kept.push((raw.clone(), with_ext.clone()));
            }
        }
        for miss in &missing {
            self.warnings.push(Warning {
                range: range_of(node),
                category: Category::NeedsManualReview {
                    reason: format!("\\bibliography references missing file: {}", miss),
                },
                severity: Severity::Warning,
                message: format!(
                    "bibliography file `{}` not found in source tree — \
                     omitted from #bibliography(...) so the rest still compiles",
                    miss
                ),
                snippet: self.src[node.start_byte()..node.end_byte()].to_string(),
                // override the NeedsManualReview default: the bibliography skill is more specific
                suggested_skill: Some("byetex-bibliography".to_string()),
            });
        }
        if kept.is_empty() {
            // PR-2: before giving up, look for a pre-rendered `.bbl`
            // file in base_dir. arXiv preprints whose authors only
            // ship the BibTeX-output `.bbl` (no `.bib` source) are
            // common — e.g. 2605.22159 ships only `GS4AGBEM.bbl`.
            // The `.bbl` is LaTeX text containing
            // `\begin{thebibliography}{...}\bibitem{k}...\end{thebibliography}`
            // which our existing `emit_thebibliography` already
            // handles. Inline its content as fresh LaTeX source.
            if let Some(ref base) = self.base_dir.clone() {
                if let Some(bbl_content) = probe_any_bbl(base) {
                    self.warnings.push(Warning {
                        range: range_of(node),
                        category: Category::NeedsManualReview {
                            reason: "\\bibliography{...}: no `.bib` found, rendered `.bbl` inlined as fallback".to_string(),
                        },
                        severity: Severity::Info,
                        message: "the LaTeX `.bib` source was not bundled; inlined the pre-rendered `.bbl` instead — entries should still resolve for `\\cite{}` lookups, but the bibliography style is whatever the original BibTeX produced".to_string(),
                        snippet: self.src[node.start_byte()..node.end_byte()].to_string(),
                        // override the NeedsManualReview default: the bibliography skill is more specific
                        suggested_skill: Some("byetex-bibliography".to_string()),
                    });
                    let rendered = self.render_in_sub_emitter(&bbl_content, false, false);
                    self.ensure_paragraph_break();
                    self.out.push_str(rendered.trim_end());
                    return node.end_byte();
                }
            }
            // No `.bib` AND no `.bbl` — drop the call entirely.
            self.warnings.push(Warning {
                range: range_of(node),
                category: Category::NeedsManualReview {
                    reason: "\\bibliography{...}: no listed file resolved on disk".to_string(),
                },
                severity: Severity::Warning,
                message: "all bibliography paths missing; #bibliography call dropped".to_string(),
                snippet: self.src[node.start_byte()..node.end_byte()].to_string(),
                // override the NeedsManualReview default: the bibliography skill is more specific
                suggested_skill: Some("byetex-bibliography".to_string()),
            });
            return node.end_byte();
        }
        self.ensure_paragraph_break();
        let mapped = self.resolve_bib_style(style.as_deref());
        // Typst's `#bibliography` takes either a single path string or a
        // tuple of paths. Emit the tuple form when we have multiple.
        let path_arg = if kept.len() == 1 {
            format!("\"{}\"", kept[0].1)
        } else {
            let joined = kept
                .iter()
                .map(|(_raw, with_ext)| format!("\"{}\"", with_ext))
                .collect::<Vec<_>>()
                .join(", ");
            format!("({},)", joined)
        };
        // Typst titles the section "Bibliography"; LaTeX's ARTICLE classes set
        // `\refname` = "References" and only book/report use `\bibname` =
        // "Bibliography". Emitting the book heading everywhere was wrong on 30 of
        // 71 corpus papers. `\chapter` usage is the robust book signal the
        // emitter already relies on elsewhere.
        let title = self.bibliography_title();
        let path_arg = match self.for_export && self.cites_all {
            true => format!("{path_arg}, full: true"),
            false => path_arg,
        };
        match (mapped, title) {
            (Some(s), Some(t)) => {
                let _ = write!(
                    self.out,
                    "#bibliography({}, title: [{}], style: \"{}\")",
                    path_arg, t, s
                );
            }
            (Some(s), None) => {
                let _ = write!(self.out, "#bibliography({}, style: \"{}\")", path_arg, s);
            }
            (None, Some(t)) => {
                let _ = write!(self.out, "#bibliography({}, title: [{}])", path_arg, t);
            }
            (None, None) => {
                let _ = write!(self.out, "#bibliography({})", path_arg);
            }
        }
        self.emitted_bibliography = true;
        node.end_byte()
    }

    /// Resolve the Typst `#bibliography(..., style: "...")` argument from three
    /// signals, in priority order:
    ///   1. an explicit natbib/biblatex option (`self.natbib_mode`),
    ///   2. the `\bibliographystyle{bst}` name (`bst`),
    ///   3. the document-class default (`StyleProfile::for_class`).
    ///
    /// Returns `None` to emit no `style:` arg (Typst's default) — preserving
    /// today's byte-identical output for a plain `article` with a numeric, no
    /// class default and no recognized bst.
    pub(in crate::emit) fn resolve_bib_style(&self, bst: Option<&str>) -> Option<&'static str> {
        let profile = StyleProfile::for_class(&self.detected_class);
        let bst_resolved = bst.and_then(bst_style_and_mode);
        match self.natbib_mode {
            // An explicit natbib option forces the mode; keep a concrete bst
            // style only when it agrees with that mode.
            Some(CiteMode::Numeric) => match bst_resolved {
                Some((s, CiteMode::Numeric)) => Some(s),
                _ => Some("ieee"),
            },
            Some(CiteMode::AuthorYear) => match bst_resolved {
                Some((s, CiteMode::AuthorYear)) => Some(s),
                _ => Some("apa"),
            },
            None => match bst_resolved {
                // The bst name alone decides when it's recognized.
                Some((s, _)) => Some(s),
                // No bst, no natbib option → the document-class default.
                None => match profile.cite_default {
                    CiteMode::AuthorYear => profile.default_bib_style.or(Some("apa")),
                    // Numeric with no class default → no style arg (today's
                    // behavior, byte-identical for plain article).
                    CiteMode::Numeric => profile.default_bib_style,
                },
            },
        }
    }

    pub(in crate::emit) fn emit_bibstyle(&mut self, node: Node<'_>) -> usize {
        if let Some(style) = extract_bib_path(node, self.src) {
            self.pending_bib_style = Some(style);
        }
        // Style on its own doesn't emit anything; it attaches to the next
        // `\bibliography{...}`. Consume trailing newline so we don't leave a
        // blank line where the style used to be.
        let end = node.end_byte();
        let bytes = self.src.as_bytes();
        if bytes.get(end) == Some(&b'\n') {
            end + 1
        } else {
            end
        }
    }
}

/// Extract the list of citation keys from a `citation` node. Keys are
/// children of `curly_group_text_list`, separated by `,`.
pub(in crate::emit) fn extract_citation_keys(node: Node<'_>, src: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "curly_group_text_list" {
            let inner = src
                .get(child.start_byte() + 1..child.end_byte() - 1)
                .unwrap_or_default();
            for k in inner.split(',') {
                let t = k.trim();
                if !t.is_empty() {
                    keys.push(t.to_string());
                }
            }
        }
    }
    keys
}

/// Strip a trailing `*` from a citation command so starred variants share the
/// unstarred mapping (`\citet*` == `\citet`).
fn normalize_cite_command(command: &str) -> &str {
    command.strip_suffix('*').unwrap_or(command)
}

/// Inner text of a named `brack_group` field (`prenote`/`postnote`) on a
/// `citation` node, with `~` and LaTeX's spacing commands rendered as ordinary
/// spaces. Returns `None` when the field is absent.
fn brack_inner(node: Node<'_>, field: &str, src: &str) -> Option<String> {
    let g = node.child_by_field_name(field)?;
    // `brack_group` spans the `[` … `]`; take the inner slice.
    let inner = src.get(g.start_byte() + 1..g.end_byte() - 1).unwrap_or_default();
    Some(normalize_supplement_spacing(&inner.replace('~', " ")))
}

/// LaTeX spacing commands → a single ordinary space.
///
/// `\cite[Sec.\ 2]{k}` uses a control space, which is just an interword space
/// in LaTeX. Copied verbatim into a Typst supplement it becomes `\ `, and Typst
/// reads that as a FORCED LINE BREAK — `Sec.\ 2` renders "Sec." then a newline
/// then "2". It compiles cleanly and matches no leaked-`\command` pattern, so
/// nothing in the warnings or the leak scan reports it; one corpus paper had ~46
/// citations broken into orphan one-word lines this way.
fn normalize_supplement_spacing(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let rest = &s[i + 1..];
        // An escaped backslash is literal text, and its SECOND `\` must not
        // then be read as the start of `\ `: that would turn `a\\ b` into a
        // backslash immediately followed by a space — exactly the forced line
        // break this function exists to remove.
        if rest.starts_with('\\') {
            out.push_str("\\\\");
            it.next();
            continue;
        }
        // The same spacing commands the text-mode emitter handles (the
        // `\kern`/`\quad`/… arm in emit.rs); anything omitted here is copied
        // into the supplement verbatim and renders as its literal name.
        let consumed = match rest.chars().next() {
            Some(' ') | Some(',') | Some(';') | Some(':') => Some((1, true)),
            // `\!` is a NEGATIVE thin space — it closes a gap, so it maps to
            // nothing rather than to a space.
            Some('!') => Some((1, false)),
            _ if starts_with_word(rest, "qquad") => Some((5, true)),
            _ if starts_with_word(rest, "quad") => Some((4, true)),
            _ if starts_with_word(rest, "thinspace") => Some((9, true)),
            _ if starts_with_word(rest, "linebreak") => Some((9, true)),
            _ if starts_with_word(rest, "enspace") => Some((7, true)),
            _ if starts_with_word(rest, "kern") => Some((4, true)),
            _ => None,
        };
        match consumed {
            Some((len, emit_space)) => {
                // Consecutive spacing commands collapse to one gap:
                // `\quad\quad` is a single space, not two.
                if emit_space && !out.ends_with(' ') {
                    out.push(' ');
                }
                for _ in 0..len {
                    it.next();
                }
                // `\quad 3` already carries a space of its own; swallow it so
                // the result is one space, not two. Only when a space was
                // emitted — `\!` must not eat the real interword space after it.
                if emit_space {
                    while it.peek().is_some_and(|(_, c)| *c == ' ') {
                        it.next();
                    }
                }
            }
            // Not a spacing command — leave it for the normal escaping path.
            None => out.push(c),
        }
    }
    out
}

/// `rest` begins with `word` and the word is not a prefix of a longer command
/// (`\quadrature` must not match `\quad`).
fn starts_with_word(rest: &str, word: &str) -> bool {
    rest.strip_prefix(word)
        .is_some_and(|after| !after.starts_with(|c: char| c.is_ascii_alphabetic()))
}

/// Extract the path argument from a `bibtex_include` (`\bibliography{x}`) or
/// `bibstyle_include` (`\bibliographystyle{x}`) node.
pub(in crate::emit) fn extract_bib_path(node: Node<'_>, src: &str) -> Option<String> {
    extract_bib_paths(node, src).into_iter().next()
}

/// Collect every comma-separated bib path in a `\bibliography{a,b,c}`
/// call. The pre-2026-05 helper returned only the first match, so
/// multi-bib papers silently lost every entry after the first; project
/// mode then failed to copy those files and `typst compile` died with
/// `file not found`.
pub(in crate::emit) fn extract_bib_paths(node: Node<'_>, src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if matches!(child.kind(), "curly_group_path" | "curly_group_path_list") {
            let mut sub = child.walk();
            for grandchild in child.children(&mut sub) {
                if grandchild.kind() == "path" {
                    let raw = &src[grandchild.start_byte()..grandchild.end_byte()];
                    // A multi-line `\bibliography{\n a,\n b\n % c,\n}` (corpus
                    // 2605.31443) yields path tokens carrying newlines, spaces
                    // and even commented-out paths, and tree-sitter may fold the
                    // whole comma list into one token. Split on commas, drop any
                    // trailing `%`-comment, and trim — so the live paths resolve
                    // against base_dir and the commented ones are ignored.
                    for piece in raw.split(',') {
                        let p = piece.split('%').next().unwrap_or("").trim();
                        if !p.is_empty() {
                            out.push(p.to_string());
                        }
                    }
                }
            }
        }
    }
    out
}

// ─── Asset & bibliography filesystem probing ──────────────────────────────────

/// Probe the base directory for a BibTeX file. Appends `.bib` if the stem has
/// no extension. Returns the resolved path on disk, or `None`.
/// Walk the immediate `base_dir` (non-recursive) for `.bib` and
/// `.bbl` files, parse their entry / `\bibitem` keys, and insert
/// the sanitized forms into `out`. Errors (unreadable file,
/// unparseable content) are silently skipped — the worst case is a
/// citation that should have resolved gets dropped, which is the
/// same end state as before this validation existed.
pub(in crate::emit) fn harvest_bib_keys_from_dir(
    base: &Path,
    out: &mut std::collections::HashSet<String>,
    anchors: &mut std::collections::HashSet<String>,
) {
    let entries = match std::fs::read_dir(base) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        match path.extension().and_then(|e| e.to_str()) {
            Some(e) if e.eq_ignore_ascii_case("bib") => {
                if let Ok(content) = crate::read::read_source(&path) {
                    for key in extract_bib_entry_keys(&content) {
                        out.insert(sanitize_label_key(&key));
                    }
                }
            }
            Some(e) if e.eq_ignore_ascii_case("bbl") => {
                if let Ok(content) = crate::read::read_source(&path) {
                    for key in extract_bbl_bibitem_keys(&content) {
                        let k = sanitize_label_key(&key);
                        out.insert(k.clone());
                        // A `.bbl` is INLINED as `#figure ... <key>` entries, so
                        // its keys get real anchors and `@key` resolves without
                        // any `#bibliography(...)`. `.bib` keys above do not:
                        // they exist on disk but are only defined in the output
                        // if a real `#bibliography` renders.
                        anchors.insert(k);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Scan a `.bib` file for entry keys (the identifier right after
/// `@type{`). Permissive — picks up any `@<word>{<key>,` pattern,
/// ignores @string/@preamble/@comment, doesn't validate the rest of
/// the entry.
pub(in crate::emit) fn extract_bib_entry_keys(content: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let bytes = content.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // Find next `@`.
        let at = match content[i..].find('@') {
            Some(p) => i + p,
            None => break,
        };
        // Read type identifier.
        let type_start = at + 1;
        let type_end = bytes[type_start..]
            .iter()
            .position(|&b| !b.is_ascii_alphabetic())
            .map(|p| type_start + p)
            .unwrap_or(bytes.len());
        let entry_type = content[type_start..type_end].to_ascii_lowercase();
        i = at + 1;
        if matches!(entry_type.as_str(), "string" | "preamble" | "comment") {
            continue;
        }
        // Skip whitespace, expect `{`.
        let mut j = type_end;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] != b'{' {
            continue;
        }
        j += 1;
        // Skip whitespace inside.
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        // Read key up to the first `,`.
        let key_start = j;
        while j < bytes.len() && bytes[j] != b',' && bytes[j] != b'}' {
            j += 1;
        }
        let key = content[key_start..j].trim();
        if !key.is_empty() {
            keys.push(key.to_string());
        }
        i = j;
    }
    keys
}

/// Scan a `.bbl` file for `\bibitem{key}` and `\bibitem[label]{key}`
/// occurrences and return the keys.
pub(in crate::emit) fn extract_bbl_bibitem_keys(content: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let bytes = content.as_bytes();
    let mut i = 0;
    let needle = b"\\bibitem";
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let mut j = i + needle.len();
            // Skip optional `[label]`.
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'[' {
                let mut depth = 0i32;
                let mut k = j + 1;
                while k < bytes.len() {
                    match bytes[k] {
                        b'\\' if k + 1 < bytes.len() => {
                            k += 2;
                            continue;
                        }
                        b'{' => depth += 1,
                        b'}' => depth -= 1,
                        b']' if depth == 0 => break,
                        _ => {}
                    }
                    k += 1;
                }
                if k < bytes.len() {
                    j = k + 1;
                }
            }
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'{' {
                let key_start = j + 1;
                let mut k = key_start;
                let mut depth = 1i32;
                while k < bytes.len() {
                    match bytes[k] {
                        b'\\' if k + 1 < bytes.len() => {
                            k += 2;
                            continue;
                        }
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    k += 1;
                }
                if k < bytes.len() {
                    let key = content[key_start..k].trim();
                    if !key.is_empty() {
                        keys.push(key.to_string());
                    }
                    i = k + 1;
                    continue;
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    keys
}

/// Read the contents of any `.bbl` file in `base` if exactly one
/// exists. Returns `None` when no `.bbl` is present or when multiple
/// candidates are ambiguous (better to drop the call than guess wrong).
///
/// Used by `emit_bibliography` as a fallback when the LaTeX
/// `\bibliography{Foo}` references a `.bib` file that isn't bundled
/// but a pre-rendered `.bbl` is (common in arXiv preprints — the
/// author only shipped what BibTeX wrote, not the source `.bib`).
pub(in crate::emit) fn probe_any_bbl(base: &Path) -> Option<String> {
    let entries = std::fs::read_dir(base).ok()?;
    let mut found: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|d| d.path()))
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("bbl"))
        })
        .collect();
    found.sort();
    if found.is_empty() {
        return None;
    }
    // Prefer the first hit (sorted) — when an arXiv source bundles
    // multiple `.bbl` files they're usually variants of the same
    // bibliography, so picking one consistently is acceptable.
    crate::read::read_source(&found[0]).ok()
}

/// Recursively collect `.bib` file paths (relative to `base`, `/`-separated)
/// under `dir`. Bounded by depth and count so a pathological tree can't stall
/// the converter. Used by [`Emitter::discover_bib_files`].
fn collect_bib_files(dir: &Path, base: &Path, depth: usize, out: &mut Vec<String>) {
    if depth > 6 || out.len() >= 16 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_bib_files(&path, base, depth + 1, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("bib"))
        {
            if let Ok(rel) = path.strip_prefix(base) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

pub(in crate::emit) fn probe_bib_on_disk(base: &Path, path: &str) -> Option<PathBuf> {
    let direct = base.join(path);
    if direct.is_file() {
        return Some(direct);
    }
    if !path.contains('.') {
        let with_ext = base.join(format!("{}.bib", path));
        if with_ext.is_file() {
            return Some(with_ext);
        }
    }
    None
}

/// Map a LaTeX `\bibliographystyle{X}` bst name to the nearest Typst built-in
/// CSL style AND the citation mode (numeric vs author-year) it implies. The
/// mode lets `resolve_bib_style` keep a concrete style only when it agrees with
/// an explicit natbib option. Returns `None` for unrecognized bst names so the
/// caller falls through to the class default.
///
/// Every CSL name returned here was verified to compile under `typst compile`
/// (Typst 0.14): ieee, apa, mla, association-for-computing-machinery,
/// springer-basic, elsevier-with-titles, elsevier-harvard.
fn bst_style_and_mode(bst: &str) -> Option<(&'static str, CiteMode)> {
    // Typst's `alphanumeric` is for inline citation labels only and rejects
    // bibliography lists, so the numeric/order-of-appearance LaTeX styles all
    // map to `ieee` (the safest numeric list). Author-year variants map to APA
    // unless a publisher-specific CSL fits better.
    match bst {
        "plain" | "alpha" | "abbrv" | "unsrt" | "ieeetr" | "IEEEtran" | "ieee" | "siamplain"
        | "siam" => Some(("ieee", CiteMode::Numeric)),
        "splncs04" | "spmpsci" | "spbasic" | "spphys" => {
            Some(("springer-basic", CiteMode::Numeric))
        }
        "ACM-Reference-Format" | "acmnumeric" | "acm" => {
            Some(("association-for-computing-machinery", CiteMode::Numeric))
        }
        "acmauthoryear" => Some(("association-for-computing-machinery", CiteMode::AuthorYear)),
        "plainnat"
        | "abbrvnat"
        | "unsrtnat"
        | "apa"
        | "apalike"
        | "apacite"
        | "chicago"
        | "chicagoa"
        | "chicago-author-date"
        | "agsm"
        | "dcu" => Some(("apa", CiteMode::AuthorYear)),
        "mla" => Some(("mla", CiteMode::AuthorYear)),
        "elsarticle-num" | "elsarticle-num-names" => {
            Some(("elsevier-with-titles", CiteMode::Numeric))
        }
        "elsarticle-harv" => Some(("elsevier-harvard", CiteMode::AuthorYear)),
        _ => None,
    }
}
