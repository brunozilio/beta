import { h, icon, replace, ago } from "./dom.js";
import { api, attempt, isCommand, open, pickDefaults, projectName, state, toast, toggleTheme } from "./app.js";
import { FILLED, columnsOf, droppable, hueOf, pictures, plannable, pullTitle, said, viewOf } from "./cardview.js";
import { initials } from "./rail.js";
import { openConsole } from "./consolepanel.js";
import { createComposer } from "./composer.js";
import { many, t } from "./words.js";

const STROKE = 'fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"';
const PIE = 2 * Math.PI * 2;

const GLYPHS = {
  draft: '<circle cx="8" cy="8" r="6.2" stroke-dasharray="2.2 2.67"/>',
  wait: '<rect x="2.4" y="2.4" width="11.2" height="11.2" rx="3.4"/><path d="M6.5 6.1v3.8M9.5 6.1v3.8"/>',
  fail: '<circle cx="8" cy="8" r="6.3"/><path d="M5.9 5.9l4.2 4.2M10.1 5.9l-4.2 4.2"/>',
  stop: '<rect x="4.5" y="4.5" width="7" height="7" rx="1" fill="currentColor" stroke="none"/>',
  pull: '<circle cx="4.2" cy="3.8" r="1.6"/><circle cx="4.2" cy="12.2" r="1.6"/><circle cx="11.8" cy="12.2" r="1.6"/><path d="M4.2 5.4v5.2M11.8 10.6V7.2a2 2 0 0 0-2-2H8M9.6 3.6L8 5.2l1.6 1.6"/>',
  merged: '<circle cx="4.2" cy="3.8" r="1.6"/><circle cx="4.2" cy="12.2" r="1.6"/><circle cx="11.8" cy="8.4" r="1.6"/><path d="M4.2 5.4v5.2M4.2 5.4c0 2 1.8 3 6 3"/>',
  closed: '<circle cx="4.2" cy="3.8" r="1.6"/><circle cx="4.2" cy="12.2" r="1.6"/><circle cx="11.8" cy="12.2" r="1.6"/><path d="M4.2 5.4v5.2M11.8 10.6V8.4M10.2 2.4l3.2 3.2M13.4 2.4l-3.2 3.2"/>',
  clip: '<path d="M13 7.4l-5.2 5.2a3.1 3.1 0 0 1-4.4-4.4l5.6-5.6a2.1 2.1 0 0 1 3 3L6.5 11a1 1 0 0 1-1.5-1.5l4.8-4.8"/>',
};

function svg(markup, size, view = 16) {
  const span = document.createElement("span");
  span.innerHTML = `<svg width="${size}" height="${size}" viewBox="0 0 ${view} ${view}" ${STROKE} aria-hidden="true">${markup}</svg>`;
  return span.firstElementChild;
}

function stageGlyph(stage) {
  const part = FILLED[stage];
  const whole = part === 1;
  const ring = `<circle cx="7" cy="7" r="6"${stage === "brief" ? ' stroke-dasharray="1.4 1.74"' : ""}/>`;
  const pie = `<circle cx="7" cy="7" r="2" stroke-width="4" stroke-linecap="butt" stroke-dasharray="${(whole ? 0 : part) * PIE} ${PIE}" transform="rotate(-90 7 7)"/>`;
  const full = whole ? '<circle cx="7" cy="7" r="6.75" fill="currentColor" stroke="none"/><path class="stage-tick" d="M4.2 7.2l1.9 1.9 3.8-4.1" stroke-width="1.6"/>' : "";
  const element = svg(ring + pie + full, 16, 14);
  element.classList.add("stage", stage);
  return element;
}

function working() {
  return h("span.card-work", { role: "img", "aria-label": t("Working") }, Array.from({ length: 9 }, () => h("i")));
}

function glyphOf(card, view) {
  if (!view.glyph) return h("span.card-glyph");
  if (view.glyph === "work") return h("span.card-glyph.g-work", {}, working());
  if (card.pull && ["pull", "merged", "closed"].includes(view.glyph)) {
    const title = pullTitle(card.pull);
    return h(
      `a.card-glyph.card-pull.g-${view.glyph}.${view.tone}`,
      { href: card.pull.url, target: "_blank", rel: "noreferrer", "aria-label": title, "data-tip": title, "data-side": "top", draggable: "false" },
      svg(GLYPHS[view.glyph], 16),
    );
  }
  return h(`span.card-glyph.g-${view.glyph}`, {}, svg(GLYPHS[view.glyph], view.glyph === "stop" ? 14 : 16));
}

function owner(card) {
  if (!card.owner?.name) return null;
  const tip = t("Task of {}", card.owner.name);
  return h("span.card-who", { "data-tip": tip, "data-side": "top", "aria-hidden": "true", style: { "--hue": String(hueOf(card.owner.id || card.owner.name)) } }, initials(card.owner.name));
}

function plan(card) {
  return h(
    "button.card-plan.drives",
    { onclick: () => attempt(() => api("POST", `/api/cards/${card.id}/start`)) },
    icon("play"),
    t("Plan|verb"),
  );
}

function tile(card) {
  const view = viewOf(card);
  const age = ago(card.updatedAt);
  const attached = pictures(card);
  const hint = said(card);
  const named = [card.key, card.title].filter(Boolean).join(" ");
  const who = card.owner?.name ? `, ${t("Task of {}", card.owner.name)}` : "";
  const element = h(
    `article.card.${view.kind}`,
    {
      draggable: state.may.drive ? "true" : "false",
      "data-id": card.id,
      ondragstart: (event) => {
        event.dataTransfer.setData("text/plain", card.id);
        event.dataTransfer.effectAllowed = "move";
        requestAnimationFrame(() => element.classList.add("dragging"));
      },
      ondragend: () => element.classList.remove("dragging"),
    },
    h("button.card-open", {
      "aria-label": `${named}, ${view.lead}, ${age}${who}`,
      title: [named, projectName(card), hint].filter(Boolean).join(" · "),
      onclick: () => open({ name: "card", id: card.id }),
    }),
    h("span.card-title", {}, card.title),
    h(
      "span.card-meta",
      {},
      view.unread ? h("i.card-new") : null,
      h("span.lead", {}, view.lead),
      h("i.sep"),
      h("span.time", {}, age),
      attached ? h("span.card-clip", { title: many("{} picture attached", "{} pictures attached", attached) }, svg(GLYPHS.clip, 14), attached) : null,
    ),
    plannable(card, state.may) ? plan(card) : glyphOf(card, view),
    owner(card) || h("span.card-who.none"),
  );
  return element;
}

const still = window.matchMedia("(prefers-reduced-motion: reduce)");

function token(name) {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

function glide(before) {
  if (still.matches) return;
  const regular = parseFloat(token("--regular")) || 250;
  const easing = token("--ease-out") || "ease-out";
  for (const element of document.querySelectorAll(".columns .card[data-id]")) {
    const was = before.get(element.dataset.id);
    if (!was) {
      element.animate([{ opacity: 0, transform: "translateY(-8px)", filter: "blur(4px)" }, { opacity: 1, transform: "none", filter: "blur(0)" }], { duration: regular, easing });
      continue;
    }
    const now = element.getBoundingClientRect();
    const dx = was.left - now.left;
    const dy = was.top - now.top;
    if (Math.abs(dx) < 1 && Math.abs(dy) < 1) continue;
    element.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], { duration: regular, easing });
  }
}

export function mountBoard(root, tools) {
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

  replace(
    tools,
    meta,
    h("button.icon-btn.drives", { title: t("Sync issues"), "aria-label": t("Sync issues"), onclick: sync }, icon("refresh")),
    h("button.btn.primary.drives", { onclick: () => composer.focus() }, icon("plus"), t("New task"), h("kbd", { "aria-hidden": "true" }, "C")),
  );

  const board = h(
    "section.board",
    { "aria-label": t("Board") },
    columns,
    composerHost,
  );
  root.append(board);

  function column({ spec, count, cards }) {
    const body = h("div.column-body", {}, cards.length ? cards.map(tile) : spec.empty && h("div.column-empty", {}, spec.empty()));
    const element = h(
      "section.column",
      {
        "aria-label": `${spec.name()}, ${count}`,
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
          if (!droppable(moved, spec.id, state.may)) return;
          moved.column = spec.id;
          update();
          attempt(() => api("POST", `/api/cards/${id}/move`, { column: spec.id }));
        },
      },
      h(
        "h2.column-head",
        {},
        stageGlyph(spec.stage),
        h("span.cname", {}, spec.name()),
        h("span.n", {}, count),
        spec.id === "backlog" ? h("button.icon-btn.add.drives", { "aria-label": t("New task"), "data-tip": t("New task"), "data-keys": "C", onclick: () => composer.focus() }, icon("plus")) : null,
      ),
      body,
    );
    return element;
  }

  function update() {
    const scroll = [...columns.querySelectorAll(".column-body")].map((body) => body.scrollTop);
    const before = new Map([...columns.querySelectorAll(".card[data-id]")].map((element) => [element.dataset.id, element.getBoundingClientRect()]));
    const first = !columns.childElementCount;
    const held = document.activeElement?.closest?.(".columns .card");
    const part = held && [...document.activeElement.classList].find((name) => name.startsWith("card-"));
    replace(columns, columnsOf(state.cards).map(column));
    if (held) columns.querySelector(`.card[data-id="${CSS.escape(held.dataset.id)}"] .${part || "card-open"}`)?.focus({ preventScroll: true });
    columns.querySelectorAll(".column-body").forEach((body, index) => (body.scrollTop = scroll[index] || 0));
    if (!first) glide(before);
    const running = state.cards.filter((card) => card.state === "running").length;
    const waiting = state.cards.filter((card) => card.state === "waiting").length;
    meta.textContent = [running ? many("{} working", "{} working|several", running) : "", waiting ? many("{} waiting", "{} waiting|several", waiting) : ""].filter(Boolean).join(" · ");
    composer.refresh();
  }

  return { update, keep: composer.keep, take: composer.take };
}
