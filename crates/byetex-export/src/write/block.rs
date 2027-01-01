//! Block-level printing.

use super::Writer;
use crate::ir::{Align, Block, Inline, Inlines, List};
use crate::journals::Citations;
use crate::lower::floats::{is_thing, is_typed_caption};

impl Writer<'_> {
    pub fn blocks(&mut self, blocks: &[Block]) -> String {
        let mut out = String::new();
        let runs = super::math::lettered_runs(blocks);
        // The class's own environment for the acknowledgements.
        let mut thanks: Option<(usize, &str)> = None;
        // Where the block before this one begins.
        let mut before = 0;
        for (i, block) in blocks.iter().enumerate() {
            if let Some((_, env)) = thanks.take_if(|(end, _)| *end == i) {
                out.truncate(out.trim_end().len());
                out.push_str(&format!("\n\\end{{{env}}}\n\n"));
            }
            if let Some(env) = self.thanks_env(block) {
                let ends = |b: &Block| {
                    matches!(
                        b,
                        Block::Heading { .. }
                            | Block::AppendixStart
                            | Block::Bibliography { .. }
                            | Block::References(_)
                    )
                };
                let len = blocks[i + 1..].iter().position(ends);
                let end = len.map_or(blocks.len(), |n| i + 1 + n);
                if end > i + 1 {
                    out.push_str(&format!("\\begin{{{env}}}\n"));
                    thanks = Some((end, env));
                    continue;
                }
            }
            if runs.iter().any(|r| r.0 == i) {
                while out.ends_with("\n\n") {
                    out.pop();
                }
                let whole = self.start_of_run(block);
                out.push_str(&format!("{whole}\\begin{{subequations}}\n"));
            }
            // An equation is a part of its paragraph; other things are not.
            if out.ends_with('\n') && !out.ends_with("\n\n") && !matches!(block, Block::Par(_)) {
                out.push('\n');
            }
            self.series.lettered = runs.iter().any(|r| (r.0..=r.1).contains(&i));
            let start = out.len();
            self.block(block, &mut out);
            let last = i.checked_sub(1).and_then(|i| blocks.get(i));
            if let Some(last) = last.filter(|_| !self.in_box && !self.in_table) {
                let typed_above = is_typed_caption(last) && is_thing(block);
                let owned = i > 1 && is_typed_caption(&blocks[i - 2]);
                let typed_below = is_thing(last) && is_typed_caption(block) && !owned;
                if typed_above || typed_below {
                    self.keep_together(before, start, &mut out);
                }
            }
            before = start;
            if runs.iter().any(|r| r.1 == i) {
                let gap = out.ends_with("\n\n");
                out.truncate(out.trim_end().len());
                out.push_str("\n\\end{subequations}\n");
                if gap {
                    out.push('\n');
                }
            }
        }
        if let Some((_, env)) = thanks {
            out.truncate(out.trim_end().len());
            out.push_str(&format!("\n\\end{{{env}}}\n\n"));
        }
        out
    }

    /// No page ends between a block and the caption typed above or below it. The
    /// first of the two begins at `from`, the other at `start`.
    fn keep_together(&mut self, from: usize, start: usize, out: &mut String) {
        if out[start..].contains("\\begin{longtable}") {
            let room = self.room_for_head();
            out.insert_str(from, room);
            return;
        }
        let second = self.no_page_at("begin", &out[start..]);
        let first = self.no_page_at("end", &out[from..start]);
        out.truncate(from);
        out.push_str(&first);
        out.push_str(&second);
    }

    /// LaTeX likes to end a page before and after what is centred.
    fn no_page_at(&mut self, side: &str, text: &str) -> String {
        let centred = text.trim_start();
        if !centred.starts_with("\\begin{center}") && !centred.starts_with("{\\nobreakat") {
            return text.to_string();
        }
        self.define(
            "\\newcommand{\\nobreakat}[1]{\\csname @#1parpenalty\\endcsname=10000 } % no new page there",
        );
        format!("{{\\nobreakat{{{side}}}{}}}\n\n", centred.trim_end())
    }

    /// Goes to the next page unless a few lines still fit on this one.
    pub(super) fn room_for_head(&mut self) -> &'static str {
        self.define(
            "\\newcommand{\\roomfor}[1]{\\par\\begingroup\\dimen0=#1\\relax\n  \
             \\vskip0pt plus\\dimen0 \\penalty-100 \\vskip0pt plus-\\dimen0\n  \
             \\vskip\\dimen0 \\penalty9999 \\vskip-\\dimen0 \\vskip0pt \\endgroup}",
        );
        "\\roomfor{8\\baselineskip}\n"
    }

    /// The environment that stands for this heading in the class.
    fn thanks_env(&mut self, block: &Block) -> Option<&'static str> {
        let (env, name) = match self.journal.class {
            "acmart" => ("acks", "acksname"),
            "revtex4-2" => ("acknowledgments", "acknowledgmentsname"),
            "achemso" => ("acknowledgement", "acknowledgementname"),
            _ => return None,
        };
        let Block::Heading {
            body,
            numbered: false,
            label: None,
            ..
        } = block
        else {
            return None;
        };
        let [Inline::Text(word)] = body.as_slice() else {
            return None;
        };
        let known = ["Acknowledgment", "Acknowledgement"];
        let word = word.trim();
        if self.lang() != "en" || !known.contains(&word.trim_end_matches('s')) {
            return None;
        }
        let own = if env == "acknowledgement" {
            "Acknowledgement"
        } else {
            "Acknowledgments"
        };
        if word != own {
            self.define(&format!("\\renewcommand{{\\{name}}}{{{word}}}"));
        }
        Some(env)
    }

    /// The sign after a proof that the author did not head as one. It stands at
    /// the right margin.
    fn end_mark(&mut self, body: &[Inline]) -> Option<String> {
        let (last, before) = body.split_last()?;
        let sign = !matches!(last, Inline::Graphic(_)) && crate::lower::theorem::is_qed(last);
        if !sign || before.is_empty() || self.in_table || self.in_argument {
            return None;
        }
        let loaded =
            self.packages.contains_key("amsthm") || self.journal.provides.contains(&"amsthm");
        let sign = self.inlines(std::slice::from_ref(last));
        let own = self.theorem_plan.proofs && (loaded || self.journal.class == "llncs");
        Some(match sign.trim() {
            "$\\square$" if loaded => "\\qed".into(),
            sign if own
                && ["$\\square$", "$\\blacksquare$"]
                    .iter()
                    .any(|s| sign.contains(s)) =>
            {
                "\\qed".into()
            }
            sign => format!("\\hspace*{{\\fill}}{sign}"),
        })
    }

    fn block(&mut self, block: &Block, out: &mut String) {
        match block {
            Block::Heading {
                level,
                body,
                label,
                numbered,
                count,
            } => {
                if *numbered {
                    let start = self.count_section(*level, count);
                    let jump = self.jump(*level, count);
                    out.push_str(&start);
                    out.push_str(&jump);
                    self.new_section(*level);
                }
                let commands = self.headings();
                let command = commands[level.saturating_sub(1).min(commands.len() - 1)];
                let star = if *numbered { "" } else { "*" };
                let (short, body) = self.heading(body);
                let (body, cited) = without_nocite(&body);
                let short = without_nocite(&short).0;
                let body = match self.ends_heading(command) && !body.ends_with("..") {
                    true => body.strip_suffix('.').unwrap_or(&body).to_string(),
                    false => body,
                };
                let short = if *numbered { short } else { String::new() };
                out.push_str(&format!("\\{command}{star}{short}{{{body}}}{cited}"));
                if let Some(label) = label {
                    out.push_str(&format!("\n\\label{{{}}}", self.label(label)));
                }
                let notes = self.release_notes();
                if !notes.is_empty() {
                    out.push_str(&format!("\n{}", notes.trim_end()));
                }
                out.push_str("\n\n");
            }
            Block::AppendixStart => {
                let start = self.start_appendix();
                out.push_str(&start);
                out.truncate(out.trim_end().len());
                out.push_str("\n\n");
            }
            Block::AppendixWord(word) => {
                let word = crate::tex::escape(word);
                out.push_str(&format!("\\renewcommand{{\\appendixname}}{{{word}}}\n"));
            }
            Block::Series(series) => self.start_series_of_sections(series),
            Block::Par(body) if crate::lower::math::rules::are_rules(body) => {
                let rules = self.rules(body);
                out.push_str(&rules);
                out.push('\n');
            }
            Block::Par(body) if !self.in_table && self.gathered(body).is_some() => {
                let rules = self.gathered(body).unwrap_or_default();
                let rules = self.rules(&rules);
                out.push_str(&rules);
                out.push('\n');
            }
            Block::Par(body)
                if (self.in_box || self.in_float) && !self.in_table && is_noted_rule(body) =>
            {
                // As far from the others as rules are among themselves.
                let rule = self.inlines(body);
                out.push_str(&format!(
                    "{{\\parindent=0pt \\lineskiplimit=8pt \\lineskip=8pt\n{}\\par}}\n\n",
                    rule.trim()
                ));
            }
            Block::Par(body) if self.wide_rule(body).is_some() => {
                let rule = self.wide_rule(body).unwrap_or_default();
                let rule = self.rules(&rule);
                out.push_str(&rule);
                out.push('\n');
            }
            Block::Par(body) => {
                // The sentence goes on below something set off from it.
                let below = |end: &str| out.ends_with(&format!("{end}}}\n\n"));
                let below = [
                    "{center",
                    "equation*",
                    "equation",
                    "align*",
                    "align",
                    "gather*",
                    "gather",
                ]
                .into_iter()
                .any(below);
                if below && goes_on(body) {
                    out.pop();
                }
                if !self.in_table && !self.in_float && !self.in_argument && self.in_list == 0 {
                    if is_bold_head(body) {
                        out.push_str("\\noindent ");
                    } else if crate::lower::block::is_hung(body) {
                        out.push_str("\\hangindent=1.5em\\noindent ");
                    }
                }
                let parts = crate::lower::theorem::apart(body);
                let body = parts.as_ref().unwrap_or(body);
                let mark = self.end_mark(body);
                let body = self.with_pictures(&body[..body.len() - usize::from(mark.is_some())]);
                out.push_str(body.trim());
                out.push_str(&mark.unwrap_or_default());
                out.push_str("\n\n");
            }
            Block::List(list) => self.list(list, out),
            Block::Pairs(items) => self.pairs(items, out),
            Block::Terms(items) if self.in_list >= 6 => {
                for (term, body) in items {
                    let term = self.inlines(term);
                    let body = self.blocks(body);
                    out.push_str(&format!("\\textbf{{{term}}} {}\n\n", body.trim()));
                }
            }
            Block::Terms(items) => {
                let from = out.len();
                let (begin, end) = self.description(items);
                out.push_str(&format!("{begin}\n"));
                self.in_list += 1;
                for (term, body) in items {
                    let around = std::mem::replace(&mut self.roman, false);
                    let one = std::mem::replace(&mut self.one_paragraph, true);
                    let term = self.inlines(term);
                    self.roman = around;
                    self.one_paragraph = one;
                    let body = self.blocks(body);
                    let term = if term.contains(']') {
                        format!("{{{term}}}")
                    } else {
                        term
                    };
                    out.push_str(&format!("\\item[{term}] {}\n", body.trim()));
                }
                self.in_list -= 1;
                out.push_str(&format!("{end}\n\n"));
                self.narrow(from, out);
            }
            Block::Quote { body, attribution } => {
                let from = out.len();
                let stanza = |b: &Block| matches!(b, Block::Par(p) if has_lines(p));
                let body = match body.len() > 1 && body.iter().all(stanza) {
                    true => {
                        let stanzas = body.iter().map(|b| self.blocks(std::slice::from_ref(b)));
                        let stanzas: Vec<_> = stanzas.map(|s| s.trim().to_string()).collect();
                        stanzas.join("\n\n\\medskip\n")
                    }
                    false => self.blocks(body),
                };
                out.push_str(&format!("\\begin{{quote}}\n{}\n", body.trim()));
                if let Some(who) = attribution {
                    let who = self.inlines(who);
                    out.push_str(&format!("\n\\hfill--- {who}\n"));
                }
                out.push_str("\\end{quote}\n\n");
                self.narrow(from, out);
            }
            Block::Code {
                text,
                numbered,
                title,
                ..
            } => {
                if let Some(title) = title {
                    let title = self.text(title);
                    out.push_str(&if self.in_argument || self.in_table {
                        format!("{{\\footnotesize {title}}} ")
                    } else {
                        format!("{{\\raggedleft\\footnotesize {title}\\par\\nobreak}}\n")
                    });
                }
                self.code(text, *numbered, out);
            }
            Block::Equation(eq) => self.equation(eq, out),
            Block::Figure(figure) => self.figure(figure, out),
            Block::Algorithm(algorithm) => self.algorithm(algorithm, out),
            Block::Table(table) => self.loose_table(table, out),
            Block::Grid(grid) if grid.cells.iter().all(|c| has_graphic(&c.body)) => {
                let grid = self.side_by_side(grid);
                out.push_str(&format!("\\begin{{center}}\n{grid}\\end{{center}}\n\n"));
            }
            // Only figures keep grids; elsewhere the cells follow each other.
            Block::Grid(grid) => {
                for cell in &grid.cells {
                    let body = self.blocks(&cell.body);
                    out.push_str(&body);
                }
            }
            Block::Graphic(graphic) => {
                let graphic = self.graphic(graphic);
                out.push_str(&format!(
                    "\\begin{{center}}\n{graphic}\n\\end{{center}}\n\n"
                ));
            }
            Block::Theorem(theorem) => self.theorem(theorem, out),
            Block::Align(align, body) => self.aligned(*align, body, out),
            Block::Boxed(body) => self.boxed(body, out),
            Block::Rule => out.push_str("\\noindent\\hrulefill\n\n"),
            Block::PageBreak => {}
            Block::References(items) => {
                // Typed entries tell natbib neither author nor year.
                if let Citations::Natbib { author_year: true } = self.journal.citations {
                    // No citation may have asked for it.
                    self.need("natbib");
                    self.define("\\setcitestyle{numbers,square,comma}");
                    if self.journal.class == "oup-authoring-template" {
                        self.define("\\makeatletter\\global\\@numbibtrue\\makeatother");
                    }
                }
                let title = items.first().and_then(|item| item.title.as_ref());
                let title = title.map(|title| self.inlines(title));
                if let Some(title) = title.filter(|_| self.prints_reference_heading()) {
                    out.push_str(&format!("\\renewcommand{{\\refname}}{{{title}}}\n"));
                }
                let title = items.first().and_then(|item| item.title.as_ref());
                let title = self.own_reference_heading(title);
                out.push_str(&title);
                out.push_str(&format!("\\begin{{thebibliography}}{{{}}}\n", items.len()));
                // These print no numbers in their lists.
                let bare = matches!(self.journal.class, "apa7" | "mnras" | "ascelike");
                for (i, item) in items.iter().enumerate() {
                    let mut body = self.inlines(&item.body);
                    if bare {
                        let number = (i + 1).to_string();
                        let label = self.text(item.label.as_ref().unwrap_or(&number));
                        body = format!("{{}}[{label}]~{}", body.trim());
                    }
                    let label = match &item.label {
                        Some(label) => format!("[{{{}}}]", self.text(label)),
                        None => String::new(),
                    };
                    out.push_str(&format!(
                        "\\bibitem{label}{{{}}} {}\n",
                        item.key,
                        body.trim()
                    ));
                }
                out.push_str("\\end{thebibliography}\n\n");
            }
            Block::Bibliography { title } => {
                let title = self.own_reference_heading(title.as_ref());
                out.push_str(&title);
                let bib = self.bibliography();
                out.push_str(&bib);
            }
        }
    }

    /// A title that says which works these are, where the journal prints none.
    fn own_reference_heading(&mut self, title: Option<&crate::ir::Inlines>) -> String {
        let Some(title) = title.filter(|_| !self.prints_reference_heading()) else {
            return String::new();
        };
        let words = crate::journals::parts::text_of(title);
        if crate::lower::bib::is_reference_word(words.trim().trim_end_matches([':', '.'])) {
            return String::new();
        }
        let words = self.inlines(title);
        format!("\\section*{{{}}}\n", self.keep_case(words).trim())
    }

    /// Sets the section counters where the author's numbers jump.
    fn jump(&mut self, level: usize, count: &[u64]) -> String {
        let mut out = String::new();
        if !(1..=3).contains(&level) {
            return out;
        }
        let mut due = self.counts;
        due[level - 1] += 1;
        due[level..].fill(0);
        if count.len() == level && count[level - 1] > 0 {
            for (i, (&shown, due)) in count.iter().zip(&mut due).enumerate() {
                let Some(name) = self.headings().get(i).filter(|n| n.ends_with("section")) else {
                    break;
                };
                if shown != *due {
                    let before = shown - u64::from(i + 1 == level);
                    out.push_str(&format!("\\setcounter{{{name}}}{{{before}}}\n"));
                    *due = shown;
                }
            }
        }
        self.counts = due;
        out
    }

    /// Floats, headings and the like place themselves; only text is aligned.
    fn aligned(&mut self, align: Align, body: &[Block], out: &mut String) {
        let env = match align {
            Align::Left => "flushleft",
            Align::Center => "center",
            Align::Right => "flushright",
        };
        let text = |b: &Block| {
            matches!(
                b,
                Block::Par(_)
                    | Block::Graphic(_)
                    | Block::Rule
                    | Block::List(_)
                    | Block::Terms(_)
                    | Block::Pairs(_)
            )
        };
        let body = super::float::join_rules(body);
        for run in body.chunk_by(|a, b| text(a) == text(b)) {
            let inner = self.blocks(run);
            if text(&run[0]) && inner.starts_with("\\begin{center}") && run.len() == 1 {
                out.push_str(&inner);
            } else if text(&run[0]) {
                out.push_str(&format!(
                    "\\begin{{{env}}}\n{}\n\\end{{{env}}}\n\n",
                    // Nothing is indented here.
                    inner.trim().trim_start_matches("\\noindent ")
                ));
            } else {
                out.push_str(&inner);
            }
        }
    }

    /// IEEEtran sets the terms in a column that has to be told its width;
    /// long terms run into the text there.
    fn description(&mut self, items: &[(Inlines, Vec<Block>)]) -> (String, &'static str) {
        if self.journal.class != "IEEEtran" {
            return ("\\begin{description}".into(), "\\end{description}");
        }
        let widest = items
            .iter()
            .map(|(term, _)| (super::measure::inlines(term), term))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        match widest {
            Some((width, term)) if width < 8.0 => {
                let term = self.inlines(term);
                (
                    format!("\\begin{{description}}[\\IEEEsetlabelwidth{{{term}}}]"),
                    "\\end{description}",
                )
            }
            _ => (
                "\\begin{LaTeXdescription}".into(),
                "\\end{LaTeXdescription}",
            ),
        }
    }

    /// Labels in a column of their own, which may run over columns and pages.
    fn pairs(&mut self, items: &[(Inlines, Vec<Block>)], out: &mut String) {
        let lines = self.in_table || self.in_argument || self.in_list >= 6;
        let is_head = |body: &[Block]| body.is_empty();
        if !lines {
            self.define(PAIRS);
            let width = |p: &&(Inlines, Vec<Block>)| super::measure::inlines(&p.0);
            let widest = items
                .iter()
                .filter(|(_, body)| !is_head(body))
                .max_by(|a, b| width(a).total_cmp(&width(b)));
            // What is only measured must neither add a note nor be a target.
            let measured = |i: &Inline| match i {
                Inline::Footnote { .. } => Inline::Super(vec![Inline::Text("00".into())]),
                Inline::Cite(_) => Inline::Text("[00]".into()),
                Inline::Anchor(_) => Inline::Text(String::new()),
                other => other.clone(),
            };
            let widest: Inlines = widest
                .map(|(label, _)| label.iter().map(measured).collect())
                .unwrap_or_default();
            let widest = self.pair_label(&widest);
            out.push_str(&format!("\\begin{{pairlist}}{{{widest}}}\n"));
            self.in_list += 1;
        }
        for (label, body) in items {
            let fits = super::measure::inlines(label) * 10.0 < self.page().line * 0.8;
            let head = is_head(body) && fits;
            // A box would lose the text of a note.
            let marks = std::mem::replace(&mut self.marks_only, !lines);
            let label = self.pair_label(label);
            self.marks_only = marks;
            let notes = self.release_notes();
            let body = self.blocks(body);
            let body = format!("{notes}{}", body.trim());
            out.push_str(&match (lines, head) {
                (true, _) if body.is_empty() => format!("{label}\n\n"),
                (true, _) => format!("{label}\\quad {body}\n\n"),
                (_, true) => format!("\\item[{{\\makebox[0pt][l]{{{label}}}}}] \\leavevmode\n"),
                _ if body.is_empty() => format!("\\item[] {label}\n"),
                _ => format!("\\item[{{{label}}}] {body}\n"),
            });
        }
        if !lines {
            self.in_list -= 1;
            out.push_str("\\end{pairlist}\n\n");
        }
    }

    fn pair_label(&mut self, label: &Inlines) -> String {
        let around = std::mem::replace(&mut self.roman, false);
        let one = std::mem::replace(&mut self.one_paragraph, true);
        let label = self.inlines(label);
        self.roman = around;
        self.one_paragraph = one;
        label.trim().to_string()
    }

    fn list(&mut self, list: &List, out: &mut String) {
        // LaTeX has four levels of each kind and six of both.
        let deep = match list.ordered {
            true => self.in_enum,
            false => self.in_list.saturating_sub(self.in_enum),
        };
        if deep >= 4 || self.in_list >= 6 {
            for item in &list.items {
                let mark = match (&item.mark, item.number) {
                    (Some(mark), _) => self.text(mark),
                    (_, Some(number)) => format!("{number}."),
                    _ => "--".into(),
                };
                let label = item.label.as_ref().map(|l| self.label(l));
                let label = label.map_or(String::new(), |l| format!("\\label{{{l}}}"));
                let body = self.blocks(&item.body);
                out.push_str(&format!("{mark}~{label}{}\n\n", body.trim()));
            }
            return;
        }
        let from = out.len();
        let env = if list.ordered { "enumerate" } else { "itemize" };
        let start = out.len();
        out.push_str(&format!("\\begin{{{env}}}"));
        self.in_list += 1;
        let (mut own_marks, mut close) = (false, "");
        if list.ordered {
            self.in_enum += 1;
            let mut setup = self.enumeration(list);
            // `\ref` is to print the mark, not the bare counter.
            let labelled = list.items.iter().any(|i| i.label.is_some());
            if let (Some(setup), true) = (&mut setup, labelled) {
                let counter = counter(self.in_enum);
                let label = format!("\\renewcommand{{\\label{counter}}}");
                if setup.contains(&label) {
                    *setup = setup.replace(&label, &format!("\\renewcommand{{\\the{counter}}}"));
                    setup.push_str(&format!("\n{label}{{\\the{counter}}}"));
                }
            }
            own_marks = setup.is_none();
            let mut setup = setup.unwrap_or_default();
            if let Some((mark, width)) = self.wide_mark(list) {
                // Such a mark would stand out into the margin.
                match self.journal.class {
                    "IEEEtran" => {
                        setup.insert_str(0, &format!("[\\IEEEsetlabelwidth{{{mark}}}]"));
                    }
                    "revtex4-2" | "llncs" => {
                        let level = super::block::roman(self.in_list.min(4) as u64);
                        let level = level.to_lowercase();
                        let begin =
                            format!("{{\\setlength{{\\leftmargin{level}}}{{{width:.1}em}}%\n");
                        out.insert_str(start, &begin);
                        close = "}";
                    }
                    _ if setup.ends_with(']') => {
                        setup.insert_str(setup.len() - 1, ",leftmargin=*");
                    }
                    _ => {}
                }
            }
            out.push_str(&setup);
        }
        out.push('\n');
        for (i, item) in list.items.iter().enumerate() {
            let body = self.blocks(&item.body);
            out.push_str("\\item");
            if own_marks {
                let mut mark = self.text(item.mark.as_deref().unwrap_or_default());
                if let Some(look) = list.look {
                    mark = format!("\\{look}{{{mark}}}");
                }
                out.push_str(&format!("[{{{mark}}}]"));
            } else if let (Some(number), true) = (item.number, i > 0) {
                // A jump in the numbers.
                let due = list.items[i - 1].number.map(|n| n + 1);
                if due.is_some_and(|due| due != number) {
                    let at = out.len() - "\\item".len();
                    let set = format!(
                        "\\setcounter{{{}}}{{{}}}\n",
                        counter(self.in_enum),
                        number.saturating_sub(1)
                    );
                    out.insert_str(at, &set);
                }
            }
            let body = body.trim();
            // `[` after an item would be read as its mark.
            out.push_str(if body.starts_with('[') { " {}" } else { " " });
            if let Some(label) = &item.label {
                out.push_str(&format!("\\label{{{}}}", self.label(label)));
            }
            out.push_str(body);
            out.push('\n');
        }
        if list.ordered {
            self.in_enum -= 1;
        }
        self.in_list -= 1;
        out.push_str(&format!("\\end{{{env}}}{close}\n\n"));
        self.narrow(from, out);
    }

    /// The widest mark of a list that needs more room than the class has for
    /// it, and that room in ems.
    fn wide_mark(&mut self, list: &List) -> Option<(String, f64)> {
        let bold = if list.look == Some("textbf") {
            1.1
        } else {
            1.0
        };
        let marks = list.items.iter().filter_map(|i| i.mark.as_deref());
        let marks = marks.map(|m| {
            let width = super::measure::inlines(&[Inline::Text(m.trim().into())]);
            (m.trim(), width * bold)
        });
        let (mark, width) = marks.max_by(|a, b| a.1.total_cmp(&b.1))?;
        let usual = if self.journal.class == "llncs" {
            1.4
        } else {
            2.1
        };
        // Whole words are no labels.
        if width <= usual || width > 8.0 {
            return None;
        }
        let mark = self.text(mark);
        let mark = match list.look {
            Some(look) => format!("\\{look}{{{mark}}}"),
            None => mark,
        };
        Some((mark, width + 0.7))
    }

    /// In two columns REVTeX leaves `\linewidth` as it is inside a list.
    fn narrow(&mut self, from: usize, out: &mut String) {
        let inside = self.in_list > 0 || !out[from..].contains("\\linewidth");
        if inside || !self.journal.class.starts_with("revtex") {
            return;
        }
        let list = out.split_off(from);
        // What stands in a box finds the width of the box.
        let mut depth = 0;
        for line in list.split_inclusive('\n') {
            let opens = line.contains("\\begin{minipage}");
            out.push_str(&match depth {
                0 => line.replace("\\linewidth", "\\listwidth"),
                _ => line.to_string(),
            });
            depth += usize::from(opens);
            depth -= usize::from(line.contains("\\end{minipage}")).min(depth);
        }
        self.define(
            "\\makeatletter % the width of the lines in a list\n\\newdimen\\listwidth\n\
             \\appdef\\set@listindent@{\\listwidth\\linewidth\\advance\\listwidth-\\leftskip\\advance\\listwidth-\\rightskip}\n\
             \\appdef\\set@listindent@parshape{\\listwidth\\linewidth}\n\
             \\let\\set@listindent\\set@listindent@parshape\n\\makeatother",
        );
    }

    /// What follows `\begin{enumerate}` so that it counts as the author's list
    /// does. `None` when the marks follow no pattern.
    fn enumeration(&mut self, list: &List) -> Option<String> {
        let counter = counter(self.in_enum);
        let first = list.items.first();
        // The conclusion `(C)` of an argument is not the third of anything.
        if let ([one], Some(mark)) = (list.items.as_slice(), first.and_then(|i| i.mark.as_deref()))
        {
            if one.number.is_none() && mark.contains(|c: char| c.is_ascii_uppercase()) {
                return None;
            }
        }
        let start = first.and_then(|i| i.number).unwrap_or(list.start);
        // Typst's own default gives way to the class's.
        let pattern = if matches!(list.pattern.as_deref(), Some("1.")) {
            None
        } else {
            let marks: Vec<&str> = list
                .items
                .iter()
                .map(|i| i.mark.as_deref().map(str::trim))
                .collect::<Option<_>>()?;
            let (pattern, from) = mark_pattern(&marks, first.and_then(|i| i.number))?;
            let start = if first.and_then(|i| i.number).is_some() {
                start
            } else {
                from
            };
            return Some(self.list_setup(counter, Some(pattern), start, list.look));
        };
        Some(self.list_setup(counter, pattern, start, None))
    }

    fn list_setup(
        &mut self,
        counter: &str,
        pattern: Option<(String, &'static str, String)>,
        start: u64,
        look: Option<&str>,
    ) -> String {
        let shown = pattern.map(|(before, command, after)| {
            let (before, after) = (self.text(&before), self.text(&after));
            match look {
                Some(look) => (format!("\\{look}{{{before}"), command, format!("{after}}}")),
                None => (before, command, after),
            }
        });
        // These classes set lists their own way, which enumitem would undo.
        if matches!(self.journal.class, "IEEEtran" | "revtex4-2" | "llncs") {
            let mut out = String::new();
            if let Some((before, command, after)) = shown {
                out.push_str(&format!(
                    "\n\\renewcommand{{\\label{counter}}}{{{before}\\{command}{{{counter}}}{after}}}"
                ));
            }
            if start != 1 {
                let before = start.saturating_sub(1);
                out.push_str(&format!("\n\\setcounter{{{counter}}}{{{before}}}"));
            }
            return out;
        }
        let mut options = Vec::new();
        if let Some((before, command, after)) = shown {
            let label = format!("{before}\\{command}*{after}");
            let braces = label.contains(['[', ']', ',', '=', '%', ' ']);
            options.push(if braces {
                format!("label={{{label}}}")
            } else {
                format!("label={label}")
            });
        }
        if start != 1 {
            options.push(format!("start={start}"));
        }
        if options.is_empty() {
            return String::new();
        }
        self.need("enumitem");
        format!("[{}]", options.join(","))
    }
}

/// A list whose labels stand in a column as wide as the widest of them.
const PAIRS: &str = "\\newenvironment{pairlist}[1]{\\begin{list}{}{%\n  \
    \\settowidth{\\labelwidth}{#1}\\setlength{\\labelsep}{0.8em}%\n  \
    \\ifdim\\labelwidth>0.4\\linewidth \\setlength{\\labelwidth}{0.4\\linewidth}\\fi\n  \
    \\setlength{\\leftmargin}{\\labelwidth}\\addtolength{\\leftmargin}{\\labelsep}%\n  \
    \\setlength{\\itemindent}{0pt}\\setlength{\\listparindent}{0pt}%\n  \
    \\setlength{\\itemsep}{2pt}\\setlength{\\parsep}{0pt}%\n  \
    \\renewcommand{\\makelabel}[1]{\\parbox[t]{\\labelwidth}{\\raggedright ##1}}}}%\n  \
    {\\end{list}}";

/// Whether there is a picture right in this body.
pub(crate) fn has_graphic(body: &[Block]) -> bool {
    body.iter().any(|b| match b {
        Block::Graphic(_) => true,
        Block::Align(_, inner) => has_graphic(inner),
        _ => false,
    })
}

fn counter(depth: usize) -> &'static str {
    ["enumi", "enumii", "enumiii", "enumiv"][depth.saturating_sub(1).min(3)]
}

/// What a list's marks have in common: text before, the counter's style, text
/// after; and the number of the first one.
fn mark_pattern(
    marks: &[&str],
    number: Option<u64>,
) -> Option<((String, &'static str, String), u64)> {
    let first = marks.first()?;
    let last = marks.last()?;
    let count = marks.len() as u64;
    let mut second = None;
    for (command, print) in STYLES {
        for start in number.map_or(1..=30, |n| n..=n) {
            let end = start + count - 1;
            let (a, b) = (print(start), print(end));
            if a.is_empty() || b.is_empty() {
                continue;
            }
            // The counter is the last thing in "1.2" that fits.
            let Some(at) = first.rfind(&a) else {
                continue;
            };
            let (before, after) = (&first[..at], &first[at + a.len()..]);
            if *last == format!("{before}{b}{after}") {
                let found = ((before.into(), *command, after.into()), start);
                // In "1.a)" on its own the letter counts, not the digit.
                if !after.contains(char::is_alphanumeric) {
                    return Some(found);
                }
                second.get_or_insert(found);
            }
        }
    }
    second
}

type Print = fn(u64) -> String;

const STYLES: &[(&str, Print)] = &[
    ("arabic", |n| n.to_string()),
    ("roman", |n| roman(n).to_lowercase()),
    ("Roman", roman),
    ("alph", |n| letter(n, b'a')),
    ("Alph", |n| letter(n, b'A')),
];

fn letter(n: u64, base: u8) -> String {
    match u8::try_from(n) {
        Ok(n @ 1..=26) => ((base + n - 1) as char).to_string(),
        _ => String::new(),
    }
}

pub(crate) fn roman(mut n: u64) -> String {
    let mut out = String::new();
    if n > 400 {
        return out;
    }
    for (value, text) in [
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while n >= value {
            out.push_str(text);
            n -= value;
        }
    }
    out
}

/// A heading without the works that it only adds to the list, and the commands
/// that add them.
fn without_nocite(text: &str) -> (String, String) {
    let mut parts = text.split("\\nocite{");
    let mut out = parts.next().unwrap_or_default().to_string();
    let mut cited = String::new();
    for part in parts {
        let (keys, rest) = part.split_once('}').unwrap_or((part, ""));
        out.push_str(rest);
        cited.push_str(&format!("\n\\nocite{{{keys}}}"));
    }
    (out, cited)
}

/// A few bold words alone on their line.
fn is_bold_head(body: &[Inline]) -> bool {
    matches!(body, [Inline::Strong(words)]
        if crate::lower::figure::words_inline(words) <= 8
            // `end for`
            && !crate::lower::front::text::plain(words).starts_with(char::is_lowercase)
            && !words.iter().any(|w| matches!(w, Inline::Break)))
}

/// Whether the author breaks the lines, as in verse.
fn has_lines(body: &[Inline]) -> bool {
    body.iter().any(|i| match i {
        Inline::Break => true,
        Inline::Emph(b) | Inline::Strong(b) => has_lines(b),
        _ => false,
    })
}

/// Whether a paragraph starts in the middle of a sentence.
fn goes_on(body: &[Inline]) -> bool {
    match body.first() {
        Some(Inline::Text(t)) => t.trim_start().starts_with(char::is_lowercase),
        Some(Inline::Emph(b) | Inline::Strong(b)) => goes_on(b),
        _ => false,
    }
}

/// An inference rule with a few words beside it, such as `($y$ fresh)`.
fn is_noted_rule(body: &[Inline]) -> bool {
    let rule = |i: &Inline| matches!(i, Inline::Math(tex) if tex.starts_with("\\dfrac{"));
    body.first().is_some_and(rule)
        && crate::lower::figure::words_inline(&body[1..]) <= 6
        && !body.iter().any(|i| matches!(i, Inline::Break))
}
