use crate::hub::huggingface::{self, Wanted, authorization, whoami};
use crate::hub::locals::{item_json, item_of, locals_of, removed, repo_of};
use crate::jv::{Jv, parse};
use crate::obj;
use crate::support::oauth::component;
use crate::support::{pair, text_field};
use crate::wires::chat;
use crate::wires::{Hooks, Wire, classify_with, encode_with, frame_with};
use json::Value;
use sdk::ports::{Archive, Download, Install, Item, Launch, Ready, Step};
use sdk::price::Prices;
use sdk::{
    Access, Call, Capabilities, Config, Ctx, EncodeInput, Event, Form, Frame, Framing, Info, Local,
    Model, Page, Platform, Provider, Refusal, Refused, Request, Setting, State, TokenAnswer,
    Tokens, Turn,
};

pub const ID: &str = "llamacpp-local";
const SERVER: &str = "llama-server";
const JUST_USED: u64 = 3000;
const CANDIDATES: u32 = 30;
const TRIED: usize = 6;
const NOT_A_BUILD: &str = "set build or server in the llama.cpp settings";

const fn setting(key: &'static str, default: &'static str, description: &'static str) -> Setting {
    Setting {
        key,
        default,
        description,
    }
}

const SETTINGS: [Setting; 17] = [
    setting("hub", "https://huggingface.co", "The model hub"),
    setting(
        "client_id",
        "26be6b09-91c5-47da-9861-d2d2bb7a7e36",
        "The OAuth client id",
    ),
    setting(
        "quants",
        "Q4_K_M Q5_K_M Q4_K_S Q6_K Q8_0 IQ4_XS Q4_0",
        "The preferred quantizations, in order, separated by spaces",
    ),
    setting("context", "65536", "The context window in tokens"),
    setting("temperature", "0.6", "The sampling temperature"),
    setting("top_p", "0.95", "The nucleus sampling threshold"),
    setting("top_k", "20", "How many tokens sampling keeps"),
    setting("min_p", "0", "The minimum token probability kept"),
    setting("gpu_layers", "", "How many layers run on the GPU"),
    setting(
        "server",
        "",
        "The llama-server to run; empty installs the official build or uses the one on PATH",
    ),
    setting(
        "releases",
        "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=20",
        "Where the official llama.cpp builds are listed",
    ),
    setting(
        "build",
        "",
        "The build to install (e.g. macos-arm64, ubuntu-vulkan-x64, win-cuda-12.4-x64); empty picks the CPU or Metal build for this machine",
    ),
    setting(
        "server_args",
        "",
        "More llama-server arguments, separated by spaces",
    ),
    setting(
        "idle_minutes",
        "15",
        "Minutes a model stays loaded with no turn",
    ),
    setting(
        "when_busy",
        "wait",
        "What a turn does while another model is answering: wait (until it ends) or together (run both; needs memory for both)",
    ),
    setting(
        "busy_seconds",
        "600",
        "Seconds a turn waits for another model to end its answer",
    ),
    setting("ready_seconds", "600", "Seconds a model may take to load"),
];

pub struct Llamacpp;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub size: Option<u64>,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub repo: String,
    pub files: Vec<File>,
}

fn gguf(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".gguf") && !lower.contains("mmproj")
}

fn digits(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn part_of(path: &str) -> Option<(u32, &str)> {
    let lower = path.to_ascii_lowercase();
    let stem = lower.strip_suffix(".gguf")?;
    let at = stem.len().checked_sub("-00000-of-00000".len())?;
    let rest = stem.get(at..)?.strip_prefix('-')?;
    let (index, total) = rest.split_once("-of-")?;
    (digits(index, 5) && digits(total, 5))
        .then(|| index.parse().ok().map(|number| (number, &path[..at])))?
}

fn is_quant(text: &str) -> bool {
    let upper = text.to_uppercase();
    if ["BF16", "F16", "F32"].contains(&upper.as_str()) {
        return true;
    }
    let rest = upper.strip_prefix('I').unwrap_or(&upper);
    let Some(rest) = rest.strip_prefix('Q') else {
        return false;
    };
    rest.chars().next().is_some_and(|c| c.is_ascii_digit())
        && rest
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

fn quant_of(name: &str) -> String {
    let Some(stem) = name
        .get(..name.len().saturating_sub(5))
        .filter(|_| name.to_ascii_lowercase().ends_with(".gguf"))
    else {
        return String::new();
    };
    let stem = part_of(name).map_or(stem, |(_, head)| head);
    stem.char_indices()
        .filter(|(_, c)| matches!(c, '.' | '-' | '_'))
        .find(|(at, _)| is_quant(&stem[at + 1..]))
        .map(|(at, _)| stem[at + 1..].to_uppercase())
        .unwrap_or_default()
}

pub fn model_file(item: &Item) -> Option<String> {
    let parts: Vec<&str> = item
        .files
        .iter()
        .map(|file| file.path.as_str())
        .filter(|path| gguf(path))
        .collect();
    parts
        .iter()
        .find(|path| part_of(path).is_none())
        .or_else(|| {
            parts
                .iter()
                .find(|path| part_of(path).is_some_and(|(index, _)| index == 1))
        })
        .map(|path| (*path).to_string())
}

pub fn label_of(item: &Item) -> String {
    let rest: Vec<&str> = item.name.split("--").skip(1).collect();
    let name = if rest.is_empty() {
        item.name.clone()
    } else {
        rest.join(" ")
    };
    if item.state == "installed" {
        return name;
    }
    let failed = item.state == "failed" || (item.state == "paused" && item.reason.is_some());
    if failed {
        let reason = item.reason.as_deref().unwrap_or("failed");
        return format!("{name} ({reason})");
    }
    let percent = item
        .total
        .filter(|total| *total > 0)
        .map_or(0, |total| 100 * item.received / total);
    format!("{name} ({percent}%)")
}

fn bytes_of(item: &Item) -> Option<u64> {
    let known: u64 = item
        .files
        .iter()
        .filter(|file| gguf(&file.path) && file.bytes > 0)
        .map(|file| file.bytes)
        .sum();
    (known > 0).then_some(known)
}

fn int(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    let end = trimmed
        .char_indices()
        .find(|(at, c)| !(c.is_ascii_digit() || (*at == 0 && matches!(c, '-' | '+'))))
        .map_or(trimmed.len(), |(at, _)| at);
    trimmed[..end].parse().ok()
}

fn number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

fn effort_of(effort: &str) -> Value {
    match effort {
        "none" | "off" | "minimal" => obj! { "enable_thinking" => false },
        "low" | "medium" => obj! { "enable_thinking" => true, "reasoning_effort" => effort },
        "" => Value::Object(Vec::new()),
        _ => obj! { "enable_thinking" => true, "reasoning_effort" => "xhigh" },
    }
}

fn bare_name(model: &str) -> &str {
    model.rsplit(':').next().unwrap_or(model)
}

fn installed(ctx: &Ctx) -> Result<Vec<Item>, String> {
    ctx.install.list()
}

fn listed(ctx: &Ctx) -> Result<Vec<Item>, String> {
    Ok(installed(ctx)?
        .into_iter()
        .filter(|item| item.name != SERVER && item.state != "absent")
        .collect())
}

fn server_program(ctx: &Ctx, items: &[Item]) -> Result<String, String> {
    let chosen = ctx.settings.get("server").trim();
    if !chosen.is_empty() {
        return Ok(chosen.to_string());
    }
    let present = items
        .iter()
        .find(|item| item.name == SERVER && item.state == "installed")
        .and_then(|item| {
            item.files
                .iter()
                .map(|file| file.path.as_str())
                .find(|path| {
                    let base = path.rsplit('/').next().unwrap_or(path);
                    (base == "llama-server" || base == "llama-server.exe")
                        && (path.len() == base.len()
                            || path.as_bytes()[path.len() - base.len() - 1] == b'/')
                })
        });
    if let Some(path) = present {
        return Ok(format!("{}/{SERVER}/{path}", ctx.install.folder()));
    }
    ctx.process.which(SERVER).ok_or_else(|| {
        "llama-server is not installed: sign in to llama.cpp again or put llama-server on PATH"
            .to_string()
    })
}

fn model_path(ctx: &Ctx, items: &[Item], name: &str) -> Result<String, String> {
    let Some(item) = items.iter().find(|each| each.name == name) else {
        return Err(format!(
            "{name} is not downloaded: sign in to llama.cpp again with this model"
        ));
    };
    if item.state == "installing" {
        return Err(format!("{} is still downloading", label_of(item)));
    }
    if item.state == "failed" || item.state == "paused" {
        return Err(label_of(item));
    }
    let file = model_file(item).ok_or_else(|| format!("{name} has no GGUF file"))?;
    Ok(format!("{}/{name}/{file}", ctx.install.folder()))
}

pub fn server_args(ctx: &Ctx, path: &str) -> Vec<String> {
    let settings = ctx.settings;
    let mut args: Vec<String> = [
        "--model",
        path,
        "--host",
        "127.0.0.1",
        "--port",
        "{port}",
        "--jinja",
    ]
    .iter()
    .map(|each| (*each).to_string())
    .collect();
    let context = int(settings.get("context")).unwrap_or(0);
    if context > 0 {
        args.extend(["--ctx-size".to_string(), context.to_string()]);
    }
    if let Some(layers) = number(settings.get("gpu_layers")) {
        args.extend(["--n-gpu-layers".to_string(), layers.to_string()]);
    }
    args.extend(settings.words("server_args"));
    args
}

fn seconds(text: &str, otherwise: u64) -> u64 {
    int(text)
        .filter(|given| *given >= 0)
        .map_or(otherwise, |given| given as u64)
}

fn free_others(ctx: &Ctx, name: &str) -> Result<(), String> {
    let together = ctx.settings.get("when_busy") == "together";
    let deadline = if together {
        0
    } else {
        1000 * seconds(ctx.settings.get("busy_seconds"), 600)
    };
    for other in ctx.process.list().unwrap_or_default() {
        if other.key == name {
            continue;
        }
        let stopped = ctx.process.stop(&other.key, Some(JUST_USED), deadline)?;
        if !stopped && !together {
            return Err(format!(
                "{} is still answering; set when_busy = \"together\" in the llama.cpp settings to run both",
                other.key
            ));
        }
    }
    Ok(())
}

pub fn served(ctx: &Ctx, model: &str) -> Result<String, String> {
    let name = bare_name(model);
    let items = installed(ctx)?;
    let path = model_path(ctx, &items, name)?;
    let command = server_program(ctx, &items)?;
    free_others(ctx, name)?;
    let idle = int(ctx.settings.get("idle_minutes")).filter(|minutes| *minutes > 0);
    let started = ctx.process.start(&Launch {
        key: name.to_string(),
        command,
        args: server_args(ctx, &path),
        port: true,
        ready: Some(Ready {
            http: "/health".to_string(),
            seconds: int(ctx.settings.get("ready_seconds"))
                .filter(|given| *given != 0)
                .map_or(600, |given| given as u64),
        }),
        idle_seconds: idle.map(|minutes| minutes as u64 * 60),
        ..Launch::default()
    })?;
    match started.port {
        Some(port) => Ok(format!("http://127.0.0.1:{port}/v1")),
        None => Err(format!("{name} is still loading")),
    }
}

struct LlamacppHooks<'a, 'b> {
    ctx: &'a Ctx<'b>,
}

impl Hooks for LlamacppHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::TextCalls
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
        for key in ["temperature", "top_p", "top_k", "min_p"] {
            let given = number(self.ctx.settings.get(key));
            if body.at(key) == &Value::Null
                && let Some(given) = given
            {
                body.set(key, Value::Number(given));
            }
        }
        body.set("chat_template_kwargs", effort_of(effort));
        Ok(())
    }
}

fn files_of(ctx: &Ctx, token: &str, repo: &str) -> Result<Vec<File>, String> {
    let url = format!("{}/api/models/{repo}?blobs=true", ctx.settings.get("hub"));
    let reached = ctx.http.get(&url, &authorization(token))?;
    match reached.status {
        401 | 403 => {
            return Err(format!(
                "{repo} is gated or private: accept its terms on Hugging Face and sign in with a token that can read it"
            ));
        }
        404 => return Err(format!("there is no model {repo} on Hugging Face")),
        200 => {}
        other => {
            return Err(format!("Hugging Face answered HTTP {other} for {repo}"));
        }
    }
    let value = parse(&reached.body).unwrap_or(Value::Null);
    Ok(value
        .list("siblings")
        .iter()
        .filter(|item| item.at("rfilename").as_str().is_some_and(gguf))
        .map(|item| {
            let size = |value: &Value| value.as_f64().filter(|n| *n >= 0.0).map(|n| n as u64);
            File {
                name: item.text("rfilename").to_string(),
                size: size(item.at("lfs").at("size")).or_else(|| size(item.at("size"))),
                sha256: text_field(item.at("lfs"), "sha256"),
            }
        })
        .collect())
}

pub fn chosen(files: &[File], quant: Option<&str>, preferred: &[String]) -> Vec<File> {
    let order: Vec<String> = match quant {
        Some(quant) => vec![quant.to_uppercase()],
        None => preferred.iter().map(|name| name.to_uppercase()).collect(),
    };
    let sorted = |mut matching: Vec<File>| {
        matching.sort_by(|a, b| a.name.cmp(&b.name));
        matching
    };
    for want in &order {
        let matching: Vec<File> = files
            .iter()
            .filter(|file| quant_of(&file.name) == *want)
            .cloned()
            .collect();
        if !matching.is_empty() {
            return sorted(matching);
        }
    }
    let Some(first) = files.first() else {
        return Vec::new();
    };
    if quant.is_some() {
        return Vec::new();
    }
    let first = quant_of(&first.name);
    sorted(
        files
            .iter()
            .filter(|file| quant_of(&file.name) == first)
            .cloned()
            .collect(),
    )
}

fn derivatives(ctx: &Ctx, token: &str, repo: &str) -> Vec<String> {
    let url = format!(
        "{}/api/models?filter=base_model:quantized:{repo}&sort=downloads&direction=-1&limit={CANDIDATES}",
        ctx.settings.get("hub")
    );
    let reached = ctx.http.get(&url, &authorization(token));
    let listed = match reached {
        Ok(reply) if reply.status == 200 => parse(&reply.body).unwrap_or(Value::Null),
        _ => Value::Null,
    };
    let ids: Vec<String> = listed
        .as_list()
        .iter()
        .filter_map(|item| item.at("id").as_str().map(str::to_string))
        .collect();
    let name = repo.split('/').nth(1).unwrap_or("").to_lowercase();
    let close = |id: &String| {
        id.split('/')
            .nth(1)
            .is_some_and(|each| each.to_lowercase().starts_with(&name))
    };
    let near: Vec<String> = ids.iter().filter(|id| close(id)).cloned().collect();
    near.iter()
        .cloned()
        .chain(ids.iter().filter(|id| !near.contains(id)).cloned())
        .filter(|id| id.to_lowercase().contains("gguf") || near.contains(id))
        .collect()
}

pub fn resolve(ctx: &Ctx, token: &str, want: &Wanted) -> Result<Found, String> {
    let preferred = ctx.settings.words("quants");
    let quant = want.quant.as_deref();
    let own = chosen(&files_of(ctx, token, &want.repo)?, quant, &preferred);
    if !own.is_empty() {
        return Ok(Found {
            repo: want.repo.clone(),
            files: own,
        });
    }
    for candidate in derivatives(ctx, token, &want.repo).iter().take(TRIED) {
        let files = chosen(&files_of(ctx, token, candidate)?, quant, &preferred);
        if !files.is_empty() {
            return Ok(Found {
                repo: candidate.clone(),
                files,
            });
        }
    }
    let which = quant.map_or(String::new(), |quant| format!(" with {quant}"));
    Err(format!(
        "neither {} nor its quantizations on Hugging Face have GGUF files{which} that llama.cpp can run",
        want.repo
    ))
}

pub fn plain_part(text: &str) -> String {
    let mut out = String::new();
    let mut pending = false;
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
            out.push(c);
            pending = false;
        } else if !pending {
            out.push('_');
            pending = true;
        }
    }
    let dots = out.chars().take_while(|c| *c == '.').count();
    if dots > 0 {
        out = format!("_{}", &out[dots..]);
    }
    out
}

pub fn install_name(found: &Found) -> String {
    let first = found.files.first().map_or("", |file| file.name.as_str());
    let quant = Some(quant_of(first))
        .filter(|quant| !quant.is_empty())
        .or_else(|| {
            let last = first.rsplit('/').next().unwrap_or("");
            let stem = last
                .get(..last.len().saturating_sub(5))
                .filter(|_| last.to_ascii_lowercase().ends_with(".gguf"))
                .unwrap_or(last);
            Some(stem.to_string()).filter(|stem| !stem.is_empty())
        })
        .unwrap_or_else(|| "model".to_string());
    found
        .repo
        .split('/')
        .map(str::to_string)
        .chain(std::iter::once(quant))
        .map(|part| plain_part(&part))
        .collect::<Vec<_>>()
        .join("--")
}

pub fn model_steps(ctx: &Ctx, token: &str, found: &Found) -> Result<Vec<Step>, String> {
    found
        .files
        .iter()
        .map(|file| {
            let path: Vec<String> = file.name.split('/').map(component).collect();
            let sha256 = file.sha256.clone().ok_or_else(|| {
                format!(
                    "Hugging Face gave no checksum for {} in {}",
                    file.name, found.repo
                )
            })?;
            Ok(Step::Download(Download {
                url: format!(
                    "{}/{}/resolve/main/{}",
                    ctx.settings.get("hub"),
                    found.repo,
                    path.join("/")
                ),
                sha256,
                archive: Archive::None,
                to: file.name.rsplit('/').next().map(str::to_string),
                headers: authorization(token),
                bytes: file.size,
            }))
        })
        .collect()
}

fn fetched(ctx: &Ctx, token: &str, found: &Found) -> Result<String, String> {
    let name = install_name(found);
    let program = found.files[0]
        .name
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_string();
    ctx.install.run(&Install {
        name: name.clone(),
        program,
        steps: model_steps(ctx, token, found)?,
        wait_ms: 0,
    })?;
    Ok(name)
}

pub fn build_of(platform: &Platform) -> String {
    let arch = if platform.arch == "aarch64" {
        "arm64"
    } else {
        "x64"
    };
    match platform.os.as_str() {
        "macos" => format!("macos-{arch}"),
        "windows" => format!("win-cpu-{arch}"),
        _ => format!("ubuntu-{arch}"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub zip: bool,
    pub url: String,
    pub sha256: String,
    pub bytes: Option<u64>,
}

pub fn server_release(ctx: &Ctx, releases: &Value) -> Result<Release, String> {
    let given = ctx.settings.get("build").trim();
    let build = if given.is_empty() {
        build_of(ctx.platform)
    } else {
        given.to_string()
    };
    for release in releases.as_list() {
        let tag = release.text("tag_name");
        for archive in ["tar.gz", "zip"] {
            let wanted = format!("llama-{tag}-bin-{build}.{archive}");
            let found = release
                .list("assets")
                .iter()
                .find(|each| each.text("name") == wanted);
            let Some(asset) = found else {
                continue;
            };
            let digest = asset.text("digest").trim();
            let sha256 = digest.strip_prefix("sha256:").unwrap_or(digest);
            if sha256.is_empty() {
                continue;
            }
            return Ok(Release {
                tag: tag.to_string(),
                zip: archive == "zip",
                url: asset.text("browser_download_url").to_string(),
                sha256: sha256.to_string(),
                bytes: asset
                    .at("size")
                    .as_f64()
                    .filter(|n| *n >= 0.0)
                    .map(|n| n as u64),
            });
        }
    }
    Err(format!(
        "no official llama.cpp release has a {build} build; {NOT_A_BUILD}"
    ))
}

pub fn server_steps(release: &Release) -> (String, Vec<Step>) {
    let download = |archive: Archive, to: Option<&str>| {
        Step::Download(Download {
            url: release.url.clone(),
            sha256: release.sha256.clone(),
            archive,
            to: to.map(str::to_string),
            headers: Vec::new(),
            bytes: release.bytes,
        })
    };
    if release.zip {
        return (
            "llama-server.exe".to_string(),
            vec![download(Archive::Zip, None)],
        );
    }
    let saved = "llama.tar.gz";
    (
        format!("llama-{}/llama-server", release.tag),
        vec![
            download(Archive::None, Some(saved)),
            Step::Run {
                command: "tar".to_string(),
                args: vec!["-xzf".to_string(), saved.to_string()],
            },
        ],
    )
}

fn ensure_server(ctx: &Ctx) -> Result<(), String> {
    if !ctx.settings.get("server").trim().is_empty() || ctx.process.which(SERVER).is_some() {
        return Ok(());
    }
    let known = installed(ctx)?
        .iter()
        .any(|item| item.name == SERVER && item.state == "installed");
    if known {
        return Ok(());
    }
    let headers = vec![
        pair("accept", "application/vnd.github+json"),
        pair("user-agent", "llama.cpp-provider"),
    ];
    let reached = ctx.http.get(ctx.settings.get("releases"), &headers)?;
    if reached.status != 200 {
        return Err(format!(
            "the llama.cpp releases answered HTTP {}",
            reached.status
        ));
    }
    let releases = parse(&reached.body).unwrap_or(Value::Null);
    let (program, steps) = server_steps(&server_release(ctx, &releases)?);
    ctx.install.run(&Install {
        name: SERVER.to_string(),
        program,
        steps,
        wait_ms: 0,
    })?;
    Ok(())
}

fn rows(value: &Value) -> Vec<Item> {
    value.list("data").iter().filter_map(item_of).collect()
}

impl Provider for Llamacpp {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "llama.cpp",
            label: "llama.cpp",
            access: Access::Code,
            rank: 95,
            window: 65_536,
            framing: Framing::Sse,
            owns: Vec::new(),
            serves_all: true,
            aliases: Vec::new(),
            tier_models: Vec::new(),
            prices: Prices::default(),
            price_prefixes: Vec::new(),
            price_date: "",
            later_discount: None,
            search_price: None,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        &SETTINGS
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        if config.access_token().is_empty() {
            return Err("sign in to Hugging Face again".to_string());
        }
        Ok(())
    }

    fn base(&self, _ctx: &Ctx, _config: &Config) -> String {
        String::new()
    }

    fn headers(&self, _ctx: &Ctx, _config: &Config) -> Vec<(String, String)> {
        vec![pair("accept", "text/event-stream")]
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, String> {
        let own = if input.base.is_empty() {
            served(ctx, &input.turn.model)?
        } else {
            input.base.to_string()
        };
        let routed = EncodeInput {
            turn: input.turn,
            model: input.model,
            config: input.config,
            base: &own,
        };
        encode_with(&LlamacppHooks { ctx }, &routed, ctx.random)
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

    fn listed(&self, ctx: &Ctx) -> Option<Result<Value, String>> {
        Some(listed(ctx).map(|items| {
            obj! { "data" => items.iter().map(item_json).collect::<Vec<_>>() }
        }))
    }

    fn page(&self, ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        let ready = |item: &Item| item.state == "installed" && model_file(item).is_some();
        let mut all = rows(value);
        all.retain(|item| ready(item) || item.state != "installed");
        all.sort_by_key(|item| !ready(item));
        let window = int(ctx.settings.get("context")).filter(|given| *given != 0);
        let models = all
            .iter()
            .map(|item| {
                let mut model = Model::new(ID, &item.name, &label_of(item));
                model.window = window.map(|given| given as u64);
                model.capabilities = Some(Capabilities {
                    reasoning: true,
                    bytes: bytes_of(item),
                    complete: ready(item),
                    ..Capabilities::default()
                });
                model
            })
            .collect();
        Ok(Page { models, next: None })
    }

    fn tier_model(&self, weight: &str, models: &[Model]) -> Option<String> {
        let sized: Vec<(&str, u64)> = models
            .iter()
            .filter_map(|model| {
                let caps = model.capabilities.as_ref().filter(|caps| caps.complete)?;
                Some((model.id.as_str(), caps.bytes.filter(|bytes| *bytes > 0)?))
            })
            .collect();
        let light = weight == "light";
        sized
            .iter()
            .copied()
            .reduce(|kept, each| {
                if (light && each.1 < kept.1) || (!light && each.1 > kept.1) {
                    each
                } else {
                    kept
                }
            })
            .map(|(id, _)| id.to_string())
    }

    fn locals(&self, ctx: &Ctx) -> Result<Vec<Local>, String> {
        Ok(locals_of(ctx, &listed(ctx)?))
    }

    fn remove_local(&self, ctx: &Ctx, key: &str) -> Result<(), String> {
        removed(ctx, &listed(ctx)?, key)
    }

    fn refresh(&self, ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        huggingface::refresh(ctx, previous)
    }

    fn tokens(&self, _ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        huggingface::tokens(answer)
    }

    fn resume_local(&self, ctx: &Ctx, key: &str, config: &Config) -> Result<(), String> {
        let token = config.access_token();
        if token.is_empty() {
            return Err("sign in to Hugging Face again".to_string());
        }
        let want = repo_of(key)?;
        let found = resolve(ctx, token, &want)?;
        if install_name(&found) != key {
            return Err(format!("{} no longer has {key}", want.repo));
        }
        ensure_server(ctx)?;
        fetched(ctx, token, &found)?;
        Ok(())
    }

    fn sign_in_with(&self, ctx: &Ctx, fields: &[(String, String)]) -> Result<Config, String> {
        let asked = fields
            .iter()
            .find(|(name, _)| name == "model")
            .map_or("", |(_, value)| value.as_str());
        let want = huggingface::wanted(asked)?;
        let mut auth = huggingface::signed_in(ctx)?;
        let who = whoami(ctx, &auth.access_token)?;
        let found = resolve(ctx, &auth.access_token, &want)?;
        ensure_server(ctx)?;
        fetched(ctx, &auth.access_token, &found)?;
        auth.account_id = who.clone();
        auth.email = Some(who);
        Ok(Config {
            auth: Some(auth),
            ..Config::default()
        })
    }

    fn sign_in(&self, _ctx: &Ctx) -> Result<Config, String> {
        Err("say which Hugging Face model to run, as owner/repo".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Archive, Download, File, Found, ID, Item, Llamacpp, Step, build_of, chosen, install_name,
        label_of, model_file, part_of, plain_part, quant_of, server_args,
    };
    use crate::jv::Jv;
    use crate::support::host::{Env, FakeHost, encode, header, turn_of};
    use json::Value;
    use sdk::ports::Stored;
    use sdk::{Config, Platform, Provider, Tokens};

    const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const MAC: (&str, &str) = ("macos", "aarch64");
    const MODEL: &str = "owner/M-GGUF";

    fn siblings(names: &[(&str, u64)]) -> String {
        let each: Vec<String> = names
            .iter()
            .map(|(name, size)| {
                format!(
                    r#"{{"rfilename":"{name}","size":1,"lfs":{{"size":{size},"sha256":"{SHA}","pointerSize":134}}}}"#
                )
            })
            .collect();
        format!(r#"{{"siblings":[{}]}}"#, each.join(","))
    }

    fn releases() -> String {
        format!(
            r#"[{{"tag_name":"v1.1.0","assets":[{{"name":"nightly-tag.txt","digest":"sha256:{SHA}","size":7}}]}},{{"tag_name":"b12849","assets":[{{"name":"llama-b12849-bin-macos-arm64.tar.gz","digest":"sha256:{}","size":16966023,"browser_download_url":"https://github.com/ggml-org/llama.cpp/releases/download/b12849/llama-b12849-bin-macos-arm64.tar.gz"}},{{"name":"llama-b12849-bin-win-cpu-x64.zip","digest":"sha256:{}","size":25418519,"browser_download_url":"https://example.test/win.zip"}}]}}]"#,
            "b".repeat(64),
            "c".repeat(64)
        )
    }

    const CODE: &str = r#"{"device_code":"dc","user_code":"ABCD-1234","verification_uri":"https://huggingface.co/device","verification_uri_complete":"https://huggingface.co/device?user_code=ABCD-1234","interval":5,"expires_in":900}"#;
    const GRANTED: &str = r#"{"access_token":"hf_oauth_at","refresh_token":"rt","expires_in":3600,"token_type":"bearer"}"#;

    fn approved(more: &[(u16, &str)]) -> FakeHost {
        let mut host = FakeHost::default()
            .reply(200, CODE)
            .reply(400, r#"{"error":"authorization_pending"}"#)
            .reply(200, GRANTED)
            .reply(200, r#"{"name":"bruno"}"#);
        for (status, body) in more {
            host = host.reply(*status, body);
        }
        host
    }

    fn env_on(host: FakeHost, os: &str, arch: &str, settings: &[(&str, &str)]) -> Env {
        let mut env = Env::new(Llamacpp.settings(), host);
        env.platform = Platform {
            os: os.to_string(),
            arch: arch.to_string(),
        };
        for (key, value) in settings {
            env.settings = std::mem::take(&mut env.settings).with(key, value);
        }
        env
    }

    fn mac(host: FakeHost) -> Env {
        env_on(host, MAC.0, MAC.1, &[])
    }

    fn fields(model: &str) -> Vec<(String, String)> {
        vec![("model".to_string(), model.to_string())]
    }

    fn item(name: &str, state: &str, files: &[&str]) -> Item {
        Item {
            name: name.to_string(),
            state: state.to_string(),
            reason: None,
            received: 0,
            total: None,
            files: files
                .iter()
                .map(|path| Stored {
                    path: (*path).to_string(),
                    bytes: 4,
                })
                .collect(),
        }
    }

    fn page(env: &Env, items: &[Item]) -> Vec<sdk::Model> {
        let data: Vec<Value> = items.iter().map(crate::hub::locals::item_json).collect();
        let listed = Value::Object(vec![("data".to_string(), Value::Array(data))]);
        Llamacpp
            .page(&env.ctx(), &Config::default(), &listed)
            .map(|page| page.models)
            .unwrap_or_default()
    }

    fn run_names(env: &Env) -> Vec<String> {
        env.host
            .runs
            .borrow()
            .iter()
            .map(|run| run.name.clone())
            .collect()
    }

    fn sent_urls(env: &Env) -> Vec<String> {
        env.host
            .sent
            .borrow()
            .iter()
            .map(|s| s.url.clone())
            .collect()
    }

    #[test]
    fn it_declares_a_local_chat_wire_serves_anything_and_lists_what_it_installed_without_a_request()
    {
        let info = Llamacpp.info();
        assert_eq!(
            (info.id, info.framing),
            ("llamacpp-local", sdk::Framing::Sse)
        );
        assert!(info.serves_all);
        let host = FakeHost::default().installed(vec![
            item("llama-server", "installed", &["llama-b1/llama-server"]),
            item("o--M--Q4_K_M", "installed", &["M.Q4_K_M.gguf"]),
        ]);
        let env = mac(host);
        assert_eq!(Llamacpp.base(&env.ctx(), &Config::default()), "");
        assert!(
            Llamacpp
                .catalog(&env.ctx(), &Config::default(), "")
                .is_none()
        );
        let listed = Llamacpp
            .listed(&env.ctx())
            .unwrap_or_else(|| panic!("no list"))
            .unwrap_or(json::Value::Null);
        let names: Vec<&str> = listed
            .list("data")
            .iter()
            .map(|each| each.text("name"))
            .collect();
        assert_eq!(names, vec!["o--M--Q4_K_M"]);
    }

    fn assert_installs(env: &Env) {
        let runs = env.host.runs.borrow().clone();
        assert_eq!(
            (
                runs[0].name.as_str(),
                runs[0].program.as_str(),
                runs[0].wait_ms
            ),
            ("llama-server", "llama-b12849/llama-server", 0)
        );
        let download = Step::Download(Download {
            url: "https://github.com/ggml-org/llama.cpp/releases/download/b12849/llama-b12849-bin-macos-arm64.tar.gz".to_string(),
            sha256: "b".repeat(64),
            archive: Archive::None,
            to: Some("llama.tar.gz".to_string()),
            headers: Vec::new(),
            bytes: Some(16_966_023),
        });
        let untar = Step::Run {
            command: "tar".to_string(),
            args: vec!["-xzf".to_string(), "llama.tar.gz".to_string()],
        };
        assert_eq!(runs[0].steps, vec![download, untar]);
        assert_eq!(
            (runs[1].name.as_str(), runs[1].program.as_str()),
            ("owner--M-GGUF--Q4_K_M", "M.Q4_K_M.gguf")
        );
        assert_eq!(
            runs[1].steps,
            vec![Step::Download(Download {
                url: "https://huggingface.co/owner/M-GGUF/resolve/main/M.Q4_K_M.gguf".to_string(),
                sha256: SHA.to_string(),
                archive: Archive::None,
                to: Some("M.Q4_K_M.gguf".to_string()),
                headers: vec![(
                    "authorization".to_string(),
                    "Bearer hf_oauth_at".to_string()
                )],
                bytes: Some(4),
            })]
        );
    }

    #[test]
    fn the_hugging_face_token_is_refreshed_with_its_refresh_token_and_checked_for_presence() {
        let files = siblings(&[("M.Q4_K_M.gguf", 4)]);
        let list = releases();
        let env = mac(approved(&[(200, &files), (200, &list)]));
        let config = Llamacpp
            .sign_in_with(&env.ctx(), &fields(MODEL))
            .unwrap_or_else(|e| panic!("{e}"));
        let tokens = config.auth.clone().unwrap_or_default();
        let refresh = Llamacpp
            .refresh(&env.ctx(), &tokens)
            .unwrap_or_else(|| panic!("no form"));
        assert_eq!(refresh.url, "https://huggingface.co/oauth/token");
        assert!(refresh.body.contains("refresh_token=rt"));
        let empty = Tokens {
            refresh_token: String::new(),
            ..tokens
        };
        assert!(Llamacpp.refresh(&env.ctx(), &empty).is_none());
        assert!(Llamacpp.check(&config).is_ok());
        assert!(Llamacpp.check(&Config::default()).is_err());
    }

    #[test]
    fn hugging_face_signs_in_with_the_cli_device_code_installs_the_official_server_and_downloads_the_model_checked_by_sha256()
     {
        let files = siblings(&[("M.Q4_K_M.gguf", 4)]);
        let list = releases();
        let env = mac(approved(&[(200, &files), (200, &list)]));
        let config = Llamacpp
            .sign_in_with(&env.ctx(), &fields(MODEL))
            .unwrap_or_else(|e| panic!("{e}"));
        let tokens = config.auth.clone().unwrap_or_default();
        assert_eq!(
            (tokens.access_token.as_str(), tokens.refresh_token.as_str()),
            ("hf_oauth_at", "rt")
        );
        assert_eq!(
            (tokens.account_id.as_str(), tokens.email.as_deref()),
            ("bruno", Some("bruno"))
        );
        assert_eq!(
            *env.host.opened.borrow(),
            vec![(
                "https://huggingface.co/device?user_code=ABCD-1234".to_string(),
                Some("ABCD-1234".to_string())
            )]
        );
        let sent = env.host.sent.borrow().clone();
        assert_eq!(sent[0].url, "https://huggingface.co/oauth/device");
        assert!(
            sent[0]
                .body
                .contains("client_id=26be6b09-91c5-47da-9861-d2d2bb7a7e36")
        );
        assert!(
            sent[2]
                .body
                .contains("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code")
        );
        assert_eq!(
            sent[5].url,
            "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=20"
        );
        assert_installs(&env);
    }

    #[test]
    fn a_server_on_path_or_already_installed_is_used_and_other_machines_pick_their_own_build() {
        let files = siblings(&[("M.Q4_K_M.gguf", 4)]);
        let on_path =
            mac(approved(&[(200, &files)]).which("llama-server", "/usr/local/bin/llama-server"));
        assert!(
            Llamacpp
                .sign_in_with(&on_path.ctx(), &fields(MODEL))
                .is_ok()
        );
        assert_eq!(run_names(&on_path), vec!["owner--M-GGUF--Q4_K_M"]);
        assert_eq!(on_path.host.left(), 0);
        let list = releases();
        let windows = env_on(
            approved(&[(200, &files), (200, &list)]),
            "windows",
            "x86_64",
            &[],
        );
        assert!(
            Llamacpp
                .sign_in_with(&windows.ctx(), &fields(MODEL))
                .is_ok()
        );
        let first = windows.host.runs.borrow()[0].clone();
        assert_eq!(first.program, "llama-server.exe");
        assert!(matches!(&first.steps[0], Step::Download(each) if each.archive == Archive::Zip));
        let linux = env_on(
            approved(&[(200, &files), (200, &list)]),
            "linux",
            "x86_64",
            &[],
        );
        let error = Llamacpp.sign_in_with(&linux.ctx(), &fields(MODEL));
        assert!(error.err().is_some_and(|e| e.contains("ubuntu-x64")));
        let known = mac(approved(&[(200, &files)]).installed(vec![item(
            "llama-server",
            "installed",
            &["llama-b1/llama-server"],
        )]));
        assert!(Llamacpp.sign_in_with(&known.ctx(), &fields(MODEL)).is_ok());
        assert_eq!(run_names(&known), vec!["owner--M-GGUF--Q4_K_M"]);
    }

    #[test]
    fn a_denied_code_ends_the_sign_in_and_a_file_without_a_checksum_is_refused() {
        let code = r#"{"device_code":"dc","user_code":"U","verification_uri":"https://huggingface.co/device"}"#;
        let host = FakeHost::default()
            .reply(200, code)
            .reply(400, r#"{"error":"access_denied"}"#);
        let env = mac(host);
        let error = Llamacpp.sign_in_with(&env.ctx(), &fields(MODEL));
        assert!(error.err().is_some_and(|e| e.contains("denied")));
        let unsummed = r#"{"siblings":[{"rfilename":"M.Q4_K_M.gguf","size":4}]}"#;
        let list = releases();
        let env = mac(approved(&[(200, unsummed), (200, &list)]));
        let error = Llamacpp.sign_in_with(&env.ctx(), &fields(MODEL));
        assert!(error.err().is_some_and(|e| e.contains("no checksum")));
    }

    #[test]
    fn a_repo_without_gguf_downloads_the_preferred_quantization_of_its_namesake() {
        let base = siblings(&[("config.json", 1), ("model-00001-of-00002.safetensors", 9)]);
        let quantized =
            r#"[{"id":"someone/Other-Finetune-GGUF"},{"id":"mradermacher/Model-X-GGUF"}]"#;
        let files = siblings(&[
            ("Model-X.Q8_0.gguf", 30),
            ("Model-X.Q4_K_M.gguf", 16),
            ("Model-X.mmproj-f16.gguf", 1),
            ("README.md", 1),
        ]);
        let list = releases();
        let env = mac(approved(&[
            (200, &base),
            (200, quantized),
            (200, &files),
            (200, &list),
        ]));
        let found =
            Llamacpp.sign_in_with(&env.ctx(), &fields("https://huggingface.co/owner/Model-X"));
        assert!(found.is_ok());
        let runs = env.host.runs.borrow().clone();
        assert_eq!(runs[1].name, "mradermacher--Model-X-GGUF--Q4_K_M");
        let steps: Vec<(String, Option<u64>)> = runs[1]
            .steps
            .iter()
            .filter_map(|step| match step {
                Step::Download(each) => Some((each.url.clone(), each.bytes)),
                Step::Run { .. } => None,
            })
            .collect();
        assert_eq!(
            steps,
            vec![(
                "https://huggingface.co/mradermacher/Model-X-GGUF/resolve/main/Model-X.Q4_K_M.gguf"
                    .to_string(),
                Some(16)
            )]
        );
        let urls = sent_urls(&env);
        assert!(urls[3].ends_with("/api/whoami-v2"));
        assert!(urls[5].contains("base_model:quantized:owner/Model-X"));
    }

    #[test]
    fn an_asked_quantization_brings_every_part_of_a_split_file_into_one_install() {
        let files = siblings(&[
            ("Q8_0/Big-Q8_0-00002-of-00002.gguf", 5),
            ("Q8_0/Big-Q8_0-00001-of-00002.gguf", 5),
            ("Big-Q4_K_M.gguf", 4),
        ]);
        let list = releases();
        let env = mac(approved(&[(200, &files), (200, &list)]));
        assert!(
            Llamacpp
                .sign_in_with(&env.ctx(), &fields("owner/Big-GGUF:q8_0"))
                .is_ok()
        );
        let model = env.host.runs.borrow()[1].clone();
        assert_eq!(
            (model.name.as_str(), model.program.as_str()),
            ("owner--Big-GGUF--Q8_0", "Big-Q8_0-00001-of-00002.gguf")
        );
        let to: Vec<String> = model
            .steps
            .iter()
            .filter_map(|step| match step {
                Step::Download(each) => each.to.clone(),
                Step::Run { .. } => None,
            })
            .collect();
        assert_eq!(
            to,
            [
                "Big-Q8_0-00001-of-00002.gguf",
                "Big-Q8_0-00002-of-00002.gguf"
            ]
        );
    }

    #[test]
    fn a_missing_model_is_told_by_name() {
        let env = mac(approved(&[(404, "{}")]));
        let error = Llamacpp.sign_in_with(&env.ctx(), &fields("owner/nothing"));
        assert!(error.err().is_some_and(|e| e.contains("owner/nothing")));
        let none = Llamacpp.sign_in_with(&env.ctx(), &fields(""));
        assert!(none.is_err());
    }

    #[test]
    fn the_catalog_shows_the_installed_models_first_then_progress_and_failures() {
        let mut building = item("o--B--Q8_0", "installing", &[]);
        (building.received, building.total) = (25, Some(100));
        let mut failed = item("o--X--Q4_0", "failed", &[]);
        failed.reason = Some("Could not install o--X--Q4_0: its checksum is wrong".to_string());
        let models = page(
            &mac(FakeHost::default()),
            &[
                building,
                item(
                    "o--M--Q4_K_M",
                    "installed",
                    &["M.Q4_K_M.gguf", "M.mmproj-f16.gguf"],
                ),
                item(
                    "o--S--Q8_0",
                    "installed",
                    &["S-00002-of-00002.gguf", "S-00001-of-00002.gguf"],
                ),
                failed,
                item("o--E--Q4_0", "installed", &["README.md"]),
            ],
        );
        let shown: Vec<(&str, &str)> = models
            .iter()
            .map(|m| (m.id.as_str(), m.label.as_str()))
            .collect();
        assert_eq!(
            shown,
            vec![
                ("llamacpp-local:o--M--Q4_K_M", "M Q4_K_M"),
                ("llamacpp-local:o--S--Q8_0", "S Q8_0"),
                ("llamacpp-local:o--B--Q8_0", "B Q8_0 (25%)"),
                (
                    "llamacpp-local:o--X--Q4_0",
                    "X Q4_0 (Could not install o--X--Q4_0: its checksum is wrong)"
                ),
            ]
        );
        assert_eq!(models[0].window, Some(65_536));
    }

    #[test]
    fn a_tier_declared_light_takes_the_lightest_installed_model_and_the_others_the_heaviest() {
        let sized = |name: &str, files: &[(&str, u64)], state: &str| {
            let mut made = item(name, state, &[]);
            made.files = files
                .iter()
                .map(|(path, bytes)| Stored {
                    path: (*path).to_string(),
                    bytes: *bytes,
                })
                .collect();
            made
        };
        let env = mac(FakeHost::default());
        let models = page(
            &env,
            &[
                sized(
                    "o--Big--Q4_0",
                    &[
                        ("Big-00001-of-00002.gguf", 40),
                        ("Big-00002-of-00002.gguf", 40),
                        ("Big.mmproj-f16.gguf", 900),
                    ],
                    "installed",
                ),
                sized("o--Mid--Q4_K_M", &[("Mid.Q4_K_M.gguf", 50)], "installed"),
                sized("o--Tiny--Q4_K_M", &[("Tiny.Q4_K_M.gguf", 5)], "installed"),
                sized("o--Huge--Q8_0", &[], "installing"),
            ],
        );
        let big = models.iter().find(|m| m.id.ends_with("o--Big--Q4_0"));
        assert_eq!(
            big.and_then(|m| m.capabilities.as_ref())
                .and_then(|c| c.bytes),
            Some(80)
        );
        assert_eq!(
            Llamacpp.tier_model("light", &models).as_deref(),
            Some("llamacpp-local:o--Tiny--Q4_K_M")
        );
        assert_eq!(
            Llamacpp.tier_model("", &models).as_deref(),
            Some("llamacpp-local:o--Big--Q4_0")
        );
        let mut downloading = item("o--A--Q4_0", "installing", &[]);
        (downloading.received, downloading.total) = (1, Some(9));
        assert_eq!(
            Llamacpp.tier_model("light", &page(&env, &[downloading])),
            None
        );
    }

    #[test]
    fn a_turn_carries_the_sampling_and_the_effort_switches_and_a_model_not_yet_downloaded_is_told()
    {
        let remote = Config {
            base_url: "http://10.0.0.9:8080/v1".to_string(),
            ..Config::default()
        };
        let env = mac(FakeHost::default());
        let sent = |effort: &str| {
            encode(
                &Llamacpp,
                &env,
                &turn_of("o--M--Q4_K_M", effort),
                None,
                &remote,
            )
            .unwrap_or_else(|e| panic!("{e}"))
        };
        let low = sent("low");
        assert_eq!(low.url, "http://10.0.0.9:8080/v1/chat/completions");
        assert_eq!(
            (low.body.number("temperature"), low.body.number("top_k")),
            (Some(0.6), Some(20.0))
        );
        assert_eq!(
            low.body.at("chat_template_kwargs").to_json(),
            r#"{"enable_thinking":true,"reasoning_effort":"low"}"#
        );
        assert_eq!(
            sent("high").body.at("chat_template_kwargs").to_json(),
            r#"{"enable_thinking":true,"reasoning_effort":"xhigh"}"#
        );
        assert_eq!(
            sent("none").body.at("chat_template_kwargs").to_json(),
            r#"{"enable_thinking":false}"#
        );
    }

    #[test]
    fn a_model_not_yet_downloaded_or_without_a_server_is_told() {
        let env = mac(FakeHost::default());
        let missing = encode(
            &Llamacpp,
            &env,
            &turn_of("o--M--Q4_K_M", "low"),
            None,
            &Config::default(),
        );
        assert!(missing.err().is_some_and(|e| e.contains("not downloaded")));
        let mut half = item("o--M--Q4_K_M", "installing", &[]);
        (half.received, half.total) = (1, Some(4));
        let downloading = mac(FakeHost::default().installed(vec![half]));
        let error = encode(
            &Llamacpp,
            &downloading,
            &turn_of("o--M--Q4_K_M", "low"),
            None,
            &Config::default(),
        );
        assert!(
            error
                .err()
                .is_some_and(|e| e.contains("(25%) is still downloading"))
        );
        let serverless = mac(FakeHost::default().installed(vec![item(
            "o--M--Q4_K_M",
            "installed",
            &["M.Q4_K_M.gguf"],
        )]));
        let error = encode(
            &Llamacpp,
            &serverless,
            &turn_of("o--M--Q4_K_M", "low"),
            None,
            &Config::default(),
        );
        assert!(
            error
                .err()
                .is_some_and(|e| e.contains("llama-server is not installed"))
        );
    }

    fn two(settings: &[(&str, &str)], now: i64) -> Env {
        let items = vec![
            item("o--M--Q4_K_M", "installed", &["M.Q4_K_M.gguf"]),
            item(
                "o--N--Q8_0",
                "installed",
                &["N-00001-of-00002.gguf", "N-00002-of-00002.gguf"],
            ),
        ];
        let mut all = vec![("server", "/fake/llama-server")];
        all.extend_from_slice(settings);
        env_on(
            FakeHost::default().installed(items).at(now),
            MAC.0,
            MAC.1,
            &all,
        )
    }

    fn ask(env: &Env, model: &str) -> Result<sdk::Request, String> {
        encode(
            &Llamacpp,
            env,
            &turn_of(model, "medium"),
            None,
            &Config::default(),
        )
    }

    #[test]
    fn a_turn_starts_the_server_for_its_model_on_a_free_port_and_the_next_model_takes_its_place() {
        let env = two(&[("gpu_layers", "99"), ("idle_minutes", "1")], 0);
        let sent = ask(&env, "llamacpp-local:o--M--Q4_K_M").unwrap_or_else(|e| panic!("{e}"));
        assert!(sent.url.starts_with("http://127.0.0.1:4000"));
        assert!(sent.url.ends_with("/v1/chat/completions"));
        let launch = env.host.started.borrow()[0].clone();
        assert_eq!(
            (launch.key.as_str(), launch.port, launch.idle_seconds),
            ("o--M--Q4_K_M", true, Some(60))
        );
        assert_eq!(
            launch.ready.map(|r| (r.http, r.seconds)),
            Some(("/health".to_string(), 600))
        );
        assert_eq!(launch.command, "/fake/llama-server");
        assert_eq!(
            launch.args,
            [
                "--model",
                "/data/plugins/provider/o--M--Q4_K_M/M.Q4_K_M.gguf",
                "--host",
                "127.0.0.1",
                "--port",
                "{port}",
                "--jinja",
                "--ctx-size",
                "65536",
                "--n-gpu-layers",
                "99",
            ]
        );
        let again = ask(&env, "o--M--Q4_K_M").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(again.url, sent.url);
        assert_eq!(env.host.started.borrow().len(), 1);
        let other = ask(&env, "o--N--Q8_0").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            *env.host.waited.borrow(),
            vec![("o--M--Q4_K_M".to_string(), 3000, 600_000)]
        );
        assert_ne!(other.url, sent.url);
        assert_eq!(
            env.host.started.borrow()[1].args[1],
            "/data/plugins/provider/o--N--Q8_0/N-00001-of-00002.gguf"
        );
        assert_eq!(env.host.running(), vec!["o--N--Q8_0"]);
    }

    #[test]
    fn a_turn_waits_for_the_other_model_to_end_its_answer_and_then_takes_its_place() {
        let env = two(&[], 0);
        ask(&env, "o--M--Q4_K_M").unwrap_or_else(|e| panic!("{e}"));
        env.host.busy.borrow_mut().push("o--M--Q4_K_M".to_string());
        env.host.finishes_in_time.set(true);
        assert!(ask(&env, "o--N--Q8_0").is_ok());
        assert_eq!(env.host.running(), vec!["o--N--Q8_0"]);
    }

    #[test]
    fn a_wait_that_ends_first_is_told_and_the_busy_model_keeps_answering() {
        let env = two(&[("busy_seconds", "0")], 0);
        ask(&env, "o--M--Q4_K_M").unwrap_or_else(|e| panic!("{e}"));
        env.host.busy.borrow_mut().push("o--M--Q4_K_M".to_string());
        let refused = ask(&env, "o--N--Q8_0");
        assert!(
            refused
                .err()
                .is_some_and(|e| e.contains("is still answering"))
        );
        assert_eq!(env.host.started.borrow().len(), 1);
        assert_eq!(env.host.running(), vec!["o--M--Q4_K_M"]);
    }

    #[test]
    fn together_both_models_answer_at_once_and_an_unused_one_still_gives_way() {
        let env = two(&[("when_busy", "together")], 0);
        ask(&env, "o--M--Q4_K_M").unwrap_or_else(|e| panic!("{e}"));
        env.host.busy.borrow_mut().push("o--M--Q4_K_M".to_string());
        assert!(ask(&env, "o--N--Q8_0").is_ok());
        let mut both = env.host.running();
        both.sort();
        assert_eq!(both, vec!["o--M--Q4_K_M", "o--N--Q8_0"]);
        let later = two(&[("when_busy", "together")], 10_000);
        ask(&later, "o--M--Q4_K_M").unwrap_or_else(|e| panic!("{e}"));
        later.host.used_at("o--M--Q4_K_M", 0);
        assert!(ask(&later, "o--N--Q8_0").is_ok());
        assert_eq!(later.host.running(), vec!["o--N--Q8_0"]);
    }

    #[test]
    fn a_host_that_does_not_list_processes_never_has_another_models_server_stopped() {
        let env = two(&[], 0);
        ask(&env, "o--M--Q4_K_M").unwrap_or_else(|e| panic!("{e}"));
        env.host.unlisted.set(true);
        assert!(ask(&env, "o--N--Q8_0").is_ok());
        assert!(env.host.waited.borrow().is_empty());
        let mut both = env.host.running();
        both.sort();
        assert_eq!(both, vec!["o--M--Q4_K_M", "o--N--Q8_0"]);
    }

    #[test]
    fn the_files_of_a_model_are_read_by_their_names() {
        assert_eq!(
            part_of("Big-Q8_0-00002-of-00002.gguf").map(|p| p.0),
            Some(2)
        );
        assert_eq!(part_of("Big-Q8_0.gguf"), None);
        assert_eq!(quant_of("M.Q4_K_M.gguf"), "Q4_K_M");
        assert_eq!(quant_of("Model-X-IQ4_XS.gguf"), "IQ4_XS");
        assert_eq!(quant_of("Q8_0/Big-Q8_0-00002-of-00002.gguf"), "Q8_0");
        assert_eq!(quant_of("model-bf16.gguf"), "BF16");
        assert_eq!(quant_of("plain.gguf"), "");
        assert_eq!(quant_of("ação-é.gguf"), "");
    }

    #[test]
    fn models_are_labelled_named_and_chosen_from_their_files() {
        let made = item(
            "o--S--Q8_0",
            "installed",
            &[
                "S-00002-of-00002.gguf",
                "S-00001-of-00002.gguf",
                "x.mmproj-f16.gguf",
            ],
        );
        assert_eq!(model_file(&made).as_deref(), Some("S-00001-of-00002.gguf"));
        assert_eq!(label_of(&made), "S Q8_0");
        assert_eq!(plain_part(".hidden name/é"), "_hidden_name_");
        let found = Found {
            repo: "o/Weird Repo".to_string(),
            files: vec![File {
                name: "dir/plain.gguf".to_string(),
                size: None,
                sha256: None,
            }],
        };
        assert_eq!(install_name(&found), "o--Weird_Repo--plain");
        assert_eq!(
            build_of(&Platform {
                os: "windows".to_string(),
                arch: "aarch64".to_string()
            }),
            "win-cpu-arm64"
        );
        let preferred = vec!["Q4_K_M".to_string(), "Q8_0".to_string()];
        let files = vec![
            File {
                name: "a.Q8_0.gguf".to_string(),
                size: None,
                sha256: None,
            },
            File {
                name: "b.Q3_K_S.gguf".to_string(),
                size: None,
                sha256: None,
            },
        ];
        assert_eq!(chosen(&files, None, &preferred)[0].name, "a.Q8_0.gguf");
        assert_eq!(chosen(&files, None, &[])[0].name, "a.Q8_0.gguf");
        assert!(chosen(&files, Some("q4_0"), &preferred).is_empty());
        assert_eq!(ID, "llamacpp-local");
    }

    #[test]
    fn a_model_on_this_machine_is_listed_resumed_and_removed() {
        let env = mac(FakeHost::default().installed(vec![
            item("llama-server", "installed", &["llama-b1/llama-server"]),
            item("o--A--Q4_0", "paused", &[]),
        ]));
        let shown = Llamacpp.locals(&env.ctx()).unwrap_or_default();
        assert_eq!(shown.len(), 1);
        assert_eq!(
            (
                shown[0].key.as_str(),
                shown[0].name.as_str(),
                shown[0].detail.as_str()
            ),
            ("o--A--Q4_0", "Q4_0", "o/A")
        );
        let files = siblings(&[("A.Q4_0.gguf", 4)]);
        let resume = mac(FakeHost::default()
            .reply(200, &files)
            .which("llama-server", "/bin/llama-server"));
        let config = Config {
            auth: Some(Tokens {
                access_token: "at".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        };
        assert!(
            Llamacpp
                .resume_local(&resume.ctx(), "o--A--Q4_0", &config)
                .is_ok()
        );
        assert_eq!(run_names(&resume), vec!["o--A--Q4_0"]);
        assert!(resume.host.opened.borrow().is_empty());
        let moved = mac(FakeHost::default().reply(200, &files));
        let error = Llamacpp.resume_local(&moved.ctx(), "o--A--Q8_0", &config);
        assert!(error.is_err());
        assert!(Llamacpp.remove_local(&env.ctx(), "o--A--Q4_0").is_ok());
        assert!(Llamacpp.remove_local(&env.ctx(), "o--A--Q4_0").is_err());
        let args = server_args(&env.ctx(), "/m.gguf");
        assert!(!args.contains(&"--n-gpu-layers".to_string()));
        assert_eq!(header(&[], "x"), None);
    }
}
