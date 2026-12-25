use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const TOOLS: [(&str, &str); 11] = [
    (
        "uname",
        "if [ \"$1\" = -m ]; then echo x86_64; else echo Linux; fi\n",
    ),
    ("docker", "exit 0\n"),
    (
        "id",
        "case \"$*\" in -u | '-u someone') echo 1001 ;; *) exit 1 ;; esac\n",
    ),
    (
        "sudo",
        "[ \"$1\" != -n ] || { shift; [ -e \"$ROOT/free\" ] || exit 1; }\nexec \"$@\"\n",
    ),
    ("flock", "echo locked >>\"$ROOT/log\"\n"),
    (
        "systemctl",
        "case \"$*\" in *thing-update*) echo \"$*\" >>\"$ROOT/asker\"; [ ! -e \"$ROOT/asker.no\" ] || exit 1 ;; *metadata-block*) echo \"$*\" >>\"$ROOT/guard\"; [ ! -e \"$ROOT/$1.no\" ] || exit 1; case \"$1\" in restart) echo sb-thing >\"$ROOT/thing-metadata-block\" ;; esac ;; restart*) echo \"restart $(sed -n 's/^# //p' \"$ROOT/bin/thing\")\" >>\"$ROOT/log\"; [ ! -e \"$ROOT/unstartable.$(sed -n 's/^# //p' \"$ROOT/bin/thing\")\" ] || exit 1 ;; esac\n",
    ),
    (
        "curl",
        "for each in \"$@\"; do case \"$each\" in https://*) url=$each ;; esac; done\n\
         case \"$*\" in\n\
         *url_effective*) echo \"https://x.invalid/tag/$(cat \"$ROOT/latest\")\" ;;\n\
         *https://*/install.sh) echo handed >>\"$ROOT/log\"; url=${url%/install.sh}; cat \"$ROOT/web/${url##*/}.sh\" ;;\n\
         *https://*) while [ \"$1\" != -o ]; do shift; done; cp \"$ROOT/web/${url##*/}\" \"$2\" ;;\n\
         *http://*) runs=$(sed -n 's/^# //p' \"$ROOT/bin/thing\"); [ ! -e \"$ROOT/dead.$runs\" ] || exit 7 ;;\n\
         esac\n",
    ),
    ("sha256sum", "echo \"$(cksum <\"$1\" | tr ' ' '-')  $1\"\n"),
    (
        "sleep",
        "echo \"sleep $1\" >>\"$ROOT/log\"\n[ ! -e \"$ROOT/meanwhile\" ] || . \"$ROOT/meanwhile\"\n",
    ),
    ("runuser", "exit 9\n"),
    ("chown", "echo \"$*\" >>\"$ROOT/owner\"\n"),
];

pub const KNOWS: &str =
    "[ \"$*\" = 'daemon busy' ] || exit 1\necho asked >>\"$ROOT/log\"\ncat \"$ROOT/busy\"\n";

pub const SAYS: &str = "case \"$*\" in 'daemon update waiting') echo waiting >>\"$ROOT/log\"; cat \"$ROOT/busy\" ;;\n\
     'daemon update '*) echo \"$3\" >>\"$ROOT/log\"; cat \"$ROOT/$3\" 2>/dev/null || echo ok ;; *) exit 1 ;; esac\n";

pub struct Server {
    pub root: PathBuf,
}

impl Server {
    pub fn open(name: &str, installed: &str) -> Server {
        let root = std::env::temp_dir().join(format!("update-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for folder in ["stub", "bin", "web", "units", "run"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        let it = Server { root };
        for (tool, body) in TOOLS {
            it.program(&format!("stub/{tool}"), body);
        }
        it.program("bin/thing", installed);
        it.write("units/thing.service", "User=someone\n");
        it.write("busy", "0\n");
        it.write("own", "v0.2.0");
        it.release("v0.2.0");
        it
    }

    pub fn write(&self, name: &str, text: &str) {
        std::fs::write(self.root.join(name), text).unwrap();
    }

    pub fn program(&self, name: &str, body: &str) {
        self.write(name, &format!("#!/bin/sh\n{body}"));
        self.ran(Command::new("chmod").arg("+x").arg(self.root.join(name)));
    }

    pub fn ran(&self, command: &mut Command) -> String {
        let done = command.output().unwrap();
        assert!(done.status.success(), "{command:?}: {done:?}");
        String::from_utf8(done.stdout).unwrap()
    }

    pub fn release(&self, version: &str) {
        let built = format!("thing-{version}-x86_64-unknown-linux-musl");
        std::fs::create_dir_all(self.root.join("web").join(&built)).unwrap();
        let program = format!("web/{built}/thing");
        self.program(&program, &format!("# {version}\n{KNOWS}"));
        let line = format!(
            "cd web && tar -czf {built}.tar.gz {built} && cksum <{built}.tar.gz | tr ' ' '-' >{built}.tar.gz.sha256"
        );
        let mut shell = Command::new("sh");
        self.ran(shell.args(["-c", &line]).current_dir(&self.root));
        self.write(&format!("web/{version}.sh"), &self.script(version));
        self.write("latest", version);
    }

    pub fn update(&self, words: &[&str], variables: &[(&str, &str)]) -> (String, Vec<String>) {
        let done = self.tried(words, variables);
        assert!(done.status.success(), "{done:?}");
        let log = std::fs::read_to_string(self.root.join("log")).unwrap_or_default();
        let _ = std::fs::remove_file(self.root.join("log"));
        let log = log.lines().map(str::to_string).collect();
        (String::from_utf8(done.stdout).unwrap(), log)
    }

    pub fn tried(&self, words: &[&str], variables: &[(&str, &str)]) -> Output {
        self.asked("update", words, variables)
    }

    pub fn script(&self, version: &str) -> String {
        let root = self.root.to_string_lossy();
        let script = std::fs::read_to_string(rules::root().join("scripts/install.sh")).unwrap();
        script
            .replace("@version@", version)
            .replace("@name@", "thing")
            .replace("@repository@", "someone/thing")
            .replace("/etc/systemd/system", &format!("{root}/units"))
            .replace("/run/systemd/system", &format!("{root}/run"))
            .replace("/run/$name-", &format!("{root}/$name-"))
            .replace("/var/lib/$name-", &format!("{root}/$name-"))
            .replace("/usr/local/bin", &format!("{root}/bin"))
    }

    pub fn asked(&self, verb: &str, words: &[&str], variables: &[(&str, &str)]) -> Output {
        let root = self.root.to_string_lossy();
        let own = std::fs::read_to_string(self.root.join("own")).unwrap();
        self.write("install.sh", &self.script(&own));
        let path = std::env::var("PATH").unwrap_or_default();
        let mut command = Command::new("sh");
        for name in [
            "VERSION",
            "UPDATE_NEWER",
            "UPDATE_WAIT",
            "UPDATE_PAUSE",
            "UPDATE_HANDED",
        ] {
            command.env_remove(name);
        }
        command
            .arg(self.root.join("install.sh"))
            .arg(verb)
            .args(words)
            .env("PATH", format!("{root}/stub:{path}"))
            .env("HOME", &*root)
            .env("ROOT", &*root)
            .env("INSTALL_FROM", "https://x.invalid")
            .envs(variables.iter().copied())
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
