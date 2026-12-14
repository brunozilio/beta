use super::expand;
use crate::hooks::guardrails::secrets::lexer::{ANY, GLOB};
use sdk::ports::Files;
use testkit::Memory;

fn disk() -> Memory {
    let disk = Memory::default();
    for path in ["/w/.env", "/w/a.pem", "/w/app/.env.local", "/w/src/main.rs"] {
        disk.write(path, "x").unwrap();
    }
    disk
}

#[test]
fn a_pattern_names_the_files_that_exist_and_fit_it() {
    let disk = disk();
    assert_eq!(expand(&disk, &format!("/w/.en{GLOB}")), ["/w/.env"]);
    assert_eq!(expand(&disk, &format!("/w/{GLOB}.pem")), ["/w/a.pem"]);
    assert_eq!(
        expand(&disk, &format!("/w/{GLOB}/.env{ANY}")),
        ["/w/app/.env.local"]
    );
    assert!(expand(&disk, &format!("/w/.x{GLOB}")).is_empty());
}

#[test]
fn a_glob_at_the_start_of_a_name_skips_hidden_files_and_a_variable_does_not() {
    let disk = disk();
    assert_eq!(expand(&disk, &format!("/w/{GLOB}")).len(), 3);
    assert!(expand(&disk, &format!("/w/{ANY}")).contains(&"/w/.env".to_string()));
}
