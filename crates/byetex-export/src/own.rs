//! What a paper that was LaTeX before brings along from its class.

use crate::journals::{self, Journal};

/// The class line and the class's own preamble commands of a LaTeX paper.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Own {
    pub class: String,
    pub options: Vec<String>,
    /// Such as `\acmConference{…}` or `\journal{…}`, for the preamble.
    pub lines: Vec<String>,
}

impl Own {
    /// The lines for the preamble of this journal.
    pub(crate) fn lines(&self, journal: &Journal) -> impl Iterator<Item = &String> {
        let stays = self.fits(journal);
        let same_class = self.class == journal.class;
        // What a paper is about does not depend on the journal.
        let about = |line: &str| line.contains("CCSXML") || line.starts_with("\\ccsdesc");
        self.lines
            .iter()
            .filter(move |line| stays || same_class && about(line))
    }

    /// Whether the paper is in this journal already. Among the journals of one
    /// class it is the one that shares most options with the paper.
    pub(crate) fn fits(&self, journal: &Journal) -> bool {
        // revtex4-1 papers go to revtex4-2 as they are.
        let family = |class: &str| {
            class
                .trim_end_matches("-1")
                .trim_end_matches("-2")
                .to_string()
        };
        if family(&self.class) != family(journal.class) {
            return false;
        }
        let siblings: Vec<&Journal> = journals::all()
            .filter(|j| j.class == journal.class)
            .collect();
        let has = |j: &Journal, option: &str| j.options.split(',').any(|o| o == option);
        let shared = |j: &Journal| {
            let own = self.options.iter().map(String::as_str);
            own.filter(|o| has(j, o) && !siblings.iter().all(|s| has(s, o)))
                .count()
        };
        let most = siblings.iter().map(|j| shared(j)).max().unwrap_or(0);
        let first = siblings.first().is_some_and(|j| j.id == journal.id);
        shared(journal) == most && (most > 0 || first)
    }
}

#[cfg(test)]
mod tests {
    use super::Own;
    use crate::journals::find;

    #[test]
    fn a_paper_knows_its_journal() {
        for (class, options, yes, no) in [
            ("IEEEtran", "conference", "ieee-conference", "ieee"),
            ("IEEEtran", "journal,letterpaper", "ieee", "ieee-conference"),
            ("IEEEtran", "", "ieee", "ieee-conference"),
            ("acmart", "sigconf,anonymous", "acm-sigconf", "acm"),
            ("revtex4-1", "aps,prb,twocolumn", "prb", "prl"),
            ("elsarticle", "preprint,12pt", "elsevier", "elsevier-5p"),
            ("elsarticle", "5p,times", "elsevier-5p", "elsevier"),
            ("llncs", "", "lncs", "ieee"),
        ] {
            let own = Own {
                class: class.into(),
                options: options.split(',').map(str::to_string).collect(),
                lines: Vec::new(),
            };
            let fits = |id: &str| find(id).is_some_and(|j| own.fits(j));
            assert!(fits(yes), "{class}[{options}] is {yes}");
            assert!(!fits(no), "{class}[{options}] is not {no}");
        }
    }
}
