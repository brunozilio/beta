use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use encoding::base64;
use json::Value;

use crate::value::{list, object, set, string, text};

pub const UPLOAD_LIMIT: u64 = 10 * 1024 * 1024;

pub fn saved(root: &Path) -> PathBuf {
    root.join(toolbox::brand::folder()).join("browser")
}

pub fn attach(input: &Value, root: &Path, limit: u64) -> Result<Value, String> {
    let paths: Vec<&str> = list(input, "paths")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    if paths.is_empty() {
        return Err("Give `paths`: one or more absolute paths of files to upload.".to_string());
    }
    let allowed: Vec<PathBuf> = [root.to_path_buf(), saved(root)]
        .iter()
        .filter_map(|folder| folder.canonicalize().ok())
        .collect();
    let mut total = 0;
    let mut files = Vec::new();
    for path in paths {
        let file = shared(Path::new(path), &allowed)?;
        let bytes = fs::read(&file).map_err(|e| format!("Could not read {path}: {e}"))?;
        total += bytes.len() as u64;
        if total > limit {
            return Err(format!(
                "The files add up to more than {} MB; upload fewer or smaller files per call.",
                limit / (1024 * 1024)
            ));
        }
        let name = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        files.push(object(vec![
            ("name", string(&name)),
            ("mimeType", string(mime(&name))),
            ("data", string(base64::encode(&bytes))),
        ]));
    }
    let mut prepared = input.clone();
    set(&mut prepared, "files", Value::Array(files));
    Ok(prepared)
}

fn shared(path: &Path, allowed: &[PathBuf]) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err(format!("{} is not an absolute path.", path.display()));
    }
    let real = path
        .canonicalize()
        .map_err(|_| format!("{} does not exist.", path.display()))?;
    if !real.is_file() {
        return Err(format!("{} is not a file.", path.display()));
    }
    if !allowed.iter().any(|folder| real.starts_with(folder)) {
        return Err(format!(
            "{} is outside the workspace; copy it into the workspace first.",
            path.display()
        ));
    }
    Ok(real)
}

pub fn mime(name: &str) -> &'static str {
    let extension = name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "txt" | "log" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "json" => "application/json",
        "html" | "htm" => "text/html",
        "zip" => "application/zip",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "mp4" => "video/mp4",
        "mp3" => "audio/mpeg",
        _ => "application/octet-stream",
    }
}

pub fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or_default()
}

pub fn keep(root: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let folder = saved(root);
    fs::create_dir_all(&folder).map_err(|e| format!("Could not keep {name}: {e}"))?;
    let mut path = folder.join(name);
    let mut copy = 1;
    while path.exists() {
        copy += 1;
        path = folder.join(format!("{copy}-{name}"));
    }
    fs::write(&path, bytes).map_err(|e| format!("Could not keep {name}: {e}"))?;
    Ok(path)
}

pub fn save_images(mut answer: Value, root: &Path) -> Value {
    let mut notes = Vec::new();
    for part in list(&answer, "content")
        .iter()
        .filter(|part| text(part, "type") == "image")
    {
        let extension = if text(part, "mimeType") == "image/png" {
            "png"
        } else {
            "jpg"
        };
        let name = format!("screenshot-{}.{extension}", stamp());
        let kept = base64::decode(text(part, "data")).and_then(|bytes| keep(root, &name, &bytes));
        notes.push(match kept {
            Ok(path) => format!("Saved to: {}", path.display()),
            Err(error) => format!("Could not save the image: {error}"),
        });
    }
    if notes.is_empty() {
        return answer;
    }
    let mut content = list(&answer, "content").to_vec();
    content.push(object(vec![
        ("type", string("text")),
        ("text", string(notes.join("\n"))),
    ]));
    set(&mut answer, "content", Value::Array(content));
    answer
}

#[cfg(test)]
mod tests;
