use super::*;

struct Masking(Option<Vec<&'static str>>);

impl Hook for Masking {
    fn name(&self) -> &str {
        "mask"
    }

    fn event(&self) -> &str {
        "PostStep"
    }

    fn steps(&self) -> Option<Vec<&str>> {
        self.0.clone()
    }

    fn run(&self, ctx: &HookCtx, _event: &Event) -> Result<HookResult, String> {
        Ok(HookResult::update(Update::Output(Value::String(
            ctx.node.unwrap_or_default().to_string(),
        ))))
    }
}

fn post_step() -> Event {
    Event::PostStep {
        output: Value::Null,
    }
}

#[test]
fn a_hook_covers_only_its_event_and_its_steps() {
    let all = Masking(None);
    assert!(covers(&all, &post_step(), Some("charge")));
    assert!(covers(&all, &post_step(), None));
    assert!(!covers(&all, &Event::RunStart { input: Value::Null }, None));
    let some = Masking(Some(vec!["charge"]));
    assert!(covers(&some, &post_step(), Some("charge")));
    assert!(!covers(&some, &post_step(), Some("ship")));
    assert!(!covers(&some, &post_step(), None));
}

#[test]
fn a_hook_reads_where_it_runs_from_its_context() {
    let ctx = HookCtx {
        run: "r1",
        workflow: "order",
        version: 1,
        node: Some("charge"),
        visit: 1,
        attempt: 2,
        span: SpanRef::default(),
    };
    let result = Masking(None).run(&ctx, &post_step()).unwrap();
    assert_eq!(
        result.update,
        Some(Update::Output(Value::String("charge".to_string())))
    );
}

#[test]
fn the_result_helpers_set_one_answer_each() {
    assert_eq!(
        HookResult::block("over budget").block.as_deref(),
        Some("over budget")
    );
    assert_eq!(HookResult::note("slow").notes, ["slow"]);
    assert_eq!(
        HookResult::default(),
        HookResult {
            block: None,
            update: None,
            notes: Vec::new()
        }
    );
}
