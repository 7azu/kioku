//! Syncs a collection from the command line:
//! `cargo run -p kioku-core --example sync -- <data dir> <server> <user> <password> [upload|download]`
//!
//! Without the last argument it runs a normal sync and reports whether a
//! full sync is needed; `upload`/`download` then settle that.
use kioku_core::Store;
use kioku_core::SyncOutcome;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, server, user, password, rest @ ..] = args.as_slice() else {
        return Err("usage: sync <data dir> <server> <user> <password> [upload|download]".into());
    };
    let login = kioku_core::sync_login(server, user, password)?;
    let mut store = Store::open(dir)?;
    let mut report = Vec::new();
    match rest.first().map(String::as_str) {
        Some(way @ ("upload" | "download")) => {
            store.full_sync(&login, way == "upload")?;
            report.push(format!("full {way} done"));
        }
        Some(other) => return Err(format!("unknown mode {other:?}").into()),
        None => {
            let outcome = store.sync(&login)?;
            report.push(format!("{outcome:?}"));
            if matches!(outcome, SyncOutcome::FullSyncRequired { .. }) {
                store.close()?;
                println!("{}", report.join("\n"));
                return Ok(());
            }
        }
    }
    let media = store.media_sync(&login)?;
    media()?;
    report.push("media synced".into());
    report.push(format!("{} cards", store.card_count()?));
    store.close()?;
    println!("{}", report.join("\n"));
    Ok(())
}
