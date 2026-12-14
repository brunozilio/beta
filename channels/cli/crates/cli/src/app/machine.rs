use builtin::store::Store;
use sdk::Platform;
use std::env;

pub(crate) fn home() -> Result<String, String> {
    let variable = remote::process::home_variable();
    if let Ok(chosen) = env::var(&variable) {
        return Ok(chosen);
    }
    let home = env::var("HOME")
        .map_err(|_| format!("set HOME or {variable} to choose where the settings live"))?;
    Ok(format!("{home}/{}", sys::brand::home()))
}

pub(crate) fn speak(store: &dyn Store) {
    let user = store.config().ok().flatten();
    let language = user.as_ref().and_then(|user| user.get("language"));
    sys::words::choose(language.and_then(json::Value::as_str).unwrap_or_default());
}

pub(crate) fn stores(
    home: &str,
) -> (
    builtin::store::JsonFiles<'static>,
    builtin::store::JsonVault<'static>,
) {
    let store = builtin::store::JsonFiles {
        files: &local::files::Files,
        home: home.to_string(),
    };
    let vault = builtin::store::JsonVault {
        files: &local::files::Files,
        home: home.to_string(),
    };
    (store, vault)
}

pub(crate) fn platform() -> Platform {
    Platform {
        os: env::consts::OS.to_string(),
        arch: env::consts::ARCH.to_string(),
    }
}
