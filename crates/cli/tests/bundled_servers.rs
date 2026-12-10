#[cfg(test)]
mod tests {
    use builtin::tools::lsp::bundle::{self, Bundle, Launch, Runtime};
    use encoding::sha256::sha256_hex;
    use sdk::ports::Shell;

    const ARCHIVE: &[u8] = include_bytes!("fixtures/hello.tar.gz");
    const MANIFEST: &str = "server = \"hello\"\nversion = \"1.0.0\"\nlicense = \"MIT\"\n\n[[archive]]\nplatform = \"any\"\nurl = \"https://x.test/hello.tar.gz\"\nsha256 = \"f271dc84499fdb23c364a38d809182da24be8a9e581cc2fb2ea85edf7dccf246\"\nprogram = \"hello/hello\"\n";

    fn fixture() -> Bundle {
        Bundle {
            language: "python",
            label: "Python",
            extensions: &[".py"],
            runtime: Runtime::Native,
            launch: Launch::Program(&["server"]),
            manifest: MANIFEST,
            archive: ARCHIVE,
        }
    }

    #[test]
    fn a_real_archive_is_extracted_into_the_home_runs_and_is_removed_again() {
        let home = std::env::temp_dir().join(format!("beta-bundle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let home = home.to_string_lossy().into_owned();
        let path = std::env::var("PATH").unwrap_or_default();
        let machine = local::Machine::new(vec![("PATH".to_string(), path)]);
        let ports = (&machine.files as _, &machine.shell as _);
        let done = bundle::install(ports, &fixture(), &home, "linux-arm64").unwrap();
        let program = format!("{home}/lsp/hello/1.0.0/hello/hello");
        assert_eq!(done.version, "1.0.0");
        assert_eq!(
            done.entry.get("command").and_then(json::Value::as_str),
            Some(program.as_str())
        );
        assert!(!std::path::Path::new(&format!("{home}/lsp/hello/1.0.0/server.tar.gz")).exists());
        let ran = machine
            .shell
            .run(&format!("'{program}'"), &home, 5000)
            .unwrap();
        assert_eq!(ran.text.trim(), "hello from the fixture server");
        bundle::remove(&machine.shell, &fixture(), &home).unwrap();
        assert!(!std::path::Path::new(&format!("{home}/lsp/hello")).exists());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn every_vendored_archive_matches_the_sha256_in_its_manifest() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/lsp");
        for bundle in bundle::all() {
            let manifest = bundle.manifest().unwrap();
            for archive in &manifest.archives {
                let file = root
                    .join(&manifest.server)
                    .join(format!("{}.tar.gz", archive.platform));
                let bytes = std::fs::read(&file).unwrap();
                assert!(bytes.len() < 100_000_000, "{}", file.display());
                assert_eq!(sha256_hex(&bytes), archive.sha256, "{}", file.display());
            }
        }
    }
}
