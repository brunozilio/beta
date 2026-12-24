import { h, icon, replace } from "./dom.js";
import { brand, LOGO } from "./brand.js";
import { ofSquad } from "./squad.js";
import { t } from "./words.js";

const STARTS = [
  { glyph: "warn", name: () => t("Fix a bug"), word: () => t("Fix|start") },
  { glyph: "plus", name: () => t("Add a feature"), word: () => t("Add|start") },
  { glyph: "code", name: () => t("Clean up code"), word: () => t("Clean up|start") },
];

export function noTasks(state) {
  return Boolean(state.ready) && !ofSquad(state.cards, state).length;
}

export function firstSteps({ models, projects, may }) {
  if (!may.manage || (models.length && projects.length)) return [];
  return [
    { id: "ai", done: models.length > 0 },
    { id: "squad", done: projects.length > 0 },
    { id: "task", done: false },
  ];
}

const FIRST = {
  ai: { name: () => t("Connect an AI"), act: () => t("Connect"), view: { name: "settings", id: "accounts", act: "add" } },
  squad: { name: () => t("Create a squad"), act: () => t("Create"), view: { name: "projects", id: "new" } },
  task: { name: () => t("Describe the first task") },
};

export function begun(text, word, words) {
  const held = words.find((each) => text === each || text.startsWith(`${each} `));
  return `${word} ${(held ? text.slice(held.length) : text).trimStart()}`;
}

export function createStarts(composer, { go, facts }) {
  const title = h("h1");
  const question = h("div.dock-question", {}, h("img", { src: LOGO, alt: "" }), title);
  let drawn = "";
  const words = STARTS.map((each) => each.word());
  const steps = h("ol.dock-first", { hidden: true });
  const row = h(
    "div.dock-starts",
    { role: "group", "aria-label": t("Suggestions") },
    STARTS.map((each, at) => h("button", { type: "button", onclick: () => composer.begin((text) => begun(text, words[at], words)) }, icon(each.glyph), each.name())),
  );

  function guide(first) {
    const now = JSON.stringify(first);
    if (now === drawn) return;
    drawn = now;
    const next = first.find((each) => !each.done)?.id;
    replace(
      steps,
      first.map(({ id, done }, at) => {
        const { name, act, view } = FIRST[id];
        const button = id === next && view ? h("button.btn.solid", { type: "button", onclick: () => go(view) }, act()) : null;
        return h(`li${done ? ".done" : id === next ? ".now" : ""}`, {}, h("span.first-n", { "aria-hidden": "true" }, done ? icon("check") : String(at + 1)), h("span", {}, name(), done ? h("span.sr", {}, ` (${t("Done|step")})`) : null), button);
      }),
    );
  }

  function show(blank) {
    const first = blank ? firstSteps(facts()) : [];
    question.hidden = !blank;
    steps.hidden = !first.length;
    row.hidden = !blank || Boolean(first.length);
    if (first.length) guide(first);
    if (blank) title.textContent = first.length ? t("Three steps to begin") : t("What should {} build first?", brand.title);
  }

  return { question, steps, row, show };
}
