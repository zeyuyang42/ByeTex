//! Characters → LaTeX maths.
//!
//! Typst keeps every symbol as a Unicode character, styled letters included.
//! [`SYMBOLS`] says what a LaTeX author types for it; the packages behind the
//! commands are listed where they are loaded, in `write/math.rs`.

use std::collections::HashMap;
use std::sync::LazyLock;

use codex::styling::{to_style, MathStyle};

/// A math alphabet, i.e. a command around letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Alphabet {
    /// No command: italic letters, upright digits.
    Default,
    Rm,
    It,
    Bf,
    /// `\boldsymbol`, for bold italics and anything else that has to be bold.
    Bold,
    Bb,
    /// Blackboard digits and small letters are not in the AMS fonts.
    BbOne,
    Cal,
    /// Calligraphic small letters.
    CalSmall,
    Scr,
    Frak,
    Sf,
    SfIt,
    Tt,
}

impl Alphabet {
    pub fn command(self) -> &'static str {
        match self {
            Self::Default => "",
            Self::Rm => "\\mathrm",
            Self::It => "\\mathit",
            Self::Bf => "\\mathbf",
            Self::Bold => "\\boldsymbol",
            Self::Bb => "\\mathbb",
            Self::BbOne => "\\mathbbm",
            Self::Cal => "\\mathcal",
            Self::CalSmall => "\\mathpzc",
            Self::Scr => "\\mathscr",
            Self::Frak => "\\mathfrak",
            Self::Sf => "\\mathsf",
            Self::SfIt => "\\mathsfit",
            Self::Tt => "\\mathtt",
        }
    }
}

/// A letter or digit in a style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letter {
    pub alphabet: Alphabet,
    /// Wrapped in `\boldsymbol` on top of the alphabet.
    pub bold: bool,
    pub tex: String,
}

/// How a character prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Glyph {
    Letter(Letter),
    Symbol(&'static str),
    /// Belongs in `\text`.
    Text,
    /// Nothing in LaTeX looks like it.
    Unknown,
}

/// Styled characters (𝐱, ℝ, 𝔤, …) → plain character and style.
static STYLED: LazyLock<HashMap<char, (char, MathStyle)>> = LazyLock::new(|| {
    use MathStyle::*;
    let bases = ('A'..='Z')
        .chain('a'..='z')
        .chain('0'..='9')
        .chain('Α'..='Ω')
        .chain('α'..='ω')
        .chain("ϵϑϰϕϱϖϴıȷϜϝ".chars());
    let styles = [
        Bold,
        Italic,
        BoldItalic,
        Chancery,
        BoldChancery,
        Roundhand,
        BoldRoundhand,
        Fraktur,
        BoldFraktur,
        SansSerif,
        SansSerifBold,
        SansSerifItalic,
        SansSerifBoldItalic,
        Monospace,
        DoubleStruck,
        DoubleStruckItalic,
    ];
    let mut map = HashMap::new();
    for base in bases {
        for style in styles {
            if let Some(c) = to_style(base, style).next() {
                if c != base {
                    map.entry(c).or_insert((base, style));
                }
            }
        }
    }
    map.insert('∇', ('∇', Plain));
    map.insert('∂', ('∂', Plain));
    map
});

/// Whether a command prints a letter, such as `\varphi`.
pub fn is_letter(command: &str) -> bool {
    let named = |tex: &str| tex.strip_prefix('\\') == Some(command);
    GREEK_UPPER
        .iter()
        .chain(GREEK_LOWER)
        .any(|(_, tex, up)| named(tex) || named(up))
}

/// Signs that the fonts of Typst tell apart, though LaTeX has one for both.
pub fn is_shape(c: char) -> bool {
    matches!(c, '•' | '\u{2190}'..='\u{21ff}' | '\u{2200}'..='\u{22ff}' | '\u{2300}'..='\u{23ff}'
        | '\u{25a0}'..='\u{2bff}')
        // Too close for that.
        && !"∗∕∶∼⋅−∎".contains(c)
}

/// The larger sign of a pair that shares a command, when the paper has both.
pub fn larger(c: char, has: impl Fn(char) -> bool) -> Option<&'static str> {
    let (small, tex) = match c {
        '▷' if !has('⊳') => ('▹', "\\rhd"),
        '◁' if !has('⊲') => ('◃', "\\lhd"),
        '▽' => ('▿', "\\bigtriangledown"),
        _ => return None,
    };
    has(small).then_some(tex)
}

/// The letter behind a styled one.
pub fn plain(c: char) -> Option<char> {
    STYLED.get(&c).map(|(base, _)| *base)
}

pub fn glyph(c: char, style: MathStyle) -> Glyph {
    let (c, style) = match STYLED.get(&c) {
        Some(&(base, own)) if base != c => (base, own),
        _ => (c, style),
    };
    let double = matches!(
        style,
        MathStyle::DoubleStruck | MathStyle::DoubleStruckItalic
    );
    if double
        && (c.is_numeric() && c != '1'
            || to_style(c, style)
                .next()
                .is_some_and(|s| s != c && !c.is_ascii()))
    {
        return Glyph::Unknown;
    }
    if let Some(letter) = letter(c, style) {
        return Glyph::Letter(letter);
    }
    if let Some(tex) = symbol(c) {
        return Glyph::Symbol(tex);
    }
    if is_texty(c) {
        Glyph::Text
    } else {
        Glyph::Unknown
    }
}

/// Characters of running text that the standard LaTeX fonts have. Letters of
/// other scripts are drawn: no maths font has them.
fn is_texty(c: char) -> bool {
    matches!(c, '\u{a1}'..='\u{17e}' | '\u{218}'..='\u{21b}')
        || "–—‘’‚“”„‹›‰‱※№™℠℃€₡₦₩₫₱".contains(c)
}

/// Characters that LaTeX writes as a sub- or superscript.
pub fn raised(c: char) -> Option<String> {
    const UP: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾";
    const LOW: &str = "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎";
    let plain = |i: usize| "0123456789+-=()".chars().nth(i);
    if c == '°' {
        return Some("{}^\\circ".to_string());
    }
    if let Some(c) = UP.chars().position(|u| u == c).and_then(plain) {
        return Some(format!("{{}}^{c}"));
    }
    if let Some(c) = LOW.chars().position(|u| u == c).and_then(plain) {
        return Some(format!("{{}}_{c}"));
    }
    match c {
        'ⁿ' => Some("{}^n".to_string()),
        'ⁱ' => Some("{}^i".to_string()),
        // Concatenation of words, as logicians write it.
        '⏜' => Some("{}^\\frown".to_string()),
        _ => None,
    }
}

fn letter(c: char, style: MathStyle) -> Option<Letter> {
    use MathStyle::*;
    let make = |alphabet, bold, tex: &str| {
        Some(Letter {
            alphabet,
            bold,
            tex: tex.to_string(),
        })
    };
    let bold = matches!(
        style,
        Bold | BoldItalic
            | BoldChancery
            | BoldRoundhand
            | BoldFraktur
            | SansSerifBold
            | SansSerifBoldItalic
    );
    if c.is_ascii_alphanumeric() {
        let s = c.to_string();
        let digit = c.is_ascii_digit();
        let small = c.is_ascii_lowercase();
        return match style {
            Italic => make(Alphabet::Default, false, &s),
            Bold => make(Alphabet::Bf, false, &s),
            BoldItalic if digit => make(Alphabet::Bf, false, &s),
            BoldItalic => make(Alphabet::Bold, false, &s),
            Chancery | BoldChancery if small => make(Alphabet::CalSmall, false, &s),
            Chancery | BoldChancery => make(Alphabet::Cal, bold, &s),
            Roundhand | BoldRoundhand if small => make(Alphabet::CalSmall, false, &s),
            Roundhand | BoldRoundhand => make(Alphabet::Scr, bold, &s),
            Fraktur | BoldFraktur => make(Alphabet::Frak, bold, &s),
            SansSerif | SansSerifBold => make(Alphabet::Sf, bold, &s),
            SansSerifItalic | SansSerifBoldItalic => make(Alphabet::SfIt, bold, &s),
            Monospace => make(Alphabet::Tt, false, &s),
            DoubleStruck | DoubleStruckItalic => match c {
                'k' => make(Alphabet::Default, false, "\\Bbbk"),
                '1' => make(Alphabet::BbOne, false, "1"),
                _ if small => make(Alphabet::BbOne, false, &s),
                _ if digit => None,
                _ => make(Alphabet::Bb, false, &s),
            },
            _ if digit => make(Alphabet::Default, false, &s),
            _ => make(Alphabet::Rm, false, &s),
        };
    }
    // Greek. The printed shapes decide: Typst's φ is the open one, `\varphi`.
    let alphabet = if bold {
        Alphabet::Bold
    } else {
        Alphabet::Default
    };
    if let Some((_, latin)) = GREEK_LATIN.iter().find(|(g, _)| *g == c) {
        return match style {
            Italic => make(Alphabet::It, false, latin),
            Bold | SansSerifBold => make(Alphabet::Bf, false, latin),
            BoldItalic | SansSerifBoldItalic => make(Alphabet::Bold, false, latin),
            _ => make(Alphabet::Rm, false, latin),
        };
    }
    if let Some((_, tex, italic)) = GREEK_UPPER.iter().find(|(g, ..)| *g == c) {
        let slanted = matches!(style, Italic | BoldItalic | SansSerifBoldItalic);
        return make(alphabet, false, if slanted { italic } else { tex });
    }
    if let Some((_, tex, upright)) = GREEK_LOWER.iter().find(|(g, ..)| *g == c) {
        let upright_style = matches!(style, Plain | Bold | SansSerifBold) && !upright.is_empty();
        return make(alphabet, false, if upright_style { upright } else { tex });
    }
    let tex = match c {
        'ο' => "o",
        'ı' => "\\imath",
        'ȷ' => "\\jmath",
        'ϝ' | 'Ϝ' => "\\digamma",
        '∂' => "\\partial",
        '∇' => "\\nabla",
        _ => return None,
    };
    make(alphabet, false, tex)
}

/// Capitals that LaTeX takes from the Latin alphabet.
const GREEK_LATIN: &[(char, &str)] = &[
    ('Α', "A"),
    ('Β', "B"),
    ('Ε', "E"),
    ('Ζ', "Z"),
    ('Η', "H"),
    ('Ι', "I"),
    ('Κ', "K"),
    ('Μ', "M"),
    ('Ν', "N"),
    ('Ο', "O"),
    ('Ρ', "P"),
    ('Τ', "T"),
    ('Χ', "X"),
];

/// Capital, upright command, italic command.
const GREEK_UPPER: &[(char, &str, &str)] = &[
    ('Γ', "\\Gamma", "\\varGamma"),
    ('Δ', "\\Delta", "\\varDelta"),
    ('Θ', "\\Theta", "\\varTheta"),
    ('ϴ', "\\Theta", "\\varTheta"),
    ('ϒ', "\\Upsilon", "\\varUpsilon"),
    ('Λ', "\\Lambda", "\\varLambda"),
    ('Ξ', "\\Xi", "\\varXi"),
    ('Π', "\\Pi", "\\varPi"),
    ('Σ', "\\Sigma", "\\varSigma"),
    ('Υ', "\\Upsilon", "\\varUpsilon"),
    ('Φ', "\\Phi", "\\varPhi"),
    ('Ψ', "\\Psi", "\\varPsi"),
    ('Ω', "\\Omega", "\\varOmega"),
];

/// Small letter, italic command, upright command.
const GREEK_LOWER: &[(char, &str, &str)] = &[
    ('α', "\\alpha", "\\upalpha"),
    ('β', "\\beta", "\\upbeta"),
    ('ϐ', "\\beta", "\\upbeta"),
    ('γ', "\\gamma", "\\upgamma"),
    ('δ', "\\delta", "\\updelta"),
    ('ε', "\\varepsilon", "\\upvarepsilon"),
    ('ϵ', "\\epsilon", "\\upepsilon"),
    ('ζ', "\\zeta", "\\upzeta"),
    ('η', "\\eta", "\\upeta"),
    ('θ', "\\theta", "\\uptheta"),
    ('ϑ', "\\vartheta", "\\upvartheta"),
    ('ι', "\\iota", "\\upiota"),
    ('κ', "\\kappa", "\\upkappa"),
    ('ϰ', "\\varkappa", ""),
    ('λ', "\\lambda", "\\uplambda"),
    ('μ', "\\mu", "\\upmu"),
    ('ν', "\\nu", "\\upnu"),
    ('ξ', "\\xi", "\\upxi"),
    ('π', "\\pi", "\\uppi"),
    ('ϖ', "\\varpi", "\\upvarpi"),
    ('ρ', "\\rho", "\\uprho"),
    ('ϱ', "\\varrho", ""),
    ('σ', "\\sigma", "\\upsigma"),
    ('ς', "\\varsigma", ""),
    ('τ', "\\tau", "\\uptau"),
    ('υ', "\\upsilon", "\\upupsilon"),
    ('φ', "\\varphi", "\\upvarphi"),
    ('ϕ', "\\phi", "\\upphi"),
    ('χ', "\\chi", "\\upchi"),
    ('ψ', "\\psi", "\\uppsi"),
    ('ω', "\\omega", "\\upomega"),
];

pub fn symbol(c: char) -> Option<&'static str> {
    static MAP: LazyLock<HashMap<char, &'static str>> =
        LazyLock::new(|| SYMBOLS.iter().copied().collect());
    MAP.get(&c).copied()
}

/// A delimiter that `\left`, `\right`, `\middle` and `\big` accept.
pub fn delimiter(c: char) -> Option<&'static str> {
    Some(match c {
        '(' => "(",
        ')' => ")",
        '[' => "[",
        ']' => "]",
        '{' => "\\{",
        '}' => "\\}",
        '|' | '∣' => "|",
        '‖' | '∥' => "\\|",
        '⟨' => "\\langle",
        '⟩' => "\\rangle",
        '⌊' => "\\lfloor",
        '⌋' => "\\rfloor",
        '⌈' => "\\lceil",
        '⌉' => "\\rceil",
        '⟦' => "\\llbracket",
        '⟧' => "\\rrbracket",
        '⟮' => "\\lgroup",
        '⟯' => "\\rgroup",
        '⎰' => "\\lmoustache",
        '⎱' => "\\rmoustache",
        '⌜' => "\\ulcorner",
        '⌝' => "\\urcorner",
        '⌞' => "\\llcorner",
        '⌟' => "\\lrcorner",
        '/' | '⁄' | '∕' => "/",
        '\\' => "\\backslash",
        '↑' => "\\uparrow",
        '↓' => "\\downarrow",
        '↕' => "\\updownarrow",
        '⇑' => "\\Uparrow",
        '⇓' => "\\Downarrow",
        '⇕' => "\\Updownarrow",
        _ => return None,
    })
}

/// A bracket that grows, after `prefix` (`\\left`, `\\big`). What LaTeX has only
/// in simple form is set two or three times.
pub fn grown(c: char, prefix: &str) -> Option<String> {
    let parts: &[&str] = match c {
        '⦀' => &["|", "|", "|"],
        '⟪' => &["\\langle", "\\langle"],
        '⟫' => &["\\rangle", "\\rangle"],
        '⦅' => &["(", "("],
        '⦆' => &[")", ")"],
        '⦃' => &["\\{", "|"],
        '⦄' => &["|", "\\}"],
        '⟬' => &["\\lgroup", "\\lgroup"],
        '⟭' => &["\\rgroup", "\\rgroup"],
        '❲' | '⟅' => &["\\lgroup"],
        '❳' | '⟆' => &["\\rgroup"],
        _ => return delimiter(c).map(|d| format!("{prefix}{d}")),
    };
    let parts: Vec<String> = parts.iter().map(|p| format!("{prefix}{p}")).collect();
    Some(parts.join("\\!"))
}

/// Operators that LaTeX knows by name, and whether it sets limits on them.
pub fn operator(name: &str) -> Option<(&'static str, bool)> {
    const NAMES: &[(&str, &str, bool)] = &[
        ("arccos", "\\arccos", false),
        ("arcsin", "\\arcsin", false),
        ("arctan", "\\arctan", false),
        ("arg", "\\arg", false),
        ("cos", "\\cos", false),
        ("cosh", "\\cosh", false),
        ("cot", "\\cot", false),
        ("coth", "\\coth", false),
        ("csc", "\\csc", false),
        ("deg", "\\deg", false),
        ("det", "\\det", true),
        ("dim", "\\dim", false),
        ("exp", "\\exp", false),
        ("gcd", "\\gcd", true),
        ("hom", "\\hom", false),
        ("inf", "\\inf", true),
        ("ker", "\\ker", false),
        ("lg", "\\lg", false),
        ("lim", "\\lim", true),
        ("lim inf", "\\liminf", true),
        ("lim sup", "\\limsup", true),
        ("liminf", "\\liminf", true),
        ("limsup", "\\limsup", true),
        ("ln", "\\ln", false),
        ("log", "\\log", false),
        ("max", "\\max", true),
        ("min", "\\min", true),
        ("Pr", "\\Pr", true),
        ("sec", "\\sec", false),
        ("sin", "\\sin", false),
        ("sinh", "\\sinh", false),
        ("sup", "\\sup", true),
        ("tan", "\\tan", false),
        ("tanh", "\\tanh", false),
    ];
    NAMES
        .iter()
        .find(|(n, ..)| *n == name)
        .map(|&(_, tex, limits)| (tex, limits))
}

/// `(\over command, \wide command for several letters, below the base)`.
pub fn accent(c: char) -> Option<(&'static str, &'static str)> {
    Some(match c {
        '\u{300}' | '`' => ("\\grave", "\\grave"),
        '\u{301}' | '´' => ("\\acute", "\\acute"),
        '\u{302}' | '^' | 'ˆ' => ("\\hat", "\\widehat"),
        '\u{303}' | '~' | '˜' | '∼' => ("\\tilde", "\\widetilde"),
        '\u{304}' | '¯' => ("\\bar", "\\overline"),
        '\u{305}' | '‾' => ("\\overline", "\\overline"),
        '\u{306}' | '˘' => ("\\breve", "\\breve"),
        '\u{307}' | '˙' => ("\\dot", "\\dot"),
        '\u{308}' | '¨' => ("\\ddot", "\\ddot"),
        '\u{20db}' => ("\\dddot", "\\dddot"),
        '\u{20dc}' => ("\\ddddot", "\\ddddot"),
        '\u{30a}' => ("\\mathring", "\\mathring"),
        '\u{30c}' | 'ˇ' => ("\\check", "\\check"),
        '\u{20d6}' | '←' => ("\\overleftarrow", "\\overleftarrow"),
        '\u{20d7}' | '→' => ("\\vec", "\\overrightarrow"),
        '\u{20e1}' | '↔' => ("\\overleftrightarrow", "\\overleftrightarrow"),
        '\u{331}' | '\u{332}' | '_' => ("\\underline", "\\underline"),
        '\u{20de}' => ("\\boxed", "\\boxed"),
        '\u{20ee}' => ("\\underleftarrow", "\\underleftarrow"),
        '\u{20ef}' => ("\\underrightarrow", "\\underrightarrow"),
        '\u{34d}' => ("\\underleftrightarrow", "\\underleftrightarrow"),
        '⏞' => ("\\overbrace", "\\overbrace"),
        '⏟' => ("\\underbrace", "\\underbrace"),
        '⎴' => ("\\overbracket", "\\overbracket"),
        '⎵' => ("\\underbracket", "\\underbracket"),
        '⏜' => ("\\wideparen", "\\wideparen"),
        _ => return None,
    })
}

/// What goes into `\overset`/`\underset` for the other accents.
pub fn mark(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{20d0}' => "\\leftharpoonup",
        '\u{20d1}' => "\\rightharpoonup",
        '\u{30b}' => "\\prime\\prime",
        '\u{323}' => ".",
        '\u{324}' => "..",
        '\u{325}' => "\\circ",
        '\u{32c}' => "\\vee",
        '\u{32d}' => "\\wedge",
        '\u{330}' => "\\sim",
        '⏝' => "\\smile",
        '\u{30d}' => "|",
        '\u{310}' => "\\smile",
        '\u{311}' => "\\frown",
        '\u{32e}' => "\\smile",
        '\u{32f}' => "\\frown",
        '\u{20e8}' => "\\ldots",
        '\u{20ec}' => "\\rightharpoondown",
        '\u{20ed}' => "\\leftharpoondown",
        '\u{20f0}' => "*",
        _ => return None,
    })
}

/// A combining mark on some LaTeX maths, for what LaTeX can set. `relation`:
/// the maths is a sign like `=`, which `\\not` fits.
pub fn marked(tex: &str, mark: char, relation: bool) -> Option<String> {
    Some(match mark {
        '\u{338}' | '\u{20d2}' if relation => {
            let gap = if tex.starts_with(|c: char| c.is_ascii_alphabetic()) {
                " "
            } else {
                ""
            };
            format!("\\not{gap}{tex}")
        }
        '\u{337}' | '\u{338}' => format!("\\slashed{{{tex}}}"),
        '\u{333}' => format!("\\underline{{\\underline{{{tex}}}}}"),
        '\u{33f}' => format!("\\overline{{\\overline{{{tex}}}}}"),
        '\u{20dd}' => format!("\\text{{\\textcircled{{$\\scriptstyle {tex}$}}}}"),
        '\u{20e7}' => format!("\\overline{{{tex}|}}"),
        _ => match (accent(mark), self::mark(mark)) {
            (Some((command, _)), _) => format!("{command}{{{tex}}}"),
            (_, Some(sign)) => {
                let command = if is_below(mark) {
                    "\\underset"
                } else {
                    "\\overset"
                };
                format!("{command}{{{sign}}}{{{tex}}}")
            }
            _ => return None,
        },
    })
}

fn is_below(mark: char) -> bool {
    matches!(mark, '\u{316}'..='\u{319}' | '\u{31c}'..='\u{333}' | '\u{339}'..='\u{33c}'
        | '\u{347}'..='\u{349}' | '\u{34d}' | '\u{34e}' | '\u{353}'..='\u{356}'
        | '\u{20e8}' | '\u{20ec}'..='\u{20ef}')
}

/// Characters without ink or width.
pub fn is_nothing(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}'..='\u{2064}' | '\u{fe00}'..='\u{fe0f}'
        | '\u{feff}' | '\u{ad}')
}

/// A mark that sits on the letter before it.
pub fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{20d0}'..='\u{20f0}')
}

const SYMBOLS: &[(char, &str)] = &[
    // Typed as they are.
    ('!', "!"),
    ('"', "\\text{\"}"),
    ('#', "\\#"),
    ('$', "\\$"),
    ('%', "\\%"),
    ('&', "\\&"),
    ('\'', "\\prime"),
    ('(', "("),
    (')', ")"),
    ('*', "*"),
    ('+', "+"),
    (',', ","),
    ('-', "-"),
    ('.', "."),
    ('/', "/"),
    (':', ":"),
    (';', ";"),
    ('<', "<"),
    ('=', "="),
    ('>', ">"),
    ('?', "?"),
    ('@', "@"),
    ('[', "["),
    ('\\', "\\backslash"),
    (']', "]"),
    ('^', "\\text{\\textasciicircum}"),
    ('_', "\\_"),
    ('`', "\\text{`}"),
    ('{', "\\{"),
    ('|', "|"),
    ('}', "\\}"),
    ('~', "\\sim"),
    ('−', "-"),
    ('∗', "*"),
    ('⁎', "*"),
    ('∶', ":"),
    ('∷', "::"),
    ('≔', ":="),
    ('≕', "=:"),
    ('⩴', "::="),
    ('…', "\\ldots"),
    ('⁄', "/"),
    ('∕', "/"),
    // Spaces that are characters.
    ('\u{a0}', "~"),
    ('\u{202f}', "\\,"),
    ('\u{2002}', "\\enspace"),
    ('\u{2003}', "\\quad"),
    ('\u{2004}', "\\;"),
    ('\u{2005}', "\\:"),
    ('\u{2006}', "\\,"),
    ('\u{205f}', "\\:"),
    ('\u{2007}', "\\enspace"),
    ('\u{2008}', "\\,"),
    ('\u{2009}', "\\,"),
    ('\u{200a}', "\\,"),
    // Delimiters.
    ('‖', "\\|"),
    ('⦀', "|\\!|\\!|"),
    ('⟨', "\\langle"),
    ('⟩', "\\rangle"),
    ('⟪', "\\langle\\!\\langle"),
    ('⟫', "\\rangle\\!\\rangle"),
    ('⌈', "\\lceil"),
    ('⌉', "\\rceil"),
    ('⌊', "\\lfloor"),
    ('⌋', "\\rfloor"),
    ('⌜', "\\ulcorner"),
    ('⌝', "\\urcorner"),
    ('⌞', "\\llcorner"),
    ('⌟', "\\lrcorner"),
    ('⟦', "\\llbracket"),
    ('⟧', "\\rrbracket"),
    (' ', "\\ "),
    ('⟅', "\\mathopen{\\lbag}"),
    ('⟆', "\\mathclose{\\rbag}"),
    ('⦅', "(\\!("),
    ('⦆', ")\\!)"),
    ('⦃', "\\{\\!|"),
    ('⦄', "|\\!\\}"),
    ('⦇', "\\llparenthesis"),
    ('⦈', "\\rrparenthesis"),
    // Letter-likes.
    ('ℏ', "\\hbar"),
    ('ħ', "\\hbar"),
    ('ℎ', "h"),
    ('ℓ', "\\ell"),
    ('ℑ', "\\Im"),
    ('ℜ', "\\Re"),
    ('℘', "\\wp"),
    ('℧', "\\mho"),
    ('Ⅎ', "\\Finv"),
    ('⅁', "\\Game"),
    ('ℵ', "\\aleph"),
    ('ℶ', "\\beth"),
    ('ℷ', "\\gimel"),
    ('ℸ', "\\daleth"),
    ('א', "\\aleph"),
    ('ב', "\\beth"),
    ('ג', "\\gimel"),
    ('ד', "\\daleth"),
    ('ð', "\\eth"),
    ('∂', "\\partial"),
    ('∇', "\\nabla"),
    ('∆', "\\Delta"),
    ('Ω', "\\Omega"),
    ('µ', "\\mu"),
    ('Å', "\\text{\\AA}"),
    ('Å', "\\text{\\AA}"),
    ('∞', "\\infty"),
    ('∅', "\\varnothing"),
    ('⌀', "\\varnothing"),
    ('∀', "\\forall"),
    ('∃', "\\exists"),
    ('∄', "\\nexists"),
    ('∁', "\\complement"),
    ('¬', "\\neg"),
    ('⊤', "\\top"),
    ('⊥', "\\bot"),
    ('∠', "\\angle"),
    ('∡', "\\measuredangle"),
    ('∢', "\\sphericalangle"),
    ('√', "\\surd"),
    ('∴', "\\therefore"),
    ('∵', "\\because"),
    ('♭', "\\flat"),
    ('♮', "\\natural"),
    ('♯', "\\sharp"),
    ('♠', "\\spadesuit"),
    ('♡', "\\heartsuit"),
    ('♢', "\\diamondsuit"),
    ('♣', "\\clubsuit"),
    ('✓', "\\checkmark"),
    ('✔', "\\text{\\ding{52}}"),
    ('✗', "\\text{\\ding{55}}"),
    ('✘', "\\text{\\ding{56}}"),
    ('✠', "\\maltese"),
    ('☉', "\\astrosun"),
    ('♀', "\\female"),
    ('♂', "\\male"),
    ('§', "\\S"),
    ('¶', "\\P"),
    ('£', "\\pounds"),
    ('©', "\\text{\\textcopyright}"),
    ('®', "\\text{\\textregistered}"),
    ('™', "\\text{\\texttrademark}"),
    ('€', "\\text{\\texteuro}"),
    ('¢', "\\text{\\textcent}"),
    ('¥', "\\yen"),
    ('‰', "\\text{\\textperthousand}"),
    ('–', "\\text{--}"),
    ('—', "\\text{---}"),
    ('―', "\\text{---}"),
    ('‐', "\\text{-}"),
    ('‑', "\\text{-}"),
    ('“', "\\text{``}"),
    ('”', "\\text{''}"),
    ('‘', "\\text{`}"),
    ('’', "\\text{'}"),
    ('½', "\\tfrac{1}{2}"),
    ('¼', "\\tfrac{1}{4}"),
    ('¾', "\\tfrac{3}{4}"),
    ('⅓', "\\tfrac{1}{3}"),
    ('⅔', "\\tfrac{2}{3}"),
    // Shapes.
    ('□', "\\square"),
    ('◻', "\\square"),
    ('■', "\\blacksquare"),
    ('◼', "\\blacksquare"),
    ('∎', "\\blacksquare"),
    ('◇', "\\Diamond"),
    ('◊', "\\lozenge"),
    ('⧫', "\\blacklozenge"),
    ('⋄', "\\diamond"),
    ('★', "\\bigstar"),
    ('△', "\\triangle"),
    ('▵', "\\vartriangle"),
    ('▽', "\\triangledown"),
    ('▿', "\\triangledown"),
    ('▷', "\\triangleright"),
    ('▹', "\\triangleright"),
    ('◁', "\\triangleleft"),
    ('◃', "\\triangleleft"),
    ('▲', "\\blacktriangle"),
    ('▴', "\\blacktriangle"),
    ('▼', "\\blacktriangledown"),
    ('▾', "\\blacktriangledown"),
    ('▶', "\\blacktriangleright"),
    ('▸', "\\blacktriangleright"),
    ('◀', "\\blacktriangleleft"),
    ('◂', "\\blacktriangleleft"),
    ('○', "\\bigcirc"),
    ('◯', "\\bigcirc"),
    ('●', "\\CIRCLE"),
    ('◦', "\\circ"),
    ('⬡', "\\varhexagon"),
    ('⬠', "\\pentagon"),
    ('◆', "\\text{\\ding{117}}"),
    ('⬥', "\\blacklozenge"),
    ('⬧', "\\blacklozenge"),
    ('⬩', "{\\scriptstyle\\blacklozenge}"),
    ('⬪', "{\\scriptstyle\\blacklozenge}"),
    ('⬦', "\\Diamond"),
    ('⬨', "\\lozenge"),
    ('⬫', "\\lozenge"),
    ('▪', "{\\scriptstyle\\blacksquare}"),
    ('◾', "\\blacksquare"),
    ('⬛', "\\blacksquare"),
    ('▫', "{\\scriptstyle\\square}"),
    ('◽', "\\square"),
    ('⬜', "\\square"),
    ('▢', "\\square"),
    ('☐', "\\square"),
    ('☒', "\\boxtimes"),
    ('⬤', "\\CIRCLE"),
    ('⦁', "\\bullet"),
    ('☆', "\\text{\\ding{73}}"),
    ('♦', "\\text{\\ding{169}}"),
    ('♥', "\\text{\\ding{170}}"),
    ('‵', "\\backprime"),
    ('‶', "\\backprime\\backprime"),
    ('‷', "\\backprime\\backprime\\backprime"),
    ('‼', "!!"),
    ('⁇', "??"),
    ('⁈', "?!"),
    ('⁉', "!?"),
    ('‒', "\\text{--}"),
    ('⟘', "\\bot"),
    ('⟙', "\\top"),
    // Binary operators.
    ('∸', "\\mathbin{\\dot{-}}"),
    ('⨣', "\\mathbin{\\hat{+}}"),
    ('⨶', "\\mathbin{\\hat{\\otimes}}"),
    ('⧻', "\\mathbin{+\\!+\\!+}"),
    ('⟑', "\\mathbin{\\dot{\\wedge}}"),
    ('⟇', "\\mathbin{\\dot{\\vee}}"),
    ('⨾', "\\mathbin{\\fatsemi}"),
    ('⨟', "\\mathbin{\\fatsemi}"),
    ('±', "\\pm"),
    ('∓', "\\mp"),
    ('×', "\\times"),
    ('÷', "\\div"),
    ('·', "\\cdot"),
    ('⋅', "\\cdot"),
    ('∘', "\\circ"),
    ('⚬', "\\circ"),
    ('•', "\\bullet"),
    ('∙', "\\bullet"),
    ('⋆', "\\star"),
    ('†', "\\dagger"),
    ('‡', "\\ddagger"),
    ('∖', "\\setminus"),
    ('∩', "\\cap"),
    ('∪', "\\cup"),
    ('⊎', "\\uplus"),
    ('⊍', "\\mathbin{\\dot{\\cup}}"),
    ('⩀', "\\mathbin{\\dot{\\cap}}"),
    ('⊓', "\\sqcap"),
    ('⊔', "\\sqcup"),
    ('⋒', "\\Cap"),
    ('⋓', "\\Cup"),
    ('∧', "\\wedge"),
    ('∨', "\\vee"),
    ('⋏', "\\curlywedge"),
    ('⋎', "\\curlyvee"),
    ('⊻', "\\veebar"),
    ('⊼', "\\barwedge"),
    ('⩞', "\\doublebarwedge"),
    ('⊕', "\\oplus"),
    ('⊖', "\\ominus"),
    ('⊗', "\\otimes"),
    ('⧸', "\\big/"),
    ('⧹', "\\big\\backslash"),
    ('⊘', "\\oslash"),
    ('⊙', "\\odot"),
    ('⊚', "\\circledcirc"),
    ('⊛', "\\circledast"),
    ('⊝', "\\circleddash"),
    ('⦸', "\\obslash"),
    ('⌽', "\\obar"),
    ('⦶', "\\obar"),
    ('⧀', "\\olessthan"),
    ('⧁', "\\ogreaterthan"),
    ('⊞', "\\boxplus"),
    ('⊟', "\\boxminus"),
    ('⊠', "\\boxtimes"),
    ('⊡', "\\boxdot"),
    ('⧆', "\\boxast"),
    ('⧇', "\\boxcircle"),
    ('⧈', "\\boxbox"),
    ('⧅', "\\boxbslash"),
    ('◫', "\\boxbar"),
    ('∔', "\\dotplus"),
    ('⋇', "\\divideontimes"),
    ('⋉', "\\ltimes"),
    ('⋊', "\\rtimes"),
    ('⋋', "\\leftthreetimes"),
    ('⋌', "\\rightthreetimes"),
    ('≀', "\\wr"),
    ('⨿', "\\amalg"),
    ('⊺', "\\intercal"),
    ('⅋', "\\mathbin{\\bindnasrepma}"),
    ('⫴', "\\interleave"),
    ('⫽', "\\sslash"),
    ('⫾', "\\talloblong"),
    ('⩓', "\\mathbin{\\wedge\\!\\!\\!\\wedge}"),
    ('⩔', "\\mathbin{\\vee\\!\\!\\!\\vee}"),
    ('⧺', "\\mathbin{+\\!+}"),
    // Large operators.
    ('∑', "\\sum"),
    ('∏', "\\prod"),
    ('∐', "\\coprod"),
    ('⋀', "\\bigwedge"),
    ('⋁', "\\bigvee"),
    ('⋂', "\\bigcap"),
    ('⋃', "\\bigcup"),
    ('⨀', "\\bigodot"),
    ('⨁', "\\bigoplus"),
    ('⨂', "\\bigotimes"),
    ('⨃', "\\mathop{\\dot{\\bigcup}}"),
    ('⨄', "\\biguplus"),
    ('⨅', "\\bigsqcap"),
    ('⨆', "\\bigsqcup"),
    ('⨉', "\\bigtimes"),
    ('⫼', "\\biginterleave"),
    ('∫', "\\int"),
    ('∬', "\\iint"),
    ('∭', "\\iiint"),
    ('⨌', "\\iiiint"),
    ('∮', "\\oint"),
    ('∯', "\\oiint"),
    ('∲', "\\varointclockwise"),
    ('∳', "\\ointctrclockwise"),
    ('⨍', "\\fint"),
    ('⨖', "\\sqint"),
    // Relations.
    ('⪻', "\\mathrel{\\prec\\mkern-8mu\\prec}"),
    ('⪼', "\\mathrel{\\succ\\mkern-8mu\\succ}"),
    ('⩪', "\\mathrel{\\dot{\\sim}}"),
    ('⩮', "\\overset{*}{=}"),
    ('⟛', "\\mathrel{\\dashv\\vdash}"),
    ('⇸', "\\mathrel{\\mkern8mu\\mapstochar\\mkern-8mu\\to}"),
    (
        '⇷',
        "\\mathrel{\\mkern8mu\\mapstochar\\mkern-8mu\\leftarrow}",
    ),
    ('≠', "\\neq"),
    ('≡', "\\equiv"),
    ('≢', "\\not\\equiv"),
    ('≤', "\\leq"),
    ('≥', "\\geq"),
    ('⩽', "\\leqslant"),
    ('⩾', "\\geqslant"),
    ('≰', "\\nleq"),
    ('≱', "\\ngeq"),
    ('≮', "\\nless"),
    ('≯', "\\ngtr"),
    ('≦', "\\leqq"),
    ('≧', "\\geqq"),
    ('≨', "\\lneqq"),
    ('≩', "\\gneqq"),
    ('⪇', "\\lneq"),
    ('⪈', "\\gneq"),
    ('≪', "\\ll"),
    ('≫', "\\gg"),
    ('⋘', "\\lll"),
    ('⋙', "\\ggg"),
    ('⋖', "\\lessdot"),
    ('⋗', "\\gtrdot"),
    ('≲', "\\lesssim"),
    ('≳', "\\gtrsim"),
    ('≴', "\\not\\lesssim"),
    ('≵', "\\not\\gtrsim"),
    ('⋦', "\\lnsim"),
    ('⋧', "\\gnsim"),
    ('⪅', "\\lessapprox"),
    ('⪆', "\\gtrapprox"),
    ('⪉', "\\lnapprox"),
    ('⪊', "\\gnapprox"),
    ('≶', "\\lessgtr"),
    ('≷', "\\gtrless"),
    ('≸', "\\not\\lessgtr"),
    ('≹', "\\not\\gtrless"),
    ('⋚', "\\lesseqgtr"),
    ('⋛', "\\gtreqless"),
    ('⪋', "\\lesseqqgtr"),
    ('⪌', "\\gtreqqless"),
    ('⪕', "\\eqslantless"),
    ('⪖', "\\eqslantgtr"),
    ('≺', "\\prec"),
    ('≻', "\\succ"),
    ('⪯', "\\preceq"),
    ('⪰', "\\succeq"),
    ('≼', "\\preccurlyeq"),
    ('≽', "\\succcurlyeq"),
    ('⊀', "\\nprec"),
    ('⊁', "\\nsucc"),
    ('⋠', "\\not\\preccurlyeq"),
    ('⋡', "\\not\\succcurlyeq"),
    ('≾', "\\precsim"),
    ('≿', "\\succsim"),
    ('⋨', "\\precnsim"),
    ('⋩', "\\succnsim"),
    ('⪷', "\\precapprox"),
    ('⪸', "\\succapprox"),
    ('⪹', "\\precnapprox"),
    ('⪺', "\\succnapprox"),
    ('⪵', "\\precneqq"),
    ('⪶', "\\succneqq"),
    ('⋞', "\\curlyeqprec"),
    ('⋟', "\\curlyeqsucc"),
    ('∼', "\\sim"),
    ('≁', "\\nsim"),
    ('∽', "\\backsim"),
    ('⋍', "\\backsimeq"),
    ('≂', "\\eqsim"),
    ('≃', "\\simeq"),
    ('≄', "\\not\\simeq"),
    ('≅', "\\cong"),
    ('≇', "\\ncong"),
    ('≈', "\\approx"),
    ('≉', "\\not\\approx"),
    ('≊', "\\approxeq"),
    ('≍', "\\asymp"),
    ('≭', "\\not\\asymp"),
    ('≎', "\\Bumpeq"),
    ('≏', "\\bumpeq"),
    ('≐', "\\doteq"),
    ('≑', "\\Doteq"),
    ('≒', "\\fallingdotseq"),
    ('≓', "\\risingdotseq"),
    ('≖', "\\eqcirc"),
    ('≗', "\\circeq"),
    ('≜', "\\triangleq"),
    ('≝', "\\overset{\\mathrm{def}}{=}"),
    ('≟', "\\overset{?}{=}"),
    ('≙', "\\overset{\\wedge}{=}"),
    ('≚', "\\overset{\\vee}{=}"),
    ('≛', "\\overset{\\star}{=}"),
    ('≞', "\\overset{\\mathrm{m}}{=}"),
    ('≬', "\\between"),
    ('∝', "\\propto"),
    ('∣', "\\mid"),
    ('∤', "\\nmid"),
    ('∥', "\\parallel"),
    ('∦', "\\nparallel"),
    ('⟂', "\\perp"),
    ('⫫', "\\mathrel{\\perp\\!\\!\\!\\perp}"),
    ('∈', "\\in"),
    ('∊', "\\in"),
    ('∉', "\\notin"),
    ('∋', "\\ni"),
    ('∍', "\\ni"),
    ('∌', "\\not\\ni"),
    ('⊂', "\\subset"),
    ('⊃', "\\supset"),
    ('⊄', "\\not\\subset"),
    ('⊅', "\\not\\supset"),
    ('⊆', "\\subseteq"),
    ('⊇', "\\supseteq"),
    ('⊈', "\\nsubseteq"),
    ('⊉', "\\nsupseteq"),
    ('⊊', "\\subsetneq"),
    ('⊋', "\\supsetneq"),
    ('⫅', "\\subseteqq"),
    ('⫆', "\\supseteqq"),
    ('⫋', "\\subsetneqq"),
    ('⫌', "\\supsetneqq"),
    ('⋐', "\\Subset"),
    ('⋑', "\\Supset"),
    ('⊏', "\\sqsubset"),
    ('⊐', "\\sqsupset"),
    ('⊑', "\\sqsubseteq"),
    ('⊒', "\\sqsupseteq"),
    ('⋢', "\\not\\sqsubseteq"),
    ('⋣', "\\not\\sqsupseteq"),
    ('⊢', "\\vdash"),
    ('⊣', "\\dashv"),
    ('⊦', "\\vdash"),
    ('⊧', "\\models"),
    ('⊨', "\\vDash"),
    ('⊩', "\\Vdash"),
    ('⊪', "\\Vvdash"),
    ('⊬', "\\nvdash"),
    ('⊭', "\\nvDash"),
    ('⊮', "\\nVdash"),
    ('⊯', "\\nVDash"),
    ('⊲', "\\vartriangleleft"),
    ('⊳', "\\vartriangleright"),
    ('⊴', "\\trianglelefteq"),
    ('⊵', "\\trianglerighteq"),
    ('⋪', "\\ntriangleleft"),
    ('⋫', "\\ntriangleright"),
    ('⋬', "\\ntrianglelefteq"),
    ('⋭', "\\ntrianglerighteq"),
    ('⋈', "\\bowtie"),
    ('⨝', "\\Join"),
    ('⋔', "\\pitchfork"),
    ('⊸', "\\multimap"),
    ('⌢', "\\frown"),
    ('⌣', "\\smile"),
    // Dots.
    ('⋯', "\\cdots"),
    ('⋮', "\\vdots"),
    ('⋱', "\\ddots"),
    ('⋰', "\\iddots"),
    // Arrows.
    ('→', "\\to"),
    ('←', "\\leftarrow"),
    ('↔', "\\leftrightarrow"),
    ('↑', "\\uparrow"),
    ('↓', "\\downarrow"),
    ('↕', "\\updownarrow"),
    ('⇒', "\\Rightarrow"),
    ('⇐', "\\Leftarrow"),
    ('⇔', "\\Leftrightarrow"),
    ('⇑', "\\Uparrow"),
    ('⇓', "\\Downarrow"),
    ('⇕', "\\Updownarrow"),
    ('⟶', "\\longrightarrow"),
    ('⟵', "\\longleftarrow"),
    ('⟷', "\\longleftrightarrow"),
    // LaTeX has no long one.
    ('⟹', "\\Longrightarrow"),
    ('⟸', "\\Longleftarrow"),
    ('⟺', "\\Longleftrightarrow"),
    ('↦', "\\mapsto"),
    ('⟼', "\\longmapsto"),
    ('↤', "\\mapsfrom"),
    ('⟻', "\\longmapsfrom"),
    ('⤇', "\\Mapsto"),
    ('⤆', "\\Mapsfrom"),
    ('⟾', "\\Longmapsto"),
    ('⟽', "\\Longmapsfrom"),
    ('↪', "\\hookrightarrow"),
    ('↩', "\\hookleftarrow"),
    ('↣', "\\rightarrowtail"),
    ('↢', "\\leftarrowtail"),
    ('↠', "\\twoheadrightarrow"),
    ('↞', "\\twoheadleftarrow"),
    ('↛', "\\nrightarrow"),
    ('↚', "\\nleftarrow"),
    ('↮', "\\nleftrightarrow"),
    ('⇏', "\\nRightarrow"),
    ('⇍', "\\nLeftarrow"),
    ('⇎', "\\nLeftrightarrow"),
    ('⇝', "\\rightsquigarrow"),
    ('↝', "\\rightsquigarrow"),
    ('↭', "\\leftrightsquigarrow"),
    ('⇢', "\\dashrightarrow"),
    ('⇠', "\\dashleftarrow"),
    ('⇛', "\\Rrightarrow"),
    ('⇚', "\\Lleftarrow"),
    ('⇾', "\\rightarrowtriangle"),
    ('⇽', "\\leftarrowtriangle"),
    ('⇿', "\\leftrightarrowtriangle"),
    ('↗', "\\nearrow"),
    ('↘', "\\searrow"),
    ('↙', "\\swarrow"),
    ('↖', "\\nwarrow"),
    ('⇀', "\\rightharpoonup"),
    ('⇁', "\\rightharpoondown"),
    ('↼', "\\leftharpoonup"),
    ('↽', "\\leftharpoondown"),
    ('↾', "\\upharpoonright"),
    ('↿', "\\upharpoonleft"),
    ('⇂', "\\downharpoonright"),
    ('⇃', "\\downharpoonleft"),
    ('⇌', "\\rightleftharpoons"),
    ('⇋', "\\leftrightharpoons"),
    ('⇄', "\\rightleftarrows"),
    ('⇆', "\\leftrightarrows"),
    ('⇉', "\\rightrightarrows"),
    ('⇇', "\\leftleftarrows"),
    ('⇈', "\\upuparrows"),
    ('⇊', "\\downdownarrows"),
    ('↰', "\\Lsh"),
    ('↱', "\\Rsh"),
    ('↶', "\\curvearrowleft"),
    ('↷', "\\curvearrowright"),
    ('↺', "\\circlearrowleft"),
    ('↻', "\\circlearrowright"),
    ('↫', "\\looparrowleft"),
    ('↬', "\\looparrowright"),
    ('↯', "\\lightning"),
];
