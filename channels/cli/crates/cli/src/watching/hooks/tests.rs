use super::*;
use std::sync::Mutex;
use testkit::{Fixed, Memory, NOW_MS};

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn hooked(files: &Memory, signature: &str) {
    let watch = format!(
        r#"{{"name":"deploys","folder":"/work","prompt":"Check the deploy.","trigger":{{"kind":"webhook","token":"{TOKEN}"{signature}}}}}"#
    );
    files.write("/h/watches/deploys.json", &watch).unwrap();
}

fn delivery(token: &str, headers: &[(&str, &str)], body: &str) -> Delivery {
    Delivery {
        watch: "deploys".to_string(),
        token: token.to_string(),
        headers: headers
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect(),
        body: body.to_string(),
    }
}

fn deliver(files: &Memory, launched: &Mutex<Vec<String>>, given: &Delivery) -> Result<(), u16> {
    let launch = |_: &watches::Watch, run: &str| {
        launched.lock().unwrap().push(run.to_string());
        Ok(())
    };
    delivered((files, &Fixed), "/h", &launch, given).map_err(|refused| refused.status)
}

#[test]
fn a_delivery_with_the_token_starts_one_run_holding_its_event() {
    let files = Memory::default();
    hooked(&files, "");
    let launched = Mutex::new(Vec::new());
    let body = r#"{"title":"Deploy failed","env":"prod"}"#;
    let given = delivery(TOKEN, &[("X-Event", "deploy")], body);
    assert_eq!(deliver(&files, &launched, &given), Ok(()));
    let shelf = Shelf {
        files: &files,
        home: "/h",
    };
    let run = shelf.run("deploys", &watches::run_id(NOW_MS, 0)).unwrap();
    assert_eq!(
        (run.title.as_str(), run.source.as_str()),
        ("Deploy failed", "webhooks")
    );
    assert_eq!(
        run.event,
        r#"{"headers":{"x-event":"deploy"},"body":{"title":"Deploy failed","env":"prod"}}"#
    );
    assert_eq!(launched.lock().unwrap().len(), 1);
}

#[test]
fn a_wrong_token_an_unknown_watch_a_bad_signature_or_a_flood_starts_nothing() {
    let files = Memory::default();
    let signature =
        r#","signature":{"header":"X-Hub-Signature-256","secret":"It's a Secret to Everybody"}"#;
    hooked(&files, signature);
    let launched = Mutex::new(Vec::new());
    let wrong = delivery(&TOKEN.replace('0', "1"), &[], "{}");
    assert_eq!(deliver(&files, &launched, &wrong), Err(404));
    let other = Delivery {
        watch: "other".to_string(),
        ..delivery(TOKEN, &[], "{}")
    };
    assert_eq!(deliver(&files, &launched, &other), Err(404));
    let unsigned = delivery(TOKEN, &[], "Hello, World!");
    assert_eq!(deliver(&files, &launched, &unsigned), Err(401));
    let header = (
        "X-Hub-Signature-256",
        "sha256=757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17",
    );
    let signed = delivery(TOKEN, &[header], "Hello, World!");
    for _ in 0..MOST_A_MINUTE {
        assert_eq!(deliver(&files, &launched, &signed), Ok(()));
    }
    assert_eq!(deliver(&files, &launched, &signed), Err(429));
    let huge = delivery(TOKEN, &[header], &"x".repeat(LARGEST_BODY + 1));
    assert_eq!(deliver(&files, &launched, &huge), Err(413));
    assert_eq!(launched.lock().unwrap().len(), MOST_A_MINUTE);
}

#[test]
fn without_a_webhook_watch_the_address_stays_empty() {
    let files = Memory::default();
    let gateways = Gateways::new("/nowhere", Vec::new());
    let mut relay = Relay::default();
    relay.follow(&files, "/h", &gateways);
    let shelf = Shelf {
        files: &files,
        home: "/h",
    };
    assert_eq!(shelf.address(), Address::default());
    hooked(&files, "");
    relay.follow(&files, "/h", &gateways);
    assert!(!shelf.address().problem.is_empty());
    assert!(!relay.open);
}

struct Preparing {
    closed: Mutex<usize>,
}

impl plugin::gateway::Gateway for Preparing {
    fn name(&self) -> &str {
        WEBHOOKS
    }

    fn open(&self, _: &Value) -> Result<Value, String> {
        Err("preparing the tunnel".to_string())
    }

    fn close(&self) -> Result<(), String> {
        *self.closed.lock().unwrap() += 1;
        Ok(())
    }
}

#[test]
fn a_gateway_still_preparing_is_closed_when_no_watch_wants_it() {
    let home = std::env::temp_dir().join(format!("hooks-closing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let ports = remote::files::Ports { phone: 1, agent: 2 };
    remote::files::write_ports(&home, ports).unwrap();
    let home = home.to_string_lossy().to_string();
    let preparing = Arc::new(Preparing {
        closed: Mutex::new(0),
    });
    let gateways = Gateways::new("/nowhere", vec![preparing.clone()]);
    let files = Memory::default();
    let watch = format!(
        r#"{{"name":"deploys","folder":"/work","prompt":"Check.","trigger":{{"kind":"webhook","token":"{TOKEN}"}}}}"#
    );
    files
        .write(&format!("{home}/watches/deploys.json"), &watch)
        .unwrap();
    let mut relay = Relay::default();
    relay.follow(&files, &home, &gateways);
    let shelf = Shelf {
        files: &files,
        home: &home,
    };
    assert_eq!(shelf.address().problem, "preparing the tunnel");
    relay.follow(&Memory::default(), &home, &gateways);
    assert_eq!(*preparing.closed.lock().unwrap(), 1);
    relay.follow(&Memory::default(), &home, &gateways);
    assert_eq!(*preparing.closed.lock().unwrap(), 1);
    let _ = std::fs::remove_dir_all(&home);
}
