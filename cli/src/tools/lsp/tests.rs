use super::Servers;
use super::testing::{Machine, entry};

fn started(servers: &Servers, machine: &Machine) -> Result<(), String> {
    machine.wire.answers("initialize", r#"{"capabilities":{}}"#);
    servers.on(&machine.ctx(), Some("/work/Shop.java"), |_| Ok(()))
}

#[test]
fn a_folder_the_person_did_not_trust_never_starts_a_language_server() {
    let machine = Machine::default();
    let servers = Servers::new(vec![entry("java", ".java")]).trusting(false);
    let error = started(&servers, &machine).unwrap_err();
    assert!(error.contains("not trusted"), "{error}");
    assert!(machine.opened.lock().unwrap().is_empty());
    assert!(machine.wire.methods().is_empty());
    assert_eq!(servers.errors(&machine.ctx(), "/work/Shop.java"), None);
    assert!(machine.wire.methods().is_empty());
}

#[test]
fn a_trusted_folder_starts_the_language_server_it_needs() {
    let machine = Machine::default();
    let servers = Servers::new(vec![entry("java", ".java")]).trusting(true);
    started(&servers, &machine).unwrap();
    assert!(machine.wire.methods().contains(&"initialize".to_string()));
}
