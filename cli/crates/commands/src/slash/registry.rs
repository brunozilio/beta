use super::Command;
use super::{
    add_dir, advisor, browser, btw, clear, compact, config, context, insights, learn, lsp, memory,
    metrics, model, plan, plugins, provider, recap, rename, resume, skills, status, style, suggest,
    tools, usage, watch, web, workflows,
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
        Box::new(tools::Tools),
        Box::new(browser::Browser),
        Box::new(lsp::Lsp),
        Box::new(resume::Resume),
        Box::new(recap::Recap),
        Box::new(rename::Rename),
        Box::new(add_dir::AddDir),
        Box::new(skills::Skills),
        Box::new(watch::Watch),
        Box::new(workflows::Workflows),
        Box::new(plugins::Plugins),
        Box::new(web::Web),
        Box::new(btw::Btw),
    ]
}

#[cfg(test)]
mod tests;
