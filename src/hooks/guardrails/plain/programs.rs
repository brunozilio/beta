use super::git::short_has;

const READS: [&str; 37] = [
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
    "jq",
    "od",
    "hexdump",
    "strings",
    "which",
    "type",
    "uname",
    "whoami",
    "true",
];
const ECHOES: [&str; 2] = ["echo", "printf"];
const FIND_ACTS: [&str; 9] = [
    "-exec", "-execdir", "-ok", "-okdir", "-delete", "-fprint", "-fprint0", "-fprintf", "-fls",
];
const FD_ACTS: [&str; 4] = ["-x", "-X", "--exec", "--exec-batch"];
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
const GH_WRITES: [&str; 3] = ["--web", "-w", "--output"];

pub fn reads(program: &str, words: &[&str]) -> bool {
    match program {
        "find" => !words.iter().any(|word| FIND_ACTS.contains(word)),
        "fd" => !words
            .iter()
            .any(|word| FD_ACTS.iter().any(|act| word.starts_with(act))),
        "rg" => !words.iter().any(|word| word.starts_with("--pre")),
        "sort" | "tree" => !words.iter().any(|word| short_has(word, "o")),
        "file" => !words
            .iter()
            .any(|word| short_has(word, "C") || *word == "--compile"),
        "uniq" => words.iter().filter(|word| !word.starts_with('-')).count() <= 1,
        "date" => words.iter().all(|word| word.starts_with('+')),
        "command" => matches!(words, ["-v" | "-V", _, ..]),
        "cd" => words.len() <= 1,
        "sed" => sed(words),
        "env" => words.iter().all(|word| matches!(*word, "-0" | "--null")),
        "printenv" => true,
        "docker" => docker(words),
        _ if matches!(words, ["--version"] | ["version"]) => !program.contains('/'),
        _ => READS.contains(&program) || ECHOES.contains(&program),
    }
}

pub fn gh(words: &[&str]) -> bool {
    if words.iter().any(|word| GH_WRITES.contains(word)) {
        return false;
    }
    match words {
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
const XARGS_VALUES: [&str; 8] = ["-n", "-I", "-L", "-P", "-d", "-s", "-E", "-a"];

fn docker(words: &[&str]) -> bool {
    match words {
        [verb, ..] if DOCKER.contains(verb) => true,
        [group, "ls" | "inspect", ..] => DOCKER_GROUPS.contains(group),
        _ => false,
    }
}

pub fn xargs<'a>(words: &'a [&'a str]) -> Option<&'a [&'a str]> {
    let mut at = 0;
    while let Some(word) = words.get(at) {
        if !word.starts_with('-') {
            return Some(&words[at..]);
        }
        at += if XARGS_VALUES.contains(word) { 2 } else { 1 };
    }
    None
}
