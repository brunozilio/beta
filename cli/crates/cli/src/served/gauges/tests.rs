use super::runtime;

#[test]
fn the_runtime_asked_is_the_one_the_sandbox_uses() {
    let home = std::env::temp_dir().join(format!("meters-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    for (kept, wanted) in [
        ("", "docker"),
        (r#"{"sandbox":"off"}"#, "docker"),
        (r#"{"sandbox":"podman"}"#, "podman"),
        (r#"{"sandbox":{"runtime":"podman"}}"#, "podman"),
        (r#"{"sandbox":{"runtime":"/bin/sh"}}"#, "docker"),
    ] {
        std::fs::write(home.join("config.json"), kept).unwrap();
        assert_eq!(runtime(&home), wanted, "{kept}");
    }
    let _ = std::fs::remove_dir_all(&home);
}
