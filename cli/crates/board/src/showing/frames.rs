pub(crate) const EXIT: &str = "exit status ";
pub(super) const PRINTED: &str = "; it printed this before:";
pub(super) const NOTE: &str = "... only the first and last lines were kept";
pub(super) const LAST: &str = "... the last lines:";
pub(super) const COUNTED: &str = "... ";
pub(super) const MARKED: &str = " of them look like errors:";
pub(super) const LEFT: &str = " left out here";
const FRAMES: [&str; 18] = [
    "Started ",
    EXIT,
    "exited with status ",
    "the command timed out after ",
    "the person interrupted the command",
    "(no output)",
    "(no new output)",
    "(the file has ",
    "Read the image ",
    "No matches for ",
    "No files found",
    "No results for ",
    "This shell has no pipefail",
    "Background script ",
    "Script #",
    "The script runner stopped",
    NOTE,
    LAST,
];

pub(super) fn frame(line: &str) -> bool {
    let counted = line.strip_prefix(COUNTED);
    let counted = counted.is_some_and(|rest| rest.starts_with(|each: char| each.is_ascii_digit()));
    counted || FRAMES.iter().any(|frame| line.starts_with(frame))
}
