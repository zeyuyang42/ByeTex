//! Gives the Typst compiler its files, fonts and packages. Offline by design.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use typst::diag::{FileError, FileResult, PackageError};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::package::PackageSpec;
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, World};
use typst_kit::files::{FileLoader, FileStore, FsRoot};
#[cfg(any(feature = "embedded-fonts", not(target_arch = "wasm32")))]
use typst_kit::fonts;
use typst_kit::fonts::FontStore;

use crate::{Error, Options, Project};

pub struct ExportWorld {
    library: LazyHash<Library>,
    fonts: FontStore,
    files: FileStore<Files>,
    main: FileId,
    today: Option<Datetime>,
}

struct Files {
    project: Root,
    packages: Vec<Root>,
}

/// A folder, on disk or in memory.
#[derive(Clone)]
enum Root {
    Disk(PathBuf),
    /// All files, and the folder's path in them, empty or with a slash at the end.
    Memory(Arc<BTreeMap<String, Bytes>>, String),
}

impl ExportWorld {
    pub fn new(input: &Path, options: &Options) -> Result<Self, Error> {
        let io = |path: &Path, option: &'static str| {
            let path = path.to_path_buf();
            move |e: std::io::Error| Error::Io(path, format!("{e}{option}"))
        };
        let given = input;
        let input = input.canonicalize().map_err(io(input, ""))?;
        let root = match &options.root {
            Some(root) => root
                .canonicalize()
                .map_err(io(root, " (it was given as --root)"))?,
            None => input.parent().unwrap_or(Path::new("/")).to_path_buf(),
        };
        if let Some(dir) = options.package_path.as_ref().filter(|d| !d.is_dir()) {
            let why = "there is no such folder (it was given as --package-path)";
            return Err(Error::Io(dir.clone(), why.into()));
        }
        let path = VirtualPath::virtualize(&root, &input).map_err(|_| {
            let why = format!(
                "it is not inside the project folder {}; --root has to name a folder that holds \
                 the paper",
                root.display()
            );
            Error::Io(given.to_path_buf(), why)
        })?;
        let packages = package_dirs(options, &root);
        let files = Files {
            project: Root::Disk(root),
            packages: packages.into_iter().map(Root::Disk).collect(),
        };
        Ok(Self::with(files, path, system_fonts(), utc_today()))
    }

    /// A paper in memory. There are no system fonts here, but fonts that come
    /// with the paper are used.
    pub fn in_memory(project: Project) -> Result<Self, Error> {
        let main = project.main;
        let fail = |why: String| Error::Io(PathBuf::from(&main), why);
        if !project.files.contains_key(&main) {
            return Err(fail("no such file".into()));
        }
        let path = VirtualPath::new(&main).map_err(|e| fail(format!("{e:?}")))?;
        let files: BTreeMap<String, Bytes> = project
            .files
            .into_iter()
            .map(|(path, data)| (path, Bytes::new(data)))
            .collect();

        let is_font = |path: &str| {
            let ext = path.rsplit('.').next().unwrap_or_default();
            ["ttf", "otf", "ttc", "otc"].contains(&ext.to_ascii_lowercase().as_str())
        };
        let own = files.iter().filter(|(path, _)| is_font(path));
        let mut fonts = FontStore::new();
        for data in own.map(|(_, data)| data).chain(&project.fonts) {
            fonts.extend(Font::iter(data.clone()).map(|font| {
                let info = font.info().clone();
                (font, info)
            }));
        }
        let project_root = Root::Memory(Arc::new(files), String::new());
        let files = Files {
            packages: vec![project_root.join("packages")],
            project: project_root,
        };
        let today = match project.today {
            Some((year, month, day)) => Datetime::from_ymd(year, month, day),
            None => utc_today(),
        };
        Ok(Self::with(files, path, fonts, today))
    }

    fn with(
        files: Files,
        main: VirtualPath,
        #[allow(unused_mut)] mut fonts: FontStore,
        today: Option<Datetime>,
    ) -> Self {
        #[cfg(feature = "embedded-fonts")]
        fonts.extend(fonts::embedded());
        Self {
            library: LazyHash::new(crate::engine::library()),
            fonts,
            files: FileStore::new(files),
            main: RootedPath::new(VirtualRoot::Project, main).intern(),
            today,
        }
    }
}

impl ExportWorld {
    /// The files on disk that were read for the paper.
    pub fn inputs(&mut self) -> Vec<PathBuf> {
        let (files, read) = self.files.dependencies();
        let path = |id: FileId| {
            let root = match id.root() {
                VirtualRoot::Project => files.project.clone(),
                VirtualRoot::Package(spec) => files.package(spec).ok()?,
            };
            match root {
                Root::Disk(dir) => FsRoot::new(dir).resolve(id.vpath()).ok(),
                Root::Memory(..) => None,
            }
        };
        let mut out: Vec<PathBuf> = read.filter_map(path).collect();
        out.sort();
        out
    }

    /// What to do about a package that is not here.
    pub fn advice(&self, spec: &PackageSpec) -> String {
        let place = format!("{}/{}/{}", spec.namespace, spec.name, spec.version);
        match &self.files.loader().project {
            Root::Memory(..) => format!("put its files into packages/{place}/ of the project"),
            Root::Disk(_) if spec.namespace == "preview" => format!(
                "run `typst compile {}` once, which downloads it, or name the folder that has \
                 {place} with --package-path",
                Path::new(self.main.get().vpath().get_without_slash())
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
            ),
            Root::Disk(_) => {
                format!("name the folder that has {place} with --package-path")
            }
        }
    }
}

impl Root {
    fn join(&self, sub: &str) -> Self {
        match self {
            Self::Disk(dir) => Self::Disk(dir.join(sub)),
            Self::Memory(files, dir) => Self::Memory(files.clone(), format!("{dir}{sub}/")),
        }
    }

    fn exists(&self) -> bool {
        match self {
            Self::Disk(dir) => dir.is_dir(),
            Self::Memory(files, dir) => files
                .range(dir.clone()..)
                .next()
                .is_some_and(|(path, _)| path.starts_with(dir)),
        }
    }

    fn load(&self, path: &VirtualPath) -> FileResult<Bytes> {
        match self {
            Self::Disk(dir) => FsRoot::new(dir.clone()).load(path),
            Self::Memory(files, dir) => {
                let path = format!("{dir}{}", path.get_without_slash());
                match files.get(&path) {
                    Some(data) => Ok(data.clone()),
                    None if self.join(path.trim_start_matches(dir)).exists() => {
                        Err(FileError::IsDirectory)
                    }
                    None => Err(FileError::NotFound(path.into())),
                }
            }
        }
    }
}

/// Package directories in lookup order. A `packages` folder beside the paper
/// lets a paper travel with what it needs.
fn package_dirs(options: &Options, root: &Path) -> Vec<PathBuf> {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let home = env("HOME").or_else(|| env("USERPROFILE"));
    let mut dirs: Vec<PathBuf> = options.package_path.iter().cloned().collect();
    dirs.push(root.join("packages"));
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
    fn package(&self, spec: &PackageSpec) -> FileResult<Root> {
        let sub = format!("{}/{}/{}", spec.namespace, spec.name, spec.version);
        self.packages
            .iter()
            .map(|dir| dir.join(&sub))
            .find(Root::exists)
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
        self.today
    }
}

// A web page has no fonts or clock to ask: the caller gives what is needed.
#[cfg(target_arch = "wasm32")]
fn system_fonts() -> FontStore {
    FontStore::new()
}

#[cfg(target_arch = "wasm32")]
fn utc_today() -> Option<Datetime> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn system_fonts() -> FontStore {
    let mut fonts = FontStore::new();
    fonts.extend(fonts::system());
    fonts
}

#[cfg(not(target_arch = "wasm32"))]
fn utc_today() -> Option<Datetime> {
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
