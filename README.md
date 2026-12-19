<h1 align="center">kioku</h1>

<p align="center">
  A calm, keyboard-driven flashcard app for Linux and Windows.<br>
  Scheduling, card format, search and import come from <a href="https://github.com/ankitects/anki">Anki</a>'s
  Rust core; the interface is its own.
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#keyboard">Keyboard</a> ·
  <a href="#sync">Sync</a> ·
  <a href="#building-from-source">Building</a>
</p>

![Overview](docs/screenshots/home.png)

kioku (記憶, "memory") keeps its own collection and never touches an installed Anki. Decks come in as `.apkg`
files or as a copy of a whole Anki profile, and go out again as `.apkg`.

| | |
|---|---|
| ![Studying](docs/screenshots/study.png) | ![Decks](docs/screenshots/decks.png) |

## Features

- **Anki's study core** (`rslib` 26.09.3): FSRS, learning steps, the card and note types of your decks, Anki's
  search language (`is:due`, `tag:verb`, ...), undo.
- **Overview** with what is due today, a streak with a review heatmap, a forecast, retention and card counts.
- **Keyboard first**: every action has a key, `Ctrl+K` searches commands and decks, `?` lists all shortcuts.
- **Cards** view: decks as tiles, a click opens one and lists its cards; the search box searches what is open.
- **Kanji grid**: every kanji in your cards as a tile, coloured by how well you know it.
- **Free practice**: go through the cards you have already studied in random order. Nothing is rated or
  written, so the schedule, the streak and the statistics stay as they are.
- **More new cards today**: when today's new cards are done and you want to go on, a deck hands out its daily
  number once more. Only today's counter changes; tomorrow starts as usual.
- **Reverse cards** for a deck: a second card per note that asks with the fields you choose, kept in its own
  deck "&lt;deck&gt; (reverse)" and scheduled separately.
- **New cards per deck**: each deck has its own daily number; a folder caps its decks together. New cards can
  come in random order.
- **Deck content is sandboxed**: card HTML runs in an isolated frame without network access.
- **Colours** from [pywal](https://github.com/dylanaraps/pywal) where it is set up (they change with the
  wallpaper), otherwise a built-in dark or light scheme with an accent of your choice.
- **Your own sync server**, the one Anki ships, in the same version: progress, cards and media stay in step
  between your computers.
- A backup of the collection once a day, on start (the last 14 are kept).

## Installation

Packages are on the [releases page](https://github.com/7azu/kioku/releases):

| System | File |
|---|---|
| Windows 10 and 11 | `kioku_<version>_x64-setup.exe` |
| Debian, Ubuntu, Mint | `kioku_<version>_amd64.deb` |
| Fedora, openSUSE | `kioku-<version>-1.x86_64.rpm` |
| Any other Linux | `kioku_<version>_amd64.AppImage` (make it executable and run it) |
| Arch Linux | from source with `./install.sh`, see below |

The Windows installer is not signed, so SmartScreen asks once whether to run it. It installs for the current
user and fetches Microsoft's WebView2 if it is missing (Windows 11 has it).

Audio of cards plays out of the box. On Linux, [mpv](https://mpv.io) is used when it is installed, which adds
the formats the built-in player does not know (Opus, for one).

### Updates

Settings › Updates looks for a newer release on GitHub (also once on start, which can be switched off),
then downloads, checks its signature, installs it and restarts kioku. That works for the Windows setup, the
AppImage, the deb and rpm packages (these ask for your password) and for a binary installed with
`./install.sh`. Your cards are synced first and stay where they are.

### Where your cards are

| System | Folder |
|---|---|
| Linux | `~/.local/share/kioku` (or `$XDG_DATA_HOME/kioku`) |
| Windows | `%APPDATA%\kioku` |

`KIOKU_DATA_DIR` names another folder. It holds the collection (`collection.anki2`), its media, the backups
and the settings.

### Coming from Anki

"Import" (in Settings, or `i` in the deck list) takes an `.apkg` file, with or without its scheduling, or
copies a whole Anki profile including your review history. Anki has to be closed for the latter.

## Keyboard

`?` shows everything. The most used keys:

| Key | |
|---|---|
| `Ctrl+K` | Search commands and decks |
| `Tab`, `Shift+Tab` | Walk through the views |
| `g` then `h` `d` `s` `k` `,` | Overview, decks, statistics, kanji, settings |
| `/` | Browse cards |
| `a` | New card |
| `Space` | Show the answer, then "Good" |
| `1` `2` `3` `4` | Again, Hard, Good, Easy |
| `u` | Undo the last rating |
| `f` | Free practice for the selected deck |
| `m` | More new cards today |
| `o` | Deck settings |
| `v` | Reverse cards for the deck |
| `Ctrl+S` | Sync |

Start options: `--view home|decks|browse|add|stats|kanji|settings` opens a view directly,
`--study "<deck name>"` starts studying right away. `KIOKU_MUTE=1` switches audio off.

## Sync

kioku syncs with Anki's own sync server, built from the same core. On Linux `./sync-server.sh` builds it and
sets it up as a systemd user service (port 27710); the first run prints the login.
`./sync-server.sh --remove` takes it out again; login and data stay.

The server listens on all interfaces; your firewall decides who gets in. A private network such as
[Tailscale](https://tailscale.com) is the intended way to reach it from other places:

```sh
sudo ufw allow in on tailscale0 to any port 27710 proto tcp
```

Sign in under Settings › Sync: with `localhost` on the machine that runs the server, with its Tailscale name
on the others. The first sync has to replace one side with the other (upload from the machine that has the
cards, download on the others; before a download kioku writes `backups/before-full-download.anki2`). After
that kioku syncs on start, when you leave a study session, on quit, with `Ctrl+S` and with a click on the
sync pill of the overview, which also says when it last synced or why it could not; media transfers in the
background. The password is never stored, only the key the server hands out (`sync.json` in the data folder).

On Windows there is no script for the server yet; kioku there syncs against a server running elsewhere, or
against one started by hand (`cargo run --release -p kioku-core --bin kioku-sync-server`, configured through
`SYNC_USER1=user:password`, `SYNC_BASE`, `SYNC_HOST`, `SYNC_PORT`).

## Building from source

Needed: a current stable [Rust](https://rustup.rs), Node.js, `protoc`, and on Linux `webkit2gtk-4.1` and
`alsa-lib` with their development files.

```sh
# Arch
sudo pacman -S --needed rust nodejs npm protobuf webkit2gtk-4.1 alsa-lib
# Debian, Ubuntu
sudo apt install build-essential nodejs npm protobuf-compiler libwebkit2gtk-4.1-dev libasound2-dev librsvg2-dev
```

On Windows: Rust (MSVC), Node.js, [protoc](https://github.com/protocolbuffers/protobuf/releases) on the
`PATH`, and the "Desktop development with C++" tools of Visual Studio.

```sh
npm install
npm run tauri dev                    # development with live reload
npm run tauri build -- --no-bundle   # release binary: target/release/kioku
npm run tauri build                  # release binary and the packages for this system
```

On Linux `./install.sh` builds the release and installs it for your user (`~/.local/bin/kioku`, icon and an
entry for the app launcher); `./install.sh --remove` takes it out again, your cards stay.

Packages are signed for the updater: `npm run tauri build` needs the private key in
`TAURI_SIGNING_PRIVATE_KEY` (or `TAURI_SIGNING_PRIVATE_KEY_PATH`) and its password in
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. In a fork, generate your own pair with `npx tauri signer generate` and
put the public key into `plugins.updater` in `src-tauri/tauri.conf.json`, or set
`bundle.createUpdaterArtifacts` to `false`. A build with `--no-bundle` signs nothing.

### Layout

| Folder | |
|---|---|
| `core/` | `kioku-core`: a thin layer over `rslib`. Everything goes through `Store` and returns plain serde types; testable without the interface. Also holds the sync server binary and a few command line tools (`examples/`). |
| `src-tauri/` | The Tauri shell: commands, the `kmedia` protocol that serves card media, audio, the pywal watcher, updates (`update.rs`). |
| `src/` | The interface in Svelte 5: `lib/` (API, theme, keys, state), `components/`, `views/`. |

Notes for working on it:

- `rslib` is a git dependency pinned to the tag `26.09.3`. Anki's inherent `Collection` methods shadow the
  generated service traits, so the service layer is always called with explicit trait syntax
  (`DecksService::deck_tree(col, ..)`).
- Card HTML runs in a sandboxed iframe (`components/CardFrame.svelte`) with its own content security policy.
  Deck scripts may run, but talk to the app only through messages.
- `lib/theme.ts` turns a pywal palette or a built-in scheme into background, text and accent; `app.css`
  mixes every other colour from those three.

### Tests

```sh
cargo test -p kioku-core -p kioku
npm run check
cargo run -p kioku-core --example seed -- /path/to/empty/folder   # a few demo cards
cargo run -p kioku-core --example kana_deck -- /path/to/folder    # hiragana and katakana decks (labels in German)
# against a copy of a real collection (it gets changed):
KIOKU_TEST_COLLECTION=/path/to/folder cargo test -p kioku-core -- --ignored --nocapture
```

Point `KIOKU_DATA_DIR` at a scratch folder while developing, so your real collection stays out of it.

## License

[AGPL-3.0-or-later](LICENSE), like Anki's core. kioku is not affiliated with or endorsed by Anki.

The interface is set in [Space Grotesk](https://github.com/floriankarsten/space-grotesk) and
[Fraunces](https://github.com/undercasetype/Fraunces), both under the SIL Open Font License (`licenses/`).
Icons are from [Lucide](https://lucide.dev) (ISC).
