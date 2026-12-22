use super::{kept, laid, read, settings};
use crate::testing::parsed;

#[test]
fn a_task_keeps_only_known_agents_models_and_efforts() {
    let given = parsed(
        r#"{"review":{"model":"b:two","effort":"max"},"small":{"model":"c:gone","effort":"huge"},"execute":{"effort":"low"},"main":{"model":"b:two"}}"#,
    );
    assert_eq!(
        read(&given, |model| model == "b:two").to_json(),
        r#"{"execute":{"effort":"low"},"review":{"model":"b:two","effort":"max"}}"#
    );
    assert_eq!(read(&parsed("null"), |_| true).to_json(), "{}");
}

#[test]
fn what_a_task_chose_reaches_the_agent_as_settings_of_that_run() {
    let tiers = parsed(r#"{"review":{"model":"b:two","effort":"max"},"execute":{"effort":"low"}}"#);
    assert_eq!(
        settings(&tiers),
        [
            "execute_effort=low",
            "review_model=b:two",
            "review_effort=max"
        ]
    );
    assert!(settings(&parsed("null")).is_empty());
}

#[test]
fn a_person_s_own_choices_lie_over_the_server_s_part_by_part() {
    let mut shared = kept(&parsed(
        r#"{"small_model":"a:one","small_effort":"low","review_model":""}"#,
    ));
    let own = kept(&parsed(
        r#"{"small_effort":"high","execute_model":"b:two"}"#,
    ));
    laid(&own, &mut shared);
    assert_eq!(
        shared.to_json(),
        r#"{"small":{"model":"a:one","effort":"high"},"execute":{"model":"b:two"}}"#
    );
}

#[test]
fn a_task_may_have_no_review_model_and_its_agent_is_told_nothing_of_it() {
    let given = parsed(r#"{"review":{"model":"off"},"small":{"model":"off"}}"#);
    let kept = read(&given, |_| false);
    assert_eq!(kept.to_json(), r#"{"review":{"model":"off"}}"#);
    assert!(settings(&kept).is_empty());
}
