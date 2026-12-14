use super::Worktrees;
use crate::hooks::guardrails::testing::{attempt, edit, read};

const CHECKOUTS: [&str; 2] = ["/work/app", "/work/app/services/pay"];

fn rail() -> Worktrees {
    Worktrees::new(
        CHECKOUTS.map(str::to_string).to_vec(),
        &json::Value::Null,
        "",
    )
}

fn edited(path: &str) -> Result<(), String> {
    rail().check(&edit(&[path]).get(), &[])
}

fn ran(command: &str, folder: Option<&str>) -> Result<(), String> {
    let args = json::Value::Object(vec![(
        "command".to_string(),
        json::Value::String(command.to_string()),
    )]);
    let folders: Vec<&str> = folder.into_iter().collect();
    rail().check(&attempt("Bash", &args.to_json(), &folders).get(), &[])
}

#[test]
fn an_edit_in_the_main_checkout_is_blocked_and_says_how_to_open_a_worktree() {
    let reason = edited("src/main.rs").unwrap_err();
    assert!(reason.contains(&toolbox::brand::fill(
        "git worktree add {folder}/worktrees/<task id>"
    )));
    assert!(edited("/work/app/README.md").is_err());
    assert!(edited("services/pay/src/lib.rs").is_err());
}

#[test]
fn an_edit_inside_a_worktree_or_the_harness_folder_passes() {
    assert!(
        edited(&toolbox::brand::fill(
            "{folder}/worktrees/ABC-1/src/main.rs"
        ))
        .is_ok()
    );
    assert!(
        edited(&toolbox::brand::fill(
            "/work/app/{folder}/worktrees/ABC-1/README.md"
        ))
        .is_ok()
    );
    assert!(
        edited(&toolbox::brand::fill(
            "services/pay/{folder}/worktrees/ABC-1/src/lib.rs"
        ))
        .is_ok()
    );
    assert!(edited(&toolbox::brand::fill("{folder}/.gitignore")).is_ok());
    assert!(
        edited(&toolbox::brand::fill(
            "{folder}/worktrees/ABC-1/{folder}/settings.json"
        ))
        .is_ok()
    );
}

#[test]
fn the_harness_configuration_of_a_main_checkout_is_never_edited_by_the_agent() {
    for path in [
        &toolbox::brand::fill("{folder}/settings.json"),
        &toolbox::brand::fill("{folder}/settings.local.json"),
        &toolbox::brand::fill("{folder}/hooks/check.sh"),
        &toolbox::brand::fill("{folder}/skills/spec/SKILL.md"),
        &toolbox::brand::fill("services/pay/{folder}/agents/reviewer.md"),
        &toolbox::brand::fill("{folder}/hooks"),
    ] {
        let reason = edited(path).unwrap_err();
        assert!(reason.contains("through a pull request"), "{path}");
    }
    assert!(ran("rm -rf hooks", Some(&toolbox::brand::fill("{folder}"))).is_err());
    assert!(
        ran(
            "chmod +x x.sh",
            Some(&toolbox::brand::fill("{folder}/hooks"))
        )
        .is_err()
    );
}

#[test]
fn a_way_back_out_of_a_worktree_is_still_the_main_checkout() {
    assert!(
        edited(&toolbox::brand::fill(
            "{folder}/worktrees/ABC-1/../../../src/main.rs"
        ))
        .is_err()
    );
}

#[test]
fn a_repository_exception_lets_its_paths_be_edited_and_nothing_else() {
    let config = json::parse(
            r#"{"worktree_exceptions":["test.txt",{"folder":"/work/app/services/pay","pattern":"docs/**"}]}"#,
        )
        .unwrap();
    let rail = Worktrees::new(vec!["/work/app/services/pay".to_string()], &config, "");
    let edited = |path: &str| rail.check(&edit(&[path]).get(), &[]);
    assert!(edited("services/pay/docs/api.md").is_ok());
    assert!(edited("services/pay/test.txt").is_err());
    assert!(edited("services/pay/src/main.rs").is_err());
    let all =
        json::parse(r#"{"worktree_exceptions":[{"folder":"/work/app","pattern":"**"}]}"#).unwrap();
    let open = Worktrees::new(CHECKOUTS.map(str::to_string).to_vec(), &all, "");
    assert!(open.check(&edit(&["src/main.rs"]).get(), &[]).is_ok());
    let settings = toolbox::brand::fill("{folder}/settings.json");
    assert!(open.check(&edit(&[&settings]).get(), &[]).is_err());
    let args = r#"{"command":"rm test.txt"}"#;
    assert!(open.check(&attempt("Bash", args, &[]).get(), &[]).is_err());
}

#[test]
fn turned_off_the_checkout_is_free_at_once_but_its_configuration_is_not() {
    let rail = rail();
    let edited = |path: &str| rail.check(&edit(&[path]).get(), &[]);
    let ran = |command: &str| {
        let args = format!(r#"{{"command":"{command}"}}"#);
        rail.check(&attempt("Bash", &args, &[]).get(), &[])
    };
    assert!(edited("test.txt").is_err());
    rail.configure(&json::parse(r#"{"worktree_guardrail":false}"#).unwrap());
    assert!(edited("test.txt").is_ok());
    assert!(edited("services/pay/src/lib.rs").is_ok());
    assert!(ran("make test").is_ok());
    let inside = toolbox::brand::fill("{folder}/hooks");
    let args = r#"{"command":"rm -rf check.sh"}"#;
    assert!(
        rail.check(&attempt("Bash", args, &[&inside]).get(), &[])
            .is_err()
    );
    assert!(edited(&toolbox::brand::fill("{folder}/settings.json")).is_err());
    rail.configure(&json::Value::Null);
    assert!(edited("test.txt").is_err());
    let off = json::parse(r#"{"worktree_guardrail":false}"#).unwrap();
    let started_off = Worktrees::new(CHECKOUTS.map(str::to_string).to_vec(), &off, "");
    assert!(started_off.check(&edit(&["test.txt"]).get(), &[]).is_ok());
}

#[test]
fn reading_the_main_checkout_is_never_blocked() {
    assert!(rail().check(&read(&["src/main.rs"]).get(), &[]).is_ok());
}

#[test]
fn a_folder_that_is_no_checkout_is_edited_and_commanded_freely() {
    let rail = Worktrees::new(Vec::new(), &json::Value::Null, "");
    assert!(rail.check(&edit(&["notes.md"]).get(), &[]).is_ok());
    let command = attempt("Bash", r#"{"command":"rm -rf build"}"#, &[]);
    assert!(rail.check(&command.get(), &[]).is_ok());
}

#[test]
fn a_command_runs_in_a_worktree_and_not_in_the_main_checkout() {
    assert!(
        ran(
            "make test",
            Some(&toolbox::brand::fill("{folder}/worktrees/ABC-1"))
        )
        .is_ok()
    );
    assert!(
        ran(
            "make test",
            Some(&toolbox::brand::fill(
                "services/pay/{folder}/worktrees/ABC-1"
            ))
        )
        .is_ok()
    );
    let reason = ran("make test", None).unwrap_err();
    assert!(reason.contains("move into the task's worktree first"));
    assert!(ran("sed -i s/a/b/ src/main.rs", Some("services/pay")).is_err());
}

#[test]
fn a_folder_without_git_that_holds_a_checkout_runs_any_command() {
    assert!(ran("docker images; touch a", Some("/work")).is_ok());
    assert!(rail().check(&edit(&["/work/notes.md"]).get(), &[]).is_ok());
    assert!(ran("touch a", Some("/work/app")).is_err());
}

#[test]
fn a_refused_command_is_named_in_the_reason() {
    let reason = ran("ls src && make test | head", None).unwrap_err();
    assert!(reason.contains("/work/app is a main checkout and `make test` is not"));
    let reason = ran("echo $(date)", None).unwrap_err();
    assert!(reason.contains("a substitution, variable, subshell or redirection"));
}

#[test]
fn plain_git_and_plain_reads_run_in_the_main_checkout_and_nothing_else() {
    assert!(ran("git fetch && git worktree add x -b x origin/main", None).is_ok());
    assert!(ran("ls -la src | head", Some("/work/app")).is_ok());
    assert!(ran("grep -rn main src", Some("services/pay")).is_ok());
    assert!(ran("git checkout main", None).is_err());
    assert!(ran("find . -delete", None).is_err());
    assert!(ran("gh api repos/o/r/code-scanning/alerts/1", None).is_ok());
    assert!(ran("grep -n 'a|b' src | head", Some("/work/app")).is_ok());
    assert!(ran("gh api repos/o/r/issues -f title=x", None).is_err());
    assert!(ran("git branch new", None).is_err());
}

#[test]
fn a_checkout_inside_an_added_folder_is_held_like_the_workspace_ones() {
    let files = testkit::Memory::default();
    sdk::ports::Files::write(&files, "/home/ana/service/.git/HEAD", "ref: main").unwrap();
    let rail = Worktrees::new(Vec::new(), &json::Value::Null, "/home/ana");
    assert!(
        rail.check(&edit(&["/home/ana/service/main.go"]).get(), &[])
            .is_ok()
    );
    rail.widen("/home/ana/service", &files);
    assert!(
        rail.check(&edit(&["/home/ana/service/main.go"]).get(), &[])
            .is_err()
    );
    assert!(
        rail.check(&edit(&["~/service/main.go"]).get(), &[])
            .is_err()
    );
    let worktree = toolbox::brand::fill("/home/ana/service/{folder}/worktrees/t1/main.go");
    assert!(rail.check(&edit(&[&worktree]).get(), &[]).is_ok());
}

#[test]
fn a_cd_that_may_fail_or_a_second_one_never_carries_a_command_into_the_main_checkout() {
    let nope = toolbox::brand::fill("{folder}/worktrees/nope");
    let failing = toolbox::brand::fill("cd {folder}/worktrees/nope; echo x > README.md");
    let reason = ran(&failing, Some(&nope)).unwrap_err();
    assert!(reason.contains("only one `cd <folder> &&`"), "{reason}");
    let tree = toolbox::brand::fill("{folder}/worktrees/t1");
    let back = toolbox::brand::fill("cd {folder}/worktrees/t1 && cd ../../.. && git reset --hard");
    assert!(ran(&back, Some(&tree)).is_err());
    assert!(ran("make && cd ../../.. && make", Some(&tree)).is_err());
    assert!(ran("cd app; touch a", Some("/work")).is_err());
    assert!(ran("cd sub && make test", Some(&format!("{tree}/sub"))).is_ok());
    assert!(ran("cd sub; ls", Some(&tree)).is_ok());
}

#[test]
fn a_command_in_a_worktree_that_names_a_path_of_the_main_checkout_is_blocked() {
    let tree = toolbox::brand::fill("{folder}/worktrees/t1");
    let settings = toolbox::brand::fill("sed -i '' s/a/b/ /work/app/{folder}/settings.json");
    let reason = ran(&settings, Some(&tree)).unwrap_err();
    assert!(reason.contains("settings.json, which is in a main checkout"));
    for reaching in [
        "rm -rf ../../../src",
        "echo x > ../../../README.md",
        "echo x > /work/app/README.md",
        "git -C /work/app reset --hard",
        "python3 -c \"open('/work/app/a.py','w')\"",
        "sh -c 'rm -rf /work/app/src'",
        "rm -rf ../../../sr*",
    ] {
        assert!(ran(reaching, Some(&tree)).is_err(), "{reaching}");
    }
    let inside = toolbox::brand::fill("rm -rf /work/app/{folder}/worktrees/t1/target ../t2/x ./a");
    for staying in [
        inside.as_str(),
        "make test 2>&1 | tail -5",
        "git commit -m 'fix: a/b path'",
        "cp /tmp/a.txt src/a.txt",
        "cat ../../../README.md",
    ] {
        assert!(ran(staying, Some(&tree)).is_ok(), "{staying}");
    }
}

#[test]
fn turned_off_a_command_elsewhere_still_cannot_reach_the_harness_configuration() {
    let rail = rail();
    rail.configure(&json::parse(r#"{"worktree_guardrail":false}"#).unwrap());
    let tree = toolbox::brand::fill("{folder}/worktrees/t1");
    let ran = |command: &str| {
        let args = json::Value::Object(vec![(
            "command".to_string(),
            json::Value::String(command.to_string()),
        )]);
        rail.check(&attempt("Bash", &args.to_json(), &[&tree]).get(), &[])
    };
    assert!(ran("rm -rf ../../../src; cd .. && make").is_ok());
    let hooks = toolbox::brand::fill("rm -rf ../../hooks");
    assert!(ran(&hooks).is_err());
}
