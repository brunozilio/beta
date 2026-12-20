use crate::accounts::Accounts;
use crate::acts::Noted;
use crate::board::Board;
use crate::console::Console;
use crate::delivery::Delivery;
use crate::flow::Flow;
use crate::jira::Tracker;
use crate::machine::Programs;
use crate::projects::{Project, Projects, checked};
use crate::runner::{Ended, Heed, Runner};
use crate::spaces::Spaces;
use crate::store::{Listeners, Store};
use crate::value::{object, string};
use json::Value;
use sdk::ports::{Http, Random};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const REFRESH: Duration = Duration::from_secs(60);

pub struct Opening {
    pub home: PathBuf,
    pub program: PathBuf,
    pub workspace: PathBuf,
    pub environment: Vec<(String, String)>,
    pub http: Arc<dyn Http>,
    pub random: Arc<dyn Random>,
    pub noted: Noted,
}

struct Tasks(Arc<Flow>, Arc<Console>);

impl Heed for Tasks {
    fn asked(&self, id: &str, ask: &Value) -> bool {
        self.0.asked(id, ask)
    }

    fn turned(&self, id: &str, ended: &Ended) {
        self.0.turned(id, ended);
    }

    fn offered(&self, event: &Value) {
        self.1.learn(event);
    }

    fn chose(&self, id: &str, (model, effort): (&str, &str)) -> bool {
        let model = match self.0.delivery.settings(&self.0).model == model {
            true => "",
            false => model,
        };
        self.0.store.change(id, |card| {
            card.say("model", model);
            card.say("effort", effort);
        });
        true
    }
}

impl Board {
    pub fn open(opening: Opening) -> Result<Arc<Board>, String> {
        let Opening {
            home,
            program,
            workspace,
            environment,
            http,
            random,
            noted,
        } = opening;
        let data = home.join("board");
        let programs = Programs::new(environment);
        let listeners = Listeners::default();
        let (store, saving) = Store::open(&data, None, listeners.clone())?;
        let places = (data.as_path(), workspace.as_path(), program.as_path());
        let (console, spoken) = Console::open(places, programs.clone(), listeners.clone())?;
        let site = programs.variable("JIRA_SITE").unwrap_or("").to_string();
        let flow = Arc::new(Flow {
            runner: Runner::new(store.clone(), &program, programs.clone()),
            projects: Arc::new(Projects::open(&data)?),
            delivery: Arc::new(Delivery {
                tracker: Tracker::new(Arc::clone(&http), &site),
                home,
            }),
            store,
            programs,
            random,
            data,
            noted: Arc::clone(&noted),
        });
        let (stopping, stopped) = channel();
        let board = Arc::new(Board {
            accounts: Accounts::new(&program, flow.programs.clone()),
            spaces: Spaces::new(http),
            connected: Arc::default(),
            writers: Mutex::new(vec![saving, spoken]),
            stopping: Mutex::new(Some(stopping)),
            flow,
            console,
            workspace,
            listeners,
            noted,
        });
        board.begin(stopped)?;
        Ok(board)
    }

    fn begin(self: &Arc<Self>, stopped: Receiver<()>) -> Result<(), String> {
        self.adopt()?;
        let heed: Arc<dyn Heed> = Arc::new(Tasks(self.flow.clone(), self.console.clone()));
        self.flow.runner.heeded_by(Arc::downgrade(&heed));
        let settings = self.settings();
        self.connect(settings.jira.clone());
        self.console.start(&settings.effort)?;
        let (flow, console) = (self.flow.clone(), self.console.clone());
        thread::spawn(move || {
            let _held = heed;
            while stopped.recv_timeout(REFRESH) == Err(RecvTimeoutError::Timeout) {
                flow.runner.rest();
                console.runner.rest();
                flow.delivery.refresh(&flow);
            }
        });
        Ok(())
    }

    fn adopt(&self) -> Result<(), String> {
        let flow = &self.flow;
        for card in flow.store.all() {
            let repo = card.text("repo");
            if !card.text("project").is_empty() || repo.is_empty() || !Path::new(repo).is_dir() {
                continue;
            }
            let holds = |project: &Project| {
                let repos = project.repositories();
                repos.iter().any(|each| each.path == repo)
            };
            let owner = flow.projects.all().into_iter().find(holds);
            let project = match owner {
                Some(project) => project,
                None => {
                    let name = repo.rsplit('/').next().unwrap_or(repo);
                    let body = object(vec![
                        ("name", string(name)),
                        ("folders", Value::Array(vec![string(repo)])),
                    ]);
                    let made = checked(&flow.programs, &body, (&flow.random.uuid(), None))?;
                    flow.projects.put(made)?
                }
            };
            let id = project.text("id").to_string();
            flow.store
                .changed((card.id(), false), |card| card.say("project", &id));
        }
        Ok(())
    }
}
