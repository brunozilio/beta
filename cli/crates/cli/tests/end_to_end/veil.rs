use super::{World, with_app};
use ::commands::handle;

const TOKEN: &str = "ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH";

fn sent(world: &World) -> String {
    let tape = world.tape.lock().unwrap();
    tape.iter()
        .map(|turn| format!("{}\n{:?}", turn.system, turn.messages))
        .collect()
}

#[test]
fn a_token_and_an_email_in_the_message_reach_the_provider_only_as_codes() {
    let world = World::default();
    with_app(&world, 0, true, |app| {
        handle(
            app,
            &format!("use {TOKEN} and mail maria.silva@acme.com.br"),
        )
        .unwrap();
    });
    let sent = sent(&world);
    assert!(
        !sent.contains(TOKEN) && !sent.contains("maria.silva@acme"),
        "{sent}"
    );
    assert!(
        sent.contains("⟦secret:") && sent.contains("⟦pii:"),
        "{sent}"
    );
    assert!(sent.contains("# Hidden values"));
}

#[test]
fn turned_off_the_message_goes_as_it_was() {
    let world = World::default();
    with_app(&world, 0, true, |app| {
        app.session
            .set_section("hide_sensitive", Some(json::Value::Bool(false)))
            .unwrap();
        handle(app, &format!("use {TOKEN}")).unwrap();
    });
    let sent = sent(&world);
    assert!(sent.contains(TOKEN) && !sent.contains("# Hidden values"));
}
