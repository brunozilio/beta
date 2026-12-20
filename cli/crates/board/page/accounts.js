import { h, icon, replace } from "./dom.js";
import { api, attempt, state, toast } from "./app.js";
import { openConsole } from "./consolepanel.js";
import { closeDialog, dialogCard, pendingDialog, pickByKey } from "./dialogs.js";
import { githubRow } from "./hub.js";
import { logo } from "./logos.js";
import { figure, outcomeOf, whenOf } from "./figures.js";
import { money, t } from "./words.js";

function windowRow(each) {
  const used = Math.round(Math.max(0, Math.min(100, each.used)));
  return h(
    "div.use-window",
    {},
    h("span.use-label", {}, each.label),
    h("div.use-bar", { role: "meter", "aria-label": each.label, "aria-valuemin": 0, "aria-valuemax": 100, "aria-valuenow": used }, h(`span${used >= 90 ? ".high" : ""}`, { style: { width: `${used}%` } })),
    h("span.use-figure", {}, `${used}%`),
    h("span.use-reset", {}, each.resets ? t("Resets {}", whenOf(each.resets)) : ""),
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

export function mountAccounts(body, server) {
  const mine = !server;
  const list = h("div.use-list", {}, h("div.set-empty", {}, t("Loading…")));
  const github = h("div.use-card");
  const dock = h("div.set-dock", { hidden: true });
  let asking = 0;
  let heard = state.mineAt;
  let running = false;
  let console = state.console?.state;
  replace(body, list, dock);

  async function run(text) {
    if (!mine) openConsole();
    running = mine;
    paintDock();
    const sent = await attempt(() => api("POST", mine ? "/api/mine" : "/api/console", { text }));
    if (mine && sent) state.mine = sent;
    if (!sent) running = false;
    paintDock();
  }

  function answer(dialog, given) {
    attempt(() => api("POST", "/api/mine/dialog", { asked: dialog.asked, ...given }));
  }

  function badge(from) {
    if (!mine || from !== "server") return null;
    return h("span.status-pill", {}, t("From the server"));
  }

  function accountRow(account) {
    const own = account.from === "own" || !mine;
    const connects = server || state.allowed.providers;
    const connect = (label) => (connects ? h("button.btn", { onclick: () => run(`/provider ${account.id}`) }, label) : null);
    const button = !account.connected ? connect(t("Connect")) : own ? h("button.btn.ghost", { onclick: () => run(`/provider ${account.id} off`) }, t("Disconnect")) : connect(t("Use mine"));
    return h(
      "section.use-card",
      { "aria-label": account.label },
      h("div.use-head", {}, logo(account.id, "icon-l"), h("h2", {}, account.label), account.plan ? h("span.status-pill", {}, account.plan) : null, account.connected ? badge(account.from) : null, h("span.grow"), account.connected ? h("span.use-spent", {}, spentOf(account)) : null, button),
      (account.windows || []).map(windowRow),
      account.error ? h("p.use-note", {}, account.error) : null,
    );
  }

  function toolRow(tool) {
    const own = tool.from === "own" || !mine;
    return h("div.use-card.use-head", {}, h("h2", {}, tool.name), badge(tool.from), h("span.grow"), own ? h("button.btn.ghost", { onclick: () => run(`/tools remove ${tool.name}`) }, t("Disconnect")) : null);
  }

  function section(title, rows, button) {
    return [h("div.set-head", {}, h("h1", {}, title), h("span.grow"), button), rows.length ? rows : h("div.set-empty", {}, t("None connected"))];
  }

  async function load() {
    const ticket = ++asking;
    const found = await attempt(() => api("GET", `/api/accounts${server ? "?of=server&fresh=1" : ""}`));
    if (!found || ticket !== asking) return;
    const { providers, tools, sandboxed } = state.allowed;
    const accounts = providers || server ? found.accounts : found.accounts.filter((each) => each.connected);
    const ordered = [...accounts].sort((a, b) => Number(b.connected) - Number(a.connected));
    const locked = mine && !sandboxed && !state.may.manage;
    replace(
      list,
      locked ? h("p.use-note", {}, t("Connecting your own accounts needs the sandbox on this server. Ask an administrator.")) : null,
      section(t("AI"), ordered.map(accountRow)),
      mine || !state.allowed.own ? section(t("Repositories"), [github]) : null,
      section(t("Tools"), found.tools.map(toolRow), tools || server ? h("button.btn", { onclick: () => run("/tools") }, icon("plus"), t("Connect")) : null),
    );
  }

  function paintDock() {
    const dialog = mine ? pendingDialog(state.mine) : null;
    const busy = running && !dialog;
    dock.hidden = !dialog && !busy;
    if (dialog) replace(dock, dialogCard(dialog, (given) => answer(dialog, given)));
    else if (busy) replace(dock, h("div.ask.dialog", {}, h("div.dialog-wait", {}, h("span.working-mark", {}, h("i"), h("i"), h("i")), t("Working…"))));
  }

  function onKey(event) {
    const dialog = mine ? pendingDialog(state.mine) : null;
    if (!dialog || pickByKey(event) || event.key !== "Escape") return;
    event.preventDefault();
    closeDialog(dialog, (given) => answer(dialog, given));
  }
  document.addEventListener("keydown", onKey);

  githubRow(github);
  load();
  return {
    update: () => {
      const now = state.console?.state;
      if (server && now !== console) {
        console = now;
        if (now === "idle" || now === "failed") load();
      }
      if (heard !== state.mineAt) {
        heard = state.mineAt;
        const said = running ? outcomeOf(state.mine) : null;
        running = false;
        if (said) toast(said.text, said.error);
        load();
      }
      paintDock();
    },
    destroy: () => document.removeEventListener("keydown", onKey),
  };
}
