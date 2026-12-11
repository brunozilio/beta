use json::Value;
use sys::tr;

const PRINT: [&str; 2] = ["-p", "--print"];
const MODEL: &str = "--model";
const EFFORT: &str = "--effort";
const MODE: &str = "--permission-mode";
const FORMAT: &str = "--output-format";
const SETTING: &str = "--setting";
const ONLY_WITH_PRINT: [&str; 5] = [MODEL, EFFORT, MODE, FORMAT, SETTING];
const DEFAULT_MODE: &str = "default";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Text,
    Jsonl,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    pub prompt: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub mode: String,
    pub format: Format,
    pub settings: Vec<(String, Value)>,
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

pub fn asked(args: &[String]) -> Result<Option<Asked>, String> {
    if !printing(args) {
        let stray = args.iter().map(|arg| split(arg).0);
        return match stray
            .into_iter()
            .find(|flag| ONLY_WITH_PRINT.contains(flag))
        {
            Some(flag) => Err(tr!("{} works only with -p", flag)),
            None => Ok(None),
        };
    }
    let mut given: Vec<(&str, String)> = Vec::new();
    let mut settings = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let (flag, inline) = split(arg);
        if !PRINT.contains(&flag) && !ONLY_WITH_PRINT.contains(&flag) {
            return Err(tr!(
                "unknown argument {}; with -p use --model, --effort, --permission-mode, --output-format and --setting",
                arg
            ));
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
    let take = |key: &str| {
        let found = given.iter().find(|(known, _)| *known == key);
        found.map(|(_, value)| value.trim().to_string())
    };
    build(
        take(PRINT[0]),
        take(MODEL),
        take(EFFORT),
        take(MODE),
        take(FORMAT),
    )
    .map(|asked| Some(Asked { settings, ..asked }))
}

fn setting(given: &str, earlier: &[(String, Value)]) -> Result<(String, Value), String> {
    let (key, value) = given.split_once('=').ok_or(tr!(
        "--setting takes key=value, such as --setting reminders=false"
    ))?;
    let key = key.trim();
    if !harness::SETTINGS.contains(&key) {
        return Err(tr!(
            "--setting {} is not a setting; use one of: {}",
            key,
            harness::SETTINGS.join(", ")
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
    format: Option<String>,
) -> Result<Asked, String> {
    let prompt = prompt.filter(|prompt| !prompt.is_empty());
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
    let format = match format.as_deref() {
        None | Some("text") => Format::Text,
        Some("jsonl") => Format::Jsonl,
        Some(other) => return Err(tr!("--output-format takes text or jsonl (not {})", other)),
    };
    Ok(Asked {
        prompt,
        model,
        effort,
        mode: mode.unwrap_or_else(|| DEFAULT_MODE.to_string()),
        format,
        settings: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::{Asked, Format, asked};

    fn parsed(args: &[&str]) -> Result<Option<Asked>, String> {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        asked(&args)
    }

    #[test]
    fn without_print_there_is_nothing_to_ask_and_its_flags_are_refused() {
        assert_eq!(parsed(&[]), Ok(None));
        assert_eq!(parsed(&["--resume", "17-abc"]), Ok(None));
        let refused = parsed(&["--model", "claude:claude-opus-5-5"]).unwrap_err();
        assert_eq!(refused, "--model works only with -p");
    }

    #[test]
    fn print_alone_runs_the_prompt_in_the_default_mode_and_prints_text() {
        let asked = parsed(&["-p", "Explain this project"]).unwrap().unwrap();
        assert_eq!(
            asked,
            Asked {
                prompt: "Explain this project".to_string(),
                model: None,
                effort: None,
                mode: "default".to_string(),
                format: Format::Text,
                settings: Vec::new(),
            }
        );
    }

    #[test]
    fn every_flag_is_read_in_any_order_and_with_an_equals_sign() {
        let asked = parsed(&[
            "--output-format=jsonl",
            "--model",
            "claude:claude-opus-5-5",
            "--print",
            "Responda só: ok",
            "--effort",
            "medium",
            "--permission-mode=bypass",
        ]);
        let asked = asked.unwrap().unwrap();
        assert_eq!(asked.prompt, "Responda só: ok");
        assert_eq!(asked.model.as_deref(), Some("claude:claude-opus-5-5"));
        assert_eq!(asked.effort.as_deref(), Some("medium"));
        assert_eq!(asked.mode, "bypass");
        assert_eq!(asked.format, Format::Jsonl);
    }

    #[test]
    fn a_wrong_value_or_argument_says_what_to_pass() {
        let error = |args: &[&str]| parsed(args).unwrap_err();
        assert!(error(&["-p"]).contains("-p needs a value"));
        assert!(error(&["-p", "  "]).contains("the prompt is empty"));
        assert!(error(&["-p", "x", "--effort", "huge"]).contains("low, medium, high"));
        assert!(error(&["-p", "x", "--output-format", "xml"]).contains("text or jsonl"));
        assert!(error(&["-p", "x", "--verbose"]).contains("unknown argument --verbose"));
        assert!(error(&["-p", "x", "--print", "y"]).contains("--print is given twice"));
    }

    #[test]
    fn settings_repeat_read_json_or_plain_text_and_refuse_unknown_keys() {
        let asked = parsed(&[
            "-p",
            "x",
            "--setting",
            "reminders={\"verify\":false}",
            "--setting=advisor=true",
            "--setting",
            "language=Portuguese",
        ]);
        let settings = asked.unwrap().unwrap().settings;
        let shown: Vec<(&str, String)> = settings
            .iter()
            .map(|(key, value)| (key.as_str(), value.to_json()))
            .collect();
        assert_eq!(
            shown,
            [
                ("reminders", r#"{"verify":false}"#.to_string()),
                ("advisor", "true".to_string()),
                ("language", r#""Portuguese""#.to_string()),
            ]
        );
        let error = |args: &[&str]| parsed(args).unwrap_err();
        let unknown = error(&["-p", "x", "--setting", "colour=red"]);
        assert!(unknown.contains("colour is not a setting") && unknown.contains("reminders"));
        assert!(error(&["-p", "x", "--setting", "advisor"]).contains("key=value"));
        let twice = error(&[
            "-p",
            "x",
            "--setting",
            "advisor=true",
            "--setting",
            "advisor=false",
        ]);
        assert!(twice.contains("--setting advisor is given twice"));
        assert!(error(&["--setting", "advisor=true"]).contains("works only with -p"));
    }
}
