use super::declarations::{Name, leading, method, named};

const GO_KINDS: [&str; 2] = ["func", "type"];
const CSHARP_TYPES: [&str; 6] = ["class", "interface", "enum", "record", "struct", "delegate"];
const CSHARP_MODIFIERS: [&str; 16] = [
    "public",
    "internal",
    "protected",
    "private",
    "static",
    "sealed",
    "abstract",
    "partial",
    "readonly",
    "unsafe",
    "new",
    "file",
    "ref",
    "virtual",
    "override",
    "async",
];

pub fn go(line: &str) -> Option<Name> {
    if line.starts_with(char::is_whitespace) {
        return None;
    }
    let code = line.trim();
    if code.starts_with("package ") {
        return Some(None);
    }
    let (kind, rest) = code.split_once(' ')?;
    if !GO_KINDS.contains(&kind) {
        return None;
    }
    let rest = rest.trim_start();
    let rest = match rest.strip_prefix('(') {
        Some(receiver) => receiver.split_once(')')?.1.trim_start(),
        None => rest,
    };
    named(leading(rest))
}

pub fn csharp(line: &str) -> Option<Name> {
    let code = line.trim();
    if code.starts_with('[') {
        return None;
    }
    if let Some(rest) = code.strip_prefix("namespace ") {
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '.')
            .collect();
        return (!name.is_empty()).then_some(None);
    }
    let words: Vec<&str> = code.split_whitespace().collect();
    let typed = words.iter().position(|word| CSHARP_TYPES.contains(word));
    if let Some(at) = typed.filter(|at| {
        words[..*at]
            .iter()
            .all(|word| CSHARP_MODIFIERS.contains(word))
    }) {
        {
            let next = words.get(at + 1)?;
            let next = if words[at] == "delegate" {
                words.get(at + 2).unwrap_or(next)
            } else {
                next
            };
            return named(leading(next));
        }
    }
    named(method(code))
}

#[cfg(test)]
mod tests {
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
}
