use super::{account, asked, spent};
use sdk::spend::Call;
use sdk::{Plan, Usage, Window};

fn given(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_string).collect()
}

#[test]
fn the_accounts_are_asked_by_name_in_a_language() {
    assert_eq!(asked(&given("accounts pt")).unwrap().as_deref(), Some("pt"));
    assert!(asked(&given("accounts")).unwrap().is_some());
    assert!(asked(&given("accounts --all")).is_err());
    assert_eq!(asked(&given("access list")).unwrap(), None);
}

#[test]
fn an_account_tells_its_plan_or_why_not_beside_only_its_own_calls() {
    let call = |model: &str| Call {
        part: "main".to_string(),
        model: model.to_string(),
        at: 1,
        took: 1,
        usage: Usage {
            input: Some(10),
            output: Some(2),
            ..Usage::default()
        },
        cost: Some(0.5),
        task: None,
    };
    let calls = [call("a:one"), call("a:two"), call("ab:one")];
    let spent = spent(&calls, "a");
    assert_eq!((spent.calls, spent.output, spent.cost), (2, 4, Some(1.0)));
    let plan = Plan {
        plan: Some("Max".to_string()),
        windows: vec![Window {
            id: "week".to_string(),
            label: "Week".to_string(),
            used_percent: 40.0,
            resets_at: None,
            starts_at: None,
        }],
    };
    assert_eq!(
        account(("a", "A"), &Ok(plan), &spent).to_json(),
        r#"{"id":"a","label":"A","calls":2,"input":20,"output":4,"cost":1,"credits":null,"plan":"Max","windows":[{"label":"Week","used":40,"resets":null}]}"#
    );
    let silent = account(("a", "A"), &Err("no plan".to_string()), &spent);
    assert!(silent.to_json().ends_with(r#""error":"no plan"}"#));
}
