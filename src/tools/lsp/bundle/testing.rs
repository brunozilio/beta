use super::{Bundle, Launch, Runtime};
use encoding::sha256::sha256_hex;

pub const BYTES: &[u8] = b"\x1f\x8b fixture archive";

pub fn manifest(server: &str, sha256: &str, program: &str) -> &'static str {
    let text = format!(
        "server = \"{server}\"\nversion = \"1.3.0\"\nlicense = \"MIT\"\n\n[[archive]]\nplatform = \"any\"\nurl = \"https://x.test/{server}.tar.gz\"\nsha256 = \"{sha256}\"\nprogram = \"{program}\"\n"
    );
    text.leak()
}

pub fn python() -> Bundle {
    Bundle {
        language: "python",
        label: "Python",
        extensions: &[".py", ".pyi"],
        runtime: Runtime::Native,
        launch: Launch::Program(&["server"]),
        manifest: manifest("ty", &sha256_hex(BYTES), "ty/ty"),
        archive: BYTES,
    }
}

pub fn java() -> Bundle {
    Bundle {
        language: "java",
        label: "Java",
        extensions: &[".java"],
        runtime: Runtime::Java(21),
        launch: Launch::Jdtls,
        manifest: manifest("jdtls", &sha256_hex(BYTES), ""),
        archive: BYTES,
    }
}
