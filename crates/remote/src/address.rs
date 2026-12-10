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

pub fn pairing(host: &str, port: u16, key: &str, name: &str) -> String {
    format!(
        "beta://remote?host={}&port={port}&key={key}&name={}",
        escape(host),
        escape(name)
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
mod tests {
    use super::*;

    #[test]
    fn the_pairing_link_escapes_the_name() {
        let link = pairing("10.0.0.5", 47476, "ab", "Mac · super-ui");
        assert_eq!(
            link,
            "beta://remote?host=10.0.0.5&port=47476&key=ab&name=Mac%20%C2%B7%20super-ui"
        );
    }

    #[test]
    fn a_query_value_is_found_by_its_name() {
        assert_eq!(query("a=1&key=xyz", "key"), Some("xyz"));
        assert_eq!(query("a=1", "key"), None);
    }
}
