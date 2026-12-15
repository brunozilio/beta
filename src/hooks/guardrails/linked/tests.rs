use super::Linked;
use json::Value;
use sdk::Attempt;
use sdk::ports::Files;
use testkit::Memory;

const ROOT: &str = "/work/app";
const HOME: &str = "/home/me";

fn disk() -> Memory {
    let disk = Memory::default();
    for path in [
        "/work/app/linked.txt",
        "/work/app/plain.txt",
        "/work/app/new.txt",
        "/work/app/sub/linked.txt",
        "/work/app/sub/plain.txt",
        "/work/app/node_modules/pkg/index.js",
        "/work/app/out/linked.txt",
        "/home/me/.zshrc",
    ] {
        disk.write(path, "x").unwrap();
    }
    for path in [
        "/work/app/linked.txt",
        "/work/app/sub/linked.txt",
        "/work/app/node_modules/pkg/index.js",
        "/work/app/out/linked.txt",
        "/home/me/.zshrc",
    ] {
        disk.set_links(path, 2);
    }
    disk
}

fn judged(tool: &str, command: &str, folder: &[&str], read_only: bool) -> Result<(), String> {
    let disk = disk();
    let command = Value::String(command.to_string());
    let args = Value::Object(vec![("command".to_string(), command)]);
    let paths: Vec<String> = folder.iter().map(|path| (*path).to_string()).collect();
    let attempt = Attempt {
        tool,
        args: &args,
        read_only,
        edits: false,
        paths: &paths,
        root: ROOT,
        files: &disk,
        skill: None,
    };
    let links = Linked {
        home: HOME.to_string(),
    };
    links.check(&attempt, &[])
}

fn refused(command: &str) -> bool {
    judged("Bash", command, &[], false).is_err()
}

#[test]
fn a_command_that_writes_in_place_a_file_with_another_name_is_refused_with_the_remedy() {
    let reason = judged("Bash", "echo x >> linked.txt", &[], false).unwrap_err();
    assert!(reason.contains("/work/app/linked.txt"), "{reason}");
    assert!(reason.contains("another name elsewhere"), "{reason}");
    assert!(reason.contains("copy it to a new file"), "{reason}");
    assert!(reason.contains("move the copy over this name"), "{reason}");
    for command in [
        "echo x > linked.txt",
        "echo x >linked.txt 2>&1",
        "make build &> ./linked.txt",
        "sed -i 's/a/b/' linked.txt",
        "sed -i.bak -e 's/a/b/' plain.txt linked.txt",
        "perl -pi -e 's/a/b/' linked.txt",
        "cp new.txt linked.txt",
        "cp -f new.txt /work/app/linked.txt",
        "cp linked.txt out",
        "echo x | tee linked.txt",
        "echo x | sudo tee -a plain.txt linked.txt",
        "truncate -s 0 linked.txt",
        "dd if=/dev/zero of=linked.txt count=1",
        "prettier --write node_modules/pkg/index.js",
        "sh -c 'echo x >> linked.txt'",
        "echo \"$(date)\" >> ~/.zshrc",
        "echo x >> $HOME/.zshrc",
        "cat plain.txt && echo x >> node_modules/pkg/index.js",
    ] {
        assert!(refused(command), "{command}");
    }
}

#[test]
fn the_folder_the_command_runs_in_or_moves_to_places_the_file() {
    assert!(judged("Bash", "echo x >> linked.txt", &["sub"], false).is_err());
    assert!(judged("Bash", "echo x >> plain.txt", &["sub"], false).is_ok());
    assert!(refused("cd sub && echo x >> linked.txt"));
    assert!(refused("cd sub && cd .. && cd out && tee linked.txt"));
    assert!(!refused("cd sub && echo x >> plain.txt"));
}

#[test]
fn a_background_command_and_a_monitor_are_held_the_same_way() {
    let disk = disk();
    let text = "{\"command\":\"echo x >> linked.txt\",\"run_in_background\":true}";
    let args = json::parse(text).unwrap();
    let attempt = Attempt {
        tool: "Bash",
        args: &args,
        read_only: false,
        edits: false,
        paths: &[],
        root: ROOT,
        files: &disk,
        skill: None,
    };
    let links = Linked {
        home: HOME.to_string(),
    };
    assert!(links.check(&attempt, &[]).is_err());
    assert!(judged("Monitor", "tail -f log | tee linked.txt", &[], false).is_err());
}

#[test]
fn reading_moving_over_or_removing_such_a_file_stays_free() {
    for command in [
        "cat linked.txt",
        "grep -n x linked.txt node_modules/pkg/index.js",
        "cat linked.txt > fresh.txt",
        "sort < linked.txt > sorted.txt",
        "cp linked.txt fresh.txt",
        "cp -p linked.txt linked.txt.new && mv linked.txt.new linked.txt",
        "mv new.txt linked.txt",
        "rm linked.txt",
        "ln -f plain.txt linked.txt",
        "sed -n 1,5p linked.txt",
        "sed 's/a/b/' linked.txt > fresh.txt",
        "diff linked.txt plain.txt 2>&1",
        "echo linked.txt",
        "wc -l linked.txt >/dev/null",
    ] {
        assert!(!refused(command), "{command}");
    }
    assert!(judged("Bash", "echo x >> linked.txt", &[], true).is_ok());
}

#[test]
fn ordinary_writes_and_whole_trees_are_never_judged() {
    for command in [
        "echo x >> plain.txt",
        "echo x > missing.txt",
        "sed -i 's/a/b/' plain.txt",
        "cp new.txt plain.txt",
        "tee plain.txt",
        "pnpm install",
        "cargo build",
        "git gc",
        "rm -rf node_modules && npm ci",
        "prettier --write node_modules",
        "prettier --write .",
        "sed -i 's/a/b/' node_modules/pkg/*.js",
        "cp -r node_modules /tmp/copy",
        "echo x > /dev/null",
        "echo x >> \"$TARGET\"",
    ] {
        assert!(!refused(command), "{command}");
    }
}

#[test]
fn a_tool_without_a_command_is_not_judged() {
    let disk = disk();
    let args = Value::Null;
    let paths = ["/work/app/linked.txt".to_string()];
    let attempt = Attempt {
        tool: "Write",
        args: &args,
        read_only: false,
        edits: true,
        paths: &paths,
        root: ROOT,
        files: &disk,
        skill: None,
    };
    let links = Linked {
        home: HOME.to_string(),
    };
    assert!(links.check(&attempt, &[]).is_ok());
}
