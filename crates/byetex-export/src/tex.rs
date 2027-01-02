//! LaTeX text: escaping and Unicode.
//!
//! pdfLaTeX knows the accented Latin letters and a few symbols by itself, so
//! those stay as typed. [`escape`] turns everything else that has a customary
//! command into that command. Whatever is left over, here or in text printed
//! elsewhere (code, bibliography files), gets a definition in the preamble from
//! [`extras`], so that no character can stop a paper from compiling.

use std::collections::BTreeSet;

use unicode_normalization::char::{decompose_canonical, is_combining_mark};
use unicode_normalization::UnicodeNormalization;

/// Non-ASCII characters that LaTeX sets on its own in the T1 encoding.
const KNOWN: &str = "\u{a0}¡¢£¤¥¦§¨©ª«¬\u{ad}®¯°±²³´µ¶·¸¹º»¼½¾¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖ×ØÙÚÛÜÝÞß\
àáâãäåæçèéêëìíîïðñòóôõö÷øùúûüýþÿĀāĂăĄąĆćĈĉĊċČčĎďĐđĒēĔĕĖėĘęĚěĜĝĞğĠġĢģĤĥĨĩĪīĬĭĮįİıĲĳĴĵĶķĹĺĻļĽľŁłŃń\
ŅņŇňŊŋŌōŎŏŐőŒœŔŕŖŗŘřŚśŜŝŞşŠšŢţŤťŨũŪūŬŭŮůŰűŲųŴŵŶŷŸŹźŻżŽžƒǍǎǏǐǑǒǓǔǢǣǦǧǨǩǪǫǰǴǵȘșȚțȲȳ\
ḂḃḍḞḟḠḡḥḰḱḷṃṅṇṛṣṭẎẏẐẑẞỲỳ\u{200c}\u{2010}\u{2011}\u{2012}–—―‖‘’‚“”„†‡•‰‱‹›※⁄⁎⁒₡₤₦₩₫€₱℃№℗℞℠™℧℮←↑→↓␢␣◦◯♪⟨⟩\
ﬀﬁﬂﬃﬄﬅﬆ";

/// The hyphen at which no line ends.
const HYPHEN: char = '\u{2011}';

/// Symbols and the maths that prints them.
const SYMBOLS: &[(char, &str)] = &[
    ('ϒ', "\\Upsilon"),
    ('ϴ', "\\Theta"),
    ('϶', "\\backepsilon"),
    ('−', "-"),
    ('∗', "\\ast"),
    ('∙', "\\bullet"),
    ('⋅', "\\cdot"),
    ('∘', "\\circ"),
    ('∓', "\\mp"),
    ('∕', "/"),
    ('∖', "\\setminus"),
    ('⁺', "^{+}"),
    ('≤', "\\leq"),
    ('≥', "\\geq"),
    ('⩽', "\\leqslant"),
    ('⩾', "\\geqslant"),
    ('≪', "\\ll"),
    ('≫', "\\gg"),
    ('≠', "\\neq"),
    ('≈', "\\approx"),
    ('≃', "\\simeq"),
    ('≅', "\\cong"),
    ('≡', "\\equiv"),
    ('≢', "\\not\\equiv"),
    ('≲', "\\lesssim"),
    ('≳', "\\gtrsim"),
    ('∼', "\\sim"),
    ('≁', "\\nsim"),
    ('∝', "\\propto"),
    ('≜', "\\triangleq"),
    ('≔', ":="),
    ('≐', "\\doteq"),
    ('≺', "\\prec"),
    ('≻', "\\succ"),
    ('⪯', "\\preceq"),
    ('⪰', "\\succeq"),
    ('∞', "\\infty"),
    ('∂', "\\partial"),
    ('∇', "\\nabla"),
    ('∆', "\\Delta"),
    ('∅', "\\emptyset"),
    ('⌀', "\\varnothing"),
    ('∈', "\\in"),
    ('∉', "\\notin"),
    ('∋', "\\ni"),
    ('⊂', "\\subset"),
    ('⊃', "\\supset"),
    ('⊆', "\\subseteq"),
    ('⊇', "\\supseteq"),
    ('⊊', "\\subsetneq"),
    ('∩', "\\cap"),
    ('∪', "\\cup"),
    ('⊔', "\\sqcup"),
    ('⊓', "\\sqcap"),
    ('⊎', "\\uplus"),
    ('∧', "\\wedge"),
    ('∨', "\\vee"),
    ('⊕', "\\oplus"),
    ('⊖', "\\ominus"),
    ('⊗', "\\otimes"),
    ('⊘', "\\oslash"),
    ('⊙', "\\odot"),
    ('⊥', "\\perp"),
    ('⊤', "\\top"),
    ('∥', "\\parallel"),
    ('∣', "\\mid"),
    ('∤', "\\nmid"),
    ('⊢', "\\vdash"),
    ('⊣', "\\dashv"),
    ('⊨', "\\models"),
    ('⊩', "\\Vdash"),
    ('∀', "\\forall"),
    ('∃', "\\exists"),
    ('∄', "\\nexists"),
    ('∴', "\\therefore"),
    ('∵', "\\because"),
    ('∑', "\\sum"),
    ('∏', "\\prod"),
    ('∐', "\\coprod"),
    ('∫', "\\int"),
    ('∮', "\\oint"),
    ('∬', "\\iint"),
    ('∭', "\\iiint"),
    ('√', "\\surd"),
    ('∠', "\\angle"),
    ('⌈', "\\lceil"),
    ('⌉', "\\rceil"),
    ('⌊', "\\lfloor"),
    ('⌋', "\\rfloor"),
    ('⟦', "[\\![\\,"),
    ('⟧', "\\,]\\!]"),
    ('⟪', "\\langle\\!\\langle"),
    ('⟫', "\\rangle\\!\\rangle"),
    ('←', "\\leftarrow"),
    ('→', "\\rightarrow"),
    ('↑', "\\uparrow"),
    ('↓', "\\downarrow"),
    ('↔', "\\leftrightarrow"),
    ('↕', "\\updownarrow"),
    ('⇐', "\\Leftarrow"),
    ('⇒', "\\Rightarrow"),
    ('⇔', "\\Leftrightarrow"),
    ('⇑', "\\Uparrow"),
    ('⇓', "\\Downarrow"),
    ('⟵', "\\longleftarrow"),
    ('⟶', "\\longrightarrow"),
    ('⟷', "\\longleftrightarrow"),
    ('⟸', "\\Longleftarrow"),
    ('⟹', "\\Longrightarrow"),
    ('⟺', "\\Longleftrightarrow"),
    ('↦', "\\mapsto"),
    ('⟼', "\\longmapsto"),
    ('↗', "\\nearrow"),
    ('↘', "\\searrow"),
    ('↙', "\\swarrow"),
    ('↖', "\\nwarrow"),
    ('↪', "\\hookrightarrow"),
    ('↩', "\\hookleftarrow"),
    ('↠', "\\twoheadrightarrow"),
    ('↣', "\\rightarrowtail"),
    ('⇀', "\\rightharpoonup"),
    ('⇌', "\\rightleftharpoons"),
    ('⇄', "\\rightleftarrows"),
    ('⇝', "\\rightsquigarrow"),
    ('↝', "\\rightsquigarrow"),
    ('↻', "\\circlearrowright"),
    ('↺', "\\circlearrowleft"),
    ('⋯', "\\cdots"),
    ('⋮', "\\vdots"),
    ('⋱', "\\ddots"),
    ('⋆', "\\star"),
    ('★', "\\bigstar"),
    ('☆', "\\star"),
    ('⋄', "\\diamond"),
    ('◇', "\\Diamond"),
    ('⧫', "\\blacklozenge"),
    ('◊', "\\lozenge"),
    ('□', "\\square"),
    ('▫', "\\square"),
    ('■', "\\blacksquare"),
    ('▪', "\\blacksquare"),
    ('∎', "\\blacksquare"),
    ('▲', "\\blacktriangle"),
    ('△', "\\triangle"),
    ('▼', "\\blacktriangledown"),
    ('▽', "\\triangledown"),
    ('▶', "\\blacktriangleright"),
    ('▸', "\\blacktriangleright"),
    ('‣', "\\blacktriangleright"),
    ('▷', "\\triangleright"),
    ('▹', "\\triangleright"),
    ('◀', "\\blacktriangleleft"),
    ('◂', "\\blacktriangleleft"),
    ('◁', "\\triangleleft"),
    ('○', "\\bigcirc"),
    ('✓', "\\checkmark"),
    ('✔', "\\checkmark"),
    ('♠', "\\spadesuit"),
    ('♣', "\\clubsuit"),
    ('♡', "\\heartsuit"),
    ('♢', "\\diamondsuit"),
    ('ȷ', "\\jmath"),
    ('♯', "\\sharp"),
    ('♭', "\\flat"),
    ('♮', "\\natural"),
    ('′', "'"),
    ('″', "''"),
    ('‴', "'''"),
    ('‵', "\\backprime"),
    ('ℓ', "\\ell"),
    ('ℏ', "\\hbar"),
    ('ℎ', "h"),
    ('℘', "\\wp"),
    ('ℜ', "\\Re"),
    ('ℑ', "\\Im"),
    ('ℵ', "\\aleph"),
    ('ℶ', "\\beth"),
    ('ℂ', "\\mathbb{C}"),
    ('ℍ', "\\mathbb{H}"),
    ('ℕ', "\\mathbb{N}"),
    ('ℙ', "\\mathbb{P}"),
    ('ℚ', "\\mathbb{Q}"),
    ('ℝ', "\\mathbb{R}"),
    ('ℤ', "\\mathbb{Z}"),
    ('ℬ', "\\mathcal{B}"),
    ('ℰ', "\\mathcal{E}"),
    ('ℱ', "\\mathcal{F}"),
    ('ℋ', "\\mathcal{H}"),
    ('ℐ', "\\mathcal{I}"),
    ('ℒ', "\\mathcal{L}"),
    ('ℳ', "\\mathcal{M}"),
    ('ℛ', "\\mathcal{R}"),
    ('ℊ', "\\mathpzc{g}"),
    ('ℯ', "\\mathpzc{e}"),
    ('ℴ', "\\mathpzc{o}"),
    ('∛', "\\sqrt[3]{\\,}"),
    ('∜', "\\sqrt[4]{\\,}"),
    ('⅓', "\\tfrac{1}{3}"),
    ('⅔', "\\tfrac{2}{3}"),
    ('⅕', "\\tfrac{1}{5}"),
    ('⅖', "\\tfrac{2}{5}"),
    ('⅗', "\\tfrac{3}{5}"),
    ('⅘', "\\tfrac{4}{5}"),
    ('⅙', "\\tfrac{1}{6}"),
    ('⅚', "\\tfrac{5}{6}"),
    ('⅛', "\\tfrac{1}{8}"),
    ('⅜', "\\tfrac{3}{8}"),
    ('⅝', "\\tfrac{5}{8}"),
    ('⅞', "\\tfrac{7}{8}"),
];

/// Characters printed by a text command.
const COMMANDS: &[(char, &str)] = &[
    ('\u{ad}', "\\-"),
    ('\u{200b}', "\\hspace{0pt}"),
    ('\u{200d}', ""),
    ('\u{2060}', "\\nobreak{}"),
    ('\u{feff}', ""),
    ('\u{2002}', "\\enspace{}"),
    ('\u{2003}', "\\quad{}"),
    ('\u{2004}', "\\;"),
    ('\u{2005}', "\\:"),
    ('\u{2006}', "\\,"),
    ('\u{2007}', "\\enspace{}"),
    ('\u{2008}', "\\,"),
    ('\u{2009}', "\\,"),
    ('\u{200a}', "\\,"),
    ('\u{202f}', "\\,"),
    ('\u{205f}', "\\:"),
    ('\u{3000}', "\\quad{}"),
    ('\u{2028}', " "),
    ('\u{2029}', " "),
    ('⸺', "------"),
    ('◆', "\\ding{117}"),
    ('♥', "\\ding{170}"),
    ('♦', "\\ding{169}"),
    ('✗', "\\ding{55}"),
    ('✘', "\\ding{56}"),
    ('✕', "\\ding{53}"),
    ('❌', "\\ding{55}"),
    ('✅', "\\ding{52}"),
    ('☑', "\\ding{52}"),
    ('✉', "\\ding{41}"),
    ('📧', "\\ding{41}"),
    ('✦', "\\ding{70}"),
    ('✱', "\\ding{81}"),
    ('❖', "\\ding{118}"),
    ('➔', "\\ding{212}"),
    ('➜', "\\ding{220}"),
    ('☎', "\\ding{37}"),
    ('●', "\\ding{108}"),
    ('⚫', "\\ding{108}"),
    ('ʼ', "\\textquoteright{}"),
    ('ʻ', "\\textquoteleft{}"),
    ('ʹ', "$^{\\prime}$"),
];

const SUPERSCRIPTS: &str = "⁰0¹1²2³3⁴4⁵5⁶6⁷7⁸8⁹9⁺+⁻-⁼=⁽(⁾)ⁿnⁱiᵃaᵇbᶜcᵈdᵉeᶠfᵍgʰhʲjᵏkˡlᵐmᵒoᵖpʳrˢsᵗtᵘuᵛvʷwˣxʸyᶻzᵀTᴺNᴴHᴬAᴮBᴰDᴱEᴳGᴵIᴶJᴷKᴸLᴹMᴼOᴾPᴿRᵁUᵂW";
const SUBSCRIPTS: &str = "₀0₁1₂2₃3₄4₅5₆6₇7₈8₉9₊+₋-₌=₍(₎)ₐaₑeₒoₓxₕhₖkₗlₘmₙnₚpₛsₜtᵢiⱼjᵣrᵤuᵥv";

/// Accents LaTeX can set over or under any letter.
const ACCENTS: &[(char, &str)] = &[
    ('\u{300}', "\\`"),
    ('\u{301}', "\\'"),
    ('\u{302}', "\\^"),
    ('\u{303}', "\\~"),
    ('\u{304}', "\\="),
    ('\u{306}', "\\u"),
    ('\u{307}', "\\."),
    ('\u{308}', "\\\""),
    ('\u{30a}', "\\r"),
    ('\u{30b}', "\\H"),
    ('\u{30c}', "\\v"),
    ('\u{323}', "\\d"),
    ('\u{327}', "\\c"),
    ('\u{328}', "\\k"),
    ('\u{331}', "\\b"),
    ('\u{332}', "\\underline"),
];

const GREEK: &[(char, &str)] = &[
    ('α', "\\alpha"),
    ('β', "\\beta"),
    ('γ', "\\gamma"),
    ('δ', "\\delta"),
    ('ε', "\\varepsilon"),
    ('ϵ', "\\epsilon"),
    ('ζ', "\\zeta"),
    ('η', "\\eta"),
    ('θ', "\\theta"),
    ('ϑ', "\\vartheta"),
    ('ι', "\\iota"),
    ('κ', "\\kappa"),
    ('ϰ', "\\varkappa"),
    ('λ', "\\lambda"),
    ('μ', "\\mu"),
    ('ν', "\\nu"),
    ('ξ', "\\xi"),
    ('π', "\\pi"),
    ('ϖ', "\\varpi"),
    ('ρ', "\\rho"),
    ('ϱ', "\\varrho"),
    ('σ', "\\sigma"),
    ('ς', "\\varsigma"),
    ('τ', "\\tau"),
    ('υ', "\\upsilon"),
    ('φ', "\\varphi"),
    ('ϕ', "\\phi"),
    ('χ', "\\chi"),
    ('ψ', "\\psi"),
    ('ω', "\\omega"),
    ('Γ', "\\Gamma"),
    ('Δ', "\\Delta"),
    ('Θ', "\\Theta"),
    ('Λ', "\\Lambda"),
    ('Ξ', "\\Xi"),
    ('Π', "\\Pi"),
    ('Σ', "\\Sigma"),
    ('Υ', "\\Upsilon"),
    ('Φ', "\\Phi"),
    ('Ψ', "\\Psi"),
    ('Ω', "\\Omega"),
];

/// The Cyrillic letters of the T2A encoding with their LaTeX names.
const CYRILLIC: &str = "\
    ЁCYRYO ЂCYRDJE ЄCYRIE ЅCYRDZE ІCYRII ЇCYRYI ЈCYRJE ЉCYRLJE ЊCYRNJE ЋCYRTSHE ЎCYRUSHRT \
    ЏCYRDZHE АCYRA БCYRB ВCYRV ГCYRG ДCYRD ЕCYRE ЖCYRZH ЗCYRZ ИCYRI ЙCYRISHRT КCYRK ЛCYRL \
    МCYRM НCYRN ОCYRO ПCYRP РCYRR СCYRS ТCYRT УCYRU ФCYRF ХCYRH ЦCYRC ЧCYRCH ШCYRSH ЩCYRSHCH \
    ЪCYRHRDSN ЫCYRERY ЬCYRSFTSN ЭCYREREV ЮCYRYU ЯCYRYA аcyra бcyrb вcyrv гcyrg дcyrd еcyre \
    жcyrzh зcyrz иcyri йcyrishrt кcyrk лcyrl мcyrm нcyrn оcyro пcyrp рcyrr сcyrs тcyrt уcyru \
    фcyrf хcyrh цcyrc чcyrch шcyrsh щcyrshch ъcyrhrdsn ыcyrery ьcyrsftsn эcyrerev юcyryu \
    яcyrya ёcyryo ђcyrdje єcyrie ѕcyrdze іcyrii їcyryi јcyrje љcyrlje њcyrnje ћcyrtshe \
    ўcyrushrt џcyrdzhe ҐCYRGUP ґcyrgup ҒCYRGHCRS ғcyrghcrs ҖCYRZHDSC җcyrzhdsc ҘCYRZDSC \
    ҙcyrzdsc ҚCYRKDSC қcyrkdsc ҜCYRKVCRS ҝcyrkvcrs ҠCYRKBEAK ҡcyrkbeak ҢCYRNDSC ңcyrndsc \
    ҤCYRNG ҥcyrng ҪCYRSDSC ҫcyrsdsc ҮCYRY үcyry ҰCYRYHCRS ұcyryhcrs ҲCYRHDSC ҳcyrhdsc \
    ҶCYRCHRDSC ҷcyrchrdsc ҸCYRCHVCRS ҹcyrchvcrs ҺCYRSHHA һcyrshha ӀCYRpalochka ӔCYRAE ӕcyrae \
    ӘCYRSCHWA әcyrschwa ӨCYROTLD өcyrotld";

/// The LaTeX command for a Cyrillic letter that T2A has.
fn cyrillic(c: char) -> Option<&'static str> {
    if !matches!(c, '\u{400}'..='\u{52f}') {
        return None;
    }
    CYRILLIC
        .split_whitespace()
        .find_map(|entry| entry.strip_prefix(c))
}

fn lookup(table: &[(char, &'static str)], c: char) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == c).map(|(_, v)| *v)
}

/// Looks a character up in a string of `key value` pairs.
fn script(table: &str, c: char) -> Option<char> {
    let mut chars = table.chars();
    while let (Some(key), Some(value)) = (chars.next(), chars.next()) {
        if key == c {
            return Some(value);
        }
    }
    None
}

/// What the Greek text fonts have.
fn is_greek(c: char) -> bool {
    // The rest of the block (archaic letters, Coptic) has no place in LGR.
    let lacking = matches!(c, '\u{370}'..='\u{373}' | '\u{376}' | '\u{377}'
        | '\u{37b}'..='\u{37d}' | '\u{37f}' | '\u{3cf}' | '\u{3d0}'..='\u{3d2}' | '\u{3d3}' | '\u{3d4}'
        | '\u{3d5}'..='\u{3d7}' | '\u{3e2}'..='\u{3ff}');
    matches!(c, '\u{370}'..='\u{3ff}' | '\u{1f00}'..='\u{1fff}') && !lacking
}

/// Scripts that pdfLaTeX sets in an encoding of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    Cyrillic,
    Greek,
}

impl Script {
    fn of(c: char) -> Option<Self> {
        if is_greek(c) {
            Some(Self::Greek)
        } else {
            cyrillic(c).map(|_| Self::Cyrillic)
        }
    }

    /// The script a language is written in, unless it is Latin.
    pub fn of_language(lang: &str) -> Option<Self> {
        match lang {
            "el" => Some(Self::Greek),
            "ru" | "uk" | "be" | "bg" | "sr" | "mk" => Some(Self::Cyrillic),
            _ => None,
        }
    }

    pub fn encoding(self) -> &'static str {
        match self {
            Self::Cyrillic => "T2A",
            Self::Greek => "LGR",
        }
    }
}

/// Puts words of a foreign script, in text that is escaped already, into
/// `\foreignlanguage`. `main` is the script of the paper itself. Also returns
/// babel's names of the languages used.
pub fn foreign_words(text: &str, main: Option<Script>) -> (String, Vec<&'static str>) {
    let mut out = String::with_capacity(text.len());
    let mut used = Vec::new();
    // Up to where the text is copied already.
    let mut done = 0;
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let Some((script, len)) = letter(&text[at..]).filter(|(s, _)| Some(*s) != main) else {
            at += c.len_utf8();
            continue;
        };
        let mut end = at + len;
        let mut next = end;
        while let Some(c) = text[next..].chars().next() {
            match letter(&text[next..]) {
                Some((same, len)) if same == script => {
                    next += len;
                    end = next;
                }
                _ if matches!(c, ' ' | '-' | ',' | '.') => next += 1,
                _ => break,
            }
        }
        let words = &text[at..end];
        let language = match script {
            Script::Greek => "greek",
            _ if words.contains(['і', 'ї', 'є', 'ґ', 'І', 'Ї', 'Є', 'Ґ']) => "ukrainian",
            _ => "russian",
        };
        if !used.contains(&language) {
            used.push(language);
        }
        out.push_str(&text[done..at]);
        out.push_str(&format!("{FOREIGN}{language}}}{{{words}}}"));
        (at, done) = (end, end);
    }
    out.push_str(&text[done..]);
    (out, used)
}

/// The letter of another script that `text` begins with, together with the
/// accents around it (`\'{я}`), and its length.
fn letter(text: &str) -> Option<(Script, usize)> {
    let first = text.chars().next()?;
    if first != '\\' {
        return Some((Script::of(first)?, first.len_utf8()));
    }
    let (_, command) = ACCENTS.iter().find(|(_, command)| {
        text.strip_prefix(command)
            .is_some_and(|rest| rest.starts_with('{'))
    })?;
    let inside = &text[command.len() + 1..];
    let (script, len) = letter(inside)?;
    inside[len..]
        .starts_with('}')
        .then_some((script, command.len() + len + 2))
}

const FOREIGN: &str = "\\foreignlanguage{";

/// Number of words in other scripts.
pub fn count_foreign(text: &str) -> usize {
    text.split(FOREIGN)
        .skip(1)
        .filter_map(|part| part.split_once("}{"))
        .map(|(_, rest)| rest[..closing(rest)].split_whitespace().count())
        .sum()
}

/// Where the bracket closes that is open at the start.
pub fn closing(text: &str) -> usize {
    let (mut depth, mut escaped) = (0, false);
    for (i, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '{' => depth += 1,
            '}' if depth == 0 => return i,
            '}' => depth -= 1,
            _ => {}
        }
    }
    text.len()
}

/// `\foreignlanguage` as a mere change of the font's encoding.
pub fn foreign_by_encoding(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, part) in text.split(FOREIGN).enumerate() {
        match part.split_once("}{") {
            Some((language, rest)) if i > 0 => {
                let encoding = if language == "greek" { "LGR" } else { "T2A" };
                out.push_str(&format!(
                    "{{\\fontencoding{{{encoding}}}\\selectfont {rest}"
                ));
            }
            _ => out.push_str(part),
        }
    }
    out
}

pub fn has_cjk(text: &str, family: &str) -> bool {
    text.chars().any(|c| in_cjk(family, c))
}

/// Environments that print what is in them as it stands, also `VerbatimX`.
pub fn is_code(env: &str) -> bool {
    let env = env.trim_start_matches('B');
    ["Verbatim", "verbatim", "lstlisting"]
        .iter()
        .any(|name| env.starts_with(name))
}

/// Puts each stretch of Chinese or Japanese in an environment of its own;
/// `None` where one stands in an argument that LaTeX moves or in code.
pub fn scoped_cjk(text: &str, family: &str) -> Option<String> {
    const STAYS: &[&str] = &[
        "textbf",
        "textit",
        "emph",
        "textsf",
        "textsc",
        "underline",
        "footnote",
        "footnotetext",
        "textcolor",
        "thanks",
        "begin",
        "mbox",
        "parbox",
        "minipage",
        "multicolumn",
        "",
    ];
    let mut out = String::with_capacity(text.len());
    // The open brackets, each with the command that it belongs to.
    let mut open: Vec<(char, String)> = Vec::new();
    let mut last = String::new();
    let mut rest = text;
    // The environment of code that is open. Code can hold the end of another.
    let mut verbatim: Option<String> = None;
    while let Some(c) = rest.chars().next() {
        if in_cjk(family, c) {
            if verbatim.is_some() || !open.iter().all(|(_, o)| STAYS.contains(&o.as_str())) {
                return None;
            }
            let mut end = 0;
            for (i, c) in rest.char_indices() {
                if in_cjk(family, c) {
                    end = i + c.len_utf8();
                } else if c != ' ' {
                    break;
                }
            }
            out.push_str(&format!(
                "\\begin{{CJK}}{{UTF8}}{{{family}}}{}\\end{{CJK}}",
                &rest[..end]
            ));
            rest = &rest[end..];
            last.clear();
            continue;
        }
        let mut len = c.len_utf8();
        match c {
            '\\' => {
                let name: String = rest[1..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphabetic())
                    .collect();
                len = 1 + name
                    .len()
                    .max(rest[1..].chars().next().map_or(0, char::len_utf8));
                let env = |what: &str| rest.strip_prefix(what)?.split('}').next();
                match &verbatim {
                    Some(open) if env("\\end{") == Some(open.as_str()) => verbatim = None,
                    Some(_) => {}
                    None => {
                        verbatim = env("\\begin{").filter(|e| is_code(e)).map(str::to_string);
                    }
                }
                last = name;
            }
            _ if verbatim.is_some() => {}
            '{' => open.push((c, std::mem::take(&mut last))),
            '[' if !last.is_empty() => open.push((c, std::mem::take(&mut last))),
            '}' => last = open.pop().map(|(_, name)| name).unwrap_or_default(),
            ']' if open.last().is_some_and(|(o, _)| *o == '[') => {
                last = open.pop().map(|(_, name)| name).unwrap_or_default();
            }
            _ => last.clear(),
        }
        out.push_str(&rest[..len]);
        rest = &rest[len..];
    }
    Some(out)
}

/// The letters of other scripts that are not inside `\foreignlanguage`.
fn strays(texts: &[&str]) -> BTreeSet<char> {
    let mut out = BTreeSet::new();
    for text in texts {
        for (i, part) in text.split(FOREIGN).enumerate() {
            let part = match part.split_once("}{") {
                Some((_, rest)) if i > 0 => &rest[closing(rest)..],
                _ => part,
            };
            out.extend(part.chars().filter(|c| Script::of(*c).is_some()));
        }
    }
    out
}

/// Families of the CJK package with the characters they have: one bit each for
/// U+3000–30FF, U+4E00–9FFF and U+FF00–FFFF, read from the font metrics.
const CJK_FAMILIES: [&str; 3] = ["gbsn", "bsmi", "min"];
const CJK_COVERAGE: &[u8] = include_bytes!("cjk.bin");

/// Whether a family of the CJK package has a character.
pub fn in_cjk(family: &str, c: char) -> bool {
    let code = c as usize;
    let bit = match code {
        0x3001..=0x30ff => code - 0x3000,
        0x4e00..=0x9fff => code - 0x4e00 + 0x100,
        0xff00..=0xffff => code - 0xff00 + 0x5300,
        _ => return false,
    };
    let size = CJK_COVERAGE.len() / CJK_FAMILIES.len();
    let font = CJK_FAMILIES.iter().position(|f| *f == family);
    font.and_then(|font| CJK_COVERAGE.get(font * size + bit / 8))
        .is_some_and(|byte| byte >> (bit % 8) & 1 == 1)
}

/// Keeps capitals away from CJK characters: LaTeX's change of case takes their
/// bytes apart.
pub fn keep_case(text: &str, family: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut inside = false;
    for c in text.chars() {
        if in_cjk(family, c) != inside {
            out.push_str(if inside { "}" } else { "\\NoCaseChange{" });
            inside = !inside;
        }
        out.push(c);
    }
    if inside {
        out.push('}');
    }
    out
}

/// `\caselessa`, `\caselessb`, …
pub fn caseless_name(i: usize) -> String {
    let mut name = String::new();
    let mut rest = i + 1;
    while rest > 0 {
        name.insert(0, char::from(b'a' + ((rest - 1) % 26) as u8));
        rest = (rest - 1) / 26;
    }
    format!("\\caseless{name}")
}

/// Whether LaTeX cannot print the capital of a small letter.
fn lacks_capital(c: char) -> bool {
    if c.is_ascii() || !c.is_alphabetic() || c.to_uppercase().eq([c]) {
        return false;
    }
    let printed = |c: char| {
        c.is_ascii()
            || KNOWN.contains(c)
            || accented(c).is_some()
            || vietnamese(c).is_some()
            || is_greek(c)
            || matches!(c, '\u{401}'..='\u{42f}')
    };
    !c.to_uppercase().all(printed)
}

/// Takes out what falls apart in capitals: pictures, drawn words, rare letters
/// and units with a micro sign, whose capital is another letter. `parts`
/// collects them. LaTeX's own way to capitals keeps `\ref` and `\cite`, but no
/// other reference; TeX's (`raw`) keeps none.
pub fn caseless(text: &str, raw: bool, parts: &mut Vec<String>) -> String {
    // The commands, and how many arguments go with them. Names of labels,
    // works and places in the web would be others in capitals.
    let arguments = |name: &str| match name {
        "includegraphics" | "rtltext" | "textcircled" => Some(1),
        "rtlword" | "drawnword" | "adjustbox" | "href" | "hyperref" => Some(2),
        "url" => Some(1),
        "eqref" | "pageref" | "nameref" | "autoref" | "cref" | "Cref" => Some(1),
        "ref" | "cite" => raw.then_some(1),
        _ => name.to_lowercase().starts_with("cite").then_some(1),
    };
    // `Proof of (\eqref{eq:one})` has its parentheses only once.
    let text = &crate::write::without_double_parens(text);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        // Prints the same, and the label stays as it is.
        let equation = rest.strip_prefix("\\eqref{").filter(|_| !raw);
        if let Some((label, _)) = equation.and_then(|r| r.split_once('}')) {
            out.push_str(&format!("(\\ref{{{label}}})"));
            at += "\\eqref{}".len() + label.len();
            continue;
        }
        let drawn = rest.strip_prefix('\\').and_then(|after| {
            let letters = |c: char| c.is_ascii_alphabetic();
            let name = &after[..after.find(|c| !letters(c)).unwrap_or(after.len())];
            let mut count = arguments(name)?;
            let mut end = 1 + name.len();
            if rest[end..].starts_with('*') {
                end += 1;
            }
            while rest[end..].starts_with('[') {
                end += rest[end..].find(']')? + 1;
                if name == "hyperref" {
                    count = 1;
                }
            }
            for _ in 0..count {
                end += closing(rest[end..].strip_prefix('{')?) + 2;
            }
            rest.get(..end).map(|_| end)
        });
        let unit = (c == 'µ').then(|| {
            let letters = |c: char| c.is_alphabetic();
            rest.find(|c: char| !letters(c)).unwrap_or(rest.len())
        });
        let letters = lacks_capital(c).then(|| {
            let marks = |c: char| lacks_capital(c) || ('\u{300}'..='\u{36f}').contains(&c);
            rest.find(|c: char| !marks(c)).unwrap_or(rest.len())
        });
        // The name of an environment would be another one in capitals.
        let maths = rest.strip_prefix('$').and_then(|inside| {
            let end = inside.find('$')?;
            inside[..end].contains("\\begin{").then_some(end + 2)
        });
        let Some(end) = drawn.or(unit).or(letters).or(maths) else {
            out.push(c);
            at += c.len_utf8();
            continue;
        };
        let part = rest[..end].to_string();
        let known = parts.iter().position(|p| *p == part);
        let i = known.unwrap_or_else(|| {
            parts.push(part);
            parts.len() - 1
        });
        out.push_str(&format!("{}{{}}", caseless_name(i)));
        at += end;
    }
    out
}

/// The family that has most of these characters, if any has one.
pub fn cjk_family(chars: &BTreeSet<char>) -> Option<&'static str> {
    let kana = chars.iter().any(|c| matches!(c, '\u{3041}'..='\u{30ff}'));
    let score = |family: &str| {
        let count = chars.iter().filter(|c| in_cjk(family, **c)).count();
        // Every family has some kana, but only one is Japanese.
        (count, kana == (family == "min"))
    };
    CJK_FAMILIES
        .into_iter()
        .rev()
        .max_by_key(|f| score(f))
        .filter(|f| score(f).0 > 0)
}

/// Marks without a shape of their own: variation selectors, direction marks.
fn is_invisible(c: char) -> bool {
    matches!(c, '\u{fe00}'..='\u{fe0f}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2061}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{e0100}'..='\u{e01ef}')
        || (c.is_control() && !c.is_whitespace())
}

/// Maths letters typed as Unicode, such as `𝑥` or `𝔸`.
fn math_letter(c: char) -> Option<String> {
    if let Some(command) = lookup(GREEK, c) {
        return Some(command.to_string());
    }
    let code = c as u32;
    if !(0x1d400..=0x1d7ff).contains(&code) {
        return None;
    }
    // `𝜙` and `𝜑` are not the same.
    let base = crate::lower::math::symbols::plain(c).or_else(|| c.to_string().nfkc().next())?;
    let base = match lookup(GREEK, base) {
        Some(command) => command.to_string(),
        None if base.is_ascii() => base.to_string(),
        None => return None,
    };
    let font = match code {
        0x1d400..=0x1d433 | 0x1d7ce..=0x1d7d7 => "\\mathbf",
        0x1d434..=0x1d467 | 0x1d6e2..=0x1d71b => "",
        0x1d468..=0x1d49b | 0x1d6a8..=0x1d6e1 | 0x1d71c..=0x1d7cb => "\\boldsymbol",
        0x1d49c..=0x1d503 => "\\mathcal",
        0x1d504..=0x1d537 | 0x1d56c..=0x1d59f => "\\mathfrak",
        0x1d538..=0x1d56b | 0x1d7d8..=0x1d7e1 => "\\mathbb",
        0x1d5a0..=0x1d66f | 0x1d7e2..=0x1d7f5 => "\\mathsf",
        _ => "\\mathtt",
    };
    if font == "\\mathbb" && base == "k" {
        return Some("\\Bbbk".into());
    }
    // These fonts have capitals only; a small letter prints some sign.
    let capital = base.starts_with(|c: char| c.is_ascii_uppercase());
    let font = match font {
        "\\mathcal" if !capital => "\\mathpzc",
        // Of the figures, it has the one alone.
        "\\mathbb" if base != "1" && base.starts_with(|c: char| c.is_ascii_digit()) => return None,
        "\\mathbb" if !capital => "\\mathbbm",
        font => font,
    };
    Some(if font.is_empty() {
        base
    } else {
        format!("{font}{{{base}}}")
    })
}

/// An accented letter that has no slot of its own, e.g. `ọ` → `\d{o}`.
fn accented(c: char) -> Option<String> {
    let mut parts = Vec::new();
    decompose_canonical(c, |p| parts.push(p));
    let (base, marks) = parts.split_first()?;
    if marks.is_empty() || !base.is_ascii_alphabetic() {
        return None;
    }
    accents(base.to_string(), marks)
}

/// Whether an accent stands on an accent, or a sign is built from maths, which
/// no bookmark can show.
pub fn has_stacked_accents(tex: &str) -> bool {
    let plain: String = tex
        .split("\\texorpdfstring{")
        .enumerate()
        .map(|(i, part)| match i {
            0 => part,
            _ => part.get(closing(part)..).unwrap_or_default(),
        })
        .collect();
    if ["\\tfrac{", "\\underset{", "\\overset{", "\\boldsymbol{"]
        .iter()
        .any(|c| plain.contains(c))
        || plain.contains(ACCENT_OVER)
    {
        return true;
    }
    let accent = |text: &str| {
        ACCENTS
            .iter()
            .find_map(|(_, a)| text.strip_prefix(a)?.strip_prefix('{'))
            .is_some()
    };
    ACCENTS
        .iter()
        .any(|(_, a)| tex.split(&format!("{a}{{")).skip(1).any(accent))
}

/// Our command for an accent on top of another one.
const ACCENT_OVER: &str = "\\accentover";

/// Letters that the T1 fonts have with their accent.
const ACCENTED: &str = "ÀÁÂÃÄÅÇÈÉÊËÌÍÎÏÑÒÓÔÕÖÙÚÛÜÝàáâãäåçèéêëìíîïñòóôõöùúûüýÿĂăĄąĆćČčĎďĘęĚěĞğĹĺĽľ\
    ŃńŇňŐőŔŕŘřŚśŞşŠšŢţŤťŮůŰűŸŹźŻżŽžİ";

/// Puts combining marks on a letter; the ones below go outermost.
fn accents(base: String, marks: &[char]) -> Option<String> {
    if base.starts_with('$') {
        return None;
    }
    // Letters that no font has are pictures.
    let drawn =
        |c: char| !c.is_ascii() && !KNOWN.contains(c) && !is_greek(c) && cyrillic(c).is_none();
    let drawn = base.chars().next().is_some_and(drawn);
    let bare = base.clone();
    let mut letter = base.clone();
    let mut out = base;
    let below = |m: &char| matches!(m, '\u{323}' | '\u{327}' | '\u{328}' | '\u{331}' | '\u{332}');
    for mark in marks
        .iter()
        .filter(|m| !below(m))
        .chain(marks.iter().filter(|m| below(m)))
    {
        let accent = lookup(ACCENTS, *mark)?;
        // TeX puts an accent beside a letter that is no single one of the font.
        let single = letter == bare && !drawn || letter.chars().all(|c| ACCENTED.contains(c));
        out = match single || below(mark) {
            true => format!("{accent}{{{out}}}"),
            false => format!("{ACCENT_OVER}{{{accent}}}{{{out}}}"),
        };
        letter.push(*mark);
        letter = letter.nfc().collect();
    }
    Some(out)
}

/// Whether a letter and the marks behind it can only be printed as a picture
/// of the two. `raw` is for text that LaTeX gets as it is.
pub fn needs_drawing(base: char, marks: &[char], raw: bool) -> bool {
    let mut parts = Vec::new();
    decompose_canonical(base, |p| parts.push(p));
    parts.extend(marks);
    let known = marks.iter().all(|m| lookup(ACCENTS, *m).is_some());
    if raw {
        let whole = parts.iter().copied().nfc().count() == 1;
        return !whole && !(known && base.is_ascii());
    }
    if marks.iter().all(|m| is_invisible(*m)) {
        return false;
    }
    // Strokes and circles are for maths, as are marks on Greek letters.
    let maths = |m: &char| matches!(m, '\u{337}' | '\u{338}' | '\u{20d0}'..='\u{20f0}');
    let maths = marks.iter().all(maths) || is_greek(base);
    needs_picture(base) || !known && !(maths && marked(&parts).is_some())
}

/// The same with maths accents, for Greek letters and rarer marks.
fn marked(parts: &[char]) -> Option<String> {
    let (&base, marks) = parts.split_first()?;
    let mut out = if base.is_ascii_alphabetic() {
        format!("\\mathrm{{{base}}}")
    } else {
        math_letter(base)?
    };
    for mark in marks {
        out = crate::lower::math::symbols::marked(&out, *mark, false)?;
    }
    Some(out)
}

/// Running text under construction. Neighbouring bits of maths share one pair
/// of dollars.
#[derive(Default)]
struct Text {
    out: String,
    math: String,
}

impl Text {
    fn flush(&mut self) {
        if !self.math.is_empty() {
            let math = std::mem::take(&mut self.math);
            self.out.push('$');
            self.out.push_str(&math);
            self.out.push('$');
        }
    }
    fn push(&mut self, c: char) {
        self.flush();
        self.out.push(c);
    }
    fn push_str(&mut self, s: &str) {
        self.flush();
        self.out.push_str(s);
    }
    fn math(&mut self, s: &str) {
        let word = self.math.rfind('\\').is_some_and(|i| {
            self.math.len() > i + 1 && self.math[i + 1..].chars().all(|c| c.is_ascii_alphabetic())
        });
        if word && s.starts_with(|c: char| c.is_ascii_alphabetic()) {
            self.math.push(' ');
        }
        self.math.push_str(s);
    }
    /// Quote marks that would run together into another mark.
    fn quote(&mut self, s: &str) {
        self.flush();
        let last = self.out.chars().last();
        let clash = match s.chars().next() {
            Some('`') => matches!(last, Some('`' | '?' | '!')),
            Some('\'') => last == Some('\''),
            _ => false,
        };
        if clash {
            let gap = if matches!(last, Some('?' | '!')) {
                "{}"
            } else {
                "\\,"
            };
            self.out.push_str(gap);
        }
        self.out.push_str(s);
    }
}

/// Letters and their accents as one character, where there is one.
fn composed_chars(text: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(text.len());
    let mut run = String::new();
    for c in text.chars() {
        // NFC takes the stems off musical notes.
        if matches!(c, '\u{1d15e}'..='\u{1d164}' | '\u{1d1bb}'..='\u{1d1c0}') {
            out.extend(run.nfc());
            run.clear();
            out.push(c);
        } else {
            run.push(c);
        }
    }
    out.extend(run.nfc());
    out
}

/// Escapes plain text for running LaTeX text.
pub fn escape(text: &str) -> String {
    let chars = composed_chars(text);
    let mut t = Text::default();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // A letter with loose accents after it.
        let marks = chars[i + 1..]
            .iter()
            .take_while(|m| is_combining_mark(**m) && !is_invisible(**m))
            .count();
        if marks > 0 {
            let mut parts = Vec::new();
            decompose_canonical(c, |p| parts.push(p));
            parts.extend(&chars[i + 1..=i + marks]);
            let greek = is_greek(c);
            let done = parts
                .split_first()
                .filter(|_| !greek)
                .and_then(|(base, marks)| accents(escape(&base.to_string()), marks));
            if let Some(done) = done {
                t.push_str(&done);
                i += marks + 1;
                continue;
            }
            if let Some(done) = marked(&parts) {
                t.math(&done);
                i += marks + 1;
                continue;
            }
        }
        if script(SUPERSCRIPTS, c).is_some() || script(SUBSCRIPTS, c).is_some() {
            i = scripts(&chars, i, &mut t);
            continue;
        }
        match c {
            '\\' => t.push_str("\\textbackslash{}"),
            '{' => t.push_str("\\{"),
            '}' => t.push_str("\\}"),
            '$' | '&' | '#' | '%' | '_' => {
                t.push('\\');
                t.push(c);
            }
            '^' => t.push_str("\\textasciicircum{}"),
            '~' => t.push_str("\\textasciitilde{}"),
            '"' => t.push_str("\\textquotedbl{}"),
            // Pairs that the font would join.
            '-' | '<' | '>' | ',' if i > 0 && chars[i - 1] == c => {
                t.push_str("{}");
                t.push(c);
            }
            '\u{a0}' => t.push('~'),
            '“' => t.quote("``"),
            '”' => t.quote("''"),
            '‘' => t.quote("`"),
            '’' | '\'' => t.quote("'"),
            '–' => t.push_str("--"),
            '—' | '―' => t.push_str("---"),
            '…' => t.push_str("\\ldots{}"),
            '−' => {
                t.math("-");
                // `−5.3` is one number.
                let glued = i > 0 && chars[i - 1].is_alphanumeric();
                while !glued && chars.get(i + 1).is_some_and(char::is_ascii_digit) {
                    i += 1;
                    t.math(&chars[i].to_string());
                    let point = chars.get(i + 1).filter(|c| matches!(c, '.' | ','));
                    if point.is_some() && chars.get(i + 2).is_some_and(char::is_ascii_digit) {
                        i += 1;
                        // In maths, a plain comma has a gap after it.
                        t.math(if chars[i] == ',' { "{,}" } else { "." });
                    }
                }
            }
            c if is_greek(c) => {
                let greek = |at: usize| chars.get(at).is_some_and(|c| is_greek(*c));
                let gap = |at: usize| chars.get(at).is_some_and(|c| c.is_whitespace());
                // The article `η` before its noun is a word, too.
                let word = (i > 0 && greek(i - 1))
                    || greek(i + 1)
                    || gap(i + 1) && greek(i + 2) && greek(i + 3);
                let unit = c == 'μ' && chars.get(i + 1).is_some_and(char::is_ascii_alphabetic);
                match lookup(GREEK, c) {
                    _ if unit => t.push('µ'),
                    Some(command) if !word => t.math(command),
                    // A Greek word; `extras` loads the letters.
                    _ => t.push(c),
                }
            }
            c if c.is_ascii() => {
                t.push(if c.is_control() { ' ' } else { c });
            }
            c => match lookup(COMMANDS, c) {
                Some(command) => t.push_str(command),
                None => match lookup(SYMBOLS, c) {
                    Some(symbol) => t.math(symbol),
                    None if KNOWN.contains(c) => t.push(c),
                    None if is_invisible(c) => {}
                    None => match (accented(c).or_else(|| circled(c)), math_letter(c)) {
                        (Some(done), _) => t.push_str(&done),
                        (_, Some(letter)) => t.math(&letter),
                        // Printed by a definition from `extras`.
                        _ => t.push(c),
                    },
                },
            },
        }
        i += 1;
    }
    t.flush();
    t.out
}

/// Prints a run of Unicode superscripts or subscripts; returns where it ends.
fn scripts(chars: &[char], from: usize, t: &mut Text) -> usize {
    let above = script(SUPERSCRIPTS, chars[from]).is_some();
    let table = if above { SUPERSCRIPTS } else { SUBSCRIPTS };
    let run: String = chars[from..]
        .iter()
        .map_while(|c| script(table, *c))
        .collect();
    let end = from + run.chars().count();
    if run.contains(['+', '-', '=']) {
        t.math(&format!("{}{{{run}}}", if above { '^' } else { '_' }));
    } else {
        let command = if above {
            "\\textsuperscript"
        } else {
            "\\textsubscript"
        };
        t.push_str(&format!("{command}{{{run}}}"));
    }
    end
}

/// Before which characters a line may end in the long words of some code.
fn code_breaks(chars: &[char]) -> Vec<bool> {
    let mut out = vec![false; chars.len()];
    let mut start = 0;
    while start < chars.len() {
        let word = chars[start..]
            .iter()
            .take_while(|c| !c.is_whitespace())
            .count();
        let end = start + word;
        let mut last = start;
        for i in start + 1..=end {
            let natural = i < end && word > 12 && i - last > 2 && end - i > 2 && {
                let (before, c) = (chars[i - 1], chars[i]);
                let camel = word > 16 && c.is_ascii_uppercase() && before.is_ascii_lowercase();
                let after = "_/.:-=,;&?@+|)(<".contains(before) && c.is_alphanumeric();
                after || camel
            };
            if !natural && i < end {
                continue;
            }
            // Checksums and the like have no better place.
            if i - last > 24 && chars[last..i].iter().all(char::is_ascii) {
                (last + 8..i - 4).step_by(4).for_each(|at| out[at] = true);
            }
            if natural {
                out[i] = true;
                last = i;
            }
        }
        start = end + 1;
    }
    out
}

/// Escapes code for `\texttt`. Long names may break after punctuation.
pub fn code(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let chars: Vec<char> = text.trim_matches('\n').chars().collect();
    let breaks = code_breaks(&chars);
    for (i, &c) in chars.iter().enumerate() {
        let before = i.checked_sub(1).map(|j| chars[j]);
        if c.is_whitespace() {
            if before.is_some_and(char::is_whitespace) || i == 0 {
                out.push_str("\\ ");
            } else {
                out.push(' ');
            }
            continue;
        }
        if breaks[i] {
            out.push_str("\\allowbreak{}");
        }
        match c {
            '\'' => out.push_str("\\textquotesingle{}"),
            '`' => out.push_str("\\textasciigrave{}"),
            '“' | '”' | '‘' | '’' | '–' | '—' => out.push(c),
            '-' | '<' | '>' | ',' if before == Some(c) => {
                out.push_str("{}");
                out.push(c);
            }
            c if is_combining_mark(c) && before.is_some() => {}
            _ => {
                let marks = chars[i + 1..].iter().take_while(|m| is_combining_mark(**m));
                let letter: String = std::iter::once(&c).chain(marks).collect();
                out.push_str(&escape(&letter));
            }
        }
    }
    out
}

/// A label name that every LaTeX accepts: accents go, other letters become
/// their code point.
pub fn label(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.nfd() {
        match c {
            'ß' => out.push_str("ss"),
            c if c.is_ascii_alphanumeric() || "_-:.+/*!()=;".contains(c) => out.push(c),
            c if c.is_ascii() => out.push('-'),
            c if is_combining_mark(c) => {}
            c => out.push_str(&format!("u{:04X}", c as u32)),
        }
    }
    out
}

/// An address on one line: browsers, too, pass over line breaks in it. In a
/// comment such a break would make LaTeX of what follows.
pub fn one_line(url: &str) -> String {
    let breaks = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    url.split(breaks).map(str::trim).collect()
}

/// A URL inside `\href` or `\url`, safe in arguments of other commands.
pub fn url(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for c in one_line(url).chars() {
        match c {
            '%' | '#' => {
                out.push('\\');
                out.push(c);
            }
            '\\' | '{' | '}' | ' ' | '^' | '"' | '<' | '>' | '`' | '|' => {
                out.push_str(&format!("\\%{:02X}", c as u32));
            }
            c if c.is_ascii() => out.push(c),
            c => {
                for byte in c.to_string().bytes() {
                    out.push_str(&format!("\\%{byte:02X}"));
                }
            }
        }
    }
    out
}

/// Maths as plain words, for PDF bookmarks.
pub fn plain_math(math: &str) -> String {
    let mut out = String::new();
    let mut chars = math.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let mut name = String::from('\\');
                while let Some(n) = chars.next_if(char::is_ascii_alphabetic) {
                    name.push(n);
                }
                if name.len() == 1 {
                    // `\,` and the like.
                    if let Some(n) = chars.next() {
                        if "{}%&#_$|".contains(n) {
                            out.push(n);
                        } else {
                            out.push(' ');
                        }
                    }
                    continue;
                }
                let symbol = GREEK.iter().chain(SYMBOLS).find(|(_, v)| *v == name);
                match (symbol, name.as_str()) {
                    (Some((c, _)), _) => out.push(*c),
                    (_, "\\langle") => out.push('⟨'),
                    (_, "\\rangle") => out.push('⟩'),
                    (_, "\\le") => out.push('≤'),
                    (_, "\\ge") => out.push('≥'),
                    (_, "\\to") => out.push('→'),
                    (_, "\\times") => out.push('×'),
                    (_, "\\pm") => out.push('±'),
                    (_, "\\quad" | "\\qquad") => out.push(' '),
                    // Named functions keep their name; fonts and spacing go.
                    (
                        _,
                        "\\log" | "\\ln" | "\\exp" | "\\sin" | "\\cos" | "\\tan" | "\\min"
                        | "\\max" | "\\sup" | "\\inf" | "\\lim" | "\\det" | "\\dim" | "\\ker"
                        | "\\deg" | "\\gcd" | "\\Pr" | "\\arg",
                    ) => out.push_str(&name[1..]),
                    _ => {}
                }
                if chars.peek() == Some(&' ') {
                    chars.next();
                }
            }
            '{' | '}' | '$' | '^' | '_' | '&' => {}
            '~' => out.push(' '),
            c => out.push(c),
        }
    }
    // hyperref takes any letter here, but no command.
    out.trim().chars().fold(String::new(), |mut out, c| {
        match c {
            '\\' | '{' | '}' | '$' | '&' | '#' | '%' | '_' | '~' | '^' => {
                out.push_str(&escape(&c.to_string()));
            }
            c => out.push(c),
        }
        out
    })
}

/// `tex` without the plain twins of formulas, which are never set.
pub fn without_twins(tex: &str) -> String {
    let mut parts = tex.split("\\texorpdfstring{");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let (set, rest) = part.split_at(closing(part));
        out.push_str(set);
        let twin = rest.strip_prefix("}{").unwrap_or(rest);
        out.push_str(&twin[closing(twin)..]);
    }
    out
}

/// The text of an optional argument, whose brackets end no argument.
pub fn optional(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0usize;
    // Options of commands inside keep theirs.
    let mut options = 0usize;
    let mut command = false;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        let after = std::mem::replace(&mut command, false);
        match c {
            '\\' => {
                out.push(c);
                match chars.next() {
                    Some(n) => {
                        command = n.is_ascii_alphabetic();
                        out.push(n);
                    }
                    None => break,
                }
                continue;
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '[' if after => options += 1,
            ']' if options > 0 => options -= 1,
            '[' | ']' if depth == 0 => {
                out.push_str(if c == '[' { "\\lbrack{}" } else { "\\rbrack{}" });
                continue;
            }
            c => command = after && (c.is_ascii_alphabetic() || c == '*'),
        }
        out.push(c);
    }
    if out.contains(']') {
        out = format!("{{{out}}}");
    }
    out
}

/// Keeps the notes in `text` out of what hyperref makes of it.
pub fn notes_off_bookmarks(text: &str) -> String {
    const NOTE: &str = "\\footnote{";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(NOTE) {
        let end = at + NOTE.len() + closing(&rest[at + NOTE.len()..]);
        let end = (end + 1).min(rest.len());
        out.push_str(&rest[..at]);
        out.push_str(&format!("\\texorpdfstring{{{}}}{{}}", &rest[at..end]));
        rest = &rest[end..];
    }
    out + rest
}

/// Text for an argument that takes one paragraph only.
pub fn one_paragraph(text: &str) -> String {
    let text = text.trim().replace("\n\n", "\n\\endgraf\n");
    let mut out = String::with_capacity(text.len());
    for (i, part) in text.split("\\par").enumerate() {
        if i > 0 {
            let word = part.starts_with(|c: char| c.is_ascii_alphabetic());
            out.push_str(if word { "\\par" } else { "\\endgraf" });
        }
        out.push_str(part);
    }
    out
}

/// Vietnamese letters with a horn or a hook, which T1 cannot build, and their
/// places in the encoding T5. Latin Modern has them on every system.
#[rustfmt::skip]
const VIETNAMESE: &[(char, u8)] = &[
    ('Ỷ', 26), ('ỷ', 27), ('Ả', 131), ('Ẩ', 137), ('Ẳ', 143), ('Ẻ', 148), ('Ể', 154),
    ('Ỉ', 159), ('ả', 163), ('ẩ', 169), ('ẳ', 175), ('ẻ', 180), ('ể', 186), ('ỉ', 191),
    ('Ỏ', 196), ('Ổ', 202), ('Ơ', 204), ('Ờ', 205), ('Ớ', 206), ('Ỡ', 207), ('Ở', 208),
    ('Ợ', 209), ('Ủ', 213), ('Ư', 215), ('Ừ', 216), ('Ứ', 217), ('Ữ', 218), ('Ử', 219),
    ('Ự', 220), ('ỏ', 228), ('ổ', 234), ('ơ', 236), ('ờ', 237), ('ớ', 238), ('ỡ', 239),
    ('ở', 240), ('ợ', 241), ('ủ', 245), ('ư', 247), ('ừ', 248), ('ứ', 249), ('ữ', 250),
    ('ử', 251), ('ự', 252),
];

/// A number or letter in a circle, plain or filled.
fn circled(c: char) -> Option<String> {
    let at = |first: char| c as u32 - first as u32;
    let letter = |base: u8, n: u32| char::from(base + n as u8);
    Some(match c {
        '①'..='⑩' => format!("\\ding{{{}}}", 172 + at('①')),
        '❶'..='➓' => format!("\\ding{{{}}}", 182 + at('❶')),
        '⑪'..='⑳' => format!("\\textcircled{{\\tiny {}}}", 11 + at('⑪')),
        'Ⓐ'..='Ⓩ' => format!("\\textcircled{{\\tiny {}}}", letter(b'A', at('Ⓐ'))),
        'ⓐ'..='ⓩ' => format!("\\textcircled{{\\scriptsize {}}}", letter(b'a', at('ⓐ'))),
        _ => return None,
    })
}

fn vietnamese(c: char) -> Option<u8> {
    VIETNAMESE.iter().find(|(l, _)| *l == c).map(|(_, at)| *at)
}

/// Whether a character can only be printed as a picture of itself.
pub fn needs_picture(c: char) -> bool {
    !c.is_ascii()
        && !c.is_whitespace()
        && !KNOWN.contains(c)
        && !is_greek(c)
        && cyrillic(c).is_none()
        && !is_invisible(c)
        && !is_combining_mark(c)
        && lookup(COMMANDS, c).is_none()
        && lookup(SYMBOLS, c).is_none()
        && script(SUPERSCRIPTS, c).is_none()
        && script(SUBSCRIPTS, c).is_none()
        && accented(c).is_none()
        && circled(c).is_none()
        && vietnamese(c).is_none()
        && math_letter(c).is_none()
        // Private use: no font can be expected to have it.
        && !matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{fffd}')
}

/// Debug text with the combining marks, which it escapes, back on their letters.
pub fn composed(debug: &str) -> String {
    let mut out = String::with_capacity(debug.len());
    let mut rest = debug;
    while let Some((before, after)) = rest.split_once("\\u{") {
        out.push_str(before);
        let mark = after.split_once('}').and_then(|(code, tail)| {
            let c = u32::from_str_radix(code, 16)
                .ok()
                .and_then(char::from_u32)?;
            is_combining_mark(c).then_some((c, tail))
        });
        match mark {
            Some((c, tail)) => {
                out.push(c);
                rest = tail;
            }
            None => {
                out.push_str("\\u{");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    composed_chars(&out).into_iter().collect()
}

/// What LaTeX knows in the encoding T1 alone, beside the letters with a tail.
const ONLY_T1: &str = "ŋŊđĐðÐþÞ‚„‹›";

/// What the preamble must hold for the characters in the finished files.
#[derive(Debug, Default)]
pub struct Extras {
    pub packages: Vec<&'static str>,
    /// Font encodings beside the paper's own.
    pub encodings: Vec<Script>,
    pub lines: Vec<String>,
    /// Characters nobody could print.
    pub lost: Vec<char>,
}

/// Looks through the finished LaTeX. `main` is the script of the paper, `cjk`
/// the family for its Chinese or Japanese characters and `pictures` are the characters that were
/// drawn, one per page of the file at `path`.
pub fn extras(
    texts: &[&str],
    main: Option<Script>,
    cjk: Option<&str>,
    pictures: &[char],
    path: &str,
    capitals: bool,
) -> Extras {
    let mut extras = Extras::default();
    let mut used: BTreeSet<char> = texts
        .iter()
        .flat_map(|t| t.chars())
        .filter(|c| !c.is_ascii() && (*c == HYPHEN || !KNOWN.contains(*c)))
        .collect();
    if capitals {
        let small = texts.iter().flat_map(|t| t.chars());
        let capital = small.filter(|c| !c.is_ascii()).flat_map(char::to_uppercase);
        used.extend(capital.filter(|c| !KNOWN.contains(*c) && accented(*c).is_some()));
    }
    let horned: Vec<char> = used
        .iter()
        .copied()
        .filter(|c| vietnamese(*c).is_some())
        .collect();
    if !horned.is_empty() {
        extras.lines.push(
            "% Vietnamese letters from Latin Modern, which has them on every system.\n\
             \\DeclareFontEncoding{T5}{}{}\\DeclareFontSubstitution{T5}{lmr}{m}{n}\n\
             \\makeatletter % microtype would print letters of its own at the first of these\n\
             \\DeclareRobustCommand{\\vnletter}[1]{{\\let\\MT@setupfont\\relax\\fontencoding{T5}\\fontfamily{lmr}\\selectfont\\symbol{#1}}}\n\
             \\AtBeginDocument{\\ifdefined\\pdfstringdefDisableCommands\
             \\pdfstringdefDisableCommands{\\let\\vnletter\\@gobble}\\fi}\\makeatother % for bookmarks"
                .into(),
        );
        // Classes may turn them into capitals.
        used.extend(horned.iter().flat_map(|c| c.to_uppercase()));
    }
    let strays = strays(texts);
    if strays.iter().any(|c| is_greek(*c)) {
        extras.packages.push("alphabeta");
    }
    if main != Some(Script::Cyrillic) {
        // Code and bibliography files, where nothing marks the language.
        // Classes may turn them into capitals.
        let both: BTreeSet<char> = strays
            .iter()
            .flat_map(|c| [*c].into_iter().chain(c.to_uppercase()))
            .collect();
        let names = both.iter().filter_map(|c| cyrillic(*c));
        let names: Vec<String> = names.map(|n| format!("\\{n}")).collect();
        if !names.is_empty() {
            extras.encodings.push(Script::Cyrillic);
            extras.lines.push(format!(
                "\\makeatletter % Cyrillic letters in any text\n\
                 \\@tfor\\letter:={}\\do{{\\expandafter\\DeclareTextSymbolDefault\\expandafter{{\\letter}}{{T2A}}}}\n\
                 \\makeatother",
                names.concat()
            ));
        }
    }
    let foreign = main.is_some() || !extras.encodings.is_empty();
    let foreign = foreign || texts.iter().any(|t| t.contains(FOREIGN));
    let only = |c: char| ONLY_T1.contains(c) || "ąęįųǫĄĘĮŲǪ".contains(c);
    if foreign && texts.iter().any(|t| t.contains(only)) {
        extras.lines.push(
            "\\makeatletter % letters and quotation marks that only T1 has, for Greek and Cyrillic words\n\
             \\@tfor\\letter:=\\DH\\dh\\TH\\th\\DJ\\dj\\NG\\ng\\quotesinglbase\\quotedblbase\\guilsinglleft\\guilsinglright\
             \\do{\\expandafter\\DeclareTextSymbolDefault\\expandafter{\\letter}{T1}}\n\
             \\DeclareTextAccentDefault{\\k}{T1}\\makeatother"
                .into(),
        );
    }
    // The PostScript fonts have a black box in the place of this letter.
    for (letter, name) in [('ŋ', "ng"), ('Ŋ', "NG")] {
        if texts.iter().any(|t| t.contains(letter)) {
            extras.lines.push(format!(
                "\\DeclareUnicodeCharacter{{{:04X}}}{{{{\\fontencoding{{T1}}\\fontfamily{{lmr}}\\selectfont\\{name}}}}}",
                letter as u32
            ));
        }
    }
    let mut drawn = false;
    let mut beyond = false;
    let mut lines = Vec::new();
    for c in used {
        if is_greek(c) || cyrillic(c).is_some() || cjk.is_some_and(|f| in_cjk(f, c)) {
            continue;
        }
        beyond |= c > '\u{ffff}';
        let page = pictures.iter().position(|p| *p == c);
        let what = if c == HYPHEN {
            // LaTeX's own box keeps the word around it from being divided.
            "\\nobreak\\mbox{-}\\nobreak\\hspace{0pt}".to_string()
        } else if let Some(command) = lookup(COMMANDS, c) {
            command.to_string()
        } else if let Some(symbol) = lookup(SYMBOLS, c) {
            // The apostrophe is another command in verbatim text.
            let primes = !symbol.is_empty() && symbol.chars().all(|c| c == '\'');
            let symbol = match primes {
                true => format!("^{{{}}}", "\\prime".repeat(symbol.len())),
                false => symbol.to_string(),
            };
            format!("\\ensuremath{{{symbol}}}")
        } else if let Some(s) = script(SUPERSCRIPTS, c) {
            format!("\\ensuremath{{^{s}}}")
        } else if let Some(s) = script(SUBSCRIPTS, c) {
            format!("\\ensuremath{{_{s}}}")
        } else if let Some(done) = accented(c).or_else(|| circled(c)) {
            done
        } else if let Some(at) = vietnamese(c) {
            format!("\\vnletter{{{at}}}")
        } else if let Some(letter) = math_letter(c) {
            format!("\\ensuremath{{{letter}}}")
        } else if let Some(page) = page {
            drawn = true;
            // A line may end between Korean syllables, not within `Vượng`
            // or `[ˈtata]`.
            let latin =
                ('\u{c0}'..='\u{36f}').contains(&c) || ('\u{1d00}'..='\u{1eff}').contains(&c);
            let tie = if latin { "\\nobreak" } else { "" };
            format!("{tie}\\glyphpicture{{{}}}", page + 1)
        } else {
            if !is_invisible(c) && !c.is_whitespace() {
                extras.lost.push(c);
            }
            String::new()
        };
        let missing = match extras.lost.last() == Some(&c) {
            true => " % missing in print: no font has it",
            false => "",
        };
        let line = format!(
            "\\DeclareUnicodeCharacter{{{:04X}}}{{{what}}}{missing}",
            c as u32
        );
        // The package for Greek letters brings signs of its own that late.
        let late = extras.packages.contains(&"alphabeta") && ('\u{370}'..='\u{3ff}').contains(&c);
        lines.push(match late {
            true => format!("\\AtBeginDocument{{{line}}}"),
            false => line,
        });
    }
    if drawn {
        extras.packages.push("graphicx");
        extras.lines.push(format!(
            "% Letters that no installed font has, drawn one per page of a PDF.\n\
             \\DeclareRobustCommand{{\\glyphpicture}}[1]{{\\hspace{{0pt}}\\raisebox{{-0.25em}}\
             {{\\includegraphics[page=#1,height=1.25em]{{{path}}}}}}}"
        ));
    }
    extras.lines.extend(lines);
    if cjk.is_some() && beyond {
        // The CJK package looks these up in its fonts, whatever is declared.
        extras.lines.push(
            "\\makeatletter\\let\\CJKfour\\CJK@XXXX\n\
             \\def\\CJK@XXXX#1#2#3#4{\\ifcsname u8:\\string#1\\string#2\\string#3\\string#4\\endcsname\n  \
             \\csname u8:\\string#1\\string#2\\string#3\\string#4\\endcsname\\else\\CJKfour#1#2#3#4\\fi}\n\
             \\makeatother % characters that no Chinese or Japanese font has"
                .into(),
        );
    }
    if texts.iter().any(|t| t.contains(ACCENT_OVER)) {
        extras.lines.push(format!(
            "% An accent on a letter that has one already.\n\
             \\DeclareRobustCommand{{{ACCENT_OVER}}}[2]{{\\leavevmode\\begingroup\\sbox0{{#2}}\\dimen0=\\ht0 \
             \\advance\\dimen0-1ex\n  \
             \\ooalign{{\\hidewidth\\raise\\dimen0\\hbox{{#1{{}}}}\\hidewidth\\cr\\box0\\cr}}\\endgroup}}"
        ));
    }
    let pifont = |t: &&str| t.contains("\\ding{");
    if texts.iter().any(pifont) || extras.lines.iter().any(|l| l.contains("\\ding{")) {
        extras.packages.push("pifont");
    }
    extras
}
