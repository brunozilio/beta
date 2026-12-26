pub const NOT_SHOWN: &str = "no prototype is being shown";
pub const MOVED: &str = "the task changed meanwhile";

pub enum Code {
    There,
    Given,
    Lost,
}

pub fn prototyped(picks: &str, (switch, code): (&str, Code)) -> String {
    let code = match code {
        Code::There => {
            "The code of the prototype is already in the worktree, not committed: start from it."
        }
        Code::Given => {
            "The code of the prototype no longer fits the project, so nothing of it was put in the worktree: read it in `.agents/prototype.diff` of the task's folder and write what still holds."
        }
        Code::Lost => {
            "The code of the prototype no longer fits the project and could not be left for you to read, so write the screen from the picture."
        }
    };
    format!(
        "\n\nWhile planning, the person picked how the screen looks, from pictures of the project's own front end running, and the picture attached is the one of these picks:\n{picks}\n{code} Keep the picked options as the picture shows them, and remove the other options, the switch `{switch}` and whatever imports the folder of mocks of that name, which was left out. Connect the real data in its place."
    )
}

pub fn unclean(switch: &str, left: &str) -> String {
    format!(
        "The prototype is still in the changes: `{switch}` stands in {left}. Remove the switch, the options that were not picked and every mock, connect the real data, and check the screen again. Nothing goes to review with it."
    )
}
