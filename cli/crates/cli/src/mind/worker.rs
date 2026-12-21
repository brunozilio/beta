use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;
use think::{Finish, Model, Sampling};

const IDLE: Duration = Duration::from_secs(15 * 60);
const CAPACITY: usize = 131_072;

pub enum Piece {
    Token(u32),
    Done(Finish),
    Failed(String),
}

pub struct Job {
    pub prompt: Vec<u32>,
    pub limit: usize,
    pub sampling: Option<Sampling>,
    pub out: Sender<Piece>,
}

#[derive(Clone)]
pub struct Worker {
    jobs: Sender<Job>,
}

fn seed() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(1, |since| since.as_nanos() as u64 | 1)
}

fn answered(model: &mut Model, job: &Job) -> Result<Finish, String> {
    let sampling = job.sampling.unwrap_or_else(|| model.sampling(seed()));
    let out = &job.out;
    model.reply(&job.prompt, job.limit, sampling, &mut |token| {
        out.send(Piece::Token(token)).is_ok()
    })
}

fn opened(path: &Path, draft: Option<&Path>) -> Result<Model, String> {
    let mut model = Model::open(path, CAPACITY)?;
    if let Some(draft) = draft {
        let _ = model.attach(draft);
    }
    Ok(model)
}

fn work(path: &Path, draft: Option<&Path>, jobs: &Receiver<Job>) {
    let mut model: Option<Model> = None;
    loop {
        let job = match jobs.recv_timeout(IDLE) {
            Ok(job) => job,
            Err(RecvTimeoutError::Timeout) => {
                model = None;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if model.is_none() {
            match opened(path, draft) {
                Ok(opened) => model = Some(opened),
                Err(error) => {
                    let _ = job.out.send(Piece::Failed(error));
                    continue;
                }
            }
        }
        let Some(loaded) = model.as_mut() else {
            continue;
        };
        let piece = match answered(loaded, &job) {
            Ok(finish) => Piece::Done(finish),
            Err(error) => {
                loaded.forget();
                Piece::Failed(error)
            }
        };
        let _ = job.out.send(piece);
    }
}

impl Worker {
    pub fn start(path: PathBuf, draft: Option<PathBuf>) -> Worker {
        let (jobs, taken) = channel();
        thread::spawn(move || work(&path, draft.as_deref(), &taken));
        Worker { jobs }
    }

    pub fn ask(&self, job: Job) -> Result<(), String> {
        self.jobs
            .send(job)
            .map_err(|_| "the local model stopped; start the program again".to_string())
    }
}
