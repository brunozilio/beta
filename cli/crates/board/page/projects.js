import { h, icon, replace } from "./dom.js";
import { api, attempt, state, toast } from "./app.js";
import { createEditor } from "./editor.js";

function draftOf(project) {
  return project
    ? { id: project.id, name: project.name, folders: project.folders.length ? [...project.folders] : [""], jira: project.jira, confluence: project.confluence, zephyr: project.zephyr, context: project.context }
    : { id: "", name: "", folders: [""], jira: "", confluence: "", zephyr: "", context: "" };
}

export function mountProjects(root, chosen) {
  const list = h("nav.proj-list", { "aria-label": "Projects" });
  const body = h("div.proj-body");
  const tabbar = h("div.tabbar", {}, h("div.tabs", {}, h("div.tab.on", {}, icon("repo"), h("span", {}, "Projects"))), h("div.tools"));
  root.append(h("section.pane.proj-pane", {}, tabbar, h("div.proj", {}, list, body)));

  let selected = chosen === "new" ? "" : chosen || state.projects[0]?.id || "";
  let draft = draftOf(state.projects.find((project) => project.id === selected));
  let dirty = false;
  let saving = false;

  function pick(id) {
    if (dirty && !window.confirm("Discard unsaved changes?")) return;
    selected = id;
    draft = draftOf(state.projects.find((project) => project.id === id));
    dirty = false;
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
    const sent = { ...draft, folders: draft.folders.map((folder) => folder.trim()).filter(Boolean) };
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
    toast(`${saved.name} saved`);
    paint();
  }

  async function remove() {
    if (!draft.id || !window.confirm(`Delete “${draft.name}”? Its folders stay on disk.`)) return;
    const done = await attempt(() => api("DELETE", `/api/projects/${draft.id}`));
    if (!done) return;
    state.projects = state.projects.filter((project) => project.id !== draft.id);
    dirty = false;
    pick(state.projects[0]?.id || "");
  }

  const actions = h("div.proj-actions");
  function paintActions() {
    replace(
      actions,
      draft.id ? h("button.btn.ghost.danger", { onclick: remove }, icon("trash"), "Delete") : null,
      h("span.grow"),
      dirty && draft.id ? h("span.proj-unsaved", {}, "Unsaved") : null,
      h("button.btn.blue", { disabled: saving || !dirty, onclick: save }, saving ? "Saving…" : draft.id ? "Save" : "Create"),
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
  attempt(() => api("GET", "/api/spaces")).then((found) => {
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

  function space(name, label) {
    const list = choicesOf(name);
    if (!list) {
      const problem = listed?.problems?.find((each) => each.startsWith(label));
      return text(name, listed ? "Key" : "Loading…", { title: problem || "", disabled: !listed });
    }
    const chosen = list.find((each) => each.key === draft[name]);
    const button = h(
      `button.input.combo${open === name ? ".on" : ""}`,
      { type: "button", "aria-haspopup": "listbox", "aria-expanded": String(open === name), onclick: () => toggle(name), onkeydown: (event) => (event.key === "ArrowDown" || event.key === "Enter" || event.key === " ") && (event.preventDefault(), toggle(name, true)) },
      chosen ? h("span.combo-value", {}, h("span", {}, chosen.name), chosen.name !== chosen.key ? h("span.soft", {}, chosen.key) : null) : h("span.combo-none", {}, "None"),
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
    const rows = [{ key: "", name: "None" }, ...list].filter((each) => !query || `${each.name} ${each.key}`.toLowerCase().includes(query));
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
        placeholder: "Filter",
        "aria-label": "Filter",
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
      h("div.combo-list", { role: "listbox" }, items.length ? items : h("div.combo-empty", {}, "Nothing matches")),
    );
  }

  const looks = {};
  let looking = null;

  function folderIcon(path) {
    const seen = looks[path.trim()];
    if (!path.trim() || !seen) return h("span.proj-kind", { title: "" }, icon("folder"));
    if (!seen.exists) return h("span.proj-kind.missing", { title: "Folder not found" }, icon("folder"));
    if (seen.git) return h(`span.proj-kind.git`, { title: seen.host ? `Git repository on ${seen.host}` : "Git repository with no remote" }, icon(seen.host.includes("github") ? "github" : "git"));
    return h("span.proj-kind", { title: seen.repos ? `${seen.repos} ${seen.repos === 1 ? "repository" : "repositories"} inside` : "No git repository" }, icon("folder"));
  }

  function lookSoon() {
    clearTimeout(looking);
    looking = setTimeout(async () => {
      const paths = draft.folders.map((each) => each.trim()).filter((each) => each && !looks[each]);
      if (!paths.length) return;
      const found = await api("POST", "/api/folders/look", { paths }).catch(() => null);
      for (const each of found?.folders || []) looks[each.path] = each;
      paintKinds();
    }, 350);
  }

  function paintKinds() {
    body.querySelectorAll(".proj-folder").forEach((row, index) => row.firstElementChild.replaceWith(folderIcon(draft.folders[index] || "")));
  }

  function folders() {
    lookSoon();
    const project = state.projects.find((each) => each.id === draft.id);
    const rows = draft.folders.map((folder, index) =>
      h(
        "div.proj-folder",
        {},
        folderIcon(folder),
        h("input.input.mono", {
          value: folder,
          placeholder: "/path/to/folder",
          spellcheck: false,
          "aria-label": `Folder ${index + 1}`,
          oninput: (event) => {
            draft.folders[index] = event.target.value;
            change("folders", draft.folders);
            lookSoon();
          },
          onkeydown: (event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              addFolder();
            }
          },
        }),
        state.picker
          ? h("button.icon-btn", { title: "Browse", "aria-label": `Choose folder ${index + 1}`, onclick: () => browse(index) }, icon("folder"))
          : null,
        h(
          "button.icon-btn",
          {
            title: "Remove",
            "aria-label": `Remove folder ${index + 1}`,
            disabled: draft.folders.length === 1 && !folder,
            onclick: () => {
              draft.folders.splice(index, 1);
              if (!draft.folders.length) draft.folders.push("");
              change("folders", draft.folders);
              paintForm();
            },
          },
          icon("x"),
        ),
      ),
    );
    return h(
      "div.proj-field",
      {},
      h("span.proj-label", {}, "Folders"),
      h("div.proj-folders", {}, rows),
      h("button.link.proj-add", { onclick: addFolder }, icon("plus"), "Add"),
      project?.repos?.length
        ? h("div.proj-repos", {}, project.repos.map((repo) => h("span.ref-chip", { title: repo.path }, icon("repo"), repo.name)))
        : project
          ? h("div.proj-repos.warn", {}, "No repositories found")
          : null,
    );
  }

  let browsing = false;

  async function browse(index) {
    if (browsing) return;
    browsing = true;
    const picked = await attempt(() => api("POST", "/api/folders/pick")).finally(() => (browsing = false));
    if (!picked?.path) return;
    if (draft.folders.includes(picked.path)) return toast("Already added");
    if (index === undefined) {
      const empty = draft.folders.indexOf("");
      if (empty >= 0) draft.folders[empty] = picked.path;
      else draft.folders.push(picked.path);
    } else draft.folders[index] = picked.path;
    change("folders", draft.folders);
    paintForm();
  }

  function addFolder() {
    if (state.picker) return browse();
    draft.folders.push("");
    change("folders", draft.folders);
    paintForm();
    const inputs = body.querySelectorAll(".proj-folder input");
    inputs[inputs.length - 1]?.focus();
  }

  const grid = h("div.proj-grid");
  function paintSpaces() {
    replace(grid, field("Jira", "", space("jira", "Jira")), field("Confluence", "", space("confluence", "Confluence")), field("Zephyr", "", space("zephyr", "Zephyr")));
  }

  function paintForm() {
    paintSpaces();
    const used = state.cards.filter((card) => card.project === draft.id && card.column !== "done").length;
    replace(
      body,
      h(
        "div.proj-form",
        {},
        h("h1", {}, draft.id ? draft.name || "Untitled project" : "New project"),
        draft.id && used ? h("p.proj-sub", {}, `${used} open ${used === 1 ? "task" : "tasks"}`) : null,
        field("Name", "", text("name", "", { autofocus: !draft.id })),
        folders(),
        grid,
        field(
          "Context",
          "The agent reads it in every task and adds what it learns. No secrets.",
          createEditor({
            value: draft.context,
            label: "Context",
            placeholder: "AWS accounts, environments, conventions",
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
      h("div.proj-list-head", {}, h("span", {}, "PROJECTS"), h("button.icon-btn", { title: "New project", "aria-label": "New project", onclick: () => pick("") }, icon("plus", "icon-l"))),
      state.projects.map((project) =>
        h(
          `button.proj-row${project.id === selected ? ".on" : ""}`,
          { onclick: () => pick(project.id) },
          h("span.name", {}, project.name),
          h("span.count", {}, String(project.repos?.length ?? 0)),
        ),
      ),
      selected ? null : h("button.proj-row.on", {}, h("span.name", {}, "New project")),
      state.projects.length ? null : h("p.proj-empty", {}, "No projects yet"),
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
    destroy: () => window.removeEventListener("beforeunload", beforeLeave),
  };
}
