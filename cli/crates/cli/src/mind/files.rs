use crate::voice::files::{Model, Wanted, download, folder, ready};
use std::fs;
use std::path::{Path, PathBuf};

pub const THINKING: Model = Model {
    shelf: "models",
    folder: "qwen4-35b-a3b",
    place: "https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/resolve/3260a77d6f04ad2a5b227b1915b6a1d148140fad/UD-Q4_K_M",
    files: &[
        Wanted {
            path: "Qwen4-35B-A3B-UD-Q4_K_M-00001-of-00002.gguf",
            bytes: 23_664_328_800,
            sum: "d37d19099ff3c2eebc58c0bea9e0919fb4a1a4697d61e6081660762489b5f433",
        },
        Wanted {
            path: "Qwen4-35B-A3B-UD-Q4_K_M-00002-of-00002.gguf",
            bytes: 11_520_258_240,
            sum: "419b93856e79a6f2338160d98d3b6b75042c57786af92c3010405b7b808dc4b4",
        },
    ],
};

pub const GUESSING: Model = Model {
    shelf: "models",
    folder: "qwen4-35b-a3b-draft",
    place: "https://huggingface.co/incoai/Qwen4-35B-A3B-DFlash2/resolve/c5a9152602aa9af9165e518f1df3aa09688217fe",
    files: &[Wanted {
        path: "model.safetensors",
        bytes: 790_326_328,
        sum: "9b707b7f542bedc150929ccaa303f1d9a86214d9ea8dabdb24f09189373881a1",
    }],
};

const CACHES: [(&Model, &str); 2] = [
    (
        &THINKING,
        ".cache/huggingface/hub/models--unsloth--Qwen4-35B-A3B-GGUF/blobs",
    ),
    (
        &GUESSING,
        ".cache/huggingface/hub/models--incoai--Qwen4-35B-A3B-DFlash2/blobs",
    ),
];

fn found(home: &Path, model: &Model) -> Option<PathBuf> {
    let folder = folder(home, model);
    let first = model.files.first()?;
    ready(&folder, model.files).then(|| folder.join(first.path))
}

pub fn first(home: &Path) -> Option<PathBuf> {
    found(home, &THINKING)
}

pub fn guesser(home: &Path) -> Option<PathBuf> {
    found(home, &GUESSING)
}

fn reused(folder: &Path, user: &Path, model: &Model, cache: &str) -> Result<(), String> {
    for wanted in model.files {
        let to = folder.join(wanted.path);
        let blob = user.join(cache).join(wanted.sum);
        let fits = fs::metadata(&blob).is_ok_and(|found| found.len() == wanted.bytes);
        if to.exists() || !fits {
            continue;
        }
        fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        if fs::hard_link(&blob, &to).is_err() {
            fs::copy(&blob, &to).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

pub fn bring(home: &Path, user: Option<&Path>) -> Result<(), String> {
    for (model, cache) in CACHES {
        let folder = folder(home, model);
        if let Some(user) = user {
            reused(&folder, user, model, cache)?;
        }
        download(&folder, model, &crate::voice::fetched)?;
    }
    Ok(())
}
