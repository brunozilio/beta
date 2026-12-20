use super::workspace::Prepared;
use crate::screen::{Board, Outlet, PhoneOut, Screen, Ui, Work, lock};
use remote::audit::By;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use ui::editor::History;
use ui::mention::Symbols;
use ui::terminal::{Out, Terminal};

const HISTORY: &str = "history.jsonl";

fn symbols(machine: &Arc<local::Machine>, root: &str) -> Symbols {
    let (machine, root) = (Arc::clone(machine), root.to_string());
    Symbols::new(move |path| builtin::tools::declared(&machine.files, &root, path))
}

pub(crate) fn opened() -> Ui<Out> {
    Arc::new(Mutex::new(Terminal::open(Vec::new())))
}

pub(super) fn front(
    ui: &Ui<Out>,
    machine: &Arc<local::Machine>,
    home: &str,
    prepared: &Prepared,
) -> Screen<Out> {
    let ui = Arc::clone(ui);
    let history = PathBuf::from(format!("{home}/{HISTORY}"));
    lock(&ui).set_history(History::open(history.clone()));
    let screen = Screen::new(Arc::clone(&ui));
    screen.trailed(Arc::clone(&prepared.trail));
    let _ = screen.symbols(symbols(machine, &prepared.root));
    let (machine, halted, told) = (Arc::clone(machine), screen.halted(), screen.told());
    let home = home.to_string();
    let (trail, people) = (Arc::clone(&prepared.trail), screen.remote.clone());
    let board: Board = Box::new(move |who| {
        let (trail, people) = (Arc::clone(&trail), people.clone());
        Box::new(Work {
            machine: Arc::clone(&machine),
            home: home.clone(),
            halted: Arc::clone(&halted),
            told: Arc::clone(&told),
            followed: Default::default(),
            noted: Box::new(move |did, fields| {
                let by = who.and_then(|phone| people.person(phone));
                let by = by.unwrap_or_else(|| By::owner("terminal"));
                trail.note_by(&by, did, fields);
            }),
        })
    });
    lock(&ui).set_background(board(None));
    let link = screen.remote.clone();
    let outlet: Outlet<Out> = Box::new(move |phone| Box::new(PhoneOut::new(link.clone(), phone)));
    screen.mirror(outlet, board);
    screen.history(history);
    screen
}
