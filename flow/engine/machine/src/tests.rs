use super::*;
use crate::testing::Folder;

#[test]
fn a_private_folder_is_created_for_its_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("private");
    let home = Path::new(&folder.text()).join("home");
    private_folder(&home).unwrap();
    let mode = std::fs::metadata(&home).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

#[test]
fn every_folder_made_on_the_way_to_a_private_folder_is_its_owners_only_from_the_start() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("nested");
    let home = Path::new(&folder.text()).join("home");
    private_folder(&home.join("logs")).unwrap();
    for made in [home.join("logs"), home] {
        let mode = std::fs::metadata(&made).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "{}", made.display());
    }
}

#[test]
fn a_private_folder_that_was_open_to_others_is_closed_to_them() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("wide");
    let home = Path::new(&folder.text()).join("home");
    std::fs::create_dir(&home).unwrap();
    std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o755)).unwrap();
    private_folder(&home).unwrap();
    let mode = std::fs::metadata(&home).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}
