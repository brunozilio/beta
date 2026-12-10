use super::{Bundle, Runtime};
use json::Value;
use sdk::ports::Shell;

const JAVA_WAIT_MS: u64 = 15_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Installed(String),
    Configured(String),
    Available,
    Missing(String),
}

fn words(entry: &Value) -> Vec<&str> {
    let command = entry.get("command").and_then(Value::as_str);
    let args = entry
        .get("args")
        .and_then(Value::as_array)
        .unwrap_or_default();
    let args = args.iter().filter_map(Value::as_str);
    command.into_iter().chain(args).collect()
}

fn installed(entry: &Value, folder: &str) -> Option<String> {
    let inside = format!("{folder}/");
    words(entry).into_iter().find_map(|word| {
        let at = word.find(&inside)?;
        let version = word[at + inside.len()..].split('/').next()?;
        (!version.is_empty() && version != "data").then(|| version.to_string())
    })
}

pub fn java_major(said: &str) -> Option<u32> {
    let (_, rest) = said.split_once("version \"")?;
    let quoted = rest.split('"').next()?;
    let release = quoted.strip_prefix("1.").unwrap_or(quoted);
    let digits: String = release.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn java(shell: &dyn Shell, folder: &str) -> Option<u32> {
    let said = shell.run("java -version 2>&1", folder, JAVA_WAIT_MS).ok()?;
    (said.status == 0).then(|| java_major(&said.text)).flatten()
}

fn runtime(bundle: &Bundle, shell: &dyn Shell, home: &str) -> State {
    let Runtime::Java(least) = bundle.runtime else {
        return State::Available;
    };
    match java(shell, home) {
        Some(found) if found >= least => State::Available,
        Some(found) => State::Missing(format!("needs Java {least}+, found {found}")),
        None => State::Missing(format!("needs Java {least}+, found none")),
    }
}

pub fn state(bundle: &Bundle, config: &Value, home: &str, shell: &dyn Shell) -> State {
    let configured = config.get("lsp").and_then(|lsp| lsp.get(bundle.language));
    let Some(entry) = configured else {
        return runtime(bundle, shell, home);
    };
    let server = bundle.manifest().map(|manifest| manifest.server);
    let folder = format!("{home}/lsp/{}", server.unwrap_or_default());
    match installed(entry, &folder) {
        Some(version) => State::Installed(version),
        None => State::Configured(words(entry).first().unwrap_or(&"").to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::{State, java_major, state};
    use crate::tools::lsp::bundle::all;
    use testkit::Memory;

    fn config(text: &str) -> json::Value {
        json::parse(text).unwrap()
    }

    #[test]
    fn the_java_major_version_is_read_from_old_and_new_version_lines() {
        assert_eq!(
            java_major("openjdk version \"21.0.2\" 2024-01-16"),
            Some(21)
        );
        assert_eq!(java_major("java version \"1.8.0_391\""), Some(8));
        assert_eq!(java_major("openjdk version \"17\" 2021-09-14"), Some(17));
        assert_eq!(
            java_major("The operation couldn't be completed. Unable to locate a Java Runtime."),
            None
        );
    }

    #[test]
    fn java_needs_a_runtime_of_21_or_later_and_says_which_one_it_found() {
        let java = all()[0];
        let shell = Memory::default();
        shell.output(1, "Unable to locate a Java Runtime.");
        assert_eq!(
            state(&java, &config("{}"), "/home", &shell),
            State::Missing("needs Java 21+, found none".to_string())
        );
        shell.output(0, "openjdk version \"17.0.9\" 2023-10-17");
        assert_eq!(
            state(&java, &config("{}"), "/home", &shell),
            State::Missing("needs Java 21+, found 17".to_string())
        );
        shell.output(0, "openjdk version \"21.0.2\" 2024-01-16");
        assert_eq!(
            state(&java, &config("{}"), "/home", &shell),
            State::Available
        );
        assert_eq!(shell.commands()[0], "java -version 2>&1");
    }

    #[test]
    fn an_installed_server_shows_its_version_and_one_set_by_hand_shows_its_program() {
        let (java, python) = (all()[0], all()[1]);
        let shell = Memory::default();
        let ours = config(
            r#"{"lsp":{"java":{"command":"java","args":["-data","/home/lsp/jdtls/data/{workspace_id}","-jar","/home/lsp/jdtls/1.64.0/plugins/l.jar"]},
                       "python":{"command":"pyright-langserver","args":["--stdio"]}}}"#,
        );
        assert_eq!(
            state(&java, &ours, "/home", &shell),
            State::Installed("1.64.0".to_string())
        );
        assert_eq!(
            state(&python, &ours, "/home", &shell),
            State::Configured("pyright-langserver".to_string())
        );
        assert!(shell.commands().is_empty());
    }
}
