use super::{Reach, install, origin, ran, update};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use testkit::ScriptedHttp;

pub fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "{}-fetch-{name}-{}",
        sys::brand::name(),
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

pub fn packed(folder: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
    let inside = folder.join(format!("{name}-inside"));
    fs::create_dir_all(&inside).unwrap();
    for (file, text) in files {
        fs::write(inside.join(file), text).unwrap();
    }
    let archive = folder.join(format!("{name}.tar.gz"));
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).collect();
    let status = Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(&inside)
        .args(&names)
        .env("COPYFILE_DISABLE", "1")
        .status()
        .unwrap();
    assert!(status.success());
    archive
}

pub fn served(
    urls: Vec<(String, PathBuf)>,
) -> impl Fn(&str, &[&str], &Path) -> Result<String, String> {
    move |program: &str, args: &[&str], folder: &Path| {
        if program != "curl" {
            return ran(program, args, folder);
        }
        let (url, to) = (args[args.len() - 1], args[args.len() - 2]);
        let found = urls.iter().find(|(known, _)| known == url);
        let (_, from) = found.ok_or_else(|| format!("404 {url}"))?;
        fs::copy(from, to)
            .map(|_| String::new())
            .map_err(|error| error.to_string())
    }
}

const PROGRAM: &str = "#!/bin/sh\nexit 0\n";
const MANIFEST: &str =
    "name = \"flow\"\nversion = \"0.2.0\"\ndescription = \"The flow\"\ncommand = \"flow\"\n";

fn release(tag: &str) -> String {
    let platform = super::release::platform().unwrap();
    let base = format!("https://github.com/o/flow/releases/download/{tag}");
    format!(
        r#"{{"tag_name":"{tag}","assets":[{{"name":"flow-{platform}.tar.gz","browser_download_url":"{base}/flow-{platform}.tar.gz"}},{{"name":"checksums.txt","browser_download_url":"{base}/checksums.txt"}}]}}"#
    )
}

fn published(folder: &Path, tag: &str, sum: Option<&str>) -> Vec<(String, PathBuf)> {
    let platform = super::release::platform().unwrap();
    let name = format!("flow-{platform}");
    let archive = packed(
        folder,
        &name,
        &[("plugin.toml", MANIFEST), ("flow", PROGRAM)],
    );
    let digest = encoding::sha256::sha256_hex(&fs::read(&archive).unwrap());
    let sums = folder.join("checksums.txt");
    fs::write(
        &sums,
        format!("{}  {name}.tar.gz\n", sum.unwrap_or(&digest)),
    )
    .unwrap();
    let base = format!("https://github.com/o/flow/releases/download/{tag}");
    vec![
        (format!("{base}/{name}.tar.gz"), archive),
        (format!("{base}/checksums.txt"), sums),
    ]
}

#[test]
fn a_plugin_is_installed_from_the_release_built_for_this_platform_and_remembers_where_from() {
    let folder = scratch("release");
    let home = folder.join("home");
    let http = ScriptedHttp::default();
    http.says(200, &release("v0.2.0"), &[]);
    let run = served(published(&folder, "v0.2.0", None));
    let reach = Reach {
        http: &http,
        run: &run,
    };
    let manifest = install(&reach, home.to_str().unwrap(), "o/flow").unwrap();
    assert_eq!(
        (manifest.name.as_str(), manifest.version.as_str()),
        ("flow", "0.2.0")
    );
    let installed = home.join("plugins/flow");
    assert_eq!(
        fs::read_to_string(installed.join("plugin.toml")).unwrap(),
        MANIFEST
    );
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(installed.join("flow"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o111, 0o111);
    assert_eq!(
        origin(home.to_str().unwrap(), "flow").unwrap(),
        "o/flow@v0.2.0"
    );
    let left: Vec<_> = fs::read_dir(home.join("plugins"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(left.len(), 1, "{left:?}");
    http.says(200, &release("v0.2.0"), &[]);
    update(&reach, home.to_str().unwrap(), "flow").unwrap();
    let asked = http.calls.lock().unwrap().clone();
    assert!(
        asked[1].0.ends_with("/repos/o/flow/releases/latest"),
        "{asked:?}"
    );
}

#[test]
fn an_archive_that_does_not_match_its_checksum_installs_nothing() {
    let folder = scratch("tampered");
    let home = folder.join("home");
    let http = ScriptedHttp::default();
    http.says(200, &release("v0.2.0"), &[]);
    let run = served(published(&folder, "v0.2.0", Some(&"0".repeat(64))));
    let reach = Reach {
        http: &http,
        run: &run,
    };
    let refused = install(&reach, home.to_str().unwrap(), "o/flow").unwrap_err();
    assert!(refused.contains("does not match its checksum"), "{refused}");
    let left: Vec<_> = fs::read_dir(home.join("plugins"))
        .unwrap()
        .flatten()
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_plugin_installed_from_a_folder_has_nothing_to_update_from() {
    let folder = scratch("folder");
    let installed = folder.join("plugins/flow");
    fs::create_dir_all(&installed).unwrap();
    fs::write(installed.join("plugin.toml"), MANIFEST).unwrap();
    let home = folder.to_str().unwrap();
    assert!(
        origin(home, "flow")
            .unwrap_err()
            .contains("installed from a folder")
    );
    assert!(
        origin(home, "other")
            .unwrap_err()
            .contains("no plugin named other")
    );
}
