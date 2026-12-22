use super::{kept, laid, read, settings, split};
use crate::testing::parsed;

#[test]
fn a_task_keeps_only_known_stages_models_and_efforts() {
    let given = parsed(
        r#"{"review":{"model":"b:two","effort":"max"},"plan_small":{"model":"c:gone","effort":"huge"},"execute":{"effort":"low"},"main":{"model":"b:two"}}"#,
    );
    assert_eq!(
        read(&given, |model| model == "b:two").to_json(),
        r#"{"execute":{"effort":"low"},"review":{"model":"b:two","effort":"max"}}"#
    );
    assert_eq!(read(&parsed("null"), |_| true).to_json(), "{}");
}

#[test]
fn only_the_review_may_go_without_a_model() {
    let off = r#"{"review":{"model":"off"},"execute":{"model":"off"}}"#;
    let kept = read(&parsed(off), |_| false).to_json();
    assert_eq!(kept, r#"{"review":{"model":"off"}}"#);
    assert_eq!(settings("review", ("off", "high")), ["review_effort=high"]);
}

#[test]
fn the_one_small_model_of_before_serves_both_stages_until_each_has_its_own() {
    let old = r#"{"small":{"model":"a:one","effort":"low"},"build_small":{"model":"b:two"}}"#;
    assert_eq!(
        split(&parsed(old)).to_json(),
        r#"{"plan_small":{"model":"a:one","effort":"low"},"build_small":{"model":"b:two","effort":"low"}}"#
    );
}

#[test]
fn a_person_s_own_choices_lie_over_the_server_s_part_by_part() {
    let mut shared = kept(&parsed(
        r#"{"small_model":"a:one","small_effort":"low","review_model":"","plan_small_model":"a:one"}"#,
    ));
    let own = kept(&parsed(
        r#"{"small_effort":"high","execute_model":"b:two"}"#,
    ));
    laid(&own, &mut shared);
    assert_eq!(
        shared.to_json(),
        r#"{"small":{"model":"a:one","effort":"high"},"plan_small":{"model":"a:one","effort":"high"},"execute":{"model":"b:two"}}"#
    );
}
