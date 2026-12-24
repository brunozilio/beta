import { mountAccounts } from "./accounts.js";
import { api, attempt, card, open, state, toast } from "./app.js";
import { mountAlerts } from "./alertspage.js";
import { mountApps } from "./apps.js";
import { mountAudit } from "./audit.js";
import { workedCard } from "./auditacts.js";
import { mountChrome } from "./chrome.js";
import { h, icon, replace } from "./dom.js";
import { mountHome } from "./home.js";
import { todosNow } from "./homeview.js";
import { mountIdp } from "./idp.js";
import { mountKeys } from "./keys.js";
import { mountPeople } from "./users.js";
import { mountProfile } from "./profile.js";
import { createPulse } from "./pulse.js";
import { mountQueue } from "./queuepage.js";
import { onPhone } from "./rail.js";
import { stepOf } from "./setkit.js";
import { foundIn } from "./settingsfind.js";
import { mountServer } from "./server.js";
import { groupsOf, HOME, pageAt, pagesOf } from "./settingspages.js";
import { mountUsage } from "./spending.js";
import { t } from "./words.js";

const ask = (method, path, body) => attempt(() => api(method, path, body));
const MOUNTS = { home: mountHome, profile: mountProfile, alerts: mountAlerts, accounts: mountAccounts, apps: mountApps, keys: mountKeys, browser: mountChrome, people: mountPeople, signin: mountIdp, queue: mountQueue, server: mountServer, activity: mountAudit, usage: mountUsage };
const LENT = ["home", "accounts"];

export function mountSettings(root) {
  const pulse = createPulse();
  const nav = h("nav.set-nav", { "aria-label": t("Settings"), onkeydown: steer });
  const body = h("div.set-body");
  const page = h("section.pane.set-page", {}, nav, body);
  let drawn = "";
  let shown = "";
  let given = "";
  let listed = false;
  let heard = state.mineAt;
  let pane = null;
  const known = { card, worked: (session, folder) => workedCard(state.cards, session, folder), squads: () => state.projects, squad: (id) => state.projects.some((each) => each.id === id), people: () => state.people, manages: () => state.may.manage };
  const ctx = { api, ask, toast, known, pulse, back, visit, body };

  function visit(id, act = "") {
    listed = !state.view.id;
    open({ name: "settings", id, act });
  }

  function back() {
    if (listed && history.state?.within) return history.back();
    open({ name: "settings", id: "" });
  }

  function steer(event) {
    const all = [...nav.querySelectorAll("button")];
    const next = stepOf(event.key, all.indexOf(event.target), all.length);
    if (next < 0) return;
    event.preventDefault();
    all[next].focus();
  }

  function item(each, options) {
    return h("button.set-go", { type: "button", "data-page": each.id, onclick: () => visit(each.id) }, icon(each.icon), h("span", {}, each.name, options.length ? h("small", {}, options.join(", ")) : null), h("i.set-dot", { hidden: true }));
  }

  const pages = h("div.set-pages");
  const search = h("input", { type: "search", placeholder: t("Search settings"), "aria-label": t("Search settings"), spellcheck: "false", autocomplete: "off", oninput: menu, onkeydown: seek });

  function seek(event) {
    if (event.key === "Escape" && search.value) return (event.preventDefault(), (search.value = ""), menu());
    const first = pages.querySelector(".set-go");
    if (event.key === "Enter" && search.value && first) return (event.preventDefault(), visit(first.dataset.page));
    if (event.key === "ArrowDown") return (event.preventDefault(), first?.focus());
  }

  function menu() {
    const found = new Map(foundIn(state.may, search.value).map((each) => [each.id, each.options]));
    const groups = groupsOf(state.may).map((group) => ({ ...group, pages: group.pages.filter((each) => found.has(each.id)) }));
    const shown = groups.filter((group) => group.pages.length);
    replace(pages, shown.length ? shown.map((group) => [group.name ? h("h2", {}, group.name) : null, group.pages.map((each) => item(each, found.get(each.id)))]) : h("p.set-quiet", {}, t("Nothing found")));
    mark();
  }

  replace(nav, h("h1", {}, t("Settings")), h("label.set-search", {}, icon("search"), search), pages);

  function mark() {
    const waiting = new Set(todosNow(pulse, state).map((each) => each.page));
    for (const each of nav.querySelectorAll(".set-go")) {
      const waits = waiting.has(each.dataset.page);
      each.querySelector(".set-dot").hidden = !waits;
      if (waits) each.setAttribute("aria-description", t("Needs attention"));
      else each.removeAttribute("aria-description");
      if (each.dataset.page === shown) each.setAttribute("aria-current", "page");
      else each.removeAttribute("aria-current");
    }
  }

  function swap(id) {
    const before = shown;
    pane?.destroy?.();
    shown = id;
    replace(body);
    body.scrollTop = 0;
    body.className = `set-body at-${id}`;
    const box = h("div.set-in");
    body.append(box);
    pane = MOUNTS[id](box, { ...ctx, act: state.view.act || "" }) || {};
    if (state.view.act) state.view = { ...state.view, act: "" };
    return before;
  }

  function settle(before) {
    if (!before || !onPhone()) return;
    const stop = state.view.id ? body.querySelector("h1") : nav.querySelector(`[data-page="${before}"]`);
    stop?.focus({ preventScroll: true });
  }

  function update() {
    const allowed = JSON.stringify(pagesOf(state.may).map((each) => each.id));
    if (allowed !== drawn) {
      drawn = allowed;
      shown = "";
      menu();
    }
    const lent = JSON.stringify(state.allowed);
    if (lent !== given && LENT.includes(shown)) shown = "";
    given = lent;
    if (heard !== state.mineAt) {
      heard = state.mineAt;
      if (state.may.drive) pulse.load("accounts");
    }
    const wanted = state.view.id ? pageAt(state.may, state.view.id).id : HOME;
    const chosen = page.classList.contains("chosen");
    page.classList.toggle("chosen", Boolean(state.view.id));
    if (wanted !== shown || state.view.act) settle(swap(wanted));
    else {
      pane?.update?.();
      if (chosen !== Boolean(state.view.id)) settle(shown);
    }
    mark();
  }

  root.append(page);
  const quiet = pulse.hear(mark);
  pulse.begin();
  return {
    update,
    keep: () => pane?.keep?.(),
    take: (held) => pane?.take?.(held),
    destroy: () => {
      quiet();
      pane?.destroy?.();
    },
  };
}
