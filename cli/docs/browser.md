# Browser and screen

- The browser tools (`crates/browser`) act in the person's own Chrome through an extension.
  `/browser` (`crates/commands/src/views/browser.rs`, through the `commands::Extension` port that `cli::app::Hub` implements over `crates/browser`) writes the extension to `<home>/browser/extension` and opens a panel.
  While no browser is connected it guides the setup in two steps:
  choose among the installed Chromium browsers (the default one first), then load the extension, with the folder path and a choice to copy it (`crates/browser/src/setup.rs`; a browser does not let a program load an unpacked extension by itself).
  The panel polls the hub and moves to the connected view by itself, which offers Disconnect, Reconnect and Back.
  Disconnect writes `<home>/browser/off`: the hub closes the extension's sockets and refuses new ones until Reconnect removes it.
  A watched dialog (`Console::watch`) closes when its condition changes.
  Every picker ends with Back, and leaving one in an interactive session prints nothing;
  the tools are registered at start only when it is installed or the session may open the server's own screen (below).
  Every session, a task's of the board included, points `browser` at the home of the person it runs for before it opens (`startup::browsing`), so a task's agent uses that person's browser.
  The extension connects over a WebSocket to `127.0.0.1:47475` (not 47474, which another extension uses);
  the first session to bind the port hosts the hub and the others reach it over HTTP without ever sending the key of `<home>/browser/key`:
  each side proves it holds it with an HMAC over the other's fresh nonce, under a key derived from it (`host/proof.rs`; `host/knock.rs` greets and signs each request with the hub's nonce, `host/guard.rs` admits each nonce once and signs the answer), so a program that merely holds the port learns nothing.
  The socket is as strict (`socket.rs`): the hub sends a challenge, the extension's `hello` carries an HMAC over it and its device id under another derived key, and the hub's `welcome` proves the key back before the extension obeys it;
  a `hello` without the proof links no browser (an outdated build is only told to reload), and a `paired` counts only from a connection the pairing was sent to.
  A tool answers with `sdk::Output`, so a screenshot reaches the model as an image, and `Tool::read_only_for` judges each call, so reading a page does not ask and acting on one does.
  Screenshots asked to be kept go to `.agents/browser/` in the workspace.
  The `browser-tools` skill says how to use them. On the web each person installs it under Settings, Browser (`crates/board/page/chrome.js`), on this computer or on a server:
  `POST /api/browser/extension` answers a zip (`browser/src/zip.rs`) of the extension made for that person's key and for the address the page was opened at, whose socket and logic are `/api/browser/<folder>/<tag>/socket` and `logic.js`, where `<folder>` is `own` for the server's owner or the person's folder in `<home>/accounts/` and `<tag>` an HMAC under their key, so no cookie is needed and a path without it answers 404.
  `web::Browsers` (`crates/web/src/browsers.rs`) is the site's port, `cli::served::browsers` its glue and `browser::served` what it calls:
  the daemon hosts a hub per person (`host::host`) on a loopback port of its own kept in `<folder>/browser/port`, where their sessions reach it with their key, and `host/relay.rs` hands the owner's socket to whoever holds 47475 when it is not the daemon.
  `browser::Home` says whose browser a session reaches (`machine::browser_home`: `own`, the one of `<NAME>_HOME`, or `lent`, the one of the person in `<NAME>_PERSON`, none when their own connectors are not allowed, which without a sandbox is everyone but who manages the server), and the `browser guest` hook (`crates/cli/src/app/guest.rs`) refuses every browser tool while the person acting is not the one whose browser it is, unless the session has the server's screen, where their calls go instead (`relayed::Elsewhere::instead`).
  A build for the web (`web-` and a fingerprint of the files) is never told to reload, since its files are on the person's computer:
  the page offers the update. There `/browser` only names that page (`Extension::guided`).
- The server has a screen of its own for each session, the station, on Linux and with the sandbox on (`crates/cli/src/station.rs`, offered by `station::offer` in `workspace::session`; a one-shot `-p` run with text has none).
  `local::station` builds the image `localhost/<name>-station` from `station/Dockerfile` at its first use (tagged by the file's hash) and runs one container per session, beside the sandbox's and in its network (`--network container:`), with no file of the project, no capability, 900 MB of memory and this very program mounted read-only, started with the word `station`;
  it refuses to start one when the server has less than 500 MB free.
  Inside, `station/serving.rs` opens Xvfb (1280 by 800) and openbox, and Chromium with the extension only at the first browser call, and answers one JSON line per call (`id`, `name`, `input`; an answer whose `id` is not the one asked is of a call given up and is dropped).
  It ends when its input closes, with the session, and after ten minutes unused; the next call opens another.
  The browser tools go there (`browser::relayed`, whose `fall_back` takes the port) when the person has no Chrome connected, waiting 5 seconds for one only the first time; with a Chrome connected the agent chooses it as one more device (`session/server.rs`: `list_connected_browsers` adds `server`, `select_browser` with it sends there every call until another is selected), and a `localhost` opened in the person's Chrome answers with word of it; that browser is signed in to nothing, reaches what the sandbox serves on `localhost`, gets the content of an uploaded file with the call and has its kept screenshots saved by the session.
  The `Desktop` tool (`station/desktop.rs`, for the main agent) drives the screen itself: clicks, keys and text through `xdotool` (`station/acting.rs`), every action checked before the first one runs, and answers with a `maim` screenshot; a program started in the sandbox shows there with `DISPLAY=127.0.0.1:99`, since the X server takes only connections from its own network.
  Only looking runs without asking, and the `untrusted` reminder and the veil treat it as the network.
  A `REPL` script hands the model the last three images its calls got (`tools/code/runner.rs`).
- A browser that does not open never ends what asked for it. With JSON lines as input a page to open is told as a `link` line (`print/linked.rs`) and a sign-in is a `signing` dialog that keeps waiting, whose answer is the address the person's browser ended on, handed to `Callback::pasted` (`local::callback::pasted`: a loopback address on a port the sign-in listens on, visited like the browser would, its state checked as ever);
  with text as input the link is a notice when no browser opens (`app::by_hand::ByHand`).
  `/web` shows, when no browser opens, a panel with the address and the `ssh -L` that reaches it.
