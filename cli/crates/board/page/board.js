import { h, icon, replace, ago } from "./dom.js";
import { api, attempt, isCommand, open, pickDefaults, projectName, state, toast, toggleTheme } from "./app.js";
import { openConsole } from "./consolepanel.js";
import { createComposer } from "./composer.js";
import { many, t } from "./words.js";

const COLUMNS = [
  { id: "backlog", name: () => t("Backlog"), empty: () => t("Describe a task below") },
  { id: "planning", name: () => t("Planning"), empty: () => t("Drag a task here") },
  { id: "working", name: () => t("Working|column") },
  { id: "review", name: () => t("Review|column") },
  { id: "done", name: () => t("Done|column") },
];

function said(card) {
  if (card.state === "failed") {
    const error = [...card.items].reverse().find((item) => item.kind === "error");
    return error ? error.text.split("\n")[0] : t("Stopped|state");
  }
  if (card.state === "waiting") {
    const dialog = card.items.find((item) => item.kind === "dialog" && item.status === "pending");
    if (dialog) return dialog.dialog?.title || t("Needs your answer");
    const asked = [...card.items].reverse().find((item) => item.kind === "ask" && item.status === "pending");
    if (asked?.ask === "permission") return t("Asks to use {}", asked.tool);
    if (asked?.ask === "question") return asked.questions?.[0]?.text || t("Has a question");
    return t("Plan ready");
  }
  if (card.state === "running") {
    const last = [...card.items].reverse().find((item) => item.kind === "tool" || item.kind === "text" || item.kind === "agent");
    if (!last) return t("Starting…");
    if (last.kind === "text") return last.text.split("\n")[0];
    if (last.kind === "agent") return t("Agent {}", last.label);
    const input = last.input || {};
    const target = input.description || input.file_path?.split("/").pop() || input.pattern || input.command || "";
    return `${last.name} ${String(target).slice(0, 60)}`;
  }
  const result = [...card.items].reverse().find((item) => item.kind === "result");
  return result ? result.text.split("\n")[0] : "";
}

function stateMark(card) {
  if (card.state === "running") return h("span.state", {}, h("span.working-mark", {}, h("i"), h("i"), h("i")), t("Working"));
  if (card.state === "waiting") return h("span.state", { style: { color: "var(--link)" } }, h("span.dot.blue"), t("Needs you"));
  if (card.state === "failed") return h("span.state", { style: { color: "var(--red-text)" } }, h("span.dot.red"), t("Failed|state"));
  return null;
}

const PULLS = { OPEN: () => t("open|pull"), MERGED: () => t("merged|pull"), CLOSED: () => t("closed|pull") };
const CHECKS = { passing: () => t("checks passing"), failing: () => t("checks failing"), pending: () => t("checks pending") };

function pullTitle(pull) {
  const state = PULLS[pull.state]?.() ?? pull.state.toLowerCase();
  return pull.checks ? `${state} · ${CHECKS[pull.checks]?.() ?? pull.checks}` : state;
}

function pullBadge(pull) {
  const merged = pull.state === "MERGED";
  const kind = merged ? "merged" : pull.checks || "";
  return h(
    `a.pr${kind ? `.${kind}` : ""}`,
    { href: pull.url, target: "_blank", rel: "noreferrer", onclick: (event) => event.stopPropagation(), title: pullTitle(pull) },
    icon(merged ? "merged" : "pull"),
    `#${pull.number}`,
  );
}

function tile(card) {
  const element = h(
    `article.card${card.state !== "idle" ? `.${card.state}` : ""}`,
    {
      draggable: state.may.drive ? "true" : "false",
      tabindex: "0",
      "data-id": card.id,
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
      icon(card.source === "local" ? "lines" : "issue"),
      card.key ? h("span.key", {}, card.key) : null,
      card.jiraStatus ? h("span", {}, `· ${card.jiraStatus}`) : null,
      stateMark(card),
    ),
    h("div.card-title", {}, card.title),
    said(card) ? h("div.card-said", {}, said(card)) : null,
    h(
      "div.card-foot",
      {},
      projectName(card) ? h("span.repo", {}, icon("repo"), projectName(card)) : null,
      card.added || card.removed ? h("span.diffstat.bare", { style: { fontSize: "11px" } }, h("span.plus", {}, `+${card.added}`), h("span.minus", {}, `-${card.removed}`)) : null,
      card.pull ? pullBadge(card.pull) : null,
      h("span.grow"),
      state.person && card.owner && card.owner.name !== state.person ? h("span.owner", { title: t("Task of {}", card.owner.name) }, card.owner.name) : null,
      state.may.drive && card.column === "backlog" && card.project && card.state !== "running"
        ? h(
            "button.btn",
            { style: { height: "22px", fontSize: "12px", padding: "0 8px" }, onclick: () => attempt(() => api("POST", `/api/cards/${card.id}/start`)) },
            icon("play"),
            t("Plan|verb"),
          )
        : h("span", {}, ago(card.updatedAt)),
    ),
  );
  return element;
}

const still = window.matchMedia("(prefers-reduced-motion: reduce)");
const EASE = "cubic-bezier(0.2, 0, 0, 1)";

function glide(before) {
  if (still.matches) return;
  for (const element of document.querySelectorAll(".columns .card[data-id]")) {
    const was = before.get(element.dataset.id);
    if (!was) {
      element.animate([{ opacity: 0, transform: "scale(0.97)" }, { opacity: 1, transform: "none" }], { duration: 220, easing: EASE });
      continue;
    }
    const now = element.getBoundingClientRect();
    const dx = was.left - now.left;
    const dy = was.top - now.top;
    if (Math.abs(dx) < 1 && Math.abs(dy) < 1) continue;
    element.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], { duration: Math.abs(dx) > 1 ? 320 : 220, easing: EASE });
  }
}

export function mountBoard(root) {
  const columns = h("div.columns");
  const meta = h("span.meta");
  const composerHost = h("div.board-compose");
  let project = state.lastProject;

  const composer = createComposer({
    placeholder: t("Describe a task"),
    model: () => state.picked.model || "",
    effort: () => state.picked.effort || state.effort,
    onModel: (model) => pickDefaults({ ...state.picked, model }),
    onEffort: (effort) => pickDefaults({ ...state.picked, effort }),
    alwaysActive: () => false,
    chips: () => [],
    selects: () => [
      {
        name: "project",
        label: t("Project"),
        icon: "repo",
        value: state.projects.some((each) => each.id === project) ? project : "",
        choices: [{ value: "", label: t("No project") }, ...state.projects.map((each) => ({ value: each.id, label: each.name, description: (each.repos || []).map((repo) => repo.name).join(", ") }))],
        footer: state.allowed.projects && { label: state.projects.length ? t("Manage projects") : t("New project"), run: () => open({ name: "projects" }) },
        choose: (value) => {
          project = value;
          state.lastProject = value;
          localStorage.setItem("board.project", value);
        },
      },
    ],
    actions: () => [
      { name: t("Sync issues"), description: t("Import your issues"), icon: "refresh", run: sync },
      { name: t("Toggle theme"), description: t("Dark or light"), run: toggleTheme },
      ...(state.may.manage ? [{ name: t("Open console"), description: t("Command output"), run: openConsole }] : []),
    ],
    images: true,
    titled: true,
    onSend: async ({ text, images, model, effort }) => {
      if (isCommand(text)) {
        if (!state.may.manage) return toast(t("Only admins can run commands"), true);
        openConsole();
        await attempt(() => api("POST", "/api/console", { text }));
        return;
      }
      if (!state.projects.some((each) => each.id === project)) project = "";
      const [title, ...rest] = text.split("\n");
      const made = await attempt(() => api("POST", "/api/cards", { title, description: rest.join("\n").trim(), project, images, model, effort, start: true }));
      if (made) open({ name: "card", id: made.id });
    },
  });
  composerHost.append(composer.element);

  async function sync() {
    const done = await attempt(() => api("POST", "/api/jira/sync"));
    if (done) toast(done.added ? many("{} new task", "{} new tasks", done.added) : t("Up to date"));
  }

  const tabbar = h(
    "div.tabbar",
    {},
    h("div.tabs", {}, h("div.tab.on", {}, icon("board"), h("span", {}, t("Board")))),
    h(
      "div.tools",
      {},
      meta,
      h("button.icon-btn.drives", { title: t("Sync issues"), "aria-label": t("Sync issues"), onclick: sync }, icon("refresh", "icon-l")),
      h("button.icon-btn.drives", { title: t("New task"), "aria-label": t("New task"), onclick: () => composer.focus() }, icon("plus", "icon-l")),
      h("span.sep"),
      h("button.icon-btn", { title: t("Show or hide tasks"), "aria-label": t("Show or hide tasks"), onclick: () => ((state.sidebar = !state.sidebar), import("./app.js").then((m) => m.render())) }, icon("sidebar", "icon-l")),
    ),
  );

  const board = h(
    "section.board",
    { "aria-label": t("Board") },
    tabbar,
    columns,
    composerHost,
  );
  root.append(board);

  function column(spec) {
    const cards = state.cards.filter((card) => card.column === spec.id);
    if (spec.id === "done") cards.splice(20);
    const body = h("div.column-body", {}, cards.length ? cards.map(tile) : spec.empty && h("div.column-empty", {}, spec.empty()));
    const element = h(
      "section.column",
      {
        "aria-label": spec.name(),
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
          if (!state.may.drive || !moved || moved.column === spec.id) return;
          moved.column = spec.id;
          update();
          attempt(() => api("POST", `/api/cards/${id}/move`, { column: spec.id }));
        },
      },
      h(
        "div.column-head",
        {},
        h("span.cname", {}, spec.name()),
        h("span.n", {}, state.cards.filter((card) => card.column === spec.id).length),
        spec.id === "backlog" ? h("button.icon-btn.add.drives", { title: t("New task"), "aria-label": t("New task"), onclick: () => composer.focus() }, icon("plus")) : null,
      ),
      body,
    );
    return element;
  }

  function update() {
    if (document.activeElement?.closest?.(".columns select")) return;
    const scroll = [...columns.querySelectorAll(".column-body")].map((body) => body.scrollTop);
    const before = new Map([...columns.querySelectorAll(".card[data-id]")].map((element) => [element.dataset.id, element.getBoundingClientRect()]));
    const first = !columns.childElementCount;
    replace(columns, COLUMNS.map(column));
    columns.querySelectorAll(".column-body").forEach((body, index) => (body.scrollTop = scroll[index] || 0));
    if (!first) glide(before);
    const running = state.cards.filter((card) => card.state === "running").length;
    const waiting = state.cards.filter((card) => card.state === "waiting").length;
    meta.textContent = [running ? many("{} working", "{} working|several", running) : "", waiting ? many("{} waiting", "{} waiting|several", waiting) : ""].filter(Boolean).join(" · ");
    composer.refresh();
  }

  return { update, keep: composer.keep, take: composer.take };
}
