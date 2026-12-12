use super::config::Properties;
use super::found::{Kind, Stack};
use super::link::Located;
use super::literal::{after, joined, literals, normalize};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Stack(Stack),
    Module(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mount {
    pub prefix: String,
    pub target: Target,
}

const CONTEXT: [&str; 4] = [
    "server.servlet.context-path",
    "server.servlet.contextPath",
    "spring.webflux.base-path",
    "server.context-path",
];
const GLOBAL: [(&str, Stack); 2] = [
    ("setGlobalPrefix(", Stack::Script),
    ("UsePathBase(", Stack::Dotnet),
];
const INCLUDED: [(&str, &str); 3] = [
    (".use(", ""),
    ("include_router(", "prefix="),
    ("register_blueprint(", "url_prefix="),
];
const SUFFIXES: [&str; 6] = ["router", "routes", "route", "controller", "blueprint", "bp"];

pub fn key(name: &str) -> Option<String> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let mut key = last.split('.').next().unwrap_or(last).to_ascii_lowercase();
    while let Some(cut) = SUFFIXES
        .iter()
        .find_map(|suffix| key.strip_suffix(suffix).filter(|rest| !rest.is_empty()))
    {
        key = cut.trim_end_matches(['_', '-']).to_string();
    }
    (!key.is_empty()).then_some(key)
}

fn ident(raw: &str) -> &str {
    let raw = raw.trim().trim_end_matches(')').trim();
    let end = raw
        .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$' || c == '.'))
        .unwrap_or(raw.len());
    &raw[..end]
}

fn word(code: &str, name: &str) -> bool {
    let inside = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    code.match_indices(name).any(|(at, _)| {
        !code[..at].chars().next_back().is_some_and(inside)
            && !code[at + name.len()..].chars().next().is_some_and(inside)
    })
}

fn module(text: &str, argument: &str) -> Option<String> {
    let argument = argument.trim();
    if argument.starts_with("require(") {
        return literals(argument)
            .into_iter()
            .next()
            .and_then(|path| key(&path));
    }
    let name = ident(argument);
    let base = name.split('.').next().unwrap_or(name);
    if base.is_empty() {
        return None;
    }
    let imported = text.lines().map(str::trim).find_map(|line| {
        let script = line.contains("require(") || line.starts_with("import ");
        if script && word(line, base) {
            return literals(line)
                .into_iter()
                .next()
                .and_then(|path| key(&path));
        }
        let from = line.strip_prefix("from ")?;
        let aliased = format!(" as {base}");
        word(line, base).then_some(())?;
        match line.contains(&aliased) {
            true => from
                .split_whitespace()
                .next()
                .and_then(|dotted| key(dotted.rsplit('.').next()?)),
            false => key(base),
        }
    });
    imported.or_else(|| key(base))
}

fn included(code: &str, marker: &str, keyword: &str, text: &str) -> Option<Mount> {
    let args = &code[code.find(marker)? + marker.len()..];
    let (prefix, argument) = match keyword {
        "" => {
            let first = args.trim_start();
            first.starts_with(['"', '\'', '`']).then_some(())?;
            let prefix = literals(first).into_iter().next()?;
            (prefix, args.split_once(',')?.1)
        }
        keyword => (after(args, keyword)?, args.split(',').next()?),
    };
    prefix.starts_with('/').then_some(())?;
    Some(Mount {
        prefix: normalize(&prefix),
        target: Target::Module(module(text, argument)?),
    })
}

pub fn read(text: &str) -> Vec<Mount> {
    let mut mounts = Vec::new();
    for code in text.lines().map(str::trim) {
        if code.starts_with("//") || code.starts_with('#') || code.starts_with('*') {
            continue;
        }
        for (marker, stack) in GLOBAL {
            if let Some(prefix) = code.contains(marker).then(|| after(code, marker)).flatten() {
                mounts.push(Mount {
                    prefix: normalize(&prefix),
                    target: Target::Stack(stack),
                });
            }
        }
        for (marker, keyword) in INCLUDED {
            if let Some(mount) = code
                .contains(marker)
                .then(|| included(code, marker, keyword, text))
                .flatten()
            {
                mounts.push(mount);
            }
        }
    }
    mounts
}

fn served(target: &Target, stack: Option<Stack>, file: &Option<String>) -> bool {
    match target {
        Target::Stack(Stack::Java) => matches!(stack, Some(Stack::Java | Stack::Kotlin)),
        Target::Stack(wanted) => stack == Some(*wanted),
        Target::Module(name) => file.as_ref() == Some(name),
    }
}

fn prefixed(prefix: &str, path: &str) -> String {
    let under = path == prefix || path.starts_with(&format!("{prefix}/"));
    match prefix == "/" || under {
        true => path.to_string(),
        false => joined(prefix, path),
    }
}

pub fn apply(located: &mut [Located], mut mounts: Vec<Mount>, properties: &Properties) {
    mounts.extend(CONTEXT.iter().filter_map(|name| {
        let prefix = properties.get(*name)?;
        prefix.starts_with('/').then(|| Mount {
            prefix: normalize(prefix),
            target: Target::Stack(Stack::Java),
        })
    }));
    if mounts.is_empty() {
        return;
    }
    for item in located
        .iter_mut()
        .filter(|item| item.found.kind == Kind::Exposes)
    {
        let stack = Stack::of(&item.file);
        let file = key(&item.file);
        let module = mounts.iter().find(|mount| {
            matches!(mount.target, Target::Module(_)) && served(&mount.target, stack, &file)
        });
        let global = mounts.iter().filter(|mount| {
            matches!(mount.target, Target::Stack(_)) && served(&mount.target, stack, &file)
        });
        for mount in module.into_iter().chain(global) {
            item.found.name = prefixed(&mount.prefix, &item.found.name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::found::Found;
    use super::*;

    fn exposed(file: &str, path: &str) -> Located {
        Located {
            repo: 0,
            file: file.into(),
            found: Found::new(Kind::Exposes, "GET", path.into(), 1),
        }
    }

    fn after_mounts(items: Vec<Located>, texts: &[&str], properties: &Properties) -> Vec<String> {
        let mut items = items;
        let mounts = texts.iter().flat_map(|text| read(text)).collect();
        apply(&mut items, mounts, properties);
        items.into_iter().map(|item| item.found.name).collect()
    }

    #[test]
    fn a_file_name_gives_the_module_it_mounts() {
        assert_eq!(key("src/routes/orders.routes.ts"), Some("orders".into()));
        assert_eq!(key("ordersRouter"), Some("orders".into()));
        assert_eq!(key("payments_router"), Some("payments".into()));
        assert_eq!(key("router"), Some("router".into()));
    }

    #[test]
    fn express_mounts_reach_the_router_they_name() {
        let app = "const orders = require('./routes/orders');\nimport { stockRouter } from './stock.router';\napp.use(express.json());\napp.use('/api/orders', orders);\napp.use('/inventory', stockRouter);\napp.use('/carts', require('./carts'));\n";
        let items = vec![
            exposed("web/routes/orders.js", "/:id"),
            exposed("web/stock.router.ts", "/items"),
            exposed("web/carts.js", "/"),
            exposed("web/health.js", "/health"),
        ];
        assert_eq!(
            after_mounts(items, &[app], &Properties::new()),
            vec!["/api/orders/*", "/inventory/items", "/carts", "/health"]
        );
    }

    #[test]
    fn python_routers_take_the_prefix_they_are_included_with() {
        let main = "from app.routers import orders\nfrom app.api.payments import router as pay\napp.include_router(orders.router, prefix=\"/v1\")\napp.include_router(pay, prefix='/v2')\napp.register_blueprint(users_bp, url_prefix='/users')\n";
        let items = vec![
            exposed("app/routers/orders.py", "/orders"),
            exposed("app/api/payments.py", "/payments"),
            exposed("app/users.py", "/"),
        ];
        assert_eq!(
            after_mounts(items, &[main], &Properties::new()),
            vec!["/v1/orders", "/v2/payments", "/users"]
        );
    }

    #[test]
    fn global_prefixes_and_the_context_path_cover_their_stack_once() {
        let nest = "app.setGlobalPrefix('api');\n";
        let dotnet = "app.UsePathBase(\"/billing\");\n";
        let mut properties = Properties::new();
        properties.insert("server.servlet.context-path".into(), "/shop".into());
        let items = vec![
            exposed("a/orders.controller.ts", "/orders"),
            exposed("a/api.controller.ts", "/api/x"),
            exposed("b/InvoicesController.cs", "/invoices"),
            exposed("c/Cart.java", "/carts"),
            exposed("d/main.go", "/go"),
        ];
        assert_eq!(
            after_mounts(items, &[nest, dotnet], &properties),
            vec![
                "/api/orders",
                "/api/x",
                "/billing/invoices",
                "/shop/carts",
                "/go"
            ]
        );
    }
}
