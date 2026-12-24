use super::{Policy, Risk, frees, judged, told};
use crate::asks::Answered;
use crate::card::{Card, item};
use crate::moding::EDIT;
use crate::people::Person;
use crate::review::reviewed;
use crate::testing::parsed;
use crate::value::{object, string, text, whole};
use json::Value;

fn risk([context, iteration, review, rollout]: [u8; 4]) -> Risk {
    let given = format!(
        r#"{{"context":{context},"iteration":{iteration},"review":{review},"rollout":{rollout}}}"#
    );
    let why = format!("read {context}{iteration}{review}{rollout}");
    Risk::read(&parsed(&given), why).unwrap()
}

#[test]
fn the_first_policy_that_matches_the_scores_is_the_one() {
    for (scores, policy) in [
        ([1, 1, 1, 1], Policy::Autonomous),
        ([2, 1, 1, 1], Policy::Autonomous),
        ([1, 1, 1, 2], Policy::Autonomous),
        ([1, 1, 2, 1], Policy::Guided),
        ([2, 1, 1, 2], Policy::Guided),
        ([3, 2, 2, 2], Policy::Guided),
        ([1, 3, 1, 1], Policy::DraftFirst),
        ([1, 1, 3, 1], Policy::DraftFirst),
        ([1, 1, 1, 3], Policy::Supervised),
        ([3, 3, 2, 2], Policy::Supervised),
        ([3, 3, 3, 2], Policy::Supervised),
        ([3, 3, 3, 3], Policy::Blocked),
    ] {
        assert_eq!(risk(scores).policy(), policy, "{scores:?}");
        let needs = policy != Policy::Autonomous;
        let kept = judged(Some(&risk(scores)), "");
        assert_eq!(kept.get("needs"), Some(&Value::Bool(needs)), "{scores:?}");
    }
}

#[test]
fn a_score_that_is_missing_or_out_of_the_scale_is_no_score_and_calls_a_person() {
    for given in [
        "{}",
        r#"{"context":1,"iteration":1,"review":1}"#,
        r#"{"context":1,"iteration":1,"review":1,"rollout":0}"#,
        r#"{"context":1,"iteration":1,"review":1,"rollout":4}"#,
        r#"{"context":1,"iteration":1,"review":1,"rollout":-1}"#,
        r#"{"context":1,"iteration":1,"review":1.5,"rollout":1}"#,
        r#"{"context":"low","iteration":1,"review":1,"rollout":1}"#,
    ] {
        assert_eq!(Risk::read(&parsed(given), String::new()), None, "{given}");
    }
    assert_eq!(judged(None, "").get("needs"), Some(&Value::Bool(true)));
}

#[test]
fn parts_read_apart_keep_the_highest_of_each_score_and_the_reason_of_the_riskiest() {
    let whole = risk([1, 1, 1, 2]).joined(risk([2, 1, 1, 3]));
    let kept = judged(Some(&whole), "");
    assert_eq!(text(&kept, "line"), "C2 I1 R1 K3 = 7, supervised");
    assert_eq!(text(&kept, "why"), "read 2113");
    let low = risk([3, 1, 1, 1]).joined(risk([1, 1, 1, 1]));
    assert_eq!(text(&judged(Some(&low), ""), "why"), "read 3111");
    let three = risk([2, 1, 1, 1]).joined(risk([1, 2, 1, 1]));
    let three = three.joined(risk([1, 1, 1, 3]));
    let kept = judged(Some(&three), "");
    assert_eq!(text(&kept, "line"), "C2 I2 R1 K3 = 8, supervised");
    assert_eq!(text(&kept, "why"), "read 1113");
}

#[test]
fn a_pipeline_or_a_migration_is_never_a_low_risk_whatever_the_model_says() {
    for path in [
        ".github/workflows/check.yml",
        "api/.github/workflows/check.yml",
        ".github/actions/setup/action.yml",
        ".circleci/config.yml",
        ".gitlab-ci.yml",
        "ci/build.gitlab-ci.yaml",
        ".gitlab-ci/deploy.yml",
        "azure-pipelines.yml",
        "azure-pipelines-release.yml",
        ".azure-pipelines/release.yml",
        "azure-pipelines/templates/build.yaml",
        "bitbucket-pipelines.yml",
        "Jenkinsfile",
        "api/Jenkinsfile.release",
        "ci/release.jenkinsfile",
        "ci/jenkinsfile-prod",
        "ci/Jenkinsfile_prod.groovy",
        "db/migrations/0001_users.rb",
        "prisma/schema.SQL",
        "db/structure.sql",
        "sql/0043.sql",
        "db/20240102_add_users.sql",
        "db/V2__users.sql",
        "db/R__views.sql",
        "db/users-migration.sql",
        r#""db/0043_a\303\247\303\243o.sql""#,
    ] {
        let raised = risk([1, 1, 1, 1]).over([path.to_string()].iter());
        assert_eq!(raised.policy(), Policy::Supervised, "{path}");
    }
    for path in [
        "src/migrate.ts",
        "docs/workflows.md",
        "docs/jenkinsfile-examples.md",
        "docs/Jenkinsfile.md",
        "docs/azure-pipelines-guide.md",
        "docs/azure-pipelines/guide.md",
        "docs/azure-pipelines-guide/example.yaml",
        "docs/gitlab-cinema.yaml",
        "docs/my.gitlab-cinema/list.yml",
        "docs/about-azure-pipelines.yml",
        "src/jenkinsfile_parser.rs",
        "src/bitbucket-pipelines.ts",
        "docs/my.circleci/notes.md",
        "src/sql.rs",
        "src/queries/active_users.sql",
        "tests/data/seed.sql",
        "reports/views.sql",
        "0043/list.sql",
    ] {
        let same = risk([1, 1, 1, 1]).over([path.to_string()].iter());
        assert_eq!(same.policy(), Policy::Autonomous, "{path}");
    }
}

#[test]
fn a_problem_only_a_specialist_or_a_person_can_judge_still_calls_one() {
    let low = risk([1, 1, 1, 1]);
    for (plan, judge) in [
        ("# Plan\nDD6: I1 D3 S1 T1 P1 B1 = 8, focused", "domain"),
        ("- `DD6: I1 D1 S1 T3 P1 B1 = 8, focused`", "outcome"),
        ("DD6: I1 D3 S1 T1 P1 B1 = 8\nDD6: I1 D2 S1 T2 P1 B1 = 8", ""),
        (
            "DD6: I1 D3 S1 T1 P1 B1 = 8, focused\nDD6: criteria used",
            "domain",
        ),
        (
            "DD6: I1 D1 S1 T3 P1 B1 = 8\nDD6: I1 D1 S1 T1 P1 = 5",
            "outcome",
        ),
        ("DD6: I1 D3 S1 T1 P1 B4\nDD6: see above", "domain"),
        ("Fix D3 and T3", ""),
        ("", ""),
    ] {
        let kept = judged(Some(&low), plan);
        assert_eq!(text(&kept, "judge"), judge, "{plan}");
        let needs = Value::Bool(!judge.is_empty());
        assert_eq!(kept.get("needs"), Some(&needs), "{plan}");
    }
}

#[test]
fn a_plan_approved_after_the_reading_changes_who_judges_what_was_read() {
    let accepted = Answered {
        mode: Some(EDIT),
        ..Answered::default()
    };
    let approved = |scores: [u8; 4], plan: &str| {
        let mut card = Card::blank("c", Vec::new());
        let kept = judged(Some(&risk(scores)), "");
        card.set("opinion", object(vec![("risk", kept)]));
        card.push(item("plan", vec![("plan", string(plan))]));
        reviewed(&mut card, &Person::server(), &accepted);
        let kept = card.0.get("opinion").and_then(|held| held.get("risk"));
        let kept = kept.cloned().unwrap();
        let needs = kept.get("needs") == Some(&Value::Bool(true));
        assert_eq!(frees(&card), !needs);
        (needs, text(&kept, "judge").to_string())
    };
    let hard = "DD6: I1 D1 S1 T3 P1 B1 = 8, focused";
    let easy = "DD6: I1 D1 S1 T1 P1 B1 = 6, light";
    assert_eq!(approved([1, 1, 1, 1], hard), (true, "outcome".to_string()));
    assert_eq!(approved([1, 1, 1, 1], easy), (false, String::new()));
    assert_eq!(approved([1, 1, 2, 1], easy), (true, String::new()));
}

#[test]
fn only_a_task_read_as_low_risk_goes_on_without_a_person() {
    let mut card = Card::blank("c", Vec::new());
    assert!(!frees(&card) && told(&card).is_empty());
    for (scores, free) in [([1, 1, 1, 1], true), ([1, 1, 2, 1], false)] {
        let kept = judged(Some(&risk(scores)), "");
        assert_eq!(whole(&kept, "sum"), Some(scores.iter().sum::<u8>().into()));
        card.set("opinion", object(vec![("risk", kept)]));
        assert_eq!(frees(&card), free);
    }
    assert_eq!(told(&card), "C1 I1 R2 K1 = 5, guided");
}
