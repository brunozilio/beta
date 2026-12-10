# Beta Remote

The iPhone client for beta's remote control. `/remote-control` in a beta terminal session starts a daemon on the computer and shows a QR code. The phone, on the same Wi-Fi or VPN, scans it and can then:

- see every session linked to that computer and start new ones in a recent or typed folder;
- follow an open session live: the streamed answer, thinking, tool calls with their input and output, diffs, subagents and their transcripts, the todo list;
- send messages and slash commands, pick the model, effort and permission mode, approve or deny tool calls, answer questions and command panels, interrupt.

SwiftUI only, iOS 17 or later, iPhone, no third-party packages.

## Pairing

1. Run `/remote-control` in beta on the computer.
2. In the app, tap **Scan QR code** and point the camera at the code. Scanning it with the system Camera also works, since the app registers the `beta://` scheme. **Enter link** takes the same link pasted as text.

The QR code holds the short link `beta://r?h=<ip>&p=<port>&k=<32 hex>`. The long form `beta://remote?host=<ip>&port=<port>&key=<32 hex>&name=<computer name>` is still accepted. The app checks the host, the port (1 to 65535) and the key (exactly 32 hexadecimal characters) before saving it. The key is kept in the Keychain. The host, port, name and last-seen time are kept in UserDefaults. The name shows the host until the daemon sends `computer` in its `sessions` message. Swipe a computer in the list to forget it.

## Screens

- **Computers**: the paired computers. Opens from the laptop button on the Sessions header.
- **Sessions**: the start screen once a computer is paired, styled after the extension's session history. Each row shows the title, the folder shortened with `~` and the state on the right: Working, Needs you or Idle. **New session** starts one in a folder. Swipe to end a session started from the phone.
- **Session**: the conversation, styled after the Claude Code extension for VS Code. The header shows the title, the lines added and removed by the session's edits, the session list (clock) and a new session. The person's last message stays pinned at the top while the reply scrolls under it. Below the input sit the queued messages and the toolbar: mention a file (`+`), the command palette (`/`), the context ring, the agents, the model and effort, the permission mode and send or stop.

Typing `/` opens the command palette above the input, filtered as you type. Picking a command fills `/name `; when the command has arguments the palette lists them, and picking one sends `/name argument`. The model chip opens the model list with an effort slider; picking sends `/model <id>` or `/effort <level>`. The mode chip lists the modes the session sent and sends `mode`.

## Design tokens

Measured from the extension's `webview/index.css` with the VS Code Dark Modern values. All of them live in `BetaRemote/Views/Common/Theme.swift`.

| Token | Value |
|---|---|
| page, editor, input | `#181818`, `#1F1F1F`, `#313131` |
| foreground, secondary | `#CCCCCC`, `#9D9D9D` |
| input border, inner border | `#3C3C3C`, white 10% |
| accent orange, clay, ivory | `#D97757`, `#C6613F`, `#FAF9F5` |
| stop and working border | `#E5534B` |
| dot success, failure, busy | `#74C991`, `#C74E39`, `#89D185` |
| warning text, background | `#E5A54B`, same at 14% |
| link and mention | `#4DAAFC` |
| focus (permission option, effort) | `#0078D4` |
| body, secondary, meta, mono | 13, 12, 11, 11 CSS px, times 14/13 and Dynamic Type |
| line spacing | 4 |
| radius small, tool, medium, large | 4, 5, 6, 8 |
| gutter, dot | 30, 7 |
| IN and OUT | 3 mono lines, then a fade |

## Protocol

One WebSocket per computer: `ws://<host>:<port>/remote?key=<key>`, JSON text frames. A wrong key gets HTTP 401 and the app asks for a new scan.

Daemon to app:

- `sessions` with `computer`, `workspaces` and `sessions`; each session has `id`, `title`, `workspace`, `model`, `busy`, `origin` and `state` (`working`, `waiting` or `idle`; without it, `busy` decides);
- `started`, `closed`, `error`;
- the messages of the open session, each carrying `session`; messages for any other session are ignored:
  - `hello`: `title`, `workspace`, `model`, `effort`, `mode`, `context`, `busy`, `items`, `pending` (approvals, questions and panels still open), `menu` (or null), `modes` and `queue`;
  - `event`, `busy`, `status` (`title`, `model`, `effort`, `mode`, `context`; a change of mode or model shows a "Switched to" divider), `approve`, `ask`, `settled`;
  - `menu`: `commands` and `arguments`, replacing the stored menu; the models are the entries of the `model` argument and the effort levels those of `effort`;
  - `queue`: `items`, the phone's messages still waiting for the session;
  - `panel`: `id`, `title`, `lines`, `choices` and `input` (null or `"text"`), only while a command sent from the phone runs. A panel with choices or text opens a sheet; id 0 is a note shown above the input.
- A `user` event may carry `files`, shown as chips on the message.
- A subagent's events (`agent_start`, `agent_step`, `agent_text`, `agent_result`, `agent_done`) carry its thread `id`; the app keeps each one's transcript, shows it from the agent's LOG row and offers Stop while it runs.

App to daemon: `open`, `start`, `end`, `send`, `answer`, `reply` (`id` and `choices`; an empty list closes a panel), `mode` (`mode`), `interrupt`, `stop_agent` (with the agent's `id`, stops that subagent alone).

The decoding lives in `BetaRemote/Model/ServerMessage.swift`, `SessionMessage.swift`, `Panel.swift` and `Event.swift`, the encoding in `ClientMessage.swift`. `RemoteState` routes daemon messages and `Timeline` applies a session's messages to the items shown. Both are pure and unit-tested.

Connection behaviour (`BetaRemote/Connection/Connection.swift`):

- reconnects with a backoff of 1, 2, 4, 8 and then 15 seconds, and reopens the open session afterwards;
- closes the socket in the background and reconnects on returning to the foreground;
- pings every 20 seconds;
- shows "Reconnecting…", then "Offline" with a Retry button;
- refuses a message typed while offline with a notice and keeps it in the box.

## Layout

| Folder | Holds |
|---|---|
| `BetaRemote/App` | entry point, `AppModel` (paired computers, the open connection), `RemoteModel` (one computer's connection and state), `RootView` |
| `BetaRemote/Model` | wire messages, timeline items, the `Timeline` and `RemoteState` reducers, slash completion, mentions, name helpers |
| `BetaRemote/Connection` | the WebSocket with reconnect and ping |
| `BetaRemote/Pairing` | link parsing, the computer store, the Keychain wrapper |
| `BetaRemote/Markdown` | a small block parser (headings, paragraphs, lists, fenced code, tables, quotes, rules) and its views; inline styles come from `AttributedString(markdown:)` |
| `BetaRemote/Views` | one view per component: timeline rows, tool calls, agents, thinking, approval, question and panel cards, composer, palette and menus, tasks, sessions, computers, scanner |
| `BetaRemote/Demo` | canned data for the `-demo` launch arguments, used for screenshots only |
| `BetaRemoteTests` | XCTest: reducers, routing, message coding, panels, link parsing, slash completion, Markdown parser, tool summaries |

## Build

`project.yml` is the source of truth. Regenerate the Xcode project after changing it or adding files:

```sh
cd mobile
xcodegen generate
xcodebuild -project BetaRemote.xcodeproj -scheme BetaRemote -destination 'generic/platform=iOS Simulator' build
xcodebuild test -project BetaRemote.xcodeproj -scheme BetaRemote -destination 'platform=iOS Simulator,name=iPhone 17'
```

## Install on an iPhone

Signing is automatic with team `F3BSQ3FZTF`. The device needs Developer Mode on.

```sh
cd mobile
xcodebuild -project BetaRemote.xcodeproj -scheme BetaRemote -destination 'generic/platform=iOS' -configuration Debug -derivedDataPath build -allowProvisioningUpdates build
xcrun devicectl list devices
xcrun devicectl device install app --device <device id> build/Build/Products/Debug-iphoneos/BetaRemote.app
```

## Demo

```sh
xcrun simctl launch booted ai.sofik.beta.remote -demo
```

None of these connects to anything:

| Argument | Shows |
|---|---|
| `-demo` | a working session |
| `-demo-idle` | the same session after it finished |
| `-demo-list` | the session list |
| `-demo-approval` | a pending approval |
| `-demo-panel` | a command panel sheet |
| `-demo-queue` | queued messages and a note |
| `-demo-palette`, `-demo-models`, `-demo-modes`, `-demo-agents`, `-demo-plus`, `-demo-mention` | the command palette, the model, mode, agent and add menus, a mention in the input |
