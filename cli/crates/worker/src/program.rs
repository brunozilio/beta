use crate::spec::{DRAFT, Spec};
use crate::value::{figure, number, object, string, text};
use houses::Houses;
use json::Value;
use line::{Line, Refused};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

mod gauge;
mod houses;
pub(crate) mod line;
mod mounting;
mod running;
mod stock;

pub use houses::runtime;
pub use line::Access;
use running::Running;

const PAUSE: Duration = Duration::from_secs(3);
const DISCONNECTED: &str = "this worker was disconnected from the server";

pub enum News<'a> {
    Connected(&'a str),
    Away(&'a str, &'a str),
}

pub struct Worker {
    pub address: String,
    pub id: String,
    pub name: String,
    pub runtime: String,
    pub access: Arc<dyn Access>,
    pub noted: fn(News),
}

type Runs = Arc<Mutex<HashMap<String, Arc<Running>>>>;

struct Crew {
    line: Arc<Line>,
    houses: Arc<Houses>,
    runs: Runs,
}

impl Crew {
    fn begins(&self, id: String, order: &Value) {
        let spec = order.get("spec").map(Spec::read);
        let (line, houses) = (Arc::clone(&self.line), Arc::clone(&self.houses));
        let running = Arc::new(Running::default());
        let mut runs = self.runs.lock().unwrap_or_else(PoisonError::into_inner);
        runs.insert(id.clone(), Arc::clone(&running));
        drop(runs);
        let runs = Arc::clone(&self.runs);
        thread::spawn(move || {
            let spec = spec.unwrap_or_else(|| Err("no command was given".to_string()));
            running.carry(&line, (&houses, &id), spec);
            let mut runs = runs.lock().unwrap_or_else(PoisonError::into_inner);
            runs.remove(&id);
        });
    }

    fn does(&self, order: &Value) {
        let run = text(order, "run");
        match text(order, "do").as_str() {
            "run" => self.begins(run, order),
            "kill" => {
                let runs = self.runs.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(running) = runs.get(&run) {
                    running.stop();
                }
            }
            "drop" => {
                let (houses, task) = (Arc::clone(&self.houses), text(order, "task"));
                thread::spawn(move || houses.forget(&task));
            }
            _ => {}
        }
    }
}

impl Worker {
    pub fn work(self) -> Result<(), String> {
        let houses = Arc::new(Houses::open(&self.runtime, &self.id)?);
        let (cores, memory) = houses.size()?;
        let gauge = gauge::Gauge::watching((&self.runtime, &houses.label), (cores, memory));
        let line = Arc::new(Line::new(&self.address, Arc::clone(&self.access)));
        let crew = Crew {
            line: Arc::clone(&line),
            houses: Arc::clone(&houses),
            runs: Runs::default(),
        };
        let drafts = mounting::parts((&self.runtime, &houses.label));
        let knows: Vec<Value> = drafts.then(|| string(DRAFT)).into_iter().collect();
        let boot = crate::relay::random()?;
        let (mut heard, mut reached) = (0, None);
        loop {
            let (processor, used) = gauge.now();
            let asked = object(vec![
                ("id", string(&self.id)),
                ("boot", string(&boot)),
                ("name", string(&self.name)),
                ("cores", figure(cores)),
                ("memory", figure(memory)),
                ("processor", figure(processor)),
                ("used", figure(used)),
                ("heard", figure(heard)),
                ("lacks", string(&houses.stock.lacking())),
                ("knows", Value::Array(knows.clone())),
            ]);
            match line.ask("next", &asked) {
                Ok(told) => {
                    if reached != Some(true) {
                        (self.noted)(News::Connected(&self.address));
                    }
                    reached = Some(true);
                    for each in told
                        .get("orders")
                        .and_then(Value::as_array)
                        .unwrap_or_default()
                    {
                        heard = heard.max(number(each, "at"));
                        crew.does(each.get("order").unwrap_or(&Value::Null));
                    }
                }
                Err(Refused::Over) => {
                    houses.leave();
                    return Err(DISCONNECTED.to_string());
                }
                Err(Refused::Never(why)) => return Err(why),
                Err(Refused::Later(why)) => {
                    if reached != Some(false) {
                        (self.noted)(News::Away(&self.address, &why));
                    }
                    reached = Some(false);
                    thread::sleep(PAUSE);
                }
            }
            houses.rest();
        }
    }
}
