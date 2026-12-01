//! Anki's own sync server from `rslib`, built from the same Anki version as
//! kioku, so client and server always speak the same protocol.
//!
//! Configured by environment, as upstream: `SYNC_USER1=name:password`,
//! `SYNC_BASE` (data folder), `SYNC_HOST`, `SYNC_PORT`. kioku's install script
//! runs it as a systemd user service; see the README.
use anki::log::set_global_logger;
use anki::sync::http_server::SimpleServer;

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--healthcheck") {
        std::process::exit(if SimpleServer::is_running() { 0 } else { 1 });
    }
    if std::env::var_os("SYNC_PORT").is_none() {
        std::env::set_var("SYNC_PORT", kioku_core::SYNC_PORT.to_string());
    }
    if std::env::var_os("RUST_LOG").is_none() {
        std::env::set_var("RUST_LOG", "anki=info");
    }
    set_global_logger(None).expect("logger");
    println!("{}", SimpleServer::run());
}
