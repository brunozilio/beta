use super::{Guest, Offer};
use crate::host::open;
use crate::manifest::Manifest;
use crate::peer::Peer;

use sdk::{Signer, Signing};
use std::io::pipe;
use std::sync::Arc;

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

fn offer() -> Offer {
    Offer {
        signers: vec![Arc::new(Echo)],
        connectors: vec![json::parse(r#"{"name":"tracker","label":"Tracker"}"#).unwrap()],
        watches: vec![json::parse(r#"{"service":"tracker","name":"tracker-new"}"#).unwrap()],
        words: vec![("portuguese".into(), "Tracker\tRastreador\n".into())],
        ..Offer::default()
    }
}

fn opened() -> (crate::host::Opened, Arc<Peer>) {
    let (host_reads, guest_writes) = pipe().unwrap();
    let (guest_reads, host_writes) = pipe().unwrap();
    let guest = Arc::new(Guest::new(offer()));
    let peer = Peer::start(
        "program",
        Box::new(guest_reads),
        Box::new(guest_writes),
        guest,
    );
    let manifest = Manifest {
        name: "connectors".into(),
        version: "1.0.0".into(),
        description: "Connectors".into(),
        command: "connectors".into(),
    };
    (
        open(manifest, Box::new(host_reads), Box::new(host_writes)).unwrap(),
        peer,
    )
}

#[test]
fn a_plugin_declares_its_connectors_watches_texts_and_signatures() {
    let (opened, _peer) = opened();
    assert!(opened.providers.is_empty());
    assert_eq!(opened.connectors, offer().connectors);
    assert_eq!(opened.watches, offer().watches);
    assert_eq!(opened.words, offer().words);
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
