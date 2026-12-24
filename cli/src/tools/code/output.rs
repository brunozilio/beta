use super::script::{Ran, Stop};
use sdk::{Image, Output};

const PART_CHARS: usize = 30_000;
const CUT_HINT: &str = "return less: count, filter or slice inside the script, or keep the value in a variable and return part of it in the next script";
const CANCELLED: &str =
    "the person stopped the script; calls it finished stay done and its kept values are gone";

pub(super) fn stopped(stop: Stop) -> String {
    match stop {
        Stop::Cancelled => CANCELLED.to_string(),
        Stop::Broken(error) => format!(
            "the script runner stopped ({error}); kept values are gone, run the script again"
        ),
    }
}

fn part(tag: &str, text: &str) -> String {
    format!(
        "<{tag}>\n{}\n</{tag}>",
        sdk::cut(text, PART_CHARS, CUT_HINT)
    )
}

fn wrapped(parts: &[String]) -> String {
    format!("<repl-output>\n{}\n</repl-output>", parts.join("\n"))
}

pub(super) fn rendered(ran: &Ran) -> (String, bool) {
    let mut parts = Vec::new();
    if !ran.logs.is_empty() {
        parts.push(part("log", &ran.logs.join("\n")));
    }
    if let Some(error) = &ran.error {
        parts.push(part("error", error));
        return (wrapped(&parts), true);
    }
    let result = ran.result.as_deref().unwrap_or("undefined");
    parts.push(part("result", result));
    (wrapped(&parts), false)
}

pub(super) fn receipt(id: u64, ms: u64) -> String {
    wrapped(&[part(
        "receipt",
        &format!(
            "Script #{id} ran past {ms} milliseconds of its own and moved to the background, where it runs for up to two hours; do not send it again, that would run it twice. Its tool calls wait until you call REPL again (any code, such as `null`), and its result comes with your next message or REPL call."
        ),
    )])
}

pub(super) fn joined(
    earlier: Vec<String>,
    (text, failed): (String, bool),
    seen: Vec<Image>,
) -> Result<Output, String> {
    let all = earlier
        .into_iter()
        .chain(std::iter::once(text))
        .collect::<Vec<_>>()
        .join("\n\n");
    match failed {
        true => Err(all),
        false => Ok(Output {
            text: all,
            images: seen,
        }),
    }
}
