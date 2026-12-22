use super::kept::refreshed;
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
fn a_plan_gives_its_goal_and_its_numbered_steps() {
    let read = outline(PIX);
    assert_eq!(text(&read, "title"), "Pix refund flow");
    assert_eq!(
        text(&read, "goal"),
        "Refund a paid Pix order from the back office, with a ledger line and an email to the customer."
    );
    assert_eq!(texts(&read, "steps").len(), 3);
    assert_eq!(texts(&read, "steps")[2], "Show **Refund** on a paid order.");
    assert_eq!(sections(&read, "after"), []);
}

fn sections(value: &Value, name: &str) -> Vec<(String, String)> {
    let each = list(value, name).iter();
    each.map(|section| {
        let read = |name| text(section, name).to_string();
        (read("title"), read("text"))
    })
    .collect()
}

fn pair(title: &str, text: &str) -> (String, String) {
    (title.to_string(), text.to_string())
}

const BLOCKED: &str = "# Export orders\n\n## Antes de executar\n\nO banco recusou:\n\n- **a leitura**: sem acesso\n\nSem isso, paro.\n\n## Contexto\n\nSupport exports orders by hand (`menu.js`).\n\n## O que muda\n\n1. Add `export.js`\n   - quote commas\n2. Link it from `/srv/app/.shop` and `~/.shop`\n\nShip behind a flag.\n\n## Files\n\n- `shop/page/export.js`: new\n- `shop/CLAUDE.md`\n- the usual build files\n\n## Como testar\n\n- `make check`\n\n### Manual\n\n```sh\n## not a heading\n```\n\n## Fora do escopo\n\n- Invoices, `CLAUDE.md`\n";

#[test]
fn what_stands_before_the_steps_and_after_them_comes_with_the_outline_in_order() {
    let read = outline(BLOCKED);
    assert_eq!(text(&read, "goal"), "");
    assert_eq!(
        sections(&read, "before"),
        [
            pair(
                "Antes de executar",
                "O banco recusou:\n\n- **a leitura**: sem acesso\n\nSem isso, paro."
            ),
            pair("Contexto", "Support exports orders by hand (`menu.js`).")
        ]
    );
    assert_eq!(text(&read, "heading"), "O que muda");
    assert_eq!(texts(&read, "details"), ["- quote commas", ""]);
    assert_eq!(
        sections(&read, "after"),
        [
            pair("", "Ship behind a flag."),
            pair(
                "Como testar",
                "- `make check`\n\n### Manual\n\n```sh\n## not a heading\n```"
            ),
            pair("Fora do escopo", "- Invoices, `CLAUDE.md`")
        ]
    );
}

#[test]
fn no_word_of_a_plan_but_its_list_of_files_is_missing_from_its_outline() {
    let long = "word ".repeat(200);
    let many: String = (1..=40).map(|at| format!("{at}. step{at}\n")).collect();
    let plans = [
        BLOCKED.to_string(),
        format!("# Big\n\n## Context\n\n{long}tail\n\n1. {long}ending\n"),
        format!("Intro.\n\nSecond paragraph.\n\n# Late title\n\n{many}\nafterword\n"),
        "# X\n\n## Cannot start\n\n## 1. One\n\nbody one\n\n## Between\n\nmiddle\n\n## 2. Two\n\nbody two\n\n## Empty end\n".to_string(),
        "# X\n\n## Goal\n\nFirst.\n\n> quoted\n\n| a | b |\n\n## Plan\n\n### Steps\n\nwhy\n\n- alpha\n- beta\n\n### Notes\n\ngamma\n".to_string(),
        "# X\n\n## Goals\n\nFirst.\n\n1. alpha\n2. beta\n\n## Paths\n\nthese two:\n\n- `a/b.rs`: one\n  under it\n- `a/b.rs`: twice\n- Makefile\n".to_string(),
    ];
    for plan in &plans {
        let shown = outline(plan).to_json();
        let listed = "- `shop/page/export.js`: new\n- `shop/CLAUDE.md`\n- the usual build files\n";
        let read = plan.replace(listed, "");
        let words = read.split(|each: char| !each.is_alphanumeric());
        let structure = ["Files", "Goal", "Plan", "Context"];
        for word in words.filter(|word| word.len() > 2 && !structure.contains(word)) {
            assert!(shown.contains(word), "{word} of {plan}");
        }
    }
}

#[test]
fn a_heading_right_above_the_first_step_is_said_once() {
    let headed =
        outline("# X\n\n## Goal\n\nWhy.\n\n## Cannot start\n\n## 1. One\n\na\n\n## 2. Two\n");
    assert_eq!(text(&headed, "goal"), "Why.");
    assert_eq!(text(&headed, "heading"), "");
    assert_eq!(sections(&headed, "before"), [pair("Cannot start", "")]);
    assert_eq!(texts(&headed, "details"), ["a", ""]);
    let said = outline("# X\n\nWhy.\n\n## Approach\n\nSlowly.\n\n1. One\n2. Two\n");
    assert_eq!(text(&said, "heading"), "");
    assert_eq!(sections(&said, "before"), [pair("Approach", "Slowly.")]);
}

#[test]
fn only_the_section_the_prompt_asks_for_by_name_is_left_out() {
    let asked = crate::prompts::planning(
        &crate::card::Card::blank("c", Vec::new()),
        Some(&crate::projects::Project(object(Vec::new()))),
    );
    assert!(asked.contains(&format!(
        "a section named {} listing",
        crate::prompts::FILES
    )));
    let plan = "# X\n\nWhy.\n\n1. One\n2. Two\n\n## Files\n\n- `a.rs`: new\n\n### Tests\n\n- `b.rs`\n\n## Testing\n\n- `a.test.js`: covers x\n\n## Arquivos\n\n- `c.rs`\n";
    let read = outline(plan);
    assert_eq!(
        sections(&read, "after"),
        [
            pair("Testing", "- `a.test.js`: covers x"),
            pair("Arquivos", "- `c.rs`")
        ]
    );
    let said = read.to_json();
    assert!(!said.contains("b.rs") && !said.contains("a.rs"));
}

#[test]
fn a_plan_kept_before_its_other_sections_were_read_gets_them() {
    let mut item = object(vec![
        ("kind", string("plan")),
        ("plan", string(BLOCKED)),
        (
            "outline",
            json::parse(r#"{"title":"Export orders","goal":"","steps":["Add `export.js`","Link it from `/srv/app/.shop` and `~/.shop`"],"files":[]}"#)
                .unwrap(),
        ),
    ]);
    refreshed(&mut item, false);
    assert_eq!(item.get("outline"), Some(&outline(BLOCKED)));
    let one = "# X\n\n## Step 1: Only\n\nbody\n\n## Risks\n\n1. a\n2. b\n";
    let mut item = object(vec![
        ("kind", string("plan")),
        ("plan", string(one)),
        ("outline", json::parse(r#"{"steps":["Only"]}"#).unwrap()),
    ]);
    refreshed(&mut item, true);
    let read = item.get("outline").unwrap();
    assert_eq!(texts(read, "steps"), ["Only"]);
    assert_eq!(sections(read, "after"), [pair("Risks", "1. a\n2. b")]);
    let mut none = object(vec![("kind", string("plan")), ("outline", Value::Null)]);
    let before = none.clone();
    refreshed(&mut none, false);
    assert_eq!(none, before);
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

const TESTED: &str = "# Exportar pedidos\n\n## Contexto\n\nPor que.\n\n## O que muda\n\n1. Botao\n2. Arquivo\n\n## Testes\n\n1. abre\n2. clica\n3. baixa\n4. confere\n";

#[test]
fn the_first_numbered_list_is_the_steps_in_any_language_however_long_a_later_one_is() {
    let read = outline(TESTED);
    assert_eq!(texts(&read, "steps"), ["Botao", "Arquivo"]);
    assert_eq!(text(&read, "heading"), "O que muda");
    assert_eq!(sections(&read, "after")[0].0, "Testes");
}

#[test]
fn the_section_the_prompt_names_steps_wins_over_every_other_list() {
    let project = crate::projects::Project(object(Vec::new()));
    let card = crate::card::Card::blank("c", Vec::new());
    for project in [Some(&project), None] {
        let asked = crate::prompts::planning(&card, project);
        assert!(asked.contains(&format!("a section named {STEPS_SECTION}, a numbered list")));
    }
    let plan = "# X\n\n## Changes\n\n1. no\n\n## 1. Alpha\n\n## 2. Beta\n\n## Steps\n\n1. First\n2. Second\n";
    assert_eq!(texts(&outline(plan), "steps"), ["First", "Second"]);
    let dashed = "# X\n\n## Perguntas\n\n1. no\n\n## Steps\n\n- First\n- Second\n";
    assert_eq!(texts(&outline(dashed), "steps"), ["First", "Second"]);
}

#[test]
fn a_heading_about_testing_never_gives_the_steps_by_a_loose_word() {
    for heading in [
        "Test plan",
        "How to verify the change",
        "Testing approach",
        "Changes to check",
        "How it works",
        "Exchange rates",
    ] {
        let plan = format!("# X\n\n## O que muda\n\n1. One\n\n## {heading}\n\n1. a\n2. b\n");
        assert_eq!(texts(&outline(&plan), "steps"), ["One"], "{heading}");
    }
    let plan = "# X\n\n## Risks\n\n1. a\n2. b\n\n## What changes\n\n1. One\n";
    assert_eq!(texts(&outline(plan), "steps"), ["One"]);
}

#[test]
fn a_kept_plan_takes_the_right_steps_unless_a_person_wrote_the_ones_it_has() {
    let old = json::parse(r#"{"steps":["abre","clica","baixa","confere"]}"#).unwrap();
    let plan = object(vec![
        ("kind", string("plan")),
        ("plan", string(TESTED)),
        ("outline", old),
    ]);
    let verdict = |edited: bool| {
        object(vec![
            ("kind", string("verdict")),
            ("edited", Value::Bool(edited)),
        ])
    };
    let steps = |items: Vec<Value>| {
        let mut items = items;
        reread(&mut items);
        texts(items[0].get("outline").unwrap(), "steps").len()
    };
    assert_eq!(steps(vec![plan.clone()]), 2);
    assert_eq!(steps(vec![plan.clone(), verdict(false)]), 2);
    assert_eq!(steps(vec![plan.clone(), verdict(true)]), 4);
    assert_eq!(steps(vec![plan.clone(), plan, verdict(true)]), 2);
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
fn what_a_code_block_numbers_is_no_step() {
    let plan = "# X\n\n```\n1. not a step\n```\n\n1. Call `card.items` and `cargo test` in `src/a.rs:12`\n2. Visit `https://a.example/b.rs`";
    let read = outline(plan);
    assert_eq!(texts(&read, "steps").len(), 2);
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
