//! Gives the Typst compiler its files, fonts and packages. Offline by design.

use std::path::{Path, PathBuf};

use typst::diag::{FileError, FileResult, PackageError};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::package::PackageSpec;
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, World};
use typst_kit::files::{FileLoader, FileStore, FsRoot};
use typst_kit::fonts::{self, FontStore};

use crate::{Error, Options};

pub struct ExportWorld {
    library: LazyHash<Library>,
    fonts: FontStore,
    files: FileStore<Files>,
    main: FileId,
}

struct Files {
    project: FsRoot,
    packages: Vec<PathBuf>,
}

impl ExportWorld {
    pub fn new(input: &Path, options: &Options) -> Result<Self, Error> {
        let io = |e: std::io::Error| Error::Io(input.to_path_buf(), e.to_string());
        let input = input.canonicalize().map_err(io)?;
        let root = match &options.root {
            Some(root) => root.canonicalize().map_err(io)?,
            None => input.parent().unwrap_or(Path::new("/")).to_path_buf(),
        };
        let path = VirtualPath::virtualize(&root, &input)
            .map_err(|e| Error::Io(input.clone(), format!("{e:?}")))?;
        let mut store = FontStore::new();
        store.extend(fonts::system());
        store.extend(fonts::embedded());
        Ok(Self {
            library: LazyHash::new(crate::engine::library()),
            fonts: store,
            files: FileStore::new(Files {
                project: FsRoot::new(root),
                packages: package_dirs(options),
            }),
            main: RootedPath::new(VirtualRoot::Project, path).intern(),
        })
    }
}

/// Package directories in lookup order.
fn package_dirs(options: &Options) -> Vec<PathBuf> {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let home = env("HOME").or_else(|| env("USERPROFILE"));
    let mut dirs: Vec<PathBuf> = options.package_path.iter().cloned().collect();
    dirs.extend(env("TYPST_PACKAGE_PATH"));
    dirs.extend(env("TYPST_PACKAGE_CACHE_PATH"));
    dirs.extend(env("XDG_DATA_HOME").map(|d| d.join("typst/packages")));
    dirs.extend(env("XDG_CACHE_HOME").map(|d| d.join("typst/packages")));
    if let Some(home) = home {
        for sub in [
            ".local/share/typst/packages",
            ".cache/typst/packages",
            "Library/Application Support/typst/packages",
            "Library/Caches/typst/packages",
        ] {
            dirs.push(home.join(sub));
        }
    }
    dirs.extend(env("APPDATA").map(|d| d.join("typst/packages")));
    dirs.extend(env("LOCALAPPDATA").map(|d| d.join("typst/packages")));
    dirs
}

impl Files {
    fn package(&self, spec: &PackageSpec) -> FileResult<FsRoot> {
        let sub = format!("{}/{}/{}", spec.namespace, spec.name, spec.version);
        self.packages
            .iter()
            .map(|dir| dir.join(&sub))
            .find(|dir| dir.is_dir())
            .map(FsRoot::new)
            .ok_or_else(|| FileError::Package(PackageError::NotFound(spec.clone())))
    }
}

impl FileLoader for Files {
    fn load(&self, id: FileId) -> FileResult<Bytes> {
        match id.root() {
            VirtualRoot::Project => self.project.load(id.vpath()),
            VirtualRoot::Package(spec) => self.package(spec)?.load(id.vpath()),
        }
    }
}

impl World for ExportWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.fonts.book()
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        self.files.source(id)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files.file(id)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.font(index)
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs() as i64;
        // Civil date from days since 1970 (Howard Hinnant's algorithm).
        let z = secs.div_euclid(86_400) + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month <= 2);
        Datetime::from_ymd(year as i32, month as u8, day as u8)
    }
}
