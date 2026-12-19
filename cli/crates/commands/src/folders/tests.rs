use super::{checked, existing};
use crate::testing::Machine;
use sdk::ports::Files;

#[test]
fn a_folder_from_home_is_named_by_its_real_path() {
    let machine = Machine::default();
    machine.disk.set_var("HOME", "/home/ana");
    machine.disk.write("/home/ana/service/main.go", "").unwrap();
    let added = checked(&machine.host(), &[], "~/service").unwrap();
    assert_eq!(added, "/home/ana/service");
}

#[test]
fn a_folder_that_is_missing_already_inside_or_unnamed_is_refused_with_what_to_do() {
    let machine = Machine::default();
    machine.disk.write("/work/src/lib.rs", "").unwrap();
    machine.disk.write("/srv/api/main.go", "").unwrap();
    let host = machine.host();
    let missing = checked(&host, &[], "/nowhere").unwrap_err();
    assert!(missing.contains("name a folder that exists"), "{missing}");
    let inside = checked(&host, &[], "src").unwrap_err();
    assert!(
        inside.contains("already inside the workspace /work"),
        "{inside}"
    );
    let empty = checked(&host, &[], "  ").unwrap_err();
    assert!(empty.contains("/add-dir <folder>"), "{empty}");
    let added = ["/srv/api".to_string()];
    let twice = checked(&host, &added, "/srv/api").unwrap_err();
    assert!(twice.contains("already part of the workspace"), "{twice}");
}

#[test]
fn only_the_folders_that_still_exist_come_back() {
    let machine = Machine::default();
    machine.disk.write("/srv/api/main.go", "").unwrap();
    let kept = vec!["/srv/api".to_string(), "/srv/web".to_string()];
    assert_eq!(existing(&machine.disk, kept), ["/srv/api".to_string()]);
}
