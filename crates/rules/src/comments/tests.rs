use super::{hash_comment, rust_comment, script_comment};

#[test]
fn comments_are_found_and_text_that_looks_like_one_is_not() {
    assert_eq!(rust_comment("fn a() {}\n// note\n"), Some(2));
    assert_eq!(rust_comment("fn a() {} /* note */"), Some(1));
    assert_eq!(rust_comment("let x = 1; /// doc"), Some(1));
    let fine = "let a = \"https://x.test\";\nlet b = r#\"// \" /* \"#;\nlet c = ('/', '\\'', '\"');\nfn d<'a>(e: &'a str) -> u8 { 4 / 2 }\n";
    assert_eq!(rust_comment(fine), None);
    assert_eq!(hash_comment("#!/bin/sh\necho \"# no\" '#'\n"), None);
    assert_eq!(hash_comment("a = 1\nb = 2 # note\n"), Some(2));
    assert_eq!(hash_comment("a = 1\n#!/bin/sh\n"), Some(2));
}

#[test]
fn a_script_comment_is_found_and_strings_patterns_and_division_are_not() {
    assert_eq!(script_comment("const a = 1;\n// note\n", false), Some(2));
    assert_eq!(script_comment("const a = 1; /* note */", false), Some(1));
    let fine = "const a = \"https://x.test\";\nconst b = '/* no */';\nconst c = `// ${a}`;\nconst d = /(^|\\/)\\.env[/*]/.test(a);\nconst e = 4 / 2 / 1;\nreturn /\\/\\//g;\n";
    assert_eq!(script_comment(fine, false), None);
}

#[test]
fn a_doc_block_passes_only_where_docs_are_allowed_and_no_other_comment_does() {
    let documented = "/** A model's answer. */\nexport interface A {\n  /**\n   * The text.\n   */\n  text: string;\n}\n";
    assert_eq!(script_comment(documented, true), None);
    assert_eq!(script_comment(documented, false), Some(1));
    assert_eq!(
        script_comment("/** Doc. */\nconst a = 1; // note\n", true),
        Some(2)
    );
    assert_eq!(script_comment("/** Doc. */\n/* note */\n", true), Some(2));
    assert_eq!(script_comment("/**/ const a = 1;", true), Some(1));
}
