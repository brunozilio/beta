use super::running::launcher;
use super::scheduler::{Launch, begin};
use crate::app::gateways::Gateways;
use builtin::watches::{self, Address, Delivered, LARGEST_BODY, Run, Shelf, Trigger};
use json::Value;
use remote::daemon::{Delivery, Events, Refused};
use sdk::ports::{Clock, Files};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use words::tr;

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
mod tests;
