use super::{read, write};
use sdk::ports::Vault;
use sdk::{Config, Tokens};
use testkit::Shelf;

#[test]
fn a_provider_secret_is_kept_under_its_own_name_and_removed_when_it_goes() {
    let vault = Shelf::default();
    let config = Config {
        base_url: "https://api".to_string(),
        auth: Some(Tokens {
            access_token: "a".to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    };
    write(&vault, "claude", Some(&config)).unwrap();
    assert!(vault.get("provider:claude").unwrap().is_some());
    let public = Config {
        base_url: "https://api".to_string(),
        ..Config::default()
    };
    assert_eq!(read(&vault, "claude", public.clone()), Ok(config));
    write(&vault, "claude", None).unwrap();
    assert_eq!(vault.get("provider:claude"), Ok(None));
    assert_eq!(read(&vault, "claude", public.clone()), Ok(public));
}
