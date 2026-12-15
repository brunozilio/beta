use super::held;
use sdk::ports::Random as _;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

const TOKEN: usize = 12;

pub fn replace(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let target = fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
    let Some(name) = target.file_name() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path names no file",
        ));
    };
    let mut hidden = OsString::from(".");
    hidden.push(name);
    hidden.push(format!(".{}.tmp", crate::random::Random.token(TOKEN)));
    let temp = target.with_file_name(hidden);
    let done = fill(&temp, bytes).and_then(|()| fs::rename(&temp, &target));
    if done.is_err() {
        let _ = fs::remove_file(&temp);
    }
    done
}

fn fill(temp: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(temp)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn alone(file: &fs::File) -> io::Result<()> {
    let meta = file.metadata()?;
    if meta.is_file() && meta.nlink() > 1 {
        return Err(io::Error::other(
            "the file has another name elsewhere (a hard link), so writing it here would change that one too and nothing was written; copy it to a new file, move the copy over this name, then write again",
        ));
    }
    Ok(())
}

pub fn put(target: &Path, judged: bool, bytes: &[u8]) -> io::Result<()> {
    let mut file = held::open(target, judged, OpenOptions::new().write(true))?;
    alone(&file)?;
    file.set_len(0)?;
    file.write_all(bytes)
}

pub fn extend(target: &Path, judged: bool, text: &str) -> io::Result<()> {
    let mut wanted = OpenOptions::new();
    let mut file = held::open(target, judged, wanted.read(true).append(true))?;
    alone(&file)?;
    let torn = text.ends_with('\n') && !ends_a_line(&mut file)?;
    match torn {
        true => file.write_all(format!("\n{text}").as_bytes()),
        false => file.write_all(text.as_bytes()),
    }
}

pub fn bytes(target: &Path, judged: bool) -> io::Result<Vec<u8>> {
    if !judged {
        return fs::read(target);
    }
    let mut bytes = Vec::new();
    held::read(target)?.read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub fn text(target: &Path, judged: bool) -> io::Result<String> {
    if !judged {
        return fs::read_to_string(target);
    }
    let mut text = String::new();
    held::read(target)?.read_to_string(&mut text)?;
    Ok(text)
}

fn ends_a_line(file: &mut fs::File) -> io::Result<bool> {
    if file.metadata()?.len() == 0 {
        return Ok(true);
    }
    let mut last = [0u8; 1];
    file.seek(SeekFrom::End(-1))?;
    file.read_exact(&mut last)?;
    Ok(last[0] == b'\n')
}

#[cfg(test)]
mod tests;
