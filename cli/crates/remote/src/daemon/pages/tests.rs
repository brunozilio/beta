use super::*;

fn read(given: Value) -> Result<Vec<(String, String)>, String> {
    environment(&object(vec![("environment", given)]))
}

#[test]
fn an_environment_crosses_whole_and_an_odd_one_is_refused() {
    let given = vec![("A".to_string(), "1".to_string())];
    assert_eq!(read(carried(&given)), Ok(given));
    assert_eq!(environment(&object(Vec::new())), Ok(Vec::new()));
    for odd in [r#"{"A=B":"1"}"#, r#"{"":"1"}"#, r#"{"A":1}"#, r#"["A"]"#] {
        assert!(read(json::parse(odd).unwrap()).is_err(), "{odd}");
    }
    let many = (0..=MOST_VARIABLES).map(|at| (format!("V{at}"), String::new()));
    assert!(read(carried(&many.collect::<Vec<_>>())).is_err());
    let large = vec![("A".to_string(), "x".repeat(LARGEST_ENVIRONMENT))];
    assert!(read(carried(&large)).is_err());
}
