import { forgetTyped } from "/own/kept.js";
import { h, icon, replace } from "./dom.js";
import { waitingOn } from "./engineerview.js";
import { glyph } from "./glyphs.js";
import { api, attempt, goTo, open, render, state, widen } from "./app.js";
import { LOGO } from "./brand.js";
import { toggleMenu } from "./menu.js";
import { inboxIcon, inboxNow } from "./marks.js";
import { avatar, squadBadge } from "./avatar.js";
import { squadOf } from "./squad.js";
import { createTaskList } from "./tasklist.js";
import { roleName } from "./people.js";
import { t } from "./words.js";

async function leave() {
  await fetch("/api/leave", { method: "POST" });
  forgetTyped();
  location.reload();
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

export function pickSquad(anchor) {
  toggleMenu({
    anchor,
    label: t("Squads"),
    search: true,
    placeholder: t("Switch squad…"),
    numbers: true,
    empty: t("No squads yet"),
    groups: [{ label: t("Squads"), items: state.squads.map((each) => ({ label: each.name, icon: squadBadge(each.id, each.name), on: each.id === state.squad, run: () => switchSquad(each.id) })) }],
  });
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
    if (typeof place === "string") goTo(place);
    else open(place);
  };
  const name = h("span.side-label.side-name");
  const team = h(
    "button.side-team",
    { "aria-expanded": "false", onclick: () => (state.wide ? pickSquad(team) : widen(true)) },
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
  const engineer = place(t("Maintenance"), glyph("tool", 18), "engineer", (view) => view.name === "engineer", "G M", ".manages");
  const engineerCount = h("b.side-count", { "aria-hidden": "true" });
  engineer.element.append(engineerCount);
  const places = [inbox, place(t("Board"), "board", "board", (view) => view.name === "board", "G B"), place(t("Dashboard"), "chart", "dashboard", (view) => view.name === "dashboard", "G D", ".manages"), place(t("Squads"), "team", "projects", (view) => view.name === "projects", "G S", ".manages"), engineer];
  const settings = place(t("Settings"), "gear", "settings", (view) => view.name === "settings", "G ,", ".drives");
  const face = h("span.side-icon");
  const person = h("span.side-label");
  const me = h("button.side-item.side-me", { "aria-haspopup": "dialog", "aria-expanded": "false", onclick: () => account() }, face, person);

  const tasks = createTaskList(go);
  const element = h(
    "nav.rail",
    { "aria-label": t("Main navigation") },
    h("div.side-head", {}, team, collapse),
    h("div.side-list", {}, places.map((each) => each.element)),
    tasks.element,
    h("div.side-list", {}, settings.element, me),
  );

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
            { label: t("Profile"), icon: "person", run: () => go("account") },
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

  function engineering() {
    const count = waitingOn(state.cards);
    const label = count ? t("Maintenance, {} waiting", count) : t("Maintenance");
    engineerCount.textContent = count ? String(count) : "";
    engineer.element.classList.toggle("waits", count > 0);
    engineer.element.setAttribute("aria-label", label);
    tipped(engineer.element, label, engineer.keys);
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
    engineering();
    me.hidden = !state.person;
    const shownAs = state.me.name || state.person;
    if (face.dataset.who !== `${state.me.id}\n${shownAs}\n${state.me.photo}`) {
      face.dataset.who = `${state.me.id}\n${shownAs}\n${state.me.photo}`;
      replace(face, avatar({ ...state.me, name: shownAs }, { tag: "span.avatar" }));
    }
    person.textContent = shownAs;
    me.setAttribute("aria-label", shownAs);
    tipped(me, shownAs);
    tasks.update();
  }

  return { element, update };
}
