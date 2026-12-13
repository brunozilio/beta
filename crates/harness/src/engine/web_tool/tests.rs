use super::{covers, described, host_of, plain};
use json::Value;
use sdk::provider::Info;
use sdk::{
    Call, Config, Ctx, EncodeInput, Event, Frame, Hit, Page, Provider, Refusal, Refused, Request,
    Setting, State, WebSearch,
};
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

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        Lines.frame(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        Lines.classify(refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, after: &str) -> Option<Call> {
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
    fn search(&self, _ctx: &Ctx, _config: &Config, _query: &str) -> Option<Call> {
        None
    }

    fn hits(&self, _value: &Value) -> Result<Vec<Hit>, String> {
        Ok(Vec::new())
    }
}

#[test]
fn a_page_reads_as_its_text_without_scripts_styles_or_tags() {
    let html = "<html><head><style>p{}</style><script>alert(1)</script></head><body><h1>Title</h1><p>a &amp; b &lt;ok&gt;</p></body></html>";
    assert_eq!(plain(html), "Title\na & b <ok>");
}

#[test]
fn a_domain_covers_its_subdomains_only() {
    assert_eq!(host_of("https://docs.rs:443/x?y"), "docs.rs");
    let listed = vec!["rust-lang.org".to_string()];
    assert!(covers(&listed, "doc.rust-lang.org"));
    assert!(!covers(&listed, "notrust-lang.org"));
}

#[test]
fn a_provider_without_search_tells_the_model_up_front_not_to_call_it() {
    let said = described(&Lines);
    assert!(said.starts_with("Web search is not available"), "{said}");
    assert!(
        said.contains("do not call it") && said.contains("WebFetch"),
        "{said}"
    );
}

#[test]
fn a_provider_with_search_describes_the_search() {
    let said = described(&Searching);
    assert!(said.starts_with("Search the web"), "{said}");
    assert!(!said.contains("not available"), "{said}");
}
