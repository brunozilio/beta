use super::{Named, account, address, asked, catalog, spent, tools};
use builtin::store::Source;
use commands::views::connectors::catalog::{Catalog, Preset};
use sdk::spend::Call;
use sdk::{Access, Info, Plan, Usage, Window};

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
    let info = Info {
        id: "a",
        name: "a",
        label: "A",
        access: Access::Key,
        window: 1,
        framing: sdk::Framing::Sse,
    };
    let mut named = Named {
        info: &info,
        connected: true,
        from: Source::Own,
    };
    assert_eq!(
        account(&named, &Ok(plan), &spent).to_json(),
        r#"{"id":"a","label":"A","keyed":true,"connected":true,"from":"own","calls":2,"input":20,"output":4,"cost":1,"credits":null,"plan":"Max","windows":[{"id":"week","label":"Week","used":40,"resets":null}]}"#
    );
    let silent = account(&named, &Err("no plan".to_string()), &spent);
    assert!(silent.to_json().ends_with(r#""error":"no plan"}"#));
    named.connected = false;
    assert_eq!(
        account(&named, &Ok(Plan::default()), &spent).to_json(),
        r#"{"id":"a","label":"A","keyed":true,"connected":false}"#
    );
}

#[test]
fn each_tool_tells_whose_it_is() {
    let config = json::parse(
        r#"{"connectors":[{"name":"jira","url":"u"},{"name":"figma","kind":"mcp","url":"u"}]}"#,
    )
    .unwrap();
    let source = |_: &str, name: &str| match name {
        "figma" => Source::Own,
        _ => Source::Server,
    };
    assert_eq!(
        tools(Some(&config), &source).to_json(),
        r#"[{"name":"jira","kind":"rest","from":"server","address":"u"},{"name":"figma","kind":"mcp","from":"own","address":"u"}]"#
    );
}

#[test]
fn a_tool_shows_its_address_without_what_could_carry_a_secret() {
    assert_eq!(address("https://mcp.notion.com/mcp"), "mcp.notion.com/mcp");
    assert_eq!(
        address("https://me:pw@mcp.test/sse/?key=sk-1#x"),
        "mcp.test/sse"
    );
    assert_eq!(address("http://127.0.0.1:47961/"), "127.0.0.1:47961");
    assert_eq!(address(""), "");
}

#[test]
fn the_catalog_names_each_service_with_its_label_and_mark() {
    let mut presets = Catalog::default();
    let preset = |name: &str, mark: &str| Preset {
        name: name.to_string(),
        label: name.to_uppercase(),
        mark: mark.to_string(),
        ..Preset::default()
    };
    presets.presets = vec![preset("figma", "M0 0h1z"), preset("zephyr", "")];
    assert_eq!(
        catalog(&presets).to_json(),
        r#"[{"name":"figma","label":"FIGMA","mark":"M0 0h1z"},{"name":"zephyr","label":"ZEPHYR","mark":""}]"#
    );
}
