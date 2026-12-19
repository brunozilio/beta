#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Exposes,
    Calls,
    Publishes,
    Consumes,
    Address,
    Contract,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub kind: Kind,
    pub method: &'static str,
    pub name: String,
    pub line: usize,
}

impl Found {
    pub fn new(kind: Kind, method: &'static str, name: String, line: usize) -> Found {
        Found {
            kind,
            method,
            name,
            line,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stack {
    Rust,
    Java,
    Kotlin,
    Script,
    Go,
    Python,
    Dotnet,
}

impl Stack {
    pub fn of(path: &str) -> Option<Stack> {
        match path.rsplit_once('.')?.1 {
            "rs" => Some(Stack::Rust),
            "java" => Some(Stack::Java),
            "kt" | "kts" => Some(Stack::Kotlin),
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => Some(Stack::Script),
            "go" => Some(Stack::Go),
            "py" => Some(Stack::Python),
            "cs" => Some(Stack::Dotnet),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Stack::Rust => "Rust",
            Stack::Java => "Java",
            Stack::Kotlin => "Kotlin",
            Stack::Script => "JavaScript/TypeScript",
            Stack::Go => "Go",
            Stack::Python => "Python",
            Stack::Dotnet => ".NET",
        }
    }
}
