use commands::Console;
use sdk::ports::Browser;
use words::tr;

pub struct ByHand<'a, C: Console + Sync + ?Sized> {
    pub real: &'a dyn Browser,
    pub console: &'a C,
}

pub fn unopened() -> &'static str {
    tr!("Could not open a browser here. Open this link on any device:")
}

impl<C: Console + Sync + ?Sized> Browser for ByHand<'_, C> {
    fn open(&self, url: &str, code: Option<&str>) -> Result<(), String> {
        if self.real.open(url, code).is_ok() {
            return Ok(());
        }
        let code = code
            .map(|code| format!("\n{}", tr!("Enter this code there: {}", code)))
            .unwrap_or_default();
        self.console.notice(&format!("{}\n{url}{code}", unopened()))
    }
}

#[cfg(test)]
mod tests;
