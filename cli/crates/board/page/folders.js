import { h, icon, replace, split } from "./dom.js";
import { api, attempt, state } from "./app.js";
import { repositories } from "./hub.js";
import { crumbs, toggled } from "./paths.js";
import { many, t } from "./words.js";

export function chosenFolders({ folders, near, change }) {
  const looks = {};
  const rows = h("div.proj-folders");
  const panel = h("div.browse", { hidden: true });
  const add = h("button.link.proj-add", { onclick: () => (panel.hidden ? open(source) : close()) }, icon("plus"), t("Add"));
  const element = h("div.proj-picked", {}, rows, add, panel);
  let here = null;
  let hot = 0;
  let filter = "";
  let asking = 0;

  const filterField = h("input", {
    placeholder: t("Filter"),
    "aria-label": t("Filter folders"),
    spellcheck: false,
    oninput: () => {
      filter = filterField.value;
      hot = 0;
      paintList();
    },
    onkeydown: onKey,
  });
  const trail = h("nav.browse-trail", { "aria-label": t("Current folder") });
  const listing = h("div.browse-list", { role: "listbox", "aria-label": t("Folders") });
  const whole = h("button.btn", { onclick: () => toggle(here.path) });
  const hub = repositories({ chosen: folders, toggle });
  const disk = h("div.browse-pane", {}, trail, filterField, listing);
  const sources = h("div.browse-sources", { role: "tablist" });
  let source = "github";
  replace(panel, sources, disk, hub.element, h("div.browse-foot", {}, whole, h("span.grow"), h("button.btn.blue", { onclick: close }, t("Done|button"))));

  function paintSources() {
    const manages = state.may.manage;
    const tab = (id, label) => h(`button.side-tab${source === id ? ".on" : ""}`, { role: "tab", "aria-selected": String(source === id), onclick: () => open(id) }, label);
    replace(sources, tab("github", "GitHub"), manages ? tab("folders", t("Folders")) : null);
    sources.hidden = !manages;
    disk.hidden = whole.hidden = source !== "folders";
    hub.element.hidden = source !== "github";
  }

  function toggle(path) {
    change(toggled(folders(), path));
    update();
  }

  async function look() {
    const paths = folders().filter((each) => !looks[each]);
    if (!paths.length) return;
    const found = await api("POST", "/api/folders/look", { paths }).catch(() => null);
    for (const each of found?.folders || []) looks[each.path] = each;
    if (found) paintRows();
  }

  function aboutOf(seen) {
    if (!seen) return { name: "folder" };
    if (!seen.exists) return { name: "folder", kind: "missing", note: t("Not found") };
    if (seen.git) return { name: seen.host.includes("github") ? "github" : "git", kind: "git", full: seen.path.endsWith(`/${seen.name}`) && seen.path.includes("/repos/") ? seen.name : "" };
    return { name: "folder", kind: seen.repos ? "" : "missing", note: seen.repos ? many("{} repository", "{} repositories", seen.repos) : t("No repositories") };
  }

  function paintRows() {
    replace(
      rows,
      folders().map((path) => {
        const about = aboutOf(looks[path]);
        const { base, dir } = split(path);
        return h(
          "div.proj-folder",
          { title: about.full || path },
          h(`span.proj-kind${about.kind ? `.${about.kind}` : ""}`, {}, icon(about.name)),
          h("span.f-name", {}, about.full || base),
          h("span.f-dir", {}, about.full ? "" : dir),
          about.note ? h(`span.f-note${about.kind === "missing" ? ".warn" : ""}`, {}, about.note) : null,
          h("button.icon-btn", { title: t("Remove"), "aria-label": t("Remove {}", base), onclick: () => toggle(path) }, icon("x")),
        );
      }),
    );
  }

  function matching() {
    const query = filter.trim().toLowerCase();
    return (here?.folders || []).filter((each) => each.name.toLowerCase().includes(query));
  }

  const choose = (each) => (each.git ? toggle(each.path) : visit(each.path));

  function paintList() {
    if (!here) return;
    const found = matching();
    hot = Math.min(hot, Math.max(0, found.length - 1));
    replace(
      trail,
      crumbs(here.path).map((each) => h("button", { onclick: () => visit(each.path), "aria-current": each.path === here.path ? "true" : "false" }, each.name)),
    );
    replace(
      listing,
      found.length
        ? found.map((each, index) => {
            const on = folders().includes(each.path);
            return h(
              `div.combo-row${index === hot ? ".hot" : ""}`,
              { role: "option", "aria-selected": String(on), onclick: () => choose(each) },
              h(`span.proj-kind${each.git ? ".git" : ""}`, {}, icon(each.git ? "git" : "folder")),
              h("span.combo-name", {}, each.name),
              on ? icon("check", "tick") : each.git ? null : icon("right", "tick"),
            );
          })
        : h("div.combo-empty", {}, filter ? t("No matches") : t("No folders here")),
    );
    whole.textContent = folders().includes(here.path) ? t("Remove this folder") : t("Add this folder");
  }

  async function visit(path) {
    const ticket = ++asking;
    const found = await attempt(() => api("GET", `/api/folders?path=${encodeURIComponent(path)}`));
    if (!found || ticket !== asking) return;
    here = found;
    filter = filterField.value = "";
    hot = 0;
    paintList();
    listing.scrollTop = 0;
    filterField.focus();
  }

  function onKey(event) {
    const found = matching();
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      hot = (hot + (event.key === "ArrowDown" ? 1 : -1) + found.length) % Math.max(1, found.length);
      paintList();
      listing.querySelector(".hot")?.scrollIntoView({ block: "nearest" });
    } else if (event.key === "Enter") {
      if (/^[/~]/.test(filter)) visit(filter);
      else if (found[hot]) choose(found[hot]);
    } else if (event.key === "Backspace" && !filter && here?.parent) visit(here.parent);
    else if (event.key === "Escape") close();
    else return;
    event.preventDefault();
  }

  async function open(from) {
    source = from;
    panel.hidden = false;
    paintSources();
    if (source === "github") return hub.open();
    const last = near();
    const start = last ? split(last).dir : "";
    const found = start && (await api("GET", `/api/folders?path=${encodeURIComponent(start)}`).catch(() => null));
    await visit(found ? start : "");
  }

  function close() {
    panel.hidden = true;
  }

  function update() {
    paintRows();
    if (!panel.hidden) paintList();
    look();
  }

  return { element, update, close };
}
