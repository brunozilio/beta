use super::all;

#[test]
fn every_command_has_a_unique_name_and_a_description() {
    let commands = all();
    let mut names: Vec<&str> = commands.iter().map(|command| command.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), commands.len());
    assert!(
        commands
            .iter()
            .all(|command| !command.description().is_empty())
    );
}
