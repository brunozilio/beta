use sdk::ports::Http;
use std::net::{IpAddr, Ipv6Addr, ToSocketAddrs};

const LONGEST: usize = 64 * 1024;
const PRIVATE: &str = "that client's document is not on a public address";

pub struct Documents;

fn public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [first, second, ..] = ip.octets();
            let shared = first == 100 && (64..128).contains(&second);
            let kept = first == 0 || first >= 224 || (first == 198 && (18..20).contains(&second));
            let near = ip.is_loopback() || ip.is_private() || ip.is_link_local();
            !(near || shared || kept)
        }
        IpAddr::V6(ip) => reaches(ip),
    }
}

fn reaches(ip: Ipv6Addr) -> bool {
    ip.segments()[0] & 0xe000 == 0x2000
}

fn place(url: &str) -> Option<(String, u16)> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?']).next()?;
    if host.contains(['@', '[']) {
        return None;
    }
    match host.split_once(':') {
        Some((name, port)) => Some((name.to_string(), port.parse().ok()?)),
        None => Some((host.to_string(), 443)),
    }
}

impl web::Documents for Documents {
    fn read(&self, url: &str) -> Result<String, String> {
        let place = place(url).ok_or(PRIVATE)?;
        let found = place
            .to_socket_addrs()
            .map_err(|error| format!("cannot find the client's document: {error}"))?;
        let found: Vec<IpAddr> = found.map(|each| each.ip()).collect();
        if found.is_empty() || !found.into_iter().all(public) {
            return Err(PRIVATE.to_string());
        }
        let headers = [("Accept".to_string(), "application/json".to_string())];
        let reply = local::http::Http.get(url, &headers)?;
        match reply.status == 200 && reply.body.len() <= LONGEST {
            true => Ok(reply.body),
            false => Err("the client's document could not be read".to_string()),
        }
    }
}

#[cfg(test)]
mod tests;
