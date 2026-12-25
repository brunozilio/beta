use super::mounts;
use crate::spec::Spec;
use crate::spec::tests::spec;
use local::sandbox::Posture;

#[test]
fn only_the_prototype_is_written_in_a_draft() {
    let held = |posture| mounts(&Spec { posture, ..spec() }, "l");
    let draft = held(Posture::Draft);
    let open: Vec<&String> = draft
        .iter()
        .filter(|each| !each.ends_with(",readonly"))
        .collect();
    assert_eq!(open.len(), 1, "{draft:?}");
    assert!(open[0].contains("target=/srv/task/.agents/prototype,"));
    assert!(open[0].ends_with("volume-subpath=.agents/prototype"));
    let frozen = held(Posture::Frozen);
    assert!(frozen.iter().all(|each| each.ends_with(",readonly")));
    assert_eq!(frozen.len() + 1, draft.len());
}
