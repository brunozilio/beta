use super::{Guest, Offer, catalogued};
use crate::gateway::Gateway;
use crate::host::open;
use crate::manifest::Manifest;
use crate::peer::Peer;
use crate::written::Written;

use json::Value;
use signing::{Signer, Signing};
use std::io::pipe;
use std::sync::{Arc, Mutex};

struct Echo;

impl Signer for Echo {
    fn scheme(&self) -> &str {
        "echo"
    }

    fn sign(&self, signing: &Signing) -> Result<String, String> {
        if signing.secret.is_empty() {
            return Err("no secret to sign with".to_string());
        }
        Ok(format!(
            "{} {} {}:{} {} {}",
            signing.method,
            signing.url,
            signing.user,
            signing.secret,
            signing.now_ms,
            signing.nonce
        ))
    }
}

#[derive(Default)]
struct Door(Mutex<Vec<String>>);

impl Gateway for Door {
    fn name(&self) -> &str {
        "door"
    }

    fn open(&self, given: &Value) -> Result<Value, String> {
        let agent = given.get("agent").and_then(Value::as_f64).unwrap_or(0.0);
        if agent == 0.0 {
            return Err("give the agent port".to_string());
        }
        self.0.lock().unwrap().push(format!("open {agent}"));
        Ok(json::parse(r#"{"port":47476}"#).unwrap())
    }

    fn close(&self) -> Result<(), String> {
        self.0.lock().unwrap().push("close".to_string());
        Ok(())
    }
}

fn offer() -> Offer {
    Offer {
        signers: vec![Arc::new(Echo)],
        gateways: vec![Arc::new(Door::default())],
        connectors: vec![json::parse(r#"{"name":"tracker","label":"Tracker"}"#).unwrap()],
        watches: vec![json::parse(r#"{"service":"tracker","name":"tracker-new"}"#).unwrap()],
        words: vec![("portuguese".into(), "Tracker\tRastreador\n".into())],
        skills: vec![Written::new("brief", "---\nname: brief\n---\nAsk.")],
        agents: vec![Written::new("planner", "---\nname: planner\n---\nPlan.")],
        ..Offer::default()
    }
}

fn opened() -> (crate::host::Opened, Arc<Peer>) {
    let (host_reads, guest_writes) = pipe().unwrap();
    let (guest_reads, host_writes) = pipe().unwrap();
    let guest = Arc::new(Guest::new(offer()));
    let peer = Peer::start(
        crate::host::guest(),
        Box::new(guest_reads),
        Box::new(guest_writes),
        guest,
    );
    let manifest = Manifest {
        name: "connectors".into(),
        version: "1.0.0".into(),
        description: "Connectors".into(),
        command: "connectors".into(),
        page: None,
    };
    (
        open(manifest, Box::new(host_reads), Box::new(host_writes)).unwrap(),
        peer,
    )
}

#[test]
fn a_plugin_declares_its_connectors_watches_texts_skills_agents_and_signatures() {
    let (opened, _peer) = opened();
    assert!(opened.providers.is_empty());
    assert_eq!(opened.connectors, offer().connectors);
    assert_eq!(opened.watches, offer().watches);
    assert_eq!(opened.words, offer().words);
    assert_eq!(opened.skills, offer().skills);
    assert_eq!(opened.agents, offer().agents);
    let schemes: Vec<&str> = opened.signers.iter().map(|each| each.scheme()).collect();
    assert_eq!(schemes, ["echo"]);
}

#[test]
fn a_request_is_signed_by_the_plugin_that_knows_its_scheme() {
    let (opened, _peer) = opened();
    let signing = Signing {
        method: "GET",
        url: "https://api.test/x",
        user: "id",
        secret: "key",
        now_ms: 7,
        nonce: "ab",
    };
    let signer = &opened.signers[0];
    assert_eq!(
        signer.sign(&signing).unwrap(),
        "GET https://api.test/x id:key 7 ab"
    );
    let unsigned = Signing {
        secret: "",
        ..signing
    };
    assert_eq!(
        signer.sign(&unsigned).unwrap_err(),
        "no secret to sign with"
    );
}

#[test]
fn a_gateway_is_opened_and_closed_in_the_plugin_with_what_the_program_gives() {
    let (opened, _peer) = opened();
    let names: Vec<&str> = opened.gateways.iter().map(|each| each.name()).collect();
    assert_eq!(names, ["door"]);
    let door = &opened.gateways[0];
    let given = json::parse(r#"{"agent":5123}"#).unwrap();
    let port = door.open(&given).unwrap();
    assert_eq!(port.get("port").and_then(Value::as_f64), Some(47476.0));
    assert_eq!(door.open(&Value::Null).unwrap_err(), "give the agent port");
    door.close().unwrap();
}

#[test]
fn a_catalog_offers_its_services_watches_and_texts() {
    let catalog = r#"{"connectors":[{"name":"one"}],"watches":[{"name":"alerts"}]}"#;
    let offer = catalogued(catalog, &[("portuguese", "One\tUm\n")]).unwrap();
    assert_eq!(offer.connectors.len(), 1);
    assert_eq!(offer.watches.len(), 1);
    assert_eq!(
        offer.words,
        [("portuguese".to_string(), "One\tUm\n".to_string())]
    );
    assert!(offer.providers.is_empty() && offer.signers.is_empty());
}

#[test]
fn a_catalog_without_its_lists_says_which_one_is_missing() {
    let missing = catalogued(r#"{"connectors":[]}"#, &[]).err();
    assert_eq!(
        missing.as_deref(),
        Some("catalog.json has no `watches` list")
    );
    let broken = catalogued("{", &[]).err().unwrap_or_default();
    assert!(broken.starts_with("catalog.json: "), "{broken}");
}
