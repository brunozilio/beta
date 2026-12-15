import { h, icon, ago, replace } from "./dom.js";
import { mountBoard } from "./board.js";
import { mountSession } from "./session.js";

export const state = {
  cards: [],
  repos: [],
  skills: [],
  workspace: "",
  model: "",
  effort: "high",
  connections: {},
  view: { name: "board" },
  sidebarTab: "all",
  search: "",
  searching: false,
  hideDone: false,
  details: false,
  sidebar: window.innerWidth > 900,
  theme: localStorage.getItem("board.theme") || "dark",
  lastRepo: localStorage.getItem("board.repo") || "",
  docs: {},
};

export async function api(method, path, body) {
  const response = await fetch(path, {
    method,
    headers: body ? { "Content-Type": "application/json" } : undefined,
    body: body ? JSON.stringify(body) : undefined,
  });
  const data = await response.json().catch(() => ({}));
  if (!response.ok) throw new Error(data.error || `${method} ${path} answered ${response.status}`);
  return data;
}

export function toast(message, error = false) {
  let stack = document.querySelector(".toast-stack");
  if (!stack) {
    stack = h("div.toast-stack");
    document.body.append(stack);
  }
  const element = h(`div.toast${error ? ".error" : ""}`, { role: error ? "alert" : "status" }, message);
  stack.append(element);
  setTimeout(() => element.remove(), error ? 7000 : 3500);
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

export function modelLabel(model) {
  const id = String(model || "").split(":").pop();
  const found = id.match(/(opus|sonnet|haiku|fable)-(\d+)(?:-(\d+))?/i);
  if (!found) return id || "Default model";
  const name = found[1][0].toUpperCase() + found[1].slice(1);
  return `${name} ${found[2]}${found[3] ? `.${found[3]}` : ""}`;
}

export function repoName(path) {
  return state.repos.find((repo) => repo.path === path)?.name || String(path || "").split("/").pop();
}

export function open(view) {
  state.view = view;
  const hash = view.name === "card" ? `#/task/${view.id}` : "#/";
  if (location.hash !== hash) history.pushState(null, "", hash);
  render(true);
}

function fromHash() {
  const found = location.hash.match(/^#\/task\/([0-9a-f-]{36})/);
  state.view = found ? { name: "card", id: found[1] } : { name: "board" };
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
    if (state.sidebarTab === "jira" && item.source !== "jira") return false;
    if (state.sidebarTab === "local" && item.source !== "local") return false;
    if (state.hideDone && item.column === "done") return false;
    if (query && !`${item.key} ${item.title}`.toLowerCase().includes(query)) return false;
    return true;
  });
}

async function sync() {
  const done = await attempt(() => api("POST", "/api/jira/sync"));
  if (done) toast(done.added ? `${done.added} new ${done.added === 1 ? "task" : "tasks"} from Jira` : "Jira is up to date");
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
  const conn = state.connections;
  const jiraOk = conn.jira && !String(conn.jira).startsWith("error");
  return h(
    "aside.sidebar",
    { class: state.sidebar ? "" : "hidden" },
    h(
      "div.side-head",
      {},
      h("button.side-title", { onclick: () => open({ name: "board" }), style: { textAlign: "left" } }, "BETA: TASKS"),
      h("button.icon-btn", { title: "Board", "aria-label": "Board", onclick: () => open({ name: "board" }) }, icon("board", "icon-l")),
      h("button.icon-btn", { title: "New task", "aria-label": "New task", onclick: () => newTask() }, icon("plus", "icon-l")),
      h("button.icon-btn", { title: "Sync Jira", "aria-label": "Sync Jira", onclick: sync }, icon("refresh", "icon-l")),
    ),
    h(
      "div.side-tabs",
      {},
      tab("all", "All"),
      tab("jira", "Jira"),
      tab("local", "Local"),
      h("span.spacer"),
      h(`button.icon-btn${state.hideDone ? ".on" : ""}`, { title: "Hide done", "aria-label": "Hide done", onclick: () => ((state.hideDone = !state.hideDone), render()) }, icon("filter")),
      h(`button.icon-btn${state.searching ? ".on" : ""}`, { title: "Search", "aria-label": "Search", onclick: () => ((state.searching = !state.searching), (state.search = ""), render()) }, icon("search")),
    ),
    state.searching
      ? h(
          "label.side-search",
          {},
          icon("search"),
          h("input", {
            value: state.search,
            placeholder: "Search tasks",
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
            state.cards.length ? "No task matches." : state.connections.jiraConfigured ? "No tasks yet. Sync Jira or describe one on the board." : "No tasks yet. Describe one on the board, or connect Jira with /tools add jira.",
          ),
    ),
    state.details
      ? h(
          "div.conn",
          {},
          h("div.conn-row", {}, icon("jira"), "Jira", h("b", {}, jiraOk ? conn.jira : state.connections.jiraConfigured ? conn.jira || "checking…" : "not connected")),
          h("div.conn-row", {}, icon("pull"), "GitHub", h("b", {}, conn.github || "run gh auth login")),
          h("div.conn-row", {}, icon("repo"), "Workspace", h("b", { title: state.workspace }, state.workspace.split("/").pop())),
          h(
            "div.conn-row",
            {},
            icon(state.theme === "dark" ? "moon" : "sun"),
            "Theme",
            h("button", { style: { color: "var(--link)" }, onclick: toggleTheme }, state.theme === "dark" ? "Dark" : "Light"),
          ),
        )
      : null,
    h(
      "div.side-foot",
      {},
      h(
        "button.grow",
        { onclick: () => ((state.details = !state.details), render()) },
        icon(state.details ? "down" : "up"),
        h("span", {}, "Jira and GitHub"),
        h("span.dot", { class: jiraOk && conn.github ? "green" : "", style: { marginLeft: "2px" } }),
      ),
      h("button.link", { onclick: () => ((state.details = !state.details), render()) }, "View details"),
    ),
  );
}

function toggleTheme() {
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

function renderSidebar() {
  const fresh = sidebar();
  shell.sidebar.replaceWith(fresh);
  shell.sidebar = fresh;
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
    shell = { sidebar: h("aside"), main: h("main.main") };
    replace(app, shell.sidebar, shell.main);
  }
  if (!(document.activeElement && document.activeElement.closest?.(".side-search"))) renderSidebar();
  const key = state.view.name === "card" ? `card:${state.view.id}` : "board";
  if (state.view.name === "card" && !card(state.view.id)) {
    state.view = { name: "board" };
    return paint(true);
  }
  if (force || key !== mountedKey || !mounted) {
    mounted?.destroy?.();
    replace(shell.main);
    mounted = state.view.name === "card" ? mountSession(shell.main, state.view.id) : mountBoard(shell.main);
    mountedKey = key;
  }
  mounted.update();
}

function listen() {
  const source = new EventSource("/api/events");
  source.onmessage = (event) => {
    const changed = JSON.parse(event.data);
    const index = state.cards.findIndex((each) => each.id === changed.id);
    if (changed.gone) {
      if (index >= 0) state.cards.splice(index, 1);
    } else if (index >= 0) state.cards[index] = changed;
    else state.cards.unshift(changed);
    state.cards.sort((a, b) => b.updatedAt - a.updatedAt);
    render();
  };
  source.onerror = () => {
    source.close();
    setTimeout(async () => {
      await load();
      listen();
    }, 2000);
  };
}

async function load() {
  const data = await attempt(() => api("GET", "/api/state"));
  if (!data) return;
  Object.assign(state, {
    cards: data.cards,
    repos: data.repos,
    skills: data.skills,
    workspace: data.workspace,
    model: data.model,
    effort: data.effort,
    connections: data.connections,
  });
  if (!state.repos.some((repo) => repo.path === state.lastRepo)) state.lastRepo = state.repos[0]?.path || "";
  render();
}

document.documentElement.dataset.theme = state.theme;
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
await load();
listen();
