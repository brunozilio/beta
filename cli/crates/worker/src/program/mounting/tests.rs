use super::{mounts, parts};
use crate::spec::Spec;
use crate::spec::tests::spec;
use crate::testing::{Folder, program};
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

#[test]
fn a_prototype_is_announced_only_where_a_part_of_a_volume_can_be_mounted() {
    let folder = Folder::new("parts");
    let log = folder.0.join("log");
    let old = folder.0.join("old");
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\n[ \"$1\" != import ] || cat > /dev/null\ncase \"$*\" in *volume-subpath*) echo 'needs API 1.45' >&2; exit 1 ;; esac\n",
        log.display()
    );
    program(&old, &script);
    assert!(!parts((&old.to_string_lossy(), "l")));
    let said = std::fs::read_to_string(&log).unwrap();
    for gone in ["rm -f ", "volume rm ", "image rm "] {
        assert!(said.lines().any(|line| line.starts_with(gone)), "{said}");
    }
    let new = folder.0.join("new");
    program(&new, "#!/bin/sh\n[ \"$1\" != import ] || cat > /dev/null\n");
    assert!(parts((&new.to_string_lossy(), "l")));
    if std::env::var(sys::brand::variable("DOCKER_IMAGE")).is_ok() {
        assert!(parts(("docker", "l")));
    }
}
