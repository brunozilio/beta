mod answer;
mod args;
mod files;
mod lend;
mod serve;
mod worker;

pub use args::{Asked, asked};
pub use lend::{Hand, Lender};
pub use serve::begin;

pub fn present(home: &Path) -> bool {
    files::first(home).is_some()
}

use std::io::Write;
use std::path::Path;
use words::tr;

fn help() -> String {
    tr!(
        "{0} model runs a language model on this Mac, on its GPU and without the internet, as the provider local.\n\n{0} model download\n  Downloads the model and its draft once, about 36 GB.\n\n{0} model serve [--address <host:port>]\n  Answers other programs that speak the OpenAI Chat Completions API, at {1} unless another address is given. In a conversation the program serves it by itself: pick it with /provider local.",
        sys::brand::name(),
        serve::address()
    )
}

fn served(home: &Path, address: Option<&str>) -> Result<(), String> {
    let Some(first) = files::first(home) else {
        return Err(tr!(
            "the model is not on this Mac yet; run {} model download",
            sys::brand::name()
        ));
    };
    let address = address.map_or_else(serve::address, str::to_string);
    let server = serve::serve(&first, files::guesser(home), &address)?;
    let _ = writeln!(
        std::io::stdout(),
        "{}",
        tr!("serving the local model at http://{}/v1", address)
    );
    server.wait();
    Ok(())
}

pub fn run(asked: &Asked) -> Result<(), String> {
    let home = crate::app::startup::home()?;
    let home = Path::new(&home);
    match asked {
        Asked::Help => {
            let _ = writeln!(std::io::stdout(), "{}", help());
            Ok(())
        }
        Asked::Download => {
            let user = std::env::var_os("HOME").map(std::path::PathBuf::from);
            files::bring(home, user.as_deref())?;
            let _ = writeln!(
                std::io::stdout(),
                "{}",
                tr!("the model is ready; pick it with /provider local")
            );
            Ok(())
        }
        Asked::Serve(address) => served(home, address.as_deref()),
    }
}
