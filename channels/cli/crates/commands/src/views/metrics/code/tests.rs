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
