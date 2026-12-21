use super::*;
use crate::value::{list, text};

const PIX: &str = "# Pix refund flow\n\nRefund a paid Pix order from the back office,\nwith a ledger line and an email to the customer.\n\n1. Add a refund endpoint in `pix/client.rs`.\n2. Record every refund in `src/ledger.rs`.\n3. Show **Refund** on a paid order.\n\n## Files\n\n- `orders/OrderActions.tsx` — the button\n- emails/refund.mjml\n";

fn texts(value: &Value, name: &str) -> Vec<String> {
    list(value, name)
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

#[test]
fn a_plan_gives_its_goal_its_numbered_steps_and_the_files_it_names() {
    let read = outline(PIX);
    assert_eq!(text(&read, "title"), "Pix refund flow");
    assert_eq!(
        text(&read, "goal"),
        "Refund a paid Pix order from the back office, with a ledger line and an email to the customer."
    );
    assert_eq!(texts(&read, "steps").len(), 3);
    assert_eq!(texts(&read, "steps")[2], "Show **Refund** on a paid order.");
    assert_eq!(
        texts(&read, "files"),
        [
            "orders/OrderActions.tsx",
            "emails/refund.mjml",
            "pix/client.rs",
            "src/ledger.rs"
        ]
    );
}

#[test]
fn a_heading_that_only_says_plan_gives_no_title() {
    for plan in [
        "# Plan\n\n1. One",
        "# The plan:\n\n1. One",
        "# Implementation Plan\n\n1. One",
    ] {
        assert_eq!(text(&outline(plan), "title"), "", "{plan}");
    }
    assert_eq!(
        text(&outline("# Plan: Webhooks v2\n\n1. One"), "title"),
        "Webhooks v2"
    );
    assert_eq!(
        text(&outline("# Plan — Webhooks v2\n\n1. One"), "title"),
        "Webhooks v2"
    );
}

#[test]
fn the_list_under_a_steps_heading_wins_over_a_longer_one_elsewhere() {
    let plan = "# X\n\n## Risks\n\n1. a\n2. b\n3. c\n4. d\n\n## Steps\n\n1. First\n2. Second\n";
    assert_eq!(texts(&outline(plan), "steps"), ["First", "Second"]);
}

#[test]
fn numbered_headings_are_steps_when_the_plan_has_them() {
    let plan =
        "# X\n\n## Steps\n\n### 1. Refund endpoint\n\n1. sub\n\n### 2. Ledger record\n\nText.";
    assert_eq!(
        texts(&outline(plan), "steps"),
        ["Refund endpoint", "Ledger record"]
    );
    let plan = "# X\n\n### Step 1: Read\n\n### Step 2: Write\n";
    assert_eq!(texts(&outline(plan), "steps"), ["Read", "Write"]);
}

#[test]
fn bullets_under_a_steps_heading_are_steps_when_nothing_is_numbered() {
    let plan = "# X\n\nGoal here.\n\n## Changes\n\n- Add a thing\n- Remove another\n";
    assert_eq!(
        texts(&outline(plan), "steps"),
        ["Add a thing", "Remove another"]
    );
}

#[test]
fn a_plan_without_steps_has_no_outline() {
    assert_eq!(outline("# Notes\n\nJust prose, nothing else."), Value::Null);
    assert_eq!(outline(""), Value::Null);
}

#[test]
fn code_blocks_and_words_that_are_not_paths_stay_out() {
    let plan = "# X\n\n```\n1. not a step\n```\n\n1. Call `card.items` and `cargo test` in `src/a.rs:12`\n2. Visit `https://a.example/b.rs`";
    let read = outline(plan);
    assert_eq!(texts(&read, "steps").len(), 2);
    assert_eq!(texts(&read, "files"), ["src/a.rs"]);
}

#[test]
fn sizes_are_bounded() {
    let many: String = (1..=50)
        .map(|at| format!("{at}. {}\n", "x".repeat(900)))
        .collect();
    let read = outline(&format!("# X\n\n{many}"));
    let steps = texts(&read, "steps");
    assert_eq!(steps.len(), STEPS);
    assert!(steps.iter().all(|step| step.chars().count() == LONG));
}

#[test]
fn the_plan_item_keeps_the_text_beside_its_outline() {
    let made = planned(PIX);
    assert_eq!(text(&made, "kind"), "plan");
    assert_eq!(text(&made, "plan"), PIX);
    assert!(
        made.get("outline")
            .is_some_and(|outline| *outline != Value::Null)
    );
}
