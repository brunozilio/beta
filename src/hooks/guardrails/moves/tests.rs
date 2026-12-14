use super::{named, strays};

#[test]
fn only_one_cd_at_the_start_joined_with_and_is_followed() {
    for followed in [
        "make test",
        "cd sub && make test",
        "cd sub",
        "cd 'my dir' && ls | head",
        "cd crates\\\n&& make",
        "grep -rn pushd src && echo cd",
        "git commit -m 'cd into the folder first'",
    ] {
        assert!(!strays(followed), "{followed}");
    }
    for stray in [
        "cd .agents/worktrees/nope; echo x > README.md",
        "cd nope || rm -rf src",
        "cd nope\nrm -rf src",
        "cd nope | rm -rf src",
        "cd .agents/worktrees/t1 && cd ../../.. && git reset --hard",
        "make && cd .. && make",
        "pushd /work/app && make",
        "(cd /work/app && make)",
        "sh -c 'cd /work/app && make'",
        "if true; then cd /work/app; fi; make",
        "X=1 cd /work/app; make",
        "cd $MAIN && rm -rf src",
        "cd \"$(git rev-parse --show-toplevel)\" && rm -rf src",
        "cd `pwd`/../../.. && make",
        "cd - && make",
    ] {
        assert!(strays(stray), "{stray}");
    }
}

#[test]
fn the_paths_a_command_names_are_found_inside_any_word() {
    assert_eq!(
        named("sed -i '' s/a/b/ /abs/main/.agents/settings.json"),
        ["s/a/b/", "/abs/main/.agents/settings.json"]
    );
    assert_eq!(named("rm -rf ../../../src"), ["../../../src"]);
    assert_eq!(
        named("python3 -c \"open('/work/app/a.py','w')\" > ../out --x=~/y .."),
        ["/work/app/a.py", "../out", "~/y", ".."]
    );
    assert_eq!(named("rm ../../../sr* $ROOT/src"), ["../../../sr"]);
    assert!(named("make test -j8").is_empty());
}
