use crate::hub::Hub;
use json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

fn answered(hub: &Hub, socket: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(socket.try_clone()?);
    let mut writer = socket;
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let target = first.split(' ').nth(1).unwrap_or_default().to_string();
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let line = line.trim().to_ascii_lowercase();
        if line.is_empty() {
            break;
        }
        if let Some(size) = line.strip_prefix("content-length:") {
            length = size.trim().parse().unwrap_or(0);
        }
        if line.starts_with("expect:") {
            writer.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        }
    }
    let mut bytes = vec![0; length];
    reader.read_exact(&mut bytes)?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let what = path.rsplit('/').next().unwrap_or_default();
    let asked = match query.is_empty() {
        true => json::parse(&String::from_utf8_lossy(&bytes)).unwrap_or(Value::Null),
        false => {
            let pairs = query.split('&').filter_map(|pair| pair.split_once('='));
            let each = pairs.map(|(name, value)| match value.parse::<f64>() {
                Ok(number) if name == "from" => (name.to_string(), Value::Number(number)),
                _ => (name.to_string(), Value::String(value.to_string())),
            });
            Value::Object(each.collect())
        }
    };
    let (status, told) = hub.answer(what, ("l", &asked), &bytes);
    let told = told.to_json();
    write!(
        writer,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{told}",
        told.len()
    )
}

pub fn bridged(hub: &Hub) -> std::io::Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = format!("http://{}", listener.local_addr()?);
    let hub = hub.clone();
    std::thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            let hub = hub.clone();
            std::thread::spawn(move || answered(&hub, socket));
        }
    });
    Ok(address)
}
