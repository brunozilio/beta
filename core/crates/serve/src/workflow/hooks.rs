use crate::workflow::hello::Listen;
use crate::workflow::link::{Link, failed, shape};
use crate::workflow::spans;
use json::Value;
use sdk::workflow::fields::object;
use sdk::workflow::hook::Event;
use sdk::workflow::{Hook, HookCtx, HookResult};
use wire::workflow::codec::{Context, Wire};

const METHOD: &str = "hook.run";

pub(crate) struct RemoteHook {
    pub(crate) link: Link,
    pub(crate) listen: Listen,
    pub(crate) name: String,
}

impl RemoteHook {
    pub(crate) fn new(link: Link, listen: Listen) -> RemoteHook {
        let name = format!("the channel's {}", listen.event);
        RemoteHook { link, listen, name }
    }
}

impl Hook for RemoteHook {
    fn name(&self) -> &str {
        &self.name
    }

    fn event(&self) -> &str {
        &self.listen.event
    }

    fn steps(&self) -> Option<Vec<&str>> {
        let steps = self.listen.steps.as_ref()?;
        Some(steps.iter().map(String::as_str).collect())
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let params = object(vec![
            ("event", event.put()),
            ("context", Context::of(ctx).put()),
        ]);
        let serve = |method: &str, params: &Value| spans::filed(method, params, ctx.span, METHOD);
        let answered = self.link.call(METHOD, params, &serve);
        let answer = answered.map_err(|fault| failed(METHOD, &fault))?;
        if answer == Value::Null {
            return Ok(HookResult::default());
        }
        HookResult::take(&answer)
            .map_err(|error| format!("{}; answer a HookResult", shape(METHOD, &error)))
    }
}
