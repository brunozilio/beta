use builtin::workflows::{Claimed, Ledger};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(30);
const PAUSE: Duration = Duration::from_millis(250);

pub struct Carrying {
    home: String,
    run: String,
    carrier: String,
}

impl Drop for Carrying {
    fn drop(&mut self) {
        let files = local::files::Files;
        let ledger = Ledger {
            files: &files,
            home: &self.home,
        };
        let _ = ledger.release(&self.run, &self.carrier);
    }
}

fn alive(carrier: &str) -> bool {
    let Ok(pid) = carrier.parse::<u32>() else {
        return false;
    };
    let probe = Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    probe.is_ok_and(|status| status.success())
}

pub fn carrying(home: &str, run: &str) -> Result<Carrying, String> {
    let files = local::files::Files;
    let ledger = Ledger {
        files: &files,
        home,
    };
    let carrier = std::process::id().to_string();
    let began = Instant::now();
    loop {
        match ledger.claim(run, &carrier, &alive)? {
            Claimed::Taken => {
                return Ok(Carrying {
                    home: home.to_string(),
                    run: run.to_string(),
                    carrier,
                });
            }
            Claimed::Held(other) if began.elapsed() >= WAIT => {
                return Err(format!(
                    "{run} is being carried on by process {other}; try again once it parks or ends"
                ));
            }
            Claimed::Held(_) => thread::sleep(PAUSE),
        }
    }
}
