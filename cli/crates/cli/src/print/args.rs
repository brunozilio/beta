use json::Value;
use remote::audit::By;
use words::tr;

const PRINT: [&str; 2] = ["-p", "--print"];
const MODEL: &str = "--model";
const EFFORT: &str = "--effort";
const MODE: &str = "--permission-mode";
const FORMAT: &str = "--output-format";
const SETTING: &str = "--setting";
const TRUST: &str = "--trust-workspace";
const AGENT: &str = "--agent";
const INPUT: &str = "--input-format";
const RESUME: &str = "--resume";
const BY: &str = "--by";
const ONLY_WITH_PRINT: [&str; 9] = [
    MODEL, EFFORT, MODE, FORMAT, SETTING, TRUST, AGENT, INPUT, BY,
];
const DEFAULT_MODE: &str = "default";
const OWN: [&str; 4] = [
    builtin::hooks::language::LANGUAGE_KEY,
    builtin::hooks::reminders::REMINDERS,
    builtin::hooks::timely::KEY,
    builtin::tools::advisor::ADVISOR_KEY,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Text,
    Jsonl,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Asked {
    pub prompt: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub mode: String,
    pub format: Format,
    pub settings: Vec<(String, Value)>,
    pub trusting: bool,
    pub agent: Option<String>,
    pub input: Format,
    pub resume: Option<String>,
    pub by: Option<By>,
}

fn split(arg: &str) -> (&str, Option<&str>) {
    match arg.split_once('=') {
        Some((flag, value)) if flag.starts_with("--") => (flag, Some(value)),
        _ => (arg, None),
    }
}

fn printing(args: &[String]) -> bool {
    args.iter().any(|arg| PRINT.contains(&split(arg).0))
}

fn stray(args: &[String]) -> Result<Option<Asked>, String> {
    let mut flags = args.iter().map(|arg| split(arg).0);
    match flags.find(|flag| ONLY_WITH_PRINT.contains(flag)) {
        Some(flag) => Err(tr!("{} works only with -p", flag)),
        None => Ok(None),
    }
}

pub fn asked(args: &[String]) -> Result<Option<Asked>, String> {
    if !printing(args) {
        return stray(args);
    }
    let mut given: Vec<(&str, String)> = Vec::new();
    let mut settings = Vec::new();
    let mut trusting = false;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let (flag, inline) = split(arg);
        if !PRINT.contains(&flag) && !ONLY_WITH_PRINT.contains(&flag) && flag != RESUME {
            return Err(tr!(
                "unknown argument {}; with -p use --model, --effort, --permission-mode, --output-format, --input-format, --resume, --setting, --trust-workspace and --agent",
                arg
            ));
        }
        if flag == TRUST {
            trusting = switched(inline)?;
            continue;
        }
        let value = match inline {
            Some(value) => value.to_string(),
            None => rest
                .next()
                .cloned()
                .ok_or(tr!("{} needs a value after it", flag))?,
        };
        let key = if PRINT.contains(&flag) {
            PRINT[0]
        } else {
            flag
        };
        if key == SETTING {
            settings.push(setting(&value, &settings)?);
            continue;
        }
        if given.iter().any(|(known, _)| *known == key) {
            return Err(tr!("{} is given twice", flag));
        }
        given.push((key, value));
    }
    finished(&given, settings, trusting)
}

fn finished(
    given: &[(&str, String)],
    settings: Vec<(String, Value)>,
    trusting: bool,
) -> Result<Option<Asked>, String> {
    let take = |key: &str| {
        let found = given.iter().find(|(known, _)| *known == key);
        found.map(|(_, value)| value.trim().to_string())
    };
    let format = format(take(FORMAT).as_deref())?;
    let input = input(take(INPUT).as_deref(), format)?;
    let prompt = take(PRINT[0]).filter(|prompt| !prompt.is_empty() || input == Format::Jsonl);
    let by = take(BY).map(|given| by(&given)).transpose()?;
    build(prompt, take(MODEL), take(EFFORT), take(MODE), format).map(|asked| {
        Some(Asked {
            settings,
            trusting,
            agent: take(AGENT).filter(|agent| !agent.is_empty()),
            input,
            resume: take(RESUME).filter(|id| !id.is_empty()),
            by,
            ..asked
        })
    })
}

fn by(given: &str) -> Result<By, String> {
    let read = json::parse(given).ok().and_then(|value| By::read(&value));
    read.ok_or_else(|| "--by takes who is asking, as JSON with id, name, role and via".to_string())
}

fn input(given: Option<&str>, output: Format) -> Result<Format, String> {
    match given {
        None | Some("text") => Ok(Format::Text),
        Some("jsonl") if output == Format::Jsonl => Ok(Format::Jsonl),
        Some("jsonl") => Err(tr!("--input-format jsonl needs --output-format jsonl").to_string()),
        Some(other) => Err(tr!("--input-format takes text or jsonl (not {})", other)),
    }
}

fn format(given: Option<&str>) -> Result<Format, String> {
    match given {
        None | Some("text") => Ok(Format::Text),
        Some("jsonl") => Ok(Format::Jsonl),
        Some(other) => Err(tr!("--output-format takes text or jsonl (not {})", other)),
    }
}

fn switched(inline: Option<&str>) -> Result<bool, String> {
    match inline {
        None | Some("true") => Ok(true),
        Some("false") => Ok(false),
        Some(other) => Err(tr!("--trust-workspace takes true or false (not {})", other)),
    }
}

fn setting(given: &str, earlier: &[(String, Value)]) -> Result<(String, Value), String> {
    let (key, value) = given.split_once('=').ok_or(tr!(
        "--setting takes key=value, such as --setting reminders=false"
    ))?;
    let key = key.trim();
    let tiers = builtin::agents::choices::KEYS.iter();
    let known = harness::SETTINGS.iter().chain(&builtin::signin::KEYS);
    let known = known.chain(&builtin::store::KEYS);
    let known = known.chain(&[builtin::styles::KEY]);
    let known = known.chain(&OWN).chain(tiers);
    let role = builtin::agents::choices::role_key(key);
    if !role && !known.clone().any(|known| *known == key) {
        let known: Vec<&str> = known.copied().collect();
        return Err(tr!(
            "--setting {} is not a setting; use one of: {}",
            key,
            known.join(", ")
        ));
    }
    if earlier.iter().any(|(known, _)| known == key) {
        return Err(tr!("--setting {} is given twice", key));
    }
    let value = json::parse(value).unwrap_or_else(|_| Value::String(value.to_string()));
    Ok((key.to_string(), value))
}

fn build(
    prompt: Option<String>,
    model: Option<String>,
    effort: Option<String>,
    mode: Option<String>,
    format: Format,
) -> Result<Asked, String> {
    let prompt = prompt.ok_or(tr!(
        "the prompt is empty; write what the agent should do after -p"
    ))?;
    if let Some(effort) = effort
        .as_deref()
        .filter(|effort| !commands::EFFORTS.contains(effort))
    {
        return Err(tr!(
            "--effort takes one of: {} (not {})",
            commands::EFFORTS.join(", "),
            effort
        ));
    }
    Ok(Asked {
        prompt,
        model,
        effort,
        mode: mode.unwrap_or_else(|| DEFAULT_MODE.to_string()),
        format,
        settings: Vec::new(),
        trusting: false,
        agent: None,
        input: Format::Text,
        resume: None,
        by: None,
    })
}

#[cfg(test)]
mod tests;
