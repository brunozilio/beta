use super::{ISSUE, Stage, behind, due};
use crate::card::Card;
use crate::jira::Standing;
use crate::owing::step;
use crate::value::{string, text};

fn at(status: &str, category: &str) -> Standing {
    Standing {
        status: status.to_string(),
        category: category.to_string(),
        comments: Vec::new(),
    }
}

#[test]
fn an_issue_moves_only_forward_and_never_from_where_somebody_else_put_it() {
    let moves = |status, category, stage| behind(&at(status, category), stage, "Selected");
    assert!(moves("To Do", "new", Stage::Started));
    assert!(moves("In Progress", "indeterminate", Stage::Reviewed));
    assert!(moves("em revisão", "indeterminate", Stage::Finished));
    assert!(moves("Selected", "indeterminate", Stage::Started));
    assert!(!moves("In Progress", "indeterminate", Stage::Started));
    assert!(!moves("In Review", "indeterminate", Stage::Started));
    assert!(!moves("Released", "done", Stage::Reviewed));
    assert!(!moves("Done", "done", Stage::Finished));
    assert!(!moves("QA", "indeterminate", Stage::Reviewed));
}

#[test]
fn only_a_task_that_came_from_jira_owes_a_move() {
    let mut card = Card::blank("a", Vec::new());
    due(&mut card, Stage::Started, None);
    assert!(step(&card, ISSUE).is_none());
    let fields = vec![("source", string("jira")), ("jiraStatus", string("To Do"))];
    let mut card = Card::blank("b", fields);
    due(&mut card, Stage::Reviewed, Some("opened"));
    let owed = step(&card, ISSUE).unwrap();
    assert_eq!(
        (text(&owed, "stage"), text(&owed, "from")),
        ("reviewed", "To Do")
    );
}
