import { h, icon, ago, replace } from "./dom.js";
import { api, attempt, goTo, open, render, state, widen } from "./app.js";
import { LOGO } from "./brand.js";
import { rowGlyph } from "./cardglyph.js";
import { toggleMenu } from "./menu.js";
import { visible } from "./rail.js";
import { inboxIcon, inboxNow } from "./marks.js";
import { tasked } from "./layout.js";
import { avatar } from "./avatar.js";
import { ofSquad, squadOf } from "./squad.js";
import { roleName } from "./users.js";
import { t } from "./words.js";

async function leave() {
  await fetch("/api/leave", { method: "POST" });
  location.replace("/");
}

async function switchSquad(id) {
  if (id === state.squad) return;
  const before = state.squad;
  state.squad = id;
  render();
  if (await attempt(() => api("PUT", "/api/squad", { id }))) return;
  state.squad = before;
  render();
}

function tipped(element, text, keys) {
  element.toggleAttribute("data-tip", !state.wide);
  if (!state.wide) element.dataset.tip = text;
  if (keys && !state.wide) element.dataset.keys = keys;
  else delete element.dataset.keys;
  element.dataset.side = "right";
}

export function createSide() {
  const go = (place) => {
    if (window.innerWidth <= 700) widen(false, false);
    if (typeof place === "string") goTo(place);
    else open(place);
  };
  const name = h("span.side-label.side-name");
  const team = h(
    "button.side-team",
    { "aria-expanded": "false", onclick: () => (state.wide ? squads() : widen(true)) },
    h("span.side-icon.side-mark", {}, h("img", { src: LOGO, alt: "" }), icon("sidebar")),
    name,
    h("span.side-label.side-more", { "aria-hidden": "true" }, icon("updown")),
  );
  const collapse = h("button.icon-btn.side-toggle", { "aria-label": t("Collapse sidebar"), "data-tip": t("Collapse sidebar"), "data-keys": "[", onclick: () => widen(false) }, icon("sidebar", "icon-l"));

  const place = (label, glyph, to, on, keys, extra = "") => {
    const element = h(`button.side-item${extra}`, { onclick: () => go(to) }, h("span.side-icon", {}, typeof glyph === "string" ? icon(glyph) : glyph), h("span.side-label", {}, label));
    return { element, label, on, keys };
  };
  const inbox = place(t("Inbox"), inboxIcon(), "inbox", (view) => view.name === "inbox", "G I");
  const inboxCount = h("b.side-count", { "aria-hidden": "true" });
  inbox.element.querySelector(".side-icon").append(h("i.side-dot", { "aria-hidden": "true" }));
  inbox.element.append(inboxCount);
  const places = [inbox, place(t("Board"), "board", "board", (view) => view.name === "board", "G B"), place(t("Squads"), "team", "projects", (view) => view.name === "projects", "G S", ".manages")];
  const settings = place(t("Settings"), "gear", "settings", (view) => view.name === "settings", "G ,", ".drives");
  const face = h("span.side-icon");
  const person = h("span.side-label");
  const me = h("button.side-item.side-me", { "aria-haspopup": "dialog", "aria-expanded": "false", onclick: () => account() }, face, person);

  const hideDone = h("button.side-hide", { type: "button", role: "switch", "aria-checked": "false", onclick: () => ((state.hideDone = !state.hideDone), update()) }, t("Hide done"), h("i", { "aria-hidden": "true" }));
  const field = h("input", {
    placeholder: t("Search tasks"),
    "aria-label": t("Search tasks"),
    spellcheck: "false",
    autocomplete: "off",
    oninput: () => ((state.search = field.value), rows()),
    onkeydown: (event) => event.key === "Escape" && field.value && (event.stopPropagation(), (field.value = state.search = ""), rows()),
  });
  const list = h("div.side-rows");
  const tasks = h(
    "section.side-tasks",
    { "aria-label": t("Tasks") },
    h("div.side-section", {}, h("h2", {}, t("Tasks")), hideDone),
    h("label.side-search", {}, icon("search"), field),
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

  function squads() {
    toggleMenu({
      anchor: team,
      label: t("Squads"),
      search: true,
      placeholder: t("Switch squad…"),
      numbers: true,
      empty: t("No squads yet"),
      groups: [{ label: t("Squads"), items: state.squads.map((each) => ({ label: each.name, icon: h("i.squad-dot"), on: each.id === state.squad, run: () => switchSquad(each.id) })) }],
    });
  }

  function account() {
    const shownAs = state.me.name || state.person;
    toggleMenu({
      anchor: me,
      label: t("My account"),
      side: "top",
      head: [avatar({ ...state.me, name: shownAs }, { tag: "span.avatar" }), h("span.side-who", {}, h("b", {}, shownAs), state.role ? h("small", {}, roleName(state.role)) : null)],
      groups: [
        {
          items: [
            { label: t("My account"), icon: "person", run: () => go("account") },
            { label: t("Sign out"), icon: "signout", run: leave },
          ],
        },
      ],
    });
  }

  function waiting() {
    const { open: shown } = inboxNow();
    const unread = shown.some((item) => item.unread);
    inboxCount.textContent = shown.length ? String(shown.length) : "";
    inbox.element.classList.toggle("waits", shown.length > 0);
    inbox.element.classList.toggle("unread", unread);
    const label = shown.length ? t("Inbox, {} waiting", shown.length) : t("Inbox");
    inbox.element.setAttribute("aria-label", label);
    tipped(inbox.element, label, inbox.keys);
  }

  function rows() {
    const mine = ofSquad(state.cards, state);
    const shown = visible(mine, { hideDone: state.hideDone, search: state.search });
    const opened = state.view.name === "card" ? tasked(state.view).panes.map((pane) => pane.id) : [];
    replace(
      list,
      shown.length
        ? shown.map((item) =>
            h(
              `button.side-row${opened.includes(item.id) ? ".on" : ""}`,
              { "data-id": item.id, onclick: () => go({ name: "card", id: item.id }), title: item.key ? `${item.key} · ${item.title}` : item.title, "aria-current": state.view.id === item.id && opened.includes(item.id) ? "page" : null },
              rowGlyph(item),
              h("span.name", {}, item.title),
              h("span.age", {}, ago(item.updatedAt)),
            ),
          )
        : h("div.side-empty", {}, mine.length ? t("No matches") : t("No tasks yet")),
    );
  }

  function update() {
    element.classList.toggle("wide", state.wide);
    const squad = squadOf(state);
    name.textContent = squad?.name || state.workspace.split("/").filter(Boolean).pop() || "";
    team.setAttribute("aria-label", state.wide ? t("Switch squad") : t("Expand sidebar"));
    if (state.wide) team.setAttribute("aria-haspopup", "dialog");
    else team.removeAttribute("aria-haspopup");
    tipped(team, t("Expand sidebar"), "[");
    for (const each of [...places, settings]) {
      const on = each.on(state.view);
      each.element.classList.toggle("on", on);
      each.element.toggleAttribute("aria-current", on);
      if (on) each.element.setAttribute("aria-current", "page");
      each.element.setAttribute("aria-label", each.label);
      tipped(each.element, each.label, each.keys);
    }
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
    hideDone.setAttribute("aria-checked", String(state.hideDone));
    hideDone.classList.toggle("on", state.hideDone);
    if (field.value !== state.search) field.value = state.search;
    rows();
  }

  return { element, update };
}
