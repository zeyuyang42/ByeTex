//! What a template is told under names of its own: the page shows it, and the
//! title page has to agree.

use byetex_export::ir::{Inline, Paper};
use byetex_export::journals::find;
use byetex_export::{read, Options};

const TEXT: &str = "= Introduction\nThe town lies by the sea, and nine of its streets were lit when we came.\n\n= Data\nThe data come from two sources, which are described at length below.\n";

fn whole(text: &str) -> Paper {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paper.typ");
    std::fs::write(&path, text).unwrap();
    read(&path, &Options::default()).unwrap()
}

/// A paper whose template has these parameters and prints this page.
fn paper(language: &str, params: &str, page: &str, args: &str) -> Paper {
    whole(&format!(
        "#let tpl({params}, body) = {{\n{page}\n  body\n}}\n#set text(lang: \"{language}\")\n#show: tpl.with({args})\n\n{TEXT}"
    ))
}

fn plain(body: &[Inline]) -> String {
    let mut out = String::new();
    for inline in body {
        match inline {
            Inline::Text(t) => out.push_str(t),
            Inline::Break | Inline::NoBreakSpace => out.push(' '),
            Inline::Strong(b) | Inline::Emph(b) | Inline::SmallCaps(b) | Inline::Super(b) => {
                out.push_str(&plain(b));
            }
            Inline::Link { body, .. } => out.push_str(&plain(body)),
            _ => {}
        }
    }
    out
}

fn people(p: &Paper) -> Vec<String> {
    let place = |i: &usize| {
        let a = &p.front.affiliations[*i];
        let first = a.department.iter().chain([&a.institution]);
        let rest = [&a.address, &a.city, &a.region, &a.country];
        let parts: Vec<String> = first.chain(rest.into_iter().flatten()).cloned().collect();
        parts.join(", ")
    };
    let line = |a: &byetex_export::ir::Author| {
        let places: Vec<String> = a.affiliations.iter().map(place).collect();
        format!("{} @ {}", a.name, places.join(" | "))
    };
    p.front.authors.iter().map(line).collect()
}

fn tex(p: &Paper, journal: &str) -> String {
    byetex_export::write::write(p, find(journal).unwrap()).tex
}

/// What is set, without the comments above it.
fn set(p: &Paper, journal: &str) -> String {
    let all = tex(p, journal);
    let lines = all.lines().filter(|l| !l.starts_with('%'));
    lines.collect::<Vec<_>>().join("\n")
}

#[test]
fn the_data_of_a_thesis_lie_deep() {
    let page = "  let d = meta.data\n  align(center)[#text(20pt)[#d.title] \\ #v(1cm) submitted by #d.authors.at(0).Name \\ Student ID #d.authors.at(0).Id]\n  v(1cm)\n  align(center)[at #meta.layout.Institute \\ on 04.05.2026]\n  v(1fr)\n  grid(columns: 2, column-gutter: 1cm, row-gutter: 8pt, [First Supervisor], [#d.supervisors.first.Name], [Second Supervisor], [#d.supervisors.second.Name])\n  pagebreak()";
    let args = "(layout: (Type: \"master\", Institute: \"Lorne College of Design\"), data: (title: \"Quiet Harbours\", authors: ((Name: \"Mina Holloway\", Id: \"00042\"),), supervisors: (first: (Name: \"Prof. Dr. Otto Brenn\"), second: (Name: \"Dr. Signe Aalto\"))))";
    let p = paper("en", "meta", page, args);
    assert_eq!(people(&p), ["Mina Holloway @ Lorne College of Design"]);
}

#[test]
fn a_call_is_not_lost_among_empty_ones() {
    // A slide package asks itself for its defaults again and again.
    let empty = "#let config-info(title: none, author: none, institution: none) = (title, author)\n#for i in range(12) { let _ = config-info(title: none, author: none, institution: none) }\n";
    let p = whole(&format!("{empty}#let thesis(title: none, author: none, supervisor: none, body) = {{\n  align(center)[#text(20pt, upper(title)) \\ #v(1cm) Tesi di: \\ #author \\ Matr. 998877 \\ Relatore: #supervisor]\n  pagebreak()\n  align(right)[_Ai miei gatti._ \\ --- Anonimo]\n  pagebreak()\n  body\n}}\n#show: thesis.with(title: \"Le reti della sera\", author: \"Livia Montecorvo\", supervisor: \"Prof. Primo Bellandi\")\n\n{TEXT}"));
    assert_eq!(people(&p), ["Livia Montecorvo @ "]);
}

#[test]
fn whoever_helped_is_no_author_and_no_place() {
    let page = "  align(center)[#text(20pt)[#title] \\ #v(1cm) at the #university \\ by \\ #for a in authors [#a.firstname #a.lastname \\ ]]\n  grid(columns: 2, column-gutter: 1cm, [Supervisor at the Company], [#supervisor-company], [Supervisor at the University], [#supervisor-university])\n  pagebreak()";
    let args = "title: [Ropes at Night], authors: ((firstname: \"Ola\", lastname: \"Nordskov\"), (firstname: \"Pilar\", lastname: \"Quintanilla\")), university: [Harbour University], supervisor-company: \"Max Brandvold\", supervisor-university: \"Heinrich Aalto\"";
    let p = paper("en", "title: none, authors: (), supervisor-company: none, supervisor-university: none, university: none", page, args);
    assert_eq!(
        people(&p),
        [
            "Ola Nordskov @ Harbour University",
            "Pilar Quintanilla @ Harbour University"
        ]
    );
}

#[test]
fn one_author_in_two_languages() {
    let page = "  align(center)[#text(20pt)[#title.zh] \\ #text(14pt)[#title.en] \\ #v(1cm) #university.zh \\ 碩士論文 \\ #university.en \\ Master Thesis \\ #v(1cm) #author.zh \\ #author.en \\ 指導教授：#advisor.zh \\ Advisor: #advisor.en]\n  pagebreak()";
    let args = "title: (zh: \"冬季漁網的排列方法\", en: \"How Nets Are Laid in Winter\"), author: (zh: \"林美華\", en: \"Mei-Hua Lin\"), advisor: (zh: \"張志強 博士\", en: \"Chih-Chiang Chang, Ph.D.\"), university: (zh: \"國立東海大學\", en: \"National Tarn University\")";
    let p = paper(
        "zh",
        "title: (:), author: (:), advisor: (:), university: (:)",
        page,
        args,
    );
    assert_eq!(p.front.authors.len(), 1, "{:?}", people(&p));
    let out = set(&p, "ieee");
    for word in [
        "林美華",
        "Mei-Hua Lin",
        "National Tarn University",
        "How Nets Are Laid in Winter",
    ] {
        assert_eq!(out.matches(word).count(), 1, "{word}: {out}");
    }
    assert!(!out.contains("指導教授"), "{out}");
}

#[test]
fn a_name_in_two_halves() {
    let page = "  align(center)[#text(17pt)[#title] \\ #authors.map(a => [#a.name.join(\" \")#super[#a.marks]]).join(\", \") \\ #for (k, v) in places.enumerate() [#super[#(k + 1)]#v \\ ]]";
    let args = "title: [Tarred Ropes], authors: ((name: (\"Ola\", \"Nordskov\"), marks: \"1，2\"), (name: (\"Pilar\", \"Quintanilla\"), marks: \"2\")), places: ([Harbour University], [Kestrel Labs])";
    let p = paper("en", "title: none, authors: (), places: ()", page, args);
    assert_eq!(
        people(&p),
        [
            "Ola Nordskov @ Harbour University | Kestrel Labs",
            "Pilar Quintanilla @ Kestrel Labs"
        ]
    );
}

#[test]
fn the_title_once_more_in_another_language() {
    let page = "  align(center)[*#title*]\n  align(center)[_#(foreign-title)_]\n  align(right)[#author]\n  [*Resumo* \\ Este artigo trata de uma pequena questão.]\n  parbreak()";
    let args = "title: [Guia de cordas: artigo de teste], foreign-title: [Guide to ropes: test paper], author: [Joana Teixeira]";
    let p = paper(
        "pt",
        "title: none, foreign-title: none, author: none",
        page,
        args,
    );
    assert_eq!(plain(&p.front.title), "Guia de cordas: artigo de teste");
    for journal in ["ieee", "prl", "lncs", "elsevier", "acm-sigconf"] {
        let out = set(&p, journal);
        let found = out.matches("Guide to ropes: test paper").count();
        assert_eq!(found, 1, "{journal}: {out}");
    }
}

#[test]
fn lines_of_a_cover_are_told() {
    let page = "  align(center)[#text(20pt)[#title] \\ #v(1cm) Projektarbeit 1 (T3\\_2000) \\ #v(1cm) at the #university \\ by \\ #text(14pt)[#author]]\n  v(1fr)\n  grid(columns: 2, column-gutter: 1cm, row-gutter: 8pt, [*Training Company:*], [Corp SE \\ Berlin], [*Supervisor at Training Company:*], [Max Brandvold], [*Supervisor at University:*], [Heinrich Aalto])\n  pagebreak()";
    let args =
        "title: [Ropes at Night], author: \"Ola Nordskov\", university: [Harbour University]";
    let p = paper(
        "en",
        "title: none, author: none, university: none",
        page,
        args,
    );
    assert_eq!(people(&p), ["Ola Nordskov @ Harbour University"]);
    let out = set(&p, "ieee");
    for word in ["Brandvold", "Aalto", "Corp", "Projektarbeit"] {
        assert!(!out.contains(word), "{word}: {out}");
        assert!(tex(&p, "ieee").contains(word), "{word}");
    }
}

fn below(lines: &str) -> Paper {
    whole(&format!(
        "#align(center)[#text(18pt)[*Slow Snails*]\n\n{lines}\n]\n\n{TEXT}"
    ))
}

#[test]
fn a_date_on_the_line_of_the_name() {
    for (lines, date) in [
        ("12 March 2026, Ola Nordskov", "12 March 2026"),
        (
            "January 01, 2027, Aaron P. Brandvold-Lind",
            "January 01, 2027",
        ),
        ("Ola Nordskov -- March 12, 2026", "March 12, 2026"),
        ("Ola Nordskov, 12.03.2026", "12.03.2026"),
    ] {
        let p = below(lines);
        assert_eq!(p.front.authors.len(), 1, "{lines}: {:?}", people(&p));
        assert!(!p.front.authors[0].name.contains("20"), "{:?}", people(&p));
        assert_eq!(plain(&p.front.date), date, "{lines}");
    }
    // `12 March` may be anything; a title stays whole.
    let p = below("Ola Nordskov -- March 12, 2026 \\ Chair of Net Design");
    assert_eq!(people(&p), ["Ola Nordskov @ Chair of Net Design"]);
}

#[test]
fn what_was_given_as_the_date_is_no_place() {
    let params = "title: none, author: none, date: none, chair: none";
    let page = "  text(18pt, weight: \"bold\", title)\n  linebreak()\n  [#author -- #date]\n  linebreak()\n  [Chair of #chair]\n  parbreak()";
    let args = "title: [Thin Ropes], author: \"Ola Nordskov\", date: \"Febuary 29, 2025\", chair: \"Net Design\"";
    let p = paper("en", params, page, args);
    assert_eq!(people(&p), ["Ola Nordskov @ Chair of Net Design"]);
    assert_eq!(plain(&p.front.date), "Febuary 29, 2025");
    let page = "  align(center)[#text(17pt)[#title] \\ #text(12pt)[#author] \\ #text(12pt)[#date]]";
    let args =
        "title: [Sizing a Net], author: [Tarn Methods Group], date: [Worked example], chair: none";
    let p = paper("en", params, page, args);
    assert_eq!(people(&p), ["Tarn Methods Group @ "]);
}

#[test]
fn the_date_as_the_page_writes_it() {
    for (language, show, line) in [
        (
            "es",
            "#date.day() de Junio de #date.year()",
            "30 de Junio de 2025",
        ),
        (
            "en",
            "Last updated: #date.display(\"[day] / [month] / [year]\")",
            "Last updated: 30 / 06 / 2025",
        ),
        (
            "ja",
            "#date.display(\"[year]年[month padding:none]月[day padding:none]日\")",
            "2025年6月30日",
        ),
    ] {
        let page = format!(
            "  align(center)[#text(20pt, title) \\ #v(1cm) #author \\ #text(11pt)[{show}]]"
        );
        let args = "title: [Slow Snails], author: \"Ola Nordskov\", date: datetime(year: 2025, month: 6, day: 30)";
        let p = paper(
            language,
            "title: none, author: none, date: none",
            &page,
            args,
        );
        assert_eq!(plain(&p.front.date), line);
        let out = tex(&p, "ieee");
        assert!(!out.contains("June 30"), "{out}");
    }
}

#[test]
fn a_firm_has_its_end() {
    let page = "  align(center)[#text(17pt)[#title] \\ #authors.map(a => a.name).join(\", \", last: \" and \")]\n  place(bottom, float: true, text(8pt)[#for a in authors [- #a.name is with #a.organization. E-mail: #a.email. \\ ]])\n  [_Abstract_ -- This paper treats a small question in some detail and gives an answer.]\n  parbreak()";
    let args = "title: [Firm Ropes], authors: ((name: \"Ola Nordskov\", organization: [Harbour University], email: \"ola@example.org\"), (name: \"Pilar Quintanilla\", organization: [Quintanilla Widgets, Inc.], email: \"pq@example.org\"), (name: \"Kwame Asantewaa\", organization: [Asantewaa Ropes at Kestrel Research], email: \"ka@example.org\"))";
    let p = paper("en", "title: none, authors: ()", page, args);
    assert_eq!(
        p.front.affiliations[1].institution,
        "Quintanilla Widgets, Inc."
    );
    let out = set(&p, "ieee");
    for place in ["Quintanilla Widgets, Inc", "Asantewaa Ropes at"] {
        assert_eq!(out.matches(place).count(), 1, "{place}: {out}");
    }
}

#[test]
fn lines_with_a_country_each_are_two_addresses() {
    let page = "  text(17pt)[*#title*]\n  for a in authors {\n    parbreak()\n    text(13pt)[*#a.name*]\n    linebreak()\n    a.affiliations\n  }\n  parbreak()";
    let args = "title: [Loose Ropes], authors: ((name: [Ola Nordskov], affiliations: [Tarn University Boat Laboratory, 4 Quay Road, Norway \\ My second school, Norway]), (name: [Pilar Quintanilla], affiliations: [Department of Nets \\ Old College, Spain]))";
    let p = paper("en", "title: none, authors: ()", page, args);
    assert_eq!(
        people(&p),
        [
            "Ola Nordskov @ Tarn University Boat Laboratory, 4 Quay Road, Norway | My second school, Norway",
            "Pilar Quintanilla @ Department of Nets, Old College, Spain"
        ]
    );
}

#[test]
fn two_titles_over_two_abstracts() {
    let p = whole(&format!("#set text(lang: \"pt\")\n#align(center)[*Guia de cordas: artigo de teste*]\n\n#align(center)[_Rope guide_: _a paper on knots_]\n\n#align(right)[Joana Teixeira]\n\n*Resumo*\n\nEste artigo apresenta o uso de cordas e de redes no porto.\n\n*Palavras-chave*: cordas; redes.\n\n*Abstract*\n\nThis paper presents the use of ropes and of nets in the harbour.\n\n*Keywords*: ropes; nets.\n\n{TEXT}"));
    assert_eq!(plain(&p.front.title), "Guia de cordas: artigo de teste");
    let out = set(&p, "ieee");
    assert_eq!(
        out.matches("Rope guide: a paper on knots").count(),
        1,
        "{out}"
    );
}

#[test]
fn authors_in_one_line_of_han() {
    let page = "  align(center)[#text(16pt, title) \\ #text(12pt, authors) \\ #text(12pt, title-en) \\ #text(12pt, authors-en)]\n  [*Abstract--* This paper treats a small question in some detail and gives an answer.]\n  parbreak()";
    let args = "title: [網に関する学会論文の書き方], authors: [◯ 田中太郎、鈴木花子(東海大学)、佐藤次郎 (網重工株式会社)], title-en: [How to Write about Nets], authors-en: [\\*T. Tanaka, H. Suzuki (Tokai Univ.), and J. Sato (Net Corp.)]";
    let params = "title: none, title-en: none, authors: none, authors-en: none";
    let p = paper("ja", params, page, args);
    assert_eq!(
        people(&p),
        [
            "田中太郎 @ 東海大学",
            "鈴木花子 @ 東海大学",
            "佐藤次郎 @ 網重工株式会社"
        ]
    );
    assert_eq!(plain(&p.front.title), "網に関する学会論文の書き方");
    let out = set(&p, "ieee");
    for line in [
        "How to Write about Nets",
        "T. Tanaka, H. Suzuki (Tokai Univ.)",
    ] {
        assert_eq!(out.matches(line).count(), 1, "{line}: {out}");
    }
}

#[test]
fn a_table_of_addresses_by_number() {
    let page = "  align(center)[#text(16pt)[#title] \\ #authors.enumerate().map(((i, a)) => [#a#super[#(i + 1))]]).join(\"，\")]\n  align(center, block(width: 90%)[#text(9pt, grid(columns: 4, column-gutter: 6pt, row-gutter: 4pt, ..authors-affiliation.enumerate().map(((i, r)) => ([#(i + 1)) #r.at(0)], [(〒#r.at(1)], [#r.at(2),], [E-mail: #r.at(3))])).flatten()))\n  #text(9pt)[This paper treats a small question in some detail and gives an answer that nobody expected from it.]])\n  parbreak()";
    let args = "title: [網の逆解析による同定], authors: ([田中 太郎], [鈴木 花子]), authors-affiliation: ((\"東海大学工学部漁網工学科\", \"543-0001\", \"東海市中央町1-2\", \"taro@example.org\"), (\"網重工（株）\", \"380-0002\", \"網市西町3-4\", \"hana@example.org\"))";
    let p = paper(
        "ja",
        "title: none, authors: (), authors-affiliation: ()",
        page,
        args,
    );
    let all = people(&p);
    assert_eq!(all.len(), 2);
    assert!(
        all[0].starts_with("田中 太郎 @ 東海大学工学部漁網工学科"),
        "{all:?}"
    );
    assert!(all[1].starts_with("鈴木 花子 @ 網重工（株）"), "{all:?}");
    let mails: Vec<_> = p.front.authors.iter().map(|a| a.email.clone()).collect();
    assert_eq!(
        mails,
        [
            Some("taro@example.org".into()),
            Some("hana@example.org".into())
        ]
    );
    let out = set(&p, "ieee");
    assert!(!out.contains("tabular"), "{out}");
    assert!(
        out.contains("543-0001") && out.contains("東海市中央町1-2"),
        "{out}"
    );
}

#[test]
fn a_typed_line_of_han_names() {
    let text = format!("#set text(lang: \"ja\")\n#align(center)[#text(16pt)[網に関する学会論文の書き方] \\ ○田中太郎，鈴木花子（東海大学），佐藤次郎（網重工株式会社）]\n\n#align(center)[*概要*]\n\nこの論文では小さな問題を詳しく扱い、予想とは異なる答えを与える。\n\n{TEXT}");
    let p = whole(&text);
    assert_eq!(
        people(&p),
        [
            "田中太郎 @ 東海大学",
            "鈴木花子 @ 東海大学",
            "佐藤次郎 @ 網重工株式会社"
        ]
    );
}

#[test]
fn a_title_that_speaks_of_anonymous_papers() {
    let page = "  align(center)[#text(16pt, title) \\ Anonymous submission]\n  [*Abstract* This paper treats a small question in some detail and gives an answer.]\n  parbreak()";
    let args = "title: [Rope Press Anonymous Submission \\ Instructions for Authors of Nets], authors: ((name: \"Ann Bee\"),)";
    let p = paper("en", "title: none, authors: ()", page, args);
    let names: Vec<_> = p.front.authors.iter().map(|a| a.name.clone()).collect();
    assert_eq!(names, ["Anonymous submission"]);
}

#[test]
fn abstracts_by_language() {
    let page = "  align(center)[#text(18pt)[#title] \\ #author]\n  for (code, name, content) in abstracts { text(lang: code)[#heading(numbering: none, outlined: false)[#if code == \"de\" [Kurzfassung] else [Abstract]] #content] }\n  [*Klíčová slova* \\ #words.join(\", \")]\n  parbreak()";
    let args = "title: [Nets in Two Tongues], author: \"Ola Nordskov\", words: (\"sítě\", \"lana\"), abstracts: ((\"en\", \"English\", [This paper treats a small question in some detail and gives an answer.]), (\"de\", \"Deutsch\", [Diese Arbeit behandelt eine kleine Frage und gibt eine Antwort.]))";
    let params = "title: none, author: none, words: (), abstracts: ()";
    let out = set(&paper("en", params, page, args), "ieee");
    for word in ["English", "Deutsch", "\nen\n", "\nde\n"] {
        assert!(!out.contains(word), "{word}: {out}");
    }
    let args = args.replace("words:", "keywords:");
    let out = set(
        &paper(
            "cs",
            &params.replace("words:", "keywords:"),
            &page.replace("words.", "keywords."),
            &args,
        ),
        "ieee",
    );
    assert_eq!(out.matches("sítě, lana").count(), 1, "{out}");
}

#[test]
fn what_a_student_signs() {
    let page = "  align(center)[#text(14pt)[#university] \\ #v(1cm) #text(20pt)[#title] \\ #v(1cm) #authors.at(0).name]\n  pagebreak()\n  [I agree to make both versions of my thesis accessible to the public by having them added to the library of the Computer Science Department.]\n  pagebreak()\n  [I hereby certify that I have written the work myself and that I have not used any sources other than those specified.]\n  pagebreak()\n  [*Abstract* \\ This paper treats a small question in some detail and gives an answer.]\n  pagebreak()";
    let args = "title: [Nets for Two], at-university: false, university: [Lorne University], authors: ((name: \"Nora Falk\", student-id: \"71\", company: (name: \"Rope GmbH\", city: \"Lindach\")),)";
    let p = paper(
        "en",
        "title: none, at-university: true, university: none, authors: ()",
        page,
        args,
    );
    assert_eq!(people(&p), ["Nora Falk @ Lorne University"]);
    for journal in ["ieee", "prl", "lncs"] {
        let out = tex(&p, journal);
        for line in ["I agree to make both", "I hereby certify that"] {
            assert_eq!(out.matches(line).count(), 1, "{journal} {line}: {out}");
        }
        let front = out.split("\\maketitle").next().unwrap();
        for line in ["I agree to make both", "I hereby certify that"] {
            let said = front.lines().filter(|l| !l.starts_with('%'));
            assert!(
                !said.clone().any(|l| l.contains(line)),
                "{journal} {line}: {out}"
            );
        }
    }
}

#[test]
fn the_firm_of_a_student_and_its_department() {
    let text = format!("#align(center)[#text(20pt)[Nets for Two] \\ #v(1cm) at the Lorne University \\ by \\ Nora Falk]\n#grid(columns: 2, column-gutter: 1cm, row-gutter: 6pt, [Training Company:], [Corp SE Berlin], [Department:], [Human Resources])\n#pagebreak()\n\n{TEXT}");
    assert_eq!(people(&whole(&text)), ["Nora Falk @ Lorne University"]);
}

#[test]
fn a_record_called_metadata() {
    let text = format!("#let metadata = (data: (title: \"Nets for Two\", authors: ((Name: \"Mia Falk\", StudentId: \"71\"),), supervisors: (first: (Name: \"Prof. Dr. John Dow\"), second: (Name: \"Dr. Jane Dow\"))))\n#let titlepage(data, date) = align(center)[#text(20pt)[#data.title] \\ submitted by #data.authors.at(0).Name Student ID #data.authors.at(0).StudentId \\ at Lorne College on #date #v(1cm) #grid(columns: 2, [First Supervisor], data.supervisors.first.Name, [Second Supervisor], data.supervisors.second.Name)]\n#let tpl(metadata, date, body) = {{ titlepage(metadata.data, date); pagebreak(); body }}\n#show: tpl.with(metadata, \"01.02.2026\")\n\n{TEXT}");
    let p = whole(&text);
    let names: Vec<_> = p.front.authors.iter().map(|a| a.name.clone()).collect();
    assert_eq!(names, ["Mia Falk"]);
}

#[test]
fn a_remark_where_the_date_would_be() {
    let text = format!("#let maketitle(title: none, author: none, date: none) = align(center)[#text(20pt)[#title] \\ #v(5mm) #author \\ #v(2mm) #date]\n#maketitle(title: [Sizing a Rope Store], author: [Field Methods Group], date: [Worked example])\n\n*Abstract.* This paper treats a small question in some detail and gives an answer.\n\n{TEXT}");
    let p = whole(&text);
    assert_eq!(people(&p), ["Field Methods Group @ "]);
    assert!(tex(&p, "ieee").contains("Worked example"));
}

#[test]
fn contact_information_once() {
    let page = "  align(center)[#text(16pt)[#title] \\ #authors.map(a => [#a.name \\ #a.affiliation]).join([\\ ])#footnote(numbering: _ => \"\")[Authors' Contact Information: #authors.map(a => [#a.name, orcid: #a.orcid, #a.email, #a.contact]).join(\"; \").]]\n  [*Abstract.* This paper treats a small question in some detail and gives an answer.]\n  parbreak()";
    let args = "title: [Nets for Two], authors: ((name: \"Nora Falk\", affiliation: \"Lorne College, Norway\", contact: \"Lorne College, Oslo, Norway\", email: \"nora@lorne.edu\", orcid: \"0000-0000-0000-0001\"), (name: \"Ann Bee\", affiliation: \"Tarn Museum, Norway\", contact: \"Tarn Museum, Bergen, Norway\", email: \"bee@tarn.org\", orcid: \"0000-0000-0000-0002\"))";
    let p = paper("en", "title: none, authors: ()", page, args);
    let out = set(&p, "ieee");
    assert!(!out.contains("Contact Information"), "{out}");
    assert!(out.contains("Oslo") && out.contains("Bergen"), "{out}");
    // The same at the foot of the page
    let foot = page
        .replace(
            "#footnote(numbering: _ => \"\")[",
            "#place(bottom, float: true)[#set text(8pt); ",
        )
        .replace(", orcid: #a.orcid", "");
    let out = tex(
        &paper("en", "title: none, authors: ()", &foot, args),
        "acm-sigconf",
    );
    assert!(!out.contains("Contact Information"), "{out}");
    assert!(
        out.contains("city{Oslo}") && out.contains("city{Bergen}"),
        "{out}"
    );
}

#[test]
fn second_abstracts_once() {
    let page = "  align(center)[#text(18pt)[#title] \\ #author]\n  pagebreak()\n  [*ZUSAMMENFASSUNG* \\ #author. _Netze für zwei_. Arbeit. Hochschule Lindach, 2027.\n\n  #abstract-de]\n  pagebreak()\n  [*ABSTRACT* \\ #author. _Nets for Two_. Thesis. Department of Nets, Lindach College, 2027.\n\n  #abstract-en]\n  pagebreak()";
    let args = "title: [Netze für zwei], author: \"Ola Falk\", abstract-de: [Diese Arbeit behandelt eine kleine Frage zu den Netzen im Hafen und gibt eine unerwartete Antwort auf sie.], abstract-en: [This thesis treats a small question about the nets in the harbour and gives an answer that is not the expected one.]";
    let p = paper(
        "de",
        "title: none, author: none, abstract-de: none, abstract-en: none",
        page,
        args,
    );
    for journal in ["ieee", "lncs"] {
        let out = tex(&p, journal);
        assert_eq!(out.matches("treats a small question").count(), 1, "{out}");
        assert_eq!(out.matches("behandelt eine kleine").count(), 1, "{out}");
        assert!(out.contains("Lindach College, 2027"), "{out}");
    }
}

#[test]
fn the_name_of_a_language_over_an_abstract() {
    let page = "  align(center)[#text(18pt)[#title] \\ #author]\n  pagebreak()\n  for (code, text) in abstract { heading(numbering: none, outlined: false)[Abstract - #if code == \"de\" [Deutsch] else [English] -]; text; pagebreak() }";
    let args = "title: [Nets for Two], author: \"Ola Falk\", abstract: (de: [Dies ist eine kurze Zusammenfassung der Arbeit über Netze.\n\nEs ist möglich, mehrere davon zu haben.], en: [This is a short summary of the work on nets.\n\nIt is possible to have several of them.])";
    let out = set(
        &paper("en", "title: none, author: none, abstract: (:)", page, args),
        "ieee",
    );
    for line in [
        "Es ist möglich",
        "It is possible",
        "Dies ist eine",
        "This is a short",
    ] {
        assert_eq!(out.matches(line).count(), 1, "{line}: {out}");
    }
    assert!(
        !out.contains("textbf{Es") && !out.contains("{English}"),
        "{out}"
    );
}

#[test]
fn the_event_by_its_arguments() {
    let page = "  align(center)[#text(16pt)[#title] \\ #author \\ North College]\n  [*Abstract.* This paper treats a small question in some detail and gives an answer.]\n  [Digital Object Identifier 10.4230/Nets.2026.23]\n  place(bottom, float: true)[#text(8pt)[#event-long-title.]]\n  parbreak()";
    let args = "title: [Nets for Two], author: \"Ola Falk\", event-long-title: [9th Conference on Very Small Nets (NETS 2026)], event-short-title: [NETS 2026], event-date: [May 24--27, 2026], event-location: [Lorne, Norway], event-year: \"2026\"";
    let params = "title: none, author: none, event-long-title: none, event-short-title: none, event-date: none, event-location: none, event-year: none";
    let p = paper("en", params, page, args);
    let out = set(&p, "acm-sigconf");
    for part in [
        "9th Conference on Very Small Nets",
        "NETS 2026",
        "Lorne, Norway",
        "May 24",
        "10.4230/Nets.2026.23",
    ] {
        assert!(out.contains(part), "{part}: {out}");
    }
    assert!(!set(&p, "prl").contains("date{May 24"));
}

#[test]
fn a_conference_with_its_town_and_year() {
    let text = format!("#align(center)[#text(16pt)[*Nets for Two*] \\ Ola Falk \\ North College \\ #v(1cm) _Ninth Nordic Conference on Small Nets, Lorne, 2026_]\n\n*Abstract.* This paper treats a small question in some detail and gives an answer.\n\n{TEXT}");
    let out = tex(&whole(&text), "acm-sigconf");
    assert!(
        out.contains("{Ninth Nordic Conference on Small Nets}"),
        "{out}"
    );
}

#[test]
fn a_page_of_drawings_is_no_title_page() {
    let card = |n: usize| {
        format!("box(stroke: 1pt, inset: 4pt, width: 5cm, height: 3.4cm)[#place(top)[#circle(radius: 8pt)[#text(5pt)[Knot {n}a]]] #place(bottom)[#rect[#text(6pt)[Mesh {n}b]]]]")
    };
    let cards: Vec<String> = (0..12).map(card).collect();
    let text = format!(
        "#set page(width: 21.6cm, height: 15cm, margin: 0.4cm)\n#grid(columns: 4, gutter: 4pt, {})\n#pagebreak()\n#set page(width: 21cm, height: 29.7cm, margin: 2.5cm)\n{TEXT}",
        cards.join(", ")
    );
    let out = tex(&whole(&text), "ieee");
    assert!(!out.contains("From the original title page"), "{out}");
}

#[test]
fn a_cover_the_template_fills() {
    let inner = "#let cover(title: none, authors: (), university: none, faculty: none) = {\n  align(center)[#text(14pt)[#university \\ #upper(faculty)] \\ DATORIKAS NODAĻA]\n  v(2cm)\n  align(center)[#text(18pt, upper(title)) \\ #v(5mm) #text(16pt)[BAKALAURA DARBS]]\n  v(1cm)\n  [Autori: #authors.map(a => a.name).join(\", \")]\n  pagebreak()\n}\n";
    let text = format!("{inner}#let tpl(title: none, authors: (), body) = {{\n  cover(title: title, authors: authors, university: \"Lornes Universitāte\", faculty: \"Tīklu fakultāte\")\n  body\n}}\n#set text(lang: \"lv\")\n#show: tpl.with(title: \"Klusas ostas\", authors: ((name: \"Ola Falks\", location: [Lorne, Latvia]), (name: \"Ilze Krasta\", location: [Lorne, Latvia])))\n\n{TEXT}");
    let p = whole(&text);
    assert_eq!(plain(&p.front.title), "Klusas ostas");
    for who in people(&p) {
        assert!(who.contains("Lornes Universitāte"), "{who}");
    }
}

#[test]
fn a_date_in_parts() {
    let page =
        "  align(center)[#text(18pt)[#title] \\ #author \\ #date.day #date.month #date.year]";
    let args = "title: [Nets for Two], author: \"Ola Falk\", date: (year: \"2024\", month: \"May\", day: 7)";
    let p = paper("en", "title: none, author: none, date: none", page, args);
    assert_eq!(plain(&p.front.date), "7 May 2024");
}

#[test]
fn a_second_address_of_one_author() {
    let page = "  align(center)[#text(16pt)[#title] \\ #authors.map(a => a.name).join(\", \") \\ North College \\ #email]\n  [*Abstract.* This paper treats a small question in some detail and gives an answer.]\n  parbreak()";
    let args = "title: [Nets for Two], authors: ((name: \"Nora Falk\"), (name: \"Ann Bee\")), email: [{nora,ann}\\@north.edu, ann\\@nets.com]";
    let p = paper("en", "title: none, authors: (), email: none", page, args);
    let mails: Vec<_> = (p.front.authors.iter()).map(|a| a.email.clone()).collect();
    let [nora, ann] = ["nora@north.edu", "ann@north.edu"].map(|m| Some(m.to_string()));
    assert_eq!(mails, [nora, ann]);
    let note = p.front.authors[1].note.clone().unwrap_or_default();
    assert!(
        plain(&note).contains("ann@nets.com"),
        "{}",
        tex(&p, "elsevier")
    );
}

#[test]
fn a_catalogue_card_is_no_address() {
    let text = format!("#set text(lang: \"pt\")\n#align(center)[NORTH COLLEGE \\ OLA FALK \\ #v(3cm) #text(18pt)[*Nets for Two*] \\ #v(8cm) Lorne, 2024]\n#pagebreak()\n#v(1fr)\n#align(center, box(width: 12cm, stroke: 1pt, inset: 10pt, align(left)[Ola Falk\n\nNets for Two / Ola Falk. -- 2024\n\n42 p.\n\nOrientador: Ann Bee\n\nDissertação (mestrado) -- North College, Centre for Nets, Lorne, 2024.\n\n1. Nets. 2. Ropes. I. Bee, Ann. II. North College, Centre for Nets. III. Title.]))\n#pagebreak()\n*Abstract.* This paper treats a small question in some detail and gives an answer.\n\n{TEXT}");
    let out = set(&whole(&text), "acm-sigconf");
    assert!(!out.contains("42 p.") && !out.contains("III"), "{out}");
    assert_eq!(out.matches("\\affiliation").count(), 1, "{out}");
}

#[test]
fn a_figure_that_the_template_prints() {
    let page = "  align(center)[#text(17pt)[#title] \\ #authors.join(\", \")]\n  block(stroke: 0.5pt, inset: 6pt)[*Highlights* #list(..highlights)]\n  [*Abstract.* #abstract]\n  parbreak()\n  figure(rect(width: 60%)[Mesh #sym.arrow Net], caption: [The work at a glance.])";
    let args = "title: [Nets for Two], authors: (\"Nora Falk\", \"Ann Bee\"), abstract: [This paper treats a small question in some detail and gives an answer.], highlights: ([Nets swell.], [Knots hold.])";
    let params = "title: none, authors: (), abstract: none, highlights: ()";
    for journal in ["ieee", "prl", "elsevier"] {
        let out = tex(&paper("en", params, page, args), journal);
        assert!(out.contains("caption{The work at a glance.}"), "{out}");
    }
}

#[test]
fn where_somebody_is_now_is_no_name() {
    let page = "  align(center)[#text(17pt)[#title] \\ #authors.enumerate().map(((i, a)) => [#a#super[#numbering(\"a\", i + 1)]]).join(\", \")]\n  align(center, text(9pt, affils.enumerate().map(((i, a)) => [#super[#numbering(\"a\", i + 1)] #a]).join(\"; \")))\n  place(bottom, float: true)[#line(length: 3cm) #text(8pt)[#now]]\n  [*Abstract.* This paper treats a small question in some detail and gives an answer.]\n  parbreak()";
    let args = "title: [Nets for Two], authors: (\"Nora Falk\", \"Ann Bee\"), affils: (\"North College, Lorne, Norway\", \"Tarn Museum, Accra, Ghana\"), now: [Present address of Nora Falk: Mesh Labs, Tarn.]";
    let p = paper(
        "en",
        "title: none, authors: (), affils: (), now: none",
        page,
        args,
    );
    assert_eq!(
        people(&p),
        [
            "Nora Falk @ North College, Lorne, Norway",
            "Ann Bee @ Tarn Museum, Accra, Ghana"
        ]
    );
    assert!(set(&p, "ieee").contains("Mesh Labs"));
}

#[test]
fn the_members_of_a_group_in_a_table() {
    let page = "  align(center)[#text(12pt)[#course] \\ #text(18pt)[*#title*] \\ Group #group]\n  table(columns: 2, [*Name*], [*Student number*], ..members.map(m => (m.name, m.number)).flatten())\n  [Instructor: #teacher #h(1fr) Due: 12 May 2026]\n  v(5mm)";
    let args = "title: [Knots under Load], course: [NET 204 Rope Mechanics], group: 7, members: ((name: \"Nora Falk\", number: \"20261\"), (name: \"Ann Bee\", number: \"20262\")), teacher: \"Prof. Ute Brandt\"";
    let p = paper(
        "en",
        "title: none, course: none, group: none, members: (), teacher: none",
        page,
        args,
    );
    assert_eq!(people(&p), ["Nora Falk @ ", "Ann Bee @ "]);
    assert_eq!(plain(&p.front.title), "Knots under Load");
}

#[test]
fn a_cover_in_polish() {
    let page = "  align(center)[#text(14pt)[#uczelnia] \\ #wydzial #v(2cm) #autor \\ nr albumu: 112233 #v(1cm) #text(18pt)[*#tytul*] #v(1cm) Praca magisterska #v(1cm)]\n  align(right)[Praca napisana pod kierunkiem \\ #promotor]\n  v(1fr)\n  align(center)[Lorne, 2026]\n  pagebreak()";
    let args = "tytul: \"Sieci\", autor: \"Nora Falk\", promotor: \"dr hab. Lech Port\", uczelnia: \"Uniwersytet w Lorne\", wydzial: \"Wydział Sieci\"";
    let p = paper(
        "pl",
        "tytul: none, autor: none, promotor: none, uczelnia: none, wydzial: none",
        page,
        args,
    );
    assert_eq!(
        people(&p),
        ["Nora Falk @ Wydział Sieci, Uniwersytet w Lorne"]
    );
    assert_eq!(plain(&p.front.title), "Sieci");
    assert!(p.front.subtitle.is_empty());
}

#[test]
fn a_shared_note_is_written_alike() {
    let page = "  align(center)[#text(17pt)[#title] \\ Nora Falk#super[1,†,\\*], Ann Bee#super[1,†] \\ #super[1]North College, Lorne]\n  [†These authors contributed equally to this work. \\ \\*Corresponding author: nora\\@north.edu]\n\n  [*Abstract.* This paper treats a small question in some detail and gives an answer.]\n  parbreak()";
    let out = tex(
        &paper("en", "title: none", page, "title: [Nets for Two]"),
        "prl",
    );
    let notes: Vec<&str> = out
        .lines()
        .filter(|l| l.contains("contributed equally"))
        .collect();
    assert!(notes.len() == 2 && notes[0] == notes[1], "{out}");
}

#[test]
fn an_adviser_has_an_address_of_his_own() {
    let page = "  align(center)[#text(17pt)[#title] \\ #v(1cm) By \\ #authors.map(a => [#a.name \\ #a.email]).join([\\ ]) \\ #v(1cm) Advised by \\ #advisers.map(a => [#a.name \\ #a.email]).join([\\ ])]\n  pagebreak()";
    let args = "title: [Nets for Two], authors: ((name: \"Jane Falk\", email: \"jafa@north.edu\"), (name: \"Ann Bee\", email: \"anbe@north.edu\")), advisers: ((name: \"Prof. John Falk\", email: \"jfalk@north.edu\"),)";
    let p = paper("en", "title: none, authors: (), advisers: ()", page, args);
    assert!(!set(&p, "ieee").contains("jfalk"), "{}", set(&p, "ieee"));
    assert_eq!(p.front.authors[0].email.as_deref(), Some("jafa@north.edu"));
}

#[test]
fn a_kind_of_thesis_is_no_subtitle() {
    let page = "  align(center)[#text(17pt)[#title] \\ #text(13pt)[#subtitle] \\ #author]\n  pagebreak()\n  [I hereby certify that I have written this work myself and used no other sources than those named. I agree that this electronic version is being checked for copied passages.]\n  pagebreak()";
    let args = "title: [Tiché sítě], subtitle: [Bakalářská práce], author: \"Nora Falk\"";
    let p = paper(
        "cs",
        "title: none, subtitle: none, author: none",
        page,
        args,
    );
    let out = set(&p, "ieee");
    assert!(
        !out.contains("Bakalářská") && !out.contains("I agree"),
        "{out}"
    );
}

#[test]
fn the_school_at_the_head_of_a_cover() {
    let page = "  align(center)[#text(14pt)[*UNIVERSITÀ DEGLI STUDI DI LORNE*]\n\n  CORSO DI STUDIO IN NAUTICA - F004\n  #v(2cm)\n  #text(18pt)[*#titolo*]]\n  v(2cm)\n  [Relatore: Prof. #relatore]\n  align(right)[Tesi di Laurea di: \\ #autore - 747]\n  [Azienda ospitante: Reti spa]\n  pagebreak()";
    let args = "titolo: \"Le reti della sera\", autore: \"Livia Falco\", relatore: \"Primo Bello\"";
    let p = paper(
        "it",
        "titolo: none, autore: none, relatore: none",
        page,
        args,
    );
    let who = people(&p);
    assert!(
        who[0].starts_with("Livia Falco @") && who[0].to_uppercase().contains("UNIVERSITÀ"),
        "{who:?}"
    );
}

#[test]
fn a_date_as_the_cover_writes_it() {
    for (line, date) in [
        (
            "Abgabedatum: #datum.display(\"[day padding:none].[month padding:none].[year]\")",
            "{3.9.2026}",
        ),
        (
            "Lorne, den #datum.display(\"[day].[month].[year]\")",
            "{03.09.2026}",
        ),
        ("#datum.display(\"[month].[year]\")", "{09.2026}"),
    ] {
        let page = format!("  align(center)[Hausarbeit \\ #v(2cm) #text(18pt)[#titel] \\ #v(2cm) #autor \\ #v(2cm) {line}]\n  pagebreak()");
        let args = "titel: [Netze am Abend], autor: \"Nora Falk\", datum: datetime(year: 2026, month: 9, day: 3)";
        let p = paper("de", "titel: none, autor: none, datum: none", &page, args);
        let out = set(&p, "prl");
        assert!(out.contains(&format!("\\date{date}")), "{out}");
        assert!(
            !tex(&p, "ieee").contains("September"),
            "{}",
            tex(&p, "ieee")
        );
    }
}

/// An author or a title of signs alone has no words to look for.
#[test]
fn names_and_titles_of_signs() {
    let text = "#set document(title: \"A whole title of many words\")\n";
    for (title, author) in [
        ("[Nets for Two]", "*** † ‡"),
        ("[Nets for Two]", "† ‡ §"),
        ("[Nets for Two]", "A. † ‡"),
        ("[† ‡]", "Nora Falk"),
        ("[—]", "— — —"),
        ("[May]", "2026"),
    ] {
        for journal in ["ieee", "acm-sigconf", "prl", "elsevier", "lncs"] {
            let page = "  align(center)[#text(17pt)[A whole title of many words] \\ #title \\ #authors.join([, ])]\n  parbreak()";
            let args = format!("title: {title}, authors: (\"{author}\", \"Ann Bee\")");
            let p = whole(&format!(
                "{text}#let tpl(title: none, authors: (), body) = {{\n{page}\n  body\n}}\n#show: tpl.with({args})\n\n{TEXT}"
            ));
            tex(&p, journal);
        }
    }
}

#[test]
fn the_university_of_a_thesis_line_is_no_place() {
    let p = whole(&format!("#text(14pt)[Chapter 4] \\\n#text(26pt)[*Nets for Two*] \\\n#text(10pt)[Nora Falk \\ PhD thesis in Nautical Law, University of Lorne \\ Supervisors: Prof. Cid Dee and Dr. Eve Fox]\n\n*Abstract.* This paper treats a small question in some detail and gives an answer.\n\n{TEXT}"));
    assert_eq!(people(&p), ["Nora Falk @ "]);
}

#[test]
fn a_short_title_of_a_meeting_has_both_its_names() {
    let page = "  align(center)[#text(17pt)[#title] \\ #author]\n  parbreak()\n  place(bottom, text(7pt)[#event-short-title. Article No. 17])";
    let args = "title: [Nets for Two], author: \"Nora Falk\", event-short-title: [Workshop on Small Nets (WSN 2026)]";
    let p = paper(
        "en",
        "title: none, author: none, event-short-title: none",
        page,
        args,
    );
    let out = tex(&p, "acm-sigconf");
    assert!(
        out.contains("\\acmConference[WSN 2026]{Workshop on Small Nets}")
            && out.contains("\\acmYear{2026}"),
        "{out}"
    );
}
