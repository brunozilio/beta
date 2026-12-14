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
    assert!(config.contains("PORT = 4321;"));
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

#[test]
fn a_disconnect_is_remembered_until_the_reconnect_and_reconnecting_twice_is_harmless() {
    let home = temp("pause");
    assert!(!marked(&home));
    mark(&home, true).unwrap();
    assert!(marked(&home));
    mark(&home, false).unwrap();
    mark(&home, false).unwrap();
    assert!(!marked(&home));
}
