use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

mod admission;
pub mod files;
mod request;
mod responder;

use admission::{Admission, Admitted};
pub use request::Request;
use request::{MAX_HEAD, Patience, read_request};
pub use responder::Responder;
use responder::Stage;

const IDLE: Duration = Duration::from_secs(30);
const LINGER: Duration = Duration::from_millis(500);
const LINGERS: u32 = 4;
const POLL: Duration = Duration::from_millis(200);
const BUSY: &str = "the server is busy reading other requests; try again soon";
const LIMITS: Limits = Limits {
    patience: Patience {
        idle: IDLE,
        head: Duration::from_secs(10),
        whole: Duration::from_secs(60),
    },
    readers: 128,
    each: 16,
};

pub type Handler = Arc<dyn Fn(&Request, &mut Responder) -> Result<(), String> + Send + Sync>;

type Job = (Request, Responder);
type Queue = Mutex<Receiver<Job>>;

#[derive(Clone, Copy)]
struct Limits {
    patience: Patience,
    readers: usize,
    each: usize,
}

pub struct Server {
    pub port: u16,
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl Server {
    pub fn stop(self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect_timeout(&self.address, IDLE);
        self.wait();
    }

    pub fn wait(self) {
        for thread in self.threads {
            let _ = thread.join();
        }
    }
}

pub fn serve(address: &str, workers: usize, handler: Handler) -> Result<Server, String> {
    serve_within(address, workers, handler, LIMITS)
}

fn serve_within(
    address: &str,
    workers: usize,
    handler: Handler,
    limits: Limits,
) -> Result<Server, String> {
    let listener = TcpListener::bind(address)
        .map_err(|e| format!("cannot listen on {address}: {e}. Pick a free address."))?;
    let bound = listener
        .local_addr()
        .map_err(|e| format!("cannot read the address of {address}: {e}"))?;
    let stop = Arc::new(AtomicBool::new(false));
    let (sender, receiver) = sync_channel::<Job>(0);
    let queue = Arc::new(Mutex::new(receiver));
    let mut threads: Vec<JoinHandle<()>> = (0..workers.max(1))
        .map(|_| {
            let (queue, stop, handler) = (queue.clone(), stop.clone(), handler.clone());
            thread::spawn(move || work(&queue, &stop, &handler))
        })
        .collect();
    let stopping = stop.clone();
    threads.push(thread::spawn(move || {
        welcome(&listener, &stopping, &sender, limits)
    }));
    Ok(Server {
        port: bound.port(),
        address: reachable(bound),
        stop,
        threads,
    })
}

fn reachable(bound: SocketAddr) -> SocketAddr {
    let ip = match bound.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    SocketAddr::new(ip, bound.port())
}

fn welcome(listener: &TcpListener, stop: &AtomicBool, queue: &SyncSender<Job>, limits: Limits) {
    let admission = Admission::new(limits.readers, limits.each);
    loop {
        let accepted = listener.accept();
        if stop.load(Ordering::SeqCst) {
            return;
        }
        match accepted {
            Ok((socket, peer)) => match admission.admit(peer.ip()) {
                Some(admitted) => read(socket, peer.ip(), admitted, queue.clone(), limits),
                None => turn_away(socket),
            },
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn read(
    socket: TcpStream,
    peer: IpAddr,
    admitted: Admitted,
    queue: SyncSender<Job>,
    limits: Limits,
) {
    let _ = thread::Builder::new().spawn(move || {
        let _reading = admitted;
        if let Some(job) = take(socket, peer, limits.patience) {
            let _ = queue.send(job);
        }
    });
}

fn turn_away(socket: TcpStream) {
    if socket.set_nonblocking(true).is_ok() {
        let mut responder = Responder {
            socket,
            stage: Stage::Waiting,
        };
        let _ = responder.text(503, BUSY);
    }
}

fn take(socket: TcpStream, peer: IpAddr, patience: Patience) -> Option<Job> {
    let timed = socket
        .set_read_timeout(Some(IDLE))
        .and_then(|_| socket.set_write_timeout(Some(IDLE)));
    if timed.is_err() {
        return None;
    }
    let mut responder = Responder {
        socket,
        stage: Stage::Waiting,
    };
    match read_request(&mut responder.socket, peer, patience) {
        Ok(request) => Some((request, responder)),
        Err(refusal) => {
            let _ = responder.text(refusal.status, &refusal.text);
            drain(&mut responder.socket);
            None
        }
    }
}

fn work(queue: &Queue, stop: &AtomicBool, handler: &Handler) {
    while !stop.load(Ordering::SeqCst) {
        let job = queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .recv_timeout(POLL);
        match job {
            Ok((request, responder)) => answer(&request, responder, handler),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn answer(request: &Request, mut responder: Responder, handler: &Handler) {
    match handler(request, &mut responder) {
        Ok(()) if responder.stage == Stage::Waiting => {
            let _ = responder.text(500, "the server sent no reply; report this");
        }
        Ok(()) => {
            let _ = responder.end();
        }
        Err(text) if responder.stage == Stage::Waiting => {
            let _ = responder.text(500, &text);
            drain(&mut responder.socket);
        }
        Err(_) => {}
    }
}

fn drain(socket: &mut TcpStream) {
    if socket.shutdown(Shutdown::Write).is_err() {
        return;
    }
    let mut buffer = [0u8; 4096];
    let mut left = MAX_HEAD * 4;
    let until = Instant::now() + LINGER * LINGERS;
    while left > 0 {
        let wait = until.saturating_duration_since(Instant::now()).min(LINGER);
        if wait.is_zero() || socket.set_read_timeout(Some(wait)).is_err() {
            return;
        }
        match socket.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(n) => left = left.saturating_sub(n),
        }
    }
}

#[cfg(test)]
mod tests;
