const QUIET: [&str; 3] = ["2>&1", ">/dev/null", "> /dev/null"];
const WRITES: [&str; 11] = [
    ">",
    "sed -i",
    "perl -i",
    "rm ",
    "mv ",
    "cp ",
    "tee ",
    "truncate",
    "dd ",
    "git checkout",
    "git restore",
];

pub fn writes(command: &str) -> bool {
    let mut plain = command.to_string();
    for quiet in QUIET {
        plain = plain.replace(quiet, "");
    }
    WRITES.iter().any(|write| plain.contains(write))
}

#[cfg(test)]
mod tests;
