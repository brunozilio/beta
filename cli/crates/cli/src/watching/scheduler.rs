use super::hooks::Relay;
use super::run;
use crate::app::gateways::Gateways;
use crate::app::workspace::{folders, laid};
use builtin::project::trust;
use builtin::store::Store;
use builtin::store::{JsonFiles, JsonVault};
use builtin::tools::connector::{self, Listening, Service, Wire, fetched, listened};
use builtin::watches::{self, Fresh, Listen, Poll, Run, Shelf, Tally, Trigger, Watch};
use json::Value;
use sdk::ports::{Clock, Environment, Files, Http, Random};
use signing::Signer;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const TICK: Duration = Duration::from_secs(20);
const MOST_RUNS: usize = 5;
const READY_WAIT: Duration = Duration::from_millis(200);

pub struct Ports<'a> {
    pub files: &'a dyn Files,
    pub http: &'a dyn Http,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
    pub env: &'a dyn Environment,
    pub signers: &'a [Arc<dyn Signer>],
}

pub(super) type Launch<'a> = &'a dyn Fn(&Watch, &str) -> Result<(), String>;

pub(super) fn launcher(home: &str) -> impl Fn(&Watch, &str) -> Result<(), String> + use<> {
    let (home, variable) = (home.to_string(), run());
    move |watch: &Watch, run: &str| {
        let pair = format!("{}/{run}", watch.name);
        let (named, by) = (
            remote::process::by(),
            super::by(&watch.name).value().to_json(),
        );
        let given = [(variable.as_str(), pair.as_str()), (&named, &by)];
        remote::process::session(Path::new(&home), &watch.folder, &given)
    }
}

pub fn start(home: &str, signers: Vec<Arc<dyn Signer>>, gateways: Arc<Gateways>) {
    let home = home.to_string();
    thread::spawn(move || {
        let machine = local::Machine::new(Vec::new());
        let ports = Ports {
            files: &machine.files,
            http: &machine.http,
            clock: &machine.clock,
            random: &machine.random,
            env: &machine.env,
            signers: &signers,
        };
        let launch = launcher(&home);
        while !remote::running(Path::new(&home)) {
            thread::sleep(READY_WAIT);
        }
        let mut relay = Relay::default();
        loop {
            check(&ports, &home, &launch);
            crate::flows::due(&machine.files, &home, machine.clock.now_ms());
            relay.follow(&machine.files, &home, &gateways);
            thread::sleep(TICK);
        }
    });
}

pub fn check(ports: &Ports, home: &str, launch: Launch) {
    let shelf = Shelf {
        files: ports.files,
        home,
    };
    let now = ports.clock.now_ms();
    let offset = crate::flows::offset();
    for watch in shelf.all().0 {
        let mut tally = shelf.tally(&watch.name);
        if !watches::due(&watch, &tally, now, offset) {
            continue;
        }
        tally.last_ms = now;
        let found = match &watch.trigger {
            Trigger::Clock => Ok(vec![Run::default()]),
            Trigger::Poll(poll) => polled(ports, home, (&watch, poll), &mut tally),
            Trigger::Event(listen) => heard(ports, home, (&watch, listen), &mut tally),
            Trigger::Webhook(_) => Ok(Vec::new()),
        };
        tally.error = found.as_ref().err().cloned().unwrap_or_default();
        for (at, run) in found.unwrap_or_default().into_iter().enumerate() {
            begin(&shelf, (&watch, launch), run, (now, at));
        }
        let _ = shelf.keep_tally(&watch.name, &tally);
    }
}

fn found(ports: &Ports, home: &str, watch: &Watch, name: &str) -> Result<Service, String> {
    let store = JsonFiles {
        files: ports.files,
        home: home.to_string(),
    };
    let user = store.config()?.unwrap_or(Value::Null);
    let brought = folders(ports.files, &watch.folder);
    let trusted = trust::trusted(&user, &watch.folder);
    let used = if trusted { brought.as_slice() } else { &[] };
    let config = laid(ports.files, used, &user).config;
    let services = connector::load(&config, ports.env, &vault(ports, home))?;
    let found = services.into_iter().find(|service| service.name == name);
    let left_out = !trusted && trust::brings(ports.files, &brought);
    found.ok_or_else(|| match left_out {
        true => {
            let folder = &watch.folder;
            format!(
                "no connector is named {name}; {folder} is not trusted, so the settings of its repositories were left out: open it once and trust it, or connect {name} with /tools"
            )
        }
        false => format!("no connector is named {name}; connect it with /tools"),
    })
}

fn vault<'a>(ports: &Ports<'a>, home: &str) -> JsonVault<'a> {
    JsonVault {
        files: ports.files,
        home: home.to_string(),
    }
}

fn wire<'a>(ports: &Ports<'a>) -> Wire<'a> {
    Wire {
        http: ports.http,
        clock: ports.clock,
        random: ports.random,
        signers: ports.signers,
    }
}

fn polled(
    ports: &Ports,
    home: &str,
    (watch, poll): (&Watch, &Poll),
    tally: &mut Tally,
) -> Result<Vec<Run>, String> {
    let service = found(ports, home, watch, &poll.service)?;
    let items = watches::items(&fetched(&wire(ports), &service, &poll.path)?, poll)?;
    let Fresh { new, seen } = watches::fresh(&items, poll, &tally.seen, MOST_RUNS);
    tally.seen = seen;
    let found = new.iter().map(|item| Run {
        title: watches::title(item, poll),
        source: poll.service.clone(),
        event: item.to_json(),
        ..Run::default()
    });
    Ok(found.collect())
}

fn heard(
    ports: &Ports,
    home: &str,
    (watch, listen): (&Watch, &Listen),
    tally: &mut Tally,
) -> Result<Vec<Run>, String> {
    let service = found(ports, home, watch, &listen.service)?;
    let arguments = json::parse(&listen.arguments).unwrap_or(Value::Null);
    let listening = Listening {
        name: &listen.event,
        arguments: &arguments,
        cursor: &tally.cursor,
        most: MOST_RUNS,
    };
    let vault = vault(ports, home);
    let heard = listened((&wire(ports), &vault), &service, &listening, listen.push)?;
    tally.cursor = heard.cursor;
    let found = heard.events.iter().map(|event| Run {
        title: watches::headline(event),
        source: listen.service.clone(),
        event: event.to_json(),
        ..Run::default()
    });
    Ok(found.collect())
}

pub(super) fn begin(
    shelf: &Shelf,
    (watch, launch): (&Watch, Launch),
    mut run: Run,
    (now, at): (i64, usize),
) {
    run.id = watches::run_id(now, at);
    run.started_ms = now;
    if shelf.keep_run(&watch.name, &run).is_err() {
        return;
    }
    super::by(&watch.name).note(Path::new(shelf.home), "watch start", &[("run", &run.id)]);
    let started = match watch.workflow.is_empty() {
        true => launch(watch, &run.id),
        false => crate::flows::watched(shelf, watch).and_then(|()| {
            crate::flows::triggered(
                shelf.home,
                (&watch.workflow, &watch.folder),
                &watches::handed(watch, &run),
            )
        }),
    };
    if let Err(problem) = started {
        run.error = problem;
        let _ = shelf.keep_run(&watch.name, &run);
    }
}

#[cfg(test)]
mod tests;
