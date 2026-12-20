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

const CACHE: &str = ".cache/huggingface/hub/models--unsloth--Qwen4-35B-A3B-GGUF/blobs";

pub fn place(home: &Path) -> PathBuf {
    folder(home, &THINKING)
}

pub fn first(home: &Path) -> Option<PathBuf> {
    let folder = place(home);
    let found = ready(&folder, THINKING.files);
    let first = THINKING.files.first()?;
    found.then(|| folder.join(first.path))
}

fn reused(folder: &Path, user: &Path) -> Result<(), String> {
    for wanted in THINKING.files {
        let to = folder.join(wanted.path);
        let blob = user.join(CACHE).join(wanted.sum);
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
    let folder = place(home);
    if let Some(user) = user {
        reused(&folder, user)?;
    }
    download(&folder, &THINKING, &crate::voice::fetched)
}
