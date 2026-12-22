use super::{HAS, asked};
use crate::installer::script;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const NEWER: &str = "v999.0.0";

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("updating-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("bin")).unwrap();
    folder
}

const LINUX: &str = "uname() { case $1 in -s) echo Linux ;; *) echo x86_64 ;; esac; }";
const MAC: &str = "uname() { case $1 in -s) echo Darwin ;; *) echo arm64 ;; esac; }";

fn sh(folder: &Path, text: &str, version: &str) -> Output {
    on(LINUX, folder, text, version)
}

fn on(machine: &str, folder: &Path, text: &str, version: &str) -> Output {
    Command::new("sh")
        .args(["-c", &format!("{machine}\n{text}")])
        .current_dir(folder)
        .env("INSTALL_FROM", format!("file://{}", folder.display()))
        .env("INSTALL_INTO", folder.join("bin"))
        .env("INSTALL_HAS", HAS)
        .env("VERSION", version)
        .output()
        .unwrap()
}

#[test]
fn update_takes_nothing_after_it() {
    assert_eq!(asked(&words("update")), Ok(true));
    assert!(asked(&words("update now")).is_err());
    assert_eq!(asked(&words("cloud update")), Ok(false));
    assert_eq!(asked(&[]), Ok(false));
}

#[test]
fn the_latest_version_is_left_as_it_is() {
    let folder = scratch("latest");
    let ran = sh(&folder, &script(), HAS);
    assert!(ran.status.success());
    assert!(String::from_utf8_lossy(&ran.stdout).contains("already the latest"));
    assert_eq!(fs::read_dir(folder.join("bin")).unwrap().count(), 0);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_newer_version_replaces_the_program_where_it_is() {
    let folder = scratch("newer");
    let name = sys::brand::name();
    let board = folder.join("bin").join(format!("{name}-board"));
    fs::write(folder.join("bin").join(name), "old").unwrap();
    fs::write(&board, "a program of its own, before").unwrap();
    let release = format!(
        r#"set -eu
        built={name}-{NEWER}-x86_64-unknown-linux-musl
        mkdir -p "$built" "download/{NEWER}"
        echo new > "$built/{name}"
        tar -czf "download/{NEWER}/$built.tar.gz" "$built"
        cd "download/{NEWER}"
        if command -v sha256sum >/dev/null; then sha256sum "$built.tar.gz"; else shasum -a 256 "$built.tar.gz"; fi > "$built.tar.gz.sha256""#
    );
    assert!(sh(&folder, &release, NEWER).status.success());
    let local = script().replace("--proto '=https,http'", "--proto '=file'");
    let ran = sh(&folder, &local, NEWER);
    let errors = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert!(ran.status.success(), "{errors}");
    let program = fs::read_to_string(folder.join("bin").join(name)).unwrap();
    assert_eq!(program, "new\n");
    assert!(!board.exists());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_machine_with_no_build_is_told_to_build_it_and_keeps_its_program() {
    let folder = scratch("mac");
    let program = folder.join("bin").join(sys::brand::name());
    fs::write(&program, "old").unwrap();
    let ran = on(MAC, &folder, &script(), NEWER);
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert!(
        !ran.status.success() && said.contains("no build for Darwin arm64"),
        "{said}"
    );
    assert_eq!(fs::read_to_string(program).unwrap(), "old");
    fs::remove_dir_all(folder).unwrap();
}
