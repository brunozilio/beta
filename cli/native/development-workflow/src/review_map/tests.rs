use super::ReviewMap;
use super::checked::{LINE, NAME};
use json::Value;
use json::schema::Schema;
use sdk::Tool;
use testkit::{Rig, args};

const VAULT: &str = r#"{"name":"Card vault","changes":["Stores cards","Encrypts the number"],"files":["api/vault.ts"]}"#;

fn recorded(rig: &Rig, input: &str) -> Result<String, String> {
    ReviewMap.run(&rig.ctx(), &args(input))
}

fn map(clusters: &str) -> String {
    format!(r#"{{"clusters":[{clusters}]}}"#)
}

#[test]
fn a_whole_map_is_recorded_with_its_flows_and_the_screenshots_that_exist() {
    let rig = Rig::new()
        .with_file("/work/.agents/browser/before.png", "png")
        .with_file("/work/.agents/browser/after.png", "png");
    let toggle = r#"{"name":"Save card toggle","changes":["Off by default"],"files":["web/Toggle.tsx","web/Step.tsx"],
        "flows":[{"name":"Checkout","steps":["Open the cart","Pay"]}],
        "captures":[{"before":".agents/browser/before.png","after":".agents/browser/after.png","caption":"The toggle"}]}"#;
    let input = format!(r#"{{"start":"Save card toggle","clusters":[{VAULT},{toggle}]}}"#);
    let said = recorded(&rig, &input).unwrap();
    assert!(said.contains("2 clusters, 3 files, 2 captures"), "{said}");
    assert!(ReviewMap.read_only() && ReviewMap.main_only() && !ReviewMap.edits());
    assert!(ReviewMap.schema().validate(&args(&input)).is_ok());
}

#[test]
fn what_a_reviewer_could_not_use_is_refused_with_what_to_do() {
    let rig = Rig::new();
    let twice = VAULT.replace("Card vault", "Other");
    let refused = |input: &str| recorded(&rig, input).unwrap_err();
    assert!(refused(&map(&format!("{VAULT},{twice}"))).contains("in two clusters"));
    assert!(
        refused(&map(&format!("{VAULT},{}", VAULT.replace("api/", "web/"))))
            .contains("two clusters are named")
    );
    let lines = VAULT.replace(r#""Stores cards""#, r#""a","b","c""#);
    assert!(refused(&map(&lines)).contains("changes as a list of 1 to 3"));
    let away = VAULT.replace("api/vault.ts", "../secrets.ts");
    assert!(refused(&map(&away)).contains("without . or .. parts"));
    let long = VAULT.replace("Card vault", &"n".repeat(61));
    assert!(refused(&map(&long)).contains("60 characters"));
    let start = format!(r#"{{"start":"Nowhere","clusters":[{VAULT}]}}"#);
    assert!(refused(&start).contains("which is no cluster"));
    assert!(refused(r#"{"clusters":[]}"#).contains("clusters as a list of 1 to 12"));
}

#[test]
fn a_screenshot_must_be_a_picture_that_was_taken() {
    let rig = Rig::new().with_file("/work/notes.txt", "x");
    let with = |capture: &str| {
        let cluster = VAULT.replace(r#""files""#, &format!(r#""captures":[{capture}],"files""#));
        recorded(&rig, &map(&cluster)).unwrap_err()
    };
    assert!(with(r#"{"after":"notes.txt"}"#).contains("PNG, JPEG, GIF or WebP"));
    assert!(with(r#"{"after":"shot.png"}"#).contains("does not exist"));
    assert!(with(r#"{"caption":"nothing"}"#).contains("before or an after"));
    let parsed: Value = args(&map(VAULT));
    assert!(recorded(&rig, &parsed.to_json()).is_ok());
}

#[test]
fn a_cluster_names_the_steps_of_its_flows_it_changes_and_nothing_else() {
    let rig = Rig::new();
    let with = |flows: &str, touches: &str| {
        let cluster = VAULT.replace(
            r#""files""#,
            &format!(r#""flows":[{flows}],"touches":[{touches}],"files""#),
        );
        recorded(&rig, &map(&cluster))
    };
    let checkout = r#"{"name":"Checkout","steps":["Open the cart","Pay"]}"#;
    let input = map(&VAULT.replace(
        r#""files""#,
        &format!(r#""flows":[{checkout}],"touches":[{{"flow":"Checkout","step":2}}],"files""#),
    ));
    assert!(ReviewMap.schema().validate(&args(&input)).is_ok());
    assert!(with(checkout, r#"{"flow":"Checkout","step":2}"#).is_ok());
    assert!(
        with(checkout, r#"{"flow":"Refund","step":1}"#)
            .unwrap_err()
            .contains("none of its cluster's flows")
    );
    for step in ["0", "3", "1.5"] {
        let touch = format!(r#"{{"flow":"Checkout","step":{step}}}"#);
        assert!(with(checkout, &touch).unwrap_err().contains("from 1 to 2"));
    }
    let twice = format!("{checkout},{checkout}");
    assert!(
        with(&twice, r#"{"flow":"Checkout","step":1}"#)
            .unwrap_err()
            .contains("two flows are named Checkout")
    );
    assert!(with(&twice, "").is_ok());
}

fn told(schema: &Schema, path: &[&str]) -> &'static str {
    let inner = match schema {
        Schema::List(inner, _, _) => inner,
        other => other,
    };
    let Schema::Object(fields) = inner else {
        panic!("{path:?} is not in an object");
    };
    let field = fields.iter().find(|field| field.name == path[0]).unwrap();
    match &path[1..] {
        [] => field.description,
        rest => told(&field.schema, rest),
    }
}

#[test]
fn every_text_with_a_longest_length_says_it_before_the_call() {
    let schema = ReviewMap.schema();
    let limits: [(&[&str], usize); 6] = [
        (&["clusters", "name"], NAME),
        (&["clusters", "changes"], LINE),
        (&["clusters", "flows", "name"], NAME),
        (&["clusters", "flows", "steps"], LINE),
        (&["clusters", "captures", "caption"], LINE),
        (&["clusters", "uncaptured"], LINE),
    ];
    for (path, longest) in limits {
        let said = told(&schema, path);
        let limit = format!("{longest} characters at most");
        assert!(said.contains(&limit), "{path:?}: {said}");
    }
}

#[test]
fn a_recording_is_a_capture_and_a_missing_one_says_why_in_one_line() {
    let rig = Rig::new()
        .with_file("/work/flow.mp4", "mp4")
        .with_file("/work/flow.webm", "webm");
    let with = |extra: &str| {
        let cluster = VAULT.replace(r#""files""#, &format!(r#"{extra},"files""#));
        recorded(&rig, &map(&cluster))
    };
    assert!(with(r#""captures":[{"before":"flow.webm","after":"flow.mp4"}]"#).is_ok());
    assert!(with(r#""uncaptured":"No browser on this machine""#).is_ok());
    let long = format!(r#""uncaptured":"{}""#, "n".repeat(141));
    assert!(with(&long).unwrap_err().contains("140 characters"));
}
