import { h, icon, replace } from "./dom.js";
import { broken, pageHead, waitingLines } from "./setkit.js";
import { language, t } from "./words.js";

const PAGE = "/api/keys";

export function mountKeys(box, { ask, toast, back }) {
  const list = h("div", {}, waitingLines(2));
  const made = h("div", { "aria-live": "polite" });
  const name = h("input.input", { type: "text", id: "key-name", maxlength: 60, autocomplete: "off", placeholder: t("What it is for"), "aria-label": t("Name of the key") });
  const create = h("button.btn.solid", { type: "submit" }, t("Create key"));
  let gone = false;
  let sure = "";

  function copy(text) {
    navigator.clipboard?.writeText(text).then(() => toast(t("Copied"))).catch(() => {});
  }

  function shown(key) {
    replace(
      made,
      h("div.key-new", {}, h("strong", {}, t("Copy it now; it is not shown again")), h("div.cn-in", {}, h("code.chrome-path", {}, key), h("button.btn", { type: "button", "aria-label": t("Copy the key"), onclick: () => copy(key) }, icon("copy"), t("Copy")))),
    );
  }

  async function add(event) {
    event.preventDefault();
    if (!name.value.trim()) return name.focus();
    create.disabled = true;
    const told = await ask("POST", PAGE, { name: name.value.trim() });
    create.disabled = false;
    if (!told || gone) return;
    name.value = "";
    shown(told.key);
    paint(told.keys);
  }

  function row(key, keys) {
    const at = new Intl.DateTimeFormat(language(), { day: "numeric", month: "short", year: "numeric" }).format(new Date(key.at));
    const asked = sure === key.id;
    const press = async () => {
      sure = asked ? "" : key.id;
      if (!asked) return paint(keys, key.id);
      const told = await ask("POST", `${PAGE}/end`, { id: key.id });
      if (told && !gone) paint(told.keys);
    };
    return h("li.set-item", {}, h("div.set-line", {}, h("span.set-tile", { "aria-hidden": "true" }, icon("lock")), h("span.set-two", {}, h("strong", {}, key.name), h("small", {}, t("Created on {}", at))), h(`button.btn${asked ? ".sure" : ".ghost"}`, { type: "button", "data-key": key.id, "aria-label": t("Delete {}", key.name), onclick: press }, asked ? t("Confirm") : t("Delete"))));
  }

  function paint(keys, focused = "") {
    replace(list, keys.length ? h("ul.set-list", {}, keys.map((key) => row(key, keys))) : h("p.set-quiet", {}, t("No API key yet")));
    const again = [...list.querySelectorAll(".btn")].find((each) => each.dataset.key === focused);
    if (focused) again?.focus();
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
    h("p.set-quiet.key-about", {}, t("Connects workers and apps with no browser")),
    h("form.key-form", { onsubmit: add }, name, create),
    made,
    list,
  );
  load();
  return { destroy: () => (gone = true) };
}
