//! What the document classes allow, and how much room they give. Measured
//! with TeX Live; an unknown class counts as `article`.

use super::Writer;

/// The room on a page, in points.
#[derive(Debug, Clone, Copy)]
pub(super) struct Page {
    /// Width of a column of text.
    pub line: f64,
    /// Width of the whole text.
    pub text: f64,
    /// Points per em in the text size, `\small`, `\footnotesize` and
    /// `\scriptsize`. Small letters are relatively wider.
    pub sizes: [f64; 4],
    /// The text size in points.
    pub base: f64,
    /// Width of a typewriter letter in ems.
    pub typewriter: f64,
}

/// How parts of a figure get their letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lettering {
    Subcaption,
    Subfig,
    /// Neither package works; a few lines of our own do.
    Own,
}

/// Names that LaTeX already uses for something else.
const TAKEN: &[&str] = &[
    "box",
    "center",
    "check",
    "date",
    "document",
    "equation",
    "figure",
    "frame",
    "index",
    "input",
    "item",
    "label",
    "line",
    "list",
    "log",
    "map",
    "math",
    "output",
    "page",
    "par",
    "paragraph",
    "part",
    "picture",
    "quote",
    "rule",
    "section",
    "table",
    "text",
    "title",
];

/// Whether an environment of this name would break something.
pub(super) fn is_taken(class: &str, name: &str) -> bool {
    TAKEN.contains(&name)
        || match class {
            "revtex4-2" => matches!(name, "case" | "video"),
            "apa7" => name == "note",
            "cas-sc" | "cas-dc" => name == "listing",
            "mnras" => name == "plate",
            _ => false,
        }
}

impl Writer<'_> {
    pub(super) fn page(&self) -> Page {
        let options = self.journal.options;
        let has = |o: &str| options.split(',').any(|x| x.trim() == o);
        let two = self.journal.columns > 1;
        let (line, text, base) = match self.journal.class {
            "IEEEtran" if has("onecolumn") => (469.0, 469.0, 12),
            "IEEEtran" => (252.0, 516.0, 10),
            "acmart" if has("sigconf") => (241.0, 506.0, 9),
            "acmart" if has("sigplan") => (241.0, 506.0, 10),
            "acmart" if has("acmtog") => (243.0, 510.0, 9),
            "acmart" if has("acmlarge") => (452.0, 452.0, 10),
            "acmart" if has("manuscript") => (430.0, 430.0, 9),
            "acmart" => (395.0, 395.0, 10),
            "revtex4-2" if two => (246.0, 510.0, 10),
            "revtex4-2" => (396.0, 396.0, 10),
            "elsarticle" if two => (252.0, 522.0, 10),
            "elsarticle" if has("1p") => (384.0, 384.0, 10),
            "elsarticle" if has("3p") => (468.0, 468.0, 10),
            "elsarticle" => (390.0, 390.0, 10),
            "cas-sc" => (468.0, 468.0, 10),
            "cas-dc" => (238.0, 494.0, 10),
            "llncs" => (347.0, 347.0, 10),
            "amsart" | "amsproc" => (360.0, 360.0, 10),
            "aomart" => (372.0, 372.0, 11),
            "smfart" => (369.0, 369.0, 10),
            "cc" => (338.0, 338.0, 12),
            "achemso" | "apa7" | "ascelike" | "nature" => (469.0, 469.0, 12),
            "worlddev" | "ecca" => (455.0, 455.0, 12),
            "ajae" => (433.0, 433.0, 12),
            "jmlr" => (433.0, 433.0, 11),
            "kluwer" => (336.0, 336.0, 11),
            "mnras" => (244.0, 508.0, 9),
            "oup-authoring-template" => (235.0, 488.0, 9),
            "spie" => (487.0, 487.0, 10),
            "tufte-handout" => (312.0, 312.0, 10),
            "quantumarticle" if two => (231.0, 483.0, 11),
            "philosophersimprint" => (297.0, 648.0, 10),
            "itaxpf" => (469.0, 469.0, 12),
            "aastex631" => (242.0, 513.0, 10),
            "ltugboat" => (225.0, 468.0, 10),
            "aiaa-tc" => (469.0, 469.0, 10),
            "article" if has("11pt") && !two => (469.0, 469.0, 11),
            _ if two => (244.0, 498.0, 10),
            _ => (344.0, 344.0, 10),
        };
        let base = match () {
            _ if has("12pt") => 12,
            _ if has("11pt") => 11,
            _ => base,
        };
        let times = match self.journal.class {
            "IEEEtran" | "nature" | "ecca" | "tufte-handout" => true,
            _ => has("times"),
        };
        let sizes = match base {
            _ if self.journal.class == "llncs" => [10.0, 9.25, 9.25, 8.0],
            _ if self.journal.class == "mnras" => [9.25, 8.5, 8.5, 7.4],
            _ if self.journal.class == "oup-authoring-template" => [8.6, 8.0, 8.5, 8.0],
            // Palatino, which is wider.
            10 if has("compsoc") => [10.6, 9.6, 8.6, 7.5],
            10 if times => [10.0, 9.0, 8.0, 7.0],
            9 => [9.3, 8.5, 8.0, 7.4],
            11 => [10.9, 10.0, 9.25, 8.5],
            12 => [11.8, 11.0, 10.0, 8.5],
            _ => [10.0, 9.25, 8.5, 8.0],
        };
        let typewriter = match self.journal.class {
            "IEEEtran" | "nature" | "ecca" | "ajae" => 0.6,
            _ => 0.525,
        };
        Page {
            line,
            text,
            sizes,
            base: f64::from(base),
            typewriter,
        }
    }

    /// Height of the text on a page, a little less than the class has.
    pub(super) fn text_height(&self) -> f64 {
        match self.journal.class {
            "IEEEtran" | "mnras" | "revtex4-2" => 660.0,
            "jmlr" | "nature" | "quantumarticle" => 600.0,
            "amsart" | "amsproc" => 560.0,
            "ijmart" => 485.0,
            "philosophersimprint" => 445.0,
            _ => 535.0,
        }
    }

    /// How far apart the class sets the lines of a table in a float.
    pub(super) fn spread(&self) -> f64 {
        match self.journal.class {
            "elsarticle" if self.journal.columns == 1 => 1.5,
            "IEEEtran" if self.journal.options.contains("onecolumn") => 1.5,
            "apa7" => 1.655,
            "nature" => 2.0,
            _ => 1.0,
        }
    }

    /// Whether amsthm can be loaded. Otherwise the class has its own `proof`.
    pub(super) fn takes_amsthm(&self) -> bool {
        !matches!(
            self.journal.class,
            "llncs" | "mnras" | "spie" | "cc" | "jmlr"
        )
    }

    /// Whether a footnote can have more than one paragraph.
    pub(super) fn notes_take_paragraphs(&self) -> bool {
        !matches!(
            self.journal.class,
            "revtex4-2" | "aastex631" | "jmlr" | "quantumarticle"
        )
    }

    /// Whether the class puts a full stop or a colon behind this heading.
    pub(super) fn ends_heading(&self, command: &str) -> bool {
        match self.journal.class {
            "smfart" => true,
            "IEEEtran" => matches!(command, "subsubsection" | "paragraph" | "subparagraph"),
            "elsarticle" | "aastex631" => matches!(command, "paragraph" | "subparagraph"),
            _ => false,
        }
    }

    /// The commands for headings, from the top down.
    pub(super) fn headings(&self) -> &'static [&'static str] {
        const ALL: &[&str] = &[
            "section",
            "subsection",
            "subsubsection",
            "paragraph",
            "subparagraph",
        ];
        match self.journal.class {
            "IEEEtran" | "llncs" | "smfart" | "oup-authoring-template" => &ALL[..4],
            "worlddev" => &ALL[..3],
            "tufte-handout" => &["section", "subsection", "paragraph"],
            _ => ALL,
        }
    }

    /// Loads a package that the class knows but does not always load itself.
    pub(super) fn load(&mut self, package: &str) {
        match (self.journal.class, package) {
            ("acmart", "framed") | ("apa7", "array" | "longtable") => {
                self.define(&format!("\\usepackage{{{package}}}"));
            }
            _ => {
                self.need(package);
            }
        }
    }

    /// `\captionof`, for captions outside floats.
    pub(super) fn define_caption_of(&mut self) {
        self.free_captions();
        self.define(if self.journal.class == "revtex4-2" {
            // The class has captions in floats only.
            "\\newcommand{\\captionof}[2]{\\par\\smallskip\\refstepcounter{#1}%\n  \
             {\\small\\csname fnum@#1\\endcsname. #2\\par}}"
        } else {
            "\\makeatletter\\providecommand{\\captionof}[1]{\\def\\@captype{#1}\\caption}\\makeatother"
        });
    }

    /// What `\captionof` and the like need besides their package.
    pub(super) fn free_captions(&mut self) {
        if self.journal.class == "mnras" {
            // The class sets captions up in its own floats only.
            self.define(
                "\\providecommand{\\tablename}{Table}\n\
                 \\makeatletter\\let\\@makecaption\\SFB@makefigurecaption\\makeatother",
            );
        }
    }

    pub(super) fn lettering(&self) -> Lettering {
        match self.journal.class {
            "acmart" => Lettering::Subcaption,
            "jmlr" | "nature" | "tufte-handout" => Lettering::Own,
            // Without its captions the package leaves the class's alone.
            _ => Lettering::Subfig,
        }
    }
}
