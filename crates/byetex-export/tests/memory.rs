//! Papers held in memory, and packages that travel with a paper.

use std::collections::BTreeMap;
use std::path::Path;

use byetex_export::{export, export_project, Error, Options, Project};

const DEV: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/dev");

fn project(files: &[(&str, &str)]) -> Project {
    Project {
        files: files
            .iter()
            .map(|(path, text)| (path.to_string(), text.as_bytes().to_vec()))
            .collect(),
        main: files[0].0.into(),
        fonts: Vec::new(),
        today: Some((2026, 5, 4)),
    }
}

fn read_dir(dir: &Path, prefix: &str, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            read_dir(&entry.path(), &format!("{path}/"), files);
        } else {
            files.insert(path, std::fs::read(entry.path()).unwrap());
        }
    }
}

#[test]
fn memory_and_disk_give_the_same_latex() {
    let disk = export(&Path::new(DEV).join("paper.typ"), &Options::default()).unwrap();
    let mut files = BTreeMap::new();
    // One folder deeper, as when the folder has more in it than the paper.
    read_dir(Path::new(DEV), "my paper/", &mut files);
    let memory = export_project(
        Project {
            files,
            main: "my paper/paper.typ".into(),
            fonts: Vec::new(),
            today: None,
        },
        "ieee",
    )
    .unwrap();
    assert_eq!(disk.tex, memory.tex);
    assert_eq!(disk.warnings, memory.warnings);
    let names = |e: &byetex_export::Export| -> Vec<String> {
        e.assets.iter().map(|a| a.path.clone()).collect()
    };
    assert_eq!(names(&disk), names(&memory));
}

const USES_PACKAGE: &str = "#import \"@preview/hello:0.1.0\": hi\n= One\n#hi";
const TOML: &str =
    "[package]\nname = \"hello\"\nversion = \"0.1.0\"\nentrypoint = \"src/lib.typ\"\n";

#[test]
fn a_package_in_the_folder_is_found() {
    let files = [
        ("sub/paper.typ", USES_PACKAGE),
        ("packages/preview/hello/0.1.0/typst.toml", TOML),
        (
            "packages/preview/hello/0.1.0/src/lib.typ",
            "#import \"b.typ\": hi",
        ),
        (
            "packages/preview/hello/0.1.0/src/b.typ",
            "#let hi = [Hello there]",
        ),
    ];
    let out = export_project(project(&files), "ieee").unwrap();
    assert!(out.tex.contains("Hello there"), "{}", out.tex);

    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let options = Options {
        root: Some(dir.path().into()),
        ..Options::default()
    };
    let out = export(&dir.path().join("sub/paper.typ"), &options).unwrap();
    assert!(out.tex.contains("Hello there"), "{}", out.tex);
}

#[test]
fn what_is_missing_is_named() {
    let Err(Error::Typst(lines)) = export_project(project(&[("a.typ", USES_PACKAGE)]), "ieee")
    else {
        panic!("a missing package is an error");
    };
    assert!(lines[0].contains("@preview/hello:0.1.0"), "{lines:?}");

    let Err(Error::Typst(lines)) =
        export_project(project(&[("a.typ", "= One\n#include \"b.typ\"")]), "ieee")
    else {
        panic!("a missing file is an error");
    };
    assert!(lines[0].starts_with("a.typ:2: file not found"), "{lines:?}");
    assert!(lines[0].contains("b.typ"), "{lines:?}");

    let mut no_main = project(&[("a.typ", "x")]);
    no_main.main = "b.typ".into();
    assert!(matches!(
        export_project(no_main, "ieee"),
        Err(Error::Io(..))
    ));
}

#[test]
fn today_is_given() {
    let paper = "= One\nOn #datetime.today().display() it rained.";
    let out = export_project(project(&[("a.typ", paper)]), "ieee").unwrap();
    assert!(out.tex.contains("2026-05-04"), "{}", out.tex);
}
