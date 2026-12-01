//! Plays the audio files of cards.
//!
//! `mpv` does it where it is installed: it knows every format a deck might
//! carry. Without it (always on Windows) the files are decoded and played
//! here, which covers MP3, Ogg Vorbis, FLAC, WAV and AAC/M4A.
//! `KIOKU_AUDIO=mpv|builtin` forces one of the two.

use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::process::Child;
use std::process::Command;
use std::process::Stdio;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;
use std::time::Instant;

use rodio::Decoder;
use rodio::DeviceSinkBuilder;
use rodio::MixerDeviceSink;
use rodio::Player;

type Source = Decoder<BufReader<File>>;

/// The output device is closed again this long after the last sound, so a
/// run of cards does not open it anew for each one.
const IDLE: Duration = Duration::from_secs(4);

enum Order {
    Play(Vec<Source>, mpsc::Sender<Result<(), String>>),
    Stop,
}

#[derive(Default)]
pub struct Audio {
    mpv: Arc<Mutex<Option<Child>>>,
    /// Set once mpv turned out not to be installed.
    no_mpv: AtomicBool,
    builtin: Mutex<Option<mpsc::Sender<Order>>>,
}

impl Audio {
    /// Play the files one after another, replacing whatever is playing.
    pub fn play(&self, paths: &[PathBuf]) -> Result<(), String> {
        self.stop();
        if paths.is_empty() {
            return Ok(());
        }
        if self.wants_mpv() {
            match self.play_mpv(paths) {
                Ok(()) => return Ok(()),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                    self.no_mpv.store(true, Ordering::Relaxed);
                }
                Err(err) => return Err(format!("mpv could not be started: {err}")),
            }
        }
        self.play_builtin(paths)
    }

    pub fn stop(&self) {
        stop_mpv(&self.mpv);
        if let Some(tx) = lock(&self.builtin).as_ref() {
            let _ = tx.send(Order::Stop);
        }
    }

    fn wants_mpv(&self) -> bool {
        match std::env::var("KIOKU_AUDIO").as_deref() {
            Ok("mpv") => true,
            Ok("builtin") => false,
            _ => cfg!(unix) && !self.no_mpv.load(Ordering::Relaxed),
        }
    }

    fn play_mpv(&self, paths: &[PathBuf]) -> std::io::Result<()> {
        let child = Command::new("mpv")
            .args([
                "--no-config",
                "--no-video",
                "--no-terminal",
                "--really-quiet",
                "--force-window=no",
                "--audio-display=no",
                "--",
            ])
            .args(paths)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let pid = child.id();
        *lock(&self.mpv) = Some(child);

        // Collect the player once it has finished, so no dead process lingers.
        let slot = Arc::clone(&self.mpv);
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(400));
            let mut slot = lock(&slot);
            match slot.as_mut() {
                // still ours: done yet?
                Some(child) if child.id() == pid => {
                    if !matches!(child.try_wait(), Ok(None)) {
                        *slot = None;
                        break;
                    }
                }
                // stopped or replaced by a newer player
                _ => break,
            }
        });
        Ok(())
    }

    fn play_builtin(&self, paths: &[PathBuf]) -> Result<(), String> {
        let mut sources = Vec::with_capacity(paths.len());
        let mut failed = None;
        for path in paths {
            match decode(path) {
                Ok(source) => sources.push(source),
                Err(err) => failed = Some(err),
            }
        }
        // one unreadable file should not silence the others
        if sources.is_empty() {
            return failed.map_or(Ok(()), Err);
        }
        let (reply, answer) = mpsc::channel();
        let mut builtin = lock(&self.builtin);
        let order = Order::Play(sources, reply);
        let tx = builtin.get_or_insert_with(start);
        if let Err(mpsc::SendError(order)) = tx.send(order) {
            // the thread has gone: start a new one
            let tx = start();
            tx.send(order)
                .map_err(|_| "The audio output could not be started.".to_string())?;
            *builtin = Some(tx);
        }
        drop(builtin);
        answer
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|_| Err("The audio output does not answer.".into()))
    }
}

/// Starts the thread that owns the output device.
fn start() -> mpsc::Sender<Order> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || run(rx));
    tx
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.stop();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn stop_mpv(slot: &Mutex<Option<Child>>) {
    if let Some(mut child) = lock(slot).take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn decode(path: &PathBuf) -> Result<Source, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let file = File::open(path).map_err(|e| format!("{name}: {e}"))?;
    Decoder::try_from(file).map_err(|_| {
        if cfg!(unix) {
            format!("{name}: this audio format needs mpv to be installed.")
        } else {
            format!("{name}: this audio format cannot be played.")
        }
    })
}

/// Owns the output device, which must stay on one thread. It is open only
/// while something plays and for a short while after.
fn run(orders: mpsc::Receiver<Order>) {
    let mut device: Option<MixerDeviceSink> = None;
    let mut player: Option<Player> = None;
    let mut quiet_since: Option<Instant> = None;
    loop {
        let order = if device.is_some() {
            match orders.recv_timeout(Duration::from_millis(250)) {
                Ok(order) => Some(order),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match orders.recv() {
                Ok(order) => Some(order),
                Err(_) => break,
            }
        };
        match order {
            Some(Order::Play(sources, reply)) => {
                player = None;
                if device.is_none() {
                    match DeviceSinkBuilder::open_default_sink() {
                        Ok(mut sink) => {
                            sink.log_on_drop(false);
                            device = Some(sink);
                        }
                        Err(err) => {
                            let _ = reply.send(Err(format!("No audio output: {err}")));
                            continue;
                        }
                    }
                }
                if let Some(device) = &device {
                    let next = Player::connect_new(device.mixer());
                    for source in sources {
                        next.append(source);
                    }
                    player = Some(next);
                }
                quiet_since = None;
                let _ = reply.send(Ok(()));
            }
            Some(Order::Stop) => {
                player = None;
                quiet_since.get_or_insert_with(Instant::now);
            }
            None => {
                if player.as_ref().is_none_or(Player::empty) {
                    let since = *quiet_since.get_or_insert_with(Instant::now);
                    if since.elapsed() >= IDLE {
                        player = None;
                        device = None;
                        quiet_since = None;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One second of a quiet 440 Hz tone as a WAV file; `KIOKU_TEST_VOLUME=0`
    /// makes it silent.
    fn tone(path: &std::path::Path) {
        let rate = 44_100u32;
        let volume: f32 = std::env::var("KIOKU_TEST_VOLUME")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(2000.0);
        let samples: Vec<i16> = (0..rate)
            .map(|i| ((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * volume) as i16)
            .collect();
        let data_len = samples.len() as u32 * 2;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
        bytes.extend_from_slice(&rate.to_le_bytes());
        bytes.extend_from_slice(&(rate * 2).to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for s in samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn decodes_what_it_can_and_names_what_it_cannot() {
        let dir = std::env::temp_dir().join(format!("kioku-audio-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("tone.wav");
        tone(&wav);
        assert!(decode(&wav).is_ok());

        let junk = dir.join("junk.opus");
        std::fs::write(&junk, b"not audio at all").unwrap();
        let err = decode(&junk).err().unwrap();
        assert!(err.starts_with("junk.opus:"), "{err}");
        assert!(decode(&dir.join("missing.mp3")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Needs a sound device, so it only runs when asked for:
    /// `cargo test -p kioku -- --ignored builtin`. Files to play besides the
    /// test tone can be named in `KIOKU_TEST_AUDIO` (separated by `:`).
    #[test]
    #[ignore]
    fn builtin_player_plays_replaces_and_stops() {
        let dir = std::env::temp_dir().join(format!("kioku-audio-play-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("tone.wav");
        tone(&wav);
        let mut files = vec![wav.clone(), wav.clone()];
        if let Ok(extra) = std::env::var("KIOKU_TEST_AUDIO") {
            files.extend(extra.split(':').map(PathBuf::from));
        }

        let audio = Audio::default();
        audio.play_builtin(&files).unwrap();
        std::thread::sleep(Duration::from_millis(600));
        // a second call replaces the first
        audio.play_builtin(&[wav.clone()]).unwrap();
        std::thread::sleep(Duration::from_millis(1600));
        audio.stop();
        // after the idle time the device is closed and opened again on demand
        std::thread::sleep(IDLE + Duration::from_millis(800));
        audio.play_builtin(&[wav]).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        audio.stop();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
