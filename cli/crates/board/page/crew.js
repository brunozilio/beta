import { h, icon, replace } from "./dom.js";
import { brand } from "./brand.js";
import { stepped } from "./lanes.js";
import { broken, meter, repaint, waitingLines } from "./setkit.js";
import { parted, sized } from "./usage.js";
import { nameOf } from "./workers.js";
import { t } from "./words.js";

const WAIT = 5000;
const UNSURE = 6000;
const CENTRAL = "server";
const PAGE = "/api/server/workers";

export function sizeSaid({ cores, memory }) {
  const parts = [cores ? t("Processor – {} cores", cores) : "", memory ? t("Memory – {}", sized(memory)) : ""];
  return parts.filter(Boolean).join(" · ");
}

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
  let timer = 0;
  let gone = false;
  let sending = false;
  let sure = "";
  let doubt = 0;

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

  async function send(method, given) {
    if (sending) return;
    sending = true;
    const told = await ask(method, PAGE, given);
    sending = false;
    if (told && !gone) {
      workers = told.workers;
      saved.say();
    }
    paint();
  }

  function step(worker, by) {
    const next = nextLimit(worker, by);
    const name = by < 0 ? t("Fewer tasks") : t("More tasks");
    return h("button.icon-btn", { type: "button", "aria-label": name, disabled: next === (worker.limit || 0), "data-keep": `${worker.id}:${by}`, onclick: () => send("PUT", { worker: worker.id, limit: next }) }, icon(by < 0 ? "minus" : "plus"));
  }

  function leaving(worker) {
    if (worker.id === CENTRAL) return h("span.wk-end");
    const asked = sure === worker.id;
    const press = () => {
      sure = asked ? "" : worker.id;
      clearTimeout(doubt);
      if (asked) return send("DELETE", { worker: worker.id });
      doubt = setTimeout(() => ((sure = ""), paint()), UNSURE);
      paint();
    };
    return h(`button.btn.wk-end${asked ? ".sure" : ".ghost"}`, { type: "button", "aria-label": t("Disconnect {}", worker.name), "data-keep": `${worker.id}:end`, onclick: press }, asked ? t("Confirm") : t("Disconnect"));
  }

  function row(worker) {
    const share = worker.online && typeof worker.processor === "number" ? worker.processor : null;
    const said = worker.online ? h("small", {}, sizeSaid(worker)) : h("small.hot", {}, t("No connection"));
    return h(
      "li.set-item",
      {},
      h(
        "div.set-line.wk-line",
        {},
        h("span.set-tile", { "aria-hidden": "true" }, icon("monitor")),
        h("span.set-two", {}, h("strong", {}, nameOf(worker)), said),
        share === null ? null : [meter(share, "i.set-meter.small"), h("span.wk-share", { "aria-label": t("Processor: {}", parted(share)) }, parted(share))],
        h("div.sv-step", { role: "group", "aria-label": t("Tasks at the same time") }, step(worker, -1), h("output", { "data-tip": t("Tasks at the same time") }, worker.limit ? String(worker.limit) : t("No limit")), step(worker, 1)),
        leaving(worker),
      ),
    );
  }

  function paint() {
    repaint(body, () => replace(body, h("ul.set-list", {}, workers.map(row))));
  }

  async function load() {
    clearTimeout(timer);
    if (gone) return;
    if (!document.hidden && !sending) {
      const told = await api("GET", PAGE).then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
      if (gone) return;
      if (told.value) {
        workers = told.value.workers;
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
    destroy: () => {
      gone = true;
      clearTimeout(timer);
      clearTimeout(doubt);
    },
  };
}
