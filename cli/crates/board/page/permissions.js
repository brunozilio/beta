import { h, replace } from "./dom.js";
import { broken, repaint, waitingLines } from "./setkit.js";
import { t } from "./words.js";

export function toggles(now) {
  return [
    { id: "tools", name: t("Connect their own tools"), sandbox: true },
    { id: "shared", name: t("Use everyone's tools") },
  ].map((choice) => ({ id: choice.id, name: choice.name, sandbox: Boolean(choice.sandbox), on: Boolean(now[choice.id]), needs: Boolean(choice.sandbox && !now.sandboxed) }));
}

export function toggle({ id, name, note = "", on, busy = false }, change) {
  return h("li.set-item", {}, h("label.set-line.set-toggle", {}, h("span.set-two", {}, h("strong", {}, name), note ? h("small", {}, note) : null), h("input", { type: "checkbox", role: "switch", checked: on, disabled: busy, "data-keep": `turn:${id}`, onchange: (event) => change(event.target.checked) })));
}

export function permissions({ api, ask, saved }) {
  const body = h("div", {}, waitingLines(3));
  let now = null;

  function paint() {
    const line = (choice) => toggle({ ...choice, note: choice.sandbox ? (choice.needs ? t("Needs the sandbox, which is off") : t("Needs the sandbox, which is on")) : "" }, (on) => change(choice.id, on));
    repaint(body, () => replace(body, h("ul.set-list", {}, toggles(now).map(line))));
  }

  async function change(id, on) {
    const told = await ask("PUT", "/api/permissions", { [id]: on });
    now = told || now;
    paint();
    if (told) saved.say();
  }

  async function load() {
    const told = await api("GET", "/api/permissions").then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
    if (told.problem) return replace(body, broken(told.problem, load));
    now = told.value;
    paint();
  }

  load();
  return h("section", { "aria-label": t("Everyone may") }, h("h2.set-part", {}, t("Everyone may")), body);
}
