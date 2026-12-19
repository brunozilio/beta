use super::{HOOKS, hooked, install, mark, script};
use sdk::ports::Files;
use testkit::Memory;

#[test]
fn the_hook_signs_only_a_commit_the_agent_makes_and_hands_on_to_the_repository_hook() {
    let script = script();
    assert!(script.contains(&format!("[ -n \"${{{}:-}}\" ]", mark())));
    assert!(script.contains(&format!("--trailer '{}'", sys::brand::trailer())));
    assert!(script.contains("exec \"$hooks/$name\" \"$@\""));
    assert!(!script.contains("{mark}") && !script.contains("{trailer}"));
}

#[test]
fn every_hook_is_written_once_and_made_runnable() {
    let disk = Memory::default();
    disk.output(0, "");
    assert_eq!(install(&disk, &disk, "/h").unwrap(), "/h/git-hooks");
    for name in HOOKS {
        assert_eq!(
            disk.read(&format!("/h/git-hooks/{name}")).unwrap(),
            script()
        );
    }
    assert_eq!(disk.commands(), vec!["/bin/chmod 755 ./*"]);
    disk.output(1, "denied");
    assert!(install(&disk, &disk, "/h").unwrap_err().contains("denied"));
}

#[test]
fn the_hooks_folder_is_added_after_the_settings_already_given() {
    let mut variables = vec![("PATH".to_string(), "/bin".to_string())];
    hooked(&mut variables, "/h/git-hooks");
    assert_eq!(&variables[1].0, "GIT_CONFIG_KEY_0");
    assert_eq!(
        variables[3],
        ("GIT_CONFIG_COUNT".to_string(), "1".to_string())
    );
    let mut given = vec![("GIT_CONFIG_COUNT".to_string(), "2".to_string())];
    hooked(&mut given, "/h/git-hooks");
    assert_eq!(
        given[0],
        ("GIT_CONFIG_KEY_2".to_string(), "core.hooksPath".to_string())
    );
    assert_eq!(given[1].1, "/h/git-hooks");
    assert_eq!(given[2].1, "3");
}
