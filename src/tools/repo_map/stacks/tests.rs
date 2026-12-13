use super::super::declarations::extract;

fn names(path: &str, text: &str) -> Vec<String> {
    extract(path, text)
        .into_iter()
        .filter_map(|found| found.name)
        .collect()
}

#[test]
fn go_gives_the_package_types_functions_and_methods_on_a_receiver() {
    let text = "package orders\n\nimport \"net/http\"\n\ntype Order struct {\n\tID string\n}\n\ntype Store interface {\n\tFind(id string) (Order, error)\n}\n\nfunc NewHandler(store Store) http.Handler {\n\treturn nil\n}\n\nfunc (h *Handler) ServeHTTP(w http.ResponseWriter, r *http.Request) {\n\tif r == nil {\n\t}\n}\n// func Hidden() {}\n";
    assert_eq!(
        names("orders.go", text),
        vec!["Order", "Store", "NewHandler", "ServeHTTP"]
    );
    assert_eq!(extract("orders.go", text)[0].text, "package orders");
}

#[test]
fn kotlin_gives_types_objects_and_functions_with_receivers_and_generics() {
    let text = "package shop.orders\n\n@RestController\nclass OrderController(private val orders: Orders) {\n    @GetMapping(\"/{id}\")\n    suspend fun find(@PathVariable id: Long): Order = orders.find(id)\n    companion object {\n        const val NAME = \"orders\"\n    }\n}\n\ndata class OrderPlaced(val id: Long)\nsealed interface Event\nobject Registry\nfun <T> List<T>.second(): T = this[1]\nprivate fun String.slug() = lowercase()\nval funny = fun(x: Int) = x\n";
    assert_eq!(
        names("OrderController.kt", text),
        vec![
            "OrderController",
            "find",
            "OrderPlaced",
            "Event",
            "Registry",
            "second",
            "slug"
        ]
    );
    assert_eq!(
        extract("OrderController.kt", text)[0].text,
        "package shop.orders"
    );
}

#[test]
fn csharp_gives_types_and_methods_and_skips_attributes_and_statements() {
    let text = "namespace Billing.Api;\n\n[ApiController]\n[Route(\"api/invoices\")]\npublic sealed partial class InvoicesController : ControllerBase\n{\n    private readonly IInvoices invoices;\n\n    public InvoicesController(IInvoices invoices)\n    {\n        this.invoices = invoices;\n    }\n\n    [HttpGet(\"{id}\")]\n    public async Task<IActionResult> Get(int id)\n    {\n        var found = await invoices.Find(id);\n        if (found == null) return NotFound();\n        return Ok(found);\n    }\n}\n\npublic record InvoiceCreated(int Id);\ninternal interface IInvoices { }\npublic delegate void Notify(string message);\n";
    assert_eq!(
        names("InvoicesController.cs", text),
        vec![
            "InvoicesController",
            "InvoicesController",
            "Get",
            "InvoiceCreated",
            "IInvoices",
            "Notify"
        ]
    );
    assert_eq!(
        extract("InvoicesController.cs", text)[0].text,
        "namespace Billing.Api;"
    );
}
