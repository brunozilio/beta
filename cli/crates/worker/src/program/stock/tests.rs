use super::Stock;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

const RUNTIME: &str = r#"#!/bin/sh
echo "$*" >> "$0.log"
case "$1 $2" in
  "image inspect") [ -f "$0.has" ] ;;
  "pull --quiet") echo "no such image" >&2; exit 1 ;;
esac
"#;

fn runtime(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("stock-{name}-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("docker");
    fs::write(&file, RUNTIME).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    file
}

#[test]
fn an_image_built_on_the_server_is_refused_without_a_download_until_it_is_here() {
    let runtime = runtime("local");
    let stock = Stock::of(&runtime.to_string_lossy());
    assert_eq!(stock.lacking(), "");
    let refused = stock.takes("localhost/tools:1").unwrap_err();
    assert!(refused.contains("build it here too"), "{refused}");
    let log = fs::read_to_string(runtime.with_extension("log")).unwrap();
    assert!(!log.contains("pull"), "{log}");
    assert_eq!(stock.lacking(), "localhost/tools:1");
    fs::write(runtime.with_extension("has"), "").unwrap();
    assert_eq!(stock.lacking(), "");
    assert!(stock.takes("localhost/tools:1").is_ok());
    fs::remove_dir_all(runtime.parent().unwrap()).unwrap();
}

#[test]
fn an_image_of_a_registry_is_downloaded_and_one_that_cannot_be_is_told() {
    let runtime = runtime("registry");
    let stock = Stock::of(&runtime.to_string_lossy());
    let refused = stock.takes("node:24").unwrap_err();
    assert!(refused.contains("cannot be downloaded") && refused.contains("no such image"));
    assert_eq!(stock.lacking(), "node:24");
    fs::remove_dir_all(runtime.parent().unwrap()).unwrap();
}
