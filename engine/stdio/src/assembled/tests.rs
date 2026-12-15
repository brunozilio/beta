use super::home;

#[test]
fn the_chosen_home_wins_over_the_user_s_folder() {
    let chosen = home(
        Some("/tmp/engine".to_string()),
        Some("/home/me".to_string()),
    );
    assert_eq!(chosen, Ok("/tmp/engine".to_string()));
}

#[test]
fn without_a_chosen_home_it_is_the_brand_s_folder_in_the_user_s() {
    let found = home(None, Some("/home/me".to_string()));
    assert_eq!(found, Ok(format!("/home/me/{}", sys::brand::home())));
}

#[test]
fn without_either_it_says_what_to_set() {
    let refused = home(Some(String::new()), None).unwrap_err();
    assert!(refused.contains("HOME"), "{refused}");
}
