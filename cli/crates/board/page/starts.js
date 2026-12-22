import { h, icon } from "./dom.js";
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

export function begun(text, word, words) {
  const held = words.find((each) => text === each || text.startsWith(`${each} `));
  return `${word} ${(held ? text.slice(held.length) : text).trimStart()}`;
}

export function createStarts(composer) {
  const title = h("h1");
  const question = h("div.dock-question", {}, h("img", { src: LOGO, alt: "" }), title);
  const words = STARTS.map((each) => each.word());
  const row = h(
    "div.dock-starts",
    { role: "group", "aria-label": t("Suggestions") },
    STARTS.map((each, at) => h("button", { type: "button", onclick: () => composer.begin((text) => begun(text, words[at], words)) }, icon(each.glyph), each.name())),
  );

  function show(blank) {
    question.hidden = row.hidden = !blank;
    if (blank) title.textContent = t("What should {} build first?", brand.title);
  }

  return { question, row, show };
}
