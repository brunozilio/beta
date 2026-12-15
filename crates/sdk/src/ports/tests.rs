use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

struct Counter(AtomicU64);

impl Random for Counter {
    fn token(&self, length: usize) -> String {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        format!("{n:0>length$}")
    }

    fn uuid(&self) -> String {
        String::new()
    }
}

struct Plain;

impl Http for Plain {
    fn post(&self, _url: &str, _headers: &Headers, body: &str) -> Result<Reply, String> {
        Ok(Reply {
            status: 200,
            body: body.to_string(),
        })
    }

    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        self.post(url, headers, "")
    }

    fn stream(&self, _: &str, _: &Headers, _: &str, _: Chunks) -> Result<Head, String> {
        Err("no stream".to_string())
    }
}

#[test]
fn a_fraction_is_drawn_from_tokens_within_zero_and_one() {
    let random = Counter(AtomicU64::new(0));
    let draws: Vec<f64> = (0..200).map(|_| random.fraction()).collect();
    assert!(draws.iter().all(|draw| (0.0..1.0).contains(draw)));
    assert!(draws.iter().any(|draw| *draw < 0.5) && draws.iter().any(|draw| *draw >= 0.5));
    let again = Counter(AtomicU64::new(0));
    assert_eq!(again.fraction(), draws[0]);
}

#[test]
fn an_http_port_refuses_what_it_does_not_offer_and_bounds_by_post() {
    let http = Plain;
    assert!(http.put("u", &[], "b").unwrap_err().contains("PUT"));
    assert!(
        http.post_bytes("u", &[], b"b")
            .unwrap_err()
            .contains("files")
    );
    assert_eq!(http.post_within("u", &[], "b", 10).unwrap().body, "b");
    let mut chunks = |_: &Head, _: &[u8]| true;
    assert!(http.stream_within("u", &[], "", 1, &mut chunks).is_err());
}
