use super::{described, installed, native};
use std::fs::{self, File};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const LOG: &str = "page.log";
const PID: &str = "page.pid";
const ADDRESS: &str = "page.address";
const WAIT: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(100);
const LOCAL: [&str; 2] = ["http://127.0.0.1:", "http://localhost:"];
const TAIL: usize = 6;
const BOARD: &str = "board";
const PAGES: &str = "pages";

pub fn announced(log: &str) -> Option<String> {
    let start = LOCAL.iter().filter_map(|prefix| log.find(prefix)).min()?;
    let address: String = log[start..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '/' | '.' | '-' | '_'))
        .collect();
    let port = address.rsplit(':').next().unwrap_or("");
    let numbered = port
        .split('/')
        .next()
        .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()));
    numbered.then_some(address)
}

fn board() -> Option<PathBuf> {
    let running = std::env::current_exe().ok()?;
    let board = running
        .parent()?
        .join(format!("{}-{BOARD}", sys::brand::name()));
    board.is_file().then_some(board)
}

pub fn offered(home: &str) -> Vec<String> {
    let mut found: Vec<String> = board()
        .map(|_| native::NAME.to_string())
        .into_iter()
        .collect();
    found.extend(
        installed(home)
            .iter()
            .filter_map(|folder| described(folder).ok())
            .filter(|manifest| manifest.page.is_some())
            .map(|manifest| manifest.name),
    );
    found
}

fn built_in(home: &str) -> Result<(PathBuf, PathBuf), String> {
    let program = board().ok_or_else(|| {
        format!(
            "the board of the development workflow is not installed beside {}; run make compile with bun on the PATH",
            sys::brand::name()
        )
    })?;
    let folder = Path::new(home).join(PAGES).join(native::NAME);
    fs::create_dir_all(&folder)
        .map_err(|error| format!("cannot create {}: {error}", folder.display()))?;
    Ok((folder, program))
}

fn found(home: &str, plugin: &str) -> Result<(PathBuf, PathBuf), String> {
    if plugin == native::NAME {
        return built_in(home);
    }
    for folder in installed(home) {
        if let Ok(manifest) = described(&folder)
            && manifest.name == plugin
        {
            let page = manifest
                .page
                .ok_or_else(|| format!("the plugin {plugin} serves no web page"))?;
            let program = folder.join(&page);
            if !program.is_file() {
                return Err(format!(
                    "the plugin {plugin} names its web page {page}, which is not in {}; update it with /plugins update {plugin}",
                    folder.display()
                ));
            }
            return Ok((folder, program));
        }
    }
    Err(format!(
        "no plugin named {plugin} is installed; /plugins lists them"
    ))
}

fn alive(pid: &str) -> bool {
    let number = !pid.is_empty() && pid.chars().all(|c| c.is_ascii_digit());
    number
        && Command::new("kill")
            .args(["-0", pid])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
}

fn kept(folder: &Path, name: &str) -> String {
    fs::read_to_string(folder.join(name))
        .map(|text| text.trim().to_string())
        .unwrap_or_default()
}

fn running(folder: &Path) -> Option<String> {
    let address = kept(folder, ADDRESS);
    (alive(&kept(folder, PID)) && !address.is_empty()).then_some(address)
}

fn started(
    folder: &Path,
    program: &Path,
    (home, workspace): (&str, &str),
) -> Result<Child, String> {
    let log = File::create(folder.join(LOG))
        .map_err(|error| format!("cannot write {}: {error}", folder.join(LOG).display()))?;
    let errors = log.try_clone().map_err(|error| error.to_string())?;
    let running = std::env::current_exe()
        .map_err(|error| format!("cannot find the running program: {error}"))?;
    Command::new(program)
        .current_dir(workspace)
        .env("PAGE_NAME", sys::brand::name())
        .env("PAGE_PROGRAM", running)
        .env("PAGE_HOME", home)
        .env("PAGE_WORKSPACE", workspace)
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(errors)
        .process_group(0)
        .spawn()
        .map_err(|error| format!("cannot start {}: {error}", program.display()))
}

fn ended(folder: &Path, plugin: &str, status: &str) -> String {
    let log = kept(folder, LOG);
    let lines: Vec<&str> = log.lines().collect();
    let last = lines[lines.len().saturating_sub(TAIL)..].join("\n");
    format!("the web page of {plugin} stopped ({status}): {last}")
}

fn waited(folder: &Path, plugin: &str, child: &mut Child) -> Result<String, String> {
    let start = Instant::now();
    while start.elapsed() < WAIT {
        if let Some(address) = announced(&kept(folder, LOG)) {
            return Ok(address);
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(ended(folder, plugin, &status.to_string()));
        }
        thread::sleep(POLL);
    }
    Err(format!(
        "the web page of {plugin} did not say its address within {} seconds; see {}",
        WAIT.as_secs(),
        folder.join(LOG).display()
    ))
}

pub fn opened(home: &str, plugin: &str, workspace: &str) -> Result<String, String> {
    let (folder, program) = found(home, plugin)?;
    if let Some(address) = running(&folder) {
        return Ok(address);
    }
    let _ = fs::remove_file(folder.join(ADDRESS));
    let mut child = started(&folder, &program, (home, workspace))?;
    let write = |name: &str, text: &str| {
        fs::write(folder.join(name), text)
            .map_err(|error| format!("cannot write {}: {error}", folder.join(name).display()))
    };
    write(PID, &child.id().to_string())?;
    let address = waited(&folder, plugin, &mut child)?;
    write(ADDRESS, &address)?;
    Ok(address)
}

pub fn closed(home: &str, plugin: &str) -> Result<bool, String> {
    let (folder, _) = found(home, plugin)?;
    let pid = kept(&folder, PID);
    let was = alive(&pid);
    if was {
        Command::new("kill")
            .arg(&pid)
            .status()
            .map_err(|error| format!("cannot stop the web page of {plugin}: {error}"))?;
    }
    let _ = fs::remove_file(folder.join(PID));
    let _ = fs::remove_file(folder.join(ADDRESS));
    Ok(was)
}

#[cfg(test)]
mod tests;
