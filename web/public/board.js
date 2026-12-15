import { h, icon, replace, ago } from "./dom.js";
import { api, attempt, open, repoName, state, toast } from "./app.js";
import { createComposer } from "./composer.js";

const COLUMNS = [
  { id: "backlog", name: "Backlog", empty: "Tasks from Jira and the ones you describe land here." },
  { id: "planning", name: "Planning", empty: "Drag a task here to have Beta plan it." },
  { id: "working", name: "Working", empty: "Approved plans being built." },
  { id: "review", name: "Review", empty: "Pull requests waiting for review." },
  { id: "done", name: "Done", empty: "Merged work." },
];

function said(card) {
  if (card.state === "failed") {
    const error = [...card.items].reverse().find((item) => item.kind === "error");
    return error ? error.text.split("\n")[0] : "Stopped";
  }
  if (card.state === "waiting") {
    const asked = [...card.items].reverse().find((item) => item.kind === "ask" && item.status === "pending");
    if (asked?.ask === "permission") return `Asks to use ${asked.tool}`;
    if (asked?.ask === "question") return asked.questions?.[0]?.text || "Has a question";
    return "Plan ready for review";
  }
  if (card.state === "running") {
    const last = [...card.items].reverse().find((item) => item.kind === "tool" || item.kind === "text" || item.kind === "agent");
    if (!last) return "Starting…";
    if (last.kind === "text") return last.text.split("\n")[0];
    if (last.kind === "agent") return `Agent ${last.label}`;
    const input = last.input || {};
    const target = input.description || input.file_path?.split("/").pop() || input.pattern || input.command || "";
    return `${last.name} ${String(target).slice(0, 60)}`;
  }
  const result = [...card.items].reverse().find((item) => item.kind === "result");
  return result ? result.text.split("\n")[0] : "";
}

function stateMark(card) {
  if (card.state === "running") return h("span.state", {}, h("span.working-mark", {}, h("i"), h("i"), h("i")), "Working");
  if (card.state === "waiting") return h("span.state", { style: { color: "var(--link)" } }, h("span.dot.blue"), "Needs you");
  if (card.state === "failed") return h("span.state", { style: { color: "var(--red-text)" } }, h("span.dot.red"), "Failed");
  return null;
}

function pullBadge(pull) {
  const merged = pull.state === "MERGED";
  const kind = merged ? "merged" : pull.checks || "";
  return h(
    `a.pr${kind ? `.${kind}` : ""}`,
    { href: pull.url, target: "_blank", rel: "noreferrer", onclick: (event) => event.stopPropagation(), title: `${pull.state.toLowerCase()}${pull.checks ? ` · checks ${pull.checks}` : ""}` },
    icon(merged ? "merged" : "pull"),
    `#${pull.number}`,
  );
}

function tile(card) {
  const element = h(
    `article.card${card.state !== "idle" ? `.${card.state}` : ""}`,
    {
      draggable: "true",
      tabindex: "0",
      onclick: (event) => {
        if (event.target.closest("select, button, a")) return;
        open({ name: "card", id: card.id });
      },
      onkeydown: (event) => event.key === "Enter" && event.target === element && open({ name: "card", id: card.id }),
      ondragstart: (event) => {
        event.dataTransfer.setData("text/plain", card.id);
        event.dataTransfer.effectAllowed = "move";
        requestAnimationFrame(() => element.classList.add("dragging"));
      },
      ondragend: () => element.classList.remove("dragging"),
    },
    h(
      "div.card-top",
      {},
      icon(card.source === "jira" ? "jira" : "lines"),
      h("span.key", {}, card.key || "local"),
      card.jiraStatus ? h("span", {}, `· ${card.jiraStatus}`) : null,
      stateMark(card),
    ),
    h("div.card-title", {}, card.title),
    said(card) ? h("div.card-said", {}, said(card)) : null,
    card.column === "backlog" && !card.repo
      ? h(
          "select.select",
          { "aria-label": "Repository", onchange: (event) => attempt(() => api("PATCH", `/api/cards/${card.id}`, { repo: event.target.value })) },
          h("option", { value: "" }, "Choose a repository"),
          state.repos.map((repo) => h("option", { value: repo.path }, repo.name)),
        )
      : null,
    h(
      "div.card-foot",
      {},
      card.repo ? h("span.repo", {}, icon("repo"), repoName(card.repo)) : null,
      card.added || card.removed ? h("span.diffstat.bare", { style: { fontSize: "12.5px" } }, h("span.plus", {}, `+${card.added}`), h("span.minus", {}, `-${card.removed}`)) : null,
      card.pull ? pullBadge(card.pull) : null,
      h("span.grow"),
      card.column === "backlog" && card.repo && card.state !== "running"
        ? h(
            "button.btn",
            { style: { height: "26px", fontSize: "13px", padding: "0 10px" }, onclick: () => attempt(() => api("POST", `/api/cards/${card.id}/start`)) },
            icon("play"),
            "Plan",
          )
        : h("span", {}, ago(card.updatedAt)),
    ),
  );
  return element;
}

export function mountBoard(root) {
  const columns = h("div.columns");
  const meta = h("span.meta");
  const composerHost = h("div.board-compose");
  let repo = state.lastRepo;

  const composer = createComposer({
    placeholder: "Describe a task for Beta…",
    mode: () => "plan",
    alwaysActive: () => false,
    chips: () => [],
    extra: () =>
      h(
        "select.select",
        {
          "aria-label": "Repository",
          style: { height: "32px", marginLeft: "6px", maxWidth: "200px" },
          onchange: (event) => {
            repo = event.target.value;
            state.lastRepo = repo;
            localStorage.setItem("board.repo", repo);
          },
        },
        state.repos.map((each) => h("option", { value: each.path, selected: each.path === repo }, each.name)),
      ),
    actions: () => [
      { name: "Sync Jira", description: state.connections.jql || "Import the issues assigned to you", icon: "refresh", run: sync },
      { name: "Toggle theme", description: "Switch between dark and light", run: () => document.querySelector(".side-foot .grow")?.click() },
    ],
    onSend: async ({ text, mode }) => {
      const [title, ...rest] = text.split("\n");
      const made = await attempt(() => api("POST", "/api/cards", { title, description: rest.join("\n").trim(), repo, start: Boolean(repo) && mode === "plan" }));
      if (made && mode !== "plan" && repo) {
        await attempt(() => api("POST", `/api/cards/${made.id}/message`, { text, mode }));
      }
      if (made) open({ name: "card", id: made.id });
    },
  });
  composerHost.append(composer.element);

  async function sync() {
    const done = await attempt(() => api("POST", "/api/jira/sync"));
    if (done) toast(done.added ? `${done.added} new from Jira` : "Jira is up to date");
  }

  const tabbar = h(
    "div.tabbar",
    {},
    h("div.tabs", {}, h("div.tab.on", {}, icon("board"), h("span", {}, "Board"))),
    h(
      "div.tools",
      {},
      h("button.icon-btn", { title: "Sync Jira", "aria-label": "Sync Jira", onclick: sync }, icon("refresh", "icon-l")),
      h("button.icon-btn", { title: "New task", "aria-label": "New task", onclick: () => composer.focus() }, icon("plus", "icon-l")),
      h("span.sep"),
      h("button.icon-btn", { title: "Show or hide tasks", "aria-label": "Show or hide tasks", onclick: () => ((state.sidebar = !state.sidebar), import("./app.js").then((m) => m.render())) }, icon("sidebar", "icon-l")),
    ),
  );

  const board = h(
    "section.board",
    {},
    tabbar,
    h("div.board-head", {}, h("h1", {}, "Board"), meta),
    columns,
    composerHost,
  );
  root.append(board);

  function column(spec) {
    const cards = state.cards.filter((card) => card.column === spec.id);
    if (spec.id === "done") cards.splice(20);
    const body = h("div.column-body", {}, cards.length ? cards.map(tile) : h("div.column-empty", {}, spec.empty));
    const element = h(
      "section.column",
      {
        "aria-label": spec.name,
        ondragover: (event) => {
          event.preventDefault();
          element.classList.add("over");
        },
        ondragleave: (event) => {
          if (!element.contains(event.relatedTarget)) element.classList.remove("over");
        },
        ondrop: (event) => {
          event.preventDefault();
          element.classList.remove("over");
          const id = event.dataTransfer.getData("text/plain");
          const moved = state.cards.find((card) => card.id === id);
          if (!moved || moved.column === spec.id) return;
          if (spec.id === "planning" && !moved.repo) {
            toast("Choose the repository on the card first", true);
            return;
          }
          moved.column = spec.id;
          update();
          attempt(() => api("POST", `/api/cards/${id}/move`, { column: spec.id }));
        },
      },
      h(
        "div.column-head",
        {},
        h("span.cname", {}, spec.name),
        h("span.n", {}, state.cards.filter((card) => card.column === spec.id).length),
        spec.id === "backlog" ? h("button.icon-btn.add", { title: "New task", "aria-label": "New task", onclick: () => composer.focus() }, icon("plus")) : null,
      ),
      body,
    );
    return element;
  }

  function update() {
    if (document.activeElement?.closest?.(".columns select")) return;
    const scroll = [...columns.querySelectorAll(".column-body")].map((body) => body.scrollTop);
    replace(columns, COLUMNS.map(column));
    columns.querySelectorAll(".column-body").forEach((body, index) => (body.scrollTop = scroll[index] || 0));
    const running = state.cards.filter((card) => card.state === "running").length;
    const waiting = state.cards.filter((card) => card.state === "waiting").length;
    meta.textContent = [running ? `${running} working` : "", waiting ? `${waiting} waiting for you` : "", `${state.cards.length} tasks`].filter(Boolean).join(" · ");
    composer.refresh();
  }

  return { update };
}
