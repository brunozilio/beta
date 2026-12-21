import { LANGUAGES, KEPT, translated } from "/own/language.js";
import { h, icon, ago, replace } from "./dom.js";
import { api, attempt, newTask, open, shownTheme, state, toast, toggleTheme, widen } from "./app.js";
import { LOGO } from "./brand.js";
import { toggleMenu } from "./menu.js";
import { visible } from "./rail.js";
import { inboxIcon, inboxNow } from "./marks.js";
import { tasked } from "./layout.js";
import { avatar } from "./avatar.js";
import { language, many, t } from "./words.js";

function mark(item) {
  if (item.state === "running") return h("span.working-mark", {}, h("i"), h("i"), h("i"));
  if (item.state === "waiting") return h("span.dot.blue");
  if (item.state === "failed") return h("span.dot.red");
  if (item.column === "review") return h("span.dot.green");
  if (item.column === "done" || !item.items.length) return h("span.dot.none");
  return h("span.dot");
}

async function sync() {
  const done = await attempt(() => api("POST", "/api/jira/sync"));
  if (done) toast(done.added ? many("{} new task", "{} new tasks", done.added) : t("Up to date"));
}

async function leave() {
  await fetch("/api/leave", { method: "POST" });
  location.replace("/");
}

function tipped(element, text, keys) {
  element.toggleAttribute("data-tip", !state.wide);
  if (!state.wide) element.dataset.tip = text;
  if (keys && !state.wide) element.dataset.keys = keys;
  else delete element.dataset.keys;
  element.dataset.side = "right";
}

export function createSide(respoken) {
  const go = (view) => {
    if (window.innerWidth <= 700) widen(false, false);
    open(view);
  };
  const name = h("span.side-label.side-name");
  const team = h("button.side-team", { onclick: () => (state.wide ? go({ name: "board" }) : widen(true)) }, h("span.side-icon.side-mark", {}, h("img", { src: LOGO, alt: "" }), icon("sidebar")), name);
  const collapse = h("button.icon-btn.side-toggle", { "aria-label": t("Collapse sidebar"), "data-tip": t("Collapse sidebar"), "data-keys": "[", onclick: () => widen(false) }, icon("sidebar", "icon-l"));

  const place = (label, glyph, view, on, extra = "") => {
    const element = h(`button.side-item${extra}`, { onclick: () => go(view()) }, h("span.side-icon", {}, typeof glyph === "string" ? icon(glyph) : glyph), h("span.side-label", {}, label));
    return { element, label, on };
  };
  const inbox = place(t("Inbox"), inboxIcon(), () => ({ name: "inbox" }), (view) => view.name === "inbox");
  const inboxCount = h("b.side-count", { "aria-hidden": "true" });
  inbox.element.querySelector(".side-icon").append(h("i.side-dot", { "aria-hidden": "true" }));
  inbox.element.append(inboxCount);
  const places = [
    inbox,
    place(t("Board"), "board", () => ({ name: "board" }), (view) => view.name === "board"),
    place(t("Squads"), "team", () => ({ name: "projects" }), (view) => view.name === "projects", ".drives"),
  ];
  const settings = place(t("Settings"), "gear", () => ({ name: "settings", id: state.allowed.own ? "accounts" : "server" }), (view) => view.name === "settings", ".drives");
  const face = h("span.side-icon");
  const person = h("span.side-label");
  const me = h("button.side-item.side-me", { "aria-haspopup": "dialog", "aria-expanded": "false", onclick: () => account(me) }, face, person);

  const hideDone = h("button.icon-btn", { title: t("Hide done"), "aria-label": t("Hide done"), onclick: () => ((state.hideDone = !state.hideDone), update()) }, icon("filter"));
  const searching = h("button.icon-btn", { title: t("Search"), "aria-label": t("Search"), onclick: () => search(!state.searching) }, icon("search"));
  const field = h("input", {
    placeholder: t("Search tasks"),
    "aria-label": t("Search tasks"),
    oninput: () => ((state.search = field.value), rows()),
    onkeydown: (event) => event.key === "Escape" && (event.stopPropagation(), search(false)),
  });
  const finder = h("label.side-search", { hidden: true }, icon("search"), field);
  const list = h("div.side-rows");
  const tasks = h(
    "section.side-tasks",
    { "aria-label": t("Tasks") },
    h(
      "div.side-section",
      {},
      h("span", {}, t("Tasks")),
      hideDone,
      searching,
      h("button.icon-btn.drives", { title: t("Sync issues"), "aria-label": t("Sync issues"), onclick: sync }, icon("refresh")),
      h("button.icon-btn.drives", { title: t("New task"), "aria-label": t("New task"), onclick: () => newTask() }, icon("plus")),
    ),
    finder,
    list,
  );
  const element = h(
    "nav.rail",
    { "aria-label": t("Main navigation") },
    h("div.side-head", {}, team, collapse),
    h("div.side-list", {}, places.map((each) => each.element)),
    tasks,
    h("div.side-list", {}, settings.element, me),
  );

  function search(on) {
    state.searching = on;
    state.search = "";
    field.value = "";
    finder.hidden = !on;
    searching.classList.toggle("on", on);
    if (on) field.focus();
    rows();
  }

  function account(anchor) {
    const code = language();
    toggleMenu({
      anchor,
      label: t("Your account"),
      side: "top",
      head: [avatar({ ...state.me, name: state.me.name || state.person }, { tag: "span.avatar" }), h("b", {}, state.me.name || state.person)],
      groups: [
        {
          items: [
            { label: t("Your account"), icon: "person", run: () => location.assign("/own/account") },
            { label: t("Toggle theme"), icon: shownTheme() === "dark" ? "sun" : "moon", run: toggleTheme },
          ],
        },
        {
          label: t("Language"),
          items: Object.keys(LANGUAGES).map((each) => ({
            label: LANGUAGES[each],
            lang: each,
            note: translated(each, code),
            on: each === code,
            run: () => {
              if (each === code) return;
              localStorage.setItem(KEPT, each);
              respoken();
            },
          })),
        },
        { items: [{ label: t("Sign out"), icon: "signout", run: leave }] },
      ],
    });
  }

  function waiting() {
    const { open } = inboxNow();
    const unread = open.some((item) => item.unread);
    inboxCount.textContent = open.length ? String(open.length) : "";
    inbox.element.classList.toggle("waits", open.length > 0);
    inbox.element.classList.toggle("unread", unread);
    const label = open.length ? t("Inbox, {} waiting", open.length) : t("Inbox");
    inbox.element.setAttribute("aria-label", label);
    tipped(inbox.element, label);
  }

  function rows() {
    const shown = visible(state.cards, { hideDone: state.hideDone, search: state.search });
    const opened = state.view.name === "card" ? tasked(state.view).panes.map((pane) => pane.id) : [];
    replace(
      list,
      shown.length
        ? shown.map((item) =>
            h(
              `button.side-row${opened.includes(item.id) ? ".on" : ""}`,
              { "data-id": item.id, onclick: () => go({ name: "card", id: item.id }), title: item.key ? `${item.key} · ${item.title}` : item.title, "aria-current": state.view.id === item.id && opened.includes(item.id) ? "page" : null },
              h("span.mark", {}, mark(item)),
              h("span.name", {}, item.title),
              h("span.age", {}, ago(item.updatedAt)),
            ),
          )
        : h("div.side-empty", {}, state.cards.length ? t("No matches") : t("No tasks yet")),
    );
  }

  function update() {
    element.classList.toggle("wide", state.wide);
    name.textContent = state.workspace.split("/").filter(Boolean).pop() || "";
    team.setAttribute("aria-label", state.wide ? t("Board") : t("Expand sidebar"));
    tipped(team, t("Expand sidebar"), "[");
    for (const each of [...places, settings]) {
      const on = each.on(state.view);
      each.element.classList.toggle("on", on);
      each.element.toggleAttribute("aria-current", on);
      if (on) each.element.setAttribute("aria-current", "page");
      each.element.setAttribute("aria-label", each.label);
      tipped(each.element, each.label);
    }
    places[2].element.hidden = !state.allowed.projects || !state.may.manage;
    waiting();
    me.hidden = !state.person;
    const shownAs = state.me.name || state.person;
    if (face.dataset.who !== `${state.me.id}\n${shownAs}\n${state.me.photo}`) {
      face.dataset.who = `${state.me.id}\n${shownAs}\n${state.me.photo}`;
      replace(face, avatar({ ...state.me, name: shownAs }, { tag: "span.avatar" }));
    }
    person.textContent = shownAs;
    me.setAttribute("aria-label", shownAs);
    tipped(me, shownAs);
    hideDone.classList.toggle("on", state.hideDone);
    finder.hidden = !state.searching;
    rows();
  }

  return { element, update };
}
