use super::flags::{abbreviates, short_has};

const READS: [&str; 36] = [
    "ls",
    "cat",
    "head",
    "tail",
    "wc",
    "grep",
    "egrep",
    "fgrep",
    "pwd",
    "stat",
    "du",
    "cut",
    "cmp",
    "diff",
    "shasum",
    "sha1sum",
    "sha256sum",
    "sha512sum",
    "md5",
    "md5sum",
    "cksum",
    "realpath",
    "readlink",
    "basename",
    "dirname",
    "nl",
    "tr",
    "column",
    "od",
    "hexdump",
    "strings",
    "which",
    "type",
    "uname",
    "whoami",
    "true",
];
pub(super) const ECHOES: [&str; 2] = ["echo", "printf"];
const JQ_LOADS: [&str; 5] = ["env", "import", "include", "--from-file", "--library-path"];
const FIND_ACTS: [&str; 9] = [
    "-exec", "-execdir", "-ok", "-okdir", "-delete", "-fprint", "-fprint0", "-fprintf", "-fls",
];
const GH: [(&str, &[&str]); 9] = [
    ("pr", &["list", "view", "checks", "diff", "status"]),
    ("issue", &["list", "view", "status"]),
    ("run", &["list", "view", "watch"]),
    ("release", &["list", "view"]),
    ("repo", &["list", "view"]),
    ("workflow", &["list", "view"]),
    ("label", &["list"]),
    ("cache", &["list"]),
    ("search", &["repos", "issues", "prs", "commits", "code"]),
];
const GH_WRITES: [&str; 2] = ["--web", "--output"];
const VERSIONED: [&str; 6] = ["go", "docker", "kubectl", "cargo", "terraform", "helm"];
pub(super) const XARGS_VALUES: [&str; 8] = ["-n", "-I", "-L", "-P", "-d", "-s", "-E", "-a"];
const XARGS_COUNTS: [&str; 4] = ["-n", "-L", "-P", "-s"];
const XARGS_ALONE: [&str; 8] = [
    "-0",
    "-r",
    "-t",
    "-x",
    "--null",
    "--no-run-if-empty",
    "--verbose",
    "--exit",
];

pub fn reads(program: &str, words: &[&str]) -> bool {
    match program {
        "find" => !words
            .iter()
            .any(|word| FIND_ACTS.contains(word) || *word == "--"),
        "fd" => !words
            .iter()
            .any(|word| short_has(word, "xX") || word.starts_with("--exec")),
        "rg" => !words
            .iter()
            .any(|word| word.starts_with("--pre") || word.starts_with("--hostname-bin")),
        "sort" | "tree" => !words.iter().any(|word| {
            short_has(word, "o")
                || word.starts_with("--o")
                || abbreviates(word, "--compress-program")
        }),
        "file" => !words
            .iter()
            .any(|word| short_has(word, "C") || abbreviates(word, "--compile")),
        "uniq" => uniq(words),
        "date" => words.iter().all(|word| word.starts_with('+')),
        "command" => matches!(words, ["-v" | "-V", _, ..]),
        "cd" => words.len() <= 1,
        "sed" => sed(words),
        "jq" => !words.iter().any(|word| {
            let lower = word.to_lowercase();
            short_has(word, "fL") || JQ_LOADS.iter().any(|name| lower.contains(name))
        }),
        "docker" => docker(words),
        _ if matches!(words, ["--version"]) => known(program),
        _ if matches!(words, ["version"]) => VERSIONED.contains(&program),
        _ => listed(program),
    }
}

fn uniq(words: &[&str]) -> bool {
    let ended = words.iter().position(|word| *word == "--");
    let (options, operands) = words.split_at(ended.unwrap_or(words.len()));
    let named = options
        .iter()
        .filter(|word| **word == "-" || !word.starts_with('-'));
    named.count() + operands.len().saturating_sub(1) <= 1
}

fn listed(program: &str) -> bool {
    READS.contains(&program) || ECHOES.contains(&program)
}

fn known(program: &str) -> bool {
    let named = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-');
    program.starts_with(|c: char| c.is_ascii_alphanumeric()) && program.chars().all(named)
}

pub fn gh(words: &[&str]) -> bool {
    let writes = |word: &&str| GH_WRITES.contains(word) || short_has(word, "w");
    if words.iter().any(writes) {
        return false;
    }
    match words {
        ["version" | "--version"] => true,
        [group, verb, ..] => GH
            .iter()
            .any(|(name, verbs)| name == group && verbs.contains(verb)),
        _ => false,
    }
}

fn sed(words: &[&str]) -> bool {
    let mut quiet = false;
    let mut script = false;
    for word in words {
        match *word {
            "-n" | "--quiet" | "--silent" => quiet = true,
            "-E" | "-r" => {}
            flag if flag.starts_with('-') => return false,
            text if !script => {
                if !printing(text) {
                    return false;
                }
                script = true;
            }
            _ => {}
        }
    }
    quiet && script
}

fn printing(script: &str) -> bool {
    script.split(';').all(|part| {
        part.trim().strip_suffix('p').is_some_and(|range| {
            !range.is_empty()
                && range
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == ',' || c == '$')
        })
    })
}

const DOCKER: [&str; 6] = ["ps", "images", "inspect", "version", "info", "history"];
const DOCKER_GROUPS: [&str; 4] = ["image", "container", "volume", "network"];

fn docker(words: &[&str]) -> bool {
    match words {
        [verb, ..] if DOCKER.contains(verb) => true,
        [group, "ls" | "inspect", ..] => DOCKER_GROUPS.contains(group),
        _ => false,
    }
}

pub fn xargs(words: &[&str]) -> bool {
    let mut at = 0;
    while let Some(word) = words.get(at) {
        if !word.starts_with('-') {
            return listed(word);
        }
        at += match *word {
            flag if XARGS_VALUES.contains(&flag) => 2,
            flag if XARGS_ALONE.contains(&flag) || counted(flag) => 1,
            _ => return false,
        };
    }
    false
}

fn counted(flag: &str) -> bool {
    XARGS_COUNTS.iter().any(|name| {
        flag.strip_prefix(name)
            .is_some_and(|count| !count.is_empty() && count.chars().all(|c| c.is_ascii_digit()))
    })
}
