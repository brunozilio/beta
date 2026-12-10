import Foundation

@MainActor
enum DemoData {
    private static let computer = Computer(host: "192.168.1.20", port: 47476, name: "MacBook · super-ui", lastSeen: .now)
    private static let sessionID = "s1"

    static func remote(openSession: Bool) -> RemoteModel {
        var state = RemoteState()
        state.apply(.sessions(sessionList), at: .now)
        if openSession {
            state.open(sessionID)
            let start = Date.now.addingTimeInterval(-180)
            for (offset, message) in conversation {
                state.apply(.session(sessionID, message), at: start.addingTimeInterval(offset))
            }
        }
        return RemoteModel(demo: computer, state: state)
    }

    private static var sessionList: SessionList {
        SessionList(
            sessions: [
                SessionSummary(id: "s1", title: "Speed up the session list", workspace: "/Users/bruno/Documents/clavix-recuperado/super-ui", model: "claude-opus-5-5", busy: true, origin: "terminal"),
                SessionSummary(id: "s2", title: "Write the release notes", workspace: "/Users/bruno/Documents/notes", model: "claude-sonnet-4-5", busy: false, origin: "phone"),
                SessionSummary(id: "s3", title: "", workspace: "/Users/bruno/Documents/clavix-recuperado/api-gateway", model: "claude-opus-5-5", busy: false, origin: "phone"),
            ],
            workspaces: [
                "/Users/bruno/Documents/clavix-recuperado/super-ui",
                "/Users/bruno/Documents/notes",
                "/Users/bruno/Documents/clavix-recuperado/api-gateway",
            ]
        )
    }

    private static var conversation: [(TimeInterval, SessionMessage)] {
        [
            (0, .hello(Hello(
                info: SessionInfo(name: computer.name, workspace: "/Users/bruno/Documents/clavix-recuperado/super-ui", title: "Speed up the session list", model: "claude-opus-5-5", mode: "default", context: 42),
                busy: true,
                items: [],
                pending: []
            ))),
            (0, .event(.user("Why is the session list slow? Summarize the hot paths."))),
            (1, .event(.thinking("The list loads every session file eagerly. I should find the loader and check how often it runs."))),
            (7, .event(.call(id: 1, name: "bash", args: .object(["command": .string("rg -n \"fn load_sessions\" crates"), "description": .string("Find the session loader")]), preview: nil))),
            (8, .event(.result(id: 1, ok: true, text: "crates/store/src/lib.rs:42:pub fn load_sessions(dir: &Path) -> Result<Vec<Session>>\ncrates/tui/src/history.rs:88:    let sessions = store::load_sessions(&home)?;", preview: nil))),
            (9, .event(.call(id: 2, name: "read", args: .object(["path": .string("crates/store/src/cache.rs")]), preview: nil))),
            (9, .event(.result(id: 2, ok: false, text: "No such file or directory (os error 2)", preview: nil))),
            (10, .event(.text("Found it. `load_sessions` parses **every** transcript on each keystroke.\n\n| Path | Calls | Time |\n|---|---|---|\n| `load_sessions` | 120 | 840 ms |\n| `parse_header` | 4 800 | 310 ms |\n\nA header-only read fixes most of it:\n\n```rust\nlet header = read_header(&path)?;\n```"))),
            (12, .event(.call(id: 3, name: "edit", args: .object(["path": .string("crates/store/src/lib.rs")]), preview: "--- a/crates/store/src/lib.rs\n+++ b/crates/store/src/lib.rs\n@@ -42,3 +42,3 @@\n pub fn load_sessions(dir: &Path) -> Result<Vec<Session>> {\n-    let all = read_all(dir)?;\n+    let all = read_headers(dir)?;\n     Ok(all)"))),
            (13, .event(.result(id: 3, ok: true, text: "Edited crates/store/src/lib.rs", preview: nil))),
            (14, .event(.agentStart(id: "explore-1", agent: "explore", label: "map-callers", prompt: "Find every caller of load_sessions and report which ones run on the UI thread."))),
            (20, .event(.agentStep(id: "explore-1", step: "Grep load_sessions", tokens: 12840))),
            (21, .event(.note("Agent \"lint\" finished"))),
            (22, .event(.tasks([
                TaskEntry(content: "Find the session loader", status: .finished),
                TaskEntry(content: "Read headers only", status: .running),
                TaskEntry(content: "Run the store tests", status: .pending),
            ]))),
            (23, .approve(Approval(id: 7, tool: "bash", args: .object(["command": .string("cargo test -p store"), "description": .string("Run the store tests")]), preview: nil))),
        ]
    }
}
