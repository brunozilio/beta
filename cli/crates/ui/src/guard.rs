use crate::tty;

const MAIN: &str = "main";

fn ends_the_program(thread: Option<&str>) -> bool {
    thread == Some(MAIN)
}

pub fn install() {
    tty::watch_signals();
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if ends_the_program(std::thread::current().name()) {
            tty::rescue();
        }
        before(info);
    }));
}

#[cfg(test)]
mod tests;
