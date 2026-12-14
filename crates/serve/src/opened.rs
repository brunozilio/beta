use crate::front;
use crate::link::Link;
use crate::machine::Machine;
use crate::refused::Nothing;
use crate::seat::{self, Job, Jobs, gone};
use crate::spans::{Gathered, Inbox};
use crate::steering::Steering;
use harness::{Host, Parts, Resumed, Session};
use json::Value;
use runtime::held;
use sdk::{Message, Tracer};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use telemetry::{Exporter, Telemetry};
use wire::codec::get;
use wire::peer::Answer;

pub(crate) struct Opened {
    jobs: Mutex<Sender<(Option<Job>, Sender<Answer>)>>,
    closing: Arc<AtomicBool>,
    pub(crate) cancelled: Arc<AtomicBool>,
    pub(crate) spans: Inbox,
    pub(crate) steering: Arc<Steering>,
    pub(crate) link: Arc<Link>,
}

impl Opened {
    pub(crate) fn run(&self, job: Job) -> Answer {
        self.asked(Some(job))
    }

    pub(crate) fn close(&self) -> Answer {
        self.closing.store(true, Ordering::SeqCst);
        self.asked(None)
    }

    fn asked(&self, job: Option<Job>) -> Answer {
        let (reply, answer) = mpsc::channel();
        held(&self.jobs).send((job, reply)).map_err(|_| gone())?;
        answer.recv().map_err(|_| gone())?
    }
}

pub(crate) struct Setup {
    pub(crate) id: String,
    pub(crate) root: String,
    pub(crate) config: Value,
    pub(crate) resumed: Option<Resumed>,
    pub(crate) metadata: Value,
    pub(crate) attended: bool,
    pub(crate) telemetry: Option<Telemetry>,
}

fn resumed(value: &Value) -> Result<Resumed, String> {
    let messages: Vec<Message> = get(value, "messages")?;
    let calls = match value.get("calls") {
        Some(Value::Array(calls)) => calls.iter().map(sdk::spend::call_from).collect(),
        _ => Vec::new(),
    };
    let folders: Option<Vec<String>> = get(value, "folders")?;
    Ok(Resumed {
        messages,
        calls,
        folders: folders.unwrap_or_default(),
    })
}

fn chosen(config: Value, agent: &Value) -> Value {
    let mut fields = config.as_object().unwrap_or_default().to_vec();
    for key in ["model", "effort"] {
        if let Some(given) = agent.get(key).filter(|given| given.as_str().is_some()) {
            fields.retain(|(name, _)| name != key);
            fields.push((key.to_string(), given.clone()));
        }
    }
    Value::Object(fields)
}

impl Setup {
    pub(crate) fn take(params: &Value, machine: &Machine) -> Result<Setup, String> {
        let root: String = get(params, "root")?;
        let id = match params.get("id").and_then(Value::as_str) {
            Some(id) => id.to_string(),
            None => format!(
                "{:013}-{}",
                machine.clock.now_ms().max(0),
                machine.random.token(6)
            ),
        };
        let resume = params.get("resume").filter(|given| **given != Value::Null);
        let main = params
            .get("agents")
            .and_then(Value::as_array)
            .and_then(|agents| agents.first());
        let config = params.get("config").cloned().unwrap_or(Value::Null);
        Ok(Setup {
            id,
            root,
            config: chosen(config, main.unwrap_or(&Value::Null)),
            resumed: resume.map(resumed).transpose()?,
            metadata: resume
                .and_then(|resume| resume.get("metadata"))
                .filter(|metadata| metadata.as_object().is_some())
                .cloned()
                .unwrap_or(Value::Object(Vec::new())),
            attended: params.get("attended") == Some(&Value::Bool(true)),
            telemetry: None,
        })
    }
}

pub(crate) struct Worker {
    pub(crate) machine: Arc<Machine>,
    pub(crate) link: Arc<Link>,
    pub(crate) cancelled: Arc<AtomicBool>,
    pub(crate) spans: Inbox,
    pub(crate) steering: Arc<Steering>,
}

type Ready = Sender<Result<String, String>>;

impl Worker {
    pub(crate) fn start(
        self,
        parts: Parts<'static>,
        setup: Setup,
    ) -> Result<(String, Opened), String> {
        let cancelled = Arc::clone(&self.cancelled);
        let spans = Arc::clone(&self.spans);
        let steering = Arc::clone(&self.steering);
        let link = Arc::clone(&self.link);
        let (jobs, inbox) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let closing = Arc::new(AtomicBool::new(false));
        let shut = Arc::clone(&closing);
        thread::spawn(move || self.run(parts, setup, (&inbox, &shut), &ready));
        let id = started
            .recv()
            .map_err(|_| "the session stopped while opening; open it again".to_string())??;
        let opened = Opened {
            jobs: Mutex::new(jobs),
            closing,
            cancelled,
            spans,
            steering,
            link,
        };
        Ok((id, opened))
    }

    fn run(
        self,
        parts: Parts<'static>,
        setup: Setup,
        (jobs, closing): (&Jobs, &Arc<AtomicBool>),
        ready: &Ready,
    ) {
        let nothing = Nothing;
        let front = front::Remote {
            link: Arc::clone(&self.link),
            cancelled: Arc::clone(&self.cancelled),
            closing: Arc::clone(closing),
            attended: setup.attended,
            window: AtomicU64::new(0),
            steering: Arc::clone(&self.steering),
        };
        let http = self.machine.http.as_ref();
        let exporter = setup
            .telemetry
            .clone()
            .map(|kept| Exporter::new(kept, http));
        let gathered = exporter.as_ref().map(|exporter| Gathered {
            tracer: exporter,
            inbox: Arc::clone(&self.spans),
        });
        let host = Host {
            config: Some(setup.config.clone()),
            front: &front,
            http,
            clock: self.machine.clock.as_ref(),
            random: self.machine.random.as_ref(),
            tracer: gathered.as_ref().map(|gathered| gathered as &dyn Tracer),
            platform: self.machine.platform.clone(),
            root: setup.root.clone(),
            lent: harness::Lent {
                files: &nothing,
                shell: &nothing,
                vault: &nothing,
                browser: &nothing,
                callback: &nothing,
            },
        };
        let opened = Session::open_as(parts, &host, &setup.id, setup.resumed, setup.metadata);
        let mut session = match opened {
            Ok(session) => session,
            Err(problem) => {
                let _ = ready.send(Err(problem));
                return;
            }
        };
        let _ = ready.send(Ok(session.id().to_string()));
        let closing = seat::serve(&mut session, &front, (jobs, closing));
        drop(session);
        if let Some(reply) = closing {
            let _ = reply.send(Ok(Value::Null));
        }
    }
}
