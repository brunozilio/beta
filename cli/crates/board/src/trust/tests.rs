use super::*;
use crate::testing::Scratch;

const NOW: u64 = 1_800_000_000_000;
const NPM: &str = "Bash(npm install)";

fn person(id: &str) -> Person {
    Person {
        id: id.to_string(),
        name: id.to_uppercase(),
        role: Role::Operator,
        alone: false,
    }
}

fn rule(id: &str, by: &str, scope: &str) -> Rule {
    Rule {
        id: id.to_string(),
        scope: scope.to_string(),
        by: Maker::from(&person(by)),
        at: NOW,
    }
}

fn accept(data: &Path, by: &str, scope: &str, times: u64) {
    for _ in 0..times {
        accepted(data, ("pay", NOW), &person(by), scope).unwrap();
    }
}

fn counts(data: &Path, now: u64) -> Vec<(String, usize)> {
    let found = tallies(data, ("pay", now), NPM).unwrap();
    let each = found
        .into_iter()
        .map(|tally| (tally.by.id, tally.times.len()));
    each.collect()
}

#[test]
fn only_a_person_who_accepted_it_often_enough_lately_makes_a_rule() {
    let folder = Scratch::new("trust-count");
    let data = folder.0.as_path();
    accept(data, "ana", NPM, 4);
    accepted(data, ("pay", NOW), &person("bia"), NPM).unwrap();
    assert_eq!(counts(data, NOW), []);
    assert_eq!(
        make(data, "pay", rule("r", "ana", NPM)).unwrap_err(),
        TOO_FEW
    );
    accept(data, "ana", NPM, 1);
    assert_eq!(counts(data, NOW), [("ana".to_string(), 5)]);
    assert_eq!(counts(data, NOW + WINDOW), []);
    assert_eq!(tallies(data, ("other", NOW), NPM).unwrap(), []);
    assert_eq!(
        make(data, "pay", rule("r", "bia", NPM)).unwrap_err(),
        TOO_FEW
    );
    assert_eq!(
        make(data, "other", rule("r", "ana", NPM)).unwrap_err(),
        TOO_FEW
    );
    make(data, "pay", rule("r", "ana", NPM)).unwrap();
    assert_eq!(rules(data, "pay").unwrap(), [rule("r", "ana", NPM)]);
    assert_eq!(rules(data, "other").unwrap(), []);
    assert_eq!(counts(data, NOW), []);
    remove(data, "pay", "r").unwrap();
    assert_eq!(rules(data, "pay").unwrap(), []);
}

#[test]
fn a_dismissal_starts_everyone_s_count_again_for_that_action_alone() {
    let folder = Scratch::new("trust-dismissed");
    let data = folder.0.as_path();
    for _ in 0..5 {
        for (who, scope) in [("ana", NPM), ("bia", NPM), ("ana", "Bash(make check)")] {
            accepted(data, ("pay", NOW), &person(who), scope).unwrap();
        }
    }
    dismissed(data, "pay", NPM).unwrap();
    assert_eq!(counts(data, NOW), []);
    let other = tallies(data, ("pay", NOW), "Bash(make check)").unwrap();
    assert_eq!(other.len(), 1);
}

#[test]
fn a_record_that_cannot_be_read_allows_nothing_and_is_never_written_over() {
    let folder = Scratch::new("trust-broken");
    let data = folder.0.as_path();
    for broken in ["{", "[]", "null", ""] {
        folder.write(FILE, broken);
        assert!(rules(data, "pay").is_err(), "{broken}");
        assert!(tallies(data, ("pay", NOW), NPM).is_err());
        assert!(accepted(data, ("pay", NOW), &person("ana"), NPM).is_err());
        assert!(dismissed(data, "pay", NPM).is_err());
        assert_eq!(folder.read(FILE), broken);
    }
    folder.write(FILE, &format!("{{}}{}", " ".repeat(BYTES as usize)));
    assert!(rules(data, "pay").is_err());
}

#[test]
fn a_rule_written_by_hand_that_is_wider_or_names_no_operator_is_left_out() {
    let folder = Scratch::new("trust-forged");
    let one = |scope: &str, role: &str| {
        format!(
            r#"{{"id":"r","scope":"{scope}","at":1,"by":{{"id":"ana","name":"Ana","role":"{role}"}}}}"#
        )
    };
    let listed = [
        one(NPM, "operator"),
        one("Bash", "admin"),
        one("Bash(git push:*)", "admin"),
        one("Edit", "admin"),
        one(NPM, "approver"),
        one(NPM, "viewer"),
        one(NPM, "nobody"),
        r#"{"scope":"Bash(npm install)"}"#.to_string(),
        "7".to_string(),
    ];
    folder.write(
        FILE,
        &format!(r#"{{"pay":{{"rules":[{}]}}}}"#, listed.join(",")),
    );
    assert_eq!(rules(folder.0.as_path(), "pay").unwrap().len(), 1);
}

#[test]
fn a_squad_holds_a_bounded_number_of_rules_and_counts() {
    let folder = Scratch::new("trust-bounds");
    let data = folder.0.as_path();
    for at in 0..MOST {
        let scope = format!("Bash(make a{at})");
        accept(data, "ana", &scope, 5);
        make(data, "pay", rule(&at.to_string(), "ana", &scope)).unwrap();
    }
    accept(data, "ana", NPM, 5);
    assert_eq!(make(data, "pay", rule("x", "ana", NPM)).unwrap_err(), FULL);
    assert_eq!(rules(data, "pay").unwrap().len(), MOST);
    accept(data, "ana", NPM, TIMES as u64 + 9);
    assert_eq!(counts(data, NOW), [("ana".to_string(), TIMES)]);
    for at in 0..TALLIES {
        accept(data, "bia", &format!("Bash(make b{at})"), 1);
    }
    assert_eq!(counts(data, NOW), []);
    forget(data, "pay").unwrap();
    assert_eq!(folder.read(FILE), "{}");
}
