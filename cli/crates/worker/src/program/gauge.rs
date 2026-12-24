use super::houses::ran;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(10);

#[derive(Clone, Default)]
pub struct Gauge(Arc<(AtomicU64, AtomicU64)>);

pub(super) fn summed(text: &str) -> f64 {
    let each = text.lines().filter_map(|line| {
        let number = line.trim().strip_suffix('%')?;
        number.trim().parse::<f64>().ok()
    });
    each.sum()
}

fn looked((runtime, label): (&str, &str), format: &str) -> Option<f64> {
    let mark = format!("label={label}");
    let running = ran(runtime, &["ps", "-q", "--filter", &mark]).ok()?;
    let names: Vec<&str> = running.lines().collect();
    if names.is_empty() {
        return Some(0.0);
    }
    let asked = ["stats", "--no-stream", "--format", format];
    ran(runtime, &[&asked[..], &names].concat())
        .ok()
        .map(|told| summed(&told))
}

impl Gauge {
    pub fn watching((runtime, label): (&str, &str), (cores, memory): (u64, u64)) -> Gauge {
        let gauge = Gauge::default();
        let kept = gauge.clone();
        let (runtime, label) = (runtime.to_string(), label.to_string());
        thread::spawn(move || {
            loop {
                let busy = looked((&runtime, &label), "{{.CPUPerc}}").unwrap_or(0.0);
                let share = busy / cores.max(1) as f64;
                kept.0.0.store(share.min(100.0) as u64, Ordering::SeqCst);
                let held = looked((&runtime, &label), "{{.MemPerc}}").unwrap_or(0.0);
                let used = held.min(100.0) / 100.0 * memory as f64;
                kept.0.1.store(used as u64, Ordering::SeqCst);
                thread::sleep(EVERY);
            }
        });
        gauge
    }

    pub fn now(&self) -> (u64, u64) {
        let read = |each: &AtomicU64| each.load(Ordering::SeqCst);
        (read(&self.0.0), read(&self.0.1))
    }
}
