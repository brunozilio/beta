import { h, icon } from "./dom.js";
import { goTo, newTask, open, state, sync, toggleTheme, widen } from "./app.js";
import { stageGlyph } from "./cardglyph.js";
import { openConsole } from "./consolepanel.js";
import { glyph } from "./glyphs.js";
import { inboxIcon } from "./marks.js";
import { MOD } from "./modkey.js";
import { openShortcuts } from "./shortcuts.js";
import { attachMenu } from "./menu.js";
import { found, grouped, onPhone } from "./rail.js";
import { createSearch } from "./search.js";
import { foundIn } from "./settingsfind.js";
import { neighbours } from "./stages.js";
import { t } from "./words.js";

const SHOWN = 8;
const FOUND = 50;

export function keycaps(keys) {
  return keys.split(" ").map((each) => h("kbd", {}, each));
}

function tasks() {
  const group = t("Tasks");
  return state.cards.map((card) => ({ group, card, label: card.title, key: card.key || "", side: card.key || null, run: () => open({ name: "card", id: card.id }) }));
}

function around() {
  const { name, id, look } = state.view;
  if (name !== "card" || onPhone()) return [];
  const { prev, next } = neighbours(state, id);
  const go = (card) => () => open({ name, id: card.id, look });
  return [next && { label: t("Next task"), keys: "⇧ →", icon: "down", run: go(next) }, prev && { label: t("Previous task"), keys: "⇧ ←", icon: "up", run: go(prev) }];
}

function actions() {
  const group = t("Actions");
  const drive = state.may.drive;
  return [
    drive && { group, label: t("New task"), keys: "C", icon: "plus", run: newTask },
    drive && { group, label: t("Sync issues"), icon: "refresh", run: sync },
    !onPhone() && { group, label: t("Toggle sidebar"), keys: "[", icon: "sidebar", run: () => widen(!state.wide) },
    { group, label: t("Toggle theme"), icon: document.documentElement.dataset.theme === "light" ? "moon" : "sun", run: toggleTheme },
    !onPhone() && { group, label: t("Keyboard shortcuts"), keys: "?", icon: "sliders", run: openShortcuts },
    state.may.manage && { group, label: t("Open console"), icon: "terminal", run: openConsole },
    ...around().map((each) => each && { group, ...each }),
  ].filter(Boolean);
}

function places() {
  const group = t("Go to");
  return [
    { group, label: t("Inbox"), keys: "G I", icon: inboxIcon(), run: () => goTo("inbox") },
    { group, label: t("Board"), keys: "G B", icon: "board", run: () => goTo("board") },
    state.may.manage && { group, label: t("Dashboard"), keys: "G D", icon: "chart", run: () => goTo("dashboard") },
    state.may.manage && { group, label: t("Maintenance"), keys: "G M", icon: glyph("tool", 18), run: () => goTo("engineer") },
    state.may.manage && { group, label: t("Squads"), keys: "G S", icon: "team", run: () => goTo("projects") },
    state.may.drive && { group, label: t("Settings"), keys: "G ,", icon: "gear", run: () => goTo("settings") },
    { group, label: t("Profile"), icon: "person", run: () => goTo("account") },
  ].filter(Boolean);
}

function settings(query) {
  if (!query.trim()) return [];
  const group = t("Settings");
  const go = (id) => () => open({ name: "settings", id });
  const pages = foundIn(state.may, query);
  const whole = pages.filter((page) => !page.options.length).map((page) => ({ group, label: page.name, icon: page.icon, run: go(page.id) }));
  return [...whole, ...pages.flatMap((page) => page.options.map((name) => ({ group, label: name, note: page.name, icon: page.icon, run: go(page.id) })))];
}

function talked(shown, hits) {
  const group = t("Conversations");
  const here = new Set(shown.map((item) => item.card.id));
  const known = new Map(state.cards.map((card) => [card.id, card]));
  const fresh = hits.filter((hit) => known.has(hit.id) && !here.has(hit.id));
  return fresh.map((hit) => ({ group, card: known.get(hit.id), label: known.get(hit.id).title, note: hit.said, run: () => open({ name: "card", id: hit.id }) }));
}

function listed(query, hits, done) {
  const cards = found(tasks(), query).slice(0, query.trim() ? FOUND : SHOWN);
  const rest = [...found([...actions(), ...places()], query), ...settings(query)];
  const finished = (item) => ({
    ...item,
    icon: item.card ? stageGlyph(item.card) : item.icon,
    side: item.keys ? keycaps(item.keys) : item.side,
    run: () => (done(), item.run()),
  });
  return grouped([...cards, ...talked(cards, hits), ...rest].map(finished));
}

let shown = null;

export function openCommand() {
  if (shown) return shown();
  const before = document.activeElement;
  const input = h("input.command-input", { placeholder: t("Search or run a command"), "aria-label": t("Search or run a command"), role: "combobox", spellcheck: "false", autocomplete: "off" });
  const box = h("div.command-box", { role: "dialog", "aria-modal": "true", "aria-label": t("Command menu") }, input);
  const back = h("div.command-back", { onpointerdown: (event) => event.target === back && close() }, box);
  document.body.append(back);
  const menu = attachMenu({ field: input, anchor: box, label: t("Command menu"), side: "bottom", fit: true, empty: t("Nothing found"), className: "command-list", onEscape: close });
  const search = createSearch(() => paint());
  const paint = () => menu.show(listed(input.value, search.of(input.value), close));

  function close() {
    if (shown !== close) return;
    shown = null;
    search.stop();
    menu.hide();
    back.remove();
    window.removeEventListener("popstate", close);
    if (before?.isConnected) before.focus({ preventScroll: true });
  }

  input.addEventListener("input", () => {
    search.look(input.value);
    paint();
  });
  input.addEventListener("keydown", (event) => {
    if (event.key === "Tab") return event.preventDefault();
    if (!menu.key(event) && event.key === "Escape") close();
  });
  window.addEventListener("popstate", close);
  shown = close;
  input.focus({ preventScroll: true });
  paint();
}

export function commandField() {
  return h(
    "button.command",
    { type: "button", "data-tip": t("Search and commands"), onclick: openCommand },
    icon("search"),
    h("span.command-label", {}, t("Search")),
    h("span.keys", { "aria-hidden": "true" }, keycaps(`${MOD} K`)),
  );
}
