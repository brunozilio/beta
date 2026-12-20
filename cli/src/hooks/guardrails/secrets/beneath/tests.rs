use super::found;
use crate::hooks::guardrails::secrets::protected;
use crate::hooks::guardrails::secrets::reads::Beneath;
use sdk::ports::Files;
use testkit::Memory;

fn disk() -> Memory {
    let disk = Memory::default();
    for path in [
        "/w/src/main.rs",
        "/w/app/.env",
        "/w/deep/a/b/c/key.pem",
        "/w/node_modules/x/.env",
    ] {
        disk.write(path, "x").unwrap();
    }
    disk
}

fn under(folder: &str, hidden: bool) -> Option<String> {
    let beneath = Beneath {
        folder: folder.to_string(),
        hidden,
    };
    found(&disk(), &beneath, &protected).unwrap()
}

#[test]
fn a_protected_file_anywhere_beneath_a_folder_is_found() {
    assert_eq!(under("/w/app", true).as_deref(), Some("/w/app/.env"));
    assert_eq!(under("/w", false).as_deref(), Some("/w/deep/a/b/c/key.pem"));
}

#[test]
fn hidden_entries_count_only_for_programs_that_read_them_and_a_file_is_no_folder() {
    assert!(under("/w/app", false).is_none());
    assert!(under("/w/src", true).is_none());
    assert!(under("/w/src/main.rs", true).is_none());
    assert!(under("/w/node_modules", true).is_some());
}

#[test]
fn a_folder_with_too_many_entries_to_check_is_refused() {
    let disk = Memory::default();
    for at in 0..20_010 {
        disk.write(&format!("/big/{at}.txt"), "").unwrap();
    }
    let beneath = Beneath {
        folder: "/big".to_string(),
        hidden: true,
    };
    let refused = found(&disk, &beneath, &protected).unwrap_err();
    assert!(refused.contains("name narrower folders"));
}
