use super::super::Reach;
use super::super::release::Asset;
use super::super::tests::{packed, scratch, served};
use super::{entries, unpacked, verified};
use std::fs;
use testkit::ScriptedHttp;

#[test]
fn an_archive_is_checked_against_its_line_in_the_checksums() {
    let digest = encoding::sha256::sha256_hex(b"bytes");
    let sums = format!(
        "{}  other.tar.gz\n{}  flow.tar.gz\n",
        "1".repeat(64),
        digest.to_uppercase()
    );
    assert_eq!(verified(b"bytes", "flow.tar.gz", &sums), Ok(()));
    assert!(
        verified(b"other", "flow.tar.gz", &sums)
            .unwrap_err()
            .contains("does not match")
    );
    assert!(
        verified(b"bytes", "gone.tar.gz", &sums)
            .unwrap_err()
            .contains("lists no gone.tar.gz")
    );
    assert_eq!(
        verified(b"bytes", "flow.tar.gz", &format!("{digest} *flow.tar.gz")),
        Ok(())
    );
}

#[test]
fn an_archive_holds_only_plain_files_at_its_root_each_once() {
    assert_eq!(
        entries("plugin.toml\nflow\n").unwrap(),
        ["plugin.toml", "flow"]
    );
    for bad in [
        "../evil",
        "/etc/passwd",
        "bin/flow",
        "./flow",
        ".hidden",
        "flow\nflow",
        "",
        "a b",
    ] {
        assert!(entries(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_link_in_the_archive_is_refused_after_unpacking() {
    let folder = scratch("linked");
    let inside = folder.join("inside");
    fs::create_dir_all(&inside).unwrap();
    std::os::unix::fs::symlink("/etc/hosts", inside.join("flow")).unwrap();
    let archive = folder.join("flow-x.tar.gz");
    let status = std::process::Command::new("tar")
        .args([
            "-czf",
            archive.to_str().unwrap(),
            "-C",
            inside.to_str().unwrap(),
            "flow",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let digest = encoding::sha256::sha256_hex(&fs::read(&archive).unwrap());
    let sums = folder.join("checksums.txt");
    fs::write(&sums, format!("{digest}  flow-x.tar.gz\n")).unwrap();
    let run = served(vec![
        ("https://x/flow-x.tar.gz".to_string(), archive),
        ("https://x/checksums.txt".to_string(), sums),
    ]);
    let http = ScriptedHttp::default();
    let reach = Reach {
        http: &http,
        run: &run,
    };
    let work = folder.join("work");
    fs::create_dir_all(&work).unwrap();
    let asset = |name: &str| Asset {
        name: name.to_string(),
        url: format!("https://x/{name}"),
    };
    let pair = (&asset("flow-x.tar.gz"), &asset("checksums.txt"));
    let refused = unpacked(&reach, pair, &work, &folder.join("into")).unwrap_err();
    assert!(refused.contains("not one of its plain files"), "{refused}");
    let plain = packed(&folder, "plain", &[("plugin.toml", "x")]);
    assert!(plain.exists());
}
