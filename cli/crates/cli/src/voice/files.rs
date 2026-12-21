use encoding::sha256::Sha256;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use words::tr;

pub const LEAD: &str = "pm_santa";
pub const NAMES: [&str; 3] = [LEAD, "pm_alex", "pf_dora"];
const PIECE: usize = 8 << 20;

pub struct Wanted {
    pub path: &'static str,
    pub bytes: u64,
    pub sum: &'static str,
}

pub struct Model {
    pub shelf: &'static str,
    pub folder: &'static str,
    pub place: &'static str,
    pub files: &'static [Wanted],
}

pub const SPEAKING: Model = Model {
    shelf: "voices",
    folder: "kokoro",
    place: "https://huggingface.co/mlx-community/Kokoro-82M-bf16/resolve/a71e4d38b236d968966a2002c4c895dbd12b1c3c",
    files: &SPEAKING_FILES,
};

pub const HEARING: Model = Model {
    shelf: "voices",
    folder: "parakeet",
    place: "https://huggingface.co/mlx-community/parakeet-tdt-0.6b-v3/resolve/ed2b7e8c15f9aaa0b5772e2efb986255eaef7e15",
    files: &[
        Wanted {
            path: "config.json",
            bytes: 244_093,
            sum: "f320f1292511f34ec47f513755fe20fd01dbfc09a925d42730e66059a6e1ef4c",
        },
        Wanted {
            path: "model.safetensors",
            bytes: 2_508_288_736,
            sum: "05e01c7f396c298cf7d23f61da7b504adeab698f0aaeafd9c82d198625464592",
        },
    ],
};

const SPEAKING_FILES: [Wanted; 5] = [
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

pub fn folder(home: &Path, model: &Model) -> PathBuf {
    home.join(model.shelf).join(model.folder)
}

fn held(folder: &Path, wanted: &Wanted) -> bool {
    fs::metadata(folder.join(wanted.path)).is_ok_and(|found| found.len() == wanted.bytes)
}

pub fn ready(folder: &Path, all: &[Wanted]) -> bool {
    all.iter().all(|wanted| held(folder, wanted))
}

fn summed(path: &Path) -> Result<String, std::io::Error> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::default();
    let mut piece = vec![0; PIECE];
    loop {
        let read = file.read(&mut piece)?;
        if read == 0 {
            return Ok(hasher.hex());
        }
        hasher.update(&piece[..read]);
    }
}

fn brought(folder: &Path, place: &str, wanted: &Wanted, fetch: Fetch) -> Result<(), String> {
    let to = folder.join(wanted.path);
    let part = to.with_extension("part");
    let failed = |error: std::io::Error| tr!("cannot keep {0}: {1}", to.display(), error);
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    fetch(&format!("{place}/{}", wanted.path), &part, wanted.bytes)?;
    if summed(&part).map_err(failed)? != wanted.sum {
        let _ = fs::remove_file(&part);
        return Err(tr!(
            "{} arrived different from what was expected and was thrown away; try again",
            wanted.path
        ));
    }
    fs::rename(&part, &to).map_err(failed)
}

pub fn download(folder: &Path, model: &Model, fetch: Fetch) -> Result<(), String> {
    let missing = model.files.iter().filter(|wanted| !held(folder, wanted));
    for wanted in missing {
        brought(folder, model.place, wanted, fetch)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
