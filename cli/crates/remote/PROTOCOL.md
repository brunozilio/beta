# Daemon protocol

What the daemon (`crates/remote`), the program that runs the web page and the watches, answers on its port of `127.0.0.1`, written in `<home>/remote/daemon.json` (`agent`): one JSON object per line, one request and one answer per connection.

## Who may ask

A program of this computer proves it holds the secret kept in `<home>/remote/secret`, which is never shown or sent. It sends `{"type":"challenge","nonce":<64 hex>}`; the daemon answers `{"type":"proof","proof":...,"nonce":<64 hex>}`, an HMAC-SHA256 of `daemon`, a line end and the client's nonce under a key derived from the secret. Only when it holds does the client send its request with `proof`, an HMAC-SHA256 under the control key, derived from the same secret, of `client`, a line end, the daemon's nonce, a line end and its own. A listener that cannot prove the secret learns nothing and is never trusted; a request without a proof, or with a wrong one, is answered with an `error` line.

## Requests

| `type` | Fields | Answer |
|---|---|---|
| `ping` | | `pong` with `built`, when the program that runs was built |
| `status` | | `status` with `version`, `pid`, `started`, `working`, `pages` and `web` |
| `web` | `on` | `web` with `address`: opens the page and gives a link that enters once, or closes it |
| `page` | `on`, `plugin`, `workspace`, `environment` | `page` with `address`, or `was`: opens or closes the web page of a plugin |
| `update` | `step` | `update` with `said`: what the installer does next |
| `stop` | `all` | `stopping`; with `all`, the pages of the plugins close too |

`environment` is an object of text variables, up to 1,000 and 1 MB in all.

One request needs no proof: `event`, from the plugin that opens the `webhooks` gateway (`crates/plugin/PROTOCOL.md`, Gateways), answered with `accepted` or with `error`, `status` and `text`.
