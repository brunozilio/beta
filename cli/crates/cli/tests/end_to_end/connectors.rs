use super::{World, all_ok, handle, played, with_app};
use sdk::ports::Files;

const MCP_UNKNOWN: &str =
    r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32601,"message":"Method not found"}}"#;
const MCP_READY: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"protocolVersion":"2025-06-18"}}"#;
const MCP_TOOLS: &str = r#"{"jsonrpc":"2.0","id":3,"result":{"tools":[{"name":"get_issue","description":"Read an issue."}]}}"#;

#[test]
fn connector_adds_an_mcp_server_after_reaching_it_keeps_it_in_the_settings_and_removes_it() {
    let world = World::default();
    world.bench.answer(404, &[MCP_UNKNOWN]);
    world.bench.answer(200, &[MCP_READY]);
    world.bench.answer(202, &[]);
    world.bench.answer(200, &[MCP_TOOLS]);
    let inputs = [
        "/tools",
        "/tools add tracker https://mcp.test/mcp",
        "/tools",
        "/tools remove tracker",
        "/tools remove tracker",
    ];
    let results = played(&world, 0, &inputs);
    all_ok(&results[..4]);
    assert!(results[4].as_ref().unwrap_err().contains("no connector"));
    let shown = world.sink.shown();
    assert!(shown.contains("No service is connected."));
    assert!(shown.contains("Connected tracker: 1 tools: get_issue"));
    assert!(shown.contains("tracker      MCP   https://mcp.test/mcp  ready"));
    assert!(
        !world
            .disk
            .read("/home/config.json")
            .unwrap()
            .contains("tracker")
    );
}

#[test]
fn connector_refuses_a_typed_token_a_plain_address_and_a_server_that_does_not_answer() {
    let world = World::default();
    let inputs = [
        "/tools add tracker https://mcp.test/mcp s3cret-value",
        "/tools add tracker http://mcp.test/mcp",
        "/tools add tracker https://mcp.test/mcp MISSING_DEMO_TEST_TOKEN",
        "/tools add tracker https://mcp.test/mcp",
        "/tools add tracker",
    ];
    let results = played(&world, 0, &inputs);
    let said = |at: usize| results[at].as_ref().unwrap_err().clone();
    assert!(said(0).contains("environment variable") && !said(0).contains("s3cret"));
    assert!(said(1).contains("https://"));
    assert!(said(2).contains("MISSING_DEMO_TEST_TOKEN"));
    assert!(said(3).contains("network"));
    assert!(said(4).contains("address of the MCP server"));
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(!saved.contains("tracker"));
}

#[test]
fn connector_offers_the_known_services_and_connects_one_after_the_service_accepts_the_token() {
    let world = World::default();
    world.disk.set_var("DEMO_TEST_TOKEN", "s3cret");
    world.bench.reply(200, "{}");
    world.bench.reply(401, "bad token");
    let inputs = [
        "/tools",
        "/tools add zephyr DEMO_TEST_TOKEN",
        "/tools add jira",
        "/tools add figma DEMO_TEST_TOKEN",
        "/tools",
        "/tools add jira jira.test DEMO_TEST_TOKEN",
    ];
    let results = played(&world, 0, &inputs);
    assert_eq!(
        (&results[0], &results[1], &results[4]),
        (&Ok(()), &Ok(()), &Ok(()))
    );
    assert!(
        results[2]
            .as_ref()
            .unwrap_err()
            .contains("/tools add jira https://")
    );
    assert!(results[3].as_ref().unwrap_err().contains("401"));
    let shown = world.sink.shown();
    assert!(
        shown.contains("Not connected yet: jira, zephyr, confluence, figma, sonarqube, datadog.")
    );
    assert!(shown.contains("zephyr       REST  https://api.zephyrscale.smartbear.com/v2  ready"));
    assert!(shown.contains("Not connected yet: jira, confluence, figma, sonarqube, datadog."));
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(saved.contains(r#""token":"DEMO_TEST_TOKEN""#) && saved.contains("/testcases"));
    assert!(!saved.contains("figma"));
    let failed = results[5].as_ref().unwrap_err();
    assert!(
        failed.contains("did not answer") && failed.contains("jira"),
        "{failed}"
    );
}

#[test]
fn browser_without_a_settings_folder_says_so_instead_of_writing_anywhere() {
    let world = World::default();
    let results = played(&world, 0, &["/browser"]);
    assert!(results[0].as_ref().unwrap_err().contains("settings folder"));
}

#[test]
fn an_mcp_server_is_named_after_its_address() {
    use ::commands::views::connectors::server::named;
    assert_eq!(named("https://mcp.deepwiki.com/mcp"), "deepwiki");
    assert_eq!(named("mcp.my-team.example.com:8443/v1"), "example");
    assert_eq!(named("localhost:3000/mcp"), "localhost");
    assert_eq!(named(""), "mcp");
}

#[test]
fn sonarqube_asks_where_it_runs_and_takes_a_cloud_or_a_typed_address() {
    let world = World::default();
    world.disk.set_var("DEMO_TEST_TOKEN", "s3cret");
    world.bench.reply(200, "{}");
    let inputs = [
        "/tools add sonarqube",
        "/tools add sonarqube sonarcloud.io DEMO_TEST_TOKEN",
        "/tools add figma",
    ];
    let results = played(&world, 0, &inputs);
    let asked = results[0].as_ref().unwrap_err();
    assert!(asked.contains("/tools add sonarqube https://sonar.example.com"));
    assert_eq!(results[1], Ok(()));
    assert!(results[2].as_ref().unwrap_err().contains("FIGMA_TOKEN"));
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(saved.contains(r#""url":"https://sonarcloud.io""#));
}

#[test]
fn datadog_checks_the_api_key_then_the_application_key_and_names_the_one_refused() {
    let world = World::default();
    world.disk.set_var("DEMO_TEST_TOKEN", "api");
    world.disk.set_var("DD_APP_KEY", "app");
    let forbidden = r#"{"errors":["Forbidden"]}"#;
    world.bench.reply(403, forbidden);
    world.bench.reply(200, r#"{"valid":true}"#);
    world.bench.reply(403, forbidden);
    world.bench.reply(200, r#"{"valid":true}"#);
    world.bench.reply(200, r#"{"monitors":[]}"#);
    let add = "/tools add datadog https://api.us5.datadoghq.com DEMO_TEST_TOKEN";
    let results = played(&world, 0, &[add, add, add]);
    let said = |at: usize| results[at].as_ref().unwrap_err().clone();
    assert!(said(0).contains("refused the API key") && said(0).contains("Key ID"));
    assert!(said(1).contains("accepted the API key but refused the application key"));
    assert_eq!(results[2], Ok(()));
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(saved.contains(r#""url":"https://api.us5.datadoghq.com""#));
}

fn told(world: &World) -> String {
    let tape = world.tape.lock().unwrap();
    let last = tape.last().unwrap();
    let texts = last.messages.iter().flat_map(|message| &message.blocks);
    let texts = texts.filter_map(|block| match block {
        sdk::Block::Text(text) => Some(text.as_str()),
        _ => None,
    });
    texts.collect::<Vec<_>>().join("\n")
}

#[test]
fn the_agent_connects_an_mcp_server_itself_when_its_turn_ends_and_hears_how_it_went() {
    let world = super::watched();
    world.bench.answer(404, &[MCP_UNKNOWN]);
    world.bench.answer(200, &[MCP_READY]);
    world.bench.answer(202, &[]);
    world.bench.answer(200, &[MCP_TOOLS]);
    all_ok(&played(&world, super::BYPASS, &["demo settings", "/tools"]));
    let shown = world.sink.shown();
    assert!(
        shown.contains("Connected tracker: 1 tools: get_issue"),
        "{shown}"
    );
    assert!(shown.contains("tracker      MCP   https://mcp.test/mcp  ready"));
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(saved.contains("https://mcp.test/mcp"));
    assert!(told(&world).contains("/tools add tracker https://mcp.test/mcp → finished"));
}

#[test]
fn a_command_the_agent_asked_for_and_the_person_declined_never_runs() {
    let world = super::watched();
    all_ok(&played(&world, 0, &["demo settings"]));
    assert!(world.sink.shown().contains("declined this call"));
    let saved = world.disk.read("/home/config.json").unwrap_or_default();
    assert!(!saved.contains("tracker"));
    assert!(!told(&world).contains("→"));
}

#[test]
fn jira_through_the_atlassian_gateway_also_sends_wiki_paths_to_confluence_of_the_same_cloud() {
    let world = World::default();
    world.disk.set_var("DEMO_TEST_TOKEN", "s3cret");
    world.bench.reply(200, "{}");
    world.bench.reply(200, "{}");
    let inputs = [
        "/tools add jira https://api.atlassian.com/ex/jira/a1b2 DEMO_TEST_TOKEN",
        "/tools add jira https://corp.atlassian.net DEMO_TEST_TOKEN",
    ];
    let results = played(&world, 0, &inputs[..1]);
    all_ok(&results);
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(
        saved.contains(r#""routes":{"/wiki":"https://api.atlassian.com/ex/confluence/a1b2"}"#),
        "{saved}"
    );
    played(&world, 0, &["/tools remove jira"]);
    all_ok(&played(&world, 0, &inputs[1..]));
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(
        saved.contains("corp.atlassian.net") && !saved.contains("routes"),
        "{saved}"
    );
}

const HOSTED: &str = r#"{"name":"board","label":"Board","url":"https://mcp.board.test/mcp",
    "signin":{"kind":"mcp","servers":[{"api":"https://mcp.board.test/mcp","mcp":"https://mcp.board.test/mcp"}]}}"#;

#[test]
fn a_service_that_only_signs_in_asks_for_the_terminal_or_takes_a_variable_at_its_own_server() {
    let world = World::default();
    world.disk.set_var("DEMO_TEST_TOKEN", "s3cret");
    world.bench.answer(404, &[MCP_UNKNOWN]);
    world.bench.answer(200, &[MCP_READY]);
    world.bench.answer(202, &[]);
    world.bench.answer(200, &[MCP_TOOLS]);
    let (alone, given) = with_app(&world, 0, true, |app| {
        let read = ::commands::views::connectors::catalog::preset(&json::parse(HOSTED).unwrap());
        app.catalog.add(read.unwrap()).unwrap();
        let alone = handle(app, "/tools add board");
        (alone, handle(app, "/tools add board DEMO_TEST_TOKEN"))
    });
    assert!(alone.unwrap_err().contains("signing in on the browser"));
    assert_eq!(given, Ok(()));
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(
        saved.contains(r#""kind":"mcp","url":"https://mcp.board.test/mcp""#),
        "{saved}"
    );
}
