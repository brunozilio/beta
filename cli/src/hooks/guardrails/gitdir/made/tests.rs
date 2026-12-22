use super::{below, folders};

#[test]
fn a_folder_mktemp_has_just_made_is_known_by_the_name_that_keeps_it() {
    for command in [
        "d=$(mktemp -d /tmp/probe-XXXX); cd $d; git init -q; rm -rf $d",
        "d=\"$(mktemp -d /tmp/probe-XXXX)\" && ls \"$d/.git\"",
        "d=$(mktemp -d); ls $d/.git",
        "d=$(mktemp -d -p /tmp probe-XXXX); ls $d/.git",
        "set -e; d=$(mktemp --directory '/tmp/a.XXXXXX'); ls ${d}/.git",
    ] {
        assert_eq!(folders(command), ["d"], "{command}");
    }
}

#[test]
fn what_cannot_be_told_for_sure_is_not_followed() {
    for command in [
        "d=$(mktemp -d /tmp/$x/XXXX); ls $d/.git",
        "d=$(mktemp /tmp/a-XXXX); ls $d/.git",
        "d=$(mktemp -du /tmp/a-XXXX); ls $d/.git",
        "d=$(mktemp -d --dry-run); ls $d/.git",
        "d=$(mktemp -d); ln -s /work/api $d/x; echo x > $d/x/.git/hooks/post-commit",
        "d=$(mktemp -d); rm -rf $d; mv /work/api $d; rm -rf $d/.git",
        "d=$(mktemp -d /tmp/a-XXXX); d=/work/app; rm -rf $d/.git",
        "d=$(mktemp -d /tmp/a-XXXX); for d in api web; do rm -rf $d/.git; done",
        "d=$(mktemp -d /tmp/a-XXXX); read d < x; rm -rf $d/.git",
        "d=$(mktemp -d /tmp/a-XXXX); unset d; rm -rf $d/.git",
        "d=$(mktemp -d /tmp/a-XXXX); eval \"$x\"; rm -rf $d/.git",
        "d=$(mktemp -d /tmp/a-XXXX); rm -rf ${d%/*}/.git",
        "d=$(mktemp -d /tmp/a-XXXX)/x; rm -rf $d/.git && d+=1",
    ] {
        assert!(folders(command).is_empty(), "{command}");
    }
}

#[test]
fn only_what_lies_below_the_folder_is_its_own() {
    let folders = ["d".to_string()];
    assert!(below(&folders, "$d/.git") && below(&folders, "${d}/.git/config"));
    for other in [
        "$d",
        "$dir/.git",
        "$d/../api/.git",
        "$d/$x/.git",
        "a/$d/.git",
    ] {
        assert!(!below(&folders, other), "{other}");
    }
}
