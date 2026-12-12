use super::*;
use crate::testing::Folder;
use sdk::ports;

#[test]
fn a_machine_offers_every_port() {
    let machine = Machine::new(Vec::new());
    let _: &dyn ports::Files = &machine.files;
    let _: &dyn ports::Shell = &machine.shell;
    let _: &dyn ports::Http = &machine.http;
    let _: &dyn ports::Clock = &machine.clock;
    let _: &dyn ports::Random = &machine.random;
    let _: &dyn ports::Browser = &machine.browser;
    let _: &dyn ports::Callback = &machine.callback;
    let _: &dyn ports::Environment = &machine.env;
}

#[test]
fn a_private_folder_is_created_for_its_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("private");
    let home = Path::new(&folder.text()).join("home");
    private_folder(&home).unwrap();
    let mode = std::fs::metadata(&home).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}
