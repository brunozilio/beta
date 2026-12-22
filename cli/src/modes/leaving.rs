use crate::hooks::guardrails::commands::{all, base, launched, verb};
use crate::hooks::guardrails::protected;

const OUTSIDE: [&str; 41] = [
    "gh",
    "glab",
    "hub",
    "ssh",
    "scp",
    "sftp",
    "rsync",
    "ftp",
    "telnet",
    "nc",
    "ncat",
    "netcat",
    "socat",
    "sendmail",
    "aws",
    "gcloud",
    "gsutil",
    "az",
    "doctl",
    "kubectl",
    "helm",
    "terraform",
    "tofu",
    "pulumi",
    "ansible",
    "ansible-playbook",
    "docker",
    "podman",
    "vercel",
    "netlify",
    "fly",
    "flyctl",
    "heroku",
    "wrangler",
    "firebase",
    "serverless",
    "railway",
    "twine",
    "semantic-release",
    "git-lfs",
    "agent-run",
];
const FETCHERS: [&str; 5] = ["curl", "wget", "http", "https", "xh"];
const HERE: [&str; 4] = ["localhost", "127.0.0.1", "0.0.0.0", "[::1]"];
const RUNNERS: [&str; 5] = ["npx", "bunx", "pnpx", "uvx", "pipx"];
const BUILDERS: [&str; 22] = [
    "npm", "pnpm", "yarn", "bun", "deno", "npx", "lerna", "nx", "turbo", "cargo", "gem", "bundle",
    "rake", "poetry", "uv", "mvn", "mvnw", "gradle", "gradlew", "dotnet", "make", "just",
];
const SENDS: [&str; 10] = [
    "deploy",
    "deliver",
    "publish",
    "unpublish",
    "release",
    "push",
    "login",
    "adduser",
    "promote",
    "rollback",
];
const PUSHES: [&str; 3] = ["push", "send-email", "send-pack"];
const PASSED: [&str; 4] = ["exec", "run", "dlx", "x"];
const KEYS: [&str; 9] = [
    "TOKEN",
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "CREDENTIAL",
    "API_KEY",
    "APIKEY",
    "ACCESS_KEY",
    "PRIVATE_KEY",
];

fn raw(command: &str) -> Vec<String> {
    let joined = command.replace("\\\n", " ");
    let part = |each: char| !(each.is_alphanumeric() || "_./-:@+~".contains(each));
    let words = joined.split(part).filter(|word| !word.is_empty());
    words.map(str::to_string).collect()
}

fn sends(word: &str) -> bool {
    let word = word.to_lowercase();
    let mut pieces = word.split([':', '-', '_', '.']);
    pieces.any(|piece| SENDS.contains(&piece))
}

fn pushes(rest: &[String]) -> bool {
    let verb = verb(rest).unwrap_or_default();
    let nested = ["subtree", "lfs", "svn"].contains(&verb);
    PUSHES.contains(&verb) || (nested && rest.iter().any(|word| word == "push"))
}

fn built(name: &str, rest: &[String]) -> bool {
    let given = rest.iter().take_while(|word| *word != "--");
    let mut given = given.filter(|word| !word.starts_with('-') && !word.contains('/'));
    given.any(|word| sends(word) && !(name == "cargo" && word == "release"))
}

fn fetches(rest: &[String]) -> bool {
    let bare = |word: &str| {
        let word = word.split_once("://").map_or(word, |(_, rest)| rest);
        let host = word.split(['/', '?']).next().unwrap_or_default();
        let known = |here: &&str| {
            let port = host.strip_prefix(*here);
            port.is_some_and(|port| port.is_empty() || port.starts_with(':'))
        };
        HERE.iter().any(known)
    };
    let named = rest.iter().filter(|word| !word.starts_with('-'));
    let hosts = named.filter(|word| {
        let file = word.starts_with(['/', '.', '{', '@']) || word.contains(' ');
        word.contains("://") || bare(word) || (word.contains('.') && !file)
    });
    let hosts: Vec<bool> = hosts.map(|word| bare(word)).collect();
    hosts.is_empty() || !hosts.iter().all(|here| *here)
}

fn away(name: &str, rest: &[String]) -> bool {
    match name {
        "git" => pushes(rest),
        name if OUTSIDE.contains(&name) => true,
        name if FETCHERS.contains(&name) => fetches(rest),
        name if BUILDERS.contains(&name) && built(name, rest) => true,
        name => !BUILDERS.contains(&name) && sends(name),
    }
}

fn run<'a>(name: &str, rest: &'a [String]) -> Option<(&'a str, &'a [String])> {
    if !RUNNERS.contains(&name) && !BUILDERS.contains(&name) {
        return None;
    }
    let named = |word: &String| !word.starts_with('-') && !PASSED.contains(&word.as_str());
    let at = rest.iter().position(named)?;
    let program = base(&rest[at]);
    let program = program.split_once('@').map_or(program, |(name, _)| name);
    Some((program, &rest[at + 1..]))
}

fn started(words: &[String]) -> bool {
    let found = launched(words).into_iter();
    let after = words.iter().enumerate();
    let after = after.filter(|(_, word)| ["-exec", "-execdir", "-ok"].contains(&word.as_str()));
    let after = after.filter_map(|(at, _)| Some((base(words.get(at + 1)?), &words[at + 2..])));
    let mut whole = found.chain(after);
    whole.any(|(name, rest)| {
        away(name, rest) || run(name, rest).is_some_and(|(name, rest)| away(name, rest))
    })
}

fn credential(word: &str) -> bool {
    let protects = protected(word.trim_end_matches(['.', ':']));
    let word = word.trim_matches(['.', ':', '-']);
    let named = word
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    protects || (named && KEYS.iter().any(|key| word.contains(key)))
}

pub(super) fn leaves(command: &str) -> bool {
    let raw = raw(command);
    let hidden = raw.iter().enumerate().any(|(at, word)| {
        let rest = &raw[at + 1..];
        (base(word) == "git" && pushes(rest)) || base(word) == "agent-run"
    });
    hidden
        || raw.iter().any(|word| credential(word))
        || all(command).iter().any(|words| started(words))
}

#[cfg(test)]
mod tests;
