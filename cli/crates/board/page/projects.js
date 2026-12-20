import { h, icon, replace } from "./dom.js";
import { api, attempt, state, toast } from "./app.js";
import { createEditor } from "./editor.js";
import { chosenFolders } from "./folders.js";
import { many, t } from "./words.js";

const editable = () => state.projects.filter((project) => state.may.manage || project.owner);

function draftOf(project) {
  return project
    ? { id: project.id, name: project.name, folders: [...project.folders], jira: project.jira, confluence: project.confluence, zephyr: project.zephyr, context: project.context }
    : { id: "", name: "", folders: [], jira: "", confluence: "", zephyr: "", context: "" };
}

export function mountProjects(root, wanted) {
  const list = h("nav.proj-list", { "aria-label": t("Projects") });
  const body = h("div.proj-body");
  const tabbar = h("div.tabbar", {}, h("div.tabs", {}, h("div.tab.on", {}, icon("repo"), h("span", {}, t("Projects")))), h("div.tools"));
  root.append(h("section.pane.proj-pane", {}, tabbar, h("div.proj", {}, list, body)));

  let selected = wanted === "new" ? "" : wanted || editable()[0]?.id || "";
  let draft = draftOf(state.projects.find((project) => project.id === selected));
  let dirty = false;
  let saving = false;

  function pick(id) {
    if (dirty && !window.confirm(t("Discard unsaved changes?"))) return;
    selected = id;
    draft = draftOf(state.projects.find((project) => project.id === id));
    dirty = false;
    chosen.close();
    history.replaceState(null, "", id ? `#/projects/${id}` : "#/projects/new");
    paint();
    body.querySelector("input")?.focus();
  }

  function change(field, value) {
    draft[field] = value;
    dirty = true;
    paintActions();
  }

  async function save() {
    if (saving) return;
    saving = true;
    paintActions();
    const sent = draft;
    const saved = await attempt(() => (draft.id ? api("PUT", `/api/projects/${draft.id}`, sent) : api("POST", "/api/projects", sent)));
    saving = false;
    if (!saved) return paintActions();
    const fresh = await api("GET", "/api/state").catch(() => null);
    if (fresh) state.projects = fresh.projects;
    selected = saved.id;
    draft = draftOf(state.projects.find((project) => project.id === saved.id) || saved);
    dirty = false;
    state.lastProject ||= saved.id;
    history.replaceState(null, "", `#/projects/${saved.id}`);
    toast(t("{} saved", saved.name));
    paint();
  }

  async function remove() {
    if (!draft.id || !window.confirm(t("Delete “{}”? Its folders stay on disk.", draft.name))) return;
    const done = await attempt(() => api("DELETE", `/api/projects/${draft.id}`));
    if (!done) return;
    state.projects = state.projects.filter((project) => project.id !== draft.id);
    dirty = false;
    pick(editable()[0]?.id || "");
  }

  const actions = h("div.proj-actions");
  function paintActions() {
    replace(
      actions,
      draft.id ? h("button.btn.ghost.danger", { onclick: remove }, icon("trash"), t("Delete")) : null,
      h("span.grow"),
      dirty && draft.id ? h("span.proj-unsaved", {}, t("Unsaved")) : null,
      h("button.btn.blue", { disabled: saving || !dirty, onclick: save }, saving ? t("Saving…") : draft.id ? t("Save") : t("Create")),
    );
  }

  function field(label, hint, input) {
    const tag = /^(INPUT|TEXTAREA|SELECT)$/.test(input.tagName) ? "label" : "div";
    return h(`${tag}.proj-field`, {}, h("span.proj-label", {}, label), input, hint ? h("span.proj-hint", {}, hint) : null);
  }

  function text(name, placeholder, extra = {}) {
    return h("input.input", { value: draft[name], placeholder, spellcheck: false, oninput: (event) => change(name, event.target.value), ...extra });
  }

  let listed = null;
  let open = "";
  let filter = "";
  let hot = 0;
  if (state.may.manage) attempt(() => api("GET", "/api/spaces")).then((found) => {
    listed = found || { jira: null, confluence: null, zephyr: null, problems: [] };
    paintSpaces();
  });

  function choicesOf(name) {
    const known = listed?.[name];
    if (!known) return null;
    const list = [...known];
    if (draft[name] && !list.some((each) => each.key === draft[name])) list.unshift({ key: draft[name], name: draft[name] });
    return list;
  }

  function space(name) {
    const list = choicesOf(name);
    if (!list) {
      const problem = listed?.problems?.find((each) => each.toLowerCase().startsWith(name));
      return text(name, listed ? t("Key") : t("Loading…"), { title: problem || "", disabled: !listed });
    }
    const chosen = list.find((each) => each.key === draft[name]);
    const button = h(
      `button.input.combo${open === name ? ".on" : ""}`,
      { type: "button", "aria-haspopup": "listbox", "aria-expanded": String(open === name), onclick: () => toggle(name), onkeydown: (event) => (event.key === "ArrowDown" || event.key === "Enter" || event.key === " ") && (event.preventDefault(), toggle(name, true)) },
      chosen ? h("span.combo-value", {}, h("span", {}, chosen.name), chosen.name !== chosen.key ? h("span.soft", {}, chosen.key) : null) : h("span.combo-none", {}, t("None")),
      icon("down", "caret"),
    );
    return h("div.combo-wrap", {}, button, open === name ? menu(name, list) : null);
  }

  function toggle(name, keyboard = false) {
    open = open === name ? "" : name;
    filter = "";
    hot = 0;
    paintSpaces();
    if (open) grid.querySelector(".combo-menu input")?.focus();
    else if (keyboard) grid.querySelector(".combo")?.focus();
  }

  function menu(name, list) {
    const query = filter.trim().toLowerCase();
    const rows = [{ key: "", name: t("None") }, ...list].filter((each) => !query || `${each.name} ${each.key}`.toLowerCase().includes(query));
    hot = Math.min(hot, Math.max(0, rows.length - 1));
    const choose = (each) => {
      change(name, each.key);
      open = "";
      paintSpaces();
    };
    const items = rows.map((each, index) =>
      h(
        `div.combo-row${index === hot ? ".hot" : ""}`,
        {
          role: "option",
          "aria-selected": String(each.key === draft[name]),
          onmousedown: (event) => (event.preventDefault(), choose(each)),
          onmouseenter: (event) => {
            hot = index;
            for (const other of event.currentTarget.parentNode.querySelectorAll(".hot")) other.classList.remove("hot");
            event.currentTarget.classList.add("hot");
          },
        },
        h("span.combo-name", {}, each.name),
        each.key && each.key !== each.name ? h("span.soft", {}, each.key) : null,
        each.key === draft[name] ? icon("check", "tick") : null,
      ),
    );
    return h(
      "div.combo-menu",
      {},
      h("input", {
        value: filter,
        placeholder: t("Filter"),
        "aria-label": t("Filter"),
        spellcheck: false,
        oninput: (event) => {
          filter = event.target.value;
          hot = 0;
          const at = event.target.selectionStart;
          paintSpaces();
          const input = grid.querySelector(".combo-menu input");
          input?.focus();
          input?.setSelectionRange(at, at);
        },
        onblur: () => setTimeout(() => {
          if (open && !grid.querySelector(".combo-menu input:focus")) {
            open = "";
            paintSpaces();
          }
        }, 0),
        onkeydown: (event) => {
          if (event.key === "ArrowDown" || event.key === "ArrowUp") {
            event.preventDefault();
            hot = (hot + (event.key === "ArrowDown" ? 1 : -1) + rows.length) % rows.length;
            const at = event.target.value.length;
            paintSpaces();
            const input = grid.querySelector(".combo-menu input");
            input?.focus();
            input?.setSelectionRange(at, at);
            grid.querySelector(".combo-row.hot")?.scrollIntoView({ block: "nearest" });
          } else if (event.key === "Enter") {
            event.preventDefault();
            if (rows[hot]) choose(rows[hot]);
          } else if (event.key === "Escape") {
            event.preventDefault();
            open = "";
            paintSpaces();
          }
        },
      }),
      h("div.combo-list", { role: "listbox" }, items.length ? items : h("div.combo-empty", {}, t("No matches"))),
    );
  }

  const chosen = chosenFolders({
    folders: () => draft.folders,
    near: () => draft.folders.at(-1) || state.projects.flatMap((project) => project.folders).at(-1) || "",
    change: (folders) => change("folders", folders),
  });

  const grid = h("div.proj-grid");
  function paintSpaces() {
    replace(grid, field(t("Issues"), "", space("jira")), field(t("Docs"), "", space("confluence")), field(t("Tests"), "", space("zephyr")));
  }

  function paintForm() {
    paintSpaces();
    chosen.update();
    const used = state.cards.filter((card) => card.project === draft.id && card.column !== "done").length;
    replace(
      body,
      h(
        "div.proj-form",
        {},
        h("h1", {}, draft.id ? draft.name || t("Untitled project") : t("New project")),
        draft.id && used ? h("p.proj-sub", {}, many("{} open task", "{} open tasks", used)) : null,
        field(t("Name"), "", text("name", "", { autofocus: !draft.id })),
        h("div.proj-field", {}, h("span.proj-label", {}, t("Repositories")), chosen.element),
        state.may.manage ? grid : null,
        field(
          t("Context"),
          t("The agent reads and updates it in every task. No secrets."),
          createEditor({
            value: draft.context,
            label: t("Context"),
            placeholder: t("Accounts, environments, conventions"),
            onChange: (value) => change("context", value),
          }),
        ),
        actions,
      ),
    );
    paintActions();
  }

  function paintList() {
    replace(
      list,
      h("div.proj-list-head", {}, h("span", {}, t("PROJECTS")), h("button.icon-btn", { title: t("New project"), "aria-label": t("New project"), onclick: () => pick("") }, icon("plus", "icon-l"))),
      editable().map((project) =>
        h(
          `button.proj-row${project.id === selected ? ".on" : ""}`,
          { onclick: () => pick(project.id) },
          h("span.name", {}, project.name),
          h("span.count", {}, String(project.repos?.length ?? 0)),
        ),
      ),
      selected ? null : h("button.proj-row.on", {}, h("span.name", {}, t("New project"))),
      editable().length ? null : h("p.proj-empty", {}, t("No projects yet")),
    );
  }

  function paint() {
    paintList();
    paintForm();
  }

  function beforeLeave(event) {
    if (!dirty) return;
    event.preventDefault();
  }
  window.addEventListener("beforeunload", beforeLeave);

  paint();
  return {
    update: () => {
      if (!dirty) paintList();
    },
    keep: () => ({ selected, draft, dirty }),
    take: (held) => {
      ({ selected, draft, dirty } = held);
      paint();
    },
    destroy: () => window.removeEventListener("beforeunload", beforeLeave),
  };
}
