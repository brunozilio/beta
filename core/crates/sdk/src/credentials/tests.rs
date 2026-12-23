use super::{Credentials, GONE};
use crate::{Config, Tokens};
use std::sync::Mutex;

struct Kept {
    config: Mutex<Option<Config>>,
    full: bool,
}

impl Credentials for Kept {
    fn get(&self) -> Result<Option<Config>, String> {
        Ok(self.config.lock().unwrap().clone())
    }

    fn put(&self, config: &Config) -> Result<(), String> {
        if self.full {
            return Err("the disk is full".to_string());
        }
        *self.config.lock().unwrap() = Some(config.clone());
        Ok(())
    }
}

fn token(access: &str) -> Config {
    Config {
        auth: Some(Tokens {
            access_token: access.to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    }
}

fn kept(config: Option<Config>, full: bool) -> Kept {
    Kept {
        config: Mutex::new(config),
        full,
    }
}

fn never(_: &Config) -> Result<Config, String> {
    Err("asked for a renewal".to_string())
}

#[test]
fn a_sign_in_that_changed_meanwhile_is_taken_as_it_is() {
    let found = kept(Some(token("new")), false).renewed(&token("old"), &never);
    let found = found.unwrap_or_else(|why| panic!("{why}"));
    assert!(found.config == token("new") && !found.made);
}

#[test]
fn a_renewal_refused_because_another_came_first_takes_the_other() {
    let kept = kept(Some(token("old")), false);
    let raced = |_: &Config| {
        kept.put(&token("theirs"))?;
        Err("already used".to_string())
    };
    let found = kept.renewed(&token("old"), &raced);
    assert!(found.is_ok_and(|found| found.config == token("theirs") && !found.made));
    let refused = kept.renewed(&token("theirs"), &never).map(|_| ());
    assert_eq!(refused.unwrap_err(), "asked for a renewal");
}

#[test]
fn a_renewal_that_cannot_be_kept_still_serves_and_says_why() {
    let kept = kept(Some(token("old")), true);
    let found = kept.renewed(&token("old"), &|_| Ok(token("new")));
    let found = found.unwrap_or_else(|why| panic!("{why}"));
    assert!(found.made && found.config == token("new"));
    assert_eq!(found.unkept.as_deref(), Some("the disk is full"));
}

#[test]
fn an_account_disconnected_meanwhile_is_not_renewed() {
    let refused = kept(None, false).renewed(&token("old"), &never).map(|_| ());
    assert_eq!(refused.unwrap_err(), GONE);
}
