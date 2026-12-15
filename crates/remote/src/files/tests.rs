use super::*;

fn scratch(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("remote-files-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    path
}

#[test]
fn the_key_is_made_once_kept_private_and_read_back() {
    let home = scratch("key");
    let first = key(&home).unwrap();
    assert!(is_key(&first));
    assert_eq!(key(&home).unwrap(), first);
    let mode = fs::metadata(folder(&home).join("key"))
        .unwrap()
        .permissions();
    assert_eq!(
        std::os::unix::fs::PermissionsExt::mode(&mode) & 0o777,
        0o600
    );
}

#[test]
fn a_phone_stays_paired_until_a_new_key_is_made() {
    let home = scratch("paired");
    key(&home).unwrap();
    assert!(!paired(&home));
    pair(&home);
    key(&home).unwrap();
    assert!(paired(&home));
    fs::remove_file(folder(&home).join("key")).unwrap();
    key(&home).unwrap();
    assert!(!paired(&home));
}

#[test]
fn keys_compare_whole() {
    assert!(same("abc", "abc"));
    assert!(!same("abc", "abd"));
    assert!(!same("abc", "ab"));
}

#[test]
fn ports_and_workspaces_survive_a_restart() {
    let home = scratch("ports");
    let ports = Ports { phone: 1, agent: 2 };
    write_ports(&home, ports).unwrap();
    assert_eq!(read_ports(&home), Some(ports));
    let mut list = Vec::new();
    remember(&home, &mut list, "/a");
    remember(&home, &mut list, "/b");
    remember(&home, &mut list, "/a");
    assert_eq!(workspaces(&home), ["/a", "/b"]);
}

#[test]
fn the_secret_is_made_once_kept_private_and_is_not_the_key_a_phone_gets() {
    let home = scratch("secret");
    let first = secret(&home).unwrap();
    assert_eq!(first.len(), 64);
    assert_eq!(secret(&home).unwrap(), first);
    assert_ne!(key(&home).unwrap(), first[..32]);
    let mode = fs::metadata(folder(&home).join("secret"))
        .unwrap()
        .permissions();
    assert_eq!(
        std::os::unix::fs::PermissionsExt::mode(&mode) & 0o777,
        0o600
    );
    let left: Vec<_> = fs::read_dir(folder(&home)).unwrap().flatten().collect();
    assert_eq!(left.len(), 2);
}

#[test]
fn sessions_that_start_together_all_read_the_same_secret() {
    let home = scratch("secret-race");
    let made: Vec<String> = std::thread::scope(|scope| {
        let all: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| secret(&home).unwrap()))
            .collect();
        all.into_iter().map(|each| each.join().unwrap()).collect()
    });
    assert!(made.iter().all(|each| *each == made[0]), "{made:?}");
}
