import { state } from "./app.js";
import { brand } from "./brand.js";
import { h, icon, replace } from "./dom.js";
import { toggle } from "./permissions.js";
import { broken, repaint, scope, waitingLines } from "./setkit.js";
import { standing } from "./updating.js";
import { many, t } from "./words.js";

const WHENS = [
  { id: "idle", name: () => t("When nothing runs") },
  { id: "night", name: () => t("From 3 to 5 am") },
];

export function versionPart({ api, ask, saved }) {
  const body = h("ul.set-list", {}, waitingLines(3));
  let now = null;
  let asking = false;

  async function send(method, path, given, keeps) {
    const told = await ask(method, path, given);
    now = told || now;
    paint();
    if (told && keeps) saved.say();
  }

  const choose = (given) => send("PUT", "/api/server/version", { on: now.on, when: now.when, offset: new Date().getTimezoneOffset(), ...given }, true);

  function rules() {
    if (!now.ready) return [];
    const options = WHENS.map(({ id, name }) => ({ id, name: name() }));
    const when = h("li.set-item", {}, h("div.set-line", {}, h("span.set-two", {}, h("strong", {}, t("When"))), scope({ label: t("When"), options, on: now.when, choose: (id) => choose({ when: id }) })));
    return [toggle({ id: "update", name: t("Update by itself"), on: now.on }, (on) => choose({ on })), now.on ? when : null];
  }

  function row() {
    const { note, fresh } = standing(now);
    const small = note || (now.problem && !fresh ? now.problem : "");
    const said = fresh ? h("span.up-now", {}, icon("check"), t("Updated")) : null;
    const button = now.next && now.ready ? h("button.btn", { type: "button", "data-keep": "update", "aria-expanded": String(asking), onclick: () => turn(!asking) }, t("Update now")) : null;
    return h("li.set-item", {}, h("div.set-line", {}, h("span.set-two", {}, h("strong", {}, `${brand.title} ${now.version}`), small ? h("small", {}, small) : null, now.problem && note ? h("small.up-problem", {}, now.problem) : null), said || button));
  }

  function turn(on) {
    asking = on;
    paint();
    body.querySelector(`[data-keep="${on ? "sure" : "update"}"]`)?.focus({ preventScroll: true });
  }

  function begin() {
    asking = false;
    return send("POST", "/api/server/update");
  }

  function sure() {
    if (!asking || !now.next || !now.ready) return null;
    const runs = state.cards.filter((card) => card.state === "running").length;
    const lead = runs ? many("{} task is running", "{} tasks are running", runs) : t("Nothing is running");
    const small = runs ? t("Nobody changes anything until then; the queue pauses.") : t("Nobody changes anything while it updates.");
    return h("li.set-item.up-ask", { role: "group", "aria-label": t("Update now") }, h("div.set-line", {}, h("span.set-two", {}, h("strong", {}, lead), h("small", {}, small)), h("button.btn.ghost", { type: "button", "data-keep": "not", onclick: () => turn(false) }, t("Cancel")), h("button.btn.solid", { type: "button", "data-keep": "sure", onclick: begin }, runs ? t("Wait and update") : t("Update"))));
  }

  function news() {
    if (!now.next || !now.news?.length) return null;
    return h("li.set-item.up-news", {}, h("strong", {}, t("New in {}", now.next)), h("ul", {}, now.news.map((each) => h("li", {}, each))));
  }

  function byHand() {
    if (now.ready) return null;
    return h("li.set-item", {}, h("div.set-line", {}, h("span.set-two", {}, h("strong", {}, t("Update it on the server"))), h("code.up-code", {}, now.command)));
  }

  function paint() {
    repaint(body, () => replace(body, rules(), row(), news(), sure(), byHand()));
  }

  async function load() {
    const told = await api("GET", "/api/server/version").then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
    if (told.problem) return replace(body, broken(told.problem, load));
    now = told.value;
    paint();
  }

  load();
  const phase = () => state.updating?.phase || "";
  let shown = phase();
  return {
    element: h("section", { "aria-label": t("Version") }, h("h2.set-part", {}, t("Version")), body),
    update: () => {
      if (shown === phase()) return;
      shown = phase();
      if (!shown) load();
    },
  };
}
