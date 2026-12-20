use super::{Local, PORT};
use crate::support::host::{Env, FakeHost};
use sdk::{Config, Provider};

#[test]
fn it_connects_with_nothing_to_type() {
    assert!(Local.check(&Config::default()).is_ok());
}

#[test]
fn the_models_are_listed_from_the_server_on_this_mac() {
    let env = Env::new(Local.settings(), FakeHost::default());
    let call = Local.catalog(&env.ctx(), &Config::default(), "").unwrap();
    let call = call.unwrap_or_else(|| panic!("no catalog call"));
    assert_eq!(call.url, format!("http://127.0.0.1:{PORT}/v1/models"));
    assert!(!call.headers.iter().any(|(name, _)| name == "authorization"));
}
