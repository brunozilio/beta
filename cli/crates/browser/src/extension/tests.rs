use super::*;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("browser-extension-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn the_extension_is_written_with_the_port_and_key_and_rewritten_only_when_it_changes() {
    let folder = temp("install");
    let first = install(&folder, 4321, b"key").unwrap();
    assert_eq!(first.written, FILES.len());
    let manifest = json::parse(&fs::read_to_string(folder.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(
        manifest
            .get("manifest_version")
            .and_then(json::Value::as_f64),
        Some(3.0)
    );
    assert_eq!(
        manifest.get("name").and_then(json::Value::as_str),
        Some(toolbox::brand::title().as_str())
    );
    let config = fs::read_to_string(folder.join("config.js")).unwrap();
    assert!(config.contains("HOME = \"http://127.0.0.1:4321\";"));
    assert!(config.contains(&format!("LOGIC_KEY = \"{}\";", base64::encode(b"key"))));
    assert!(config.contains(&first.build));
    for (path, _) in FILES {
        let text = fs::read_to_string(folder.join(path)).unwrap();
        assert!(!text.contains("{{"), "{path} keeps a placeholder");
    }
    assert_eq!(install(&folder, 4321, b"key").unwrap().written, 0);
    let moved = install(&folder, 9999, b"key").unwrap();
    assert_eq!(moved.written, 1);
    assert_ne!(moved.build, first.build);
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn every_file_of_the_extension_folder_is_installed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("extension");
    let mut pending = vec![root.clone()];
    let mut found = Vec::new();
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(&folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if let Ok(relative) = path.strip_prefix(&root) {
                found.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let missing: Vec<&String> = found
        .iter()
        .filter(|path| !FILES.iter().any(|(known, _)| known == path))
        .collect();
    assert!(missing.is_empty(), "not installed: {missing:?}");
}

#[cfg(unix)]
#[test]
fn the_key_and_the_extension_that_carries_it_are_readable_by_their_owner_alone() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let folder = temp("private");
    install(&folder, 4321, b"key").unwrap();
    assert_eq!(mode(&folder.join("config.js")), 0o600);
    fs::set_permissions(folder.join("config.js"), fs::Permissions::from_mode(0o644)).unwrap();
    let again = install(&folder, 4321, b"key").unwrap();
    assert_eq!(again.written, 0);
    assert_eq!(mode(&folder.join("config.js")), 0o600);
    let key = folder.join("key");
    fs::write(&key, "old").unwrap();
    fs::set_permissions(&key, fs::Permissions::from_mode(0o644)).unwrap();
    write_private(&key, b"new").unwrap();
    assert_eq!(mode(&key), 0o600);
    assert_eq!(fs::read_to_string(&key).unwrap(), "new");
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn an_extension_for_the_web_reaches_the_site_under_the_path_of_its_person() {
    let packed = packed("https://a.test", "/api/browser/own/tag", b"key");
    let text = String::from_utf8_lossy(&packed);
    assert!(text.contains(r#"HOME = "https://a.test";"#));
    assert!(text.contains(r#"LOGIC = "https://a.test/api/browser/own/tag/logic.js";"#));
    assert!(text.contains(r#"SOCKET = "wss://a.test/api/browser/own/tag/socket";"#));
    assert!(text.contains(&web_build()) && from_the_web(&web_build()));
    assert!(!text.contains("{{"));
}
