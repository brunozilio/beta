use super::Antigravity;
use super::testing::signed_in;
use sdk::Provider;

#[test]
fn a_credential_without_a_project_asks_for_a_new_sign_in() {
    let mut without = signed_in();
    if let Some(auth) = without.auth.as_mut() {
        auth.account_id.clear();
    }
    assert!(
        Antigravity
            .check(&without)
            .is_err_and(|e| e.contains("project"))
    );
}
