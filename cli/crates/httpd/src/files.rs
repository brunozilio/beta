use std::fs::File;
use std::path::{Path, PathBuf};

use super::Responder;

const FOREVER: &str = "public, max-age=31536000, immutable";

pub fn serve(root: &Path, path: &str, responder: &mut Responder) -> Result<(), String> {
    let Some(found) = resolve(root, path).or_else(|| resolve(root, "/index.html")) else {
        return responder.text(404, "not found");
    };
    let mut file =
        File::open(&found).map_err(|e| format!("cannot open {}: {e}", found.display()))?;
    let length = file
        .metadata()
        .map_err(|e| format!("cannot size {}: {e}", found.display()))?
        .len();
    let cache = if path.starts_with("/assets/") {
        FOREVER
    } else {
        "no-cache"
    };
    let headers = [
        ("Content-Type", content_type(&found)),
        ("Cache-Control", cache),
    ];
    responder.pipe(200, &headers, length, &mut file)
}

fn resolve(root: &Path, path: &str) -> Option<PathBuf> {
    let relative = path.trim_start_matches('/');
    let plain = relative
        .split('/')
        .all(|part| !part.is_empty() && !part.starts_with('.') && !part.contains(['\\', '%']));
    if !plain {
        return None;
    }
    let root = root.canonicalize().ok()?;
    let found = root.join(relative).canonicalize().ok()?;
    (found.starts_with(&root) && found.is_file()).then_some(found)
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests;
