use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const PROC: &str = "/proc";
const KILO: u64 = 1024;
const FRESH: Duration = Duration::from_secs(4);
const PATIENCE: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(50);
const UNITS: [(&str, f64); 10] = [
    ("KiB", 1_024.0),
    ("MiB", 1_048_576.0),
    ("GiB", 1_073_741_824.0),
    ("TiB", 1_099_511_627_776.0),
    ("kB", 1e3),
    ("KB", 1e3),
    ("MB", 1e6),
    ("GB", 1e9),
    ("TB", 1e12),
    ("B", 1.0),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Container {
    pub name: String,
    pub task: String,
    pub memory: u64,
    pub processor: f64,
}

type Listed = Result<Vec<Container>, String>;

pub struct Gauges {
    proc: PathBuf,
    folder: PathBuf,
    runtime: String,
    seen: Mutex<Option<(Instant, Listed)>>,
}

fn sized(text: &str) -> Option<u64> {
    let text = text.trim();
    let (unit, size) = UNITS.iter().find(|(unit, _)| text.ends_with(unit))?;
    let number: f64 = text.strip_suffix(unit)?.trim().parse().ok()?;
    (number >= 0.0).then_some((number * size) as u64)
}

fn listed(running: &str, figures: &str) -> Vec<Container> {
    let tasks: Vec<(&str, &str)> = running
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .collect();
    let each = |line: &str| {
        let mut parts = line.split('\t');
        let (name, memory, processor) = (parts.next()?, parts.next()?, parts.next()?);
        let used = memory.split('/').next().and_then(sized)?;
        let processor = processor.trim().strip_suffix('%')?.trim().parse().ok()?;
        let task = tasks.iter().find(|(each, _)| *each == name);
        Some(Container {
            name: name.to_string(),
            task: task.map_or("", |(_, task)| task).trim().to_string(),
            memory: used,
            processor,
        })
    };
    figures.lines().filter_map(each).collect()
}

impl Gauges {
    pub fn new(folder: &Path, runtime: &str) -> Gauges {
        Gauges {
            proc: PathBuf::from(PROC),
            folder: folder.to_path_buf(),
            runtime: runtime.to_string(),
            seen: Mutex::new(None),
        }
    }

    fn read(&self, name: &str) -> Result<String, String> {
        let path = self.proc.join(name);
        fs::read_to_string(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))
    }

    pub fn memory(&self) -> Result<(u64, u64), String> {
        let text = self.read("meminfo")?;
        let field = |name: &str| {
            let mut lines = text.lines();
            let line = lines.find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
            let kilos: u64 = line.split_whitespace().next()?.parse().ok()?;
            Some(kilos * KILO)
        };
        match (field("MemTotal"), field("MemAvailable")) {
            (Some(total), Some(free)) => Ok((total.saturating_sub(free), total)),
            _ => Err("the system does not say how much memory it uses".to_string()),
        }
    }

    pub fn ticks(&self) -> Result<(u64, u64), String> {
        let text = self.read("stat")?;
        let line = text.lines().find_map(|line| line.strip_prefix("cpu "));
        let ticks: Vec<u64> = line
            .unwrap_or("")
            .split_whitespace()
            .take(8)
            .filter_map(|each| each.parse().ok())
            .collect();
        let [_, _, _, idle, waiting, ..] = ticks.as_slice() else {
            return Err("the system does not say how busy its processor is".to_string());
        };
        let total: u64 = ticks.iter().sum();
        Ok((total - idle - waiting, total))
    }

    pub fn disk(&self) -> Result<(u64, u64), String> {
        let failed = |error| format!("cannot read the disk of {}: {error}", self.folder.display());
        let found = rustix::fs::statvfs(&self.folder).map_err(failed)?;
        let size = |blocks: u64| blocks.saturating_mul(found.f_frsize);
        let used = found.f_blocks.saturating_sub(found.f_bfree);
        Ok((size(used), size(used + found.f_bavail)))
    }

    fn asked(&self, arguments: &[&str]) -> Result<String, String> {
        let runtime = &self.runtime;
        let mut child = Command::new(runtime)
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("cannot run {runtime}: {error}"))?;
        let stdout = child.stdout.take();
        let reading = thread::spawn(move || {
            let read = stdout.map(std::io::read_to_string);
            read.and_then(Result::ok).unwrap_or_default()
        });
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if start.elapsed() < PATIENCE => thread::sleep(POLL),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("{runtime} did not answer in time"));
                }
            }
        };
        match status.success() {
            true => Ok(reading.join().unwrap_or_default()),
            false => Err(format!("{runtime} did not answer; check that it runs")),
        }
    }

    pub fn containers(&self) -> Listed {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((at, told)) = seen.as_ref()
            && at.elapsed() < FRESH
        {
            return told.clone();
        }
        let told = self.looked();
        *seen = Some((Instant::now(), told.clone()));
        told
    }

    fn looked(&self) -> Listed {
        let label = format!("{{{{.Names}}}}\t{{{{.Label \"{}\"}}}}", label());
        let running = self.asked(&["ps", "--format", &label])?;
        if running.trim().is_empty() {
            return Ok(Vec::new());
        }
        let figures = "{{.Name}}\t{{.MemUsage}}\t{{.CPUPerc}}";
        let figures = self.asked(&["stats", "--no-stream", "--format", figures])?;
        Ok(listed(&running, &figures))
    }
}

pub fn label() -> String {
    format!("{}.task", sys::brand::name())
}

#[cfg(test)]
mod tests;
