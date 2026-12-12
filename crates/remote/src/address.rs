use std::net::UdpSocket;
use std::process::Command;

const PROBE: &str = "192.0.2.1:9";

pub fn lan() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect(PROBE).ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then(|| ip.to_string())
}

pub fn computer() -> String {
    let named = Command::new("scutil")
        .args(["--get", "ComputerName"])
        .output();
    let named = named.ok().filter(|output| output.status.success());
    let named = named.map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string());
    named
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "This computer".to_string())
}

pub fn pairing(host: &str, port: u16, key: &str) -> String {
    format!(
        "{}://r?h={}&p={port}&k={key}",
        sys::brand::name(),
        escape(host)
    )
}

fn escape(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn query<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value)
}

#[cfg(test)]
mod tests;
