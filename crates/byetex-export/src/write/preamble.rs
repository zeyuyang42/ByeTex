//! Class line, packages, definitions.

use std::collections::HashSet;

use super::Writer;
use crate::ir::{Block, FigureKind};
use crate::tex::Script;

/// babel's name for a language, for the ones pdfLaTeX has letters for.
fn babel_name(lang: &str) -> Option<&'static str> {
    Some(match lang {
        "de" => "ngerman",
        "fr" => "french",
        "es" => "spanish",
        "it" => "italian",
        "pt" => "portuguese",
        "nl" => "dutch",
        "ca" => "catalan",
        "ro" => "romanian",
        "pl" => "polish",
        "cs" => "czech",
        "sk" => "slovak",
        "sl" => "slovene",
        "hr" => "croatian",
        "hu" => "magyar",
        "sv" => "swedish",
        "da" => "danish",
        "nb" | "no" => "norsk",
        "nn" => "nynorsk",
        "fi" => "finnish",
        "et" => "estonian",
        "lv" => "latvian",
        "lt" => "lithuanian",
        "tr" => "turkish",
        "ru" => "russian",
        "uk" => "ukrainian",
        "be" => "belarusian",
        "bg" => "bulgarian",
        "sr" => "serbianc",
        "mk" => "macedonian",
        "el" => "greek",
        _ => return None,
    })
}

/// What babel calls a figure and a table.
fn babel_floats(lang: &str) -> [&'static str; 2] {
    match lang {
        "de" => ["Abbildung", "Tabelle"],
        "fr" => ["Figure", "Table"],
        "es" => ["Figura", "Cuadro"],
        "it" => ["Figura", "Tabella"],
        "pt" | "ro" => ["Figura", "Tabela"],
        "nl" => ["Figuur", "Tabel"],
        "ca" => ["Figura", "Taula"],
        "pl" => ["Rysunek", "Tablica"],
        "cs" => ["Obrázek", "Tabulka"],
        "sk" => ["Obr.", "Tabuľka"],
        "sl" => ["Slika", "Tabela"],
        "hr" => ["Slika", "Tablica"],
        "hu" => ["ábra", "táblázat"],
        "sv" | "nb" | "no" | "nn" => ["Figur", "Tabell"],
        "da" => ["Figur", "Tabel"],
        "fi" => ["Kuva", "Taulukko"],
        "et" => ["Joonis", "Tabel"],
        "tr" => ["Şekil", "Tablo"],
        "ru" => ["Рис.", "Таблица"],
        "uk" => ["Рис.", "Табл."],
        "be" => ["Рыс.", "Табліца"],
        "bg" => ["Фигура", "Таблица"],
        "sr" | "mk" => ["Слика", "Табела"],
        "el" => ["Σχήμα", "Πίνακας"],
        _ => [""; 2],
    }
}

/// The class's fixed words in languages that babel does not cover.
fn own_words(lang: &str) -> &'static [(&'static str, &'static str)] {
    match lang {
        "zh" => &[
            ("figurename", "图"),
            ("tablename", "表"),
            ("abstractname", "摘要"),
            ("refname", "参考文献"),
        ],
        "ja" => &[
            ("figurename", "図"),
            ("tablename", "表"),
            ("abstractname", "概要"),
            ("refname", "参考文献"),
        ],
        // babel's words come without the letters they need.
        "vi" => &[
            ("figurename", "Hình"),
            ("tablename", "Bảng"),
            ("abstractname", "Tóm tắt"),
            ("refname", "Tài liệu"),
            ("appendixname", "Phụ lục"),
            ("proofname", "Chứng minh"),
            ("listfigurename", "Danh sách hình"),
            ("listtablename", "Danh sách bảng"),
        ],
        _ => &[],
    }
}

fn same_word(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// `Abb.` for `Abbildung`
fn is_short_for(short: &str, word: &str) -> bool {
    let stem = short.strip_suffix('.').unwrap_or_default().to_lowercase();
    !stem.is_empty() && word.to_lowercase().starts_with(&stem)
}

/// Whether a caption word says something else than that this is a figure or a
/// table: `Map`, `Plate`, `Chart`.
pub(super) fn is_own_word(word: &str, lang: &str, kind: &str) -> bool {
    let [figure, table] = babel_floats(lang);
    let (theirs, plain) = match kind {
        "table" => (table, ["table", "tables", "tab", "tbl"]),
        _ => (figure, ["figure", "figures", "fig", "figs"]),
    };
    let word = word.trim();
    let bare = word.trim_end_matches('.').to_lowercase();
    !bare.is_empty()
        && !plain.contains(&bare.as_str())
        && !same_word(word, theirs)
        && !is_short_for(word, theirs)
}

/// The word before the numbers of figures or tables, if it is always the same.
pub(super) fn float_word(blocks: &[Block], kind: &str) -> Option<String> {
    let mut words: Vec<&str> = blocks
        .iter()
        .filter_map(|block| match block {
            Block::Figure(f) if f.numbered && !f.word.trim().is_empty() => match f.kind {
                FigureKind::Image if kind == "figure" => Some(f.word.trim()),
                FigureKind::Table if kind == "table" => Some(f.word.trim()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    words.dedup();
    match words.as_slice() {
        [word] => Some(word.to_string()),
        _ => None,
    }
}

/// Commands of amssymb and amsfonts, in order.
const AMS_SYMBOLS: &str = "\
    Bbbk Box Bumpeq Cap Cup Diamond Doteq Finv Game Join Lleftarrow Lsh Rrightarrow Rsh \
    Subset Supset Vdash Vvdash approxeq backepsilon backprime backsim backsimeq barwedge \
    because beth between bigstar blacklozenge blacksquare blacktriangle blacktriangledown \
    blacktriangleleft blacktriangleright boxdot boxminus boxplus boxtimes bumpeq centerdot \
    checkmark circeq circlearrowleft circlearrowright circledR circledS circledast \
    circledcirc circleddash complement curlyeqprec curlyeqsucc curlyvee curlywedge \
    curvearrowleft curvearrowright daleth dasharrow diagdown diagup digamma divideontimes \
    doteqdot dotplus doublebarwedge doublecap doublecup downdownarrows downharpoonleft \
    downharpoonright eqcirc eqsim eqslantgtr eqslantless eth fallingdotseq geqq geqslant ggg \
    gggtr gimel gnapprox gneq gneqq gnsim gtrapprox gtrdot gtreqless gtreqqless gtrless \
    gtrsim gvertneqq hslash intercal leadsto leftarrowtail leftleftarrows leftrightarrows \
    leftrightharpoons leftrightsquigarrow leftthreetimes leqq leqslant lessapprox lessdot \
    lesseqgtr lesseqqgtr lessgtr lesssim lhd llcorner lll llless lnapprox lneq lneqq lnsim \
    looparrowleft looparrowright lozenge lrcorner ltimes lvertneqq maltese mathbb mathfrak \
    measuredangle mho multimap nLeftarrow nLeftrightarrow nRightarrow nVDash nVdash ncong \
    nexists ngeq ngeqq ngeqslant ngtr nleftarrow nleftrightarrow nleq nleqq nleqslant nless \
    nmid nparallel nprec npreceq nrightarrow nshortmid nshortparallel nsim nsubseteq \
    nsubseteqq nsucc nsucceq nsupseteq nsupseteqq ntriangleleft ntrianglelefteq \
    ntriangleright ntrianglerighteq nvDash nvdash pitchfork precapprox preccurlyeq \
    precnapprox precneqq precnsim precsim restriction rhd rightarrowtail rightleftarrows \
    rightrightarrows rightsquigarrow rightthreetimes risingdotseq rtimes shortmid \
    shortparallel smallfrown smallsetminus smallsmile sphericalangle sqsubset sqsupset \
    square subseteqq subsetneq subsetneqq succapprox succcurlyeq succnapprox succneqq \
    succnsim succsim supseteqq supsetneq supsetneqq therefore thickapprox thicksim \
    triangledown trianglelefteq triangleq trianglerighteq twoheadleftarrow twoheadrightarrow \
    ulcorner unlhd unrhd upharpoonleft upharpoonright upuparrows urcorner vDash varkappa \
    varnothing varpropto varsubsetneq varsubsetneqq varsupsetneq varsupsetneqq vartriangle \
    vartriangleleft vartriangleright veebar yen";

/// Whether some formula has a symbol from amssymb.
fn has_ams_symbol(text: &str) -> bool {
    let names: HashSet<&str> = AMS_SYMBOLS.split_whitespace().collect();
    text.split('\\').skip(1).any(|rest| {
        let end = rest
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        names.contains(&rest[..end])
    })
}

impl Writer<'_> {
    fn load_symbols(&mut self, text: &str) {
        let line = "\\ifdefined\\lesssim\\else\\usepackage{amssymb}\\fi";
        if has_ams_symbol(text) && !self.need("amssymb") && !self.setup.iter().any(|l| l == line) {
            // The class's own fonts have these symbols, where installed.
            self.setup.push(line.into());
        }
    }

    /// Prints the preamble. `text` is everything after `\begin{document}`.
    pub(super) fn finish_preamble(&mut self, text: &str) -> String {
        let journal = self.journal;
        let block = std::mem::take(&mut self.title_block);
        let uses = |what: &str| text.contains(what) || block.contains(what);
        if ["$", "\\[", "{equation", "{align", "{gather", "{multline"]
            .iter()
            .any(|m| uses(m))
        {
            self.need("amsmath");
        }
        self.load_symbols(text);
        self.load_symbols(&block);
        self.complete_times(text);
        self.complete_times(&block);
        self.share_alphabets(&[text, &block]);
        if uses("\\includegraphics") {
            self.need("graphicx");
        }
        if matches!(
            journal.class,
            "amsart" | "amsproc" | "aomart" | "ijmart" | "smfart"
        ) && !(text.is_ascii() && block.is_ascii())
        {
            // The AMS way to capitals takes letters outside ASCII apart, unless
            // this package is there. smfart lacks the switch.
            self.need("textcase");
            if journal.class == "smfart" {
                self.setup.push(
                    "\\makeatletter\\AtBeginDocument{\\def\\uppercasenonmath#1{\\MakeTextUppercase{\\toks@{#1}}\\edef#1{\\the\\toks@}}\\let\\MakeUppercase\\MakeTextUppercase}\\makeatother % capitals with accents".into(),
                );
            }
        }
        if matches!(
            journal.class,
            "mnras" | "ascelike" | "aastex631" | "spie" | "oup-authoring-template"
        ) && self.has_accented_capitals()
        {
            // TeX's own way to capitals leaves letters outside ASCII as they
            // are, or breaks them.
            self.need("textcase");
            self.setup.push(
                "% Capitals with accents, for the headings only: other packages need the old way.\n\
                 \\makeatletter\\let\\plainuppercase\\uppercase\n\
                 \\protected\\def\\headcaps{\\@ifnextchar\\bgroup\\headcapsof\\plainuppercase}\n\
                 \\def\\headcapsof#1{{\\let\\uppercase\\plainuppercase\\MakeTextUppercase{#1}}}\n\
                 \\AddToHook{begindocument/end}{\\let\\uppercase\\headcaps}\\makeatother"
                    .into(),
            );
        }
        // The class asks for a language that TeX Live has no patterns for.
        if journal.class == "oup-authoring-template" {
            self.setup
                .push("\\language=0 % divides words at the end of a line".into());
        }
        if self.lang() == "vi" {
            for (name, word) in own_words("vi") {
                let word = crate::tex::escape(word);
                let line = format!("\\def\\{name}{{{word}}}");
                // These set their own words once more when the document starts.
                if matches!(journal.class, "smfart" | "ecca" | "itaxpf" | "worlddev") {
                    self.setup
                        .push(format!("\\AddToHook{{begindocument/end}}{{{line}}}"));
                } else {
                    self.setup.push(line);
                }
            }
        }
        if let Some(family) = self.paper.cjk {
            for (name, word) in own_words(self.lang()) {
                let word = match *name {
                    "refname" | "abstractname" if self.shouts() => {
                        crate::tex::keep_case(word, family)
                    }
                    _ => word.to_string(),
                };
                self.setup.push(format!("\\def\\{name}{{{word}}}"));
            }
        }
        if let (Some(line), true) = (journal.section_numbers, self.refers_to_sections) {
            self.setup
                .push(format!("{line} % the text refers to sections by number"));
            if journal.class == "ascelike" && !uses("\\begin{abstract}") {
                self.setup.push(
                    "\\setcounter{section}{0} % the class counts the abstract as a section".into(),
                );
            }
        }
        // Without a number of its own, a heading would show its parent's.
        let numbered = match journal.class {
            "llncs" => 2,
            "IEEEtran" | "mnras" => 4,
            _ => 3,
        };
        let deepest = self.deepest_section.min(5);
        if deepest > numbered {
            self.setup.push(format!(
                "\\setcounter{{secnumdepth}}{{{deepest}}} % the text refers to these by number"
            ));
        }
        if journal.class == "worlddev" && uses("\\subsubsection") {
            self.setup.push(
                "\\makeatletter\\renewcommand{\\subsubsection}{\\@startsection{subsubsection}{3}{0pt}{-1.5ex}{1ex}{\\normalfont\\itshape}}\\makeatother % the class leaves these out"
                    .into(),
            );
        }
        self.class_words();
        self.float_words();
        let floats = |b: &&crate::ir::Block| matches!(b, crate::ir::Block::Figure(_));
        // The defaults of LaTeX date from when figures were few and small.
        if journal.columns == 1
            && !matches!(journal.class, "nature" | "acmart" | "apa7")
            && self.paper.body.iter().filter(floats).count() > 2
        {
            self.setup.push(
                "\\renewcommand{\\topfraction}{0.9}\\renewcommand{\\textfraction}{0.1}\\renewcommand{\\floatpagefraction}{0.8} % large figures share a page with text"
                    .into(),
            );
        }
        self.reference_heading();
        self.caseless_parts();
        let notes = text.matches("\\footnote{").count() + text.matches("\\footnotemark").count();
        if journal.class == "spie" && notes > 9 {
            self.setup.push(
                "\\AddToHook{cmd/maketitle/after}{\\renewcommand{\\thefootnote}{\\arabic{footnote}}} % the class has signs for nine notes only"
                    .into(),
            );
        }
        if journal.class == "llncs"
            && ["{tabular}", "{longtable}"]
                .iter()
                .any(|t| text.contains(t))
        {
            self.setup.push(
                "\\setlength{\\tabcolsep}{4pt} % the columns of the class nearly touch".into(),
            );
        }
        if journal.class == "aastex631" {
            self.mend_aastex(text);
        }
        if journal.class == "acmart" && journal.columns > 1 && has_float(text) {
            // `pbalance` would need more runs than latexmk makes.
            self.setup.push(
                "\\makeatletter\\AtBeginDocument{\\let\\plainbalance\\balance\n  \
                 \\def\\balance{\\ifx\\@deferlist\\@empty\\plainbalance\\fi}}\\makeatother % it loses waiting floats"
                    .into(),
            );
        }
        let floats = ["figure", "table", "algorithm", "listing"].iter();
        let floats = floats.map(|env| text.matches(&format!("\\begin{{{env}")).count());
        if journal.class == "revtex4-2" && floats.sum::<usize>() > 12 {
            // Otherwise it gives up where too many of them wait for a place.
            self.option("floatfix");
            self.setup
                .push("\\maxdeadcycles=1000 % for many floats".into());
        }
        if journal.class == "revtex4-2" && journal.columns > 1 && has_float(text) {
            self.setup.push(
                "\\makeatletter\\@booleanfalse\\balancelastpage@sw\\makeatother % with floats the last page would run off the paper"
                    .into(),
            );
        }
        if self.paper.section_sign && self.journal.class == "article" {
            self.setup.push(
                "\\makeatletter\\ifdefined\\@seccntformat\\let\\@seccntplain\\@seccntformat\n  \
                 \\def\\@seccntformat#1{§\\,\\@seccntplain{#1}}\\fi\\makeatother % as in the paper"
                    .into(),
            );
        }
        if self.stiff || self.has_long_maths(text) {
            // One such line is enough.
            self.preamble.retain(|d| !d.contains("\\emergencystretch"));
            let stretch = self.widest_rule(text).clamp(6.0, 16.0);
            self.setup.push(format!(
                "\\setlength{{\\emergencystretch}}{{{stretch:.0}em}} % keeps long formulas in the text out of the margin"
            ));
        } else if (has_long_compound(text) || text.contains("\\allowbreak{}"))
            && !self
                .preamble
                .iter()
                .any(|d| d.contains("\\emergencystretch"))
        {
            // TeX divides such words nowhere but at the hyphen.
            self.setup
                .push("\\setlength{\\emergencystretch}{3em} % for lines with long words".into());
        }

        // Characters that need a definition, wherever they ended up.
        let setup = self.setup.join("\n");
        let mut texts = vec![text, block.as_str(), setup.as_str()];
        let bibs: Vec<String> = self
            .paper
            .bib
            .iter()
            .map(|b| self.bib_text(&b.text))
            .collect();
        texts.extend(bibs.iter().map(String::as_str));
        let has_words = texts.iter().any(|t| t.contains("\\rtlword{"));
        let has_drawn = texts.iter().any(|t| t.contains("\\drawnword{"));
        let texts: Vec<String> = texts
            .iter()
            .map(|t| crate::tex::without_twins(&crate::rtl::without_words(t)))
            .collect();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let glyphs = self.paper.glyphs.as_ref();
        let chars = glyphs.map_or(&[][..], |g| &g.chars);
        let path = glyphs
            .and_then(|g| self.paper.assets.get(g.asset))
            .map_or("", |a| a.path.as_str());
        let script = self.script();
        let mut extras =
            crate::tex::extras(&texts, script, self.paper.cjk, chars, path, self.shouts());
        // Nothing is missing that only stands in comments.
        let printed = |c: char| {
            let lines = texts.iter().flat_map(|t| t.lines());
            lines.filter(|l| !l.starts_with('%')).any(|l| l.contains(c))
        };
        extras.lost.retain(|c| printed(*c));
        self.languages_and_encodings(&extras.encodings);
        // Formulas for single letters, in text and in definitions.
        self.load_for(&text.replace('\n', " "));
        let lines = extras.lines.join(" ");
        self.load_for(&lines);
        // Formulas in the titles of the reference list.
        let formulas = bibs.iter().flat_map(|b| b.split('$').skip(1).step_by(2));
        let formulas = formulas.collect::<Vec<_>>().join(" ");
        if formulas.contains('\\') {
            self.need("amsmath");
            self.load_for(&formulas);
            self.load_symbols(&formulas);
        }
        if lines.contains("\\ensuremath") {
            self.need("amsmath");
            self.load_symbols(&lines);
        }
        for package in &extras.packages {
            self.need(package);
        }
        let stacked = |t: &&str| {
            ["\\d{\\", "\\b{\\", "\\c{\\", "\\k{\\"]
                .iter()
                .any(|a| t.contains(a))
        };
        let shifts = ["acmart", "philosophersimprint"].contains(&self.journal.class);
        if shifts && text.contains("\\item") && texts.iter().any(stacked) {
            self.setup.push(
                "\\microtypesetup{nopatch=item} % else no item can begin with two accents on a letter"
                    .into(),
            );
        }
        if has_drawn {
            self.used_assets.extend(glyphs.map(|g| g.asset));
            self.need("graphicx");
            self.setup.push(format!(
                "% Words and letters with marks that no font of pdfLaTeX has, drawn one per page\n\
                 % of a PDF. For XeLaTeX, let \\drawnword print its second argument.\n\
                 \\DeclareRobustCommand{{\\drawnword}}[2]{{\\leavevmode\\raisebox{{-0.25em}}\
                 {{\\includegraphics[page=#1,height=1.25em]{{{path}}}}}}}\n\
                 \\makeatletter\\AtBeginDocument{{\\ifdefined\\pdfstringdefDisableCommands\\pdfstringdefDisableCommands\
                 {{\\let\\drawnword\\@secondoftwo}}\\fi}}\\makeatother % for bookmarks"
            ));
        }
        if has_words {
            self.used_assets.extend(glyphs.map(|g| g.asset));
            self.need("graphicx");
            self.setup.push(format!(
                "% Arabic, Persian or Hebrew words, drawn one per page of a PDF because\n\
                 % pdfLaTeX has no fonts for them. For XeLaTeX, let \\rtlword print \\textarabic{{#2}}.\n\
                 \\TeXXeTstate=1\n\
                 \\DeclareRobustCommand{{\\rtlword}}[2]{{\\leavevmode\\raisebox{{-0.25em}}\
                 {{\\beginL\\includegraphics[page=#1,height=1.25em]{{{path}}}\\endL}}}}\n\
                 \\DeclareRobustCommand{{\\rtltext}}[1]{{\\leavevmode\\beginR#1\\endR}}\n\
                 \\makeatletter\\AtBeginDocument{{\\ifdefined\\pdfstringdefDisableCommands\\pdfstringdefDisableCommands\
                 {{\\let\\rtlword\\@secondoftwo\\let\\rtltext\\@firstofone}}\\fi}}\\makeatother % for bookmarks"
            ));
            self.warn(
                "Arabic, Persian and Hebrew words are set as pictures, because pdfLaTeX has no \
                 fonts for them. A journal will want such a paper in XeLaTeX or LuaLaTeX.",
            );
        }
        // The fonts have one letter for both, named after the Icelandic one.
        let has = |list: &[&str]| texts.iter().any(|t| list.iter().any(|c| t.contains(c)));
        if has(&["Đ", "\\DJ"]) && !has(&["Ð", "\\DH"]) {
            self.setup.push(
                "\\ifdefined\\pdfglyphtounicode\\pdfglyphtounicode{Eth}{0110}\\fi % Đ stays Đ when copied"
                    .into(),
            );
        }
        if extras.lines.iter().any(|l| l.contains("\\glyphpicture{")) {
            self.used_assets.extend(glyphs.map(|g| g.asset));
            self.warn(
                "Some letters (for example Korean or Arabic) are set as small pictures, \
                 because pdfLaTeX has no font for them on every system.",
            );
        }
        if self.journal.class == "nature" {
            // The class prints no pictures, and these are letters.
            let mut any = false;
            for line in self.setup.iter_mut().chain(&mut extras.lines) {
                any |= line.contains("\\includegraphics[page=");
                *line = line.replace("\\includegraphics[page=", "\\letterpicture[page=");
            }
            if any {
                let keep = "\\let\\letterpicture\\includegraphics % the class leaves out all other pictures";
                self.setup.insert(0, keep.into());
            }
        }
        if !extras.lost.is_empty() {
            let lost: Vec<String> = extras.lost.iter().map(|c| format!("“{c}”")).collect();
            self.warn(format!(
                "No font has these characters, so they are missing: {}.",
                lost.join(", ")
            ));
        }

        let mut options: Vec<&str> = journal
            .options
            .split(',')
            .filter(|o| !o.is_empty())
            .collect();
        let own = self.paper.own.as_ref().filter(|own| own.fits(journal));
        if let Some(own) = own {
            options = own.options.iter().map(String::as_str).collect();
            options.retain(|o| !o.is_empty());
        }
        for option in &self.options {
            if !options.contains(&option.as_str()) {
                options.push(option);
            }
        }
        let options = if options.is_empty() {
            String::new()
        } else {
            format!("[{}]", options.join(","))
        };
        let mut out = format!("\\documentclass{options}{{{}}}\n", journal.class);
        if !journal.first.is_empty() {
            out.push_str(&format!("{}\n", journal.first));
        }
        if journal.class == "ecca" && self.packages.contains_key("amssymb") {
            self.setup.push(
                "\\AtBeginDocument{\\let\\hbar\\relax\\DeclareMathSymbol{\\hbar}{\\mathord}{AMSb}{\"7E}} % lost between mathptmx and amssymb".into(),
            );
        }
        if journal.class == "aastex631" {
            // The class loads or defines some of what these packages do.
            for (package, line) in [
                ("fvextra", "\\PassOptionsToPackage{mathlines}{lineno}"),
                ("adjustbox", "\\let\\splitbox\\relax"),
            ] {
                if self.packages.contains_key(package) {
                    out.push_str(&format!("{line} % for {package}\n"));
                }
            }
            if self.packages.contains_key("algorithm") {
                self.setup.push(
                    "\\makeatletter\\def\\ftype@algorithm{4}\\makeatother % keeps floats in order"
                        .into(),
                );
            }
        }
        for (name, options) in self.packages_in_order() {
            if options.is_empty() {
                out.push_str(&format!("\\usepackage{{{name}}}\n"));
            } else {
                out.push_str(&format!("\\usepackage[{options}]{{{name}}}\n"));
            }
        }
        for line in journal.setup {
            out.push_str(&format!("{line}\n"));
        }
        for line in self.setup.iter().chain(&extras.lines) {
            out.push_str(&format!("{line}\n"));
        }
        out.push_str(&self.theorem_definitions());
        for line in &self.preamble {
            out.push_str(line);
            out.push('\n');
        }
        for line in self.paper.own.iter().flat_map(|own| own.lines(journal)) {
            out.push_str(line);
            out.push('\n');
        }
        if !block.is_empty() {
            out.push_str(&format!("\n{block}"));
        }
        out
    }

    /// Whether a formula in the text takes a good part of a line. TeX breaks
    /// few of them.
    fn has_long_maths(&self, text: &str) -> bool {
        let page = self.page();
        let most = page.line / page.sizes[0] / 5.0;
        text.split("\n\n").any(|par| {
            let par = par.replace("\\$", "");
            let long = par
                .split('$')
                .skip(1)
                .step_by(2)
                .any(|tex| super::measure::math(tex) > most);
            long
        })
    }

    /// The width of the widest fraction in the text, which no line can divide.
    fn widest_rule(&self, text: &str) -> f64 {
        // One that starts a line stands among rules, whose lines may end early.
        let inside = text
            .split("\n")
            .flat_map(|line| line.split(" $\\dfrac{").skip(1));
        let rules = inside.filter_map(|r| {
            let tex = r.split_once('$')?.0;
            Some(super::math::rule_width(&format!("\\dfrac{{{tex}")))
        });
        rules.fold(0.0, f64::max)
    }

    /// Whether the class's fixed words are in the paper's language.
    pub(super) fn translates(&self) -> bool {
        self.lang() == "vi" || babel_name(self.lang()).is_some()
    }

    /// Whether a title that these classes set in capitals has letters outside
    /// ASCII.
    fn has_accented_capitals(&self) -> bool {
        let plain = |body: &crate::ir::Inlines| crate::journals::parts::text_of(body).is_ascii();
        let front = &self.paper.front;
        self.lang() != "en"
            || self.journal.class == "ascelike" && !plain(&front.title)
            || self.paper.body.iter().any(|block| match block {
                Block::Heading { level: 1, body, .. } => !plain(body),
                _ => false,
            })
    }

    /// The class prints a dozen spaces before each table, and takes the
    /// commands for notes away.
    fn mend_aastex(&mut self, text: &str) {
        if text.contains("\\begin{tabular}") {
            self.need("etoolbox");
            self.setup.push(
                "\\makeatletter % no stray spaces beside tables\n\
                 \\pretocmd\\@array@array@new{\\edef\\@tempspace{\\the\\spaceskip}\\spaceskip0pt plus1sp\\relax}{}{}\n\
                 \\patchcmd\\@array@array@new{\\@arrayleft}{\\spaceskip\\@tempspace\\relax\\@arrayleft}{}{}\n\
                 \\makeatother"
                    .into(),
            );
        }
        if text.contains("\\footnotemark") {
            self.setup.push(
                "\\makeatletter\\let\\old@foot@note@mark\\footnotemark\n\
                 \\let\\old@foot@note@text\\footnotetext\\makeatother % the class loses them"
                    .into(),
            );
        }
    }

    /// Physical Review and AIP print a rule, Nature nothing.
    pub(super) fn prints_reference_heading(&self) -> bool {
        match self.journal.class {
            "revtex4-2" => self.journal.id == "rmp",
            class => class != "nature",
        }
    }

    /// The author's title of the reference list, where it says more than the
    /// class's own.
    fn reference_heading(&mut self) {
        let title = self.paper.body.iter().find_map(|block| match block {
            Block::Bibliography { title } => title.as_ref(),
            _ => None,
        });
        let Some(title) = title.filter(|_| self.prints_reference_heading()) else {
            return;
        };
        let words = crate::journals::parts::text_of(title);
        let words = words.trim().trim_end_matches([':', '.']);
        let lang = self.lang().to_string();
        let own = match lang.as_str() {
            "de" => "Literatur",
            "fr" => "Références",
            "es" => "Referencias",
            "pt" => "Referências",
            "it" => "Riferimenti bibliografici",
            "ru" => "Список литературы",
            "vi" => "Tài liệu",
            _ => "",
        };
        let own = own.to_lowercase() == words.to_lowercase();
        let plain = ["reference", "references", "bibliography"];
        let plain = plain.contains(&words.to_lowercase().as_str());
        if words.is_empty() || own || lang == "en" && plain {
            return;
        }
        let words = self.keep_case(crate::tex::escape(words));
        self.free_reference_heading();
        self.setup.push(format!(
            "\\AddToHook{{begindocument/end}}{{\\def\\refname{{{words}}}}} % as in the text"
        ));
    }

    /// Two classes print `REFERENCES` whatever `\refname` says.
    fn free_reference_heading(&mut self) {
        if matches!(self.journal.class, "aastex631" | "spie") {
            self.need("etoolbox");
            self.setup.push(
                "\\makeatletter\\patchcmd{\\thebibliography}{REFERENCES}{\\MakeUppercase{\\refname}}{}{}\\makeatother"
                    .into(),
            );
        }
    }

    /// Fixed words of the class that babel leaves in English.
    fn class_words(&mut self) {
        let lang = self.lang().to_string();
        if lang == "en" {
            return;
        }
        let word = self.keywords_word();
        let word = self.keep_case(crate::tex::escape(&word));
        let mut lines = Vec::new();
        let translated = self.translates();
        let and = crate::journals::parts::and(self);
        let colon = crate::journals::parts::colon(self);
        // Most classes print the colon themselves; French has a space there.
        let word = match self.journal.class {
            "IEEEtran" | "amsart" | "amsproc" | "smfart" | "revtex4-2" => word,
            _ => word + colon.trim_end_matches(':'),
        };
        if and != "and" && self.packages.contains_key("authblk") {
            lines.push(format!(
                "\\renewcommand{{\\Authand}}{{ {and} }}\\renewcommand{{\\Authands}}{{ {and} }}"
            ));
        }
        // Words that a class has no command for.
        let mut patch = |command: &str, from: &str, to: &str| {
            lines.push(format!(
                "\\makeatletter\\patchcmd{{\\{command}}}{{{from}}}{{{to}}}{{}}{{}}\\makeatother % the paper's own word"
            ));
        };
        let abstract_ = if translated || self.paper.cjk.is_some() {
            "\\abstractname{}"
        } else {
            "Abstract"
        };
        let appendix = "\\MakeUppercase{\\appendixname}";
        match self.journal.class {
            "mnras" => {
                patch("@sect", "APPENDIX", appendix);
                patch("@abstract", "ABSTRACT", abstract_);
                patch("@keywords", "Key words", &word);
            }
            "jmlr" => {
                patch("abstract", "Abstract", abstract_);
                patch("keywords", "Keywords", &word);
                patch("appendix", "Appendix", "\\appendixname{}");
            }
            "spie" => {
                patch("NR@sect", "APPENDIX", appendix);
                patch("abstract", "ABSTRACT", abstract_);
                patch("keywords", "Keywords", &word);
            }
            "itaxpf" => {
                patch("abstract", "Abstract", abstract_);
                patch("endabstract", "Key words", &word);
            }
            "worlddev" => {
                patch("abstract", "Summary", abstract_);
                patch("endabstract", "Key words", &word);
            }
            "ecca" => {
                patch("endabstract", "Key words", &word);
            }
            "aastex631" => {
                patch("HyOrg@appendix", "APPENDIX", appendix);
                patch("HyOrg@appendix", "APPENDIX", appendix);
            }
            // The part of the command behind its optional argument.
            "nature" => lines.push(
                "\\makeatletter\\expandafter\\patchcmd\\csname\\string\\NAT@figcaption\\endcsname{Figure}{\\figurename{}}{}{}\\makeatother"
                    .into(),
            ),
            "ltugboat" => patch("abstract", "Abstract", abstract_),
            "oup-authoring-template" => {
                patch("@maketitle", "{\\color{jnlclr} Abstract}", &format!("{{\\color{{jnlclr}}{abstract_}}}"));
                patch("authorandsep", "and ", &format!("{and} "));
                patch("keywords", "Key words", &word);
            }
            "aomart" => patch("@setkeywords", "Keywords", &word),
            "achemso" => {
                patch("acs@keywords@print", "Keywords", &word);
                patch("acs@author@list@and", "and", and);
            }
            "quantumarticle" => patch("@printauthor", "{ and }{, and }", &format!("{{ {and} }}{{ {and} }}")),
            _ => {}
        }
        if self.journal.class == "ecca" {
            lines.insert(
                0,
                "\\makeatletter\\AddToHook{cmd/appendix/after}{\\def\\thesection{\\appendixname~\\@Alph\\c@section}}\\makeatother"
                    .into(),
            );
        }
        self.free_reference_heading();
        // These set their own words once more when the document starts.
        let resets = match self.journal.class {
            "mnras" | "oup-authoring-template" => true,
            "smfart" => lang != "fr",
            _ => false,
        };
        if let (true, Some(name)) = (resets, babel_name(&lang)) {
            lines.insert(
                0,
                // This class takes the hyphenation back to English, too.
                if self.journal.class == "smfart" {
                    format!("\\makeatletter\\AddToHook{{begindocument/end}}{{\\let\\@smflanguage\\relax\\let\\@smfaltlanguage\\relax\\selectlanguage{{{name}}}}}\\makeatother")
                } else {
                    format!(
                        "\\AddToHook{{begindocument/end}}{{\\csname captions{name}\\endcsname}}"
                    )
                },
            );
        }
        if lines.last().is_some_and(|l| l.contains("\\patchcmd")) {
            self.need("etoolbox");
        }
        match self.journal.class {
            "IEEEtran" => lines.push(format!("\\def\\IEEEkeywordsname{{{word}}}")),
            "acmart" => lines.push(format!("\\def\\keywordsname{{{word}}}")),
            "mnras" | "oup-authoring-template" => lines.push(
                "\\makeatletter\\def\\fnum@figure{\\figurename~\\thefigure}\\def\\fnum@table{\\tablename~\\thetable}\\makeatother"
                    .into(),
            ),
            "revtex4-2" => {
                lines.push(format!(
                    "\\makeatletter\\def\\@keys@name{{{word}{colon} }}\\makeatother % heading of the keywords"
                ));
                if and != "and" {
                    lines.push(format!("\\def\\andname{{{and}}}"));
                }
            }
            "aastex631" => lines.push(format!(
                "\\makeatletter\\def\\@keys@name{{\\textit{{{word}:}}~}}\\makeatother % heading of the keywords"
            )),
            // babel sets the English word again when the document starts.
            "amsart" | "amsproc" | "ijmart" | "smfart" => lines.push(format!(
                "\\AddToHook{{begindocument/end}}{{\\def\\keywordsname{{{word}}}}}"
            )),
            "apa7" => lines.push(format!(
                "\\AddToHook{{begindocument/end}}{{\\def\\keywordname{{{word}}}}}"
            )),
            "ascelike" => lines.push(format!("\\def\\KeyWordName{{{word}}}")),
            "elsarticle" => {
                lines.push(format!("\\keywordtitle{{{word}}}"));
                if self.paper.cjk.is_some() || translated {
                    lines.push("\\abstracttitle{\\abstractname}".into());
                }
            }
            // The class has its words in French, but for an older babel. It sets
            // them when the document starts, so ours has to come later.
            "llncs" if lang == "fr" || lang == "de" => {
                if lang == "fr" {
                    lines.push(
                        "\\makeatletter\\addto\\extrasfrench{\\switcht@francais}\\makeatother % the class's French words"
                            .into(),
                    );
                }
                lines.push(format!(
                    "\\AddToHook{{begindocument/end}}{{\\def\\keywordname{{\\textbf{{{word}:}}}}}}"
                ));
            }
            "llncs" => {
                lines.push(format!("\\def\\keywordname{{\\textbf{{{word}:}}}}"));
                if and != "and" {
                    lines.push(format!(
                        "\\def\\andname{{{and}}}\\def\\lastandname{{\\unskip{{}} {and}}}"
                    ));
                }
            }
            // With even spaces after full stops, as babel sets them, the cite
            // package drops the full stop after a raised number.
            "spie" | "aiaa-tc" => lines.push(
                "\\AddToHook{begindocument/end}{\\sfcode`\\.=1001 } % for the cite package".into(),
            ),
            _ => {}
        }
        // The word between two authors, where the class fixes it.
        let command = match self.journal.class {
            "amsart" | "amsproc" | "acmart" | "ijmart" => "@@and",
            "aomart" => "@aom@and",
            "apa7" => "lastauthorseparator",
            "aastex631" => "andname",
            _ => "",
        };
        let and = crate::journals::parts::and_kept(self);
        if and.starts_with('\\') {
            self.need("textcase");
        }
        if and != "and" && !command.is_empty() {
            lines.push(format!(
                "\\makeatletter\\AddToHook{{begindocument/end}}{{\\def\\{command}{{{and}}}}}\\makeatother"
            ));
        }
        let by = match lang.as_str() {
            "de" => "Von",
            "fr" => "Par",
            "es" | "pt" => "Por",
            // Without a preposition in this place.
            "ru" | "uk" | "vi" => "",
            _ => "By",
        };
        match self.journal.class {
            "aomart" if by != "By" => lines.push(format!(
                "\\makeatletter\\AddToHook{{begindocument/end}}{{\\def\\@aom@by{{{by}}}}}\\makeatother"
            )),
            "smfart" if by != "By" => lines.push(format!(
                "\\AddToHook{{begindocument/end}}{{\\def\\smfbyname{{{}}}}}",
                by.to_lowercase()
            )),
            _ => {}
        }
        // apacite's words use commands of babel's older language files.
        let missing = match lang.as_str() {
            "es" => Some(("sptext", "[1]{\\textsuperscript{#1}}")),
            "fr" => Some(("ieme", "{\\textsuperscript{e}}")),
            _ => None,
        };
        if let Some((name, meaning)) = missing.filter(|_| self.journal.class == "apa7") {
            lines.push(format!(
                "\\providecommand{{\\{name}}}{meaning} % for apacite"
            ));
        }
        self.setup.extend(lines);
    }

    /// `Map` or `Tavola`, when all figures or tables of the paper have it.
    fn float_words(&mut self) {
        let lang = self.lang().to_string();
        let mut lines = Vec::new();
        let floats = babel_floats(&lang);
        for (kind, theirs) in ["figure", "table"].into_iter().zip(floats) {
            let Some(own) = float_word(&self.paper.body, kind) else {
                continue;
            };
            // Each journal has its own form of the plain English words.
            if lang == "en" && !is_own_word(&own, &lang, kind) {
                continue;
            }
            // The class's own word comes from the caption package.
            if self.journal.class == "acmart" && self.paper.cjk.is_none() && kind == "figure" {
                let own = crate::tex::escape(&own);
                lines.push(format!(
                    "\\AddToHook{{begindocument/end}}{{\\captionsetup[figure]{{name={{{own}}}}}}} % as in the text"
                ));
                continue;
            }
            if self.paper.cjk.is_some() || same_word(&own, theirs) || is_short_for(&own, theirs) {
                continue;
            }
            let own = crate::tex::escape(&own);
            // These set the word again when the language is switched on.
            let own_switch = self.journal.class == "smfart"
                || self.journal.class == "llncs" && (lang == "fr" || lang == "de");
            lines.push(match babel_name(&lang) {
                Some(name) if self.journal.babel && !own_switch && lang != "en" => {
                    format!("\\setlocalecaption{{{name}}}{{{kind}}}{{{own}}} % as in the text")
                }
                _ => format!(
                    "\\AddToHook{{begindocument/end}}{{\\def\\{kind}name{{{own}}}}} % as in the text"
                ),
            });
        }
        self.setup.extend(lines);
    }

    /// babel and fontenc: the paper's own language comes last in both.
    fn languages_and_encodings(&mut self, more: &[Script]) {
        let lang = self.lang().to_string();
        let script = self.script();
        let mut encodings: Vec<&str> = more.iter().map(|s| s.encoding()).collect();
        for language in &self.languages {
            encodings.push(match *language {
                "greek" => "LGR",
                _ => "T2A",
            });
        }
        encodings.extend(script.map(Script::encoding));
        encodings.sort();
        encodings.dedup();
        // Greek stays a guest in its own paper: with LGR as the main encoding,
        // every Latin letter of the class and the references would turn Greek.
        let at = encodings.len() - usize::from(script == Some(Script::Cyrillic));
        encodings.insert(at, "T1");
        self.need_with("fontenc", &encodings.join(","));
        if encodings.len() > 1 && self.can("fontenc") {
            // Also where the class loads it: it takes more encodings later.
            self.packages.insert("fontenc".into(), encodings.join(","));
        }

        let main = match lang.as_str() {
            "en" => None,
            lang => babel_name(lang),
        };
        let guests = self.languages.iter().copied();
        let mut languages: Vec<&str> = guests.filter(|l| Some(*l) != main).collect();
        if let (false, Some(main)) = (self.journal.babel, main) {
            // The class loads babel for English, and sets some of its words
            // once more when the document starts.
            let page = match self.journal.class {
                "itaxpf" => "\\let\\plainrefname\\refname\\def\\refname{\\clearpage\\plainrefname}",
                _ => "",
            };
            self.setup.insert(
                0,
                format!(
                    "\\babelprovide[import,main]{{{main}}}\n\
                     \\AddToHook{{begindocument/end}}{{\\csname captions{main}\\endcsname{page}}}"
                ),
            );
            if main == "greek" {
                self.setup.insert(1, GREEK_LATIN.into());
            }
        }
        if !self.journal.babel || (main.is_none() && languages.is_empty()) || self.few_foreign {
            return;
        }
        languages.push(main.unwrap_or("english"));
        if main.is_some() && script.is_none() {
            // Takes the main language from babel's own data, so no further
            // package has to be installed and no character becomes active.
            languages.push("provide=*");
        }
        self.need_with("babel", &languages.join(","));
        if main.is_none() {
            self.setup.push(
                "\\def\\captionsenglish{} % keeps the class's own words, such as FIG.".into(),
            );
        }
        if self.journal.class == "achemso" && languages.contains(&"greek") {
            // The class builds command names from such numbers.
            self.setup
                .push("\\makeatletter\\def\\@roman#1{\\romannumeral#1}\\makeatother % else babel makes them Greek".into());
        }
        if let Some(
            main @ ("greek" | "ukrainian" | "bulgarian" | "macedonian" | "serbianc" | "mongolian"),
        ) = main
        {
            // The language's own letters would number lists, appendices and
            // the class's addresses, where the author has a, b, c.
            self.setup.push(format!(
                "\\makeatletter\\let\\latinalph\\@alph\\let\\latinAlph\\@Alph\\let\\latinroman\\@roman\n\
                 \\addto\\extras{main}{{\\let\\@alph\\latinalph\\let\\@Alph\\latinAlph\\let\\@roman\\latinroman}}\\makeatother % lists with Latin letters"
            ));
        }
        if script == Some(Script::Greek) {
            self.setup.push(GREEK_LATIN.into());
        }
    }

    /// hyperref wants to come last, cleveref after it; amsmath first.
    fn packages_in_order(&self) -> Vec<(&String, &String)> {
        let rank = |name: &str| match name {
            "fontenc" => 0,
            "babel" => 1,
            "amsmath" => 2,
            "amssymb" => 3,
            "amsthm" => 4,
            "hyperref" => 98,
            "cleveref" => 99,
            // Redefines how \url breaks, so after hyperref.
            "xurl" => 100,
            _ => 50,
        };
        let mut packages: Vec<_> = self.packages.iter().collect();
        packages.sort_by_key(|(name, _)| (rank(name), name.to_string()));
        packages
    }
}

const GREEK_LATIN: &str = "\\addto\\extrasgreek{\\latintext} % Latin letters stay Latin";

/// Whether there is a word like `propensity-score`, which TeX would not divide
/// but at its hyphen.
fn has_long_compound(text: &str) -> bool {
    let long = |word: &str| word.chars().count() > 28;
    if text.split(|c: char| !c.is_alphabetic()).any(long) {
        return true;
    }
    text.split(|c: char| !(c.is_alphabetic() || c == '-'))
        .any(|word| {
            let parts: Vec<usize> = word.split('-').map(|p| p.chars().count()).collect();
            // Not a dash, nor a name in a command.
            parts.len() > 1 && !parts.contains(&0) && parts.iter().any(|n| *n > 8)
        })
}

/// Whether something in the text moves to its own place.
fn has_float(text: &str) -> bool {
    ["figure", "table", "algorithm", "listing"]
        .iter()
        .any(|kind| {
            text.contains(&format!("\\begin{{{kind}}}"))
                || text.contains(&format!("\\begin{{{kind}*}}"))
        })
}
