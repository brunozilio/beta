use super::Repl;
use super::farewell;
use super::phone::{self, Phone, Started};
use ui::terminal::Out;
use words::tr;

pub(super) fn proxy_note(held: &[String], home: &str) -> Option<String> {
    let names = held.join(", ");
    let quoted: Vec<String> = held.iter().map(|name| format!("\"{name}\"")).collect();
    let quoted = quoted.join(", ");
    (!held.is_empty()).then(|| {
        if held.len() == 1 {
            tr!(
                "commands start without {} because its address holds a user and password; list {} under \"environment\" in {}/config.json to pass it",
                names,
                quoted,
                home
            )
        } else {
            tr!(
                "commands start without {} because their addresses hold a user and password; list {} under \"environment\" in {}/config.json to pass them",
                names,
                quoted,
                home
            )
        }
    })
}

pub(super) fn shown(started: Started, proxy: Option<String>, problems: Vec<String>) -> Vec<String> {
    let held = phone::held();
    match started {
        Started::Terminal | Started::Phone if held || started == Started::Terminal => proxy
            .into_iter()
            .chain(problems.iter().map(|problem| words::translate(problem)))
            .collect(),
        _ => Vec::new(),
    }
}

fn waiting(repl: &Repl<'_, Out>, root: &str) -> Vec<String> {
    let host = &repl.app.host;
    let mail = builtin::mail::Mail {
        files: host.lent.files,
        home: &host.home,
    };
    let now = sdk::ports::Clock::now_ms(&local::clock::Clock);
    let closed = mail.unread(root, now).into_iter();
    closed
        .map(|peer| {
            words::tr!(
                "Letters wait for the closed session {0}; /resume {0} delivers them",
                peer.id
            )
        })
        .collect()
}

pub(super) fn begin(
    mut repl: Repl<'_, Out>,
    (started, trusted): (Started, bool),
    remote: &Phone<Out>,
    (root, mut notes): (&str, Vec<String>),
) -> Result<(), String> {
    match started {
        Started::Agent => {
            let name = phone::task();
            let task = super::detached::task(&repl.app, &name)?;
            repl.app.mode.take(&task.metadata);
            let always = builtin::modes::relayed_path(&repl.app.host.home, &name);
            repl.app.mode.always().relay(always.clone());
            let kept = repl.app.kept();
            let folders = commands::folders::existing(kept.files, kept.folders(&task.parent));
            let told = builtin::hooks::widened::told;
            let done = super::detached::run(&mut repl.app, (&name, task), folders, told);
            let _ = repl.app.host.lent.files.remove(&always);
            return done;
        }
        Started::Phone if phone::held() => {
            crate::watching::resumed(&mut repl)?;
            repl.leave_idle = Some(crate::watching::RUN_IDLE);
            phone::join(remote, &mut repl.app)?;
            notes.extend(waiting(&repl, root));
            if trusted {
                commands::consolidate(&mut repl.app);
            }
        }
        Started::Phone => {
            repl.app.session.fire(&builtin::hooks::backgrounded());
            crate::watching::resumed(&mut repl)?;
            phone::join(remote, &mut repl.app)?;
        }
        Started::Terminal if repl.app.interactive => {
            notes.extend(crate::fleet::join(remote, &repl.app));
            notes.extend(waiting(&repl, root));
            if trusted {
                commands::consolidate(&mut repl.app);
            }
        }
        Started::Terminal => {
            let files = repl.app.host.lent.files;
            notes.extend(crate::watching::awaken(files, &repl.app.host.home));
        }
        Started::Daemon => {}
    }
    repl.welcome(root, &notes)?;
    if started == Started::Phone && phone::held() {
        crate::client::begun(&mut repl)?;
    } else if started == Started::Phone {
        crate::watching::opened(&mut repl)?;
        if crate::watching::named().is_none() {
            crate::fleet::tasked(&mut repl)?;
        }
    }
    if let Some(id) = farewell::asked().filter(|_| started == Started::Terminal) {
        repl.line(format!("/resume {id}").trim_end())?;
    }
    let ended = repl.repl();
    farewell::leave(&repl);
    ended
}
