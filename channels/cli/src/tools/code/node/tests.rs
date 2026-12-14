use super::*;
use crate::tools::code::testing::Talk;

#[test]
fn a_line_split_across_reads_is_heard_once_it_ends() {
    let (talk, _) = Talk::saying(&["{\"done\":", "{}}\n{\"ready\":true}\n"]);
    let mut node = Node::talking(Box::new(talk));
    assert_eq!(node.heard().unwrap(), None);
    let first = node.heard().unwrap().unwrap();
    assert!(first.get("done").is_some());
    assert!(node.heard().unwrap().unwrap().get("ready").is_some());
    assert_eq!(node.heard().unwrap(), None);
}

#[test]
fn the_runner_starts_hardened_with_the_prelude_in_its_command() {
    let line = command();
    assert!(line.contains("--permission --disallow-code-generation-from-strings"));
    let program = program();
    assert!(program.contains("vm.createContext"));
    assert!(program.contains("const HELPERS = ") && program.contains("const SHAPE = "));
    let packed = encoding::base64::encode(program.as_bytes());
    assert!(line.contains(&packed));
}
