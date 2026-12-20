use builtin::workflows::{COMMAND, Ledger, RUNNING, Record};
use sdk::ports::Files;
use std::env;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

fn detached(home: &str, folder: &str, args: &[&str]) -> Result<(), String> {
    let program = env::current_exe()
        .map_err(|problem| format!("cannot find this program to run a workflow: {problem}"))?;
    Command::new(program)
        .arg(COMMAND)
        .args(args)
        .env(remote::process::home_variable(), home)
        .env(remote::process::within(), "daemon")
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
        .map_err(|problem| format!("cannot start the workflow run in {folder}: {problem}"))
}

pub fn due(files: &dyn Files, home: &str, now_ms: i64) {
    let ledger = Ledger { files, home };
    for parked in ledger.due(now_ms) {
        let record = Record {
            status: RUNNING.to_string(),
            updated_ms: now_ms,
            ..parked.clone()
        };
        if ledger.keep(&record).is_err() {
            continue;
        }
        if let Err(problem) = detached(home, &record.folder, &["resume", &record.run]) {
            let _ = ledger.keep(&parked);
            let _ = ledger.note(&record.run, &problem);
        }
    }
}

pub fn triggered(home: &str, (workflow, folder): (&str, &str), input: &str) -> Result<(), String> {
    detached(
        home,
        folder,
        &["run", workflow, "--input", input, "--folder", folder],
    )
}

pub fn offset() -> i64 {
    let said = Command::new("date").arg("+%z").output();
    let text = said
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default();
    builtin::tools::cron::offset(&text).unwrap_or(0)
}

pub fn waiting(files: &dyn Files, home: &str) -> bool {
    let ledger = Ledger { files, home };
    let records = ledger.records();
    records
        .iter()
        .any(|record| record.status == builtin::workflows::PARKED && record.wake_ms > 0)
}
