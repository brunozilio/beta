#[cfg(test)]
mod tests {
    use sdk::ToolCtx;
    use std::fs;
    use std::path::{Path, PathBuf};
    use testkit::{Rig, args};

    fn scratch(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("judged-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        fs::canonicalize(path).unwrap()
    }

    fn swapped(root: &Path, outside: &Path) {
        fs::rename(root.join("docs"), root.join("docs-kept")).unwrap();
        std::os::unix::fs::symlink(outside, root.join("docs")).unwrap();
    }

    #[test]
    fn a_folder_swapped_for_a_link_between_the_judgement_and_the_write_is_refused() {
        let (root, outside) = (scratch("root"), scratch("outside"));
        fs::create_dir(root.join("docs")).unwrap();
        fs::write(root.join("docs/kept.md"), "old text").unwrap();
        fs::write(outside.join("kept.md"), "old secret").unwrap();
        let rig = Rig::new();
        let ctx = ToolCtx {
            root: root.to_str().unwrap(),
            files: &local::files::Files,
            ..rig.ctx()
        };
        let calls = [
            ("Write", r#"{"file_path":"docs/new.md","content":"x"}"#),
            ("Write", r#"{"file_path":"docs/kept.md","content":"x"}"#),
            (
                "Edit",
                r#"{"file_path":"docs/kept.md","old_string":"old","new_string":"new"}"#,
            ),
        ];
        let tools = builtin::tools::all();
        let tool = |name: &str| tools.iter().find(|each| each.name() == name).unwrap();
        let inside = root.join("docs").to_string_lossy().into_owned();
        for (name, input) in calls {
            let judged = tool(name).declared(&ctx, &args(input));
            assert!(judged[0].starts_with(&inside), "{judged:?}");
        }
        swapped(&root, &outside);
        for (name, input) in calls {
            let refused = tool(name).run(&ctx, &args(input)).unwrap_err();
            assert!(refused.contains("replaced by a link"), "{name}: {refused}");
        }
        let left: Vec<_> = fs::read_dir(&outside).unwrap().flatten().collect();
        assert_eq!(left.len(), 1);
        let secret = fs::read_to_string(outside.join("kept.md")).unwrap();
        assert_eq!(secret, "old secret");
        let kept = fs::read_to_string(root.join("docs-kept/kept.md")).unwrap();
        assert_eq!(kept, "old text");
    }

    #[test]
    fn a_call_judged_again_after_the_swap_is_written_where_it_was_judged_then() {
        let (root, outside) = (scratch("again-root"), scratch("again-outside"));
        fs::create_dir(root.join("docs")).unwrap();
        let rig = Rig::new();
        let ctx = ToolCtx {
            root: root.to_str().unwrap(),
            files: &local::files::Files,
            ..rig.ctx()
        };
        let input = args(r#"{"file_path":"docs/new.md","content":"x"}"#);
        let tools = builtin::tools::all();
        let write = tools.iter().find(|each| each.name() == "Write").unwrap();
        write.declared(&ctx, &input);
        swapped(&root, &outside);
        let judged = write.declared(&ctx, &input);
        assert_eq!(judged, [outside.join("new.md").to_string_lossy()]);
        write.run(&ctx, &input).unwrap();
        assert_eq!(fs::read_to_string(outside.join("new.md")).unwrap(), "x");
    }
}
