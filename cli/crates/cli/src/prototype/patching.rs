use std::fs::OpenOptions;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use toolbox::prototype::PATCH;

const NO_FOLLOW: i32 = if cfg!(target_os = "macos") {
    0x100
} else if cfg!(target_arch = "aarch64") {
    0x8000
} else {
    0x20000
};
const NO_WAIT: i32 = if cfg!(target_os = "macos") {
    0x4
} else {
    0x800
};

pub const SCRIPT: &str = r#"set -e
export LC_ALL=C GIT_OPTIONAL_LOCKS=0
copy=$PWD
cd "$TREE"
GIT_DIR=$(git -c safe.directory='*' rev-parse --absolute-git-dir)
own=$(git -c safe.directory='*' rev-parse --path-format=absolute --git-common-dir)/objects
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
mkdir "$D/objects"
export GIT_DIR GIT_OBJECT_DIRECTORY="$D/objects" GIT_ALTERNATE_OBJECT_DIRECTORIES="$own"
quiet() { git -c safe.directory='*' -c core.fsmonitor=false -c core.hooksPath=/dev/null -c core.safecrlf=false -c advice.addEmbeddedRepo=false "$@"; }
taken() {
  cd "$1"
  export GIT_WORK_TREE="$1" GIT_INDEX_FILE="$D/$2"
  quiet read-tree HEAD
  quiet add -A . >/dev/null 2>&1
  quiet write-tree
}
before=$(taken "$TREE" before)
after=$(taken "$copy" after)
cd "$copy"
export GIT_WORK_TREE="$copy"
quiet diff --binary --no-color --no-ext-diff --no-textconv --no-renames --ignore-submodules=all --src-prefix=a/ --dst-prefix=b/ "$before" "$after" -- . ":(exclude,glob)**/$SWITCH/**" > "$OUT"
"#;

pub fn patch(file: &Path) -> Result<Vec<u8>, String> {
    let failed = |error| format!("cannot read what the prototype changed: {error}");
    let mut options = OpenOptions::new();
    let opened = options.read(true).custom_flags(NO_FOLLOW | NO_WAIT);
    let file = opened.open(file).map_err(failed)?;
    if !file.metadata().map_err(failed)?.is_file() {
        return Err("cannot read what the prototype changed: it is not a file".to_string());
    }
    let mut bytes = Vec::new();
    let read = file.take(PATCH + 1).read_to_end(&mut bytes);
    read.map_err(failed)?;
    match bytes.len() as u64 {
        0 => Err("the copy is the same as the project; write the options in it first".to_string()),
        size if size > PATCH => Err(
            "the prototype changes more than 1 MB; keep to the files of the screen and leave out what is generated"
                .to_string(),
        ),
        _ => Ok(bytes),
    }
}

#[cfg(test)]
mod tests;
