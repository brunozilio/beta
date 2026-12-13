//! Opens a session in the folder given, sends one line and prints what the
//! window would get, answering every decision with no. A check by hand:
//! `cargo run -p desk --example smoke -- <folder> "/status"`.

use desk::{Handle, Pending, Update};
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = args.next().unwrap_or_else(|| ".".to_string());
    let line = args.next().unwrap_or_else(|| "/status".to_string());
    let handle = Handle::start(folder, false, Arc::new(|| {}));
    handle.send(&line);
    let mut out = std::io::stdout();
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(20) {
        let Ok(update) = handle.updates.recv_timeout(Duration::from_millis(200)) else {
            continue;
        };
        let _ = writeln!(out, "{update:?}");
        match update {
            Update::Busy(false) | Update::Ended(_) => break,
            Update::Pending(Pending::Approve { reply, .. }) => {
                let _ = reply.send(desk::Answer::No);
            }
            Update::Pending(Pending::Ask { reply, .. }) => {
                let _ = reply.send(None);
            }
            Update::Pending(Pending::Sheet { reply, .. }) => {
                let _ = reply.send(false);
            }
            Update::Pending(Pending::Review { reply, .. }) => {
                let _ = reply.send(desk::Verdict::Dismissed);
            }
            _ => {}
        }
    }
}
