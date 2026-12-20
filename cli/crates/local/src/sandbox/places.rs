use std::fs;
use std::process::Child;
use std::thread;

const LONGEST: usize = 400;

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

pub(super) fn hidden(folder: &str) -> Result<String, String> {
    if folder.contains(',') || !folder.starts_with('/') {
        return Err(format!(
            "{folder} cannot be hidden from the sandbox: give an absolute path with no comma"
        ));
    }
    Ok(format!("type=tmpfs,target={folder}"))
}

pub(super) fn complained(child: Child) -> String {
    let said = child.wait_with_output().map(|output| output.stderr);
    cause(&String::from_utf8_lossy(&said.unwrap_or_default()))
}

pub(super) fn cause(said: &str) -> String {
    let mut lines = said.lines().map(str::trim).filter(|line| !line.is_empty());
    let told = lines
        .clone()
        .find(|line| line.to_lowercase().contains("error"));
    let cause = told.or_else(|| lines.next_back());
    cause
        .unwrap_or("it said nothing")
        .chars()
        .take(LONGEST)
        .collect()
}

pub(super) fn drain(child: &mut Child) {
    if let Some(mut errors) = child.stderr.take() {
        thread::spawn(move || std::io::copy(&mut errors, &mut std::io::sink()));
    }
}
