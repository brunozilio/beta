use super::{VERBS, named};

fn words(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_string).collect()
}

#[test]
fn a_command_is_named_by_its_verbs_and_never_by_what_follows() {
    for (line, wanted) in [
        ("plugins install owner/repo", Some("plugins install")),
        ("on ana@10.0.0.1 /srv", Some("on")),
        ("sign-in claude", Some("sign-in claude")),
        ("daemon status", Some("daemon status")),
        ("daemon busy", None),
        ("daemon update waiting", None),
        ("-p secret", None),
    ] {
        assert_eq!(named(&words(line)).as_deref(), wanted, "{line}");
    }
}

#[test]
fn every_command_the_program_takes_is_one_the_audit_names() {
    let source = include_str!("../dispatch.rs");
    let chosen = source.split("fn printed(").nth(1).unwrap();
    let taken = chosen.matches("::asked(args)?").count();
    let (print, accounts_only_reads, the_board_notes_title_and_probe, web_and_server) =
        (1, 1, 2, 1);
    assert_eq!(
        taken - print - accounts_only_reads - the_board_notes_title_and_probe + web_and_server,
        VERBS.len(),
        "name the new command in VERBS"
    );
}
