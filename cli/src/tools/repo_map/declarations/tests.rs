use super::*;

fn outline(path: &str, text: &str) -> Vec<(usize, String, String)> {
    extract(path, text)
        .into_iter()
        .map(|found| (found.line, found.text, found.name.unwrap_or_default()))
        .collect()
}

fn names(path: &str, text: &str) -> Vec<String> {
    extract(path, text)
        .into_iter()
        .filter_map(|found| found.name)
        .collect()
}

#[test]
fn java_gives_the_package_the_types_and_the_method_signatures() {
    let text = "package com.acme.orders;\n\nimport java.util.List;\n\n@Service\npublic class OrderService implements Orders {\n    private final Repo repo;\n\n    public OrderService(Repo repo) {\n        this.repo = repo;\n    }\n\n    @Override\n    public List<Order> find(String id) throws NotFound {\n        if (id == null) {\n            throw new NotFound(id);\n        }\n        return repo.find(id);\n    }\n\n    interface Port {\n        void save(Order order);\n    }\n}\n";
    assert_eq!(
        outline("OrderService.java", text),
        vec![
            (1, "package com.acme.orders;".into(), String::new()),
            (
                6,
                "public class OrderService implements Orders".into(),
                "OrderService".into()
            ),
            (
                9,
                "    public OrderService(Repo repo)".into(),
                "OrderService".into()
            ),
            (
                14,
                "    public List<Order> find(String id) throws NotFound".into(),
                "find".into()
            ),
            (21, "    interface Port".into(), "Port".into()),
            (22, "        void save(Order order);".into(), "save".into()),
        ]
    );
}

#[test]
fn java_comments_and_calls_are_not_declarations() {
    let text = "/*\n public class Hidden {\n */\n// void gone() {\nfoo(bar);\nString s = make(1);\n} else if (ready) {\n} catch (Exception e) {\n";
    assert!(names("A.java", text).is_empty());
}

#[test]
fn python_gives_classes_and_functions() {
    let text = "import os\n\nclass Repo(Base):\n    def find(self, id):\n        return None\n\nasync def main():\n    pass\n# def commented():\n";
    assert_eq!(
        outline("repo.py", text),
        vec![
            (3, "class Repo(Base):".into(), "Repo".into()),
            (4, "    def find(self, id):".into(), "find".into()),
            (7, "async def main():".into(), "main".into()),
        ]
    );
}

#[test]
fn typescript_gives_classes_functions_exports_and_cypress_commands() {
    let text = "export default class LoginPage {\n  private readonly url: string;\n  public async open(user: User): Promise<void> {\n    cy.visit(this.url);\n  }\n}\nexport function login(name: string) {\n}\nexport const API = '/api';\nconst helper = (a) => a;\nexport interface Props {\n}\ntype Id = string;\nCypress.Commands.add('loginAs', (role) => {\n});\n";
    assert_eq!(
        names("login.cy.ts", text),
        vec![
            "LoginPage",
            "open",
            "login",
            "API",
            "helper",
            "Props",
            "Id",
            "loginAs"
        ]
    );
}

#[test]
fn rust_gives_items_shows_impls_without_a_name_and_stops_at_the_tests() {
    let text = "pub struct Grep;\n\nimpl Tool for Grep {\n    fn name(&self) -> &'static str {\n        \"grep\"\n    }\n}\n\nimpl<T: Clone> Stack<T> {\n}\npub(crate) async fn run() {}\npub enum Kind {}\npub trait Port {}\n\n#[cfg(test)]\nmod tests {\n    fn hidden() {}\n}\n";
    assert_eq!(
        names("grep.rs", text),
        vec!["Grep", "name", "run", "Kind", "Port"]
    );
    assert_eq!(extract("grep.rs", text)[1].text, "impl Tool for Grep");
    assert_eq!(extract("grep.rs", text).len(), 7);
}

#[test]
fn other_files_have_no_declarations() {
    assert!(!supported("README.md"));
    assert!(supported("src/App.tsx"));
    assert!(extract("pom.xml", "<project/>").is_empty());
}

#[test]
fn long_signatures_are_cut() {
    let long = format!("def f({}):", "a, ".repeat(100));
    let found = extract("x.py", &long);
    assert!(found[0].text.ends_with("..."));
    assert!(found[0].text.chars().count() <= MAX_SIGNATURE + 3);
}
