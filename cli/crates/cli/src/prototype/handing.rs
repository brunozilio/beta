use super::showing::Taken;
use std::fs::{self, DirBuilder};
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};
use toolbox::prototype::CHANGES;
use toolbox::tasks::ANSWER;

const PAUSE: Duration = Duration::from_millis(50);
const LONGEST: Duration = Duration::from_secs(60);
const SILENT: &str = "the board did not take the pictures; call show again";

pub struct Handed(PathBuf);

impl Drop for Handed {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Handed {
    pub fn left(folder: PathBuf, taken: &Taken) -> Result<(Handed, Vec<String>), String> {
        let failed = |error| format!("cannot keep the pictures: {error}");
        let _ = fs::remove_dir_all(&folder);
        let mut made = DirBuilder::new();
        made.recursive(true).mode(0o700);
        made.create(&folder).map_err(failed)?;
        let handed = Handed(folder);
        let mut names = Vec::new();
        for (at, shot) in taken.shots.iter().enumerate() {
            let name = format!("{at}.png");
            fs::write(handed.0.join(&name), shot).map_err(failed)?;
            names.push(name);
        }
        fs::write(handed.0.join(CHANGES), &taken.patch).map_err(failed)?;
        Ok((handed, names))
    }

    pub fn taken(self, stop: &dyn Fn() -> bool) -> Result<(), String> {
        let since = Instant::now();
        loop {
            match fs::read_to_string(self.0.join(ANSWER)) {
                Ok(why) if why.is_empty() => return Ok(()),
                Ok(why) => return Err(format!("the board did not keep the pictures: {why}")),
                Err(_) if stop() => return Err("cancelled".to_string()),
                Err(_) if since.elapsed() > LONGEST => return Err(SILENT.to_string()),
                Err(_) => thread::sleep(PAUSE),
            }
        }
    }
}

#[cfg(test)]
mod tests;
