//! Formulas: packages, environments, long lines, numbers.

use super::numbers::{bare, Way};
use super::Writer;
use crate::ir::{Block, Break, BreakKind, Equation, EquationRow, Inline, MATH_PART, MATH_PART_END};

/// Commands that amsmath and amssymb do not have → the package that does.
const PACKAGES: &[(&str, &str, &[&str])] = &[
    ("mathrsfs", "", &["mathscr"]),
    ("slashed", "", &["slashed"]),
    ("cancel", "", &["cancel", "bcancel", "xcancel"]),
    ("nicefrac", "", &["nicefrac"]),
    ("adjustbox", "", &["adjustbox"]),
    ("xcolor", "", &["textcolor"]),
    ("pifont", "", &["ding"]),
    ("yhmath", "", &["wideparen"]),
    ("scalerel", "", &["bigtimes"]),
    ("graphicx", "", &["scalebox"]),
    (
        "mathtools",
        "",
        &[
            "underbracket",
            "overbracket",
            "xRightarrow",
            "xLeftarrow",
            "xleftrightarrow",
            "xLeftrightarrow",
            "xmapsto",
            "xhookrightarrow",
            "xhookleftarrow",
            "xrightleftharpoons",
            "xleftrightharpoons",
        ],
    ),
    (
        "esint",
        "",
        &[
            "oiint",
            "varointclockwise",
            "ointctrclockwise",
            "fint",
            "sqint",
        ],
    ),
    (
        "wasysym",
        "nointegrals",
        &[
            "astrosun",
            "female",
            "male",
            "CIRCLE",
            "varhexagon",
            "pentagon",
        ],
    ),
    (
        "stmaryrd",
        "",
        &[
            "llbracket",
            "rrbracket",
            "llparenthesis",
            "rrparenthesis",
            "lbag",
            "rbag",
            "obar",
            "obslash",
            "olessthan",
            "ogreaterthan",
            "boxast",
            "boxbar",
            "boxbox",
            "boxbslash",
            "boxcircle",
            "bindnasrepma",
            "interleave",
            "biginterleave",
            "sslash",
            "fatsemi",
            "talloblong",
            "bigsqcap",
            "mapsfrom",
            "longmapsfrom",
            "Mapsto",
            "Mapsfrom",
            "Longmapsto",
            "Longmapsfrom",
            "leftarrowtriangle",
            "rightarrowtriangle",
            "leftrightarrowtriangle",
            "lightning",
        ],
    ),
];

/// Commands that need a line in the preamble.
const DEFINITIONS: &[(&str, &str)] = &[
    // Blackboard 1, small calligraphic and slanted sans letters, from fonts
    // that every TeX installation has.
    (
        "mathbbm",
        "\\DeclareMathAlphabet{\\mathbbm}{U}{fplmbb}{m}{n}",
    ),
    (
        "mathpzc",
        "\\DeclareMathAlphabet{\\mathpzc}{OT1}{pzc}{m}{it}",
    ),
    (
        "mathsfit",
        "\\DeclareMathAlphabet{\\mathsfit}{T1}{cmss}{m}{sl}\n\
         \\SetMathAlphabet{\\mathsfit}{bold}{T1}{cmss}{bx}{sl}",
    ),
    (
        "xlongequal",
        "\\makeatletter\\providecommand{\\xlongequal}[2][]\
         {\\ext@arrow 0099{\\arrowfill@\\Relbar\\Relbar\\Relbar}{#1}{#2}}\\makeatother",
    ),
    // Curved brackets out of the pieces of a brace.
    (
        "overparen",
        "\\providecommand{\\overparen}[1]{\\mathop{\\vbox{\\ialign{##\\crcr\\noalign{\\kern3pt}\
         $\\setbox0\\hbox{$\\braceld$}\\braceld\\leaders\\vrule height\\ht0 depth0pt\\hfill\\bracerd$\\crcr\
         \\noalign{\\kern3pt\\nointerlineskip}$\\hfil\\displaystyle{#1}\\hfil$\\crcr}}}\\limits}",
    ),
    (
        "underparen",
        "\\providecommand{\\underparen}[1]{\\mathop{\\vtop{\\ialign{##\\crcr\
         $\\hfil\\displaystyle{#1}\\hfil$\\crcr\\noalign{\\kern3pt\\nointerlineskip}\
         $\\setbox0\\hbox{$\\braceld$}\\bracelu\\leaders\\vrule height\\ht0 depth0pt\\hfill\\braceru$\
         \\crcr\\noalign{\\kern3pt}}}}\\limits}",
    ),
    (
        "bigtimes",
        "\\DeclareMathOperator*{\\bigtimes}{\\scalerel*{\\times}{\\textstyle\\sum}}",
    ),
    (
        "iddots",
        "\\providecommand{\\iddots}{\\mathinner{\\mkern1mu\\raise1pt\\hbox{.}\\mkern2mu\
         \\raise4pt\\hbox{.}\\mkern2mu\\raise7pt\\vbox{\\kern7pt\\hbox{.}}\\mkern1mu}}",
    ),
];

/// What the maths fonts of mathptmx lack or print like something else, and
/// where Computer Modern has it.
const TIMES: &[(&str, &str, &str)] = &[
    (
        "jmath",
        "\\DeclareSymbolFont{cmletters}{OML}{cmm}{m}{it}",
        "\\mathord}{cmletters}{\"7C}",
    ),
    (
        "epsilon",
        "\\DeclareSymbolFont{cmletters}{OML}{cmm}{m}{it}",
        "\\mathord}{cmletters}{\"0F}",
    ),
    (
        "amalg",
        "\\DeclareSymbolFont{cmsymbols}{OMS}{cmsy}{m}{n}",
        "\\mathbin}{cmsymbols}{\"71}",
    ),
    (
        "coprod",
        "\\DeclareSymbolFont{cmlarge}{OMX}{cmex}{m}{n}",
        "\\mathop}{cmlarge}{\"60}",
    ),
];

/// Small blackboard letters: the bbm package where there is one, or else two
/// overlapping letters.
const SMALL_BLACKBOARD: &str = "\\IfFileExists{bbm.sty}{\\usepackage{bbm}}{}\n\
     \\newcommand{\\bbletter}[2]{\\rlap{$#1\\mathsf{#2}$}\\mkern1.7mu\\mathsf{#2}}\n\
     \\providecommand{\\mathbbm}[1]{\\mathord{\\mathpalette\\bbletter{#1}}}";

/// Whether `\mathbbm` holds a small letter.
fn small_blackboard(tex: &str) -> bool {
    tex.split("\\mathbbm{")
        .skip(1)
        .any(|rest| rest.starts_with(|c: char| c.is_ascii_lowercase()))
}

/// How the paper numbers its equations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Numbering {
    /// `(2.3)`: restarts in every section (level 1) or subsection (level 2);
    /// and what stands before the count.
    main: Option<(usize, String)>,
    /// The appendix does so, after its letter.
    appendix: Option<String>,
}

impl Writer<'_> {
    /// Finishes maths from the model: fills in text-level parts and loads the
    /// packages it needs.
    pub fn math(&mut self, tex: &str) -> String {
        let mut out = String::with_capacity(tex.len());
        let mut rest = tex;
        while let Some((before, after)) = rest.split_once(MATH_PART) {
            out.push_str(before);
            let (index, mut tail) = after.split_once(MATH_PART_END).unwrap_or((after, ""));
            let paper = self.paper;
            if let Some(part) = index
                .parse()
                .ok()
                .and_then(|i: usize| paper.math_parts.get(i))
            {
                let before = words_before(&out);
                let part = self.nested(part, &before, "");
                // `\textsc{…}` is text by itself.
                let lone = part
                    .strip_prefix("\\textsc{")
                    .and_then(|t| t.strip_suffix('}'))
                    .is_some_and(|t| !self.italic && !t.contains(['{', '}', '$']));
                if let (true, true, Some(rest)) =
                    (lone, out.ends_with("\\text{"), tail.strip_prefix('}'))
                {
                    out.truncate(out.len() - "\\text{".len());
                    tail = rest;
                }
                out.push_str(&part);
            }
            rest = tail;
        }
        out.push_str(rest);
        if self.italic && out.contains("\\text{") {
            // Words in a formula stay upright, but `\text` takes the font of
            // the sentence.
            out = out.replace("\\text{", "\\textup{");
        }
        self.load_for(&out);
        out
    }

    /// A formula in running text, dollars included. Whole phrases in it are
    /// text again, so that lines can end between their words.
    pub(super) fn inline_math(&mut self, tex: &str) -> String {
        let tex = self.math(tex);
        if tex.trim().is_empty() {
            return String::new();
        }
        if crate::write::measure::math(&tex) > LONG {
            self.define("\\setlength{\\emergencystretch}{3em} % for lines with long formulas");
        }
        let mut out = String::from("$");
        let mut rest = tex.as_str();
        while let Some((start, end, words)) = phrase(rest) {
            let mut before = unbroken(&rest[..start]);
            let mut gap = String::new();
            while let Some(space) = ["\\quad", "\\qquad", "\\enspace", "\\ ", "\\"]
                .iter()
                .find(|s| before.ends_with(**s))
            {
                before = before[..before.len() - space.len()].trim_end();
                if *space == "\\quad" || *space == "\\qquad" {
                    gap = format!("{space}{gap}");
                } else {
                    gap.push(' ');
                }
            }
            if !gap.trim().is_empty() && !words.starts_with(' ') {
                gap.push(' ');
            }
            let comma = before.ends_with(',') && !before.ends_with("\\,");
            if comma {
                before = before[..before.len() - 1].trim_end();
                gap.insert(0, ',');
            }
            out.push_str(before);
            if before.is_empty() {
                out.pop();
            } else {
                out.push('$');
            }
            let after = rest[end..].trim_start();
            let after = after
                .strip_prefix("\\allowbreak")
                .map_or(after, str::trim_start);
            out.push_str(&gap);
            if self.italic {
                out.push_str(&format!("\\textup{{{words}}}"));
            } else {
                out.push_str(words);
            }
            if after.starts_with(',') || after.starts_with('.') {
                out.push_str(&after[..1]);
                out.push_str(if after.len() > 1 { " $" } else { "$" });
                rest = after[1..].trim_start();
            } else {
                out.push('$');
                rest = after;
            }
        }
        out.push_str(rest);
        if rest.is_empty() {
            // The phrase came last.
            out.pop();
        } else {
            out.push('$');
        }
        out
    }

    /// Gives a class with mathptmx the signs in `text` that it lacks.
    pub(super) fn complete_times(&mut self, text: &str) {
        if self.journal.class != "ecca" {
            return;
        }
        for name in commands(text) {
            if name == "boldsymbol" {
                self.define(
                    "\\AtBeginDocument{\\let\\boldsymbol\\pmb} % mathptmx has no bold maths",
                );
            }
            if let Some((_, font, sign)) = TIMES.iter().find(|(n, ..)| *n == name) {
                self.define(font);
                self.define(&format!(
                    "\\let\\{name}\\relax\\DeclareMathSymbol{{\\{name}}}{{{sign}"
                ));
            }
        }
    }

    /// TeX has room for sixteen maths fonts; with many alphabets some letters
    /// have to come from the fonts for text.
    pub(super) fn share_alphabets(&mut self, texts: &[&str]) {
        const ALPHABETS: &[&str] = &[
            "mathbf", "mathit", "mathsf", "mathtt", "mathbb", "mathfrak", "mathscr", "mathbbm",
            "mathpzc", "mathsfit",
        ];
        const FROM_TEXT: &[(&str, &str)] = &[
            ("mathtt", "\\usefont{OT1}{cmtt}{m}{n}"),
            ("mathsf", "\\usefont{OT1}{cmss}{m}{n}"),
            ("mathfrak", "\\usefont{U}{euf}{m}{n}"),
            ("mathsfit", "\\usefont{T1}{cmss}{m}{sl}"),
        ];
        let used = |name: &&&str| {
            let command = format!("\\{name}{{");
            texts.iter().any(|t| t.contains(&command))
        };
        let mut count = ALPHABETS.iter().filter(used).count();
        for (name, font) in FROM_TEXT {
            if count > 4 && used(&name) && texts.iter().all(|t| plain_letters(t, name)) {
                self.define(&format!(
                    "\\renewcommand{{\\{name}}}[1]{{\\text{{{font}#1}}}} % saves a maths font"
                ));
                count -= 1;
            }
        }
    }

    pub(super) fn load_for(&mut self, tex: &str) {
        for name in commands(tex) {
            for (package, options, names) in PACKAGES {
                if names.contains(&name) {
                    self.need_with(package, options);
                }
            }
            if name.starts_with("up")
                && !matches!(
                    name,
                    "uparrow" | "updownarrow" | "uplus" | "upsilon" | "upshape"
                )
            {
                let known = !name.starts_with("upharpoon") && name != "upuparrows";
                if known {
                    self.need("upgreek");
                }
            }
            if name == "vec" && self.journal.class == "llncs" {
                // The class prints vectors in bold.
                self.option("orivec");
            }
            let small = name == "mathbbm" && self.preamble.iter().any(|l| l == SMALL_BLACKBOARD);
            for (command, line) in DEFINITIONS {
                if *command == name && !small {
                    self.define(line);
                }
            }
        }
        if small_blackboard(tex) {
            self.preamble
                .retain(|l| !l.starts_with("\\DeclareMathAlphabet{\\mathbbm}"));
            self.define(SMALL_BLACKBOARD);
        }
        if ["stmaryrd", "wasysym"]
            .iter()
            .all(|p| self.packages.contains_key(*p))
        {
            // Both packages have one; only this one works in maths.
            self.define(
                "\\let\\lightning\\relax\\DeclareMathSymbol{\\lightning}{\\mathord}{stmry}{\"20}",
            );
        }
    }

    /// Inference rules side by side, as many as the line has room for.
    pub(super) fn rules(&mut self, body: &[Inline]) -> String {
        let room = self.line_width() * self.column / 10.0;
        let mut lines: Vec<Vec<String>> = vec![Vec::new()];
        for inline in body {
            match inline {
                Inline::Math(tex) => {
                    let tex = &premises_below(tex, room).unwrap_or_else(|| tex.clone());
                    let mut rule = format!("${}$", self.math(tex));
                    // Names of rules and gaps are wider than estimated.
                    if rule_width(tex) > room * 0.6 {
                        self.need("adjustbox");
                        rule = format!("\\adjustbox{{max width=\\linewidth}}{{{rule}}}");
                    }
                    if let Some(line) = lines.last_mut() {
                        line.push(rule);
                    }
                }
                Inline::Break => lines.push(Vec::new()),
                _ => {}
            }
        }
        lines.retain(|l| !l.is_empty());
        if let [line] = lines.as_slice() {
            if let [rule] = line.as_slice() {
                return format!("{rule}\n");
            }
        }
        let lines: Vec<String> = lines.iter().map(|l| l.join("\\qquad\n")).collect();
        // Rules are too tall for the usual distance of lines, and a line that
        // cannot hold one more must be allowed to end early.
        let after = match self.in_box || self.in_float || self.in_table {
            true => "",
            false => "\\addvspace{\\medskipamount}\n",
        };
        format!(
            "{{\\parindent=0pt \\rightskip=0pt plus 1fil\n\\lineskiplimit=8pt \\lineskip=8pt\n{}\\par}}\n{after}",
            lines.join(" \\\\\n")
        )
    }

    /// Several rules with their names that the author set as a line of text.
    pub(super) fn gathered(&self, body: &[Inline]) -> Option<Vec<Inline>> {
        crate::lower::math::rules::gather(body, true)
    }

    /// A rule written as a fraction in the line that is too wide for the line.
    pub(super) fn wide_rule(&self, body: &[Inline]) -> Option<Vec<Inline>> {
        let room = self.line_width() / 10.0;
        let rule = crate::lower::math::rules::from_fraction(body)?;
        // Fractions in the line are set in small letters.
        matches!(rule.as_slice(), [Inline::Math(tex)] if rule_width(tex) * 0.7 > room * 0.85)
            .then_some(rule)
    }

    pub(super) fn equation(&mut self, eq: &Equation, out: &mut String) {
        if eq.rows.is_empty() {
            return;
        }
        // Text runs on around an equation, so no blank line before it.
        while out.ends_with("\n\n") {
            out.pop();
        }
        if self.in_table {
            let tex = self.math(&crate::lower::math::in_line(eq));
            let number = self.number_in_cell(eq);
            out.push_str(&format!("${tex}${number}\n"));
            return;
        }
        let mut page = self.page();
        page.line = page.line * self.column - self.list_indent();
        // Drawings do not get smaller with the letters.
        let drawing = format!("\\hbox{{{MATH_PART}");
        let drawn = eq.rows.iter().any(|r| r.tex.contains(&drawing));
        let em = if drawn {
            page.base.max(10.0)
        } else {
            page.base
        };
        let limit = ((page.line / em - 0.2) * 1000.0) as u32;
        if eq.per_row && eq.numbered && eq.rows.len() > 1 {
            self.numbered_rows(eq, limit, out);
            return;
        }

        let mut numbered = eq.numbered;
        let mut head = String::new();
        if let Some(label) = &eq.label {
            head = format!("\\label{{{}}}", self.label(label));
        }
        let alone = |n: &&str| !self.series.lettered && sub_number(n).is_some();
        let number = eq.number.as_deref().filter(|_| numbered);
        let mark = number.and_then(tag);
        // `(3a)` without a `(3b)`.
        let mark = mark.or_else(|| Some(bare(number.filter(alone)?)));
        let counts = numbered && !self.series.lettered;
        let mark = match mark {
            None if counts => match self.number(number, true) {
                Way::Counted(lines) => {
                    out.push_str(&lines);
                    None
                }
                Way::Tagged => number.map(bare),
            },
            mark => mark,
        };
        if let Some(tag) = mark {
            head = format!("\\tag{{{}}}{head}", self.tag(tag));
        } else if !numbered && !head.is_empty() {
            // Something may refer to it all the same.
            head.clear();
        }
        let room_for = numbered.then(|| number_room(eq.number.as_deref()));
        let line = page.line / page.base;
        let (body, env) = match eq.rows.as_slice() {
            [row] => {
                let room = if numbered {
                    limit - number_room(eq.number.as_deref())
                } else {
                    limit
                };
                // Broken lines do not give way as a formula by itself does.
                let lines_room = match row.width > room {
                    true => room - room / 50,
                    false => room,
                };
                // No line ends inside `cases` or a matrix, whose width is a guess.
                let block = row.tex.contains("\\begin{") && row.width > room * 4 / 5;
                match broken(row, lines_room) {
                    Some(_) if block && self.in_list > 0 && row.width <= room * 5 / 4 => {
                        (shrunk(&row.tex, room_for, line), "equation")
                    }
                    Some(b) if block && self.in_list > 0 => (
                        shrunk(&surround("aligned", &b.lines), room_for, line),
                        "equation",
                    ),
                    // Nearly all of it stands on one line, or it breaks inside
                    // brackets: rather a little smaller.
                    Some(b)
                        if row.width <= b.widest * 23 / 20
                            && (b.wide || row.width <= room * 23 / 20)
                            || b.inner && row.width <= room * 23 / 20
                            || b.product && row.width <= limit.min(room * 23 / 20) =>
                    {
                        (shrunk(&row.tex, room_for, line), "equation")
                    }
                    // One of the pieces has no place to break.
                    Some(Broken {
                        lines, wide: true, ..
                    }) => (
                        shrunk(&surround("aligned", &lines), room_for, line),
                        "equation",
                    ),
                    Some(Broken { lines, .. }) => (surround("split", &lines), "equation"),
                    None if row.width > room || block && self.in_list > 0 => {
                        (shrunk(&row.tex, room_for, line), "equation")
                    }
                    None => (row.tex.clone(), "equation"),
                }
            }
            rows => {
                let (lines, columns) = spread(rows, limit);
                let inner = match columns {
                    0 => "gathered",
                    1 => "split",
                    _ => "aligned",
                };
                let total: u32 = (0..=columns)
                    .filter_map(|c| {
                        let cells = rows.iter().filter_map(|r| r.cells.get(c));
                        cells.map(|c| c.width).max()
                    })
                    .sum();
                let wide = columns > 1 && total > limit * 19 / 20;
                if let Some(lines) = wide.then(|| stacked(rows, limit)).flatten() {
                    (surround("split", &lines), "equation")
                } else if let Some(lines) = wide.then(|| remarks(rows, limit * 94 / 100)).flatten()
                {
                    (surround("split", &lines), "equation")
                } else if let Some(lines) = (columns == 1 && widest(rows, limit) > limit * 23 / 20)
                    .then(|| hanging(rows, limit, true))
                    .flatten()
                {
                    (surround("split", &lines), "equation")
                } else if wide || (columns < 2 && widest(rows, limit) > limit * 53 / 50) {
                    let inner = if columns == 1 { "aligned" } else { inner };
                    (shrunk(&surround(inner, &lines), room_for, line), "equation")
                } else if columns < 2 && widest(rows, limit) > limit * 47 / 50 {
                    // Widths are estimates; this does nothing to what fits.
                    let inner = if columns == 1 { "aligned" } else { inner };
                    let body = surround(inner, &lines);
                    self.need("adjustbox");
                    (
                        format!(
                            "\\adjustbox{{max width=\\columnwidth}}{{%\n$\\displaystyle {body}$}}"
                        ),
                        "equation",
                    )
                } else if numbered {
                    (surround(inner, &lines), "equation")
                } else {
                    // `align` would push remarks out to the margin.
                    match columns {
                        0 => (lines.join(" \\\\\n"), "gather"),
                        1 => (lines.join(" \\\\\n"), "align"),
                        _ if lines.len() > 9 => (lines.join(" \\\\\n"), "align"),
                        _ => (surround(inner, &lines), "equation"),
                    }
                }
            }
        };
        let mut body = self.math(&body);
        if self.in_list > 0 && body.starts_with("\\adjustbox{max width=") {
            // The line of a list is shorter than the column.
            body = body.replacen("\\columnwidth", "\\linewidth", 1);
        }
        if head.contains("\\tag") {
            numbered = true;
        }
        let star = if numbered { "" } else { "*" };
        out.push_str(&format!(
            "\\begin{{{env}{star}}}{head}\n{body}\n\\end{{{env}{star}}}\n"
        ));
        if eq.ends_par {
            out.push('\n');
        }
    }

    /// How far the items of the open lists are set in, in points.
    fn list_indent(&self) -> f64 {
        let (first, next) = match self.journal.class {
            "IEEEtran" => (22.0, 19.0),
            "acmart" => (25.0, 9.0),
            "elsarticle" => (29.0, 26.0),
            "llncs" => (17.0, 17.0),
            _ => (25.0, 22.0),
        };
        match self.in_list.min(4) {
            0 => 0.0,
            depth => first + next * (depth - 1) as f64,
        }
    }

    /// A cell has no room for a display, but its number counts all the same.
    fn number_in_cell(&mut self, eq: &Equation) -> String {
        let number = eq.number.as_deref();
        let typed = number.is_some_and(|n| n.starts_with("\\tag{"));
        if !eq.numbered || eq.per_row || typed {
            return String::new();
        }
        let mark = number.and_then(tag).or_else(|| {
            let part = number.filter(|n| sub_number(n).is_some())?;
            Some(bare(part))
        });
        let way = match mark {
            Some(_) => Way::Tagged,
            None => self.number(number, true),
        };
        let lines = match way {
            Way::Counted(lines) => lines,
            Way::Tagged => {
                let mark = self.tag(mark.or(number.map(bare)).unwrap_or_default());
                return format!("\\quad({mark})");
            }
        };
        let label = match &eq.label {
            Some(label) => format!("\\label{{{}}}", self.label(label)),
            None => String::new(),
        };
        format!(
            "\\quad{}\\refstepcounter{{equation}}{label}(\\theequation)",
            lines.replace('\n', "")
        )
    }

    /// Rows with numbers of their own.
    fn numbered_rows(&mut self, eq: &Equation, limit: u32, out: &mut String) {
        let columns = eq.rows.iter().map(|r| points(&r.tex)).max().unwrap_or(0);
        let mut label = eq.label.clone();
        // `(1a)`, `(1b)`, …
        let dots = self.series.dotted && dotted(eq).is_some();
        let letters = dots || lettered(eq);
        let mut fuller = None;
        if letters {
            let first = eq.rows.iter().find(|r| r.numbered);
            let first = first.and_then(|r| r.number.as_deref()).map(bare);
            let whole = first.and_then(|n| match dots {
                true => n.split_once('.').map(|(whole, _)| whole),
                false => sub_number(n).map(|(whole, _)| whole),
            });
            fuller = whole.and_then(|w| fuller_number(eq, w));
            let start = self.whole_number(fuller.or(whole));
            out.push_str(&start);
        }
        let mut lines = Vec::new();
        let mut first = !letters;
        for row in &eq.rows {
            let mut parts = match columns {
                0 => vec![row.tex.clone()],
                _ => broken_aligned(
                    row,
                    limit.saturating_sub(number_room(row.number.as_deref())),
                )
                .unwrap_or_else(|| vec![row.tex.clone()]),
            };
            let count = parts.len();
            for (i, part) in parts.iter_mut().enumerate() {
                if !row.numbered || i + 1 < count {
                    part.push_str(" \\notag");
                    continue;
                }
                let typed = row.number.as_deref().filter(|n| n.starts_with("\\tag{"));
                let mut mark = typed.and_then(tag);
                if mark.is_none() && !letters {
                    let number = row.number.as_deref();
                    match self.number(number, std::mem::take(&mut first)) {
                        Way::Counted(lines) => out.push_str(&lines),
                        Way::Tagged => mark = number.map(bare),
                    }
                }
                if let Some(tag) = mark {
                    part.push_str(&format!(" \\tag{{{}}}", self.tag(tag)));
                }
                let own = row
                    .label
                    .clone()
                    .or_else(|| if letters { None } else { label.take() });
                if let Some(own) = own {
                    part.push_str(&format!(" \\label{{{}}}", self.label(&own)));
                }
            }
            lines.extend(parts);
        }
        let env = match columns {
            0 => "gather",
            1 => "align",
            // `align` would push remarks out to the margin.
            _ => "alignat",
        };
        let pairs = match columns {
            0 | 1 => String::new(),
            _ => format!("{{{}}}", columns / 2 + 1),
        };
        let body = self.math(&lines.join(" \\\\\n"));
        let mut text = format!("\\begin{{{env}}}{pairs}\n{body}\n\\end{{{env}}}\n");
        if letters {
            let label = match label {
                Some(label) => format!("\\label{{{}}}", self.label(&label)),
                None => String::new(),
            };
            let form = match dots {
                true => "\\renewcommand{\\theequation}{\\theparentequation.\\arabic{equation}}\n",
                false if fuller.is_some() => "\\renewcommand{\\theequation}{\\arabic{parentequation}\\alph{equation}} % without the letter, as in the paper\n",
                false => "",
            };
            text = format!("\\begin{{subequations}}{label}\n{form}{text}\\end{{subequations}}\n");
        }
        out.push_str(&text);
        if eq.ends_par {
            out.push('\n');
        }
    }

    /// The 3 of `(3a)`, `(3b)`, …: what comes before `\begin{subequations}`.
    pub(super) fn start_of_run(&mut self, block: &Block) -> String {
        let Block::Equation(eq) = block else {
            return String::new();
        };
        let number = eq.number.as_deref().and_then(sub_number);
        self.whole_number(number.map(|(whole, _)| whole))
    }

    fn whole_number(&mut self, number: Option<&str>) -> String {
        match self.number(number, true) {
            Way::Counted(lines) => lines,
            Way::Tagged => String::new(),
        }
    }

    fn tag(&mut self, tag: &str) -> String {
        let tag = tag.trim();
        if tag.starts_with('\\') || tag.ends_with('\'') {
            return format!("${}$", tag.replace("\\star\\star", "{\\star}{\\star}"));
        }
        let mut out = String::new();
        for c in tag.chars() {
            match crate::lower::math::symbols::symbol(c) {
                Some(tex) if !c.is_ascii() || c == '*' => out.push_str(&format!("${tex}$")),
                _ => {
                    let text = self.text(&c.to_string());
                    out.push_str(&text);
                }
            }
        }
        out
    }

    /// Looks at all equation numbers and picks the LaTeX way to get them.
    pub(super) fn number_equations(&mut self) {
        let mut seen = Seen::default();
        seen.blocks(&self.paper.body);
        self.series.dotted = seen.counts_rows();
        let numbering = seen.decide();
        for (whole, row, dots) in seen.shared {
            if dots && self.series.dotted {
                continue;
            }
            let row = self.label(&row);
            self.labels.insert(whole, row);
        }
        if let Some((level, sep)) = &numbering.main {
            let lines = self.numbers_by_section(*level, sep);
            lines.lines().for_each(|l| self.define(l));
        }
        self.appendix_sep = numbering.appendix;
    }
}

/// Finds a phrase of three words or more in the outer level of a formula:
/// where its `\text` starts and ends, and what it says.
fn phrase(tex: &str) -> Option<(usize, usize, &str)> {
    let bytes = tex.as_bytes();
    let (mut depth, mut inner) = (0i32, 0i32);
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                let rest = &tex[i..];
                let open = ["\\text{", "\\textup{"]
                    .iter()
                    .find(|c| rest.starts_with(**c));
                if rest.starts_with("\\begin{") || rest.starts_with("\\left") {
                    inner += i32::from(!rest.starts_with("\\leftarrow"));
                } else if rest.starts_with("\\end{") || rest.starts_with("\\right") {
                    inner -= i32::from(!rest.starts_with("\\rightarrow"));
                } else if let (Some(open), 0, 0) = (open, depth, inner) {
                    let from = i + open.len();
                    let to = from + closing(&tex[from..])?;
                    let words = &tex[from..to];
                    let raised = tex[to + 1..].trim_start().starts_with(['^', '_']);
                    if words.split_whitespace().count() >= 3 && !raised {
                        return Some((i, to + 1, words));
                    }
                    i = to;
                }
                i += 1;
            }
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    None
}

/// The words a piece of text in a formula goes on from, as in
/// `\text{by Eq.} \eqref{…}`. Without any, it is still no start of a sentence.
fn words_before(tex: &str) -> String {
    let tex = tex.strip_suffix("\\text{").unwrap_or(tex).trim_end();
    tex.strip_suffix('}')
        .and_then(|t| t.rsplit_once("\\text{"))
        .map(|(_, words)| words.trim())
        .filter(|words| !words.is_empty() && !words.contains(['{', '}']))
        .map_or_else(|| "x ".into(), |words| format!("{words} "))
}

/// Without a place to break at the end.
fn unbroken(tex: &str) -> &str {
    let tex = tex.trim_end();
    tex.strip_suffix("\\allowbreak").map_or(tex, str::trim_end)
}

/// Where the brace closes that is open at the start of `tex`.
fn closing(tex: &str) -> Option<usize> {
    let mut depth = 0;
    let mut escaped = false;
    for (i, c) in tex.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '{' => depth += 1,
            '}' if depth == 0 => return Some(i),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// From this width on, in em, a formula in running text may not fit the line.
const LONG: f64 = 6.0;

/// Room for the number next to it.
const NUMBER: u32 = 2_500;

/// The room that a number and the least gap before it take, in thousandths of
/// an em.
fn number_room(number: Option<&str>) -> u32 {
    let width = |c: char| match c {
        '(' | ')' => 390,
        '.' | ',' | '-' => 280,
        c if c.is_uppercase() => 750,
        _ => 500,
    };
    let bare = number.map_or("", bare);
    let whole = bare.chars().map(width).sum::<u32>() + 2 * 390 + 1_000;
    match whole {
        0..=2_800 => NUMBER,
        _ if bare.contains('\\') => NUMBER,
        _ => whole,
    }
}

/// How wide a formula with fractions is, in em.
pub fn rule_width(tex: &str) -> f64 {
    let Some((before, rest)) = tex.split_once("\\dfrac{") else {
        return super::measure::math(tex);
    };
    let parts = closing(rest).and_then(|end| {
        let below = rest[end + 1..].strip_prefix('{')?;
        let last = closing(below)?;
        Some((&rest[..end], &below[..last], &below[last + 1..]))
    });
    let Some((above, below, after)) = parts else {
        return super::measure::math(tex);
    };
    // A name above the rule takes no room beside it.
    let before = match before.starts_with("\\begin{array}") {
        true => 0.0,
        false => super::measure::math(before),
    };
    before + rule_width(above).max(rule_width(below)) + rule_width(after)
}

/// The widest piece of a formula in the text that no line can break, in em.
pub fn stiff(tex: &str) -> f64 {
    let text = tex.trim();
    let large = text.starts_with("\\displaystyle");
    let mut widest: f64 = 0.0;
    let (mut depth, mut from) = (0i32, 0);
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            '\\' => {
                let rest = &text[i + 1..];
                let len = rest.find(|c: char| !c.is_ascii_alphabetic());
                let len = len
                    .unwrap_or(rest.len())
                    .max(rest.chars().next().map_or(0, char::len_utf8));
                let name = &rest[..len];
                while chars.peek().is_some_and(|(j, _)| *j < i + 1 + len) {
                    chars.next();
                }
                match name {
                    "left" | "begin" => depth += 1,
                    "right" | "end" => depth -= 1,
                    _ if depth == 0 && BREAKS.contains(&name) => {
                        widest = widest.max(natural(&text[from..i], large));
                        from = i;
                    }
                    _ => {}
                }
            }
            '=' | '+' | '-' | '<' | '>' if depth == 0 => {
                widest = widest.max(natural(&text[from..i], large));
                from = i;
            }
            _ => {}
        }
    }
    widest.max(natural(&text[from..], large))
}

/// Whether a formula may be wider than its column. Where it could not break in
/// any case, a doubt is enough: what fits stays as it is.
pub fn sticks_out(tex: &str, room: f64) -> bool {
    let stiff = stiff(tex);
    let whole = natural(tex, tex.trim_start().starts_with("\\displaystyle"));
    stiff > room || stiff > room * 0.65 && stiff > whole * 0.9
}

/// Whether a text is one formula that stays on one line.
pub fn in_one_piece(body: &[Block]) -> bool {
    match body {
        [Block::Align(_, inner)] => in_one_piece(inner),
        [Block::Par(p)] => {
            matches!(p.as_slice(), [Inline::Math(tex)] if stiff(tex) > 0.9 * natural(tex, true))
        }
        _ => false,
    }
}

/// Relations and operators behind which a line of text may end.
const BREAKS: &[&str] = &[
    "leq",
    "geq",
    "le",
    "ge",
    "to",
    "in",
    "approx",
    "equiv",
    "sim",
    "simeq",
    "neq",
    "mid",
    "times",
    "cdot",
    "pm",
    "cup",
    "cap",
    "vdash",
    "models",
    "subset",
    "subseteq",
    "Rightarrow",
    "implies",
    "rightarrow",
    "longrightarrow",
    "mapsto",
    "allowbreak",
    "wedge",
    "vee",
    "land",
    "lor",
    "iff",
];

/// The width of a formula in which the parts of a fraction stand on each
/// other. Fractions in a line are set in small letters.
fn natural(tex: &str, large: bool) -> f64 {
    let Some(at) = tex.find("frac{") else {
        return super::measure::math(tex);
    };
    let (before, rest) = (&tex[..at], &tex[at + "frac{".len()..]);
    let scale = if large || before.ends_with("\\d") {
        1.0
    } else {
        0.7
    };
    let parts = closing(rest).and_then(|end| {
        let below = rest[end + 1..].strip_prefix('{')?;
        let last = closing(below)?;
        Some((&rest[..end], &below[..last], &below[last + 1..]))
    });
    let Some((above, below, after)) = parts else {
        return super::measure::math(tex);
    };
    let before = before.trim_end_matches(['d', 't', '\\']);
    super::measure::math(before)
        + natural(above, false).max(natural(below, false)) * scale
        + natural(after, large)
}

/// The widest piece in a text that no line can break, in em.
pub fn stiffest(body: &[Block]) -> f64 {
    let one = |block: &Block| match block {
        Block::Par(p) => p.iter().map(stiff_inline).fold(0.0, f64::max),
        Block::Align(_, inner) | Block::Boxed(inner) => stiffest(inner),
        _ => 0.0,
    };
    body.iter().map(one).fold(0.0, f64::max)
}

fn stiff_inline(inline: &Inline) -> f64 {
    match inline {
        Inline::Math(tex) => stiff(tex),
        Inline::Strong(b) | Inline::Emph(b) | Inline::Colored(_, b) => {
            b.iter().map(stiff_inline).fold(0.0, f64::max)
        }
        _ => 0.0,
    }
}

/// The length of a command that sets two premises apart.
fn wide_space(tex: &str) -> Option<usize> {
    for space in ["\\quad", "\\qquad"] {
        if tex.starts_with(space) {
            return Some(space.len());
        }
    }
    let (width, _) = tex.strip_prefix("\\hspace{")?.split_once('}')?;
    let em: f64 = width.strip_suffix("em")?.parse().ok()?;
    (em >= 1.0).then_some("\\hspace{}".len() + width.len())
}

/// The premises of a rule that is too wide for the line on several lines.
fn premises_below(tex: &str, room: f64) -> Option<String> {
    let whole = rule_width(tex);
    let (before, rest) = tex.split_once("\\dfrac{")?;
    let end = closing(rest)?;
    let above = &rest[..end];
    let wide = super::measure::math(above);
    // The name beside it keeps its room.
    let room = room - (whole - wide).max(0.0) - 0.5;
    // A little smaller still reads well, and the rule keeps its form.
    if wide <= room * 1.2 || above.contains("frac{") || above.contains("\\begin{") {
        return None;
    }
    let mut premises = Vec::new();
    let (mut depth, mut from) = (0i32, 0);
    for (i, c) in above.char_indices() {
        match c {
            '{' if !above[..i].ends_with('\\') => depth += 1,
            '}' if !above[..i].ends_with('\\') => depth -= 1,
            '\\' if depth == 0 && i >= from => {
                if let Some(len) = wide_space(&above[i..]) {
                    premises.push(above[from..i].trim());
                    from = i + len;
                }
            }
            _ => {}
        }
    }
    premises.push(above[from..].trim());
    let mut lines: Vec<String> = Vec::new();
    for premise in premises {
        match lines.last_mut() {
            Some(line)
                if super::measure::math(line) + 1.0 + super::measure::math(premise) <= room =>
            {
                line.push_str(" \\quad ");
                line.push_str(premise);
            }
            // `\\\\[` would ask for a distance.
            _ if premise.starts_with('[') => lines.push(format!("{{}}{premise}")),
            _ => lines.push(premise.to_string()),
        }
    }
    (lines.len() > 1).then(|| {
        format!(
            "{before}\\dfrac{{\\begin{{array}}{{@{{}}c@{{}}}}\n{}\n\\end{{array}}{}",
            lines.join(" \\\\\n"),
            &rest[end..]
        )
    })
}

/// The last resort for a formula that is too wide and has no place to break.
/// `line`: how wide a line is, in em.
fn shrunk(tex: &str, number: Option<u32>, line: f64) -> String {
    let share = match number {
        None => 0.92,
        // The number stays on the line.
        Some(NUMBER) => 0.88,
        Some(room) => 0.88_f64.min(1.0 - (f64::from(room) / 1000.0 + 0.3) / line),
    };
    format!("\\adjustbox{{max width={share:.2}\\columnwidth}}{{%\n$\\displaystyle {tex}$}}")
}

/// Whether an alphabet sets only letters and digits, and none of them bold.
fn plain_letters(text: &str, name: &str) -> bool {
    let command = format!("\\{name}{{");
    text.split(&command).skip(1).all(|rest| {
        let inner = rest.split('}').next().unwrap_or("").replace("\\_", "");
        inner.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ')
    }) && !text.contains(&format!("\\boldsymbol{{{command}"))
}

/// Names of the commands in a piece of LaTeX.
fn commands(tex: &str) -> Vec<&str> {
    tex.split('\\')
        .skip(1)
        .map(|part| {
            let end = part
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(part.len());
            &part[..end]
        })
        .filter(|name| !name.is_empty())
        .collect()
}

fn surround(env: &str, lines: &[String]) -> String {
    format!(
        "\\begin{{{env}}}\n{}\n\\end{{{env}}}",
        lines.join(" \\\\\n")
    )
}

/// Alignment points of a row, not counting those inside inner arrays.
fn points(tex: &str) -> usize {
    top_level_points(tex).len()
}

fn top_level_points(tex: &str) -> Vec<usize> {
    let mut depth = 0i32;
    let mut out = Vec::new();
    let bytes = tex.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                if tex[i..].starts_with("\\begin{") {
                    depth += 1;
                } else if tex[i..].starts_with("\\end{") {
                    depth -= 1;
                }
                i += 1;
            }
            b'{' => depth += 1,
            b'}' => depth -= 1,
            b'&' if depth == 0 => out.push(i),
            _ => {}
        }
        i += 1;
    }
    out
}

/// Prints rows, breaking the ones that are too long. Also returns the largest
/// number of alignment points.
fn spread(rows: &[EquationRow], limit: u32) -> (Vec<String>, usize) {
    let columns = rows.iter().map(|r| points(&r.tex)).max().unwrap_or(0);
    let left = |r: &EquationRow| r.cells.first().map_or(0, |c| c.width);
    let widest = rows.iter().map(left).max().unwrap_or(0);
    // Everything starts where the widest left side ends.
    let shift = |r: &EquationRow| widest.saturating_sub(left(r));
    let wide = rows.iter().any(|r| r.width + shift(r) > limit);
    // Widths are estimates: a row that nothing breaks needs some room to spare.
    let whole = |r: &EquationRow| {
        r.width + shift(r) > limit * 24 / 25
            && broken_aligned(r, limit.saturating_sub(shift(r))).is_none()
    };
    if columns == 1 && (wide && widest > limit / 3 || widest > limit / 6 && rows.iter().any(whole))
    {
        if let Some(lines) = hanging(rows, limit, false) {
            return (lines, columns);
        }
    }
    let mut lines = Vec::new();
    for row in rows {
        match if columns == 1 {
            broken_aligned(row, limit.saturating_sub(shift(row)))
        } else {
            None
        } {
            Some(parts) => lines.extend(parts),
            None => lines.push(row.tex.clone()),
        }
    }
    (lines, columns)
}

/// Long left sides: what does not fit beside them goes under them.
/// `inside`: also where that breaks inside brackets.
fn hanging(rows: &[EquationRow], limit: u32, inside: bool) -> Option<Vec<String>> {
    let mut lines = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let [point] = top_level_points(&row.tex)[..] else {
            return None;
        };
        let (left, right) = (row.tex[..point].trim(), &row.tex[point + 1..]);
        let [before, after] = row.cells[..] else {
            return None;
        };
        let goes_on = |r: &EquationRow| r.tex.trim_start().starts_with('&');
        let hangs = left.is_empty() || rows.get(i + 1).is_some_and(goes_on) || row.width > limit;
        if (i == 0 && left.is_empty()) || before.width > limit {
            return None;
        }
        if !hangs {
            lines.push(format!("& {left} {}", unspaced(right)));
            continue;
        }
        // `a = & b`: the relation goes with what follows.
        let goes_on = left.is_empty() && unspaced(right).starts_with(['-', '+']);
        let (left, sign) = match after.sign || goes_on {
            true => (left, ""),
            false => left.split_at(trailing_sign(left)?),
        };
        let room = limit.saturating_sub(if inside { 1500 } else { 2500 });
        let parts = fold(row, point + 1, before.width, room);
        let ends = parts.iter().skip(1).map(|p| p.before).chain([row.width]);
        let fits = |(p, end): (&Line, u32)| {
            (inside || !splits(p.kind)) && end.saturating_sub(p.before) <= room
        };
        if !parts.iter().zip(ends).all(fits) {
            return None;
        }
        if !left.is_empty() {
            lines.push(format!("& {left}"));
        }
        let kinds: Vec<BreakKind> = parts.iter().map(|p| p.kind).collect();
        let parts = parts.iter().enumerate().map(|(i, part)| {
            let space = match part.kind {
                BreakKind::Relation => "\\quad",
                _ => "\\qquad",
            };
            let text = unspaced(&row.tex[part.from..part.to]);
            match sign {
                "" => format!("&{space} {text}"),
                sign if i == 0 => format!("&\\quad {sign} {text}"),
                _ => format!("&\\qquad {text}"),
            }
        });
        lines.extend(reopened(parts.collect(), &kinds));
    }
    Some(lines)
}

/// Where the relation starts with which a left side ends: `a ={}`.
fn trailing_sign(left: &str) -> Option<usize> {
    let text = left.strip_suffix("{}")?.trim_end();
    if text.ends_with(['=', '<', '>']) {
        let text = &text[..text.len() - 1];
        return Some(text.strip_suffix(':').unwrap_or(text).len());
    }
    let at = text.rfind('\\')?;
    let name = &text[at + 1..];
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic())).then_some(at)
}

/// How wide rows with an alignment point are after all breaks.
fn widest(rows: &[EquationRow], limit: u32) -> u32 {
    let left = |r: &EquationRow| r.cells.first().map_or(0, |c| c.width);
    let widest = rows.iter().map(left).max().unwrap_or(0);
    let right = |r: &EquationRow| {
        let room = limit.saturating_sub(widest);
        match top_level_points(&r.tex)[..] {
            _ if r.breaks.is_empty() => r.width.saturating_sub(left(r)),
            [point] => widest_line(&fold(r, point + 1, left(r), room), r),
            _ => 0,
        }
    };
    widest + rows.iter().map(right).max().unwrap_or(0)
}

/// `a &= b & & \\text{for all } n`: remarks go below what they are about, where
/// there is no room beside it.
fn remarks(rows: &[EquationRow], limit: u32) -> Option<Vec<String>> {
    let cell = |r: &EquationRow, i: usize| r.cells.get(i).map_or(0, |c| c.width);
    let left = rows.iter().map(|r| cell(r, 0)).max().unwrap_or(0);
    let mut out = Vec::new();
    for row in rows {
        let mut points = top_level_points(&row.tex);
        points.push(row.tex.len());
        let part = |i: usize| -> &str {
            let from = i
                .checked_sub(1)
                .map_or(0, |i| points.get(i).map_or(0, |p| p + 1));
            points.get(i).map_or("", |to| row.tex[from..*to].trim())
        };
        if points.len() > 4 || points.len() < 2 {
            return None;
        }
        let remark = match (unspaced(part(2)), unspaced(part(3))) {
            ("", remark) | (remark, "") => remark,
            _ => return None,
        };
        if row.cells.iter().skip(2).any(|c| c.sign) {
            return None;
        }
        let end = points[1];
        let pair = EquationRow {
            tex: row.tex[..end].trim_end().to_string(),
            cells: row.cells.iter().take(2).cloned().collect(),
            width: cell(row, 0) + cell(row, 1),
            breaks: row.breaks.iter().filter(|b| b.at < end).copied().collect(),
            ..row.clone()
        };
        let room = limit.saturating_sub(left - cell(row, 0));
        match broken_aligned(&pair, room) {
            Some(lines) => out.extend(lines),
            None => out.push(pair.tex.clone()),
        }
        let width = left + cell(row, 1) + cell(row, 2) + cell(row, 3) + 1000;
        match (remark, out.last_mut()) {
            ("", _) => {}
            (_, Some(line)) if width <= limit => {
                line.push_str(&format!(" \\quad {remark}"));
            }
            _ => out.push(format!("&\\quad {remark}")),
        }
    }
    Some(out)
}

/// `a &= b, & c &= d` with too little room: one statement below the other.
fn stacked(rows: &[EquationRow], limit: u32) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for row in rows {
        let mut cells = Vec::new();
        let mut from = 0;
        for at in top_level_points(&row.tex) {
            cells.push(&row.tex[from..at]);
            from = at + 1;
        }
        cells.push(&row.tex[from..]);
        for (i, pair) in cells.chunks(2).enumerate() {
            let [left, right] = pair else { return None };
            let sign = row.cells.get(2 * i + 1).is_some_and(|c| c.sign);
            let both = row.cells.iter().skip(2 * i).take(2);
            let width = both.map(|c| c.width).sum::<u32>();
            if unspaced(left).is_empty() || !sign || width > limit {
                return None;
            }
            out.push(format!("{} &{}", unspaced(left), right.trim()));
        }
    }
    Some(out)
}

/// A long row with one alignment point: everything after it wraps.
fn broken_aligned(row: &EquationRow, limit: u32) -> Option<Vec<String>> {
    if row.width <= limit {
        return None;
    }
    let point = match top_level_points(&row.tex)[..] {
        [point] => point,
        _ => return None,
    };
    let start = point + 1;
    let left = row.cells.first().map_or(0, |c| c.width);
    let lines = fold(row, start, left, limit.saturating_sub(left));
    if lines.len() < 2 {
        return None;
    }
    let kinds: Vec<BreakKind> = lines.iter().map(|l| l.kind).collect();
    let lines = lines.iter().enumerate().map(|(i, line)| match i {
        0 => row.tex[..line.to].trim().to_string(),
        _ => line.aligned(row, limit),
    });
    Some(reopened(lines.collect(), &kinds))
}

/// The widest of the lines of a broken row.
fn widest_line(lines: &[Line], row: &EquationRow) -> u32 {
    let ends = lines.iter().skip(1).map(|l| l.before).chain([row.width]);
    let widths = lines
        .iter()
        .zip(ends)
        .map(|(line, end)| end.saturating_sub(line.before) + u32::from(indented(line.kind)) * 1000);
    widths.max().unwrap_or(0)
}

/// A formula on several lines.
struct Broken {
    lines: Vec<String>,
    widest: u32,
    /// Whether a line is still too wide.
    wide: bool,
    /// Whether it breaks inside brackets.
    inner: bool,
    /// Whether it breaks between two factors, where no sign shows that it goes on.
    product: bool,
}

/// Breaks a long one-line formula, for `split`.
fn broken(row: &EquationRow, limit: u32) -> Option<Broken> {
    if row.width <= limit || row.breaks.is_empty() {
        return None;
    }
    let relation = row.breaks.iter().find(|b| b.kind == BreakKind::Relation);
    let clause = row.breaks.iter().find(|b| b.kind == BreakKind::Clause);
    // Everything lines up at the first relation, unless that comes late.
    let anchor = relation
        .filter(|r| r.width <= limit * 9 / 20 && clause.is_none_or(|c| c.at > r.at))
        .copied();
    let (lines, anchor) = {
        // A line that is a little too wide shrinks, which is better than a
        // break inside brackets.
        let most = |room: u32| room * 23 / 20;
        let cost = |lines: &[Line], room: u32| {
            let ends = lines.iter().skip(1).map(|l| l.before).chain([row.width]);
            lines
                .iter()
                .zip(ends)
                .map(|(l, end)| {
                    let wide = match end.saturating_sub(l.before) {
                        w if w > most(room) => 4,
                        w if w > room => 2,
                        _ => 0,
                    };
                    let kind = match l.kind {
                        BreakKind::Inner | BreakKind::Argument => 3,
                        BreakKind::Deep => 5,
                        BreakKind::Tall(..) => 2,
                        BreakKind::Factor => 1,
                        BreakKind::Relation if strands(row, l.from) => 2,
                        _ => 0,
                    };
                    1 + wide + kind
                })
                .sum::<u32>()
        };
        let best = |start: usize, offset: u32, room: u32| {
            let lines = fold(row, start, offset, room);
            let loose = fold(row, start, offset, most(room));
            match cost(&loose, room) < cost(&lines, room) {
                true => loose,
                false => lines,
            }
        };
        let plain = || best(0, 0, limit.saturating_sub(1000));
        match anchor {
            Some(first) => {
                let room = limit - first.width;
                let lines = best(first.at, first.width, room);
                let other = plain();
                if cost(&other, limit - 1000) < cost(&lines, room) {
                    (other, None)
                } else {
                    (lines, anchor)
                }
            }
            None => (plain(), None),
        }
    };
    if lines.len() < 2 {
        return None;
    }
    // Formulas of their own that cannot line up at their relations start
    // together, rather than one inside the other.
    let own = lines.iter().skip(1).all(|l| l.kind == BreakKind::Clause)
        && lines
            .iter()
            .skip(1)
            .any(|l| l.aligned(row, limit).starts_with("&\\quad"));
    // A long left side pushes the other lines to the right.
    let pushed = anchor.is_some_and(|a| {
        let ends = lines.iter().skip(1).map(|l| l.before).chain([row.width]);
        let (mut left, mut right) = (a.width, 0);
        for (i, (line, end)) in lines.iter().zip(ends).enumerate() {
            let lead = match i {
                0 => a.width,
                _ => line.lead(row, limit).unwrap_or(0),
            };
            left = left.max(lead);
            right = right.max(end.saturating_sub(line.before + lead));
        }
        left > a.width && left + right > limit
    });
    let apart = |l: &Line| matches!(l.kind, BreakKind::Clause | BreakKind::Comma);
    let own = own || pushed && lines.iter().skip(1).all(apart);
    let anchor = anchor.filter(|_| !own);
    let indent = anchor.map_or(0, |a| a.width);
    let widest = indent + widest_line(&lines, row);
    let wide = widest > limit * 52 / 50;
    let inner = lines.iter().any(|l| splits(l.kind));
    let product = lines.iter().any(|l| l.kind == BreakKind::Factor);
    let kinds: Vec<BreakKind> = lines.iter().map(|l| l.kind).collect();
    let lines = lines
        .iter()
        .enumerate()
        .map(|(i, line)| match (i, anchor) {
            (0, Some(first)) => format!(
                "{} &{}",
                row.tex[..first.at].trim(),
                row.tex[first.at..line.to].trim()
            ),
            (0, None) => format!("& {}", row.tex[..line.to].trim()),
            (_, Some(_)) => line.aligned(row, limit),
            (_, None) => match line.kind {
                BreakKind::Clause | BreakKind::Comma => {
                    format!("& {}", unspaced(&row.tex[line.from..line.to]))
                }
                _ => format!("&\\quad {}", row.tex[line.from..line.to].trim()),
            },
        })
        .collect();
    Some(Broken {
        lines: reopened(lines, &kinds),
        widest,
        wide,
        inner,
        product,
    })
}

/// One line of a broken formula.
struct Line {
    /// The break before it.
    kind: BreakKind,
    from: usize,
    to: usize,
    /// Width of everything before it.
    before: u32,
}

impl Line {
    /// How much of it stands before the relation at which it lines up.
    fn lead(&self, row: &EquationRow, limit: u32) -> Option<u32> {
        let text = unspaced(&row.tex[self.from..self.to]);
        if self.kind == BreakKind::Relation
            || indented(self.kind)
            || text.starts_with("\\forall")
            || text.starts_with("\\exists")
        {
            return None;
        }
        let own = row
            .breaks
            .iter()
            .find(|b| b.kind == BreakKind::Relation && b.at > self.from && b.at < self.to)?;
        Some(own.width.saturating_sub(self.before)).filter(|lead| *lead < limit / 3)
    }

    /// Prints a line after the first, with its `&`.
    fn aligned(&self, row: &EquationRow, limit: u32) -> String {
        let text = &row.tex[self.from..self.to];
        match self.kind {
            BreakKind::Relation => format!("&{}", text.trim()),
            kind if indented(kind) => format!("&\\quad {}", text.trim()),
            _ => {
                // Another statement lines up at its own relation.
                let own = row
                    .breaks
                    .iter()
                    .find(|b| b.kind == BreakKind::Relation && b.at > self.from && b.at < self.to);
                match own {
                    // `∀ x ∈ X` is a condition of the statement before.
                    _ if ["\\forall", "\\exists"]
                        .iter()
                        .any(|q| unspaced(text).starts_with(q)) =>
                    {
                        format!("&\\quad {}", unspaced(text))
                    }
                    Some(b) if b.width.saturating_sub(self.before) < limit / 3 => format!(
                        "{} &{}",
                        unspaced(&row.tex[self.from..b.at]),
                        row.tex[b.at..self.to].trim()
                    ),
                    _ => format!("&\\quad {}", unspaced(text)),
                }
            }
        }
    }
}

/// `a = b, \\quad c \\\\ = d`: the left side of a statement stays behind when the
/// line ends there.
fn strands(row: &EquationRow, at: usize) -> bool {
    let before = row.breaks.iter().filter(|b| b.at < at);
    let last = before
        .filter(|b| {
            matches!(
                b.kind,
                BreakKind::Relation | BreakKind::Clause | BreakKind::Comma
            )
        })
        .max_by_key(|b| b.at);
    last.is_some_and(|b| b.kind != BreakKind::Relation)
}

/// Whether a break splits something that belongs together.
fn splits(kind: BreakKind) -> bool {
    matches!(
        kind,
        BreakKind::Inner | BreakKind::Argument | BreakKind::Deep | BreakKind::Tall(..)
    )
}

/// Whether the line after a break starts further to the right.
fn indented(kind: BreakKind) -> bool {
    splits(kind) || matches!(kind, BreakKind::Binary | BreakKind::Factor)
}

/// Lines of the given width from `start` on.
fn fold(row: &EquationRow, start: usize, offset: u32, room: u32) -> Vec<Line> {
    let lines = even(row, start, offset, room);
    let ends = lines.iter().skip(1).map(|l| l.before).chain([row.width]);
    let widths = lines.iter().zip(ends);
    let total: u32 = widths
        .map(|(l, end)| line_cost(l.kind, end.saturating_sub(l.before), room))
        .sum();
    let poor = lines.iter().any(|l| splits(l.kind)) || total >= lines.len() as u32 * 10 + 20;
    if poor {
        if let Some((best, cost)) = cheapest(row, start, offset, room) {
            if cost < total {
                return best;
            }
        }
    }
    lines
}

/// How bad a line is that comes after such a break.
fn line_cost(kind: BreakKind, width: u32, room: u32) -> u32 {
    let width = width + u32::from(indented(kind)) * 1000;
    let place = match kind {
        BreakKind::Clause | BreakKind::Relation | BreakKind::Binary => 0,
        BreakKind::Comma => 2,
        BreakKind::Factor => 6,
        BreakKind::Tall(_, rank) => 10 + 2 * u32::from(rank),
        BreakKind::Inner => 18,
        BreakKind::Argument => 20,
        BreakKind::Deep => 26,
    };
    let over = match width.saturating_sub(room) * 100 / room.max(1) {
        0..=4 => 0,
        // It is made smaller then.
        percent => 4 + 3 * percent,
    };
    10 + place + over + if width < room / 6 { 8 } else { 0 }
}

/// The best way of all to break a row that has no good one.
fn cheapest(row: &EquationRow, start: usize, offset: u32, room: u32) -> Option<(Vec<Line>, u32)> {
    let mut places = vec![(start, offset, BreakKind::Relation)];
    places.extend(
        row.breaks
            .iter()
            .filter(|b| {
                b.at > start
                    && !row.tex[start..b.at].trim().is_empty()
                    && row.tex[b.at..].trim().len() > 1
            })
            .map(|b| (b.at, b.width, b.kind)),
    );
    places.push((row.tex.len(), row.width, BreakKind::Relation));
    // The cheapest way to each place, and the place before it on that way.
    let mut ways = vec![(0u32, 0usize)];
    for j in 1..places.len() {
        let way = (0..j).map(|i| {
            let (_, before, kind) = places[i];
            let line = line_cost(kind, places[j].1.saturating_sub(before), room);
            (ways[i].0 + line, i)
        });
        ways.push(way.min()?);
    }
    let cost = ways.last()?.0;
    let mut lines = Vec::new();
    let mut j = places.len() - 1;
    while j > 0 {
        let i = ways[j].1;
        let (from, before, kind) = places[i];
        lines.push(Line {
            kind,
            from,
            to: places[j].0,
            before,
        });
        j = i;
    }
    lines.reverse();
    Some((lines, cost))
}

/// Brackets that open on one line and close on another get a fixed size.
/// `kinds`: the breaks before the lines.
fn reopened(mut lines: Vec<String>, kinds: &[BreakKind]) -> Vec<String> {
    /// `\left`, `\middle`, `\right` and where they stand.
    type Sign = (usize, usize, &'static str);
    let mut open: Vec<Vec<Sign>> = Vec::new();
    let mut edits: Vec<(Sign, String)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        for (at, _) in line.match_indices('\\') {
            let name = ["\\left", "\\middle", "\\right"].into_iter().find(|name| {
                line[at..]
                    .strip_prefix(name)
                    .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphabetic()))
            });
            let Some(name) = name else { continue };
            match name {
                "\\left" => open.push(vec![(i, at, name)]),
                _ => {
                    let Some(signs) = open.last_mut() else {
                        continue;
                    };
                    signs.push((i, at, name));
                }
            }
            if name != "\\right" {
                continue;
            }
            let Some(signs) = open.pop() else { continue };
            let first = signs[0].0;
            let size = kinds
                .iter()
                .take(i + 1)
                .skip(first + 1)
                .find_map(|k| match k {
                    BreakKind::Tall(size, _) => Some(*size),
                    _ => None,
                });
            if first == i {
                continue;
            }
            let size =
                ["\\big", "\\Big", "\\bigg", "\\Bigg"][usize::from(size.unwrap_or(3).min(3))];
            edits.extend(signs.into_iter().map(|sign| {
                let side = match sign.2 {
                    "\\left" => "l",
                    "\\middle" => "m",
                    _ => "r",
                };
                (sign, format!("{size}{side}"))
            }));
        }
    }
    edits.sort();
    for ((line, at, name), text) in edits.into_iter().rev() {
        lines[line].replace_range(at..at + name.len(), &text);
    }
    lines
}

/// Fills lines, the last one not too short.
fn even(row: &EquationRow, start: usize, offset: u32, room: u32) -> Vec<Line> {
    let (lines, last) = fill(row, start, offset, room);
    if last < room / 4 {
        // A lone word on the last line: spread the text more evenly.
        for part in [17, 14, 11] {
            let (even, last) = fill(row, start, offset, room * part / 20);
            if even.len() == lines.len() && last >= room / 4 {
                return even;
            }
        }
    }
    lines
}

/// Fills lines, breaking at the best kind of place that fits. Also returns the
/// width of the last one.
fn fill(row: &EquationRow, start: usize, offset: u32, room: u32) -> (Vec<Line>, u32) {
    let mut lines = Vec::new();
    let mut from = start;
    let mut done = offset;
    let mut kind = BreakKind::Relation;
    while row.width.saturating_sub(done) > room {
        let ahead: Vec<&Break> = row
            .breaks
            .iter()
            .filter(|b| {
                b.at > from
                    && !matches!(b.kind, BreakKind::Argument | BreakKind::Tall(..))
                    && !row.tex[from..b.at].trim().is_empty()
                    && row.tex[b.at..].trim().len() > 1
                    // No lone `\frac{1}{2}` on a line.
                    && (b.kind != BreakKind::Factor || b.width > done + room / 3)
            })
            .collect();
        let fits: Vec<&Break> = ahead
            .iter()
            // The first line has the left side, too.
            .filter(|b| {
                let before = if from == start { 0 } else { done };
                b.width.saturating_sub(done) <= room && b.width > before + room / 6
            })
            .copied()
            .collect();
        // Outer places first; if nothing fits, the nearest place after.
        let next = [
            BreakKind::Clause,
            BreakKind::Comma,
            BreakKind::Relation,
            BreakKind::Binary,
            BreakKind::Factor,
            BreakKind::Inner,
            BreakKind::Deep,
        ]
        .iter()
        .find_map(|k| fits.iter().rev().find(|b| b.kind == *k))
        .or(ahead.first());
        let Some(next) = next else { break };
        lines.push(Line {
            kind,
            from,
            to: next.at,
            before: done,
        });
        from = next.at;
        done = next.width;
        kind = next.kind;
    }
    lines.push(Line {
        kind,
        from,
        to: row.tex.len(),
        before: done,
    });
    (lines, row.width.saturating_sub(done))
}

/// Without the wide space that set it apart on the line.
fn unspaced(line: &str) -> &str {
    let line = line.trim();
    let line = line.strip_prefix("\\qquad").unwrap_or(line).trim_start();
    if let Some((_, rest)) = line
        .strip_prefix("\\hspace{")
        .and_then(|l| l.split_once('}'))
    {
        return rest.trim_start();
    }
    line.strip_prefix("\\quad").unwrap_or(line).trim_start()
}

/// Whether the rows are numbered `(1a)`, `(1b)`, …
fn lettered(eq: &Equation) -> bool {
    eq.rows
        .iter()
        .filter(|r| r.numbered)
        .all(|r| r.number.as_deref().and_then(sub_number).is_some())
}

/// The 3 of rows that are numbered `(3.1)`, `(3.2)`, …
fn dotted(eq: &Equation) -> Option<usize> {
    let mut rows = eq.rows.iter().filter(|r| r.numbered);
    let (count, _) = bare(rows.clone().next()?.number.as_deref()?).split_once('.')?;
    let fits = |(i, row): (usize, &EquationRow)| {
        let number = row.number.as_deref().map(bare);
        number.is_some_and(|n| n == format!("{count}.{}", i + 1))
    };
    rows.by_ref().enumerate().all(fits).then_some(())?;
    count.parse().ok()
}

/// `A3` of an equation whose lines have the bare count, `(3a)`: a rule that
/// numbers lines by hand prints that, while all references say `(A3)`.
fn fuller_number<'a>(eq: &'a Equation, count: &str) -> Option<&'a str> {
    let own = bare(eq.number.as_deref()?);
    let lead = own.strip_suffix(count)?;
    let fits = eq.label.is_some()
        && count.chars().all(|c| c.is_ascii_digit())
        && lead.starts_with(|c: char| c.is_ascii_uppercase())
        && !lead.ends_with(|c: char| c.is_ascii_digit());
    fits.then_some(own)
}

/// The number and the letter of `(3b)` or `(A3b)`.
fn sub_number(number: &str) -> Option<(&str, char)> {
    let bare = number.trim_matches(|c| "()[]".contains(c));
    let letter = bare.chars().last().filter(char::is_ascii_lowercase)?;
    let digits = bare.strip_suffix(letter)?;
    let digits = digits.trim_end_matches(['.', '-']);
    // `A` of an appendix.
    let count = digits.strip_prefix(|c: char| c.is_ascii_uppercase());
    let count = count.unwrap_or(digits);
    let ok = count.chars().any(|c| c.is_ascii_digit())
        && count.chars().all(|c| c.is_ascii_digit() || c == '.');
    ok.then_some((digits, letter))
}

/// A number that is a mark rather than a count, e.g. `(⋆)`.
fn tag(number: &str) -> Option<&str> {
    let typed = number.strip_prefix("\\tag{");
    if let Some(typed) = typed.and_then(|t| t.strip_suffix('}')) {
        return Some(typed);
    }
    let bare = bare(number);
    let counted = !bare.contains('\\')
        && bare.ends_with(|c: char| c.is_ascii_alphanumeric())
        && bare.chars().any(|c| c.is_ascii_digit());
    (!bare.is_empty() && !counted).then_some(bare)
}

/// Equations whose numbers belong together.
#[derive(Debug, Default)]
pub(super) struct Series {
    /// In `(3a)`, `(3b)`, …
    pub(super) lettered: bool,
    /// Rows go `(3.1)`, `(3.2)`, …
    dotted: bool,
}

/// Where in a list of blocks a run of `(1a)`, `(1b)`, … starts and ends.
pub(super) fn lettered_runs(blocks: &[Block]) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut open: Option<(usize, usize, &str, char)> = None;
    for (i, block) in blocks.iter().enumerate() {
        let Block::Equation(eq) = block else {
            // Text may stand between, a heading may not.
            if matches!(block, Block::Heading { .. }) {
                if let Some((from, to, ..)) = open.take() {
                    runs.push((from, to));
                }
            }
            continue;
        };
        if !eq.numbered || eq.per_row {
            continue;
        }
        let number = eq.number.as_deref().and_then(sub_number);
        match (&mut open, number) {
            (Some((_, to, digits, letter)), Some((d, l)))
                if *digits == d && u32::from(l) == u32::from(*letter) + 1 =>
            {
                *to = i;
                *letter = l;
            }
            _ => {
                if let Some((from, to, ..)) = open.take() {
                    runs.push((from, to));
                }
                if let Some((digits, 'a')) = number {
                    open = Some((i, i, digits, 'a'));
                }
            }
        }
    }
    if let Some((from, to, ..)) = open {
        runs.push((from, to));
    }
    runs.retain(|(from, to)| from < to);
    runs
}

/// Equation numbers next to the section numbers they stand under.
#[derive(Default)]
struct Seen {
    section: usize,
    subsection: usize,
    in_appendix: bool,
    /// Sections there are numbered in a way of the author's own.
    own: bool,
    /// Numbered like the section, like the subsection, some other way.
    main: [usize; 3],
    /// By its letter, some other way.
    appendix: [usize; 2],
    /// Labels of whole blocks whose rows all have labels of their own, and the
    /// first of those: LaTeX allows one label per number.
    /// Whether the rows have numbers as in [`dotted`].
    shared: Vec<(String, String, bool)>,
    /// What stands between the section and the count, there and in the appendix.
    seps: [Option<String>; 2],
    /// Displays with rows `(3.1)`, `(3.2)`, …: the 3, and the section.
    dotted: Vec<(usize, usize)>,
}

impl Seen {
    fn blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            match block {
                Block::Heading {
                    level,
                    numbered: true,
                    ..
                } => match level {
                    1 => {
                        self.section += 1;
                        self.subsection = 0;
                    }
                    2 => self.subsection += 1,
                    _ => {}
                },
                Block::AppendixStart => {
                    self.in_appendix = true;
                    self.own = false;
                    self.section = 0;
                }
                Block::Series(_) => {
                    self.in_appendix = true;
                    self.own = true;
                    self.section = 0;
                }
                Block::Equation(eq) if eq.numbered => {
                    if eq.per_row {
                        let mut numbered = eq.rows.iter().filter(|r| r.numbered);
                        let full = numbered.clone().all(|r| r.label.is_some());
                        let first = numbered.next().and_then(|r| r.label.clone());
                        if let (Some(whole), Some(row), true, false) =
                            (&eq.label, first, full, lettered(eq))
                        {
                            self.shared.push((whole.clone(), row, dotted(eq).is_some()));
                        }
                        if let Some(count) = dotted(eq) {
                            self.dotted.push((count, self.section));
                            continue;
                        }
                        for row in &eq.rows {
                            self.number(row.number.as_deref());
                        }
                    } else {
                        self.number(eq.number.as_deref());
                    }
                }
                Block::List(list) => list.items.iter().for_each(|i| self.blocks(&i.body)),
                Block::Quote { body, .. } | Block::Align(_, body) | Block::Boxed(body) => {
                    self.blocks(body);
                }
                Block::Theorem(theorem) => self.blocks(&theorem.body),
                Block::Figure(figure) => self.blocks(&figure.body),
                Block::Terms(items) | Block::Pairs(items) => {
                    items.iter().for_each(|i| self.blocks(&i.1))
                }
                Block::Grid(grid) => grid.cells.iter().for_each(|c| self.blocks(&c.body)),
                Block::Par(body) => {
                    for inline in body {
                        if let Inline::Footnote { body, .. } = inline {
                            self.blocks(body);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn number(&mut self, number: Option<&str>) {
        let Some(number) = number.filter(|n| !n.starts_with("\\tag{")) else {
            return;
        };
        let bare = bare(number).trim_end_matches(|c: char| c.is_ascii_lowercase());
        let sep = |rest: &str| rest.chars().take_while(|c| ".-–".contains(*c)).collect();
        if self.in_appendix {
            let letter = char::from(b'A' + (self.section.clamp(1, 26) - 1) as u8);
            let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
            let slot = match bare.strip_prefix(letter).filter(|_| !self.own) {
                Some(rest) if digits(rest.trim_start_matches(['.', '-', '–'])) => {
                    self.seps[1].get_or_insert_with(|| sep(rest));
                    0
                }
                _ => 1,
            };
            self.appendix[slot] += 1;
            return;
        }
        let parts = bare.split(['.', '-', '–']).map(|p| p.parse().ok());
        let parts: Vec<Option<usize>> = parts.collect();
        let slot = match parts[..] {
            [Some(a), Some(_)] if a == self.section => 0,
            [Some(a), Some(b), Some(_)] if (a, b) == (self.section, self.subsection) => 1,
            _ => 2,
        };
        if slot < 2 {
            let last = bare.trim_end_matches(|c: char| c.is_ascii_digit());
            let last = last.chars().last().map(String::from);
            self.seps[0] = self.seps[0].take().or(last);
        }
        self.main[slot] += 1;
    }

    /// Whether the 3 in `(3.1)` counts displays rather than sections.
    fn counts_rows(&mut self) -> bool {
        let other = self.main[0] == 0 && self.dotted.iter().any(|(count, at)| count != at);
        if !self.dotted.is_empty() && (self.main[2] > 0 || other) {
            return true;
        }
        self.main[0] += self.dotted.len();
        false
    }

    fn decide(&self) -> Numbering {
        let [within, below, other] = self.main;
        let sep = |i: usize| self.seps[i].clone().unwrap_or_default();
        let level = match () {
            _ if within > 0 && within >= below.max(other) => Some(1),
            _ if below > 0 && below >= other => Some(2),
            _ => None,
        };
        let [lettered, other] = self.appendix;
        Numbering {
            main: level.map(|l| (l, sep(0))),
            appendix: (lettered > 0 && lettered >= other).then(|| sep(1)),
        }
    }
}
