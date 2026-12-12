use super::{install, remove};
use crate::tools::lsp::bundle::testing::{java, manifest, python};
use crate::tools::lsp::bundle::{Bundle, all};
use sdk::ports::Files;
use testkit::Memory;

fn installed(disk: &Memory, bundle: &Bundle, platform: &str) -> Result<String, String> {
    let done = install((disk, disk), bundle, "/home", platform)?;
    Ok(done.entry.to_json())
}

#[test]
fn a_native_server_is_checked_written_extracted_and_named_in_its_entry() {
    let disk = Memory::default();
    disk.write("/home/lsp/ty/1.3.0/ty/ty", "binary").unwrap();
    let entry = installed(&disk, &python(), "darwin-arm64").unwrap();
    assert_eq!(
        entry,
        r#"{"command":"/home/lsp/ty/1.3.0/ty/ty","args":["server"],"extensions":[".py",".pyi"]}"#
    );
    assert_eq!(
        disk.commands(),
        vec!["rm -rf '/home/lsp/ty/1.3.0'", "tar -xzf 'server.tar.gz'"]
    );
    assert!(!disk.exists("/home/lsp/ty/1.3.0/server.tar.gz"));
}

#[test]
fn jdtls_runs_on_java_with_its_launcher_the_platform_configuration_and_a_folder_per_workspace() {
    let disk = Memory::default();
    let plugins = "/home/lsp/jdtls/1.3.0/plugins";
    disk.write(
        &format!("{plugins}/org.eclipse.equinox.launcher.cocoa.macosx.aarch64_1.2.jar"),
        "",
    )
    .unwrap();
    disk.write(
        &format!("{plugins}/org.eclipse.equinox.launcher_1.8.0.v2026.jar"),
        "",
    )
    .unwrap();
    disk.write("/home/lsp/jdtls/1.3.0/config_mac_arm/config.ini", "")
        .unwrap();
    let entry = installed(&disk, &java(), "darwin-arm64").unwrap();
    assert!(entry.starts_with(r#"{"command":"java","args":["-Declipse.application=org.eclipse.jdt.ls.core.id1","-Dosgi.bundles.defaultStartLevel=4""#), "{entry}");
    assert!(entry.contains(r#""-jar","/home/lsp/jdtls/1.3.0/plugins/org.eclipse.equinox.launcher_1.8.0.v2026.jar","-configuration","/home/lsp/jdtls/1.3.0/config_mac_arm","-data","/home/lsp/jdtls/data/{workspace_id}"]"#), "{entry}");
    assert!(entry.ends_with(r#""extensions":[".java"]}"#));
    let error = installed(&disk, &java(), "linux-x64").unwrap_err();
    assert!(error.contains("no configuration for linux-x64"), "{error}");
}

#[test]
fn an_archive_that_does_not_match_its_manifest_is_never_written() {
    let disk = Memory::default();
    let mut tampered = python();
    tampered.manifest = manifest("ty", &"0".repeat(64), "ty/ty");
    let error = installed(&disk, &tampered, "darwin-arm64").unwrap_err();
    assert!(error.contains("nothing was installed"), "{error}");
    assert!(disk.commands().is_empty());
    assert!(!disk.exists("/home/lsp/ty/1.3.0/server.tar.gz"));
}

#[test]
fn a_build_without_the_archive_says_how_to_get_one() {
    let disk = Memory::default();
    let mut empty = python();
    empty.archive = &[];
    let error = installed(&disk, &empty, "darwin-arm64").unwrap_err();
    assert!(error.contains("build it with make compile"), "{error}");
    if !cfg!(feature = "bundled") {
        let error = installed(&disk, &all()[1], "linux-x64").unwrap_err();
        assert!(error.contains("make compile"), "{error}");
    }
}

#[test]
fn a_failed_extraction_says_why_and_leaves_no_archive_behind() {
    let disk = Memory::default();
    disk.output(0, "");
    disk.output(2, "gzip: stdin: not in gzip format");
    let error = installed(&disk, &python(), "darwin-arm64").unwrap_err();
    assert!(error.contains("not in gzip format"), "{error}");
    assert!(!disk.exists("/home/lsp/ty/1.3.0/server.tar.gz"));
}

#[test]
fn a_new_version_replaces_the_older_ones_but_keeps_the_data() {
    let disk = Memory::default();
    disk.write("/home/lsp/ty/1.3.0/ty/ty", "binary").unwrap();
    disk.write("/home/lsp/ty/1.2.0/ty/ty", "old").unwrap();
    disk.write("/home/lsp/ty/data/x/index", "").unwrap();
    installed(&disk, &python(), "darwin-arm64").unwrap();
    let commands = disk.commands();
    assert_eq!(commands.last().unwrap(), "rm -rf '/home/lsp/ty/1.2.0'");
    assert_eq!(commands.len(), 3);
}

#[test]
fn removing_deletes_the_server_folder() {
    let disk = Memory::default();
    remove(&disk, &python(), "/home").unwrap();
    assert_eq!(disk.commands(), vec!["rm -rf '/home/lsp/ty'"]);
    disk.output(1, "rm: permission denied");
    assert!(
        remove(&disk, &python(), "/home")
            .unwrap_err()
            .contains("permission")
    );
}
