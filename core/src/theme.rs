//! Reads the colour scheme pywal writes to `~/.cache/wal/colors.json`. pywal
//! uses that place on every system, so it is not the system's cache folder.

use std::path::Path;
use std::path::PathBuf;

use serde::Deserialize;
use serde::Serialize;

use crate::Error;
use crate::Result;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WalTheme {
    pub background: String,
    pub foreground: String,
    /// `color0` … `color15`.
    pub colors: Vec<String>,
    pub wallpaper: Option<String>,
}

#[derive(Deserialize)]
struct RawWal {
    wallpaper: Option<String>,
    special: RawSpecial,
    colors: std::collections::BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct RawSpecial {
    background: String,
    foreground: String,
}

pub fn colors_path() -> PathBuf {
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| crate::home_dir().join(".cache"));
    cache.join("wal/colors.json")
}

/// The values end up in CSS, so only plain `#rrggbb` is accepted.
fn hex(value: &str) -> Result<String> {
    let v = value.trim();
    let ok = v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit());
    if ok {
        Ok(v.to_ascii_lowercase())
    } else {
        Err(Error::other(format!("not a hex colour: {value:?}")))
    }
}

pub fn parse(json: &str) -> Result<WalTheme> {
    let raw: RawWal = serde_json::from_str(json).map_err(|e| Error::other(e.to_string()))?;
    let mut colors = Vec::with_capacity(16);
    for i in 0..16 {
        let value = raw
            .colors
            .get(&format!("color{i}"))
            .ok_or_else(|| Error::other(format!("color{i} is missing")))?;
        colors.push(hex(value)?);
    }
    Ok(WalTheme {
        background: hex(&raw.special.background)?,
        foreground: hex(&raw.special.foreground)?,
        colors,
        wallpaper: raw.wallpaper.filter(|w| !w.is_empty()),
    })
}

pub fn load(path: &Path) -> Result<WalTheme> {
    parse(&std::fs::read_to_string(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(bg: &str) -> String {
        let colors: Vec<String> = (0..16).map(|i| format!("\"color{i}\": \"#0{i:x}0{i:x}0{i:x}\"")).collect();
        format!(
            r##"{{"wallpaper": "/w.jpg", "alpha": "100",
                "special": {{"background": "{bg}", "foreground": "#F4F4F4", "cursor": "#f4f4f4"}},
                "colors": {{{}}}}}"##,
            colors.join(",")
        )
    }

    #[test]
    fn parses_pywal_file() {
        let theme = parse(&sample("#0D0D0D")).unwrap();
        assert_eq!(theme.background, "#0d0d0d");
        assert_eq!(theme.foreground, "#f4f4f4");
        assert_eq!(theme.colors.len(), 16);
        assert_eq!(theme.colors[10], "#0a0a0a");
        assert_eq!(theme.wallpaper.as_deref(), Some("/w.jpg"));
    }

    #[test]
    fn rejects_values_that_are_not_colours() {
        assert!(parse(&sample("red; } body { display:none")).is_err());
        assert!(parse(&sample("#12345")).is_err());
    }
}
