import Foundation

struct DemoSetup: Equatable, Sendable {
    var openSession = true
    var busy = true
    var approval = false
    var panel = false
    var queue = false
    var scene = DemoScene.chat

    static func from(_ arguments: [String]) -> DemoSetup? {
        guard let flag = arguments.first(where: { $0.hasPrefix("-demo") }) else { return nil }
        var setup = DemoSetup()
        switch flag {
        case "-demo-list": setup.openSession = false
        case "-demo-idle": setup.busy = false
        case "-demo-approval": setup.approval = true
        case "-demo-panel": setup.panel = true
        case "-demo-queue": setup.queue = true
        default: setup.scene = DemoScene(rawValue: String(flag.dropFirst("-demo-".count))) ?? .chat
        }
        return setup
    }
}

@MainActor
enum DemoData {
    private static let computer = Computer(host: "192.168.1.20", port: 47476, name: "192.168.1.20", lastSeen: .now)
    private static let sessionID = "s1"
    private static let workspace = "/Users/bruno/Documents/clavix-recuperado/super-ui"

    static func remote(_ setup: DemoSetup) -> RemoteModel {
        var state = RemoteState()
        state.apply(.sessions(sessionList), at: .now)
        if setup.openSession {
            state.open(sessionID)
            let start = Date.now.addingTimeInterval(-300)
            for (offset, message) in conversation(setup) {
                state.apply(.session(sessionID, message), at: start.addingTimeInterval(offset))
            }
        }
        return RemoteModel(demo: computer, state: state)
    }

    private static var sessionList: SessionList {
        SessionList(
            computer: "MacBook Pro de Bruno",
            sessions: [
                SessionSummary(id: "s1", title: "Deliver shell-hygiene", workspace: workspace, model: "claude-opus-5-5", state: .working, origin: "terminal"),
                SessionSummary(id: "s2", title: "Remote control for the phone", workspace: workspace, model: "claude-opus-5-5", state: .waiting, origin: "terminal"),
                SessionSummary(id: "s3", title: "Write the release notes", workspace: "/Users/bruno/Documents/notes", model: "claude-sonnet-4-5", state: .idle, origin: "phone"),
                SessionSummary(id: "s4", title: "", workspace: "/Users/bruno/Documents/clavix-recuperado/api-gateway", model: "claude-opus-5-5", state: .working, origin: "phone"),
                SessionSummary(id: "s5", title: "Kiro cache points", workspace: workspace, model: "claude-opus-5-5", state: .idle, origin: "terminal"),
            ],
            workspaces: [workspace, "/Users/bruno/Documents/notes", "/Users/bruno/Documents/clavix-recuperado/api-gateway"]
        )
    }

    private static var menu: SlashMenu {
        SlashMenu(
            commands: [
                MenuEntry(name: "advisor", description: "let a stronger model review the work"),
                MenuEntry(name: "btw", description: "ask a side question without tools"),
                MenuEntry(name: "clear", description: "start a new conversation"),
                MenuEntry(name: "compact", description: "summarize the conversation to free context"),
                MenuEntry(name: "context", description: "show what fills the context window"),
                MenuEntry(name: "effort", description: "choose how hard the model thinks"),
                MenuEntry(name: "model", description: "choose the main model, or the small or large one"),
                MenuEntry(name: "recap", description: "recap the session so far"),
                MenuEntry(name: "rename", description: "rename this conversation"),
                MenuEntry(name: "resume", description: "resume an earlier conversation"),
                MenuEntry(name: "status", description: "usage, limits and settings"),
                MenuEntry(name: "tasks", description: "background shells and agents"),
            ],
            arguments: [
                MenuArguments(command: "model", entries: [
                    MenuEntry(name: "claude-opus-5-5", description: ""),
                    MenuEntry(name: "claude-fable-5-2", description: ""),
                    MenuEntry(name: "claude-sonnet-5-5", description: ""),
                    MenuEntry(name: "claude-haiku-4-5", description: ""),
                ]),
                MenuArguments(command: "effort", entries: ["low", "medium", "high", "xhigh", "max"].map { MenuEntry(name: $0, description: "") }),
                MenuArguments(command: "mode", entries: [
                    MenuEntry(name: "default", description: "Asks before edits and most commands"),
                    MenuEntry(name: "acceptEdits", description: "Edits project files without asking"),
                    MenuEntry(name: "plan", description: "Explores and presents a plan before editing"),
                    MenuEntry(name: "auto", description: "Runs what it judges lower-risk, asks for the rest"),
                ]),
            ]
        )
    }

    private static let bashArgs: JSONValue = .object([
        "command": .string("git fetch && git rebase origin/main\nmake check\ngit push origin HEAD:main"),
        "description": .string("Rebase, check and deliver shell-hygiene"),
    ])

    private static let diff = "--- a/src/tools/environment.rs\n+++ b/src/tools/environment.rs\n@@ -12,3 +12,4 @@\n pub const PASSED: &[&str] = &[\n-    \"PATH\", \"HOME\",\n+    \"PATH\", \"HOME\", \"LANG\",\n+    \"TERM\",\n ];"

    private static func conversation(_ setup: DemoSetup) -> [(TimeInterval, SessionMessage)] {
        var messages: [(TimeInterval, SessionMessage)] = [
            (0, .hello(Hello(
                info: SessionInfo(name: "super-ui", workspace: workspace, title: "Deliver shell-hygiene", model: "claude-opus-5-5", effort: "high", mode: "default", context: 60),
                busy: true,
                items: [],
                pending: [],
                menu: menu,
                modes: ["default", "acceptEdits", "plan", "auto"],
                queue: []
            ))),
            (0, .event(.user("Rebase shell-hygiene on main, run make check and deliver it.\nKeep the env allowlist from settings.json and tell me what changed.", files: ["/Users/bruno/.claude/settings.json"]))),
            (1, .event(.thinking("The branch is behind main. Rebase first, then make check, then fast-forward main."))),
            (4, .event(.text("Rebasing the branch on `main` and running the checks before delivering."))),
            (5, .event(.call(id: 1, name: "bash", args: bashArgs, preview: nil))),
            (40, .event(.result(id: 1, ok: true, text: "Successfully rebased and updated refs/heads/shell-hygiene.\ntest result: ok. 412 passed; 0 failed; 0 ignored\nTo github.com:bruno/super-ui.git\n   4f1c2e9..a83b7d1  HEAD -> main", preview: nil))),
            (41, .event(.call(id: 2, name: "read", args: .object(["path": .string("crates/local/src/cache.rs")]), preview: nil))),
            (41, .event(.result(id: 2, ok: false, text: "No such file or directory (os error 2)", preview: nil))),
            (42, .event(.call(id: 3, name: "edit_file", args: .object(["path": .string("src/tools/environment.rs")]), preview: diff))),
            (43, .event(.result(id: 3, ok: true, text: "Edited src/tools/environment.rs", preview: nil))),
            (44, .event(.agentStart(id: "general-purpose-1", agent: "general-purpose", label: "Shell env allowlist and output cuts", prompt: "Check that every command starts from the cleared environment and that output is cut at 30,000 characters."))),
            (50, .event(.agentDone(id: "general-purpose-1", ok: true, text: "The allowlist covers PATH, HOME, LANG and TERM; `bash` cuts at 30,000 characters and keeps the middle errors."))),
            (50, .event(.note("Agent \"Shell env allowlist and output cuts\" finished"))),
            (52, .event(.text("Delivered. `main` is at **a83b7d1**:\n\n| Check | Result |\n|---|---|\n| fmt | ok |\n| clippy | ok |\n| tests | 412 passed |"))),
            (60, .status(Status(mode: "auto"))),
            (120, .event(.user("Before closing, map who calls the remote link from the UI thread."))),
            (122, .event(.thinking("An explore agent can search while I check the link module."))),
            (125, .event(.agentStart(id: "explore-1", agent: "explore", label: "Map remote callers", prompt: "Find every caller of the remote link and list the ones on the UI thread."))),
            (126, .event(.agentStep(id: "explore-1", step: "Grep Link::send", tokens: 9200))),
            (127, .event(.agentResult(id: "explore-1", ok: true, text: "crates/cli/src/screen/mod.rs:88  remote.send(line)\ncrates/cli/src/app/phone.rs:41  link.send(status)"))),
            (127, .event(.agentText(id: "explore-1", text: "Two hits. Checking which thread each runs on."))),
            (128, .event(.agentStep(id: "explore-1", step: "Read crates/cli/src/app/phone.rs", tokens: 3640))),
            (129, .event(.tasks([
                TaskEntry(content: "Rebase shell-hygiene on main", status: .finished),
                TaskEntry(content: "Run make check", status: .finished),
                TaskEntry(content: "Map remote callers", status: .running),
                TaskEntry(content: "Deliver", status: .pending),
            ]))),
        ]
        if setup.busy {
            messages.append((130, .event(.thinking("Reading the link module while the agent searches."))))
        } else {
            messages.append(contentsOf: [
                (140, .event(.agentDone(id: "explore-1", ok: true, text: "Two callers run on the UI thread: `Screen::remote` and `Phone::link`."))),
                (141, .event(.text("Two callers send on the UI thread: `Screen::remote` and `Phone::link`. Both only queue a line, so nothing blocks."))),
                (141, .event(.tasks([]))),
                (142, .busy(false)),
            ])
        }
        if setup.approval {
            messages.append((131, .approve(Approval(id: 7, tool: "bash", args: .object(["command": .string("git push origin HEAD:main"), "description": .string("Push the rebased branch to main")]), preview: nil))))
        }
        if setup.panel {
            messages.append((131, .panel(Panel(
                id: 9,
                title: "Context",
                lines: ["System prompt      4.2k    2%", "Tools             11.8k    6%", "Messages          98.1k   49%", "Free              86.0k   43%"],
                choices: ["Compact now", "Back"]
            ))))
        }
        if setup.queue {
            messages.append((131, .queue(["Also bump the version in Cargo.toml", "Then draft the release notes for 0.9"])))
            messages.append((131, .panel(Panel(id: 0, title: "Effort set to high"))))
        }
        return messages
    }
}
