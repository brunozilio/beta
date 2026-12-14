use super::{all, diagnostics};
use crate::tools::lsp::Servers;
use sdk::Platform;

#[test]
fn every_reminder_has_its_own_short_snake_case_name() {
    let platform = Platform {
        os: "linux".to_string(),
        arch: "x86_64".to_string(),
    };
    let mut reminders = all(&platform, Vec::new());
    reminders.extend(diagnostics(&Servers::default(), true));
    let mut names: Vec<&str> = reminders.iter().map(|each| each.reminder.name()).collect();
    for each in &reminders {
        let own = each
            .hooks
            .iter()
            .all(|hook| hook.name() == each.reminder.name());
        assert!(own, "{}", each.reminder.name());
    }
    let snake = |name: &&str| {
        name.chars()
            .all(|letter| letter.is_ascii_lowercase() || letter == '_')
    };
    assert!(names.iter().all(snake), "{names:?}");
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
}
