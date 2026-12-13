use super::*;
use testkit::{Rig, args};

fn rig() -> Rig {
    Rig::new()
            .with_file("/work/.gitignore", "build/\n")
            .with_file(
                "/work/src/main/java/com/acme/Order.java",
                "package com.acme;\n\npublic class Order {\n    public long total() {\n        return 0;\n    }\n}\n",
            )
            .with_file(
                "/work/src/main/java/com/acme/Checkout.java",
                "package com.acme;\n\npublic class Checkout {\n    public void pay(Order order) {\n        order.total();\n    }\n}\n",
            )
            .with_file(
                "/work/web/cypress/e2e/cart.cy.ts",
                "describe('cart', () => {\n  it('pays', () => {\n    cy.payByCard();\n  });\n});\n",
            )
            .with_file(
                "/work/web/cypress/support/commands.ts",
                "Cypress.Commands.add('payByCard', () => {\n  cy.get('#card').click();\n});\n",
            )
            .with_file(
                "/work/build/generated/Order.java",
                "public class Order {}\n",
            )
            .with_file("/work/README.md", "# Shop\n")
}

#[test]
fn the_map_ranks_the_referenced_files_first_and_skips_ignored_ones() {
    let out = RepoMap.run(&rig().ctx(), &args("{}")).unwrap();
    let files: Vec<&str> = out.lines().filter(|line| !line.starts_with(' ')).collect();
    assert_eq!(
        files,
        vec![
            "src/main/java/com/acme/Order.java",
            "web/cypress/support/commands.ts",
            "src/main/java/com/acme/Checkout.java",
        ]
    );
    assert!(out.contains("  3: public class Order\n  4:     public long total()"));
    assert!(!out.contains("build/"));
}

#[test]
fn a_focus_puts_its_file_first() {
    let input = args(r#"{"focus":"/work/src/main/java/com/acme/Checkout.java"}"#);
    let out = RepoMap.run(&rig().ctx(), &input).unwrap();
    assert!(
        out.starts_with("src/main/java/com/acme/Checkout.java\n"),
        "{out}"
    );
}

#[test]
fn a_focus_that_matches_nothing_says_so() {
    let out = RepoMap
        .run(&rig().ctx(), &args(r#"{"focus":"Nothing"}"#))
        .unwrap();
    assert!(out.ends_with("so the map is not focused."));
}

#[test]
fn the_map_fits_the_token_budget() {
    let mut rig = Rig::new();
    for index in 0..300 {
        let text = format!("def handler_{index}(request, response, context):\n    pass\n");
        rig = rig.with_file(&format!("/work/app/module_{index}.py"), &text);
    }
    let out = RepoMap.run(&rig.ctx(), &args(r#"{"tokens":200}"#)).unwrap();
    assert!(out.len() <= 200 * CHARS_PER_TOKEN, "{}", out.len());
    assert!(out.contains("more files ranked lower"));
}

#[test]
fn files_that_hold_credentials_are_never_read() {
    let rig = Rig::new()
        .with_file("/work/app.py", "def handler():\n    pass\n")
        .with_file("/work/deploy/signing.key", "def leaked():\n")
        .with_file("/work/.aws/lambda.py", "def aws_secret():\n    pass\n");
    let out = RepoMap.run(&rig.ctx(), &args("{}")).unwrap();
    assert!(out.contains("def handler()"), "{out}");
    assert!(
        !out.contains("leaked") && !out.contains("aws_secret"),
        "{out}"
    );
}

#[test]
fn a_folder_without_source_files_says_so() {
    let rig = Rig::new().with_file("/work/notes.md", "hello\n");
    let out = RepoMap.run(&rig.ctx(), &args("{}")).unwrap();
    assert!(out.starts_with("No Rust, Java"));
}

#[test]
fn is_read_only_and_declares_its_folder() {
    assert!(RepoMap.read_only());
    assert_eq!(RepoMap.paths(&args(r#"{"folder":"src"}"#)), vec!["src"]);
}

#[test]
fn declared_names_a_file_s_declarations_once_and_refuses_paths_outside() {
    let rig = rig();
    let files = &rig.files;
    assert_eq!(
        declared(files, "/work", "src/main/java/com/acme/Order.java"),
        vec!["Order", "total"]
    );
    assert!(declared(files, "/work", "README.md").is_empty());
    assert!(declared(files, "/work", "../etc/Order.java").is_empty());
    assert!(declared(files, "/work", "missing.rs").is_empty());
}
