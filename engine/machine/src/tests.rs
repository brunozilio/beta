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
