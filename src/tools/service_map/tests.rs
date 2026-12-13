use super::ServiceMap;
use super::found::Kind;
use super::routes::scan;
use sdk::Tool;
use testkit::{Rig, args};

fn exposed(path: &str, text: &str) -> Vec<(Kind, &'static str, String)> {
    scan(path, text)
        .into_iter()
        .map(|found| (found.kind, found.method, found.name))
        .collect()
}

fn route(method: &'static str, path: &str) -> (Kind, &'static str, String) {
    (Kind::Exposes, method, path.to_string())
}

#[test]
fn spring_routes_join_the_class_prefix_and_a_feign_client_is_a_call() {
    let controller = "@RestController\n@RequestMapping(\"/api/orders\")\npublic class OrderController {\n    @GetMapping(\"/{id}\")\n    public Order find(@PathVariable long id) {}\n    @PostMapping\n    public Order create() {}\n    @RequestMapping(value = \"/{id}/cancel\", method = RequestMethod.PUT)\n    public void cancel() {}\n}\n";
    assert_eq!(
        exposed("OrderController.java", controller),
        vec![
            route("GET", "/api/orders/*"),
            route("POST", "/api/orders"),
            route("PUT", "/api/orders/*/cancel")
        ]
    );
    let feign = "@FeignClient(name = \"customers\")\npublic interface Customers {\n    @GetMapping(\"/customers/{id}\")\n    Customer find(long id);\n}\n";
    assert_eq!(
        exposed("Customers.java", feign),
        vec![(Kind::Calls, "GET", "/customers/*".into())]
    );
}

#[test]
fn kotlin_spring_controllers_and_ktor_routing_blocks() {
    let controller = "@RestController\n@RequestMapping(\"/api/carts\")\nclass CartController(private val carts: Carts) {\n    @GetMapping(\"/{id}\")\n    fun find(@PathVariable id: Long) = carts.find(id)\n}\n";
    assert_eq!(
        exposed("CartController.kt", controller),
        vec![route("GET", "/api/carts/*")]
    );
    let ktor = "fun Application.module() {\n    routing {\n        get(\"/health\") { call.respond(OK) }\n        route(\"/api\") {\n            route(\"/stock\") {\n                get(\"/{sku}\") {\n                    call.respond(stock)\n                }\n                put { }\n            }\n            post(\"/reserve\") { }\n        }\n    }\n}\n";
    assert_eq!(
        exposed("Routing.kt", ktor),
        vec![
            route("GET", "/health"),
            route("GET", "/api/stock/*"),
            route("POST", "/api/reserve")
        ]
    );
}

#[test]
fn aspnet_controllers_minimal_apis_and_refit_clients() {
    let controller = "[ApiController]\n[Route(\"api/[controller]\")]\npublic class InvoicesController : ControllerBase\n{\n    [HttpGet(\"{id:int}\")]\n    public IActionResult Get(int id) => Ok();\n    [Route(\"{id}/void\")]\n    [HttpPost]\n    public IActionResult Void(int id) => Ok();\n    [Route(\"~/health\")]\n    public IActionResult Health() => Ok();\n}\n";
    assert_eq!(
        exposed("InvoicesController.cs", controller),
        vec![
            route("GET", "/api/invoices/*"),
            route("POST", "/api/invoices/*/void"),
            route("ANY", "/health")
        ]
    );
    let minimal = "var app = builder.Build();\napp.MapGet(\"/receipts/{id}\", (int id) => Results.Ok());\npublic interface IOrders\n{\n    [Get(\"/api/orders/{id}\")]\n    Task<Order> Find(int id);\n}\n";
    assert_eq!(
        exposed("Program.cs", minimal),
        vec![
            route("GET", "/receipts/*"),
            (Kind::Calls, "GET", "/api/orders/*".into())
        ]
    );
}

#[test]
fn nest_express_fastapi_flask_go_and_rust_routes() {
    let nest = "@Controller('carts')\nexport class CartsController {\n  @Get(':id')\n  find() {}\n  @Post()\n  add() {}\n}\n";
    assert_eq!(
        exposed("carts.controller.ts", nest),
        vec![route("GET", "/carts/*"), route("POST", "/carts")]
    );
    let express = "const router = express.Router();\nrouter.get('/stock/:sku', handler);\napp.post(\"/stock\", create);\nlogger.get('x');\n";
    assert_eq!(
        exposed("stock.js", express),
        vec![route("GET", "/stock/*"), route("POST", "/stock")]
    );
    let fastapi = "router = APIRouter(prefix=\"/payments\")\n@router.get(\"\")\ndef listed(): ...\n@router.get(\"/{payment_id}\")\nasync def find(payment_id: int): ...\n@app.route(\"/refunds/<int:id>\", methods=[\"POST\"])\ndef refund(id): ...\n";
    assert_eq!(
        exposed("payments.py", fastapi),
        vec![
            route("GET", "/payments"),
            route("GET", "/payments/*"),
            route("ANY", "/payments/refunds/*")
        ]
    );
    let go = "mux.HandleFunc(\"GET /shipments/{id}\", find)\nr.POST(\"/shipments\", create)\nresp, err := http.Get(\"http://orders/x\")\n";
    assert_eq!(
        exposed("main.go", go),
        vec![route("GET", "/shipments/*"), route("POST", "/shipments")]
    );
    let rust = "#[get(\"/audits/{id}\")]\nasync fn find() {}\nlet app = Router::new().route(\"/audits\", post(create));\n";
    assert_eq!(
        exposed("main.rs", rust),
        vec![route("GET", "/audits/*"), route("POST", "/audits")]
    );
}

fn workspace() -> Rig {
    Rig::new()
        .with_file("/work/orders-service/.git", "gitdir: x")
        .with_file(
            "/work/orders-service/src/main/java/acme/OrderController.java",
            "@RestController\n@RequestMapping(\"/orders\")\npublic class OrderController {\n    @GetMapping(\"/{id}\")\n    public Order find(long id) {}\n    public void paid() { kafkaTemplate.send(\"${app.topics.paid}\", event); }\n}\npublic record OrderPaidEvent(long id) {}\n",
        )
        .with_file("/work/orders-service/src/main/resources/application.yml", "app:\n  topics:\n    paid: order-paid\n")
        .with_file("/work/orders-service/src/test/java/acme/OrderControllerTest.java", "restTemplate.getForObject(\"/invoices/1\", X.class);\n")
        .with_file("/work/billing/.git", "gitdir: x")
        .with_file(
            "/work/billing/Consumers/OrderPaidConsumer.cs",
            "[KafkaConsumer]\npublic class OrderPaid\n{\n    @KafkaListener(topics = \"order-paid\")\n    public record OrderPaidEvent(long Id);\n}\n",
        )
        .with_file("/work/billing/appsettings.json", "{ \"Orders\": { \"BaseUrl\": \"http://orders-service:8080\" } }\n")
        .with_file("/work/web/.git", "gitdir: x")
        .with_file("/work/web/src/api.ts", "export const order = (id) => fetch(`${API_URL}/orders/${id}`);\nexport const pay = () => axios.post('/payments', body);\n")
        .with_file("/work/web/node_modules/lib/index.js", "app.get('/hidden', h);\n")
}

#[test]
fn the_workspace_map_connects_repositories_and_marks_each_link() {
    let out = ServiceMap.run(&workspace().ctx(), &args("{}")).unwrap();
    assert!(out.contains("current: 3 repositories"), "{out}");
    assert!(
        out.contains("- orders-service (Java): exposes 1 routes, calls 0, publishes 1, consumes 0"),
        "{out}"
    );
    assert!(out.contains("- web -> orders-service: GET /orders/* [read] web/src/api.ts:1 -> orders-service/src/main/java/acme/OrderController.java:4"), "{out}");
    assert!(
        out.contains("- orders-service -> billing: order-paid [read]"),
        "{out}"
    );
    assert!(out.contains("- billing -> orders-service: address orders-service [inferred] billing/appsettings.json:1"), "{out}");
    assert!(
        out.contains("- POST /payments at web/src/api.ts:2"),
        "{out}"
    );
    assert!(
        out.contains("OrderPaidEvent declared in billing, orders-service [inferred]"),
        "{out}"
    );
    assert!(
        !out.contains("/invoices") && !out.contains("/hidden"),
        "{out}"
    );
}

#[test]
fn one_repository_shows_in_full_and_an_unknown_one_names_the_others() {
    let rig = workspace();
    let out = ServiceMap
        .run(&rig.ctx(), &args(r#"{"repository":"orders"}"#))
        .unwrap();
    assert!(out.contains("orders-service exposes\n- GET /orders/* at orders-service/src/main/java/acme/OrderController.java:4"), "{out}");
    assert!(
        out.contains("orders-service publishes\n- order-paid at"),
        "{out}"
    );
    assert!(!out.contains("- web (JavaScript/TypeScript)"), "{out}");
    let missing = ServiceMap
        .run(&rig.ctx(), &args(r#"{"repository":"stock"}"#))
        .unwrap_err();
    assert_eq!(
        missing,
        "no repository named stock; the workspace holds billing, orders-service, web"
    );
}

#[test]
fn a_single_repository_or_a_plain_folder_is_one_application_and_the_answer_fits() {
    let rig = Rig::new()
        .with_file("/work/.git", "gitdir: x")
        .with_file("/work/app.py", "@app.get(\"/ping\")\ndef ping(): ...\n");
    let out = ServiceMap.run(&rig.ctx(), &args("{}")).unwrap();
    assert!(
        out.contains("current: 1 repositories")
            && out.contains("- work (Python): exposes 1 routes"),
        "{out}"
    );
    let mut big = Rig::new();
    for index in 0..60 {
        big = big
            .with_file(&format!("/work/svc{index}/.git"), "x")
            .with_file(
                &format!("/work/svc{index}/main.go"),
                &format!("r.GET(\"/thing{index}\", h)\n"),
            );
    }
    let out = ServiceMap
        .run(&big.ctx(), &args(r#"{"tokens":500}"#))
        .unwrap();
    assert!(
        out.len() <= 2_000 + 120 && out.ends_with("or a larger tokens."),
        "{out}"
    );
    assert!(ServiceMap.read_only());
    assert_eq!(ServiceMap.paths(&args(r#"{"folder":"x"}"#)), vec!["x"]);
}
