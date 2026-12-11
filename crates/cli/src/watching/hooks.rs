use super::scheduler::{Launch, begin, launcher};
use crate::app::gateways::Gateways;
use builtin::watches::{self, Address, Delivered, LARGEST_BODY, Run, Shelf, Trigger};
use json::Value;
use remote::daemon::{Delivery, Events, Refused};
use sdk::ports::{Clock, Files};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use sys::tr;

const WEBHOOKS: &str = "webhooks";
const MOST_A_MINUTE: usize = 5;
const MINUTE_MS: i64 = 60_000;
const NOWHERE: &str = "no webhook answers at this address";

fn refused(status: u16, text: impl Into<String>) -> Refused {
    Refused {
        status,
        text: text.into(),
    }
}

pub fn delivered(
    (files, clock): (&dyn Files, &dyn Clock),
    home: &str,
    launch: Launch,
    delivery: &Delivery,
) -> Result<(), Refused> {
    let shelf = Shelf { files, home };
    let watch = shelf.get(&delivery.watch);
    let watch = watch.map_err(|_| refused(404, NOWHERE))?;
    let Trigger::Webhook(hook) = &watch.trigger else {
        return Err(refused(404, NOWHERE));
    };
    if !watches::same(&hook.token, &delivery.token) {
        return Err(refused(404, NOWHERE));
    }
    if delivery.body.len() > LARGEST_BODY {
        return Err(refused(413, "the body is over 1 MB"));
    }
    let given = Delivered {
        headers: &delivery.headers,
        body: &delivery.body,
    };
    if !watches::signed(hook, &given) {
        return Err(refused(401, "the signature does not match"));
    }
    if watch.paused {
        return Err(refused(503, format!("the watch {} is paused", watch.name)));
    }
    let now = clock.now_ms();
    let runs = shelf.runs(&watch.name);
    let recent = runs.iter().filter(|run| now - run.started_ms < MINUTE_MS);
    let recent = recent.count();
    if recent >= MOST_A_MINUTE {
        return Err(refused(
            429,
            format!("at most {MOST_A_MINUTE} runs start a minute; send it again later"),
        ));
    }
    let run = Run {
        title: watches::heading(&delivery.body),
        source: WEBHOOKS.to_string(),
        event: watches::event(hook, &given),
        ..Run::default()
    };
    begin(&shelf, (&watch, launch), run, (now, recent));
    Ok(())
}

pub fn events(home: &str) -> Events {
    let home = home.to_string();
    let launch = launcher(&home);
    let one_at_a_time = Mutex::new(());
    Arc::new(move |delivery: &Delivery| {
        let _held = one_at_a_time.lock().unwrap_or_else(PoisonError::into_inner);
        let ports = (
            &local::files::Files as &dyn Files,
            &local::clock::Clock as &dyn Clock,
        );
        delivered(ports, &home, &launch, delivery)
    })
}

#[derive(Default)]
pub struct Relay {
    open: bool,
}

fn missing(problem: impl Into<String>) -> Address {
    Address {
        url: String::new(),
        problem: problem.into(),
    }
}

impl Relay {
    pub fn follow(&mut self, files: &dyn Files, home: &str, gateways: &Gateways) {
        let shelf = Shelf { files, home };
        let hooked = |watch: &watches::Watch| matches!(watch.trigger, Trigger::Webhook(_));
        let wanted = shelf
            .all()
            .0
            .iter()
            .any(|watch| !watch.paused && hooked(watch));
        let address = match wanted {
            true => self.opened(home, gateways),
            false => {
                self.closed(gateways);
                Address::default()
            }
        };
        if shelf.address() != address {
            let _ = shelf.keep_address(&address);
        }
    }

    fn opened(&mut self, home: &str, gateways: &Gateways) -> Address {
        let Some(ports) = remote::files::read_ports(Path::new(home)) else {
            return missing(tr!("the daemon is starting"));
        };
        let Some(gateway) = gateways.find(WEBHOOKS) else {
            return missing(tr!(
                "webhooks come in a plugin: install one that opens the webhooks gateway with /plugins install <folder>"
            ));
        };
        let given = Value::Object(vec![(
            "agent".to_string(),
            Value::Number(f64::from(ports.agent)),
        )]);
        self.open = true;
        let answer = match gateway.open(&given) {
            Ok(answer) => answer,
            Err(problem) => return missing(problem),
        };
        let url = answer.get("url").and_then(Value::as_str).unwrap_or("");
        match url.starts_with("https://") {
            true => Address {
                url: url.to_string(),
                problem: String::new(),
            },
            false => missing(tr!("the webhooks plugin gave no https address")),
        }
    }

    fn closed(&mut self, gateways: &Gateways) {
        if !std::mem::take(&mut self.open) {
            return;
        }
        if let Some(gateway) = gateways.find(WEBHOOKS) {
            let _ = gateway.close();
        }
    }
}

#[cfg(test)]
mod tests {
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
        let signature = r#","signature":{"header":"X-Hub-Signature-256","secret":"It's a Secret to Everybody"}"#;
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
}
