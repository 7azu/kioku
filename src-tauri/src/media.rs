//! `kmedia://localhost/<file>`: serves files from the collection's media
//! folder to card content.

use std::path::Path;

use percent_encoding::percent_decode_str;
use tauri::http::header;
use tauri::http::Request;
use tauri::http::Response;
use tauri::http::StatusCode;

fn mime(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "m4a" | "aac" => "audio/mp4",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "css" => "text/css",
        "js" | "mjs" => "text/javascript",
        "json" => "application/json",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "html" | "htm" => "text/html",
        _ => "application/octet-stream",
    }
}

/// Parse a single `bytes=a-b` range against a body of `len` bytes.
pub fn parse_range(value: &str, len: u64) -> Option<(u64, u64)> {
    let spec = value.trim().strip_prefix("bytes=")?;
    if spec.contains(',') || len == 0 {
        return None;
    }
    let (start, end) = spec.split_once('-')?;
    let (start, end) = match (start.trim(), end.trim()) {
        ("", "") => return None,
        // suffix form: the last n bytes
        ("", n) => {
            let n: u64 = n.parse().ok()?;
            if n == 0 {
                return None;
            }
            (len.saturating_sub(n), len - 1)
        }
        (a, "") => (a.parse().ok()?, len - 1),
        (a, b) => (a.parse().ok()?, b.parse::<u64>().ok()?.min(len - 1)),
    };
    (start <= end && start < len).then_some((start, end))
}

fn status(code: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(code)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(Vec::new())
        .expect("static response")
}

pub fn respond(media_dir: &Path, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let raw = request.uri().path().trim_start_matches('/');
    let Ok(name) = percent_decode_str(raw).decode_utf8() else {
        return status(StatusCode::BAD_REQUEST);
    };
    let Some(path) = kioku_core::media_path(media_dir, &name) else {
        return status(StatusCode::NOT_FOUND);
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return status(StatusCode::NOT_FOUND);
    };
    let len = bytes.len() as u64;
    let builder = Response::builder()
        .header(header::CONTENT_TYPE, mime(&path))
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");

    let range = request
        .headers()
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok());
    let response = match range {
        None => builder.status(StatusCode::OK).body(bytes),
        Some(value) => match parse_range(value, len) {
            Some((start, end)) => builder
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"))
                .body(bytes[start as usize..=end as usize].to_vec()),
            None => builder
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{len}"))
                .body(Vec::new()),
        },
    };
    response.unwrap_or_else(|_| status(StatusCode::INTERNAL_SERVER_ERROR))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(parse_range("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_range("bytes=500-", 1000), Some((500, 999)));
        assert_eq!(parse_range("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(parse_range("bytes=-5000", 1000), Some((0, 999)));
        assert_eq!(parse_range("bytes=990-2000", 1000), Some((990, 999)));
        assert_eq!(parse_range("bytes=1000-", 1000), None);
        assert_eq!(parse_range("bytes=5-2", 1000), None);
        assert_eq!(parse_range("bytes=0-1,5-6", 1000), None);
        assert_eq!(parse_range("items=0-1", 1000), None);
        assert_eq!(parse_range("bytes=0-", 0), None);
    }

    fn get(dir: &Path, uri: &str, range: Option<&str>) -> Response<Vec<u8>> {
        let mut builder = Request::builder().uri(uri);
        if let Some(range) = range {
            builder = builder.header(header::RANGE, range);
        }
        respond(dir, &builder.body(Vec::new()).unwrap())
    }

    #[test]
    fn serves_files_and_refuses_everything_else() {
        let dir = std::env::temp_dir().join(format!("kioku-media-test-{}", std::process::id()));
        let media = dir.join("media");
        std::fs::create_dir_all(&media).unwrap();
        std::fs::write(media.join("ein bild.png"), b"0123456789").unwrap();
        std::fs::write(dir.join("geheim.txt"), b"secret").unwrap();

        let ok = get(&media, "kmedia://localhost/ein%20bild.png", None);
        assert_eq!(ok.status(), StatusCode::OK);
        assert_eq!(ok.body().as_slice(), b"0123456789");
        assert_eq!(ok.headers()[header::CONTENT_TYPE], "image/png");

        let part = get(&media, "kmedia://localhost/ein%20bild.png", Some("bytes=2-4"));
        assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(part.body().as_slice(), b"234");
        assert_eq!(part.headers()[header::CONTENT_RANGE], "bytes 2-4/10");

        let bad = get(&media, "kmedia://localhost/ein%20bild.png", Some("bytes=50-"));
        assert_eq!(bad.status(), StatusCode::RANGE_NOT_SATISFIABLE);

        for uri in [
            "kmedia://localhost/..%2Fgeheim.txt",
            "kmedia://localhost/%2E%2E/geheim.txt",
            "kmedia://localhost/fehlt.png",
            "kmedia://localhost/",
        ] {
            assert_eq!(get(&media, uri, None).status(), StatusCode::NOT_FOUND, "{uri}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
