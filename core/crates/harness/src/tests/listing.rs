use super::{World, keyed, parts, signins};
use crate::Session;
use json::Value;
use sdk::provider::Info;
use sdk::{
    Call, Config, Ctx, EncodeInput, Frame, Model, Page, Provider, Refusal, Refused, Request,
    Setting, State,
};
use std::sync::Arc;
use testkit::Lines;

struct Unlisting {
    catalog_fails: bool,
}

impl Provider for Unlisting {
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

    fn catalog(&self, _ctx: &Ctx, _config: &Config, _after: &str) -> Result<Option<Call>, String> {
        match self.catalog_fails {
            true => Err("the catalog address is not set; set it and list again".to_string()),
            false => Ok(None),
        }
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, _value: &Value) -> Result<Page, String> {
        Ok(Page::default())
    }

    fn finish(
        &self,
        _ctx: &Ctx,
        _config: &Config,
        _models: Vec<Model>,
    ) -> Result<Vec<Model>, String> {
        Err("the account lists no plan; renew it and list again".to_string())
    }
}

fn relisted(catalog_fails: bool) -> Result<Vec<Model>, String> {
    let world = World::default();
    let host = world.host();
    let mut unlisting = parts();
    unlisting.providers[0] = signins().instance(Arc::new(Unlisting { catalog_fails }));
    let mut session = Session::open(unlisting, &host).unwrap();
    keyed();
    session.relist("lines")
}

#[test]
fn a_catalog_or_a_finish_that_fails_is_reported_instead_of_an_empty_list() {
    assert_eq!(
        relisted(true),
        Err("the catalog address is not set; set it and list again".to_string())
    );
    assert_eq!(
        relisted(false),
        Err("the account lists no plan; renew it and list again".to_string())
    );
}

#[test]
fn the_session_names_the_tools_the_main_agent_is_offered() {
    let world = World::default();
    let host = world.host();
    let mut alone = parts();
    alone.agents.truncate(1);
    alone.skills.clear();
    let bare = Session::open(alone, &host).unwrap();
    let whole = Session::open(parts(), &host).unwrap();
    let mut with_engine = bare.tools();
    with_engine.extend(["Agent", "Skill"]);
    assert_eq!(whole.tools(), with_engine);
    assert!(!bare.tools().is_empty());
}

#[test]
fn the_session_names_every_skill_the_main_agent_may_load() {
    let world = World::default();
    let host = world.host();
    let session = Session::open(parts(), &host).unwrap();
    assert_eq!(session.loadable().len(), 1);
}
