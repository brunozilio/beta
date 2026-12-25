use std::fs::{self, File, OpenOptions, TryLockError};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};
use toolbox::tasks::BOARD;

const FILE: &str = "prototyping";
const PAUSE: Duration = Duration::from_millis(250);
const LONGEST: Duration = Duration::from_secs(30 * 60);

pub struct Turn(File);

impl Drop for Turn {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

pub fn taken(home: &Path, stop: &dyn Fn() -> bool) -> Result<Turn, String> {
    let folder = home.join(BOARD);
    let failed = |error| format!("cannot take a turn to run a prototype: {error}");
    fs::create_dir_all(&folder).map_err(failed)?;
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(false).mode(0o600);
    let file = options.open(folder.join(FILE)).map_err(failed)?;
    let since = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Turn(file)),
            Err(TryLockError::Error(error)) => return Err(failed(error)),
            Err(TryLockError::WouldBlock) if stop() => return Err("cancelled".to_string()),
            Err(TryLockError::WouldBlock) if since.elapsed() > LONGEST => {
                return Err("the server is still busy with another task's prototype".to_string());
            }
            Err(TryLockError::WouldBlock) => {}
        }
        thread::sleep(PAUSE);
    }
}

#[cfg(test)]
mod tests;
