import { openBox } from "./box.js";
import { h, icon, replace } from "./dom.js";
import { toggleMenu } from "./menu.js";
import { broken, pageHead, repaint, waitingLines } from "./setkit.js";
import { language, t } from "./words.js";

const PAGE = "/api/keys";

const dated = (at) => new Intl.DateTimeFormat(language(), { day: "numeric", month: "short", year: "numeric" }).format(new Date(at));

export function mountKeys(box, { ask, toast, back }) {
  const list = h("div", { "aria-live": "polite" }, waitingLines(2));
  const address = `${location.origin}/mcp`;
  let gone = false;
  let fresh = null;

  function copying(text, label) {
    const copy = () => navigator.clipboard?.writeText(text).then(() => toast(t("Copied"))).catch(() => {});
    return h("button.btn", { type: "button", "aria-label": label, onclick: copy }, icon("copy"), t("Copy"));
  }

  function create() {
    const shell = openBox(t("New key"));
    const name = h("input.input", { type: "text", maxlength: 60, autocomplete: "off", placeholder: t("Name of the key"), "aria-label": t("Name of the key") });
    const go = h("button.btn.solid", { type: "submit" }, t("Create"));
    const add = async (event) => {
      event.preventDefault();
      if (!name.value.trim()) return name.focus();
      go.disabled = true;
      const told = await ask("POST", PAGE, { name: name.value.trim() });
      go.disabled = false;
      if (!told || gone) return;
      const [made] = [...told.keys].sort((one, other) => other.at - one.at);
      fresh = { id: made?.id, key: told.key };
      shell.close();
      paint(told.keys);
    };
    shell.show(h("form.key-form", { onsubmit: add }, name, h("div.dlg-foot", {}, h("button.btn.ghost", { type: "button", onclick: shell.close }, t("Cancel")), go)));
  }

  function more(key) {
    const end = async () => {
      const told = await ask("POST", `${PAGE}/end`, { id: key.id });
      if (told && !gone) paint(told.keys);
    };
    const button = h("button.icon-btn", { type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", "aria-label": `${t("Actions")}: ${key.name}`, "data-keep": `key:${key.id}` }, icon("more"));
    button.addEventListener("click", () => toggleMenu({ anchor: button, label: t("Actions"), title: key.name, side: "bottom-end", groups: [{ items: [{ label: t("Delete"), sure: t("Confirm"), run: end }] }] }));
    return button;
  }

  function row(key) {
    const line = h("tr", {}, h("td", {}, key.name), h("td", {}, dated(key.at)), h("td", {}, more(key)));
    if (fresh?.id !== key.id) return line;
    return [line, h("tr.key-new", {}, h("td", { colspan: "3" }, h("div", {}, h("code", {}, fresh.key), copying(fresh.key, t("Copy the key")))))];
  }

  function paint(keys) {
    const head = h("thead", {}, h("tr", {}, h("th", { scope: "col" }, t("Name")), h("th", { scope: "col" }, t("Created|key")), h("th", { "aria-label": t("Actions") })));
    repaint(list, () => replace(list, keys.length ? h("div.set-list", {}, h("table.key-table", {}, head, h("tbody", {}, keys.map(row)))) : h("p.set-quiet", {}, t("No API key yet"))));
  }

  async function load() {
    const told = await ask("GET", PAGE);
    if (gone) return;
    if (told) paint(told.keys);
    else replace(list, broken(t("Your API keys did not load"), load));
  }

  replace(
    box,
    pageHead(t("API keys"), back),
    h("h2.set-part", {}, t("MCP address")),
    h("div.set-list", {}, h("div.set-line", {}, h("code.key-address", {}, address), copying(address, t("Copy {}", address)))),
    h("div.set-title", {}, h("h2.set-part", {}, t("Keys")), h("button.btn", { type: "button", onclick: create }, icon("plus"), t("New key"))),
    list,
  );
  load();
  return { destroy: () => (gone = true) };
}
