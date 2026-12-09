use crate::hub::huggingface::{self, File, Wanted, authorization, whoami};
use crate::hub::locals::{
    item_json, item_of, label_of, locals_of, plain_part, removed, repo_of, tier_of,
};
use crate::jv::Jv;
use crate::obj;
use crate::support::oauth::component;
use crate::support::{int, number, pair};
use crate::wires::chat;
use crate::wires::{Hooks, Wire, classify_with, encode_with, frame_with};
use encoding::sha256::sha256_hex;
use json::Value;
use sdk::ports::{Archive, Download, Install, Item, Launch, Ready, Step};
use sdk::price::Prices;
use sdk::{
    Access, Call, Capabilities, Config, Ctx, EncodeInput, Event, Form, Frame, Framing, Info, Kind,
    Local, LocalModels, Model, Page, Pricing, Provider, Refusal, Refused, Request, Routing,
    Session, Setting, Settings, State, TokenAnswer, Tokens, Turn,
};
use std::collections::BTreeSet;

pub const ID: &str = "mlx-local";
const RUNTIME: &str = "mlx-vlm";
const PROGRAM: &str = "bin/mlx_vlm.server";
const MARK: &str = "config.json";
const NEEDS_SIGN_IN: &str = "sign in to Hugging Face again";

const fn setting(key: &'static str, default: &'static str, description: &'static str) -> Setting {
    Setting {
        key,
        default,
        description,
    }
}

const SETTINGS: [Setting; 16] = [
    setting("hub", "https://huggingface.co", "The model hub"),
    setting(
        "client_id",
        "26be6b09-91c5-47da-9861-d2d2bb7a7e36",
        "The OAuth client id",
    ),
    setting(
        "runtime",
        "mlx-vlm==0.8.1",
        "The Python package that serves the models",
    ),
    setting(
        "runtime_before",
        "2026-11-29",
        "Its dependencies are the ones published up to this date",
    ),
    setting("python", "3.12", "The Python version the runtime uses"),
    setting("context", "65536", "The context window in tokens"),
    setting("temperature", "0.6", "The sampling temperature"),
    setting("top_p", "0.95", "The nucleus sampling threshold"),
    setting(
        "prefix_cache",
        "on",
        "on or off: keep what the model already read in memory, so the next message reads only what is new",
    ),
    setting(
        "prefix_cache_entries",
        "4",
        "How many conversations the prefix cache keeps at once",
    ),
    setting(
        "prefix_cache_disk",
        "on",
        "on or off: also keep it on disk, in a folder only this user reads, so it outlives the model's time in memory",
    ),
    setting(
        "prefix_cache_disk_gb",
        "10",
        "The most that each model may keep on disk, in GB",
    ),
    setting(
        "cools",
        "on",
        "on or off: let an unused model leave the memory early when this computer runs short of it",
    ),
    setting(
        "server_args",
        "",
        "More mlx_vlm.server arguments, separated by spaces",
    ),
    setting(
        "idle_minutes",
        "15",
        "Minutes a model stays loaded with no turn",
    ),
    setting(
        "ready_seconds",
        "600",
        "Seconds the server may take to start",
    ),
];

pub struct Mlx;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub repo: String,
    pub folder: String,
    pub files: Vec<File>,
}

fn kept(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        ".safetensors",
        ".json",
        ".jinja",
        ".txt",
        ".model",
        ".tiktoken",
    ]
    .iter()
    .any(|end| lower.ends_with(end))
}

fn weights(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".safetensors")
}

fn listed(ctx: &Ctx) -> Result<Vec<Item>, String> {
    Ok(ctx
        .install
        .list()?
        .into_iter()
        .filter(|item| item.name != RUNTIME && item.state != "absent")
        .collect())
}

fn bytes_of(item: &Item) -> Option<u64> {
    let known: u64 = item
        .files
        .iter()
        .filter(|file| weights(&file.path))
        .map(|file| file.bytes)
        .sum();
    (known > 0).then_some(known)
}

fn apply_effort(body: &mut Value, effort: &str) {
    match effort {
        "" => {}
        "none" | "off" | "minimal" => body.set("enable_thinking", Value::Bool(false)),
        other => {
            body.set("enable_thinking", Value::Bool(true));
            let level = if matches!(other, "low" | "medium") {
                other
            } else {
                "high"
            };
            body.set("reasoning_effort", Value::String(level.to_string()));
        }
    }
}

fn bare_name(model: &str) -> &str {
    model.rsplit(':').next().unwrap_or(model)
}

fn model_path(ctx: &Ctx, items: &[Item], name: &str) -> Result<String, Refusal> {
    let Some(item) = items.iter().find(|each| each.name == name) else {
        return Err(
            format!("{name} is not downloaded: sign in to MLX again with this model").into(),
        );
    };
    match item.state.as_str() {
        "installing" => Err(Refusal::new(
            Kind::Overloaded,
            format!("{} is still downloading", label_of(item)),
        )),
        "installed" => Ok(format!("{}/{name}", ctx.install.folder())),
        _ => Err(label_of(item).into()),
    }
}

fn runtime_path(ctx: &Ctx, items: &[Item]) -> Result<String, Refusal> {
    let item = items.iter().find(|each| each.name == RUNTIME);
    match item.map(|each| each.state.as_str()) {
        Some("installing") => Err(Refusal::new(
            Kind::Overloaded,
            format!("{RUNTIME} is still being installed"),
        )),
        Some("failed") => Err(format!(
            "{RUNTIME}: {}",
            item.and_then(|each| each.reason.as_deref())
                .unwrap_or("failed")
        )
        .into()),
        Some("installed") => Ok(format!("{}/{RUNTIME}/{PROGRAM}", ctx.install.folder())),
        _ => Err(format!("{RUNTIME} is not installed: sign in to MLX again").into()),
    }
}

pub fn server_args(settings: &Settings) -> Vec<String> {
    let mut args: Vec<String> = ["--host", "127.0.0.1", "--port", "{port}"]
        .iter()
        .map(|each| (*each).to_string())
        .collect();
    args.extend(settings.words("server_args"));
    args
}

fn off(value: &str) -> bool {
    value.trim() == "off"
}

pub fn server_env(settings: &Settings, disk: Option<&str>) -> Vec<(String, String)> {
    let mut env = vec![
        pair("HF_HUB_OFFLINE", "1"),
        pair("TRANSFORMERS_OFFLINE", "1"),
    ];
    if off(settings.get("prefix_cache")) {
        return env;
    }
    let entries = int(settings.get("prefix_cache_entries")).filter(|given| *given > 0);
    env.push(pair("APC_ENABLED", "1"));
    env.push(pair(
        "APC_DISK_ENABLED",
        if disk.is_some() { "1" } else { "0" },
    ));
    env.push(pair(
        "APC_CHECKPOINT_ENTRIES",
        &entries.unwrap_or(4).to_string(),
    ));
    if let Some(path) = disk {
        let most = number(settings.get("prefix_cache_disk_gb")).filter(|given| *given > 0.0);
        env.push(pair("APC_DISK_PATH", path));
        env.push(pair("APC_DISK_MAX_GB", &most.unwrap_or(10.0).to_string()));
    }
    env
}

pub struct Served {
    pub base: String,
    pub path: String,
}

pub fn served(ctx: &Ctx, model: &str) -> Result<Served, Refusal> {
    let name = bare_name(model);
    let items = ctx.install.list()?;
    let path = model_path(ctx, &items, name)?;
    let command = runtime_path(ctx, &items)?;
    let own = ctx
        .install
        .private(name)
        .ok()
        .map(|given| given.trim().to_string())
        .filter(|given| !given.is_empty());
    let disk = own
        .as_deref()
        .filter(|_| !off(ctx.settings.get("prefix_cache_disk")));
    let idle = int(ctx.settings.get("idle_minutes")).filter(|minutes| *minutes > 0);
    let started = ctx.process.start(&Launch {
        key: name.to_string(),
        command,
        args: server_args(ctx.settings),
        env: server_env(ctx.settings, disk),
        cools_under_pressure: own.is_some() && !off(ctx.settings.get("cools")),
        port: true,
        ready: Some(Ready {
            http: "/health".to_string(),
            seconds: int(ctx.settings.get("ready_seconds"))
                .filter(|given| *given > 0)
                .map_or(600, |given| given as u64),
        }),
        idle_seconds: idle.map(|minutes| minutes as u64 * 60),
    })?;
    match started.port {
        Some(port) => Ok(Served {
            base: format!("http://127.0.0.1:{port}/v1"),
            path,
        }),
        None => Err(Refusal::new(
            Kind::Overloaded,
            format!("{name} is still loading"),
        )),
    }
}

struct MlxHooks<'a, 'b> {
    ctx: &'a Ctx<'b>,
    path: String,
}

impl Hooks for MlxHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::Chat
    }

    fn path(&self, _config: &Config, _model: Option<&Model>, _body: &Value) -> String {
        "/chat/completions".to_string()
    }

    fn headers(&self, _config: &Config) -> Vec<(String, String)> {
        vec![pair("accept", "text/event-stream")]
    }

    fn shape(
        &self,
        _model: Option<&Model>,
        body: &mut Value,
        effort: &str,
        _turn: &Turn,
    ) -> Result<(), String> {
        for key in ["temperature", "top_p"] {
            let given = number(self.ctx.settings.get(key));
            if body.at(key) == &Value::Null
                && let Some(given) = given
            {
                body.set(key, Value::Number(given));
            }
        }
        apply_effort(body, effort);
        body.set("model", Value::String(self.path.clone()));
        Ok(())
    }
}

fn folder_of(name: &str) -> &str {
    name.rfind('/').map_or("", |at| &name[..at])
}

pub fn chosen(files: &[File], want: &Wanted) -> Result<Found, String> {
    let has = |name: &str| files.iter().any(|file| file.name == name);
    let folders: BTreeSet<&str> = files
        .iter()
        .map(|file| folder_of(&file.name))
        .filter(|folder| {
            let mark = if folder.is_empty() {
                MARK.to_string()
            } else {
                format!("{folder}/{MARK}")
            };
            has(&mark)
                && files
                    .iter()
                    .any(|file| folder_of(&file.name) == *folder && weights(&file.name))
        })
        .collect();
    if folders.is_empty() {
        return Err(format!(
            "{} has no MLX model (a {MARK} next to its .safetensors)",
            want.repo
        ));
    }
    let asked = want.quant.as_deref().map(str::to_lowercase);
    let matching: Vec<&str> = folders
        .iter()
        .copied()
        .filter(|folder| {
            asked
                .as_deref()
                .is_none_or(|end| folder.to_lowercase().ends_with(end))
        })
        .collect();
    let [folder] = matching[..] else {
        let all: Vec<&str> = folders.iter().copied().collect();
        return Err(format!(
            "{} has {}: write {}:NAME, with the end of one of these names",
            want.repo,
            all.join(", "),
            want.repo
        ));
    };
    let inside = |name: &str| {
        if folder.is_empty() {
            !name.contains('/')
        } else {
            name.strip_prefix(folder)
                .is_some_and(|rest| rest.starts_with('/'))
        }
    };
    Ok(Found {
        repo: want.repo.clone(),
        folder: folder.to_string(),
        files: files
            .iter()
            .filter(|file| inside(&file.name) && kept(&file.name))
            .cloned()
            .collect(),
    })
}

pub fn install_name(found: &Found) -> String {
    found
        .repo
        .split('/')
        .chain(Some(found.folder.as_str()).filter(|folder| !folder.is_empty()))
        .map(plain_part)
        .collect::<Vec<_>>()
        .join("--")
}

fn resolved(ctx: &Ctx, repo: &str, name: &str) -> String {
    let path: Vec<String> = name.split('/').map(component).collect();
    format!(
        "{}/{repo}/resolve/main/{}",
        ctx.settings.get("hub"),
        path.join("/")
    )
}

fn checksum(ctx: &Ctx, token: &str, found: &Found, file: &File) -> Result<String, String> {
    if let Some(known) = &file.sha256 {
        return Ok(known.clone());
    }
    let reached = ctx.http.get(
        &resolved(ctx, &found.repo, &file.name),
        &authorization(token),
    )?;
    match reached.status {
        401 | 403 => Err(format!(
            "{} is gated: accept its terms on Hugging Face first",
            found.repo
        )),
        200 => Ok(sha256_hex(reached.body.as_bytes())),
        other => Err(format!(
            "Hugging Face answered HTTP {other} for {}",
            file.name
        )),
    }
}

pub fn model_steps(ctx: &Ctx, token: &str, found: &Found) -> Result<Vec<Step>, String> {
    let skip = if found.folder.is_empty() {
        0
    } else {
        found.folder.len() + 1
    };
    found
        .files
        .iter()
        .map(|file| {
            Ok(Step::Download(Download {
                url: resolved(ctx, &found.repo, &file.name),
                sha256: checksum(ctx, token, found, file)?,
                archive: Archive::None,
                to: Some(file.name[skip..].to_string()),
                headers: authorization(token),
                bytes: file.size,
            }))
        })
        .collect()
}

pub fn runtime_steps(settings: &Settings) -> Vec<Step> {
    let before = settings.get("runtime_before").trim();
    let run = |args: Vec<String>| Step::Run {
        command: "uv".to_string(),
        args,
    };
    let text = |each: &str| each.to_string();
    let mut install = vec![
        text("pip"),
        text("install"),
        text("--python"),
        text("{dir}/bin/python"),
    ];
    if !before.is_empty() {
        install.extend([text("--exclude-newer"), text(before)]);
    }
    install.push(text(settings.get("runtime")));
    vec![
        run(vec![
            text("venv"),
            text("--relocatable"),
            text("--allow-existing"),
            text("--python"),
            text(settings.get("python")),
            text("{dir}"),
        ]),
        run(install),
    ]
}

fn runtime(ctx: &Ctx) -> Result<(), String> {
    let known = ctx
        .install
        .list()?
        .iter()
        .any(|item| item.name == RUNTIME && item.state == "installed");
    if known {
        return Ok(());
    }
    if ctx.process.which("uv").is_none() {
        return Err(
            "MLX needs uv to install its Python runtime: https://docs.astral.sh/uv".to_string(),
        );
    }
    ctx.install.run(&Install {
        name: RUNTIME.to_string(),
        program: PROGRAM.to_string(),
        steps: runtime_steps(ctx.settings),
        wait_ms: 0,
    })?;
    Ok(())
}

fn fetched(ctx: &Ctx, token: &str, found: &Found) -> Result<(), String> {
    let steps = model_steps(ctx, token, found)?;
    runtime(ctx)?;
    ctx.install.run(&Install {
        name: install_name(found),
        program: MARK.to_string(),
        steps,
        wait_ms: 0,
    })?;
    Ok(())
}

fn rows(value: &Value) -> Vec<Item> {
    value.list("data").iter().filter_map(item_of).collect()
}

impl Provider for Mlx {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "MLX",
            label: "MLX",
            access: Access::Code,
            rank: 96,
            window: 65_536,
            framing: Framing::Sse,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        &SETTINGS
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        if config.access_token().is_empty() {
            return Err(NEEDS_SIGN_IN.to_string());
        }
        Ok(())
    }

    fn base(&self, _ctx: &Ctx, _config: &Config) -> String {
        String::new()
    }

    fn headers(&self, _ctx: &Ctx, _config: &Config) -> Vec<(String, String)> {
        vec![pair("accept", "text/event-stream")]
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        let own = served(ctx, &input.turn.model)?;
        let routed = EncodeInput {
            turn: input.turn,
            model: input.model,
            config: input.config,
            base: &own.base,
        };
        let hooks = MlxHooks {
            ctx,
            path: own.path,
        };
        Ok(encode_with(&hooks, &routed, ctx.random)?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        classify_with(chat::classify, refused)
    }

    fn catalog(&self, _ctx: &Ctx, _config: &Config, _after: &str) -> Option<Call> {
        None
    }

    fn page(&self, ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        let mut all = rows(value);
        all.sort_by_key(|item| item.state != "installed");
        let window = int(ctx.settings.get("context")).filter(|given| *given != 0);
        let models = all
            .iter()
            .map(|item| {
                let mut model = Model::new(ID, &item.name, &label_of(item));
                model.window = window.map(|given| given as u64);
                model.capabilities = Some(Capabilities {
                    reasoning: true,
                    bytes: bytes_of(item),
                    complete: item.state == "installed",
                    ..Capabilities::default()
                });
                model
            })
            .collect();
        Ok(Page { models, next: None })
    }

    fn sign_in(&self, _ctx: &Ctx) -> Result<Config, String> {
        Err("say which Hugging Face model to run, as owner/repo".to_string())
    }

    fn routing(&self) -> Routing {
        Routing {
            owns: Vec::new(),
            serves_all: true,
            aliases: Vec::new(),
            tier_models: Vec::new(),
        }
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: Prices::default(),
            prefixes: Vec::new(),
            date: "",
            later_discount: None,
            search_price: None,
        }
    }

    fn session(&self) -> Option<&dyn Session> {
        Some(self)
    }

    fn local_models(&self) -> Option<&dyn LocalModels> {
        Some(self)
    }
}

impl Session for Mlx {
    fn refresh(&self, ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        huggingface::refresh(ctx, previous)
    }

    fn tokens(&self, _ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        huggingface::tokens(answer)
    }
}

impl LocalModels for Mlx {
    fn listed(&self, ctx: &Ctx) -> Option<Result<Value, String>> {
        Some(listed(ctx).map(|items| {
            obj! { "data" => items.iter().map(item_json).collect::<Vec<_>>() }
        }))
    }

    fn tier_model(&self, weight: &str, models: &[Model]) -> Option<String> {
        tier_of(weight, models)
    }

    fn locals(&self, ctx: &Ctx) -> Result<Vec<Local>, String> {
        Ok(locals_of(ctx, &listed(ctx)?))
    }

    fn remove_local(&self, ctx: &Ctx, key: &str) -> Result<(), String> {
        removed(ctx, &listed(ctx)?, key)
    }

    fn warm(&self, ctx: &Ctx, model: &str) -> Result<(), String> {
        let own = served(ctx, model).map_err(|refusal| refusal.message)?;
        let body = obj! {
            "model" => own.path.as_str(),
            "messages" => vec![obj! { "role" => "user", "content" => "." }],
            "max_tokens" => 1,
            "enable_thinking" => false,
        };
        let reached = ctx.http.post(
            &format!("{}/chat/completions", own.base),
            &[pair("content-type", "application/json")],
            &body.to_json(),
        )?;
        if reached.status != 200 {
            return Err(format!("the model server answered HTTP {}", reached.status));
        }
        Ok(())
    }

    fn resume_local(&self, ctx: &Ctx, key: &str, config: &Config) -> Result<(), String> {
        let token = config.access_token();
        if token.is_empty() {
            return Err(NEEDS_SIGN_IN.to_string());
        }
        let want = repo_of(key)?;
        let found = chosen(&huggingface::files(ctx, token, &want.repo)?, &want)?;
        if install_name(&found) != key {
            return Err(format!("{} no longer has {key}", want.repo));
        }
        fetched(ctx, token, &found)
    }

    fn sign_in_with(&self, ctx: &Ctx, fields: &[(String, String)]) -> Result<Config, String> {
        if ctx.platform.os != "macos" || ctx.platform.arch != "aarch64" {
            return Err("MLX runs only on a Mac with Apple silicon".to_string());
        }
        let asked = fields
            .iter()
            .find(|(name, _)| name == "model")
            .map_or("", |(_, value)| value.as_str());
        let want = huggingface::wanted(asked)?;
        let mut auth = huggingface::signed_in(ctx)?;
        let who = whoami(ctx, &auth.access_token)?;
        let found = chosen(
            &huggingface::files(ctx, &auth.access_token, &want.repo)?,
            &want,
        )?;
        fetched(ctx, &auth.access_token, &found)?;
        auth.account_id = who.clone();
        auth.email = Some(who);
        Ok(Config {
            auth: Some(auth),
            ..Config::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Found, ID, Mlx, chosen, install_name, label_of, runtime_steps, server_args, server_env,
    };
    use crate::hub::huggingface::{File, Wanted};
    use crate::hub::locals::{local_of, repo_of};
    use crate::jv::Jv;
    use crate::support::host::{Env, FakeHost, encode, turn_of};
    use encoding::sha256::sha256_hex;
    use json::Value;
    use sdk::ports::{Alive, Item, Step, Stored};
    use sdk::{Config, Kind, LocalModels, Platform, Provider, Run, Tokens};

    const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn file(name: &str) -> File {
        File {
            name: name.to_string(),
            size: Some(1),
            sha256: Some(SHA.to_string()),
        }
    }

    fn want(repo: &str, quant: Option<&str>) -> Wanted {
        Wanted {
            repo: repo.to_string(),
            quant: quant.map(str::to_string),
        }
    }

    fn item(name: &str, state: &str) -> Item {
        Item {
            name: name.to_string(),
            state: state.to_string(),
            reason: None,
            received: 0,
            total: None,
            files: Vec::new(),
        }
    }

    fn partial(name: &str, state: &str, received: u64, total: u64) -> Item {
        Item {
            received,
            total: Some(total),
            ..item(name, state)
        }
    }

    fn weighed(name: &str, bytes: u64) -> Item {
        Item {
            files: vec![Stored {
                path: "a.safetensors".to_string(),
                bytes,
            }],
            ..item(name, "installed")
        }
    }

    fn mac_with(host: FakeHost, os: &str, arch: &str) -> Env {
        let mut env = Env::new(Mlx.settings(), host);
        env.platform = Platform {
            os: os.to_string(),
            arch: arch.to_string(),
        };
        env
    }

    fn mac(host: FakeHost) -> Env {
        mac_with(host, "macos", "aarch64")
    }

    const TWO: &str = r#"{"siblings":[{"rfilename":"README.md","size":10},{"rfilename":"M-12GB/config.json","size":10},{"rfilename":"M-12GB/run.py","size":10},{"rfilename":"M-12GB/model.safetensors","size":9,"lfs":{"size":9,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},{"rfilename":"M-16GB/config.json","size":10},{"rfilename":"M-16GB/run.py","size":10},{"rfilename":"M-16GB/model.safetensors","size":9,"lfs":{"size":9,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}}]}"#;

    fn signing(more: &[(u16, &str)]) -> FakeHost {
        let code = r#"{"device_code":"dc","user_code":"AB","verification_uri_complete":"https://huggingface.co/device?user_code=AB","interval":5,"expires_in":900}"#;
        let granted =
            r#"{"access_token":"at","refresh_token":"rt","expires_in":3600,"token_type":"bearer"}"#;
        let mut host = FakeHost::default()
            .reply(200, code)
            .reply(200, granted)
            .reply(200, r#"{"name":"ana"}"#);
        for (status, body) in more {
            host = host.reply(*status, body);
        }
        host
    }

    fn fields(model: &str) -> Vec<(String, String)> {
        vec![("model".to_string(), model.to_string())]
    }

    fn download_of(step: &Step) -> &sdk::ports::Download {
        match step {
            Step::Download(each) => each,
            Step::Run { .. } => panic!("expected a download"),
        }
    }

    #[test]
    fn the_checksum_is_the_one_everybody_computes() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_repo_with_more_than_one_model_asks_which_one_and_takes_it_by_the_end_of_its_name() {
        let files: Vec<File> = [
            "A-12GB/config.json",
            "A-12GB/m.safetensors",
            "A-16GB/config.json",
            "A-16GB/m.safetensors",
            "A-16GB/x/tokenizer.model",
            "A-16GB/evil.py",
            "README.md",
        ]
        .iter()
        .map(|name| file(name))
        .collect();
        let found = chosen(&files, &want("o/A", Some("16gb"))).unwrap_or_else(|e| panic!("{e}"));
        let names: Vec<&str> = found.files.iter().map(|each| each.name.as_str()).collect();
        assert_eq!(found.folder, "A-16GB");
        assert_eq!(
            names,
            [
                "A-16GB/config.json",
                "A-16GB/m.safetensors",
                "A-16GB/x/tokenizer.model"
            ]
        );
        assert_eq!(install_name(&found), "o--A--A-16GB");
        let both = chosen(&files, &want("o/A", None));
        assert!(both.err().is_some_and(|e| e.contains("A-12GB, A-16GB")));
        assert!(chosen(&[file("m.gguf")], &want("o/A", None)).is_err());
        let root = chosen(
            &[file("config.json"), file("m.safetensors")],
            &want("o/B", None),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            (install_name(&root), root.files.len()),
            ("o--B".to_string(), 2)
        );
        let _ = Found { ..root };
    }

    #[test]
    fn signing_in_installs_the_runtime_with_uv_and_every_file_of_the_model_with_its_checksum() {
        let host = signing(&[(200, TWO), (200, r#"{"a":1}"#)]).which("uv", "/bin/uv");
        let env = mac(host);
        let config = Mlx
            .sign_in_with(&env.ctx(), &fields("orca/M:16GB"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.access_token(), "at");
        let runs = env.host.runs.borrow().clone();
        assert_eq!(runs[0].name, "mlx-vlm");
        assert_eq!(runs[0].program, "bin/mlx_vlm.server");
        let model = runs
            .iter()
            .find(|each| each.name == "orca--M--M-16GB")
            .unwrap_or_else(|| panic!("no model install"));
        assert_eq!(model.program, "config.json");
        let to: Vec<Option<String>> = model
            .steps
            .iter()
            .map(|s| download_of(s).to.clone())
            .collect();
        assert_eq!(
            to,
            [
                Some("config.json".to_string()),
                Some("model.safetensors".to_string())
            ]
        );
        assert_eq!(
            download_of(&model.steps[0]).sha256,
            sha256_hex(br#"{"a":1}"#)
        );
        assert_eq!(
            download_of(&model.steps[1]).url,
            "https://huggingface.co/orca/M/resolve/main/M-16GB/model.safetensors"
        );
        assert!(model.steps.iter().all(|step| {
            download_of(step).headers.first().map(|h| h.1.as_str()) == Some("Bearer at")
        }));
    }

    #[test]
    fn a_gated_model_says_to_accept_its_terms_and_another_machine_is_refused() {
        let env = mac(signing(&[(403, "{}")]));
        let error = Mlx.sign_in_with(&env.ctx(), &fields("orca/M"));
        assert!(error.err().is_some_and(|e| e.contains("accept its terms")));
        let linux = mac_with(signing(&[]), "linux", "x86_64");
        let error = Mlx.sign_in_with(&linux.ctx(), &fields("orca/M"));
        assert!(error.err().is_some_and(|e| e.contains("Apple silicon")));
        assert_eq!(linux.host.sent.borrow().len(), 0);
        let no_uv = mac(signing(&[(200, TWO), (200, "{}")]));
        let error = Mlx.sign_in_with(&no_uv.ctx(), &fields("orca/M:12GB"));
        assert!(error.err().is_some_and(|e| e.contains("needs uv")));
    }

    #[test]
    fn the_runtime_is_pinned_and_the_server_only_listens_on_this_machine() {
        let env = mac(FakeHost::default());
        let steps = runtime_steps(env.ctx().settings);
        let Step::Run { args: venv, .. } = &steps[0] else {
            panic!("no venv step");
        };
        assert!(venv.contains(&"--relocatable".to_string()));
        let Step::Run { args: pip, .. } = &steps[1] else {
            panic!("no pip step");
        };
        assert_eq!(
            pip[pip.len() - 3..],
            ["--exclude-newer", "2026-11-29", "mlx-vlm==0.8.1"]
        );
        let settings = env
            .settings
            .clone()
            .with("server_args", "--max-kv-size 1000");
        assert_eq!(
            server_args(&settings),
            [
                "--host",
                "127.0.0.1",
                "--port",
                "{port}",
                "--max-kv-size",
                "1000"
            ]
        );
    }

    fn get<'a>(env: &'a [(String, String)], key: &str) -> Option<&'a str> {
        env.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    #[test]
    fn the_prefix_cache_stays_in_memory_goes_to_disk_only_into_the_folder_given_and_can_be_turned_off()
     {
        let base = Env::new(Mlx.settings(), FakeHost::default()).settings;
        let memory = server_env(&base, None);
        assert_eq!(get(&memory, "APC_ENABLED"), Some("1"));
        assert_eq!(get(&memory, "APC_DISK_ENABLED"), Some("0"));
        assert_eq!(get(&memory, "APC_CHECKPOINT_ENTRIES"), Some("4"));
        assert_eq!(get(&memory, "HF_HUB_OFFLINE"), Some("1"));
        let odd = base.clone().with("prefix_cache_entries", "x");
        assert_eq!(
            get(&server_env(&odd, None), "APC_CHECKPOINT_ENTRIES"),
            Some("4")
        );
        let disk = server_env(&base, Some("/kept/m"));
        assert_eq!(get(&disk, "APC_DISK_ENABLED"), Some("1"));
        assert_eq!(get(&disk, "APC_DISK_PATH"), Some("/kept/m"));
        assert_eq!(get(&disk, "APC_DISK_MAX_GB"), Some("10"));
        let off = base.with("prefix_cache", "off");
        assert_eq!(
            server_env(&off, Some("/kept/m")),
            [
                ("HF_HUB_OFFLINE".to_string(), "1".to_string()),
                ("TRANSFORMERS_OFFLINE".to_string(), "1".to_string())
            ]
        );
    }

    fn models_of(env: &Env, items: &[Item]) -> Vec<sdk::Model> {
        let data: Vec<Value> = items.iter().map(crate::hub::locals::item_json).collect();
        let listed = Value::Object(vec![("data".to_string(), Value::Array(data))]);
        Mlx.page(&env.ctx(), &Config::default(), &listed)
            .map(|page| page.models)
            .unwrap_or_default()
    }

    #[test]
    fn the_catalog_hides_the_runtime_shows_progress_and_gives_the_heavy_and_light_models() {
        let env = mac(FakeHost::default().installed(vec![
            item("mlx-vlm", "installed"),
            partial("o--A", "installing", 1, 4),
        ]));
        let listed = Mlx
            .listed(&env.ctx())
            .unwrap_or_else(|| panic!("no list"))
            .unwrap_or(Value::Null);
        let names: Vec<&str> = listed
            .list("data")
            .iter()
            .map(|each| each.text("name"))
            .collect();
        assert_eq!(names, ["o--A"]);
        assert_eq!(label_of(&partial("o--A", "installing", 1, 4)), "A (25%)");
        let models = models_of(
            &env,
            &[
                weighed("o--Big", 9),
                weighed("o--Tiny", 1),
                partial("o--Part", "installing", 1, 2),
            ],
        );
        assert_eq!(models[0].window, Some(65_536));
        assert_eq!(
            Mlx.tier_model("light", &models).as_deref(),
            Some("mlx-local:o--Tiny")
        );
        assert_eq!(
            Mlx.tier_model("heavy", &models).as_deref(),
            Some("mlx-local:o--Big")
        );
        assert_eq!(ID, "mlx-local");
    }

    fn installs() -> Vec<Item> {
        let mut half = partial("orca--M--M-16GB", "paused", 1, 4);
        half.reason = Some("cut".to_string());
        let mut done = item("o--A", "installed");
        done.files = vec![Stored {
            path: "a".to_string(),
            bytes: 7,
        }];
        vec![item("mlx-vlm", "installed"), half, done]
    }

    #[test]
    fn each_model_on_this_machine_is_listed_with_its_state_without_the_runtime() {
        let env = mac(FakeHost::default().installed(installs()));
        let shown = Mlx.locals(&env.ctx()).unwrap_or_default();
        let rows: Vec<(&str, &str, &str, &str, Option<u64>)> = shown
            .iter()
            .map(|each| {
                (
                    each.key.as_str(),
                    each.name.as_str(),
                    each.detail.as_str(),
                    each.state.as_str(),
                    each.bytes,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("orca--M--M-16GB", "M-16GB", "orca/M", "paused", Some(4)),
                ("o--A", "A", "o/A", "installed", Some(7)),
            ]
        );
        assert_eq!(
            (
                shown[0].reason.as_deref(),
                shown[0].received,
                shown[0].total
            ),
            (Some("cut"), 1, Some(4))
        );
    }

    #[test]
    fn a_paused_one_continues_with_the_account_that_is_signed_in() {
        let host = FakeHost::default()
            .installed(installs())
            .reply(200, TWO)
            .reply(200, "{}")
            .which("uv", "/bin/uv");
        let env = mac(host);
        let config = Config {
            auth: Some(Tokens {
                access_token: "at".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        };
        assert!(
            Mlx.resume_local(&env.ctx(), "orca--M--M-16GB", &config)
                .is_ok()
        );
        let names: Vec<String> = env
            .host
            .runs
            .borrow()
            .iter()
            .map(|r| r.name.clone())
            .collect();
        assert_eq!(names, ["orca--M--M-16GB"]);
        assert!(env.host.opened.borrow().is_empty());
        let none = Mlx.resume_local(&env.ctx(), "orca--M--M-16GB", &Config::default());
        assert!(none.is_err());
    }

    #[test]
    fn an_installed_one_says_whether_it_runs() {
        let ready = item("o--A", "installed");
        let alive = |state: &str, busy: bool| Alive {
            key: "o--A".to_string(),
            state: state.to_string(),
            busy,
            unused_ms: 0,
            port: Some(1),
        };
        let run = |given: Option<&Alive>| local_of(&ready, given).run;
        assert_eq!(run(Some(&alive("running", false))), Some(Run::Running));
        assert_eq!(run(Some(&alive("running", true))), Some(Run::Answering));
        assert_eq!(run(Some(&alive("starting", false))), Some(Run::Starting));
        assert_eq!(run(Some(&alive("failed", false))), None);
        assert_eq!(run(None), None);
        let paused = item("o--A", "paused");
        assert_eq!(local_of(&paused, Some(&alive("running", false))).run, None);
    }

    #[test]
    fn the_repo_is_read_back_from_the_name() {
        let first = repo_of("orca--M--M-16GB").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            (first.repo.as_str(), first.quant.as_deref()),
            ("orca/M", Some("M-16GB"))
        );
        let second = repo_of("o--A").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((second.repo.as_str(), second.quant), ("o/A", None));
        assert!(repo_of("mlx-vlm").is_err());
    }

    fn served_env(settings: &[(&str, &str)]) -> Env {
        let mut done = item("o--A", "installed");
        done.files = vec![Stored {
            path: "a.safetensors".to_string(),
            bytes: 7,
        }];
        let mut env = mac(FakeHost::default().installed(vec![
            Item {
                files: vec![Stored {
                    path: "bin/mlx_vlm.server".to_string(),
                    bytes: 1,
                }],
                ..item("mlx-vlm", "installed")
            },
            done,
        ]));
        for (key, value) in settings {
            env.settings = std::mem::take(&mut env.settings).with(key, value);
        }
        env
    }

    #[test]
    fn a_turn_starts_the_server_with_the_model_path_the_sampling_and_the_effort() {
        let env = served_env(&[]);
        let sent = encode(
            &Mlx,
            &env,
            &turn_of("mlx-local:o--A", "medium"),
            None,
            &Config::default(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(sent.url.starts_with("http://127.0.0.1:4000"));
        assert!(sent.url.ends_with("/v1/chat/completions"));
        assert_eq!(sent.body.text("model"), "/data/plugins/provider/o--A");
        assert_eq!(sent.body.number("temperature"), Some(0.6));
        assert_eq!(sent.body.number("top_p"), Some(0.95));
        assert_eq!(sent.body.at("enable_thinking"), &Value::Bool(true));
        assert_eq!(sent.body.text("reasoning_effort"), "medium");
        let launch = env.host.started.borrow()[0].clone();
        assert_eq!(
            launch.command,
            "/data/plugins/provider/mlx-vlm/bin/mlx_vlm.server"
        );
        assert_eq!(launch.idle_seconds, Some(900));
        assert!(launch.cools_under_pressure);
        assert_eq!(
            get(&launch.env, "APC_DISK_PATH"),
            Some("/data/plugins/provider/.private/o--A")
        );
        assert_eq!(
            launch.ready.map(|r| (r.http, r.seconds)),
            Some(("/health".to_string(), 600))
        );
    }

    #[test]
    fn the_effort_picks_the_thinking_switches_and_the_server_starts_once() {
        let env = served_env(&[]);
        let ask = |effort: &str| {
            encode(
                &Mlx,
                &env,
                &turn_of("o--A", effort),
                None,
                &Config::default(),
            )
            .unwrap_or_else(|e| panic!("{e}"))
        };
        let high = ask("high");
        assert_eq!(high.body.text("reasoning_effort"), "high");
        let none = ask("none");
        assert_eq!(none.body.at("enable_thinking"), &Value::Bool(false));
        assert_eq!(none.body.at("reasoning_effort"), &Value::Null);
        assert_eq!(env.host.started.borrow().len(), 1);
    }

    #[test]
    fn cooling_and_disk_caching_can_be_turned_off_and_a_missing_model_or_runtime_is_told() {
        let env = served_env(&[("cools", "off"), ("prefix_cache_disk", "off")]);
        assert!(
            encode(
                &Mlx,
                &env,
                &turn_of("o--A", "low"),
                None,
                &Config::default()
            )
            .is_ok()
        );
        let launch = env.host.started.borrow()[0].clone();
        assert!(!launch.cools_under_pressure);
        assert_eq!(get(&launch.env, "APC_DISK_ENABLED"), Some("0"));
        let missing = encode(
            &Mlx,
            &env,
            &turn_of("o--Z", "low"),
            None,
            &Config::default(),
        );
        assert!(
            missing
                .err()
                .is_some_and(|e| e.message.contains("not downloaded"))
        );
        let bare = mac(FakeHost::default().installed(vec![item("o--A", "installed")]));
        let error = encode(
            &Mlx,
            &bare,
            &turn_of("o--A", "low"),
            None,
            &Config::default(),
        );
        assert!(
            error
                .err()
                .is_some_and(|e| e.message.contains("mlx-vlm is not installed"))
        );
        let half = mac(FakeHost::default().installed(vec![partial("o--A", "installing", 1, 4)]));
        let error = encode(
            &Mlx,
            &half,
            &turn_of("o--A", "low"),
            None,
            &Config::default(),
        );
        assert!(error.err().is_some_and(
            |e| e.kind == Kind::Overloaded && e.message.contains("(25%) is still downloading")
        ));
    }

    #[test]
    fn warming_a_model_sends_one_token_and_reports_a_server_that_does_not_answer() {
        let mut env = served_env(&[]);
        env.host = std::mem::take(&mut env.host)
            .reply(200, "{}")
            .reply(503, "{}");
        assert!(Mlx.warm(&env.ctx(), "o--A").is_ok());
        let error = Mlx.warm(&env.ctx(), "o--A");
        assert!(error.err().is_some_and(|e| e.contains("HTTP 503")));
        let sent = env.host.sent.borrow()[0].clone();
        assert!(sent.url.ends_with("/v1/chat/completions"));
        assert!(sent.body.contains(r#""max_tokens":1"#));
    }

    #[test]
    fn reasoning_that_comes_under_two_names_is_read_once() {
        let chunk = r#"{"choices":[{"index":0,"finish_reason":null,"delta":{"reasoning_content":"hm","reasoning":"hm"}}]}"#;
        let frames = crate::wires::testing::datas(&[chunk, "[DONE]"]);
        let folded = crate::wires::testing::run(crate::wires::Wire::Chat, &frames);
        assert_eq!(folded.said(true), "hm");
    }
}
