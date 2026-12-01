//! Syncing with a self-hosted Anki sync server (the one in `rslib`, which
//! `kioku-sync-server` runs). The collection syncs while the store is locked;
//! media syncs afterwards without it, so the app stays usable meanwhile.

use std::time::Duration;

use anki::error::AnkiError;
use anki::error::SyncErrorKind;
use anki::sync::collection::normal::SyncActionRequired;
use anki::sync::login::SyncAuth;
use anki::sync::media::progress::MediaSyncProgress;
use reqwest::Client;
use reqwest::Url;
use serde::Deserialize;
use serde::Serialize;

use crate::open_collection;
use crate::Error;
use crate::Result;
use crate::Store;

/// What a login yields and every later sync needs. The password itself is
/// never stored.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLogin {
    /// Base address of the server, e.g. `http://pc:27710/`.
    pub endpoint: String,
    pub username: String,
    pub hkey: String,
}

/// Result of a normal sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "kind")]
pub enum SyncOutcome {
    /// Both sides now hold the same data.
    Synced,
    /// The two collections cannot be merged (first sync, or a schema change
    /// such as a note type edit): one side has to replace the other.
    FullSyncRequired { upload_ok: bool, download_ok: bool },
}

/// rslib words its errors for AnkiWeb; these are about our own server.
fn sync_error(err: AnkiError) -> Error {
    match &err {
        AnkiError::SyncError { source } if source.kind == SyncErrorKind::AuthFailed => {
            Error::other("User name or password is wrong.")
        }
        AnkiError::NetworkError { .. } => Error::other(
            "The sync server cannot be reached. Is the PC running, and is Tailscale on on both devices?",
        ),
        _ => err.into(),
    }
}

fn client() -> Client {
    // http1 only, like Anki itself; a short connect timeout so an
    // unreachable server does not hold up starting or closing the app
    Client::builder()
        .http1_only()
        .connect_timeout(Duration::from_secs(6))
        .build()
        .expect("http client")
}

/// Accepts `host`, `host:port` or a full URL; adds the scheme and the
/// default port of kioku-sync-server where they are missing.
pub fn normalize_endpoint(input: &str) -> Result<String> {
    let mut text = input.trim().to_string();
    if text.is_empty() {
        return Err(Error::other("Please give a server address."));
    }
    if !text.contains("://") {
        text = format!("http://{text}");
    }
    let mut url = Url::parse(&text).map_err(|_| Error::other(format!("“{input}” is not a valid address.")))?;
    if url.port().is_none() && !input.contains("://") {
        let _ = url.set_port(Some(crate::SYNC_PORT));
    }
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    Ok(url.to_string())
}

impl SyncLogin {
    fn auth(&self) -> Result<SyncAuth> {
        Ok(SyncAuth {
            hkey: self.hkey.clone(),
            endpoint: Some(Url::parse(&self.endpoint).map_err(|e| Error::other(e.to_string()))?),
            io_timeout_secs: None,
        })
    }
}

/// Runs a future to completion on a runtime of its own, in a thread of its
/// own, so it works whether or not the caller is inside an async runtime.
fn block_on<F: std::future::Future + Send>(future: F) -> F::Output
where
    F::Output: Send,
{
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("tokio runtime")
                    .block_on(future)
            })
            .join()
            .expect("sync thread panicked")
    })
}

/// Logs in and returns what later syncs need.
pub fn sync_login(endpoint: &str, username: &str, password: &str) -> Result<SyncLogin> {
    let endpoint = normalize_endpoint(endpoint)?;
    let auth = block_on(anki::sync::login::sync_login(
        username.to_string(),
        password.to_string(),
        Some(endpoint.clone()),
        client(),
    ))
    .map_err(sync_error)?;
    Ok(SyncLogin {
        endpoint,
        username: username.to_string(),
        hkey: auth.hkey,
    })
}

impl Store {
    /// Exchanges changes with the server. Media is not part of it; see
    /// [`Store::media_sync`].
    pub fn sync(&mut self, login: &SyncLogin) -> Result<SyncOutcome> {
        let auth = login.auth()?;
        self.current = None;
        let col = self.col();
        let out = block_on(col.normal_sync(auth, client())).map_err(sync_error)?;
        Ok(match out.required {
            // rslib reports what is left to do after the sync
            SyncActionRequired::NoChanges | SyncActionRequired::NormalSyncRequired => SyncOutcome::Synced,
            SyncActionRequired::FullSyncRequired { upload_ok, download_ok } => {
                SyncOutcome::FullSyncRequired { upload_ok, download_ok }
            }
        })
    }

    /// Replaces the server's collection with this one (`upload`) or this one
    /// with the server's; before a download the local collection is copied to
    /// `backups/before-full-download.anki2`. The collection is reopened either way.
    pub fn full_sync(&mut self, login: &SyncLogin, upload: bool) -> Result<()> {
        let auth = login.auth()?;
        self.current = None;
        if !upload {
            // the download replaces everything here: keep a copy first
            self.with_closed(|paths| {
                std::fs::create_dir_all(&paths.backups)?;
                std::fs::copy(&paths.collection, paths.backups.join("before-full-download.anki2"))?;
                Ok(())
            })?;
        }
        let col = self.col.take().expect("collection is open");
        let result = if upload {
            block_on(col.full_upload(auth, client()))
        } else {
            block_on(col.full_download(auth, client()))
        };
        self.col = Some(open_collection(&self.paths)?);
        result.map_err(sync_error)
    }

    /// Prepares a media sync and returns it as a job that runs without the
    /// store, so cards can be studied while files transfer.
    pub fn media_sync(&mut self, login: &SyncLogin) -> Result<impl FnOnce() -> Result<()> + Send + 'static> {
        let auth = login.auth()?;
        let col = self.col();
        let manager = col.media()?;
        let progress = col.new_progress_handler::<MediaSyncProgress>();
        Ok(move || block_on(manager.sync_media(progress, auth, client(), None)).map_err(sync_error))
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_endpoint;

    #[test]
    fn endpoints() {
        assert_eq!(normalize_endpoint("pc").unwrap(), "http://pc:27710/");
        assert_eq!(normalize_endpoint(" 100.64.0.1:9000 ").unwrap(), "http://100.64.0.1:9000/");
        assert_eq!(normalize_endpoint("http://pc:8080").unwrap(), "http://pc:8080/");
        assert_eq!(normalize_endpoint("https://sync.example.org/anki").unwrap(), "https://sync.example.org/anki/");
        assert!(normalize_endpoint("").is_err());
    }
}
