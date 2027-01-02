//! What title pages call things, in English, German, French, Spanish and a
//! few neighbours; and how names, dates, affiliations and addresses look.

use std::cell::RefCell;
use std::collections::HashMap;

use super::text::{squeeze, tokens};
use crate::ir::{Affiliation, HistoryDate, Stage};

/// Role of a template argument or of a run-in heading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Title,
    Subtitle,
    Authors,
    Affiliations,
    Abstract,
    Keywords,
    Date,
    Email,
    Orcid,
    Url,
    Corresponding,
    Equal,
    Thanks,
    Note,
}

const ROLES: &[(Role, &[&str])] = &[
    (
        Role::Title,
        &[
            "title",
            "titel",
            "titre",
            "titulo",
            "título",
            "titolo",
            "papertitle",
            "doctitle",
            "maintitle",
            "fulltitle",
            "documenttitle",
            "thetitle",
        ],
    ),
    (
        Role::Subtitle,
        &[
            "subtitle",
            "untertitel",
            "soustitre",
            "subtitulo",
            "subtítulo",
            "sottotitolo",
        ],
    ),
    (
        Role::Authors,
        &[
            "author",
            "authors",
            "autor",
            "autoren",
            "autorin",
            "autorinnen",
            "auteur",
            "auteurs",
            "autrice",
            "autrices",
            "autores",
            "autora",
            "autoras",
            "verfasser",
            "byline",
            "names",
            "authorlist",
            "authorinfo",
            "writers",
            "autori",
            "autore",
            "contributors",
            "candidate",
            "student",
            "students",
            "members",
            "teammembers",
            "groupmembers",
            "autorzy",
            "szerzo",
            "szerző",
            "szerzők",
            "författare",
            "forfatter",
            "forfattere",
            "yazar",
            "yazarlar",
            "tekijä",
            "tekijät",
        ],
    ),
    (
        Role::Affiliations,
        &[
            "affiliation",
            "affiliations",
            "affil",
            "affils",
            "affl",
            "affls",
            "aff",
            "affs",
            "institution",
            "institutions",
            "institute",
            "institutes",
            "institut",
            "inst",
            "insts",
            "organization",
            "organizations",
            "organisation",
            "organisations",
            "org",
            "orgs",
            "university",
            "universities",
            "universität",
            "université",
            "universidad",
            "school",
            "company",
            "affiliationen",
            "zugehörigkeit",
            "einrichtung",
            "einrichtungen",
            "afiliacion",
            "afiliación",
            "afiliaciones",
            "institucion",
            "institución",
            "instituciones",
            "laboratoire",
            "addresses",
            "adresses",
            "affiliated",
            "employer",
            "uczelnia",
            "uniwersytet",
            "ateneo",
            "università",
            "universidade",
            "universiteit",
            "universitet",
            "univerzita",
            "yliopisto",
            "egyetem",
            "üniversite",
            "hochschule",
            "hogeschool",
        ],
    ),
    (
        Role::Abstract,
        &[
            "abstract",
            "abstracts",
            "summary",
            "zusammenfassung",
            "kurzfassung",
            "kurzzusammenfassung",
            "abriss",
            "résumé",
            "resume",
            "resumen",
            "abstrakt",
            "synopsis",
            "sommaire",
            "resumo",
            "riassunto",
            "sommario",
            "überblick",
            "abstracttext",
            "paperabstract",
        ],
    ),
    (
        Role::Keywords,
        &[
            "keyword",
            "keywords",
            "indexterms",
            "keywordsandphrases",
            "keyphrases",
            "keyterms",
            "schlagwörter",
            "schlagworte",
            "schlüsselwörter",
            "schlüsselworte",
            "stichwörter",
            "stichworte",
            "stichwort",
            "motsclés",
            "motsclefs",
            "motscles",
            "palabrasclave",
            "palabras",
            "klicovaslova",
            "klíčováslova",
            "nyckelord",
            "nøkkelord",
            "trefwoorden",
            "slowakluczowe",
            "słowakluczowe",
            "palabrasclaves",
            "palavraschave",
            "parolechiave",
            "descriptors",
            "kw",
            "kwd",
            "kwds",
        ],
    ),
    (
        Role::Date,
        &[
            "date",
            "datum",
            "fecha",
            "submitted",
            "publicationdate",
            "pubdate",
            "dated",
        ],
    ),
    (
        Role::Email,
        &[
            "email",
            "emails",
            "mail",
            "emailaddress",
            "mailaddress",
            "courriel",
            "correo",
            "correoelectronico",
            "correoelectrónico",
            "contact",
            "epost",
            "mails",
            "emailaddresses",
            "adressemail",
            "adresseélectronique",
        ],
    ),
    (
        Role::Orcid,
        &["orcid", "orcids", "orcidid", "oicd", "orchid"],
    ),
    (
        Role::Url,
        &[
            "url", "homepage", "website", "web", "webpage", "link", "site",
        ],
    ),
    (
        Role::Corresponding,
        &[
            "corresponding",
            "correspondingauthor",
            "correspondingauthors",
            "correspondence",
            "iscorresponding",
            "corr",
            "corres",
            "corresp",
            "correspondant",
            "autrecorrespondant",
            "auteurcorrespondant",
            "autricecorrespondante",
            "correspondenceto",
            "correspondingauthoremail",
            "korrespondenz",
            "korrespondenzautor",
            "korrespondenzautorin",
            "korrespondierend",
            "authorforcorr",
            "authorforcorrespondence",
            "corrauthor",
            "correspondingemail",
            "autordecorrespondencia",
            "autoradecorrespondencia",
            "correspondencia",
            "correspondance",
        ],
    ),
    (
        Role::Equal,
        &[
            "equal",
            "equalcontribution",
            "equalcontributor",
            "equalcontrib",
            "equallycontributed",
            "cofirst",
            "cofirstauthor",
            "firstauthor",
            "sharedfirst",
            "contributedequally",
        ],
    ),
    (
        Role::Thanks,
        &[
            "thanks",
            "funding",
            "grant",
            "grants",
            "support",
            "supportedby",
            "fundingsource",
            "acknowledgement",
            "acknowledgements",
            "acknowledgment",
            "acknowledgments",
            "danksagung",
            "förderung",
            "finanzierung",
            "remerciements",
            "financement",
            "agradecimientos",
            "financiación",
            "financiacion",
            "titlenote",
            "titlefootnote",
            "credits",
            "disclaimer",
        ],
    ),
    (
        Role::Note,
        &[
            "related",
            "relatedversion",
            "relatedversions",
            "fullversion",
            "note",
            "notes",
            "footnote",
            "authornote",
            "remark",
            "annotation",
            "anmerkung",
        ],
    ),
];

/// Parts of argument names for those who helped or judged: they wrote nothing,
/// and where they work is not where the authors do.
const HELPERS: &[&str] = &[
    "supervis",
    "advis",
    "betreu",
    "prüfer",
    "pruefer",
    "examin",
    "gutacht",
    "review",
    "refere",
    "korrefer",
    "relator",
    "correlator",
    "tutor",
    "mentor",
    "encadr",
    "directeur",
    "directrice",
    "director",
    "orienta",
    "coorient",
    "jury",
    "committee",
    "dozent",
    "lecturer",
    "instructor",
    "professor",
    "promotor",
    "opponent",
    "handledare",
    "veileder",
    "vejleder",
    "begeleider",
    "danışman",
    "danisman",
    "promoter",
    "teacher",
    "docente",
    "profesor",
    "vedouc",
    "školitel",
    "opiekun",
    "recenzent",
    "рецензент",
    "руководитель",
];

/// `supervisor-company`, `second-examiner`
pub fn is_helper(name: &str) -> bool {
    let name = name.to_lowercase();
    HELPERS.iter().any(|h| name.contains(h))
}

/// The role that a template argument plays, by its name.
pub fn role(name: &str) -> Option<Role> {
    // Asked for every argument of every call in the paper, drawings included.
    thread_local! {
        static KNOWN: RefCell<HashMap<String, Option<Role>>> = RefCell::default();
    }
    if let Some(role) = KNOWN.with_borrow(|known| known.get(name).copied()) {
        return role;
    }
    let role = role_of(name);
    KNOWN.with_borrow_mut(|known| {
        // Names may come from data: no end of them.
        if known.len() > 10_000 {
            known.clear();
        }
        known.insert(name.to_string(), role);
    });
    role
}

fn role_of(name: &str) -> Option<Role> {
    if is_helper(name) {
        return None;
    }
    let key: String = name
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    let direct = |key: &str| {
        ROLES
            .iter()
            .find(|(_, words)| words.iter().any(|w| *w == key || is_plain_for(w, key)))
            .map(|(role, _)| *role)
    };
    let name = base_name(name);
    direct(&key).or_else(|| {
        // `student-name`, `university-name`
        let named = name.to_lowercase();
        if let Some(who) = named.strip_suffix("-name").or(named.strip_suffix("_name")) {
            return direct(who).filter(|r| matches!(r, Role::Authors | Role::Affiliations));
        }
        // `paper-authors`, `abstract-content`, `title_en`.
        let parts: Vec<&str> = name
            .split(['-', '_'])
            .filter(|p| p.chars().count() > 2)
            .collect();
        if parts.is_empty() || parts.iter().any(|p| CHROME.contains(p)) {
            return None;
        }
        // `company-department`, `university-logo`: not the house itself.
        let other = |p: &&str| PARTS_OF_HOUSE.contains(&p.to_lowercase().as_str());
        if parts.iter().any(other) {
            return None;
        }
        let mut roles = parts.iter().filter_map(|p| direct(&p.to_lowercase()));
        match (roles.next(), roles.next()) {
            (Some(role), None) => Some(role),
            // `authors-affiliation`, `author-email`
            (Some(Role::Authors), Some(role @ (Role::Affiliations | Role::Email))) => Some(role),
            // `kivonat: […]`, in the language of the paper
            _ => match lead(&parts.join(" ")) {
                Some(Lead::Abstract) => Some(Role::Abstract),
                // `tags: (…)` is often for a catalogue only, and not printed.
                Some(Lead::Keywords) if !["tags", "topics", "subjects"].contains(&key.as_str()) => {
                    Some(Role::Keywords)
                }
                _ => None,
            },
        }
    })
}

/// `schluesselwoerter`, `resume`: names of arguments are often typed without
/// the signs over the letters.
fn is_plain_for(word: &str, key: &str) -> bool {
    if word.is_ascii() || !key.is_ascii() {
        return false;
    }
    let german = word
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss");
    german == key || super::text::fold(word) == key
}

const LANGUAGES: &[&str] = &[
    "en",
    "de",
    "fr",
    "es",
    "it",
    "pt",
    "ru",
    "zh",
    "cn",
    "ja",
    "jp",
    "nl",
    "pl",
    "cz",
    "cs",
    "ko",
    "kr",
    "sv",
    "tr",
    "uk",
    "ca",
    "el",
    "hu",
    "ro",
    "sk",
    "lv",
    "lt",
    "eng",
    "ger",
    "deu",
    "fra",
    "spa",
    "ita",
    "por",
    "english",
    "german",
    "french",
    "spanish",
    "anglais",
    "ingles",
    "inglés",
    "deutsch",
    "englisch",
    "translated",
    "translation",
    "alt",
    "other",
    "second",
    "foreign",
];

/// Whether the keys of a record are languages: `(zh: …, en: …)`.
pub fn is_language(key: &str) -> bool {
    LANGUAGES.contains(&key.to_lowercase().as_str())
}

/// The name of an argument without its language, as in `title-en` or
/// `foreign-title`.
fn base_name(name: &str) -> &str {
    if let Some((base, _)) = name.rsplit_once(['-', '_']).filter(|(_, l)| is_language(l)) {
        return base;
    }
    match name.split_once(['-', '_']) {
        Some((first, base)) if is_language(first) => base,
        _ => name,
    }
}

/// Whether an argument gives a text in a second language.
pub fn is_translation(name: &str) -> bool {
    base_name(name) != name
}

/// The run-in heading for an abstract given by an argument of this name.
pub fn abstract_word(name: &str) -> String {
    let base = base_name(name).to_lowercase();
    let word = base.split(['-', '_']).next().unwrap_or("abstract");
    let mut chars = word.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string());
    format!("{}{}.", first.unwrap_or_default(), chars.as_str())
}

/// Parts of argument names that say it is about looks, not content.
const CHROME: &[&str] = &[
    "short",
    "running",
    "size",
    "font",
    "style",
    "color",
    "colour",
    "header",
    "footer",
    "show",
    "format",
    "width",
    "align",
    "alignment",
    "separator",
    "sep",
    "supplement",
    "page",
    "head",
    "spacing",
    "columns",
    "position",
    "fill",
    "weight",
    "prefix",
    "label",
    "heading",
    "name",
];

const PARTS_OF_HOUSE: &[&str] = &[
    "logo",
    "image",
    "picture",
    "department",
    "dept",
    "faculty",
    "location",
    "city",
    "town",
    "place",
    "ort",
    "address",
    "street",
    "country",
    "url",
    "link",
    "website",
    "signature",
    "count",
    "number",
    "numbers",
    "type",
    "degree",
];

/// What a run-in heading on the title page announces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lead {
    Abstract,
    Keywords,
    Thanks,
    /// Known to stand on title pages, but no journal field of its own here:
    /// JEL, MSC, PACS, CCS, highlights, data statements.
    Other,
}

const LEADS: &[(Lead, &[&str])] = &[
    (
        Lead::Abstract,
        &[
            "abstract",
            "kivonat",
            "absztrakt",
            "összefoglaló",
            "sammandrag",
            "samandrag",
            "extracto",
            "sunto",
            "compendio",
            "útdráttur",
            "súhrn",
            "anotace",
            "anotácia",
            "zhrnutie",
            "apstrakt",
            "rezime",
            "абстракт",
            "σύνοψη",
            "uittreksel",
            "lühikokkuvõte",
            "resüme",
            "crynodeb",
            "achoimre",
            "opsomming",
            "përmbledhje",
            "xülasə",
            "résumée",
            "yhteenveto",
            "ամփոփում",
            "აბსტრაქტი",
            "summary",
            "zusammenfassung",
            "kurzfassung",
            "kurzzusammenfassung",
            "résumé",
            "resume",
            "resumen",
            "abstrakt",
            "synopsis",
            "sommaire",
            "resumo",
            "riassunto",
            "sommario",
            "extended abstract",
            "аннотация",
            "tóm tắt",
            "摘要",
            "περίληψη",
            "streszczenie",
            "samenvatting",
            "sammanfattning",
            "sammendrag",
            "resumé",
            "tóm tắt",
            "özet",
            "souhrn",
            "összefoglalás",
            "rezumat",
            "реферат",
            "анотація",
            "概要",
            "要旨",
            "executive summary",
            "öz",
            "resum",
            "tiivistelmä",
            "sažetak",
            "povzetek",
            "abstrakti",
            "초록",
            "요약",
            "ملخص",
            "abstrak",
            "ringkasan",
            "kokkuvõte",
            "kopsavilkums",
            "santrauka",
            "内容提要",
            "kurzbeschreibung",
            "tl;dr",
            "الملخص",
            "المستخلص",
            "الخلاصة",
            "چکیده",
            "تقدیر",
            "תקציר",
            "सारांश",
            "सार",
            "บทคัดย่อ",
            "국문초록",
            "국문 초록",
            "要約",
            "抄録",
            "あらまし",
            "中文摘要",
            "提要",
            "резюме",
            "апстракт",
            "сажетак",
            "аңдатпа",
            "laburpena",
            "izvleček",
            "ágrip",
            "anotācija",
            "anotacija",
            "abstract/summary",
            "summary/abstract",
            "in summary",
            "초록",
        ],
    ),
    (
        Lead::Keywords,
        &[
            "keywords",
            "tárgyszavak",
            "cuvinte-cheie",
            "sökord",
            "stikord",
            "sleutelwoorden",
            "olulised sõnad",
            "açar sözlər",
            "hitz gakoak",
            "allweddeiriau",
            "voces clave",
            "términos clave",
            "termos-chave",
            "unitermos",
            "descritores",
            "zoektermen",
            "trefwoord",
            "клучни зборови",
            "բանալի բառեր",
            "words to search for",
            "search words",
            "some key words",
            "keywords and topics",
            "additional key words and phrases",
            "additional keywords and phrases",
            "additional keywords",
            "additional key words",
            "mots clé",
            "mots clef",
            "mots-clef",
            "palavras chave",
            "schlüsselbegriffe",
            "ključne riječi",
            "ključne reči",
            "ključne besede",
            "ключови думи",
            "nøgleord",
            "emneord",
            "asiasanat",
            "märksõnad",
            "atslēgvārdi",
            "raktiniai žodžiai",
            "kata kunci",
            "paraules clau",
            "الكلمات المفتاحية",
            "מילות מפתח",
            "key words",
            "keyword",
            "key-words",
            "index terms",
            "index words",
            "index-terms",
            "subject headings",
            "keywords and phrases",
            "key words and phrases",
            "schlagwörter",
            "schlagworte",
            "schlüsselwörter",
            "schlüsselworte",
            "stichwörter",
            "stichworte",
            "mots-clés",
            "mots clés",
            "mots-clefs",
            "mots clefs",
            "palabras clave",
            "palabras claves",
            "palabras-clave",
            "palavras-chave",
            "parole chiave",
            "keyphrases",
            "key terms",
            "ключевые слова",
            "từ khóa",
            "từ khoá",
            "关键词",
            "topics",
            "tags",
            "subjects",
            "subject terms",
            "descriptors",
            "descriptores",
            "descripteurs",
            "keywords/topics",
            "trefwoorden",
            "nøkkelord",
            "nyckelord",
            "avainsanat",
            "słowa kluczowe",
            "klíčová slova",
            "kulcsszavak",
            "cuvinte cheie",
            "từ khóa",
            "từ khoá",
            "anahtar kelimeler",
            "anahtar sözcükler",
            "ключові слова",
            "キーワード",
            "키워드",
            "λέξεις-κλειδιά",
            "λέξεις κλειδιά",
            "كلمات مفتاحية",
            "الكلمات الدالة",
            "کلیدواژه‌ها",
            "کلیدواژه",
            "کلمات کلیدی",
            "واژگان کلیدی",
            "मुख्य शब्द",
            "कुंजी शब्द",
            "คำสำคัญ",
            "주제어",
            "핵심어",
            "핵심 단어",
            "핵심단어",
            "색인어",
            "중심어",
            "關鍵詞",
            "關鍵字",
            "关键字",
            "索引語",
            "кључне речи",
            "түйін сөздер",
            "kľúčové slová",
            "gako-hitzak",
            "palabras chave",
            "lykilorð",
            "fjalë kyçe",
            "search terms",
            "palavras-chaves",
            "termini chiave",
        ],
    ),
    (
        Lead::Thanks,
        &[
            "funding",
            "基金项目",
            "基金",
            "acknowledgements",
            "acknowledgments",
            "acknowledgement",
            "acknowledgment",
            "funding information",
            "financial support",
            "danksagung",
            "förderung",
            "finanzierung",
            "remerciements",
            "financement",
            "agradecimientos",
            "financiación",
        ],
    ),
    (
        Lead::Other,
        &[
            "jel codes",
            "jel code",
            "jel",
            "jel classification",
            "jel classifications",
            "mathematics subject classification",
            "subject classification",
            "msc",
            "msc codes",
            "ams subject classification",
            "ams classification",
            "ams subject classifications",
            "classification mathématique",
            "classification",
            "pacs",
            "pacs numbers",
            "ccs concepts",
            "acm subject classification",
            "categories and subject descriptors",
            "general terms",
            "highlights",
            "key points",
            "key findings",
            "at a glance",
            "points clés",
            "points-clés",
            "puntos clave",
            "pontos-chave",
            "pontos chave",
            "punti chiave",
            "kernpunkte",
            "kernaussagen",
            "das wichtigste in kürze",
            "ключевые моменты",
            "acm reference format",
            "data availability",
            "significance statement",
            "significance",
            "graphical abstract",
            "plain language summary",
            "conflict of interest",
            "conflicts of interest",
            "competing interests",
            "declaration of conflicting interests",
            "declaration of competing interests",
            "declaration of competing interest",
            "declaration of interests",
            "declaration of interest",
            "disclosure",
            "disclosures",
            "disclosure statement",
            "ethics statement",
            "ethics approval",
            "data availability statement",
            "data and code availability",
            "code availability",
            "article history",
            "statement of significance",
            "key points",
            "trial registration",
            "nomenclature",
            "in brief",
            "in plain words",
            "in plain english",
            "in plain language",
            "in simple words",
            "in kürze",
            "en bref",
            "en breve",
            "in breve",
            "subject areas",
            "subject area",
            "highlights and implications",
            "practical implications",
            "what this paper adds",
            "what is already known",
            "lay summary",
            "plain-language summary",
            "non-technical summary",
            "nontechnical summary",
            "plain english summary",
            "author summary",
            "editor's summary",
            "impact statement",
            "teaser",
            "one-sentence summary",
            "author contributions",
            "abbreviations",
            "udc",
            "удк",
            "ibn",
            "ddc",
            "table of contents",
            "contents",
        ],
    ),
];

/// The parts of a structured abstract.
const PARTS: &[&str] = &[
    "data sources",
    "data source",
    "study selection",
    "data extraction",
    "data synthesis",
    "eligibility criteria",
    "main results",
    "motivation",
    "background",
    "background and aims",
    "background and objective",
    "background and objectives",
    "context",
    "importance",
    "introduction",
    "rationale",
    "purpose",
    "aim",
    "aims",
    "aims and objectives",
    "objective",
    "objectives",
    "question",
    "design",
    "study design",
    "design, setting, and participants",
    "setting",
    "settings",
    "participants",
    "patients",
    "subjects",
    "sample",
    "methods",
    "method",
    "materials and methods",
    "patients and methods",
    "methodology",
    "approach",
    "exposure",
    "exposures",
    "intervention",
    "interventions",
    "main outcome",
    "main outcomes",
    "main outcome measures",
    "main outcomes and measures",
    "measurements",
    "outcomes",
    "results",
    "findings",
    "main results",
    "conclusion",
    "conclusions",
    "conclusions and relevance",
    "interpretation",
    "discussion",
    "implications",
    "limitations",
    "significance",
    "registration",
    "trial registration",
    "funding",
    "hintergrund",
    "fragestellung",
    "ziel",
    "ziele",
    "methode",
    "methoden",
    "methodik",
    "ergebnisse",
    "resultate",
    "schlussfolgerung",
    "schlussfolgerungen",
    "fazit",
    "contexte",
    "objectif",
    "objectifs",
    "méthode",
    "méthodes",
    "résultats",
    "antecedentes",
    "introducción",
    "objetivo",
    "objetivos",
    "método",
    "métodos",
    "resultados",
    "conclusión",
    "conclusiones",
    "contexto",
    "introdução",
    "conclusão",
    "conclusões",
    "obiettivi",
    "obiettivo",
    "metodi",
    "risultati",
    "conclusioni",
    "цель",
    "методы",
    "результаты",
    "выводы",
];

/// Whether some words open a part of a structured abstract.
pub fn is_part(text: &str) -> bool {
    let text = squeeze(text).to_lowercase();
    let text = text.trim_matches(|c: char| !c.is_alphanumeric());
    PARTS.contains(&text) || text.split(" and ").all(|p| PARTS.contains(&p))
}

/// Classification codes, which journals print in a field of their own.
pub fn is_codes(text: &str) -> bool {
    let words = tokens(text);
    let start = words.iter().skip_while(|w| w.parse::<u32>().is_ok());
    let start: Vec<&str> = start.take(8).map(String::as_str).collect();
    match start.as_slice() {
        // `MSc student, Orchard University`
        ["msc", next, ..]
            if !next.contains(|c: char| c.is_ascii_digit())
                && !["primary", "secondary", "code", "codes", "numbers"].contains(next)
                && !next.starts_with("class") =>
        {
            false
        }
        [first, ..] if ["jel", "msc", "pacs", "udc", "удк", "ccs"].contains(first) => true,
        ["acm", next, ..] if ["subject", "ccs"].contains(next) => true,
        ["general", "terms", ..] | ["categories", "and", "subject", ..] => true,
        words => words.iter().take(4).any(|w| w.starts_with("classif")),
    }
}

/// The small print of the ACM and others at the foot of the first page.
pub fn is_permission(text: &str) -> bool {
    let words = tokens(text);
    let line = words.iter().take(9).cloned().collect::<Vec<_>>().join(" ");
    line.starts_with("permission to make digital or hard copies")
        || line.starts_with("permission to copy")
        || words.len() <= 25
            && text.trim_start().starts_with('©')
            && (line.contains("copyright held by") || text.contains("reserved"))
}

/// Whether ACM's class prints such words itself: `© 2026 The Lamp Trust.` names
/// another holder than its own.
pub fn is_acm_text(text: &str) -> bool {
    is_permission(text) && (!text.trim_start().starts_with('©') || text.contains("owner/author"))
}

/// Whether some text tells who may do what with the paper.
pub fn is_licence(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains('©')
        || [
            "copyright",
            "all rights reserved",
            "open access",
            "creative commons",
            "cc by",
            "cc-by",
            "permission to make",
            "licensed under",
            "lizenz",
            "licencia",
            "licence",
            "license",
        ]
        .iter()
        .any(|w| lower.contains(w))
}

/// Whether some text thanks somebody or says who paid.
pub fn says_thanks(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "supported by",
        "supported in part",
        "funded by",
        "funding",
        "financed by",
        "sponsored by",
        "financial support",
        "financially supported",
        "support from",
        "support of the",
        "mit unterstützung",
        "förderung durch",
        "soutien de",
        "soutien financier",
        "financement par",
        "apoyo de",
        "apoio d",
        "financiación",
        "sostegno d",
        "grant",
        "thank",
        "grateful",
        "gratitude",
        "acknowledge",
        "gefördert",
        "unterstützt",
        "finanziert",
        "danken",
        "dankt",
        "ich danke",
        "ringrazi",
        "finanziato",
        "agraïm",
        "dziękuj",
        "děkuj",
        "teşekkür",
        "感谢",
        "感謝",
        "financé",
        "remerci",
        "soutenu",
        "financiad",
        "agradec",
        "agradeç",
        "podzięk",
        "kiitäm",
        "kiitos",
        "kiitok",
        "mulțum",
        "mulţum",
        "takker",
        "tackar",
        "takkar",
        "þökkum",
        "köszön",
        "bedankt",
        "zahvalj",
        "täname",
        "dėkoj",
        "pateicamies",
        "ευχαριστ",
        "вдячн",
        "дякуємо",
        "eskertzen",
        "dedicated to",
        "in memory of",
        "gesteund door",
        "ondersteund door",
        "met steun van",
        "mogelijk gemaakt door",
        "gefinancierd",
        "gesubsidieerd",
        "støttet af",
        "støttet av",
        "støtte fra",
        "finansieret af",
        "finansiert av",
        "finansierats av",
        "finansierad",
        "stöttats av",
        "med stöd av",
        "med støtte",
        "støttes af",
        "tukema",
        "rahoitta",
        "rahoituks",
        "sfinansowan",
        "finansowan",
        "wsparci",
        "dofinansowan",
        "podpořen",
        "podpory",
        "financován",
        "finanční podpor",
        "támogat",
        "finanțat",
        "sprijinul",
        "podržan",
        "financiran",
        "podpora ",
        "podprl",
        "desteklen",
        "desteğiyle",
        "finançat",
        "amb el suport",
        "apoiado",
        "com o apoio",
        "con el apoyo",
        "con il sostegno",
        "avec le soutien",
        "avec l’appui",
        "χρηματοδοτ",
        "υποστηρ",
        "фінансу",
        "за підтримки",
        "финансир",
        "поддержк",
        "styrkt af",
        "toetatud",
        "rahasta",
        "finansuo",
        "finansē",
        "atbalst",
        "được tài trợ",
        "cảm ơn",
        "didanai",
        "terima kasih",
        "gewidmet",
        "dédié",
        "dedicado",
        "dedicada",
        "to the memory of",
        "посвящается",
        "à la mémoire",
        "при поддержке",
        "благодар",
        "declarations of interest",
        "conflict of interest",
        "competing interest",
        "conflicting interest",
    ]
    .iter()
    .any(|w| lower.contains(w))
}

/// `plain-summary`, `lay_abstract`: not the abstract, but one more text.
pub fn is_plain_summary(name: &str) -> bool {
    let words = tokens(&name.replace(['-', '_'], " "));
    words
        .iter()
        .any(|w| ["plain", "lay", "popular", "graphical"].contains(&w.as_str()))
}

/// Recognises a run-in heading, given without its closing mark.
pub fn lead(text: &str) -> Option<Lead> {
    // `Λέξεις-κλειδιά / Keywords`
    let mut both = text.split(" / ").map(one_lead);
    let first = both.next().flatten()?;
    both.all(|l| l == Some(first)).then_some(first)
}

fn one_lead(text: &str) -> Option<Lead> {
    let mut text = squeeze(text).to_lowercase();
    text.truncate(text.trim_end_matches([':', '：', '.', ' ']).len());
    // `K E Y W O R D S`, `摘 要`
    if text.split(' ').count() > 1 && text.split(' ').all(|w| w.chars().count() == 1) {
        text.retain(|c| c != ' ');
    }
    let text = text.trim_matches(|c: char| !c.is_alphanumeric());
    // `Abstract (Lamps in the fog). We show …` is more than a word.
    let whole = text.trim_end_matches(')').split_once(" (");
    if whole.is_some_and(|(_, inside)| inside.contains([')', '.', ':', ';'])) {
        return None;
    }
    // `2020 Mathematics Subject Classification`, `Keywords (English)`.
    let text = text
        .trim_start_matches(|c: char| c.is_ascii_digit() || c.is_whitespace())
        .split(" (")
        .next()
        .unwrap_or_default()
        .trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
    LEADS
        .iter()
        .find(|(_, words)| words.contains(&text))
        .map(|(lead, _)| *lead)
}

/// Splits a line that starts with a known lead word followed by a mark:
/// `Abstract. We show`, `Keywords: a, b`, `Index Terms—x`.
/// Returns the lead and the byte length of the word with its mark.
pub fn lead_prefix(line: &str) -> Option<(Lead, usize)> {
    // Alone on a line it would be a section.
    let words = [
        "Übersicht",
        "Überblick",
        "Overview",
        "Oversigt",
        "Översikt",
        "Oversikt",
    ];
    if let Some(rest) = words.iter().find_map(|w| line.strip_prefix(w)) {
        let mark = rest.len() - rest.trim_start_matches([':', '.', ' ']).len();
        if mark > 1 {
            return Some((Lead::Abstract, line.len() - rest.len() + mark));
        }
    }
    let mark = |c: char| matches!(c, '.' | ':' | '：' | '—' | '–');
    let end = line
        .char_indices()
        .take(60)
        .find(|(_, c)| mark(*c))
        .map(|(i, _)| i)?;
    let lead = lead(&line[..end])?;
    let mut len = end;
    for c in line[end..].chars() {
        if mark(c) || c.is_whitespace() || c == '-' {
            len += c.len_utf8();
        } else {
            break;
        }
    }
    Some((lead, len))
}

/// Labels that every class sets in its own words, without accents.
pub const LABELS: &[&str] = &[
    "keywords",
    "phrases",
    "from",
    "to",
    "the",
    "at",
    "in",
    "is",
    "are",
    "with",
    "for",
    "of",
    "der",
    "die",
    "im",
    "am",
    "de",
    "du",
    "la",
    "le",
    "abstract",
    "keywords",
    "keyword",
    "and",
    "und",
    "et",
    "y",
    "e",
    "by",
    "von",
    "par",
    "por",
    "di",
    "da",
    "av",
    "af",
    "door",
    "email",
    "emails",
    "mail",
    "mails",
    "courriel",
    "correo",
    "electronico",
    "eposta",
    "epost",
    "orcid",
    "id",
    "ids",
    "address",
    "date",
    "dated",
    "datum",
    "fecha",
    "data",
    "https",
    "http",
    "org",
    "www",
    "doi",
    "corresponding",
    "author",
    "correspondence",
];

/// A line without the mark in front of it: `1 North College`.
pub fn unmarked(line: &str) -> String {
    let (mark, rest) = super::page::leading_mark(line);
    match mark {
        Some(_) if !rest.is_empty() => rest,
        _ => line.to_string(),
    }
}

/// Words that a template prints around the data.
pub const FILLER: &[&str] = &[
    "abstract",
    "keywords",
    "keyword",
    "key",
    "words",
    "index",
    "terms",
    "and",
    "phrases",
    "corresponding",
    "author",
    "authors",
    "email",
    "e",
    "mail",
    "electronic",
    "courriel",
    "correo",
    "electrónico",
    "eletrônico",
    "address",
    "addresses",
    "orcid",
    "id",
    "equal",
    "contribution",
    "contributed",
    "equally",
    "these",
    "to",
    "this",
    "work",
    "und",
    "et",
    "y",
    "by",
    "zusammenfassung",
    "schlagwörter",
    "schlüsselwörter",
    "résumé",
    "mots",
    "clés",
    "resumen",
    "palabras",
    "clave",
    "date",
    "dated",
    "mailto",
    "https",
    "http",
    "org",
    "correspondence",
    "correspondance",
    "autrice",
    "auteur",
    "correspondant",
    "correspondante",
    "korrespondenz",
    "autor",
    "autoren",
    "stichwörter",
    "courriel",
    "courriels",
    "correo",
    "electrónico",
    "epost",
    "почта",
    "электронная",
    "affiliation",
    "affiliations",
    "contact",
];

/// Whether a note names the corresponding author.
/// `Both authors: North College`, without the first words.
pub fn of_all(text: &str) -> Option<&str> {
    let (who, place) = text.split_once(": ")?;
    let who = who.trim().to_lowercase();
    [
        "both authors",
        "all authors",
        "the authors",
        "authors",
        "beide autoren",
        "alle autoren",
        "les auteurs",
        "los autores",
        "gli autori",
        "os autores",
    ]
    .contains(&who.as_str())
    .then(|| place.trim())
}

pub fn says_corresponding(text: &str) -> bool {
    let text = text.to_lowercase();
    [
        "correspond",
        "korrespond",
        "to whom",
        "reprint requests",
        "contact author",
        "通信作者",
        "通讯作者",
        "通訊作者",
        "連絡先",
        "責任著者",
        "교신저자",
        "sorumlu yazar",
        "corrispondenza",
        "corrispondent",
        "contactpersoon",
        "contactauteur",
        "kontaktforfatter",
        "kontaktperson",
        "korespond",
        "corespond",
        "vastaava kirjoittaja",
        "yhteyshenkilö",
        "tengiliður",
        "vastutav autor",
        "dopisni avtor",
        "dopisni autor",
        "autore di riferimento",
        "autor de contacto",
        "autor de contato",
        "egile arduraduna",
        "автор за контакт",
        "kapcsolattartó",
        "levelező szerző",
        "για επικοινωνία",
        "для переписки",
        "за переписку",
        "для листування",
        "tác giả liên hệ",
    ]
    .iter()
    .any(|w| text.contains(w))
}

pub const STAGES: &[(&str, Stage)] = &[
    ("received", Stage::Received),
    ("submitted", Stage::Received),
    ("eingegangen", Stage::Received),
    ("wpłynął", Stage::Received),
    ("wpłynęło", Stage::Received),
    ("wpłynęła", Stage::Received),
    ("otrzymano", Stage::Received),
    ("eingereicht", Stage::Received),
    ("reçu", Stage::Received),
    ("soumis", Stage::Received),
    ("recibido", Stage::Received),
    ("ricevuto", Stage::Received),
    ("recepción", Stage::Received),
    ("réception", Stage::Received),
    ("recepção", Stage::Received),
    ("aceptación", Stage::Accepted),
    ("acceptation", Stage::Accepted),
    ("aceitação", Stage::Accepted),
    ("aprobado", Stage::Accepted),
    ("aprovado", Stage::Accepted),
    ("aprobación", Stage::Accepted),
    ("publicación", Stage::Published),
    ("recebido", Stage::Received),
    ("revised", Stage::Revised),
    ("überarbeitet", Stage::Revised),
    ("révisé", Stage::Revised),
    ("revisado", Stage::Revised),
    ("accepted", Stage::Accepted),
    ("angenommen", Stage::Accepted),
    ("accepté", Stage::Accepted),
    ("aceptado", Stage::Accepted),
    ("accettato", Stage::Accepted),
    ("aceito", Stage::Accepted),
    ("published", Stage::Published),
    ("available", Stage::Published),
    ("veröffentlicht", Stage::Published),
    ("publié", Stage::Published),
    ("publicado", Stage::Published),
    ("pubblicato", Stage::Published),
    ("поступила", Stage::Received),
    ("получена", Stage::Received),
    ("принята", Stage::Accepted),
    ("опубликована", Stage::Published),
    ("доработки", Stage::Revised),
    ("otrzymano", Stage::Received),
    ("przyjęto", Stage::Accepted),
    ("mottatt", Stage::Received),
    ("akseptert", Stage::Accepted),
    ("inkommen", Stage::Received),
    ("accepterad", Stage::Accepted),
    ("ontvangen", Stage::Received),
    ("aanvaard", Stage::Accepted),
    ("geliş", Stage::Received),
    ("kabul", Stage::Accepted),
    ("geliş", Stage::Received),
    ("düzeltme", Stage::Revised),
    ("submissão", Stage::Received),
    ("submetido", Stage::Received),
    ("envío", Stage::Received),
    ("doručeno", Stage::Received),
    ("přijato", Stage::Accepted),
    ("beérkezett", Stage::Received),
    ("elfogadva", Stage::Accepted),
    ("saapunut", Stage::Received),
    ("hyväksytty", Stage::Accepted),
    ("modtaget", Stage::Received),
    ("accepteret", Stage::Accepted),
    ("ontvangen", Stage::Received),
    ("geaccepteerd", Stage::Accepted),
    ("надійшла", Stage::Received),
    ("прийнята", Stage::Accepted),
    ("primljeno", Stage::Received),
    ("prihvaćeno", Stage::Accepted),
    ("收稿日期", Stage::Received),
    ("修回日期", Stage::Revised),
    ("录用日期", Stage::Accepted),
    ("接受日期", Stage::Accepted),
    ("出版日期", Stage::Published),
];

/// `Received 3 June 2025; accepted 14 August 2025`, taken apart, and the few
/// words that may stand before it.
pub fn history(line: &str) -> Option<(String, Vec<HistoryDate>)> {
    if tokens(line).len() > 30 {
        return None;
    }
    let mut before = String::new();
    let mut found: Vec<HistoryDate> = Vec::new();
    // `收稿日期:2025-10-20` has no space inside.
    let mut spaced = line.to_string();
    for (word, _) in STAGES.iter().filter(|(w, _)| w.contains('日')) {
        spaced = spaced.replace(word, &format!(" {word} "));
    }
    // `Received 3 May; in original form 8 April`: what came first is the last.
    let lower = spaced.to_lowercase();
    if let Some(at) = lower
        .find("in original form")
        .filter(|_| lower.len() == spaced.len())
    {
        let end = at + "in original form".len();
        spaced = format!(
            "{} Received {}",
            spaced[..at].replacen("Received", "Revised", 1),
            &spaced[end..]
        );
    }
    for word in spaced.split_whitespace() {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        let bare = bare.to_lowercase();
        // `Received in revised form 9 January`, `Revised manuscript, 6 June`,
        // `originally submitted 3 May`
        if let Some(step) = found.last_mut() {
            let open = step.date.is_empty();
            if open && bare == "revised" {
                step.stage = Stage::Revised;
                step.word.push_str(" in revised");
                continue;
            }
            // `Submitted version, May 2023`: what this copy is, and no step.
            let copy = matches!(bare.as_str(), "version" | "manuscript" | "draft" | "copy")
                && step.stage != Stage::Revised
                || matches!(bare.as_str(), "draft" | "entwurf" | "fassung" | "preprint");
            if open && copy {
                return None;
            }
            if open && matches!(bare.as_str(), "in" | "form" | "manuscript" | "version") {
                if bare == "form" {
                    step.word.push_str(" form");
                }
                continue;
            }
            if matches!(bare.as_str(), "originally" | "first" | "finally") {
                continue;
            }
            // `Submitted to Journal of Sleep, 3 May` tells of the old journal.
            if open && matches!(bare.as_str(), "to" | "à" | "bei" | "an" | "a") {
                return None;
            }
        }
        if let Some((_, stage)) = STAGES.iter().find(|(w, _)| *w == bare) {
            let word = word.trim_matches(|c: char| !c.is_alphanumeric());
            found.push(HistoryDate {
                stage: *stage,
                word: super::data::capital(word),
                date: String::new(),
            });
            continue;
        }
        // `on 3 June`, `am 3. Juni`
        let small = [
            "on", "am", "le", "el", "il", "em", "and", "und", "et", "y", "fecha", "de", "data",
            "date",
        ];
        // `Fecha de recepción: 3 de marzo de 2025`
        let inside = bare == "de" && found.last().is_some_and(|s| !s.date.is_empty());
        if small.contains(&bare.as_str()) && !inside || bare.is_empty() {
            continue;
        }
        // `Поступила в редакцию`, `Published online`
        let more = [
            "в",
            "редакцию",
            "к",
            "печати",
            "публикации",
            "после",
            "online",
            "tarihi",
            "tarih",
        ];
        if let Some(step) = found.last_mut().filter(|s| s.date.is_empty()) {
            if more.contains(&bare.as_str()) {
                step.word.push(' ');
                step.word.push_str(word.trim_end_matches([':', ',']));
                continue;
            }
        }
        // `Поступила 12.01.2026 г. После доработки …`
        if bare == "после" || bare == "після" {
            continue;
        }
        let slot = found.last_mut().map_or(&mut before, |step| &mut step.date);
        if !slot.is_empty() {
            slot.push(' ');
        }
        slot.push_str(word);
    }
    let marks = |c: char| c.is_whitespace() || ":;,.()[]/·|–—-".contains(c);
    for step in &mut found {
        // `Received by the editors 3 May 2025 and, in revised form, 4 June`
        for by in [
            "by the editors ",
            "by the editor ",
            "by editors ",
            "by the editorial office ",
        ] {
            if let Some(rest) = step.date.strip_prefix(by) {
                step.word = format!("{} {}", step.word, by.trim_end());
                step.date = rest.to_string();
                break;
            }
        }
        let date = step.date.trim_matches(marks);
        let date = date
            .strip_suffix(" г")
            .or(date.strip_suffix(" de"))
            // `Submitted 16 October, in revised form 12 January`
            .or(date.strip_suffix(", in"))
            .or(date.strip_suffix(" in"))
            .unwrap_or(date);
        // `Revised 14 January 2020. The associate editor was E. Marchetti.`
        let year = |w: &str| w.len() == 4 && w.bytes().all(|b| b.is_ascii_digit());
        let date = match date.split_once(". ") {
            Some((day, rest))
                if day.split([' ', '-', '/', '.']).any(year)
                    && !rest.contains(|c: char| c.is_ascii_digit()) =>
            {
                day
            }
            _ => date,
        };
        step.date = date.trim_matches(marks).to_string();
    }
    // `Received 12 March; accepted 8 August`
    let day = |d: &str| d.contains(|c: char| c.is_ascii_digit()) && is_date_without_year(d);
    let dated = |d: &str| date(d).is_some() || day(d);
    let all = !found.is_empty() && found.iter().all(|s| dated(&s.date));
    let before = before.trim_matches(marks).to_string();
    (all && tokens(&before).len() <= 3).then_some((before, found))
}

/// What a journal says about the text, in front of a colon.
const ABOUT: &[&str] = &[
    "to",
    "cc",
    "subject",
    "re",
    "betreff",
    "betrifft",
    "client",
    "auftraggeber",
    "auftraggeberin",
    "auftragnehmer",
    "cliente",
    "commanditaire",
    "funder",
    "sponsor",
    "abgabe",
    "abgabe am",
    "tutor",
    "tutora",
    "tuteur",
    "tutrice",
    "editor",
    "editors",
    "academic editor",
    "handling editor",
    "associate editor",
    "edited by",
    "reviewer",
    "reviewers",
    "reviewed by",
    "checked by",
    "approved",
    "checked",
    "status",
    "classification",
    "jury",
    "committee",
    "examiner",
    "prüfer",
    "prüferin",
    "erstprüfer",
    "erstprüferin",
    "zweitprüfer",
    "zweitprüferin",
    "abgabedatum",
    "approved by",
    "verified by",
    "authorised by",
    "authorized by",
    "released by",
    "geprüft von",
    "freigegeben von",
    "document",
    "document no",
    "document number",
    "doc no",
    "report no",
    "report number",
    "change record",
    "communicated by",
    "series",
    "citation",
    "cite this",
    "cite this article",
    "preregistration",
    "pre registration",
    "trial registration",
    "registration",
    "supplementary material",
    "word count",
    "cite as",
    "how to cite",
    "how to cite this article",
    "to cite this article",
    "to cite this version",
    "running head",
    "running title",
    "short title",
    "original article",
    "abstract id",
    "submission id",
    "submitted to",
    "word count",
    "words",
    "license",
    "licence",
    "copyright",
    "журнал",
    "группа",
    "преподаватель",
    "article number",
    "issue",
    "volume",
    "client",
    "distribution",
    "issn",
    "isbn",
    "ethics",
    "registration",
    "sponsor",
    "funder",
    "planned recruitment",
    "contents lists available at",
    "journal homepage",
    "article id",
    "文章编号",
    "中图分类号",
    "course",
    "course code",
    "class",
    "module",
    "instructor",
    "lecturer",
    "tutor",
    "teacher",
    "advisor",
    "adviser",
    "kurs",
    "dozent",
    "dozentin",
    "enseignant",
    "enseignante",
    "cours",
    "profesor",
    "profesora",
    "asignatura",
    "matrikelnummer",
    "matriculation number",
    "student id",
    "student number",
    "gutachter",
    "gutachterin",
    "erstgutachter",
    "erstgutachterin",
    "zweitgutachter",
    "zweitgutachterin",
    "betreuer",
    "betreuerin",
    "betreuung",
    "betreut von",
    "begeleider",
    "begeleiders",
    "vejleder",
    "veileder",
    "handledare",
    "ohjaaja",
    "promotor",
    "vedoucí práce",
    "témavezető",
    "danışman",
    "director de tesis",
    "orientador",
    "orientadora",
    "encadrant",
    "encadrante",
    "encadrants",
    "encadrement",
    "encadré par",
    "sous la direction de",
    "directrice de thèse",
    "directora de tesis",
    "co supervisor",
    "co supervisors",
    "научный руководитель",
    "指導教員",
    "指导教师",
    "supervisor",
    "supervisors",
    "supervised by",
    "advisor",
    "advisors",
    "adviser",
    "examiner",
    "examiners",
    "director",
    "directeur",
    "directeur de thèse",
    "tutor",
    "relatore",
    "correlatore",
    "orientador",
    "orientadora",
    "научный руководитель",
];

fn words_start(text: &str, list: &[&str]) -> bool {
    list.iter().any(|w| text.starts_with(w))
}

/// `PSY 301 Research Methods`, `Lab Section 004, TA: Mr. Hill`
fn is_course(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    let digits = |w: &str| w.len() == 3 && w.bytes().all(|b| b.is_ascii_digit());
    let code = match words.as_slice() {
        [subject, number, _, ..] => {
            let capitals = subject.chars().all(|c| c.is_ascii_uppercase());
            (2..=5).contains(&subject.len())
                && capitals
                && digits(number.trim_end_matches([':', ',']))
        }
        _ => false,
    };
    // `Group B7, Tutor: Hal Ives`
    let taught = line.match_indices(':').any(|(at, _)| {
        let role = tokens(&line[..at]);
        role.last().is_some_and(|r| {
            matches!(
                r.as_str(),
                "ta" | "assistant" | "instructor" | "lecturer" | "tutor" | "tutorin" | "professor"
            )
        })
    });
    words.len() <= 14 && (code || taught) && !line.contains('@')
}

/// `PROSPERO registration CRD42023000417`
fn is_registration(line: &str) -> bool {
    const LISTS: &[&str] = &[
        "NCT", "ISRCTN", "CRD", "DRKS", "ChiCTR", "ACTRN", "CTRI", "NTR", "jRCT", "RBR-",
    ];
    let number = |w: &str| {
        let rest = LISTS.iter().find_map(|l| w.strip_prefix(l));
        rest.is_some_and(|r| r.chars().filter(char::is_ascii_digit).count() >= 5)
    };
    let word = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    line.split_whitespace().count() <= 14
        && line.split_whitespace().any(|w| number(&word(w)))
        && !is_place(line)
}

/// The heading over the places of the authors at the end of a paper.
pub fn is_address_list(line: &str) -> bool {
    const HEADS: &[&str] = &[
        "anschriften der verfasser",
        "anschriften der verfasserinnen und verfasser",
        "anschriften der verfasserinnen",
        "anschriften der autoren",
        "anschriften der autorinnen und autoren",
        "anschriften der autorinnen",
        "anschrift des verfassers",
        "anschrift der verfasserin",
        "anschrift des autors",
        "anschrift der autorin",
        "autorenanschriften",
        "authors addresses",
        "author addresses",
        "authors address",
        "author address",
        "addresses of the authors",
        "address of the author",
        "adresses des auteurs",
        "adresse des auteurs",
        "adresse de l auteur",
        "adresse de l autrice",
        "direcciones de los autores",
        "dirección de los autores",
        "dirección del autor",
        "indirizzi degli autori",
        "endereços dos autores",
        "adressen van de auteurs",
        "адреса авторов",
        "about the authors",
        "about the author",
        "authors",
        "the authors",
        "notes on contributors",
        "notes on contributor",
        "notes on the authors",
        "contributors",
        "author information",
        "author affiliations",
        "affiliations",
        "zu den personen",
        "zur person",
        "zu den autoren",
        "zu den autorinnen",
        "zu den autorinnen und autoren",
        "zum autor",
        "zur autorin",
        "über die autoren",
        "über die autorinnen",
        "über die autorinnen und autoren",
        "über den autor",
        "über die autorin",
        "angaben zu den autoren",
        "angaben zu den autorinnen und autoren",
        "autoren",
        "autorinnen",
        "autorinnen und autoren",
        "les auteurs",
        "l auteur",
        "l autrice",
        "les autrices",
        "à propos des auteurs",
        "à propos de l auteur",
        "à propos de l autrice",
        "notices biographiques",
        "présentation des auteurs",
        "sobre los autores",
        "sobre las autoras",
        "sobre el autor",
        "sobre la autora",
        "los autores",
        "gli autori",
        "l autore",
        "le autrici",
        "l autrice",
        "sugli autori",
        "note sugli autori",
        "sobre os autores",
        "sobre as autoras",
        "sobre o autor",
        "sobre a autora",
        "os autores",
        "over de auteurs",
        "over de auteur",
        "de auteurs",
        "personalia",
        "o autorach",
        "o autorze",
        "o autorce",
        "noty o autorach",
        "adresy autorów",
        "afiliacje",
        "om författarna",
        "om författaren",
        "författarna",
        "om forfatterne",
        "om forfatteren",
        "forfatterne",
        "o autorech",
        "o autorovi",
        "o autorce",
        "o autoroch",
        "tietoja kirjoittajista",
        "kirjoittajat",
        "a szerzőkről",
        "a szerzők",
        "yazarlar hakkında",
        "despre autori",
        "об авторах",
        "сведения об авторах",
        "про авторів",
        "σχετικά με τους συγγραφείς",
    ];
    let words: Vec<String> = tokens(&line.replace(['\'', '’'], " "));
    let words: Vec<&str> = words
        .iter()
        .map(String::as_str)
        .filter(|w| *w != "s")
        .collect();
    HEADS.contains(&words.join(" ").as_str())
}

/// Whether an argument of a template is the short title: `short-title`,
/// `title-running`.
pub fn is_short_title_key(name: &str) -> bool {
    let name: String = name.chars().filter(|c| c.is_alphanumeric()).collect();
    matches!(
        name.to_lowercase().as_str(),
        "short"
            | "shorttitle"
            | "titleshort"
            | "running"
            | "runningtitle"
            | "titlerunning"
            | "runninghead"
            | "runningheader"
            | "shorthead"
            | "headertitle"
            | "kurztitel"
            | "titrecourt"
            | "titrecourant"
            | "titulocorto"
            | "títulocorto"
    )
}

/// The words behind `Running title:`.
pub fn running(line: &str) -> Option<&str> {
    const LABELS: &[&str] = &[
        "running title",
        "running head",
        "running heads",
        "short title",
        "kurztitel",
        "titre courant",
        "titre abrégé",
        "título corto",
        "título abreviado",
        "titolo breve",
    ];
    let (label, rest) = line.split_once(':')?;
    let label = tokens(label).join(" ");
    let rest = rest.trim();
    (LABELS.contains(&label.as_str()) && !rest.is_empty()).then_some(rest)
}

/// `Comments welcome`, `Please do not cite without permission`
pub fn is_request(line: &str) -> bool {
    const ASKS: &[&str] = &[
        "comments welcome",
        "comments are welcome",
        "comments are very welcome",
        "comments most welcome",
        "comments and suggestions welcome",
        "comments and suggestions are welcome",
        "please do not cite",
        "please do not quote",
        "please do not circulate",
        "please do not distribute",
        "please do not share",
        "do not cite",
        "do not quote",
        "do not circulate",
        "do not distribute",
        "not for citation",
        "not for circulation",
        "not for distribution",
        "work in progress",
        "preliminary draft",
        "preliminary version",
        "preliminary and incomplete",
        "kommentare willkommen",
        "nicht zitieren",
        "bitte nicht zitieren",
        "commentaires bienvenus",
        "ne pas citer",
    ];
    // `Work in progress is hard to count` is a sentence.
    const THEN: &[&str] = &[
        "or", "and", "without", "before", "please", "not", "do", "ohne", "sans",
    ];
    let parts = sentences(line);
    if parts.len() > 1 && parts.iter().all(|p| is_request(p)) {
        return true;
    }
    let asked = tokens(line);
    let whole = asked.join(" ");
    let rest = ASKS.iter().filter_map(|w| whole.strip_prefix(w));
    let ends = |rest: &str| {
        let next = rest.split_whitespace().next();
        next.is_none_or(|w| THEN.contains(&w) || date(rest).is_some())
    };
    asked.len() <= 14 && rest.into_iter().any(ends)
}

/// `Chapter Three` for `CHAPTER THREE`, and `Chapter IV` for `CHAPTER IV`.
pub fn in_small_letters(line: &str) -> String {
    if line.chars().any(char::is_lowercase) {
        return line.to_string();
    }
    let small = |word: &str| {
        let mut letters = word.chars();
        let first = letters.next();
        let rest = letters.as_str();
        match word.chars().all(|c| "IVXL".contains(c)) {
            true => word.to_string(),
            false => first.into_iter().collect::<String>() + &rest.to_lowercase(),
        }
    };
    line.split(' ').map(small).collect::<Vec<_>>().join(" ")
}

/// `CHAPTER THREE`, `Kapitel 4`
pub fn is_chapter(line: &str) -> bool {
    const CHAPTERS: &[&str] = &[
        "chapter",
        "kapitel",
        "chapitre",
        "capítulo",
        "capitolo",
        "hoofdstuk",
        "rozdział",
        "глава",
        "kapitola",
        "bölüm",
        "part",
        "teil",
    ];
    const NUMBERS: &[&str] = &[
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eins",
        "zwei", "drei", "vier", "fünf", "sechs", "un", "deux", "trois", "quatre", "cinq", "uno",
        "dos", "tres", "cuatro", "cinco",
    ];
    let words = tokens(line);
    let [word, number] = words.as_slice() else {
        return false;
    };
    let roman = number.len() <= 5 && number.chars().all(|c| "ivxl".contains(c));
    let digits = number.len() <= 2 && number.bytes().all(|b| b.is_ascii_digit());
    CHAPTERS.contains(&word.as_str()) && (roman || digits || NUMBERS.contains(&number.as_str()))
}

/// `Annals of Toast, 14(2), 2025, 33-48`
fn is_issue(line: &str) -> bool {
    let year = |w: &String| w.len() == 4 && (w.starts_with("19") || w.starts_with("20"));
    let words = tokens(line);
    // `v. 11, n. 3, set./dez. 2025`
    const PARTS: &[&str] = &[
        "v", "vol", "volume", "n", "nr", "no", "núm", "num", "issue", "iss", "jg", "heft", "tome",
        "nº", "т", "№",
    ];
    let digits = |w: &String| w.len() <= 4 && w.parse::<u32>().is_ok();
    let parts = words
        .windows(2)
        .filter(|w| PARTS.contains(&w[0].as_str()) && digits(&w[1]));
    if parts.count() > 1 && words.len() <= 16 {
        return true;
    }
    // `nr 44 (2025), s. 5–12`
    let pages = line
        .split(|c: char| c.is_whitespace() || c == ',')
        .any(|w| {
            w.trim_end_matches('.')
                .split_once(['–', '-'])
                .is_some_and(|(a, b)| {
                    let digits = |s: &str| {
                        !s.is_empty() && s.len() < 6 && s.chars().all(|c| c.is_ascii_digit())
                    };
                    digits(a) && digits(b)
                })
        });
    let bracket = line.split(['(', ')']).skip(1).step_by(2);
    let dated = bracket
        .clone()
        .any(|t| t.len() == 4 && t.chars().all(|c| c.is_ascii_digit()));
    if pages && dated && words.len() <= 16 && !line.contains(':') {
        return true;
    }
    let numbered = line.split_whitespace().any(|w| {
        let w = w.trim_end_matches([',', ':', '.', ';']);
        w.strip_suffix(')')
            .and_then(|w| w.split_once('('))
            .is_some_and(|(a, b)| {
                let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
                digits(a) && digits(b) && a.len() <= 3 && b.len() <= 3
            })
    });
    numbered && words.len() <= 16 && words.iter().any(year)
}

/// `How to cite` and other words for what a journal says about the text.
pub fn is_about_text(word: &str) -> bool {
    ABOUT.contains(&tokens(word).join(" ").as_str())
}

/// `ACM Reference Format:`, `How to cite`: how this very paper is cited.
pub fn is_citation(line: &str) -> bool {
    let line = tokens(line).join(" ");
    [
        "acm reference format",
        "acm citation format",
        "how to cite",
        "cite this",
        "to cite this",
        "recommended citation",
        "suggested citation",
    ]
    .iter()
    .any(|w| line.starts_with(w))
}

/// The sentences of a note; `S.Y. and` ends none.
pub fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    for (at, _) in text.match_indices(". ") {
        let word = text[from..at].rsplit([' ', '(', '"', '“', '„', '«', '‘']);
        let word = word.clone().next().unwrap_or_default();
        let letters = word.chars().filter(|c| c.is_alphabetic()).count();
        let initials = letters > 0
            // `Bee K.K.. Email: …`
            && !word.ends_with('.')
            && letters <= 3
            && (letters == 1 || word.contains('.'))
            && word
                .chars()
                .all(|c| c.is_uppercase() || matches!(c, '.' | '-'));
        // `ul. Długa`, `Dr. Bee`
        const SHORT: &[&str] = &[
            "ul",
            "al",
            "pl",
            "os",
            "str",
            "av",
            "dr",
            "prof",
            "st",
            "dept",
            "ph.d",
            "ll.m",
            "m.sc",
            "b.sc",
            "univ",
            "inst",
            "no",
            "nr",
            "tel",
            "vol",
            "bldg",
            "c",
            "ing",
            "bd",
            "sr",
            "ул",
            "пр",
            "д",
            "г",
            "ref",
            "réf",
            "núm",
            "núms",
            "num",
            "nº",
            "n.º",
            "n.o",
            "n.er",
            "proc",
            "exp",
            "expte",
            "kz",
            "az",
            "aktenz",
            "sygn",
            "nrs",
            "nos",
            "réfs",
            "refs",
            "sig",
            "projektnr",
            "fig",
            "eq",
            "sec",
            "ch",
            "chap",
            "cap",
            "kap",
            "ed",
            "eds",
            "hrsg",
            "cf",
            "bzw",
            "z.b",
            "d.h",
            "i.e",
            "e.g",
            "vgl",
            "ca",
            "approx",
            "assoc",
            "asst",
            "akad",
            "wiss",
            "hon",
            "mme",
            "mr",
            "mrs",
            "ms",
            "sra",
            "dra",
            "lt",
            "capt",
            "rer",
            "nat",
            "phil",
            "habil",
            "iur",
            "jur",
            "med",
            "č",
            "čj",
            "zn",
            "док",
        ];
        // `(proc. 402/2019)`, `n. 12`: a number follows, and no sentence.
        let next = text[at + 2..].chars().next();
        let counts = word.chars().count() == 1 && next.is_some_and(|c| c.is_ascii_digit());
        let counts = counts && word.chars().all(char::is_alphabetic);
        // Inside brackets no sentence ends that began before them.
        let inside = &text[from..at];
        let inside = inside.matches('(').count() > inside.matches(')').count()
            && text[at..]
                .find(')')
                .is_some_and(|end| !text[at..at + end].contains('(') && end < 40);
        let word = word.to_lowercase();
        // `Hafenstr. 12`
        let short = SHORT.contains(&word.as_str()) || word.ends_with("str");
        // `M. d. C. Ruiz`
        let inner = word.chars().count() == 1
            && word.chars().all(char::is_alphabetic)
            && text[from..at - word.len()].ends_with(". ");
        if !initials && !short && !inner && !counts && !inside {
            out.push(&text[from..at]);
            from = at + 2;
        }
    }
    out.push(&text[from..]);
    out
}

/// `Received` and the like alone.
pub fn is_stage(word: &str) -> bool {
    let word = tokens(word).join(" ");
    STAGES.iter().any(|(w, _)| *w == word)
}

/// `A shorter version was submitted for publication.`, `Accepted version, 11th
/// Workshop on Lamps`: what became of the paper.
fn is_fate(line: &str) -> bool {
    const VERSIONS: &[&str] = &[
        "version",
        "versions",
        "fassung",
        "fassungen",
        "versión",
        "versione",
        "versão",
        "versie",
        "wersja",
        "версия",
        "paper",
        "article",
        "manuscript",
        "preprint",
        "beitrag",
        "aufsatz",
        "arbeit",
        "artikel",
        "articolo",
        "artículo",
        "artigo",
        "trabajo",
        "travail",
    ];
    const SENT: &[&str] = &[
        "submitted",
        "accepted",
        "appeared",
        "published",
        "presented",
        "eingereicht",
        "angenommen",
        "akzeptiert",
        "erschienen",
        "veröffentlicht",
        "soumis",
        "soumise",
        "accepté",
        "acceptée",
        "acceptées",
        "paru",
        "parue",
        "publié",
        "publiée",
        "présentée",
        "enviado",
        "enviada",
        "aceptado",
        "aceptada",
        "publicado",
        "publicada",
        "inviato",
        "inviata",
        "accettato",
        "accettata",
        "pubblicato",
        "pubblicata",
        "presentata",
        "enviado",
        "submetido",
        "submetida",
        "aceito",
        "aceite",
        "ingediend",
        "présenté",
        "vorgestellt",
        "präsentiert",
        "presentado",
        "presentada",
        "presentato",
        "apresentado",
        "apresentada",
        "apareció",
        "erschien",
        "gepresenteerd",
        "geaccepteerd",
    ];
    let words = tokens(line);
    let has = |list: &[&str], n: usize| words.iter().take(n).any(|w| list.contains(&w.as_str()));
    (2..=25).contains(&words.len()) && has(VERSIONS, 8) && has(SENT, 25) && !line.contains('@')
}

/// `LAMP '26, March 2–3, Tromsø, Norway`
pub fn names_meeting(line: &str) -> bool {
    line.split_whitespace().skip(1).any(|w| {
        let year = w.strip_prefix(['\'', '‘', '’']).unwrap_or_default();
        let year = year.trim_matches(|c: char| !c.is_alphanumeric());
        year.len() == 2 && year.chars().all(|c| c.is_ascii_digit())
    })
}

/// `Technical Report 2024-03`, `Discussion Paper No. 11`
pub fn is_paper_number(line: &str) -> bool {
    // `SU-ICS-2025-07`
    let code = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-' || c == '/';
    let parts: Vec<&str> = line.trim().split(['-', '/']).collect();
    let digits = |p: &&str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
    if (3..=5).contains(&parts.len())
        && line.trim().chars().all(code)
        && parts[0].len() > 1
        && parts[0].chars().all(|c| c.is_ascii_uppercase())
        && parts.last().is_some_and(digits)
        && !line.contains("ISSN")
    {
        return true;
    }
    let words = tokens(line);
    let two: Vec<&str> = words.iter().take(2).map(String::as_str).collect();
    let kind = matches!(
        two.as_slice(),
        ["technical" | "research" | "internal", "report"]
            | ["working" | "discussion", "paper"]
            | ["report", "no" | "number"]
    );
    kind && words.len() <= 10 && line.contains(|c: char| c.is_ascii_digit())
}

/// Whether a line gives the date, version, number or fate of this very text,
/// which is as true in another journal. Whom it was sent to is not.
pub fn is_about_version(line: &str) -> bool {
    const FIRST: &[&str] = &[
        "preprint",
        "eprint",
        "arxiv",
        "draft",
        "entwurf",
        "borrador",
        "brouillon",
        "bozza",
        "version",
        "fassung",
        "versión",
        "versione",
        "versão",
    ];
    let words = tokens(line);
    let first = words.iter().find(|w| *w != "a").map(String::as_str);
    let whole = words.join(" ");
    let sent = [
        "submitted to",
        "under review",
        "in review",
        "to appear in",
        "eingereicht bei",
        "soumis à",
        "enviado a",
        "inviato a",
        "submitted by",
        "eingereicht von",
    ];
    // `Revista de Gravitación, borrador septiembre de 2024`
    const JOURNAL: &[&str] = &[
        "journal",
        "annals",
        "transactions",
        "proceedings",
        "zeitschrift",
        "revue",
        "annales",
        "revista",
        "rivista",
        "tijdschrift",
    ];
    // `Published in Letters on Lamps (05/2026)`
    let elsewhere = matches!(
        words.iter().take(2).map(String::as_str).collect::<Vec<_>>()[..],
        [
            "published" | "accepted" | "appeared",
            "in" | "at" | "as" | "by"
        ] | ["erschienen", "in" | "bei"]
            | ["paru" | "publié", "dans"]
            | ["publicado", "en" | "em"]
            | ["pubblicato", "in" | "su"]
    );
    // `2026` alone tells nothing in a note.
    let year = words.len() == 1 && whole.len() == 4;
    if words.len() > 30
        || elsewhere
        || year
        || first.is_some_and(|w| JOURNAL.contains(&w))
        || names_meeting(line)
        || line.contains(['@', '©'])
        || is_licence(line)
        || is_citation(line)
        || is_issue(line)
        || sent.iter().any(|w| whole.contains(w))
    {
        return false;
    }
    history(line).is_some()
        || is_version(line)
        || is_fate(line)
        || is_request(line)
        || is_paper_number(line)
        || [
            "this version",
            "first draft",
            "trial registry",
            "trial registration",
        ]
        .iter()
        .any(|w| whole.contains(w))
        || words.len() <= 20 && first.is_some_and(|w| FIRST.contains(&w))
}

/// `Torsors under Tori, PhD thesis, North College (supervisor: E. Fox)`
pub fn is_thesis(line: &str) -> bool {
    let lower = line.trim().to_lowercase().replace('\'', "’");
    let theses = [
        "phd thesis",
        "ph.d. thesis",
        "phd dissertation",
        "ph.d. dissertation",
        "doctoral thesis",
        "doctoral dissertation",
        "master’s thesis",
        "msc thesis",
        "thèse de doctorat",
        "tesis doctoral",
        "tesi di dottorato",
        "tese de doutorado",
        "tese de doutoramento",
        "dissertação de mestrado",
        "dissertation",
        "doktorarbeit",
        "masterarbeit",
        "proefschrift",
        "doktorsavhandling",
        "rozprawa doktorska",
        "disertační práce",
        "doktori disszertáció",
    ];
    let mut pieces = lower.split([',', '(', ';', '–', '—']).map(str::trim);
    tokens(line).len() <= 40 && pieces.any(|p| theses.contains(&p))
}

/// `Chapter 3 of the PhD thesis “Water under Pressure”, North College, 2021`:
/// which larger work the paper has been taken from.
pub fn is_part_of_thesis(line: &str) -> bool {
    const WHOLE: &[&str] = &[
        "thesis",
        "dissertation",
        "thèse",
        "mémoire",
        "tesis",
        "tesi",
        "tese",
        "dissertação",
        "habilitation",
        "habilitationsschrift",
        "doktorarbeit",
        "masterarbeit",
        "diplomarbeit",
        "bachelorarbeit",
        "proefschrift",
        "avhandling",
        "doktorsavhandling",
        "afhandling",
        "väitöskirja",
        "rozprawa",
        "rozprawy",
        "disertace",
        "disertační",
        "dizertace",
        "disszertáció",
        "диссертации",
    ];
    const PART: &[&str] = &[
        "chapter",
        "chapters",
        "included",
        "contained",
        "enthalten",
        "incluido",
        "inclus",
        "part",
        "parts",
        "excerpt",
        "excerpts",
        "extract",
        "based",
        "adapted",
        "drawn",
        "derived",
        "version",
        "teil",
        "teile",
        "kapitel",
        "auszug",
        "beruht",
        "basiert",
        "fassung",
        "extrait",
        "extraits",
        "chapitre",
        "chapitres",
        "partie",
        "tiré",
        "issu",
        "capítulo",
        "capítulos",
        "parte",
        "extracto",
        "basado",
        "resumen",
        "síntesis",
        "capitolo",
        "estratto",
        "tratto",
        "excerto",
        "hoofdstuk",
        "deel",
        "gebaseerd",
        "kapittel",
        "del",
        "część",
        "rozdział",
        "kapitola",
        "část",
        "fejezet",
        "часть",
        "глава",
        "по",
    ];
    let words = tokens(line);
    let Some(whole) = words.iter().position(|w| WHOLE.contains(&w.as_str())) else {
        return false;
    };
    let part = words[..whole]
        .iter()
        .position(|w| PART.contains(&w.as_str()));
    part.is_some_and(|at| at < 8) && whole <= 22 && words.len() <= 60
}

/// Whether a line only says what kind of text this is.
pub fn is_kind_of_text(line: &str) -> bool {
    let history = matches!(
        tokens(line).join(" ").as_str(),
        "change record"
            | "change history"
            | "revision history"
            | "version history"
            | "änderungsverzeichnis"
    );
    // `M. Jean Lefort, rapporteur`, `Mitglied der Jury: …`
    const JURY: &[&str] = &[
        "rapporteur",
        "rapporteure",
        "rapporteuse",
        "président",
        "présidente",
        "président du jury",
        "présidente du jury",
        "examinateur",
        "examinatrice",
        "directeur de thèse",
        "directrice de thèse",
        "co directeur",
        "co directrice",
        "membre du jury",
        "invité",
        "invitée",
        "examiner",
        "external examiner",
        "internal examiner",
        "opponent",
        "committee chair",
        "committee member",
        "thesis advisor",
        "supervisor",
        "co supervisor",
        "advisor",
        "betreuer",
        "betreuerin",
        "gutachter",
        "gutachterin",
        "vocal",
        "presidente del tribunal",
        "secretario",
        "orientador",
        "orientadora",
        "relatore",
        "correlatore",
        "controrelatore",
    ];
    let words = tokens(line);
    let last = line.rsplit([',', '(', '–', '—']).next().unwrap_or_default();
    let jury = words.len() <= 14
        && last.len() < line.len()
        && JURY.contains(&tokens(last).join(" ").as_str());
    // `Technical Report TR-2026-014`
    let report = words.len() <= 8
        && words.windows(2).any(|w| {
            let paper = [
                "report", "memorandum", "memo", "note", "notes", "paper", "bulletin", "briefing",
            ];
            paper.contains(&w[1].as_str())
                && [
                    "test",
                    "interim",
                    "policy",
                    "project",
                    "engineering",
                    "inspection",
                    "site",
                    "status",
                    "technical",
                    "research",
                    "internal",
                    "annual",
                    "lab",
                    "progress",
                    "final",
                ]
                .contains(&w[0].as_str())
        })
        // `Report no. 2025-03`
        || words.len() <= 6
            && words.first().is_some_and(|w| w == "report")
            && words.iter().skip(1).any(|w| w == "no" || w == "number")
            && line.contains(|c: char| c.is_ascii_digit());
    let degree = [
        "zur erlangung ",
        "geboren am ",
        "born on ",
        "en vue de l’obtention ",
        "né le ",
        "née le ",
        "in partial fulfil",
        "submitted in partial fulfil",
        "para optar al ",
        "per il conseguimento ",
    ];
    let lower = line.trim().to_lowercase().replace('\'', "’");
    let degree =
        is_thesis(line) || words.len() <= 30 && degree.iter().any(|d| lower.starts_with(d));
    if history
        || is_fate(line)
        || jury
        || report
        || degree
        || is_course(line)
        || is_registration(line)
        || is_chapter(line)
    {
        return true;
    }
    const KINDS: &[&str] = &[
        "thesis",
        "dissertation",
        "preprint",
        "working",
        "manuscript",
        "masterarbeit",
        "bachelorarbeit",
        "doktorarbeit",
        "habilitationsschrift",
        "thèse",
        "mémoire",
        "prépublication",
        "tesis",
        "tesina",
        "originalarbeit",
        "originalbeitrag",
        "лабораторная",
        "курсовая",
        "дипломная",
    ];
    // `SHORT PAPER · Open Access`
    let mut parts = line.split(['·', '•', '|']).map(str::trim);
    if line.contains(['·', '•', '|']) {
        let mut any = false;
        let all = parts.all(|p| {
            let kind = !p.is_empty() && is_kind_of_text(p);
            any |= kind;
            kind || is_licence(p)
        });
        if any && all {
            return true;
        }
    }
    let before = line.split([':', '：']).next().unwrap_or_default();
    let before = tokens(before).join(" ");
    // `Submitted to Journal of Fog, 11 August`
    let known = [
        "submitted to ",
        "soumis à ",
        "eingereicht bei ",
        "enviado a ",
        "to appear in ",
        "accepted at ",
    ];
    if known.iter().any(|k| format!("{before} ").starts_with(k)) && tokens(line).len() <= 16 {
        return true;
    }
    // `DRAFT v0.3, not for circulation`
    let first = tokens(line).into_iter().next().unwrap_or_default();
    let draft = [
        "draft",
        "entwurf",
        "borrador",
        "brouillon",
        "bozza",
        "черновик",
    ];
    if draft.contains(&first.as_str()) && tokens(line).len() <= 10 {
        return true;
    }
    // `Digital Object Identifier 10.1109/…`; `Boletín de Ecología, 14(2), 2025`
    const YEARS: &[&str] = &[
        "anno accademico",
        "academic year",
        "année universitaire",
        "année académique",
        "curso académico",
        "studienjahr",
        "ano letivo",
        "учебный год",
        "a a 20",
    ];
    let whole = tokens(line).join(" ");
    const PEOPLE: &[&str] = &[
        "communicated by ",
        "edited by ",
        "handled by ",
        "recommended by ",
    ];
    let long = whole.contains(" approved ") || whole.contains(" accepted ");
    if words_start(&whole, PEOPLE) && tokens(line).len() <= if long { 30 } else { 12 } {
        return true;
    }
    if words_start(&before, YEARS)
        || before.starts_with("digital object identifier")
        || is_issue(line)
    {
        return true;
    }
    // `Matrikelnummer 1234567`
    let first = tokens(line).into_iter().next().unwrap_or_default();
    if first.len() > 6 && first.starts_with("matri") && tokens(line).len() <= 3 {
        return true;
    }
    if line.contains([':', '：']) && ABOUT.contains(&before.as_str())
        || before.starts_with("contents lists available at")
    {
        return true;
    }
    const WHOLE: &[&str] = &[
        "short report",
        "short paper",
        "long paper",
        "position paper",
        "case study",
        "technical note",
        "opinion",
        "research note",
        "original article",
        "study protocol",
        "protocol",
        "case report",
        "letter to the editor",
        "letter",
        "technical paper",
        "technical report",
        "erratum",
        "corrigendum",
        "commentary",
        "editorial",
        "perspective",
        "review",
        "research",
        "article",
        "articles",
        "tutorial",
        "discussion paper",
        "policy brief",
        "brief communication",
        "short communication",
        "brief report",
        "rapid communication",
        "title page",
        "report documentation page",
        "confidential",
        "article info",
        "article information",
        "open access",
        "check for updates",
        "proceedings",
        "extended abstract",
        "research original investigation",
        "original investigation",
        "software",
        "full paper",
        "poster",
        "original research",
        "original paper",
        "research article",
        "research paper",
        "full length article",
        "review article",
        "regular article",
        "article original",
        "article de recherche",
        "artículo original",
        "artículo de investigación",
        "artículo de revisión",
        "comunicación breve",
        "nota breve",
        "nota técnica",
        "artigo original",
        "artigo de pesquisa",
        "artigo de revisão",
        "articolo originale",
        "articolo di ricerca",
        "forschungsartikel",
        "forschungsbeitrag",
        "übersichtsarbeit",
        "übersichtsartikel",
        "aufsatz",
        "communication brève",
        "article de synthèse",
        "araştırma makalesi",
        "derleme makalesi",
        "praca oryginalna",
        "artykuł oryginalny",
        "artykuł naukowy",
        "původní práce",
        "научная статья",
        "оригинальная статья",
        "обзорная статья",
        "обзор",
        "наукова стаття",
        "研究论文",
        "研究論文",
        "原著",
        "原著論文",
        "論文",
        "论文",
        "연구논문",
        "學士論文",
        "学士論文",
        "学士论文",
        "卒業論文",
        "畢業論文",
        "毕业论文",
        "本科毕业论文",
        "碩士論文",
        "修士論文",
        "硕士论文",
        "碩士學位論文",
        "硕士学位论文",
        "博士論文",
        "博士论文",
        "博士學位論文",
        "博士学位论文",
        "课程论文",
        "課程論文",
        "석사학위논문",
        "박사학위논문",
        "wetenschappelijk artikel",
        "originalartikel",
        "vitenskapelig artikkel",
    ];
    let whole = tokens(line).join(" ");
    let blind = whole.contains("blind review") || whole.contains("blind peer review");
    if WHOLE.contains(&whole.as_str()) || blind && !whole.contains("anonym") && whole.len() < 80 {
        return true;
    }
    let words = tokens(line);
    // `Master of Arts`, `in partial fulfilment of the requirements for the
    // degree of`, `© Ann Bee, 2025`
    const GRADES: &[&str] = &["master", "bachelor", "doctor", "magister", "licentiate"];
    let first = words.first().map(String::as_str).unwrap_or_default();
    let grade = GRADES.contains(&first)
        && words.get(1).is_some_and(|w| w == "of" || w == "in")
        && words.len() <= 8;
    let asked = |w: &String| {
        w.starts_with("fulfil") || matches!(w.as_str(), "requirement" | "requirements" | "degree")
    };
    if grade
        || words.len() <= 30 && words.iter().any(asked) && words.iter().any(|w| w == "of")
        || words.len() <= 14
            && line.trim_start().starts_with('©')
            && words
                .last()
                .is_some_and(|w| w.len() == 4 && w.parse::<u32>().is_ok())
    {
        return true;
    }
    words.len() <= 14
        && words.iter().any(|w| KINDS.contains(&w.as_str()))
        && !line.contains(['@', ';'])
}

/// The number that reviewers know a paper by, if a line only gives that:
/// `Submission #142`, `Paper ID 7`.
pub fn submission(line: &str) -> Option<String> {
    let words = tokens(line);
    let number = |w: &String| w.chars().all(|c| c.is_ascii_digit());
    let known = [
        "submission",
        "paper",
        "manuscript",
        "id",
        "no",
        "number",
        "nr",
        "einreichung",
        "soumission",
    ];
    let fits = (2..=5).contains(&words.len())
        && words.iter().filter(|w| number(w)).count() == 1
        && words
            .iter()
            .all(|w| number(w) || known.contains(&w.as_str()));
    words.into_iter().find(number).filter(|_| fits)
}

/// Whether a note is about equal contributions.
pub fn says_equal(text: &str) -> bool {
    let text = text.to_lowercase();
    [
        "contributed equally",
        "equal contribution",
        "equally contributed",
        "equal first",
        "co-first",
        "joint first",
        "gleichberechtigt",
        "gleichermaßen",
        "contribué à parts égales",
        "contribué également",
        "contribution égale",
        "contribuyeron por igual",
        "misma contribución",
    ]
    .iter()
    .any(|w| text.contains(w))
}

/// What a word that stands alone, over or beside its text, says about it:
/// the role of the piece that follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Head {
    Names,
    Place,
    Contact,
    Date,
}

const HEADS: &[(Head, &[&str])] = &[
    (
        Head::Names,
        &[
            "naam",
            "navn",
            "namn",
            "nimi",
            "jméno",
            "jméno a příjmení",
            "meno",
            "meno a priezvisko",
            "imię i nazwisko",
            "nume",
            "nume și prenume",
            "név",
            "nombre",
            "nombre y apellidos",
            "apellidos y nombre",
            "nome",
            "nome e cognome",
            "nome completo",
            "nom",
            "nom et prénom",
            "nom, prénom",
            "name, vorname",
            "vor- und nachname",
            "full name",
            "ad soyad",
            "adı soyadı",
            "adı ve soyadı",
            "имя",
            "фио",
            "ф. и. о.",
            "піб",
            "ime i prezime",
            "ime in priimek",
            "candidat",
            "candidate name",
            "student name",
            "name of student",
            "name of author",
            "author",
            "authors",
            "by",
            "bearbeiter",
            "bearbeiterin",
            "bearbeiter:innen",
            "bearbeitet von",
            "prepared by",
            "compiled by",
            "drawn up by",
            "investigator",
            "investigators",
            "opracował",
            "opracowała",
            "opracowali",
            "vypracoval",
            "vypracovala",
            "vypracovali",
            "realizado por",
            "elaborado por",
            "réalisé par",
            "rédigé par",
            "présenté par",
            "presentado por",
            "apresentado por",
            "a cura di",
            "autor",
            "autores",
            "autora",
            "autoras",
            "auteur",
            "auteurs",
            "autoren",
            "autorin",
            "autorinnen",
            "verfasser",
            "autore",
            "autori",
            "verfasserin",
            "verfasserinnen",
            "autor innen",
            "autor:innen",
            "autor*innen",
            "verfasser*innen",
            "författare",
            "forfatter",
            "forfattere",
            "tekijä",
            "tekijät",
            "yazar",
            "yazarlar",
            "autorzy",
            "autoři",
            "szerző",
            "szerzők",
            "autrice",
            "autrices",
            "autrici",
            "автори",
            "συγγραφείς",
            "tác giả",
            "저자",
            "penulis",
            "автор",
            "авторы",
            "выполнил",
            "выполнили",
            "作者",
            "著者",
            "name",
            "names",
            "candidato",
            "candidata",
            "candidate",
            "laureando",
            "laureanda",
            "student",
            "studente",
            "студент",
            "студентка",
            "étudiant",
            "étudiante",
            "submitted by the student",
            "words by",
            "text by",
            "story by",
            "data by",
            "photos by",
            "illustrated by",
            "research by",
            "reported by",
            "a paper by",
            "a report by",
            "report by",
            "a study by",
            "study by",
            "essay by",
            "analysis by",
            "bericht von",
            "an essay by",
            "written by",
            "prepared by",
            "írta",
            "írták",
            "készítette",
            "készítették",
            "napisał",
            "napisała",
            "napisali",
            "przygotował",
            "przygotowała",
            "napsal",
            "napsala",
            "zpracoval",
            "zpracovala",
            "kirjoittanut",
            "kirjoittaja",
            "kirjoittajat",
            "hazırlayan",
            "hazırlayanlar",
            "yazan",
            "skriven av",
            "skrevet av",
            "skrevet af",
            "utarbeidet av",
            "geschreven door",
            "opgesteld door",
            "scritto da",
            "redatto da",
            "escrito por",
            "redactado por",
            "écrit par",
            "întocmit de",
            "realizat de",
            "выполнила",
            "подготовил",
            "подготовила",
            "виконав",
            "виконала",
            "підготував",
            "vorgelegt von",
            "eingereicht von",
            "submitted by",
            "presented by",
            "présenté par",
            "présentée par",
            "soutenue par",
            "présentée et soutenue par",
            "rédigé par",
            "réalisé par",
            "presentada por",
            "elaborado por",
            "apresentada por",
            "erstellt von",
            "verfasst von",
            "presentado por",
            "presentata da",
            "apresentado por",
            "von",
            "par",
            "por",
            "investigators",
            "study team",
            "the authors",
            "about the authors",
            "research team",
        ],
    ),
    (
        Head::Place,
        &[
            "affiliation",
            "affiliations",
            "host",
            "host institution",
            "host organisation",
            "host organization",
            "home institution",
            "employer",
            "author affiliations",
            "author affiliation",
            "institution",
            "institutions",
            "organisation",
            "organization",
            "address",
            "addresses",
            "anschrift",
            "zugehörigkeit",
            "afiliación",
            "afiliaciones",
            "afiliação",
            "affiliazione",
            "afiliacja",
            "место работы",
            "pracoviště",
            "pracovisko",
            "afiliace",
            "afiliacje",
            "filiación",
            "filiações",
            "filiação",
            "affiliazioni",
            "affiliatie",
            "zugehörigkeiten",
            "tilknytning",
            "affiliering",
            "kurumlar",
            "المؤسسة",
            "đơn vị",
            "소속",
            "单位",
            "作者单位",
            "所属",
        ],
    ),
    (
        Head::Contact,
        &[
            "contact",
            "point of contact",
            "contact person",
            "contact email",
            "contact e-mail",
            "for correspondence",
            "author note",
            "author notes",
            "authors note",
            "contact information",
            "authors contact information",
            "author contact information",
            "contact details",
            "correspondence",
            "corresponding author",
            "corresponding authors",
            "address correspondence to",
            "autora de correspondencia",
            "autor de correspondencia",
            "auteur correspondant",
            "autrice correspondante",
            "korrespondierender autor",
            "korrespondierende autorin",
            "author for correspondence",
            "address for correspondence",
            "contact author",
            "correspondence to",
            "correspondence address",
            "e-mails",
            "e-mail",
            "email",
            "e-mails",
            "emails",
            "mail",
            "e-mail address",
            "email address",
            "electronic mail",
            "electronic mails",
            "electronic mail address",
            "electronic address",
            "courriel",
            "courriels",
            "mél",
            "correo",
            "correos",
            "correo electrónico",
            "correo-e",
            "correio eletrónico",
            "correio eletrônico",
            "posta elettronica",
            "indirizzo e-mail",
            "adres e-mail",
            "e-mailadres",
            "e-mail-adresse",
            "e-posta",
            "e-post",
            "sähköposti",
            "эл. почта",
            "электронная почта",
            "electronic addresses",
            "kontakt",
            "korrespondenz",
            "korrespondenzautor",
            "orcid",
            "contacto",
            "contato",
            "contatto",
            "contatti",
            "yhteystiedot",
            "контакт",
            "контакты",
            "для связи",
            "联系方式",
            "連絡先",
        ],
    ),
    (
        Head::Date,
        &[
            "date",
            "dates",
            "released",
            "release date",
            "date of issue",
            "issued",
            "datum",
            "fecha",
            "дата",
            "päiväys",
            "日期",
            "日付",
            "status",
            "version",
            "revision",
            "published",
            "last updated",
        ],
    ),
];

/// Recognises such a word.
pub fn head(text: &str) -> Option<Head> {
    if text.len() > 60 {
        return None;
    }
    let own = squeeze(text);
    let small = own.as_str();
    let text = own.to_lowercase().replace(['\'', '’'], "");
    let text = text.trim_matches(|c: char| !c.is_alphanumeric());
    let text = text
        .strip_suffix("(s)")
        .or(text.strip_suffix("(s"))
        .unwrap_or(text);
    // `door`, `przez` alone over the names; `Di` may be somebody.
    if [
        "di", "de", "av", "af", "door", "przez", "od", "napsal", "napisał",
    ]
    .contains(&small)
    {
        return Some(Head::Names);
    }
    HEADS
        .iter()
        .find(|(_, words)| words.contains(&text))
        .map(|(head, _)| *head)
}

/// `Authors: A. Bee, C. Dee`: the word, and where the rest begins.
pub fn head_prefix(line: &str) -> Option<(Head, usize)> {
    let start = line.len() - line.trim_start().len();
    let (at, mark) = line.char_indices().take(30).find(|(_, c)| *c == ':')?;
    let word = &line[start..at];
    // Words that say it only with a colon: `Data` is also a section.
    let weak = || {
        const PLACES: &[&str] = &[
            "főiskola",
            "egyetem",
            "kórház",
            "könyvtár",
            "múzeum",
            "ammattikorkeakoulu",
            "yliopisto",
            "opisto",
            "sairaala",
            "kirjasto",
            "museot",
            "vysoká",
            "szpital",
            "biblioteka",
            "høgskole",
            "høgskule",
            "högskola",
            "sjukhus",
            "sykehus",
            "hogskolen",
            "einrichtung",
            "institut",
            "institute",
            "department",
            "faculty",
            "university",
            "hochschule",
            "universität",
            "institución",
            "instituição",
            "istituto",
            "établissement",
            "instelling",
            "организация",
            "учреждение",
            "kurum",
        ];
        let word = squeeze(word).to_lowercase();
        match word.trim_matches(|c: char| !c.is_alphanumeric()) {
            "stand" | "data" | "dato" => Some(Head::Date),
            w if PLACES.contains(&w) => Some(Head::Place),
            _ => None,
        }
    };
    Some((head(word).or_else(weak)?, at + mark.len_utf8()))
}

/// Degrees and memberships behind a name.
const DEGREES: &[&str] = &[
    "acr",
    "ficon",
    "frics",
    "mrics",
    "jurdr",
    "fildr",
    "meddr",
    "tekndr",
    "ekondr",
    "jurkand",
    "filkand",
    "filmag",
    "civing",
    "jurlic",
    "fillic",
    "candjur",
    "candmag",
    "candmed",
    "candphil",
    "drjur",
    "drmed",
    "dring",
    "drrernat",
    "osb",
    "ofm",
    "sj",
    "op",
    "peng",
    "eurlng",
    "euring",
    "pgeo",
    "riba",
    "raia",
    "arb",
    "lcsw",
    "mimeche",
    "miet",
    "ieng",
    "mice",
    "mistructe",
    "cphys",
    "mrcp",
    "msci",
    "bed",
    "med",
    "bfa",
    "rgn",
    "cfa",
    "inż",
    "mgr",
    "hab",
    "канд",
    "наук",
    "біол",
    "биол",
    "філол",
    "филол",
    "істор",
    "истор",
    "юрид",
    "екон",
    "экон",
    "пед",
    "психол",
    "мед",
    "хім",
    "хим",
    "техн",
    "фіз",
    "физ",
    "політ",
    "полит",
    "jr",
    "sr",
    "ii",
    "iii",
    "iv",
    "phd",
    "drphil",
    "md",
    "msc",
    "bsc",
    "ma",
    "ms",
    "ba",
    "bs",
    "mph",
    "mphil",
    "dphil",
    "dsc",
    "scd",
    "pharmd",
    "dnp",
    "rn",
    "mba",
    "meng",
    "beng",
    "edd",
    "jd",
    "llm",
    "llb",
    "psyd",
    "mbbs",
    "mbchb",
    "mbbch",
    "frcp",
    "frcs",
    "dds",
    "dmd",
    "dvm",
    "mres",
    "magiur",
    "refiur",
    "assiur",
    "dipljur",
    "mjur",
    "driur",
    "magphil",
    "magtheol",
    "mtheol",
    "bcl",
    "mcl",
    "lld",
    "jsd",
    "sjd",
    "dlitt",
    "mlitt",
    "csc",
    "drsc",
    "ceng",
    "mla",
    "msw",
    "mha",
    "msn",
    "bsn",
    "np",
    "pt",
    "dpt",
    "facp",
    "facs",
    "faan",
    "habil",
    "cpa",
    "pe",
    "ieee",
    "esq",
    "ret",
    "mstat",
    "mpp",
    "mpa",
    "mfa",
    "aprn",
    "fnp",
    "cand",
];

/// Whether all of this only qualifies the name before it.
pub fn is_degree(text: &str) -> bool {
    const MEMBERS: &[&str] = &[
        "member", "fellow", "student", "senior", "life", "graduate", "ieee",
    ];
    let words = text.split_whitespace().map(|w| {
        let w = w.to_lowercase();
        w.chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
    });
    let words: Vec<String> = words.filter(|w| !w.is_empty()).collect();
    !words.is_empty()
        // `M. Sc.`
        && (words.len() == 2 && DEGREES.contains(&words.concat().as_str())
            || words.iter().all(|w| DEGREES.contains(&w.as_str()))
            // `prof. UZ`: of a university, behind the name
            || words.len() == 2
                && words[0] == "prof"
                && text.split(' ').next_back().is_some_and(|w| {
                    (2..=6).contains(&w.chars().count()) && w.chars().all(char::is_uppercase)
                })
            // `канд. біол. наук`
            || (2..=4).contains(&words.len())
                && ["канд", "кандидат", "доктор", "др"].contains(&words[0].as_str())
                && words.last().is_some_and(|w| w == "наук")
            // `Dipl.-Geogr.`
            || words.len() == 1 && words[0].starts_with("dipl") && text.contains('.')
            || words.len() >= 2 && words.iter().all(|w| MEMBERS.contains(&w.as_str())))
}

/// Whether some words are a grade in a society: `Senior Member, IEEE`.
pub fn is_membership(text: &str) -> bool {
    const GRADES: &[&str] = &[
        "member",
        "fellow",
        "student",
        "senior",
        "life",
        "graduate",
        "associate",
        "ieee",
    ];
    // `Member, LOS`, whatever the society is called
    let text = match text.rsplit_once(", ") {
        Some((grade, society))
            if (2..=6).contains(&society.trim().chars().count())
                && society.trim().chars().all(char::is_uppercase) =>
        {
            grade
        }
        _ => text,
    };
    let words = tokens(text);
    words.iter().any(|w| w == "member" || w == "fellow")
        && words.iter().all(|w| GRADES.contains(&w.as_str()))
}

/// Takes the title in front of a name off: `Prof. Dr.-Ing. Eva Moll`.
pub fn without_title(name: &str) -> &str {
    let name = name.trim_start();
    let name = post_before(name).map_or(name, |(_, name)| name);
    without_degree(name)
}

/// What somebody is, where a name may follow at once.
const WORK: &[&str] = &[
    "mitarbeiter",
    "mitarbeiterin",
    "rechtsanwalt",
    "rechtsanwältin",
    "fachanwalt",
    "fachanwältin",
    "notar",
    "notarin",
    "richter",
    "richterin",
    "staatsanwalt",
    "staatsanwältin",
    "oberstaatsanwalt",
    "oberstaatsanwältin",
    "steuerberater",
    "steuerberaterin",
    "rätin",
    "oberrat",
    "oberrätin",
    "assessor",
    "assessorin",
    "referendar",
    "referendarin",
    "rechtsreferendar",
    "rechtsreferendarin",
    "doktorand",
    "doktorandin",
    "assistentin",
    "assistent",
    "privatdozent",
    "privatdozentin",
    "dozent",
    "dozentin",
    "lehrbeauftragter",
    "lehrbeauftragte",
    "archivar",
    "archivarin",
    "oberarzt",
    "oberärztin",
    "assistenzarzt",
    "assistenzärztin",
    "ministerialdirigent",
    "ministerialdirigentin",
    "lecturer",
    "instructor",
    "attorney",
    "barrister",
    "solicitor",
    "advocate",
    "researcher",
    "engineer",
    "captain",
    "colonel",
    "lieutenant",
    "commander",
    "conférences",
    "professeur",
    "professeure",
    "avocat",
    "avocate",
    "magistrat",
    "magistrate",
    "notaire",
    "doctorant",
    "doctorante",
    "abogado",
    "abogada",
    "magistrado",
    "magistrada",
    "profesor",
    "profesora",
    "notario",
    "notaria",
    "ingeniero",
    "ingeniera",
    "doctorando",
    "doctoranda",
    "avvocato",
    "avvocata",
    "notaio",
    "professore",
    "professoressa",
    "dottorando",
    "dottoranda",
    "ricercatore",
    "ricercatrice",
    "advogado",
    "advogada",
    "professora",
    "doutorando",
    "doutoranda",
    "mestrando",
    "mestranda",
    "advocaat",
    "promovendus",
    "promovenda",
    "adwokat",
    "advokát",
    "advokátka",
    "advokat",
    "advokaat",
    "asistent",
    "asistentka",
    "адвокат",
    "доцент",
    "профессор",
    "аспирант",
    "аспирантка",
];

/// `Richterin am Landgericht`, `Fachanwalt für Mietrecht`: what somebody does,
/// told in its first words.
pub fn is_work(text: &str) -> bool {
    let words = tokens(text);
    let first = words.iter().take(2);
    words.len() <= 14 && first.clone().any(|w| WORK.contains(&w.as_str()))
}

/// `Wiss. Mitarbeiterin Dr. Ann Bee`, `Richter am Amtsgericht Cid Dee`: the
/// post in front of a name, and the name with its titles.
pub fn post_before(text: &str) -> Option<(&str, &str)> {
    // Names, too, or words for much else: only before a title.
    const RANK: &[&str] = &[
        "rat",
        "dean",
        "judge",
        "justice",
        "chair",
        "director",
        "head",
        "direktor",
        "direktorin",
        "leiter",
        "leiterin",
        "präsident",
        "präsidentin",
        "professor",
        "professorin",
        "fellow",
        "scientist",
        "curator",
        "major",
        "juge",
        "juez",
        "jueza",
        "giudice",
        "juiz",
        "juíza",
        "ra",
        "rain",
        "stud",
        "student",
        "studentin",
    ];
    let bare = |w: &str| -> String {
        let w = w.to_lowercase();
        w.chars().filter(|c| c.is_alphanumeric()).collect()
    };
    let titled = |rest: &str| without_degree(rest) != rest;
    let mut at = 0;
    let mut posted = false;
    let mut last = String::new();
    for (n, word) in text.split_whitespace().take(9).enumerate() {
        let start = at + text[at..].find(word)?;
        let rest = &text[start..];
        if n > 0 && posted {
            let sure = WORK.contains(&last.as_str()) || last.ends_with("rat") && last.len() > 5;
            // `Richter am Amtsgericht`, `Notar a. D.`
            let tail = last.ends_with("gericht") || last == "gerichtshof" || last == "d";
            let name = without_degree(rest);
            let name = name.split([',', '(']).next().unwrap_or_default().trim();
            let person = name.contains(' ')
                && name.split_whitespace().count() <= 5
                && name
                    .split_whitespace()
                    .all(|w| w.starts_with(char::is_uppercase) || PARTICLES.contains(&w))
                && !tokens(name).iter().any(|w| WORK.contains(&w.as_str()));
            if person && (titled(rest) || sure || tail) && is_bare_name(name) {
                return Some((text[..start].trim_end(), rest));
            }
        }
        // `Karl Richter, Bonn`: his name.
        if word.ends_with([',', ';', ':']) || word.contains(['(', '@']) {
            return None;
        }
        last = bare(word);
        let long = last.ends_with("rat") || last.ends_with("rätin");
        // Nobody's post begins with a title: `Dr. Ann Richter`.
        if n == 0 && titled(rest) && last != "professor" {
            return None;
        }
        posted |= n < 4
            && (WORK.contains(&last.as_str())
                || RANK.contains(&last.as_str())
                || long && last.chars().count() > 5);
        at = start + word.len();
    }
    None
}

/// Takes `Prof. Dr.-Ing.` off a name.
fn without_degree(name: &str) -> &str {
    const TITLES: &[&str] = &[
        "prof",
        "dr",
        "dring",
        "ing",
        "dipl",
        "dipling",
        "diplphys",
        "diplmath",
        "diplinform",
        "diplchem",
        "diplbiol",
        "diplpsych",
        "rer",
        "nat",
        "phil",
        "habil",
        "mag",
        "univprof",
        "pd",
        "privdoz",
        "oec",
        "pol",
        "iur",
        "theol",
        "sc",
        "techn",
        "mr",
        "mrs",
        "ms",
        "sir",
        "dame",
        "dott",
        "dottssa",
        "dra",
        "drs",
        "profa",
        "ir",
        "doc",
        "pan",
        "dhr",
        "profdr",
        "profdring",
        "drhabil",
        "hc",
        "assoc",
        "asst",
        "rev",
        "docent",
        "inż",
        "hab",
        "mgr",
        "проф",
        "др",
        "judr",
        "mudr",
        "phdr",
        "rndr",
        "paeddr",
        "doç",
        "öğr",
        "üyesi",
        "arş",
        "gör",
        "yrd",
        "uzm",
        "ктн",
        "дтн",
        "кфмн",
        "дфмн",
        "кэн",
        "дэн",
        "кюн",
        "дюн",
        "кфн",
        "дфн",
        "кин",
        "дин",
        "jur",
        "lic",
        "agr",
        "soc",
        "math",
        // `Conf. univ. dr. Ann Bee`, `Drd. Cid Dee`
        "conf",
        "lect",
        "asist",
        "univ",
        "drd",
        "канд",
        "докт",
        "доц",
        "акад",
    ];
    let mut rest = name.trim_start();
    while let Some((first, more)) = rest.split_once(char::is_whitespace) {
        let bare: String = first
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
        let full = [
            "prof",
            "professor",
            "dr",
            "sir",
            "dame",
            "mr",
            "mrs",
            "ms",
            "assoc",
            "asst",
            "mgr",
            "hab",
            "inż",
            "üyesi",
        ];
        let short = first.ends_with('.') || first.contains(".-") || full.contains(&bare.as_str());
        if !short || !TITLES.contains(&bare.as_str()) && bare != "professor" {
            break;
        }
        rest = more.trim_start();
    }
    rest
}

/// `Chair of Energy Finance` is a unit; `Chair of the Board` is somebody.
fn is_chair_unit(text: &str) -> bool {
    let words = tokens(text);
    let first = |n: usize, list: &[&str]| words.get(n).is_some_and(|w| list.contains(&w.as_str()));
    let people = [
        "the",
        "a",
        "department",
        "board",
        "committee",
        "commission",
        "council",
        "panel",
        "session",
        "society",
        "association",
    ];
    first(0, &["chair"])
        && first(1, &["of", "for"])
        && !words.iter().any(|w| people.contains(&w.as_str()))
}

/// Whether a line names a post rather than a person: `Associate Professor of
/// Acoustics`, `Postdoctoral Fellow`.
pub fn is_post(text: &str) -> bool {
    const POSTS: &[&str] = &[
        "professor",
        "professorin",
        "mitarbeiter",
        "mitarbeiterin",
        "ingenieur",
        "ingenieurin",
        "wissenschaftler",
        "wissenschaftlerin",
        "leiter",
        "leiterin",
        "ingeniero",
        "ingeniera",
        "ingénieur",
        "ingénieure",
        "ingegnere",
        "üyesi",
        "gör",
        "görevlisi",
        "profesor",
        "profesora",
        "professeur",
        "fellow",
        "lecturer",
        "researcher",
        "student",
        "scientist",
        "engineer",
        "director",
        "curator",
        "keeper",
        "reader",
        "candidate",
        "postdoc",
        "librarian",
        "manager",
        "head",
        "doctorant",
        "doctorante",
        "doktorand",
        "doktorandin",
        "доцент",
        "профессор",
        "аспирант",
        "independent",
        "analyst",
        "consultant",
        "assistant",
        "associate",
        "investigator",
        "investigators",
        "statistician",
        "partner",
        "coordinator",
        "chair",
        "lead",
        "doutoranda",
        "doutorando",
        "mestranda",
        "mestrando",
        "professora",
        "pesquisador",
        "pesquisadora",
        "docente",
        "investigador",
        "investigadora",
        "becario",
        "becaria",
        "dottoranda",
        "dottorando",
        "ricercatore",
        "ricercatrice",
        "chercheur",
        "chercheuse",
        "adjunktus",
        "docens",
        "tanársegéd",
        "doktorandusz",
        "docent",
        "аспірант",
        "аспірантка",
        "професор",
        "avocat",
        "avocate",
        "advokát",
        "advokátka",
        "avvocato",
        "abogado",
        "abogada",
        "freelance",
        "freelancer",
        "freiberuflich",
        "clerk",
    ];
    // `Doutor em Física (UFCY)`
    const GRADES: &[&str] = &[
        "doutor",
        "doutora",
        "mestre",
        "mestra",
        "doctor",
        "doctora",
        "licenciado",
        "licenciada",
        "graduado",
        "graduada",
        "bacharel",
        "especialista",
        "máster",
        "magíster",
        "ingeniero",
        "ingeniera",
    ];
    let words = tokens(text);
    if words.len() <= 3 && is_role(text) {
        return true;
    }
    // `Ingenieurbüro Bee & Partner`
    if let [.., joint, "partner" | "partners"] = text
        .split_whitespace()
        .map(|w| if w == "Partner" { "partner" } else { w })
        .collect::<Vec<_>>()
        .as_slice()
    {
        if matches!(*joint, "&" | "und" | "and" | "og" | "och" | "en") {
            return false;
        }
    }
    if words.len() > 1
        && words.len() <= 16
        && words.first().is_some_and(|w| GRADES.contains(&w.as_str()))
        && matches!(words[1].as_str(), "em" | "en" | "in" | "of" | "de" | "por")
    {
        return true;
    }
    // `Maîtresse de conférences en histoire`
    let french = [
        "maître",
        "maîtresse",
        "chargé",
        "chargée",
        "directeur",
        "directrice",
    ];
    if let [first, of, what, ..] = words.as_slice() {
        let work = [
            "conférences",
            "recherche",
            "recherches",
            "cours",
            "enseignement",
        ];
        if words.len() <= 12
            && french.contains(&first.as_str())
            && (of == "de" || of == "d")
            && work.contains(&what.as_str())
        {
            return true;
        }
    }
    if is_independent(text) && !text.contains(' ') {
        return false;
    }
    if is_chair_unit(text) {
        return false;
    }
    let post = |w: Option<&String>| w.is_some_and(|w| POSTS.contains(&w.as_str()));
    let inside = words.iter().any(|w| POSTS.contains(&w.as_str())) && text.contains(" of ");
    words.len() <= 12 && (post(words.first()) || post(words.last()) || inside)
}

/// Whether a line gives a number to call or a room to knock at.
pub fn is_phone(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "phone",
        "telephone",
        "tel",
        "fax",
        "mobile",
        "telefon",
        "teléfono",
        "téléphone",
        "telefono",
        "tlf",
        "тел",
        "телефон",
        "room",
    ];
    let words = tokens(text);
    // `+47 555 0100`
    let digits = text.chars().filter(char::is_ascii_digit).count();
    if (8..=15).contains(&digits)
        && text.trim().starts_with(['+', '('])
        && !text.contains(char::is_alphabetic)
    {
        return true;
    }
    words.len() <= 20
        && words.iter().any(|w| WORDS.contains(&w.as_str()))
        && text.chars().filter(char::is_ascii_digit).count() >= 3
}

/// Whether a line is running text of the author's: a sentence that tells
/// nothing about journals, rights, versions or who may read it.
pub fn is_prose(text: &str) -> bool {
    const VENUE: &[&str] = &[
        "submitted",
        "submission",
        "journal",
        "proceedings",
        "conference",
        "workshop",
        "published",
        "publisher",
        "editor",
        "editors",
        "reviewer",
        "reviewers",
        "issn",
        "isbn",
        "doi",
        "volume",
        "thesis",
        "dissertation",
        "supervisor",
        "copyright",
        "licence",
        "license",
        "licensed",
        "copies",
        "eingereicht",
        "zeitschrift",
        "herausgeber",
        "verlag",
        "soumis",
        "soumise",
        "revue",
        "éditeur",
        "enviado",
        "revista",
        "rivista",
        "inviato",
        "manuscript",
        "article",
        "corresponding",
        "correspondence",
    ];
    let words = tokens(text);
    let small = text
        .split_whitespace()
        .filter(|w| w.starts_with(char::is_lowercase))
        .count();
    // Verses end without a full stop.
    let verses = words.len() >= 8
        && small * 4 >= words.len() * 3
        && !is_place(text)
        && !text.contains(|c: char| c.is_ascii_digit());
    words.len() >= 5
        && (is_sentence(text) || verses)
        && !text.contains(['@', '©'])
        && !text.contains("://")
        && !words.iter().any(|w| VENUE.contains(&w.as_str()))
        && !is_licence(text)
        && !is_permission(text)
        && !is_about_version(text)
        && !is_citation(text)
        && !is_kind_of_text(text)
        && !says_removed(text)
        && lead(text).is_none()
        && head(text).is_none()
}

/// Whether a line devotes the paper to somebody.
pub fn is_dedication(text: &str) -> bool {
    let lower = text.to_lowercase();
    let starts = [
        "to the memory",
        "in memory of",
        "in memoriam",
        "dedicated to",
        "this paper is dedicated",
        "this article is dedicated",
        "this work is dedicated",
        "we dedicate this",
        "the authors dedicate",
        "to my ",
        "to our ",
        "für meine",
        "für unsere",
        "zum gedenken",
        "dem andenken",
        "gewidmet",
        "à la mémoire",
        "à mon ",
        "à ma ",
        "à mes ",
        "dédié",
        "a la memoria",
        "a mi ",
        "a mis ",
        "dedicado",
        "alla memoria",
        "памяти",
        "посвящается",
        "in honor of",
        "in honour of",
        "for my ",
    ];
    tokens(text).len() <= 30 && starts.iter().any(|s| lower.trim_start().starts_with(s))
}

/// Whether a line is the street, the box or the town of an address.
pub fn is_street(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "box",
        "postbus",
        "postfach",
        "bp",
        "apartado",
        "street",
        "road",
        "avenue",
        "ave",
        "strasse",
        "straße",
        "str",
        "rue",
        "via",
        "calle",
        "ул",
        "просп",
        "проспект",
        "prospekt",
        "campus",
        "drive",
        "lane",
        "boulevard",
        "blvd",
        "plaza",
        "place",
        "weg",
        "laan",
        "straat",
        "gatan",
        "vej",
        "улица",
        "building",
        "quai",
        "allee",
    ];
    let words = tokens(text);
    let number = |w: &String| {
        let digits = w.chars().filter(char::is_ascii_digit).count();
        digits >= 1 && w.chars().count() <= 8
    };
    let street = words
        .iter()
        .any(|w| WORDS.contains(&w.as_str()) || w.ends_with("straße"));
    let code = words.iter().any(|w| {
        let digits = w.chars().filter(char::is_ascii_digit).count();
        (4..=6).contains(&digits) && digits == w.chars().count()
    });
    words.len() <= 14
        && words.len() >= 2
        && (street && words.iter().any(number) || code && words.len() <= 8)
        && date(text).is_none()
        && !text.contains('@')
        && !is_version(text)
}

const PARTICLES: &[&str] = &[
    "de", "da", "do", "dos", "das", "di", "del", "della", "der", "den", "des", "du", "la", "le",
    "van", "von", "vom", "zu", "zur", "ten", "ter", "el", "al", "bin", "ibn", "ben", "af", "av",
    "y", "e", "und", "st", "san", "op", "'t", "‘t", "’t", "ní", "ó", "zum", "d", "l", "al-",
    "dalla", "dello", "na",
];

/// `Anmerkung zu …`, `A Reply to …`, `Comment on …`: what a text is about.
pub fn is_remark(text: &str) -> bool {
    const WHAT: &[&str] = &[
        "anmerkung",
        "anmerkungen",
        "besprechung",
        "zugleich",
        "buchbesprechung",
        "kommentar",
        "comment",
        "comments",
        "note",
        "notes",
        "review",
        "reply",
        "response",
        "rejoinder",
        "commentary",
        "remarks",
        "rezension",
        "erwiderung",
        "replik",
        "entgegnung",
        "nota",
        "note",
        "comentario",
        "commentaire",
        "réponse",
        "recensione",
        "commento",
        "risposta",
        "respuesta",
        "reseña",
        "glosse",
        "glosa",
        "glossa",
        "essay",
        "zugleich",
        "beitrag",
    ];
    const THEN: &[&str] = &[
        "zu",
        "zum",
        "zur",
        "auf",
        "on",
        "to",
        "of",
        "a",
        "sur",
        "sobre",
        "sous",
        "su",
        "al",
        "alla",
        "à",
        "au",
        "do",
        "ein",
        "über",
        "zum",
        "von",
        "vom",
        "besprechung",
        "anmerkung",
    ];
    let words = tokens(text);
    let from = usize::from(words.first().is_some_and(|w| w == "a" || w == "eine"));
    let first = words.get(from).is_some_and(|w| WHAT.contains(&w.as_str()));
    first
        && words
            .get(from + 1)
            .is_some_and(|w| THEN.contains(&w.as_str()))
}

/// What a part of an address says that is no place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beside {
    /// What somebody is: `Master baker`, `Winner of the Fox Prize`.
    Person,
    /// What belongs to the paper: `Curso 2021/2022`, `With 4 Figures`.
    Paper,
}

/// `Supervised by Prof. A. Bee`, `sous la direction de …`
pub fn is_led(part: &str) -> bool {
    const LED: &[&str] = &[
        "with the help of",
        "with help from",
        "with the assistance of",
        "mit hilfe von",
        "unter mitarbeit von",
        "unter mitwirkung von",
        "avec la collaboration de",
        "avec l’aide de",
        "con la colaboración de",
        "con la collaborazione di",
        "with an afterword",
        "with a foreword",
        "with a preface",
        "with an introduction",
        "with a contribution",
        "with contributions",
        "with an appendix",
        "with illustrations",
        "with photographs",
        "with drawings",
        "translated by",
        "edited by",
        "foreword by",
        "afterword by",
        "illustrated by",
        "mit einem nachwort",
        "mit einem vorwort",
        "mit einem anhang",
        "mit einem beitrag",
        "herausgegeben von",
        "aus dem",
        "avec une préface",
        "avec une postface",
        "traduit",
        "con un prólogo",
        "con un epílogo",
        "con un'appendice",
        "con una prefazione",
        "sous la direction",
        "sous la supervision",
        "sous l’encadrement",
        "supervised by",
        "under the supervision",
        "under the guidance",
        "betreut von",
        "unter der leitung",
        "unter anleitung",
        "bajo la dirección",
        "dirigé par",
        "dirigée par",
        "dirigido por",
        "dirigida por",
        "supervisor",
        "supervisors",
        "tutor",
        "tutora",
        "relatore",
        "relatrice",
        "promotor",
        "directeur de",
        "directrice de",
        "sotto la guida",
        "orientador",
        "orientadora",
        "pod kierunkiem",
        "vedoucí práce",
    ];
    let lower = part.trim().to_lowercase();
    LED.iter().any(|w| lower.starts_with(w))
}

/// `Mestre em História pela Universidade de Serra Clara`: where somebody
/// studied, not where he works.
pub fn is_graduate(text: &str) -> bool {
    const WHO: &[&str] = &[
        "mestre",
        "mestra",
        "doutor",
        "doutora",
        "bacharel",
        "licenciado",
        "licenciada",
        "graduado",
        "graduada",
        "doctor",
        "doctora",
        "máster",
        "magíster",
        "laureato",
        "laureata",
        "dottore",
        "dottoressa",
        "docteur",
        "docteure",
        "absolvent",
        "absolventin",
        "absolwent",
        "absolwentka",
        "graduate",
        "alumnus",
        "alumna",
        "licencié",
        "licenciée",
        "diplômé",
        "diplômée",
        "diplomado",
        "diplomada",
        "выпускник",
        "выпускница",
    ];
    let first = tokens(text).into_iter().next().unwrap_or_default();
    WHO.contains(&first.as_str())
}

/// `Commissioned by the Oakmoor Civic Trust`, `Funded by …`, `Based in Lima`:
/// what was done to the paper, not where somebody works.
fn is_done_by(text: &str) -> bool {
    const FOR: &[&str] = &[
        "in opdracht van ",
        "im auftrag ",
        "på oppdrag ",
        "på uppdrag ",
        "på bestilling ",
        "à la demande ",
        "por encargo ",
        "su incarico ",
        "na zlecenie ",
        "a pedido ",
        "toimeksiantaja",
        "på vegne af ",
    ];
    let small = text.to_lowercase();
    if FOR.iter().any(|w| small.starts_with(w)) {
        return true;
    }
    let mut words = text.split(' ').map(str::to_lowercase);
    let first = words.next().unwrap_or_default();
    let second = words.next().unwrap_or_default();
    const LINKS: &[&str] = &[
        "by", "for", "with", "in", "at", "to", "from", "under", "on", "von", "für", "par", "pour",
        "por", "para", "da", "per", "door", "voor", "av", "af", "för", "przez", "dla",
    ];
    const DONE: &[&str] = &[
        "gefördert",
        "finanziert",
        "beauftragt",
        "commandé",
        "financé",
        "soutenu",
        "financiado",
        "encargado",
        "apoyado",
        "patrocinado",
        "finanziato",
        "commissionato",
        "gefinancierd",
        "finansierad",
        "finansieret",
        "sfinansowano",
    ];
    let done = first.chars().count() > 4 && first.ends_with("ed") || DONE.contains(&first.as_str());
    done && LINKS.contains(&second.as_str())
}

const SEASONS: &[&str] = &[
    "våren",
    "hösten",
    "høsten",
    "sommaren",
    "sommeren",
    "vintern",
    "vinteren",
    "podzim",
    "jaro",
    "léto",
    "zima",
    "spring",
    "summer",
    "autumn",
    "fall",
    "winter",
    "frühjahr",
    "sommer",
    "herbst",
    "printemps",
    "été",
    "automne",
    "hiver",
    "primavera",
    "verano",
    "otoño",
    "invierno",
    "estate",
    "autunno",
    "inverno",
    "outono",
    "wiosna",
    "lato",
    "jesień",
    "vår",
    "sommar",
    "höst",
    "vinter",
    "efterår",
    "forår",
    "høst",
    "kevät",
    "kesä",
    "syksy",
    "talvi",
    "lente",
    "zomer",
    "herfst",
    "весна",
    "лето",
    "осень",
    "літо",
    "осінь",
];

/// `våren 2020`
pub fn is_season(text: &str) -> bool {
    let list = tokens(text);
    let year = |w: &String| w.len() == 4 && w.parse::<i32>().is_ok();
    matches!(list.as_slice(), [season, y] if SEASONS.contains(&season.as_str()) && year(y))
}

/// `Lužany 2018`, `Lindach, May 2021`: where and when a thesis was handed in.
pub fn is_imprint(text: &str) -> bool {
    let list = tokens(text);
    let year =
        |w: &String| w.len() == 4 && w.parse::<i32>().is_ok_and(|y| (1900..2100).contains(&y));
    let town = text.split([',', ' ']).next().unwrap_or_default();
    let month = list.len() == 3
        && (MONTHS.contains(&list[1].as_str()) || SEASONS.contains(&list[1].as_str()));
    list.last().is_some_and(year)
        && (list.len() == 2 || month)
        && town.chars().count() > 2
        && town.starts_with(char::is_uppercase)
        && town.chars().skip(1).all(|c| c.is_lowercase() || c == '-')
}

/// `(revised edition)`, `Zweite Auflage`
fn is_edition(text: &str) -> bool {
    const WHAT: &[&str] = &[
        "edition", "auflage", "édition", "edición", "edizione", "edição", "upplaga", "utgave",
        "udgave", "wydanie", "vydání", "reprint",
    ];
    let list = tokens(text);
    list.len() <= 4 && list.last().is_some_and(|w| WHAT.contains(&w.as_str()))
}

/// `J.D. 2022, Tarnbridge Law School; B.A. 2018, Oakmoor College`: where
/// somebody studied.
pub fn is_vita(text: &str) -> bool {
    let first = text.split(',').next().unwrap_or_default().trim();
    let Some((degree, year)) = first.rsplit_once([' ', '(']) else {
        return false;
    };
    let year = year.trim_end_matches(')');
    is_degree(degree.trim()) && year.len() == 4 && year.parse::<i32>().is_ok()
}

/// `Sag nr. 2018-44`, `Case No. 12`
fn is_number(text: &str) -> bool {
    let list: Vec<&str> = text.split_whitespace().collect();
    let sign = |w: &&str| {
        let w = w.trim_end_matches([':', '.']).to_lowercase();
        [
            "nr", "no", "núm", "n°", "nº", "№", "č", "nummer", "number", "ref",
        ]
        .contains(&w.as_str())
    };
    let report = [
        "Report",
        "Bericht",
        "Rapport",
        "Informe",
        "Memo",
        "Raport",
        "Relatório",
    ];
    let sign = |w: &&str| sign(w) || report.contains(w);
    let digits = list
        .last()
        .is_some_and(|w| w.contains(|c: char| c.is_ascii_digit()));
    (2..=4).contains(&list.len())
        && digits
        && list.iter().any(sign)
        && !text.contains(',')
        && !is_place(text)
}

/// `27 pages, 6 figures`
fn is_extent(text: &str) -> bool {
    const OF: &[&str] = &[
        "page",
        "pages",
        "pp",
        "figure",
        "figures",
        "table",
        "tables",
        "words",
        "seiten",
        "abbildungen",
        "tabellen",
        "wörter",
        "páginas",
        "figuras",
        "tablas",
        "tabelas",
        "mots",
        "planches",
        "tableaux",
        "pagine",
        "figure",
        "tabelle",
        "sidor",
        "sider",
        "stron",
        "references",
        "appendices",
        "appendix",
        "plates",
        "maps",
    ];
    let mut parts = text
        .split([',', ';', '+', '·'])
        .filter(|p| !p.trim().is_empty());
    let mut some = false;
    let all = parts.all(|part| {
        some = true;
        let list = tokens(part);
        let number = list
            .first()
            .is_some_and(|w| w.starts_with(|c: char| c.is_ascii_digit()));
        number && list.len() <= 3 && list.last().is_some_and(|w| OF.contains(&w.as_str()))
    });
    some && all
}

/// Tells `Avocate au barreau de Lyon` or `Class of 2025` from a place.
pub fn beside_place(part: &str) -> Option<Beside> {
    const TERMS: &[&str] = &[
        "vårterminen",
        "höstterminen",
        "vårsemester",
        "høstsemester",
        "forårssemester",
        "efterårssemester",
        "trimestre",
        "semestru",
        "semestr",
        "semestrul",
        "studiejaar",
        "schooljaar",
        "lukuvuosi",
        "class",
        "year",
        "term",
        "semester",
        "semestre",
        "année",
        "curso",
        "anno",
        "ano",
        "studienjahr",
        "wintersemester",
        "sommersemester",
        "ws",
        "ss",
        "sose",
        "wise",
        "academic",
        "matrikel",
        "jahrgang",
        "promotion",
        "läsår",
        "rok",
    ];
    const WITH: &[&str] = &["with", "mit", "avec", "con", "com", "met", "med", "s", "z"];
    const WON: &[&str] = &[
        "winner",
        "recipient",
        "awardee",
        "laureate",
        "preisträger",
        "preisträgerin",
        "lauréat",
        "lauréate",
        "ganador",
        "ganadora",
        "vincitore",
        "vincitrice",
        "trainee",
        "alumnus",
        "alumna",
        "mitglied",
        "member",
        "membre",
        "miembro",
        "membro",
    ];
    const DOES: &[&str] = &[
        "baker",
        "cartographer",
        "journalist",
        "photographer",
        "architect",
        "translator",
        "artist",
        "pilot",
        "farmer",
        "nurse",
        "midwife",
        "teacher",
        "beekeeper",
        "carpenter",
        "gardener",
        "farrier",
        "smith",
        "historian",
        "geologist",
        "botanist",
        "archivist",
        "musician",
        "luthier",
        "barreau",
        "bar",
        "kartograph",
        "kartografin",
        "journalistin",
        "lehrer",
        "lehrerin",
        "imker",
        "imkerin",
    ];
    const LEARNED: &[&str] = &[
        "adjunktus",
        "docens",
        "tanársegéd",
        "tanár",
        "professzor",
        "doktorandusz",
        "hallgató",
        "adiunkt",
        "doktorant",
        "doktorantka",
        "асистент",
        "аспірант",
        "аспірантка",
        "доцент",
        "профессор",
        "професор",
    ];
    let part = part.trim();
    // `BSc Environmental Science`
    const COURSES: &[&str] = &["bsc", "msc", "ba", "ma", "beng", "meng"];
    if let Some((first, more)) = tokens(part).split_first() {
        let digits = part.contains(|c: char| c.is_ascii_digit());
        let named =
            !digits && !more.is_empty() && !is_place(part) && !is_role(part) && !is_degree(part);
        if COURSES.contains(&first.as_str()) && named {
            return Some(Beside::Paper);
        }
    }
    if is_season(part) {
        return Some(Beside::Paper);
    }
    if is_independent(part) {
        return None;
    }
    let list = tokens(part);
    let first = list.first()?.as_str();
    // `Version 3`, `Revision B`
    const STATE: &[&str] = &[
        "version", "revision", "rev", "draft", "fassung", "versión", "versione", "v", "entwurf",
        "preprint", "stand", "rév", "borrador", "bozza", "wersja", "versão",
    ];
    if (2..=3).contains(&list.len()) && STATE.contains(&first) && list[1].chars().count() <= 4 {
        return Some(Beside::Paper);
    }
    if is_independent(part) {
        return None;
    }
    if is_led(part)
        || is_extent(part)
        || is_done_by(part)
        || is_imprint(part)
        || is_edition(part)
        || is_number(part)
    {
        return Some(Beside::Paper);
    }
    if list.len() < 5 && LEARNED.contains(&list.last()?.as_str()) {
        return Some(Beside::Person);
    }
    let digit = |w: &String| w.contains(|c: char| c.is_ascii_digit());
    // `BSc Environmental Science`
    let course = is_degree(part.split(' ').next()?)
        && !is_name(without_title(part))
        && list.len() > 1
        && !is_place(part);
    // `Ph.D. Candidate`
    const STUDY: [&str; 6] = [
        "student",
        "candidate",
        "researcher",
        "fellow",
        "scholar",
        "kandidat",
    ];
    if course && (is_post(part) || STUDY.contains(&list.last()?.as_str())) {
        return Some(Beside::Person);
    }
    if list.iter().any(|w| TERMS.contains(&w.as_str())) && list.iter().any(digit)
        || WITH.contains(&first) && list.get(1).is_some_and(digit)
        || course
        || is_occasion(part)
    {
        return Some(Beside::Paper);
    }
    let own = WON.contains(&first) && list.len() > 2;
    let trade = |w: &String| DOES.contains(&w.as_str());
    let does = (2..=6).contains(&list.len()) && list.last().is_some_and(trade)
        || list.len() < 8 && WORK.contains(&first) && !is_place(part)
        || list.len() < 8 && first == "avocate"
        || first == "avocat";
    // `Research Fellow` is a post, `Studio of the Director` is none.
    let post =
        is_post(part) && !is_place(part) && !is_firm(part) && !is_unit(part) || is_role(part);
    (own || does || post || is_degree(part)).then_some(Beside::Person)
}

/// `Talk Given at the Winter School`, `Draft for the Spring Meeting`: what a
/// text was made for.
pub fn is_occasion(text: &str) -> bool {
    const WHAT: &[&str] = &[
        "talk",
        "lecture",
        "paper",
        "poster",
        "keynote",
        "seminar",
        "tutorial",
        "draft",
        "manuscript",
        "prepared",
        "presented",
        "submitted",
        "delivered",
        "report",
        "study",
        "essay",
        "contribution",
        "vortrag",
        "referat",
        "beitrag",
        "entwurf",
        "vorgelegt",
        "conférence",
        "communication",
        "ponencia",
        "conferencia",
        "comunicación",
        "borrador",
        "relazione",
        "intervento",
        "bozza",
        "comunicação",
        "referát",
        "föredrag",
        "foredrag",
    ];
    const THEN: &[&str] = &[
        "given",
        "presented",
        "read",
        "delivered",
        "held",
        "prepared",
        "written",
        "submitted",
        "for",
        "at",
        "to",
        "gehalten",
        "für",
        "auf",
        "beim",
        "am",
        "zum",
        "zur",
        "im",
        "présentée",
        "présenté",
        "pour",
        "lors",
        "au",
        "presentada",
        "leída",
        "para",
        "en",
        "presentata",
        "presentato",
        "per",
        "al",
        "tenuta",
        "apresentada",
        "vid",
        "ved",
        "till",
    ];
    let words = tokens(text);
    let first = words.first().is_some_and(|w| WHAT.contains(&w.as_str()));
    // `Seminar für Philosophie` is where people work.
    let house = words.first().is_some_and(|w| w == "seminar")
        && matches!(words.get(1).map(String::as_str), Some("for" | "für" | "of"))
        && !text.contains(|c: char| c.is_ascii_digit());
    first && !house && words.get(1).is_some_and(|w| THEN.contains(&w.as_str()))
}

/// `HARKZ01`, `s1948372`: letters and a number that a register gave somebody.
pub fn is_person_code(text: &str) -> bool {
    let text = text.trim().trim_matches(['(', ')', '[', ']', '.']);
    // `Matr.-Nr. 448812`, `Student ID: 20214711`
    const NUMBER: &[&str] = &[
        "matr nr",
        "matrikelnummer",
        "matrikelnr",
        "matrikel nr",
        "mat nr",
        "student id",
        "student no",
        "student number",
        "id no",
        "matricola",
        "matrícula",
        "studentnummer",
        "studienummer",
        "numéro étudiant",
        "n étudiant",
        "nr albumu",
        "candidate number",
        "学号",
        "学籍番号",
        "학번",
    ];
    let list = tokens(text);
    if let Some((number, sign)) = list.split_last() {
        let digits = number.chars().filter(char::is_ascii_digit).count();
        if digits >= 4 && NUMBER.contains(&sign.join(" ").as_str()) {
            return true;
        }
    }
    let digits = text.chars().filter(char::is_ascii_digit).count();
    let first = text.chars().next();
    text.is_ascii()
        && (5..=16).contains(&text.len())
        && first.is_some_and(|c| c.is_ascii_alphabetic())
        && text.chars().all(|c| c.is_ascii_alphanumeric())
        && text.ends_with(|c: char| c.is_ascii_digit())
        && digits >= 2
        && text.trim_end_matches(|c: char| c.is_ascii_digit()).len() + digits == text.len()
}

/// Two sentences or more in which most words are small.
pub fn is_talk(text: &str) -> bool {
    let words = text
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphabetic()));
    let (small, large): (Vec<char>, Vec<char>) = words.partition(|c| c.is_lowercase());
    let ends = text.matches(['.', '?', '!']).count();
    let stop = text.trim_end().ends_with(['.', '?', '!']);
    small.len() > 2 * large.len() && ends > 1 && stop && is_with(text).is_none()
}

/// Whether a sentence in a note on somebody tells something: whom he thanks,
/// who helped, whose the mistakes are. It may name any number of houses and is
/// no address.
pub fn tells(text: &str) -> bool {
    /// Thanks, mistakes and opinions.
    const ABOUT: &[&str] = &[
        "thanks",
        "indebted",
        "error",
        "errors",
        "mistake",
        "mistakes",
        "views",
        "opinions",
        "disclaimer",
        "dank",
        "fehler",
        "ansichten",
        "meinung",
        "meinungen",
        "merci",
        "erreur",
        "erreurs",
        "opinions",
        "gracias",
        "errores",
        "opiniones",
        "grazie",
        "errori",
        "errore",
        "opinioni",
        "obrigado",
        "obrigada",
        "erro",
        "erros",
        "opiniões",
        "fout",
        "fouten",
        "mening",
        "meningen",
        "tack",
        "takk",
        "tak",
        "fel",
        "åsikter",
        "åsikterna",
        "feil",
        "fejl",
        "podziękowania",
        "błędy",
        "poglądy",
        "opinie",
        "díky",
        "chyby",
        "спасибо",
        "ошибки",
        "kiitos",
        "virheet",
        "hatalar",
    ];
    /// Words that only a sentence has, small.
    const VERBS: &[&str] = &[
        // English
        "is",
        "was",
        "are",
        "were",
        "has",
        "have",
        "had",
        "does",
        "did",
        "will",
        "would",
        "may",
        "must",
        "gave",
        "read",
        "made",
        "drew",
        "wrote",
        "found",
        "helped",
        "checked",
        "provided",
        "assisted",
        "offered",
        "suggested",
        "commented",
        "contributed",
        "served",
        "remain",
        "remains",
        "belong",
        "belongs",
        "reflect",
        "reflects",
        "represent",
        "represents",
        "applies",
        "apply",
        "bind",
        "binds",
        "owe",
        "owes",
        "my",
        "me",
        "mine",
        "our",
        "we", // German
        "ist",
        "sind",
        "war",
        "waren",
        "hat",
        "haben",
        "habe",
        "wurde",
        "wurden",
        "half",
        "halfen",
        "gab",
        "gaben",
        "gibt",
        "geben",
        "lasen",
        "danke",
        "danken",
        "dankt",
        "gilt",
        "gehen",
        "geht",
        "spiegeln",
        "spiegelt",
        "stammen",
        "stammt",
        "verantwortet",
        "ich",
        "wir",
        "meine",
        "meinen",
        "meiner",
        "mein",
        "nicht", // French
        "est",
        "sont",
        "ont",
        "était",
        "fut",
        "sera",
        "relu",
        "dessiné",
        "aidé",
        "fourni",
        "fournit",
        "remercie",
        "remercient",
        "engagent",
        "engage",
        "reflètent",
        "reflète",
        "appartiennent",
        "miennes",
        "miens",
        "mes",
        "mon",
        "je",
        "nous",
        "ne",
        "que",
        "qui",
        // Spanish and Portuguese
        "es",
        "son",
        "fue",
        "fueron",
        "ha",
        "han",
        "he",
        "agradezco",
        "agradece",
        "ayudó",
        "prestó",
        "leyó",
        "revisó",
        "reflejan",
        "representan",
        "quedan",
        "mis",
        "míos",
        "mío",
        "é",
        "são",
        "foi",
        "foram",
        "tem",
        "têm",
        "agradeço",
        "agradece",
        "prestou",
        "ajudou",
        "leu",
        "refletem",
        "vinculam",
        "meus",
        "minha",
        "não",
        "que", // Italian
        "è",
        "sono",
        "hanno",
        "ho",
        "ringrazio",
        "ringrazia",
        "fornì",
        "lesse",
        "impegnano",
        "riflettono",
        "resta",
        "restano",
        "miei",
        "mio",
        "mia",
        "che", // Dutch
        "zijn",
        "heeft",
        "hebben",
        "werd",
        "hielp",
        "gaf",
        "komen",
        "komt",
        "binden",
        "mijn",
        "mijne",
        "ik",
        "niet", // Scandinavian
        "är",
        "var",
        "har",
        "hjälpte",
        "läste",
        "tackar",
        "takker",
        "mina",
        "mine",
        "jag",
        "jeg",
        "inte",
        "ikke", // Slavic
        "jest",
        "są",
        "był",
        "była",
        "pomógł",
        "pomogła",
        "dziękuję",
        "obciążają",
        "moje",
        "nie",
        "jsou",
        "děkuji",
        "это",
        "благодарю",
        "помог",
        "помогла",
        "мои",
        "не",
    ];
    let words: Vec<&str> = text
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .collect();
    if says_thanks(text) || tokens(text).iter().any(|w| ABOUT.contains(&w.as_str())) {
        return true;
    }
    let small = |w: &&str| w.chars().all(char::is_lowercase);
    let opens = words[..words.len().min(1)].iter().map(|w| w.to_lowercase());
    // `Agradezco a …`, but not `Es` or `Van`
    if opens
        .clone()
        .any(|w| w.chars().count() > 4 && VERBS.contains(&w.as_str()))
    {
        return true;
    }
    // `n’engagent`, `m'appartient`
    let bare = |w: &str| w.rsplit(['\'', '’']).next().unwrap_or(w).to_string();
    if words.iter().filter(|w| small(w)).any(|w| VERBS.contains(w))
        || words.iter().any(|w| {
            let own = bare(w);
            let cut = own.len() < w.len();
            cut && small(&own.as_str()) && VERBS.contains(&own.as_str())
                || ["n’", "m’", "n'", "m'", "j’", "j'", "J’", "J'"]
                    .iter()
                    .any(|p| w.starts_with(p))
        })
    {
        return true;
    }
    // `Карты подготовлены в …`
    if words.iter().any(|w| {
        small(w)
            && ["ены", "аны", "ена", "ано", "ено"]
                .iter()
                .any(|e| w.ends_with(e))
    }) {
        return true;
    }
    // `My colleagues at the School of Law`, `Research assistance by Cid Dee`
    let first = words.first().copied().unwrap_or_default();
    let helps = |w: &&str| {
        let w = w.to_lowercase();
        [
            "assistance",
            "assistant",
            "assistants",
            "colleagues",
            "comments",
        ]
        .contains(&w.as_str())
    };
    if [
        "I", "My", "We", "Our", "Ich", "Mein", "Meine", "Je", "Mes", "Mon", "Ik", "Jag", "Io",
    ]
    .contains(&first)
        || words.len() > 4 && words.iter().any(helps)
    {
        return true;
    }
    let joins = |w: &str| PARTICLES.contains(&w) || SMALL.contains(&w);
    // `This paper gained much from the library`: it begins with no house, and
    // no part of it is one.
    let own = |part: &str| {
        let first = part.split_whitespace().next().unwrap_or_default();
        let few = part.split_whitespace().filter(|w| small(w) && !joins(w));
        first.starts_with(char::is_uppercase) && is_place(first) && few.count() < 4
    };
    if text.split(", ").any(own) {
        return false;
    }
    // `г. Полярногорск` has a short word, not a small one.
    let told = words
        .iter()
        .filter(|w| small(w) && !joins(w) && !is_place(w));
    if told.filter(|w| !text.contains(&format!("{w}."))).count() >= 3 {
        return true;
    }
    // `Cid Dee and Eve Fay drew the maps at the archive`: people, then a verb.
    let mut from = 0;
    loop {
        let person = words[from..].iter();
        let person = person.take_while(|w| w.starts_with(char::is_uppercase));
        let to = from + person.count();
        if to < from + 2 || !is_name(&words[from..to].join(" ")) {
            return false;
        }
        let next = |at: usize| words.get(at).filter(|w| small(w));
        let Some(verb) = next(to) else {
            return false;
        };
        if [
            "dan", "ve", "và", "ja", "and", "und", "et", "y", "e", "en", "och", "og", "i", "a", "и",
        ]
        .contains(verb)
            && words
                .get(to + 1)
                .is_some_and(|w| w.starts_with(char::is_uppercase))
        {
            from = to + 1;
            continue;
        }
        // `a dessiné`
        let past = *verb == "a" && next(to + 1).is_some_and(|w| !joins(w));
        return (past || !joins(verb)) && !is_place(verb);
    }
}

/// Small words that join the parts of an address.
const SMALL: &[&str] = &[
    "of", "and", "the", "for", "in", "at", "to", "on", "by", "with", "from", "des", "et", "en",
    "à", "au", "aux", "pour", "sur", "für", "und", "die", "am", "an", "im", "bei", "het", "voor",
    "te", "och", "og", "i", "w", "we", "z", "na", "a", "per", "para", "por", "pela", "delle",
    "degli", "dei", "e", "y", "u", "och", "för", "vid", "på", "ve", "và", "dan", "и", "в", "ja",
];

/// Whether a line is a sentence and no address or list of names: it ends like
/// one, and a word in it is small that only joins nothing.
pub fn is_sentence(text: &str) -> bool {
    const JOIN: &[&str] = &[
        "of", "and", "the", "for", "in", "at", "to", "on", "by", "with", "de", "del", "la", "le",
        "les", "du", "des", "et", "en", "y", "di", "della", "dei", "e", "da", "do", "dos", "das",
        "für", "und", "der", "die", "am", "zu", "van", "von", "den", "het", "voor", "och", "og",
        "i", "w", "na", "a", "an", "dr", "prof",
    ];
    let end = text
        .trim_end()
        .trim_end_matches(['”', '"', '’', '»', ')', ']']);
    if !end.ends_with(['.', '?', '!', '…', ':', '。', '？', '！']) {
        return false;
    }
    let words = text.split_whitespace().filter_map(|w| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        w.starts_with(char::is_alphabetic).then_some(w)
    });
    let (small, large): (Vec<&str>, Vec<&str>) =
        words.partition(|w| w.chars().all(|c| !c.is_uppercase()));
    let told = small.iter().filter(|w| !JOIN.contains(w)).count();
    // `Laboratoire de chimie organique, Lyon.` has a comma and few such words.
    let (small, large) = (small.len(), large.len());
    match is_place(text) {
        true if text.contains(',') => told > 1 && small > 2 * large,
        // `The Harbour Trust kept a lamp on its roof.`
        true => told > 1 && small > large,
        false => told > 0 && (small > large || told > 1 || !text.contains(',')),
    }
}

/// `Dear Editor,` begins the text of a letter.
pub fn is_salutation(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "dear",
        "sehr",
        "liebe",
        "lieber",
        "cher",
        "chère",
        "chers",
        "estimado",
        "estimada",
        "gentile",
        "egregio",
        "prezado",
        "уважаемый",
        "уважаемая",
    ];
    let words = tokens(text);
    words.len() <= 8
        && text.trim_end().ends_with([',', ':', '!'])
        && words.first().is_some_and(|w| WORDS.contains(&w.as_str()))
}

/// Whether most words are small, as in a sentence and not in an address.
pub fn is_plain_talk(text: &str) -> bool {
    let words = text
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphabetic()));
    let (small, large): (Vec<char>, Vec<char>) = words.partition(|c| c.is_lowercase());
    small.len() > large.len() && !text.contains(", ")
}

/// `Research Associate`, `Dean of the Faculty of Law`, `Universitair docent`:
/// what somebody is, by the word that all the others belong to. `Office of the
/// Dean` is a place.
pub fn is_role(text: &str) -> bool {
    if is_chair_unit(text) {
        return false;
    }
    /// The last word before `of` or `in`
    const LAST: &[&str] = &[
        "assistant",
        "assistants",
        "associate",
        "associates",
        "engineer",
        "fellow",
        "fellows",
        "scholar",
        "scholars",
        "researcher",
        "researchers",
        "scientist",
        "scientists",
        "director",
        "dean",
        "head",
        "chair",
        "conservator",
        "officer",
        "editor",
        "lecturer",
        "lecturers",
        "professor",
        "professors",
        "reader",
        "student",
        "students",
        "candidate",
        "candidates",
        "consultant",
        "consultants",
        "physician",
        "surgeon",
        "therapist",
        "psychologist",
        "economist",
        "statistician",
        "librarian",
        "archivist",
        "technician",
        "analyst",
        "adviser",
        "advisor",
        "coordinator",
        "principal",
        "president",
        "chairman",
        "chairwoman",
        "secretary",
        "manager",
        "instructor",
        "teacher",
        "judge",
        "barrister",
        "solicitor",
        "attorney",
        "counsel",
        "hilfskraft",
        "docent",
        "docente",
        "asistent",
        "asistentka",
        "docentka",
        "öğrencisi",
        "görevlisi",
        "üyesi",
        "doçent",
        "asystent",
        "asystentka",
        "сотрудник",
        "сотрудница",
        "співробітник",
    ];
    /// The first, where the others follow
    const FIRST: &[&str] = &[
        "asesor",
        "asesorka",
        "sędzia",
        "adwokat",
        "adwokatka",
        "notariusz",
        "radca",
        "prokurator",
        "soudce",
        "soudkyně",
        "advokát",
        "advokátka",
        "notář",
        "juge",
        "avocat",
        "avocate",
        "magistrat",
        "magistrate",
        "juez",
        "jueza",
        "abogado",
        "abogada",
        "magistrado",
        "magistrada",
        "giudice",
        "avvocato",
        "avvocata",
        "notaio",
        "judecător",
        "avocată",
        "адвокат",
        "судья",
        "суддя",
        "нотариус",
        "нотаріус",
        "юрист",
        "mestre",
        "mestra",
        "doutor",
        "doutora",
        "bacharel",
        "licenciado",
        "licenciada",
        "graduado",
        "graduada",
        "especialista",
        "doctora",
        "laureato",
        "laureata",
        "dottore",
        "dottoressa",
        "docteur",
        "docteure",
        "absolvent",
        "absolventin",
        "absolwent",
        "absolwentka",
        "alumnus",
        "alumna",
        "retired",
        "rentner",
        "pensionär",
        "retraité",
        "retraitée",
        "jubilado",
        "jubilada",
        "professeur",
        "professeure",
        "profesor",
        "profesora",
        "professora",
        "professore",
        "professoressa",
        "maître",
        "maîtresse",
        "chargé",
        "chargée",
        "chercheur",
        "chercheuse",
        "ingénieur",
        "ingénieure",
        "doctorant",
        "doctorante",
        "étudiant",
        "étudiante",
        "directeur",
        "directrice",
        "attaché",
        "attachée",
        "investigador",
        "investigadora",
        "becario",
        "becaria",
        "estudiante",
        "doctorando",
        "doctoranda",
        "catedrático",
        "catedrática",
        "bolseiro",
        "bolseira",
        "bolsista",
        "pesquisador",
        "pesquisadora",
        "mestrando",
        "mestranda",
        "doutorando",
        "doutoranda",
        "ricercatore",
        "ricercatrice",
        "dottorando",
        "dottoranda",
        "assegnista",
        "direttore",
        "direttrice",
        "hoogleraar",
        "promovendus",
        "promovenda",
        "onderzoeker",
        "promotor",
        "профессор",
        "доцент",
        "ассистент",
        "заведующий",
        "заведующая",
        "аспирант",
        "аспирантка",
        "студент",
        "студентка",
        "преподаватель",
        "професор",
        "аспірант",
        "аспірантка",
        "асистент",
        "leiter",
        "leiterin",
        "direktor",
        "direktorin",
        "inhaber",
        "inhaberin",
    ];
    /// Compounds, and words with endings
    const ENDS: &[&str] = &[
        "assistent",
        "assistentin",
        "studienrat",
        "regierungsrat",
        "ministerialrat",
        "baurat",
        "hofrat",
        "lektor",
        "lektorin",
        "lektorka",
        "dozent",
        "dozentin",
        "professor",
        "professorin",
        "rätin",
        "referent",
        "referentin",
        "amanuensis",
        "lehtori",
        "tutkija",
        "opiskelija",
        "forsker",
        "forskare",
        "stipendiat",
        "stipendiatin",
        "mitarbeiter",
        "mitarbeiterin",
        "doktorand",
        "doktorandin",
        "ingenieur",
        "ingenieurin",
    ];
    const LINKS: &[&str] = &[
        "of", "in", "for", "at", "and", "with", "to", "für", "am", "an", "der", "des", "im", "i",
        "ved", "vid", "voor", "aan", "bei", "beim",
    ];
    // `Cid Dee (Editor)` is somebody.
    let text = text.split(" (").next().unwrap_or(text);
    let words = tokens(text);
    if words.is_empty()
        || words.len() > 10
        || text.contains(['@', ':', ';', '/', '&'])
        || is_firm(text)
    {
        return false;
    }
    // `Editor-in-Chief`
    if ["editor in chief", "managing editor"].contains(&words.join(" ").as_str()) {
        return true;
    }
    let end = (words.iter().position(|w| LINKS.contains(&w.as_str()))).unwrap_or(words.len());
    let Some(last) = words[..end].last() else {
        return false;
    };
    // `Emberly Stone, Metallurgist`; `Ann Carpenter` is somebody.
    const TRADES: &[&str] = &[
        "photographer",
        "archivist",
        "librarian",
        "teacher",
        "draughtsman",
        "carpenter",
        "priest",
        "journaliste",
        "traducteur",
        "traductrice",
        "periodista",
        "giornalista",
        "journalistin",
        "übersetzer",
        "übersetzerin",
        "ologist",
        "urgist",
        "grapher",
        "ician",
        "chemist",
        "physicist",
        "botanist",
        "journalist",
        "novelist",
        "organist",
        "dentist",
        "pharmacist",
        "geneticist",
        "beekeeper",
        "programmer",
        "developer",
        "designer",
        "architect",
        "illustrator",
        "translator",
        "farmer",
        "nurse",
        "midwife",
        "veterinarian",
        "cartographer",
        "gardener",
        "restorer",
        "luthier",
        "historian",
        "lawyer",
        "mariner",
        "mason",
        "builder",
        "baker",
        "blacksmith",
        "watchmaker",
        "clockmaker",
        "shipwright",
        "fisherman",
        "seaman",
        "sailor",
        "notary",
        "machinist",
        "surveyor",
        "inspector",
        "curator",
        "writer",
        "poet",
        "artist",
        "ologe",
        "ologin",
        "architektin",
        "historiker",
        "historikerin",
    ];
    const OF: &[&str] = &[
        "master",
        "head",
        "freelance",
        "amateur",
        "professional",
        "civil",
        "software",
        "landscape",
        "town",
        "court",
        "ship",
        "senior",
        "junior",
        "chief",
        "retired",
        "independent",
    ];
    let alone = words.len() == 1
        || words.len() == 2 && OF.contains(&words[0].as_str()) && !text.contains(',');
    if alone && TRADES.iter().any(|w| last.ends_with(w)) {
        return true;
    }
    // `Student House`, `Dean Street`
    LAST.contains(&last.as_str())
        || FIRST.contains(&words[0].as_str())
        || ENDS.iter().any(|w| last.ends_with(w))
}

/// `Visiting Scholar`, `Senior Editor`: two words or more that are nobody's
/// name.
fn is_titled_role(text: &str) -> bool {
    const KIND: &[&str] = &[
        "master",
        "head",
        "freelance",
        "amateur",
        "professional",
        "civil",
        "software",
        "landscape",
        "town",
        "court",
        "ship",
        "visiting",
        "senior",
        "junior",
        "research",
        "adjunct",
        "associate",
        "assistant",
        "guest",
        "postdoctoral",
        "doctoral",
        "graduate",
        "undergraduate",
        "chief",
        "deputy",
        "honorary",
        "independent",
        "distinguished",
        "principal",
        "staff",
        "teaching",
        "clinical",
        "museum",
        "managing",
        "executive",
        "retired",
        "former",
        "acting",
        "vice",
        "chartered",
        "consulting",
    ];
    let words = tokens(text);
    words.len() > 1 && KIND.contains(&words[0].as_str()) && is_role(text)
}

/// Whether some text could be one person's name.
pub fn is_name(text: &str) -> bool {
    // `St. Oswin’s Priory`
    let owned = |w: &str| w.ends_with("’s") || w.ends_with("'s");
    let list: Vec<&str> = text.split_whitespace().collect();
    if list.len() > 1 && list[..list.len() - 1].iter().any(|w| owned(w)) {
        return false;
    }
    !is_titled_role(text) && is_bare_name(without_title(text.trim()))
}

/// A line that says no more than that.
pub fn is_kind_line(text: &str) -> bool {
    let list: Vec<&str> = text.split_whitespace().collect();
    is_kind(&list) && !text.contains(',') && !is_place(text) && !is_firm(text)
}

/// `An Essay`, `Final Report`, `Estudo de caso`: what a paper is, not who
/// wrote it.
fn is_kind(words: &[&str]) -> bool {
    const KINDS: &[&str] = &[
        "lecture",
        "lectures",
        "tezi",
        "tez",
        "ders",
        "sermon",
        "speech",
        "talk",
        "poster",
        "workbook",
        "catalogue",
        "catalog",
        "inventory",
        "atlas",
        "chronicle",
        "evidence",
        "experience",
        "experiences",
        "theory",
        "practice",
        "approach",
        "methods",
        "results",
        "lessons",
        "findings",
        "observations",
        "reflections",
        "remarks",
        "sketch",
        "sketches",
        "fragments",
        "letters",
        "guide",
        "primer",
        "handbook",
        "manual",
        "experiment",
        "experiments",
        "approaches",
        "applications",
        "implications",
        "considerations",
        "questions",
        "problems",
        "photographs",
        "skizze",
        "überlegungen",
        "beobachtungen",
        "relato",
        "relatos",
        "reseña",
        "nota",
        "notas",
        "apuntes",
        "appunti",
        "note",
        "notizen",
        "uwagi",
        "essay",
        "essays",
        "report",
        "notes",
        "study",
        "studies",
        "review",
        "reply",
        "rejoinder",
        "comment",
        "draft",
        "abstract",
        "abstracts",
        "history",
        "memorandum",
        "survey",
        "analysis",
        "introduction",
        "overview",
        "evaluation",
        "comparison",
        "perspective",
        "perspectives",
        "tutorial",
        "dissertation",
        "thesis",
        "essai",
        "étude",
        "rapport",
        "ensayo",
        "estudio",
        "informe",
        "estudo",
        "ensaio",
        "relatório",
        "saggio",
        "studio",
        "relazione",
        "bericht",
        "aufsatz",
        "studie",
        "fallstudie",
        "zwischenbericht",
        "abschlussbericht",
        "verkenning",
        "utkast",
        "studium",
        "raport",
        "szkic",
        "studien",
        "untersuchung",
    ];
    // `Hydraulic Dissipation`, but `Clement`, `Trinity`, `Felicity`
    const ENDS: &[&str] = &[
        "tion",
        "tions",
        "sion",
        "ology",
        "ism",
        "ness",
        "keit",
        "heit",
        "ción",
        "ção",
        "zione",
        "graphy",
        "metrics",
        "nomics",
        "scriptie",
        "arbeit",
        "arbejde",
        "oppgave",
        "opgave",
        "uppsats",
        "handling",
        "dolgozat",
        "tutkielma",
    ];
    let kind = |w: &str| {
        let w = w.trim_end_matches(['.', ',', ':']).to_lowercase();
        // `Concepción Núñez`
        const WOMEN: &[&str] = &[
            "concepción",
            "asunción",
            "encarnación",
            "purificación",
            "visitación",
            "anunciación",
            "presentación",
            "conceição",
            "assunção",
            "encarnação",
            "purificação",
            "anunciação",
        ];
        if WOMEN.contains(&w.as_str()) {
            return false;
        }
        KINDS.contains(&w.as_str()) || w.chars().count() > 6 && ENDS.iter().any(|e| w.ends_with(e))
    };
    let [first, .., last] = words else {
        return false;
    };
    // `An Essay`, but `An Nguyen`
    let vowel = words[1].starts_with(|c: char| "AEIOUaeiou".contains(c));
    let article = match *first {
        "An" => vowel && words[1].chars().count() > 3,
        "Une" | "Una" | "Eine" | "Een" | "Uma" => true,
        _ => false,
    };
    article || kind(first) || kind(last)
}

fn is_bare_name(text: &str) -> bool {
    // `Seo-yeon Baek (백서연)`
    let text = match text.split_once(" (").or(text.split_once('（')) {
        Some((name, other)) if text.ends_with([')', '）']) => {
            let other = other.trim_end_matches([')', '）']);
            if !other
                .chars()
                .all(|c| c.is_alphabetic() || " .-'’\u{ad}".contains(c))
                || is_place(other)
                || is_role(other)
            {
                return false;
            }
            name.trim()
        }
        _ => text,
    };
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() || words.len() > 7 || text.chars().count() > 70 {
        return false;
    }
    // `Korrespondenzautorin` alone below the names
    if words.len() <= 2 && says_corresponding(text) {
        return false;
    }
    // `Überblick` over the summary
    if words.len() == 1 && matches!(role(text), Some(Role::Abstract | Role::Keywords)) {
        return false;
    }
    // `Dear Editor,` opens a letter.
    if words.len() > 1 && matches!(words[0], "Dear" | "Sehr" | "Liebe" | "Chère" | "Cher") {
        return false;
    }
    // `Zur Rezeption von Kants Kritik`
    const OPENERS: &[&str] = &[
        "zur", "zum", "zu", "über", "vom", "beim", "eine", "ein", "wie", "warum", "the", "on",
        "how", "why", "what", "when", "towards", "toward", "from", "sur", "sobre", "sulla", "sul",
        "une", "una", "comment", "cómo", "hacia", "verso", "vers", "bir", "nasıl", "neden", "een",
        "het", "hoe", "waarom", "jak", "dlaczego", "proč", "hur", "varför", "hvordan", "hvorfor",
        "egy", "hogyan", "miért", "kuinka", "miten", "miksi", "kako", "zašto", "uma", "como",
        "perché", "perchè", "pourquoi", "wer", "wo", "wann", "där", "når",
    ];
    if words.len() > 2 && OPENERS.contains(&words[0].to_lowercase().as_str()) && !is_group(text) {
        return false;
    }
    if text.chars().any(|c| {
        c.is_numeric()
            || matches!(
                c,
                ':' | '@' | '/' | '(' | ')' | '[' | '?' | '!' | '"' | '=' | '&' | '\\' | '{' | '_'
            )
    }) {
        return false;
    }
    // Scripts without capitals: a short run of letters.
    let caseless = |c: char| c.is_alphabetic() && !c.is_lowercase() && !c.is_uppercase();
    if text.chars().any(caseless) {
        return text.chars().count() <= 20
            && !is_place(text)
            && lead(text).is_none()
            && head(text).is_none();
    }
    // `Revista Brasileira de Redes`
    const JOURNALS: &[&str] = &[
        "revista",
        "journal",
        "annals",
        "zeitschrift",
        "bulletin",
        "boletín",
        "boletim",
        "revue",
        "rivista",
        "zeszyty",
        "proceedings",
        "transactions",
        "archives",
        "anais",
        "acta",
        "dergisi",
        "časopis",
        "tidsskrift",
        "tidskrift",
        "tijdschrift",
        "czasopismo",
        "вестник",
        "журнал",
        "archiv",
        "magazine",
        "quarterly",
    ];
    let edge = |w: Option<&&str>| w.is_some_and(|w| JOURNALS.contains(&w.to_lowercase().as_str()));
    if words.len() > 1 && (edge(words.first()) || edge(words.last())) {
        return false;
    }
    // `TRAM VIBRATIONS IN CURVES`
    const SMALL: &[&str] = &[
        "IN", "OF", "THE", "ON", "FOR", "WITH", "AND", "TO", "AT", "FROM", "BY", "В", "НА", "О",
        "С", "У", "ДЛЯ", "ПО", "UND", "DAS", "ZU", "NEL",
    ];
    if words.iter().any(|w| SMALL.contains(w)) || words[0] == "The" {
        return false;
    }
    // `A Six-Year Study`
    if words[0] == "A" && words.len() > 2 {
        return false;
    }
    if is_kind(&words) {
        return false;
    }
    let mut proper = 0;
    for word in &words {
        let bare = word.trim_end_matches(['.', ',']);
        let first = bare.chars().find(|c| c.is_alphabetic());
        match first {
            Some(c) if c.is_uppercase() => proper += 1,
            Some(_) if PARTICLES.contains(&bare.to_lowercase().as_str()) => {}
            Some(_) if bare.contains(['\'', '’', '-']) => proper += 1,
            _ => return false,
        }
    }
    // `Tarnbridge Prosthetics`, but `William Press` and `Robert Service`
    let last = tokens(text).pop().unwrap_or_default();
    let house = is_firm(text) && !["press", "service", "ag", "inc"].contains(&last.as_str());
    proper >= 1
        && !house
        && !is_place(text)
        && !is_country(text)
        && !is_post(text)
        && lead(text).is_none()
        && head(text).is_none()
        && date(text).is_none()
}

/// Words of organisations, in lower case; matched at the start of a word.
const PLACES: &[&str] = &[
    "priory",
    "abbey",
    "abbaye",
    "abbazia",
    "abadía",
    "abtei",
    "kloster",
    "monastery",
    "cathedral",
    "archives",
    "ministry",
    "freelance",
    "leerstoel",
    "vakgroep",
    "hogeschool",
    "secretaria",
    "secretaría",
    "prefeitura",
    "bureau",
    "office",
    "univ",
    "inst",
    "acad",
    "hosp",
    "universi",
    "univerz",
    "uniwersy",
    "institut",
    "instytut",
    "instituut",
    "istitut",
    "ústav",
    "departm",
    "dept",
    "département",
    "departement",
    "departament",
    "faculty",
    "faculté",
    "facultad",
    "fakult",
    "school",
    "college",
    "academy",
    "académie",
    "academie",
    "academia",
    "acadèmia",
    "acadêmia",
    "accademi",
    "akadēmij",
    "akademi",
    "laborat",
    "lab",
    "labs",
    "centre",
    "center",
    "centro",
    "zentrum",
    "hochschule",
    "école",
    "ecole",
    "escuela",
    "escola",
    "hospital",
    "infirmary",
    "hospice",
    "ospedale",
    "klinik",
    "clinic",
    "museum",
    "fachbereich",
    "fachgebiet",
    "museo",
    "museu",
    "musée",
    "muzeum",
    "müze",
    "biblioth",
    "bibliote",
    "archive",
    "archivo",
    "archivio",
    "archief",
    "arkiv",
    "collège",
    "lycée",
    "observator",
    "polytech",
    "politec",
    "administration",
    "authority",
    "directorate",
    "جامعة",
    "كلية",
    "قسم",
    "معهد",
    "مركز",
    "دانشگاه",
    "دانشکده",
    "אוניברסיטת",
    "המחלקה",
    "מכון",
    "politeh",
    "politech",
    "politekn",
    "polytechnic",
    "company",
    "gmbh",
    "inc",
    "ltd",
    "llc",
    "corporation",
    "corp",
    "ag",
    "group",
    "division",
    "research",
    "lehrstuhl",
    "abteilung",
    "agency",
    "ministry",
    "council",
    "cnrs",
    "inria",
    "mit",
    "eth",
    "epfl",
    "herbarium",
    "liceo",
    "lycée",
    "liceum",
    "gymnasium",
    "library",
    "foundation",
    "society",
    "office",
    "bureau",
    "consortium",
    "chair",
    "section",
    "unit",
    "service",
    "services",
    "technolog",
    "sciences",
    "équipe",
    "umr",
    "dipartiment",
    "facoltà",
    "scuola",
    "wydział",
    "katedra",
    "nodaļa",
    "institūt",
    "skyrius",
    "högskol",
    "høgskol",
    "háskól",
    "tanszék",
    "intézet",
    "kutatóközpont",
    "laitos",
    "tiedekunta",
    "instituutti",
    "univerzit",
    "sveučiliš",
    "odsjek",
    "odjel",
    "oddelek",
    "inštitut",
    "ülikool",
    "augstskol",
    "uniwersytet",
    "zakład",
    "avdelning",
    "oddělení",
    "catedra",
    "facultat",
    "unibertsitat",
    "laboratuvar",
    "müdürlüğü",
    "osztály",
    "inštitút",
    "stofnun",
    "deild",
    "prifysgol",
    "osakond",
    "faculdade",
    "facultate",
    "fakultet",
    "fakulta",
    "teaduskond",
    "inistitut",
    "politécn",
    "hogskole",
    "akademia",
    "akadémia",
    "egyetemi",
    "kollégium",
    "szkoła",
    "škola",
    "skola",
    "koulu",
    "yliopisto",
    "egyetem",
    "arbeitsgemeinschaft",
    "landesamt",
    "bundesamt",
    "referat",
    "junta",
    "consejo",
    "fundación",
    "asociación",
    "ministerio",
    "ministère",
    "ministerium",
    "üniversite",
    "fakülte",
    "enstitü",
    "bölümü",
    "trường",
    "viện",
    "khoa",
    "университет",
    "універси",
    "інститут",
    "академі",
    "лабораторі",
    "универзитет",
    "институтот",
    "univerzit",
    "институт",
    "факульт",
    "кафедр",
    "академия",
    "академии",
    "πανεπιστ",
    "ινστιτ",
    "τμήμα",
    "ollscoil",
    "coleg",
    "politechnik",
    "universiteit",
    "guild",
    "trust",
    "station",
    "systems",
    "technologies",
    "partners",
    "bank",
    "ministry",
    "association",
    "cooperative",
    "department",
    "programme",
    "observatorio",
    "hochschule",
];

/// Whether a line is the heading of the paper's first section, typed by hand.
pub fn is_section(text: &str) -> bool {
    const FIRST: &[&str] = &[
        "introduction",
        "einleitung",
        "einführung",
        "introducción",
        "introduzione",
        "introdução",
        "введение",
        "wstęp",
        "inleiding",
        "inledning",
        "innledning",
        "indledning",
        "giriş",
        "bevezetés",
        "úvod",
        "wprowadzenie",
        "introducció",
        "introducere",
        "johdanto",
        "uvod",
        "увод",
        "вступ",
        "εισαγωγή",
        "sissejuhatus",
        "įvadas",
        "ievads",
        "introduksjon",
        "introduktion",
        "pendahuluan",
        "sarrera",
        "main",
        "引言",
        "はじめに",
        "서론",
        "background and motivation",
    ];
    let bare = text.trim().trim_start_matches(|c: char| {
        c.is_ascii_digit()
            || matches!(
                c,
                '.' | ')' | ' ' | 'I' | '§' | '\u{a0}' | '—' | '–' | '|' | ':'
            )
    });
    let whole = text.trim().to_lowercase();
    let bare = bare.to_lowercase();
    FIRST
        .iter()
        .any(|w| whole == *w || bare == *w || format!("i{bare}") == *w)
}

/// Whether a line gives the place of the paper in a journal: `J. Chem. 12(3),
/// 45–67 (2025)`, `vol. 9, pp. 101–102`.
pub fn is_reference(text: &str) -> bool {
    let lower = text.to_lowercase();
    let words = tokens(text);
    let years =
        |w: &String| w.len() == 4 && w.parse::<i32>().is_ok_and(|y| (1900..2100).contains(&y));
    let numbers = words
        .iter()
        .filter(|w| w.starts_with(|c: char| c.is_ascii_digit()))
        .count();
    let marks = ["doi", "vol.", "vol ", "pp.", "núm.", "no. ", "issue", "bd."];
    words.len() <= 40
        && words.iter().any(years)
        && numbers >= 3
        && (marks.iter().any(|m| lower.contains(m))
            || text.contains(");")
            || text.contains("):")
            || text.contains(';') && text.contains('('))
        || words.len() <= 60 && lower.contains("doi.org/") && words.iter().any(years)
}

/// Whether a note says where somebody is now, or what else is true of him,
/// though an organisation is named.
pub fn is_status(text: &str) -> bool {
    let lower = text.trim().to_lowercase();
    [
        "now at",
        "role:",
        "rolle:",
        "contribution:",
        "present address",
        "current address",
        "currently at",
        "on leave",
        "deceased",
        "lead contact",
        "work done",
        "work was done",
        "this work was",
        "jetzt",
        "verstorben",
        "adresse actuelle",
        "dirección actual",
        "also at",
        "former",
        "permanent address",
        "current affiliation",
        "present affiliation",
        "visiting",
        "retired",
        "emeritus",
    ]
    .iter()
    .any(|w| lower.starts_with(w))
}

/// `Members of the X Study Group are listed in the Supplement`
pub fn is_list_of_members(text: &str) -> bool {
    let lower = text.to_lowercase();
    let list = [" listed ", "list of ", " appear ", " appears ", " given "];
    let who = [
        "members",
        "investigators",
        "collaborators",
        "authors",
        "membership",
    ];
    list.iter().any(|w| lower.contains(w)) && who.iter().any(|w| lower.contains(w))
}

/// Whether a line of authors names a group instead of a person: `the X
/// Consortium`, `for the Y Study Group`.
pub fn is_group(text: &str) -> bool {
    const GROUPS: &[&str] = &[
        "volunteers",
        "contributors",
        "participants",
        "students",
        "pupils",
        "consortium",
        "collaboration",
        "group",
        "network",
        "investigators",
        "team",
        "initiative",
        "committee",
        "collaborators",
        "konsortium",
        "gruppe",
        "collective",
        "kollektiv",
        "collectif",
        "colectivo",
        "coletivo",
        "collettivo",
        "taskforce",
    ];
    let words = tokens(text);
    (2..=9).contains(&words.len())
        && words.last().is_some_and(|w| GROUPS.contains(&w.as_str()))
        && text.contains(char::is_uppercase)
}

/// Whether a note tells that something was taken out for the reviewers.
pub fn says_removed(text: &str) -> bool {
    let words = tokens(text);
    let has = |list: &[&str]| words.iter().any(|w| list.iter().any(|l| w.starts_with(l)));
    words.len() <= 16
        && has(&[
            "removed",
            "omitted",
            "withheld",
            "hidden",
            "suppressed",
            "blinded",
        ])
        && has(&["review", "anonym", "blind"])
}

/// Han, kana and hangul.
pub fn is_east_asian(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'
        | '\u{ac00}'..='\u{d7af}')
}

/// The language of a title or a sentence, by its small words or its script.
pub fn language(text: &str) -> Option<&'static str> {
    const SMALL: &[(&str, &[&str])] = &[
        (
            "en",
            &[
                "the", "of", "and", "in", "for", "with", "from", "to", "on", "by", "is", "an",
            ],
        ),
        (
            "es",
            &[
                "el", "los", "las", "del", "y", "en", "una", "con", "por", "para", "la", "de",
            ],
        ),
        (
            "fr",
            &[
                "le", "les", "des", "du", "et", "une", "dans", "pour", "sur", "la", "de", "au",
            ],
        ),
        (
            "de",
            &[
                "der", "die", "das", "und", "im", "von", "mit", "für", "auf", "ein", "eine", "zur",
            ],
        ),
        (
            "pt",
            &[
                "os", "das", "dos", "e", "uma", "com", "para", "na", "no", "em", "do", "da",
            ],
        ),
        (
            "it",
            &[
                "il", "gli", "della", "del", "e", "un", "con", "per", "nella", "di", "la", "le",
            ],
        ),
        (
            "nl",
            &[
                "het", "een", "van", "en", "voor", "met", "op", "de", "in", "door", "bij", "te",
            ],
        ),
    ];
    let han = |c: char| ('\u{4E00}'..='\u{9FFF}').contains(&c);
    let kana = |c: char| ('\u{3040}'..='\u{30FF}').contains(&c);
    let hangul = |c: char| ('\u{AC00}'..='\u{D7AF}').contains(&c);
    let cyrillic = |c: char| ('\u{0400}'..='\u{04FF}').contains(&c);
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    let much = |f: &dyn Fn(char) -> bool| text.chars().filter(|c| f(*c)).count() * 2 > letters;
    if letters == 0 {
        return None;
    }
    if text.chars().any(kana) {
        return Some("ja");
    }
    if much(&han) {
        return Some("zh");
    }
    if much(&hangul) {
        return Some("ko");
    }
    if much(&cyrillic) {
        return Some("ru");
    }
    let words = tokens(text);
    let count = |list: &[&str]| words.iter().filter(|w| list.contains(&w.as_str())).count();
    let mut found: Vec<(usize, &str)> = SMALL.iter().map(|(l, w)| (count(w), *l)).collect();
    found.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    match found.as_slice() {
        [(first, language), (second, _), ..] if first > second => Some(language),
        _ => None,
    }
}

/// Whether a line is English for sure, even with few words that say so:
/// `Online phase-error compensation in a gyroscope`.
pub fn is_english(text: &str) -> bool {
    // `in` and `an` are German, too.
    const OWN: &[&str] = &[
        "the", "of", "and", "for", "with", "from", "by", "through", "between", "its", "their",
        "how", "why", "without",
    ];
    if text.chars().any(|c| c.is_alphabetic() && !c.is_ascii()) {
        return language(text) == Some("en");
    }
    let list = tokens(text);
    let count = list.iter().filter(|w| OWN.contains(&w.as_str())).count();
    let pairs = list.windows(2);
    let pairs = pairs.filter(|w| matches!(w[0].as_str(), "in" | "on" | "at") && w[1] == "a");
    match language(text) {
        Some("en") | None => count + pairs.count() > 0,
        Some(_) => count > 2,
    }
}

/// `independent scholar`, small as it may be
pub fn is_own_house(text: &str) -> bool {
    let mut letters = text.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    is_independent(&format!(
        "{}{}",
        first.unwrap_or_default(),
        letters.as_str()
    ))
}

/// `Independent, Porto`, `Self-employed`, `Independent scholar`: what stands
/// where others have their institution.
pub fn is_independent(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "independent",
        "self-employed",
        "unabhängig",
        "selbständig",
        "selbstständig",
        "independiente",
        "indépendant",
        "indépendante",
        "freelance",
        "freelancer",
    ];
    let first = text
        .split(',')
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let mut words = first.split_whitespace();
    // `chercheur indépendant`
    const OWN: &[&str] = &[
        "chercheur",
        "chercheuse",
        "investigador",
        "investigadora",
        "pesquisador",
        "pesquisadora",
        "ricercatore",
        "ricercatrice",
        "autor",
        "autora",
        "auteur",
        "autrice",
    ];
    const FREE: &[&str] = &[
        "indépendant",
        "indépendante",
        "independiente",
        "independente",
        "indipendente",
    ];
    if let [who, how] = first.split_whitespace().collect::<Vec<_>>().as_slice() {
        if OWN.contains(who) && FREE.contains(how) {
            return true;
        }
    }
    let one = words.next().is_some_and(|w| WORDS.contains(&w));
    let rest: Vec<&str> = words.collect();
    let role = [
        "scholar",
        "researcher",
        "scientist",
        "forscher",
        "forscherin",
        "writer",
        "author",
        "journalist",
        "consultant",
        "engineer",
    ];
    let role = |w: &&str| role.contains(w);
    one && text.starts_with(char::is_uppercase)
        && (rest.is_empty() || rest.len() == 1 && rest.iter().all(role))
}

/// Whether some text names an organisation.
pub fn is_place(text: &str) -> bool {
    // `канд. біол. наук`
    if text.ends_with("наук") && is_degree(text) {
        return false;
    }
    // `Which groups are glued together?`
    if text.trim_end().ends_with(['?', '？']) || is_part_of_thesis(text) {
        return false;
    }
    // `LAMP '26, March 2–3, Tromsø, Norway`
    if names_meeting(text) && text.split(' ').count() <= 20 {
        return false;
    }
    const HAN: &[&str] = &[
        "大学",
        "学院",
        "研究所",
        "研究院",
        "大學",
        "學院",
        "病院",
        "医院",
        "实验室",
        "研究室",
        "대학교",
        "연구소",
        "대학",
    ];
    if HAN.iter().any(|w| text.contains(w)) {
        return true;
    }
    // `港町市 都市計画課`: a town and an office of it.
    let office = ["課", "部", "科", "局", "センター", "과", "센터"];
    let end = text.trim().rsplit([' ', '　']).next().unwrap_or_default();
    if text.trim() != end && text.chars().count() <= 24 && office.iter().any(|w| end.ends_with(w)) {
        return true;
    }
    if is_independent(text) || is_same(text) {
        return true;
    }
    let words = tokens(text);
    // `Court of Appeal of Northmere`, `Northmere District Court`
    let court = |p: &str| {
        let list: Vec<&str> = p.trim().split(' ').collect();
        let named =
            |w: &&str| w.starts_with(char::is_uppercase) || matches!(*w, "of" | "for" | "the");
        (3..=8).contains(&list.len())
            && list.iter().all(named)
            && (p.trim().starts_with("Court of ")
                || p.trim().starts_with("Supreme Court of ")
                || p.trim().starts_with("High Court of ")
                || [
                    "District Court",
                    "High Court",
                    "Supreme Court",
                    "Circuit Court",
                ]
                .iter()
                .any(|w| p.trim().ends_with(w)))
    };
    if text.split(',').next().is_some_and(court) {
        return true;
    }
    // `Energieagentur Lüttmoor`, `Universitätsklinikum`
    const ENDS: &[&str] = &[
        "institut",
        "universität",
        "hochschule",
        "agentur",
        "klinikum",
        "klinik",
        "museum",
        "akademie",
        "zentrum",
        "gesellschaft",
        "bibliothek",
        "universitet",
        "universiteit",
        "instituut",
        "institutet",
        "labor",
        "warte",
        "archiv",
        "verlag",
        "werke",
        "sjukhus",
        "ziekenhuis",
        "krankenhaus",
        "ministerium",
    ];
    let compound = |t: &String| ENDS.iter().any(|e| t.len() > e.len() && t.ends_with(e));
    if words.iter().any(compound) {
        return true;
    }
    // `mit` is a word of its own in German.
    let spelled = |w: &str| text.split(|c: char| !c.is_alphanumeric()).any(|t| t == w);
    words
        .iter()
        .filter(|t| !t.starts_with("centered") && (*t != "mit" || spelled("MIT")))
        .any(|t| {
            PLACES.iter().any(|p| {
                if *p == "khoa" {
                    // `Bui Van Khoa` is a person.
                    words[0] == *p
                } else if p.chars().count() <= 4 {
                    t == p
                } else {
                    t.starts_with(p)
                }
            })
        })
}

/// `Quay University`, `School of Tides`, `Institut für Nebel`, `Lab 3`.
fn is_whole_house(name: &str, houses: &[&str]) -> bool {
    let words: Vec<String> = name.split_whitespace().map(str::to_lowercase).collect();
    let is_house = |w: &String| houses.iter().any(|h| w.starts_with(h));
    let small = |w: &String| {
        matches!(
            w.as_str(),
            "of" | "for" | "de" | "du" | "des" | "für" | "der" | "di" | "della" | "del" | "d"
        ) || w.starts_with("d'")
            || w.starts_with("d’")
    };
    // `Schools and Colleges` are what one house is about.
    words
        .last()
        .is_some_and(|w| is_house(w) && !w.ends_with('s'))
        || words.windows(2).any(|w| is_house(&w[0]) && small(&w[1]))
        || words.len() == 2 && is_house(&words[0]) && words[1].chars().count() < 3
}

/// Takes `Lab X and School Y` apart; `School of Arts and Sciences` is one.
pub fn places(line: &str) -> Vec<String> {
    const HOUSES: &[&str] = &[
        "universi",
        "institut",
        "school",
        "college",
        "academy",
        "hospital",
        "laborator",
        "lab",
        "centre",
        "center",
        "department",
        "faculty",
        "hochschule",
        "museum",
    ];
    for word in [" and ", " und ", " et ", " y ", "; "] {
        let Some((a, b)) = line.split_once(word) else {
            continue;
        };
        let last = a.rsplit(',').next().unwrap_or(a);
        let whole = b.split_whitespace().count() >= 3 || word == "; ";
        let house = |s: &str| starts_with_any(s, HOUSES);
        // `Laboratoire Paroles et Territoires, Université de X` is one: what
        // stands right behind the word has to be a house by itself.
        let next = match word {
            "; " => b,
            _ => b.split(',').next().unwrap_or(b),
        };
        let list = last.contains(" of ") && !next.contains(" of ") && word != "; ";
        // `Institute for Law and School Reform`
        let whole = whole && (word == "; " || is_whole_house(next, HOUSES));
        if whole && house(last) && house(next) && !list {
            // `School of Tides and Department of History, University of Dee`:
            // both belong to it.
            let house = |s: &str| {
                let s = s.to_lowercase();
                [
                    "universi",
                    "college",
                    "institute of technology",
                    "hochschule",
                ]
                .iter()
                .any(|h| s.contains(h))
            };
            let tail = b.split_once(", ").map(|(_, tail)| tail);
            let tail =
                tail.filter(|t| house(t) && !house(a) && !house(next) && !t.contains(" and "));
            let of = |s: &str| s.contains(" of ");
            let mut out = vec![
                match tail.filter(|_| of(a) && of(next) && !a.contains(',')) {
                    Some(tail) => format!("{}, {tail}", a.trim()),
                    None => a.trim().to_string(),
                },
            ];
            out.extend(places(b));
            return out;
        }
    }
    vec![line.to_string()]
}

const UNITS: &[&str] = &[
    "department",
    "dept",
    "dpto",
    "depto",
    "departments",
    "département",
    "departement",
    "departamento",
    "faculty",
    "faculté",
    "facultad",
    "fakultät",
    "school",
    "laboratory",
    "laboratoire",
    "laboratorio",
    "lab",
    "group",
    "division",
    "chair",
    "lehrstuhl",
    "abteilung",
    "section",
    "unit",
    "team",
    "équipe",
    "institute",
    "institut",
    "instituto",
    "istituto",
    "ústav",
    "centre",
    "center",
    "laboratório",
    "fachbereich",
    "fachgebiet",
    "arbeitsgruppe",
    "dipartimento",
    "zentrum",
    "centro",
    "branch",
];

const ORGS: &[&str] = &[
    "universi",
    "univerz",
    "uniwersy",
    "college",
    "hochschule",
    "école",
    "academy",
    "polytech",
    "politec",
    "politeh",
    "politech",
    "politekn",
    "institute",
    "institut",
    "hospital",
    "corporation",
    "technolog",
];

fn starts_with_any(text: &str, words: &[&str]) -> bool {
    tokens(text)
        .iter()
        .any(|t| words.iter().any(|w| t.starts_with(w)))
}

pub fn is_unit(text: &str) -> bool {
    tokens(text).iter().any(|t| UNITS.contains(&t.as_str()))
}

/// `Coastal Data Group`: smaller than whatever stands next to it.
pub fn is_small(text: &str) -> bool {
    let last = tokens(text).pop().unwrap_or_default();
    ["group", "unit", "team", "lab", "section", "branch"].contains(&last.as_str())
}

/// Part of a larger house for sure, unlike an institute.
fn is_department(text: &str) -> bool {
    let first = tokens(text).into_iter().next().unwrap_or_default();
    [
        "depart", "dept", "dépar", "facult", "fakult", "facul", "divis", "abteil", "lehrst",
    ]
    .iter()
    .any(|w| first.starts_with(w))
}

/// Whether some text names a unit such as a department, and nothing else.
pub fn is_unit_only(text: &str) -> bool {
    is_unit(text) && !text.contains(", ")
}

const COUNTRIES: &str = "|afghanistan|albania|algeria|andorra|angola|argentina|armenia|australia|austria|azerbaijan|bahrain|bangladesh|belarus|belgium|benin|bhutan|bolivia|bosnia and herzegovina|botswana|brazil|brunei|bulgaria|burkina faso|burundi|cambodia|cameroon|canada|chad|chile|china|p.r. china|pr china|colombia|congo|costa rica|croatia|cuba|cyprus|czechia|czech republic|the czech republic|denmark|dominican republic|ecuador|egypt|el salvador|england|estonia|ethiopia|fiji|finland|france|gabon|gambia|georgia|germany|ghana|greece|guatemala|guinea|haiti|honduras|hong kong|hungary|iceland|india|indonesia|iran|iraq|ireland|israel|italy|ivory coast|jamaica|japan|jordan|kazakhstan|kenya|korea|south korea|north korea|republic of korea|kosovo|kuwait|kyrgyzstan|laos|latvia|lebanon|lesotho|liberia|libya|liechtenstein|lithuania|luxembourg|macau|macedonia|north macedonia|madagascar|malawi|malaysia|mali|malta|mauritania|mauritius|mexico|moldova|monaco|mongolia|montenegro|morocco|mozambique|myanmar|namibia|nepal|netherlands|the netherlands|new zealand|aotearoa new zealand|nicaragua|niger|nigeria|norway|oman|pakistan|palestine|panama|paraguay|peru|philippines|the philippines|poland|portugal|qatar|romania|russia|russian federation|rwanda|saudi arabia|scotland|senegal|serbia|singapore|slovakia|slovenia|somalia|south africa|spain|sri lanka|sudan|sweden|switzerland|syria|taiwan|tajikistan|tanzania|thailand|togo|tunisia|turkey|türkiye|turkmenistan|uganda|ukraine|united arab emirates|uae|united kingdom|uk|u.k.|united states|united states of america|usa|u.s.a.|u.s.|us|uruguay|uzbekistan|venezuela|vietnam|viet nam|wales|yemen|zambia|zimbabwe|deutschland|österreich|schweiz|frankreich|italien|spanien|niederlande|belgien|polen|dänemark|schweden|norwegen|finnland|tschechien|ungarn|griechenland|suisse|allemagne|belgique|espagne|italie|royaume-uni|états-unis|pays-bas|autriche|pologne|maroc|algérie|tunisie|sénégal|méxico|españa|alemania|francia|italia|brasil|perú|estados unidos|reino unido|panamá|suiza|bélgica|norge|noreg|sverige|danmark|suomi|eesti|latvija|lietuva|rumänien|türkei|russland|großbritannien|vereinigtes königreich|kanada|brasilien|indien|danemark|suède|norvège|finlande|hongrie|roumanie|grèce|turquie|russie|brésil|japon|chine|inde|côte d’ivoire|côte d'ivoire|cameroun|irlande|suecia|noruega|dinamarca|finlandia|países bajos|canadá|japón|polonia|grecia|turquía|república dominicana|alemanha|frança|espanha|itália|suíça|moçambique|cabo verde|suécia|germania|svizzera|spagna|regno unito|stati uniti|paesi bassi|norvegia|svezia|polska|niemcy|francja|włochy|hiszpania|szwecja|norwegia|wielka brytania|česko|česká republika|slovensko|magyarország|românia|slovenija|hrvatska|srbija|crna gora|bosna i hercegovina|shqipëria|nederland|belgië|éire|ísland|россия|российская федерация|украина|україна|беларусь|республика беларусь|білорусь|казахстан|қазақстан|кыргызстан|узбекистан|таджикистан|туркменистан|армения|грузия|азербайджан|молдова|эстония|латвия|литва|польша|германия|франция|италия|испания|финляндия|швеция|норвегия|китай|япония|сша|великобритания|чехия|болгария|българия|србија|македонија|северна македонија|монголия|монгол улс|турция|израиль|індія|індонезія|польща|німеччина|ελλάδα|ελλάς|κύπρος|日本|中国|中國|中華民國|台灣|臺灣|台湾|대한민국|한국|ישראל|مصر|ایران|السعودية|المغرب|الجزائر|تونس|الأردن|لبنان|العراق|भारत|ไทย|ประเทศไทย|việt nam|";

pub fn is_country(text: &str) -> bool {
    let text = squeeze(text).to_lowercase();
    !text.is_empty() && !text.contains('|') && COUNTRIES.contains(&format!("|{text}|"))
}

/// `S. A.`, `Kerkstede Capital`, `Fundação Moura`: behind a comma this goes on
/// with the house and is no town.
fn is_trade(part: &str) -> bool {
    const FORMS: &[&str] = &[
        "sa",
        "sl",
        "sau",
        "slu",
        "srl",
        "spa",
        "sas",
        "sarl",
        "bv",
        "nv",
        "inc",
        "ltd",
        "llc",
        "llp",
        "plc",
        "gmbh",
        "ag",
        "kg",
        "corp",
        "co",
        "pty",
        "coltd",
        "incorporated",
        "limited",
    ];
    const WORDS: &[&str] = &[
        "fundação",
        "fundación",
        "fundació",
        "fondation",
        "fondazione",
        "stiftung",
        "stichting",
        "foundation",
        "bank",
        "securities",
        "gmbh",
        "ltd",
        "inc",
        "llc",
    ];
    const ENDS: &[&str] = &[
        "capital",
        "management",
        "partners",
        "holdings",
        "investments",
    ];
    let form: String = part.chars().filter(|c| c.is_alphanumeric()).collect();
    let words = tokens(part);
    // `SA` alone is a state.
    let form = FORMS.contains(&form.to_lowercase().as_str())
        && (part.contains('.') || form.chars().count() > 2);
    form || words.len() > 1
        && (words.iter().any(|w| WORDS.contains(&w.as_str()))
            || words.last().is_some_and(|w| ENDS.contains(&w.as_str())))
}

/// `TB1 4QX`, `901 03`: a postal code and nothing else.
fn is_postcode(part: &str) -> bool {
    let digits = part.chars().filter(char::is_ascii_digit).count();
    (2..=10).contains(&digits)
        && part.len() <= 10
        && part
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase() || c == ' ' || c == '-')
        && !part
            .split(' ')
            .any(|w| w.len() > 5 && !w.contains(|c: char| c.is_ascii_digit()))
}

/// Reads an affiliation written as one line. The parts stay in their order,
/// so that printing them one after the other gives back the line.
pub fn affiliation(text: &str) -> Affiliation {
    let mut text = squeeze(text);
    // `Institute for \ Economic Research` was broken in the middle.
    for word in [
        "for", "of", "and", "the", "de", "du", "des", "di", "della", "del", "für", "der", "und",
        "et", "y", "voor", "van", "&",
    ] {
        text = text.replace(&format!(" {word}, "), &format!(" {word} "));
    }
    let mut text = text.trim_matches(|c: char| {
        c.is_whitespace() || matches!(c, ',' | ';' | '·' | '|' | '—' | '–')
    });
    // `North College and`, with the next person on the next line
    for word in [" and", " und", " et", " y"] {
        if let Some(before) = text.strip_suffix(word) {
            text = before.trim_end_matches([',', ' ']);
        }
    }
    // `… Georgia. E-mail address:` without the address it held.
    if let Some((before, word)) = text
        .trim_end_matches(|c: char| matches!(c, ':' | '.') || c.is_whitespace())
        .rsplit_once(['.', ',', ';', '('])
    {
        // `España. Correo:`
        if head(word.trim()) == Some(Head::Contact) {
            text = before.trim_end();
        }
    }
    // `by Ann Bee from the University of Oslo`
    for word in ["from the ", "from ", "at the ", "at ", "of the ", "the "] {
        if let Some(rest) = text.strip_prefix(word).filter(|r| is_place(r)) {
            text = rest;
            break;
        }
    }
    // `at North College on 4 May 2026`: when the thesis was handed in
    for word in [" on ", " am ", ", on "] {
        let split = text.rsplit_once(word);
        if let Some((place, _)) = split.filter(|(p, d)| is_place(p) && date(d).is_some()) {
            text = place;
            break;
        }
    }
    // `Ann Bee, M.A., North College`: her degree is no part of it.
    while let Some((degree, rest)) = text.split_once(", ") {
        // `Ph.D. Student` is what she is, and goes to her note.
        let is = tokens(degree).iter().any(|w| w.starts_with("student"));
        if !is_degree(degree) || is || !is_place(rest) {
            break;
        }
        text = rest.trim_start();
    }
    let whole = Affiliation {
        institution: text.to_string(),
        ..Default::default()
    };
    // Sentences and lists of places are not addresses.
    if text.contains(';')
        || text.contains(". ") && text.split(". ").any(|s| s.contains(' ') && s.len() > 60)
    {
        return whole;
    }
    let mut parts: Vec<&str> = text.split(", ").map(str::trim).collect();
    // `Boulder, CO 80305 USA`
    let code = |last: &str| {
        last.match_indices(' ').map(|(at, _)| at).find(|&at| {
            let before = &last[..at];
            let digit = before.contains(|c: char| c.is_ascii_digit());
            digit && is_country(last[at..].trim()) && (is_region(before) || is_postcode(before))
        })
    };
    if let Some(at) = parts
        .last()
        .filter(|_| parts.len() > 2)
        .and_then(|l| code(l))
    {
        let (before, country) = parts[parts.len() - 1].split_at(at);
        parts.pop();
        parts.extend([before, country.trim()]);
    }
    // `Dee Widgets, Inc.` is one name.
    while let Some(at) = (1..parts.len()).find(|&i| is_firm_end(parts[i])) {
        let from = parts[at - 1].as_ptr() as usize - text.as_ptr() as usize;
        let to = parts[at].as_ptr() as usize - text.as_ptr() as usize + parts[at].len();
        parts.splice(at - 1..=at, [&text[from..to]]);
    }
    let mut out = Affiliation::default();
    // `University of Lorne, 2024` under a thesis: the year is no town.
    let year = |p: &&str| {
        let year = p.trim_end_matches('.').parse::<u32>();
        p.len() <= 5 && year.is_ok_and(|y| (1900..2100).contains(&y))
    };
    if parts.len() > 1 && parts.last().is_some_and(year) {
        parts.pop();
    }
    if parts.len() > 1 {
        let last = parts[parts.len() - 1];
        let bare = last.trim_end_matches('.');
        if is_country(last) || is_country(bare) {
            // `U.K.` ends in a dot of its own.
            let own = bare.contains('.') && is_country(last);
            out.country = Some(if own { last } else { bare }.to_string());
            parts.pop();
        }
    }
    // Everything up to the last organisation belongs to the institution.
    let last_org = parts
        .iter()
        .rposition(|p| {
            let house = starts_with_any(p, ORGS) || is_place(p) || is_unit(p) || is_trade(p);
            // `12 Observatory Lane`
            house && !is_no_town(p)
        })
        .unwrap_or(0);
    let rest = parts.split_off(last_org + 1);
    let first_org = parts.len() - 1;
    // `Department of X, Some Name, Town`: what follows a unit is its house.
    if first_org == 0 && rest.len() >= 2 && is_department(parts[0]) {
        out.department = Some(parts[0].to_string());
        out.institution = rest[0].to_string();
        place(&rest[1..], &mut out);
        return out;
    }
    let turned = first_org == 1 && is_small(parts[1]) && !is_small(parts[0]);
    if first_org > 0 && is_unit(parts[0]) && !(turned && !is_department(parts[0])) {
        out.department = Some(parts[..first_org].join(", "));
        out.institution = parts[first_org].to_string();
    } else {
        out.institution = parts.join(", ");
    }
    place(&rest, &mut out);
    out
}

/// `Inc.` behind a comma
fn is_firm_end(part: &str) -> bool {
    const ENDS: &[&str] = &[
        "inc",
        "incorporated",
        "ltd",
        "limited",
        "llc",
        "llp",
        "gmbh",
        "corp",
        "co ltd",
        "pty ltd",
        "plc",
        "s r l",
        "srl",
        "s a",
        "s l",
        "b v",
        "bv",
        "l l c",
        "l p",
        "lp",
        "p c",
    ];
    let part = tokens(part).join(" ");
    ENDS.contains(&part.as_str())
}

/// Takes `J. Doe and A. Roe are with the X Institute (e-mail:` apart.
pub fn is_with(text: &str) -> Option<(&str, &str)> {
    let (names, place) = [" is with ", " are with ", " was with ", " were with "]
        .iter()
        .find_map(|w| text.split_once(w))?;
    let place = place.trim_start_matches("the ");
    let place = place.split(" (").next().unwrap_or(place);
    let place = place.trim_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ',' | '('));
    // `S.-M. Ryu is with Daehan Automation, Seoul`: the words say it.
    let house = place.starts_with(char::is_uppercase)
        && tokens(place).len() <= 12
        && (tokens(names).len() <= 12 || are_names(names))
        && !is_sentence(place);
    ((is_place(place) || house) && names.len() < 200).then_some((names, place))
}

/// Whether the sentence starts with people and tells whom they are with.
pub fn says_with(text: &str) -> bool {
    let text = text.trim_start_matches(|c: char| !c.is_alphabetic());
    is_with(text).is_some_and(|(names, _)| {
        let all = tokens(names).len() <= 4 && names.to_lowercase().contains("author");
        all || are_names(names)
    })
}

/// `A. Bee, C. Dee, and E. Fox`
fn are_names(names: &str) -> bool {
    let list = names.replace(" and ", ", ").replace(" & ", ", ");
    let mut list = list.split(',').map(str::trim).filter(|n| !n.is_empty());
    list.all(|n| is_name(without_title(n)))
}

/// Where a list of names goes on with `(gemeinsam mit …`, `, joint work with …`
/// and the like, brackets and spaces included.
pub fn together(line: &str) -> Option<std::ops::Range<usize>> {
    const WITH: &[&str] = &[
        "joint work with",
        "jointly with",
        "joint with",
        "together with",
        "in collaboration with",
        "with contributions from",
        "with contributions by",
        "with the assistance of",
        "with",
        "gemeinsam mit",
        "zusammen mit",
        "in zusammenarbeit mit",
        "unter mitarbeit von",
        "unter mitwirkung von",
        "mit",
        "en collaboration avec",
        "avec la collaboration de",
        "avec la participation de",
        "conjointement avec",
        "avec",
        "en colaboración con",
        "con la colaboración de",
        "junto con",
        "in collaborazione con",
        "con la collaborazione di",
        "insieme a",
        "con",
        "em colaboração com",
        "com a colaboração de",
        "com",
        "in samenwerking met",
        "samen met",
        "met",
        "tillsammans med",
        "i samarbete med",
        "sammen med",
        "i samarbeid med",
        "i samarbejde med",
        "med",
        "wspólnie z",
        "we współpracy z",
        "совместно с",
    ];
    let lower = line.to_lowercase();
    // Else the places would not fit.
    if lower.len() != line.len() {
        return None;
    }
    let found = WITH.iter().filter_map(|word| {
        lower.match_indices(word).find_map(|(at, _)| {
            let before = line[..at].trim_end_matches(['(', '[', ',', ';', '–', '—', ' ', '\u{a0}']);
            let after = &line[at + word.len()..];
            let apart = before.len() < at || at == 0;
            let name = after.trim_start();
            let end = line.len() - name.len();
            let fits = apart
                && name.len() < after.len()
                && name.chars().next().is_some_and(|c| !c.is_lowercase());
            fits.then_some(before.len()..end)
        })
    });
    found.min_by_key(|r| (r.start, std::cmp::Reverse(r.end)))
}

/// `Professora da Universidade do Norte`: the post, and the place.
pub fn post_at(text: &str) -> Option<(&str, &str)> {
    const LINKS: &[&str] = &[
        " da ",
        " do ",
        " de la ",
        " del ",
        " de l’",
        " à l’",
        " an der ",
        " at the ",
        " at ",
        " alla ",
        " presso ",
        " au ",
        " am ",
        " en la ",
        " pela ",
        " pelo ",
        " na ",
        " no ",
        " aan de ",
        " aan het ",
        " van de ",
        " an die ",
        " à la ",
        " de l'",
        " all’",
        " nell’",
        " nella ",
        " nel ",
        " dell’",
        " della ",
        " w ",
        " vid ",
        " ved ",
        " на ",
    ];
    let cut = |(at, len): (usize, usize)| {
        let (post, place) = (&text[..at], &text[at + len..]);
        // `advokátka, Kamenec`
        let town = &text[at..at + len] == ", "
            && !place.contains([' ', ',', '.'])
            && is_name(place)
            && !is_post(place);
        let post_ = is_post(post) || town && is_work(post);
        let whole = post_ && !is_place(post) && (is_place(place) || town);
        (whole && place.starts_with(char::is_uppercase)).then_some((post, place))
    };
    // `Mestranda em Botânica, Universidade do Norte`
    let comma = || text.find(", ").map(|at| (at, 2)).and_then(cut);
    LINKS
        .iter()
        .filter_map(|w| Some((text.find(w)?, w.len())))
        .min()
        .and_then(cut)
        .or_else(comma)
        // `Professora em Escola Básica`, but `Doutor em Geografia`
        .or_else(|| cut((text.find(" em ")?, 4)))
}

/// What somebody does at a place.
pub const WORKS: &[&str] = &[
    "ist",
    "est",
    "è",
    "es",
    "é",
    "er",
    "är",
    "jest",
    "je",
    "lehrt",
    "enseigne",
    "is",
    "was",
    "are",
    "teaches",
    "works",
    "studies",
    "leads",
    "directs",
    "holds",
    "runs",
    "researches",
    "writes",
];

/// `is a botanist at the Wetland Trust and gardens badly`: the place in a
/// sentence about somebody.
pub fn works_at(text: &str) -> Option<String> {
    let verb = text.split_whitespace().next()?;
    if !WORKS.contains(&verb) {
        return None;
    }
    let (_, place) = [
        " at the ",
        " at ",
        " in the ",
        " of the ",
        " an der ",
        " am ",
        " aan de ",
        " aan het ",
        " à l’",
        " à l'",
        " à la ",
        " alla ",
        " all’",
        " presso ",
        " en la ",
        " na ",
        " da ",
        " vid ",
        " ved ",
    ]
    .iter()
    .find_map(|w| text.split_once(w))?;
    let mut out: Vec<&str> = Vec::new();
    for word in place.split_whitespace() {
        let small = [
            "of", "for", "the", "and", "de", "la", "der", "für", "in", "van", "het", "di", "del",
            "della", "degli", "do", "da", "des", "du", "und", "et",
        ]
        .contains(&word);
        if !small && !word.starts_with(char::is_uppercase) {
            break;
        }
        out.push(word);
        if word.ends_with(['.', ';']) {
            break;
        }
    }
    while out
        .last()
        .is_some_and(|w| w.starts_with(char::is_lowercase))
    {
        out.pop();
    }
    let place = out.join(" ");
    let place = place.trim_end_matches(['.', ',', ';']).to_string();
    is_place(&place).then_some(place)
}

/// Whether a list of names, possibly shortened to `J. Doe`, has this person.
pub fn mentions(names: &str, person: &str) -> bool {
    let all = [
        "the authors",
        "both authors",
        "all authors",
        "authors",
        "all the authors",
    ];
    if all.contains(&names.trim().to_lowercase().as_str()) {
        return true;
    }
    let list = tokens(&super::text::fold(names));
    let person = person.split([',', '(']).next().unwrap_or(person);
    tokens(&super::text::fold(person))
        .iter()
        .rfind(|w| {
            // `Fay E.` is Fay.
            let initial = w.len() == 1;
            !initial && !matches!(w.as_str(), "ii" | "iii" | "iv" | "jr" | "sr")
        })
        .is_some_and(|family| list.contains(family))
}

/// `8`, `ул. Лесная`, `Am Weg 3`: a part of an address that is no town.
fn is_no_town(part: &str) -> bool {
    // `Universitetsparken 5`, `Hochschulring 12a`: whatever the street is
    // called after
    const ENDS: &[&str] = &[
        "parken", "platz", "ring", "straße", "strasse", "gatan", "gata", "gade", "vej", "veien",
        "vegen", "vägen", "weg", "allee", "laan", "plein", "plads", "plass", "damm", "ufer",
        "katu", "straat",
    ];
    if let Some((street, number)) = part.trim().split_once(' ') {
        let digits = number.trim_end_matches(|c: char| c.is_ascii_lowercase());
        let counted = (1..=4).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
        let street = street.to_lowercase();
        if counted && number.len() < digits.len() + 2 && ENDS.iter().any(|e| street.ends_with(e)) {
            return true;
        }
    }
    const WORDS: &[&str] = &[
        "ул",
        "улица",
        "пр",
        "проспект",
        "пер",
        "д",
        "rue",
        "calle",
        "via",
        "viale",
        "avenue",
        "ave",
        "av",
        "avenida",
        "rua",
        "street",
        "st",
        "road",
        "rd",
        "lane",
        "drive",
        "box",
        "postbus",
        "postfach",
        "str",
        "ul",
        "blvd",
        "boulevard",
        "quai",
        "allée",
        "chemin",
        "platz",
        "weg",
        "gasse",
        "allee",
        "carrer",
        "plaza",
        "piazza",
        "praça",
        "rúa",
    ];
    let lower = part.to_lowercase();
    let mut words = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty());
    let digit = part.contains(|c: char| c.is_ascii_digit());
    !part.contains(char::is_alphabetic)
        || lower.starts_with("ул.")
        || digit
            && words.any(|w| WORDS.contains(&w) || w.ends_with("straße") || w.ends_with("strasse"))
}

/// Reads what follows the organisation: street, town, region.
pub fn place(parts: &[&str], out: &mut Affiliation) {
    let own = |s: &str| Some(s.to_string());
    // `12 Weir Lane, Leith, EH6 4QX`
    if let [before @ .., town, code] = parts {
        if is_postcode(code) && !is_region(code) && !is_no_town(town) && !is_region(town) {
            out.postcode = own(code);
            let before: Vec<&str> = before.iter().chain([town]).copied().collect();
            return place(&before, out);
        }
    }
    // `000025 Town, ул. Лесная, 8` has the town in front.
    let town = parts.iter().rposition(|p| !is_no_town(p));
    if let Some(at) = town.filter(|&at| at + 1 < parts.len()) {
        out.address = (at > 0).then(|| parts[..at].join(", "));
        out.city = Some(parts[at..].join(", "));
        return;
    }
    match parts {
        [] => {}
        [street] if is_no_town(street) && street.contains(char::is_alphabetic) => {
            out.address = own(street);
        }
        [region] if is_county(region, out.country.as_deref()) => out.region = own(region),
        [city] => out.city = own(city),
        [city, region] if is_region(region) && !is_no_town(city) => {
            out.city = own(city);
            out.region = own(region);
        }
        [address @ .., city, region] if is_region(region) && !is_no_town(city) => {
            out.address = Some(address.join(", "));
            out.city = own(city);
            out.region = own(region);
        }
        [address @ .., city] => {
            out.address = Some(address.join(", "));
            out.city = own(city);
        }
    }
}

/// `BA` in Brazil, `Co. Sligo`: a region with no town before it.
fn is_county(text: &str, country: Option<&str>) -> bool {
    let brazil = country.is_some_and(|c| matches!(c, "Brasil" | "Brazil"));
    let state = brazil && text.len() == 2 && text.chars().all(|c| c.is_ascii_uppercase());
    state
        || text
            .strip_prefix("Co. ")
            .is_some_and(|r| r.starts_with(char::is_uppercase))
}

/// `Fatigue Branch`, `Lehrstuhl für Stahlbau`, `Office of Bridges`: a part of
/// some house that is not named.
pub fn is_part_of_house(text: &str) -> bool {
    const FIRST: &[&str] = &[
        "office",
        "school",
        "section",
        "sección",
        "seção",
        "sezione",
        "sektion",
        "amt",
        "referat",
        "chair",
        "chaire",
        "cátedra",
        "cattedra",
        "professur",
        "dipartimento",
        "facoltà",
        "nodaļa",
        "wydziału",
        "fachbereich",
        "fachgebiet",
        "institutionen",
        "katedra",
        "katedry",
        "zakład",
        "wydział",
        "кафедра",
        "факультет",
        "отдел",
        "servicio",
        "service",
        "división",
        "division",
        "afdeling",
        "avdelning",
        "avdelingen",
        "osasto",
        "bölümü",
        "vakgroep",
    ];
    let list = tokens(text);
    let first = list.first().map(String::as_str).unwrap_or_default();
    let last = list.last().map(String::as_str).unwrap_or_default();
    let sure = ["branch", "division", "department", "section"].contains(&last);
    let part = ["unit", "group"].contains(&last) && !is_firm(text);
    !text.contains(", ")
        && !is_house(text)
        && list.len() > 1
        && (is_department(text) || FIRST.contains(&first) || sure || part)
}

/// Whether this is a whole organisation rather than a part of one.
pub fn is_house(text: &str) -> bool {
    const HOUSES: &[&str] = &[
        "universi",
        "uniwersy",
        "универси",
        "college",
        "polytechn",
        "politech",
        "hochschule",
        "academy",
        "akadem",
        "hospital",
        "museum",
    ];
    let text = text.to_lowercase();
    HOUSES.iter().any(|h| text.contains(h))
}

/// `Three Rivers, MI`
pub fn is_region_end(text: &str) -> bool {
    text.rsplit_once(", ")
        .is_some_and(|(_, last)| is_region(last))
}

/// `Pagewise Inc.`, `Huttenet Collective`: words that no person is called.
/// Weaker than [`is_place`], so only the whole block makes use of it.
pub fn is_firm(text: &str) -> bool {
    // `Pellew Vane Associates`, but not `Research Associates`
    const POSTS: &[&str] = &[
        "research",
        "clinical",
        "teaching",
        "postdoctoral",
        "senior",
        "faculty",
        "visiting",
        "graduate",
        "programme",
        "program",
        "policy",
        "project",
    ];
    let house = text.split(", ").next().unwrap_or_default();
    // `Vane Structural Consultants`: one person is not several.
    const TRADES: &[&str] = &[
        "consultants",
        "consulting",
        "engineers",
        "surveyors",
        "architects",
        "solicitors",
        "planners",
        "contractors",
        "advisers",
        "advisors",
        "conservators",
        "geologists",
        "ingenieure",
        "architekten",
        "ingénieurs",
        "architectes",
        "consultores",
        "arquitectos",
        "ingenieros",
        "ingegneri",
        "architetti",
        "rådgivere",
        "arkitekter",
        "ingeniører",
    ];
    let mut large = house.split_whitespace();
    let plural = tokens(house)
        .pop()
        .is_some_and(|w| TRADES.contains(&w.as_str()));
    if plural
        && house.contains(' ')
        && large.all(|w| w == "and" || !w.starts_with(char::is_lowercase))
        && !tokens(house)
            .first()
            .is_some_and(|w| POSTS.contains(&w.as_str()))
    {
        return true;
    }
    // `Saffron AI`, but not `Li Ai`
    if house.ends_with(" AI") && house.contains(char::is_lowercase) {
        return true;
    }
    if let Some(before) = house.strip_suffix(" Associates") {
        if !tokens(before).iter().any(|w| POSTS.contains(&w.as_str())) {
            return true;
        }
    }
    const FIRMS: &[&str] = &[
        "parish",
        "diocese",
        "seminary",
        "foro",
        "convent",
        "sąd",
        "soud",
        "суд",
        "tribunale",
        "cour",
        "corte",
        "rechtbank",
        "domstol",
        "tingrett",
        "käräjäoikeus",
        "foundry",
        "brewery",
        "shipyard",
        "shipyards",
        "farm",
        "farms",
        "workshop",
        "workshops",
        "bakery",
        "dairy",
        "quarry",
        "zoo",
        "aquarium",
        "theatre",
        "orchestra",
        "choir",
        "railway",
        "railways",
        "airlines",
        "airways",
        "insurance",
        "mines",
        "nursery",
        "ferries",
        "fisheries",
        "textiles",
        "ceramics",
        "optics",
        "robotics",
        "analytics",
        "aerospace",
        "biotech",
        "biotechnologies",
        "pharma",
        "pharmaceuticals",
        "chemicals",
        "prosthetics",
        "motors",
        "instruments",
        "semiconductor",
        "semiconductors",
        "electronics",
        "beverages",
        "brigade",
        "regiment",
        "corps",
        "embassy",
        "airport",
        "tribunal",
        "pharmacy",
        "kindergarten",
        "lyceum",
        "engineering",
        "acoustics",
        "dynamics",
        "logistics",
        "holdings",
        "industries",
        "enterprises",
        "ventures",
        "estate",
        "vineyards",
        "ateliers",
        "brauerei",
        "werft",
        "gärtnerei",
        "werkstatt",
        "verlag",
        "theater",
        "orchester",
        "bäckerei",
        "fabrik",
        "manufaktur",
        "kanzlei",
        "apotheke",
        "reederei",
        "stadtwerke",
        "brasserie",
        "boulangerie",
        "atelier",
        "théâtre",
        "orchestre",
        "panadería",
        "astillero",
        "astilleros",
        "teatro",
        "orquesta",
        "birrificio",
        "cantiere",
        "officina",
        "officine",
        "fabbrica",
        "fábrica",
        "brouwerij",
        "scheepswerf",
        "bryggeri",
        "verft",
        "verksted",
        "verkstad",
        "teater",
        "inc",
        "ltd",
        "llc",
        "llp",
        "pty",
        "sarl",
        "kft",
        "zrt",
        "gmbh",
        "corp",
        "plc",
        "ag",
        "srl",
        "collective",
        "cooperative",
        "conservatory",
        "conservatorium",
        "observatory",
        "observatorium",
        "systems",
        "solutions",
        "technologies",
        "technology",
        "labs",
        "works",
        "studio",
        "studios",
        "trust",
        "council",
        "agency",
        "authority",
        "association",
        "society",
        "foundation",
        "company",
        "consulting",
        "partners",
        "services",
        "software",
        "press",
        "archive",
        "archives",
        "bureau",
        "office",
        "service",
        "observatoire",
        "conservatoire",
        "conservatorio",
        "osservatorio",
        "observatorio",
    ];
    // `Bee e Figli S.r.l.`
    let form = |w: &str| {
        let form = w.to_lowercase().replace('.', "");
        // `Bee A/S`, `Bee AB`: these are no initials.
        matches!(
            w,
            "A/S" | "AB" | "AS" | "ApS" | "OÜ" | "ASA" | "Oy" | "Oyj" | "BV" | "NV" | "SA" | "SpA"
        ) || w.contains('.')
            && matches!(
                &*form,
                "srl" | "sa" | "kk" | "bv" | "nv" | "sl" | "spa" | "ev" | "co"
            )
    };
    let start = text.split(',').next().unwrap_or_default().trim();
    let last = |t: &str| t.rsplit_once(' ').is_some_and(|(_, w)| form(w));
    let short = last(text.trim()) || last(start);
    let words = tokens(text);
    words.len() > 1 && (short || words.iter().any(|w| FIRMS.contains(&w.as_str())))
}

/// `Huttenet (first and second author)`: the place, and which of the names
/// above it belong there.
pub fn ordinals(line: &str) -> Option<(&str, Vec<usize>)> {
    const WORDS: &[&str] = &[
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth",
    ];
    const COUNT: &[&str] = &[
        "one", "two", "three", "four", "five", "six", "seven", "eight",
    ];
    let (place, said) = line.trim().trim_end_matches('.').rsplit_once('(')?;
    let said = tokens(said.strip_suffix(')')?);
    let (last, said) = said.split_last()?;
    if !matches!(last.as_str(), "author" | "authors") {
        return None;
    }
    let mut out = Vec::new();
    for (at, word) in said.iter().enumerate() {
        let nth = |w: &String| {
            let digits: String = w.chars().take_while(char::is_ascii_digit).collect();
            let ends = ["st", "nd", "rd", "th"];
            let typed = ends.iter().any(|e| *w == format!("{digits}{e}"));
            let known = WORDS.iter().position(|k| k == w);
            known.or(digits
                .parse::<usize>()
                .ok()
                .filter(|_| typed)?
                .checked_sub(1))
        };
        let nth = |w: &String| WORDS.iter().position(|k| k == w).or_else(|| nth(w));
        // `first two authors`
        let several = COUNT.iter().position(|c| c == word);
        match (nth(word), several) {
            (Some(n), _) => out.push(n),
            (None, Some(n)) if at > 0 && said[at - 1] == "first" => out.extend(1..=n),
            (None, None) if matches!(word.as_str(), "and" | "the") => {}
            _ => return None,
        }
    }
    (!out.is_empty()).then_some((place.trim(), out))
}

/// `Huttenet, Akureyri, Iceland`: at least two parts, all of names.
pub fn is_address(text: &str) -> bool {
    const SMALL: &[&str] = &[
        "of", "the", "for", "and", "de", "la", "del", "der", "di", "des", "du", "und", "van", "y",
        "og", "och", "i", "e", "et", "da", "do", "dos", "das", "dello", "della", "el", "los",
        "las", "le", "les", "im", "am", "zu", "für", "von", "vom", "zum", "zur", "in", "on", "at",
        "på", "för", "til", "ve", "és", "en", "het", "voor", "ja", "sur", "sous", "aux", "au",
    ];
    let parts: Vec<&str> = text.split(", ").map(str::trim).collect();
    let word = |w: &str| {
        SMALL.contains(&w)
            || w.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit() || c == '&')
    };
    let part = |p: &&str| {
        p.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit())
            && p.split_whitespace().count() <= 6
            && p.split_whitespace().all(word)
    };
    parts.len() > 1
        && parts.iter().all(part)
        && !is_post(text)
        && !text.contains(['@', ':', ';', '('])
}

/// `Huttenet`, but not `Deceased`
pub fn is_one_name(text: &str) -> bool {
    let text = text.trim().trim_end_matches('.');
    let mut chars = text.chars();
    text.chars().count() > 3
        && chars.next().is_some_and(char::is_uppercase)
        && chars.all(|c| c.is_alphabetic() || matches!(c, '-' | '’' | '\''))
        && !is_status(text)
        && !is_post(text)
        && !is_degree(text)
        && !is_membership(text)
        && !is_country(text)
        && !says_equal(text)
        && !says_corresponding(text)
}

/// What a line under a name is that names no place where one works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoHome {
    /// `Same`: the place of the author before.
    Same,
    /// `Supervised by Prof. E. Fox`, `Candidate number 4017`: true of the author.
    Remark,
    /// `12 November 2024`, `Working paper`: about the text.
    Text,
}

/// `Supervised by Prof. E. Fox`, `betreut von …`, `Advisor: E. Fox`,
/// `Prof. E. Fox (supervisor)`: who helped with a thesis, wherever that one
/// works.
pub fn is_supervision(text: &str) -> bool {
    /// Somebody follows at once.
    const BY: &[&str] = &[
        "supervised by",
        "co supervised by",
        "jointly supervised by",
        "advised by",
        "mentored by",
        "directed by",
        "under the supervision of",
        "under the direction of",
        "under the guidance of",
        "under supervision of",
        "betreut von",
        "betreut durch",
        "unter der betreuung von",
        "unter der leitung von",
        "unter anleitung von",
        "encadré par",
        "encadrée par",
        "dirigé par",
        "dirigée par",
        "sous la direction de",
        "sous la direction du",
        "sous la direction d",
        "sous la supervision de",
        "dirigido por",
        "dirigida por",
        "dirigit per",
        "bajo la dirección de",
        "bajo la supervisión de",
        "tutorizado por",
        "orientado por",
        "orientada por",
        "sob a orientação de",
        "sotto la supervisione di",
        "sotto la guida di",
        "begeleid door",
        "onder begeleiding van",
        "handledd av",
        "handledare",
        "vejledt af",
        "veiledet av",
        "pod kierunkiem",
        "pod vedením",
        "под руководством",
    ];
    /// What such a person is called.
    const WHO: &[&str] = &[
        "supervisor",
        "supervisors",
        "co supervisor",
        "co supervisors",
        "advisor",
        "advisors",
        "adviser",
        "advisers",
        "mentor",
        "tutor",
        "tutors",
        "tutor aziendale",
        "tutor accademico",
        "tutor académico",
        "examiner",
        "examiners",
        "betreuer",
        "betreuerin",
        "betreuung",
        "erstbetreuer",
        "erstbetreuerin",
        "zweitbetreuer",
        "zweitbetreuerin",
        "doktorvater",
        "doktormutter",
        "gutachter",
        "gutachterin",
        "erstgutachter",
        "erstgutachterin",
        "zweitgutachter",
        "zweitgutachterin",
        "directeur de thèse",
        "directrice de thèse",
        "directeur de mémoire",
        "directrice de mémoire",
        "encadrant",
        "encadrante",
        "encadrants",
        "encadrement",
        "director de tesis",
        "directora de tesis",
        "director del trabajo",
        "directora del trabajo",
        "orientador",
        "orientadora",
        "coorientador",
        "coorientadora",
        "relatore",
        "relatrice",
        "correlatore",
        "correlatrice",
        "begeleider",
        "begeleiders",
        "promotor",
        "vejleder",
        "veileder",
        "handledare",
        "ohjaaja",
        "vedoucí práce",
        "témavezető",
        "danışman",
        "научный руководитель",
        "指導教員",
        "指导教师",
        "指導教授",
        "指導老師",
        "指导老师",
        "导师",
        "導師",
        "口試委員",
        "지도교수",
    ];
    /// Which work it is about.
    const OF: &[&str] = &[
        "thesis ",
        "phd ",
        "ph d ",
        "doctoral ",
        "masters ",
        "master s ",
        "academic ",
        "main ",
        "primary ",
        "second ",
        "first ",
        "faculty ",
        "project ",
        "dissertation ",
    ];
    let text = text.trim_matches(['(', ')', '[', ']', ' ', '.']);
    let words = tokens(text).join(" ");
    let mut start = words.as_str();
    while let Some(rest) = OF.iter().find_map(|w| start.strip_prefix(w)) {
        start = rest;
    }
    let begins = |w: &&str| {
        let rest = start.strip_prefix(*w);
        rest.is_some_and(|r| r.starts_with(' ') && r.len() > 1)
    };
    // `Praca napisana pod kierunkiem`, `Thesis written under the supervision of`
    let ends = |w: &&str| w.contains(' ') && start.ends_with(&format!(" {w}"));
    if BY.iter().any(begins) || start.split(' ').count() <= 9 && BY.iter().any(ends) {
        return true;
    }
    let titled = |t: &str| without_title(t.trim()) != t.trim();
    // `Advisor: E. Fox`, `Supervisor Prof. E. Fox`; `Mentor Graphics` is a house.
    if let Some((label, name)) = text.split_once([':', '：']) {
        // `Supervisor at the company: …`, not `PhD student (supervisor: …)`
        let whole = !label.contains(['(', ',']);
        let label = tokens(label).join(" ");
        let few = whole && label.split(' ').count() <= 7;
        let label = format!(" {label} ");
        let role = |w: &&str| few && label.contains(&format!(" {w} "));
        if !name.trim().is_empty() && WHO.iter().any(role) {
            return true;
        }
    }
    let after = |w: &&str| {
        let skip = w.split(' ').count() + words[..words.len() - start.len()].split(' ').count() - 1;
        let rest: Vec<&str> = text.split_whitespace().skip(skip).collect();
        titled(&rest.join(" "))
    };
    if WHO.iter().any(|w| begins(w) && after(w)) {
        return true;
    }
    // `Prof. E. Fox, supervisor`
    let ends = |w: &&str| words.ends_with(&format!(" {w}"));
    titled(text) && WHO.iter().any(ends)
}

/// `Candidate number: 4017`, `Matr.-Nr. 40 17 22`, `Student ID 4017`
fn is_enrolment(text: &str) -> bool {
    const WHOSE: &[&str] = &[
        "candidate",
        "student",
        "matriculation",
        "matric",
        "registration",
        "enrolment",
        "enrollment",
        "exam",
        "examination",
        "roll",
        "kandidaten",
        "prüfungs",
        "étudiant",
        "étudiante",
        "estudiante",
        "alumno",
        "matrícula",
        "expediente",
        "matricola",
        "albumu",
        "indeksu",
        "kandidat",
        "зачетной",
        "зачётной",
        "студенческий",
    ];
    const NUMBER: &[&str] = &[
        "number",
        "no",
        "nr",
        "id",
        "code",
        "nummer",
        "numéro",
        "número",
        "num",
        "n",
        "numero",
        "numer",
        "номер",
    ];
    const ONE: &[&str] = &[
        "matrikel",
        "matr",
        "matrikelnr",
        "matrikelnummer",
        "kandidatennummer",
        "studentnummer",
        "studentnr",
        "studienummer",
        "studentnumber",
        "kandidatnummer",
        "opiskelijanumero",
        "matricola",
        "matrícula",
        "學號",
        "学号",
        "学籍番号",
        "학번",
    ];
    let words = tokens(text);
    let digits = text.chars().filter(char::is_ascii_digit).count();
    let first = words
        .iter()
        .take_while(|w| !w.contains(|c: char| c.is_ascii_digit()));
    let label: Vec<&str> = first.map(String::as_str).collect();
    let has = |list: &[&str]| label.iter().any(|w| list.contains(w));
    digits >= 2
        && (1..=4).contains(&label.len())
        && (ONE.contains(&label[0]) || has(WHOSE) && has(NUMBER))
}

/// Whether a line begins with somebody's post: `PhD student`, `Head of Data`.
/// `Ann Partner` and `Studio Lead` may be anything.
fn is_own_post(text: &str) -> bool {
    if is_chair_unit(text) {
        return false;
    }
    const FIRST: &[&str] = &[
        "professor",
        "professorin",
        "prof",
        "phd",
        "doctoral",
        "postdoctoral",
        "postdoc",
        "associate",
        "assistant",
        "adjunct",
        "senior",
        "junior",
        "full",
        "visiting",
        "graduate",
        "undergraduate",
        "msc",
        "bsc",
        "master",
        "masters",
        "research",
        "lecturer",
        "reader",
        "doktorand",
        "doktorandin",
        "doctorant",
        "doctorante",
        "profesor",
        "profesora",
        "professeur",
        "professeure",
        "dottorando",
        "dottoranda",
        "student",
        "candidate",
        "director",
        "curator",
        "librarian",
        "teaching",
        "honorary",
        "chief",
        "principal",
        "data",
        "software",
        "staff",
        "lead",
        "engineer",
        "scientist",
        "researcher",
        "manager",
        "analyst",
        "statistician",
        "consultant",
        "coordinator",
        "investigator",
        "maître",
        "maîtresse",
        "chargé",
        "chargée",
        "chercheur",
        "chercheuse",
        "investigador",
        "investigadora",
        "pesquisador",
        "pesquisadora",
        "ricercatore",
        "ricercatrice",
        "wissenschaftlicher",
        "wissenschaftliche",
        "akademischer",
        "akademische",
        "leiter",
        "leiterin",
        "ingenieur",
        "ingenieurin",
        "ingeniero",
        "ingeniera",
        "ingénieur",
        "ingénieure",
        "ingegnere",
    ];
    /// Posts that are no part of the name of a firm.
    const ALONE: &[&str] = &[
        "teacher",
        "founder",
        "cofounder",
        "co founder",
        "ceo",
        "cto",
        "lehrer",
        "lehrerin",
        "studentin",
        "enseignant",
        "enseignante",
        "étudiant",
        "étudiante",
        "estudiante",
        "studente",
        "studentessa",
    ];
    let words = tokens(text);
    let line = words.join(" ");
    let head = line.starts_with("head of ") || line.starts_with("leader of ");
    let first = words.first().is_some_and(|w| FIRST.contains(&w.as_str()));
    let alone = |w: &&str| {
        let rest = line.strip_prefix(*w);
        rest.is_some_and(|r| r.is_empty() || r.starts_with(' ')) && words.len() <= 5
    };
    // `MSc student in Fog`
    let what = [" in ", " für ", " en ", " em "].iter();
    let what = what
        .filter_map(|w| text.find(w))
        .min()
        .unwrap_or(text.len());
    let named = is_post(text) || is_post(&text[..what]);
    !is_firm(text) && (named && (first || head) || ALONE.iter().any(alone))
}

/// Whether a remark tells what somebody is and needs the name in front:
/// `PhD student`, `Member of the Fog Society`, `Retired`.
pub fn is_of_person(text: &str) -> bool {
    const STARTS: &[&str] = &[
        "member",
        "fellow",
        "mitglied",
        "membre",
        "miembro",
        "membro",
        "retired",
        "emerit",
        "deceased",
        "im ruhestand",
        "verstorben",
        "jubilad",
        "retraité",
        "now at",
        "currently",
        "formerly",
        "on leave",
        "lives in",
        "born in",
        "based in",
    ];
    let line = tokens(text).join(" ");
    let first = text.split(", ").next().unwrap_or_default();
    is_own_post(first)
        || is_degree(first)
        || is_enrolment(text)
        || STARTS.iter().any(|w| line.starts_with(w))
}

/// `Fog Letters 12 (2024)`: where something was printed.
fn is_dated_issue(text: &str) -> bool {
    let year = text.trim_end_matches('.').strip_suffix(')');
    let year = year.and_then(|t| t.rsplit_once(" ("));
    year.is_some_and(|(before, year)| {
        year.len() == 4
            && year.bytes().all(|b| b.is_ascii_digit())
            && before.ends_with(|c: char| c.is_ascii_digit())
            && before.starts_with(char::is_alphabetic)
    })
}

/// `Written during a stay at Orchard University`, `Based in Lima`: begins with
/// what was done, and where or by whom.
fn is_done(text: &str) -> bool {
    const DONE: &[&str] = &[
        "written",
        "presented",
        "prepared",
        "produced",
        "completed",
        "created",
        "typeset",
        "revised",
        "delivered",
        "published",
        "translated",
        "edited",
        "based",
        "funded",
        "supported",
        "sponsored",
        "educated",
        "supervised",
        "advised",
        "read",
        "posted",
        "geschrieben",
        "erstellt",
        "verfasst",
        "angefertigt",
        "vorgetragen",
        "gehalten",
        "gefördert",
        "écrit",
        "écrite",
        "rédigé",
        "rédigée",
        "présenté",
        "présentée",
        "préparé",
        "préparée",
        "réalisé",
        "réalisée",
        "financé",
        "financée",
        "escrito",
        "presentado",
        "realizado",
        "realizada",
        "elaborado",
        "elaborada",
        "financiado",
        "financiada",
        "scritto",
        "presentato",
        "svolto",
        "svolta",
        "realizzato",
        "realizzata",
        "geschreven",
        "gepresenteerd",
    ];
    const HOW: &[&str] = &[
        "by", "during", "at", "for", "in", "on", "while", "with", "under", "as", "von", "durch",
        "während", "bei", "beim", "im", "am", "an", "unter", "für", "als", "par", "à", "au", "en",
        "dans", "lors", "pour", "sous", "avec", "pendant", "por", "para", "durante", "bajo", "con",
        "da", "per", "nel", "presso", "door", "tijdens", "voor", "bij",
    ];
    let words = tokens(text);
    matches!(&words[..], [done, how, _, ..]
        if DONE.contains(&done.as_str()) && HOW.contains(&how.as_str()))
}

/// `I hereby certify that I have written this thesis myself`: what a student
/// signs, neither an abstract nor a place nor a note of the title.
pub fn is_declaration(text: &str) -> bool {
    const SAYS: &[&str] = &[
        "i hereby",
        "we hereby",
        "i the undersigned",
        "i agree to",
        "i agree that",
        "i confirm that",
        "i certify that",
        "i declare that",
        "i declare under",
        "i affirm",
        "hiermit erkläre",
        "hiermit versichere",
        "hiermit bestätige",
        "hiermit bestätigen",
        "hiermit erklären",
        "hiermit versichern",
        "ich erkläre",
        "ich versichere",
        "ich bestätige",
        "ich bin damit einverstanden",
        "ich bin einverstanden",
        "ich habe die vorliegende",
        "je soussigné",
        "je soussignée",
        "je déclare",
        "je certifie",
        "declaro que",
        "declaro bajo",
        "declaro para",
        "yo declaro",
        "eu declaro",
        "il sottoscritto",
        "la sottoscritta",
        "dichiaro",
        "hierbij verklaar",
        "ik verklaar",
        "hierdoor verklaar",
        "härmed intygar",
        "jag intygar",
        "jeg erklærer",
        "vakuutan",
        "prohlašuji",
        "vyhlasujem",
        "oświadczam",
        "niniejszym oświadczam",
        "izjavljujem",
        "alulírott",
        "本人",
    ];
    let text = text.trim_start_matches(|c: char| !c.is_alphanumeric());
    let long = tokens(text).len() > 10 || text.chars().filter(|c| is_east_asian(*c)).count() > 20;
    let start: Vec<String> = tokens(text).into_iter().take(6).collect();
    let start = format!("{} ", start.join(" "));
    // `We hereby show`, `I declare no conflict`: what a paper says itself.
    let about = [
        "thesis",
        "plagiarism",
        "plagiarised",
        "plagiat",
        "plagiate",
        "plagio",
        "dissertation",
        "work",
        "report",
        "paper",
        "arbeit",
        "abschlussarbeit",
        "angaben",
        "quellen",
        "sources",
        "mémoire",
        "travail",
        "trabajo",
        "trabalho",
        "tesi",
        "tesis",
        "elaborato",
        "scriptie",
        "uppsats",
        "oppgaven",
        "práci",
        "pracę",
        "praca",
        "論文",
        "论文",
    ];
    let words = tokens(text);
    long && SAYS
        .iter()
        .any(|w| start.starts_with(&format!("{w} ")) || *w == "本人" && text.starts_with(w))
        && (words.iter().any(|w| about.contains(&w.as_str()))
            || text.contains("論文")
            || text.contains("论文"))
        && !start.starts_with("we hereby show")
}

/// A line of a thesis' or a report's cover that names neither its authors nor
/// where they are: `Projektarbeit 1 (T3_2000)`, `Training Company: Corp SE`.
pub fn is_cover_line(text: &str) -> bool {
    const WORKS: &[&str] = &[
        "projektarbeit",
        "studienarbeit",
        "bachelorarbeit",
        "masterarbeit",
        "diplomarbeit",
        "hausarbeit",
        "seminararbeit",
        "abschlussarbeit",
        "facharbeit",
        "belegarbeit",
        "praxisbericht",
        "praktikumsbericht",
        "projektbericht",
        "laborbericht",
        "übungsblatt",
        "bachelorthesis",
        "masterthesis",
        "abgabedatum",
        "matrikelnummer",
        "matrikelnummern",
        "studiengang",
        "studiengangs",
        "kandidatnummer",
    ];
    let words = tokens(text);
    if words.is_empty() || words.len() > 12 || text.contains('@') || is_sentence(text) {
        return false;
    }
    WORKS.contains(&words[0].as_str()) || is_kind_of_thesis(&words) || is_firm_label(text)
}

/// `Bakalářská práce`, `TRABAJO DE FIN DE GRADO`: nothing but what kind of work.
pub fn is_kind_of_thesis(words: &[String]) -> bool {
    const KINDS: &[&str] = &[
        "bachelor thesis",
        "bachelor s thesis",
        "master thesis",
        "master s thesis",
        "diploma thesis",
        "bakalářská práce",
        "diplomová práce",
        "disertační práce",
        "bakalárska práca",
        "diplomová práca",
        "bakalaura darbs",
        "maģistra darbs",
        "kursa darbs",
        "bakalauro darbas",
        "magistro darbas",
        "praca licencjacka",
        "praca inżynierska",
        "praca magisterska",
        "praca dyplomowa",
        "bakalaureusetöö",
        "magistritöö",
        "lõputöö",
        "trabajo de fin de grado",
        "trabajo fin de grado",
        "trabajo de fin de máster",
        "trabajo fin de máster",
        "treball de fi de grau",
        "treball de fi de màster",
        "trabalho de conclusão de curso",
        "tesi di laurea",
        "tesi di laurea magistrale",
        "mémoire de master",
        "mémoire de fin d études",
        "rapport de stage",
        "bachelorproef",
        "masterproef",
        "bachelorscriptie",
        "masterscriptie",
        "kandidatuppsats",
        "examensarbete",
        "masteruppsats",
        "bacheloroppgave",
        "masteroppgave",
        "bachelorprojekt",
        "kandidatspeciale",
        "kandidaatintutkielma",
        "diplomsko delo",
        "magistrsko delo",
        "završni rad",
        "diplomski rad",
        "szakdolgozat",
        "diplomamunka",
        "diplomaterv",
        "lisans tezi",
        "yüksek lisans tezi",
        "курсовая работа",
        "дипломная работа",
        "выпускная квалификационная работа",
        "магистерская диссертация",
    ];
    let line = words.join(" ");
    KINDS.contains(&line.replace(['’', '\''], " ").as_str())
}

/// `Training Company: Corp SE Berlin`
pub fn is_firm_label(text: &str) -> bool {
    const FIRMS: &[&str] = &[
        "company",
        "ausbildungsfirma",
        "ausbildungsbetrieb",
        "ausbildungsstätte",
        "firma",
        "partnerunternehmen",
        "unternehmen",
        "entreprise",
        "empresa",
        "azienda",
        "bedrijf",
    ];
    let label = text.split_once([':', '：']).map(|(label, _)| tokens(label));
    label.is_some_and(|l| l.len() <= 4 && l.iter().any(|w| FIRMS.contains(&w.as_str())))
}

/// `Group 4`, `Section 3, Group B`, `Class 7b`: who sits in which class.
fn is_class(words: &[String]) -> bool {
    const CLASSES: &[&str] = &[
        "group",
        "team",
        "section",
        "class",
        "year",
        "table",
        "bench",
        "gruppe",
        "klasse",
        "semester",
        "groupe",
        "classe",
        "grupo",
        "clase",
        "gruppo",
        "groep",
        "klas",
        "группа",
        "класс",
        "курс",
    ];
    let digits = |w: &String| w.contains(|c: char| c.is_ascii_digit());
    let any = words.iter().any(digits);
    // `ФХ-301` is one number.
    let number = |w: &String| {
        let len = w.chars().count();
        len == 1 || len <= 5 && digits(w) || len <= 3 && any
    };
    let (names, rest): (Vec<_>, Vec<_>) = words.iter().partition(|w| CLASSES.contains(&w.as_str()));
    !names.is_empty()
        && rest.len() >= names.len()
        && rest.len() <= 2 * names.len()
        && rest.into_iter().all(number)
}

/// `Donostia, Spain`: a town, and nobody's house.
fn is_town_and_country(text: &str) -> bool {
    text.split_once(", ").is_some_and(|(town, country)| {
        (is_country(country) || is_region(country)) && !is_place(town) && !is_firm(town)
    })
}

/// The place in a line under a name, and what else the line says of the
/// author: `Orchard University, supervised by E. Fox`, `Engineer, Kestrel Inc.`
pub fn place_and_remark(text: &str) -> (&str, Option<&str>) {
    // `Student at Orchard University`
    if let Some((post, place)) = post_at(text) {
        if is_own_post(post) && no_home(place).is_none() {
            return (place, Some(post));
        }
    }
    // `Orchard University (now at Stellar Robotics)`
    let inside = text.strip_suffix(')').and_then(|t| t.rsplit_once(" ("));
    if let Some((place, remark)) = inside {
        if no_home(remark) == Some(NoHome::Remark) {
            return (place, Some(remark));
        }
    }
    let commas = || text.match_indices(", ").map(|(at, _)| at);
    if let Some(at) = commas().next() {
        let (first, rest) = (&text[..at], text[at + 2..].trim_start());
        // `Master baker, Bee & Daughters, Lorne`; what stands before nothing
        // but a town is all that tells where somebody works.
        let named = is_post(first)
            && !is_town_and_country(rest)
            && rest.contains(", ")
            && rest.starts_with(char::is_uppercase)
            && no_home(rest).is_none();
        let house = is_place(rest) || is_firm(rest) || named;
        let head = first.to_lowercase().starts_with("head of ");
        // Behind a supervisor stands the supervisor's place.
        let own = is_of_person(first) || is_class(&tokens(first));
        let remark = head || own && !is_place(first);
        if house && remark {
            return (rest, Some(first));
        }
    }
    let remark = |at: usize| {
        let rest = text[at + 2..].trim_start();
        let dated = is_date_without_year(rest) && rest.contains(|c: char| c.is_ascii_digit());
        dated || no_home(rest) == Some(NoHome::Remark)
    };
    match commas().find(|at| remark(*at)) {
        Some(at) => (&text[..at], Some(text[at + 2..].trim_start())),
        None => (text, None),
    }
}

/// `Same as above`: the place of the author before.
fn is_same(text: &str) -> bool {
    const SAME: &[&str] = &[
        "same",
        "same as above",
        "as above",
        "same affiliation",
        "same institution",
        "same address",
        "same place",
        "same department",
        "same university",
        "idem",
        "id",
        "ibid",
        "ibidem",
        "ditto",
        "ebenda",
        "ebd",
        "wie oben",
        "siehe oben",
        "dasselbe",
        "même adresse",
        "même affiliation",
        "même établissement",
        "ídem",
        "la misma",
        "misma institución",
        "mesma instituição",
        "stesso istituto",
        "stessa affiliazione",
        "там же",
        "同上",
    ];
    let line = tokens(text).join(" ");
    SAME.contains(&line.as_str()) || matches!(text.trim(), "\"" | "″" | "〃" | "”")
}

/// Why a whole line is no place where somebody works; nothing if it may be one.
pub fn no_home(text: &str) -> Option<NoHome> {
    /// What the text was handed in for or done with.
    const STARTS: &[&str] = &[
        "submitted to",
        "submitted for",
        "submitted in partial",
        "in partial fulfil",
        "eingereicht",
        "vorgelegt",
        "zur erlangung",
        "soumis à",
        "soumise à",
        "présenté à",
        "présentée à",
        "presentado en",
        "presentada en",
        "presentata a",
        "apresentada à",
        "apresentada a",
        "defended on",
        "soutenue le",
        "soutenu le",
        "member of",
        "members of",
        "fellow of",
        "mitglied de",
        "mitglied im",
        "mitglied von",
        "membre de",
        "membre du",
        "miembro de",
        "membro d",
        "scholar of the",
        "joint work with",
        "with support",
        "formerly",
        "now at",
        "currently",
        "on leave",
        "visiting from",
        "lives in",
        "born in",
        "under review",
        "in review",
        "to appear",
        "accepted for",
        "accepted at",
        "accepted by",
        "conference on",
        "workshop on",
        "symposium on",
        "proceedings of",
        "in proceedings",
        "journal of",
        "annals of",
        "transactions on",
        "lecture notes",
    ];
    const COMPANIONS: &[&str] = &[
        "lab partner",
        "lab partners",
        "partner",
        "partners",
        "teammate",
        "teammates",
        "group members",
        "team members",
        "laborpartner",
        "laborpartnerin",
        "versuchspartner",
        "binôme",
    ];
    let text = text.trim();
    let words = tokens(text);
    let line = words.join(" ");
    if is_same(text) {
        return Some(NoHome::Same);
    }
    let bare = text.trim_start_matches(['(', '[']);
    let starts = tokens(bare).join(" ");
    let label = bare
        .split_once([':', '：'])
        .map(|(l, r)| (tokens(l).join(" "), r.trim()));
    let companion = |(label, name): &(String, &str)| {
        COMPANIONS.contains(&label.as_str()) && !is_place(name) && !name.is_empty()
    };
    if is_supervision(text)
        || is_enrolment(text) && !is_place(text)
        || label.as_ref().is_some_and(companion)
        || STARTS.iter().any(|w| starts.starts_with(w))
        || is_done(bare)
        || bare.starts_with('@')
        || is_dated_issue(bare)
        || is_class(&words)
        || label
            .as_ref()
            .is_some_and(|(l, _)| ABOUT.contains(&l.as_str()))
    {
        return Some(NoHome::Remark);
    }
    if is_place(text) {
        return None;
    }
    let numbers = words
        .iter()
        .all(|w| MONTHS.contains(&w.as_str()) || w.chars().all(|c| c.is_ascii_digit()));
    let (mails, rest) = emails(text);
    let mail = !mails.is_empty() && !rest.contains(char::is_alphanumeric);
    let version = matches!(&words[..], [first, second, ..]
        if ["version", "draft", "revision", "entwurf", "preprint"].contains(&first.as_str())
            && second.contains(|c: char| c.is_ascii_digit()));
    if !words.is_empty() && numbers
        || mail
        || version
        || is_date_without_year(text)
        || is_kind_of_text(text)
    {
        return Some(NoHome::Text);
    }
    const LEFT: &[&str] = &[
        "retired",
        "emeritus",
        "emerita",
        "deceased",
        "im ruhestand",
        "verstorben",
        "jubilado",
        "jubilada",
        "retraité",
        "retraitée",
        "professor emeritus",
        "professor emerita",
    ];
    let post = is_own_post(text);
    // `Senior Engineer, Kestrel`: the whole of it tells who that is.
    let post = post || {
        let parts = text.split_once(", ");
        parts.is_some_and(|(first, _)| no_home(first) == Some(NoHome::Remark))
    };
    let says = LEFT.contains(&line.as_str())
        || post
        || is_degree(text) && !is_region(text)
        || says_corresponding(text)
        || says_equal(text)
        || says_thanks(text)
        || sentences(text).into_iter().any(tells);
    says.then_some(NoHome::Remark)
}

/// Whether a note may say where somebody works, for all that its form
/// tells: `Kestrel & Daughters`, but not `Corresponding author`.
pub fn is_lodging(text: &str) -> bool {
    if sentences(text).into_iter().any(tells) {
        return false;
    }
    let text = text.trim().trim_end_matches('.');
    // The second part makes one word long enough.
    let shape = || is_address(text) || text.contains(' ') && is_address(&format!("{text}, X"));
    let says = is_status(text)
        || is_degree(text)
        || is_membership(text)
        || says_equal(text)
        || says_corresponding(text)
        || says_thanks(text)
        || is_kind_of_text(text)
        || is_country(text)
        || date(text).is_some();
    is_place(text) || shape() && !says
}

/// Whether the first word is a common given name. That says little when it
/// is not.
pub fn is_given(name: &str) -> bool {
    const GIVEN: &str = "aaron abdul adam adrian agnes ahmed aiko akira alan albert alejandro alessandro alex alexander alexandra ali alice alicia alina amal amanda amelia amina amir amy ana anastasia anders andrea andreas andrew andrzej angela anita anja ann anna anne annette anthony antoine anton antonio arjun arthur astrid barbara beatrice ben benjamin bernard bettina bianca björn boris brian bruno camille carl carla carlos carmen caroline catherine cecilia charles charlotte chen chiara chloé chris christian christina christine christoph christopher claire clara claudia colin cristina dag daniel daniela david deborah denis diana diego dieter dimitri dmitri dominik dora doris dorothea eduardo edward elena eleanor elias elisa elisabeth elizabeth ella emil emilia emily emma emmanuel enrique eric erik erika esther eva evelyn fabian fatima federico felix fernando fiona florian francesca francesco francis francisco franz frederik friedrich gabriel gabriela george georg gerard giovanni giulia giuseppe gloria grace greta guillaume gustav hana hanna hannah hans harald harriet hassan heather hector heidi heinrich helen helena helga henri henrik henry hiroshi hugo ian ibrahim ida ignacio igor ines ingrid irene iris isaac isabel isabella ivan jack jacob jacques jakob james jan jana jane janet javier jean jennifer jens jessica jesús joan johan johann johanna johannes john jon jonas jonathan jordan jorge josé josef joseph joshua juan judith julia julian julie jürgen kai karen karin karl katarina katharina katherine kathryn katrin keiko kenji kevin klaus kofi kristina lars laura laurent lena leo leon lidia lily linda lisa liu louis louise lucas lucia luis luisa lukas magdalena manuel marc marcel marcin marco marcus margaret maria maría marie marina mario mark marta martha martin martina mary mateo matthew matthias maurice max maya mehmet mei michael michel michelle miguel mihail mikhail milan mina miriam mohamed mohammed monika nadia naomi natalia natasha nathan nicholas nicolas nicole nikolai nils nina noah nora olaf ole olga oliver olivia omar oscar otto pablo paolo patricia patrick paul paula pavel pedro peter petra philip philipp pierre piotr priya rachel rafael raj ralf ramón raphael rebecca ricardo richard rita robert roberto roger roland rosa rose ruth ryan sabine sadia samir samuel sandra sara sarah sean sebastian sergei sergio silvia simon simone sofia sonja sophia sophie stefan stefano stella stephen steven sunita susan susanne sven sylvia tamara tanja tatiana theodor theresa thomas tim tobias tom tomás tomáš ulrich ulrike ursula valentina vera verena veronika victor victoria viktor vincent vladimir walter wei werner wilhelm william wolfgang yan yasmin yuki yusuf yves zoe";
    let first = tokens(name).into_iter().next().unwrap_or_default();
    GIVEN.split(' ').any(|g| g == first)
}

/// Whether a name between the first and the last is one more given name. Many
/// words are both; then it may be the first half of `Martin Lens`.
pub fn is_middle(name: &str) -> bool {
    const BOTH: &str = "bernard chen francis franz gabriel george gerard henry jordan leo leon liu lucas martin oliver pablo peter raj rose sandra simon thomas vincent wei yan";
    const MORE: &str = "abigail adele agathe agnieszka alba albrecht alfred aline alison allen alma alois amadeus amalie ana anastasija andré andrés angelica ann-marie annabel anneliese annika antoinette antonia antonina armand arne astrid august augusta auguste augustin axel barbro beate benedict benedikt benjamín bernadette bertha beth birgit birgitta björg blanche bodil brigitte britta britt bruce candice carina carol carolina caroline carsten cathy catalina cecília cedric celeste charlie christa christel christer clemens constance conrad corinna corinne cornelia craig cynthia cyril dagmar damian danielle david dawn dean debra denise dennis derek dietrich dirk dolores donald dorothée dorothy douglas eberhard edgar edith edmund edna edwin eileen eleonora eleonore elisabet élisabeth elise elke ellen elliot elsa else emanuel émile émilie erich erna ernest ernst erwin estelle ethan étienne eugene eugen eugène eugenia fabio fernanda filip filippo florence frances françois françoise fred frederic frédéric frederick friederike fritz gabriele genevieve geoffrey gerald gerda gerhard gérard gerhart gertrude gilbert gilles giacomo gisela gottfried graham gregory gudrun gunnar günter günther guy gwen halvard hannelore harold harry hedwig heike heiko heinz hélène helene helmut hélio henriette henrique herbert hermann hilda hilde holger horst howard hubert hugh ignace ilona ilse immanuel ines inge ingeborg inger ingeborg isabela isabelle jacqueline jaime jan jane janine jason jean-luc jeanne jeffrey jeremy jill joachim joanna joanne joão jochen joe joel jörg josefina josefine joséphine josephine josip jost joyce juana juliana juliane juliette jutta karina karl-heinz karsten kate katarzyna kathleen kathrin katja keith kenneth kerstin kimberly kirsten kirstin klara konrad konstantin krzysztof kurt kwabena kwame larry lea leah lee leila lennart leona leonard leonie leonor leopold lisbeth liselotte lore lorenz lorenzo lothar lotte louisa ludovic ludwig luigi luise luiza luís luiz lydia lynn lynne madeleine maike malcolm małgorzata manfred manuela marcela marcelo margareta margarete margarethe margarida margarita margot marguerite marianne marika marion marjorie marlene martine mathieu mathilde matilda matteo maureen mauricio maurizio maximilian megan melanie melissa mercedes merete michaela michał mikael mildred mireille moira mona morten moritz muriel nadine nancy natalie nathalie neil nelson niels nikolaus norbert norman odile olav oskar ottilie ottokar pamela pascal patrice paulina pauline paulo peggy percy pia pilar rainer ralph raymond regina reinhard renate renata renée ricarda rolf ronald rosalie rosalind rosario roswitha roy rudolf rudolph rupert russell ruth sally samantha samuele sebastián sébastien selma sharon sheila sibylle siegfried sigrid sigurd silke silvester solveig sonia soren søren stanisław stefania stefanie stéphane stephanie steffen stuart sue susana susanna suzanne sybille sylvain sylvie tatjana terence teresa teresia thea theodora theodore theo thérèse therese thilo thomasina thorsten tilman till timothy tina torsten trevor uwe ute valérie valerie vanessa vera vibeke virginia vivian viviane waldemar walther wanda wendy wenche wilfred wilfried wilhelmina wilhelmine willem willy winifred xavier yolanda yvette yvonne";
    let whole = name
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    // `Anna Petrovna Bee`, `Иван Петрович Сидоров`
    const FATHERS: &[&str] = &[
        "ovich",
        "evich",
        "ovna",
        "evna",
        "ович",
        "евич",
        "овна",
        "евна",
        "ична",
        "івна",
        "йович",
    ];
    if FATHERS.iter().any(|end| whole.ends_with(end)) {
        return true;
    }
    let part = |list: &str, part: &str| list.split(' ').any(|g| g == part);
    whole
        .split('-')
        .all(|p| !part(BOTH, p) && (is_given(p) || part(MORE, p)))
}

/// `MA`, `CA 94305`, `NSW`.
fn is_region(text: &str) -> bool {
    const NAMES: &[&str] = &[
        "England",
        "Scotland",
        "Wales",
        "Northern Ireland",
        "Ontario",
        "Quebec",
        "Québec",
        "British Columbia",
        "Alberta",
        "Manitoba",
        "Saskatchewan",
        "Nova Scotia",
        "New Brunswick",
        "New South Wales",
        "Queensland",
        "Victoria",
        "Tasmania",
        "South Australia",
        "Western Australia",
        "Alabama",
        "Alaska",
        "Arizona",
        "Arkansas",
        "California",
        "Colorado",
        "Connecticut",
        "Delaware",
        "Florida",
        "Georgia",
        "Hawaii",
        "Idaho",
        "Illinois",
        "Indiana",
        "Iowa",
        "Kansas",
        "Kentucky",
        "Louisiana",
        "Maine",
        "Maryland",
        "Massachusetts",
        "Michigan",
        "Minnesota",
        "Mississippi",
        "Missouri",
        "Montana",
        "Nebraska",
        "Nevada",
        "New Hampshire",
        "New Jersey",
        "New Mexico",
        "North Carolina",
        "North Dakota",
        "Ohio",
        "Oklahoma",
        "Oregon",
        "Pennsylvania",
        "Rhode Island",
        "South Carolina",
        "South Dakota",
        "Tennessee",
        "Texas",
        "Utah",
        "Vermont",
        "Virginia",
        "West Virginia",
        "Wisconsin",
        "Wyoming",
        "Michoacán",
        "Jalisco",
        "Nuevo León",
        "Yucatán",
        "Chiapas",
        "Coahuila",
        "Tamaulipas",
        "Baja California",
        "Quintana Roo",
        "Estado de México",
    ];
    if NAMES.contains(&text) {
        return true;
    }
    // `Michigan 49801`, `New York 12099`
    let zip = |z: &str| z.len() == 5 && z.bytes().all(|b| b.is_ascii_digit());
    let named = |n: &str| NAMES.contains(&n) || matches!(n, "New York" | "Washington");
    if (text.rsplit_once(' ')).is_some_and(|(name, code)| zip(code) && named(name)) {
        return true;
    }
    let mut words = text.split_whitespace();
    let code = words.next().unwrap_or_default();
    (2..=3).contains(&code.len())
        && code.chars().all(|c| c.is_ascii_uppercase())
        && words.all(|w| w.chars().all(|c| c.is_ascii_digit() || c == '-'))
}

/// E-mail addresses in a text, with groups such as `{a,b}@x.org` taken apart.
/// The second value is the text without them.
pub fn emails(text: &str) -> (Vec<String>, String) {
    let mut found = Vec::new();
    let mut rest = String::new();
    let chars: Vec<char> = text.chars().collect();
    let local = |c: char| c.is_alphanumeric() || "._%+-".contains(c);
    let host = |c: char| c.is_alphanumeric() || ".-".contains(c);
    let mut kept = 0;
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '@' {
            i += 1;
            continue;
        }
        // `{a@x, b@y}.example.org`: they share the end of the address.
        let from = (kept..i).rev().find(|&k| matches!(chars[k], '{' | '}'));
        let to = (i..chars.len()).find(|&k| matches!(chars[k], '{' | '}'));
        if let (Some(from), Some(to)) = (from, to) {
            let end = (to + 1..chars.len())
                .find(|&k| !host(chars[k]))
                .unwrap_or(chars.len());
            let shared: String = chars[to + 1..end].iter().collect();
            let shared = shared.trim_end_matches(['.', '-']);
            let group: String = chars[from + 1..to].iter().collect();
            if chars[from] == '{' && chars[to] == '}' && shared.starts_with('.') {
                let parts = group.split([',', ';']).map(str::trim);
                found.extend(
                    parts
                        .filter(|p| p.contains('@'))
                        .map(|p| format!("{p}{shared}")),
                );
                rest.extend(&chars[kept..from]);
                kept = to + 1 + shared.chars().count();
                i = kept;
                continue;
            }
        }
        let mut end = i + 1;
        let spaced = chars.get(end) == Some(&' ') && i > 0 && chars[i - 1] == ' ';
        let begin = end + usize::from(spaced);
        end = begin;
        while end < chars.len() && host(chars[end]) {
            end += 1;
        }
        while end > begin && matches!(chars[end - 1], '.' | '-') {
            end -= 1;
        }
        let domain: String = chars[begin..end].iter().collect();
        let mut start = i;
        let mut names = Vec::new();
        // `ann.bee | c.dee @ x.org`
        let gap = start > kept + 1 && chars[start - 1] == ' ' && !domain.is_empty();
        let shared: Vec<String> = match gap || start > kept && local(chars[start - 1]) {
            true => {
                let list: String = chars[kept..start].iter().collect();
                let list: Vec<&str> = list.split('|').map(str::trim).collect();
                let fits = |p: &&str| !p.is_empty() && p.chars().all(local);
                match list.len() > 1 && list.iter().all(fits) {
                    true => list.into_iter().map(str::to_string).collect(),
                    false => Vec::new(),
                }
            }
            false => Vec::new(),
        };
        if !shared.is_empty() {
            names = shared;
            start = kept;
        } else if start > kept && matches!(chars[start - 1], '}' | ']' | ')') {
            let open = match chars[start - 1] {
                '}' => '{',
                ']' => '[',
                _ => '(',
            };
            if let Some(from) = (kept..start).rev().find(|&k| chars[k] == open) {
                let group: String = chars[from + 1..start - 1].iter().collect();
                // `{a@x, b@y}.example.org`: each has the start of its own.
                names = group
                    .split([',', ';', '|'])
                    .map(|n| n.trim().to_string())
                    .filter(|n| !n.is_empty() && n.chars().all(local))
                    .collect();
                start = from;
            }
        } else {
            while start > kept && local(chars[start - 1]) {
                start -= 1;
            }
            if start < i {
                names.push(chars[start..i].iter().collect());
            }
        }
        // `ann.bee @ x.org`
        if names.is_empty() && spaced {
            while start > kept && (local(chars[start - 1]) || start == i) {
                start -= 1;
            }
            let name: String = chars[start..i].iter().collect();
            names.extend(Some(name.trim().to_string()).filter(|n| n.len() > 1));
        }
        if names.is_empty() || !domain.contains('.') {
            i += 1;
            continue;
        }
        found.extend(names.iter().map(|n| format!("{n}@{domain}")));
        rest.extend(&chars[kept..start]);
        kept = end;
        i = end;
    }
    rest.extend(&chars[kept.min(chars.len())..]);
    (found, rest)
}

/// All ORCIDs in a line, each with the text before it.
pub fn orcids(text: &str) -> impl Iterator<Item = (String, String)> + '_ {
    let mut before = String::new();
    text.split(|c: char| c.is_whitespace() || matches!(c, '/' | '(' | ')' | ';' | ','))
        .filter_map(move |word| {
            let digits = word.chars().filter(|c| c.is_ascii_digit()).count();
            let parts: Vec<&str> = word.trim_end_matches('.').split('-').collect();
            let fits = parts.len() == 4 && parts.iter().all(|p| p.chars().count() == 4);
            if fits && digits >= 15 {
                let before = std::mem::take(&mut before);
                return Some((word.trim_end_matches('.').to_string(), before));
            }
            before.push(' ');
            before.push_str(word);
            None
        })
}

/// `0000-0002-1825-0097`, bare or in a link.
pub fn orcid(text: &str) -> Option<String> {
    let text: Vec<char> = text.trim().trim_end_matches('/').chars().collect();
    if text.len() < 19 {
        return None;
    }
    (0..=text.len() - 19).find_map(|at| {
        let id = &text[at..at + 19];
        let ok = id.iter().enumerate().all(|(i, c)| match i {
            4 | 9 | 14 => *c == '-',
            18 => c.is_ascii_digit() || matches!(c, 'X' | 'x'),
            _ => c.is_ascii_digit(),
        });
        ok.then(|| id.iter().collect())
    })
}

const MONTHS: &[&str] = &[
    "tammikuu",
    "helmikuu",
    "maaliskuu",
    "huhtikuu",
    "toukokuu",
    "kesäkuu",
    "heinäkuu",
    "elokuu",
    "syyskuu",
    "lokakuu",
    "marraskuu",
    "joulukuu",
    "styczeń",
    "luty",
    "marzec",
    "kwiecień",
    "maj",
    "czerwiec",
    "lipiec",
    "sierpień",
    "wrzesień",
    "październik",
    "listopad",
    "grudzień",
    "leden",
    "únor",
    "březen",
    "duben",
    "květen",
    "červen",
    "červenec",
    "srpen",
    "říjen",
    "prosinec",
    "январь",
    "февраль",
    "апрель",
    "июнь",
    "июль",
    "сентябрь",
    "октябрь",
    "ноябрь",
    "декабрь",
    "січень",
    "лютий",
    "березень",
    "квітень",
    "травень",
    "червень",
    "липень",
    "серпень",
    "вересень",
    "жовтень",
    "листопад",
    "грудень",
    "siječanj",
    "veljača",
    "ožujak",
    "travanj",
    "svibanj",
    "lipanj",
    "srpanj",
    "kolovoz",
    "rujan",
    "studeni",
    "prosinac",
    "marts",
    "ianuarie",
    "februarie",
    "martie",
    "aprilie",
    "iunie",
    "iulie",
    "septembrie",
    "octombrie",
    "noiembrie",
    "decembrie",
    "siječnja",
    "veljače",
    "ožujka",
    "travnja",
    "svibnja",
    "lipnja",
    "srpnja",
    "kolovoza",
    "rujna",
    "studenoga",
    "prosinca",
    "januarja",
    "februarja",
    "junija",
    "julija",
    "avgusta",
    "avgust",
    "oktobra",
    "septembar",
    "jaanuar",
    "veebruar",
    "märts",
    "aprill",
    "juuni",
    "juuli",
    "detsember",
    "janvāris",
    "februāris",
    "aprīlis",
    "maijs",
    "jūnijs",
    "jūlijs",
    "augusts",
    "septembris",
    "oktobris",
    "novembris",
    "decembris",
    "sausio",
    "vasario",
    "kovo",
    "balandžio",
    "gegužės",
    "birželio",
    "liepos",
    "rugpjūčio",
    "rugsėjo",
    "spalio",
    "lapkričio",
    "gruodžio",
    "gener",
    "març",
    "maig",
    "juny",
    "juliol",
    "agost",
    "setembre",
    "desembre",
    "desember",
    "janúar",
    "febrúar",
    "apríl",
    "maí",
    "júní",
    "júlí",
    "ágúst",
    "nóvember",
    "януари",
    "февруари",
    "март",
    "април",
    "май",
    "юни",
    "юли",
    "август",
    "септември",
    "октомври",
    "ноември",
    "декември",
    "urtarrila",
    "otsaila",
    "martxoa",
    "apirila",
    "maiatza",
    "ekaina",
    "uztaila",
    "abuztua",
    "iraila",
    "urria",
    "azaroa",
    "abendua",
    "ledna",
    "února",
    "března",
    "dubna",
    "května",
    "června",
    "července",
    "srpna",
    "září",
    "října",
    "listopadu",
    "prosince",
    "stycznia",
    "lutego",
    "marca",
    "kwietnia",
    "maja",
    "czerwca",
    "lipca",
    "sierpnia",
    "września",
    "października",
    "listopada",
    "grudnia",
    "ocak",
    "şubat",
    "mart",
    "nisan",
    "mayıs",
    "haziran",
    "temmuz",
    "ağustos",
    "eylül",
    "ekim",
    "kasım",
    "aralık",
    "januára",
    "februára",
    "apríla",
    "mája",
    "júna",
    "júla",
    "septembra",
    "októbra",
    "novembra",
    "decembra",
    "január",
    "február",
    "március",
    "április",
    "május",
    "június",
    "július",
    "szeptember",
    "október",
    "tammikuuta",
    "helmikuuta",
    "maaliskuuta",
    "huhtikuuta",
    "toukokuuta",
    "kesäkuuta",
    "heinäkuuta",
    "elokuuta",
    "syyskuuta",
    "lokakuuta",
    "marraskuuta",
    "joulukuuta",
    "січня",
    "лютого",
    "березня",
    "квітня",
    "травня",
    "червня",
    "липня",
    "серпня",
    "вересня",
    "жовтня",
    "грудня",
    "augusti",
    "augusta",
    "ιανουαρίου",
    "φεβρουαρίου",
    "μαρτίου",
    "απριλίου",
    "μαΐου",
    "ιουνίου",
    "ιουλίου",
    "αυγούστου",
    "σεπτεμβρίου",
    "οκτωβρίου",
    "νοεμβρίου",
    "δεκεμβρίου",
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
    "gennaio",
    "febbraio",
    "aprile",
    "maggio",
    "giugno",
    "luglio",
    "settembre",
    "ottobre",
    "dicembre",
    "janeiro",
    "fevereiro",
    "março",
    "maio",
    "junho",
    "julho",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
    "januari",
    "februari",
    "maart",
    "mei",
    "augustus",
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "jan",
    "feb",
    "mar",
    "apr",
    "jun",
    "jul",
    "aug",
    "sep",
    "sept",
    "oct",
    "nov",
    "dec",
    "januar",
    "jänner",
    "februar",
    "märz",
    "mai",
    "juni",
    "juli",
    "oktober",
    "dezember",
    "janvier",
    "février",
    "mars",
    "avril",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
    "spring",
    "summer",
    "autumn",
    "fall",
    "winter",
];

/// Whether a line is about the version of a paper: `Draft of 3 May 2026`,
/// `Last updated: June 2025`, `Version du 18 mars 2025`.
pub fn is_version(text: &str) -> bool {
    const ABOUT: &[&str] = &[
        "draft",
        "version",
        "updated",
        "revision",
        "revised",
        "modified",
        "geändert",
        "überarbeitet",
        "aktualisiert",
        "révisé",
        "révisée",
        "actualizado",
        "actualizada",
        "aggiornato",
        "released",
        "posted",
        "preprint",
        "published",
        "submitted",
        "available",
        "stand",
        "fassung",
        "entwurf",
        "date",
        "datum",
        "dated",
        "fecha",
        "дата",
        "circulated",
        "presented",
    ];
    let words = tokens(text);
    let year = words
        .iter()
        .any(|w| w.len() == 4 && w.parse::<i32>().is_ok_and(|y| (1900..2100).contains(&y)));
    // `Lessons from the winter of 2021` is a subtitle.
    let more = words.iter().filter(|w| {
        !MONTHS.contains(&w.as_str())
            && !w.starts_with(|c: char| c.is_ascii_digit())
            && w.chars().count() > 3
    });
    year && words.len() <= 16
        && (words.iter().any(|w| ABOUT.contains(&w.as_str()))
            || date(text).is_some() && (text.contains(',') || more.count() <= 1))
}

/// `March 2–3`, `30 June to 2 July`
pub fn is_date_without_year(text: &str) -> bool {
    let words = tokens(text);
    let number = |w: &String| {
        w.trim_end_matches(char::is_alphabetic)
            .parse::<u32>()
            .is_ok()
    };
    let word = |w: &String| MONTHS.contains(&w.as_str()) || number(w) || w == "to" || w == "and";
    words.iter().any(|w| MONTHS.contains(&w.as_str())) && words.iter().all(word)
}

/// Whether a short line gives a date; returns the year.
pub fn date(text: &str) -> Option<i32> {
    // `2026年6月12日`
    let apart = text.replace(['年', '月', '日'], " ");
    let text = if text.contains('年') { &apart } else { text };
    let words = tokens(text);
    if words.is_empty() || words.len() > 9 {
        return None;
    }
    let year = words.iter().find_map(|w| {
        (w.len() == 4)
            .then(|| w.parse::<i32>().ok())
            .flatten()
            .filter(|y| (1900..2100).contains(y))
    })?;
    let month = words.iter().any(|w| MONTHS.contains(&w.as_str()));
    let numbers = words.iter().filter(|w| w.parse::<u32>().is_ok()).count();
    // `14.10.2025 г.`
    let count = words.iter().filter(|w| *w != "г").count();
    (month || words.len() == 1 || numbers == count && numbers == 3).then_some(year)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_of_a_manuscript() {
        let of = |line: &str| {
            history(line).map(|(before, found)| {
                let found: Vec<String> = found
                    .iter()
                    .map(|s| format!("{:?} {}", s.stage, s.date))
                    .collect();
                (before, found.join("|"))
            })
        };
        let some = |before: &str, found: &str| Some((before.to_string(), found.to_string()));
        assert_eq!(
            of("(Received 3 June 2025; accepted 19 September 2025)"),
            some("", "Received 3 June 2025|Accepted 19 September 2025")
        );
        assert_eq!(
            of("Received: 2 October 2025 / Accepted: 11 May 2026"),
            some("", "Received 2 October 2025|Accepted 11 May 2026")
        );
        assert_eq!(
            of("ORIGINALARBEIT Eingegangen: 3. Februar 2025"),
            some("ORIGINALARBEIT", "Received 3. Februar 2025")
        );
        assert_eq!(
            of("Received on June 3, 2025, and revised on 2025-07-01."),
            some("", "Received June 3, 2025|Revised 2025-07-01")
        );
        assert_eq!(
            of("Received 12 March; accepted 8 August"),
            some("", "Received 12 March|Accepted 8 August")
        );
        assert_eq!(of("Received in March"), None);
        assert_eq!(of("Accepted for the May issue"), None);
        assert_eq!(of("We received 12 samples in 2020 from Oslo"), None);
        assert_eq!(of("Accepted for publication"), None);
        assert_eq!(submission("Submission #142").as_deref(), Some("142"));
        assert_eq!(submission("Paper ID: 7").as_deref(), Some("7"));
        assert_eq!(submission("Paper 7 of the series"), None);
        assert_eq!(submission("142"), None);
    }

    #[test]
    fn affiliations_keep_their_order() {
        let a =
            affiliation("Department of Mathematics, Eastlake University, 8200 Aldersund, Norway");
        assert_eq!(a.department.as_deref(), Some("Department of Mathematics"));
        assert_eq!(a.institution, "Eastlake University");
        assert_eq!(a.city.as_deref(), Some("8200 Aldersund"));
        assert_eq!(a.country.as_deref(), Some("Norway"));
        let a = affiliation("Lakeside Research Laboratory");
        assert_eq!(a.institution, "Lakeside Research Laboratory");
        let a = affiliation("at Lorne College of Design on 04.05.2026");
        assert_eq!(a.institution, "Lorne College of Design");
        let a = affiliation("Bureau of Nets, Boulder, CO 80305 USA");
        assert_eq!(a.institution, "Bureau of Nets");
        assert_eq!(a.city.as_deref(), Some("Boulder"));
        assert_eq!(a.region.as_deref(), Some("CO 80305"));
        assert_eq!(a.country.as_deref(), Some("USA"));
        let a = affiliation("MIT, 77 Main Street, Cambridge, MA 02139, USA");
        assert_eq!(a.address.as_deref(), Some("77 Main Street"));
        assert_eq!(a.region.as_deref(), Some("MA 02139"));
    }

    #[test]
    fn email_groups_are_taken_apart() {
        let (found, rest) = emails("Tartu {kask, rein}@example.org and x.y@a-b.org.");
        assert_eq!(
            found,
            ["kask@example.org", "rein@example.org", "x.y@a-b.org"]
        );
        assert_eq!(rest, "Tartu  and .");
        assert_eq!(emails("a @ b"), (vec![], "a @ b".into()));
    }

    #[test]
    fn names_and_dates() {
        for name in [
            "Jane A. Doe",
            "Oona Rintala-Pryce",
            "Ludwig van der Berg",
            "Oluwaseun Adétòkunbọ̀",
            "李雷",
        ] {
            assert!(is_name(name), "{name}");
        }
        for text in [
            "Evidence from Staggered Increases",
            "Eastlake University",
            "March 2025",
            "We are grateful",
            "Abstract",
        ] {
            assert!(!is_name(text), "{text}");
        }
        assert_eq!(date("Dated: 9 January 2026"), Some(2026));
        assert_eq!(date("3 février 2025"), Some(2025));
        assert_eq!(date("2025-03-14"), Some(2025));
        assert_eq!(date("We used 2025 samples"), None);
    }

    #[test]
    fn argument_names() {
        assert_eq!(role("tags"), None);
        assert_eq!(role("index-terms"), Some(Role::Keywords));
        assert_eq!(role("mots_clés"), Some(Role::Keywords));
        assert_eq!(role("paper-authors"), Some(Role::Authors));
        assert_eq!(role("title-size"), None);
        assert_eq!(role("body"), None);
    }

    #[test]
    fn leads() {
        assert_eq!(lead_prefix("Abstract. We show"), Some((Lead::Abstract, 10)));
        assert_eq!(lead_prefix("Mots-clés : a, b"), Some((Lead::Keywords, 13)));
        assert_eq!(
            lead_prefix("2020 Mathematics Subject Classification. 05C50").map(|l| l.0),
            Some(Lead::Other)
        );
        assert_eq!(lead_prefix("Background. We show"), None);
    }
}
