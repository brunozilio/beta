use crate::app::App;
use builtin::memory::{self, AUTO_CONSOLIDATE, AUTO_MEMORY};

const AGENT: &str = "general_purpose";
const MODE: &str = "accept_edits";
const LABEL: &str = "Consolidate memory";

fn switched_on(app: &App, key: &str) -> bool {
    memory::on(app.session.section(key))
}

pub fn consolidate(app: &mut App) {
    if !switched_on(app, AUTO_MEMORY) || !switched_on(app, AUTO_CONSOLIDATE) {
        return;
    }
    let host = app.host;
    let Some(due) = memory::due(host.lent.files, &host.root, host.clock.now_ms()) else {
        return;
    };
    let prompt = memory::background(&memory::folder(&host.root));
    let mode = (
        builtin::modes::KEY.to_string(),
        json::Value::String(MODE.to_string()),
    );
    let metadata = json::Value::Object(vec![mode]);
    let input = builtin::background::chore(AGENT, LABEL, &prompt, metadata);
    let event = sdk::hook::Event::Custom {
        name: builtin::background::CHORE,
        input: &input,
    };
    if app.session.fire(&event).context.is_none() {
        due.undo(host.lent.files);
    }
}
