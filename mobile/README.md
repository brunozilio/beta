# Beta Remote

The iPhone client for beta's remote control. `/remote-control` in a beta terminal session starts a daemon on the computer and shows a QR code. The phone, on the same Wi-Fi or VPN, scans it and can then:

- see every session linked to that computer and start new ones in a recent or typed folder;
- follow an open session live: the streamed answer, thinking, tool calls with their input and output, diffs, subagents, the todo list;
- send messages and slash commands, approve or deny tool calls, answer questions, interrupt.

SwiftUI only, iOS 17 or later, iPhone, no third-party packages.

## Pairing

1. Run `/remote-control` in beta on the computer.
2. In the app, tap **Scan QR code** and point the camera at the code. Scanning it with the system Camera also works, since the app registers the `beta://` scheme. **Enter link** takes the same link pasted as text.

The link is `beta://remote?host=<ip>&port=<port>&key=<32 hex>&name=<computer name>`. The app checks the host, the port (1 to 65535) and the key (exactly 32 hexadecimal characters) before saving it. The key is kept in the Keychain. The host, port, name and last-seen time are kept in UserDefaults. Swipe a computer in the list to forget it.

## Screens

- **Computers**: the paired computers. Opens from the clock button.
- **Sessions**: the start screen once a computer is paired. Shows title, folder, a busy indicator, where the session started (terminal or phone) and the model. **New session** starts one in a folder. Swipe to end a session started from the phone.
- **Session**: the conversation, styled after the Claude Code extension for VS Code. The back chevron returns to the list.

## Protocol

One WebSocket per computer: `ws://<host>:<port>/remote?key=<key>`, JSON text frames. A wrong key gets HTTP 401 and the app asks for a new scan.

- Daemon to app: `sessions`, `started`, `closed`, `error`, plus the messages of the open session (`hello`, `event`, `busy`, `status`, `approve`, `ask`, `settled`), each carrying `session`. Messages for any other session are ignored.
- App to daemon: `open`, `start`, `end`, `send`, `answer`, `reply`, `interrupt`, `stop_agent` (with the agent's `id`, stops that subagent alone).
- A subagent's events (`agent_start`, `agent_step`, `agent_text`, `agent_result`, `agent_done`) carry its thread `id`; the app keeps each one's transcript, shows it from the agent's LOG row and offers Stop while it runs.

The decoding lives in `BetaRemote/Model/ServerMessage.swift`, `SessionMessage.swift` and `Event.swift`, the encoding in `ClientMessage.swift`. `RemoteState` routes daemon messages and `Timeline` applies a session's messages to the items shown. Both are pure and unit-tested.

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
| `BetaRemote/Model` | wire messages, timeline items, the `Timeline` and `RemoteState` reducers, tool and model name helpers |
| `BetaRemote/Connection` | the WebSocket with reconnect and ping |
| `BetaRemote/Pairing` | link parsing, the computer store, the Keychain wrapper |
| `BetaRemote/Markdown` | a small block parser (headings, paragraphs, lists, fenced code, tables, quotes, rules) and its views; inline styles come from `AttributedString(markdown:)` |
| `BetaRemote/Views` | one view per component: timeline rows, tool calls, agents, thinking, approval and question cards, composer, tasks, sessions, computers, scanner |
| `BetaRemote/Demo` | canned data for the `-demo` and `-demo-list` launch arguments, used for screenshots only |
| `BetaRemoteTests` | XCTest: reducers, routing, message coding, link parsing, Markdown parser, tool summaries |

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
xcrun simctl launch booted ai.sofik.beta.remote -demo-list
```

`-demo` opens a canned session with a pending approval. `-demo-list` opens a canned session list. Neither connects to anything.
