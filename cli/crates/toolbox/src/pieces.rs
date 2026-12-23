use markup::sound;

pub const TOOL: &str = "TaskResult";
pub const FOLDER: &str = "results";
pub const IMAGE: &str = "image";
pub const VIDEO: &str = "video";
pub const DOCUMENT: &str = "document";
pub const CODE: &str = "code";
pub const MADE: [&str; 3] = [IMAGE, VIDEO, DOCUMENT];
pub const FILES: usize = 10;
pub const NAME: usize = 60;
pub const CAPTION: usize = 2_200;
pub const LONGEST: usize = 90;

const DRAWN: usize = 3 * 1024 * 1024;
const PICTURE: usize = 5 * 1024 * 1024;
const FILM: usize = 25 * 1024 * 1024;
const TYPES: [(&str, &str); 9] = [
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("mp4", "video/mp4"),
    ("webm", "video/webm"),
    ("html", "text/html"),
    ("md", "text/markdown"),
];
const RUNS: [&str; 6] = [
    "<script",
    "<foreignobject",
    "<iframe",
    "<object",
    "<embed",
    "javascript:",
];
const TIMED: [&str; 2] = ["<animate", "<set"];

pub fn made(kind: &str) -> Option<&'static str> {
    MADE.into_iter().find(|each| *each == kind)
}

pub fn ending(path: &str) -> Option<&'static str> {
    let (_, ending) = path.rsplit_once('.')?;
    let ending = ending.to_ascii_lowercase();
    TYPES
        .iter()
        .find(|(name, _)| *name == ending)
        .map(|(name, _)| *name)
}

pub fn media(ending: &str) -> &'static str {
    let found = TYPES.iter().find(|(name, _)| *name == ending);
    found.map_or("application/octet-stream", |(_, media)| *media)
}

pub fn takes(kind: &str) -> &'static [&'static str] {
    match kind {
        IMAGE => &["svg", "png", "jpg", "jpeg", "webp"],
        VIDEO => &["svg", "mp4", "webm"],
        DOCUMENT => &["html", "md"],
        _ => &[],
    }
}

pub fn drawn(ending: &str) -> bool {
    matches!(ending, "svg" | "html" | "md")
}

pub fn most(ending: &str) -> usize {
    match ending {
        "mp4" | "webm" => FILM,
        ending if drawn(ending) => DRAWN,
        _ => PICTURE,
    }
}

fn film(bytes: &[u8]) -> bool {
    bytes.get(4..8) == Some(b"ftyp")
}

fn signed(ending: &str, bytes: &[u8]) -> bool {
    match ending {
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" | "jpeg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "webp" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
        "mp4" => film(bytes),
        "webm" => bytes.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]),
        _ => false,
    }
}

fn reaches(lower: &str) -> bool {
    let quoted = ["href", "src"].iter().any(|name| {
        lower.split(name).skip(1).any(|rest| {
            let value = rest.trim_start().strip_prefix('=').map(str::trim_start);
            let value = value.map(|value| value.trim_start_matches(['"', '\'']));
            value.is_some_and(|value| {
                ["http:", "https:", "//"]
                    .iter()
                    .any(|start| value.starts_with(start))
            })
        })
    });
    let styled = lower.split("url(").skip(1).any(|rest| {
        let value = rest.trim_start().trim_start_matches(['"', '\'']);
        !value.starts_with('#') && !value.starts_with("data:")
    });
    quoted || styled || lower.contains("@import")
}

fn links(lower: &str) -> String {
    let mut whole = String::new();
    let mut rest = lower;
    while let Some(at) = rest.find("<a ") {
        whole.push_str(&rest[..at]);
        rest = &rest[at..];
        rest = &rest[rest.find('>').unwrap_or(rest.len())..];
    }
    whole + rest
}

fn text(ending: &str, bytes: &[u8]) -> Result<(), String> {
    let given = std::str::from_utf8(bytes).map_err(|_| "is not UTF-8 text".to_string())?;
    if given.trim().is_empty() {
        return Err("is empty".to_string());
    }
    if ending == "md" {
        return Ok(());
    }
    let lower = given.to_ascii_lowercase();
    if let Some(found) = RUNS.into_iter().find(|each| lower.contains(each)) {
        return Err(format!(
            "holds {found}, which is never shown; draw it with plain markup and CSS"
        ));
    }
    if reaches(&links(&lower)) {
        return Err(
            "loads something from outside the file, which is blocked; embed it as a data: address"
                .to_string(),
        );
    }
    match ending {
        "svg" => sound(given),
        _ => Ok(()),
    }
}

pub fn fits(kind: &str, ending: &str, bytes: &[u8]) -> Result<(), String> {
    if !takes(kind).contains(&ending) {
        return Err(format!(
            "is not a file a {kind} may be; give {}",
            takes(kind).join(", ")
        ));
    }
    if bytes.len() > most(ending) {
        return Err(format!("is over {} MB", most(ending) / 1024 / 1024));
    }
    if !drawn(ending) {
        return match signed(ending, bytes) {
            true => Ok(()),
            false => Err(format!("is not a real {ending} file")),
        };
    }
    text(ending, bytes)?;
    let lower = String::from_utf8_lossy(bytes).to_ascii_lowercase();
    match kind == VIDEO && TIMED.into_iter().any(|each| lower.contains(each)) {
        true => {
            Err("moves with animate or set elements; use CSS keyframes in its style".to_string())
        }
        false => Ok(()),
    }
}

mod markup;

#[cfg(test)]
mod tests;
