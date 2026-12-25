use super::houses::ran;
use crate::archive::end;
use crate::scripts::STATE;
use crate::spec::Spec;
use encoding::sha256::sha256_hex;
use local::sandbox::Posture;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const LIVES: &str = "mkdir \"$1/.lives-$$\" && rmdir \"$1/.lives-$$\"";

fn volume(task: &str, folder: &str) -> String {
    let short = sha256_hex(folder.as_bytes());
    format!(
        "{}-{task}-{}",
        sys::brand::name(),
        short.get(..12).unwrap_or(&short)
    )
}

fn prototype(spec: &Spec) -> Option<(String, String, String)> {
    let root = spec.folders.first()?;
    let whole = toolbox::tasks::prototype(Path::new(root));
    let part = whole.strip_prefix(root).ok()?;
    let shown = |path: &Path| path.to_string_lossy().into_owned();
    Some((volume(&spec.task, root), shown(&whole), shown(part)))
}

pub fn mounts(spec: &Spec, label: &str) -> Vec<String> {
    let folders = spec.folders.iter().map(String::as_str).chain([STATE]);
    let end = match spec.posture {
        Posture::Open => "",
        Posture::Frozen | Posture::Draft => ",readonly",
    };
    let each = |folder: &str| {
        let source = volume(&spec.task, folder);
        let task = &spec.task;
        format!("type=volume,source={source},target={folder},volume-label={label}={task}{end}")
    };
    let mut mounts: Vec<String> = folders.map(each).collect();
    let written = prototype(spec).filter(|_| spec.posture == Posture::Draft);
    mounts.extend(written.map(|(source, target, part)| {
        format!("type=volume,source={source},target={target},volume-subpath={part}")
    }));
    mounts
}

pub fn prepared((runtime, label): (&str, &str), spec: &Spec) -> Result<(), String> {
    let Some((_, folder, _)) = prototype(spec) else {
        return Ok(());
    };
    let open = Spec {
        posture: Posture::Open,
        ..spec.clone()
    };
    let mounts = mounts(&open, label);
    let mut words = vec!["run", "--rm", "--network", "none", "--cap-drop", "ALL"];
    words.extend(["--user", &spec.user]);
    for mount in &mounts {
        words.extend(["--mount", mount]);
    }
    words.extend([spec.image.as_str(), "mkdir", "-p", &folder]);
    ran(runtime, &words).map(|_| ())
}

pub fn lives((runtime, name): (&str, &str), spec: &Spec) -> bool {
    let Some((_, folder, _)) = prototype(spec) else {
        return true;
    };
    ran(runtime, &["exec", name, "sh", "-c", LIVES, "sh", &folder]).is_ok()
}

fn imported(runtime: &str, image: &str) -> Result<(), String> {
    let mut child = Command::new(runtime)
        .args(["import", "-", image])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(mut input) = child.stdin.take() {
        input.write_all(&end()).map_err(|error| error.to_string())?;
    }
    match child.wait().is_ok_and(|status| status.success()) {
        true => Ok(()),
        false => Err(format!("{runtime} took no empty image")),
    }
}

pub fn parts((runtime, label): (&str, &str)) -> bool {
    let Ok(own) = crate::relay::random() else {
        return false;
    };
    let own: String = own.chars().take(12).collect();
    let name = format!("{}-probe-{own}", sys::brand::name());
    let image = format!("localhost/{name}:1");
    let mark = format!("{label}=probe");
    let mount =
        format!("type=volume,source={name},target=/part,volume-label={mark},volume-subpath=part");
    let made = imported(runtime, &image).and_then(|()| {
        let asked = ["create", "--name", &name, "--label", &mark];
        ran(
            runtime,
            &[&asked[..], &["--mount", &mount, &image, "true"]].concat(),
        )
    });
    for words in [
        ["rm", "-f", &name].as_slice(),
        &["volume", "rm", &name],
        &["image", "rm", &image],
    ] {
        let _ = ran(runtime, words);
    }
    made.is_ok()
}

#[cfg(test)]
mod tests;
