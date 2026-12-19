#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub const PLATFORM: &str = "darwin-arm64";
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub const PLATFORM: &str = "darwin-x64";
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub const PLATFORM: &str = "linux-x64";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub const PLATFORM: &str = "linux-arm64";
#[cfg(not(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "macos", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64")
)))]
pub const PLATFORM: &str = "unsupported";

pub const TYPESCRIPT: &str = include_str!("../../../../vendor/lsp/typescript/manifest.toml");
pub const TY: &str = include_str!("../../../../vendor/lsp/ty/manifest.toml");
pub const JDTLS: &str = include_str!("../../../../vendor/lsp/jdtls/manifest.toml");

#[cfg(feature = "bundled")]
pub const JDTLS_ARCHIVE: &[u8] = include_bytes!("../../../../vendor/lsp/jdtls/any.tar.gz");
#[cfg(not(feature = "bundled"))]
pub const JDTLS_ARCHIVE: &[u8] = &[];

#[cfg(all(feature = "bundled", target_os = "macos", target_arch = "aarch64"))]
pub const NATIVE: [&[u8]; 2] = [
    include_bytes!("../../../../vendor/lsp/typescript/darwin-arm64.tar.gz"),
    include_bytes!("../../../../vendor/lsp/ty/darwin-arm64.tar.gz"),
];
#[cfg(all(feature = "bundled", target_os = "macos", target_arch = "x86_64"))]
pub const NATIVE: [&[u8]; 2] = [
    include_bytes!("../../../../vendor/lsp/typescript/darwin-x64.tar.gz"),
    include_bytes!("../../../../vendor/lsp/ty/darwin-x64.tar.gz"),
];
#[cfg(all(feature = "bundled", target_os = "linux", target_arch = "x86_64"))]
pub const NATIVE: [&[u8]; 2] = [
    include_bytes!("../../../../vendor/lsp/typescript/linux-x64.tar.gz"),
    include_bytes!("../../../../vendor/lsp/ty/linux-x64.tar.gz"),
];
#[cfg(all(feature = "bundled", target_os = "linux", target_arch = "aarch64"))]
pub const NATIVE: [&[u8]; 2] = [
    include_bytes!("../../../../vendor/lsp/typescript/linux-arm64.tar.gz"),
    include_bytes!("../../../../vendor/lsp/ty/linux-arm64.tar.gz"),
];
#[cfg(not(all(
    feature = "bundled",
    any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64")
    )
)))]
pub const NATIVE: [&[u8]; 2] = [&[], &[]];
