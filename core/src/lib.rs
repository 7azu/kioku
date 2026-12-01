//! kioku-core: a thin, UI-agnostic layer over Anki's Rust core (`rslib`).
//!
//! Everything the interface needs goes through [`Store`], which owns the open
//! collection and returns plain serde types. Anki's inherent `Collection`
//! methods shadow the generated service traits, so the service layer is always
//! called with explicit trait syntax (`DecksService::deck_tree(col, ..)`).

mod browse;
mod build;
mod decks;
mod error;
mod import;
mod kanji;
mod notes;
mod options;
mod reverse;
mod stats;
mod study;
mod sync;
pub mod theme;

use std::path::Path;
use std::path::PathBuf;
use std::sync::LazyLock;

use anki::collection::Collection;
use anki::collection::CollectionBuilder;
use anki::prelude::I18n;
use anki::services::SearchService;

pub use browse::*;
pub use build::*;
pub use decks::*;
pub use error::Error;
pub use error::Result;
pub use import::*;
pub use kanji::*;
pub use notes::*;
pub use options::*;
pub use reverse::*;
pub use stats::*;
pub use study::*;
pub use sync::*;

/// Translations used for everything the core formats (intervals, errors).
pub(crate) static TR: LazyLock<I18n> = LazyLock::new(|| I18n::new(&["en"]));

/// Columns the browse table shows, in order. Keys are Anki's column ids.
pub const BROWSER_COLUMNS: [&str; 5] = ["noteFld", "deck", "note", "cardDue", "cardIvl"];

/// The Anki release whose core this is built on.
pub const ANKI_VERSION: &str = "26.09.3";

/// Port kioku-sync-server listens on unless told otherwise.
pub const SYNC_PORT: u16 = 27710;

const BACKUPS_TO_KEEP: usize = 14;

#[derive(Debug, Clone)]
pub struct Paths {
    pub root: PathBuf,
    pub collection: PathBuf,
    pub media: PathBuf,
    pub backups: PathBuf,
}

impl Paths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            collection: root.join("collection.anki2"),
            media: root.join("collection.media"),
            backups: root.join("backups"),
            root,
        }
    }

    /// `$KIOKU_DATA_DIR`, else the place the system keeps application data:
    /// `$XDG_DATA_HOME/kioku` or `~/.local/share/kioku` on Linux,
    /// `%APPDATA%\kioku` on Windows, `~/Library/Application Support/kioku`
    /// on macOS.
    pub fn default_root() -> PathBuf {
        if let Some(dir) = std::env::var_os("KIOKU_DATA_DIR") {
            return PathBuf::from(dir);
        }
        data_dir().join("kioku")
    }
}

pub(crate) fn home_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_default()
}

/// Where the system keeps the data of applications.
pub(crate) fn data_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| home_dir().join(".local/share"))
}

/// Login name of the user, for the greeting.
pub fn user_name() -> String {
    ["USER", "LOGNAME", "USERNAME"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|name| !name.trim().is_empty())
        .unwrap_or_default()
}

pub struct Store {
    col: Option<Collection>,
    paths: Paths,
    /// The card currently shown in the study screen, with the scheduling
    /// states the core offered for it.
    current: Option<study::Current>,
}

impl Store {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let paths = Paths::new(root);
        std::fs::create_dir_all(&paths.root)?;
        std::fs::create_dir_all(&paths.media)?;
        // A failed backup must not keep the app from starting.
        if let Err(err) = daily_backup(&paths) {
            eprintln!("kioku: backup failed: {err}");
        }
        let col = open_collection(&paths)?;
        Ok(Self {
            col: Some(col),
            paths,
            current: None,
        })
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    pub(crate) fn col(&mut self) -> &mut Collection {
        self.col.as_mut().expect("collection is open")
    }

    /// Close the collection, run `f` on the files, and reopen it.
    pub(crate) fn with_closed<T>(&mut self, f: impl FnOnce(&Paths) -> Result<T>) -> Result<T> {
        self.current = None;
        if let Some(col) = self.col.take() {
            col.close(None)?;
        }
        let out = f(&self.paths);
        self.col = Some(open_collection(&self.paths)?);
        out
    }

    /// Resolve a media file name from a card to a path inside the media
    /// folder. Anything that would leave the folder is rejected.
    pub fn media_path(&self, name: &str) -> Option<PathBuf> {
        media_path(&self.paths.media, name)
    }

    pub fn close(mut self) -> Result<()> {
        if let Some(col) = self.col.take() {
            col.close(None)?;
        }
        Ok(())
    }
}

pub(crate) fn open_collection(paths: &Paths) -> Result<Collection> {
    let mut col = CollectionBuilder::new(&paths.collection)
        .set_media_paths(paths.media.clone(), paths.root.join("collection.media.db"))
        .set_tr(TR.clone())
        .build()?;
    SearchService::set_active_browser_columns(
        &mut col,
        anki_proto::generic::StringList {
            vals: BROWSER_COLUMNS.iter().map(|s| s.to_string()).collect(),
        },
    )?;
    Ok(col)
}

pub fn media_path(media_dir: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains(['/', '\\', '\0']) || name == "." || name == ".." {
        return None;
    }
    let path = media_dir.join(name);
    path.is_file().then_some(path)
}

/// Copy the collection file into `backups/` once per day, before it is opened.
fn daily_backup(paths: &Paths) -> std::io::Result<()> {
    if !paths.collection.is_file() {
        return Ok(());
    }
    std::fs::create_dir_all(&paths.backups)?;
    let day = chrono::Local::now().format("%Y-%m-%d");
    let target = paths.backups.join(format!("collection-{day}.anki2"));
    if target.exists() {
        return Ok(());
    }
    std::fs::copy(&paths.collection, &target)?;

    let mut old: Vec<PathBuf> = std::fs::read_dir(&paths.backups)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("collection-") && n.ends_with(".anki2"))
        })
        .collect();
    old.sort();
    let excess = old.len().saturating_sub(BACKUPS_TO_KEEP);
    for path in old.into_iter().take(excess) {
        std::fs::remove_file(path)?;
    }
    Ok(())
}
