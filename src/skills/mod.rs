mod automate;
mod browser_tools;
mod commit;
mod consolidate_memory;
mod cross_specs;
mod deliver;
mod discover;
mod implement;
mod incident;
mod init;
mod mutation;
mod release;
mod retro;
mod review;
mod run_and_check;
mod scenarios;
mod spec;
mod stop_slop;
mod story;
mod task;
mod validate;

use sdk::Skill;

pub fn all() -> Vec<Box<dyn Skill>> {
    vec![
        Box::new(run_and_check::RunAndCheck),
        Box::new(commit::Commit),
        Box::new(task::Task),
        Box::new(story::Story),
        Box::new(discover::Discover),
        Box::new(spec::Spec),
        Box::new(scenarios::Scenarios),
        Box::new(implement::Implement),
        Box::new(mutation::Mutation),
        Box::new(automate::Automate),
        Box::new(review::Review),
        Box::new(deliver::Deliver),
        Box::new(cross_specs::CrossSpecs),
        Box::new(release::Release),
        Box::new(validate::Validate),
        Box::new(retro::Retro),
        Box::new(incident::Incident),
        Box::new(browser_tools::BrowserTools),
        Box::new(consolidate_memory::ConsolidateMemory),
        Box::new(init::Init),
        Box::new(stop_slop::StopSlop),
    ]
}

#[cfg(test)]
mod tests;
