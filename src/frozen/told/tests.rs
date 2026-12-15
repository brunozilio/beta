use super::super::restore::Restore;
use super::super::seen::Found;
use super::{RESTORED, RESTORING, TOLD, told};
use sdk::hook::HookResult;

fn found(changed: &[&str], restored: &[&str]) -> Found {
    let owned = |paths: &[&str]| paths.iter().map(|path| (*path).to_string()).collect();
    Found {
        changed: owned(changed),
        restored: owned(restored),
        fresh: owned(changed),
    }
}

fn restore(paths: &[&str]) -> Restore {
    Restore {
        command: "git -C '/w' --literal-pathspecs checkout -- 'a'".to_string(),
        paths: paths.iter().map(|path| (*path).to_string()).collect(),
    }
}

fn filled(template: &str, paths: &str) -> String {
    template.replace("{}", paths)
}

#[test]
fn nothing_changed_is_nothing_said() {
    assert_eq!(told(&found(&[], &[]), None), HookResult::default());
}

#[test]
fn a_change_git_restores_hands_the_program_the_restore_and_tells_both() {
    let restore = restore(&["/w/a"]);
    let answer = told(&found(&["/w/a"], &[]), Some(&restore));
    assert_eq!(answer.run, vec![restore.work()]);
    let context = answer.context.unwrap();
    assert!(context.starts_with("STOP.") && context.contains(&restore.command));
    assert!(context.contains("do not run that again"));
    assert!(!context.contains("Git cannot put back"));
    assert_eq!(answer.show.unwrap(), filled(RESTORING, "/w/a"));
    assert_eq!(answer.block, None);
}

#[test]
fn what_git_cannot_restore_is_left_to_the_model_by_name() {
    let restore = restore(&["/w/a"]);
    let answer = told(&found(&["/w/a", "/w.frozen"], &[]), Some(&restore));
    let context = answer.context.unwrap();
    assert!(context.contains("Git cannot put back /w.frozen that way"));
    assert!(context.contains("git checkout HEAD -- <path>"));
    assert_eq!(answer.run.len(), 1);
}

#[test]
fn a_change_with_no_restore_is_told_as_before_and_asks_for_no_work() {
    let answer = told(&found(&["/w.frozen"], &["/w/b"]), None);
    assert_eq!(answer.run, Vec::new());
    let context = answer.context.unwrap();
    assert!(context.starts_with("STOP.") && context.contains("git checkout HEAD -- <path>"));
    assert_eq!(answer.show.unwrap(), filled(TOLD, "/w.frozen"));
}

#[test]
fn a_file_back_as_it_was_is_said_to_the_model_and_to_the_person() {
    let answer = told(&found(&[], &["/w/a"]), None);
    assert_eq!(answer.context.unwrap(), "Restored as frozen: /w/a. Go on.");
    assert_eq!(answer.show.unwrap(), filled(RESTORED, "/w/a"));
    assert_eq!(answer.run, Vec::new());
}

#[test]
fn every_note_shown_to_the_person_is_translated_in_every_language() {
    let offer = crate::offer().unwrap();
    assert_eq!(offer.words.len(), 5);
    for (language, text) in &offer.words {
        for shown in [RESTORING, TOLD, RESTORED] {
            let line = format!("\n{shown}\t");
            assert!(format!("\n{text}").contains(&line), "{language}: {shown}");
        }
    }
}
