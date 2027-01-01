//! Figures, panels, pictures, algorithms and boxes.

use super::class::{is_taken, Lettering};
use super::measure;
use super::Writer;
use crate::ir::{
    Algorithm, AlgorithmLine, Block, Figure, FigureKind, Graphic, Grid, Inline, Inlines, Letters,
    Loop, Panel, Placement, Size, Step,
};

impl Writer<'_> {
    /// Below a row of pictures.
    fn next_row(&self) -> &'static str {
        // The class drops the pictures, and an empty line cannot end.
        if self.journal.class == "nature" {
            "\\par\\smallskip\n"
        } else {
            "\\\\[1ex]\n"
        }
    }

    /// Width of a line of text in points.
    pub(super) fn line_width(&self) -> f64 {
        self.page().line
    }

    pub(super) fn text_width(&self) -> f64 {
        self.page().text
    }

    pub(super) fn figure(&mut self, figure: &Figure, out: &mut String) {
        // Floats cannot stand inside anything but text.
        let boxed = self.in_box || self.in_float || self.in_table || self.in_argument;
        let outer = (
            std::mem::replace(&mut self.in_box, boxed),
            std::mem::take(&mut self.in_float),
        );
        let env = self.float_name(figure);
        let mut count = self.count_float(&env, figure);
        if is_algorithm(figure) {
            count.push_str(&self.algorithm_named(&figure.word));
        }
        let last = self.floats_last();
        let start = out.len();
        if !last {
            out.push_str(&count);
        }
        self.float(figure, out);
        if last {
            // It has to go along to the end of the paper.
            let at = out[start..].find("\\centering\n").unwrap_or(0);
            out.insert_str(start + at, &count);
        }
        (self.in_box, self.in_float) = outer;
        let own = self.own_notes();
        let end = out[start..]
            .rfind("\\end{")
            .map_or(out.len(), |at| start + at);
        out.insert_str(end, &own);
        self.notes_below(start, out);
        let notes = self.release_notes();
        out.push_str(&notes);
    }

    /// The notes that REVTeX sets below the float they belong to.
    fn own_notes(&mut self) -> String {
        if self.in_float {
            return String::new();
        }
        let notes = std::mem::take(&mut self.table_notes);
        let notes = notes.iter().enumerate();
        notes
            .map(|(i, note)| format!("\\footnotetext[{}]{{{note}}}\n", i + 1))
            .collect()
    }

    /// Notes to a float across the page, which goes to a later page than the
    /// text around it: they stand below it.
    fn notes_below(&mut self, from: usize, out: &mut String) {
        let plain = |n: &String| {
            !["\\label", "\\begin{", "\\endgraf"]
                .iter()
                .any(|c| n.contains(c))
        };
        let end = ["\\end{table*}\n", "\\end{figure*}\n"]
            .iter()
            .filter_map(|e| out[from..].rfind(e))
            .max();
        let Some(end) = end.filter(|_| self.held_notes.iter().all(plain)) else {
            return;
        };
        let notes = std::mem::take(&mut self.held_notes);
        let mut text = String::new();
        for (i, note) in notes.iter().enumerate() {
            text.push_str(match (i, notes.len()) {
                (0, 1) => "\\par\\smallskip\n",
                (0, _) => "\\par\\smallskip\n\\addtocounter{footnote}{-LAST}",
                _ => "\\stepcounter{footnote}",
            });
            text.push_str(&format!(
                "{{\\footnotesize\\textsuperscript{{\\thefootnote}}\\,{note}\\par}}\n"
            ));
        }
        let last = notes.len().saturating_sub(1).to_string();
        out.insert_str(from + end, &text.replace("LAST", &last));
    }

    fn float(&mut self, figure: &Figure, out: &mut String) {
        let env = self.float_name(figure);
        let two = self.journal.columns > 1;

        // Decide about the width before anything is printed.
        let tables: Vec<_> = figure
            .body
            .iter()
            .filter_map(|b| match b {
                Block::Table(t) => Some(t),
                _ => None,
            })
            .collect();
        let widened = figure.wide && two;
        let mut fits: Vec<_> = tables
            .iter()
            .map(|t| self.fit(t, !self.in_box, widened))
            .collect();
        let wide = self.spans_page(figure);
        let beside = self.words_beside(figure, wide);
        fits.iter_mut().for_each(|fit| self.settle(fit, beside));

        self.in_float = true;
        let mut caption = self.caption(figure);
        if let ([table], [Block::Table(_), notes @ ..], [fit]) =
            (tables.as_slice(), figure.body.as_slice(), fits.as_slice())
        {
            let only_notes = notes.iter().all(|b| matches!(b, Block::Par(_)));
            if fit.long && only_notes && !two && !self.in_box {
                let long = self.long_table(table, fit, caption);
                self.in_float = false;
                out.push_str(&long);
                for note in notes {
                    if let Block::Par(note) = note {
                        let note = self.inlines(note);
                        out.push_str(&format!("{{\\footnotesize {}\\par}}\n\n", note.trim()));
                    }
                }
                return;
            }
        }

        if let ([table], [Block::Table(_)], [fit]) =
            (tables.as_slice(), figure.body.as_slice(), fits.as_slice())
        {
            if let Some(pieces) = self.pieces(table, fit) {
                let word = self.word_inside(&env, figure);
                self.continued(&pieces, wide, &env, (word, caption), out);
                self.in_float = false;
                return;
            }
        }

        let line = std::mem::replace(&mut self.wide, wide);
        let theirs = self.their_room(figure);
        let theirs = std::mem::replace(&mut self.theirs, theirs);
        let mut body = self.letters(figure);
        let (mut panels, mut columns) = (figure.panels.clone(), figure.panel_columns);
        if !wide && !figure.sided && self.squeezed(figure) {
            // One above the other they keep their size.
            panels.iter_mut().for_each(|p| p.width = 1.0);
            columns = 1;
        }
        self.shrink = self.shrinks(figure, &panels, columns);
        if !panels.is_empty() {
            let panels = self.panels(&panels, columns, &env);
            body.push_str(&panels);
        }
        let mut fits = fits.into_iter();
        let blocks = join_rules(&figure.body);
        for (i, block) in blocks.iter().enumerate() {
            let after = i.checked_sub(1).map(|i| &blocks[i]);
            let part = match block {
                // Small ones would share a line.
                Block::Graphic(g) if matches!(after, Some(Block::Graphic(_))) => {
                    format!("\\par\\smallskip\n{}\n", self.graphic(g))
                }
                Block::Graphic(g) => self.graphic(g) + "\n",
                Block::Table(t) => {
                    let mut fit = fits.next().unwrap_or_default();
                    if wide && !fit.wide {
                        fit = self.fit(t, true, true);
                        self.settle(&mut fit, beside);
                    }
                    self.table(t, &fit)
                }
                Block::Grid(grid) => self.side_by_side(grid),
                Block::Par(body) if crate::lower::math::rules::are_rules(body) => self.rules(body),
                Block::Par(text) if crate::lower::math::rules::gather(text, false).is_some() => {
                    let rules = crate::lower::math::rules::gather(text, false);
                    self.rules(&rules.unwrap_or_default())
                }
                Block::Align(crate::ir::Align::Center, inner) if matches!(inner.as_slice(), [Block::Par(p)] if crate::lower::math::rules::are_rules(p)) => {
                    self.blocks(inner).trim_end().to_string() + "\n"
                }
                // Words under a table or a picture are notes on it.
                Block::Par(text) if !has_picture(text) => {
                    let under_picture = matches!(after, Some(Block::Graphic(_)));
                    let look = if under_picture && is_panel_mark(text) {
                        "\\centering"
                    } else {
                        ""
                    };
                    let text = self.inlines(text);
                    let before = if body.is_empty() {
                        ""
                    } else {
                        "\\par\\smallskip\n"
                    };
                    format!(
                        "{before}\\begin{{minipage}}{{\\linewidth}}{look}\\footnotesize\n{}\n\\end{{minipage}}\n",
                        text.trim()
                    )
                }
                other => {
                    self.blocks(std::slice::from_ref(other))
                        .trim_end()
                        .to_string()
                        + "\n"
                }
            };
            body.push_str(&part);
        }
        self.wide = line;
        self.theirs = theirs;
        self.shrink = 1.0;
        self.in_float = false;

        let alt = alt_text(figure);
        if alt.is_none() && self.journal.class == "acmart" && env == "figure" && !self.in_box {
            // ACM wants words for readers who cannot see the picture.
            let caption = figure.caption.as_ref().map(first_sentence);
            let line = match caption.filter(|c| c.split(' ').count() > 1) {
                Some(caption) => format!(
                    "\\Description{{{}}} % TODO: this is the caption; say what the picture shows\n",
                    self.text(&caption)
                ),
                None => "\\Description{} % TODO: say what the picture shows\n".to_string(),
            };
            body.push_str(&line);
        }
        if let Some(alt) = alt {
            if self.journal.class == "acmart" {
                let alt = self.text(&alt);
                body.push_str(&format!("\\Description{{{alt}}}\n"));
            } else {
                body.push_str(&format!("% Alt text: {}\n", alt.replace(['\n', '\r'], " ")));
            }
        }
        if self.in_box && caption.contains("\\caption{") {
            self.define_caption_of();
            let command = if self.in_table {
                // Some classes make captions as wide as the page, also in a cell.
                self.define(
                    "\\makeatletter\\newcommand{\\cellcaption}[1]{\\long\\def\\@makecaption##1##2{%\n  \
                     \\par\\smallskip{\\footnotesize ##1: ##2\\par}}\\captionof{#1}}\\makeatother",
                );
                "cellcaption"
            } else {
                "captionof"
            };
            caption = caption.replacen("\\caption{", &format!("\\{command}{{{env}}}{{"), 1);
        }
        let above = env == "table" && self.journal.caption_above_table;
        // The defaults of LaTeX are made for captions below.
        let tight = matches!(
            self.journal.class,
            "article" | "elsarticle" | "spie" | "ltugboat" | "philosophersimprint"
        );
        if above && tight && !caption.is_empty() && !self.in_box {
            self.define(
                "\\setlength{\\belowcaptionskip}{6pt} % keeps captions off the tables under them",
            );
        }
        let (first, second) = if above {
            (caption, body)
        } else {
            (body, caption)
        };
        let word = self.word_inside(&env, figure);
        if self.in_table {
            // Some classes make captions as wide as the column of the page.
            out.push_str(&format!(
                "\\begin{{minipage}}{{\\linewidth}}\n{word}\\centering\n{first}{second}\\end{{minipage}}\n\n"
            ));
        } else if self.in_box {
            out.push_str(&format!(
                "\\begin{{center}}\n{word}{first}{second}\\end{{center}}\n\n"
            ));
        } else {
            let star = if wide { "*" } else { "" };
            let place = match figure.placement {
                Placement::Here if wide => "tp",
                Placement::Here => "htbp",
                Placement::Top => "tp",
                Placement::Bottom if wide => "tp",
                // A foot holds no more than a third of a page otherwise, a page of
                // floats no less than half of one: the ones between wait for the end.
                Placement::Bottom => "!bp",
                Placement::Auto => "tbp",
            };
            // These classes print the placement; nature's figures do not float.
            let place = match (self.journal.class, env.as_str()) {
                ("nature", "figure") => "\\leavevmode\\par".to_string(),
                ("nature", "table") | ("mnras" | "apa7", "figure" | "table") => String::new(),
                _ => format!("[{place}]"),
            };
            out.push_str(&format!(
                "\\begin{{{env}{star}}}{place}\n{word}\\centering\n{first}{second}\\end{{{env}{star}}}\n\n"
            ));
        }
    }

    /// Height of the caption and the notes of a float with a table.
    fn words_beside(&self, figure: &Figure, wide: bool) -> f64 {
        let line = if wide {
            self.text_width()
        } else {
            self.line_width()
        } / 9.0;
        let notes = figure.body.iter().filter_map(|b| match b {
            Block::Par(note) => Some(note),
            _ => None,
        });
        let words = figure.caption.iter().chain(notes);
        let lines = words.map(|w| 11.0 * (measure::inlines(w) / line).ceil() + 12.0);
        lines.sum::<f64>()
    }

    /// A table in pieces, each in a float of its own.
    fn continued(
        &mut self,
        pieces: &[crate::ir::Table],
        wide: bool,
        env: &str,
        (own, caption): (String, String),
        out: &mut String,
    ) {
        let star = if wide { "*" } else { "" };
        let place = match self.journal.class {
            "mnras" | "nature" => "",
            _ => "[p]",
        };
        let word = match self.paper.lang.as_str() {
            "de" => "Fortsetzung",
            "fr" => "suite",
            "es" => "continuación",
            "it" => "continua",
            "pt" => "continuação",
            _ => "continued",
        };
        self.free_captions();
        if pieces.len() > 40 {
            // So many wait for a page that LaTeX runs out of room for them, or
            // takes it for an endless loop.
            self.define(&format!(
                "\\extrafloats{{{}}}\\maxdeadcycles=1000 % for the many pages of the longest table",
                pieces.len()
            ));
        }
        let numbered = caption.contains("\\caption{");
        let mut caption = caption;
        for (i, piece) in pieces.iter().enumerate() {
            if i > 0 && numbered {
                caption = format!(
                    "{{\\footnotesize \\{env}name~\\the{env}{{}} ({word})\\par}}\\smallskip\n"
                );
            }
            let fit = self.fit(piece, wide, wide);
            let body = self.table(piece, &fit);
            out.push_str(&format!(
                "\\begin{{{env}{star}}}{place}\n{own}\\centering\n{caption}{body}\\end{{{env}{star}}}\n\n"
            ));
            caption.clear();
        }
    }

    /// The environment for a kind of figure; declares it when it is new.
    fn float_name(&mut self, figure: &Figure) -> String {
        let word = match &figure.kind {
            FigureKind::Table => return "table".into(),
            FigureKind::Image => return "figure".into(),
            FigureKind::Code => &figure.word,
            FigureKind::Other(word) => word,
        };
        let figures = ["figure", "fig.", "fig", "abbildung", "abb.", "figura", ""];
        if figures.contains(&word.to_lowercase().as_str()) {
            return "figure".into();
        }
        if is_algorithm(figure) {
            return self.algorithm_float().0.into();
        }
        let mut name = crate::lower::theorem::slug(word);
        let class = self.journal.class;
        if class == "achemso" && matches!(name.as_str(), "scheme" | "chart" | "graph") {
            return name;
        }
        let theorems = self.theorem_plan.names().any(|n| n == name);
        if theorems || ["note", "example"].contains(&name.as_str()) || is_taken(class, &name) {
            name.push_str("float");
        }
        self.need("newfloat");
        self.free_captions();
        let word = self.text(word);
        self.define(&format!(
            "\\DeclareFloatingEnvironment[name={word},placement=htbp,within=none]{{{name}}}"
        ));
        name
    }

    fn caption(&mut self, figure: &Figure) -> String {
        let mut out = String::new();
        let text = figure.caption.as_ref().map(|c| {
            let mut caption = c.clone();
            let named = |p: &Panel| p.label.is_some() || p.caption.is_some();
            if figure.panels.iter().any(named) {
                self.name_parts(&mut caption, &figure.panels);
            }
            self.caption_text(&caption)
        });
        // nature.cls prints and counts captions at the end of the paper.
        let within = self.journal.class == "nature" && self.float_name(figure) == "figure";
        let label = figure.label.as_ref();
        let label = label.map(|l| format!("\\label{{{}}}", self.label(l)));
        if let (Some(text), Some(label), true, true) = (&text, &label, figure.numbered, within) {
            return format!("\\caption{{{label}{text}}}\n");
        }
        match text {
            Some(text) if figure.numbered => out.push_str(&format!("\\caption{{{text}}}\n")),
            Some(text) => out.push_str(&format!(
                "\\par\\smallskip\n{{\\footnotesize {text}\\par}}\n"
            )),
            // The number is referred to, so it has to exist.
            None if figure.numbered && figure.label.is_some() => out.push_str("\\caption{}\n"),
            None => {}
        }
        if let Some(label) = label {
            out.push_str(&format!("{label}\n"));
        }
        out
    }

    /// In its own caption a part goes by its letter: "(a)", not "Fig. 1a".
    /// `\subref` prints it, in brackets with subfig.
    fn name_parts(&mut self, caption: &mut Inlines, panels: &[Panel]) {
        let lettering = self.lettering();
        let brackets = lettering == Lettering::Subfig;
        crate::lower::front::text::visit_inlines(caption, &mut |body| {
            for i in 0..body.len() {
                let Inline::Ref(r) = &mut body[i] else {
                    continue;
                };
                let part = panels
                    .iter()
                    .any(|p| p.label.as_deref() == Some(r.label.as_str()));
                if !part || r.page {
                    continue;
                }
                if !r.custom {
                    r.supplement.clear();
                }
                r.part = lettering != Lettering::Own;
                if !brackets || i == 0 {
                    continue;
                }
                // The author's own brackets.
                let (before, after) = body.split_at_mut(i);
                if let (Some(Inline::Text(a)), Some(Inline::Text(b))) =
                    (before.last_mut(), after.get_mut(1))
                {
                    if a.ends_with('(') && b.starts_with(')') {
                        a.pop();
                        b.remove(0);
                    }
                }
            }
        });
    }

    fn caption_text(&mut self, caption: &Inlines) -> String {
        // A line break in a caption breaks the caption.
        let mut caption = caption.clone();
        crate::lower::front::text::visit_inlines(&mut caption, &mut |line| {
            for i in line.iter_mut().filter(|i| matches!(i, Inline::Break)) {
                *i = Inline::Text(" ".into());
            }
        });
        let outer = std::mem::replace(&mut self.in_argument, true);
        // Many classes set captions in bold or without serifs.
        let around = std::mem::replace(&mut self.roman, false);
        let text = self.inlines(&caption);
        self.roman = around;
        self.in_argument = outer;
        text.trim()
            .replace("\\footnotemark", "\\protect\\footnotemark")
    }

    /// A picture drawn for a wide page is unreadable in one narrow column.
    pub(super) fn has_wide_drawing(&self, figure: &Figure) -> bool {
        figure.panels.is_empty()
            && figure.body.iter().any(|b| match b {
                Block::Graphic(Graphic {
                    asset,
                    width: Some(Size::Points(w)),
                    ..
                }) => {
                    self.paper
                        .assets
                        .get(*asset)
                        .is_some_and(|a| a.width_pt.is_some())
                        && *w > 1.5 * self.line_width()
                }
                _ => false,
            })
    }

    /// The width that the author's page had for a figure.
    pub(super) fn their_room(&self, figure: &Figure) -> f64 {
        match figure.room > 0.0 {
            true => figure.room,
            false => self.paper.column_width,
        }
    }

    fn room(&self) -> f64 {
        if self.wide {
            self.text_width()
        } else {
            self.line_width()
        }
    }

    /// The share of the line that a picture takes, in a panel or alone.
    fn part(&self, graphic: &Graphic, panel: Option<f64>) -> f64 {
        let share = panel.unwrap_or(1.0);
        let (line, theirs) = (self.room(), self.theirs);
        match graphic.width {
            None => share,
            Some(Size::Points(pt)) => (pt * self.row_scale / line).min(share),
            // Inside a cell the share is of that cell.
            Some(Size::Relative(f)) if panel.is_some() || theirs <= 0.0 => f.min(1.0) * share,
            // The same size on paper, as far as the column allows.
            Some(Size::Relative(f)) => (f * theirs / line).clamp(f.min(1.0) * 0.8, 1.0),
        }
    }

    /// A paragraph with pictures in it. TeX would rather let a wide one run
    /// into the margin than end the line before it early.
    pub(super) fn with_pictures(&mut self, body: &[Inline]) -> String {
        let any = body.iter().any(|i| matches!(i, Inline::Graphic(_)));
        if !any || self.in_table || self.in_argument {
            return self.inlines(body);
        }
        let share = |g: &Graphic| match g.width {
            Some(Size::Points(pt)) => pt / self.line_width(),
            Some(Size::Relative(f)) => f,
            None => 1.0,
        };
        let shares = body.iter().filter_map(|i| match i {
            Inline::Graphic(g) => Some(share(g)),
            _ => None,
        });
        let all: f64 = shares.sum();
        let only = body.iter().all(|i| match i {
            Inline::Graphic(_) | Inline::NoBreakSpace | Inline::Anchor(_) => true,
            Inline::Text(t) => t.trim().is_empty(),
            _ => false,
        });
        if only {
            let several = body.len() > 1 && all <= 1.0;
            let outer = self.panel;
            if several {
                self.panel = Some((0.97 / all).min(1.0));
            }
            let line = self.inlines(body);
            self.panel = outer;
            return format!("\\noindent {}", line.trim_start());
        }
        let mut out = String::new();
        let mut from = 0;
        for (i, inline) in body.iter().enumerate() {
            let Inline::Graphic(graphic) = inline else {
                continue;
            };
            if self.part(graphic, self.panel) < 0.45 {
                continue;
            }
            self.apart(&body[from..i], &mut out);
            if out.is_empty() {
                out.push_str("\\noindent ");
            } else if !out.ends_with("\\\\\n") {
                out.push_str("\\newline\n");
            }
            out.push_str(&self.graphic(graphic));
            from = i + 1;
        }
        self.apart(&body[from..], &mut out);
        out
    }

    /// Text before or after a picture that has a line of its own.
    fn apart(&mut self, text: &[Inline], out: &mut String) {
        let after = !out.is_empty();
        let text = self.inlines(text);
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        if after && !text.starts_with("\\\\") {
            // `, and` goes on right behind it.
            let sign = text.starts_with([',', '.', ';', ':', ')']);
            out.push_str(if sign { "" } else { "\\newline\n" });
        }
        out.push_str(text);
        if text.ends_with("\\\\") {
            out.push('\n');
        }
    }

    /// By how much the pictures have to give way for a page to hold the figure.
    fn shrinks(&self, figure: &Figure, panels: &[Panel], columns: usize) -> f64 {
        let line = self.room();
        let small = self.page().sizes[2];
        let text = |body: &Inlines, share: f64| {
            (super::measure::inlines(body) * small / (line * share)).ceil() * 1.25 * small
        };
        let height = |g: &Graphic, panel: Option<f64>| {
            let ratio = self.paper.assets.get(g.asset).and_then(|a| a.ratio);
            self.part(g, panel) * line * ratio.unwrap_or(0.0)
        };
        let mut pictures = 0.0;
        let mut words = 24.0 + figure.caption.as_ref().map_or(0.0, |c| text(c, 1.0));
        for block in &figure.body {
            match block {
                Block::Graphic(g) => pictures += height(g, None),
                Block::Par(p) => words += text(p, 1.0),
                _ => {}
            }
        }
        for row in panels.chunks(columns.max(1)) {
            let (mut tallest, mut below) = (0.0, 0.0);
            for panel in row {
                let share = panel.width.clamp(0.05, 1.0);
                let all = panel.body.iter().map(|b| match b {
                    Block::Graphic(g) => height(g, Some(share)),
                    _ => 0.0,
                });
                tallest = f64::max(tallest, all.sum());
                let caption = panel.caption.as_ref().map_or(0.0, |c| text(c, share));
                below = f64::max(below, caption);
            }
            pictures += tallest;
            words += below + 14.0;
        }
        let page = self.text_height();
        if pictures + words <= page {
            return 1.0;
        }
        ((page - words) / pictures).clamp(0.3, 1.0)
    }

    pub(super) fn graphic(&mut self, graphic: &Graphic) -> String {
        let Some(asset) = self.paper.assets.get(graphic.asset) else {
            return String::new();
        };
        let path = asset.path.clone();
        self.used_assets.insert(graphic.asset);
        let line = self.room();
        let part = self.part(graphic, self.panel) * self.shrink;
        if let Some((share, scale)) = self.cell_room {
            let wanted = match graphic.width {
                Some(Size::Points(pt)) => pt * scale,
                Some(Size::Relative(f)) => f.min(1.0) * share * line,
                None => share * line,
            };
            return format!("\\includegraphics[width={wanted:.0}bp]{{{path}}}");
        }
        if self.in_table || self.in_list > 0 {
            if let Some(Size::Points(pt)) = graphic.width {
                if pt < line {
                    return format!("\\includegraphics[width={pt:.0}bp]{{{path}}}");
                }
            }
        }
        let width = if part > 0.985 {
            "\\linewidth".to_string()
        } else if part < 0.12 {
            format!("{:.1}bp", part * line)
        } else {
            let text = format!("{part:.2}");
            format!("{}\\linewidth", text.trim_end_matches('0'))
        };
        format!("\\includegraphics[width={width}]{{{path}}}")
    }

    /// The author's alphabet for the panels, when it is not the usual one.
    fn letters(&self, figure: &Figure) -> String {
        let captioned = figure.panels.iter().filter(|p| p.caption.is_some());
        let part = match (self.lettering(), &figure.kind) {
            (Lettering::Own, FigureKind::Table) => "tablepart",
            (Lettering::Own, _) => "figurepart",
            (_, FigureKind::Table) => "subtable",
            _ => "subfigure",
        };
        let letter = match figure.letters {
            Letters::Upper => format!("\\Alph{{{part}}}"),
            Letters::Roman => format!("\\roman{{{part}}}"),
            Letters::Cyrillic => {
                let letters = (0..captioned.count()).filter_map(|i| Letters::Cyrillic.get(i));
                let letters: String = letters.map(|c| format!("\\or {c}")).collect();
                format!("\\ifcase\\value{{{part}}}{letters}\\fi")
            }
            Letters::Lower => return String::new(),
        };
        match self.lettering() {
            Lettering::Own => format!("\\renewcommand{{\\{part}letter}}{{{letter}}}\n"),
            _ => format!("\\renewcommand{{\\the{part}}}{{{letter}}}\n"),
        }
    }

    /// Panels with letters, or plain pictures side by side.
    fn panels(&mut self, panels: &[Panel], columns: usize, env: &str) -> String {
        let named = panels
            .iter()
            .any(|p| p.caption.is_some() || p.label.is_some());
        let lettering = self.lettering();
        if named {
            match lettering {
                Lettering::Subcaption => {
                    self.need("subcaption");
                }
                Lettering::Subfig => {
                    self.need_with("subfig", "caption=false");
                }
                Lettering::Own => {
                    let kind = if env == "table" { "table" } else { "figure" };
                    let mut line = own_lettering(kind);
                    if self.journal.class == "tufte-handout" {
                        // Labels in its floats go to the caption otherwise.
                        line.truncate(line.trim_end_matches('}').len());
                        line.push_str(
                            "}%\n  \\expandafter\\let\\expandafter\\label\\csname @tufte@orig@label\\endcsname}",
                        );
                    }
                    self.define(&line);
                }
            }
        }
        let columns = columns.max(1);
        // Panels next to each other share the line, with a little air.
        let mut out = String::new();
        let mut used = 0.0;
        for (i, panel) in panels.iter().enumerate() {
            let mut width = panel.width.clamp(0.05, 1.0);
            if columns > 1 {
                width *= 0.97;
            }
            if i > 0 {
                if used + width > 1.0 {
                    out.push_str(self.next_row());
                    used = 0.0;
                } else {
                    out.push_str("\\hfill\n");
                }
            }
            used += width;
            let row = i - i % columns;
            let row = &panels[row..(row + columns).min(panels.len())];
            self.row_scale = self.scale_of(row);
            let outer = self.panel.replace(width);
            let simple = matches!(panel.body.as_slice(), [Block::Graphic(_)]);
            // Bare pictures get no minipage in any class.
            let body = if simple && (!named || lettering == Lettering::Subfig) {
                self.graphic_of(&panel.body)
            } else {
                // Inside a minipage the line is the panel.
                self.panel = Some(1.0);
                let line = std::mem::replace(&mut self.in_box, true);
                let argument = self.in_argument;
                self.in_argument |= named && lettering == Lettering::Subfig;
                let body = self.panel_body(&panel.body, width);
                self.in_argument = argument;
                self.in_box = line;
                body
            };
            self.panel = outer;
            let caption = panel.caption.as_ref().map(|c| self.caption_text(c));
            let label = panel
                .label
                .as_ref()
                .map(|l| format!("\\label{{{}}}", self.label(l)))
                .unwrap_or_default();
            if !named {
                if simple {
                    out.push_str(&body);
                } else {
                    out.push_str(&minipage(width, &body));
                }
            } else if lettering == Lettering::Own {
                let kind = if env == "table" { "table" } else { "figure" };
                let caption = caption.unwrap_or_default();
                let body = format!("{body}\n\\{kind}part{{{caption}}}{label}");
                out.push_str(&minipage(width, &body));
            } else if lettering == Lettering::Subcaption {
                let kind = if env == "table" {
                    "subtable"
                } else {
                    "subfigure"
                };
                out.push_str(&format!(
                    "\\begin{{{kind}}}[t]{{{width:.2}\\linewidth}}\n\\centering\n{body}\n\\caption{{{}}}{label}\n\\end{{{kind}}}",
                    caption.unwrap_or_default()
                ));
            } else {
                if self.journal.class == "tufte-handout" && !label.is_empty() {
                    // The class keeps back the labels of a float but one.
                    self.need("etoolbox");
                    self.define(
                        "\\makeatletter\n\\patchcmd{\\sf@subfloat}{\\let\\sf@oldlabel=\\label}\
                         {\\let\\sf@oldlabel=\\@tufte@orig@label}{}{}\n\\makeatother",
                    );
                }
                let caption = caption.unwrap_or_default();
                let caption = if caption.contains(['[', ']']) {
                    format!("{{{caption}}}")
                } else {
                    caption
                };
                let body = if simple { body } else { minipage(width, &body) };
                out.push_str(&format!("\\subfloat[{caption}{label}]{{{body}}}"));
            }
            out.push('\n');
        }
        self.row_scale = 1.0;
        out
    }

    /// Pictures of a known size that are too wide for their panels give way
    /// together: their letters stay of one size.
    fn scale_of(&self, row: &[Panel]) -> f64 {
        let line = self.room();
        let scales = row.iter().map(|panel| match panel.body.as_slice() {
            [Block::Graphic(g)] => match g.width {
                Some(Size::Points(pt)) => panel.width * 0.97 * line / pt.max(1.0),
                _ => 1.0,
            },
            _ => 1.0,
        });
        scales.fold(1.0, f64::min).max(0.4)
    }

    fn graphic_of(&mut self, body: &[Block]) -> String {
        match body {
            [Block::Graphic(g)] => self.graphic(g),
            _ => String::new(),
        }
    }

    /// The content of a panel of the given share of the line.
    fn panel_body(&mut self, body: &[Block], width: f64) -> String {
        let column = std::mem::replace(&mut self.column, width);
        let room = self.line_width() * width / self.page().base;
        let narrow = self.narrow.replace(room * 0.95);
        let out = self.panel_parts(body, width);
        self.column = column;
        self.narrow = narrow;
        out
    }

    fn panel_parts(&mut self, body: &[Block], width: f64) -> String {
        let mut out = String::new();
        for block in body {
            let part = match block {
                Block::Table(t) => {
                    self.panel = Some(width);
                    let fit = self.fit(t, false, self.wide);
                    self.panel = Some(1.0);
                    self.table(t, &fit)
                }
                Block::Graphic(g) => {
                    // Points are measured against the panel, not the line.
                    let mut g = g.clone();
                    if let Some(Size::Points(pt)) = g.width {
                        g.width = Some(Size::Points(pt / width));
                    }
                    self.graphic(&g)
                }
                other => self.blocks(std::slice::from_ref(other)),
            };
            out.push_str(part.trim_end());
            out.push('\n');
        }
        out.trim_end().to_string()
    }

    /// Cells next to each other that are not lettered panels.
    pub(super) fn side_by_side(&mut self, grid: &Grid) -> String {
        let mut out = String::new();
        let mut row = None;
        let share = |cell: &crate::ir::GridCell| {
            let width: f64 = grid.widths.iter().skip(cell.x).take(cell.colspan).sum();
            (width * 0.97).clamp(0.05, 1.0)
        };
        // Formulas that run into each other are worse than one below the other.
        let line = self.line_width() / self.page().base;
        let cells = || grid.cells.iter().filter(|c| !c.body.is_empty());
        let below = cells().all(|c| of_words(&c.body))
            && cells().any(|c| widest_formula(&c.body) > share(c) * line * 0.97);
        for cell in cells() {
            if below {
                if !out.is_empty() {
                    out.push_str("\\par\\medskip\n");
                }
                let boxed = std::mem::replace(&mut self.in_box, true);
                let body = self.panel_body(&cell.body, 1.0);
                self.in_box = boxed;
                out.push_str(&body);
                out.push('\n');
                continue;
            }
            let width = share(cell);
            match row {
                Some(y) if y == cell.y => out.push_str("\\hfill\n"),
                Some(_) => out.push_str(self.next_row()),
                None => {}
            }
            row = Some(cell.y);
            let outer = self.panel.replace(1.0);
            let line = std::mem::replace(&mut self.in_box, true);
            let body = self.panel_body(&cell.body, width);
            self.in_box = line;
            self.panel = outer;
            // Names of rows stand at the middle of their pictures.
            let named = grid
                .cells
                .iter()
                .any(|c| c.y == cell.y && matches!(c.body.as_slice(), [Block::Par(_)]));
            let (body, at) = match named {
                true => (body.replace("\\rotatebox{", "\\rotatebox[origin=c]{"), "c"),
                false => (body, "t"),
            };
            out.push_str(&minipage(width, &body).replacen("[t]", &format!("[{at}]"), 1));
        }
        out.push('\n');
        out
    }

    /// The environment for algorithms, and whether it comes without lines.
    fn algorithm_float(&mut self) -> (&'static str, bool) {
        let word = main_algorithm_word(&self.paper.body);
        if self.algorithm_word.is_empty() {
            self.algorithm_word = word.clone();
        }
        let word = self.text(&word);
        let name = match self.journal.class {
            // The package breaks the floats of these classes.
            "revtex4-2" | "quantumarticle" => "algorithm",
            // The class loads algorithm2e, which has the name.
            "jmlr" => "pseudocode",
            _ => {
                self.need("algorithm");
                if word != "Algorithm" {
                    self.define(&format!("\\floatname{{algorithm}}{{{word}}}"));
                }
                return ("algorithm", false);
            }
        };
        self.need("newfloat");
        self.free_captions();
        self.define(&format!(
            "\\DeclareFloatingEnvironment[name={word},placement=htbp,within=none]{{{name}}}"
        ));
        (name, true)
    }

    /// Changes the word before the number where this one has another.
    fn algorithm_named(&mut self, word: &str) -> String {
        let (env, own) = self.algorithm_float();
        let word = algorithm_word(word);
        if word == self.algorithm_word {
            return String::new();
        }
        self.algorithm_word = word.clone();
        let word = self.text(&word);
        match own {
            true => format!("\\SetupFloatingEnvironment{{{env}}}{{name={word}}}\n"),
            false => format!("\\floatname{{{env}}}{{{word}}}\n"),
        }
    }

    /// The author's words where the package has others, and no lines for the
    /// ends that the author does not print.
    fn algorithm_words(&mut self, algorithm: &Algorithm) -> String {
        let mut out = String::new();
        for line in &algorithm.lines {
            let (command, word) = match &line.step {
                Step::Input(word) if word != "Require" => ("algorithmicrequire", word),
                Step::Output(word) if word != "Ensure" => ("algorithmicensure", word),
                _ => continue,
            };
            let word = self.text(word);
            let line = format!("\\renewcommand{{\\{command}}}{{\\textbf{{{word}:}}}}\n");
            if !out.contains(&line) {
                out.push_str(&line);
            }
        }
        let hides = |algorithm: &Algorithm| {
            let hidden = algorithm.lines.iter().filter_map(|line| match line.step {
                Step::Close { of, shown: false } => Some(of),
                _ => None,
            });
            hidden.collect::<std::collections::BTreeSet<_>>()
        };
        let shows = |algorithm: &Algorithm| {
            let shown = |line: &AlgorithmLine| matches!(line.step, Step::Close { shown: true, .. });
            algorithm.lines.iter().any(shown)
        };
        let mut all = Vec::new();
        algorithms(&self.paper.body, &mut all);
        if !all.iter().any(|a| shows(a)) && all.iter().any(|a| !hides(a).is_empty()) {
            self.load_pseudocode("[noend]");
        } else {
            self.load_pseudocode("");
            let ends: std::collections::BTreeSet<_> =
                hides(algorithm).into_iter().map(end_command).collect();
            for end in ends {
                out.push_str(&format!("\\algtext*{{{end}}}\n"));
            }
        }
        out
    }

    fn load_pseudocode(&mut self, options: &str) {
        if self.journal.class != "jmlr" {
            self.need_with("algpseudocode", options.trim_matches(['[', ']']));
            return;
        }
        // The class loads algorithm2e, which has these names for its own.
        self.define(&format!(
            "\\let\\For\\relax\\let\\ForAll\\relax\\let\\While\\relax\\let\\Loop\\relax\\let\\Repeat\\relax\n\
             \\let\\Until\\relax\\let\\If\\relax\\let\\ElsIf\\relax\\let\\Else\\relax\\let\\Return\\relax\n\
             \\let\\Procedure\\relax\\let\\Function\\relax\\let\\Require\\relax\\let\\Ensure\\relax\n\
             \\usepackage{options}{{algpseudocode}}"
        ));
    }

    fn steps(&mut self, algorithm: &Algorithm) -> String {
        let mut out = String::new();
        let mut nest = 0usize;
        let mut count = 0;
        for line in &algorithm.lines {
            let body = self.inlines(&line.body);
            let body = body.trim();
            let bare = algorithm.line_numbers && !line.numbered;
            // Lines without a number do not follow the indent of the blocks.
            let depth = line.depth + if bare { nest } else { 0 };
            let shift = match depth {
                0 => String::new(),
                n => format!("\\hspace{{{}em}}", n as f64 * 1.5),
            };
            let width = super::measure::inlines(&line.body) + depth as f64 * 1.5;
            let long = width * 10.0 > self.line_width() * 0.9;
            let after = |command: &str| match body {
                "" => command.to_string(),
                body => format!("{command}{{}} {body}"),
            };
            let state = if bare { "\\Statex" } else { "\\State" };
            let text = match &line.step {
                Step::Plain if bare && depth > 0 && long => {
                    // Its other lines would begin at the margin.
                    let inset = depth as f64 * 1.5;
                    format!("{state} {{\\advance\\leftskip{inset}em\\relax {body}\\par}}")
                }
                Step::Plain => format!("{state} {shift}{body}"),
                Step::Return => format!("{state} {shift}\\Return {body}"),
                Step::Input(_) => format!("\\Require {body}"),
                Step::Output(_) => format!("\\Ensure {body}"),
                Step::Open(Loop::Endless) => after("\\Loop"),
                Step::Open(Loop::Repeat) => "\\Repeat".into(),
                Step::Open(of) => format!("\\{of:?}{{{body}}}"),
                Step::Routine(of, name) => {
                    let name = self.inlines(name);
                    format!("\\{of:?}{{{}}}{{{body}}}", name.trim())
                }
                Step::ElseIf => format!("\\ElsIf{{{body}}}"),
                Step::Else => after("\\Else"),
                Step::Until => format!("\\Until{{{body}}}"),
                Step::Close { of, .. } => format!("\\{}", end_command(*of)),
            };
            if algorithm.line_numbers && line.numbered {
                // The text speaks of the numbers that the author has.
                let number = line.number.unwrap_or(count + 1);
                if number != count + 1 {
                    let before = number as i64 - 1;
                    out.push_str(&format!("\\setcounter{{ALG@line}}{{{before}}}\n"));
                }
                count = number;
            }
            let ends = matches!(line.step, Step::Close { .. } | Step::Until);
            let inner = matches!(line.step, Step::Else | Step::ElseIf);
            nest = nest.saturating_sub(usize::from(ends));
            out.push_str(&"  ".repeat(nest.saturating_sub(usize::from(inner))));
            nest += usize::from(matches!(line.step, Step::Open(_) | Step::Routine(..)));
            let aside = line.aside.as_ref().map(|aside| self.inlines(aside));
            let aside = aside.map(|a| format!(" \\Comment{{{}}}", a.trim()));
            let aside = aside.unwrap_or_default();
            // The comment belongs to the paragraph.
            out.push_str(&match text.trim_end().strip_suffix("\\par}") {
                Some(text) => format!("{text}{aside}\\par}}"),
                None => format!("{}{aside}", text.trim_end()),
            });
            out.push('\n');
        }
        out
    }

    pub(super) fn algorithm(&mut self, algorithm: &Algorithm, out: &mut String) {
        let (env, own) = self.algorithm_float();
        out.push_str(&self.algorithm_named(&algorithm.word));
        let count = self.count_float(env, &super::zones::float_of(algorithm));
        out.push_str(&count);
        // Not even `[H]` can stand in a cell or another float.
        let inside = self.in_table || self.in_float;
        let own = own || inside;
        let line = if own { "\\hrule\\smallskip\n" } else { "" };
        let boxed = self.in_box || self.in_float || self.in_table || self.in_argument;
        let (begin, end) = match (boxed, own) {
            (false, _) => (format!("\\begin{{{env}}}[htbp]"), format!("\\end{{{env}}}")),
            (true, false) => (format!("\\begin{{{env}}}[H]"), format!("\\end{{{env}}}")),
            (true, true) => {
                if !inside {
                    self.define_caption_of();
                }
                (
                    "\\par\\smallskip\\noindent\\begin{minipage}{\\linewidth}".into(),
                    "\\end{minipage}\\par\\smallskip".into(),
                )
            }
        };
        let of = match boxed && own {
            true => format!("of{{{env}}}"),
            false => String::new(),
        };
        out.push_str(&format!("{begin}\n{line}"));
        let outer = std::mem::replace(&mut self.in_float, true);
        if inside {
            // The package wants its captions in its floats.
            let caption = algorithm.caption.as_deref().unwrap_or_default();
            let caption = self.inlines(caption);
            let word = self.text(&algorithm_word(&algorithm.word));
            out.push_str(&format!(
                "\\refstepcounter{{{env}}}\\textbf{{{word} \\the{env}}} {caption}\\par\n"
            ));
        } else if let Some(caption) = &algorithm.caption {
            let caption = self.caption_text(caption);
            out.push_str(&format!("\\caption{of}{{{caption}}}\n"));
        } else if algorithm.label.is_some() {
            out.push_str(&format!("\\caption{of}{{}}\n"));
        }
        if let Some(label) = &algorithm.label {
            out.push_str(&format!("\\label{{{}}}\n", self.label(label)));
        }
        if algorithm.caption.is_some() {
            out.push_str(line);
        }
        out.push_str(&self.algorithm_words(algorithm));
        let numbers = if algorithm.line_numbers { "[1]" } else { "" };
        out.push_str(&format!("\\begin{{algorithmic}}{numbers}\n"));
        let steps = self.steps(algorithm);
        out.push_str(&steps);
        self.in_float = outer;
        let line = if own { "\\smallskip\\hrule\n" } else { "" };
        let own = self.own_notes();
        out.push_str(&format!("\\end{{algorithmic}}\n{line}{own}{end}\n\n"));
        let notes = self.release_notes();
        out.push_str(&notes);
    }

    /// A framed or shaded box that can break across columns.
    pub(super) fn boxed(&mut self, body: &[Block], out: &mut String) {
        let fixed = self.in_float || self.in_table || self.in_argument || self.in_box;
        let outer = std::mem::replace(&mut self.in_box, true);
        // `\parbox` forgets that a figure is centred.
        let rules = only_rules(body).filter(|_| self.in_float);
        let inner = body;
        let body = match &rules {
            Some(rules) => format!("\\centering\n{}", self.blocks(&join_rules(rules))),
            None => self.blocks(body),
        };
        self.in_box = outer;
        let mut body = body.trim().to_string();
        // This class centres the text of boxes in floats.
        if self.in_float && self.journal.class.starts_with("revtex") && rules.is_none() {
            body.insert_str(0, "\\raggedright\n");
        }
        if fixed {
            out.push_str(&format!(
                "\\fbox{{\\parbox{{\\dimexpr\\linewidth-2\\fboxsep-2\\fboxrule}}{{{body}}}}}\n\n"
            ));
        } else {
            self.load("framed");
            if matches!(inner.first(), Some(Block::Par(_))) && !body.starts_with("\\noindent") {
                body.insert_str(0, "\\noindent ");
            }
            out.push_str(&format!("\\begin{{framed}}\n{body}\n\\end{{framed}}\n\n"));
        }
    }

    /// Footnotes from inside a float or table, printed after it.
    pub(super) fn release_notes(&mut self) -> String {
        if self.in_float || self.in_table || self.in_argument {
            return String::new();
        }
        let notes = std::mem::take(&mut self.held_notes);
        let mut out = String::new();
        for (i, note) in notes.iter().enumerate() {
            if i == 0 && notes.len() > 1 {
                out.push_str(&format!(
                    "\\addtocounter{{footnote}}{{-{}}}\n",
                    notes.len() - 1
                ));
            } else if i > 0 {
                out.push_str("\\stepcounter{footnote}");
            }
            out.push_str(&format!("\\footnotetext{{{note}}}\n"));
        }
        out
    }
}

fn end_command(of: Loop) -> &'static str {
    match of {
        Loop::For | Loop::ForAll => "EndFor",
        Loop::While => "EndWhile",
        Loop::Endless => "EndLoop",
        Loop::Repeat => "Until",
        Loop::If => "EndIf",
        Loop::Procedure => "EndProcedure",
        Loop::Function => "EndFunction",
    }
}

/// All algorithms that stand on their own or in a figure.
fn algorithms<'a>(blocks: &'a [Block], out: &mut Vec<&'a Algorithm>) {
    for block in blocks {
        match block {
            Block::Algorithm(algorithm) => out.push(algorithm),
            Block::Align(_, inner) | Block::Boxed(inner) => algorithms(inner, out),
            Block::Figure(figure) => {
                algorithms(&figure.body, out);
                for panel in &figure.panels {
                    algorithms(&panel.body, out);
                }
            }
            _ => {}
        }
    }
}

fn is_algorithm(figure: &Figure) -> bool {
    matches!(&figure.kind, FigureKind::Other(kind) if kind.eq_ignore_ascii_case("algorithm"))
}

/// The word to print for the author's: an abbreviation stands for the usual one.
fn algorithm_word(word: &str) -> String {
    let word = word.trim().trim_end_matches(':');
    match word.to_lowercase().as_str() {
        "" | "algorithm" | "alg." | "alg" | "algo." | "algo" => "Algorithm".into(),
        _ => word.into(),
    }
}

/// The word of the first algorithm in the paper.
fn main_algorithm_word(blocks: &[Block]) -> String {
    fn first(blocks: &[Block]) -> Option<&str> {
        blocks.iter().find_map(|block| match block {
            Block::Algorithm(a) => Some(a.word.as_str()),
            Block::Figure(f) if is_algorithm(f) => Some(f.word.as_str()),
            Block::Figure(f) => first(&f.body),
            Block::Align(_, inner) | Block::Boxed(inner) => first(inner),
            _ => None,
        })
    }
    algorithm_word(first(blocks).unwrap_or_default())
}

/// Letters for the parts of a figure. They come before the caption, so the
/// number of the figure is one ahead.
fn own_lettering(kind: &str) -> String {
    format!(
        "\\newcounter{{{kind}part}}[{kind}]\n\
         \\newcommand{{\\{kind}partletter}}{{\\alph{{{kind}part}}}}\n\
         \\renewcommand{{\\the{kind}part}}{{\\the{kind}\\{kind}partletter}}\n\
         \\newcommand{{\\{kind}part}}[1]{{\\par\\smallskip\\addtocounter{{{kind}}}{{1}}%\n  \
         \\refstepcounter{{{kind}part}}\\addtocounter{{{kind}}}{{-1}}%\n  \
         {{\\footnotesize(\\{kind}partletter) #1\\par}}}}"
    )
}

/// The paragraphs of a box that has nothing but centred inference rules.
fn only_rules(body: &[Block]) -> Option<Vec<Block>> {
    let mut out = Vec::new();
    for block in body {
        match block {
            Block::Par(p) if crate::lower::math::rules::are_rules(p) => out.push(block.clone()),
            Block::Align(crate::ir::Align::Center, inner) => out.extend(only_rules(inner)?),
            _ => return None,
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Rows of inference rules are set as one paragraph, with room between them.
pub(super) fn join_rules(body: &[Block]) -> Vec<Block> {
    use crate::lower::math::rules::are_rules;
    let mut out: Vec<Block> = Vec::new();
    for block in body {
        match (out.last_mut(), block) {
            (Some(Block::Par(before)), Block::Par(more))
                if are_rules(before) && are_rules(more) =>
            {
                before.push(Inline::Break);
                before.extend(more.iter().cloned());
            }
            _ => out.push(block.clone()),
        }
    }
    out
}

/// Whether nothing but text and formulas stands in it.
fn of_words(body: &[Block]) -> bool {
    body.iter().all(|b| match b {
        Block::Par(p) => !has_picture(p),
        Block::Equation(_) => true,
        Block::Align(_, inner) | Block::Boxed(inner) => of_words(inner),
        _ => false,
    })
}

/// What the formulas of a cell need in one piece, in em.
fn widest_formula(body: &[Block]) -> f64 {
    let one = |b: &Block| match b {
        Block::Equation(eq) => {
            let widths = eq.rows.iter().map(|r| f64::from(r.width) / 1000.0);
            widths.fold(0.0, f64::max)
        }
        Block::Align(_, inner) | Block::Boxed(inner) => widest_formula(inner),
        other => super::math::stiffest(std::slice::from_ref(other)),
    };
    body.iter().map(one).fold(0.0, f64::max)
}

fn minipage(width: f64, body: &str) -> String {
    format!(
        "\\begin{{minipage}}[t]{{{width:.2}\\linewidth}}\n\\centering\n{body}\n\\end{{minipage}}"
    )
}

fn has_picture(body: &[Inline]) -> bool {
    body.iter().any(|i| matches!(i, Inline::Graphic(_)))
}

fn first_sentence(caption: &Inlines) -> String {
    let text = crate::journals::parts::text_of(caption);
    match text.split_once(". ") {
        Some((first, _)) if first.len() > 15 => format!("{first}."),
        _ => text,
    }
}

/// The author's descriptions of the pictures.
fn alt_text(figure: &Figure) -> Option<String> {
    let mut found: Vec<&str> = Vec::new();
    let panels = figure.panels.iter().flat_map(|p| &p.body);
    for block in figure.body.iter().chain(panels) {
        if let Block::Graphic(Graphic { alt: Some(alt), .. }) = block {
            found.push(alt.trim());
        }
    }
    found.retain(|a| !a.is_empty());
    (!found.is_empty()).then(|| found.join(" "))
}

/// `(a)` or `b) as welded` below a picture, which is no note on it.
fn is_panel_mark(text: &[Inline]) -> bool {
    let text = crate::lower::front::text::plain(text);
    let mut chars = text.trim().trim_start_matches('(').chars();
    let letter = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
    letter && chars.next() == Some(')') && chars.count() < 40
}
