use super::{Mail, checked};
use crate::codec::{object, string, text};
use crate::log::valid;
use json::Value;

pub(super) const STALE_MS: i64 = 7 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer {
    pub id: String,
    pub workspace: String,
    pub seen: i64,
    pub task: Option<String>,
    pub open: bool,
    pub outside: bool,
}

fn number(value: &Value, key: &str) -> i64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.0) as i64
}

fn peer(value: &Value) -> Peer {
    let task = text(value, "task");
    Peer {
        id: text(value, "id").to_string(),
        workspace: text(value, "workspace").to_string(),
        seen: number(value, "seen"),
        task: (!task.is_empty()).then(|| task.to_string()),
        open: value.get("open") != Some(&Value::Bool(false)),
        outside: value.get("outside") == Some(&Value::Bool(true)),
    }
}

fn badge(peer: &Peer) -> Value {
    let mut fields = vec![
        ("id", string(&peer.id)),
        ("workspace", string(&peer.workspace)),
        ("seen", Value::Number(peer.seen as f64)),
        ("open", Value::Bool(peer.open)),
    ];
    if let Some(task) = &peer.task {
        fields.push(("task", string(task)));
    }
    if peer.outside {
        fields.push(("outside", Value::Bool(true)));
    }
    object(fields)
}

fn inside(root: &str, workspace: &str) -> bool {
    root == workspace || root.starts_with(&format!("{}/", workspace.trim_end_matches('/')))
}

impl Mail<'_> {
    pub(super) fn live(&self) -> String {
        format!("{}/agents/live", self.home)
    }

    fn badge_path(&self, id: &str) -> String {
        format!("{}/{id}.json", self.live())
    }

    fn write_badge(&self, peer: &Peer) -> Result<(), String> {
        let path = self.badge_path(checked(&peer.id)?);
        self.files.write(&path, &badge(peer).to_json())
    }

    pub fn badge(&self, id: &str) -> Option<Peer> {
        if !valid(id) {
            return None;
        }
        let read = self.files.read(&self.badge_path(id)).ok()?;
        json::parse(&read).ok().map(|value| peer(&value))
    }

    pub fn present(
        &self,
        id: &str,
        workspace: &str,
        now: i64,
        task: Option<&str>,
    ) -> Result<(), String> {
        self.write_badge(&Peer {
            id: id.to_string(),
            workspace: workspace.to_string(),
            seen: now,
            task: task.map(str::to_string),
            open: true,
            outside: false,
        })
    }

    pub fn close(&self, id: &str, now: i64) {
        let Some(mut peer) = self.badge(id) else {
            return;
        };
        peer.open = false;
        peer.seen = now;
        if peer.outside {
            let _ = self.files.remove(&self.badge_path(id));
        } else {
            let _ = self.write_badge(&peer);
        }
    }

    pub fn forget(&self, id: &str) {
        if self.badge(id).is_some() {
            let _ = self.files.remove(&self.badge_path(id));
        }
    }

    pub fn enrol(&self, name: &str, now: i64) -> Result<(), String> {
        if self.badge(name).is_some_and(|peer| !peer.outside) {
            return Err(format!(
                "`{name}` is a session of this program; choose another name to send from"
            ));
        }
        self.write_badge(&Peer {
            id: name.to_string(),
            workspace: String::new(),
            seen: now,
            task: None,
            open: true,
            outside: true,
        })
    }

    pub fn everyone(&self, now: i64) -> Vec<Peer> {
        let mut peers = Vec::new();
        for path in self.json_files(&self.live()) {
            let read = self.files.read(&path).ok();
            let Some(value) = read.and_then(|text| json::parse(&text).ok()) else {
                continue;
            };
            let peer = peer(&value);
            if now - peer.seen > STALE_MS {
                let _ = self.files.remove(&path);
            } else if valid(&peer.id) {
                peers.push(peer);
            }
        }
        peers.sort_by_key(|peer| std::cmp::Reverse(peer.seen));
        peers
    }

    pub fn peers(&self, me: &str, now: i64) -> Vec<Peer> {
        let open = self.everyone(now).into_iter();
        open.filter(|peer| peer.open && peer.id != me).collect()
    }

    pub fn open(&self, id: &str) -> bool {
        self.badge(id).is_some_and(|peer| peer.open)
    }

    pub fn owner(&self, root: &str, task: &str, now: i64) -> Option<Peer> {
        let sessions = self.everyone(now).into_iter();
        let mut owners = sessions.filter(|peer| !peer.outside && inside(root, &peer.workspace));
        owners.find(|peer| peer.task.as_deref() == Some(task))
    }

    pub fn unread(&self, workspace: &str, now: i64) -> Vec<Peer> {
        let closed = self.everyone(now).into_iter();
        let here = closed.filter(|peer| !peer.open && !peer.outside && peer.workspace == workspace);
        here.filter(|peer| self.waiting(&peer.id)).collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::mail::Mail;
    use testkit::Memory;

    fn mail(files: &Memory) -> Mail<'_> {
        Mail {
            files,
            home: "/home",
        }
    }

    #[test]
    fn a_closed_session_keeps_its_badge_and_leaves_the_list_of_open_ones() {
        let files = Memory::default();
        let mail = mail(&files);
        mail.present("100-aaaaaa", "/work", 10, Some("SIS-1"))
            .unwrap();
        mail.close("100-aaaaaa", 20);
        assert!(mail.peers("200-bbbbbb", 30).is_empty());
        let kept = mail.badge("100-aaaaaa").unwrap();
        assert!(!kept.open && kept.seen == 20 && kept.task.as_deref() == Some("SIS-1"));
    }

    #[test]
    fn a_worktree_is_owned_by_the_newest_session_of_its_task_and_workspace() {
        let files = Memory::default();
        let mail = mail(&files);
        mail.present("100-aaaaaa", "/work", 10, Some("SIS-1"))
            .unwrap();
        mail.present("200-bbbbbb", "/work/repo", 20, Some("SIS-1"))
            .unwrap();
        mail.present("300-cccccc", "/elsewhere", 30, Some("SIS-1"))
            .unwrap();
        mail.close("200-bbbbbb", 25);
        let owner = mail.owner("/work/repo", "SIS-1", 40).unwrap();
        assert_eq!(owner.id, "200-bbbbbb");
        assert!(mail.owner("/work/repo", "SIS-2", 40).is_none());
        assert!(mail.owner("/workshop", "SIS-1", 40).is_none());
    }

    #[test]
    fn an_outside_agent_is_listed_as_open_and_cannot_take_a_session_name() {
        let files = Memory::default();
        let mail = mail(&files);
        mail.enrol("reviewer", 10).unwrap();
        let peers = mail.peers("100-aaaaaa", 20);
        assert!(peers.len() == 1 && peers[0].outside && peers[0].open);
        mail.present("100-aaaaaa", "/work", 10, None).unwrap();
        assert!(
            mail.enrol("100-aaaaaa", 20)
                .unwrap_err()
                .contains("another name")
        );
        mail.close("reviewer", 30);
        assert!(mail.badge("reviewer").is_none());
    }

    #[test]
    fn letters_waiting_for_closed_sessions_of_a_workspace_are_found() {
        let files = Memory::default();
        let mail = mail(&files);
        mail.present("100-aaaaaa", "/work", 10, None).unwrap();
        mail.present("200-bbbbbb", "/work", 10, None).unwrap();
        mail.close("100-aaaaaa", 20);
        mail.close("200-bbbbbb", 20);
        let letter = crate::mail::Letter {
            from: "reviewer".to_string(),
            text: "hi".to_string(),
            outside: true,
        };
        mail.send(&letter, "100-aaaaaa", "1-x").unwrap();
        let waiting: Vec<String> = mail.unread("/work", 30).into_iter().map(|p| p.id).collect();
        assert_eq!(waiting, vec!["100-aaaaaa"]);
        assert!(mail.unread("/other", 30).is_empty());
    }
}
