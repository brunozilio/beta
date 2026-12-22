use super::super::network::Network;
use super::super::{Sandbox, Settings};
use super::{groups, people};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

struct Bench(PathBuf);

impl Bench {
    fn new(name: &str) -> Bench {
        let folder = std::env::temp_dir().join(format!("identity-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        for inside in ["home", "work"] {
            fs::create_dir_all(folder.join(inside)).unwrap();
        }
        Bench(fs::canonicalize(folder).unwrap())
    }

    fn line(&self, runtime: &str, mounts: &[&str]) -> String {
        let settings = Settings {
            runtime: runtime.to_string(),
            image: "x".to_string(),
            network: Network::Off,
            memory: String::new(),
            cpus: String::new(),
            mounts: mounts.iter().map(|each| each.to_string()).collect(),
            variables: Vec::new(),
        };
        let folder = |name: &str| self.0.join(name).to_string_lossy().into_owned();
        let sandbox = Sandbox::new(settings, &folder("work")).hiding(&folder("home"));
        sandbox.confined().unwrap().join(" ")
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_owner_of_the_folder_is_named_beside_root_and_nobody() {
    let name = sys::brand::name();
    assert_eq!(
        people(1001, 1002),
        format!(
            "root:x:0:0:root:/root:/bin/sh\nnobody:x:65534:65534:nobody:/nonexistent:/bin/sh\n{name}:x:1001:1002:{name}:/tmp:/bin/sh\n"
        )
    );
    let wanted = format!("root:x:0:\nnobody:x:65534:\n{name}:x:1002:\n");
    assert_eq!(groups(1002), wanted);
}

#[test]
fn an_owner_that_is_root_or_nobody_is_listed_once_with_the_container_s_home() {
    let root = people(0, 0);
    assert_eq!(root.lines().count(), 2);
    assert!(root.ends_with("root:x:0:0:root:/tmp:/bin/sh\n"), "{root}");
    assert_eq!(people(65534, 65534).lines().count(), 2);
    assert_eq!(groups(0).lines().count(), 2);
}

#[test]
fn docker_and_podman_get_the_names_read_only_from_the_program_s_home() {
    let bench = Bench::new("both");
    let owner = fs::metadata(bench.0.join("work")).unwrap();
    let kept = format!("home/sandbox/{}-{}", owner.uid(), owner.gid());
    let kept = bench.0.join(kept);
    for runtime in ["docker", "podman"] {
        let line = bench.line(runtime, &[]);
        for name in ["passwd", "group"] {
            let file = kept.join(name);
            let wanted = format!(
                "--mount type=bind,source={},target=/etc/{name},readonly ",
                file.display()
            );
            assert!(line.contains(&wanted), "{line}");
            assert_eq!(fs::metadata(&file).unwrap().mode() & 0o777, 0o644);
        }
    }
    let written = fs::read_to_string(kept.join("passwd")).unwrap();
    assert_eq!(written, people(owner.uid(), owner.gid()));
    assert_eq!(fs::read_dir(&kept).unwrap().count(), 2);
}

#[test]
fn what_the_person_mounts_there_is_left_alone() {
    let bench = Bench::new("given");
    let line = bench.line("docker", &["/etc/passwd"]);
    assert_eq!(line.matches("target=/etc/passwd").count(), 1, "{line}");
    assert_eq!(line.matches("target=/etc/group").count(), 1, "{line}");
    assert!(!bench.line("docker", &["/etc"]).contains("target=/etc/"));
}
