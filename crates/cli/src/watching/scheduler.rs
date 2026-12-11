use super::hooks::Relay;
use super::run;
use crate::app::gateways::Gateways;
use crate::app::workspace::{folders, laid};
use builtin::store::{JsonFiles, JsonVault};
use builtin::tools::connector::{self, Listening, Service, Wire, fetched, listened};
use builtin::watches::{self, Fresh, Listen, Poll, Run, Shelf, Tally, Trigger, Watch};
use json::Value;
use sdk::Signer;
use sdk::ports::{Clock, Environment, Files, Http, Random, Store};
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
        remote::process::session(Path::new(&home), &watch.folder, &[(&variable, &pair)])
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
    for watch in shelf.all().0 {
        let mut tally = shelf.tally(&watch.name);
        if !watches::due(&watch, &tally, now) {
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
    let folders = folders(ports.files, &watch.folder);
    let config = laid(ports.files, &folders, &user).config;
    let services = connector::load(&config, ports.env, &vault(ports, home))?;
    let found = services.into_iter().find(|service| service.name == name);
    found.ok_or_else(|| format!("no connector is named {name}; connect it with /tools"))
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
    if let Err(problem) = launch(watch, &run.id) {
        run.error = problem;
        let _ = shelf.keep_run(&watch.name, &run);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use testkit::{Fixed, Memory, NOW_MS, ScriptedHttp};

    const WATCH: &str = r#"{"name":"datadog-sre","folder":"/work","prompt":"Investigate.","every":15,
        "trigger":{"kind":"poll","service":"datadog","path":"/api/v1/monitor/search","items":"monitors","key":"id","title":"name"}}"#;
    const CONFIG: &str = r#"{"connectors":[{"name":"datadog","url":"https://dd.test","token":"DD_API_KEY","header":"DD-API-KEY"}]}"#;
    const ALERTS: &str = r#"{"monitors":[{"id":1,"name":"API errors"},{"id":2,"name":"Latency"}]}"#;

    fn ports<'a>(files: &'a Memory, http: &'a ScriptedHttp) -> Ports<'a> {
        Ports {
            files,
            http,
            clock: &Fixed,
            random: &Fixed,
            env: files,
            signers: &[],
        }
    }

    #[test]
    fn each_new_alert_starts_one_run_in_the_watch_folder_and_is_not_started_twice() {
        let files = Memory::default();
        files.set_var("DD_API_KEY", "k3y");
        files.write("/h/config.json", CONFIG).unwrap();
        files.write("/h/watches/datadog-sre.json", WATCH).unwrap();
        let http = ScriptedHttp::default();
        http.says(200, ALERTS, &[]);
        let launched = Mutex::new(Vec::new());
        let launch = |watch: &Watch, run: &str| {
            launched
                .lock()
                .unwrap()
                .push(format!("{} {run}", watch.folder));
            Ok(())
        };
        check(&ports(&files, &http), "/h", &launch);
        let first = watches::run_id(NOW_MS, 0);
        assert_eq!(
            *launched.lock().unwrap(),
            [
                format!("/work {first}"),
                format!("/work {}", watches::run_id(NOW_MS, 1))
            ]
        );
        let calls = http.calls.lock().unwrap().clone();
        assert_eq!(calls[0].0, "https://dd.test/api/v1/monitor/search");
        assert!(calls[0].1.contains(&("DD-API-KEY".into(), "k3y".into())));
        let shelf = Shelf {
            files: &files,
            home: "/h",
        };
        let run = shelf.run("datadog-sre", &first).unwrap();
        assert_eq!(
            (run.title.as_str(), run.source.as_str()),
            ("API errors", "datadog")
        );
        assert_eq!(run.event, r#"{"id":1,"name":"API errors"}"#);
        let tally = shelf.tally("datadog-sre");
        assert_eq!((tally.last_ms, tally.seen.len()), (NOW_MS, 2));
        check(&ports(&files, &http), "/h", &launch);
        assert_eq!(launched.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_failed_check_is_kept_for_the_panel_and_a_failed_start_on_its_run() {
        let files = Memory::default();
        files.write("/h/watches/datadog-sre.json", WATCH).unwrap();
        let http = ScriptedHttp::default();
        check(&ports(&files, &http), "/h", &|_: &Watch, _: &str| Ok(()));
        let shelf = Shelf {
            files: &files,
            home: "/h",
        };
        let error = shelf.tally("datadog-sre").error;
        assert_eq!(
            error,
            "no connector is named datadog; connect it with /tools"
        );
        let clock = WATCH.replace(r#""kind":"poll""#, r#""kind":"clock""#);
        files.write("/h/watches/datadog-sre.json", &clock).unwrap();
        files
            .write("/h/watches/datadog-sre/tally.json", "{}")
            .unwrap();
        check(&ports(&files, &http), "/h", &|_: &Watch, _: &str| {
            Err("no such folder".to_string())
        });
        let runs = shelf.runs("datadog-sre");
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].error, "no such folder");
    }

    #[test]
    fn an_mcp_event_watch_starts_from_now_then_runs_once_per_new_event_and_keeps_the_cursor() {
        let files = Memory::default();
        files.set_var("PAGER_TOKEN", "t0k");
        let config = r#"{"connectors":[{"name":"pager","kind":"mcp","url":"https://pager.test/mcp","token":"PAGER_TOKEN"}]}"#;
        files.write("/h/config.json", config).unwrap();
        let watch = r#"{"name":"incidents","folder":"/work","prompt":"Look.","every":5,
            "trigger":{"kind":"event","service":"pager","event":"incident.created","arguments":{"severity":"P1"}}}"#;
        files.write("/h/watches/incidents.json", watch).unwrap();
        let discovered = r#"{"jsonrpc":"2.0","id":1,"result":{"supportedVersions":["2026-07-28"],"capabilities":{"extensions":{"io.modelcontextprotocol/events":{}}}}}"#;
        let http = ScriptedHttp::default();
        http.says(200, discovered, &[]);
        http.says(
            200,
            r#"{"jsonrpc":"2.0","id":2,"result":{"events":[],"cursor":"c0"}}"#,
            &[],
        );
        http.says(200, discovered, &[]);
        http.says(
            200,
            r#"{"jsonrpc":"2.0","id":2,"result":{"events":[{"eventId":"e1","name":"incident.created","data":{"title":"DB down"}}],"cursor":"c1"}}"#,
            &[],
        );
        let launched = Mutex::new(Vec::new());
        let launch = |_: &Watch, run: &str| {
            launched.lock().unwrap().push(run.to_string());
            Ok(())
        };
        let shelf = Shelf {
            files: &files,
            home: "/h",
        };
        check(&ports(&files, &http), "/h", &launch);
        assert!(launched.lock().unwrap().is_empty());
        assert_eq!(shelf.tally("incidents").cursor, "c0");
        files
            .write("/h/watches/incidents/tally.json", r#"{"cursor":"c0"}"#)
            .unwrap();
        check(&ports(&files, &http), "/h", &launch);
        let first = launched.lock().unwrap()[0].clone();
        let run = shelf.run("incidents", &first).unwrap();
        assert_eq!(run.title, "incident.created: DB down");
        assert_eq!(run.source, "pager");
        assert_eq!(shelf.tally("incidents").cursor, "c1");
        let calls = http.calls.lock().unwrap();
        assert!(
            calls[1].2.contains(r#""cursor":null"#) && calls[1].2.contains(r#""severity":"P1""#)
        );
        assert!(calls[3].2.contains(r#""cursor":"c0""#));
        assert!(
            calls[3]
                .1
                .contains(&("Authorization".into(), "Bearer t0k".into()))
        );
    }
}
