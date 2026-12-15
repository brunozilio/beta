use builtin::workflows::{Carrier, Claimed, Ledger};
use sdk::ports::Clock;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(30);
const PAUSE: Duration = Duration::from_millis(250);
const BEAT: Duration = Duration::from_secs(20);
const STALE_MS: i64 = 90_000;

pub struct Carrying {
    home: String,
    run: String,
    id: String,
    done: Arc<AtomicBool>,
    lost: Arc<AtomicBool>,
    beating: Option<JoinHandle<()>>,
}

impl Carrying {
    pub fn kept(&self) -> bool {
        !self.lost.load(Ordering::SeqCst)
    }
}

impl Drop for Carrying {
    fn drop(&mut self) {
        self.done.store(true, Ordering::SeqCst);
        if let Some(beating) = self.beating.take() {
            let _ = beating.join();
        }
        let files = local::files::Files;
        let ledger = Ledger {
            files: &files,
            home: &self.home,
        };
        let _ = ledger.release(&self.run, &self.id);
    }
}

fn host() -> &'static str {
    static HOST: OnceLock<String> = OnceLock::new();
    HOST.get_or_init(|| {
        let named = Command::new("uname").arg("-n").output();
        let text = named.map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string());
        let text = text.unwrap_or_default().replace([' ', ':'], "-");
        match text.is_empty() {
            true => "here".to_string(),
            false => text,
        }
    })
}

fn now() -> i64 {
    local::clock::Clock.now_ms()
}

fn running(pid: &str) -> bool {
    let Ok(pid) = pid.parse::<u32>() else {
        return false;
    };
    let probe = Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    probe.is_ok_and(|status| status.success())
}

fn alive(id: &str, beat_ms: i64) -> bool {
    if now() - beat_ms > STALE_MS {
        return false;
    }
    match id.rsplit_once(':') {
        Some((there, pid)) if there == host() => running(pid),
        _ => true,
    }
}

fn beat(home: String, run: String, id: String, flags: [Arc<AtomicBool>; 2]) -> JoinHandle<()> {
    let [done, lost] = flags;
    thread::spawn(move || {
        let files = local::files::Files;
        let ledger = Ledger {
            files: &files,
            home: &home,
        };
        let mut last = Instant::now();
        while !done.load(Ordering::SeqCst) {
            thread::sleep(PAUSE);
            if last.elapsed() < BEAT {
                continue;
            }
            last = Instant::now();
            let carrier = Carrier {
                id: &id,
                beat_ms: now(),
            };
            if let Ok(Claimed::Held(_)) = ledger.claim(&run, &carrier, &alive) {
                lost.store(true, Ordering::SeqCst);
                return;
            }
        }
    })
}

pub fn carrying(home: &str, run: &str) -> Result<Carrying, String> {
    let files = local::files::Files;
    let ledger = Ledger {
        files: &files,
        home,
    };
    let id = format!("{}:{}", host(), std::process::id());
    let began = Instant::now();
    loop {
        let carrier = Carrier {
            id: &id,
            beat_ms: now(),
        };
        match ledger.claim(run, &carrier, &alive)? {
            Claimed::Taken => break,
            Claimed::Held(other) if began.elapsed() >= WAIT => {
                return Err(format!(
                    "{run} is being carried on by {other}; try again once it parks or ends"
                ));
            }
            Claimed::Held(_) => thread::sleep(PAUSE),
        }
    }
    let done = Arc::new(AtomicBool::new(false));
    let lost = Arc::new(AtomicBool::new(false));
    let flags = [Arc::clone(&done), Arc::clone(&lost)];
    let beating = beat(home.to_string(), run.to_string(), id.clone(), flags);
    Ok(Carrying {
        home: home.to_string(),
        run: run.to_string(),
        id,
        done,
        lost,
        beating: Some(beating),
    })
}
