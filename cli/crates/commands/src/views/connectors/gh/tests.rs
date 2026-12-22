use super::{lent, token};
use sdk::ports::Output;
use testkit::{Memory, Rig};

fn ran(status: i32, text: &str) -> Result<String, String> {
    let said = Output {
        status,
        text: text.to_string(),
    };
    token(&Rig::new().shell_says(Ok(said)).shell)
}

#[test]
fn the_token_is_the_one_gh_is_signed_in_with() {
    assert_eq!(ran(0, "gho_1\n"), Ok("gho_1".to_string()));
}

#[test]
fn without_a_sign_in_gh_is_named_and_nothing_it_said_is_taken_for_a_token() {
    for (status, text) in [(1, "no oauth token found"), (0, ""), (0, "two words")] {
        let refused = ran(status, text).unwrap_err();
        assert!(refused.contains("gh auth login"), "{refused}");
    }
}

#[test]
fn a_person_the_server_lends_its_github_to_never_keeps_its_token() {
    let env = Memory::default();
    assert!(lent(true, &env).unwrap_err().contains("My account"));
    assert_eq!(lent(false, &env), Ok(()));
    env.set_var("GH_CONFIG_DIR", "/home/people/ana/gh");
    assert_eq!(lent(true, &env), Ok(()));
}
