use super::super::config::quoted;
use super::manifest::Archive;
use super::{Bundle, Launch};
use encoding::sha256::sha256_hex;
use json::Value;
use sdk::ports::{Files, Shell};

const WAIT_MS: u64 = 300_000;
const ARCHIVE: &str = "server.tar.gz";
const DATA: &str = "data";
const WORKSPACE: &str = "{workspace_id}";
const LAUNCHER: &str = "org.eclipse.equinox.launcher_";
const JDTLS_FLAGS: [&str; 11] = [
    "-Declipse.application=org.eclipse.jdt.ls.core.id1",
    "-Dosgi.bundles.defaultStartLevel=4",
    "-Declipse.product=org.eclipse.jdt.ls.core.product",
    "-Djdk.xml.maxGeneralEntitySizeLimit=0",
    "-Djdk.xml.totalEntitySizeLimit=0",
    "-Xmx1G",
    "--add-modules=ALL-SYSTEM",
    "--add-opens",
    "java.base/java.util=ALL-UNNAMED",
    "--add-opens",
    "java.base/java.lang=ALL-UNNAMED",
];
const JDTLS_CONFIGS: [(&str, &str); 4] = [
    ("darwin-arm64", "config_mac_arm"),
    ("darwin-x64", "config_mac"),
    ("linux-x64", "config_linux"),
    ("linux-arm64", "config_linux_arm"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Installed {
    pub version: String,
    pub entry: Value,
}

struct Place<'a> {
    files: &'a dyn Files,
    base: String,
    folder: String,
    platform: &'a str,
}

fn run(shell: &dyn Shell, command: &str, folder: &str) -> Result<(), String> {
    let done = shell.run(command, folder, WAIT_MS)?;
    if done.status == 0 {
        return Ok(());
    }
    Err(format!(
        "`{command}` failed with status {} ({}); check the free space and the permissions of {folder}",
        done.status,
        done.text.trim()
    ))
}

fn texts<'a>(words: impl Iterator<Item = &'a str>) -> Value {
    Value::Array(words.map(|word| Value::String(word.to_string())).collect())
}

fn entry(command: &str, args: &[String], extensions: &[&str]) -> Value {
    Value::Object(vec![
        ("command".to_string(), Value::String(command.to_string())),
        ("args".to_string(), texts(args.iter().map(String::as_str))),
        ("extensions".to_string(), texts(extensions.iter().copied())),
    ])
}

fn jdtls(place: &Place) -> Result<(String, Vec<String>), String> {
    let config = JDTLS_CONFIGS
        .iter()
        .find(|(each, _)| *each == place.platform);
    let config = config.map(|(_, config)| format!("{}/{config}", place.folder));
    let ready = |config: &String| place.files.exists(&format!("{config}/config.ini"));
    let config = config.filter(ready).ok_or_else(|| {
        format!(
            "the jdtls archive has no configuration for {}; jdtls runs on darwin-arm64, darwin-x64, linux-x64 and linux-arm64",
            place.platform
        )
    })?;
    let plugins = place.files.list(&format!("{}/plugins", place.folder))?;
    let named = |path: &&String| {
        let name = path.rsplit('/').next().unwrap_or("");
        name.starts_with(LAUNCHER) && name.ends_with(".jar")
    };
    let paths: Vec<String> = plugins.into_iter().map(|each| each.path).collect();
    let launcher = paths.iter().find(named).ok_or_else(|| {
        format!("the jdtls archive holds no plugins/{LAUNCHER}*.jar; replace vendor/lsp/jdtls/any.tar.gz with a full jdtls download")
    })?;
    let mut args: Vec<String> = JDTLS_FLAGS.iter().map(|flag| flag.to_string()).collect();
    let data = format!("{}/{DATA}/{WORKSPACE}", place.base);
    let tail = ["-jar", launcher, "-configuration", &config, "-data", &data];
    args.extend(tail.iter().map(|word| word.to_string()));
    Ok(("java".to_string(), args))
}

fn launch(
    place: &Place,
    bundle: &Bundle,
    archive: &Archive,
) -> Result<(String, Vec<String>), String> {
    let Launch::Program(args) = bundle.launch else {
        return jdtls(place);
    };
    let program = format!("{}/{}", place.folder, archive.program);
    if archive.program.is_empty() || !place.files.exists(&program) {
        return Err(format!(
            "the {} archive holds no {program}; fix `program` in its manifest",
            bundle.label
        ));
    }
    Ok((program, args.iter().map(|arg| arg.to_string()).collect()))
}

fn older(place: &Place, shell: &dyn Shell, home: &str) -> Result<(), String> {
    let listed = place.files.list(&place.base).unwrap_or_default();
    let kept = [place.folder.clone(), format!("{}/{DATA}", place.base)];
    let stale = listed
        .iter()
        .filter(|each| each.folder && !kept.contains(&each.path));
    for each in stale {
        run(shell, &format!("rm -rf {}", quoted(&each.path)), home)?;
    }
    Ok(())
}

fn checked<'a>(bundle: &Bundle, archive: Option<&'a Archive>) -> Result<&'a Archive, String> {
    let archive = archive.ok_or_else(|| {
        format!(
            "this build bundles no {} language server for this platform; it carries them for darwin-arm64, darwin-x64, linux-x64 and linux-arm64",
            bundle.label
        )
    })?;
    if bundle.archive.is_empty() {
        return Err(format!(
            "this build does not carry the {} language server; build it with make compile",
            bundle.label
        ));
    }
    let found = sha256_hex(bundle.archive);
    if found != archive.sha256 {
        return Err(format!(
            "the embedded {} archive has sha256 {found}, but its manifest says {}; nothing was installed; rebuild the program from a clean checkout",
            bundle.label, archive.sha256
        ));
    }
    Ok(archive)
}

pub fn install(
    (files, shell): (&dyn Files, &dyn Shell),
    bundle: &Bundle,
    home: &str,
    platform: &str,
) -> Result<Installed, String> {
    let manifest = bundle.manifest()?;
    let archive = checked(bundle, manifest.archive(platform))?;
    let base = format!("{home}/lsp/{}", manifest.server);
    let folder = format!("{base}/{}", manifest.version);
    let place = Place {
        files,
        base,
        folder,
        platform,
    };
    run(shell, &format!("rm -rf {}", quoted(&place.folder)), home)?;
    let file = format!("{}/{ARCHIVE}", place.folder);
    files.write_bytes(&file, bundle.archive)?;
    let extracted = run(
        shell,
        &format!("tar -xzf {}", quoted(ARCHIVE)),
        &place.folder,
    );
    let removed = files.remove(&file);
    extracted?;
    removed?;
    let (command, args) = launch(&place, bundle, archive)?;
    older(&place, shell, home)?;
    Ok(Installed {
        version: manifest.version,
        entry: entry(&command, &args, bundle.extensions),
    })
}

pub fn remove(shell: &dyn Shell, bundle: &Bundle, home: &str) -> Result<(), String> {
    let manifest = bundle.manifest()?;
    let base = format!("{home}/lsp/{}", manifest.server);
    run(shell, &format!("rm -rf {}", quoted(&base)), home)
}

#[cfg(test)]
mod tests {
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
    fn jdtls_runs_on_java_with_its_launcher_the_platform_configuration_and_a_folder_per_workspace()
    {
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
}
