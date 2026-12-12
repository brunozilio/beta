use super::Command;
use super::{
    advisor, background, browser, btw, clear, compact, config, connect, context, exit, insights,
    learn, lsp, memory, metrics, model, plan, plugins, recap, remote_control, rename, resume,
    skills, status, style, suggest, tools, usage, watch,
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
        Box::new(connect::Connect),
        Box::new(tools::Tools),
        Box::new(browser::Browser),
        Box::new(lsp::Lsp),
        Box::new(resume::Resume),
        Box::new(recap::Recap),
        Box::new(rename::Rename),
        Box::new(skills::Skills),
        Box::new(background::Background),
        Box::new(watch::Watch),
        Box::new(plugins::Plugins),
        Box::new(remote_control::RemoteControl),
        Box::new(btw::Btw),
        Box::new(exit::Exit),
    ]
}

#[cfg(test)]
mod tests {
    use super::all;

    #[test]
    fn every_command_has_a_unique_name_and_a_description() {
        let commands = all();
        let mut names: Vec<&str> = commands.iter().map(|command| command.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), commands.len());
        assert!(
            commands
                .iter()
                .all(|command| !command.description().is_empty())
        );
    }
}
