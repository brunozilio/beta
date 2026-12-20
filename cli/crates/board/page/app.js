import { h, icon, ago, replace } from "./dom.js";
import { mountBoard } from "./board.js";
import { mountSession } from "./session.js";
import { mountProjects } from "./projects.js";
import { mountSettings } from "./settings.js";
import { restore, sash } from "./sash.js";
import { consolePanel } from "./consolepanel.js";
import { named } from "./brand.js";
import { forgetDialogs } from "./dialogs.js";
import { openFoot } from "./foot.js";
import { learn, many, spoke, t } from "./words.js";

export const state = {
  cards: [],
  projects: [],
  skills: [],
  models: [],
  workspace: "",
  model: "",
  effort: "high",
  picked: JSON.parse(localStorage.getItem("board.picked") || "{}"),
  connections: {},
  view: { name: "board" },
  sidebarTab: "all",
  search: "",
  searching: false,
  hideDone: false,
  sidebar: window.innerWidth > 700,
  theme: localStorage.getItem("board.theme") || "dark",
  lastProject: localStorage.getItem("board.project") || "",
  docs: {},
  menu: { entries: [], arguments: {} },
  mentions: { agents: [], skills: [] },
  console: null,
  consoleOpen: false,
  mine: null,
  mineAt: 0,
  allowed: { providers: false, tools: false, shared: true, projects: false, sandboxed: true, own: true },
  person: "",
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

export async function api(method, path, body) {
  const response = await fetch(spoke(path), {
    method,
    headers: body ? { "Content-Type": "application/json" } : undefined,
    body: body ? JSON.stringify(body) : undefined,
  });
  const data = await response.json().catch(() => ({}));
  if (response.status === 401 && state.person) location.reload();
  if (!response.ok) throw new Error(data.error || t("{} {} answered {}", method, path, response.status));
  return data;
}

export function toast(message, error = false) {
  let stack = document.querySelector(".toast-stack");
  if (!stack) {
    stack = h("div.toast-stack");
    document.body.append(stack);
  }
  const element = h(`div.toast${error ? ".error" : ""}`, { role: error ? "alert" : "status" }, message.charAt(0).toUpperCase() + message.slice(1));
  stack.append(element);
  setTimeout(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return element.remove();
    element.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: "translateY(6px)" }], { duration: 160, easing: "ease-in", fill: "forwards" }).finished.then(() => element.remove());
  }, error ? 7000 : 3500);
}

export async function attempt(work) {
  try {
    return await work();
  } catch (error) {
    toast(error.message || String(error), true);
    return null;
  }
}

export function card(id) {
  return state.cards.find((each) => each.id === id);
}

export function pickDefaults(picked) {
  state.picked = picked;
  localStorage.setItem("board.picked", JSON.stringify(picked));
}

export function repoName(path) {
  for (const project of state.projects) {
    const found = project.repos.find((repo) => repo.path === path);
    if (found) return found.name;
  }
  return String(path || "").split("/").pop();
}

export function projectOf(card) {
  return state.projects.find((project) => project.id === card?.project);
}

export function projectName(card) {
  return projectOf(card)?.name || "";
}

export function open(view) {
  state.view = view;
  const hash = view.name === "card" ? `#/task/${view.id}` : view.name === "projects" ? `#/projects${view.id ? `/${view.id}` : ""}` : view.name === "settings" ? `#/settings/${view.id}` : "#/";
  if (location.hash !== hash) history.pushState(null, "", hash);
  render(true);
}

function fromHash() {
  const found = location.hash.match(/^#\/task\/([0-9a-f-]{36})/);
  const project = location.hash.match(/^#\/projects(?:\/([0-9a-f-]{36}|new))?/);
  const settings = location.hash.match(/^#\/settings\/([a-z]+)/);
  if (settings && state.may.drive) return (state.view = { name: "settings", id: settings[1] });
  state.view = found ? { name: "card", id: found[1] } : project ? { name: "projects", id: project[1] || "" } : { name: "board" };
}

function mark(item) {
  if (item.state === "running") return h("span.working-mark", {}, h("i"), h("i"), h("i"));
  if (item.state === "waiting") return h("span.dot.blue");
  if (item.state === "failed") return h("span.dot.red");
  if (item.column === "review") return h("span.dot.green");
  if (item.column === "done" || !item.items.length) return h("span.dot.none");
  return h("span.dot");
}

function visible() {
  const query = state.search.trim().toLowerCase();
  return state.cards.filter((item) => {
    if (state.sidebarTab === "issues" && item.source === "local") return false;
    if (state.sidebarTab === "local" && item.source !== "local") return false;
    if (state.hideDone && item.column === "done") return false;
    if (query && !`${item.key} ${item.title}`.toLowerCase().includes(query)) return false;
    return true;
  });
}

async function sync() {
  const done = await attempt(() => api("POST", "/api/jira/sync"));
  if (done) toast(done.added ? many("{} new task", "{} new tasks", done.added) : t("Up to date"));
}

function sidebar() {
  const tab = (name, label) =>
    h(`button.side-tab${state.sidebarTab === name ? ".on" : ""}`, { onclick: () => ((state.sidebarTab = name), render()) }, label);
  const rows = visible().map((item) =>
    h(
      `div.side-row${state.view.name === "card" && state.view.id === item.id ? ".on" : ""}`,
      { onclick: () => open({ name: "card", id: item.id }), title: item.key ? `${item.key} · ${item.title}` : item.title },
      h("span.mark", {}, mark(item)),
      h("span.name", {}, item.title),
      h("span.age", {}, ago(item.updatedAt)),
    ),
  );
  return h(
    "aside.sidebar",
    { class: state.sidebar ? "" : "hidden" },
    h(
      "div.side-head",
      {},
      h("button.side-title", { onclick: () => open({ name: "board" }), style: { textAlign: "left" } }, t("TASKS")),
      h("button.icon-btn", { title: t("Board"), "aria-label": t("Board"), onclick: () => open({ name: "board" }) }, icon("board", "icon-l")),
      h("button.icon-btn.drives", { title: t("New task"), "aria-label": t("New task"), onclick: () => newTask() }, icon("plus", "icon-l")),
      h("button.icon-btn.drives", { title: t("Sync issues"), "aria-label": t("Sync issues"), onclick: sync }, icon("refresh", "icon-l")),
      state.allowed.projects ? h(`button.icon-btn.drives${state.view.name === "projects" ? ".on" : ""}`, { title: t("Projects"), "aria-label": t("Projects"), onclick: () => open({ name: "projects" }) }, icon("repo", "icon-l")) : null,
      h(`button.icon-btn.drives${state.view.name === "settings" ? ".on" : ""}`, { title: t("Settings"), "aria-label": t("Settings"), onclick: () => open({ name: "settings", id: state.allowed.own ? "accounts" : "server" }) }, icon("sliders", "icon-l")),
    ),
    h(
      "div.side-tabs",
      {},
      tab("all", t("All")),
      tab("issues", t("Issues")),
      tab("local", t("Local")),
      h("span.spacer"),
      h(`button.icon-btn${state.hideDone ? ".on" : ""}`, { title: t("Hide done"), "aria-label": t("Hide done"), onclick: () => ((state.hideDone = !state.hideDone), render()) }, icon("filter")),
      h(`button.icon-btn${state.searching ? ".on" : ""}`, { title: t("Search"), "aria-label": t("Search"), onclick: () => ((state.searching = !state.searching), (state.search = ""), render()) }, icon("search")),
    ),
    state.searching
      ? h(
          "label.side-search",
          {},
          icon("search"),
          h("input", {
            value: state.search,
            placeholder: t("Search tasks"),
            autofocus: true,
            oninput: (event) => {
              state.search = event.target.value;
              renderSidebar();
              const input = document.querySelector(".side-search input");
              input?.focus();
              input?.setSelectionRange(input.value.length, input.value.length);
            },
          }),
        )
      : null,
    h(
      "div.side-list",
      {},
      rows.length
        ? rows
        : h(
            "div.side-empty",
            {},
            state.cards.length ? t("No matches") : t("No tasks yet"),
          ),
    ),
    state.person ? h("div.side-foot", {}, h("a.name", { href: "/own/account", title: t("Your account"), "aria-haspopup": "menu", onclick: foot }, state.person), h("button", { onclick: leave }, t("Sign out"))) : null,
  );
}

function foot(event) {
  event.preventDefault();
  openFoot(event.currentTarget, respoken);
}

async function leave() {
  await fetch("/api/leave", { method: "POST" });
  location.replace("/");
}

async function entered() {
  const me = await api("GET", "/api/me").catch(() => null);
  if (!me?.name) return;
  state.person = me.name;
  state.may = me.may;
  for (const [name, allowed] of Object.entries(me.may)) document.documentElement.classList.toggle(`cannot-${name}`, !allowed);
}

export function toggleTheme() {
  state.theme = state.theme === "dark" ? "light" : "dark";
  localStorage.setItem("board.theme", state.theme);
  document.documentElement.dataset.theme = state.theme;
  render();
}

export function newTask() {
  open({ name: "board" });
  requestAnimationFrame(() => document.querySelector(".board-compose textarea")?.focus());
}

let shell = null;
let mounted = null;
let mountedKey = "";

let sidebarShown = state.sidebar;
function renderSidebar() {
  const fresh = sidebar();
  shell.sidebar.replaceWith(fresh);
  shell.sidebar = fresh;
  if (state.sidebar && !sidebarShown && !window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    fresh.animate([{ opacity: 0, transform: "translateX(-10px)" }, { opacity: 1, transform: "none" }], { duration: 180, easing: "cubic-bezier(0.2, 0, 0, 1)" });
  }
  sidebarShown = state.sidebar;
}

let queued = false;
export function render(force = false) {
  if (force) {
    queued = false;
    paint(true);
    return;
  }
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
    const sideSash = sash({
      name: "side-w",
      label: t("Resize the task list"),
      measure: () => shell.sidebar.getBoundingClientRect().width,
      bounds: () => ({ min: 170, max: Math.min(520, window.innerWidth * 0.45) }),
    });
    shell = { sidebar: h("aside"), sideSash, main: h("main.main") };
    replace(app, shell.sidebar, sideSash, shell.main);
  }
  if (!(document.activeElement && document.activeElement.closest?.(".side-search"))) renderSidebar();
  shell.sideSash.hidden = !state.sidebar;
  const key = state.view.name === "card" ? `card:${state.view.id}` : state.view.name;
  if (state.view.name === "card" && !card(state.view.id)) {
    state.view = { name: "board" };
    return paint(true);
  }
  if (force || key !== mountedKey || !mounted) {
    mounted?.destroy?.();
    replace(shell.main);
    mounted =
      state.view.name === "card" ? mountSession(shell.main, state.view.id) : state.view.name === "projects" ? mountProjects(shell.main, state.view.id) : state.view.name === "settings" ? mountSettings(shell.main, state.view.id) : mountBoard(shell.main);
    mountedKey = key;
    if (!window.matchMedia("(prefers-reduced-motion: reduce)").matches) shell.main.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 140, easing: "ease-out" });
  }
  mounted.update();
  const panel = consolePanel();
  if (panel && panel.parentNode !== document.body) document.body.append(panel);
  for (const stale of document.querySelectorAll(".console-panel")) if (stale !== panel) stale.remove();
}

let source = null;

function listen() {
  source?.close();
  source = new EventSource(spoke("/api/events"));
  const opened = source;
  source.onmessage = (event) => {
    const changed = JSON.parse(event.data);
    if (changed.permissions) return load();
    if (changed.github) return;
    if (changed.mine || changed.accounts || changed.models) {
      if (changed.mine) state.mine = changed.mine;
      if (changed.accounts) state.mineAt++;
      if (changed.models) state.models = [...new Set([...changed.models, ...state.models])];
      return render();
    }
    if (changed.menu || changed.mentions || changed.console || changed.chosen) {
      if (changed.menu) {
        state.menu = changed.menu;
        const listed = (changed.menu.arguments?.model || []).map((each) => each.name);
        state.models = [...new Set([...listed, ...state.models])];
      }
      if (changed.chosen) {
        Object.assign(state, changed.chosen);
        pickDefaults({});
      }
      if (changed.mentions) state.mentions = changed.mentions;
      if (changed.console) state.console = changed.console;
      render();
      return;
    }
    const index = state.cards.findIndex((each) => each.id === changed.id);
    if (changed.gone) {
      if (index >= 0) state.cards.splice(index, 1);
    } else if (index >= 0) state.cards[index] = changed;
    else state.cards.unshift(changed);
    state.cards.sort((a, b) => b.updatedAt - a.updatedAt);
    render();
  };
  source.onerror = () => {
    opened.close();
    setTimeout(async () => {
      if (opened !== source) return;
      await load();
      listen();
    }, 2000);
  };
}

async function load() {
  const data = await attempt(() => api("GET", "/api/state"));
  if (!data) return;
  named(data.name);
  Object.assign(state, {
    cards: data.cards,
    projects: data.projects,
    skills: data.skills,
    models: data.models || [],
    workspace: data.workspace,
    model: data.model,
    effort: data.effort,
    connections: data.connections,
    menu: data.menu || { entries: [], arguments: {} },
    mentions: data.mentions || { agents: [], skills: [] },
    console: data.console || null,
    allowed: data.allowed || state.allowed,
  });
  if (!state.projects.some((project) => project.id === state.lastProject)) state.lastProject = "";
  render();
}

async function respoken() {
  await learn();
  await load();
  listen();
  const held = mounted?.keep?.();
  forgetDialogs();
  shell = null;
  render(true);
  mounted.take?.(held);
}

document.documentElement.dataset.theme = state.theme;
restore("side-w");
restore("agent-w");
fromHash();
window.addEventListener("popstate", () => {
  fromHash();
  render(true);
});
setInterval(() => render(), 30000);
setTimeout(async () => {
  const data = await api("GET", "/api/state").catch(() => null);
  if (data) state.connections = data.connections;
  render();
}, 3000);
await learn();
await entered();
await load();
listen();
