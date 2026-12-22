use super::{NAMES, all, diagnostics, touches};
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
    reminders.extend(touches(
        &Default::default(),
        &crate::tools::lsp::bundle::carried(),
    ));
    reminders.push(crate::tools::monitor::pair(&Default::default()).1);
    reminders.push(crate::tools::present_plan::pair().1);
    reminders.push(crate::tools::code::pair().1);
    reminders.push(crate::tools::cron::reminder(&Default::default()));
    let mut names: Vec<&str> = reminders.iter().map(|each| each.name).collect();
    for each in &reminders {
        let own = each.hooks.iter().all(|hook| hook.name() == each.name);
        assert!(own, "{}", each.name);
    }
    let snake = |name: &&str| {
        name.chars()
            .all(|letter| letter.is_ascii_lowercase() || letter == '_')
    };
    assert!(names.iter().all(snake), "{names:?}");
    assert!(names.iter().all(|name| NAMES.contains(name)), "{names:?}");
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
}
