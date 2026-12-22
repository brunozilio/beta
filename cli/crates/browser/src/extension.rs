use std::fs;
use std::path::{Path, PathBuf};

use encoding::base64;
use json::Value;

use crate::home::{restrict, write_private};
use crate::zip;

pub const PORT: u16 = 47_475;
const WEB: &str = "web-";

const FILES: [(&str, &str); 13] = [
    ("manifest.json", include_str!("../extension/manifest.json")),
    ("config.js", include_str!("../extension/config.js")),
    (
        "shell/worker.js",
        include_str!("../extension/shell/worker.js"),
    ),
    (
        "shell/bridge.js",
        include_str!("../extension/shell/bridge.js"),
    ),
    (
        "shell/identity.js",
        include_str!("../extension/shell/identity.js"),
    ),
    ("shell/ask.js", include_str!("../extension/shell/ask.js")),
    (
        "shell/offscreen.html",
        include_str!("../extension/shell/offscreen.html"),
    ),
    (
        "shell/offscreen.js",
        include_str!("../extension/shell/offscreen.js"),
    ),
    (
        "shell/sandbox.html",
        include_str!("../extension/shell/sandbox.html"),
    ),
    (
        "shell/sandbox.js",
        include_str!("../extension/shell/sandbox.js"),
    ),
    ("ui/ask.html", include_str!("../extension/ui/ask.html")),
    ("ui/ask.js", include_str!("../extension/ui/ask.js")),
    ("ui/style.css", include_str!("../extension/ui/style.css")),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub folder: PathBuf,
    pub written: usize,
    pub build: String,
}

struct Spot {
    home: String,
    logic: String,
    socket: String,
}

impl Spot {
    fn local(port: u16) -> Spot {
        Spot {
            home: format!("http://127.0.0.1:{port}"),
            logic: format!("http://127.0.0.1:{port}/api/browser/logic.js"),
            socket: format!("ws://127.0.0.1:{port}/api/browser/socket"),
        }
    }

    fn web(origin: &str, path: &str) -> Spot {
        let base = format!("{origin}{path}");
        Spot {
            home: origin.to_string(),
            logic: format!("{base}/logic.js"),
            socket: format!("{}/socket", base.replacen("http", "ws", 1)),
        }
    }
}

pub fn install(folder: &Path, port: u16, key: &[u8]) -> Result<Installed, String> {
    let rendered = rendered(&Spot::local(port), &base64::encode(key));
    let build = fingerprint(&rendered);
    let mut written = 0;
    for (path, text) in rendered {
        let target = folder.join(path);
        let text = text.replace("{{BUILD}}", &build);
        if fs::read_to_string(&target).is_ok_and(|current| current == text) {
            restrict(&target)?;
            continue;
        }
        write_private(&target, text.as_bytes())?;
        written += 1;
    }
    Ok(Installed {
        folder: folder.to_path_buf(),
        written,
        build,
    })
}

pub fn packed(origin: &str, path: &str, key: &[u8]) -> Vec<u8> {
    let build = web_build();
    let folder = format!("{}-extension", sys::brand::name());
    let rendered = rendered(&Spot::web(origin, path), &base64::encode(key)).into_iter();
    let files = rendered.map(|(path, text)| {
        let text = text.replace("{{BUILD}}", &build);
        (format!("{folder}/{path}"), text.into_bytes())
    });
    zip::stored(&files.collect::<Vec<_>>())
}

pub fn from_the_web(build: &str) -> bool {
    build.starts_with(WEB)
}

pub fn web_build() -> String {
    let sources = FILES.map(|(path, source)| (path, source.to_string()));
    format!("{WEB}{}", fingerprint(&sources))
}

fn rendered(spot: &Spot, key: &str) -> Vec<(&'static str, String)> {
    let quoted = |text: &str| Value::String(text.to_string()).to_json();
    FILES
        .iter()
        .map(|(path, source)| {
            let text = source
                .replace("{{NAME}}", &toolbox::brand::title())
                .replace("{{HOME}}", &quoted(&spot.home))
                .replace("{{LOGIC}}", &quoted(&spot.logic))
                .replace("{{SOCKET}}", &quoted(&spot.socket))
                .replace("{{LOGIC_KEY}}", key)
                .replace("{{VERSION}}", env!("CARGO_PKG_VERSION"));
            (*path, text)
        })
        .collect()
}

pub fn fingerprint(files: &[(&str, String)]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for (path, text) in files {
        feed(path.as_bytes());
        feed(&[0]);
        feed(text.as_bytes());
        feed(&[0]);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests;
