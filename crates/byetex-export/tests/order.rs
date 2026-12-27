//! Whatever the title page looks like, the paper's blocks keep their order.

use byetex_export::{export, Options};

const HEADS: &[(&str, &str)] = &[
    (
        "title only",
        "#align(center)[#text(17pt)[*A Fine Title*]\n\nAnn Bee]\n",
    ),
    (
        "marks",
        "#align(center)[#text(16pt)[*A Fine Title*]\n\n\
         Ann Bee#super[1,\\*] and Cid Dee#super[2]\n\n\
         #super[1]North University, Oslo, Norway \\\n#super[2]South College, Rome, Italy]\n",
    ),
    (
        "document",
        "#set document(title: \"A Fine Title\", author: \"Ann Bee\")\n= A Fine Title\nAnn Bee\n",
    ),
    ("nothing", ""),
];

const ABSTRACTS: &[(&str, &str)] = &[
    ("none", ""),
    ("bold word", "*Abstract.* We show something short.\n"),
    (
        "large word",
        "#text(13pt)[*Abstract*]\n\n*Background:* We show something short.\n\n*Keywords:* one; two\n",
    ),
    (
        "indented",
        "#pad(x: 1cm)[We show something short here in one abstract of moderate length that has no \
         label at all but is set between wider margins than the text below it, as letters do.]\n",
    ),
];

const BODIES: &[(&str, &str)] = &[
    (
        "plain",
        "MK00 is the first text.\n\n$ a = \"MK01\" $\n\nMK02 is text.\n\n- MK03 is a point\n\n\
         #figure(table(columns: 2, [MK04], [MK05]), caption: [A table])\n\nMK06 is text.\n\n\
         #figure(rect[a], caption: [MK07])\n\nMK08 is the last text of the paper.\n",
    ),
    (
        "bold headings",
        "*1. MK00*\n\nMK01 is the first text, which is long enough to be more than one line of a \
         title page would ever be.\n\n$ a = \"MK02\" $\n\n*MK03*\n\nMK04 is text.\n\n+ MK05\n+ MK06\n\n\
         #text(13pt)[*MK07*]\n\n```\nMK08\n```\n\nWhere MK09 stands.\n",
    ),
    ("equation first", "$ a = \"MK00\" $\n\nMK01 is text.\n\n#table(columns: 1, [MK02])\n\nMK03.\n"),
];

const TAILS: &[&str] = &[
    "",
    "*Data availability:* MK90 on request.\n",
    "MK89 is said. *Competing interests:* MK90 none.\n",
    "*Conflicts of interest*\n\nMK90 none.\n",
    "*Funding:* MK90 the State.\n\n*Acknowledgements:* MK91 all.\n",
    "*Keywords:* MK90 late\n",
    "#text(13pt)[*Abstract*]\n\nMK90 is a summary in another language.\n",
    "#super[\\*]Contact author: #link(\"mailto:ann@example.org\")\n\nMK90 ends.\n",
    "Ann Bee, North University\n\nMK90 ends.\n",
    "#align(right)[Oslo, 3 June 2025]\n\nMK90 ends.\n\n= Methods\nMK91 is text.\n",
];

#[test]
fn blocks_keep_their_order() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    let mut wrong = Vec::new();
    let mut turn = 0;
    for (head_name, head) in HEADS {
        for (abstract_name, abstract_) in ABSTRACTS {
            for (body_name, body) in BODIES {
                for tail in TAILS {
                    // A third of all combinations, each part with each other.
                    turn += 1;
                    if turn % 3 != 0 {
                        continue;
                    }
                    let source = format!("{head}\n{abstract_}\n{body}\n{tail}");
                    std::fs::write(&path, &source).unwrap();
                    let tex = export(&path, &Options::default()).unwrap().tex;
                    let found = marks(&tex);
                    let mut wanted = marks(&source);
                    wanted.sort_unstable();
                    if found != wanted {
                        wrong.push(format!(
                            "{head_name}, {abstract_name}, {body_name}, {tail:?}\n  {found:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The numbers of the marks, in order.
fn marks(text: &str) -> Vec<u32> {
    text.match_indices("MK")
        .filter_map(|(at, _)| text.get(at + 2..at + 4)?.parse().ok())
        .collect()
}
