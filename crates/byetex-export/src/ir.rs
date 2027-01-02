//! The neutral paper model: what the paper *is*, with no trace of Typst or of
//! any one journal. `lower` fills it, `write` prints it.

/// A whole paper.
#[derive(Debug, Clone, Default)]
pub struct Paper {
    pub front: Front,
    pub body: Vec<Block>,
    /// Bibliography files to ship, in order.
    pub bib: Vec<BibFile>,
    pub assets: Vec<Asset>,
    /// BCP 47 language of the document, e.g. `en` or `de`.
    pub lang: String,
    /// Width of a text column in the author's layout, in points; 0 if unknown.
    pub column_width: f64,
    /// Characters no LaTeX font can be expected to have.
    pub glyphs: Option<Glyphs>,
    /// The font family for Chinese or Japanese characters, if there are any.
    pub cjk: Option<&'static str>,
    pub warnings: Vec<String>,
    /// Section numbers read `§ 3`.
    pub section_sign: bool,
    /// The text names its footnotes by their numbers: "supra note 4".
    pub counts_notes: bool,
    /// The chapter whose number the author's numbering prints before each
    /// heading's own: 3 in `(..n) => "3." + …`.
    pub chapter: Option<u64>,
    /// The sections are numbered I, II, III on the author's pages.
    pub roman_sections: bool,
    /// The text names sections by numbers that were typed.
    pub names_sections: bool,
    /// Text-level content inside formulas. LaTeX maths in this model refers to
    /// entry `n` as [`MATH_PART`]` n `[`MATH_PART_END`].
    pub math_parts: Vec<Inlines>,
    /// The class this paper had in LaTeX.
    pub own: Option<crate::Own>,
    /// What the author's own pages say, to find out what is missing.
    pub printed: crate::net::Printed,
    /// Taken into `printed`.
    pub formulas: crate::net::Translated,
    /// The names of all labels.
    pub labels: Vec<String>,
    /// The files on disk that were read.
    pub inputs: Vec<std::path::PathBuf>,
}

/// See [`Paper::math_parts`].
pub const MATH_PART: char = '\u{e000}';
pub const MATH_PART_END: char = '\u{e001}';
/// Characters drawn as pictures, one per page of a PDF.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Glyphs {
    pub chars: Vec<char>,
    /// Words from right to left, on the pages after those.
    pub words: Vec<String>,
    /// Index into [`Paper::assets`].
    pub asset: usize,
}

/// How a series of sections, figures or equations is numbered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Series {
    /// What stands before each number, `S` or `SI-`.
    pub prefix: String,
    pub numerals: Numerals,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Numerals {
    #[default]
    Arabic,
    Roman,
    Letters,
}

impl Numerals {
    /// The LaTeX command that prints a counter so.
    pub fn command(self) -> &'static str {
        match self {
            Self::Arabic => "arabic",
            Self::Roman => "Roman",
            Self::Letters => "Alph",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibFile {
    /// File name without directory, e.g. `refs.bib`.
    pub name: String,
    /// Always BibTeX text; Hayagriva YAML is converted.
    pub text: String,
}

/// Title page data, by role.
#[derive(Debug, Clone, Default)]
pub struct Front {
    pub title: Inlines,
    pub subtitle: Inlines,
    /// The title once more in a second language, as the page has it.
    pub translated: Inlines,
    pub authors: Vec<Author>,
    /// The authors once more in other letters, as the template was told them.
    pub others: String,
    /// The page names nobody; the one author says so.
    pub anonymous: bool,
    /// The names that the page keeps to itself.
    pub hidden: Vec<String>,
    pub affiliations: Vec<Affiliation>,
    pub abstract_: Vec<Block>,
    pub keywords: Vec<Inlines>,
    pub date: Inlines,
    /// Acknowledgements, funding or notes found on the title page.
    pub thanks: Vec<Inlines>,
    /// Title-page text whose role we could not tell. Printed, never dropped.
    pub unplaced: Vec<Inlines>,
    /// When the journal received, revised or accepted the paper.
    pub history: Vec<HistoryDate>,
    /// What only the old layout needed, such as `Submission #142`. Kept as a
    /// comment.
    pub asides: Vec<String>,
    /// Lines whose dates or conference went into fields, word for word, for
    /// the classes that do not print all of it.
    pub lines: Vec<String>,
    /// Every line of the title page as printed, but the abstract. What the new
    /// page lacks of them is told.
    pub page: Vec<String>,
    /// Initials that said who works where, and the words over them.
    pub signs: Vec<String>,
    pub wording: Wording,
    pub event: Option<Event>,
    /// The short title that the paper's own running head shows.
    pub running: Option<String>,
}

/// `Received 3 June 2025`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryDate {
    pub stage: Stage,
    /// The paper's own word for it, such as `Eingegangen`.
    pub word: String,
    pub date: String,
}

/// A stage on a paper's way to print.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Received,
    Revised,
    Accepted,
    Published,
}

/// The conference or journal a paper goes to, as templates ask for it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Event {
    pub name: String,
    /// `CHI '25`.
    pub short: String,
    pub date: String,
    pub place: String,
    pub year: String,
    pub doi: String,
    pub isbn: String,
    pub journal: String,
}

/// What the paper itself calls things on its title page, where it says so.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wording {
    /// The word above the abstract.
    pub abstract_: Option<String>,
    /// The word before the keywords.
    pub keywords: Option<String>,
    /// `Autrice correspondante`.
    pub corresponding: Option<String>,
    /// The sentence about equal contributions.
    pub equal: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Author {
    pub name: String,
    /// `T. Quiroga Lens`, where the paper itself shortens the name.
    pub short: Option<String>,
    /// Indices into [`Front::affiliations`].
    pub affiliations: Vec<usize>,
    pub email: Option<String>,
    pub orcid: Option<String>,
    pub url: Option<String>,
    pub corresponding: bool,
    pub equal_contribution: bool,
    /// `Senior Member, IEEE`, which only that society prints.
    pub membership: Option<String>,
    pub note: Option<Inlines>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Affiliation {
    pub department: Option<String>,
    /// The organisation; the whole affiliation when parts are unknown.
    pub institution: String,
    pub address: Option<String>,
    pub city: Option<String>,
    pub region: Option<String>,
    pub postcode: Option<String>,
    pub country: Option<String>,
}

pub type Inlines = Vec<Inline>;

/// Block-level content.
#[derive(Debug, Clone)]
pub enum Block {
    Heading {
        level: usize,
        body: Inlines,
        label: Option<String>,
        numbered: bool,
        /// The author's number, level by level; empty when there is none.
        count: Vec<u64>,
    },
    /// Everything after this is an appendix.
    AppendixStart,
    /// What the appendices from here on are called, where the class has
    /// another word: `Anexo` after those called `Apêndice`.
    AppendixWord(String),
    /// Sections count from here in a way that no class has: `S1`, `S2`.
    Series(Series),
    Par(Inlines),
    List(List),
    Terms(Vec<(Inlines, Vec<Block>)>),
    /// Symbols, names or dates in a column, each with its text beside it.
    Pairs(Vec<(Inlines, Vec<Block>)>),
    Quote {
        body: Vec<Block>,
        attribution: Option<Inlines>,
    },
    Code {
        text: String,
        lang: Option<String>,
        /// A name that is printed on the code, such as that of the language.
        title: Option<String>,
        /// The author prints line numbers.
        numbered: bool,
    },
    Equation(Equation),
    Figure(Figure),
    /// A table outside any figure.
    Table(Table),
    /// A picture outside any figure.
    Graphic(Graphic),
    /// Things set side by side in a figure.
    Grid(Grid),
    Theorem(Theorem),
    Algorithm(Algorithm),
    Align(Align, Vec<Block>),
    /// A framed or shaded box.
    Boxed(Vec<Block>),
    Rule,
    PageBreak,
    Bibliography {
        title: Option<Inlines>,
    },
    /// A reference list that the author typed, with a label on each entry.
    References(Vec<Reference>),
}

#[derive(Debug, Clone)]
pub struct Reference {
    pub key: String,
    /// The label the author printed, unless it is just the entry's number.
    pub label: Option<String>,
    pub body: Inlines,
    /// On the first of a list: its title, where that says more than
    /// "References".
    pub title: Option<Inlines>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone)]
pub struct List {
    pub ordered: bool,
    /// Numbering pattern as Typst writes it, e.g. `(a)`; ordered lists only.
    pub pattern: Option<String>,
    pub start: u64,
    /// The command for marks in bold or italics, e.g. `textbf`.
    pub look: Option<&'static str>,
    pub tight: bool,
    pub items: Vec<ListItem>,
}

#[derive(Debug, Clone, Default)]
pub struct ListItem {
    pub number: Option<u64>,
    /// What the author sees in front of the item, e.g. `(b)`; ordered lists.
    pub mark: Option<String>,
    pub label: Option<String>,
    pub body: Vec<Block>,
}

/// A display equation. Rows are kept apart so that each can be numbered.
#[derive(Debug, Clone, Default)]
pub struct Equation {
    /// LaTeX maths per row, `&` marking alignment points.
    pub rows: Vec<EquationRow>,
    pub numbered: bool,
    pub label: Option<String>,
    /// The number as the author sees it, e.g. `(2.3)`.
    pub number: Option<String>,
    /// Every row carries its own number, see [`EquationRow::numbered`].
    pub per_row: bool,
    /// What follows starts a new paragraph.
    pub ends_par: bool,
    /// Another label, which a show rule put on it.
    pub alias: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EquationRow {
    pub tex: String,
    /// Set by packages that number rows one by one.
    pub label: Option<String>,
    pub tag: Option<String>,
    /// Only meaningful when rows are numbered one by one.
    pub numbered: bool,
    pub number: Option<String>,
    /// The author typed the number as `[1]`.
    pub square: bool,
    /// Estimated width in thousandths of an em.
    pub width: u32,
    /// What stands between the `&`s.
    pub cells: Vec<EquationCell>,
    /// Where the row may be broken if it is too long for the column.
    pub breaks: Vec<Break>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EquationCell {
    pub width: u32,
    /// Starts with a relation or an operator.
    pub sign: bool,
}

/// A place in a formula where a line may end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Break {
    /// Byte offset into the row; the next line starts here.
    pub at: usize,
    /// Width of what comes before.
    pub width: u32,
    pub kind: BreakKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakKind {
    /// Between two statements set apart by a wide space.
    Clause,
    /// After a comma that separates two statements.
    Comma,
    /// Before `=`, `\leq`, …
    Relation,
    /// Before `+`, `-`, …
    Binary,
    /// Between two factors.
    Factor,
    /// Before an operator inside brackets.
    Inner,
    /// After a comma inside brackets.
    Argument,
    /// Inside brackets within brackets, or between factors inside brackets.
    Deep,
    /// Inside `\left … \right`, which have to be of a fixed size then: that of
    /// `\big`, `\Big`, `\bigg` or `\Bigg`. Then how bad a place it is.
    Tall(u8, u8),
}

#[derive(Debug, Clone)]
pub struct Figure {
    pub kind: FigureKind,
    /// The word printed before the number, e.g. `Listing`.
    pub word: String,
    pub body: Vec<Block>,
    pub caption: Option<Inlines>,
    pub label: Option<String>,
    pub numbered: bool,
    /// The number that the author's PDF prints.
    pub number: Option<String>,
    /// Spans both columns in a two-column class.
    pub wide: bool,
    pub placement: Placement,
    /// Panels, when the body is a grid of sub-figures.
    pub panels: Vec<Panel>,
    pub panel_columns: usize,
    /// The text speaks of the left and the right one.
    pub sided: bool,
    pub letters: Letters,
    /// The width that the author's page has for it, or 0.
    pub room: f64,
}

/// What the panels of a figure are counted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Letters {
    #[default]
    Lower,
    Upper,
    Roman,
    Cyrillic,
}

impl Letters {
    pub fn get(self, i: usize) -> Option<&'static str> {
        let all = match self {
            Self::Lower => "a b c d e f g h i j k l m n o p q r s t u v w x y z",
            Self::Upper => "A B C D E F G H I J K L M N O P Q R S T U V W X Y Z",
            Self::Roman => "i ii iii iv v vi vii viii ix x xi xii",
            Self::Cyrillic => "а б в г д е ж з и к л м н п",
        };
        all.split(' ').nth(i)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FigureKind {
    Image,
    Table,
    Code,
    /// Any other kind, with the word it is called by, e.g. `Scheme`.
    Other(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Placement {
    #[default]
    Here,
    Top,
    Bottom,
    Auto,
}

#[derive(Debug, Clone)]
pub struct Grid {
    /// Shares of the width, one per column.
    pub widths: Vec<f64>,
    pub cells: Vec<GridCell>,
}

#[derive(Debug, Clone)]
pub struct GridCell {
    pub x: usize,
    pub y: usize,
    pub colspan: usize,
    pub body: Vec<Block>,
}

#[derive(Debug, Clone)]
pub struct Panel {
    /// Share of the figure's width.
    pub width: f64,
    pub body: Vec<Block>,
    pub caption: Option<Inlines>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Table {
    pub columns: Vec<Column>,
    /// Number of leading rows that form the header.
    pub header_rows: usize,
    pub rows: Vec<Row>,
    /// `rules[i]` is the line above row `i`; the last entry closes the table.
    pub rules: Vec<RowRule>,
    /// `vrules[i]` is true when a line runs before column `i`.
    pub vrules: Vec<bool>,
    /// Which of these are dashed: `rules`, then `vrules`.
    pub dashed: (Vec<bool>, Vec<bool>),
}

#[derive(Debug, Clone, Default)]
pub struct Column {
    pub align: Option<Align>,
    /// Share of the text width, when the column has a fixed or fractional width.
    pub width: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, Default)]
pub struct Cell {
    /// Zero-based column where the cell starts.
    pub x: usize,
    pub colspan: usize,
    pub rowspan: usize,
    pub align: Option<Align>,
    /// A cell over several rows whose content stands beside the first of them.
    pub at_top: bool,
    pub fill: Option<Color>,
    pub body: Vec<Block>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RowRule {
    #[default]
    None,
    /// Full width; thick lines become `\toprule`/`\bottomrule`.
    Full { heavy: bool },
    /// Half-open column ranges.
    Partial(Vec<(usize, usize)>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// A picture file.
#[derive(Debug, Clone)]
pub struct Graphic {
    /// Index into [`Paper::assets`].
    pub asset: usize,
    pub width: Option<Size>,
    pub alt: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    /// Fraction of the surrounding text width.
    Relative(f64),
    /// TeX big points (Typst `pt`).
    Points(f64),
}

/// A picture to ship. Drawn ones are vector PDFs.
#[derive(Debug, Clone)]
pub struct Asset {
    pub path: String,
    pub data: Vec<u8>,
    /// Natural width in points, when known.
    pub width_pt: Option<f64>,
    /// Height over width, when known.
    pub ratio: Option<f64>,
    /// The text in a drawn one.
    pub words: String,
}

#[derive(Debug, Clone)]
pub struct Theorem {
    /// Environment family: `theorem`, `lemma`, `proof`, `definition`, …
    pub kind: String,
    /// The word printed, e.g. `Theorem` or `Satz`.
    pub word: String,
    pub name: Option<Inlines>,
    pub label: Option<String>,
    pub numbered: bool,
    /// The number as the author's PDF prints it, e.g. `2.3`. `@label`: that of
    /// another statement, which is said here once more.
    pub number: Option<String>,
    /// The author set the statement in italics as a whole.
    pub italic: bool,
    pub body: Vec<Block>,
}

#[derive(Debug, Clone)]
pub struct Algorithm {
    /// The word printed before the number, e.g. `Algoritmo`.
    pub word: String,
    pub caption: Option<Inlines>,
    pub label: Option<String>,
    pub numbered: bool,
    /// The number that the author's PDF prints.
    pub number: Option<String>,
    /// Lines with their indent depth.
    pub lines: Vec<AlgorithmLine>,
    pub line_numbers: bool,
}

#[derive(Debug, Clone, Default)]
pub struct AlgorithmLine {
    pub step: Step,
    /// How far the line is set in, beyond what its blocks do.
    pub depth: usize,
    /// Has a number, when the algorithm has them.
    pub numbered: bool,
    /// That number, if it is known.
    pub number: Option<u64>,
    pub body: Inlines,
    /// Set at the right margin, usually a comment.
    pub aside: Option<Inlines>,
}

/// What a line of pseudocode does. The body holds what follows the keyword.
#[derive(Debug, Clone, Default)]
pub enum Step {
    #[default]
    Plain,
    /// What goes in and what comes out, with the author's word for it.
    Input(String),
    Output(String),
    Open(Loop),
    /// A procedure or function: its name; the body has the arguments.
    Routine(Loop, Inlines),
    ElseIf,
    Else,
    Until,
    Return,
    /// `shown` when the author prints a line for it.
    Close {
        of: Loop,
        shown: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Loop {
    For,
    ForAll,
    While,
    Endless,
    Repeat,
    If,
    Procedure,
    Function,
}

/// Text-level content.
#[derive(Debug, Clone)]
pub enum Inline {
    /// Plain Unicode text; the writer escapes it.
    Text(String),
    Break,
    /// A tie, `~`.
    NoBreakSpace,
    Strong(Inlines),
    Emph(Inlines),
    SmallCaps(Inlines),
    Underline(Inlines),
    Overline(Inlines),
    /// Set at an angle, in degrees counted against the clock.
    Turned(i32, Inlines),
    Strike(Inlines),
    Sub(Inlines),
    Super(Inlines),
    Colored(Color, Inlines),
    Highlight(Color, Inlines),
    /// Inline code.
    Code(String),
    /// Quoted text; the writer picks the marks.
    Quoted(Inlines),
    /// LaTeX maths without the dollars.
    Math(String),
    Ref(Ref),
    Cite(Cite),
    Link {
        url: String,
        body: Inlines,
    },
    /// Jump to a place in the paper that is not a numbered thing.
    Jump {
        label: String,
        body: Inlines,
    },
    /// Empty anchor for a label on running text.
    Anchor(String),
    Footnote {
        body: Vec<Block>,
        label: Option<String>,
        /// As the author's PDF counts it.
        number: Option<u64>,
        /// Nothing in the text leads to it.
        bare: bool,
    },
    /// A second mark for an earlier footnote.
    FootnoteRef(String),
    Graphic(Graphic),
    /// A line to write on, so many points long or as long as there is room.
    Blank {
        width: Option<f64>,
        dots: bool,
    },
    /// Short lines over each other, as in a word with its gloss below it.
    Stack(Vec<Inlines>),
    /// Blocks met inside a line, such as a display in an emphasized
    /// statement. Only while lowering: the paragraph is split there.
    Held(Vec<Block>),
}

/// A live cross-reference.
#[derive(Debug, Clone)]
pub struct Ref {
    pub label: String,
    pub target: RefTarget,
    /// Words before the number. Empty when the author asked for none.
    pub supplement: Inlines,
    /// The author wrote the supplement by hand (`@fig[Panel]`).
    pub custom: bool,
    /// Print the page number instead.
    pub page: bool,
    /// A panel named in the caption of its own figure: only its letter.
    pub part: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefTarget {
    Heading { level: usize },
    Appendix { level: usize },
    Equation,
    Figure(FigureKind),
    Theorem(String),
    Algorithm,
    Footnote,
    ListItem,
    Other,
}

#[derive(Debug, Clone)]
pub struct Cite {
    pub items: Vec<CiteItem>,
    pub form: CiteForm,
}

#[derive(Debug, Clone)]
pub struct CiteItem {
    pub key: String,
    /// Page or section after the citation.
    pub supplement: Option<Inlines>,
    /// What Typst prints for a form that is more than a number: the authors
    /// (`Prose`, `Author`), the year or the full reference. For styles that
    /// cannot print it themselves.
    pub shown: Inlines,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CiteForm {
    #[default]
    Normal,
    /// Author in the sentence, `Knuth (1984)`.
    Prose,
    Author,
    Year,
    Full,
    /// Listed but not shown, `\nocite`.
    Hidden,
}
