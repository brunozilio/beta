import { h, icon, replace } from "./dom.js";
import { WAYS, pasted, serverName, stage, tokenAnswer, toolsLine } from "./connect.js";
import { dialogCard } from "./dialogs.js";
import { plug } from "./logos.js";
import { openMenu } from "./menu.js";
import { t } from "./words.js";

function named(way) {
  return { none: t("No authentication"), token: t("Authorization: a token sent with each call"), variable: t("Authorization: a token from an environment variable"), oauth: t("OAuth: sign in on the browser") }[way];
}

function short(way) {
  return { none: t("No authentication"), token: t("Token"), variable: t("Variable"), oauth: t("OAuth") }[way];
}

function dots() {
  return h("span.working-mark", {}, h("i"), h("i"), h("i"));
}

export function rowState(now, opened) {
  if (now.phase === "signing" && !now.url) return { text: t("Getting the link…") };
  if (now.phase === "signing" && !opened) return { link: now.url };
  if (now.phase === "signing") return { text: t("Waiting for approval") };
  return { text: t("Connecting") };
}

export function mcpRow({ start, stop, answer, remove }) {
  const kept = { address: "", way: "none", variable: "", token: "", problem: "", running: false, opened: false, paste: { text: "" } };
  const row = h("li.set-row.set-adding", { onkeydown: key });
  let pending = null;
  let last = [[], false];
  let drawn = "";

  function cancel() {
    if (pending) answer(pending, { closed: true });
    else stop();
  }

  function key(event) {
    if (event.key !== "Escape" || event.target.closest?.(".sel")) return;
    event.preventDefault();
    event.stopPropagation();
    if (kept.running) cancel();
    else remove();
  }

  function connect() {
    const line = toolsLine(kept);
    if (!line) return;
    kept.running = true;
    kept.opened = false;
    kept.problem = "";
    start(line);
  }

  function chooseWay(anchor) {
    openMenu({
      anchor,
      label: t("Sign-in"),
      side: "bottom",
      groups: [{ items: WAYS.map((way) => ({ label: named(way), on: way === kept.way, run: () => pick(way) })) }],
    });
  }

  function pick(way) {
    kept.way = way;
    edit();
    requestAnimationFrame(() => row.querySelector(way === "token" || way === "variable" ? ".mcp-variable" : ".mcp-way")?.focus());
  }

  function edit() {
    const go = h("button.btn", { type: "submit", disabled: !toolsLine(kept) }, kept.way === "oauth" ? t("Sign in") : t("Connect"));
    const able = () => (go.disabled = !toolsLine(kept));
    const address = h("input.input.mono", {
      value: kept.address,
      placeholder: t("mcp.example.com/mcp"),
      "aria-label": t("Address of the MCP server"),
      "aria-invalid": kept.problem ? "true" : null,
      autocomplete: "off",
      autocapitalize: "none",
      spellcheck: "false",
      oninput: (event) => {
        kept.address = event.target.value;
        able();
      },
    });
    const token =
      kept.way === "token"
        ? h("input.input.mono.mcp-variable", {
            type: "password",
            value: kept.token,
            placeholder: t("Paste the token"),
            "aria-label": t("Token of the server"),
            autocomplete: "off",
            spellcheck: "false",
            oninput: (event) => {
              kept.token = event.target.value;
              able();
            },
          })
        : null;
    const variable =
      kept.way === "variable"
        ? h("input.input.mono.mcp-variable", {
            value: kept.variable,
            placeholder: t("Token variable"),
            "aria-label": t("Variable holding the token"),
            autocomplete: "off",
            spellcheck: "false",
            oninput: (event) => {
              kept.variable = event.target.value;
              able();
            },
          })
        : null;
    replace(
      row,
      h(
        "form.mcp-line",
        {
          "aria-label": t("Add MCP server"),
          onsubmit: (event) => {
            event.preventDefault();
            connect();
          },
        },
        h("span.set-tile", {}, plug()),
        address,
        h("button.select.mcp-way", { type: "button", "aria-haspopup": "listbox", "aria-label": t("Sign-in: {}", short(kept.way)), onclick: (event) => chooseWay(event.currentTarget) }, short(kept.way)),
        token,
        variable,
        go,
        h("button.icon-btn", { type: "button", "aria-label": t("Cancel"), "data-tip": t("Cancel"), "data-keys": t("Esc"), "data-side": "top", onclick: remove }, icon("x")),
      ),
      kept.problem ? h("p.mcp-note.bad", { role: "alert" }, kept.problem) : null,
    );
    return address;
  }

  function follow(items, over) {
    last = [items, over];
    const staged = stage(items, { opened: kept.opened ? 2 : 0, over, command: "/tools" });
    const now = staged.phase === "dialog" && staged.item?.id === kept.handed ? { phase: "working" } : staged;
    pending = now.phase === "dialog" || now.phase === "signing" ? now.item : null;
    const handed = tokenAnswer(now, kept.token);
    if (handed) {
      kept.token = "";
      kept.handed = now.item.id;
      answer(now.item, handed);
      return "working";
    }
    if (now.phase === "failed" || now.phase === "done") kept.token = "";
    if (now.phase === "failed") {
      kept.running = false;
      kept.problem = now.text;
      drawn = "";
      edit();
      return now.phase;
    }
    if (now.phase === "done") return now.phase;
    const whole = JSON.stringify([now.phase, now.url, now.code, now.problem, now.item?.id, kept.opened]);
    if (whole === drawn) return now.phase;
    drawn = whole;
    const held = row.contains(document.activeElement) || document.activeElement === document.body;
    const shown = now.phase === "dialog" ? { text: t("Working…") } : rowState(now, kept.opened);
    replace(
      row,
      h(
        "div.mcp-line",
        {},
        h("span.set-tile", {}, plug()),
        h("span.set-two", {}, h("span.set-name", {}, serverName(kept.address)), h("span.set-sub.mono", {}, kept.address.trim())),
        shown.link
          ? h("a.btn.primary", { href: shown.link, target: "_blank", rel: "noreferrer", onclick: () => {
                kept.opened = true;
                setTimeout(() => follow(...last));
              },
            }, t("Open the sign-in page"), icon("external"))
          : h("span.mcp-state", {}, dots(), shown.text),
        h("button.btn.ghost", { type: "button", onclick: cancel }, t("Cancel")),
      ),
      now.phase === "dialog" ? h("div.mcp-below", {}, dialogCard(now.item, (given) => answer(now.item, given))) : null,
      now.phase === "signing" && kept.opened && !now.code ? h("div.mcp-below", {}, pasted((given) => answer(now.item, given), kept.paste)) : null,
      now.phase === "signing" && now.problem ? h("p.mcp-note.bad", { role: "alert" }, now.problem) : null,
    );
    if (held) row.querySelector(".mcp-line a.btn, .mcp-line .btn.ghost")?.focus({ preventScroll: true });
    return now.phase;
  }

  const first = edit();
  requestAnimationFrame(() => first.focus({ preventScroll: true }));
  return { element: row, follow, running: () => kept.running, name: () => serverName(kept.address) };
}

export function ordered(tools, fresh) {
  const at = (tool) => {
    const found = fresh.indexOf(tool.name);
    return found < 0 ? fresh.length : found;
  };
  return [...tools].sort((a, b) => at(a) - at(b));
}
