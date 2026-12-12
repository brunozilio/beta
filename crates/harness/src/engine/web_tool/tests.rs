use super::{covers, host_of, plain};

#[test]
fn a_page_reads_as_its_text_without_scripts_styles_or_tags() {
    let html = "<html><head><style>p{}</style><script>alert(1)</script></head><body><h1>Title</h1><p>a &amp; b &lt;ok&gt;</p></body></html>";
    assert_eq!(plain(html), "Title\na & b <ok>");
}

#[test]
fn a_domain_covers_its_subdomains_only() {
    assert_eq!(host_of("https://docs.rs:443/x?y"), "docs.rs");
    let listed = vec!["rust-lang.org".to_string()];
    assert!(covers(&listed, "doc.rust-lang.org"));
    assert!(!covers(&listed, "notrust-lang.org"));
}
