mod embedded;
mod install;
mod manifest;
mod recommend;
mod status;
#[cfg(test)]
pub(crate) mod testing;

use super::Servers;

pub use embedded::PLATFORM;
pub use install::{install, remove};
pub use manifest::{Manifest, parse};
pub use recommend::{
    Answer, IGNORED, NEVER, Offer, RECOMMENDATIONS, Touched, answered, enabled, never, recommend,
};
pub use status::{State, state};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runtime {
    Native,
    Java(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launch {
    Program(&'static [&'static str]),
    Jdtls,
}

#[derive(Clone, Copy)]
pub struct Bundle {
    pub language: &'static str,
    pub label: &'static str,
    pub extensions: &'static [&'static str],
    pub runtime: Runtime,
    pub launch: Launch,
    pub manifest: &'static str,
    pub archive: &'static [u8],
}

impl Bundle {
    pub fn extension(&self, path: &str) -> Option<&'static str> {
        let lower = path.to_ascii_lowercase();
        let found = self.extensions.iter().find(|end| lower.ends_with(*end));
        found.copied()
    }

    pub fn manifest(&self) -> Result<Manifest, String> {
        parse(self.manifest)
    }
}

#[derive(Clone, Default)]
pub struct Bundled {
    pub servers: Servers,
    pub bundles: Vec<Bundle>,
    pub touched: Touched,
}

impl Bundled {
    pub fn find(&self, language: &str) -> Option<Bundle> {
        let found = self.bundles.iter().find(|each| each.language == language);
        found.copied()
    }
}

pub fn all() -> Vec<Bundle> {
    let [typescript, ty] = embedded::NATIVE;
    vec![
        Bundle {
            language: "java",
            label: "Java",
            extensions: &[".java"],
            runtime: Runtime::Java(21),
            launch: Launch::Jdtls,
            manifest: embedded::JDTLS,
            archive: embedded::JDTLS_ARCHIVE,
        },
        Bundle {
            language: "python",
            label: "Python",
            extensions: &[".py", ".pyi"],
            runtime: Runtime::Native,
            launch: Launch::Program(&["server"]),
            manifest: embedded::TY,
            archive: ty,
        },
        Bundle {
            language: "typescript",
            label: "TypeScript and JavaScript",
            extensions: &[".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"],
            runtime: Runtime::Native,
            launch: Launch::Program(&["--lsp", "--stdio"]),
            manifest: embedded::TYPESCRIPT,
            archive: typescript,
        },
    ]
}

pub fn carried() -> Vec<Bundle> {
    all()
        .into_iter()
        .filter(|bundle| !bundle.archive.is_empty())
        .collect()
}

#[cfg(test)]
mod tests;
