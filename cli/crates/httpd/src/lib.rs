use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub mod files;
mod request;
mod responder;

pub use request::Request;
use request::{MAX_HEAD, Refusal, read_request};
pub use responder::Responder;
use responder::Stage;

const IDLE: Duration = Duration::from_secs(30);
const WHOLE: Duration = Duration::from_secs(60);
const LINGER: Duration = Duration::from_millis(500);
const LINGERS: u32 = 4;

pub type Handler = Arc<dyn Fn(&Request, &mut Responder) -> Result<(), String> + Send + Sync>;

pub struct Server {
    pub port: u16,
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
}

impl Server {
    pub fn stop(self) {
        self.stop.store(true, Ordering::SeqCst);
        for _ in &self.workers {
            let _ = TcpStream::connect_timeout(&self.address, IDLE);
        }
        self.wait();
    }

    pub fn wait(self) {
        for worker in self.workers {
            let _ = worker.join();
        }
    }
}

pub fn serve(address: &str, workers: usize, handler: Handler) -> Result<Server, String> {
    serve_within(address, workers, handler, WHOLE)
}

fn serve_within(
    address: &str,
    workers: usize,
    handler: Handler,
    whole: Duration,
) -> Result<Server, String> {
    let listener = TcpListener::bind(address)
        .map_err(|e| format!("cannot listen on {address}: {e}. Pick a free address."))?;
    let bound = listener
        .local_addr()
        .map_err(|e| format!("cannot read the address of {address}: {e}"))?;
    let listener = Arc::new(listener);
    let stop = Arc::new(AtomicBool::new(false));
    let workers = (0..workers.max(1))
        .map(|_| {
            let (listener, stop, handler) = (listener.clone(), stop.clone(), handler.clone());
            thread::spawn(move || work(&listener, &stop, &handler, whole))
        })
        .collect();
    Ok(Server {
        port: bound.port(),
        address: reachable(bound),
        stop,
        workers,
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

fn work(listener: &TcpListener, stop: &AtomicBool, handler: &Handler, whole: Duration) {
    loop {
        let accepted = listener.accept();
        if stop.load(Ordering::SeqCst) {
            return;
        }
        match accepted {
            Ok((socket, _)) => answer(socket, handler, whole),
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn answer(socket: TcpStream, handler: &Handler, whole: Duration) {
    let timed = socket
        .set_read_timeout(Some(IDLE))
        .and_then(|_| socket.set_write_timeout(Some(IDLE)));
    if timed.is_err() {
        return;
    }
    let mut responder = Responder {
        socket,
        stage: Stage::Waiting,
    };
    let outcome = read_request(&mut responder.socket, (IDLE, whole)).and_then(|request| {
        handler(&request, &mut responder).map_err(|text| Refusal { status: 500, text })
    });
    match outcome {
        Ok(()) if responder.stage == Stage::Waiting => {
            let _ = responder.text(500, "the server sent no reply; report this");
        }
        Ok(()) => {
            let _ = responder.end();
        }
        Err(refusal) if responder.stage == Stage::Waiting => {
            let _ = responder.text(refusal.status, &refusal.text);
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
