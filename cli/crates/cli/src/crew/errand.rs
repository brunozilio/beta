use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use worker::Spec;
use worker::errand::Errand;

const WRONG: &str = "this word is how the program sends a task's command to a worker";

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
            "--frozen" => spec.frozen = true,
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
