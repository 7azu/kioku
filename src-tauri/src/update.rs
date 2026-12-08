//! Updates from the releases of kioku on GitHub.
//!
//! The Tauri updater reads `latest.json` of the latest release and checks
//! every download against the public key in `tauri.conf.json`. It installs
//! an AppImage, a deb or rpm package and the Windows setup by itself. A bare
//! binary, as `install.sh` puts it into `~/.local/bin`, it does not know:
//! for that one kioku fetches the signed `<os>-<arch>-bin` entry of the same
//! file and swaps the binary itself.

use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

use kioku_core::Error;
use tauri::AppHandle;
use tauri::Emitter;
use tauri::State;
use tauri_plugin_updater::Update;
use tauri_plugin_updater::UpdaterExt;

type Result<T> = std::result::Result<T, Error>;

/// How this copy of kioku was installed, and so how it is updated.
#[derive(Debug, Clone, PartialEq)]
enum Install {
    /// A package the updater installs (AppImage, deb, rpm, Windows setup);
    /// afterwards the program at this path is started again.
    Package(PathBuf),
    /// A bare binary in a folder the user may write to: replaced in place.
    Binary(PathBuf),
    /// Cannot update itself; the reason, as the interface shows it.
    Manual(String),
}

/// The update found by the last check, and whether one is being installed.
#[derive(Default)]
pub struct Updates {
    pending: Mutex<Option<Update>>,
    installing: AtomicBool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    version: String,
    current: String,
    notes: Option<String>,
    /// Unix seconds of the release.
    date: Option<i64>,
    /// Why this copy cannot install it by itself; `None` when it can.
    manual: Option<String>,
}

/// What `update-progress` events report while an update is installed.
#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress {
    /// `download`, `sync`, `install` or `restart`.
    stage: &'static str,
    downloaded: u64,
    total: Option<u64>,
}

/// Debug builds can be pointed at a test server: `KIOKU_UPDATE_URL`.
fn test_endpoint() -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var("KIOKU_UPDATE_URL").ok()
    } else {
        None
    }
}

/// Whether the binary lies in the `target/debug` or `target/release` folder
/// of a build.
fn in_build_folder(exe: &Path) -> bool {
    let parent = exe.parent();
    let folder = parent.and_then(Path::file_name).and_then(|n| n.to_str());
    let above = parent.and_then(Path::parent).and_then(Path::file_name).and_then(|n| n.to_str());
    matches!(folder, Some("debug" | "release")) && above == Some("target")
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".kioku-write-test-{}", std::process::id()));
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn install_kind() -> Install {
    if cfg!(debug_assertions) && test_endpoint().is_none() {
        return Install::Manual("This is a development build; it does not update itself.".into());
    }
    let Ok(exe) = std::env::current_exe() else {
        return Install::Manual("kioku could not find out where it is installed.".into());
    };
    if in_build_folder(&exe) {
        return Install::Manual(
            "kioku runs from its build folder. Install it with install.sh to update it there.".into(),
        );
    }
    detect(exe)
}

#[cfg(target_os = "linux")]
fn detect(exe: PathBuf) -> Install {
    use tauri::utils::config::BundleType;
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return Install::Package(PathBuf::from(appimage));
    }
    // The bundler writes the package type into the binary. Only a package
    // installed into /usr is taken at its word: a bare binary may carry the
    // mark of whichever package was built last.
    if exe.starts_with("/usr") {
        return match tauri::utils::platform::bundle_type() {
            Some(BundleType::Deb | BundleType::Rpm) => Install::Package(exe),
            _ => Install::Manual("kioku came from your package manager; update it there.".into()),
        };
    }
    match exe.parent() {
        Some(dir) if writable(dir) => Install::Binary(exe),
        _ => Install::Manual(format!("kioku may not replace {}; update it by hand.", exe.display())),
    }
}

#[cfg(windows)]
fn detect(exe: PathBuf) -> Install {
    use tauri::utils::config::BundleType;
    match tauri::utils::platform::bundle_type() {
        Some(BundleType::Nsis | BundleType::Msi) => Install::Package(exe),
        _ => Install::Manual("This copy of kioku was not installed with the setup, so it cannot update itself.".into()),
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn detect(_exe: PathBuf) -> Install {
    Install::Manual("kioku cannot update itself on this system.".into())
}

/// Turns what the updater reports into something a person can act on.
fn friendly(err: tauri_plugin_updater::Error) -> Error {
    use tauri_plugin_updater::Error as E;
    let text = match &err {
        E::Reqwest(_) | E::Network(_) => "Could not reach GitHub. Check your connection and try again.".into(),
        E::ReleaseNotFound => "GitHub has no update information for kioku yet.".into(),
        E::Serialization(_) | E::Semver(_) => "The update information on GitHub could not be read.".into(),
        E::TargetNotFound(_) | E::TargetsNotFound(_) => {
            "The latest release has no download for this kind of installation.".into()
        }
        E::Minisign(_)
        | E::Base64(_)
        | E::SignatureUtf8(_)
        | E::SignedVersionMismatch { .. }
        | E::MissingSignedVersion => {
            "The download did not match its signature and was thrown away; nothing was changed.".into()
        }
        E::InvalidUpdaterFormat => "The download is not a kioku package for this system.".into(),
        E::AuthenticationFailed => "Installing needs your password, and that was cancelled.".into(),
        E::DebInstallFailed | E::PackageInstallFailed => "The package manager could not install the update.".into(),
        other => format!("The update failed: {other}"),
    };
    Error::other(text)
}

fn updater(app: &AppHandle, install: &Install) -> Result<tauri_plugin_updater::Updater> {
    let mut builder = app.updater_builder();
    if let Install::Binary(_) = install {
        let target = tauri_plugin_updater::target().ok_or_else(|| Error::other("Updates are not available on this system."))?;
        builder = builder.target(format!("{target}-bin"));
    }
    if let Some(url) = test_endpoint() {
        let url = url.parse().map_err(|_| Error::other("KIOKU_UPDATE_URL is not a URL"))?;
        builder = builder.endpoints(vec![url]).map_err(friendly)?;
    }
    builder.build().map_err(friendly)
}

#[tauri::command]
pub async fn update_check(app: AppHandle, updates: State<'_, Updates>) -> Result<Option<UpdateInfo>> {
    let install = install_kind();
    let found = updater(&app, &install)?.check().await.map_err(friendly)?;
    let info = found.as_ref().map(|update| UpdateInfo {
        version: update.version.clone(),
        current: update.current_version.clone(),
        notes: update.body.clone().filter(|notes| !notes.trim().is_empty()),
        date: update.date.map(|date| date.unix_timestamp()),
        manual: match &install {
            Install::Manual(reason) => Some(reason.clone()),
            _ => None,
        },
    });
    *updates.pending.lock().unwrap_or_else(|e| e.into_inner()) = found;
    Ok(info)
}

/// Downloads the update found by the last check, syncs, installs it and
/// starts kioku again. Progress goes out as `update-progress` events.
#[tauri::command]
pub async fn update_install(app: AppHandle, updates: State<'_, Updates>) -> Result<()> {
    let update = updates
        .pending
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| Error::other("No update was found yet. Check for updates first."))?;
    let install = install_kind();
    if let Install::Manual(reason) = install {
        return Err(Error::other(reason));
    }
    if updates.installing.swap(true, Ordering::SeqCst) {
        return Err(Error::other("The update is already being installed."));
    }
    let result = install_update(&app, &update, install).await;
    updates.installing.store(false, Ordering::SeqCst);
    result
}

async fn install_update(app: &AppHandle, update: &Update, install: Install) -> Result<()> {
    let report = |stage, downloaded, total| {
        let _ = app.emit("update-progress", Progress { stage, downloaded, total });
    };
    let mut downloaded = 0u64;
    let mut reported = std::time::Instant::now();
    let bytes = update
        .download(
            |chunk, total| {
                downloaded += chunk as u64;
                // ten a second are plenty; more only make the bar stutter
                if reported.elapsed().as_millis() >= 100 || Some(downloaded) == total {
                    reported = std::time::Instant::now();
                    report("download", downloaded, total);
                }
            },
            || {},
        )
        .await
        .map_err(friendly)?;

    // What was learned goes to the server first: on Windows the setup ends
    // this process, and the restart skips the sync on close.
    report("sync", downloaded, None);
    let handle = app.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || crate::final_sync(&handle)).await;

    report("install", downloaded, None);
    let relaunch = match install {
        Install::Package(path) => {
            update.install(&bytes).map_err(friendly)?;
            path
        }
        Install::Binary(path) => {
            replace_binary(&path, &bytes)?;
            path
        }
        Install::Manual(reason) => return Err(Error::other(reason)),
    };

    report("restart", downloaded, None);
    std::process::Command::new(&relaunch)
        .arg("--after-update")
        .arg(std::process::id().to_string())
        .spawn()
        .map_err(|e| Error::other(format!("The update is installed, but kioku could not start again ({e}). Start it yourself.")))?;
    app.exit(0);
    Ok(())
}

/// Puts the new binary in place of the running one. The download is the
/// binary packed with gzip; it is unpacked next to the target and renamed
/// over it, so the target is never half written. The running program keeps
/// its old file until it exits.
#[cfg(unix)]
fn replace_binary(target: &Path, packed: &[u8]) -> Result<()> {
    use std::io::Read;
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;

    let fail = |what: String| Error::other(format!("Could not replace {}: {what}", target.display()));
    let mut binary = Vec::new();
    flate2::read::GzDecoder::new(packed)
        .read_to_end(&mut binary)
        .map_err(|e| fail(format!("the download could not be unpacked ({e})")))?;
    if !binary.starts_with(b"\x7fELF") {
        return Err(fail("the download is not a Linux program".into()));
    }
    let dir = target.parent().ok_or_else(|| fail("it has no folder".into()))?;
    let name = target.file_name().and_then(|n| n.to_str()).unwrap_or("kioku");
    let tmp = dir.join(format!(".{name}.update"));
    let write = || -> std::io::Result<()> {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(&binary)?;
        file.sync_all()?;
        let mode = std::fs::metadata(target).map(|m| m.permissions().mode() & 0o7777).unwrap_or(0o755);
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(mode | 0o700))?;
        std::fs::rename(&tmp, target)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        fail(e.to_string())
    })
}

#[cfg(not(unix))]
fn replace_binary(_target: &Path, _packed: &[u8]) -> Result<()> {
    Err(Error::other("kioku cannot replace its own program file on this system."))
}

/// `--after-update <pid>`: the kioku that installed the update may still be
/// closing its collection, which is opened exclusively. Wait until it is gone.
pub fn wait_for_previous(pid: &str) {
    #[cfg(target_os = "linux")]
    {
        let Ok(pid) = pid.parse::<u32>() else { return };
        let proc = PathBuf::from(format!("/proc/{pid}"));
        for _ in 0..150 {
            if !proc.exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = pid;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_folders_are_recognised() {
        assert!(in_build_folder(Path::new("/home/x/kioku/target/release/kioku")));
        assert!(in_build_folder(Path::new("/home/x/kioku/target/debug/kioku")));
        assert!(!in_build_folder(Path::new("/home/x/.local/bin/kioku")));
        assert!(!in_build_folder(Path::new("/opt/release/kioku")));
    }

    #[cfg(unix)]
    fn gzip(bytes: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn binary_is_replaced_in_place() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("kioku");
        std::fs::write(&target, b"\x7fELF old").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).unwrap();

        replace_binary(&target, &gzip(b"\x7fELF new")).unwrap();

        assert_eq!(std::fs::read(&target).unwrap(), b"\x7fELF new");
        assert_eq!(std::fs::metadata(&target).unwrap().permissions().mode() & 0o777, 0o755);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1, "no temporary file is left");
    }

    #[cfg(unix)]
    #[test]
    fn a_broken_download_leaves_the_binary_alone() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("kioku");
        std::fs::write(&target, b"\x7fELF old").unwrap();

        assert!(replace_binary(&target, b"not gzip").is_err());
        assert!(replace_binary(&target, &gzip(b"#!/bin/sh")).is_err());

        assert_eq!(std::fs::read(&target).unwrap(), b"\x7fELF old");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
