# Remote control protocol

What the daemon (`crates/remote`) speaks to a phone or a terminal viewer. The phone app is a separate, internal project; this file is the contract both sides follow.

## Pairing

`/remote-control` shows a QR code holding the short link `<name>://r?h=<host>&p=<port>&k=<key>`, where `<name>` is the brand in `brand.toml`, `<key>` is 32 hexadecimal characters and the port is the phone port, `47476`. A phone app registers the `<name>://` scheme of the brand it pairs with.

The `key` is the owner's, from the pairing code, or one of a person's own (`<name> access add`), and says who is connected. A `viewer` may send only `open`, `size` and `close`, and an `approver` also a `reply` that holds nothing but `allow`; anything else is answered with `error` and has no effect. When a person's access is removed the daemon closes their connection.

## Messages

One WebSocket per computer: `ws://<host>:<port>/remote?key=<key>`, JSON text frames. A wrong key gets HTTP 401. The WebSocket is served by the remote control plugin, which passes every frame unchanged, one JSON object per line, to the daemon's local port after a `{"type":"phone","key":"<key>"}` hello; the daemon answers a wrong key with an `error` line and closes, which the plugin turns into the 401. That key opens nothing else on the local port: a terminal's `status`, `stop` and `phones`, a session's `register` and a terminal viewer's `view` each carry the key of their own role, an HMAC-SHA256 of the role's label under a secret kept in `<home>/remote/secret` that is never shown or sent, and the daemon answers any other key with the same `error` line; `ping` takes any of them. A program of this computer never sends those keys: it first sends `{"type":"challenge","nonce":<64 hex>}`, the daemon answers `{"type":"proof","proof":...,"nonce":<64 hex>}`, an HMAC-SHA256 of `daemon`, a line end and the client's nonce under a key derived from the secret, and only when it holds does the client send its hello with `proof`, an HMAC-SHA256 under its role's key of `client`, a line end, the daemon's nonce, a line end and its own, in place of `key`; a listener that cannot prove the secret learns no key and its lines are never trusted. The same local port takes, without a key, one `event` line from the plugin that opens the `webhooks` gateway (`crates/plugin/PROTOCOL.md`, Gateways), answered with one line and closed.

Daemon to phone:

- `sessions` with `computer`, `workspaces`, `sessions` and `ended`; each session has `id`, `title`, `workspace`, `model`, `origin`, `held` (a terminal is its window), `state` (`working`, `waiting` or `idle`; without it, `busy` decides), `said` (the headline or first line of its last reply), `outcome` (`completed`, `needs input`, `failed` or empty) and `touched` (milliseconds since 1970 of its last change); each ended session has `id`, `title`, `workspace`, `said`, `outcome` and `at`, the newest 30, which a `start` with `resume` brings back;
- `started` (the phone opens that session), `closed` (back to the list with a notice when it was the open one), `error`;
- `screen` with `session` and `data`: terminal output for the open session, applied in order. Output for any other session is ignored;
- `moved` with `session` and `to`, to a terminal viewer only: the open session changed its id (`/clear` or a resume) and the viewer follows it; a phone gets `closed` instead;
- `visit` with `workspace` and `wanted`, to the terminal viewer whose person asked the open session for another one (`/watch`): the viewer opens the session `wanted`, started again from `workspace` when it has ended;
- `connect` with `session` and `address`, and `disconnect` with `session`, to the terminal viewer whose person typed `/connect` or `/disconnect`: the viewer signs in to that server and opens a session there, or forgets the one it has;
- `voice` with `session` and `name`, to the terminal viewer that holds the session and whose seat `speaks`: listen and speak on that computer with the voice `name`, sending what is heard as `say`; an empty `name` stops;
- `spoken` with `session`, `kind` (`begin`, `text` or `pause`) and `text`, to that same viewer while its voice is on: a turn begins, the next piece of the answer to read aloud, or a pause before a tool call;
- `ask` with `session`, `id`, `method` (`GET` or `POST`), `path` and `body`, to the terminal viewer that holds the session and whose seat `thinks`: a request for the local model, which the viewer sends to the model served on its own computer and answers with `answer`; `unask` with `session` and `id`: the session no longer wants that answer;
- `back` with `session`: the person pressed ← on the empty prompt of the open session, so a viewer returns to its list (a phone may ignore it).

Phone to daemon:

- `open` with `session`, `columns` and `rows`, sent on opening a session, on `started` and after every reconnect;
- `seat` in `open`, from a terminal's viewer only (a phone's is dropped): `holds` (whether that terminal is the session's own window, so ctrl+c on its empty prompt ends the session), `echoes` (the viewer draws what is typed ahead, so each `screen` ends with the mark `ESC ]5379;<keys taken>[;<row>;<column>;<free cells>;<plain cells before>] ESC \`, which the viewer takes out), `level` (`plain`, `ansi16`, `ansi256` or `truecolor`) and `shade` (`unknown`, `light` or `dark`), the colours to draw it in, `thinks` (the viewer is on another computer that holds the local model, so the provider `local` is asked there), `computes` (the viewer's computer can be seen and driven, so the computer tools ask there), `browses` (the viewer's Chrome answers the browser tools) and `speaks` (the viewer is on another computer, connected through a server, and can listen and speak there, so `/voice` runs on it);
- `size` with `columns` and `rows`, sent whenever the grid changes (keyboard shown or hidden, rotation, font size) while a session is open;
- `keys` with `data`, the bytes of whatever was typed, tapped or scrolled;
- `close`, sent on going back to the list, so the session stops drawing for this phone;
- `start` with `workspace` and, optionally, `resume` (a session id), `prompt` (a first message, up to 20,000 characters) and, from a terminal's viewer only, `environment` (an object of text variables, up to 1,000 and 1 MB, that the session runs with instead of the daemon's; a phone's is ignored) and `held` (the terminal is the session's window; a phone's is ignored), `end` with `session` (only a session the daemon started);
- `answer` with `id`, `status`, `data` (whole lines of what the model sent, up to 1 MB) and `done`, from a terminal's viewer, to an `ask` of the open session;
- `say` with `session` and `text`: a reply queued in that live session as if typed there, `forget` with `session`: an ended session leaves the list.

Every other message type is decoded as unknown and dropped.

## A session as events

`open` with `form` `"events"` follows a session as data instead of terminal frames, for a web page or any client that draws it its own way. The daemon passes each `event` message, `{"type":"event","session","event"}`, where `event` is one of:

| `type` | Fields |
|---|---|
| `snapshot` | `events`: everything said so far, in order; it replaces what the client had |
| `settings` | `title`, `model`, `context`, `mode`, `modes`, `commands` (`name`, `description`), `queued`, `suggestion`; sent whole whenever one changes |
| `welcome` | `lines` |
| `prompt`, `print`, `note` | `text`: what the person sent, and what the program said |
| `turn_start`, `turn_end`, `clear` | |
| `text`, `thinking` | `text`: the next piece of the answer |
| `tool_call` | `name`, `args`, `preview` |
| `tool_result` | `name`, `ok`, `text`, `preview` |
| `running` | `text`: the last lines of the command under way |
| `tokens` | `output` |
| `tasks` | `tasks` (`text`, `status`: `pending`, `running` or `done`) |
| `agent_start` | `id`, `agent`, `label` |
| `agent_step` | `id`, `step`, `tokens` |
| `agent_text`, `agent_result` | `id`, `text`, and `ok` on the result |
| `agent_done` | `id`, `ended` (`done`, `failed` or `stopped`), `text` |
| `permission` | `id`, `tool`, `input`, `preview`, `reason`, `from` |
| `question` | `id`, `questions` (`header`, `text`, `choices`, `multi`) |
| `review` | `id`, `pages` (`name`, `text`) |
| `answered` | `id`: someone answered it, here or on another screen |

No text holds terminal codes. An event of an unknown type is skipped.

The client sends `say` (above) with what the person writes, which waits for the turn under way, and, for the open session:

- `reply` with `id` and `reply`: `{"allow": bool, "always": bool}` to a `permission`, `{"answers": [["choice"]]}` to a `question`, one list for each, and `{"verdict": "bypass" | "manual" | "change", "text"}` to a `review`. The first answer, from any screen, is the one that counts;
- `mode` with `mode`, one of `modes`;
- `cancel`: stops the turn under way.
