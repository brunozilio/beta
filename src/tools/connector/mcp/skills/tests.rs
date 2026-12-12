use super::super::tests::DISCOVERED;
use super::*;
use testkit::ScriptedHttp;

const LISTED: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"complete","skills":[{"uri":"skill://code-review/SKILL.md","frontmatter":{"name":"code-review","description":"Review code."},"resources":[{"uri":"skill://code-review/SKILL.md","digest":"sha256:DIGEST","size":5}]},{"uri":"skill://open/SKILL.md","frontmatter":{"name":"open","description":"Any."},"resources":"dynamic"}]}}"#;

fn server(answers: &[&str]) -> ScriptedHttp {
    let http = ScriptedHttp::default();
    let offered = DISCOVERED.replace(
        r#""io.modelcontextprotocol/tasks":{}"#,
        r#""io.modelcontextprotocol/skills":{"directoryRead":true}"#,
    );
    http.says(200, &offered, &[]);
    for body in answers {
        http.says(200, body, &[]);
    }
    http
}

#[test]
fn skills_are_listed_with_their_files_or_as_dynamic() {
    let http = server(&[LISTED]);
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    assert!(conn.reads_folders());
    let skills = conn.skills().unwrap();
    assert_eq!(skills[0].name, "code-review");
    assert_eq!(skills[0].root(), "skill://code-review");
    assert_eq!(skills[0].files.as_ref().unwrap()[0].size, Some(5));
    assert!(skills[0].listed("skill://code-review/SKILL.md").is_some());
    assert_eq!(skills[1].files, None);
    assert!(
        http.calls.lock().unwrap()[1]
            .2
            .contains(r#""method":"skills/list""#)
    );
}

#[test]
fn a_file_is_used_only_when_its_size_and_digest_match_the_listing() {
    let listed = SkillFile {
        uri: "skill://a/SKILL.md".to_string(),
        digest: format!("sha256:{}", encoding::sha256::sha256_hex(b"hello")),
        size: Some(5),
    };
    assert!(verified(&listed, b"hello").is_ok());
    assert!(
        verified(&listed, b"hellO")
            .unwrap_err()
            .contains("not the file")
    );
    let unsized_file = SkillFile {
        size: None,
        digest: String::new(),
        ..listed
    };
    assert!(verified(&unsized_file, b"anything").is_ok());
}

#[test]
fn a_relative_path_stays_inside_the_skill() {
    let http = server(&[LISTED]);
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let skill = conn.skills().unwrap().remove(0);
    assert_eq!(
        skill.file("references/checklist.md").unwrap(),
        "skill://code-review/references/checklist.md"
    );
    for bad in [
        "../other/SKILL.md",
        "/etc/passwd",
        "a//b",
        "https://evil.test/x",
    ] {
        assert!(skill.file(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_resource_is_read_as_text_or_from_base64_and_a_folder_is_walked() {
    let http = server(&[
        r##"{"jsonrpc":"2.0","id":2,"result":{"contents":[{"uri":"skill://a/SKILL.md","text":"# A"}]}}"##,
        r#"{"jsonrpc":"2.0","id":3,"result":{"contents":[{"uri":"skill://a/x.bin","blob":"aGk="}]}}"#,
        r#"{"jsonrpc":"2.0","id":4,"result":{"resources":[{"uri":"skill://a/SKILL.md"},{"uri":"skill://a/refs","mimeType":"inode/directory"}]}}"#,
        r#"{"jsonrpc":"2.0","id":5,"result":{"resources":[{"uri":"skill://a/refs/one.md"}]}}"#,
    ]);
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    assert_eq!(conn.read_resource("skill://a/SKILL.md").unwrap(), b"# A");
    assert_eq!(conn.read_resource("skill://a/x.bin").unwrap(), b"hi");
    assert_eq!(
        conn.folder("skill://a").unwrap(),
        ["skill://a/SKILL.md", "skill://a/refs/one.md"]
    );
    let calls = http.calls.lock().unwrap();
    assert!(
        calls[1]
            .1
            .contains(&("Mcp-Name".into(), "skill://a/SKILL.md".into()))
    );
}
