use crate::callback::Callback;
use sdk::ports::{Arrival, Callback as _, Listening};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;
use std::time::Duration;

const ASKED: &str = "Sign in through <b>evil</b> & co?";

fn sent(port: u16, request: String) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("the listener is up");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("the timeout is set");
        stream
            .write_all(request.as_bytes())
            .expect("the request is sent");
        let mut reply = String::new();
        let _ = stream.read_to_string(&mut reply);
        reply
    })
}

fn posted(port: u16, headers: &str, body: &str) -> String {
    let request = format!(
        "POST /cb HTTP/1.1\r\nHost: localhost:{port}\r\n{headers}Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    sent(port, request).join().expect("the visit ends")
}

fn own(port: u16) -> String {
    format!("Origin: http://localhost:{port}\r\nSec-Fetch-Site: same-origin\r\n")
}

fn token_of(page: &str) -> String {
    let after = page
        .split("name=\"token\" value=\"")
        .nth(1)
        .expect("the page carries a token");
    after.split('"').next().unwrap_or_default().to_string()
}

fn arrived(callback: &Callback) -> (Listening, Arrival, thread::JoinHandle<String>) {
    let listening = callback.listen(0, "/cb").unwrap();
    let request = "GET /cb?login_option=awsidc&state=S1 HTTP/1.1\r\nHost: localhost\r\n\r\n";
    let tab = sent(listening.port, request.to_string());
    let arrival = callback.next(listening.listener, "S1", &[]).unwrap();
    (listening, arrival, tab)
}

#[test]
fn continue_with_the_page_s_token_confirms_and_the_same_tab_is_sent_on() {
    let callback = Callback::new(Duration::from_secs(10));
    let (listening, arrival, tab) = arrived(&callback);
    let port = listening.port;
    thread::scope(|scope| {
        let asking = scope.spawn(|| callback.confirm(arrival.answer, ASKED));
        let page = tab.join().unwrap();
        assert!(page.starts_with("HTTP/1.1 200"), "{page}");
        assert!(page.contains("Sign in through &lt;b&gt;evil&lt;/b&gt; &amp; co?"));
        assert!(!page.contains("<b>") && page.contains("frame-ancestors 'none'"));
        assert!(page.contains("<form method=\"post\" action=\"/cb\">"));
        let token = token_of(&page);
        assert_eq!(token.len(), 32);
        let body = format!("token={token}&choice=continue");
        let clicking = thread::spawn(move || posted(port, &own(port), &body));
        assert_eq!(asking.join().unwrap(), Ok(true));
        callback
            .redirect(arrival.answer, "https://example.com/next")
            .unwrap();
        let reply = clicking.join().unwrap();
        assert!(reply.contains("location: https://example.com/next"));
    });
}

#[test]
fn cancel_refuses_and_the_tab_is_told_why_the_sign_in_ended() {
    let callback = Callback::new(Duration::from_secs(10));
    let (listening, arrival, tab) = arrived(&callback);
    let port = listening.port;
    thread::scope(|scope| {
        let asking = scope.spawn(|| callback.confirm(arrival.answer, ASKED));
        let body = format!("token={}&choice=cancel", token_of(&tab.join().unwrap()));
        let clicking = thread::spawn(move || posted(port, &own(port), &body));
        assert_eq!(asking.join().unwrap(), Ok(false));
        callback
            .finish(arrival.answer, Some("you did not confirm"))
            .unwrap();
        assert!(clicking.join().unwrap().contains("you did not confirm"));
    });
}

#[test]
fn only_a_same_origin_post_with_the_page_s_token_counts_as_continue() {
    let callback = Callback::new(Duration::from_secs(10));
    let (listening, arrival, tab) = arrived(&callback);
    let port = listening.port;
    thread::scope(|scope| {
        let asking = scope.spawn(|| callback.confirm(arrival.answer, ASKED));
        let token = token_of(&tab.join().unwrap());
        let right = format!("token={token}&choice=continue");
        let cross = "Origin: https://evil.example\r\nSec-Fetch-Site: cross-site\r\n";
        let site = format!("Origin: http://localhost:{port}\r\nSec-Fetch-Site: cross-site\r\n");
        let sibling = format!("Origin: http://localhost:{}\r\n", port.wrapping_add(1));
        let got = format!(
            "GET /cb?{right} HTTP/1.1\r\nHost: localhost:{port}\r\nSec-Fetch-Site: same-origin\r\n\r\n"
        );
        let refused = [
            posted(port, &own(port), "choice=continue"),
            posted(
                port,
                &own(port),
                &format!("token={}&choice=continue", "A".repeat(32)),
            ),
            posted(port, cross, &right),
            posted(port, &site, &right),
            posted(port, &sibling, &right),
            sent(port, got).join().unwrap(),
        ];
        for reply in &refused {
            assert!(reply.starts_with("HTTP/1.1 4"), "{reply}");
        }
        assert!(!asking.is_finished());
        let clicking = thread::spawn(move || posted(port, &own(port), &right));
        assert_eq!(asking.join().unwrap(), Ok(true));
        callback.finish(arrival.answer, None).unwrap();
        assert!(clicking.join().unwrap().starts_with("HTTP/1.1 200"));
    });
}

#[test]
fn a_token_is_spent_once_and_no_answer_in_time_refuses() {
    let callback = Callback::new(Duration::from_secs(3));
    let (listening, arrival, tab) = arrived(&callback);
    let port = listening.port;
    thread::scope(|scope| {
        let asking = scope.spawn(|| callback.confirm(arrival.answer, ASKED));
        let token = token_of(&tab.join().unwrap());
        let right = format!("token={token}&choice=continue");
        let body = right.clone();
        let clicking = thread::spawn(move || posted(port, &own(port), &body));
        assert_eq!(asking.join().unwrap(), Ok(true));
        let again = scope.spawn(|| callback.confirm(arrival.answer, ASKED));
        let second = token_of(&clicking.join().unwrap());
        assert_ne!(second, token);
        let replayed = posted(port, &own(port), &right);
        assert!(replayed.starts_with("HTTP/1.1 403"), "{replayed}");
        assert_eq!(again.join().unwrap(), Ok(false));
    });
    assert!(callback.finish(arrival.answer, None).is_err());
    assert!(callback.confirm(arrival.answer, ASKED).is_err());
}

#[test]
fn a_cancelled_sign_in_stops_asking() {
    let callback = Callback::new(Duration::from_secs(10));
    let (_, arrival, tab) = arrived(&callback);
    thread::scope(|scope| {
        let asking = scope.spawn(|| callback.confirm(arrival.answer, ASKED));
        tab.join().unwrap();
        callback.cancel(true);
        assert!(asking.join().unwrap().unwrap_err().contains("cancelled"));
    });
}

#[test]
fn the_page_speaks_the_person_s_language() {
    let callback = Callback::new(Duration::from_secs(1));
    let (_, arrival, tab) = arrived(&callback);
    words::choose("portuguese");
    let answer = callback.confirm(arrival.answer, ASKED);
    words::choose("english");
    let page = tab.join().unwrap();
    assert!(page.contains(">Continuar o login</button>") && page.contains(">Cancelar</button>"));
    assert_eq!(answer, Ok(false));
}
