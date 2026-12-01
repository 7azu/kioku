use std::path::Path;
use std::path::PathBuf;

use anki::services::ImportExportService;
use anki::services::SearchService;
use anki_proto::import_export as pb;
use serde::Serialize;

use crate::Error;
use crate::Result;
use crate::Store;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub found_notes: u32,
    pub new: u32,
    pub updated: u32,
    pub duplicate: u32,
    pub conflicting: u32,
}

/// A profile of a local Anki installation.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnkiProfile {
    pub name: String,
    pub path: PathBuf,
    pub collection_bytes: u64,
    /// Anki has the collection open right now; copying it would be unsafe.
    pub in_use: bool,
}

/// Folders Anki keeps its profiles in: `Anki2` in the system's place for
/// application data, and the same inside the Flatpak's own home.
fn anki_base_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![crate::data_dir().join("Anki2")];
    if cfg!(target_os = "linux") {
        let home = crate::home_dir();
        dirs.push(home.join(".local/share/Anki2"));
        dirs.push(home.join(".var/app/net.ankiweb.Anki/data/Anki2"));
    }
    dirs.dedup();
    dirs
}

fn in_use(profile: &Path) -> bool {
    profile.join("collection.anki2-wal").exists()
}

pub fn anki_profiles() -> Vec<AnkiProfile> {
    let mut found = vec![];
    for base in anki_base_dirs() {
        let Ok(entries) = std::fs::read_dir(&base) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::metadata(path.join("collection.anki2")) else {
                continue;
            };
            found.push(AnkiProfile {
                name: entry.file_name().to_string_lossy().into_owned(),
                collection_bytes: meta.len(),
                in_use: in_use(&path),
                path,
            });
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

fn copy_media(from: &Path, to: &Path) -> std::io::Result<u32> {
    std::fs::create_dir_all(to)?;
    let mut copied = 0;
    let Ok(entries) = std::fs::read_dir(from) else {
        return Ok(0);
    };
    for entry in entries {
        let entry = entry?;
        let meta = entry.metadata()?;
        if !meta.is_file() {
            continue;
        }
        let target = to.join(entry.file_name());
        let same = std::fs::metadata(&target).is_ok_and(|t| t.len() == meta.len());
        if !same {
            std::fs::copy(entry.path(), &target)?;
            copied += 1;
        }
    }
    Ok(copied)
}

impl Store {
    pub fn card_count(&mut self) -> Result<usize> {
        let out = SearchService::search_cards(
            self.col(),
            anki_proto::search::SearchRequest {
                search: String::new(),
                order: Some(anki_proto::search::SortOrder {
                    value: Some(anki_proto::search::sort_order::Value::None(
                        anki_proto::generic::Empty {},
                    )),
                }),
            },
        )?;
        Ok(out.ids.len())
    }

    /// Import an `.apkg` deck package. With `with_scheduling`, review history
    /// and due dates from the package are kept.
    pub fn import_package(&mut self, path: &Path, with_scheduling: bool) -> Result<ImportSummary> {
        if !path.is_file() {
            return Err(Error::other(format!("File not found: {}", path.display())));
        }
        self.current = None;
        let mut options = ImportExportService::get_import_anki_package_presets(self.col())?;
        options.with_scheduling = with_scheduling;
        options.with_deck_configs = with_scheduling;
        let out = ImportExportService::import_anki_package(
            self.col(),
            pb::ImportAnkiPackageRequest {
                package_path: path.to_string_lossy().into_owned(),
                options: Some(options),
            },
        )?;
        let log = out.log.unwrap_or_default();
        Ok(ImportSummary {
            found_notes: log.found_notes,
            new: log.new.len() as u32,
            updated: log.updated.len() as u32,
            duplicate: log.duplicate.len() as u32,
            conflicting: log.conflicting.len() as u32,
        })
    }

    /// Write a deck (with its subdecks and media) to an `.apkg` file. Returns
    /// the number of exported notes.
    pub fn export_deck(&mut self, deck_id: i64, out_path: &Path, with_scheduling: bool) -> Result<u32> {
        let out = ImportExportService::export_anki_package(
            self.col(),
            pb::ExportAnkiPackageRequest {
                out_path: out_path.to_string_lossy().into_owned(),
                options: Some(pb::ExportAnkiPackageOptions {
                    with_scheduling,
                    with_deck_configs: with_scheduling,
                    with_media: true,
                    legacy: false,
                }),
                limit: Some(pb::ExportLimit {
                    limit: Some(pb::export_limit::Limit::DeckId(deck_id)),
                }),
            },
        )?;
        Ok(out.val)
    }

    /// Replace the whole collection with a copy of an Anki profile (decks,
    /// history, settings and media). The profile itself is not touched; the
    /// previous kioku collection is kept in `backups/`.
    pub fn adopt_anki_profile(&mut self, profile: &Path) -> Result<u32> {
        let source = profile.join("collection.anki2");
        if !source.is_file() {
            return Err(Error::other("There is no Anki collection in this folder."));
        }
        if in_use(profile) {
            return Err(Error::other(
                "Anki has this profile open right now. Please close Anki and try again.",
            ));
        }
        let media_source = profile.join("collection.media");
        self.with_closed(|paths| {
            if paths.collection.is_file() {
                std::fs::create_dir_all(&paths.backups)?;
                let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M%S");
                std::fs::rename(
                    &paths.collection,
                    paths.backups.join(format!("before-adopt-{stamp}.anki2")),
                )?;
            }
            for suffix in ["-wal", "-shm", "-journal"] {
                let mut stale = paths.collection.clone().into_os_string();
                stale.push(suffix);
                let _ = std::fs::remove_file(stale);
            }
            std::fs::copy(&source, &paths.collection)?;
            Ok(copy_media(&media_source, &paths.media)?)
        })
    }
}
