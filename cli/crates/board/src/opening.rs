use crate::accounts::Accounts;
use crate::acts::Noted;
use crate::audit::Ledger;
use crate::board::Board;
use crate::card::Card;
use crate::console::{Console, Place};
use crate::crew::Crew;
use crate::delivery::Delivery;
use crate::flow::Flow;
use crate::following::{Following, TICK};
use crate::hub::Hub;
use crate::jira::Tracker;
use crate::lanes::Lanes;
use crate::machine::Programs;
use crate::mine::Mine;
use crate::owing::{TITLE, step};
use crate::projects::{Project, Projects, checked};
use crate::roster::Roster;
use crate::runner::{Ended, Heed, Runner};
use crate::sharing::Sharing;
use crate::signing::Known;
use crate::spaces::Spaces;
use crate::spending::Shelf;
use crate::store::{Listeners, Store, Writer};
use crate::supervising::Supervising;
use crate::titles;
use crate::updating::Updating;
use crate::value::{object, string};
use access::People;
use json::Value;
use sdk::ports::{Http, Random};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::thread;
use std::time::{Duration, Instant};
use toolbox::tasks::BOARD;

const REFRESH: Duration = Duration::from_secs(60);

pub struct Opening {
    pub home: PathBuf,
    pub program: PathBuf,
    pub workspace: PathBuf,
    pub environment: Vec<(String, String)>,
    pub http: Arc<dyn Http>,
    pub random: Arc<dyn Random>,
    pub noted: Noted,
    pub people: Arc<dyn People>,
}

struct Tasks(Arc<Flow>, Weak<Board>);

impl Heed for Tasks {
    fn asked(&self, id: &str, ask: &Value) -> bool {
        self.0.asked(id, ask)
    }

    fn drawn(&self, id: &str, event: &Value) -> Option<Value> {
        self.0.draws(id, event)
    }

    fn turned(&self, id: &str, ended: &Ended) {
        self.0.followed_up(id, ended);
    }

    fn owes(&self) -> bool {
        true
    }

    fn consulted(&self, id: &str, event: &Value) {
        if let Some(board) = self.1.upgrade() {
            board.consulted(id, event);
        }
    }

    fn person(&self, id: &str) -> Result<Option<String>, String> {
        self.0.lent_for(id)
    }

    fn chose(&self, id: &str, chosen: (&str, &str)) -> Option<Vec<String>> {
        self.0.chose(id, chosen)
    }
}

fn consoled(
    (data, workspace, program): (&Path, &Path, &Path),
    programs: Programs,
    listeners: Listeners,
) -> Result<(Arc<Console>, Writer), String> {
    let place = Place {
        folder: &data.join("console"),
        workspace,
        program,
        wrapped: ("console", None),
    };
    Console::open(&place, programs, listeners)
}

fn delivering(home: PathBuf, http: &Arc<dyn Http>) -> Delivery {
    Delivery {
        tracker: Tracker::new(Arc::clone(http)),
        home,
        following: Following::default(),
        server: Known::default(),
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
            people,
        } = opening;
        let data = home.join(BOARD);
        let programs = Programs::new(environment);
        let listeners = Listeners::default();
        let (store, saving) = Store::open(&data, None, listeners.clone())?;
        let at = (&*data, &*workspace, &*program);
        let (console, spoken) = consoled(at, programs.clone(), listeners.clone())?;
        let flow = Arc::new(Flow {
            runner: Runner::new(store.clone(), &program, programs.clone()),
            projects: Arc::new(Projects::open(&data)?),
            delivery: Arc::new(delivering(home, &http)),
            store,
            programs,
            random,
            lanes: Arc::new(Lanes::open(&data)),
            crew: Arc::new(Crew::open(&data)),
            roster: Arc::new(Roster::open(&data)?),
            data,
            noted: Arc::clone(&noted),
            readers: Arc::default(),
            errands: Arc::default(),
            people: Arc::clone(&people),
            tidy: Arc::default(),
        });
        let (stopping, stopped) = channel();
        let accounts = Arc::new(Accounts::new(&program, flow.programs.clone()));
        let board = Arc::new(Board {
            mine: Arc::new(Mine::new(flow.clone(), accounts.clone(), listeners.clone())),
            accounts,
            supervising: Supervising::open(&flow.data),
            smalls: OnceLock::new(),
            hub: Arc::new(Hub::new(listeners.clone())),
            spaces: Spaces::new(http),
            connected: Arc::default(),
            writers: Mutex::new(vec![saving, spoken]),
            stopping: Mutex::new(Some(stopping)),
            updating: Updating::open(&flow.data),
            flow,
            console,
            workspace,
            listeners,
            noted,
            sharing: Sharing::default(),
            people,
            company: OnceLock::new(),
            ledger: Ledger::default(),
            shelf: Shelf::default(),
            usage: Arc::default(),
        });
        board.begin(stopped)?;
        Ok(board)
    }

    fn begin(self: &Arc<Self>, stopped: Receiver<()>) -> Result<(), String> {
        let agents = &self.flow.runner.agents;
        agents.kept_in(self.flow.data.join("agents"));
        self.adopt()?;
        self.flow.filled();
        let heed: Arc<dyn Heed> = Arc::new(Tasks(self.flow.clone(), Arc::downgrade(self)));
        self.flow.runner.heeded_by(Arc::downgrade(&heed));
        self.accounted();
        let settings = self.settings();
        self.connect(settings.jira.clone());
        self.console.start(&settings.effort)?;
        self.flow.reckon();
        let cut = self.flow.interrupted();
        self.flow.recover();
        self.flow.carries_on(cut);
        let (flow, console) = (self.flow.clone(), self.console.clone());
        let (mine, usage) = (Arc::clone(&self.mine), Arc::clone(&self.usage));
        let board = Arc::downgrade(self);
        thread::spawn(move || {
            let _held = heed;
            let mut beat = Instant::now();
            while stopped.recv_timeout(TICK) == Err(RecvTimeoutError::Timeout) {
                flow.follow();
                flow.crews();
                flow.admits();
                flow.tidies();
                if let Some(board) = board.upgrade() {
                    board.turned_to_updates();
                }
                if beat.elapsed() < REFRESH {
                    continue;
                }
                beat = Instant::now();
                usage.sample();
                flow.runner.rest();
                flow.rest_readers();
                flow.reads_again();
                console.runner.rest();
                mine.rest();
                flow.delivery.refresh(&flow);
                if let Some(board) = board.upgrade() {
                    board.supervises();
                }
            }
        });
        Ok(())
    }

    fn accounted(&self) {
        let (flow, accounts) = (Arc::downgrade(&self.flow), Arc::clone(&self.accounts));
        let (mine, listeners) = (Arc::downgrade(&self.mine), self.listeners.clone());
        self.console.after_accounts(move || {
            accounts.forget_all();
            if let Some(flow) = flow.upgrade() {
                flow.renewed(None);
            }
            if let Some(mine) = mine.upgrade() {
                mine.renewed();
            }
            listeners.tell(object(vec![("accounts", Value::Bool(true))]));
        });
    }

    fn adopt(&self) -> Result<(), String> {
        let flow = &self.flow;
        for card in flow.store.all() {
            if titles::settled(&mut card.clone()) {
                flow.store.changed((card.id(), false), titles::settled);
            }
            if card.unranked() && step(&card, TITLE).is_none() {
                flow.store.changed((card.id(), false), Card::usual);
            }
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
