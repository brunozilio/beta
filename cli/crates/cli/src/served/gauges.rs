use board::{Contained, Gauges, Glance, Share};
use json::Value;
use std::path::Path;
use std::thread;

const RUNTIME: &str = "docker";

pub struct Meters(local::gauges::Gauges);

fn runtime(home: &Path) -> String {
    let text = std::fs::read_to_string(home.join("config.json")).unwrap_or_default();
    let kept = json::parse(&text).unwrap_or(Value::Null);
    let sandbox = kept.get("sandbox");
    let named = sandbox.and_then(|given| {
        let inside = given.get("runtime").and_then(Value::as_str);
        inside.or(given.as_str())
    });
    named
        .filter(|name| crate::app::sandbox::RUNTIMES.contains(name))
        .unwrap_or(RUNTIME)
        .to_string()
}

impl Meters {
    pub fn at(home: &Path) -> Meters {
        Meters(local::gauges::Gauges::new(home, &runtime(home)))
    }
}

impl Gauges for Meters {
    fn glance(&self) -> Glance {
        Glance {
            memory: self.0.memory(),
            ticks: self.0.ticks(),
            cores: thread::available_parallelism().map_or(1, usize::from),
        }
    }

    fn disk(&self) -> Result<Share, String> {
        self.0.disk()
    }

    fn containers(&self) -> Result<Vec<Contained>, String> {
        let each = |found: local::gauges::Container| Contained {
            name: found.name,
            task: found.task,
            memory: found.memory,
            processor: found.processor,
        };
        Ok(self.0.containers()?.into_iter().map(each).collect())
    }
}

#[cfg(test)]
mod tests;
