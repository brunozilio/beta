use builtin::hooks::reminders::Reminded;
use builtin::tools::placed::Placed;
use builtin::tools::{code, cron, draw_screen, monitor, present_plan};
use commands::Host;
use sdk::Tool;

pub type Paired = (Vec<Box<dyn Tool>>, Vec<Reminded>);

pub fn paired(host: &Host, config: &json::Value, placed: &Placed) -> Paired {
    let (monitor, heard) = monitor::pair(placed);
    let (plan, drafted) = present_plan::pair();
    let home = host.home.clone();
    let approving: cron::Approving = std::sync::Arc::new(move |workflow: &str, folder: &str| {
        crate::flows::approving(&home, (workflow, folder))
    });
    let crons = cron::Crons::kept(&host.home).approving(approving);
    let mut tools = vec![monitor, plan];
    if host.env.var(&toolbox::tasks::variable()).is_some() {
        tools.push(Box::new(draw_screen::DrawScreen));
    }
    tools.extend(cron::tools(&crons));
    let mut reminders = vec![heard, cron::reminder(&crons), drafted];
    let path = host.env.var("PATH").unwrap_or_default();
    let node = || code::runnable(host.lent.files, host.lent.shell, &path, &host.root);
    if code::switched_on(config.get(code::SWITCH)) && node() {
        let (repl, background) = code::pair();
        tools.push(repl);
        reminders.push(background);
    }
    (tools, reminders)
}
