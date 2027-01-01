//! Math-mode emission (primitives, environments, commands, layout/structures), extracted from emit.rs (pure code motion).

use std::fmt::Write;

use crate::ir::Node;

use super::{
    apply_text_accent, boundary, consume_braceless_arg, consume_trailing_brace_groups,
    environment_name, escape_paren_semicolons, escape_top_level_commas,
    escape_unbalanced_math_brackets, first_curly_group, flatten_text_children, lookup_math_symbol,
    math_font_decl_wrapper, needs_empty_base, needs_subscript_parens, protect_top_level_commas,
    split_math_rows, try_consume_math_arg, BracelessArg, Emitter, BOX_SENTINEL, MATH_WORD_BOUNDARY,
};

/// Drop the mandatory column-count argument of the `alignat` family.
///
/// `\begin{alignat}{2}` requires the number of column PAIRS, and the grammar
/// hands it over as a leading `curly_group`. Typst aligns on `&` and has no use
/// for the count, so copied through it renders as a literal `{2}` at the head of
/// the equation — 15 of them on corpus 2605.22728.
///
/// `alignedat` is the *aligned* variant, normally written inside an `equation`,
/// so it arrives via the nested-math branch; both callers share this helper for
/// that reason. `xalignat`/`xxalignat` take the same argument.
///
/// The group must read as a small integer. Without that check an `alignat`
/// missing its (mandatory) argument would have its first real brace group eaten
/// as if it were the count — silently losing mathematics, which is worse than a
/// stray `{2}`.
fn drop_column_count_arg(env_name: &str, src: &str, body: &mut Vec<Node<'_>>) {
    if !matches!(
        env_name,
        "alignat"
            | "alignat*"
            | "alignedat"
            | "alignedat*"
            | "xalignat"
            | "xalignat*"
            | "xxalignat"
            | "xxalignat*"
    ) {
        return;
    }
    // A comment or blank run may sit between `\begin{alignat}` and the count.
    let Some(idx) = body
        .iter()
        .position(|c| !matches!(c.kind(), "line_comment" | "comment") && !src.get(c.start_byte()..c.end_byte()).unwrap_or("").trim().is_empty())
    else {
        return;
    };
    let node = body[idx];
    if node.kind() != "curly_group" {
        return;
    }
    let inner = src
        .get(node.start_byte() + 1..node.end_byte().saturating_sub(1))
        .unwrap_or("")
        .trim();
    if inner.parse::<u8>().is_ok() {
        body.drain(..=idx);
    }
}

impl<'a> Emitter<'a> {
    // ─── Math primitives & letter-boundary helpers ────────────────────────────

    /// Push a math-symbol replacement into `self.out`, prepending a space
    /// when the symbol starts with a letter and the last emitted character
    /// is also a letter. LaTeX writes `t\in[0,T]` with no separator; the
    /// LaTeX tokenizer treats the `\` as a word boundary. Typst reads
    /// adjacent letters as a single identifier, so `t` + `in` collapses to
    /// the unknown variable `tin`. Inserting a space recovers the boundary.
    ///
    /// Symbols that contain a `.` (e.g. `arrow.r`, `dots.h`, `chevron.l`)
    /// get an additional *trailing* space: Typst treats `arrow.r0` as
    /// `arrow.r` with an unknown `0` modifier, so we need to break the
    /// `0` (or letter) away from the dotted suffix on the right too.
    pub(in crate::emit) fn push_math_symbol(&mut self, typst: &str) {
        if typst.is_empty() {
            return;
        }
        self.ensure_math_letter_boundary(typst);
        self.out.push_str(typst);
        // For multi-character symbols whose last character could fuse
        // with a following alphanumeric (`approx22`, `dot.c y`,
        // `arrow.r0`), drop a `MATH_WORD_BOUNDARY` sentinel here. The
        // sentinel is rewritten at the math container's exit:
        //
        //   sentinel followed by `_`/`^`/punct/`(` → drop (no separator
        //   needed; Typst already token-breaks at those).
        //   sentinel followed by anything else (letter/digit/end of
        //   buffer) → replace with a single ASCII space so the two
        //   identifiers stay separate.
        if boundary::needs_trailing_sentinel(typst, true) {
            self.out.push(MATH_WORD_BOUNDARY);
        }
    }

    /// Insert a single space into `self.out` when needed to keep a letter
    /// at the end of the current output from fusing with a letter at the
    /// start of `next`. The same fusion bites every math emitter that
    /// writes a function-call wrapper (`bb(`, `sqrt(`, `binom(`, `op(`,
    /// …) — e.g. `\in\mathbb{R}` was emitting `inbb(R)` because
    /// `emit_math_wrap`'s `bb(` followed the `in` from `\in` with no
    /// separator. Callers invoke this before the letter-starting prefix.
    pub(in crate::emit) fn ensure_math_letter_boundary(&mut self, next: &str) {
        if boundary::starts_with_letter(next) && boundary::ends_with_letter(&self.out) {
            self.out.push(' ');
        }
    }

    /// Replace the in-progress math body (output bytes from `body_start` to
    /// the current end of `self.out`) with a copy where unbalanced `[` / `]`
    /// have been escaped as `\[` / `\]`. Balanced pairs are left as-is. See
    /// [`escape_unbalanced_math_brackets`] for the rationale.
    pub(in crate::emit) fn balance_math_brackets(&mut self, body_start: usize) {
        if body_start > self.out.len() {
            return;
        }
        let body_len = self.out.len() - body_start;
        let escaped = escape_unbalanced_math_brackets(&self.out[body_start..]);
        if escaped.len() != body_len {
            self.out.truncate(body_start);
            self.out.push_str(&escaped);
        }
    }

    /// A symbol by its LaTeX name. The exporter needs the letter that LaTeX
    /// prints: `phi` and `epsilon` are the variants in Typst.
    pub(in crate::emit) fn math_symbol(&self, name: &str) -> Option<&'static str> {
        match name {
            "\\phi" if self.for_export => Some("phi.alt"),
            "\\varphi" if self.for_export => Some("phi"),
            "\\epsilon" if self.for_export => Some("epsilon.alt"),
            "\\varepsilon" if self.for_export => Some("epsilon"),
            _ => lookup_math_symbol(name),
        }
    }

    pub(in crate::emit) fn math_wrap(&self, name: &str) -> Option<(&'static str, &'static str)> {
        match name {
            "\\mathbf" if self.for_export => Some(("upright(bold(", "))")),
            "\\mathsf" if self.for_export => Some(("upright(sans(", "))")),
            _ => crate::emit::wrap_for_command_name(name),
        }
    }

    /// Escape `;` inside any `(...)` group in the in-progress math
    /// body. Typst math treats `f(a; b)` as a 2-row matrix call —
    /// `\pi(\cdot; V)` (conditional-probability notation) would
    /// otherwise render as `pi(dot.c; V)` and Typst aborts with
    /// `expected content, found array`. Replacing with `#";"` keeps
    /// the literal semicolon glyph without triggering the
    /// matrix-row interpretation.
    pub(in crate::emit) fn escape_math_semicolons(&mut self, body_start: usize) {
        if body_start > self.out.len() {
            return;
        }
        if self.for_export {
            let body = with_plain_slashes(&self.out[body_start..]);
            self.out.truncate(body_start);
            self.out.push_str(&body);
        }
        let escaped = escape_paren_semicolons(&self.out[body_start..]);
        if escaped.len() != self.out.len() - body_start {
            self.out.truncate(body_start);
            self.out.push_str(&escaped);
        }
    }

    /// Collapse runs of two or more ASCII spaces in the in-progress math
    /// body to a single space. `push_math_symbol` appends a trailing space
    /// to multi-character word-like symbols (`approx`, `dot.c`, `arrow.r`)
    /// so they don't fuse with a following digit or letter; when the source
    /// already had whitespace between the LaTeX command and the next token,
    /// the two spaces collide. Math rendering treats `a  b` and `a b`
    /// identically, so collapsing keeps the output tidy and avoids
    /// snapshot churn.
    /// Resolve `MATH_WORD_BOUNDARY` sentinels that `push_math_symbol`
    /// dropped into the in-progress math body. Each sentinel becomes a
    /// space when the following character would fuse with the preceding
    /// math identifier (`approx` + `22` → `approx 22`), and is dropped
    /// otherwise (`sum` + `_` → `sum_`).
    pub(in crate::emit) fn collapse_math_spaces(&mut self, body_start: usize) {
        // Guard: the surrounding math-container emitters sometimes pop
        // trailing whitespace from `self.out` before calling us. If
        // they popped past `body_start` the slice would panic; treat
        // that as "body empty, nothing to do".
        if body_start > self.out.len() {
            return;
        }
        let body = &self.out[body_start..];
        if !body.contains(MATH_WORD_BOUNDARY) && !body.contains("  ") && !body.ends_with(' ') {
            return;
        }
        let mut out = String::with_capacity(body.len());
        let chars: Vec<char> = body.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == MATH_WORD_BOUNDARY {
                // Look ahead at the next non-sentinel character.
                let mut j = i + 1;
                while j < chars.len() && chars[j] == MATH_WORD_BOUNDARY {
                    j += 1;
                }
                if let Some(&next) = chars.get(j) {
                    // For dotted symbols (e.g. `arrow.r`, `dots.h`) a following
                    // `(` would be parsed by Typst as a function-call argument,
                    // turning the symbol into an unknown function. Emit a space to
                    // break the call syntax. Non-dotted symbols (`sum`, `int`, …)
                    // are fine: Typst already tokenises `sum(` as subscript-less
                    // sum followed by a group.
                    let prev_token_dotted = {
                        let s = out.as_str();
                        // Find the byte index just past the last whitespace
                        // char. We must advance by the whitespace's UTF-8
                        // length, not by 1 byte — non-breaking space
                        // (`\u{a0}`) and other multi-byte whitespace would
                        // otherwise land in the middle of the char and
                        // panic on the slice.
                        let last_ws = s
                            .char_indices()
                            .rev()
                            .find(|(_, c)| c.is_whitespace())
                            .map(|(p, c)| p + c.len_utf8())
                            .unwrap_or(0);
                        s[last_ws..].contains('.')
                    };
                    // Only `(` can make Typst interpret the dotted symbol as a
                    // function call (e.g. `arrow.r(` → function call). `)`, `,`
                    // and other punct are fine without a separator.
                    let next_is_call_open = next == '(';
                    if boundary::is_word_char(next) || (prev_token_dotted && next_is_call_open) {
                        out.push(' ');
                    }
                    // else: drop the sentinel — Typst already tokenizes
                    // at `_`, `^`, `(`, `)`, `,`, etc.
                }
                i = j;
                continue;
            }
            // Collapse runs of ASCII spaces to one.
            if c == ' ' {
                out.push(' ');
                i += 1;
                while i < chars.len() && chars[i] == ' ' {
                    i += 1;
                }
                continue;
            }
            out.push(c);
            i += 1;
        }
        while out.ends_with(' ') {
            out.pop();
        }
        self.out.truncate(body_start);
        self.out.push_str(&out);
    }

    // ─── Math environment containers ──────────────────────────────────────────

    pub(in crate::emit) fn emit_inline_math(&mut self, node: Node<'_>) -> usize {
        if self.in_math {
            // Already inside a math container (e.g. a \newcommand body with
            // `$...$` expanded in math context).  Adding another `$` would
            // close the outer math and produce "unclosed delimiter" errors.
            // Emit the body children directly — the outer container handles
            // post-processing.
            self.emit_math_children(node);
            return node.end_byte();
        }
        self.out.push('$');
        let body_start = self.out.len();
        let was = self.in_math;
        self.in_math = true;
        self.emit_math_children(node);
        self.in_math = was;
        self.collapse_math_spaces(body_start);
        self.balance_math_brackets(body_start);
        self.escape_math_semicolons(body_start);
        self.out.push('$');
        node.end_byte()
    }

    pub(in crate::emit) fn emit_display_math(&mut self, node: Node<'_>) -> usize {
        // Typst block math wants a blank line before the `$ ... $`.
        self.ensure_paragraph_break();
        self.out.push_str("$ ");
        let body_start = self.out.len();
        let was = self.in_math;
        self.in_math = true;
        self.emit_math_children(node);
        self.in_math = was;
        // Trim trailing whitespace we accumulated inside (newlines from layout) so
        // the closing `$` follows directly after the content. Guard against
        // popping past body_start when the math body is empty.
        while self.out.len() > body_start && (self.out.ends_with(' ') || self.out.ends_with('\n')) {
            self.out.pop();
        }
        self.collapse_math_spaces(body_start);
        self.balance_math_brackets(body_start);
        self.escape_math_semicolons(body_start);
        self.out.push_str(" $");
        let tagged = std::mem::take(&mut self.tagged);
        if self.for_export && !tagged {
            self.out.push_str(" <byetex:starred>");
        }
        node.end_byte()
    }

    /// `\begin{equation}...\end{equation}` and friends. The grammar tags these
    /// as `math_environment` (distinct from `generic_environment`). We treat
    /// numbered/unnumbered forms the same and let Typst handle numbering.
    pub(in crate::emit) fn emit_math_environment(&mut self, node: Node<'_>) -> usize {
        let env_name = environment_name(node, self.src).unwrap_or_default();
        // `array` parses as a math_environment in tree-sitter-latex (not
        // as a generic_environment). When we hit one and we're already
        // inside another math container, render via the
        // `array → cases(...)` helper instead of opening a new `$...$`
        // block (which would break the parent math). The dispatcher in
        // emit_generic_environment never sees this node — it's all on
        // the math path.
        if env_name == "array" && self.in_math {
            return self.emit_array_in_math(node);
        }
        // Guard: if we are already inside a math container (e.g. a math_environment
        // nested under an outer `$...$`), do NOT open a fresh `$ ... $`. Opening a
        // new `$` would close the outer math in Typst's parser, leaving the outer
        // closing `$` dangling. Instead, just inline the body children.
        if self.in_math {
            // Save the outer env's pending labels so a nested env's
            // body can collect its own `\label{...}` calls.
            let prev_labels = std::mem::take(&mut self.pending_math_labels);
            let mut cursor = node.walk();
            let mut body: Vec<Node<'_>> = node
                .children(&mut cursor)
                .filter(|c| !matches!(c.kind(), "begin" | "end"))
                .collect();
            // `alignedat` is the *aligned* variant and so is normally written
            // INSIDE an equation — it reaches this branch, not the one below, and
            // would leak its column count unconditionally without this.
            drop_column_count_arg(&environment_name(node, self.src).unwrap_or_default(), self.src, &mut body);
            if !body.is_empty() {
                let mut last = body[0].start_byte();
                for child in &body {
                    self.safe_copy(last, child.start_byte());
                    last = self.emit_node(*child);
                }
                self.safe_copy(last, body.last().unwrap().end_byte());
            }
            // Bug #30 / #44: don't flush labels inline (we're inside
            // an outer `$...$` — `<label>` inside math parses as `<`
            // op followed by identifier(s) and breaks compile).
            // Propagate the labels up so the outer env's post-`$`
            // flush attaches them. Concat outer-first, then any new
            // labels collected during the nested body, deduped.
            let inner_labels = std::mem::take(&mut self.pending_math_labels);
            self.pending_math_labels = prev_labels;
            for l in inner_labels {
                if !self.pending_math_labels.contains(&l) {
                    self.pending_math_labels.push(l);
                }
            }
            return node.end_byte();
        }
        self.ensure_paragraph_break();
        // LaTeX numbers EVERY line of the align family; a Typst equation block
        // gets ONE number, so a multi-line block silently shifted every later
        // equation number in the document (32 corpus papers, 472 lost numbers).
        // `@preview/equate` in line mode fixes it — pulled in via `used_equate`
        // only when such an environment actually appears. The STARRED forms
        // print no numbers at all, so they need nothing.
        let per_line_numbered = matches!(
            env_name.as_str(),
            "align" | "eqnarray" | "gather" | "flalign" | "alignat"
        );
        self.out.push_str("$ ");
        let body_start = self.out.len();
        let was = self.in_math;
        self.in_math = true;
        // `\label` / `\nonumber` inside a per-line-numbered env bind to their
        // LINE, so they are emitted inline (see `in_per_line_env`).
        let was_per_line = self.in_per_line_env;
        self.in_per_line_env = per_line_numbered;

        // Bug #44: INHERIT pre-staged labels (e.g. from
        // `subequations`'s top-level `\label{...}`). Don't take/restore
        // here — the body emission may push more labels, and the close
        // flush emits the full set.
        let mut cursor = node.walk();
        let mut body: Vec<Node<'_>> = node
            .children(&mut cursor)
            .filter(|c| !matches!(c.kind(), "begin" | "end"))
            .collect();
        drop_column_count_arg(&env_name, self.src, &mut body);

        if !body.is_empty() {
            let mut last = body[0].start_byte();
            for child in &body {
                let cs = child.start_byte();
                self.safe_copy(last, cs);
                last = self.emit_node(*child);
            }
            let end = body.last().unwrap().end_byte();
            self.safe_copy(last, end);
        }

        self.in_math = was;
        self.in_per_line_env = was_per_line;
        while self.out.len() > body_start && (self.out.ends_with(' ') || self.out.ends_with('\n')) {
            self.out.pop();
        }
        self.collapse_math_spaces(body_start);
        self.balance_math_brackets(body_start);
        self.escape_math_semicolons(body_start);
        // Does the emitted body actually span lines? `split_math_rows` is the
        // same row splitter the matrix/cases emitters key on, so this sees the
        // rendered `\` breaks rather than guessing from the source.
        let multi_line = split_math_rows(&self.out[body_start..]).len() > 1;
        if self.for_export {
            let multi_line = multi_line && !(per_line_numbered && self.settle_rows(body_start));
            if per_line_numbered && !multi_line {
                self.labels_to_equation(body_start);
            }
            if env_name.starts_with("eqnarray") {
                let body = with_one_point(&self.out[body_start..]);
                self.out.truncate(body_start);
                self.out.push_str(&body);
            }
            self.mark_rows(&env_name, body_start, per_line_numbered);
        } else if per_line_numbered && multi_line {
            self.used_equate = true;
            self.equate_active = true;
        } else if multi_line {
            // LaTeX numbers `equation`/`multline` ONCE even when a `split`/
            // `aligned` body spans lines. Under equate's global line mode they
            // would get one number per LINE, so the body is boxed — the box hides
            // the breaks from equate while leaving the block's `<label>`
            // attachable. equate's own escape (`<equate:revoke>`) can't be used:
            // it may not coexist with a label, and 158 of the 195 such corpus
            // blocks carry one.
            //
            // Only MARK it here; `apply_deferred_equation_boxes` decides at
            // finish() time. Two things are unknowable now: whether the document
            // ends up importing equate at all (an `align` may come later, and
            // boxing is pure risk without it), and whether the FINAL text is
            // safe to box — `post_process_typography` runs afterwards and turns
            // ``X'' into "X", so a body that looks quote-balanced here may not be.
            let inner = self.out[body_start..].trim().to_string();
            self.out.truncate(body_start);
            let _ = write!(self.out, "{0}{1}{0}", BOX_SENTINEL, inner);
        }
        self.out.push_str(" $");
        // Emit ALL collected labels — first attached to this equation,
        // the rest as hidden equation-kind figures so each `\ref{...}`
        // still resolves. Typst only honours the LAST `<label>` next
        // to one equation; further `<label>`s on the same equation
        // are silently ignored, and `#hide[...]` of a raw `$..$`
        // produces a `hide` element that can't itself be referenced —
        // wrapping in `#figure(kind: "equation", ...)` makes the
        // hidden stub a valid `@key` target.
        let labels = std::mem::take(&mut self.pending_math_labels);
        let starred = env_name.ends_with('*') || env_name == "displaymath";
        let tagged = std::mem::take(&mut self.tagged);
        if self.for_export && starred && labels.is_empty() && !tagged {
            self.out.push_str(" <byetex:starred>");
        }
        if let Some((first, rest)) = labels.split_first() {
            if self.label_first_use(first) {
                let _ = write!(self.out, " <{}>", first);
            }
            // A referenced equation MUST be numbered, or `@key` errors with
            // "cannot reference equation without numbering" (corpus 2605.31603:
            // a single-label `\begin{equation}` referenced by `\ref`). Multi-
            // label equations always need numbering too.
            if !rest.is_empty()
                || self
                    .referenced_labels
                    .contains(&crate::emit::escape::sanitize_label_key(first))
            {
                self.needs_equation_numbering = true;
            }
            for extra in rest {
                if self.label_first_use(extra) {
                    let _ = write!(
                        self.out,
                        "\n#hide[#figure(kind: \"equation\", supplement: [Eq.], $ \"\" $) <{}>]",
                        extra
                    );
                }
            }
        }
        // An empty figure is what row-numbering packages put there, too.
        for key in std::mem::take(&mut self.row_labels) {
            let _ = write!(self.out, "\n#figure(kind: math.equation, supplement: none, [])<{key}>");
        }
        node.end_byte()
    }

    /// An `align` of one line is an equation, and its label belongs to that.
    fn labels_to_equation(&mut self, body_start: usize) {
        for key in std::mem::take(&mut self.row_labels) {
            let body = self.out[body_start..].replacen(&format!("#<{key}> "), "", 1);
            self.out.truncate(body_start);
            self.out.push_str(&body);
            self.emitted_labels.remove(&key);
            self.pending_math_labels.push(key);
        }
    }

    /// Takes away rows that hold nothing but a `\notag`, and moves labels to a
    /// row that has a number. Whether one row is left.
    fn settle_rows(&mut self, body_start: usize) -> bool {
        const REVOKE: &str = "#<equate:revoke>";
        let mut rows: Vec<String> = split_math_rows(&self.out[body_start..])
            .into_iter()
            .map(|row| row.trim().to_string())
            .collect();
        while rows.len() > 1 && rows.last().is_some_and(|row| row == REVOKE) {
            rows.pop();
        }
        let numbered: Vec<usize> = (0..rows.len())
            .filter(|&i| !rows[i].contains(REVOKE))
            .collect();
        for i in 0..rows.len() {
            let behind = numbered.iter().find(|&&n| n > i).or(numbered.last());
            let (Some(&to), true) = (behind, rows[i].contains(REVOKE)) else {
                continue;
            };
            for key in &self.row_labels {
                let mark = format!("#<{key}>");
                if rows[i].contains(&mark) {
                    rows[i] = rows[i].replacen(&mark, "", 1);
                    let _ = write!(rows[to], " {mark} ");
                }
            }
        }
        self.out.truncate(body_start);
        self.out.push_str(&rows.join(" \\\n"));
        rows.len() == 1
    }

    /// The text of a `\tag`, when it is only text.
    pub(in crate::emit) fn tag_of(&self, node: Node<'_>) -> Option<String> {
        let text = self.src.get(node.start_byte()..node.end_byte())?;
        let text = text.split_once('{')?.1.strip_suffix('}')?.trim();
        // `$2.6'$` looks the same without the dollars.
        let text = text.replace('$', "").replace("\\ast", "*").replace("\\star", "\u{22c6}");
        let plain = !text.is_empty() && !text.contains(['\\', '{', '}', '#', '%']);
        plain.then_some(text)
    }

    /// Tells the exporter which lines of a display have numbers.
    fn mark_rows(&mut self, env_name: &str, body_start: usize, per_line: bool) {
        if env_name.ends_with('*') {
            return;
        }
        let count = split_math_rows(&self.out[body_start..]).len() as u32;
        let count = if per_line { count } else { 1 };
        let mut marks = String::new();
        if let Some(before) = &mut self.sub_equations {
            let _ = write!(marks, "#<byetex:letter.{before}> ");
            *before += count;
        }
        if count > 1 {
            marks.push_str("#<byetex:rows> ");
        }
        self.out.insert_str(body_start, &marks);
    }

    /// Skip the math delimiters (`$`, `$$`, `\[`, `\]`) and emit interior
    /// children with the usual gap-copy mechanism.
    /// `\left<L> ... \right<R>` in math. tree-sitter packages the whole
    /// span as a `math_delimiter` node. We emit just the delimiter pair
    /// plus the body — Typst auto-pairs balanced delimiters and provides
    /// `lr(...)` for explicit stretching that we don't need here. Drop
    /// the `\left` / `\right` commands themselves (they'd otherwise leak
    /// into the output as literal `\left(`/`\right)` and Typst would
    /// read `\l` as the math escape for `l`, leaving `eft(` dangling).
    /// `\left.` and `\right.` (no-display delimiters in LaTeX) are
    /// emitted as empty so the body still pairs.
    pub(in crate::emit) fn emit_math_delimiter(&mut self, node: Node<'_>) -> usize {
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        let start = self.out.len();
        for child in &children {
            let kind = child.kind();
            // Skip the size commands themselves.
            if matches!(
                kind,
                "\\left"
                    | "\\right"
                    | "\\bigl"
                    | "\\Bigl"
                    | "\\biggl"
                    | "\\Biggl"
                    | "\\bigr"
                    | "\\Bigr"
                    | "\\biggr"
                    | "\\Biggr"
                    | "\\middle"
            ) {
                continue;
            }
            // `.` is LaTeX's "invisible delimiter" — drop.
            let text = &self.src[child.start_byte()..child.end_byte()];
            if text == "." {
                continue;
            }
            self.emit_node(*child);
        }
        self.stretch(&children, start);
        node.end_byte()
    }

    /// Typst stretches `(…)` and `[…]` by itself; every other pair needs `lr`.
    fn stretch(&mut self, children: &[Node<'_>], start: usize) {
        let text = |n: &Node<'_>| self.src.get(n.start_byte()..n.end_byte()).unwrap_or("");
        let behind = |command: &str| {
            let at = children.iter().position(|c| text(c) == command)?;
            children.get(at + 1).map(text)
        };
        let (Some(left), Some(right)) = (behind("\\left"), behind("\\right")) else {
            return;
        };
        if matches!((left, right), ("(", ")") | ("[", "]") | (".", ".")) {
            return;
        }
        // `cases` has the brace already.
        let body = self.out[start..].trim().to_string();
        let done = body.starts_with("cases(") && right == ".";
        // A `;` would make rows of it, and a line break belongs to the display.
        if body.is_empty() || done || body.contains(';') || split_math_rows(&body).len() > 1 {
            return;
        }
        let body = escape_unbalanced_math_brackets(&body);
        self.out.truncate(start);
        self.ensure_math_letter_boundary("lr(");
        let _ = write!(self.out, "lr({})", protect_top_level_commas(&body));
    }

    pub(in crate::emit) fn emit_math_children(&mut self, node: Node<'_>) {
        let mut cursor = node.walk();
        let body: Vec<Node<'_>> = node
            .children(&mut cursor)
            .filter(|c| !matches!(c.kind(), "$" | "$$" | "\\[" | "\\]" | "\\(" | "\\)"))
            .collect();
        self.emit_math_node_slice(&body);
    }

    /// Emit a slice of math child nodes with end-of-group scope
    /// tracking for TeX font-style declarations (`\bf`, `\it`, `\rm`,
    /// etc.). On encountering a font declaration, we open the matching
    /// Typst wrapper (`bold(`, `italic(`, ...), recurse into the
    /// remaining slice inside the wrapper, then close `)`. The font
    /// declaration node itself is not emitted. Subsequent font
    /// declarations nest — `{\bf a \it b}` → `bold(a italic(b))` — a
    /// partial-fidelity render that keeps both intents visible (LaTeX
    /// would actually set `b` to bold-italic, not nested italic).
    ///
    /// `text` containers are transparent — tree-sitter-latex puts
    /// adjacent words and commands into a single `text` node, so
    /// `{a \bf b}` has the `\bf` *inside* a `text` sibling of the
    /// `{`/`}` braces. We flatten such containers before scanning so
    /// the declaration is visible at the slice level.
    pub(in crate::emit) fn emit_math_node_slice(&mut self, body: &[Node<'_>]) {
        if body.is_empty() {
            return;
        }
        let flat = flatten_text_children(body);
        if flat.is_empty() {
            return;
        }
        let mut last = flat[0].start_byte();
        for (i, child) in flat.iter().enumerate() {
            if let Some(wrap) = math_font_decl_wrapper(*child, self.src) {
                self.safe_copy(last, child.start_byte());
                self.out.push_str(wrap);
                self.out.push('(');
                // tree-sitter parses `\rm{d}` with the `{d}` group as a CHILD of
                // the `\rm` generic_command. Emit those absorbed argument
                // children first (else their content is dropped → empty
                // `upright()`, corpus 2605.31306), then the trailing siblings
                // the declaration scopes over.
                let mut dc = child.walk();
                let own: Vec<Node<'_>> = child
                    .children(&mut dc)
                    .filter(|c| c.kind() != "command_name")
                    .collect();
                for oc in &own {
                    // `\rm{d} {\mathbb Q}` parses with BOTH groups as children of
                    // `\rm`; emit them separated by a space so adjacent atoms
                    // don't fuse into one identifier (`upright(d bb(Q))`, not
                    // `dbb(Q)` → Typst `unknown variable: dbb`).
                    if !self.out.ends_with('(') && !self.out.ends_with(' ') {
                        self.out.push(' ');
                    }
                    // The absorbed arg is a LaTeX grouping `{...}`.
                    if oc.kind() == "curly_group" {
                        let raw = self
                            .src
                            .get(oc.start_byte() + 1..oc.end_byte() - 1)
                            .unwrap_or("")
                            .trim();
                        // A multi-character alphanumeric run is a function/text
                        // name (`\rm{db2mag}`); quote it so Typst keeps it as one
                        // token (`upright("db2mag")`) instead of splitting it into
                        // juxtaposed atoms (`d b 2mag` → `unknown variable: 2mag`,
                        // corpus 2605.31510). A single atom or any group with a
                        // command (`{\mathbb Q}`) renders as math, brace-stripped.
                        if raw.chars().count() > 1 && raw.chars().all(|c| c.is_ascii_alphanumeric())
                        {
                            let _ = write!(self.out, "\"{}\"", raw);
                        } else {
                            let inner = self.render_math_group(*oc);
                            self.out.push_str(inner.trim());
                        }
                    } else {
                        let _ = self.emit_node(*oc);
                    }
                }
                // Separate the absorbed arg from the scoped siblings too.
                if !own.is_empty()
                    && i + 1 < flat.len()
                    && !self.out.ends_with(' ')
                    && !self.out.ends_with('(')
                {
                    self.out.push(' ');
                }
                self.emit_math_node_slice(&flat[i + 1..]);
                self.out.push(')');
                return;
            }
            let cs = child.start_byte();
            self.safe_copy(last, cs);
            last = self.emit_node(*child);
        }
        let end = flat.last().unwrap().end_byte();
        self.safe_copy(last, end);
    }

    /// Fallback for an unrecognised command inside math. Emits a Typst
    /// string-literal placeholder (`"name"`) so the output stays valid, and
    /// records an `ambiguous_math` warning. Both the `command_name` walker
    /// arm and `emit_math_command`'s catch-all delegate here so the two paths
    /// cannot drift apart.
    /// Emit a LaTeX text accent (`\'`, `\"`, `\^`, `` \` ``, `\~`) as the
    /// correct Unicode character.
    ///
    /// - Brace form `\'{e}`: the curly_group child provides the letter.
    /// - Bare form `\'e`: the first source byte after the command node is the
    ///   letter; it is consumed via `skip_until` so the parent walker doesn't
    ///   re-emit it.
    pub(in crate::emit) fn emit_text_accent(&mut self, node: Node<'_>, accent: char) -> usize {
        // Brace form: curly_group child.
        if let Some(group) = first_curly_group(node) {
            let inner = self.src.get(group.start_byte() + 1..group.end_byte() - 1).unwrap_or_default();
            if let Some(letter) = inner.chars().next() {
                let rest = &inner[letter.len_utf8()..];
                self.out.push_str(&apply_text_accent(accent, letter));
                self.out.push_str(rest);
                return node.end_byte();
            }
            // Empty braces — emit nothing.
            return node.end_byte();
        }
        // Bare form: peek at the next byte in source.
        let rest = &self.src[node.end_byte()..];
        if let Some(letter) = rest.chars().next() {
            let new_end = node.end_byte() + letter.len_utf8();
            self.out.push_str(&apply_text_accent(accent, letter));
            self.skip_until = self.skip_until.max(new_end);
            return new_end;
        }
        node.end_byte()
    }

    pub(in crate::emit) fn emit_unknown_math_command(
        &mut self,
        node: Node<'_>,
        name: &str,
    ) -> usize {
        if let Some(name) = self.macro_called(name) {
            return self.expand_user_macro(node, name);
        }
        self.warn_ambiguous_math(node, name);
        let display = name.strip_prefix('\\').unwrap_or(name);
        let _ = write!(self.out, " \"{}\" ", display);
        node.end_byte()
    }

    /// Render one [`BracelessArg`] as a math-mode string. Used by every
    /// structural math command that supports both `\foo{x}` and `\foo x`
    /// argument forms.
    ///
    /// - `Command(\name)` — look up via `lookup_math_symbol`, fall back
    ///   to user-macro expansion, fall back to the raw command text.
    /// - `Group({...})` — render via a sub-emitter in math context.
    /// - `Char(c)` — pass through as-is.
    pub(in crate::emit) fn render_braceless_math_arg(&mut self, arg: BracelessArg) -> String {
        match arg {
            BracelessArg::Command(cmd) => {
                if let Some(typst) = lookup_math_symbol(&cmd) {
                    typst.to_string()
                } else if let Some(macro_def) = self.macros.get(&cmd).cloned() {
                    self.render_in_sub_emitter(&macro_def.body, true, true)
                        .trim()
                        .to_string()
                } else {
                    cmd
                }
            }
            BracelessArg::Group(inner_src) => self
                .render_in_sub_emitter(&inner_src, true, true)
                .trim()
                .to_string(),
            BracelessArg::Char(c) => c,
        }
    }

    /// `\frac{a}{b}` → `(a) / (b)`. Also accepts the brace-less form
    /// `\frac a b` (rare in arXiv but legal LaTeX) by consuming up to
    /// two trailing tokens via `consume_braceless_arg`. Mixed forms
    /// like `\frac{a} b` work too — the helper picks up whichever
    /// brace-less args remain after the curly_group children.
    pub(in crate::emit) fn emit_math_frac(&mut self, node: Node<'_>) -> usize {
        let mut cursor = node.walk();
        let groups: Vec<Node<'_>> = node
            .children(&mut cursor)
            .filter(|c| c.kind() == "curly_group")
            .collect();
        let mut rendered: Vec<String> = groups.iter().map(|g| self.render_math_group(*g)).collect();
        let mut consumed_end = node.end_byte();
        while rendered.len() < 2 {
            match try_consume_math_arg(self.src, consumed_end) {
                Some((arg, end)) => {
                    rendered.push(self.render_braceless_math_arg(arg));
                    consumed_end = end;
                }
                None => break,
            }
        }
        if rendered.len() < 2 {
            self.warn_ambiguous_math(node, "\\frac (missing args)");
            return node.end_byte();
        }
        if consumed_end > node.end_byte() {
            self.skip_until = self.skip_until.max(consumed_end);
        }
        let _ = write!(
            self.out,
            "({}) {} ({})",
            rendered[0].trim(),
            if self.for_export { FRACTION } else { '/' },
            rendered[1].trim()
        );
        consumed_end
    }

    /// `\sqrt{x}` → `sqrt(x)`. Also accepts brace-less `\sqrt x` and
    /// `\sqrt\alpha`. The optional radical index `\sqrt[n]{x}` form
    /// keeps the existing curly-only path (handled by `first_curly_group`).
    pub(in crate::emit) fn emit_math_sqrt(&mut self, node: Node<'_>) -> usize {
        // `\sqrt[3]{x}`; the grammar leaves the degree beside the command.
        let src = self.src;
        let name = node.start_byte() + "\\sqrt".len();
        let degree = name + (src[name..].len() - src[name..].trim_start().len());
        if src[degree..].starts_with('[') {
            let behind = super::skip_options(src, degree);
            if let Some((radicand, end)) = self.math_argument(behind) {
                let index = src[degree + 1..behind].trim_end().trim_end_matches(']');
                let index = self.render_in_sub_emitter(index, true, true);
                self.ensure_math_letter_boundary("root(");
                let _ = write!(
                    self.out,
                    "root({}, {})",
                    wrapper_argument(index.trim()),
                    wrapper_argument(&radicand)
                );
                return end;
            }
        }
        if let Some(g) = first_curly_group(node) {
            let inner = self.render_math_group(g);
            self.ensure_math_letter_boundary("sqrt(");
            let _ = write!(self.out, "sqrt({})", inner.trim());
            return node.end_byte();
        }
        // Brace-less: consume one token from raw source. `try_consume_math_arg`
        // refuses to gobble math delimiters (`$`, `\)`, `\]`, `}`) so we
        // don't accidentally eat a closing `$` when the source is malformed.
        match try_consume_math_arg(self.src, node.end_byte()) {
            // A structural command radicand (`\sqrt\frac{a}{b}`): `\frac` takes
            // its OWN brace args, but `consume_braceless_arg` returns just the
            // `\frac` token, leaving `{a}{b}` to spill out as `sqrt(\frac){a}{b}`
            // (corpus 2605.31596). When the command is followed by `{...}` arg
            // groups, consume the whole application and render it as math.
            Some((BracelessArg::Command(cmd), cmd_end))
                if consume_trailing_brace_groups(self.src, cmd_end) > cmd_end =>
            {
                let end = consume_trailing_brace_groups(self.src, cmd_end);
                let frag = self.src[node.end_byte()..end].trim();
                let inner = self.render_in_sub_emitter(frag, true, true);
                self.skip_until = self.skip_until.max(end);
                self.ensure_math_letter_boundary("sqrt(");
                let _ = write!(self.out, "sqrt({})", inner.trim());
                let _ = cmd;
                end
            }
            Some((arg, end)) => {
                let inner = self.render_braceless_math_arg(arg);
                if end > node.end_byte() {
                    self.skip_until = self.skip_until.max(end);
                }
                self.ensure_math_letter_boundary("sqrt(");
                let _ = write!(self.out, "sqrt({})", inner.trim());
                end
            }
            None => {
                self.warn_ambiguous_math(node, "\\sqrt (missing arg)");
                node.end_byte()
            }
        }
    }

    /// The argument at `at`, in braces or not, and where it ends. What it takes
    /// is not printed again.
    fn math_argument(&mut self, at: usize) -> Option<(String, usize)> {
        let (arg, mut end) = try_consume_math_arg(self.src, at)?;
        let rendered = match arg {
            // `\sqrt[3]\frac{a}{b}`
            BracelessArg::Command(_) => {
                end = consume_trailing_brace_groups(self.src, end);
                let source = self.src[at..end].trim();
                self.render_in_sub_emitter(source, true, true)
            }
            arg => self.render_braceless_math_arg(arg),
        };
        self.skip_until = self.skip_until.max(end);
        Some((rendered.trim().to_string(), end))
    }

    /// `\boxed{x}`, `\pmod{n}`, `\mod{n}`, `\pod{n}` and `\not x`.
    pub(in crate::emit) fn emit_math_around(&mut self, node: Node<'_>, name: &str) -> usize {
        let Some((x, end)) = self.math_argument(node.start_byte() + name.len()) else {
            self.warn_ambiguous_math(node, "missing argument");
            return node.end_byte();
        };
        let text = match name {
            "\\not" => match negated(x.trim_end_matches(MATH_WORD_BOUNDARY)) {
                Some(symbol) => symbol,
                None => format!("cancel({})", wrapper_argument(&x)),
            },
            "\\boxed" => format!("#box(stroke: 0.5pt, inset: 3pt, baseline: 3pt)[${x}$]"),
            "\\pmod" => format!("quad (mod {x})"),
            "\\pod" => format!("quad ({x})"),
            _ => format!("quad mod {x}"),
        };
        self.ensure_math_letter_boundary(&text);
        self.out.push_str(&text);
        self.out.push(MATH_WORD_BOUNDARY);
        end
    }

    /// `\operatorname{X}` → `op("X")` — render the literal name as upright text.
    /// The starred `\operatorname*{X}` (limits form: `\operatorname*{argmin}_x`
    /// places the subscript *under* the operator) emits `op("X", limits: #true)`.
    pub(in crate::emit) fn emit_math_operatorname(&mut self, node: Node<'_>, starred: bool) -> usize {
        if let Some(arg) = first_curly_group(node) {
            let raw = self
                .src
                .get(arg.start_byte() + 1..arg.end_byte() - 1)
                .unwrap_or("")
                .trim();
            // `op(...)` already renders its argument upright, so a redundant
            // `\mathrm{…}` / `\text{…}` wrapper would otherwise be quoted
            // verbatim and render as the literal text `\mathrm{argmin}`. Unwrap
            // it to its content (`\DeclareMathOperator*{\argmin}{\mathrm{argmin}}`
            // expands to exactly this shape).
            let inner = unwrap_upright_wrapper(raw);
            self.ensure_math_letter_boundary("op(");
            if starred {
                let _ = write!(self.out, "op(\"{}\", limits: #true)", inner);
            } else {
                let _ = write!(self.out, "op(\"{}\")", inner);
            }
        } else {
            self.warn_ambiguous_math(node, "\\operatorname (missing arg)");
        }
        node.end_byte()
    }

    // helper below is a free fn so it can be unit-reasoned without `self`.

    /// Render an extensible arrow command (`\xrightarrow{above}`,
    /// `\xleftarrow[below]{above}`, etc.). Maps the command name to
    /// Typst's `arrow.r` / `arrow.l` / `arrow.r.long` / etc. and
    /// attaches the above/below labels via Typst's `attach` mechanism
    /// (`arrow.r^"above"_"below"`). When labels are missing, emits
    /// the bare arrow.
    /// Turn a `\text{...}` argument into the body of a Typst string.
    ///
    /// The argument used to be copied verbatim, so LaTeX spacing commands
    /// survived as literal characters: `\text{ a.e.\ in }` rendered
    /// `a.e.\ in` — a visible backslash mid-sentence (40 occurrences on
    /// 2605.22728 alone; 24 corpus papers, 197 occurrences). Inside a Typst
    /// string there is no command layer, so they must be resolved here.
    ///
    /// This does NOT trim: LaTeX's `\text{ a.e. in }\Omega` puts a space before
    /// the Ω, and trimming it glued the next symbol onto the closing quote.
    /// Callers that are MATH mode rather than text mode (`\mathrm`) trim first —
    /// see `emit_math_text_call`.
    pub(in crate::emit) fn sanitize_math_text(inner: &str) -> String {
        let inner = &without_fonts(inner);
        // Longest first so `\qquad` isn't matched as `\quad`, and the
        // zero-width `\!` doesn't shadow anything.
        const SPACERS: &[&str] = &[
            r"\\",
            r"\qquad",
            r"\quad",
            r"\medspace",
            r"\thickspace",
            r"\negmedspace",
            r"\negthickspace",
            r"\thinspace",
            r"\enspace",
            r"\negthinspace",
            r"\;",
            r"\:",
            r"\,",
            r"\!",
            r"\ ",
        ];
        let mut out = String::with_capacity(inner.len());
        let mut rest = inner.as_str();
        'outer: while !rest.is_empty() {
            for sp in SPACERS {
                if let Some(tail) = rest.strip_prefix(sp) {
                    // `\!` is negative space — it separates nothing.
                    if !matches!(
                        *sp,
                        r"\!" | r"\negthinspace" | r"\negmedspace" | r"\negthickspace"
                    ) {
                        out.push(' ');
                    }
                    // LaTeX swallows whitespace after a control WORD (letters),
                    // so `a\negthinspace b` is "ab", not "a b". A control SYMBOL
                    // (`\,`, `\!`, `\ `) does not swallow.
                    rest = if sp.ends_with(|c: char| c.is_ascii_alphabetic()) {
                        tail.trim_start()
                    } else {
                        tail
                    };
                    continue 'outer;
                }
            }
            let c = rest.chars().next().expect("non-empty");
            // `~` is a non-breaking space in LaTeX text. Everything else is
            // passed through unchanged — quoting and backslash escaping belong
            // to `typst_string_escape`, which runs after this.
            out.push(if c == '~' { ' ' } else { c });
            rest = &rest[c.len_utf8()..];
        }
        // Collapse runs so `\quad\quad` or stray newlines don't widen the gap,
        // but keep one leading/trailing space when the source had any.
        let lead = out.starts_with(char::is_whitespace);
        let trail = out.ends_with(char::is_whitespace);
        let mut body: String = out.split_whitespace().collect::<Vec<_>>().join(" ");
        if body.is_empty() {
            return if lead || trail { " ".into() } else { String::new() };
        }
        if lead {
            body.insert(0, ' ');
        }
        if trail {
            body.push(' ');
        }
        body
    }

    /// `\text{…}` argument → a complete, quoted Typst string.
    ///
    /// `math_mode` selects LaTeX's whitespace rule. `\mathrm`/`\mathnormal` are
    /// MATH mode, where LaTeX ignores whitespace entirely — `\frac{\mathrm{ d
    /// }y}{…}` renders "dy", so keeping the spaces would print "d y" and would
    /// also let source line-wrapping leak indentation into the output. The
    /// text-mode members of the same dispatch (`\text`, `\mbox`, `\textbf`, …)
    /// DO have real edge spaces and must keep them.
    fn quoted_math_text(inner: &str, math_mode: bool) -> String {
        let inner = if math_mode { inner.trim() } else { inner };
        format!(
            "\"{}\"",
            crate::emit::typst_string_escape(&Self::sanitize_math_text(inner))
        )
    }

    /// The argument of `\text` or `\mathrm`; the former may hold formulas.
    fn push_math_text(&mut self, inner: &str, math_mode: bool) {
        if math_mode || !inner.contains('$') {
            let text = Self::quoted_math_text(inner, math_mode);
            self.out.push_str(&text);
        } else {
            self.emit_math_text_mode(inner);
        }
    }

    /// Whether a `\text`-family command is MATH mode (whitespace-insensitive)
    /// rather than text mode. Read from the source at the node start.
    fn is_math_mode_wrapper(&self, node: Node<'_>) -> bool {
        let head = &self.src[node.start_byte()..node.end_byte().min(self.src.len())];
        head.starts_with("\\mathrm") || head.starts_with("\\mathnormal")
    }

    /// Render a `\text{X}`-family call in math mode. Emits `"X"` (a Typst quoted
    /// string that renders as upright text inside math). Handles the case where
    /// tree-sitter attached the `{X}` as an AST sibling rather than a child of
    /// the generic_command — the same source-byte fallback shape PR #27 used for
    /// `\xrightarrow`.
    pub(in crate::emit) fn emit_math_text_call(&mut self, node: Node<'_>) -> usize {
        let math_mode = self.is_math_mode_wrapper(node);
        // First: AST child path.
        if let Some(arg) = first_curly_group(node) {
            let inner = self
                .src
                .get(arg.start_byte() + 1..arg.end_byte() - 1)
                .unwrap_or("");
            self.push_math_text(inner, math_mode);
            return node.end_byte();
        }
        // Fallback: scan source bytes after node.end_byte() for `{...}`.
        let bytes = self.src.as_bytes();
        let mut i = node.end_byte();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'{' {
            let inner_start = i + 1;
            let mut j = inner_start;
            let mut depth = 1i32;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' if j + 1 < bytes.len() => {
                        j += 2;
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
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'}' {
                let inner = &self.src[inner_start..j];
                self.push_math_text(inner, math_mode);
                let end = j + 1;
                self.skip_until = self.skip_until.max(end);
                return end;
            }
        }
        // Truly no argument — emit nothing, no warning.
        node.end_byte()
    }

    /// `\notempty[default]{value}` (xargspec): emit `value` as math.
    /// Consumes any AST-sibling `[...]` and `{...}` via source-byte
    /// scanning so the brack arg doesn't leak as raw tokens. Same
    /// shape as `emit_math_layout_inner` but the brack is mandatory-
    /// to-consume and the curly is the rendered output (not skipped).
    pub(in crate::emit) fn emit_math_notempty(&mut self, node: Node<'_>) -> usize {
        let bytes = self.src.as_bytes();
        let mut i = node.end_byte();
        // Skip optional `[default]` if present (drop its bytes).
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'[' {
            let mut j = i + 1;
            let mut depth = 0i32;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' if j + 1 < bytes.len() => {
                        j += 2;
                        continue;
                    }
                    b'{' => depth += 1,
                    b'}' => depth -= 1,
                    b']' if depth == 0 => break,
                    _ => {}
                }
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b']' {
                i = j + 1;
            }
        }
        // Expect `{value}` and render its inner content as math.
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut consumed = node.end_byte();
        if i < bytes.len() && bytes[i] == b'{' {
            let inner_start = i + 1;
            let mut j = inner_start;
            let mut depth = 1i32;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' if j + 1 < bytes.len() => {
                        j += 2;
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
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'}' {
                let inner_src = self.src[inner_start..j].to_string();
                let rendered = self.render_in_sub_emitter(&inner_src, true, true);
                self.out.push_str(rendered.trim());
                consumed = j + 1;
            }
        }
        // AST-children fallback: if no source-byte sibling found but a
        // child curly_group exists, emit its content.
        if consumed == node.end_byte() {
            let mut cursor = node.walk();
            let curlys: Vec<Node<'_>> = node
                .children(&mut cursor)
                .filter(|c| c.kind() == "curly_group")
                .collect();
            if let Some(arg) = curlys.first() {
                let inner = self.render_math_group(*arg);
                self.out.push_str(inner.trim());
            }
        }
        if consumed > node.end_byte() {
            self.skip_until = self.skip_until.max(consumed);
        }
        consumed
    }

    /// Emit a chosen `curly_group` branch of a TeX conditional like
    /// `\ifthenelse{cond}{true}{false}` or `\ifstrempty{x}{empty}{nonempty}`.
    /// `branch_idx` is the 0-based index into the command's
    /// curly_group children (1 for the "true" branch of \ifthenelse,
    /// 2 for the "nonempty" branch of \ifstrempty). Source-byte
    /// scanning picks up curly_groups that tree-sitter attached as
    /// AST siblings; `skip_until` is advanced past them.
    pub(in crate::emit) fn emit_math_then_branch(
        &mut self,
        node: Node<'_>,
        branch_idx: usize,
    ) -> usize {
        self.emit_chosen_curly_branch(node, branch_idx, /* skip_optional_brack = */ false)
    }

    /// `\smash{X}`, `\raisebox{offset}{X}`, `\scalebox{factor}{X}`,
    /// `\mathgroup{N}{X}` — render only the *content* curly_group,
    /// dropping the positioning args. `content_idx` is the 0-based
    /// index (0 for `\smash` which takes only the content, 1 for the
    /// two-arg helpers). `\smash` also has an optional `[t]`/`[b]`
    /// we silently drop.
    pub(in crate::emit) fn emit_math_layout_inner(
        &mut self,
        node: Node<'_>,
        content_idx: usize,
    ) -> usize {
        self.emit_chosen_curly_branch(node, content_idx, /* skip_optional_brack = */ true)
    }

    /// Common helper for `emit_math_then_branch` and
    /// `emit_math_layout_inner`. Collects AST-child curly_groups plus
    /// any source-byte sibling `{...}` groups, renders the
    /// `target_idx`-th one as math, and bumps `skip_until` past the
    /// rest. When `skip_optional_brack` is true, also skips a leading
    /// `[...]` (the `\smash[t]` shape) before the curly groups.
    pub(in crate::emit) fn emit_chosen_curly_branch(
        &mut self,
        node: Node<'_>,
        target_idx: usize,
        skip_optional_brack: bool,
    ) -> usize {
        // Collect AST-child curly_groups.
        let mut cursor = node.walk();
        let mut curlys: Vec<(usize, usize)> = node
            .children(&mut cursor)
            .filter(|c| c.kind() == "curly_group")
            .map(|c| (c.start_byte(), c.end_byte()))
            .collect();

        // Source-byte sibling scan: optional `[...]` then any number of `{...}`.
        let bytes = self.src.as_bytes();
        let mut i = node.end_byte();
        if skip_optional_brack {
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'[' {
                let mut j = i + 1;
                let mut depth = 0i32;
                while j < bytes.len() {
                    match bytes[j] {
                        b'\\' if j + 1 < bytes.len() => {
                            j += 2;
                            continue;
                        }
                        b'{' => depth += 1,
                        b'}' => depth -= 1,
                        b']' if depth == 0 => break,
                        _ => {}
                    }
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b']' {
                    i = j + 1;
                }
            }
        }
        loop {
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() || bytes[i] != b'{' {
                break;
            }
            let inner_start = i + 1;
            let mut j = inner_start;
            let mut depth = 1i32;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' if j + 1 < bytes.len() => {
                        j += 2;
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
                j += 1;
            }
            if j >= bytes.len() {
                break;
            }
            curlys.push((i, j + 1));
            i = j + 1;
        }
        // Dedup by start_byte (AST + source-byte sets may overlap).
        curlys.sort_by_key(|c| c.0);
        curlys.dedup_by_key(|c| c.0);

        let mut consumed = node.end_byte();
        if let Some((start, end)) = curlys.get(target_idx).copied() {
            let inner_src = self
                .src
                .get(start + 1..end.saturating_sub(1))
                .unwrap_or("")
                .to_string();
            // A box is text, and a formula in it has its own dollars.
            let formula = without_comments(&inner_src);
            let formula = formula.trim();
            let formula = formula.strip_prefix('$').and_then(|f| f.strip_suffix('$'));
            let dollars = |t: &str| t.replace("\\$", "").contains('$');
            match formula {
                Some(formula) if !dollars(formula) => {
                    let rendered = self.render_in_sub_emitter(formula, true, true);
                    self.push_math_group(rendered.trim());
                }
                _ if dollars(&inner_src) => self.emit_math_text_mode(&inner_src),
                _ => {
                    let rendered = self.render_in_sub_emitter(&inner_src, true, true);
                    self.out.push_str(rendered.trim());
                }
            }
        }
        if let Some((_, last_end)) = curlys.last().copied() {
            consumed = consumed.max(last_end);
        }
        if consumed > node.end_byte() {
            self.skip_until = self.skip_until.max(consumed);
        }
        consumed
    }

    // ─── Math layout & structures ─────────────────────────────────────────────

    pub(in crate::emit) fn emit_math_extensible_arrow(
        &mut self,
        node: Node<'_>,
        name: &str,
    ) -> usize {
        // Map command name → Typst arrow base symbol. The `x` family
        // is the "extensible" form (auto-stretched in LaTeX); Typst's
        // base arrow already auto-stretches when annotated, so we
        // just emit the base.
        let arrow = match name {
            "\\xrightarrow" => "arrow.r",
            "\\xleftarrow" => "arrow.l",
            "\\xLeftarrow" => "arrow.l.double",
            "\\xRightarrow" => "arrow.r.double",
            "\\xLeftrightarrow" => "arrow.l.r.double",
            "\\xleftrightarrow" => "arrow.l.r",
            "\\xmapsto" => "arrow.r.bar",
            "\\xhookleftarrow" => "arrow.l.hook",
            "\\xhookrightarrow" => "arrow.r.hook",
            "\\xtwoheadleftarrow" => "arrow.l.twohead",
            "\\xtwoheadrightarrow" => "arrow.r.twohead",
            "\\xleftharpoondown" => "harpoon.lb",
            "\\xleftharpoonup" => "harpoon.lt",
            "\\xrightharpoondown" => "harpoon.rb",
            "\\xrightharpoonup" => "harpoon.rt",
            _ => "arrow.r",
        };
        // Collect optional [below] and the mandatory {above}. They can
        // be AST children OR siblings depending on tree-sitter's parse
        // — `\xrightarrow{f}` typically has the `{f}` as a child of
        // the generic_command, while `\xrightarrow[g]{f}` sometimes
        // ends up with both as siblings of a bare `command_name`. Try
        // children first, then peek raw source.
        let mut cursor = node.walk();
        let mut below: Option<String> = None;
        let mut above: Option<String> = None;
        for child in node.children(&mut cursor) {
            match child.kind() {
                "brack_group" if below.is_none() => {
                    let inner_start = child.start_byte() + 1;
                    let inner_end = child.end_byte().saturating_sub(1);
                    below = Some(
                        self.src
                            .get(inner_start..inner_end)
                            .unwrap_or("")
                            .to_string(),
                    );
                }
                "curly_group" if above.is_none() => {
                    let inner_start = child.start_byte() + 1;
                    let inner_end = child.end_byte().saturating_sub(1);
                    above = Some(
                        self.src
                            .get(inner_start..inner_end)
                            .unwrap_or("")
                            .to_string(),
                    );
                }
                _ => {}
            }
        }
        // Source-byte fallback: scan after node.end_byte() for
        // `[below]` and `{above}` we missed as AST siblings.
        let mut consumed_end = node.end_byte();
        let bytes = self.src.as_bytes();
        let mut cursor_bytes = consumed_end;
        // Skip whitespace.
        while cursor_bytes < bytes.len() && bytes[cursor_bytes].is_ascii_whitespace() {
            cursor_bytes += 1;
        }
        // Optional `[below]`.
        if below.is_none() && cursor_bytes < bytes.len() && bytes[cursor_bytes] == b'[' {
            let inner_start = cursor_bytes + 1;
            let mut j = inner_start;
            let mut depth = 0i32;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' if j + 1 < bytes.len() => {
                        j += 2;
                        continue;
                    }
                    b'{' => depth += 1,
                    b'}' => depth -= 1,
                    b']' if depth == 0 => break,
                    _ => {}
                }
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b']' {
                below = Some(self.src[inner_start..j].to_string());
                cursor_bytes = j + 1;
                consumed_end = cursor_bytes;
                while cursor_bytes < bytes.len() && bytes[cursor_bytes].is_ascii_whitespace() {
                    cursor_bytes += 1;
                }
            }
        }
        // Mandatory `{above}`.
        if above.is_none() && cursor_bytes < bytes.len() && bytes[cursor_bytes] == b'{' {
            let inner_start = cursor_bytes + 1;
            let mut j = inner_start;
            let mut depth = 1i32;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' if j + 1 < bytes.len() => {
                        j += 2;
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
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'}' {
                above = Some(self.src[inner_start..j].to_string());
                consumed_end = j + 1;
            }
        }
        self.ensure_math_letter_boundary(arrow);
        self.out.push_str(arrow);
        // Render labels in math context so contained symbols translate.
        if let Some(a) = above {
            let rendered = self.render_in_sub_emitter(&a, true, true);
            let _ = write!(self.out, "^({})", rendered.trim());
        }
        if let Some(b) = below {
            let rendered = self.render_in_sub_emitter(&b, true, true);
            let _ = write!(self.out, "_({})", rendered.trim());
        }
        // Mark source-byte-consumed labels as already-emitted so the
        // AST walker doesn't re-emit them as raw text.
        if consumed_end > node.end_byte() {
            self.skip_until = self.skip_until.max(consumed_end);
        }
        consumed_end
    }

    /// `\phantom{X}` / `\hphantom{X}` / `\vphantom{X}` → `(#hide[$X$])`.
    /// `hide` is a content function so it needs the `#` escape inside math, and
    /// the argument must be a math content block `[$...$]`. The whole call is
    /// wrapped in parens to make it self-delimiting: a literal `[...]` that
    /// immediately follows the phantom (e.g. `\phantom{0}[\text{3.3}]` in a
    /// subscript, corpus 2605.31561) would otherwise be parsed by Typst as a
    /// chained second content argument to `hide` → "unexpected argument".
    /// `(group)[...]` is plain juxtaposition in math and parses cleanly.
    pub(in crate::emit) fn emit_math_phantom(&mut self, node: Node<'_>) -> usize {
        if let Some(arg) = first_curly_group(node) {
            let inner = self.render_math_group(arg);
            let _ = write!(self.out, "(#hide[${}$])", inner.trim());
            return node.end_byte();
        }
        node.end_byte()
    }

    /// Wrap the first curly_group argument in a Typst math function call:
    /// `\mathbf{X}` → `bold(X)`. Recursively renders the inner content in
    /// math mode so nested commands are translated.
    pub(in crate::emit) fn emit_math_wrap(
        &mut self,
        node: Node<'_>,
        left: &str,
        right: &str,
    ) -> usize {
        if let Some(arg) = first_curly_group(node) {
            let inner = self.render_math_group(arg);
            let inner_trimmed = inner.trim();
            self.ensure_math_letter_boundary(left);
            // A word in a font is one word, and upright.
            let word = self.src[arg.start_byte() + 1..arg.end_byte() - 1].trim();
            let command =
                crate::emit::command_name_of(&self.src[node.start_byte()..arg.start_byte()]);
            if matches!(&*command, "\\mathsf" | "\\mathbf" | "\\mathtt")
                && word.len() > 1
                && word.chars().all(|c| c.is_ascii_alphanumeric())
                && word.starts_with(|c: char| c.is_ascii_alphabetic())
            {
                let _ = write!(self.out, "{left}\"{word}\"{right}");
                return node.end_byte();
            }
            // In Typst math `func(a,b)` passes two arguments.
            self.out.push_str(left);
            self.out.push_str(&wrapper_argument(inner_trimmed));
            self.out.push_str(right);
            return node.end_byte();
        }
        // Brace-less form — LaTeX permits `\hat x`, `\mathcal A`,
        // `\bar\alpha` etc. The argument is the next non-whitespace
        // token in the source; tree-sitter parses it as a sibling of
        // this command, not a child. Consume it via the shared
        // `consume_braceless_arg` helper, then route per variant:
        // commands lookup_math_symbol → user macros → raw; groups go
        // through a math sub-emitter; chars pass through.
        let (parsed_arg, arg_end) = match consume_braceless_arg(self.src, node.end_byte()) {
            Some(pair) => pair,
            None => {
                self.warn_ambiguous_math(node, "missing argument");
                return node.end_byte();
            }
        };
        let arg_render = self.render_braceless_math_arg(parsed_arg);
        self.ensure_math_letter_boundary(left);
        self.out.push_str(left);
        self.out.push_str(&wrapper_argument(arg_render.trim()));
        self.out.push_str(right);
        // Mark the consumed argument range as already-emitted.
        self.skip_until = self.skip_until.max(arg_end);
        arg_end
    }

    /// `\binom{n}{k}` → `binom(n, k)`. Also accepts brace-less
    /// `\binom n k` by consuming up to two trailing tokens.
    pub(in crate::emit) fn emit_math_binom(&mut self, node: Node<'_>) -> usize {
        let mut cursor = node.walk();
        let groups: Vec<Node<'_>> = node
            .children(&mut cursor)
            .filter(|c| c.kind() == "curly_group")
            .collect();
        let mut rendered: Vec<String> = groups.iter().map(|g| self.render_math_group(*g)).collect();
        let mut consumed_end = node.end_byte();
        while rendered.len() < 2 {
            match try_consume_math_arg(self.src, consumed_end) {
                Some((arg, end)) => {
                    rendered.push(self.render_braceless_math_arg(arg));
                    consumed_end = end;
                }
                None => break,
            }
        }
        if rendered.len() < 2 {
            self.warn_ambiguous_math(node, "\\binom (missing args)");
            return node.end_byte();
        }
        if consumed_end > node.end_byte() {
            self.skip_until = self.skip_until.max(consumed_end);
        }
        self.ensure_math_letter_boundary("binom(");
        let _ = write!(
            self.out,
            "binom({}, {})",
            wrapper_argument(rendered[0].trim()),
            wrapper_argument(rendered[1].trim())
        );
        consumed_end
    }

    /// The overset family: `\overset{script}{base}` / `\stackrel{script}{rel}` /
    /// `\accentset{accent}{base}` (top-set, `bottom=false`) and
    /// `\underset{script}{base}` (`bottom=true`). LaTeX puts the FIRST arg above
    /// (or below) the SECOND. Typst: `attach(base, t|b: script)`. Same two-arg
    /// extraction as `\binom` (braced or braceless).
    pub(in crate::emit) fn emit_math_attach(&mut self, node: Node<'_>, bottom: bool) -> usize {
        let mut cursor = node.walk();
        let groups: Vec<Node<'_>> = node
            .children(&mut cursor)
            .filter(|c| c.kind() == "curly_group")
            .collect();
        let mut rendered: Vec<String> = groups.iter().map(|g| self.render_math_group(*g)).collect();
        let mut consumed_end = node.end_byte();
        while rendered.len() < 2 {
            match try_consume_math_arg(self.src, consumed_end) {
                Some((arg, end)) => {
                    rendered.push(self.render_braceless_math_arg(arg));
                    consumed_end = end;
                }
                None => break,
            }
        }
        if rendered.len() < 2 {
            self.warn_ambiguous_math(node, "\\overset-family (missing args)");
            return node.end_byte();
        }
        if consumed_end > node.end_byte() {
            self.skip_until = self.skip_until.max(consumed_end);
        }
        let script = rendered[0].trim();
        let base = rendered[1].trim();
        let mark = if bottom { "b" } else { "t" };
        self.ensure_math_letter_boundary("attach(");
        // Typst `attach(base, t|b: script)` takes the script as ONE argument; a
        // top-level comma in the over-text (e.g. `\overset{x_0, x_1}{=}`,
        // corpus 2605.31063) would be read as a stray SECOND positional argument
        // → `error: unexpected argument`. A top-level `;` is the same failure
        // class (also an arg-list separator). Wrap such a script in `#box[$ … $]`,
        // which contains the breaking token yet adds NO visible delimiters and
        // renders the over-text as proper inline math. Scripts with neither token
        // keep the bare form so the common `\overset{x}{=}` case is byte-identical.
        if script.contains(',') || script.contains(';') {
            let _ = write!(self.out, "attach({base}, {mark}: #box[${script}$])");
        } else {
            let _ = write!(self.out, "attach({base}, {mark}: {script})");
        }
        consumed_end
    }

    /// Subscript/superscript: emit the marker, then the argument. Single-char
    /// args go through unwrapped; multi-char args wrap in parens.
    pub(in crate::emit) fn emit_subscript(&mut self, node: Node<'_>, marker: &str) -> usize {
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        // Typst requires a base before `_` or `^`. If the previous character in
        // our output is whitespace or the opening math delimiter, the original
        // LaTeX had a bare attachment (e.g. `${}^{a}$` for a floating footnote
        // marker); prepend an empty string base so Typst accepts it.
        if needs_empty_base(&self.out) {
            self.out.push_str("\"\"");
        }
        self.scripts_beside_relation();
        let arg = children.iter().find(|c| !matches!(c.kind(), "_" | "^"));
        self.out.push_str(marker);
        // `x^\frac{1}{k}`: the script ends with the command, its arguments follow.
        let word = arg.filter(|arg| self.src[arg.start_byte()..].starts_with('\\'));
        let takes_more = word.is_some_and(|arg| {
            let name = crate::front::command(self.src, arg.start_byte());
            let name = name.trim_start_matches(['d', 't']);
            matches!(name, "frac" | "cfrac" | "sqrt" | "binom")
        });
        if takes_more
            && self.src[node.end_byte()..]
                .trim_start()
                .starts_with(['{', '['])
        {
            let at = arg.map_or(node.end_byte(), |arg| arg.start_byte());
            if let Some((script, end)) = self.math_argument(at) {
                let _ = write!(self.out, "({script})");
                return end;
            }
        }
        if let Some(arg) = arg {
            if arg.kind() == "curly_group" {
                let inner = self.render_math_group(*arg);
                let _ = write!(self.out, "({})", inner.trim());
            } else {
                // Render the arg into a scratch buffer so we can decide
                // whether to wrap. Typst parses `_cal(T)` as `_c · al(T)`
                // (the `c` is the subscript, the rest is a separate
                // expression); we need `_(cal(T))` to keep the whole
                // wrap as the subscript group. Wrap whenever the
                // rendered text would otherwise parse as more than a
                // single token.
                let was = std::mem::replace(&mut self.only_arguments, true);
                let rendered = self.with_sub_buffer(|emitter| {
                    let _ = emitter.emit_node(*arg);
                });
                self.only_arguments = was;
                let trimmed = rendered.trim();
                if needs_subscript_parens(trimmed) {
                    let _ = write!(self.out, "({})", trimmed);
                } else {
                    self.out.push_str(trimmed);
                    // Bug #33: a bare-letter subscript (`_h`) followed
                    // by a letter token (`j` in `\{g_hj\}`) fuses into
                    // `hj` because Typst greedily consumes alphanumeric
                    // chars after `_`. Drop a MATH_WORD_BOUNDARY
                    // sentinel so `collapse_math_spaces` inserts a
                    // separator when the next token is letter/digit.
                    if boundary::needs_trailing_sentinel(trimmed, false) {
                        self.out.push(MATH_WORD_BOUNDARY);
                    }
                }
                if arg.kind() == "generic_command" {
                    return self.emit_surplus_groups(*arg, node.end_byte());
                }
            }
        }
        node.end_byte()
    }

    /// LaTeX sets the scripts of a relation beside it, Typst above and below.
    fn scripts_beside_relation(&mut self) {
        let out = self.out.trim_end_matches(MATH_WORD_BOUNDARY);
        let of_name = |c: char| c.is_ascii_alphabetic() || c == '.';
        let name = out.trim_end_matches(of_name).len();
        let sign = out.trim_end_matches(['=', '<', '>', ':', '!']).len();
        let start = match (&out[name..], &out[sign..]) {
            (word, _) if is_relation_name(word) => name,
            (_, "=" | "<" | ">" | "<=" | ">=" | "!=" | ":=" | "<<" | ">>" | "==>" | "<==>") => sign,
            _ => return,
        };
        let relation = out[start..].to_string();
        self.out.truncate(start);
        self.ensure_math_letter_boundary("scripts(");
        let _ = write!(self.out, "scripts({relation})");
    }

    /// Writes what was in `{…}`. A sign alone in braces loses the space that
    /// LaTeX and Typst set around it, as in `x{=}y`.
    pub(in crate::emit) fn push_math_group(&mut self, inner: &str) {
        let sign = inner.trim_end_matches(MATH_WORD_BOUNDARY).trim();
        let is_name = !sign.is_empty() && sign.chars().all(|c| c.is_ascii_alphabetic() || c == '.');
        let is_sign = is_name && (is_relation_name(sign) || is_operator_name(sign))
            || matches!(
                sign,
                "=" | "<" | ">" | "<=" | ">=" | "!=" | ":=" | "+" | "-" | "*" | "!" | ":" | "|"
            );
        if sign == "," && !self.for_export {
            self.out.push_str("\",\"");
        } else if is_sign || sign == "," {
            let sign = if sign == "," { "\",\"" } else { sign };
            if !self.out.ends_with([' ', '(', '[']) {
                self.out.push(' ');
            }
            let _ = write!(self.out, "class(\"normal\", {sign}){MATH_WORD_BOUNDARY}");
        } else {
            let touches = |c: char| c.is_alphanumeric() || matches!(c, '.' | '"' | ')' | ']');
            if self
                .out
                .ends_with(|c| touches(c) || c == MATH_WORD_BOUNDARY)
                && inner.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '(' | '[' | '.'))
            {
                self.out.push(' ');
            }
            self.out.push_str(inner);
            if inner.ends_with(touches) && !inner.ends_with('"') {
                self.out.push(MATH_WORD_BOUNDARY);
            }
        }
    }

    /// Render the inside of a math `{ ... }` group into a fresh sub-string,
    /// preserving math mode.
    pub(in crate::emit) fn render_math_group(&mut self, group: Node<'_>) -> String {
        let mut cursor = group.walk();
        let children: Vec<Node<'_>> = group.children(&mut cursor).collect();
        let start_skip = usize::from(matches!(
            children.first().map(|n| n.kind()),
            Some("{") | Some("[")
        ));
        let end_skip = usize::from(matches!(
            children.last().map(|n| n.kind()),
            Some("}") | Some("]")
        ));
        let inner_len = children.len().saturating_sub(start_skip + end_skip);
        if inner_len == 0 {
            return String::new();
        }
        let inner = &children[start_skip..start_skip + inner_len];
        self.with_sub_buffer(|emitter| {
            let was = emitter.in_math;
            emitter.in_math = true;
            emitter.emit_math_node_slice(inner);
            emitter.in_math = was;
        })
    }

    /// `\begin{pmatrix} a & b \\ c & d \end{pmatrix}` → `mat(a, b; c, d)`.
    pub(in crate::emit) fn emit_matrix_env(&mut self, node: Node<'_>, env: Option<&str>) -> usize {
        let was = self.in_math;
        self.in_math = true;
        // Collect body source bytes between begin and end, then parse cells.
        let mut cursor = node.walk();
        let body: Vec<Node<'_>> = node
            .children(&mut cursor)
            .filter(|c| !matches!(c.kind(), "begin" | "end"))
            .collect();
        // Render the body, then split on `\\` for rows, then `&` within rows.
        let body_str = if body.is_empty() {
            String::new()
        } else {
            self.with_sub_buffer(|emitter| {
                let mut last = body[0].start_byte();
                for child in &body {
                    let cs = child.start_byte();
                    emitter.safe_copy(last, cs);
                    last = emitter.emit_node(*child);
                }
                let end = body.last().unwrap().end_byte();
                emitter.safe_copy(last, end);
            })
        };

        // Split on the `\` token that our math-mode `\\` emitter writes.
        // Pre-Bug #20 it was always ` \` (leading space); the Bug #20
        // fix appends `\n` so the format is `\\n`. Sources with no
        // space before `\\` (common in `\begin{smallmatrix}...\\...`)
        // are not caught by the pre-fix splitter. Use a manual scan
        // that finds the row-break char unambiguously.
        let rows: Vec<&str> = split_math_rows(&body_str);
        let rendered: Vec<String> = rows
            .into_iter()
            .map(|row| {
                row.split('&')
                    .map(|cell| protect_top_level_commas(cell.trim()))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .collect();
        let brackets = match env {
            Some("bmatrix") => "delim: \"[\", ",
            Some("Bmatrix") => "delim: \"{\", ",
            Some("vmatrix") => "delim: \"|\", ",
            Some("Vmatrix") => "delim: \"\u{2016}\", ",
            Some("matrix" | "smallmatrix" | "array") => "delim: #none, ",
            _ => "",
        };
        // Bug #26: a preceding identifier letter (e.g. `Q\begin{pmatrix}`)
        // fuses with `mat(` into the undefined identifier `Qmat`. Insert
        // a space when the previous output ends in a letter — same shape
        // as `push_math_symbol` / `emit_math_wrap` guards.
        self.ensure_math_letter_boundary("mat(");
        let _ = write!(self.out, "mat({brackets}{})", rendered.join("; "));
        self.in_math = was;
        node.end_byte()
    }

    /// Resolve the `BOX_SENTINEL` markers left by `emit_math_environment`.
    ///
    /// A marked body is wrapped in `#box[$ … $]` only when BOTH hold:
    /// * the document actually imports equate (`used_equate`) — without the
    ///   line-mode show rule the box changes nothing and is pure risk; and
    /// * the final text is safe to box ([`Emitter::safe_to_box`]).
    ///
    /// Otherwise the markers are simply removed, leaving exactly the output this
    /// document had before. Runs after the typography passes so it sees the text
    /// Typst will actually parse.
    pub(in crate::emit) fn apply_deferred_equation_boxes(&mut self) {
        if !self.out.contains(BOX_SENTINEL) {
            return;
        }
        // If ANY candidate body can't be boxed, equate must not be enabled for
        // this document at all. Leaving that one body unboxed under a global
        // line-mode rule would give it one number PER LINE — the very drift this
        // work removes — so the safe fallback is the document's previous
        // behaviour, not a partial application. (Review finding: the earlier
        // comment claimed unboxed meant "per-block numbering"; it does not.)
        let mut boxed = self.equate_active;
        if boxed {
            let mut rest = self.out.as_str();
            while let Some(open) = rest.find(BOX_SENTINEL) {
                let after = &rest[open + BOX_SENTINEL.len_utf8()..];
                let Some(close) = after.find(BOX_SENTINEL) else { break };
                if !Self::safe_to_box(&after[..close]) {
                    boxed = false;
                    break;
                }
                rest = &after[close + BOX_SENTINEL.len_utf8()..];
            }
            if !boxed {
                // Drop the import+show rule we already prepended.
                if let Some(at) = self.out.find(crate::emit::EQUATE_PREAMBLE) {
                    self.out
                        .replace_range(at..at + crate::emit::EQUATE_PREAMBLE.len(), "");
                }
                self.equate_active = false;
            }
        }
        let mut out = String::with_capacity(self.out.len());
        let mut rest = self.out.as_str();
        while let Some(open) = rest.find(BOX_SENTINEL) {
            let (before, after_open) = rest.split_at(open);
            out.push_str(before);
            let after_open = &after_open[BOX_SENTINEL.len_utf8()..];
            let Some(close) = after_open.find(BOX_SENTINEL) else {
                // Unpaired marker (shouldn't happen) — drop it and stop, rather
                // than leaking a control char into the output.
                out.push_str(after_open);
                self.out = out;
                return;
            };
            let body = &after_open[..close];
            if boxed {
                let _ = write!(out, "#box[$ {} $]", body.trim());
            } else {
                out.push_str(body);
            }
            rest = &after_open[close + BOX_SENTINEL.len_utf8()..];
        }
        out.push_str(rest);
        self.out = out;
    }

    /// Whether a math body can safely be wrapped in `#box[$ … $]`.
    ///
    /// Checked at finish() time on the FINAL text — see the emit site.
    ///
    /// A `"` opens a Typst string in math. An ODD number of them leaves one
    /// unterminated, which inside a bare `$ … $` merely renders oddly (it runs
    /// on until some later quote) but inside a content block swallows the `]`
    /// that closes the box → `unclosed delimiter`. Three corpus papers
    /// (2605.22724, 2605.31306, 2605.31440) emit exactly that, caught by the
    /// acceptance gate.
    ///
    /// The unbalanced quote is a pre-existing emitter defect — it is wrong in
    /// bare math too — so this only declines to box such a body rather than
    /// pretending to fix it. The cost is narrow: that one block keeps per-block
    /// numbering under equate (i.e. today's behaviour) instead of the correct
    /// single number, and it still compiles.
    pub(in crate::emit) fn safe_to_box(body: &str) -> bool {
        let mut quotes = 0usize;
        let mut chars = body.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => quotes += 1,
                _ => {}
            }
        }
        quotes % 2 == 0
    }

    /// `\begin{cases} ... \end{cases}` → `cases(...)`. Each LaTeX row maps
    /// to one Typst cases argument. Rows are separated in the source by
    /// `\\`, and inside each row the value and condition are separated by
    /// `&` (e.g. `value & condition \\`) — which Typst's `cases()` accepts
    /// natively as a column separator, so it is kept rather than flattened.
    ///
    /// A comma inside a row (`\max\{a, 0\}`) would otherwise be read as a
    /// `cases()` argument separator. That used to be prevented by wrapping the
    /// row in `[...]`, but in MATH mode those are literal bracket glyphs, so
    /// every row rendered visibly bracketed. Rows are now escaped and then
    /// comma-protected — see [`protect_top_level_commas`].
    pub(in crate::emit) fn emit_cases_env(&mut self, node: Node<'_>) -> usize {
        let was = self.in_math;
        self.in_math = true;
        let mut cursor = node.walk();
        let body: Vec<Node<'_>> = node
            .children(&mut cursor)
            .filter(|c| !matches!(c.kind(), "begin" | "end"))
            .collect();
        let body_str = if body.is_empty() {
            String::new()
        } else {
            self.with_sub_buffer(|emitter| {
                let mut last = body[0].start_byte();
                for child in &body {
                    let cs = child.start_byte();
                    emitter.safe_copy(last, cs);
                    last = emitter.emit_node(*child);
                }
                let end = body.last().unwrap().end_byte();
                emitter.safe_copy(last, end);
            })
        };
        // Row break in LaTeX cases is `\\`. The render walker emitted
        // that as `\` (with optional leading space / trailing newline).
        // Use the same scan helper as the matrix emitter so the row
        // break is found regardless of whether the source had a space
        // before the `\\` (Bug #31 driver).
        let rows: Vec<String> = split_math_rows(&body_str)
            .into_iter()
            .map(|r| {
                let r = r.trim();
                // Inside a row, `&` separates value from condition. Typst's
                // `cases()` supports `&` as a column separator natively, so
                // keep it — flattening it to `quad` (as this did before)
                // throws away the value/condition alignment LaTeX gives.
                //
                // Internal commas still must not be read as `cases()`
                // argument separators. That used to be handled by wrapping
                // the row in `[...]`, but in MATH mode those are literal
                // bracket glyphs, so every row rendered visibly bracketed
                // (dogfood find on 2605.22728; 22 corpus papers). Quote the
                // top-level commas instead — same idiom as `;` in
                // `escape_paren_semicolons` — and emit the row bare.
                //
                // ESCAPE FIRST, THEN PROTECT. `escape_unbalanced_math_brackets`
                // turns an unmatched `[`/`)` into a literal `\[`/`\)`, which no
                // longer scopes in Typst — so the comma protector has to run on
                // the ALREADY-escaped text or its idea of "nested" diverges from
                // Typst's. (Escaping also neutralises stray closers before they
                // can perturb the depth counter.) Doing it the other way round
                // split `x in [0,1)` across two rows.
                let row = escape_unbalanced_math_brackets(r);
                protect_top_level_commas(&row)
            })
            .filter(|r| !r.trim().is_empty())
            .collect();
        // Letter-boundary guard so a preceding identifier doesn't fuse
        // with the leading `c` of `cases(` (same shape as Bug #26 for
        // `mat(`).
        self.ensure_math_letter_boundary("cases(");
        let _ = write!(self.out, "cases({})", rows.join(", "));
        self.in_math = was;
        node.end_byte()
    }

    /// `\begin{array}{cols} ... \end{array}` when nested inside a math
    /// container (the only reasonable Typst rendering for math-mode
    /// arrays). The dispatcher routes here when `self.in_math == true`;
    /// the text-mode `array` case still goes through `emit_tabular`.
    ///
    /// LaTeX `array` envs differ from `cases` only in the column
    /// specifier — `cases` is implicitly `{ll}`, array exposes it.
    /// For two-column arrays (the common piecewise form) the output
    /// is identical to `cases`. For wider arrays we collapse all
    /// cells with `quad` and let cases render them as one stacked
    /// expression per row.
    pub(in crate::emit) fn emit_array_in_math(&mut self, node: Node<'_>) -> usize {
        // Only `\left\{` makes a distinction of cases of it.
        let before = self.src[..node.start_byte()].trim_end();
        let cases = before.ends_with("\\{") || before.ends_with("\\lbrace");
        // Skip the column-spec curly_group (the first one); body
        // children are the rest.
        let mut cursor = node.walk();
        let body: Vec<Node<'_>> = node
            .children(&mut cursor)
            .filter(|c| !matches!(c.kind(), "begin" | "end" | "curly_group"))
            .collect();
        let was = std::mem::replace(&mut self.in_array, !cases);
        let body_str = if body.is_empty() {
            String::new()
        } else {
            self.with_sub_buffer(|emitter| {
                let mut last = body[0].start_byte();
                for child in &body {
                    let cs = child.start_byte();
                    emitter.safe_copy(last, cs);
                    last = emitter.emit_node(*child);
                }
                let end = body.last().unwrap().end_byte();
                emitter.safe_copy(last, end);
            })
        };
        self.in_array = was;
        if !cases {
            let mut across = Vec::new();
            let mut bodies = Vec::new();
            for row in split_math_rows(&body_str) {
                let mut row = row.trim();
                while let Some(rest) = row.strip_prefix("\"hline\"") {
                    across.push(bodies.len());
                    row = rest.trim_start();
                }
                if !row.is_empty() {
                    bodies.push(row.to_string());
                }
            }
            let rows: Vec<String> = bodies
                .iter()
                .map(|row| {
                    let cells = row.split('&').map(|cell| {
                        protect_top_level_commas(&escape_unbalanced_math_brackets(cell.trim()))
                    });
                    cells.collect::<Vec<_>>().join(", ")
                })
                .collect();
            self.ensure_math_letter_boundary("mat(");
            let mut cursor = node.walk();
            let spec = node
                .children(&mut cursor)
                .find(|c| c.kind() == "curly_group")
                .map_or("", |c| self.curly_group_inner_trimmed(c));
            let rules = [("hline", across), ("vline", column_rules(spec))]
                .iter()
                .filter(|(_, at)| !at.is_empty())
                .map(|(name, at)| {
                    let at: String = at.iter().map(|i| format!("{i}, ")).collect();
                    format!("{name}: ({})", at.trim_end())
                })
                .collect::<Vec<_>>()
                .join(", ");
            let rules = if rules.is_empty() || rows.is_empty() {
                String::new()
            } else {
                format!("augment: #({rules}), ")
            };
            let _ = write!(self.out, "mat(delim: #none, {rules}{})", rows.join("; "));
            return node.end_byte();
        }
        // The brace in front is that of `cases`.
        let brace = self.out.trim_end().strip_suffix("\\{").map(str::len);
        if let Some(brace) = brace {
            self.out.truncate(brace);
        }
        self.ensure_math_letter_boundary("cases(");
        // Rows are split on the rendered row-break (`\` from the
        // emit_math_command `\\` handler) — same as emit_cases_env.
        // Use the manual scan via `split_math_rows`.
        let rows: Vec<String> = split_math_rows(&body_str)
            .into_iter()
            .map(|r| {
                let r = r.trim();
                // Identical treatment to `emit_cases_env` — this is the OTHER
                // common piecewise idiom (`\left\{\begin{array}{ll}…`), and it
                // had the same literal-bracket defect: keep `&` as Typst's
                // column separator, escape unbalanced brackets, then quote the
                // top-level commas instead of wrapping the row in `[...]`
                // (which renders as visible brackets in math mode).
                let row = escape_unbalanced_math_brackets(r);
                protect_top_level_commas(&row)
            })
            .filter(|r| !r.trim().is_empty())
            .collect();
        let _ = write!(self.out, "cases({})", rows.join(", "));
        node.end_byte()
    }
}

/// What may stand between the parentheses of a call: a comma would begin the
/// next argument, and a bracket without its partner would end the call or take
/// its name for letters.
fn wrapper_argument(text: &str) -> String {
    escape_top_level_commas(&escape_unbalanced_math_brackets(text))
}

/// The crossed out form of a relation, where Typst has one.
fn negated(symbol: &str) -> Option<String> {
    let name = match symbol {
        "=" => "eq",
        "<" => "lt",
        ">" => "gt",
        "<=" => "lt.eq",
        ">=" => "gt.eq",
        "|" => "divides",
        "||" => "parallel",
        "tilde.op" => "tilde",
        other => other,
    };
    let has_one = matches!(
        name,
        "in" | "in.rev"
            | "subset"
            | "supset"
            | "subset.eq"
            | "supset.eq"
            | "eq"
            | "lt"
            | "gt"
            | "lt.eq"
            | "gt.eq"
            | "equiv"
            | "tilde"
            | "tilde.eq"
            | "tilde.equiv"
            | "approx"
            | "prec"
            | "succ"
            | "prec.eq"
            | "succ.eq"
            | "parallel"
            | "exists"
            | "divides"
            | "arrow.r"
            | "arrow.l"
            | "arrow.l.r"
            | "arrow.r.double"
            | "arrow.l.double"
            | "arrow.l.r.double"
            | "tack.r"
            | "forces"
            | "asymp"
    );
    has_one.then(|| format!("{name}.not"))
}

/// Behind how many columns `{c|c}` draws a rule.
fn column_rules(spec: &str) -> Vec<usize> {
    let (mut depth, mut columns, mut rules) = (0, 0, Vec::new());
    for c in spec.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ if depth > 0 => {}
            '|' => rules.push(columns),
            c if c.is_ascii_alphabetic() => columns += 1,
            _ => {}
        }
    }
    rules.dedup();
    rules
}

/// Unwrap a redundant upright-text wrapper around an `\operatorname` argument.
/// `\mathrm{argmin}` / `\text{argmin}` / `\mbox{argmin}` → `argmin`. `op(...)`
/// already renders upright, so the wrapper is redundant and, quoted verbatim,
/// would render as the literal `\mathrm{argmin}`. Only unwraps when the *entire*
/// argument is one wrapper (so `\mathrm{a}+b` is left untouched); loops to peel a
/// nested wrapper (`\mathrm{\text{x}}`). Anything else is returned unchanged.
fn unwrap_upright_wrapper(mut s: &str) -> &str {
    const WRAPPERS: &[&str] = &[
        "\\mathrm{",
        "\\text{",
        "\\mbox{",
        "\\textrm{",
        "\\textnormal{",
        "\\mathnormal{",
    ];
    'outer: loop {
        for w in WRAPPERS {
            if let Some(rest) = s.strip_prefix(w) {
                let bytes = rest.as_bytes();
                let mut depth = 1usize;
                let mut i = 0;
                while i < bytes.len() {
                    match bytes[i] {
                        b'\\' => i += 1, // skip the escaped byte
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
                // The wrapper covers the whole argument iff its closing brace is
                // the final character.
                if depth == 0 && i == bytes.len() - 1 {
                    s = rest[..i].trim();
                    continue 'outer;
                }
            }
        }
        return s;
    }
}

#[cfg(test)]
mod sanitize_text_tests {
    use crate::emit::Emitter;

    #[test]
    fn spacers_become_spaces() {
        assert_eq!(Emitter::sanitize_math_text(r"a.e.\ in"), "a.e. in");
        assert_eq!(Emitter::sanitize_math_text(r"a\,b"), "a b");
        assert_eq!(Emitter::sanitize_math_text(r"a\quad b"), "a b");
        // A line break inside \text degrades to a space — far better than the
        // two literal backslashes it used to render.
        assert_eq!(Emitter::sanitize_math_text(r"a\\b"), "a b");
    }

    #[test]
    fn negative_spacers_separate_nothing() {
        assert_eq!(Emitter::sanitize_math_text(r"a\!b"), "ab");
        assert_eq!(Emitter::sanitize_math_text(r"a\negthinspace b"), "ab");
    }

    #[test]
    fn edge_space_is_kept_but_collapsed() {
        assert_eq!(Emitter::sanitize_math_text("  a.e.  in  "), " a.e. in ");
        assert_eq!(Emitter::sanitize_math_text("plain"), "plain");
    }

}

/// Stands for the `/` of a `\frac` until the paper is finished, see
/// [`with_plain_slashes`].
pub(crate) const FRACTION: char = '\u{E0F1}';

/// A `/` that the author typed is a sign and no fraction.
fn with_plain_slashes(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut quoted = false;
    let mut escaped = false;
    for c in body.chars() {
        if c == '/' && !quoted && !escaped {
            out.push('\\');
        }
        quoted ^= c == '"' && !escaped;
        escaped = c == '\\' && !escaped;
        out.push(c);
    }
    out
}

/// `a &= & b` of an `eqnarray` is `a &= b` in every other display.
fn with_one_point(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut points = 0;
    let mut quoted = false;
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if !quoted => {
                let next = chars.next();
                if next.is_none_or(char::is_whitespace) {
                    points = 0;
                }
                out.push(c);
                out.extend(next);
                continue;
            }
            '"' => quoted = !quoted,
            '&' if !quoted => {
                points += 1;
                if points == 2 {
                    continue;
                }
            }
            _ => {}
        }
        out.push(c);
    }
    out
}

/// The source without its `%` comments and their line ends.
fn without_comments(tex: &str) -> String {
    let mut out = String::with_capacity(tex.len());
    for line in tex.split_inclusive('\n') {
        let comment = line
            .match_indices('%')
            .find(|(at, _)| !line[..*at].ends_with('\\'));
        out.push_str(comment.map_or(line, |(at, _)| &line[..at]));
    }
    out
}

/// Typst names of relations, which LaTeX sets with their scripts beside them.
fn is_relation_name(name: &str) -> bool {
    let first = name.split('.').next().unwrap_or_default();
    matches!(
        first,
        "arrow"
            | "arrows"
            | "harpoon"
            | "harpoons"
            | "tack"
            | "approx"
            | "equiv"
            | "prec"
            | "succ"
            | "in"
            | "subset"
            | "supset"
            | "prop"
            | "divides"
            | "parallel"
            | "perp"
            | "models"
            | "tilde"
            | "lt"
            | "gt"
            | "eq"
            | "asymp"
            | "smile"
            | "frown"
            | "bowtie"
    ) && name != "tilde"
        || name == "colon.eq"
}

fn is_operator_name(name: &str) -> bool {
    let first = name.split('.').next().unwrap_or_default();
    matches!(
        first,
        "dot" | "times" | "plus" | "minus" | "ast" | "star" | "compose" | "div"
    ) && name != "dot"
        || matches!(name, "and" | "or" | "union" | "inter" | "without" | "slash")
}

/// The text of `\text{\textsc{pmh} and \emph{x}}` without its fonts, which a
/// string cannot have.
fn without_fonts(text: &str) -> String {
    const FONTS: [&str; 12] = [
        "textsc",
        "textrm",
        "textsf",
        "texttt",
        "textup",
        "textnormal",
        "textmd",
        "textsl",
        "textbf",
        "textit",
        "emph",
        "mbox",
    ];
    const SWITCHES: [&str; 14] = [
        "tiny",
        "scriptsize",
        "footnotesize",
        "small",
        "normalsize",
        "large",
        "scshape",
        "rmfamily",
        "sffamily",
        "ttfamily",
        "upshape",
        "itshape",
        "bfseries",
        "normalfont",
    ];
    let mut text = text.to_string();
    let mut at = 0;
    while let Some(found) = text[at..].find('\\') {
        let start = at + found;
        let name = crate::front::command(&text, start);
        let mut end = start + 1 + name.len();
        if SWITCHES.contains(&name) {
            crate::front::skip_space(&text, &mut end);
            text.replace_range(start..end, "");
            at = start;
        } else if let Some(arg) = FONTS
            .contains(&name)
            .then(|| crate::front::group(&text, &mut end))
            .flatten()
        {
            let arg = text[arg].to_string();
            text.replace_range(start..end, &arg);
            at = start;
        } else {
            at = end
                + text[end..]
                    .chars()
                    .next()
                    .filter(|_| name.is_empty())
                    .map_or(0, char::len_utf8);
        }
    }
    text
}
