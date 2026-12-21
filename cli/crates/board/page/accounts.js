import { h, icon, replace } from "./dom.js";
import { api, attempt, state, toast } from "./app.js";
import { actionOf, asked, busy, connectBox, ended, since, stage } from "./connect.js";
import { pickByKey } from "./dialogs.js";
import { githubRow } from "./hub.js";
import { logo, plug } from "./logos.js";
import { mcpRow, ordered } from "./mcp.js";
import { figure, whenOf } from "./figures.js";
import { money, t } from "./words.js";

const SURE = 4000;

function placeOf(server) {
  const root = server ? "/api/console" : "/api/mine";
  return { card: () => (server ? state.console : state.mine), send: root, answer: `${root}/dialog`, stop: `${root}/stop` };
}

function shareOf(used) {
  return Math.round(Math.max(0, Math.min(100, Number(used) || 0)));
}

function windowRow(each) {
  const used = shareOf(each.used);
  return h(
    "div.set-window",
    {},
    h("span.set-window-name", {}, each.label),
    h("span.set-bar", { role: "meter", "aria-label": each.label, "aria-valuemin": 0, "aria-valuemax": 100, "aria-valuenow": used }, h(`i${used >= 90 ? ".high" : ""}`, { style: { width: `${used}%` } })),
    h("span.set-window-share", {}, `${used}%`),
    h("span.set-window-reset", {}, each.resets ? t("Resets {}", whenOf(each.resets)) : ""),
  );
}

function spentOf(account) {
  if (!account.calls) return t("Not used in 30 days");
  const spent = [
    account.cost === null ? "" : money(account.cost),
    account.credits === null ? "" : t("{} credits", figure(account.credits)),
    t("{} tokens", figure(account.input + account.output)),
  ].filter(Boolean);
  return t("30 days: {}", spent.join(" · "));
}

function stateOf(on) {
  return h(`span.set-state${on ? ".on" : ""}`, {}, h("i"), on ? t("Connected") : t("Not connected"));
}

function head(title, count, ...actions) {
  return h("div.set-head", {}, h("h2", {}, title), count ? h("span.set-count", {}, count) : null, h("span.grow"), actions);
}

export function mountAccounts(body, server) {
  const mine = !server;
  const place = placeOf(server);
  const list = h("div.set-sections", {}, h("div.set-empty", {}, t("Loading…")));
  const github = h("li.set-item.set-hub");
  const fresh = [];
  let found = null;
  let asking = 0;
  let sure = "";
  let sureTimer = 0;
  let heard = state.mineAt;
  let run = null;
  let adding = null;
  replace(body, list);

  const act = {
    get steps() {
      return run?.steps;
    },
    get kept() {
      return run.paste;
    },
    next: (step) => {
      run.opened = step;
      follow();
    },
    answer: (given) => run?.pending && answer(run.pending, given),
    close: () => closeBox(),
  };

  function answer(item, given) {
    attempt(() => api("POST", place.answer, { asked: item.asked, ...given }));
  }

  function closeBox() {
    if (run && !run.over) {
      if (run.pending) answer(run.pending, { closed: true });
      else attempt(() => api("POST", place.stop));
    }
    run?.box?.close();
    if (run) run.box = null;
  }

  function openBox() {
    run.box = connectBox(run.title, run.mark ? run.mark() : plug(), act);
    document.body.append(run.box.element);
  }

  async function begin(text, how) {
    if (run && !run.over) return;
    run?.box?.close();
    run = { text, before: asked(place.card(), text), seen: false, heard: false, opened: 0, over: false, paste: { text: "" }, box: null, ...how };
    if (how.title && !how.row) openBox();
    paint();
    follow();
    const sent = await attempt(() => api("POST", place.send, { text }));
    if (mine && sent) state.mine = sent;
    if (sent) return follow();
    run.over = true;
    run.box?.close();
    run.row?.follow([{ kind: "error", text: t("Try again") }], true);
    paint();
  }

  function follow() {
    if (!run || run.over) return;
    const card = place.card();
    const items = since(card, run.text, run.before);
    if (items.length && busy(card)) run.seen = true;
    const over = items.length > 0 && (ended(items, card, run.seen) || run.heard);
    const now = stage(items, { opened: run.opened, over, command: run.text.split(" ")[0] });
    run.pending = now.item || null;
    if (now.phase === "signing") run.steps = now.steps;
    if (run.row) {
      const phase = run.row.follow(items, over);
      if (phase === "done" || phase === "failed") finish(now);
      return;
    }
    if (!run.box && (now.phase === "dialog" || now.phase === "signing")) {
      run.title = run.title || t("Connect");
      openBox();
    }
    run.box?.paint(now);
    if (over) finish(now);
  }

  function finish(now) {
    run.over = true;
    if (now.phase === "failed" && now.item) answer(now.item, { closed: true });
    if (run.row && now.phase === "done") {
      fresh.unshift(run.row.name());
      adding = null;
    }
    if (!run.box && !run.row && now.text) toast(now.text, now.phase === "failed");
    load();
  }

  function confirmed(id, work) {
    clearTimeout(sureTimer);
    if (sure !== id) {
      sure = id;
      sureTimer = setTimeout(() => {
        sure = "";
        paint();
      }, SURE);
      return paint();
    }
    sure = "";
    work();
  }

  function action(label, work, ghost = false) {
    return h(`button.btn${ghost ? ".ghost" : ""}`, { disabled: Boolean(run && !run.over), onclick: work }, label);
  }

  function disconnect(id, text) {
    return h(
      `button.btn.ghost${sure === id ? ".sure" : ""}`,
      {
        disabled: Boolean(run && !run.over),
        onclick: () => confirmed(id, () => begin(text, {})),
        onblur: () => {
          if (sure !== id) return;
          sure = "";
          setTimeout(paint);
        },
      },
      sure === id ? t("Confirm") : t("Disconnect"),
    );
  }

  function badge(from) {
    return mine && from === "server" ? h("span.set-badge", {}, t("From the server")) : null;
  }

  function accountRow(account) {
    const connect = (label) => action(label, () => begin(`/provider ${account.id}`, { title: t("Connect {}", account.label), mark: () => logo(account.id) }));
    const button = {
      connect: () => connect(t("Connect")),
      use: () => connect(t("Use mine")),
      disconnect: () => disconnect(`provider:${account.id}`, `/provider ${account.id} off`),
      none: () => null,
    }[actionOf(account, mine, server || state.allowed.providers)]();
    const about = account.connected ? [account.plan, spentOf(account)].filter(Boolean).join(" · ") : "";
    return h(
      `li.set-item${account.connected ? "" : ".off"}`,
      { "aria-label": account.label },
      h(
        "div.set-line",
        {},
        h("span.set-tile", {}, logo(account.id)),
        h("span.set-two", {}, h("span.set-name", {}, account.label, account.connected ? badge(account.from) : null), about ? h("span.set-sub", {}, about) : null),
        stateOf(account.connected),
        button,
      ),
      account.connected && account.windows?.length ? h("div.set-windows", {}, account.windows.map(windowRow)) : null,
      account.error ? h("p.set-problem", {}, account.error) : null,
    );
  }

  function toolRow(tool) {
    const own = tool.from === "own" || !mine;
    return h(
      "li.set-item",
      { "aria-label": tool.name },
      h(
        "div.set-line",
        {},
        h("span.set-tile", {}, tool.kind === "mcp" ? plug() : icon("code")),
        h("span.set-two", {}, h("span.set-name", {}, tool.name, badge(tool.from))),
        stateOf(true),
        own ? disconnect(`tool:${tool.name}`, `/tools remove ${tool.name}`) : null,
      ),
    );
  }

  function startAdding() {
    adding = mcpRow({
      start: (line) => begin(line, { row: adding }),
      stop: () => attempt(() => api("POST", place.stop)),
      answer,
      remove: () => {
        adding = null;
        paint();
        requestAnimationFrame(() => list.querySelector(".set-add")?.focus());
      },
    });
    paint();
  }

  function paint() {
    if (!found) return;
    const focused = adding?.element.contains(document.activeElement) ? document.activeElement : null;
    const { providers, tools, sandboxed } = state.allowed;
    const accounts = providers || server ? found.accounts : found.accounts.filter((each) => each.connected);
    const shown = [...accounts].sort((a, b) => Number(b.connected) - Number(a.connected));
    const may = tools || server;
    const locked = mine && !sandboxed && !state.may.manage;
    replace(
      list,
      locked ? h("p.set-problem", {}, t("Connecting your own accounts needs the sandbox on this server. Ask an administrator.")) : null,
      h(
        "section.set-section",
        {},
        head(t("AI providers"), `${shown.filter((each) => each.connected).length}/${shown.length}`),
        shown.length ? h("ul.set-list", {}, shown.map(accountRow)) : h("div.set-empty", {}, t("None connected")),
      ),
      mine || !state.allowed.own ? h("section.set-section", {}, head(t("Repositories")), h("ul.set-list", {}, github)) : null,
      h(
        "section.set-section",
        {},
        head(
          t("Connectors"),
          String(found.tools.length),
          may ? action(t("Connect"), () => begin("/tools", { title: t("Connectors"), mark: () => plug() }), true) : null,
          may ? h("button.btn.set-add", { disabled: Boolean(adding), onclick: startAdding }, icon("plus"), t("Add MCP server")) : null,
        ),
        adding || found.tools.length ? h("ul.set-list", {}, adding?.element, ordered(found.tools, fresh).map(toolRow)) : h("div.set-empty", {}, t("None connected")),
      ),
    );
    if (focused?.isConnected) focused.focus({ preventScroll: true });
  }

  async function load() {
    const ticket = ++asking;
    const answered = await attempt(() => api("GET", `/api/accounts${server ? "?of=server&fresh=1" : ""}`));
    if (!answered || ticket !== asking) return;
    found = answered;
    paint();
  }

  function onKey(event) {
    if (!run?.box || event.target.closest?.(".set-adding")) return;
    if (run.pending?.dialog?.kind !== "signing" && pickByKey(event)) return;
    if (event.key !== "Escape") return;
    event.preventDefault();
    closeBox();
  }
  document.addEventListener("keydown", onKey);

  githubRow(github);
  load();
  return {
    update: () => {
      if (heard !== state.mineAt) {
        heard = state.mineAt;
        if (run && !run.over) run.heard = true;
        else load();
      }
      follow();
    },
    destroy: () => {
      document.removeEventListener("keydown", onKey);
      clearTimeout(sureTimer);
      if (run && !run.over) run.box?.close();
    },
  };
}
