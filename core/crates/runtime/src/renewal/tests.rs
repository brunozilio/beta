use super::{Renewals, hidden};
use sdk::{Config, Tokens};
use testkit::{Bench, Lines, Signins};

fn tokens() -> Tokens {
    Tokens {
        access_token: "a-secret".to_string(),
        refresh_token: "r-secret".to_string(),
        ..Tokens::default()
    }
}

#[test]
fn an_error_never_repeats_the_tokens_it_was_about() {
    let why = hidden("r-secret was used and a-secret revoked", &tokens());
    assert_eq!(why, "[hidden] was used and [hidden] revoked");
    let empty = hidden("plain", &Tokens::default());
    assert_eq!(empty, "plain");
}

#[test]
fn a_renewal_is_kept_at_once_and_closes_the_tries() {
    let (bench, signins) = (Bench::default(), Signins::default());
    let config = Config {
        auth: Some(tokens()),
        ..Config::default()
    };
    signins.sign("lines", config.clone());
    bench.reply(200, "fresh");
    let mut renewals = Renewals::default();
    let from = signins.credentials("lines");
    let made = renewals.renew((&Lines, from.as_ref()), &bench.ctx(), &config);
    assert!(made.is_ok_and(|made| made.made && made.unkept.is_none()));
    assert_eq!(signins.get("lines").unwrap().access_token(), "fresh");
    assert!(!renewals.open());
}
