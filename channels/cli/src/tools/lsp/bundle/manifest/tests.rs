use super::parse;

const SHA: &str = "3621cbc4649c676873676bfde8bcf07bf3ed08da19e04bd98ab8aff5debdf6fd";

fn manifest(archive: &str) -> String {
    format!("server = \"ty\"\nversion = \"1.3.0\"\nlicense = \"MIT\"\n\n[[archive]]\n{archive}\n")
}

#[test]
fn a_manifest_names_the_server_its_version_license_and_one_archive_per_platform() {
    let text = manifest(&format!(
        "platform = \"darwin-arm64\"\nurl = \"https://x.test/ty.tar.gz\"\nsha256 = \"{SHA}\"\nprogram = \"ty-aarch64-apple-darwin/ty\""
    ));
    let parsed = parse(&text).unwrap();
    assert_eq!(
        (parsed.server.as_str(), parsed.version.as_str()),
        ("ty", "1.3.0")
    );
    assert_eq!(parsed.license, "MIT");
    let archive = parsed.archive("darwin-arm64").unwrap();
    assert_eq!(archive.program, "ty-aarch64-apple-darwin/ty");
    assert_eq!(parsed.archive("linux-x64"), None);
}

#[test]
fn an_archive_for_any_platform_fits_every_one() {
    let text = manifest(&format!(
        "platform = \"any\"\nurl = \"https://x.test/j.tar.gz\"\nsha256 = \"{SHA}\""
    ));
    let parsed = parse(&text).unwrap();
    assert_eq!(parsed.archive("linux-arm64").unwrap().program, "");
}

#[test]
fn a_broken_manifest_says_what_to_fix() {
    let short = manifest("platform = \"any\"\nurl = \"u\"\nsha256 = \"abc\"");
    assert!(parse(&short).unwrap_err().contains("64 lower-case hex"));
    let upper = manifest(&format!(
        "platform = \"any\"\nurl = \"u\"\nsha256 = \"{}\"",
        SHA.to_uppercase()
    ));
    assert!(parse(&upper).is_err());
    let escape = manifest(&format!(
        "platform = \"any\"\nurl = \"u\"\nsha256 = \"{SHA}\"\nprogram = \"../../bin/sh\""
    ));
    assert!(parse(&escape).unwrap_err().contains("path inside it"));
    let none = "server = \"ty\"\nversion = \"1\"\nlicense = \"MIT\"\n";
    assert!(parse(none).unwrap_err().contains("no [[archive]]"));
    assert!(parse("version = \"1\"").unwrap_err().contains("`server`"));
}

#[test]
fn every_vendored_manifest_parses_and_covers_the_four_platforms() {
    for bundle in super::super::all() {
        let parsed = parse(bundle.manifest).unwrap();
        for platform in ["darwin-arm64", "darwin-x64", "linux-x64", "linux-arm64"] {
            assert!(
                parsed.archive(platform).is_some(),
                "{} {platform}",
                parsed.server
            );
        }
    }
}
