use super::*;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("browser-home-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_disconnect_is_remembered_until_the_reconnect_and_reconnecting_twice_is_harmless() {
    let folder = temp("pause");
    let home = Home::own(&folder);
    assert!(!home.paused());
    home.pause(true).unwrap();
    assert!(home.paused());
    home.pause(false).unwrap();
    home.pause(false).unwrap();
    assert!(!home.paused());
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_home_is_enabled_only_once_an_extension_was_made_for_it() {
    let folder = temp("enabled");
    let home = Home::lent(&folder);
    let key = home.secret().unwrap();
    assert!(!home.enabled());
    home.put_on_the_web().unwrap();
    assert!(home.enabled());
    assert_eq!(home.kept_secret(), Some(key));
    let _ = fs::remove_dir_all(&folder);
}
