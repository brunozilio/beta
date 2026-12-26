use super::ran;
use crate::testing::{Folder, program};

#[test]
fn a_refusal_says_why_and_not_where_to_read_more() {
    let folder = Folder::new("refused");
    let runtime = folder.0.join("runtime");
    let script = "#!/bin/sh\necho 'docker: no such path in the volume' >&2\necho >&2\necho \"Run 'docker run --help' for more information\" >&2\nexit 125\n";
    program(&runtime, script);
    let why = ran(&runtime.to_string_lossy(), &["run"]).unwrap_err();
    assert!(why.ends_with("docker: no such path in the volume"), "{why}");
}
