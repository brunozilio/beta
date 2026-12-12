use std::io::Write;
use std::process::{Command, Stdio};

use encoding::base64::encode;

use super::attach::{Image, sized};

pub fn osc52(text: &str) -> String {
    format!("\x1b]52;c;{}\x07", encode(text.as_bytes()))
}

const COPIERS: [(&str, &[&str]); 4] = [
    ("pbcopy", &[]),
    ("wl-copy", &[]),
    ("xclip", &["-selection", "clipboard"]),
    ("xsel", &["--clipboard", "--input"]),
];

pub fn system(text: &str) -> bool {
    COPIERS
        .iter()
        .any(|(program, args)| copy_with(program, args, text))
}

pub fn terminal_copies() -> bool {
    let set = |name: &str| std::env::var(name).is_ok_and(|value| !value.is_empty());
    let console = std::env::var("TERM").is_ok_and(|term| term == "linux");
    !(console || set("KONSOLE_VERSION") || set("VTE_VERSION"))
}

fn copy_with(program: &str, args: &[&str], text: &str) -> bool {
    let spawned = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = spawned else {
        return false;
    };
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(text.as_bytes());
    }
    child.wait().is_ok_and(|status| status.success())
}

pub fn none(_text: &str) -> bool {
    false
}

pub fn no_image() -> Result<Option<Image>, String> {
    Ok(None)
}

pub fn image() -> Result<Option<Image>, String> {
    let bytes = if cfg!(target_os = "macos") {
        mac_image()?
    } else {
        linux_image()
    };
    match bytes {
        Some(bytes) if !bytes.is_empty() => sized(Image {
            media_type: "image/png",
            bytes,
        })
        .map(Some),
        _ => Ok(None),
    }
}

fn mac_image() -> Result<Option<Vec<u8>>, String> {
    let file = std::env::temp_dir().join(format!(
        "{}-clipboard-{}.png",
        sys::brand::name(),
        std::process::id()
    ));
    let target = file.display().to_string().replace('"', "\\\"");
    let script = [
        format!("set f to (open for access POSIX file \"{target}\" with write permission)"),
        "set eof f to 0".to_string(),
        "write (the clipboard as «class PNGf») to f".to_string(),
        "close access f".to_string(),
    ];
    let mut command = Command::new("osascript");
    for line in &script {
        command.arg("-e").arg(line);
    }
    let ok = command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    let bytes = ok.then(|| std::fs::read(&file).ok()).flatten();
    let _ = std::fs::remove_file(&file);
    Ok(bytes)
}

fn linux_image() -> Option<Vec<u8>> {
    let tries: [(&str, &[&str]); 2] = [
        ("wl-paste", &["--no-newline", "--type", "image/png"]),
        (
            "xclip",
            &["-selection", "clipboard", "-t", "image/png", "-o"],
        ),
    ];
    tries.iter().find_map(|(program, args)| {
        let output = Command::new(program)
            .args(*args)
            .stderr(Stdio::null())
            .output()
            .ok()?;
        (output.status.success() && output.stdout.starts_with(b"\x89PNG")).then_some(output.stdout)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_code_wraps_the_encoded_text() {
        assert_eq!(osc52("hi"), "\x1b]52;c;aGk=\x07");
    }
}
