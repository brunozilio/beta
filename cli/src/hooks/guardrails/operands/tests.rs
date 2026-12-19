use super::*;

fn none(_: &str, _: &[String]) -> Vec<String> {
    Vec::new()
}

fn emptied(name: &str, rest: &[String]) -> Vec<String> {
    match name {
        "truncate" => plain(rest).into_iter().cloned().collect(),
        _ => Vec::new(),
    }
}

#[test]
fn redirections_and_the_programs_that_write_in_place_name_their_files() {
    let command = "echo x > a.md; tee b.md c.md; dd if=in of=d.md; cp e.md f; sed -i s/a/b/ g.md";
    assert_eq!(
        written(command, false, none),
        [
            "a.md", "b.md", "c.md", "d.md", "f", "f/e.md", "s/a/b/", "g.md"
        ]
    );
    assert!(written("sed s/a/b/ g.md; cat h.md; echo x 2>&1", false, none).is_empty());
    assert!(written("tee *.md $OUT", false, none).is_empty());
}

#[test]
fn programs_that_replace_a_name_count_only_when_asked() {
    let command = "mv a.md b.md; ln c.md d.md; install e.md bin";
    assert!(written(command, false, none).is_empty());
    assert_eq!(
        written(command, true, none),
        ["b.md", "b.md/a.md", "d.md", "d.md/c.md", "bin", "bin/e.md"]
    );
}

#[test]
fn a_program_this_list_does_not_know_is_left_to_the_caller() {
    let command = "truncate -s 0 a.md; tee b.md";
    assert_eq!(written(command, false, none), ["b.md"]);
    assert_eq!(written(command, false, emptied), ["a.md", "b.md"]);
}
