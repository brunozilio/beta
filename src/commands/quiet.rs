const QUIET: [&str; 3] = ["model", "effort", "connect"];

pub fn quiet(input: &str) -> bool {
    let Some(command) = input.trim().strip_prefix('/') else {
        return false;
    };
    let name = command.split(' ').next().unwrap_or_default();
    QUIET.contains(&name)
}
