//! Compares equations by what they show: which symbols, in which scripts and
//! fractions, in what order. The LaTeX side is read from expanded tokens, the Typst
//! side from the content tree `typst query` prints, so spelling never matters.
//!
//! Not compared, because one side does not say: fonts (`\mathbb`, `\mathbf`),
//! punctuation, spacing, where rows and columns break.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::tex::{arg, opt, plain, skip_space, Tok, T};

#[derive(Clone, Debug, PartialEq)]
struct Item {
    ch: char,
    /// How it is nested: `_`/`^` for scripts, `n`/`d` for fraction parts.
    path: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Sig {
    items: Vec<Item>,
    fracs: usize,
    /// Commands (or Typst functions) this reader does not know.
    pub unknown: Vec<String>,
}

const NOT: char = '\u{338}';
const PRIME: char = '′';

fn is_bracket(c: char) -> bool {
    "()[]{}⟨⟩|⌊⌋⌈⌉".contains(c)
}

fn is_accent(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{337}' | '\u{20d0}'..='\u{20ef}')
}

/// Different characters for the same symbol, and styled letters, to one form.
fn fold(c: char) -> Vec<char> {
    let one = match c {
        // Letters in mathematical alphabets.
        '\u{1d400}'..='\u{1d6a3}' => {
            let k = (c as u32 - 0x1d400) % 52;
            (if k < 26 {
                b'A' + k as u8
            } else {
                b'a' + k as u8 - 26
            }) as char
        }
        '\u{1d6a8}'..='\u{1d7cb}' => {
            let k = (c as u32 - 0x1d6a8) % 58;
            match k {
                0..=16 => char::from_u32(0x391 + k).unwrap(),
                17 => 'Θ',
                18..=24 => char::from_u32(0x391 + k).unwrap(),
                25 => '∇',
                26..=50 => char::from_u32(0x3b1 + k - 26).unwrap(),
                k => ['∂', 'ϵ', 'ϑ', 'ϰ', 'ϕ', 'ϱ', 'ϖ'][k as usize - 51],
            }
        }
        '\u{1d7ce}'..='\u{1d7ff}' => (b'0' + ((c as u32 - 0x1d7ce) % 10) as u8) as char,
        'ℂ' | 'ℭ' => 'C',
        'ℍ' | 'ℋ' | 'ℌ' => 'H',
        'ℕ' => 'N',
        'ℙ' => 'P',
        'ℚ' => 'Q',
        'ℝ' | 'ℛ' | 'ℜ' => 'R',
        'ℤ' | 'ℨ' => 'Z',
        'ℬ' => 'B',
        'ℰ' => 'E',
        'ℱ' => 'F',
        'ℐ' | 'ℑ' => 'I',
        'ℒ' => 'L',
        'ℳ' => 'M',
        'ℯ' | 'ⅇ' => 'e',
        'ⅈ' | 'ı' | '𝚤' => 'i',
        'ȷ' | '𝚥' | 'ⅉ' => 'j',
        'ⅆ' => 'd',
        'ℊ' => 'g',
        'ℴ' => 'o',
        'ℎ' => 'h',
        'ℏ' => 'ħ',
        // The same symbol under two code points.
        '-' | '–' => '−',
        '∗' | '⋆' | '★' => '*',
        '⋅' | '•' | '∙' => '·',
        '∆' | '△' => 'Δ',
        'Ω' => 'Ω',
        'µ' => 'μ',
        '⟂' => '⊥',
        '∕' | '⁄' => '/',
        '∣' | '∥' | '‖' | '❘' => '|',
        '⩽' | '≦' => '≤',
        '⩾' | '≧' => '≥',
        '⟶' | '⟼' | '↦' => '→',
        '⟵' => '←',
        '⟹' => '⇒',
        '⟸' => '⇐',
        '⟺' => '⇔',
        '⟷' => '↔',
        '⋯' => '…',
        '≔' | '≕' => '=',
        '\\' | '⧵' => '∖',
        '°' | '⚬' => '∘',
        '⌀' | 'ø' => '∅',
        '□' | '◻' | '▫' | '∎' | '■' | '◼' => '□',
        '〈' => '⟨',
        '〉' => '⟩',
        '\'' | '’' | '\u{2032}' => PRIME,
        '\u{305}' => '\u{304}',
        '⫫' => return vec!['⊥', '⊥'],
        '″' => return vec![PRIME; 2],
        '‴' => return vec![PRIME; 3],
        _ => c,
    };
    if let Some((_, plain)) = NEGATED.iter().find(|(n, _)| *n == one) {
        return vec![NOT, *plain];
    }
    match one {
        ',' | '.' | ';' | ':' | '"' | '`' | '“' | '”' => vec![],
        c if c.is_whitespace()
            || c.is_control()
            || ('\u{2000}'..='\u{200f}').contains(&c)
            || c == '\u{2060}' =>
        {
            vec![]
        }
        // Invisible operators, and the emoji/text style selector.
        c if ('\u{2061}'..='\u{2064}').contains(&c) || ('\u{fe00}'..='\u{fe0f}').contains(&c) => {
            vec![]
        }
        c => vec![c],
    }
}

const NEGATED: &[(char, char)] = &[
    ('≠', '='),
    ('∉', '∈'),
    ('∌', '∋'),
    ('∄', '∃'),
    ('≢', '≡'),
    ('≁', '∼'),
    ('≉', '≈'),
    ('≇', '≅'),
    ('≄', '≃'),
    ('≮', '<'),
    ('≯', '>'),
    ('≰', '≤'),
    ('≱', '≥'),
    ('⊄', '⊂'),
    ('⊅', '⊃'),
    ('⊈', '⊆'),
    ('⊉', '⊇'),
    ('∤', '|'),
    ('∦', '|'),
    ('⊬', '⊢'),
    ('⊭', '⊨'),
    ('↛', '→'),
    ('⇏', '⇒'),
];

impl Sig {
    fn push(&mut self, c: char, path: &str) {
        for ch in fold(c) {
            // `x'`, `x^\prime` and `x^{'}` are one thing.
            // Likewise `90^\circ` and `90°`.
            let path = if matches!(ch, PRIME | '∘') {
                path.strip_suffix('^').unwrap_or(path)
            } else {
                path
            };
            self.items.push(Item {
                ch,
                path: path.to_string(),
            });
        }
    }

    fn text(&mut self, s: &str, path: &str) {
        let c: Vec<char> = s.chars().collect();
        let mut i = 0;
        while i < c.len() {
            if c[i..].starts_with(&['.', '.', '.']) {
                self.push('…', path);
                i += 3;
                continue;
            }
            let digit = |k: Option<&char>| k.is_some_and(char::is_ascii_digit);
            if c[i] == '.' && digit(c.get(i + 1)) {
                self.items.push(Item {
                    ch: '.',
                    path: path.to_string(),
                });
            } else {
                self.push(c[i], path);
            }
            i += 1;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// `$100$` or `$\to$` may well be plain text on the other side.
    pub fn has_letters(&self) -> bool {
        self.items.iter().any(|i| i.ch.is_alphabetic())
    }

    fn append(&mut self, other: &Sig) {
        self.items.extend(other.items.iter().cloned());
        self.fracs += other.fracs;
        self.unknown.extend(other.unknown.iter().cloned());
    }

    /// What identifies an equation while pairing: its symbols, in no order.
    fn key(&self) -> Vec<char> {
        let mut k: Vec<char> = self
            .items
            .iter()
            .map(|i| i.ch)
            .filter(|c| !is_bracket(*c) && !matches!(*c, '/' | PRIME))
            .collect();
        k.sort_unstable();
        k
    }

    /// One-line form for a reader, e.g. `k_(X (X_i))`.
    pub fn show(&self) -> String {
        let mut s = String::new();
        let mut open: Vec<char> = vec![];
        let close = |c: char| {
            if matches!(c, '_' | '^' | 'n' | 'd') {
                ")"
            } else {
                ""
            }
        };
        for it in &self.items {
            let path: Vec<char> = it.path.chars().collect();
            let keep = open.iter().zip(&path).take_while(|(a, b)| a == b).count();
            while open.len() > keep {
                s.push_str(close(open.pop().unwrap()));
            }
            for &p in &path[keep..] {
                match p {
                    '_' | '^' => {
                        s.push(p);
                        s.push('(');
                    }
                    'd' => s.push_str("/("),
                    _ => s.push('('),
                }
                open.push(p);
            }
            if is_accent(it.ch) {
                s.push('◌');
            }
            s.push(it.ch);
        }
        while let Some(c) = open.pop() {
            s.push_str(close(c));
        }
        s
    }
}

// ── LaTeX ────────────────────────────────────────────────────────────────────

/// Commands that stand for characters.
#[rustfmt::skip]
const SYMBOLS: &[(&str, &str)] = &[
    ("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("epsilon", "ϵ"), ("varepsilon", "ε"),
    ("zeta", "ζ"), ("eta", "η"), ("theta", "θ"), ("vartheta", "ϑ"), ("iota", "ι"), ("kappa", "κ"),
    ("varkappa", "ϰ"), ("lambda", "λ"), ("mu", "μ"), ("nu", "ν"), ("xi", "ξ"), ("omicron", "ο"), ("pi", "π"),
    ("varpi", "ϖ"), ("rho", "ρ"), ("varrho", "ϱ"), ("sigma", "σ"), ("varsigma", "ς"), ("tau", "τ"),
    ("upsilon", "υ"), ("phi", "ϕ"), ("varphi", "φ"), ("chi", "χ"), ("psi", "ψ"), ("omega", "ω"),
    ("Gamma", "Γ"), ("Delta", "Δ"), ("Theta", "Θ"), ("Lambda", "Λ"), ("Xi", "Ξ"), ("Pi", "Π"), ("Sigma", "Σ"),
    ("Upsilon", "Υ"), ("Phi", "Φ"), ("Psi", "Ψ"), ("Omega", "Ω"), ("varGamma", "Γ"), ("varDelta", "Δ"),
    ("varTheta", "Θ"), ("varLambda", "Λ"), ("varXi", "Ξ"), ("varPi", "Π"), ("varSigma", "Σ"), ("varPhi", "Φ"),
    ("varPsi", "Ψ"), ("varOmega", "Ω"), ("digamma", "ϝ"), ("upalpha", "α"), ("upbeta", "β"), ("upgamma", "γ"),
    ("updelta", "δ"), ("upepsilon", "ϵ"), ("upvarepsilon", "ε"), ("uptheta", "θ"), ("uplambda", "λ"),
    ("upmu", "μ"), ("upnu", "ν"), ("uppi", "π"), ("uprho", "ρ"), ("upsigma", "σ"), ("uptau", "τ"),
    ("upphi", "ϕ"), ("upvarphi", "φ"), ("uppsi", "ψ"), ("upomega", "ω"), ("sum", "∑"), ("prod", "∏"),
    ("coprod", "∐"), ("int", "∫"), ("iint", "∬"), ("iiint", "∭"), ("oint", "∮"), ("smallint", "∫"),
    ("bigcup", "⋃"), ("bigcap", "⋂"), ("bigsqcup", "⨆"), ("biguplus", "⨄"), ("bigvee", "⋁"),
    ("bigwedge", "⋀"), ("bigoplus", "⨁"), ("bigotimes", "⨂"), ("bigodot", "⨀"), ("infty", "∞"),
    ("partial", "∂"), ("nabla", "∇"), ("forall", "∀"), ("exists", "∃"), ("nexists", "∄"), ("emptyset", "∅"),
    ("varnothing", "∅"), ("ell", "ℓ"), ("hbar", "ħ"), ("hslash", "ħ"), ("Re", "R"), ("Im", "I"),
    ("aleph", "ℵ"), ("beth", "ℶ"), ("wp", "℘"), ("imath", "i"), ("jmath", "j"), ("top", "⊤"), ("bot", "⊥"),
    ("perp", "⊥"), ("angle", "∠"), ("measuredangle", "∡"), ("prime", "′"), ("neg", "¬"), ("lnot", "¬"),
    ("complement", "∁"), ("intercal", "⊺"), ("degree", "∘"), ("eth", "ð"), ("in", "∈"), ("ni", "∋"),
    ("owns", "∋"), ("notin", "∉"), ("subset", "⊂"), ("supset", "⊃"), ("subseteq", "⊆"), ("supseteq", "⊇"),
    ("subsetneq", "⊊"), ("supsetneq", "⊋"), ("nsubseteq", "⊈"), ("Subset", "⋐"), ("sqsubseteq", "⊑"),
    ("sqsupseteq", "⊒"), ("sqsubset", "⊏"), ("sqsupset", "⊐"), ("cup", "∪"), ("cap", "∩"), ("sqcup", "⊔"),
    ("sqcap", "⊓"), ("uplus", "⊎"), ("setminus", "∖"), ("smallsetminus", "∖"), ("backslash", "∖"),
    ("land", "∧"), ("wedge", "∧"), ("lor", "∨"), ("vee", "∨"), ("veebar", "⊻"), ("le", "≤"), ("leq", "≤"),
    ("leqslant", "≤"), ("leqq", "≤"), ("ge", "≥"), ("geq", "≥"), ("geqslant", "≥"), ("geqq", "≥"),
    ("ll", "≪"), ("gg", "≫"), ("lll", "⋘"), ("ggg", "⋙"), ("ne", "≠"), ("neq", "≠"), ("lt", "<"), ("gt", ">"),
    ("nless", "≮"), ("ngtr", "≯"), ("nleq", "≰"), ("ngeq", "≱"), ("lesssim", "≲"), ("gtrsim", "≳"),
    ("lessapprox", "⪅"), ("gtrapprox", "⪆"), ("lessgtr", "≶"), ("equiv", "≡"), ("sim", "∼"),
    ("thicksim", "∼"), ("nsim", "≁"), ("simeq", "≃"), ("approx", "≈"), ("thickapprox", "≈"), ("cong", "≅"),
    ("ncong", "≇"), ("asymp", "≍"), ("doteq", "≐"), ("triangleq", "≜"), ("propto", "∝"), ("varpropto", "∝"),
    ("models", "⊨"), ("vDash", "⊨"), ("Vdash", "⊩"), ("vdash", "⊢"), ("dashv", "⊣"), ("prec", "≺"),
    ("succ", "≻"), ("preceq", "⪯"), ("succeq", "⪰"), ("preccurlyeq", "≼"), ("succcurlyeq", "≽"),
    ("bowtie", "⋈"), ("mid", "|"), ("nmid", "∤"), ("parallel", "∥"), ("nparallel", "∦"), ("vert", "|"),
    ("lvert", "|"), ("rvert", "|"), ("Vert", "‖"), ("lVert", "‖"), ("rVert", "‖"), ("|", "‖"),
    ("coloneqq", "="), ("coloneq", "="), ("eqqcolon", "="), ("colonequals", "="), ("defeq", "="),
    ("because", "∵"), ("therefore", "∴"), ("smile", "⌣"), ("frown", "⌢"), ("pm", "±"), ("mp", "∓"),
    ("times", "×"), ("div", "÷"), ("cdot", "·"), ("cdotp", "·"), ("bullet", "•"), ("ast", "*"), ("star", "⋆"),
    ("circ", "∘"), ("bigcirc", "◯"), ("oplus", "⊕"), ("ominus", "⊖"), ("otimes", "⊗"), ("oslash", "⊘"),
    ("odot", "⊙"), ("dagger", "†"), ("ddagger", "‡"), ("dag", "†"), ("amalg", "⨿"), ("ltimes", "⋉"),
    ("rtimes", "⋊"), ("wr", "≀"), ("boxplus", "⊞"), ("boxtimes", "⊠"), ("diamond", "⋄"), ("Diamond", "◇"),
    ("lozenge", "◊"), ("square", "□"), ("Box", "□"), ("blacksquare", "■"), ("triangle", "△"),
    ("bigtriangleup", "△"), ("triangledown", "▽"), ("triangleleft", "◁"), ("lhd", "⊲"),
    ("triangleright", "▷"), ("rhd", "⊳"), ("checkmark", "✓"), ("sharp", "♯"), ("flat", "♭"), ("natural", "♮"),
    ("to", "→"), ("rightarrow", "→"), ("longrightarrow", "→"), ("gets", "←"), ("leftarrow", "←"),
    ("longleftarrow", "←"), ("mapsto", "→"), ("longmapsto", "→"), ("Rightarrow", "⇒"),
    ("Longrightarrow", "⇒"), ("implies", "⇒"), ("Leftarrow", "⇐"), ("Longleftarrow", "⇐"), ("impliedby", "⇐"),
    ("iff", "⇔"), ("Leftrightarrow", "⇔"), ("Longleftrightarrow", "⇔"), ("leftrightarrow", "↔"),
    ("longleftrightarrow", "↔"), ("uparrow", "↑"), ("downarrow", "↓"), ("updownarrow", "↕"), ("Uparrow", "⇑"),
    ("Downarrow", "⇓"), ("nearrow", "↗"), ("searrow", "↘"), ("swarrow", "↙"), ("nwarrow", "↖"),
    ("hookrightarrow", "↪"), ("hookleftarrow", "↩"), ("rightharpoonup", "⇀"), ("rightharpoondown", "⇁"),
    ("rightleftharpoons", "⇌"), ("twoheadrightarrow", "↠"), ("rightrightarrows", "⇉"),
    ("rightsquigarrow", "⇝"), ("leadsto", "⇝"), ("rightarrowtail", "↣"), ("upharpoonright", "↾"),
    ("restriction", "↾"), ("circlearrowleft", "↺"), ("ldots", "…"), ("cdots", "…"), ("dots", "…"),
    ("dotsc", "…"), ("dotsb", "…"), ("dotsm", "…"), ("dotsi", "…"), ("dotso", "…"), ("mathellipsis", "…"),
    ("textellipsis", "…"), ("vdots", "⋮"), ("ddots", "⋱"), ("langle", "⟨"), ("rangle", "⟩"), ("lfloor", "⌊"),
    ("rfloor", "⌋"), ("lceil", "⌈"), ("rceil", "⌉"), ("lbrace", "{"), ("rbrace", "}"), ("{", "{"), ("}", "}"),
    ("lbrack", "["), ("rbrack", "]"), ("llbracket", "⟦"), ("rrbracket", "⟧"), ("S", "§"), ("P", "¶"),
    ("pounds", "£"), ("%", "%"), ("#", "#"), ("&", "&"), ("$", "$"), ("_", "_"), ("slash", "/"),
    ("colon", ""), ("textbar", "|"), ("aa", "å"), ("AA", "Å"),
];

/// Operators printed as their own name.
const NAMES: &[&str] = &[
    "arccos", "arcsin", "arctan", "arg", "cos", "cosh", "cot", "coth", "csc", "deg", "det", "dim",
    "exp", "gcd", "hom", "inf", "ker", "lg", "lim", "liminf", "limsup", "ln", "log", "max", "min",
    "Pr", "sec", "sin", "sinh", "sup", "tan", "tanh", "bmod", "mod",
];

fn accent(cmd: &str) -> Option<char> {
    Some(match cmd {
        "hat" | "widehat" => '\u{302}',
        "tilde" | "widetilde" => '\u{303}',
        "bar" | "overline" | "widebar" => '\u{304}',
        "vec" | "overrightarrow" => '\u{20d7}',
        "overleftarrow" => '\u{20d6}',
        "dot" => '\u{307}',
        "ddot" => '\u{308}',
        "dddot" => '\u{20db}',
        "check" | "widecheck" => '\u{30c}',
        "breve" => '\u{306}',
        "acute" => '\u{301}',
        "grave" => '\u{300}',
        "mathring" => '\u{30a}',
        "underline" | "underbar" => '\u{332}',
        _ => return None,
    })
}

/// Commands that change looks only: their argument is read as if they were not there.
fn is_style(cmd: &str) -> bool {
    matches!(
        cmd,
        "mathbb"
            | "mathbbm"
            | "mathds"
            | "mathbf"
            | "mathcal"
            | "mathscr"
            | "mathfrak"
            | "mathrm"
            | "mathsf"
            | "mathit"
            | "mathtt"
            | "mathnormal"
            | "bm"
            | "boldsymbol"
            | "pmb"
            | "bold"
            | "symbf"
            | "symup"
            | "symcal"
            | "symbb"
            | "operatorname"
            | "operatornamewithlimits"
            | "mathop"
            | "mathbin"
            | "mathrel"
            | "mathord"
            | "mathopen"
            | "mathclose"
            | "mathinner"
            | "mathpunct"
            | "underbrace"
            | "overbrace"
            | "underbracket"
            | "overbracket"
            | "cancel"
            | "bcancel"
            | "xcancel"
            | "boxed"
            | "ensuremath"
            | "smash"
            | "mathstrut"
            | "substack"
            | "mathlarger"
            | "mathsmaller"
            | "mathclap"
            | "mathrlap"
            | "mathllap"
            | "clap"
            | "rlap"
            | "llap"
            | "displaystyle"
            | "textstyle"
            | "scriptstyle"
            | "scriptscriptstyle"
            | "limits"
            | "nolimits"
            | "displaylimits"
            | "big"
            | "Big"
            | "bigg"
            | "Bigg"
            | "bigl"
            | "bigr"
            | "Bigl"
            | "Bigr"
            | "biggl"
            | "biggr"
            | "Biggl"
            | "Biggr"
            | "bigm"
            | "Bigm"
            | "biggm"
            | "Biggm"
            | "nonumber"
            | "notag"
            | "quad"
            | "qquad"
            | ","
            | ":"
            | ";"
            | "!"
            | ">"
            | " "
            | "\n"
            | "thinspace"
            | "medspace"
            | "thickspace"
            | "negthinspace"
            | "enspace"
            | "enskip"
            | "negmedspace"
            | "negthickspace"
            | "allowbreak"
            | "nobreak"
            | "relax"
            | "bf"
            | "rm"
            | "it"
            | "cal"
            | "sf"
            | "tt"
            | "boldmath"
            | "unboldmath"
            | "small"
            | "footnotesize"
            | "scriptsize"
            | "tiny"
            | "normalsize"
            | "large"
            | "centering"
            | "hfill"
            | "hline"
            | "protect"
            | "xspace"
            | "/"
            | "-"
            | "@"
            | "strut"
            | "null"
            | "bgroup"
            | "egroup"
            | "begingroup"
            | "endgroup"
            | "noalign"
            | "smallskip"
            | "medskip"
            | "bigskip"
            | "left"
            | "right"
            | "middle"
            | "nolinebreak"
            | "par"
            | "noindent"
            | "bfseries"
            | "itshape"
            | "rmfamily"
            | "vcenter"
            | "hss"
            | "qedhere"
            | "qed"
            | "leavevmode"
            | "break"
            | "linebreak"
            | "displaybreak"
            | "hfil"
            | "toprule"
            | "midrule"
            | "bottomrule"
            | "normalfont"
            | "upshape"
            | "sffamily"
            | "ttfamily"
            | "em"
    )
}

fn is_text(cmd: &str) -> bool {
    matches!(
        cmd,
        "text"
            | "textrm"
            | "textit"
            | "textbf"
            | "textsf"
            | "texttt"
            | "textsc"
            | "textup"
            | "textnormal"
            | "mbox"
            | "hbox"
            | "fbox"
            | "emph"
            | "textsl"
            | "textmd"
    )
}

/// Commands that show nothing; how many arguments go with them.
fn is_hidden(cmd: &str) -> Option<usize> {
    Some(match cmd {
        "label" | "tag" | "vspace" | "hspace" | "mspace" | "phantom" | "hphantom" | "vphantom"
        | "color" | "textcolor" | "ref" | "eqref" | "cref" | "Cref" | "autoref" | "intertext"
        | "shortintertext" | "colorbox" | "cellcolor" | "rowcolor" | "raisebox" | "scalebox"
        | "footnote" | "cline" | "raisetag" | "footnotemark" => 1,
        "rule" | "multicolumn" | "setlength" | "resizebox" | "addtolength" => 2,
        c if c.to_ascii_lowercase().contains("cite") => 1,
        _ => return None,
    })
}

/// How many `{groups}` belong to a command used as a bare script: `x^\frac12`.
fn arity(cmd: &str) -> usize {
    match cmd {
        "frac" | "dfrac" | "tfrac" | "cfrac" | "nicefrac" | "sfrac" | "binom" | "overset"
        | "underset" | "stackrel" => 2,
        "sqrt" => 1,
        c if accent(c).is_some()
            || is_text(c)
            || c.starts_with("math")
            || c.starts_with("operatorname")
            || c == "bm"
            || c == "boldsymbol" =>
        {
            1
        }
        _ => 0,
    }
}

pub(crate) fn from_latex(t: &[T]) -> Sig {
    let mut s = Sig::default();
    s.latex(t, "");
    s
}

impl Sig {
    /// A script's argument, including the arguments of a bare command.
    fn script<'a>(t: &'a [T], i: &mut usize) -> &'a [T] {
        skip_space(t, i);
        let start = *i;
        if let Some(c) = t.get(start).and_then(T::cmd) {
            *i += 1;
            for _ in 0..arity(c) {
                arg(t, i);
            }
            return &t[start..(*i).min(t.len())];
        }
        arg(t, i)
    }

    fn latex(&mut self, t: &[T], path: &str) {
        // `{a \over b}` splits its whole group.
        let mut depth = 0;
        for (k, x) in t.iter().enumerate() {
            match &x.tok {
                Tok::Open => depth += 1,
                Tok::Close => depth -= 1,
                Tok::Cmd(c) if depth == 0 && matches!(&**c, "over" | "choose" | "atop") => {
                    let frac = &**c == "over";
                    self.fracs += frac as usize;
                    let sub = |p: &str| {
                        if frac {
                            format!("{path}{p}")
                        } else {
                            path.to_string()
                        }
                    };
                    self.latex(&t[..k], &sub("n"));
                    self.latex(&t[k + 1..], &sub("d"));
                    return;
                }
                _ => {}
            }
        }
        let mut i = 0;
        while i < t.len() {
            let x = &t[i];
            match &x.tok {
                Tok::Open => {
                    let inner = arg(t, &mut i);
                    self.latex(inner, path);
                }
                Tok::Sup | Tok::Sub => {
                    // Print order: primes, below, above, whatever order they were typed in.
                    let (mut below, mut above): (Vec<&[T]>, Vec<&[T]>) = (vec![], vec![]);
                    loop {
                        let mut k = i;
                        skip_space(t, &mut k);
                        match t.get(k).map(|t| &t.tok) {
                            Some(Tok::Sup) => {
                                i = k + 1;
                                above.push(Self::script(t, &mut i));
                            }
                            Some(Tok::Sub) => {
                                i = k + 1;
                                below.push(Self::script(t, &mut i));
                            }
                            Some(Tok::Char('\'')) => {
                                i = k + 1;
                                self.push(PRIME, path);
                            }
                            _ => break,
                        }
                    }
                    for b in below {
                        self.latex(b, &format!("{path}_"));
                    }
                    for a in above {
                        self.latex(a, &format!("{path}^"));
                    }
                }
                Tok::Char(_) => {
                    let run: String = t[i..]
                        .iter()
                        .map_while(|t| {
                            if let Tok::Char(c) = t.tok {
                                Some(c)
                            } else {
                                None
                            }
                        })
                        .collect();
                    i += run.chars().count();
                    self.text(&run, path);
                }
                Tok::Cmd(c) | Tok::Prim(c) => {
                    i += 1;
                    self.latex_cmd(c, t, &mut i, path);
                }
                _ => i += 1,
            }
        }
    }

    fn latex_cmd(&mut self, c: &str, t: &[T], i: &mut usize, path: &str) {
        if let Some((_, s)) = SYMBOLS.iter().find(|(n, _)| *n == c) {
            s.chars().for_each(|c| self.push(c, path));
            return;
        }
        if NAMES.contains(&c) {
            self.text(c.trim_start_matches('b'), path);
            return;
        }
        if let Some(a) = accent(c) {
            self.items.push(Item {
                ch: a,
                path: path.to_string(),
            });
            let inner = Self::script(t, i);
            self.latex(inner, path);
            return;
        }
        if is_text(c) {
            let inner = arg(t, i);
            // An apostrophe in words is not a prime.
            let inner: Vec<T> = inner.iter().filter(|t| !t.is('\'')).cloned().collect();
            self.latex(&inner, path);
            return;
        }
        if let Some(n) = is_hidden(c) {
            for _ in 0..n {
                while opt(t, i).is_some() {}
                if t.get(*i).is_some_and(|t| t.is('*')) {
                    *i += 1;
                }
                arg(t, i);
            }
            return;
        }
        match c {
            "frac" | "dfrac" | "tfrac" | "cfrac" | "nicefrac" | "sfrac" => {
                if c == "cfrac" {
                    opt(t, i);
                }
                self.fracs += 1;
                for p in ["n", "d"] {
                    let a = Self::script(t, i);
                    self.latex(a, &format!("{path}{p}"));
                }
            }
            "genfrac" => {
                let (open, close) = (arg(t, i), arg(t, i));
                let thick = plain(arg(t, i));
                arg(t, i);
                self.latex(open, path);
                let bar = !thick.starts_with('0');
                self.fracs += bar as usize;
                for p in ["n", "d"] {
                    let a = arg(t, i);
                    self.latex(
                        a,
                        &if bar {
                            format!("{path}{p}")
                        } else {
                            path.to_string()
                        },
                    );
                }
                self.latex(close, path);
            }
            "binom" | "dbinom" | "tbinom" => {
                for _ in 0..2 {
                    let a = Self::script(t, i);
                    self.latex(a, path);
                }
            }
            "sqrt" => {
                self.push('√', path);
                if let Some(n) = opt(t, i) {
                    self.latex(n, &format!("{path}r"));
                }
                let a = Self::script(t, i);
                self.latex(a, path);
            }
            "overset" | "stackrel" | "underset" => {
                let (small, base) = (arg(t, i), arg(t, i));
                self.latex(base, path);
                self.latex(
                    small,
                    &format!("{path}{}", if c == "underset" { '_' } else { '^' }),
                );
            }
            _ if c.starts_with('x') && c.ends_with("arrow") => {
                let arrow = match c {
                    "xleftarrow" => '←',
                    "xRightarrow" => '⇒',
                    "xleftrightarrow" => '↔',
                    "xhookrightarrow" => '↪',
                    _ => '→',
                };
                self.push(arrow, path);
                if let Some(b) = opt(t, i) {
                    self.latex(b, &format!("{path}_"));
                }
                let a = arg(t, i);
                self.latex(a, &format!("{path}^"));
            }
            "pmod" | "pod" => {
                self.push('(', path);
                if c == "pmod" {
                    self.text("mod", path);
                }
                let a = arg(t, i);
                self.latex(a, path);
                self.push(')', path);
            }
            "not" => {
                self.items.push(Item {
                    ch: NOT,
                    path: path.to_string(),
                });
            }
            "\\" | "cr" | "newline" | "tabularnewline" => {
                // `\\[2pt]`, but not `\\ [a, b]`.
                let mut k = *i;
                if t.get(k).is_some_and(|t| t.is('*')) {
                    k += 1;
                    *i = k;
                }
                if let Some(d) = opt(t, &mut k) {
                    let d = plain(d);
                    if d.starts_with(|c: char| c.is_ascii_digit() || "-.".contains(c))
                        && d.ends_with(|c: char| c.is_ascii_lowercase())
                    {
                        *i = k;
                    }
                }
            }
            "kern" | "mkern" | "hskip" | "mskip" => {
                let run: String = t[*i..]
                    .iter()
                    .map_while(|t| {
                        if let Tok::Char(c) = t.tok {
                            Some(c)
                        } else {
                            None
                        }
                    })
                    .collect();
                *i += run.chars().take_while(|c| !c.is_ascii_alphabetic()).count() + 2;
            }
            "begin" => {
                let env = plain(arg(t, i));
                match env.trim_end_matches('*') {
                    "array" | "tabular" => {
                        opt(t, i);
                        arg(t, i);
                    }
                    "alignedat" => {
                        arg(t, i);
                    }
                    "aligned" | "gathered" | "matrix" | "cases" | "dcases" | "rcases" | "split"
                    | "smallmatrix" | "subarray" | "bNiceArray" | "NiceMatrix" => {
                        opt(t, i);
                        if env == "bNiceArray" || env == "subarray" {
                            arg(t, i);
                        }
                    }
                    e => match matrix(e) {
                        Some((open, _)) => {
                            opt(t, i);
                            self.push(open, path);
                        }
                        None => self.unknown.push(format!("{{{env}}}")),
                    },
                }
            }
            "end" => {
                let env = plain(arg(t, i));
                if let Some((_, close)) = matrix(env.trim_end_matches('*')) {
                    self.push(close, path);
                }
            }
            _ if is_style(c) => {
                if c.starts_with("operatorname") && t.get(*i).is_some_and(|t| t.is('*')) {
                    *i += 1;
                }
                if matches!(c, "left" | "right" | "middle") && t.get(*i).is_some_and(|t| t.is('.'))
                {
                    *i += 1;
                }
            }
            _ => self.unknown.push(format!("\\{c}")),
        }
    }
}

fn matrix(env: &str) -> Option<(char, char)> {
    Some(match env {
        "pmatrix" | "psmallmatrix" | "pNiceMatrix" => ('(', ')'),
        "bmatrix" | "bsmallmatrix" | "bNiceMatrix" => ('[', ']'),
        "Bmatrix" => ('{', '}'),
        "vmatrix" => ('|', '|'),
        "Vmatrix" => ('‖', '‖'),
        _ => return None,
    })
}

// ── Typst ────────────────────────────────────────────────────────────────────

pub(crate) fn from_typst(v: &Value) -> Sig {
    let mut s = Sig::default();
    s.typst(v, "");
    s
}

impl Sig {
    fn typst(&mut self, v: &Value, path: &str) {
        let v = match v {
            Value::Array(a) => return a.iter().for_each(|x| self.typst(x, path)),
            Value::String(s) => return self.text(s, path),
            Value::Object(o) => o,
            _ => return,
        };
        let null = Value::Null;
        let get = |k: &str| v.get(k).unwrap_or(&null);
        match v.get("func").and_then(Value::as_str).unwrap_or("") {
            "text" | "symbol" => {
                // Markers the `equate` package reads and never shows.
                if !get("text")
                    .as_str()
                    .is_some_and(|s| s.starts_with("<equate:"))
                {
                    self.typst(get("text"), path);
                }
            }
            "raw" => self.typst(get("text"), path),
            "attach" => {
                self.typst(get("base"), path);
                let (below, above) = (format!("{path}_"), format!("{path}^"));
                self.typst(get("tl"), &above);
                self.typst(get("bl"), &below);
                let primes = |v: &Value| v.get("func").and_then(Value::as_str) == Some("primes");
                for k in ["t", "tr"] {
                    if primes(get(k)) {
                        self.typst(get(k), path);
                    }
                }
                self.typst(get("b"), &below);
                self.typst(get("br"), &below);
                for k in ["t", "tr"] {
                    if !primes(get(k)) {
                        self.typst(get(k), &above);
                    }
                }
            }
            "primes" => {
                (0..get("count").as_u64().unwrap_or(1)).for_each(|_| self.push(PRIME, path))
            }
            "frac" => {
                self.fracs += 1;
                self.typst(get("num"), &format!("{path}n"));
                self.typst(get("denom"), &format!("{path}d"));
            }
            "binom" => {
                self.typst(get("upper"), path);
                self.typst(get("lower"), path);
            }
            "root" => {
                self.push('√', path);
                self.typst(get("index"), &format!("{path}r"));
                self.typst(get("radicand"), path);
            }
            "accent" => {
                self.typst(get("accent"), path);
                self.typst(get("base"), path);
            }
            f @ ("overline" | "underline") => {
                self.push(
                    if f == "overline" {
                        '\u{304}'
                    } else {
                        '\u{332}'
                    },
                    path,
                );
                self.typst(get("body"), path);
            }
            f if f.starts_with("under") || f.starts_with("over") => {
                self.typst(get("body"), path);
                self.typst(
                    get("annotation"),
                    &format!("{path}{}", if f.starts_with("under") { '_' } else { '^' }),
                );
            }
            f @ ("mat" | "vec") => {
                let (open, close) = match get("delim") {
                    Value::Array(a) => (a.first().cloned(), a.get(1).cloned()),
                    Value::String(s) => {
                        let close = match s.as_str() {
                            "(" => ")",
                            "[" => "]",
                            "{" => "}",
                            o => o,
                        };
                        (Some(s.as_str().into()), Some(close.into()))
                    }
                    // Left out of the output when it is the default; `none` is null.
                    Value::Null if v.contains_key("delim") => (None, None),
                    _ => (Some("(".into()), Some(")".into())),
                };
                open.iter().for_each(|d| self.typst(d, path));
                self.typst(get(if f == "mat" { "rows" } else { "children" }), path);
                close.iter().for_each(|d| self.typst(d, path));
            }
            "h" | "v" | "space" | "linebreak" | "parbreak" | "align-point" | "ref" | "cite"
            | "metadata" | "footnote" => {}
            "context" | "image" | "layout" => {
                self.unknown
                    .push(format!("#{}", v["func"].as_str().unwrap_or("")));
            }
            _ => ["body", "child", "children", "text", "base"]
                .iter()
                .for_each(|k| self.typst(get(k), path)),
        }
    }
}

// ── comparing ────────────────────────────────────────────────────────────────

/// What is different, in the order worth telling: a kind and a detail.
pub(crate) type Diff = (&'static str, String);

fn count<K: Ord>(it: impl Iterator<Item = K>) -> BTreeMap<K, i32> {
    let mut m = BTreeMap::new();
    it.for_each(|k| *m.entry(k).or_insert(0) += 1);
    m
}

fn list(chars: impl Iterator<Item = (char, i32)>) -> String {
    let mut out: Vec<String> = vec![];
    for (c, n) in chars {
        let c = match c {
            NOT => "a negation stroke".into(),
            '√' => "a root".into(),
            c if is_accent(c) => format!("accent ◌{c}"),
            c => c.to_string(),
        };
        out.push(if n > 1 { format!("{c} (×{n})") } else { c });
    }
    out.join(", ")
}

type Tallied = Vec<(char, i32)>;

/// The symbols one side has more of: (missing from `b`, extra in `b`).
fn surplus(a: impl Iterator<Item = char>, b: impl Iterator<Item = char>) -> (Tallied, Tallied) {
    let mut d = count(a);
    for (c, n) in count(b) {
        *d.entry(c).or_insert(0) -= n;
    }
    (
        d.iter()
            .filter(|x| *x.1 > 0)
            .map(|x| (*x.0, *x.1))
            .collect(),
        d.iter()
            .filter(|x| *x.1 < 0)
            .map(|x| (*x.0, -x.1))
            .collect(),
    )
}

fn surplus_note(missing: Tallied, extra: Tallied) -> String {
    let part =
        |what: &str, v: Tallied| (!v.is_empty()).then(|| format!("{what} {}", list(v.into_iter())));
    [part("lost", missing), part("added", extra)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("; ")
}

pub(crate) fn diff(a: &Sig, b: &Sig) -> Option<Diff> {
    if a.key() != b.key() {
        let (missing, extra) = surplus(a.key().into_iter(), b.key().into_iter());
        return Some(("symbols", surplus_note(missing, extra)));
    }
    let solid = |s: &Sig| -> Vec<Item> {
        s.items
            .iter()
            .filter(|i| !is_bracket(i.ch) && !is_accent(i.ch) && !matches!(i.ch, '/' | PRIME))
            .cloned()
            .collect()
    };
    let (sa, sb) = (solid(a), solid(b));
    let moved = |keep: &[char]| {
        let key = |i: &Item| {
            (
                i.ch,
                i.path
                    .chars()
                    .filter(|c| keep.contains(c))
                    .collect::<String>(),
            )
        };
        let (ca, cb) = (count(sa.iter().map(key)), count(sb.iter().map(key)));
        let only: Vec<char> = ca
            .iter()
            .filter(|(k, n)| cb.get(k).unwrap_or(&0) < n)
            .map(|(k, _)| k.0)
            .collect();
        (!only.is_empty()).then(|| {
            only.iter()
                .map(char::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        })
    };
    if let Some(what) = moved(&['_', '^', 'r']) {
        return Some(("script", format!("in a different sub/superscript: {what}")));
    }
    // `a/b` may be set as a fraction and a fraction as `a/b`: a matter of taste.
    if a.fracs == b.fracs {
        if let Some(what) = moved(&['n', 'd']) {
            return Some((
                "fraction",
                format!("on a different side of a fraction: {what}"),
            ));
        }
        let primes = |s: &Sig| s.items.iter().filter(|i| i.ch == PRIME).count();
        if primes(a) != primes(b) {
            return Some((
                "symbols",
                format!("{} primes became {}", primes(a), primes(b)),
            ));
        }
        let brackets = |s: &Sig| {
            s.items
                .iter()
                .map(|i| i.ch)
                .filter(|c| is_bracket(*c))
                .collect::<Vec<_>>()
        };
        let (missing, extra) = surplus(brackets(a).into_iter(), brackets(b).into_iter());
        if !missing.is_empty() || !extra.is_empty() {
            return Some(("brackets", surplus_note(missing, extra)));
        }
    }
    if let Some((x, y)) = sa.iter().zip(&sb).find(|(x, y)| x.ch != y.ch) {
        return Some(("order", format!("{} stands where {} should", y.ch, x.ch)));
    }
    None
}

#[derive(Debug)]
pub(crate) enum Verdict {
    Same,
    Differs(Diff, Option<usize>),
    Missing,
}

/// A verdict per wanted equation. Merging, splitting or moving equations is the
/// author's choice and passes; each output equation is used at most once.
pub(crate) fn pair(want: &[Sig], have: &[Sig]) -> Vec<Verdict> {
    let (kw, kh): (Vec<_>, Vec<_>) = (
        want.iter().map(Sig::key).collect(),
        have.iter().map(Sig::key).collect(),
    );
    let mut verdict: Vec<Verdict> = want.iter().map(|_| Verdict::Missing).collect();
    let mut free = vec![true; have.len()];
    let judge = |a: &Sig, b: &Sig, j: usize| {
        diff(a, b).map_or(Verdict::Same, |d| Verdict::Differs(d, Some(j)))
    };

    // Longest common subsequence keeps repeated short equations in step.
    let (n, m) = (want.len(), have.len());
    let mut len = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            len[i][j] = if kw[i] == kh[j] {
                len[i + 1][j + 1] + 1
            } else {
                len[i + 1][j].max(len[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut gaps, mut gap) = (0, 0, vec![], (0, 0));
    while i < n && j < m {
        if kw[i] == kh[j] {
            gaps.push((gap.0..i, gap.1..j));
            verdict[i] = judge(&want[i], &have[j], j);
            free[j] = false;
            i += 1;
            j += 1;
            gap = (i, j);
        } else if len[i + 1][j] >= len[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    gaps.push((gap.0..n, gap.1..m));

    let join = |s: &[Sig]| {
        s.iter().fold(Sig::default(), |mut a, b| {
            a.append(b);
            a
        })
    };
    for (wi, hj) in gaps.iter().filter(|(w, _)| !w.is_empty()) {
        // Regrouped: a run of outputs shows exactly what a run of inputs shows.
        let mut i = wi.start;
        while i < wi.end {
            let hit = (1..=(wi.end - i).min(6)).find_map(|a| {
                let w = join(&want[i..i + a]);
                let k = w.key();
                hj.clone().find_map(|j| {
                    (1..=(hj.end - j).min(6))
                        .filter(|b| (a > 1 || *b > 1) && (j..j + b).all(|x| free[x]))
                        .find(|b| {
                            kh[j..j + b].iter().map(Vec::len).sum::<usize>() == k.len()
                                && join(&have[j..j + b]).key() == k
                        })
                        .map(|b| (a, j, b, w.clone()))
                })
            });
            let Some((a, j, b, w)) = hit else {
                i += 1;
                continue;
            };
            for v in &mut verdict[i..i + a] {
                *v = judge(&w, &join(&have[j..j + b]), j);
            }
            free[j..j + b].fill(false);
            i += a;
        }
    }
    // Moved somewhere else: take the best copy still unused.
    for i in 0..n {
        if !matches!(verdict[i], Verdict::Missing) {
            continue;
        }
        let mut same = (0..m).filter(|&j| free[j] && kh[j] == kw[i]).peekable();
        if let Some(&first) = same.peek() {
            let j = same
                .find(|&j| diff(&want[i], &have[j]).is_none())
                .unwrap_or(first);
            verdict[i] = judge(&want[i], &have[j], j);
            free[j] = false;
        }
    }
    // Still missing, but something similar sits in the same place: it came out wrong.
    for (wi, hj) in gaps {
        for i in wi {
            if !matches!(verdict[i], Verdict::Missing) {
                continue;
            }
            let overlap = |j: usize| {
                let (lost, _) = surplus(kw[i].iter().copied(), kh[j].iter().copied());
                let shared = kw[i].len() as i32 - lost.iter().map(|x| x.1).sum::<i32>();
                2 * shared * 100 / (kw[i].len() + kh[j].len()).max(1) as i32
            };
            if let Some(j) = hj
                .clone()
                .filter(|&j| free[j])
                .max_by_key(|&j| overlap(j))
                .filter(|&j| overlap(j) >= 50)
            {
                verdict[i] = judge(&want[i], &have[j], j);
                free[j] = false;
            }
        }
    }
    verdict
}
