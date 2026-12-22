use super::{VERBS, asked, elsewhere};
use crate::installer::script;

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

#[test]
fn cloud_takes_only_the_verbs_it_knows() {
    for verb in VERBS {
        let asked = asked(&words(&format!("cloud {verb}")));
        assert_eq!(asked, Ok(Some(vec![verb.to_string()])));
    }
    let now = asked(&words("cloud update --now"));
    assert_eq!(now, Ok(Some(words("update --now"))));
    assert!(asked(&words("cloud stop --now")).is_err());
    assert!(asked(&words("cloud")).is_err());
    assert!(asked(&words("cloud destroy")).is_err());
    assert_eq!(asked(&words("-p cloud")), Ok(None));
}

#[test]
fn the_installer_it_runs_is_filled_in_and_knows_every_verb() {
    let script = script();
    assert!(!script.contains("@name@") && !script.contains("@repository@"));
    assert!(script.contains(concat!("own=\"v", env!("CARGO_PKG_VERSION"), "\"")));
    for verb in VERBS {
        let known = script.lines().any(|line| {
            let line = line.trim();
            line.starts_with(&format!("{verb})")) || line.starts_with(&format!("server | {verb})"))
        });
        assert!(known, "{verb}");
    }
}

#[test]
fn a_verb_typed_on_another_copy_goes_to_the_server_s_program_but_an_update_does_not() {
    let folder = std::env::temp_dir().join(format!("cli-cloud-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let at = |name: &str| folder.join(name);
    for name in ["server", "copy", "unit"] {
        std::fs::write(at(name), name).unwrap();
    }
    std::os::unix::fs::symlink(at("server"), at("link")).unwrap();
    let asked = |verb, own: &str, unit: &str| elsewhere(verb, &at(own), (&at("server"), &at(unit)));
    for verb in ["start", "stop", "status", "password", "uninstall"] {
        assert!(asked(verb, "copy", "unit"), "{verb}");
        assert!(!asked(verb, "server", "unit") && !asked(verb, "link", "unit"));
        assert!(!asked(verb, "copy", "none"));
    }
    assert!(!asked("update", "copy", "unit") && !asked("install", "copy", "unit"));
    std::fs::remove_file(at("server")).unwrap();
    assert!(!asked("stop", "copy", "unit"));
    std::fs::remove_dir_all(&folder).unwrap();
}
