use super::{World, parts};
use crate::Session;
use sdk::ports::Vault;

const NAMED: &str = r#"{"settings":{"listed":{"token_variable":"LISTED_TOKEN"}}}"#;

fn kept(world: &World) -> Option<String> {
    let kept = world.shelf.get("provider:listed").unwrap();
    kept.map(|value| value.to_json())
}

#[test]
fn a_token_from_the_provider_s_variable_connects_it_without_ever_being_saved() {
    let world = World::default();
    world.shelf.configure(NAMED);
    world.disk.set_var("LISTED_TOKEN", "  env-token\n");
    let host = world.host();
    let mut session = Session::open(parts(), &host).unwrap();
    let listed = session.providers();
    assert!(
        listed
            .iter()
            .any(|each| each.info.id == "listed" && each.connected)
    );
    session.set_model("listed:m1").unwrap();
    world.bench.reply(401, "Invalid token");
    world.bench.reply(200, "renewed-token");
    world.bench.reply(200, "{}");
    world.done();
    session.send("hi", None).unwrap();
    let saved = world.shelf.saved();
    assert!(
        !saved.contains("env-token") && !saved.contains("renewed-token"),
        "{saved}"
    );
    assert!(saved.contains("\"providers\":{}"), "{saved}");
    assert_eq!(kept(&world), None);
}

#[test]
fn without_a_variable_named_or_with_an_empty_one_nothing_is_connected() {
    for (config, value, told) in [("{}", "env-token", false), (NAMED, "  ", true)] {
        let world = World::default();
        world.shelf.configure(config);
        world.disk.set_var("LISTED_TOKEN", value);
        let host = world.host();
        let mut session = Session::open(parts(), &host).unwrap();
        assert!(session.providers().iter().all(|each| !each.connected));
        let refused = session.set_model("listed:m1").unwrap_err();
        assert!(refused.contains("connect it first"), "{refused}");
        assert_eq!(refused.contains("or set LISTED_TOKEN"), told, "{refused}");
    }
}

#[test]
fn a_stored_sign_in_wins_over_the_variable_and_disconnecting_drops_both_for_the_session() {
    let world = World::default();
    world.shelf.configure(
        r#"{"settings":{"listed":{"token_variable":"LISTED_TOKEN"}},
        "providers":{"listed":{"auth":{"access_token":"stored","refresh_token":"r"}}}}"#,
    );
    world.disk.set_var("LISTED_TOKEN", "env-token");
    let host = world.host();
    let mut session = Session::open(parts(), &host).unwrap();
    session.set_model("listed:m1").unwrap();
    world.bench.reply(401, "Invalid token");
    world.bench.reply(200, "fresh");
    world.bench.reply(200, "{}");
    world.done();
    session.send("hi", None).unwrap();
    let stored = kept(&world).unwrap_or_default();
    assert!(stored.contains("\"access_token\":\"fresh\""), "{stored}");
    assert!(!world.shelf.saved().contains("env-token"));
    session.disconnect("listed").unwrap();
    let listed = session.providers();
    assert!(listed.iter().all(|each| !each.connected));
    assert!(session.set_model("listed:m1").is_err());
}

#[test]
fn a_key_from_the_provider_s_key_variable_connects_it_and_is_named_when_missing() {
    let world = World::default();
    world
        .shelf
        .configure(r#"{"settings":{"listed":{"key_variable":"LISTED_KEY"}}}"#);
    let host = world.host();
    let mut session = Session::open(parts(), &host).unwrap();
    let refused = session.set_model("listed:m1").unwrap_err();
    assert!(refused.contains("or set LISTED_KEY"), "{refused}");
    world.disk.set_var("LISTED_KEY", "sk-env");
    let mut session = Session::open(parts(), &host).unwrap();
    let listed = session.providers();
    assert!(
        listed
            .iter()
            .any(|each| each.info.id == "listed" && each.connected)
    );
    session.set_model("listed:m1").unwrap();
    assert!(!world.shelf.saved().contains("sk-env"));
    assert_eq!(kept(&world), None);
}

#[test]
fn a_sign_in_lent_whole_renews_in_memory_and_a_broken_one_stops_the_session() {
    let world = World::default();
    let sign_in = r#"{"auth":{"access_token":"old","refresh_token":"ci-refresh"}}"#;
    world
        .disk
        .set_var(&crate::signin::variable("listed"), sign_in);
    let host = world.host();
    let mut session = Session::open(parts(), &host).unwrap();
    session.set_model("listed:m1").unwrap();
    world.bench.reply(401, "Invalid token");
    world.bench.reply(200, "renewed-token");
    world.bench.reply(200, "{}");
    world.done();
    session.send("hi", None).unwrap();
    assert!(!world.shelf.saved().contains("ci-refresh"));
    assert_eq!(kept(&world), None);
    world.disk.set_var(&crate::signin::variable("listed"), "{");
    let refused = Session::open(parts(), &host).err().unwrap_or_default();
    assert!(refused.contains("sign-in listed"), "{refused}");
}
