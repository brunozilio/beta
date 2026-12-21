import { h, icon, replace, split } from "./dom.js";
import { api, attempt, state } from "./app.js";
import { githubRow } from "./hub.js";
import { openMenu } from "./menu.js";
import { crumbs, toggled } from "./paths.js";
import { cloneOf } from "./squads.js";
import { many, t } from "./words.js";

const TYPED = /^[\w.-]+\/[\w.-]+$/;
const HOST = "GitHub";

export function repositoriesField({ folders, change, near }) {
  const looks = {};
  const cloning = new Set();
  const chips = h("div.sq-chips");
  const add = h("button.chip.sq-add", { type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", onclick: () => choose() }, icon("plus"), h("span", {}, t("Add repository")));
  let typing = null;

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
    if (name) return { mark: "github", label: name, warn: seen && !seen.exists ? t("Not found") : "" };
    const label = split(path).base || path;
    if (!seen) return { mark: "folder", label };
    if (!seen.exists) return { mark: "folder", label, warn: t("Not found") };
    if (seen.git) return { mark: "git", label };
    return { mark: "folder", label, note: seen.repos ? many("{} repository", "{} repositories", seen.repos) : "", warn: seen.repos ? "" : t("No repositories") };
  }

  function chip(path) {
    const about = aboutOf(path);
    return h(
      `span.chip.sq-repo${about.warn ? ".warn" : ""}`,
      { title: path },
      icon(about.mark),
      h("span.sq-code", {}, about.label),
      about.note || about.warn ? h("span.sq-note", {}, about.warn || about.note) : null,
      h("button", { type: "button", "data-tip": t("Remove"), "data-side": "top", "aria-label": t("Remove {}", about.label), onclick: () => toggle(path) }, icon("x")),
    );
  }

  function typed() {
    const field = h("input.sq-typed", {
      placeholder: t("owner/name"),
      "aria-label": t("Repository to clone"),
      spellcheck: false,
      onkeydown: (event) => {
        if (event.key === "Escape") return stopTyping();
        if (event.key !== "Enter") return;
        event.preventDefault();
        const name = field.value.trim();
        if (!TYPED.test(name)) return;
        stopTyping();
        clone(name);
      },
      onblur: () => stopTyping(false),
    });
    return h("span.chip.sq-repo.sq-typing", {}, icon("github"), field);
  }

  function stopTyping(back = true) {
    if (!typing) return;
    typing = null;
    paint();
    if (back) add.focus();
  }

  function paint() {
    replace(
      chips,
      folders().map(chip),
      [...cloning].map((name) => h("span.chip.sq-repo.sq-pending", { "aria-busy": "true" }, icon("github"), h("span.sq-code", {}, name), h("span.working-mark", { "aria-label": t("Cloning…") }, h("i"), h("i"), h("i")))),
      typing,
      add,
    );
  }

  async function choose() {
    if (add.getAttribute("aria-busy")) return;
    add.setAttribute("aria-busy", "true");
    const hub = await attempt(() => api("GET", "/api/github"));
    const found = hub?.connected ? await attempt(() => api("GET", "/api/github/repos")) : null;
    add.removeAttribute("aria-busy");
    if (!hub || !add.isConnected) return;
    const items = (found?.repos || []).map((each) => ({ label: each.name, icon: "repo", note: each.private ? t("Private") : "", on: added(each.name), run: () => clone(each.name) }));
    const other = [{ label: t("Clone by name…"), icon: "plus", run: startTyping }];
    if (state.may.manage) other.push({ label: t("Choose a folder on the server…"), icon: "folder", run: () => browse(near() ? split(near()).dir : "") });
    let head = null;
    if (!hub.connected) {
      head = h("div.sq-hub");
      githubRow(head);
    }
    openMenu({
      anchor: add,
      label: t("Add repository"),
      head,
      groups: [hub.connected ? { label: HOST, items } : null, { label: t("Other"), items: other }].filter(Boolean),
      search: true,
      placeholder: t("Search repositories…"),
    });
  }

  function startTyping() {
    typing = typed();
    paint();
    typing.querySelector("input").focus();
  }

  async function browse(path) {
    const here = await attempt(() => api("GET", `/api/folders?path=${encodeURIComponent(path)}`));
    if (!here || !add.isConnected) return;
    const on = folders().includes(here.path);
    const inside = here.folders.map((each) => ({
      label: each.git ? each.name : `${each.name}/`,
      icon: each.git ? "git" : "folder",
      on: each.git ? folders().includes(each.path) : undefined,
      run: () => (each.git ? toggle(each.path) : browse(each.path)),
    }));
    const trail = h(
      "nav.sq-trail",
      { "aria-label": t("Current folder") },
      crumbs(here.path).map((each) => h("button", { type: "button", "aria-current": each.path === here.path ? "true" : null, onclick: () => browse(each.path) }, each.name)),
    );
    openMenu({
      anchor: add,
      label: t("Folders"),
      head: trail,
      groups: [{ items: [{ label: on ? t("Remove this folder") : t("Add this folder"), icon: on ? "x" : "plus", run: () => toggle(here.path) }] }, { items: inside }],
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
