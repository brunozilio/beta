use super::*;
use crate::watches::tests::polling;
use testkit::Memory;

fn run(id: &str) -> Run {
    Run {
        id: id.to_string(),
        started_ms: 7,
        title: "API errors".to_string(),
        source: "datadog".to_string(),
        event: "{}".to_string(),
        ended_ms: 3,
        session: "s1".to_string(),
        error: String::new(),
    }
}

#[test]
fn watches_runs_and_tallies_are_kept_under_the_home() {
    let files = Memory::default();
    let shelf = Shelf {
        files: &files,
        home: "/h",
    };
    shelf.save(&polling()).unwrap();
    files.write("/h/watches/broken.json", "{").unwrap();
    let (watches, problems) = shelf.all();
    assert_eq!(watches, vec![polling()]);
    assert_eq!(
        problems,
        vec!["/h/watches/broken.json is not JSON; fix or remove it"]
    );
    let tally = Tally {
        last_ms: 9,
        seen: vec!["1".to_string()],
        error: "down".to_string(),
        cursor: "c9".to_string(),
    };
    shelf.keep_tally("datadog-sre", &tally).unwrap();
    assert_eq!(shelf.tally("datadog-sre"), tally);
    shelf
        .keep_run("datadog-sre", &run("0000000000001-0"))
        .unwrap();
    shelf
        .keep_run("datadog-sre", &run("0000000000002-0"))
        .unwrap();
    let ids: Vec<String> = shelf
        .runs("datadog-sre")
        .into_iter()
        .map(|run| run.id)
        .collect();
    assert_eq!(ids, ["0000000000002-0", "0000000000001-0"]);
    assert_eq!(
        shelf.run("datadog-sre", "0000000000001-0"),
        Ok(run("0000000000001-0"))
    );
    assert!(shelf.run("datadog-sre", "../x").is_err());
    assert_eq!(shelf.address(), Address::default());
    let address = Address {
        url: "https://hooks.example.com".to_string(),
        problem: String::new(),
    };
    shelf.keep_address(&address).unwrap();
    assert_eq!(shelf.address(), address);
    assert_eq!(shelf.all().0, vec![polling()]);
    shelf.remove("datadog-sre").unwrap();
    assert!(shelf.get("datadog-sre").is_err());
    assert!(shelf.runs("datadog-sre").is_empty());
}

#[test]
fn only_the_latest_runs_are_kept() {
    let files = Memory::default();
    let shelf = Shelf {
        files: &files,
        home: "/h",
    };
    for at in 0..KEPT_RUNS + 3 {
        shelf.keep_run("w", &run(&format!("{at:013}-0"))).unwrap();
    }
    let runs = shelf.runs("w");
    assert_eq!(runs.len(), KEPT_RUNS);
    assert_eq!(
        runs.last().map(|run| run.id.as_str()),
        Some("0000000000003-0")
    );
}
