use std::io::Read;
use std::process::Child;
use std::thread;

use super::router::Router;

const KEPT: usize = 4_000;

fn drained(child: &mut Child) -> String {
    let mut kept = Vec::new();
    let mut piece = [0; 1024];
    if let Some(mut errors) = child.stderr.take() {
        while let Ok(read) = errors.read(&mut piece) {
            if read == 0 {
                break;
            }
            kept.extend_from_slice(&piece[..read]);
            kept.drain(..kept.len().saturating_sub(KEPT));
        }
    }
    String::from_utf8_lossy(&kept).trim().to_string()
}

fn ended(said: String) -> Result<(), String> {
    if said.is_empty() {
        return Err("the session ended before it started".to_string());
    }
    Err(said)
}

pub(super) fn watch(router: &Router, ticket: String, mut child: Child) {
    let router = router.clone();
    thread::spawn(move || {
        let said = drained(&mut child);
        let _ = child.wait();
        if let Err(problem) = ended(said) {
            router.failed(&ticket, &problem);
        }
    });
}

#[cfg(test)]
mod tests;
