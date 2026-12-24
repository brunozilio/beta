use super::stock::Stock;
use crate::scripts::STATE;
use crate::spec::Spec;
use encoding::sha256::sha256_hex;
use local::sandbox::{PROCESSES, groups, network, people};
use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const RUNTIMES: [&str; 2] = ["docker", "podman"];
const REST: Duration = Duration::from_secs(30 * 60);
const HOME: &str = "/tmp";
const NAMED: &str = "printf '%s' \"$PEOPLE\" > /etc/passwd; printf '%s' \"$GROUPS_\" > /etc/group";
const LONGEST: usize = 400;

struct House {
    name: String,
    made: String,
    used: Instant,
}

#[derive(Default)]
struct Held {
    houses: HashMap<(String, bool), House>,
    busy: HashMap<String, usize>,
}

pub struct Houses {
    pub runtime: String,
    pub label: String,
    memory: u64,
    cores: u64,
    held: Arc<Mutex<Held>>,
    making: Mutex<()>,
    pub stock: Stock,
}

pub struct Busy(Arc<Mutex<Held>>, String);

pub fn label(worker: &str) -> String {
    format!("{}.worker.{worker}", sys::brand::name())
}

pub fn ran(runtime: &str, words: &[&str]) -> Result<String, String> {
    let output = Command::new(runtime)
        .args(words)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("cannot run {runtime}: {error}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let last = said.lines().rev().find(|line| !line.trim().is_empty());
    let last: String = last
        .unwrap_or("it said nothing")
        .chars()
        .take(LONGEST)
        .collect();
    Err(format!("{runtime} refused: {last}"))
}

pub fn runtime() -> Result<String, String> {
    let mut problem = String::new();
    for each in RUNTIMES {
        match ran(each, &["info", "--format", "{{.ID}}"]) {
            Ok(_) => return Ok(each.to_string()),
            Err(why) if problem.is_empty() => problem = why,
            Err(_) => {}
        }
    }
    Err(format!(
        "a worker runs the tasks' commands in containers, so it needs Docker or Podman running on this machine; install or start one and connect again ({problem})"
    ))
}

fn volume(task: &str, folder: &str) -> String {
    let short = sha256_hex(folder.as_bytes());
    format!(
        "{}-{task}-{}",
        sys::brand::name(),
        short.get(..12).unwrap_or(&short)
    )
}

fn mounts(spec: &Spec, label: &str) -> Vec<String> {
    let folders = spec.folders.iter().map(String::as_str).chain([STATE]);
    let end = if spec.frozen { ",readonly" } else { "" };
    let each = |folder: &str| {
        let source = volume(&spec.task, folder);
        let task = &spec.task;
        format!("type=volume,source={source},target={folder},volume-label={label}={task}{end}")
    };
    folders.map(each).collect()
}

fn held(kept: &Mutex<Held>) -> MutexGuard<'_, Held> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Drop for Busy {
    fn drop(&mut self) {
        let mut held = held(&self.0);
        if let Some(count) = held.busy.get_mut(&self.1) {
            *count = count.saturating_sub(1);
        }
        for ((task, _), house) in &mut held.houses {
            if *task == self.1 {
                house.used = Instant::now();
            }
        }
    }
}

impl Houses {
    pub fn open(runtime: &str, worker: &str) -> Result<Houses, String> {
        let size =
            ran(runtime, &["info", "--format", "{{.NCPU}} {{.MemTotal}}"]).or_else(|_| {
                ran(
                    runtime,
                    &["info", "--format", "{{.Host.CPUs}} {{.Host.MemTotal}}"],
                )
            })?;
        let (cores, memory) = size.split_once(' ').unwrap_or(("1", "0"));
        let houses = Houses {
            runtime: runtime.to_string(),
            label: label(worker),
            memory: memory.parse().unwrap_or(0),
            cores: cores.parse().unwrap_or(1),
            held: Arc::default(),
            making: Mutex::new(()),
            stock: Stock::of(runtime),
        };
        houses.leave();
        Ok(houses)
    }

    pub fn size(&self) -> Result<(u64, u64), String> {
        match self.memory {
            0 => Err(format!(
                "{} does not say how much memory it has",
                self.runtime
            )),
            memory => Ok((self.cores, memory)),
        }
    }

    fn cleared(&self, filter: &str) {
        let kinds: [(&[&str], &[&str]); 2] = [
            (&["ps", "-aq"], &["rm", "-f"]),
            (&["volume", "ls", "-q"], &["volume", "rm"]),
        ];
        for (lists, removes) in kinds {
            let found = ran(&self.runtime, &[lists, &["--filter", filter]].concat());
            for each in found.unwrap_or_default().lines() {
                let _ = ran(&self.runtime, &[removes, &[each]].concat());
            }
        }
    }

    pub fn leave(&self) {
        self.cleared(&format!("label={}", self.label));
    }

    pub fn busy(&self, task: &str) -> Busy {
        *held(&self.held).busy.entry(task.to_string()).or_default() += 1;
        Busy(Arc::clone(&self.held), task.to_string())
    }

    fn standing(&self, spec: &Spec, made: &str) -> Option<String> {
        let key = (spec.task.clone(), spec.frozen);
        let name = {
            let mut held = held(&self.held);
            let house = held
                .houses
                .get_mut(&key)
                .filter(|house| house.made == made)?;
            house.used = Instant::now();
            house.name.clone()
        };
        let asked = ["inspect", "--format", "{{.State.Running}}", &name];
        let runs = ran(&self.runtime, &asked).is_ok_and(|told| told == "true");
        runs.then_some(name)
    }

    pub fn house(&self, spec: &Spec) -> Result<String, String> {
        let made = format!("{} {} {:?}", spec.image, spec.user, spec.folders);
        if let Some(name) = self.standing(spec, &made) {
            return Ok(name);
        }
        self.stock.takes(&spec.image)?;
        let _one = self.making.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(name) = self.standing(spec, &made) {
            return Ok(name);
        }
        let kind = if spec.frozen { "plan" } else { "work" };
        let name = format!("{}-{}-{kind}", sys::brand::name(), spec.task);
        let _ = ran(&self.runtime, &["rm", "-f", &name]);
        self.owned(spec)?;
        self.built(spec, &name)?;
        let house = House {
            name: name.clone(),
            made,
            used: Instant::now(),
        };
        let key = (spec.task.clone(), spec.frozen);
        held(&self.held).houses.insert(key, house);
        Ok(name)
    }

    fn owned(&self, spec: &Spec) -> Result<(), String> {
        let open = Spec {
            frozen: false,
            ..spec.clone()
        };
        let mounts = mounts(&open, &self.label);
        let mut words = vec!["run", "--rm", "--network", "none", "--user", "0:0"];
        words.extend(["--cap-drop", "ALL", "--cap-add", "CHOWN"]);
        for mount in &mounts {
            words.extend(["--mount", mount]);
        }
        words.extend([spec.image.as_str(), "chown", &spec.user, STATE]);
        words.extend(spec.folders.iter().map(String::as_str));
        ran(&self.runtime, &words).map(|_| ())
    }

    fn built(&self, spec: &Spec, name: &str) -> Result<(), String> {
        let network = match spec.frozen || spec.offline {
            true => "none".to_string(),
            false if self.runtime == RUNTIMES[0] => network::own(&self.runtime)?,
            false => "private".to_string(),
        };
        let mark = format!("{}={}", self.label, spec.task);
        let memory = (self.memory / 2).to_string();
        let home = format!("HOME={HOME}");
        let mounts = mounts(spec, &self.label);
        let mut words = vec!["run", "-d", "--init", "--name", name, "--label", &mark];
        words.extend(["--cap-drop", "ALL", "--security-opt", "no-new-privileges"]);
        words.extend(["--pids-limit", PROCESSES, "--memory", &memory]);
        words.extend(["--network", &network, "--user", &spec.user, "-e", &home]);
        for mount in &mounts {
            words.extend(["--mount", mount]);
        }
        words.extend([spec.image.as_str(), "sleep", "infinity"]);
        ran(&self.runtime, &words)?;
        self.introduced(spec, name);
        Ok(())
    }

    fn introduced(&self, spec: &Spec, name: &str) {
        let (uid, gid) = spec.user.split_once(':').unwrap_or(("0", "0"));
        let (uid, gid) = (uid.parse().unwrap_or(0), gid.parse().unwrap_or(0));
        let known = format!("PEOPLE={}", people(uid, gid));
        let grouped = format!("GROUPS_={}", groups(gid));
        let words = ["exec", "-u", "0", "-e", &known, "-e", &grouped, name];
        let _ = ran(&self.runtime, &[&words[..], &["sh", "-c", NAMED]].concat());
    }

    pub fn rest(&self) {
        let mut held = held(&self.held);
        let busy = held.busy.clone();
        let tired = |task: &str, house: &House| {
            busy.get(task).copied().unwrap_or(0) == 0 && house.used.elapsed() > REST
        };
        let mut gone = Vec::new();
        held.houses.retain(|(task, _), house| {
            let goes = tired(task, house);
            if goes {
                gone.push(house.name.clone());
            }
            !goes
        });
        drop(held);
        for name in gone {
            let _ = ran(&self.runtime, &["rm", "-f", &name]);
        }
    }

    pub fn forget(&self, task: &str) {
        if !crate::spec::plain(task) {
            return;
        }
        held(&self.held).houses.retain(|(each, _), _| each != task);
        self.cleared(&format!("label={}={task}", self.label));
    }
}
