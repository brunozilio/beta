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
