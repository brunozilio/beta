use super::*;
use builtin::background::Launcher;
use remote::audit::By;
use testkit::Memory;

#[test]
fn the_task_runs_this_program_on_the_same_home_quoted_and_only_with_a_plain_name() {
    let shell = Memory::default();
    let detacher = Detacher {
        grant: Default::default(),
        trail: Arc::new(Trail::new("/nowhere", "/work", By::owner("web"))),
        program: "/Apps/My Demo/demo".to_string(),
        home: format!("/Users/o'neil/{}", sys::brand::home()),
        root: "/work".to_string(),
        environment: vec![("JIRA_TOKEN".to_string(), "secret".to_string())],
    };
    assert_eq!(
        detacher.agent(&shell, "explore-1-abc"),
        Ok("bg_1".to_string())
    );
    assert_eq!(
        shell.commands(),
        [format!(
            "{}='/Users/o'\\''neil/{}' exec '/Apps/My Demo/demo' agent-run explore-1-abc",
            sys::brand::variable("HOME"),
            sys::brand::home()
        )]
    );
    assert_eq!(
        shell.environments(),
        [vec![
            ("JIRA_TOKEN".to_string(), "secret".to_string()),
            (remote::process::by(), By::owner("web").value().to_json()),
        ]]
    );
    assert!(!shell.commands()[0].contains("secret"));
    assert!(detacher.agent(&shell, "x; rm -rf /").is_err());
    assert!(detacher.agent(&shell, "").is_err());
}

#[test]
fn a_background_agent_job_is_named_for_the_board() {
    let command = "DEMO_HOME='/h' exec '/b' agent-run explore-1-abc";
    assert_eq!(
        shown(command),
        Some("background agent explore-1-abc".to_string())
    );
    assert_eq!(shown("npm start"), None);
}
