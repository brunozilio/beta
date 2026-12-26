use local::capture::Shot;
use local::sandbox::Posture;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use worker::Spec;
use worker::errand::Errand;

const WRONG: &str = "this word is how the program sends a task's command to a worker";

fn shot<'a>(rest: &mut impl Iterator<Item = &'a String>) -> Result<Shot, String> {
    let mut next = || rest.next().ok_or(WRONG);
    let (port, path) = (next()?.parse(), next()?.clone());
    let (width, height) = (next()?.parse(), next()?.parse());
    let (Ok(port), Ok(width), Ok(height)) = (port, width, height) else {
        return Err(WRONG.to_string());
    };
    let shot = Shot {
        port,
        path,
        width,
        height,
    };
    shot.checked().map(|()| shot)
}

pub fn read(words: &[String]) -> Result<Errand, String> {
    let [
        worker,
        name,
        root,
        folder,
        image,
        script,
        command,
        rest @ ..,
    ] = words
    else {
        return Err(WRONG.to_string());
    };
    let mut spec = Spec {
        task: std::env::var(toolbox::tasks::variable()).unwrap_or_default(),
        image: image.clone(),
        folder: folder.clone(),
        script: script.clone(),
        command: command.clone(),
        ..Spec::default()
    };
    let (mut brought, mut rest) = (Vec::new(), rest.iter());
    while let Some(word) = rest.next() {
        match word.as_str() {
            "--frozen" => spec.posture = Posture::Frozen,
            "--draft" => spec.posture = Posture::Draft,
            "--shot" => spec.shot = Some(shot(&mut rest)?),
            "--offline" => spec.offline = true,
            "--with" => brought.push(PathBuf::from(rest.next().ok_or(WRONG)?)),
            "--env" => {
                let name = rest.next().ok_or(WRONG)?;
                if let Ok(value) = std::env::var(name) {
                    spec.env.retain(|(each, _)| each != name);
                    spec.env.push((name.clone(), value));
                }
            }
            _ => return Err(WRONG.to_string()),
        }
    }
    let owner = fs::metadata(root).map_err(|error| format!("cannot read {root}: {error}"))?;
    spec.user = format!("{}:{}", owner.uid(), owner.gid());
    Ok(Errand {
        home: PathBuf::from(crate::app::startup::home()?),
        worker: worker.clone(),
        name: name.clone(),
        root: PathBuf::from(root),
        brought,
        spec,
    })
}
