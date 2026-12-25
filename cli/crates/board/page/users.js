import { avatar } from "./avatar.js";
import { h, icon, replace } from "./dom.js";
import { inviteLine, passwordRow, unseen } from "./invite.js";
import { toggleMenu } from "./menu.js";
import { roleItems, roleName } from "./people.js";
import { broken, pageHead, repaint, savedMark, waitingLines } from "./setkit.js";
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
  if (person.from === "owner") return t("The owner always has access");
  if (person.you) return t("You cannot deactivate yourself");
  return person.active && last(person, people) ? t("The last administrator stays active") : "";
}

export function shownName(person) {
  return person.shown || person.name;
}

const ENTER = 240;

function face(person) {
  return avatar({ id: person.id, name: shownName(person), photo: person.photo || "" }, { tag: "span.us-face" });
}

export function menuOf(person, people, change, remove) {
  const roles = whyRole(person, people) ? [] : roleItems(person.role, (role) => change({ role }));
  const access = person.active === false ? { label: t("Unblock access"), run: () => change({ active: true }) } : { label: t("Block access"), sure: t("Confirm"), run: () => change({ active: false }) };
  return [
    { label: t("Role"), items: roles },
    { items: whyAccess(person, people) ? [] : [access, { label: t("Delete user"), sure: t("Confirm"), run: remove }] },
  ].filter((group) => group.items.length);
}

function more(person, people, change, remove) {
  if (!menuOf(person, people, change, remove).length) return h("i.set-gap");
  const button = h("button.icon-btn.us-more", { type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", "aria-label": `${t("Actions")}: ${shownName(person)}`, "data-keep": `person:${person.id}` }, icon("more"));
  button.addEventListener("click", () => toggleMenu({ anchor: button, label: t("Actions"), title: shownName(person), side: "bottom-end", groups: menuOf(person, people, change, remove) }));
  return button;
}

function personRow(person, people, { below, change, remove }) {
  const why = person.you ? "" : whyRole(person, people);
  const line = h(
    "div.set-line",
    {},
    face(person),
    h("span.set-two", {}, h("strong", {}, shownName(person), person.you ? h("span.set-badge", {}, t("You")) : null, person.active === false ? h("span.set-badge", {}, t("Blocked")) : null)),
    h("span.set-who", { "data-tip": why || null, "data-side": "top" }, person.role ? roleName(person.role) : ""),
    more(person, people, change, remove),
  );
  return h(`li.set-item.us-row${person.active === false ? ".off" : ""}`, {}, line, below);
}

export function mountPeople(box, { api, ask, toast, back }) {
  let people = [];
  let line = null;
  let rows = [];
  const invited = unseen();
  const came = new Map();
  const saved = savedMark();
  const list = h("ul.set-list");
  const add = h("button.btn", { type: "button", hidden: true, onclick: () => (line ? close() : open()) });
  const body = h("div", {}, waitingLines(4));
  replace(box, pageHead(t("People"), back, saved.element, add), body);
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

  function rowOf(person) {
    const hidden = () => (line || add).focus({ preventScroll: true });
    const row = personRow(person, people, {
      below: passwordRow(person.id, { toast, hidden }),
      change: (wanted) => change(person, wanted),
      remove: () => remove(person),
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
    if (!list.isConnected) replace(body, list);
    paint();
  }

  async function change(person, wanted) {
    const told = await ask("PUT", "/api/people", { name: person.id, ...wanted });
    if (!told) return paint();
    heard(told);
    if (wanted.active === undefined) saved.say();
    else toast(wanted.active ? t("{} can enter again", shownName(person)) : t("{} has no access", shownName(person)));
    if (document.activeElement === document.body) list.querySelector(`[data-keep="person:${CSS.escape(person.id)}"]`)?.focus({ preventScroll: true });
  }

  async function remove(person) {
    const told = await ask("DELETE", "/api/people", { name: person.id });
    if (!told) return paint();
    heard(told);
    toast(t("{} was deleted", shownName(person)));
  }

  async function load() {
    const company = api("GET", "/api/company").then(({ kind }) => Boolean(kind) && kind !== "none", () => false);
    const told = await api("GET", "/api/people").then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
    if (told.problem) return replace(body, broken(told.problem, load));
    heard(told.value);
    add.hidden = await company;
  }

  load();
}
