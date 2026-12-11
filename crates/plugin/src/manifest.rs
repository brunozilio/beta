use json::Value;

pub const FILE: &str = "plugin.toml";
const LONGEST_NAME: usize = 32;
const LONGEST_TEXT: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    pub description: String,
    pub command: String,
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    let starts = chars.next().is_some_and(|first| first.is_ascii_lowercase());
    let rest = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    starts && rest && name.len() <= LONGEST_NAME && !name.ends_with('-')
}

fn valid_command(command: &str) -> bool {
    let plain = command
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    plain && !command.starts_with('.') && !command.is_empty() && command.len() <= LONGEST_NAME * 2
}

fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    let found = value.get(key).and_then(Value::as_str).unwrap_or("");
    if found.trim().is_empty() {
        return Err(format!("{FILE} needs {key} = \"...\""));
    }
    if found.len() > LONGEST_TEXT {
        return Err(format!(
            "{key} in {FILE} is longer than {LONGEST_TEXT} characters"
        ));
    }
    Ok(found.trim())
}

pub fn read(source: &str) -> Result<Manifest, String> {
    let value = toml::parse(source).map_err(|error| format!("{FILE} cannot be read: {error}"))?;
    let name = text(&value, "name")?;
    if !valid_name(name) {
        return Err(format!(
            "the plugin name {name} must start with a lowercase letter and hold only lowercase letters, digits and hyphens, {LONGEST_NAME} at most"
        ));
    }
    let command = text(&value, "command")?;
    if !valid_command(command) {
        return Err(format!(
            "the command {command} must be the name of a file in the plugin's own folder, with no path"
        ));
    }
    Ok(Manifest {
        name: name.to_string(),
        version: text(&value, "version")?.to_string(),
        description: text(&value, "description")?.to_string(),
        command: command.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::{Manifest, read};

    #[test]
    fn a_manifest_names_the_plugin_and_the_program_in_its_folder() {
        let source = "name = \"providers\"\nversion = \"1.2.0\"\ndescription = \"More AI providers\"\ncommand = \"beta-providers\"\n";
        assert_eq!(
            read(source),
            Ok(Manifest {
                name: "providers".into(),
                version: "1.2.0".into(),
                description: "More AI providers".into(),
                command: "beta-providers".into(),
            })
        );
    }

    #[test]
    fn a_command_outside_the_plugin_folder_is_refused() {
        for command in ["../bin/sh", "/bin/sh", "sub/run", ".hidden", "a b"] {
            let source = format!(
                "name = \"x\"\nversion = \"1\"\ndescription = \"d\"\ncommand = \"{command}\"\n"
            );
            assert!(read(&source).is_err(), "{command}");
        }
    }

    #[test]
    fn a_name_that_is_not_a_plain_word_is_refused() {
        for name in [
            "Big",
            "1st",
            "a_b",
            "a-",
            "",
            "averyveryveryveryverylongpluginname",
        ] {
            let source = format!(
                "name = \"{name}\"\nversion = \"1\"\ndescription = \"d\"\ncommand = \"run\"\n"
            );
            assert!(read(&source).is_err(), "{name}");
        }
    }

    #[test]
    fn a_missing_field_is_named() {
        let refused = read("name = \"x\"\ncommand = \"run\"\n").unwrap_err();
        assert!(refused.contains("version"), "{refused}");
    }
}
