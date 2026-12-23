use super::{Container, Gauges, listed, sized};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const MEMINFO: &str =
    "MemTotal:        2000 kB\nMemFree:          100 kB\nMemAvailable:     500 kB\n";
const STAT: &str = "cpu  10 0 20 60 10 0 0 0 0 0\ncpu0 10 0 20 60 10 0 0 0 0 0\n";

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("gauges-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn gauges(folder: &Path, runtime: &str) -> Gauges {
    let mut made = Gauges::new(folder, runtime);
    made.proc = folder.to_path_buf();
    made
}

fn runtime(folder: &Path, script: &str) -> String {
    let path = folder.join("runtime");
    fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn memory_and_processor_come_from_what_the_system_tells() {
    let folder = scratch("system");
    fs::write(folder.join("meminfo"), MEMINFO).unwrap();
    fs::write(folder.join("stat"), STAT).unwrap();
    let gauges = gauges(&folder, "true");
    assert_eq!(gauges.memory(), Ok((1500 * 1024, 2000 * 1024)));
    assert_eq!(gauges.ticks(), Ok((30, 100)));
    let (used, total) = gauges.disk().unwrap();
    assert!(used > 0 && used <= total);
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn what_cannot_be_read_is_an_error_that_names_it() {
    let folder = scratch("nothing");
    let gauges = gauges(&folder, "/nowhere/runtime");
    assert!(gauges.memory().unwrap_err().contains("meminfo"));
    assert!(gauges.ticks().unwrap_err().contains("stat"));
    assert!(
        gauges
            .containers()
            .unwrap_err()
            .contains("/nowhere/runtime")
    );
    fs::write(folder.join("meminfo"), "MemTotal: x\n").unwrap();
    fs::write(folder.join("stat"), "cpu  1 2\n").unwrap();
    assert!(gauges.memory().is_err() && gauges.ticks().is_err());
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_container_says_its_task_its_memory_and_its_processor() {
    let running = "one-1a\t0000-aa\nweb-1\t\n";
    let figures =
        "web-1\t61.5MiB / 7.7GiB\t0.50%\none-1a\t1GiB / 1GiB\t148.20%\nbroken\t-- / --\t--\n";
    let web = Container {
        name: "web-1".to_string(),
        task: String::new(),
        memory: 64_487_424,
        processor: 0.5,
    };
    let task = Container {
        name: "one-1a".to_string(),
        task: "0000-aa".to_string(),
        memory: 1_073_741_824,
        processor: 148.2,
    };
    assert_eq!(listed(running, figures), [web, task]);
    assert_eq!(sized("12.5kB"), Some(12_500));
    assert_eq!(
        (sized("3B"), sized("-1B"), sized("many")),
        (Some(3), None, None)
    );
}

#[test]
fn the_runtime_is_asked_once_for_whoever_looks_at_the_same_time() {
    let folder = scratch("once");
    let log = folder.join("log");
    let script = format!(
        "echo \"$1\" >> {}\ncase \"$1\" in ps) printf 'a\\tt1\\n' ;; stats) printf 'a\\t1MB / 2MB\\t2%%\\n' ;; esac",
        log.display()
    );
    let gauges = gauges(&folder, &runtime(&folder, &script));
    let first = gauges.containers().unwrap();
    assert_eq!((first.len(), first[0].task.as_str()), (1, "t1"));
    assert_eq!(gauges.containers().unwrap(), first);
    assert_eq!(fs::read_to_string(&log).unwrap(), "ps\nstats\n");
    let _ = fs::remove_dir_all(&folder);
}
