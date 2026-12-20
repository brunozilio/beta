use crate::hooks::guardrails::commands::{all, launched, verb};

const ADDRESSES: [&str; 3] = ["://", "/dev/tcp/", "/dev/udp/"];
const SENDERS: [&str; 33] = [
    "curl", "wget", "nc", "ncat", "netcat", "socat", "telnet", "ssh", "scp", "sftp", "rsync",
    "ftp", "lftp", "http", "https", "xh", "aria2c", "openssl", "aws", "gh", "glab", "gcloud", "az",
    "kubectl", "helm", "mail", "mailx", "sendmail", "dig", "nslookup", "host", "ping", "tftp",
];
const VERBS: [(&str, &[&str]); 5] = [
    (
        "git",
        &[
            "push",
            "fetch",
            "pull",
            "clone",
            "ls-remote",
            "remote",
            "submodule",
            "send-email",
        ],
    ),
    ("docker", &["login", "push", "pull"]),
    ("podman", &["login", "push", "pull"]),
    ("npm", &["publish", "login", "adduser"]),
    ("cargo", &["publish", "login"]),
];

pub fn sends(name: &str, rest: &[String]) -> bool {
    let spoken = |(program, verbs): &(&str, &[&str])| {
        *program == name && verb(rest).is_some_and(|verb| verbs.contains(&verb))
    };
    SENDERS.contains(&name) || VERBS.iter().any(spoken)
}

pub fn reached(command: &str) -> Option<String> {
    let sender = all(command).iter().find_map(|words| {
        let found = launched(words)
            .into_iter()
            .find(|(name, rest)| sends(name, rest));
        found.map(|(name, _)| name.to_string())
    });
    let address = || {
        let found = ADDRESSES.iter().find(|address| command.contains(**address));
        found.map(|_| "an address in the command".to_string())
    };
    sender.or_else(address)
}

#[cfg(test)]
mod tests;
