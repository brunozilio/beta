import { h } from "./dom.js";

export function toggle({ id, name, note = "", on, busy = false }, change) {
  return h("li.set-item", {}, h("label.set-line.set-toggle", {}, h("span.set-two", {}, h("strong", {}, name), note ? h("small", {}, note) : null), h("input", { type: "checkbox", role: "switch", checked: on, disabled: busy, "data-keep": `turn:${id}`, onchange: (event) => change(event.target.checked) })));
}
