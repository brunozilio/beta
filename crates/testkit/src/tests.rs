use super::Memory;
use sdk::ports::Files;

#[test]
fn a_file_in_memory_has_one_name_until_a_test_gives_it_more() {
    let memory = Memory::default();
    memory.write("/work/notes.md", "kept").unwrap();
    assert_eq!(memory.links("/work/notes.md"), Ok(1));
    memory.set_links("/work/notes.md", 2);
    assert_eq!(memory.links("/work/notes.md"), Ok(2));
}

#[test]
fn a_path_that_is_no_file_in_memory_has_no_names_to_count() {
    let memory = Memory::default();
    memory.write("/work/docs/notes.md", "kept").unwrap();
    memory.set_links("/work/gone.md", 3);
    for path in ["/work/docs", "/work/gone.md"] {
        let refused = memory.links(path).unwrap_err();
        assert!(refused.contains("is not a file"), "{refused}");
    }
}
