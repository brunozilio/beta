use super::{Asked, Target, asked};

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn a_bare_mail_or_a_help_flag_asks_for_the_help() {
    for asked_for in ["mail", "mail help", "mail --help", "mail -h"] {
        assert_eq!(
            asked(&words(asked_for)),
            Ok(Some(Asked::Help)),
            "{asked_for}"
        );
    }
}

#[test]
fn other_commands_are_not_mail() {
    assert_eq!(asked(&words("init")), Ok(None));
    assert_eq!(asked(&[]), Ok(None));
}

#[test]
fn send_takes_one_target_a_sender_and_the_rest_as_the_message() {
    let sent = asked(&words("mail send --worktree a/b --from ci rebase now")).unwrap();
    assert_eq!(
        sent,
        Some(Asked::Send {
            to: Target::Worktree("a/b".to_string()),
            from: "ci".to_string(),
            text: "rebase now".to_string(),
        })
    );
    let plain = asked(&words("mail send --to 1-a hi")).unwrap();
    assert!(matches!(plain, Some(Asked::Send { from, .. }) if from == "terminal"));
    for wrong in [
        "mail send hi",
        "mail send --to 1-a --worktree w hi",
        "mail send --to 1-a",
        "mail send --to",
        "mail send --to 1-a --loud hi",
        "mail shout",
        "mail help me",
    ] {
        assert!(
            asked(&words(wrong)).unwrap_err().contains("usage"),
            "{wrong}"
        );
    }
}

#[test]
fn list_and_read_take_only_their_flags() {
    assert_eq!(
        asked(&words("mail list --json")),
        Ok(Some(Asked::List {
            json: true,
            here: false,
        }))
    );
    assert_eq!(
        asked(&words("mail list --here")),
        Ok(Some(Asked::List {
            json: false,
            here: true,
        }))
    );
    assert_eq!(
        asked(&words("mail read --as ci --follow")),
        Ok(Some(Asked::Read {
            name: "ci".to_string(),
            follow: true,
            json: false,
        }))
    );
    assert!(asked(&words("mail list extra")).is_err());
    assert!(asked(&words("mail read extra")).is_err());
}
