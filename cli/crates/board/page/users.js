import { avatar } from "./avatar.js";
import { h, icon, replace } from "./dom.js";
import { agoOf } from "./figures.js";
import { inviteLine, passwordRow, unseen } from "./invite.js";
import { ROLES, roleName, roleNote } from "./people.js";
import { permissions } from "./permissions.js";
import { broken, pageHead, radios, repaint, savedMark, unfolding, waitingLines } from "./setkit.js";
import { t } from "./words.js";

export function leaders(people) {
  return people.filter((each) => each.from === "people" && each.role === "admin" && each.active);
}

function last(person, people) {
  const leading = leaders(people);
  return leading.length === 1 && leading[0].id === person.id;
}

export function whyRole(person, people) {
  if (person.from === "sso") return t("Set by the company account");
  if (person.from === "owner") return t("The owner's role cannot change");
  if (person.you) return t("You cannot change your own role");
  return last(person, people) ? t("The last administrator stays an administrator") : "";
}

export function whyAccess(person, people) {
  if (person.from === "sso") return t("Set by the company account");
  if (person.from === "owner") return t("The owner always has access");
  if (person.you) return t("You cannot deactivate yourself");
  return person.active && last(person, people) ? t("The last administrator stays active") : "";
}

export function shownName(person) {
  return person.shown || person.name;
}

const ENTER = 240;
const SURE = 4000;

function face(person) {
  return avatar({ id: person.id, name: shownName(person), photo: person.photo || "" }, { tag: "span.us-face" });
}

export function noteOf(person, squads = []) {
  if (person.active === false) return t("No access");
  const last = person.seen ? t("Last access {}", agoOf(person.seen)) : t("No recent access");
  const own = squads.filter((each) => each.members?.includes(person.id)).map((each) => each.name);
  return [person.from === "sso" ? t("Company account") : "", last, ...own].filter(Boolean).join(" · ");
}

export function lockedOf(person, people) {
  return { role: whyRole(person, people), access: whyAccess(person, people), whole: Boolean(person.you) || person.from !== "people" };
}

function accessButton(person, why, { sure, change, ask }) {
  if (why) return null;
  const label = person.active === false ? t("Restore access") : sure ? t("Confirm") : t("Remove access");
  const press = () => (person.active === false ? change({ active: true }) : sure ? change({ active: false }) : ask());
  return h("div.set-doing", {}, h(`button.btn${sure ? ".sure" : ".ghost"}`, { type: "button", "data-keep": `access:${person.id}`, onclick: press }, label));
}

function detail(person, locked, does) {
  const options = ROLES.map((id) => ({ id, name: roleName(id), off: Boolean(locked.role) }));
  const roles = radios("div.us-roles", { label: t("Role of {}", shownName(person)), options, on: person.role, choose: (role) => does.change({ role }) }, (each) => [h("i"), h("span.set-two", {}, h("strong", {}, each.name), h("small", {}, roleNote(each.id)))]);
  return h("div.set-detail", {}, locked.role ? h("p.set-quiet", {}, locked.role) : roles, accessButton(person, locked.access, does));
}

function personRow(person, people, { on, below, open, ...does }) {
  const locked = lockedOf(person, people);
  const inside = [
    face(person),
    h("span.set-two", {}, h("strong", {}, shownName(person), person.you ? h("span.set-badge", {}, t("You")) : null), h("small", {}, noteOf(person, does.squads))),
    h("span.set-who", {}, person.role ? roleName(person.role) : ""),
  ];
  const line = locked.whole ? h("div.set-line", { "data-tip": person.you ? null : locked.role, "data-side": "top" }, inside, h("i.set-gap")) : h("button.set-line.set-open", { type: "button", "aria-expanded": String(on), "data-keep": `person:${person.id}`, onclick: open }, inside, icon("down"));
  return h(`li.set-item.us-row${person.active === false ? ".off" : ""}`, {}, line, below, on && !locked.whole ? detail(person, locked, does) : null);
}

export function mountPeople(box, { api, ask, toast, back, known }) {
  let people = [];
  let line = null;
  let rows = [];
  let opened = "";
  let sure = "";
  let timer = 0;
  const invited = unseen();
  const came = new Map();
  const saved = savedMark();
  const list = h("ul.set-list");
  const add = h("button.btn", { type: "button", disabled: true, onclick: () => (line ? close() : open()) });
  const body = h("div", {}, waitingLines(4));
  replace(box, pageHead(t("People"), back, saved.element, add), body, permissions({ api, ask, saved }));
  relabel();

  function relabel() {
    replace(add, line ? t("Close") : [icon("plus"), t("Invite")]);
  }

  function open() {
    line = inviteLine({ call: api, toast, accepted, closed: close });
    list.prepend(line.line);
    line.focus();
    relabel();
  }

  function close() {
    line.line.remove();
    line = null;
    relabel();
    add.focus({ preventScroll: true });
  }

  function accepted(name, role) {
    invited.unshift(name);
    people = [...people.filter((each) => each.id !== name), { id: name, name, from: "people", role, active: true, signs: ["password"] }];
    came.set(name, performance.now());
    paint();
  }

  function rank(person) {
    const at = invited.indexOf(person.id);
    return at < 0 ? invited.length : at;
  }

  function entering(person, row) {
    const since = performance.now() - (came.get(person.id) ?? -ENTER);
    if (since >= ENTER) return row;
    row.classList.add("us-came");
    row.style.animationDelay = `-${Math.round(since)}ms`;
    return row;
  }

  function confirm(person) {
    clearTimeout(timer);
    sure = person.id;
    timer = setTimeout(() => ((sure = ""), paint()), SURE);
    paint();
  }

  const folds = (id) => [...list.querySelectorAll("[data-keep]")].find((each) => each.dataset.keep === `person:${id}`)?.parentNode.querySelector(".set-detail");

  async function turned(id) {
    const shuts = opened === id;
    const going = opened ? unfolding(folds(opened), false) : null;
    if (going) await going;
    opened = shuts ? "" : id;
    sure = "";
    paint();
    if (!shuts) unfolding(folds(id));
  }

  function rowOf(person) {
    const hidden = () => (line || add).focus({ preventScroll: true });
    const row = personRow(person, people, {
      squads: known?.squads(),
      on: opened === person.id,
      sure: sure === person.id,
      below: passwordRow(person.id, { toast, hidden }),
      open: () => turned(person.id),
      ask: () => confirm(person),
      change: (wanted) => change(person, wanted),
    });
    return entering(person, row);
  }

  function paint() {
    repaint(list, () => {
      for (const row of rows) row.remove();
      rows = [...people].sort((one, other) => rank(one) - rank(other)).map(rowOf);
      list.append(...rows);
    });
  }

  function heard(told) {
    people = told.people;
    add.disabled = false;
    if (!list.isConnected) replace(body, list);
    paint();
  }

  async function change(person, wanted) {
    sure = "";
    const told = await ask("PUT", "/api/people", { name: person.id, ...wanted });
    if (!told) return paint();
    heard(told);
    saved.say();
    if (document.activeElement === document.body) list.querySelector(`[data-keep="person:${CSS.escape(person.id)}"]`)?.focus({ preventScroll: true });
  }

  async function load() {
    const told = await api("GET", "/api/people").then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
    if (told.value) heard(told.value);
    else replace(body, broken(told.problem, load));
  }

  load();
  return { destroy: () => clearTimeout(timer) };
}
