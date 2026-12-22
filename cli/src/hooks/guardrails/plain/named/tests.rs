use super::named;

fn read(command: &str) -> Vec<String> {
    named(command, "/work/app")
}

#[test]
fn every_file_a_read_names_is_resolved_against_the_folder_it_runs_in() {
    assert_eq!(
        read("cat src/main.rs /etc/passwd ../other/x"),
        ["/work/app/src/main.rs", "/etc/passwd", "/work/other/x"]
    );
    assert_eq!(
        read("head -n 5 < /proc/1/environ"),
        ["/work/app/5", "/proc/1/environ"]
    );
    assert_eq!(read("ls /proc/1*/environ"), ["/proc/1*/environ"]);
    assert_eq!(read("cd sub && cat ../../x"), ["/work/app/sub", "/work/x"]);
    assert_eq!(
        read("cd sub; cd /etc; cat passwd"),
        ["/work/app/sub", "/etc", "/etc/passwd"]
    );
    assert_eq!(read("ls; cd; cat .zshrc"), ["~"]);
}

#[test]
fn patterns_separators_and_texts_are_not_taken_for_files() {
    assert_eq!(read("grep -rn '/api/v1' src"), ["/work/app/src"]);
    assert_eq!(
        read("rg -e /api/v1 -f /etc/words src"),
        ["/etc/words", "/work/app/src"]
    );
    assert_eq!(read("rg --files /etc"), ["/etc"]);
    assert_eq!(read("fd . /home/ana"), ["/home/ana"]);
    assert_eq!(read("jq '.a' data.json"), ["/work/app/data.json"]);
    assert_eq!(
        read("cut -d / -f 1 paths.txt"),
        ["/work/app/1", "/work/app/paths.txt"]
    );
    assert!(read("echo /etc/passwd | wc -l").is_empty());
    assert!(
        read("tr / _ | sort -t / -k 2")
            .iter()
            .all(|path| path.starts_with("/work/app"))
    );
    assert!(read("date +%F && which cargo && cargo --version").is_empty());
    assert!(
        read("diff a.txt /dev/null")
            .iter()
            .all(|path| path != "/dev/null")
    );
}

#[test]
fn git_names_its_paths_and_folders_but_not_its_patterns_and_values() {
    assert_eq!(read("git diff /etc/passwd /dev/null"), ["/etc/passwd"]);
    assert_eq!(
        read("git log -S /api/v1 --author /x -- src"),
        ["/work/app/src"]
    );
    assert_eq!(read("git grep /api/v1 -- ../other"), ["/work/other"]);
    assert_eq!(read("git -C /elsewhere log"), ["/elsewhere"]);
}

#[test]
fn what_xargs_is_fed_is_judged_with_the_program_it_runs() {
    assert_eq!(read("echo /etc/passwd | xargs -n 1 cat"), ["/etc/passwd"]);
    assert_eq!(read("xargs -a /etc/list cat"), ["/etc/list"]);
    assert_eq!(
        read("find . -name x | xargs grep needle /etc"),
        ["/work/app", "/work/app/x", "/etc"]
    );
}

#[test]
fn every_file_braces_stand_for_is_named_and_a_script_is_not() {
    assert_eq!(
        read("cat ./{a,.env} src/{x,y}/{1,2}.rs"),
        [
            "/work/app/a",
            "/work/app/.env",
            "/work/app/src/x/1.rs",
            "/work/app/src/x/2.rs",
            "/work/app/src/y/1.rs",
            "/work/app/src/y/2.rs"
        ]
    );
    assert_eq!(read("awk -F / '{print $1}' /etc/x"), ["/etc/x"]);
}
