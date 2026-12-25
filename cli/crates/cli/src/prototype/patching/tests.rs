use super::super::testing::apart;
use super::*;
use std::fs;
use std::os::unix::fs::symlink;
use std::process::Command;

#[test]
fn only_a_plain_file_of_the_size_allowed_is_read() {
    let at = std::env::temp_dir().join(format!("patching-{}", std::process::id()));
    let _ = fs::remove_dir_all(&at);
    fs::create_dir_all(&at).unwrap();
    let file = at.join("changes.diff");
    assert!(patch(&file).is_err());
    fs::write(&file, "").unwrap();
    assert!(patch(&file).unwrap_err().contains("same as the project"));
    fs::write(&file, "diff").unwrap();
    assert_eq!(patch(&file).unwrap(), b"diff");
    fs::write(&file, vec![b'a'; PATCH as usize + 1]).unwrap();
    assert!(patch(&file).unwrap_err().contains("1 MB"));
    let link = at.join("link.diff");
    symlink(&file, &link).unwrap();
    assert!(patch(&link).is_err());
    let pipe = at.join("pipe.diff");
    assert!(
        Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .unwrap()
            .success()
    );
    assert!(patch(&pipe).unwrap_err().contains("not a file"));
    let _ = fs::remove_dir_all(at);
}

#[test]
fn the_patch_holds_the_screen_without_the_mocks_and_applies_to_the_project() {
    let at = std::env::temp_dir().join(format!("patched-{}", std::process::id()));
    let _ = fs::remove_dir_all(&at);
    let (tree, copy) = (at.join("shop"), at.join("copy"));
    let mocks = copy.join("src/prototype_1");
    fs::create_dir_all(&tree).unwrap();
    fs::create_dir_all(&mocks).unwrap();
    let sh = |line: &str, folder: &Path| {
        let mut sh = apart("sh");
        sh.args(["-c", line]).current_dir(folder);
        sh.env("TREE", &tree).env("SWITCH", "prototype_1");
        let ran = sh.env("OUT", at.join("out.diff")).output().unwrap();
        let said = String::from_utf8_lossy(&ran.stderr).into_owned();
        assert!(ran.status.success(), "{said}");
        String::from_utf8_lossy(&ran.stdout).into_owned()
    };
    let begins = "git init -q && printf 'one\\n' > app && printf 'out\\n' > .gitignore && git add -A && git -c user.name=a -c user.email=a@a.invalid commit -qm a && printf 'own\\n' > own";
    sh(begins, &tree);
    sh(
        "cp ../shop/app ../shop/.gitignore ../shop/own . && printf 'two\\n' >> app && mkdir out && echo x > out/built && echo new > new && echo m > src/prototype_1/api.js",
        &copy,
    );
    sh(SCRIPT, &copy);
    let told = String::from_utf8(patch(&at.join("out.diff")).unwrap()).unwrap();
    assert!(told.contains("+two") && told.contains("b/new"), "{told}");
    for left in ["prototype_1", "built", "b/own"] {
        assert!(!told.contains(left), "{left}: {told}");
    }
    assert_eq!(sh("git status --short", &tree), "?? own\n");
    sh(
        "git apply ../out.diff && grep -q two app && grep -q new new",
        &tree,
    );
    let _ = fs::remove_dir_all(at);
}
