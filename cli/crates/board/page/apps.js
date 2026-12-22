import { h, icon, replace } from "./dom.js";
import { brand } from "./brand.js";
import { broken, pageHead, waitingLines } from "./setkit.js";
import { language, t } from "./words.js";

const NAMES = {
  see: () => t("View tasks"),
  work: () => t("Work on tasks"),
  approve: () => t("Approve and deliver"),
  accounts: () => t("Accounts"),
  browser: () => t("Browser"),
  manage: () => t("Manage the server"),
};

export function accessOf(link, squads) {
  const squad = link.squad ? squads.find((each) => each.id === link.squad)?.name : "";
  const scopes = link.scopes.split(" ").map((scope) => NAMES[scope]?.()).filter(Boolean);
  return [squad, ...scopes].filter(Boolean).join(" · ");
}

export function commandFor(address) {
  return `claude mcp add --transport http ${brand.name} ${address}`;
}

export function mountApps(box, { ask, toast, known, back }) {
  const body = h("div", { "aria-live": "polite" }, waitingLines(2));
  let gone = false;

  function copied(text) {
    navigator.clipboard?.writeText(text).then(() => toast(t("Copied"))).catch(() => {});
  }

  function given(name, text) {
    return h("div.app-way", {}, h("strong", {}, name), h("div.cn-in", {}, h("code.chrome-path", {}, text), h("button.btn", { type: "button", "aria-label": t("Copy {}", name), onclick: () => copied(text) }, icon("copy"), t("Copy"))));
  }

  async function end(link) {
    const told = await ask("POST", "/api/oauth/unlink", { id: link.id });
    if (!told || gone) return;
    toast(t("{} disconnected", link.name));
    show(told);
  }

  function row(link) {
    const at = new Intl.DateTimeFormat(language(), { day: "numeric", month: "short", year: "numeric" }).format(new Date(link.at));
    const about = `${accessOf(link, known.squads())} · ${at}`;
    return h("li.set-item", {}, h("div.set-line", {}, h("span.set-tile", { "aria-hidden": "true" }, link.name.charAt(0).toUpperCase()), h("span.set-two", {}, h("strong", {}, link.name), h("small", {}, about)), h("button.btn.ghost", { type: "button", "aria-label": t("Disconnect {}", link.name), onclick: () => end(link) }, t("Disconnect"))));
  }

  function show({ address, links }) {
    replace(
      body,
      given(t("Address"), address),
      given("Claude Code", commandFor(address)),
      links.length ? h("ul.set-list", {}, links.map(row)) : h("p.set-quiet", {}, t("No app is connected yet")),
    );
  }

  async function load() {
    const told = await ask("GET", "/api/oauth/links");
    if (gone) return;
    if (told) show(told);
    else replace(body, broken(t("Your connected apps did not load"), load));
  }

  replace(box, pageHead(t("Connected apps"), back), body);
  load();
  return { destroy: () => (gone = true) };
}
