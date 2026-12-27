//! Class line, packages, definitions.

use std::collections::HashSet;

use super::Writer;

/// babel's name for a language, for the ones pdfLaTeX sets in Latin letters.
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
        _ => return None,
    })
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
        if (has_ams_symbol(text) || has_ams_symbol(&block)) && !self.need("amssymb") {
            // The class's own fonts have these symbols, where installed.
            self.setup
                .push("\\ifdefined\\lesssim\\else\\usepackage{amssymb}\\fi".into());
        }
        if uses("\\includegraphics") {
            self.need("graphicx");
        }
        self.need_with("fontenc", "T1");
        match self.lang().to_string().as_str() {
            "en" => {}
            lang => match babel_name(lang) {
                Some(name) if journal.babel => {
                    // `provide=*` takes the language from babel's own data, so
                    // no further package has to be installed.
                    self.need_with("babel", &format!("{name},provide=*"));
                }
                _ => {}
            },
        }
        if let (Some(line), true) = (journal.section_numbers, self.refers_to_sections) {
            self.setup
                .push(format!("{line} % the text refers to sections by number"));
        }

        // Characters that need a definition, wherever they ended up.
        let mut texts = vec![text, block.as_str()];
        texts.extend(self.paper.bib.iter().map(|b| b.text.as_str()));
        let glyphs = self.paper.glyphs.as_ref();
        let chars = glyphs.map_or(&[][..], |g| &g.chars);
        let path = glyphs
            .and_then(|g| self.paper.assets.get(g.asset))
            .map_or("", |a| a.path.as_str());
        let extras = crate::tex::extras(&texts, chars, path);
        for package in &extras.packages {
            self.need(package);
        }
        if extras.lines.iter().any(|l| l.contains("\\glyphpicture{")) {
            self.used_assets.extend(glyphs.map(|g| g.asset));
            self.warn(
                "Some letters (for example Chinese, Japanese or Cyrillic) are set as small \
                 pictures, because pdfLaTeX has no font for them on every system.",
            );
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
        options.extend(self.options.iter().map(String::as_str));
        let options = if options.is_empty() {
            String::new()
        } else {
            format!("[{}]", options.join(","))
        };
        let mut out = format!("\\documentclass{options}{{{}}}\n", journal.class);
        if !journal.first.is_empty() {
            out.push_str(&format!("{}\n", journal.first));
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
        for (env, word) in &self.theorems {
            if !journal.theorems.contains(&env.as_str()) && env != "proof" {
                out.push_str(&format!("\\newtheorem{{{env}}}{{{word}}}\n"));
            }
        }
        for line in &self.preamble {
            out.push_str(line);
            out.push('\n');
        }
        if !block.is_empty() {
            out.push_str(&format!("\n{block}"));
        }
        out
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
