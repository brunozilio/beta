use sdk::Skill;

const INSTRUCTIONS: &str = "Watch the production signals of the services and start an incident when one leaves its band. You only read: the person on call decides every remediation.

1. Read the bands: `specs/bands.md` in the specs repository (the one at the root of the workspace or, when the root is no repository, the one the person names). For each service it lists each signal (error rate, latency, saturation, a business number), how to read it (a connector and its query, or an AWS CLI command that only reads), its normal band, the warning and critical limits, and who is on call. A limit written as `2σ` or `3σ` is measured against the same hour of the last 14 days. Without the file, stop: propose one with ask_user from the living descriptions and the monitors the observability tool already has, and open its pull request in a worktree; never write it in the main checkout.
2. Start the clock with the monitor tool: `while true; do echo tick; sleep <seconds>; done`, every 15 minutes unless the person says otherwise, so the session wakes on each tick. Tell the person that /tasks stops it.
3. On each tick, read every signal over the last interval with reading calls only, compare it with its band, and add one line per signal to `.beta/watch/<date>.md`: the time, the signal, the value, the band and the state.
4. Beyond the warning limit on two ticks in a row: hand a read-only investigation to the sre agent with the agent tool and tell the person what it found, the value and the band. File nothing.
5. Beyond the critical limit, or a warning that keeps growing: tell the person at once, naming the person on call, the value and the band; then load the incident skill and follow it, which asks the person on call before anything reaches the tracker.
6. Raise an alert once: while it is open, the same signal raises nothing new until it is back inside its band, which you then note.
7. Never fix, restart, scale, roll back or run a runbook, and never change a band yourself: a band that alerts for nothing is a proposal to the person, through a pull request.";

pub struct Watch;

impl Skill for Watch {
    fn name(&self) -> &'static str {
        "watch"
    }

    fn description(&self) -> &'static str {
        "Watch the services' production signals against their bands and start an incident when one leaves them."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wakes_on_a_clock_investigates_a_warning_and_files_only_a_critical_through_incident() {
        assert_eq!(Watch.name(), "watch");
        let said = Watch.instructions();
        assert!(said.contains("specs/bands.md"));
        assert!(said.contains("the monitor tool"));
        assert!(said.find("two ticks in a row") < said.find("File nothing"));
        assert!(said.find("Beyond the critical limit") < said.find("load the incident skill"));
        assert!(said.contains("Raise an alert once"));
        assert!(said.contains("Never fix, restart, scale, roll back or run a runbook"));
    }
}
