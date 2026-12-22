import { h, icon, replace, split } from "./dom.js";
import { api, attempt, state } from "./app.js";
import { githubRow } from "./hub.js";
import { openMenu, toggleMenu } from "./menu.js";
import { crumbs, toggled } from "./paths.js";
import { cloneOf } from "./squads.js";
import { many, t } from "./words.js";

const HOST = "GitHub";

export function repositoriesField({ folders, change, near }) {
  const looks = {};
  const cloning = new Set();
  const chips = h("div.sq-chips");
  const add = h("button.chip.sq-add", { type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", onclick: () => choose() }, icon("plus"), h("span", {}, t("Add repository")));

  function toggle(path) {
    change(toggled(folders(), path));
    update();
  }

  const added = (name) => folders().some((path) => cloneOf(path) === name);

  async function clone(name) {
    const found = folders().find((path) => cloneOf(path) === name);
    if (found) return toggle(found);
    if (cloning.has(name)) return;
    cloning.add(name);
    paint();
    const made = await attempt(() => api("POST", "/api/github/clone", { repo: name }));
    cloning.delete(name);
    if (made && !folders().includes(made.path)) return toggle(made.path);
    paint();
  }

  async function look() {
    const paths = folders().filter((each) => !looks[each]);
    if (!paths.length) return;
    const found = await api("POST", "/api/folders/look", { paths }).catch(() => null);
    for (const each of found?.folders || []) looks[each.path] = each;
    if (found) paint();
  }

  function aboutOf(path) {
    const seen = looks[path];
    const name = cloneOf(path);
    if (name) return { mark: "repo", label: name, warn: seen && !seen.exists ? t("Not found") : "" };
    const label = split(path).base || path;
    if (!seen) return { mark: "folder", label };
    if (!seen.exists) return { mark: "folder", label, warn: t("Not found") };
    if (seen.git) return { mark: "repo", label };
    return { mark: "folder", label, note: seen.repos ? many("{} repository", "{} repositories", seen.repos) : "", warn: seen.repos ? "" : t("No repositories") };
  }

  function chip(path) {
    const about = aboutOf(path);
    return h(
      `span.chip.sq-repo${about.warn ? ".warn" : ""}`,
      { "data-tip": path },
      icon(about.mark),
      h("span.sq-code", {}, about.label),
      about.note || about.warn ? h("span.sq-note", {}, about.warn || about.note) : null,
      h("button", { type: "button", "data-tip": t("Remove"), "data-side": "top", "aria-label": t("Remove {}", about.label), onclick: () => toggle(path) }, icon("x")),
    );
  }

  function paint() {
    replace(
      chips,
      folders().map(chip),
      [...cloning].map((name) => h("span.chip.sq-repo.sq-pending", { "aria-busy": "true" }, icon("repo"), h("span.sq-code", {}, name), h("span.working-mark", { "aria-label": t("Cloning…") }, h("i"), h("i"), h("i")))),
      add,
    );
  }

  async function choose(show = toggleMenu) {
    if (add.getAttribute("aria-busy")) return;
    add.setAttribute("aria-busy", "true");
    const hub = await attempt(() => api("GET", "/api/github"));
    const found = hub?.connected ? await attempt(() => api("GET", "/api/github/repos")) : null;
    add.removeAttribute("aria-busy");
    if (!hub || !add.isConnected) return;
    let head = null;
    if (!hub.connected) {
      head = h("div.sq-hub");
      githubRow(head, () => choose(openMenu));
    }
    const listed = () => (found?.repos || []).map((each) => ({ label: each.name, icon: "repo", side: each.private ? t("Private") : "", on: added(each.name) || cloning.has(each.name), run: () => clone(each.name) }));
    const server = state.may.manage ? [{ label: t("Choose a folder…"), icon: "folder", leaves: true, run: () => browse(near() ? split(near()).dir : "") }] : [];
    show({
      keep: true,
      anchor: add,
      label: t("Repositories"),
      head,
      groups: () => [hub.connected ? { label: HOST, items: listed() } : null, server.length ? { label: t("Folders"), items: server } : null].filter(Boolean),
      search: hub.connected,
      placeholder: t("Search repositories…"),
      empty: hub.connected ? "" : t("No repositories"),
    });
  }

  async function browse(path) {
    const here = await attempt(() => api("GET", `/api/folders?path=${encodeURIComponent(path)}`));
    if (!here || !add.isConnected) return;
    const inside = () =>
      here.folders.map((each) => ({
        label: each.git ? each.name : `${each.name}/`,
        icon: each.git ? "repo" : "folder",
        on: each.git ? folders().includes(each.path) : undefined,
        leaves: !each.git,
        run: () => (each.git ? toggle(each.path) : browse(each.path)),
      }));
    const whole = () => {
      const on = folders().includes(here.path);
      return { label: on ? t("Remove this folder") : t("Add this folder"), icon: on ? "x" : "plus", run: () => toggle(here.path) };
    };
    const trail = h(
      "nav.sq-trail",
      { "aria-label": t("Current folder") },
      crumbs(here.path).map((each) => h("button", { type: "button", "aria-current": each.path === here.path ? "true" : null, onclick: () => browse(each.path) }, each.name)),
    );
    openMenu({
      keep: true,
      anchor: add,
      label: t("Folders"),
      head: trail,
      groups: () => [{ items: [whole()] }, { items: inside() }],
      search: true,
      placeholder: t("Filter folders"),
      empty: t("No folders here"),
    });
  }

  function update() {
    paint();
    look();
  }

  return { element: chips, update };
}
