//! Field values that BibTeX and LaTeX both take.

use unicode_normalization::{char::canonical_combining_class, UnicodeNormalization};

/// Cleans text that is LaTeX already: escapes what would break, spells out
/// Unicode, and leaves the author's markup alone.
pub fn latex(raw: &str) -> String {
    Cleaner::new(raw, true).run()
}

/// Turns plain text into LaTeX.
pub fn plain(raw: &str) -> String {
    Cleaner::new(raw, false).run()
}

struct Cleaner {
    chars: Vec<char>,
    at: usize,
    out: String,
    depth: usize,
    /// Whether backslashes, braces and dollars mean what they mean in LaTeX.
    markup: bool,
}

impl Cleaner {
    fn new(raw: &str, markup: bool) -> Self {
        Self {
            chars: raw.trim().nfc().collect(),
            at: 0,
            out: String::with_capacity(raw.len() + 16),
            depth: 0,
            markup,
        }
    }

    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn run(mut self) -> String {
        while let Some(c) = self.peek(0) {
            match c {
                '\\' if self.markup => self.command(),
                '{' if self.markup => {
                    self.depth += 1;
                    self.push(c);
                }
                '}' if self.markup => {
                    // One too many would end the entry.
                    if self.depth > 0 {
                        self.depth -= 1;
                        self.push(c);
                    } else {
                        self.at += 1;
                    }
                }
                '$' if self.markup => self.math(),
                '\\' => self.replace("{\\textbackslash}"),
                '{' => self.replace("{\\textbraceleft}"),
                '}' => self.replace("{\\textbraceright}"),
                '$' | '&' | '%' | '#' | '_' => {
                    self.out.push('\\');
                    self.push(c);
                }
                '^' => self.replace("{\\textasciicircum}"),
                '~' if !self.markup => self.replace("{\\textasciitilde}"),
                '"' => {
                    let opens = self
                        .out
                        .chars()
                        .last()
                        .is_none_or(|p| p.is_whitespace() || "([{~-".contains(p));
                    self.replace(if opens { "``" } else { "''" });
                }
                c if c.is_whitespace() && !is_wide_space(c) => {
                    if !self.out.ends_with(' ') {
                        self.out.push(' ');
                    }
                    self.at += 1;
                }
                c if c.is_ascii() => self.push(c),
                _ => self.unicode(),
            }
        }
        for _ in 0..self.depth {
            self.out.push('}');
        }
        self.out
    }

    fn push(&mut self, c: char) {
        self.out.push(c);
        self.at += 1;
    }

    fn replace(&mut self, with: &str) {
        self.out.push_str(with);
        self.at += 1;
    }

    fn command(&mut self) {
        let name = self.command_name(self.at);
        let after = self.at + 1 + name.chars().count();
        match name.as_str() {
            "" => self.replace("{\\textbackslash}"),
            // BibTeX counts escaped braces too.
            "{" | "}" => {
                let word = if name == "{" { "left" } else { "right" };
                self.out.push_str(&format!("{{\\textbrace{word}}}"));
                self.at = after;
            }
            "url" | "path" | "href" => {
                self.copy_to(after);
                self.verbatim_group();
            }
            "mkbibquote" | "enquote" => {
                self.at = after;
                let body = self.group();
                self.out.push_str(&format!("``{}''", latex(&body)));
            }
            "mkbibemph" | "mkbibitalic" | "mkbibbold" | "mkbibacro" => {
                self.at = after;
                let body = latex(&self.group());
                let command = match name.as_str() {
                    "mkbibbold" => "textbf",
                    "mkbibacro" => "textsc",
                    _ => "emph",
                };
                self.out.push_str(&format!("\\{command}{{{body}}}"));
            }
            _ if self.depth == 0 && is_accent(&name) => {
                // `Sch\"afer`: BibTeX wants the braces to see one letter.
                self.at = after;
                while name.chars().all(char::is_alphabetic) && self.peek(0) == Some(' ') {
                    self.at += 1;
                }
                let arg = match self.peek(0) {
                    Some('{') => self.group(),
                    Some('\\') if self.peek(1).is_some_and(|c| c.is_ascii_alphabetic()) => {
                        let inner = self.command_name(self.at);
                        self.at += 1 + inner.chars().count();
                        self.skip_end_of_word();
                        format!("\\{inner}")
                    }
                    Some(c) if !matches!(c, '}' | '\\') => {
                        self.at += 1;
                        c.to_string()
                    }
                    _ => String::new(),
                };
                self.out.push_str(&format!("{{\\{name}{{{arg}}}}}"));
            }
            _ if self.depth == 0 && LETTERS.iter().any(|(_, n)| *n == name) => {
                self.at = after;
                self.skip_end_of_word();
                self.out.push_str(&format!("{{\\{name}}}"));
            }
            _ => self.copy_to(after),
        }
    }

    /// `\ss{}` and `\ss ` both end the word there.
    fn skip_end_of_word(&mut self) {
        if self.peek(0) == Some('{') && self.peek(1) == Some('}') {
            self.at += 2;
        } else if self.peek(0) == Some(' ') {
            self.at += 1;
        }
    }

    fn command_name(&self, at: usize) -> String {
        let rest = self.chars.get(at + 1..).unwrap_or_default();
        let word: String = rest
            .iter()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect();
        if word.is_empty() {
            rest.first().map(char::to_string).unwrap_or_default()
        } else {
            word
        }
    }

    fn copy_to(&mut self, end: usize) {
        while self.at < end {
            let Some(c) = self.peek(0) else { break };
            self.push(c);
        }
    }

    /// Takes `{…}` and returns what is inside.
    fn group(&mut self) -> String {
        if self.peek(0) != Some('{') {
            return String::new();
        }
        self.at += 1;
        let mut depth = 1;
        let mut body = String::new();
        while let Some(c) = self.peek(0) {
            self.at += 1;
            match c {
                '\\' => {
                    body.push(c);
                    if let Some(next) = self.peek(0) {
                        body.push(next);
                        self.at += 1;
                    }
                    continue;
                }
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                break;
            }
            body.push(c);
        }
        if !balanced(&body) {
            body.retain(|c| !matches!(c, '{' | '}'));
        }
        body
    }

    fn verbatim_group(&mut self) {
        if self.peek(0) == Some('{') {
            let body = self.group();
            self.out.push_str(&format!("{{{body}}}"));
        }
    }

    fn math(&mut self) {
        // The closing dollar, if this is maths at all.
        let mut end = self.at + 1;
        while let Some(c) = self.chars.get(end) {
            match c {
                '\\' => end += 1,
                '$' => break,
                _ => {}
            }
            end += 1;
        }
        if end >= self.chars.len() || end == self.at + 1 {
            self.out.push('\\');
            self.push('$');
            return;
        }
        let body: String = self.chars[self.at + 1..end].iter().collect();
        // BibTeX counts escaped braces too.
        let body = body.replace("\\{", "\\lbrace ").replace("\\}", "\\rbrace ");
        if !balanced(&body) {
            self.out.push('\\');
            self.push('$');
            return;
        }
        self.out.push('$');
        let body: Vec<char> = body.chars().collect();
        for (i, c) in body.iter().enumerate() {
            match symbol(*c) {
                Some(tex) => {
                    self.out.push_str(tex);
                    let joins = body.get(i + 1).is_some_and(char::is_ascii_alphabetic);
                    if joins && tex.ends_with(|c: char| c.is_ascii_alphabetic()) {
                        self.out.push(' ');
                    }
                }
                None => self.out.push(*c),
            }
        }
        self.out.push('$');
        self.at = end + 1;
    }

    fn unicode(&mut self) {
        let Some(c) = self.peek(0) else { return };
        // `μm²`, `CO₂`: neighbouring raised digits stay together.
        for (sign, digits) in [('^', RAISED), ('_', LOWERED)] {
            let run: String = self.chars[self.at..]
                .iter()
                .map_while(|c| digits.iter().find(|(d, _)| d == c).map(|(_, a)| *a))
                .collect();
            if !run.is_empty() {
                self.at += run.chars().count();
                self.out.push_str(&format!("{{${sign}{{{run}}}$}}"));
                return;
            }
        }
        // A letter with marks that has no code of its own keeps them behind it.
        let mut marks: Vec<char> = Vec::new();
        while let Some(mark) = self.peek(1 + marks.len()) {
            if canonical_combining_class(mark) == 0 {
                break;
            }
            marks.push(mark);
        }
        let whole: String = std::iter::once(c).chain(marks.iter().copied()).collect();
        self.at += 1 + marks.len();
        match letter(&whole) {
            Some(tex) => self.out.push_str(&tex),
            None => self.out.push_str(&whole),
        }
    }
}

fn balanced(text: &str) -> bool {
    let mut depth = 0i32;
    text.chars().all(|c| {
        depth += i32::from(c == '{') - i32::from(c == '}');
        depth >= 0
    }) && depth == 0
}

fn is_wide_space(c: char) -> bool {
    matches!(c, '\u{a0}' | '\u{202f}' | '\u{2009}')
}

/// One letter or sign beyond ASCII in LaTeX.
fn letter(text: &str) -> Option<String> {
    let mut chars = text.chars();
    let first = chars.next()?;
    if chars.next().is_none() {
        if let Some((_, name)) = LETTERS.iter().chain(SIGNS).find(|(c, _)| *c == first) {
            return Some(format!("{{\\{name}}}"));
        }
        if let Some((_, tex)) = MARKS.iter().find(|(c, _)| *c == first) {
            return Some(tex.to_string());
        }
        if let Some(tex) = symbol(first) {
            return Some(format!("{{${tex}$}}"));
        }
    }
    let mut parts = text.nfd();
    let base = parts.next()?;
    let mut tex = if base.is_ascii_alphabetic() {
        base.to_string()
    } else {
        let (_, name) = LETTERS.iter().find(|(c, _)| *c == base)?;
        format!("\\{name}")
    };
    let mut any = false;
    // TeX puts an accent beside a letter that has something below already.
    let (below, above): (Vec<char>, Vec<char>) =
        parts.partition(|m| canonical_combining_class(*m) < 230);
    for mark in above.into_iter().chain(below) {
        let (_, accent) = ACCENTS.iter().find(|(m, _)| *m == mark)?;
        tex = if any {
            format!("\\{accent}{{{tex}}}")
        } else if accent.ends_with(|c: char| c.is_ascii_alphabetic()) && !tex.starts_with('\\') {
            format!("\\{accent} {tex}")
        } else {
            format!("\\{accent}{tex}")
        };
        any = true;
    }
    any.then(|| format!("{{{tex}}}"))
}

fn is_accent(name: &str) -> bool {
    ACCENTS.iter().any(|(_, n)| *n == name)
}

const ACCENTS: &[(char, &str)] = &[
    ('\u{300}', "`"),
    ('\u{301}', "'"),
    ('\u{302}', "^"),
    ('\u{303}', "~"),
    ('\u{304}', "="),
    ('\u{306}', "u"),
    ('\u{307}', "."),
    ('\u{308}', "\""),
    ('\u{30a}', "r"),
    ('\u{30b}', "H"),
    ('\u{30c}', "v"),
    ('\u{323}', "d"),
    ('\u{326}', "textcommabelow"),
    ('\u{327}', "c"),
    ('\u{328}', "k"),
    ('\u{331}', "b"),
];

const LETTERS: &[(char, &str)] = &[
    ('ß', "ss"),
    ('æ', "ae"),
    ('Æ', "AE"),
    ('œ', "oe"),
    ('Œ', "OE"),
    ('ø', "o"),
    ('Ø', "O"),
    ('å', "aa"),
    ('Å', "AA"),
    ('ł', "l"),
    ('Ł', "L"),
    ('đ', "dj"),
    ('Đ', "DJ"),
    ('ð', "dh"),
    ('Ð', "DH"),
    ('þ', "th"),
    ('Þ', "TH"),
    ('ı', "i"),
    ('ȷ', "j"),
];

const SIGNS: &[(char, &str)] = &[
    ('«', "guillemotleft"),
    ('»', "guillemotright"),
    ('‹', "guilsinglleft"),
    ('›', "guilsinglright"),
    ('„', "quotedblbase"),
    ('‚', "quotesinglbase"),
    ('¡', "textexclamdown"),
    ('¿', "textquestiondown"),
    ('€', "texteuro"),
    ('£', "pounds"),
    ('§', "S"),
    ('¶', "P"),
    ('©', "copyright"),
    ('®', "textregistered"),
    ('™', "texttrademark"),
    ('°', "textdegree"),
    ('•', "textbullet"),
    ('†', "dag"),
    ('‡', "ddag"),
    ('ª', "textordfeminine"),
    ('º', "textordmasculine"),
];

const MARKS: &[(char, &str)] = &[
    ('“', "``"),
    ('”', "''"),
    ('‘', "`"),
    ('’', "'"),
    ('ʼ', "'"),
    ('–', "--"),
    ('—', "---"),
    ('―', "---"),
    ('‐', "-"),
    ('‑', "-"),
    ('…', "{\\ldots}"),
    ('\u{a0}', "~"),
    ('\u{202f}', "\\,"),
    ('\u{2009}', "\\,"),
    ('\u{200b}', ""),
    ('\u{200c}', ""),
    ('\u{200d}', ""),
    ('\u{feff}', ""),
    ('\u{ad}', "\\-"),
];

const RAISED: &[(char, char)] = &[
    ('⁰', '0'),
    ('¹', '1'),
    ('²', '2'),
    ('³', '3'),
    ('⁴', '4'),
    ('⁵', '5'),
    ('⁶', '6'),
    ('⁷', '7'),
    ('⁸', '8'),
    ('⁹', '9'),
    ('⁺', '+'),
    ('⁻', '-'),
    ('ⁿ', 'n'),
];

const LOWERED: &[(char, char)] = &[
    ('₀', '0'),
    ('₁', '1'),
    ('₂', '2'),
    ('₃', '3'),
    ('₄', '4'),
    ('₅', '5'),
    ('₆', '6'),
    ('₇', '7'),
    ('₈', '8'),
    ('₉', '9'),
    ('₊', '+'),
    ('₋', '-'),
    ('ₓ', 'x'),
];

/// Signs that only maths has.
fn symbol(c: char) -> Option<&'static str> {
    Some(match c {
        'α' => "\\alpha",
        'β' => "\\beta",
        'γ' => "\\gamma",
        'δ' => "\\delta",
        'ε' => "\\varepsilon",
        'ϵ' => "\\epsilon",
        'ζ' => "\\zeta",
        'η' => "\\eta",
        'θ' => "\\theta",
        'ϑ' => "\\vartheta",
        'ι' => "\\iota",
        'κ' => "\\kappa",
        'λ' => "\\lambda",
        'μ' | 'µ' => "\\mu",
        'ν' => "\\nu",
        'ξ' => "\\xi",
        'π' => "\\pi",
        'ρ' => "\\rho",
        'σ' => "\\sigma",
        'τ' => "\\tau",
        'υ' => "\\upsilon",
        'φ' => "\\varphi",
        'ϕ' => "\\phi",
        'χ' => "\\chi",
        'ψ' => "\\psi",
        'ω' => "\\omega",
        'Γ' => "\\Gamma",
        'Δ' | '∆' => "\\Delta",
        'Θ' => "\\Theta",
        'Λ' => "\\Lambda",
        'Ξ' => "\\Xi",
        'Π' => "\\Pi",
        'Σ' => "\\Sigma",
        'Φ' => "\\Phi",
        'Ψ' => "\\Psi",
        'Ω' => "\\Omega",
        '×' => "\\times",
        '÷' => "\\div",
        '±' => "\\pm",
        '−' => "-",
        '·' | '⋅' => "\\cdot",
        '∼' => "\\sim",
        '≈' => "\\approx",
        '≃' => "\\simeq",
        '≡' => "\\equiv",
        '≠' => "\\neq",
        '≤' => "\\leq",
        '≥' => "\\geq",
        '≪' => "\\ll",
        '≫' => "\\gg",
        '∞' => "\\infty",
        '→' => "\\rightarrow",
        '←' => "\\leftarrow",
        '↔' => "\\leftrightarrow",
        '↦' => "\\mapsto",
        '⇒' => "\\Rightarrow",
        '∈' => "\\in",
        '∂' => "\\partial",
        '∇' => "\\nabla",
        '√' => "\\surd",
        '∑' => "\\sum",
        '∏' => "\\prod",
        '∫' => "\\int",
        '∘' => "\\circ",
        '⊗' => "\\otimes",
        '⊕' => "\\oplus",
        '∗' => "\\ast",
        '′' => "'",
        'ℓ' => "\\ell",
        'ℏ' => "\\hbar",
        'ℂ' => "\\mathbb{C}",
        'ℕ' => "\\mathbb{N}",
        'ℚ' => "\\mathbb{Q}",
        'ℝ' => "\\mathbb{R}",
        'ℤ' => "\\mathbb{Z}",
        _ => return None,
    })
}

/// An address: nothing is markup, but some characters must be spelled out.
pub fn url(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.trim().chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            // Reference managers escape what LaTeX would trip over.
            '\\' if chars.peek().is_some_and(|n| "%&#_~$".contains(*n)) => {}
            '\\' | '{' | '}' => {}
            c if c.is_whitespace() => {}
            c if c.is_ascii() => out.push(c),
            c => {
                let mut bytes = [0; 4];
                for b in c.encode_utf8(&mut bytes).bytes() {
                    out.push_str(&format!("%{b:02X}"));
                }
            }
        }
    }
    out
}

/// Many styles print titles in lower case; braces keep names, acronyms and
/// formulas. What the author has put in braces stays as it is.
pub fn protect(title: &str) -> String {
    let words = words(title);
    if words.is_empty() {
        return title.to_string();
    }
    let text = |w: &Word| title[w.range.clone()].to_string();
    // A capital inside a title set like a sentence is a name.
    let small = words
        .iter()
        .filter(|w| {
            let t = text(w);
            t.starts_with(char::is_lowercase) && t.chars().count() > 4 && !LINKING.contains(&&*t)
        })
        .count();
    let large = words
        .iter()
        .filter(|w| !w.first && is_capital(&text(w)))
        .count();
    let sentence = small >= 2 && small * 2 > large || small >= 1 && large == 0;
    let german = title.split(' ').any(|w| GERMAN.contains(&w));
    let keep: Vec<&Word> = words
        .iter()
        .filter(|w| {
            let t = text(w);
            let inner = letters(&t).skip(1).any(char::is_uppercase);
            let lone = letters(&t).count() == 1 && is_capital(&t) && !matches!(&*t, "A" | "I");
            let name = || NAMES.contains(&letters(&t).collect::<String>().as_str());
            inner
                || w.formula
                || lone && w.range.start > 0
                || (sentence || german) && !w.first && is_capital(&t)
                // After a question BibTeX takes the next one for a common word.
                || w.asked && is_capital(&t)
                || is_capital(&t) && name()
        })
        .collect();
    // German nouns, or a title full of names: one pair of braces is cleaner.
    if keep.len() > 4 && !has_own_braces(title) {
        return format!("{{{title}}}");
    }
    let mut out = String::with_capacity(title.len() + 2 * keep.len());
    let mut at = 0;
    for word in keep {
        out.push_str(&title[at..word.range.start]);
        out.push('{');
        out.push_str(&title[word.range.clone()]);
        out.push('}');
        at = word.range.end;
    }
    out.push_str(&title[at..]);
    out
}

/// Names that a title with capitals everywhere does not show to be names,
/// without their accents.
const NAMES: &[&str] = &[
    "Abel",
    "Abelian",
    "Africa",
    "African",
    "America",
    "American",
    "Asia",
    "Asian",
    "Australia",
    "Australian",
    "Austria",
    "Austrian",
    "Banach",
    "Bayes",
    "Bayesian",
    "Belgium",
    "Bernoulli",
    "Bessel",
    "Boltzmann",
    "Boolean",
    "Borel",
    "Bose",
    "Brazil",
    "Brazilian",
    "Britain",
    "British",
    "Brownian",
    "California",
    "Canada",
    "Canadian",
    "Cartesian",
    "Cauchy",
    "Chebyshev",
    "China",
    "Chinese",
    "Cholesky",
    "Christian",
    "Coulomb",
    "Cox",
    "Danish",
    "Darwin",
    "Darwinian",
    "Denmark",
    "Dirac",
    "Dirichlet",
    "Dutch",
    "Egypt",
    "Egyptian",
    "Einstein",
    "England",
    "English",
    "Erdos",
    "Euclid",
    "Euclidean",
    "Euler",
    "Eulerian",
    "Europe",
    "European",
    "Fermi",
    "Feynman",
    "Finland",
    "Finnish",
    "Fourier",
    "France",
    "French",
    "Galerkin",
    "Galois",
    "Gauss",
    "Gaussian",
    "German",
    "Germany",
    "Gibbs",
    "Ginzburg",
    "Godel",
    "Greece",
    "Greek",
    "Hamilton",
    "Hamiltonian",
    "Hausdorff",
    "Hebrew",
    "Heisenberg",
    "Helmholtz",
    "Hermite",
    "Hermitian",
    "Hessian",
    "Hilbert",
    "Holder",
    "Hubbard",
    "Hungarian",
    "Hungary",
    "India",
    "Indian",
    "Ireland",
    "Irish",
    "Ising",
    "Islam",
    "Islamic",
    "Israel",
    "Italian",
    "Italy",
    "Jacobi",
    "Jacobian",
    "Japan",
    "Japanese",
    "Jewish",
    "Josephson",
    "Kalman",
    "Kolmogorov",
    "Korea",
    "Korean",
    "Kripke",
    "Lagrange",
    "Lagrangian",
    "Landau",
    "Laplace",
    "Laplacian",
    "Latin",
    "Lebesgue",
    "Leibniz",
    "Levy",
    "Lie",
    "Lipschitz",
    "London",
    "Lorentz",
    "Lyapunov",
    "Markov",
    "Markovian",
    "Maxwell",
    "Mexican",
    "Mexico",
    "Minkowski",
    "Monte",
    "Carlo",
    "Muslim",
    "Nash",
    "Navier",
    "Neumann",
    "Newton",
    "Newtonian",
    "Noether",
    "Norway",
    "Norwegian",
    "Ornstein",
    "Pareto",
    "Pearson",
    "Peano",
    "Petri",
    "Planck",
    "Poincare",
    "Poisson",
    "Portugal",
    "Portuguese",
    "Potts",
    "Quechua",
    "Ramanujan",
    "Raman",
    "Ramsey",
    "Rayleigh",
    "Renyi",
    "Reynolds",
    "Riemann",
    "Riemannian",
    "Roman",
    "Rome",
    "Russia",
    "Russian",
    "Sanskrit",
    "Schrodinger",
    "Schur",
    "Scotland",
    "Scottish",
    "Sobolev",
    "Spain",
    "Spanish",
    "Stokes",
    "Sweden",
    "Swedish",
    "Swiss",
    "Switzerland",
    "Taylor",
    "Turing",
    "Turkish",
    "Uhlenbeck",
    "Ukraine",
    "Ukrainian",
    "Vietnam",
    "Vietnamese",
    "Voronoi",
    "Wasserstein",
    "Weyl",
    "Wiener",
    "Wigner",
    "Zipf",
];

/// Longer words that stay small in a title with capitals.
const LINKING: &[&str] = &[
    "about",
    "above",
    "across",
    "after",
    "against",
    "along",
    "among",
    "around",
    "before",
    "behind",
    "below",
    "beneath",
    "beside",
    "between",
    "beyond",
    "during",
    "inside",
    "outside",
    "since",
    "their",
    "through",
    "throughout",
    "toward",
    "towards",
    "under",
    "until",
    "using",
    "versus",
    "where",
    "which",
    "while",
    "within",
    "without",
];

/// Words that only German has; its nouns keep their capitals.
const GERMAN: &[&str] = &[
    "der",
    "das",
    "und",
    "eine",
    "einer",
    "eines",
    "zur",
    "zum",
    "dem",
    "Der",
    "Das",
    "Eine",
    "Zur",
    "Zum",
    "f{\\\"u}r",
];

/// Whether the full stop at `at` is inside something like `S.P.D.E.`.
fn inside(title: &str, at: usize) -> bool {
    title[at + 1..].starts_with(char::is_alphanumeric)
}

struct Word {
    range: std::ops::Range<usize>,
    /// Starts the title or a part after a colon or full stop.
    first: bool,
    /// Starts a part after a question or an exclamation.
    asked: bool,
    /// `$K_4$`, whose capitals BibTeX lowers like any others.
    formula: bool,
}

/// The words of a cleaned title that BibTeX would change.
fn words(title: &str) -> Vec<Word> {
    let bytes = title.as_bytes();
    let mut out: Vec<Word> = Vec::new();
    let mut start: Option<usize> = None;
    let mut first = true;
    let mut asked = false;
    let mut at = 0;
    while at < bytes.len() {
        let c = title[at..].chars().next().unwrap_or(' ');
        let len = match c {
            // `{\"a}` is a letter.
            '{' => {
                let end = closing(title, at);
                if bytes.get(at + 1) == Some(&b'\\') && !title[at..end].contains('$') {
                    start.get_or_insert(at);
                } else {
                    asked = false;
                }
                end - at
            }
            '$' => {
                let len = title[at + 1..]
                    .find('$')
                    .map_or(title.len() - at, |i| i + 2);
                let range = at..at + len;
                let formula = title[range.clone()].contains(char::is_uppercase);
                if formula && start.is_none() && len > 2 && title[range.clone()].ends_with('$') {
                    out.push(Word {
                        range,
                        first: false,
                        asked: false,
                        formula,
                    });
                }
                len
            }
            '\\' => {
                let name = title[at + 1..]
                    .find(|c: char| !c.is_ascii_alphabetic())
                    .unwrap_or(title.len() - at - 1);
                1 + name.max(title[at + 1..].chars().next().map_or(0, char::len_utf8))
            }
            c if c.is_alphanumeric() || c == '.' && start.is_some() && inside(title, at) => {
                start.get_or_insert(at);
                c.len_utf8()
            }
            c => {
                if let Some(from) = start.take() {
                    out.push(Word {
                        range: from..at,
                        first,
                        asked,
                        formula: false,
                    });
                    first = false;
                    asked = false;
                }
                asked |= matches!(c, '?' | '!');
                if matches!(c, ':' | '.' | '?' | '!') || title[at..].starts_with("--") {
                    first = true;
                }
                c.len_utf8()
            }
        };
        at += len.max(1);
    }
    if let Some(from) = start {
        out.push(Word {
            range: from..title.len(),
            first,
            asked,
            formula: false,
        });
    }
    out
}

/// Index after the brace that closes the one at `at`.
fn closing(text: &str, at: usize) -> usize {
    let mut depth = 0usize;
    for (i, c) in text[at..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return at + i + 1;
                }
            }
            _ => {}
        }
    }
    text.len()
}

/// The letters of a word, without the names of commands.
fn letters(word: &str) -> impl Iterator<Item = char> + '_ {
    let mut in_command = false;
    word.chars().filter(move |c| {
        if *c == '\\' {
            in_command = true;
            return false;
        }
        if in_command {
            // `\"a` ends its name at once, `\v c` at the space.
            in_command = c.is_ascii_alphabetic();
            return false;
        }
        c.is_alphabetic()
    })
}

fn is_capital(word: &str) -> bool {
    letters(word).next().is_some_and(char::is_uppercase)
        || [
            "{\\AA}", "{\\AE}", "{\\OE}", "{\\O}", "{\\L}", "{\\DJ}", "{\\TH}",
        ]
        .iter()
        .any(|l| word.starts_with(l))
}

/// Whether the author protected some words by hand.
fn has_own_braces(title: &str) -> bool {
    let mut at = 0;
    while let Some(i) = title[at..].find('{').map(|i| i + at) {
        let rest = &title[i + 1..];
        let command = title[..i].trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let argument = command.len() < i && command.ends_with('\\');
        let raised = title[..i].ends_with(['^', '_']);
        if !argument && !raised && !rest.starts_with(['\\', '$']) {
            return true;
        }
        at = closing(title, i);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_comes_in_the_braces_match() {
        let pieces = [
            "{", "}", "\\", "$", "\"", "a", "B", "é", "ß", "\\\"", "\\'", " ", "-", ":", ".", "α",
            "²", "\\url", "\\v", "\\{", "%", "_", "^", "\u{301}", "漢", "\\ss", "#", "~",
        ];
        let mut seed = 7u32;
        for _ in 0..20_000 {
            let mut text = String::new();
            for _ in 0..12 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                text.push_str(pieces[(seed >> 16) as usize % pieces.len()]);
            }
            for out in [protect(&latex(&text)), protect(&plain(&text)), url(&text)] {
                assert!(balanced(&out), "{text} -> {out}");
            }
        }
    }
}
