import { h, replace, toast } from "./dom.js";
import { mountBoard } from "./board.js";
import { mountDashboard } from "./dashboard.js";
import { mountEngineer } from "./engineer.js";
import { mountInbox } from "./inbox.js";
import { readTask, taskHash } from "./address.js";
import { mountTask, watchNewTab } from "./taskpane.js";
import { VIEWS } from "./views.js";
import { mountSettings } from "./settings.js";
import { readSettings, settingsHash } from "./settingspages.js";
import { mountSquads } from "./projects.js";
import { restore, sash } from "./sash.js";
import { consolePanel } from "./consolepanel.js";
import { bringDock, dockTyped, focusDock, hideDock, mountDock } from "./composer.js";
import { docOf } from "./diffs.js";
import { brand, named } from "./brand.js";
import { forgetDialogs } from "./dialogs.js";
import { waited, watchPresses } from "./pressed.js";
import { rightsOn } from "./rights.js";
import { onPhone, PHONE, shortcut, wideAt, WIDE } from "./rail.js";
import { commandField, openCommand } from "./command.js";
import { watchAlerts } from "./alerts.js";
import { inboxNow } from "./marks.js";
import { openShortcuts } from "./shortcuts.js";
import { squadOf } from "./squad.js";
import { neighbours } from "./stages.js";
import { createSide, pickSquad } from "./side.js";
import { watchTips } from "./tips.js";
import { createTop, trail } from "./top.js";
import { learn, many, spoke, t } from "./words.js";
import { createHearing, createNetwork } from "./network.js";
import { createUpdating, heldBack } from "./updating.js";
import { heardTask, reloaded } from "./tasksync.js";
import { createStay, watchUse } from "./stay.js";
import { gathered, handedBack } from "./typing.js";
import { watchFocus } from "/own/focus.js";
import { keepTyped, typedBy } from "/own/kept.js";
import { settle } from "/own/language.js";

export { toast };

export const state = {
  ready: false,
  version: "",
  updating: null,
  cards: [],
  projects: [],
  squad: "",
  squads: [],
  role: "",
  people: [],
  skills: [],
  models: [],
  workspace: "",
  effort: "high",
  listing: false,
  smalls: {},
  picked: JSON.parse(localStorage.getItem("board.picked") || "{}"),
  connections: {},
  view: { name: "board" },
  wide: wideAt(localStorage.getItem(WIDE), window.innerWidth),
  theme: localStorage.getItem("board.theme") || "dark",
  docs: {},
  menu: { entries: [], arguments: {} },
  mentions: { agents: [], skills: [] },
  console: null,
  consoleOpen: false,
  mine: null,
  mineAt: 0,
  allowed: { tools: false, shared: true, sandboxed: true, own: true },
  person: "",
  me: { id: "", name: "", photo: "" },
  may: { approve: true, drive: true, manage: true },
};

export function isSkill(name) {
  return state.skills.some((skill) => skill.name === name) || state.mentions.skills.some((skill) => skill.name === name);
}

export function isCommand(text) {
  const found = String(text).trim().match(/^\/([^\s/]+)/);
  if (String(text).trim().startsWith("!")) return true;
  if (!found || isSkill(found[1])) return false;
  return state.menu.entries.some((entry) => entry.name === found[1]);
}

const PATIENCE = 4000;
let who = "";
let asking = 0;
let ending = false;

async function ended() {
  if (ending) return;
  ending = true;
  const last = Date.now() + PATIENCE;
  do await new Promise((done) => setTimeout(done, 50));
  while (asking && Date.now() < last);
  keepTyped(who, gathered({ docs: state.docs, dock: dockTyped() }));
  location.reload();
}

export async function api(method, path, body) {
  if (heldBack(state.updating, method, path)) throw new Error(t("Nothing can change until the update ends."));
  asking += 1;
  const sent = fetch(spoke(path), {
    method,
    headers: body ? { "Content-Type": "application/json" } : undefined,
    body: body ? JSON.stringify(body) : undefined,
  });
  if (method !== "GET") waited(sent);
  const response = await sent.finally(() => (asking -= 1)).catch(unreached);
  network.found();
  const data = await response.json().catch(() => ({}));
  if (response.status === 401 && who) ended();
  if (!response.ok) throw new Error(data.error || t("{} {} answered {}", method, path, response.status));
  return data;
}

function unreached(error) {
  if (!(error instanceof TypeError)) throw error;
  network.lost();
  throw Object.assign(new Error(t("No connection.")), { unreached: true });
}

export async function attempt(work) {
  try {
    return await work();
  } catch (error) {
    if (!ending && !(error.unreached && network.down())) toast(error.message || String(error), true);
    return null;
  }
}

export function card(id) {
  return state.cards.find((each) => each.id === id);
}

export const mayOn = (card) => rightsOn(card, { me: state.me.id, may: state.may, people: state.people });

export function pickDefaults(picked) {
  state.picked = picked;
  localStorage.setItem("board.picked", JSON.stringify(picked));
}

function projectOf(card) {
  return state.projects.find((project) => project.id === card?.project);
}

export function projectName(card) {
  return projectOf(card)?.name || "";
}

const ROUTES = [
  { name: "card", hash: (view) => taskHash(view, VIEWS), read: (hash) => readTask(hash, VIEWS), view: (found) => ({ name: "card", ...found }), mount: mountTask },
  { name: "projects", hash: (view) => `#/projects${view.id ? `/${view.id}` : ""}`, read: (hash) => hash.match(/^#\/projects(?:\/([0-9a-f-]{36}|new))?/)?.slice(1, 2), mount: mountSquads },
  { name: "settings", hash: settingsHash, read: readSettings, mount: mountSettings },
  { name: "inbox", hash: () => "#/inbox", read: (hash) => hash.match(/^#\/inbox()$/)?.slice(1, 2), mount: (main) => mountInbox(main) },
  { name: "dashboard", hash: () => "#/dashboard", read: (hash) => hash.match(/^#\/dashboard()(?:\?|$)/)?.slice(1, 2), mount: (main) => mountDashboard(main) },
  { name: "engineer", hash: () => "#/maintenance", read: (hash) => hash.match(/^#\/(?:maintenance|engineer)()$/)?.slice(1, 2), mount: mountEngineer },
  { name: "board", hash: () => "#/", read: () => [""], mount: (main) => mountBoard(main) },
];

const routeOf = (view) => ROUTES.find((route) => route.name === view.name) || ROUTES[ROUTES.length - 1];

const keyOf = (view) => (view.name === "card" ? `card:${view.id}` : view.name);

const staying = (before, after) => ["card", "settings"].includes(after.name) && keyOf(before) === keyOf(after);

export function open(view) {
  const before = state.view;
  state.view = view;
  const hash = routeOf(state.view).hash(state.view);
  if (location.hash !== hash) history.pushState({ within: true }, "", hash);
  render(!staying(before, state.view));
}

export function goBack() {
  if (history.state?.within) return history.back();
  open({ name: "board" });
}

function fromHash() {
  for (const route of ROUTES) {
    const found = route.read(location.hash);
    if (found) return (state.view = route.view ? route.view(found) : route.name === "board" ? { name: "board" } : { name: route.name, id: found[0] || "" });
  }
}

async function entered() {
  const me = await api("GET", "/api/me").catch(() => null);
  if (!me?.name) return;
  state.person = me.name;
  who = me.id;
  handedBack(typedBy(who), { docOf, dock: bringDock });
  state.may = me.may;
  await learnMe();
  for (const [name, allowed] of Object.entries(me.may)) document.documentElement.classList.toggle(`cannot-${name}`, !allowed);
}

export async function learnMe(told = null) {
  const profile = told || (await api("GET", "/api/profile").catch(() => null));
  if (!profile?.id) return;
  state.me = { id: profile.id, name: profile.name || state.person, photo: typeof profile.photo === "string" ? profile.photo : "" };
  render();
}

export const THEMES = ["light", "dark", "system"];

export function setTheme(theme) {
  if (!THEMES.includes(theme)) return;
  state.theme = theme;
  localStorage.setItem("board.theme", theme);
  window.dispatchEvent(new Event("board-theme"));
  render();
}

export function shownTheme() {
  return document.documentElement.dataset.theme === "light" ? "light" : "dark";
}

export function toggleTheme() {
  setTheme(shownTheme() === "dark" ? "light" : "dark");
}

const allClear = () => state.view.name === "inbox" && (!state.view.task || !inboxNow().open.length);

export function newTask() {
  if (["card", "settings", "projects", "dashboard", "engineer"].includes(state.view.name) || allClear()) open({ name: "board" });
  focusDock(true);
}

export function goTo(place) {
  if (place === "account") return open({ name: "settings", id: "profile" });
  if (place === "settings") return open({ name: "settings", id: "" });
  open({ name: place });
}

export async function sync() {
  const done = await attempt(() => api("POST", "/api/jira/sync"));
  if (done) toast(done.added ? many("{} new task", "{} new tasks", done.added) : t("Up to date"));
}

export function hopTask(by) {
  const { prev, next } = neighbours(state, state.view.id);
  const target = by < 0 ? prev : next;
  if (target) open({ name: "card", id: target.id, look: state.view.look });
}

let shell = null;
let mounted = null;
let mountedKey = "";
let loaded = false;

let hideTip = () => {};

export function widen(wanted, keep = true) {
  const next = wanted && !onPhone();
  state.wide = next;
  if (keep) localStorage.setItem(WIDE, next ? "1" : "0");
  if (keep && tucked !== null) tucked = next;
  hideTip();
  if (!shell) return;
  const panel = shell.main.parentNode;
  const from = panel?.getBoundingClientRect?.().left || 0;
  const facing = card(state.view.name === "card" ? state.view.id : state.view.task);
  document.documentElement.classList.toggle("reads-only", !mayOn(facing).approve);
  shell.side.update();
  document.documentElement.style.setProperty("--rail-now", next ? "var(--side-w, 232px)" : "56px");
  slide(panel, from);
}

function slide(panel, from) {
  const by = from - (panel?.getBoundingClientRect?.().left || 0);
  if (!from || !by || onPhone() || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  panel.animate([{ transform: `translateX(${by}px)` }, { transform: "none" }], { duration: 200, easing: "cubic-bezier(0.23, 1, 0.32, 1)" });
}

let tucked = null;

function tuck() {
  const inside = state.view.name === "settings";
  if (inside === (tucked !== null)) return;
  const before = tucked;
  tucked = inside ? state.wide : null;
  widen(inside ? false : before, false);
}

let queued = false;
export function render(force = false) {
  if (force) {
    queued = false;
    paint(true);
    return;
  }
  if (document.hidden) setTimeout(watchAlerts, 0);
  if (queued) return;
  queued = true;
  requestAnimationFrame(() => {
    if (!queued) return;
    queued = false;
    paint(false);
  });
}

function paint(force) {
  if (!shell) {
    const app = document.getElementById("app");
    const side = createSide();
    const sideSash = sash({
      name: "side-w",
      label: t("Resize the task list"),
      measure: () => side.element.getBoundingClientRect().width,
      bounds: () => ({ min: 180, max: Math.min(360, window.innerWidth * 0.45) }),
      shut: () => !state.wide,
      onShut: (shut) => widen(!shut),
    });
    const top = createTop(open, { lead: [commandField()] });
    const main = h("main.main", { tabindex: "-1" });
    shell = { side, sideSash, top, main };
    replace(app, side.element, sideSash, h("div.panel", {}, top.element, main));
    widen(state.wide, false);
  }
  tuck();
  if (state.view.name === "card") {
    if (!loaded) return;
    const kept = Boolean(card(state.view.id));
    if (!kept && mountedKey !== keyOf(state.view)) toast(t("This task no longer exists"));
    if (!kept) state.view = { name: "board" };
    const hash = routeOf(state.view).hash(state.view);
    if (location.hash !== hash) history.replaceState(history.state, "", hash);
    if (!kept) return paint(true);
  }
  if (["dashboard", "engineer"].includes(state.view.name) && !state.may.manage) {
    state.view = { name: "board" };
    history.replaceState(history.state, "", routeOf(state.view).hash(state.view));
    return paint(true);
  }
  const facing = card(state.view.name === "card" ? state.view.id : state.view.task);
  document.documentElement.classList.toggle("reads-only", !mayOn(facing).approve);
  shell.side.update();
  shell.top.element.hidden = state.view.name === "card";
  const home = squadOf(state)?.name || state.workspace.split("/").filter(Boolean).pop() || brand.title;
  const squad = state.view.name === "projects" ? (state.view.id === "new" ? t("New squad") : state.projects.find((project) => project.id === (state.view.id || state.projects[0]?.id))?.name || "") : "";
  shell.top.update(trail(state.view, { workspace: home, pick: onPhone() && state.squads.length > 1 ? pickSquad : null, key: card(state.view.id)?.key || "", title: card(state.view.id)?.title || "", waiting: inboxNow().open.length, squad }));
  const key = keyOf(state.view);
  if (force || key !== mountedKey || !mounted) {
    window.dispatchEvent(new Event("board-mount"));
    mounted?.destroy?.();
    replace(shell.main);
    replace(shell.top.tools);
    mounted = routeOf(state.view).mount(shell.main, state.view, shell.top.tools);
    const moved = Boolean(mountedKey) && mountedKey !== key;
    mountedKey = key;
    shell.main.setAttribute("aria-label", document.querySelector(".top:not([hidden]) .crumb-title")?.textContent || "");
    if (moved && (document.activeElement === document.body || !document.activeElement?.isConnected)) shell.main.focus({ preventScroll: true });
    if (!window.matchMedia("(prefers-reduced-motion: reduce)").matches) shell.main.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 150, easing: "cubic-bezier(0.25, 0.46, 0.45, 0.94)" });
  }
  mounted.update();
  watchAlerts();
  follow();
  if (state.view.name === "settings" || mounted.foot === null) hideDock(shell.main.parentNode);
  else mountDock(shell.main.parentNode, mounted.foot);
  const panel = consolePanel();
  if (panel && panel.parentNode !== document.body) document.body.append(panel);
  for (const stale of document.querySelectorAll(".console-panel")) if (stale !== panel) stale.remove();
}

const network = createNetwork({ again: () => reload(), back: () => toast(t("Connected again")), quiet: () => ending || updates.covered() || Boolean(state.updating) });

let source = null;
let followed = "";
const updates = createUpdating({ state, ask: (method, path) => attempt(() => api(method, path)), again: ended, lifted: () => reload() });

const hearing = createHearing({ lost: listenAgain });

async function listenAgain() {
  const silent = source;
  if (!silent || updates.covered()) return;
  await reload();
  if (silent === source) listen();
}

function follow() {
  const wanted = state.view.name === "card" ? state.view.id : "";
  if (source && wanted && wanted !== followed) listen();
}

function listen() {
  const before = source;
  followed = state.view.name === "card" ? state.view.id : "";
  source = new EventSource(spoke(`/api/events?brief=1${followed ? `&task=${followed}` : ""}`));
  const opened = source;
  hearing.hears();
  source.onopen = () => before?.close();
  source.addEventListener("beat", hearing.hears);
  source.onmessage = (event) => {
    hearing.hears();
    const changed = JSON.parse(event.data);
    if ("updating" in changed) {
      state.updating = changed.updating;
      updates.show();
      return render();
    }
    if (changed.permissions || changed.accounts) {
      if (changed.accounts) state.mineAt++;
      return reload();
    }
    if (changed.github) return;
    if (changed.lanes) {
      state.lanes = changed.lanes;
      return render();
    }
    if (changed.mine) {
      state.mine = changed.mine;
      return render();
    }
    if (changed.menu || changed.mentions || changed.console) {
      if (changed.menu) {
        state.menu = changed.menu;
        const listed = (changed.menu.arguments?.model || []).map((each) => each.name);
        state.models = [...new Set([...listed, ...state.models])];
      }
      if (changed.mentions) state.mentions = changed.mentions;
      if (changed.console) state.console = changed.console;
      render();
      return;
    }
    if (changed.task && changed.task !== followed) return;
    state.cards = heardTask(state.cards, changed);
    render();
  };
  source.onerror = () => {
    hearing.hears();
    before?.close();
    opened.close();
    setTimeout(async () => {
      if (opened !== source) return;
      if (updates.covered()) return listen();
      const me = who ? await api("GET", "/api/me").catch(() => null) : null;
      if (me && me.id !== who) return ended();
      await reload();
      listen();
    }, 2000);
  };
}

export async function reload() {
  const data = await attempt(() => api("GET", "/api/state?brief=1"));
  if (!data && loaded) return;
  loaded = true;
  if (!data) return render();
  if (state.version && data.version !== state.version) return ended();
  named(data.name);
  Object.assign(state, {
    ready: true,
    cards: reloaded(state.cards, data.cards, followed),
    projects: data.projects,
    squad: data.squad || "",
    squads: Array.isArray(data.squads) ? data.squads : [],
    role: data.role || "",
    people: Array.isArray(data.people) ? data.people : [],
    skills: data.skills,
    models: data.models || [],
    workspace: data.workspace,
    listing: Boolean(data.listing),
    smalls: data.smalls || {},
    effort: data.effort,
    connections: data.connections,
    menu: data.menu || { entries: [], arguments: {} },
    mentions: data.mentions || { agents: [], skills: [] },
    console: data.console || null,
    allowed: data.allowed || state.allowed,
    lanes: data.lanes || {},
    version: data.version || "",
    updating: data.updating || null,
  });
  updates.show();
  render();
}

export async function respoken() {
  await learn();
  await reload();
  listen();
  const held = mounted?.keep?.();
  forgetDialogs();
  shell = null;
  render(true);
  mounted.take?.(held);
}

hideTip = watchTips(document.body);
watchFocus();
watchPresses(document);
watchNewTab(document);
let chorded = 0;

function allowed(wanted) {
  if (wanted === "compose") return state.may.drive;
  if (wanted === "write") return state.may.drive && (state.view.name === "board" || allClear());
  if (["go:projects", "go:dashboard", "go:engineer"].includes(wanted)) return state.may.manage;
  if (wanted === "go:settings") return state.may.drive;
  if (wanted.startsWith("task:")) return state.view.name === "card";
  return true;
}

window.addEventListener("keydown", (event) => {
  const wanted = shortcut(event, Date.now() - chorded);
  chorded = wanted === "chord" ? Date.now() : 0;
  if (!wanted || wanted === "chord" || !allowed(wanted)) return;
  event.preventDefault();
  if (wanted === "command") openCommand();
  else if (wanted === "help") openShortcuts();
  else if (wanted === "rail") widen(!state.wide);
  else if (wanted.startsWith("go:")) goTo(wanted.slice(3));
  else if (wanted.startsWith("task:")) hopTask(wanted === "task:next" ? 1 : -1);
  else newTask();
});
restore("side-w");
restore("agent-w");
fromHash();
window.addEventListener("popstate", () => {
  const before = state.view;
  fromHash();
  render(!staying(before, state.view));
});
window.matchMedia(PHONE).addEventListener("change", () => {
  widen(wideAt(localStorage.getItem(WIDE), window.innerWidth), false);
  render();
});
setInterval(() => render(), 30000);
setInterval(hearing.check, 5000);
setTimeout(async () => {
  const connections = await api("GET", "/api/connections").catch(() => null);
  if (connections) state.connections = connections;
  render();
}, 3000);
const spoken = await learn();
if (spoken && (await settle(spoken))) await learn();
await entered();
const used = createStay({ send: () => api("POST", "/api/stay") });
watchUse(used);
used();
await reload();
listen();
