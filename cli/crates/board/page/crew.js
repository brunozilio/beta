import { state } from "./app.js";
import { h, icon, replace } from "./dom.js";
import { brand } from "./brand.js";
import { stepped, workersOf } from "./lanes.js";
import { broken, meter, repaint, waitingLines } from "./setkit.js";
import { nameOf } from "./workers.js";
import { many, t } from "./words.js";

const WAIT = 5000;
const CENTRAL = "server";
const PAGE = "/api/server/workers";

export function nextLimit({ id, limit }, by) {
  if (id === CENTRAL) return stepped(limit, by);
  return Math.max(1, Math.min(8, limit + by));
}

export function commandFor(address) {
  return `${brand.name} worker connect ${address}`;
}

export function crewPart({ api, ask, toast, saved, visit }) {
  const body = h("div", {}, waitingLines(2));
  const adding = h("div.wk-add", { hidden: true });
  const add = h("button.btn", { type: "button", "aria-expanded": "false", onclick: unfold }, icon("plus"), t("Connect worker"));
  let workers = [];
  let drawn = null;
  let timer = 0;
  let gone = false;
  let sending = false;

  function copy(text) {
    navigator.clipboard?.writeText(text).then(() => toast(t("Copied"))).catch(() => {});
  }

  function way(name, text) {
    return h("div.app-way", {}, h("strong", {}, name), h("div.cn-in", {}, h("code.chrome-path", {}, text), h("button.btn", { type: "button", "aria-label": t("Copy {}", text), onclick: () => copy(text) }, icon("copy"), t("Copy"))));
  }

  function unfold() {
    adding.hidden = !adding.hidden;
    add.setAttribute("aria-expanded", String(!adding.hidden));
  }

  function take(told, before) {
    workers = told.workers;
    if (told.lanes && state.lanes === before) state.lanes = told.lanes;
  }

  async function send(given) {
    if (sending) return;
    sending = true;
    const before = state.lanes;
    const told = await ask("PUT", PAGE, given);
    sending = false;
    if (told && !gone) {
      take(told, before);
      saved.say();
    }
    paint();
  }

  function step(worker, by) {
    const next = nextLimit(worker, by);
    const name = by < 0 ? t("Fewer tasks") : t("More tasks");
    return h("button.icon-btn", { type: "button", "aria-label": name, disabled: next === (worker.limit || 0), "data-keep": `${worker.id}:${by}`, onclick: () => send({ worker: worker.id, limit: next }) }, icon(by < 0 ? "minus" : "plus"));
  }

  function useOf({ id, limit }) {
    const busy = workersOf(state.lanes).find((each) => each.id === id)?.busy || 0;
    if (!limit) return h("div.wk-use", {}, t("{} in use", busy));
    return h("div.wk-use", {}, t("{} of {} in use", busy, limit), meter((busy / limit) * 100, "i.set-meter", busy >= limit));
  }

  function row(worker) {
    return h(
      "li.set-item",
      {},
      h(
        "div.set-line.wk-line",
        {},
        h("span.set-tile", { "aria-hidden": "true" }, icon("monitor")),
        h("span.set-two", {}, h("strong", {}, nameOf(worker)), h(`small${worker.online ? "" : ".hot"}`, {}, worker.online ? t("Connected") : t("No connection"))),
        useOf(worker),
        h("div.sv-step", { role: "group", "aria-label": t("Tasks at the same time") }, step(worker, -1), h("output", { "data-tip": t("Tasks at the same time") }, worker.limit ? many("{} task", "{} tasks", worker.limit) : t("No limit")), step(worker, 1)),
      ),
    );
  }

  function paint() {
    drawn = state.lanes;
    repaint(body, () => replace(body, h("ul.set-list", {}, workers.map(row))));
  }

  async function load() {
    clearTimeout(timer);
    if (gone) return;
    if (!document.hidden && !sending) {
      const before = state.lanes;
      const told = await api("GET", PAGE).then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
      if (gone) return;
      if (told.value) {
        take(told.value, before);
        paint();
      } else if (!workers.length) return void replace(body, broken(told.problem, load));
    }
    timer = setTimeout(load, WAIT);
  }

  const command = commandFor(location.origin);
  replace(
    adding,
    way(t("Run it on the other computer"), command),
    way([t("With no browser"), h("button.wk-link", { type: "button", onclick: () => visit("keys") }, t("Create an API key"))], `${command} --key <key>`),
    h("p.set-quiet", {}, t("Needs Docker or Podman")),
  );
  load();
  return {
    element: h("section", { "aria-label": t("Workers") }, h("div.wk-head", {}, h("h2.set-part", {}, t("Workers")), add), adding, body),
    update: () => {
      if (workers.length && drawn !== state.lanes) paint();
    },
    destroy: () => {
      gone = true;
      clearTimeout(timer);
    },
  };
}
