use std::fs;
use std::process::Child;
use std::thread;

pub(super) fn under(folder: &str, path: &str) -> bool {
    let folder = folder.trim_end_matches('/');
    let rest = path.strip_prefix(folder);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

pub(super) fn linked(root: &str) -> Option<String> {
    let text = fs::read_to_string(format!("{root}/.git")).ok()?;
    let named = text.strip_prefix("gitdir:")?.trim();
    let (common, _) = named.rsplit_once("/worktrees/")?;
    let common = fs::canonicalize(common).ok()?;
    let back = fs::read_to_string(format!("{named}/gitdir")).ok()?;
    let back = fs::canonicalize(back.trim()).ok()?;
    let ours = fs::canonicalize(format!("{root}/.git")).ok()?;
    let repository = common.ends_with(".git") && common.join("HEAD").is_file();
    (repository && back == ours).then(|| common.to_string_lossy().into_owned())
}

pub(super) fn unique() -> Result<String, String> {
    use std::io::Read;
    let mut bytes = [0u8; 6];
    fs::File::open("/dev/urandom")
        .and_then(|mut random| random.read_exact(&mut bytes))
        .map_err(|error| format!("cannot name the sandbox: {error}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub(super) fn bound(folder: &str, only_read: bool) -> Result<String, String> {
    if folder.contains(',') || !folder.starts_with('/') {
        return Err(format!(
            "{folder} cannot enter the sandbox: give an absolute path with no comma"
        ));
    }
    let end = if only_read { ",readonly" } else { "" };
    Ok(format!("type=bind,source={folder},target={folder}{end}"))
}

pub(super) fn complained(child: Child) -> String {
    let said = child.wait_with_output().map(|output| output.stderr);
    let said = String::from_utf8_lossy(&said.unwrap_or_default()).into_owned();
    said.trim()
        .lines()
        .last()
        .unwrap_or("it said nothing")
        .to_string()
}

pub(super) fn drain(child: &mut Child) {
    if let Some(mut errors) = child.stderr.take() {
        thread::spawn(move || std::io::copy(&mut errors, &mut std::io::sink()));
    }
}
