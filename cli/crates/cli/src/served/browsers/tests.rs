use super::named;
use browser::Home;
use std::path::Path;

#[test]
fn a_socket_s_path_names_a_person_s_folder_and_never_another_place() {
    let home = Path::new("/home");
    assert_eq!(named(home, "own"), Some(Home::own(home)));
    let person = "0123456789abcdef0123456789abcdef";
    let folder = home.join("accounts").join(person);
    assert_eq!(named(home, person), Some(Home::lent(&folder)));
    for wrong in ["", "..", "ana", "0123456789ABCDEF0123456789ABCDEF"] {
        assert_eq!(named(home, wrong), None, "{wrong}");
    }
}
