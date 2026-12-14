use super::{World, keyed, parts, result, signins};
use crate::Session;
use json::Value;
use json::schema::{Schema, required};
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use sdk::provider::Info;
use sdk::{
    Call, Config, Ctx, EncodeInput, Frame, Hit, Page, Provider, Refusal, Refused, Request, Setting,
    State, Tool, ToolCtx, WebSearch,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use testkit::Lines;

struct Searching;

impl Provider for Searching {
    fn info(&self) -> Info {
        Lines.info()
    }

    fn settings(&self) -> &'static [Setting] {
        Lines.settings()
    }

    fn base(&self, ctx: &Ctx, config: &Config) -> String {
        Lines.base(ctx, config)
    }

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        Lines.headers(ctx, config)
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Lines.encode(ctx, input)
    }

    fn frame(
        &self,
        state: &mut State,
        frames: &[Frame],
        end: bool,
    ) -> Result<Vec<sdk::Event>, String> {
        Lines.frame(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        Lines.classify(refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, after: &str) -> Result<Option<Call>, String> {
        Lines.catalog(ctx, config, after)
    }

    fn page(&self, ctx: &Ctx, config: &Config, value: &Value) -> Result<Page, String> {
        Lines.page(ctx, config, value)
    }

    fn web_search(&self) -> Option<&dyn WebSearch> {
        Some(self)
    }
}

impl WebSearch for Searching {
    fn search(&self, _ctx: &Ctx, _config: &Config, query: &str) -> Option<Call> {
        Some(Call {
            url: format!("test://search?q={query}"),
            headers: Vec::new(),
            body: None,
        })
    }

    fn hits(&self, value: &Value) -> Result<Vec<Hit>, String> {
        let titles = value.get("titles").and_then(Value::as_array);
        let hit = |title: &Value| Hit {
            title: title.as_str().unwrap_or_default().to_string(),
            url: "https://found.test".to_string(),
            snippet: String::new(),
        };
        Ok(titles.unwrap_or_default().iter().map(hit).collect())
    }
}

struct Finder;

impl Tool for Finder {
    fn name(&self) -> &'static str {
        "finder"
    }

    fn description(&self) -> &'static str {
        "Searches"
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![required("query", Schema::String, "What")])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let query = sdk::tool::text(args, "query")?;
        let hits = ctx.core.ok_or("no core")?.search(query)?;
        let titles: Vec<String> = hits.into_iter().map(|hit| hit.title).collect();
        Ok(titles.join(","))
    }
}

struct Told(Arc<AtomicBool>);

impl Hook for Told {
    fn name(&self) -> &str {
        "told"
    }

    fn event(&self) -> &str {
        "PreModelCall"
    }

    fn run(&self, ctx: &HookCtx, _event: &Event) -> Result<HookResult, String> {
        self.0.store(ctx.core.searches(), Ordering::SeqCst);
        Ok(HookResult::default())
    }
}

#[test]
fn a_tool_searches_through_the_provider_in_use_and_a_hook_knows_whether_it_can() {
    let world = World::default();
    let host = world.host();
    let told = Arc::new(AtomicBool::new(false));
    let mut searching = parts();
    searching.providers[0] = signins().instance(Arc::new(Searching));
    searching.tools.push(Box::new(Finder));
    searching.hooks.push(Box::new(Told(Arc::clone(&told))));
    let mut session = Session::open(searching, &host).unwrap();
    keyed();
    session.set_model("lines:m1").unwrap();
    world.call("finder", r#"{"query":"rust"}"#);
    world.bench.reply(200, r#"{"titles":["Rust","Cargo"]}"#);
    world.done();
    session.send("search", None).unwrap();
    assert!(told.load(Ordering::SeqCst));
    assert_eq!(result(&session, 2), ("Rust,Cargo".to_string(), false));
}

#[test]
fn without_a_search_the_core_says_to_check_for_one_first() {
    let world = World::default();
    let host = world.host();
    let told = Arc::new(AtomicBool::new(true));
    let mut plain = parts();
    plain.tools.push(Box::new(Finder));
    plain.hooks.push(Box::new(Told(Arc::clone(&told))));
    let mut session = Session::open(plain, &host).unwrap();
    keyed();
    session.set_model("lines:m1").unwrap();
    world.call("finder", r#"{"query":"rust"}"#);
    world.done();
    session.send("search", None).unwrap();
    assert!(!told.load(Ordering::SeqCst));
    let (said, failed) = result(&session, 2);
    assert!(failed && said.contains("no web search"), "{said}");
}
