use encoding::sha256::sha256_hex;
use std::fs;
use std::path::{Path, PathBuf};
use words::tr;

pub const LEAD: &str = "pm_santa";
pub const NAMES: [&str; 3] = [LEAD, "pm_alex", "pf_dora"];
const PLACE: &str = "https://huggingface.co/mlx-community/Kokoro-82M-bf16/resolve/a71e4d38b236d968966a2002c4c895dbd12b1c3c";

pub struct Wanted {
    pub path: &'static str,
    pub bytes: u64,
    pub sum: &'static str,
}

pub const WANTED: [Wanted; 5] = [
    Wanted {
        path: "config.json",
        bytes: 2_351,
        sum: "5abb01e2403b072bf03d04fde160443e209d7a0dad49a423be15196b9b43c17f",
    },
    Wanted {
        path: "voices/pm_santa.safetensors",
        bytes: 522_320,
        sum: "5009747fd93841c0865830be0f577ed50800b41b2122c469dedf51bb8311f78d",
    },
    Wanted {
        path: "voices/pm_alex.safetensors",
        bytes: 522_320,
        sum: "bec864eaeb05cc1a6fa12777ad31faaae1b2ed6d5eb2a6f7370fb9cdc48e3e2f",
    },
    Wanted {
        path: "voices/pf_dora.safetensors",
        bytes: 522_320,
        sum: "9a8d587d60d0e041f593f7e7488943e7a6821f0136961bf0e554572e12c91c77",
    },
    Wanted {
        path: "kokoro-v1_0.safetensors",
        bytes: 327_115_152,
        sum: "4e9ecdf03b8b6cf906070390237feda473dc13327cb8d56a43deaa374c02acd8",
    },
];

pub type Fetch<'a> = &'a dyn Fn(&str, &Path, u64) -> Result<(), String>;

pub fn folder(home: &Path) -> PathBuf {
    home.join("voices").join("kokoro")
}

fn held(folder: &Path, wanted: &Wanted) -> bool {
    fs::metadata(folder.join(wanted.path)).is_ok_and(|found| found.len() == wanted.bytes)
}

pub fn ready(folder: &Path, all: &[Wanted]) -> bool {
    all.iter().all(|wanted| held(folder, wanted))
}

fn brought(folder: &Path, wanted: &Wanted, fetch: Fetch) -> Result<(), String> {
    let to = folder.join(wanted.path);
    let part = to.with_extension("part");
    let failed = |error: std::io::Error| tr!("cannot keep {0}: {1}", to.display(), error);
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    fetch(&format!("{PLACE}/{}", wanted.path), &part, wanted.bytes)?;
    if sha256_hex(&fs::read(&part).map_err(failed)?) != wanted.sum {
        let _ = fs::remove_file(&part);
        return Err(tr!(
            "{} arrived different from what was expected and was thrown away; try again",
            wanted.path
        ));
    }
    fs::rename(&part, &to).map_err(failed)
}

pub fn download(folder: &Path, all: &[Wanted], fetch: Fetch) -> Result<(), String> {
    let missing = all.iter().filter(|wanted| !held(folder, wanted));
    for wanted in missing {
        brought(folder, wanted, fetch)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
