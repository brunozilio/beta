use super::Command;
use super::{
    add_dir, advisor, background, browser, btw, clear, compact, computer, config, connect, context,
    disconnect, exit, insights, learn, lsp, memory, metrics, model, plan, plugins, provider, recap,
    remote_control, rename, resume, skills, status, style, suggest, tools, usage, voice, watch,
    web, workflows,
};

pub fn all() -> Vec<Box<dyn Command>> {
    vec![
        Box::new(clear::Clear),
        Box::new(context::Context),
        Box::new(compact::Compact),
        Box::new(memory::Memory),
        Box::new(status::Status),
        Box::new(usage::Usage),
        Box::new(metrics::Metrics),
        Box::new(config::Config),
        Box::new(model::Model),
        Box::new(plan::Plan),
        Box::new(advisor::Advisor),
        Box::new(suggest::Suggest),
        Box::new(insights::Insights),
        Box::new(learn::Learn),
        Box::new(style::Style),
        Box::new(provider::Provider),
        Box::new(connect::Connect),
        Box::new(disconnect::Disconnect),
        Box::new(tools::Tools),
        Box::new(browser::Browser),
        Box::new(computer::Computer),
        Box::new(lsp::Lsp),
        Box::new(resume::Resume),
        Box::new(recap::Recap),
        Box::new(rename::Rename),
        Box::new(add_dir::AddDir),
        Box::new(skills::Skills),
        Box::new(background::Background),
        Box::new(watch::Watch),
        Box::new(workflows::Workflows),
        Box::new(plugins::Plugins),
        Box::new(remote_control::RemoteControl),
        Box::new(web::Web),
        Box::new(voice::Voice),
        Box::new(btw::Btw),
        Box::new(exit::Exit),
    ]
}

#[cfg(test)]
mod tests;
