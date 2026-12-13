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
mod tests;
