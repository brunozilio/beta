use crate::curl::{self, Call};
use crate::log::Exchange;
use sdk::ports::{self, Chunks, Head, Headers, Reply};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::time::{SystemTime, UNIX_EPOCH};

const MOST: usize = 32 * 1024 * 1024;
const INLINE: usize = 64 * 1024;

pub struct Http;

struct Spilled {
    path: String,
}

impl Spilled {
    fn new(kind: &str, bytes: &[u8]) -> Result<Spilled, String> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let name = format!(
            "{}-{kind}-{}-{stamp}",
            sys::brand::name(),
            std::process::id()
        );
        let path = std::env::temp_dir().join(name);
        let text = path.to_string_lossy().into_owned();
        let failed = |error: std::io::Error| {
            format!("could not keep the file to send: {error}; check the temporary folder")
        };
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .map_err(failed)?;
        let spilled = Spilled { path: text };
        file.write_all(bytes).map_err(failed)?;
        Ok(spilled)
    }
}

impl Drop for Spilled {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn carried(body: &str) -> Result<Option<Spilled>, String> {
    if body.len() <= INLINE && !body.starts_with(curl::FILE_MARK) {
        return Ok(None);
    }
    if body.contains('\0') {
        return Err("the request body has a NUL byte; send text only".to_string());
    }
    Spilled::new("body", body.as_bytes()).map(Some)
}

fn call<'a>(
    (method, url, headers): (&'static str, &'a str, &'a Headers),
    body: &'a str,
    spilled: &'a Option<Spilled>,
    seconds: Option<u64>,
) -> Call<'a> {
    let (body, upload) = match spilled {
        Some(spilled) => (None, Some(spilled.path.as_str())),
        None => (Some(body), None),
    };
    Call {
        method,
        url,
        headers,
        body,
        upload,
        seconds,
    }
}

fn sent(call: &Call) -> u64 {
    let body = call.body.map_or(0, str::len);
    let upload = call
        .upload
        .and_then(|path| std::fs::metadata(path).ok())
        .map_or(0, |found| found.len());
    u64::try_from(body).unwrap_or(0) + upload
}

fn logged(call: &Call, chunks: Chunks, closes_on_time: bool) -> Result<Head, String> {
    let mut exchange = Exchange::begin(call.method, call.url, call.headers, sent(call));
    let mut kept = |head: &Head, bytes: &[u8]| {
        exchange.keep(bytes);
        chunks(head, bytes)
    };
    let result = match closes_on_time {
        true => curl::window(call, &mut kept),
        false => curl::exchange(call, &mut kept),
    };
    exchange.end(&result);
    result
}

fn collect(call: &Call) -> Result<Reply, String> {
    let mut body = Vec::new();
    let mut crowded = false;
    let head = logged(
        call,
        &mut |_: &Head, bytes: &[u8]| {
            body.extend_from_slice(bytes);
            crowded = body.len() > MOST;
            !crowded
        },
        false,
    )?;
    if crowded {
        return Err("the response is too large; ask for less data".to_string());
    }
    Ok(Reply {
        status: head.status,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

impl ports::Http for Http {
    fn post(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        let spilled = carried(body)?;
        collect(&call(("POST", url, headers), body, &spilled, None))
    }

    fn put(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        let spilled = carried(body)?;
        collect(&call(("PUT", url, headers), body, &spilled, None))
    }

    fn post_bytes(&self, url: &str, headers: &Headers, body: &[u8]) -> Result<Reply, String> {
        let spilled = Spilled::new("upload", body)?;
        collect(&Call {
            method: "POST",
            url,
            headers,
            body: None,
            upload: Some(&spilled.path),
            seconds: None,
        })
    }

    fn post_within(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        seconds: u64,
    ) -> Result<Reply, String> {
        let spilled = carried(body)?;
        collect(&call(("POST", url, headers), body, &spilled, Some(seconds)))
    }

    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        collect(&Call {
            method: "GET",
            url,
            headers,
            body: None,
            upload: None,
            seconds: None,
        })
    }

    fn stream(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        chunks: Chunks,
    ) -> Result<Head, String> {
        let spilled = carried(body)?;
        logged(
            &call(("POST", url, headers), body, &spilled, None),
            chunks,
            false,
        )
    }

    fn stream_within(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        seconds: u64,
        chunks: Chunks,
    ) -> Result<Head, String> {
        let spilled = carried(body)?;
        logged(
            &call(("POST", url, headers), body, &spilled, Some(seconds)),
            chunks,
            true,
        )
    }
}

#[cfg(test)]
mod tests;
