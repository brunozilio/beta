use super::git::Git;
use json::Value;

pub const SMELLS: &str = "smells";
pub const VULNERABILITIES: &str = "vulnerabilities";

pub type Fetch<'a> = dyn Fn(&str, &str) -> Result<String, String> + 'a;

#[derive(Debug, Clone, PartialEq)]
pub enum Measured {
    Unset,
    Found(f64),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Quality {
    pub lines: u64,
    pub smells: Measured,
    pub vulnerabilities: Measured,
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn reached<'a>(value: &'a Value, dotted: &str) -> Option<&'a Value> {
    dotted.split('.').try_fold(value, |inside, step| {
        let at = step.parse::<usize>().ok();
        let listed = inside.as_array().zip(at);
        match listed {
            Some((items, at)) => items.get(at),
            None => inside.get(step),
        }
    })
}

fn number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
}

pub fn measure(settings: Option<&Value>, key: &str, fetch: &Fetch) -> Measured {
    let Some(asked) = settings.and_then(|settings| settings.get(key)) else {
        return Measured::Unset;
    };
    let (service, path, field) = (
        text(asked, "service"),
        text(asked, "path"),
        text(asked, "field"),
    );
    if service.is_empty() || !path.starts_with('/') || field.is_empty() {
        return Measured::Failed(format!(
            "metrics.{key} needs a service, a path starting with / and a field"
        ));
    }
    let body = match fetch(service, path).and_then(|body| json::parse(&body)) {
        Ok(body) => body,
        Err(problem) => return Measured::Failed(problem),
    };
    match reached(&body, field).and_then(number) {
        Some(found) => Measured::Found(found),
        None => Measured::Failed(format!("{service} answered without a number at {field}")),
    }
}

pub fn lines(git: &Git) -> u64 {
    let count = |folder: &String| {
        let counted = git
            .run(folder, "git grep -I -c '' -- .")
            .unwrap_or_default();
        let each = counted.lines().filter_map(|line| line.rsplit_once(':'));
        each.filter_map(|(_, count)| count.trim().parse::<u64>().ok())
            .sum::<u64>()
    };
    git.repositories().iter().map(count).sum()
}

pub fn density(count: f64, lines: u64) -> Option<f64> {
    (lines > 0).then(|| count * 1000.0 / lines as f64)
}

#[cfg(test)]
mod tests {
    use super::{Git, Measured, density, lines, measure, reached};
    use sdk::ports::Files;
    use testkit::Memory;

    const SONAR: &str = r#"{"smells":{"service":"quality","path":"/api/measures/component?component=app&metricKeys=code_smells","field":"component.measures.0.value"}}"#;

    #[test]
    fn a_measure_is_read_from_the_service_and_field_the_settings_name() {
        let settings = json::parse(SONAR).unwrap();
        let fetch = |service: &str, path: &str| {
            assert_eq!(service, "quality");
            assert!(path.starts_with("/api/measures/component"));
            Ok(r#"{"component":{"measures":[{"metric":"code_smells","value":"42"}]}}"#.to_string())
        };
        assert_eq!(
            measure(Some(&settings), "smells", &fetch),
            Measured::Found(42.0)
        );
        assert_eq!(
            measure(Some(&settings), "vulnerabilities", &fetch),
            Measured::Unset
        );
        assert_eq!(measure(None, "smells", &fetch), Measured::Unset);
    }

    #[test]
    fn a_wrong_setting_or_answer_says_what_to_fix() {
        let fetch = |_: &str, _: &str| Ok(r#"{"page":{"total_elements":"x"}}"#.to_string());
        let wrong = json::parse(r#"{"smells":{"service":"q","path":"api"}}"#).unwrap();
        let Measured::Failed(said) = measure(Some(&wrong), "smells", &fetch) else {
            panic!("a path without / must be refused");
        };
        assert!(said.contains("metrics.smells"));
        let odd = r#"{"smells":{"service":"q","path":"/f","field":"page.total_elements"}}"#;
        let odd = json::parse(odd).unwrap();
        assert!(matches!(
            measure(Some(&odd), "smells", &fetch),
            Measured::Failed(_)
        ));
        let body = json::parse(r#"{"a":[{"b":3}]}"#).unwrap();
        assert_eq!(
            reached(&body, "a.0.b").and_then(json::Value::as_f64),
            Some(3.0)
        );
    }

    #[test]
    fn lines_of_code_are_the_text_lines_git_tracks_in_each_repository() {
        let disk = Memory::default();
        disk.write("/w/.git", "").unwrap();
        disk.output(0, "src/a.rs:120\nREADME.md:30\nodd:name.txt:5\n");
        let git = Git {
            shell: &disk,
            files: &disk,
            root: "/w",
        };
        assert_eq!(lines(&git), 155);
        assert_eq!(density(31.0, 155_000), Some(0.2));
        assert_eq!(density(1.0, 0), None);
    }
}
