# Beta Remote

The iPhone client for beta's remote control. `/remote-control` in a beta terminal session starts a daemon on the computer and, until a phone has paired, shows a QR code (`/remote-control connect` shows it again). The phone, on the same Wi-Fi or VPN, scans it and then shows exactly the CLI: the session screen is the session's own terminal UI, drawn by the session at the phone's size and streamed as terminal output. Every other screen (computers, sessions, new session, pairing) is drawn in the same terminal style, as a beta dialog.

UIKit and SwiftUI, iOS 17 or later, iPhone, no third-party packages. The only bundled asset is the JetBrains Mono font.

## Pairing

1. Run `/remote-control` in beta on the computer.
2. In the app, pick **Scan QR code** and point the camera at the code. Scanning it with the system Camera also works, since the app registers the `beta://` scheme. **Enter link** takes the same link pasted or typed.

The QR code holds the short link `beta://r?h=<ip>&p=<port>&k=<32 hex>`. The long form `beta://remote?host=<ip>&port=<port>&key=<32 hex>&name=<computer name>` is still accepted. The app checks the host, the port (1 to 65535) and the key (exactly 32 hexadecimal characters) before saving it. The key is kept in the Keychain. The host, port, name and last-seen time are kept in UserDefaults. The name shows the host until the daemon sends `computer` in its `sessions` message. Hold a computer in the list to forget it.

## Screens

All screens share a one-line top bar: `‹ sessions · <title>` on the left while a session is open, the connection state on the right (`● online`, `● connecting…`, `● reconnecting…`, `● offline`, `● key refused`).

- **Session**: the remote terminal, full screen.
- **Sessions**: a beta dialog listing **New session**, every session of the computer and **Computers**. Each session row shows the title, the folder dimmed and shortened with `~`, and on the right `✻ working` (accent), `needs you` (yellow) or `idle` (dim). Hold a session started from the phone to end it. While the computer can't be reached the dialog offers **Retry**, and **Scan QR code** when the key was refused.
- **New session**: a folder line to type a path, then the recent folders.
- **Computers**: the paired computers, **Scan QR code** and **Enter link**.
- **Scan QR code**: the camera inside an accent frame.
- **Enter link**: a link line, **Connect**, **Paste from clipboard** and **Back**.

The local dialogs follow `crates/ui/src/dialog/draw.rs`: a two-column gutter, an accent `╭─╮` frame of width columns − 3, a bold title, `❯ 1. label` in accent on the selected row, dim hints and notes, a dim footer such as `↑↓ to move · enter to open` below the frame, the dialog at the bottom of the screen and the `✻ beta remote` welcome lines at the top. A tap picks a row, a hold opens the row's confirmation, ↑↓ and enter work from a hardware keyboard, digits pick directly and esc goes back.

## Protocol

One WebSocket per computer: `ws://<host>:<port>/remote?key=<key>`, JSON text frames. A wrong key gets HTTP 401 and the app asks for a new scan.

Daemon to app:

- `sessions` with `computer`, `workspaces`, `sessions` and `ended`; each session has `id`, `title`, `workspace`, `model`, `origin`, `state` (`working`, `waiting` or `idle`; without it, `busy` decides), `said` (the headline or first line of its last reply), `outcome` (`completed`, `needs input`, `failed` or empty) and `touched` (milliseconds since 1970 of its last change); each ended session has `id`, `title`, `workspace`, `said`, `outcome` and `at`, the newest 30, which a `start` with `resume` brings back;
- `started` (the app opens that session), `closed` (back to the list with a notice when it was the open one), `error`;
- `screen` with `session` and `data`: terminal output for the open session, applied in order. Output for any other session is ignored;
- `back` with `session`: the person pressed ← on the empty prompt of the open session, so a viewer returns to its list (the app may ignore it).

App to daemon:

- `open` with `session`, `columns` and `rows`, sent on opening a session, on `started` and after every reconnect;
- `size` with `columns` and `rows`, sent whenever the grid changes (keyboard shown or hidden, rotation, font size) while a session is open;
- `keys` with `data`, the bytes of whatever was typed, tapped or scrolled;
- `close`, sent on going back to the list, so the session stops drawing for this phone;
- `start` with `workspace` and, optionally, `resume` (a session id), `prompt` (a first message, up to 20,000 characters) and, from a terminal's viewer only, `environment` (an object of text variables, up to 1,000 and 1 MB, that the session runs with instead of the daemon's; a phone's is ignored), `end` with `session` (only a session the daemon started);
- `say` with `session` and `text`: a reply queued in that live session as if typed there, `forget` with `session`: an ended session leaves the list.

Every other message type is decoded as unknown and dropped.

## Terminal

`BetaRemote/Terminal` holds the pure model, unit-tested:

- `TerminalScreen` feeds output into a `TerminalGrid`. Escapes split across messages are carried over to the next one.
- Synchronized output `\x1b[?2026h` … `\x1b[?2026l`: the state shows the grid only when an update is complete, so a frame is drawn once.
- CSI `H`/`f`, `K`, `J`, `A` `B` `C` `D` `G` `d`, `?25h`/`?25l` (cursor) and `m`. Every other CSI, ESC, DCS, APC, PM and SOS sequence is skipped.
- SGR 0, 1, 2, 3, 7, 22, 23, 27, 30–37, 90–97, 39, 40–47, 100–107, 49, `38;5;n`/`48;5;n` and `38;2;r;g;b`/`48;2;r;g;b`, several per sequence.
- OSC 8 links (with or without params, BEL or ST) tag their cells; a tap on one opens the URL. OSC 52 copies to the pasteboard.
- One Unicode scalar takes one column, whatever it is. Text past the last column is dropped, never wrapped.
- `TerminalPalette`: background `#1e2327`, foreground `#d1d5da`, the 16 colours of the brief, the xterm 256-colour cube and greys, dim as 60% toward the background, reverse after resolving defaults.

Drawing (`BetaRemote/Views/TerminalView.swift`, `GridPainter.swift`, `TerminalFont.swift`) uses Core Text glyphs placed cell by cell at a fixed advance. A glyph missing from JetBrains Mono comes from a fallback font, a text font before the emoji font, shrunk to one cell when wider. The cursor is a blinking block that shows the cell under it in reverse. The grid is `floor(width / cell width)` by `floor(height / line height)` of the area under the top bar and above the keyboard; at 12 pt on an iPhone 17 that is 54 × 46, and 54 × 26 with the keyboard open.

## Input

- A tap on the input box (the rows from the second-to-last to the last rule of `─` near the bottom, dialog frames excluded) opens the keyboard. Anywhere else a tap is a mouse click: `\x1b[<0;COL;ROWM` then `\x1b[<0;COL;ROWm`, 1-based.
- Hold then drag: press, `\x1b[<32;COL;ROWM` for every new cell, release. The CLI copies the selection back through OSC 52.
- A vertical pan sends wheel up `\x1b[<64;COL;ROWM` or down `\x1b[<65;COL;ROWM`, one per three line heights, with momentum.
- Pinch sets the font size from 9 to 18 pt in half points (default 12, kept in UserDefaults) and resends `size`.
- The keyboard: text as UTF-8, return `\r`, delete `\x7f`, paste `\x1b[200~TEXT\x1b[201~`; autocorrection, smart quotes and dashes, spell checking and autocapitalisation are off. A hardware keyboard adds the arrows, esc, page up and down, home, end, shift+tab, option+return, ctrl+c and ctrl+o.
- The shortcut bar above the keyboard, in the CLI style: esc, mode (`\x1b[Z`), tab, ↑ ↓ ← →, `/`, `@`, `!`, ctrl+c, ctrl+o, ⏎ newline (`\x1b\r`), pgup, pgdn, home, end, paste, and a pinned **hide** that closes the keyboard.

## Connection

`BetaRemote/Connection/Connection.swift`:

- reconnects with a backoff of 1, 2, 4, 8 and then 15 seconds, and reopens the open session at the current size afterwards;
- closes the socket in the background and reconnects on returning to the foreground;
- pings every 20 seconds;
- shows reconnecting and then offline in the top bar and on the Sessions dialog, with Retry.

## Layout

| Folder | Holds |
|---|---|
| `BetaRemote/App` | entry point, `AppModel` (screens, paired computers, font size, grid size), `RemoteModel` (one computer's connection and state), `Menus` (the local dialogs and their actions), `RootView` |
| `BetaRemote/Terminal` | the output parser, grid, palette, key and mouse encodings, grid sizing, wheel steps, input box detection |
| `BetaRemote/Dialog` | the beta dialog layout and styled text used by the local screens |
| `BetaRemote/Protocol` | wire messages, `RemoteState` (routing, open and size, synchronized display, copy) |
| `BetaRemote/Connection` | the WebSocket with reconnect and ping |
| `BetaRemote/Pairing` | link parsing, the computer store, the Keychain wrapper |
| `BetaRemote/Views` | the terminal view, cursor, shortcut bar, top bar, scanner screen, font and painter |
| `BetaRemote/Scanner` | the VisionKit and AVFoundation QR scanners |
| `BetaRemote/Resources/Fonts` | JetBrains Mono Regular, Bold, Italic and Bold Italic, with `JetBrainsMono-OFL.txt` (SIL Open Font License 1.1) |
| `BetaRemote/Demo` | real CLI recordings and canned sessions for the `-demo` launch arguments, used for screenshots only |
| `BetaRemoteTests` | XCTest: the parser, the one-scalar-one-column rule, SGR, OSC 8 and 52, palette, key, mouse and wheel encodings, grid sizing, input box, font fallback, dialog layout, menus, message coding, state routing, link parsing |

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

The recordings in `BetaRemote/Demo` are the exact `screen` data a session sends, captured from the real CLI. A file named `<name>-<columns>x<rows>.ans` is fed at that size, so it fills an iPhone 17 exactly. None of these connects to anything:

| Argument | Shows |
|---|---|
| `-demo` | a session mid-turn: spinner, tasks and a diff (`screen-54x46.ans`) |
| `-demo-keyboard` | the same session with typed text, the keyboard and the shortcut bar (`keyboard-54x26.ans`) |
| `-demo-menu` | the `/` menu (`menu-54x46.ans`) |
| `-demo-dialog` | an approval dialog (`dialog-54x46.ans`) |
| `-demo-list` | the Sessions dialog |
| `-demo-computers` | the Computers dialog |
| `-demo-new` | the New session dialog with a typed folder |
