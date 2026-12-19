use super::start;
use std::io::{Read, Write};

fn folder(script: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "{}-plugin-{}-{}",
        sys::brand::name(),
        std::process::id(),
        script.len()
    ));
    std::fs::create_dir_all(&folder).unwrap();
    let program = folder.join("run");
    std::fs::write(&program, script).unwrap();
    let mut permissions = std::fs::metadata(&program).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o700);
    std::fs::set_permissions(&program, permissions).unwrap();
    folder
}

#[test]
fn a_plugin_speaks_over_its_own_streams_with_no_inherited_environment() {
    let folder = folder("#!/bin/sh\nread line\necho \"$line ${HOME:-none}\"\necho oops >&2\n");
    let mut started = start(&folder, "run").unwrap();
    started.input.write_all(b"hello\n").unwrap();
    let mut answer = String::new();
    started.output.read_to_string(&mut answer).unwrap();
    assert_eq!(answer, "hello none\n");
    let log = std::fs::read_to_string(folder.join("plugin.log")).unwrap();
    assert_eq!(log, "oops\n");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_missing_program_says_to_install_the_plugin_again() {
    let refused = start(&std::env::temp_dir(), "no-such-plugin-program").err();
    assert!(refused.unwrap().contains("install the plugin again"));
}
