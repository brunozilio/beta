use super::Spec;

pub(crate) fn spec() -> Spec {
    Spec {
        task: "t-1".to_string(),
        image: "buildpack-deps:stable".to_string(),
        user: "501:20".to_string(),
        folders: vec!["/srv/task".to_string()],
        folder: "/srv/task/repo".to_string(),
        script: "eval \"$1\"".to_string(),
        command: "ls".to_string(),
        env: vec![("CI".to_string(), "1".to_string())],
        ..Spec::default()
    }
}

#[test]
fn a_command_crosses_whole() {
    assert_eq!(Spec::read(&spec().value()).unwrap(), spec());
}

#[test]
fn a_command_that_could_reach_the_worker_s_own_machine_is_refused() {
    let odd: [fn(&mut Spec); 8] = [
        |spec| spec.image = "--privileged".to_string(),
        |spec| spec.image = String::new(),
        |spec| spec.task = "../x".to_string(),
        |spec| spec.user = "root".to_string(),
        |spec| spec.folders = vec!["/srv,source=/".to_string()],
        |spec| spec.folders = vec!["/srv/../etc".to_string()],
        |spec| spec.folders = Vec::new(),
        |spec| spec.env = vec![("--volume".to_string(), "/:/x".to_string())],
    ];
    for change in odd {
        let mut asked = spec();
        change(&mut asked);
        assert!(Spec::read(&asked.value()).is_err(), "{asked:?}");
    }
}
