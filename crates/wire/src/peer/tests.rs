use super::{Answer, Asked, Fault, Handler, Party, Peer};

fn named(name: &str) -> Party {
    Party::new(name, &format!("the channel {name}"), "restart it")
}
use json::Value;
use std::io::pipe;
use std::sync::{Arc, Mutex};

struct Doubler;

impl Handler for Doubler {
    fn handle(&self, peer: &Peer, asked: Asked<'_>) -> Answer {
        match asked.method {
            "double" => {
                let base = peer.call("base", Value::Null, Some(asked.id), &|_, _| {
                    Err(Fault::from("nothing to serve"))
                })?;
                let given = asked.params.as_f64().unwrap_or(0.0);
                Ok(Value::Number(2.0 * given + base.as_f64().unwrap_or(0.0)))
            }
            "fail" => Err(Fault::from("refused on purpose")),
            other => Err(Fault::from(format!("unknown method {other}"))),
        }
    }
}

struct Quiet(Mutex<Vec<String>>);

impl Handler for Quiet {
    fn handle(&self, _peer: &Peer, _asked: Asked<'_>) -> Answer {
        Err(Fault::from("the host takes no requests"))
    }

    fn notified(&self, method: &str, _params: &Value) {
        self.0.lock().unwrap().push(method.to_string());
    }
}

fn pair(guest: Arc<dyn Handler>, host: Arc<dyn Handler>) -> (Arc<Peer>, Arc<Peer>) {
    let (host_reads, guest_writes) = pipe().unwrap();
    let (guest_reads, host_writes) = pipe().unwrap();
    let host_peer = Peer::start(
        named("host"),
        Box::new(host_reads),
        Box::new(host_writes),
        host,
    );
    let guest_peer = Peer::start(
        named("demo"),
        Box::new(guest_reads),
        Box::new(guest_writes),
        guest,
    );
    (host_peer, guest_peer)
}

#[test]
fn a_call_is_answered_after_the_other_side_calls_back_within_it() {
    let quiet = Arc::new(Quiet(Mutex::new(Vec::new())));
    let (host, _guest) = pair(Arc::new(Doubler), quiet);
    let serve = |method: &str, _: &Value| match method {
        "base" => Ok(Value::Number(1.0)),
        _ => Err(Fault::from("unknown")),
    };
    let answer = host.call("double", Value::Number(20.0), None, &serve);
    assert_eq!(answer, Ok(Value::Number(41.0)));
}

#[test]
fn calls_from_many_threads_each_get_their_own_answer() {
    let quiet = Arc::new(Quiet(Mutex::new(Vec::new())));
    let (host, _guest) = pair(Arc::new(Doubler), quiet);
    let threads: Vec<_> = (0..16)
        .map(|each| {
            let host = Arc::clone(&host);
            std::thread::spawn(move || {
                let serve = move |_: &str, _: &Value| Ok(Value::Number(f64::from(each)));
                host.call("double", Value::Number(f64::from(each)), None, &serve)
            })
        })
        .collect();
    for (each, thread) in threads.into_iter().enumerate() {
        assert_eq!(thread.join().unwrap(), Ok(Value::Number(3.0 * each as f64)));
    }
}

#[test]
fn a_refusal_comes_back_as_the_error_of_that_call() {
    let quiet = Arc::new(Quiet(Mutex::new(Vec::new())));
    let (host, _guest) = pair(Arc::new(Doubler), quiet);
    let answer = host.call("fail", Value::Null, None, &|_, _| Ok(Value::Null));
    assert_eq!(answer, Err(Fault::from("refused on purpose")));
}

#[test]
fn a_notification_reaches_the_handler_without_an_answer() {
    let quiet = Arc::new(Quiet(Mutex::new(Vec::new())));
    let (host, guest) = pair(Arc::new(Doubler), quiet.clone());
    guest.notify("event", Value::Null).unwrap();
    let answer = host.call("fail", Value::Null, None, &|_, _| Ok(Value::Null));
    assert!(answer.is_err());
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(*quiet.0.lock().unwrap(), vec!["event".to_string()]);
}

#[test]
fn a_channel_that_ends_fails_every_waiting_call_with_what_to_do() {
    let (host_reads, guest_writes) = pipe().unwrap();
    let (_guest_reads, host_writes) = pipe().unwrap();
    let quiet = Arc::new(Quiet(Mutex::new(Vec::new())));
    let host = Peer::start(
        named("demo"),
        Box::new(host_reads),
        Box::new(host_writes),
        quiet,
    );
    drop(guest_writes);
    let answer = host.call("double", Value::Null, None, &|_, _| Ok(Value::Null));
    let message = answer.unwrap_err().message;
    assert!(message.contains("the channel demo stopped"), "{message}");
}

#[test]
fn a_channel_that_writes_anything_but_json_is_stopped() {
    let (host_reads, mut guest_writes) = pipe().unwrap();
    let (_guest_reads, host_writes) = pipe().unwrap();
    let quiet = Arc::new(Quiet(Mutex::new(Vec::new())));
    let host = Peer::start(
        named("demo"),
        Box::new(host_reads),
        Box::new(host_writes),
        quiet,
    );
    std::io::Write::write_all(&mut guest_writes, b"hello\n").unwrap();
    let answer = host.call("double", Value::Null, None, &|_, _| Ok(Value::Null));
    let message = answer.unwrap_err().message;
    assert!(message.contains("not JSON"), "{message}");
}

#[test]
fn a_request_no_thread_could_be_started_for_is_answered_with_an_error_and_the_peer_goes_on() {
    use std::io::{BufRead, BufReader, Write};
    let (peer_reads, mut written) = pipe().unwrap();
    let (answers, peer_writes) = pipe().unwrap();
    let peer = Peer::start(
        named("demo"),
        Box::new(peer_reads),
        Box::new(peer_writes),
        Arc::new(Doubler),
    );
    super::route::answered(&peer, 7, Err(std::io::Error::other("no threads left")));
    super::route::answered(&peer, 8, Ok(()));
    written
        .write_all(b"{\"id\":9,\"method\":\"fail\",\"params\":null}\n")
        .unwrap();
    let mut lines = BufReader::new(answers).lines();
    let refused = json::parse(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(refused.get("id"), Some(&Value::Number(7.0)));
    let message = refused.get("error").and_then(|error| error.get("message"));
    let message = message.and_then(Value::as_str).unwrap();
    assert!(message.contains("ask again"), "{message}");
    let next = json::parse(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(next.get("id"), Some(&Value::Number(9.0)));
}

#[test]
fn a_request_within_a_call_no_one_is_waiting_for_is_refused_and_the_peer_goes_on() {
    use std::io::{BufRead, BufReader, Write};
    let (peer_reads, mut written) = pipe().unwrap();
    let (answers, peer_writes) = pipe().unwrap();
    let _peer = Peer::start(
        named("demo"),
        Box::new(peer_reads),
        Box::new(peer_writes),
        Arc::new(Doubler),
    );
    written
        .write_all(b"{\"id\":4,\"method\":\"journal.read\",\"params\":null,\"within\":99}\n")
        .unwrap();
    written
        .write_all(
            b"{\"id\":5,\"result\":true}\n\n{\"id\":6,\"method\":\"fail\",\"params\":null}\n",
        )
        .unwrap();
    let mut lines = BufReader::new(answers).lines();
    let refused = json::parse(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(refused.get("id"), Some(&Value::Number(4.0)));
    let message = refused.get("error").and_then(|error| error.get("message"));
    assert!(
        message
            .and_then(Value::as_str)
            .unwrap()
            .contains("no call is waiting")
    );
    let next = json::parse(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(next.get("id"), Some(&Value::Number(6.0)));
}

struct Silent;

impl Handler for Silent {
    fn handle(&self, _peer: &Peer, asked: Asked<'_>) -> Answer {
        if asked.method == "slow" {
            std::thread::sleep(std::time::Duration::from_millis(200));
            return Ok(Value::Null);
        }
        Ok(Value::Number(7.0))
    }
}

#[test]
fn a_call_gives_up_when_its_caller_says_so_and_a_late_answer_is_dropped() {
    let quiet = Arc::new(Quiet(Mutex::new(Vec::new())));
    let (host, _guest) = pair(Arc::new(Silent), quiet);
    let asked = std::sync::atomic::AtomicU32::new(0);
    let give_up = || {
        let times = asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        (times >= 3).then(|| "waited long enough".to_string())
    };
    let serve = |_: &str, _: &Value| Err(Fault::from("nothing"));
    let answer = host.call_until("slow", Value::Null, None, &serve, &give_up);
    assert_eq!(answer, Err(Fault::from("waited long enough")));
    std::thread::sleep(std::time::Duration::from_millis(400));
    let after = host.call("other", Value::Null, None, &serve);
    assert_eq!(after, Ok(Value::Number(7.0)));
}

#[test]
fn a_call_that_is_answered_in_time_never_gives_up() {
    let quiet = Arc::new(Quiet(Mutex::new(Vec::new())));
    let (host, _guest) = pair(Arc::new(Doubler), quiet);
    let serve = |_: &str, _: &Value| Ok(Value::Number(0.0));
    let never = || None;
    let answer = host.call_until("double", Value::Number(4.0), None, &serve, &never);
    assert_eq!(answer, Ok(Value::Number(8.0)));
}
