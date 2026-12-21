use super::text;
use crate::print::front::object;
use builtin::agents::choices::{EXECUTE_MODEL, Role, SMALL_EFFORT, SMALL_MODEL};
use builtin::agents::choices::{setting, small_effort};
use harness::Session;
use json::Value;

pub fn roles(session: &Session, plugged: &[Role], language: &str) -> Value {
    let chosen = |key: &str| text(setting(session.section(key)));
    let mut all = vec![
        object(vec![
            ("name", text("main")),
            ("model", text(session.model())),
            ("effort", text(session.effort())),
        ]),
        object(vec![
            ("name", text("small")),
            ("model", chosen(SMALL_MODEL)),
            ("effort", text(small_effort(session.section(SMALL_EFFORT)))),
        ]),
        object(vec![
            ("name", text("execute")),
            ("model", chosen(EXECUTE_MODEL)),
        ]),
    ];
    all.extend(plugged.iter().map(|role| {
        object(vec![
            ("name", text(&role.name)),
            ("model", chosen(&role.key())),
            ("about", text(&words::translate_in(language, &role.about))),
        ])
    }));
    Value::Array(all)
}

pub fn offered(session: &mut Session) -> Value {
    let (models, _) = session.models();
    Value::Array(models.iter().map(|model| text(&model.id)).collect())
}
