//! kioku desktop shell: exposes `kioku-core` to the web interface.

// a release build on Windows is a window program: no console next to it
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod media;
mod update;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::MutexGuard;
use std::time::Duration;

use kioku_core as core;
use kioku_core::theme;
use kioku_core::Error;
use kioku_core::Paths;
use kioku_core::Store;
use kioku_core::SyncLogin;
use kioku_core::SyncOutcome;
use tauri::Emitter;
use tauri::Manager;
use tauri::State;

type Result<T> = std::result::Result<T, Error>;

struct AppState {
    store: Mutex<Store>,
    /// Kept separately so serving media never waits for a long import.
    media_dir: PathBuf,
    settings_path: PathBuf,
    /// Sync login, kept out of settings.json so the interface never sees
    /// or overwrites the key.
    sync_path: PathBuf,
    media_syncing: Arc<AtomicBool>,
    /// Set once closing has begun, so the final sync runs only once.
    closing: AtomicBool,
    audio: audio::Audio,
}

impl AppState {
    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }
}

// --- decks -----------------------------------------------------------------

#[tauri::command(async)]
fn deck_tree(state: State<AppState>) -> Result<Vec<core::DeckNode>> {
    state.store().deck_tree()
}

#[tauri::command(async)]
fn deck_names(state: State<AppState>) -> Result<Vec<core::DeckName>> {
    state.store().deck_names()
}

#[tauri::command(async)]
fn create_deck(state: State<AppState>, name: String) -> Result<i64> {
    state.store().create_deck(&name)
}

#[tauri::command(async)]
fn rename_deck(state: State<AppState>, deck_id: i64, name: String) -> Result<()> {
    state.store().rename_deck(deck_id, &name)
}

#[tauri::command(async)]
fn remove_deck(state: State<AppState>, deck_id: i64) -> Result<u32> {
    state.store().remove_deck(deck_id)
}

#[tauri::command(async)]
fn set_deck_collapsed(state: State<AppState>, deck_id: i64, collapsed: bool) -> Result<()> {
    state.store().set_deck_collapsed(deck_id, collapsed)
}

#[tauri::command(async)]
fn deck_options(state: State<AppState>, deck_id: i64) -> Result<core::DeckOptions> {
    state.store().deck_options(deck_id)
}

#[tauri::command(async)]
fn subdeck_limits(state: State<AppState>, deck_id: i64) -> Result<Vec<core::DeckLimit>> {
    state.store().subdeck_limits(deck_id)
}

#[tauri::command(async)]
fn set_new_limit(state: State<AppState>, deck_id: i64, limit: Option<u32>) -> Result<()> {
    state.store().set_new_limit(deck_id, limit)
}

#[tauri::command(async)]
fn reverse_plan(state: State<AppState>, deck_id: i64) -> Result<Vec<core::ReverseType>> {
    state.store().reverse_plan(deck_id)
}

#[tauri::command(async)]
fn add_reverse(state: State<AppState>, deck_id: i64, choices: Vec<core::ReverseChoice>) -> Result<core::ReverseResult> {
    state.store().add_reverse(deck_id, choices)
}

#[tauri::command(async)]
fn set_deck_options(state: State<AppState>, options: core::DeckOptions) -> Result<()> {
    state.store().set_deck_options(options)
}

// --- study -----------------------------------------------------------------

#[tauri::command(async)]
fn start_study(state: State<AppState>, deck_id: i64) -> Result<()> {
    state.store().start_study(deck_id)
}

#[tauri::command(async)]
fn next_card(state: State<AppState>) -> Result<Option<core::StudyCard>> {
    state.store().next_card()
}

#[tauri::command(async)]
fn more_new(state: State<AppState>, decks: Vec<i64>) -> Result<u32> {
    state.store().more_new(decks)
}

#[tauri::command(async)]
fn practice_cards(state: State<AppState>, decks: Option<Vec<i64>>) -> Result<Vec<i64>> {
    state.store().practice_cards(decks)
}

#[tauri::command(async)]
fn practice_card(state: State<AppState>, card_id: i64) -> Result<core::PracticeCard> {
    state.store().practice_card(card_id)
}

#[tauri::command(async)]
fn answer_card(state: State<AppState>, card_id: i64, rating: u8, millis_taken: u32) -> Result<()> {
    state.store().answer_card(card_id, rating, millis_taken)
}

#[tauri::command(async)]
fn compare_typed(state: State<AppState>, provided: String) -> Result<String> {
    state.store().compare_typed(&provided)
}

#[tauri::command(async)]
fn act_on_current(state: State<AppState>, action: core::CardAction) -> Result<()> {
    state.store().act_on_current(action)
}

#[tauri::command(async)]
fn set_flag(state: State<AppState>, card_ids: Vec<i64>, flag: u32) -> Result<()> {
    state.store().set_flag(card_ids, flag)
}

#[tauri::command(async)]
fn congrats(state: State<AppState>) -> Result<core::Congrats> {
    state.store().congrats()
}

#[tauri::command(async)]
fn unbury_deck(state: State<AppState>, deck_id: i64) -> Result<()> {
    state.store().unbury_deck(deck_id)
}

#[tauri::command(async)]
fn undo(state: State<AppState>) -> Result<core::UndoState> {
    state.store().undo()
}

#[tauri::command(async)]
fn redo(state: State<AppState>) -> Result<core::UndoState> {
    state.store().redo()
}

#[tauri::command(async)]
fn undo_state(state: State<AppState>) -> Result<core::UndoState> {
    state.store().undo_state()
}

// --- notes -----------------------------------------------------------------

#[tauri::command(async)]
fn notetype_names(state: State<AppState>) -> Result<Vec<core::NotetypeName>> {
    state.store().notetype_names()
}

#[tauri::command(async)]
fn adding_defaults(state: State<AppState>) -> Result<core::AddingDefaults> {
    state.store().adding_defaults()
}

#[tauri::command(async)]
fn new_note(state: State<AppState>, notetype_id: i64) -> Result<core::NoteView> {
    state.store().new_note(notetype_id)
}

#[tauri::command(async)]
fn get_note(state: State<AppState>, note_id: i64) -> Result<core::NoteView> {
    state.store().get_note(note_id)
}

#[tauri::command(async)]
fn check_note(state: State<AppState>, note: core::NoteInput) -> Result<core::FieldsCheck> {
    state.store().check_note(note)
}

#[tauri::command(async)]
fn add_note(state: State<AppState>, note: core::NoteInput, deck_id: i64) -> Result<i64> {
    state.store().add_note(note, deck_id)
}

#[tauri::command(async)]
fn update_note(state: State<AppState>, note: core::NoteInput) -> Result<()> {
    state.store().update_note(note)
}

#[tauri::command(async)]
fn remove_notes_of_cards(state: State<AppState>, card_ids: Vec<i64>) -> Result<u32> {
    state.store().remove_notes_of_cards(card_ids)
}

// --- browse ----------------------------------------------------------------

#[tauri::command(async)]
fn search_cards(
    state: State<AppState>,
    query: String,
    sort_column: Option<String>,
    reverse: bool,
) -> Result<Vec<i64>> {
    state.store().search_cards(&query, sort_column, reverse)
}

#[tauri::command(async)]
fn browser_rows(state: State<AppState>, card_ids: Vec<i64>) -> Result<Vec<core::BrowseRow>> {
    state.store().browser_rows(card_ids)
}

#[tauri::command(async)]
fn preview_card(state: State<AppState>, card_id: i64) -> Result<core::CardPreview> {
    state.store().preview_card(card_id)
}

#[tauri::command(async)]
fn card_info(state: State<AppState>, card_id: i64) -> Result<core::CardInfo> {
    state.store().card_info(card_id)
}

#[tauri::command(async)]
fn suspend_cards(state: State<AppState>, card_ids: Vec<i64>) -> Result<()> {
    state.store().suspend_cards(card_ids)
}

#[tauri::command(async)]
fn restore_cards(state: State<AppState>, card_ids: Vec<i64>) -> Result<()> {
    state.store().restore_cards(card_ids)
}

// --- statistics, import ----------------------------------------------------

#[tauri::command(async)]
fn stats(state: State<AppState>, search: String) -> Result<core::Stats> {
    state.store().stats(&search)
}

#[tauri::command(async)]
fn kanji_grid(state: State<AppState>, all_fields: bool) -> Result<Vec<core::KanjiStat>> {
    state.store().kanji_grid(all_fields)
}

#[tauri::command(async)]
fn card_count(state: State<AppState>) -> Result<usize> {
    state.store().card_count()
}

#[tauri::command(async)]
fn anki_profiles() -> Vec<core::AnkiProfile> {
    core::anki_profiles()
}

#[tauri::command(async)]
fn adopt_anki_profile(state: State<AppState>, path: PathBuf) -> Result<u32> {
    state.store().adopt_anki_profile(&path)
}

#[tauri::command(async)]
fn import_package(
    state: State<AppState>,
    path: PathBuf,
    with_scheduling: bool,
) -> Result<core::ImportSummary> {
    state.store().import_package(&path, with_scheduling)
}

#[tauri::command(async)]
fn export_deck(
    state: State<AppState>,
    deck_id: i64,
    path: PathBuf,
    with_scheduling: bool,
) -> Result<u32> {
    state.store().export_deck(deck_id, &path, with_scheduling)
}

// --- sync ------------------------------------------------------------------

#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SyncFile {
    login: Option<SyncLogin>,
    /// Unix seconds of the last successful sync.
    last_sync: Option<i64>,
}

fn read_sync(state: &AppState) -> SyncFile {
    std::fs::read_to_string(&state.sync_path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_sync(state: &AppState, file: &SyncFile) -> Result<()> {
    let text = serde_json::to_string_pretty(file).map_err(|e| Error::other(e.to_string()))?;
    let tmp = state.sync_path.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    // the key opens the account on the server: readable by the user only
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&tmp, &state.sync_path)?;
    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SyncInfo {
    endpoint: Option<String>,
    username: Option<String>,
    last_sync: Option<i64>,
    media_running: bool,
}

fn sync_info_of(state: &AppState) -> SyncInfo {
    let file = read_sync(state);
    SyncInfo {
        endpoint: file.login.as_ref().map(|l| l.endpoint.clone()),
        username: file.login.as_ref().map(|l| l.username.clone()),
        last_sync: file.last_sync,
        media_running: state.media_syncing.load(Ordering::SeqCst),
    }
}

fn logged_in(state: &AppState) -> Result<SyncLogin> {
    read_sync(state)
        .login
        .ok_or_else(|| Error::other("No server is set up for syncing yet."))
}

fn mark_synced(state: &AppState) -> Result<()> {
    let mut file = read_sync(state);
    file.last_sync = Some(now_secs());
    write_sync(state, &file)
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct MediaSyncEvent {
    running: bool,
    error: Option<String>,
}

/// Transfers media in the background; the interface hears about it through
/// `media-sync` events. Does nothing if a media sync is already running.
fn start_media_sync(app: &tauri::AppHandle, login: &SyncLogin) -> Result<()> {
    let state = app.state::<AppState>();
    if state.media_syncing.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let job = match state.store().media_sync(login) {
        Ok(job) => job,
        Err(err) => {
            state.media_syncing.store(false, Ordering::SeqCst);
            return Err(err);
        }
    };
    let _ = app.emit("media-sync", MediaSyncEvent { running: true, error: None });
    let app = app.clone();
    let flag = Arc::clone(&state.media_syncing);
    std::thread::spawn(move || {
        let error = job().err().map(|e| e.to_string());
        flag.store(false, Ordering::SeqCst);
        let _ = app.emit("media-sync", MediaSyncEvent { running: false, error });
    });
    Ok(())
}

#[tauri::command(async)]
fn sync_info(state: State<AppState>) -> SyncInfo {
    sync_info_of(&state)
}

#[tauri::command(async)]
fn sync_login(state: State<AppState>, endpoint: String, username: String, password: String) -> Result<SyncInfo> {
    let login = core::sync_login(&endpoint, username.trim(), &password)?;
    write_sync(&state, &SyncFile { login: Some(login), last_sync: None })?;
    Ok(sync_info_of(&state))
}

#[tauri::command(async)]
fn sync_logout(state: State<AppState>) -> Result<()> {
    write_sync(&state, &SyncFile::default())
}

/// A normal sync; media follows in the background.
#[tauri::command(async)]
fn sync_now(app: tauri::AppHandle, state: State<AppState>) -> Result<SyncOutcome> {
    let login = logged_in(&state)?;
    let outcome = state.store().sync(&login)?;
    if outcome == SyncOutcome::Synced {
        mark_synced(&state)?;
        start_media_sync(&app, &login)?;
    }
    Ok(outcome)
}

/// Settles a needed full sync: `upload` replaces the server's collection
/// with this one, otherwise this one is replaced by the server's.
#[tauri::command(async)]
fn sync_full(app: tauri::AppHandle, state: State<AppState>, upload: bool) -> Result<()> {
    let login = logged_in(&state)?;
    state.store().full_sync(&login, upload)?;
    mark_synced(&state)?;
    start_media_sync(&app, &login)
}

/// Last sync before kioku closes, so the other device gets what was learned
/// here. A failure must not keep the app from closing.
fn final_sync(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    // closing the window afterwards does not sync a second time
    state.closing.store(true, Ordering::SeqCst);
    if let Ok(login) = logged_in(&state) {
        let _ = app.emit("sync-closing", ());
        match state.store().sync(&login) {
            Ok(SyncOutcome::Synced) => {
                let _ = mark_synced(&state);
            }
            Ok(_) => {}
            Err(err) => eprintln!("kioku: sync on close failed: {err}"),
        }
    }
}

fn sync_and_exit(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        final_sync(&app);
        app.exit(0);
    });
}

// --- theme, settings, audio ------------------------------------------------

#[tauri::command(async)]
fn get_theme() -> Option<theme::WalTheme> {
    theme::load(&theme::colors_path()).ok()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    data_dir: PathBuf,
    version: &'static str,
    anki_version: &'static str,
    wal_path: PathBuf,
    /// Login name of the user, for the greeting.
    user_name: String,
    /// `--view <name>`: the view to open first.
    start_view: Option<String>,
    /// `--study <deck>`: start studying this deck right away.
    start_study: Option<String>,
    /// Keys to replay after start; only for automated checks of debug builds.
    debug_keys: Vec<String>,
    /// Started by the previous version after installing this one.
    just_updated: bool,
}

fn arg_value(name: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == name {
            return args.next();
        }
        if let Some(value) = arg.strip_prefix(name).and_then(|rest| rest.strip_prefix('=')) {
            return Some(value.to_string());
        }
    }
    None
}

#[tauri::command(async)]
fn app_info(state: State<AppState>) -> AppInfo {
    AppInfo {
        data_dir: state.store().paths().root.clone(),
        version: env!("CARGO_PKG_VERSION"),
        anki_version: core::ANKI_VERSION,
        wal_path: theme::colors_path(),
        user_name: core::user_name(),
        start_view: arg_value("--view"),
        start_study: arg_value("--study"),
        debug_keys: if cfg!(debug_assertions) {
            std::env::var("KIOKU_KEYS")
                .map(|keys| keys.split_whitespace().map(String::from).collect())
                .unwrap_or_default()
        } else {
            vec![]
        },
        just_updated: arg_value("--after-update").is_some(),
    }
}

/// The settings file as an object; empty when it is missing or broken.
fn load_settings(path: &std::path::Path) -> serde_json::Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}))
}

#[tauri::command(async)]
fn get_settings(state: State<AppState>) -> serde_json::Value {
    load_settings(&state.settings_path)
}

#[tauri::command(async)]
fn set_settings(state: State<AppState>, settings: serde_json::Value) -> Result<()> {
    if !settings.is_object() {
        return Err(Error::other("settings must be an object"));
    }
    let text = serde_json::to_string_pretty(&settings).map_err(|e| Error::other(e.to_string()))?;
    let tmp = state.settings_path.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &state.settings_path)?;
    Ok(())
}

/// Play media files of the collection one after another, replacing whatever
/// is playing.
#[tauri::command(async)]
fn play_audio(state: State<AppState>, files: Vec<String>) -> Result<()> {
    if std::env::var_os("KIOKU_MUTE").is_some() {
        state.audio.stop();
        return Ok(());
    }
    let paths: Vec<PathBuf> = files
        .iter()
        .filter_map(|name| core::media_path(&state.media_dir, name))
        .collect();
    state.audio.play(&paths).map_err(Error::other)
}

#[tauri::command(async)]
fn stop_audio(state: State<AppState>) {
    state.audio.stop();
}

/// Tell the interface whenever pywal writes a new colour scheme.
fn watch_theme(app: tauri::AppHandle) {
    use notify::Watcher;
    let path = theme::colors_path();
    let Some(dir) = path.parent().map(PathBuf::from) else {
        return;
    };
    std::thread::spawn(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        let Ok(mut watcher) = notify::recommended_watcher(tx) else {
            return;
        };
        if watcher.watch(&dir, notify::RecursiveMode::NonRecursive).is_err() {
            return;
        }
        let mut last: Option<theme::WalTheme> = theme::load(&path).ok();
        while let Ok(event) = rx.recv() {
            let relevant = event.is_ok_and(|e| e.paths.iter().any(|p| p == &path));
            if !relevant {
                continue;
            }
            // pywal rewrites several files in a burst; wait for it to settle.
            std::thread::sleep(Duration::from_millis(150));
            while rx.try_recv().is_ok() {}
            if let Ok(theme) = theme::load(&path) {
                if last.as_ref() != Some(&theme) {
                    let _ = app.emit("theme-changed", &theme);
                    last = Some(theme);
                }
            }
        }
    });
}

/// `#rrggbb` as a window colour.
fn window_color(hex: &str) -> Option<tauri::window::Color> {
    let n = u32::from_str_radix(hex.strip_prefix('#')?, 16).ok()?;
    Some(tauri::window::Color((n >> 16) as u8, (n >> 8) as u8, n as u8, 255))
}

/// Backgrounds of the built-in colours; the same values as in `lib/theme.ts`.
const DARK_BACKGROUND: &str = "#0d0d0d";
const LIGHT_BACKGROUND: &str = "#f5f4f0";

/// Tiling window managers place and size windows themselves, and on Wayland
/// the frame would be a title bar the toolkit draws into the window.
fn tiling_desktop() -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    const SOCKETS: [&str; 4] = ["HYPRLAND_INSTANCE_SIGNATURE", "SWAYSOCK", "NIRI_SOCKET", "I3SOCK"];
    if SOCKETS.iter().any(|name| std::env::var_os(name).is_some()) {
        return true;
    }
    const NAMES: [&str; 12] = [
        "hyprland", "sway", "niri", "river", "dwl", "i3", "bspwm", "dwm", "qtile", "xmonad", "herbstluftwm",
        "leftwm",
    ];
    ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP", "DESKTOP_SESSION"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .flat_map(|value| value.to_lowercase().split([':', ';']).map(str::to_owned).collect::<Vec<_>>())
        .any(|part| NAMES.contains(&part.trim()))
}

/// Whether the window gets the frame of the desktop (title bar, borders):
/// `frame` in the settings is `on`, `off` or, by default, `auto`.
fn wants_frame(frame: Option<&str>) -> bool {
    match frame {
        Some("on") => true,
        Some("off") => false,
        _ => !tiling_desktop(),
    }
}

/// The main window starts hidden and already in the colours of the theme, so
/// nothing unpainted or wrongly coloured is seen while the page loads. The
/// page asks to be shown once its first view is ready (`show_window`).
fn open_window(app: &mut tauri::App) -> tauri::Result<()> {
    let theme = get_theme();
    let settings = load_settings(&app.state::<AppState>().settings_path);
    let config = app.config().app.windows[0].clone();
    let window = tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?
        .decorations(wants_frame(settings["frame"].as_str()))
        .initialization_script(format!(
            "window.__KIOKU_THEME__ = {}; window.__KIOKU_SETTINGS__ = {};",
            serde_json::to_string(&theme).unwrap_or_else(|_| "null".into()),
            settings
        ))
        .build()?;
    // the page works the colours out the same way (`applyColors`)
    let background = match (settings["colors"].as_str(), &theme) {
        (Some("dark"), _) => DARK_BACKGROUND,
        (Some("light"), _) => LIGHT_BACKGROUND,
        (_, Some(theme)) => &theme.background,
        (_, None) => match window.theme() {
            Ok(tauri::Theme::Light) => LIGHT_BACKGROUND,
            _ => DARK_BACKGROUND,
        },
    };
    let _ = window.set_background_color(window_color(background));
    // Should the page never report back, the window must not stay invisible.
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        if !window.is_visible().unwrap_or(false) {
            let _ = window.show();
        }
    });
    Ok(())
}

#[tauri::command]
fn show_window(window: tauri::WebviewWindow) {
    if !window.is_visible().unwrap_or(false) {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Applies the `frame` setting to the open window.
#[tauri::command]
fn set_frame(window: tauri::WebviewWindow, frame: Option<String>) {
    let _ = window.set_decorations(wants_frame(frame.as_deref()));
}

/// Tells the desktop whether the window is dark or light, for its title bar.
/// `None` leaves that to the system.
#[tauri::command]
fn set_scheme(window: tauri::WebviewWindow, dark: Option<bool>) {
    let theme = dark.map(|dark| if dark { tauri::Theme::Dark } else { tauri::Theme::Light });
    let _ = window.set_theme(theme);
}

/// Changes to the collection that a new version makes once. What has run is
/// noted in the settings file.
fn migrate(store: &mut Store) {
    let path = store.paths().root.join("settings.json");
    let mut settings = load_settings(&path);
    let done = settings["migrations"]["randomNew"].as_bool().unwrap_or(false);
    if done {
        return;
    }
    // new cards come in random order from each deck; a preset can switch it off
    match store.set_random_new_everywhere(true) {
        Ok(_) => {
            settings["migrations"]["randomNew"] = serde_json::json!(true);
            if let Ok(text) = serde_json::to_string_pretty(&settings) {
                let _ = std::fs::write(&path, text);
            }
        }
        Err(err) => eprintln!("kioku: could not switch new cards to random order: {err}"),
    }
}

fn main() {
    if let Some(pid) = arg_value("--after-update") {
        update::wait_for_previous(&pid);
    }
    let root = Paths::default_root();
    let store = match Store::open(&root) {
        Ok(store) => store,
        Err(err) => {
            eprintln!("kioku: cannot open {}: {err}", root.display());
            std::process::exit(1);
        }
    };
    let mut store = store;
    migrate(&mut store);
    let state = AppState {
        media_dir: store.paths().media.clone(),
        settings_path: store.paths().root.join("settings.json"),
        sync_path: store.paths().root.join("sync.json"),
        media_syncing: Arc::new(AtomicBool::new(false)),
        closing: AtomicBool::new(false),
        store: Mutex::new(store),
        audio: audio::Audio::default(),
    };

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(state)
        .manage(update::Updates::default())
        .register_uri_scheme_protocol("kmedia", |ctx, request| {
            let state = ctx.app_handle().state::<AppState>();
            media::respond(&state.media_dir, &request)
        })
        .setup(|app| {
            open_window(app)?;
            watch_theme(app.handle().clone());
            // Automated checks of debug builds can ask for a window size.
            if cfg!(debug_assertions) {
                let size = std::env::var("KIOKU_SIZE").ok();
                let parsed = size.as_deref().and_then(|s| s.split_once('x')).and_then(|(w, h)| {
                    Some((w.parse::<f64>().ok()?, h.parse::<f64>().ok()?))
                });
                if let (Some((w, h)), Some(window)) = (parsed, app.get_webview_window("main")) {
                    let _ = window.set_size(tauri::LogicalSize::new(w, h));
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            deck_tree,
            deck_names,
            create_deck,
            rename_deck,
            remove_deck,
            set_deck_collapsed,
            deck_options,
            set_deck_options,
            subdeck_limits,
            set_new_limit,
            reverse_plan,
            add_reverse,
            start_study,
            next_card,
            more_new,
            practice_cards,
            practice_card,
            answer_card,
            compare_typed,
            act_on_current,
            set_flag,
            congrats,
            unbury_deck,
            undo,
            redo,
            undo_state,
            notetype_names,
            adding_defaults,
            new_note,
            get_note,
            check_note,
            add_note,
            update_note,
            remove_notes_of_cards,
            search_cards,
            browser_rows,
            preview_card,
            card_info,
            suspend_cards,
            restore_cards,
            stats,
            kanji_grid,
            card_count,
            anki_profiles,
            adopt_anki_profile,
            import_package,
            export_deck,
            get_theme,
            show_window,
            set_frame,
            set_scheme,
            app_info,
            get_settings,
            set_settings,
            play_audio,
            stop_audio,
            sync_info,
            sync_login,
            sync_logout,
            sync_now,
            sync_full,
            update::update_check,
            update::update_install,
        ])
        .build(tauri::generate_context!())
        .expect("error while building kioku");

    app.run(|handle, event| match event {
        tauri::RunEvent::WindowEvent {
            event: tauri::WindowEvent::CloseRequested { api, .. },
            ..
        } => {
            let state = handle.state::<AppState>();
            if logged_in(&state).is_ok() && !state.closing.swap(true, Ordering::SeqCst) {
                api.prevent_close();
                sync_and_exit(handle.clone());
            }
        }
        tauri::RunEvent::Exit => handle.state::<AppState>().audio.stop(),
        _ => {}
    });
}
