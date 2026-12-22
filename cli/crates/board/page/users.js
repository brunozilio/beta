import { avatar } from "./avatar.js";
import { h, icon, replace } from "./dom.js";
import { inviteLine, passwordRow, unseen } from "./invite.js";
import { openMenu } from "./menu.js";
import { roleItems, roleName } from "./people.js";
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

function face(person) {
  return avatar({ id: person.id, name: shownName(person), photo: person.photo || "" }, { tag: "span.us-face" });
}

function picker({ label, shown, why, open }) {
  return h(
    "button.select.us-pick",
    { type: "button", "aria-haspopup": "listbox", "aria-label": label, "aria-disabled": why ? "true" : null, "data-tip": why || null, "data-side": "top", onclick: (event) => !why && open(event.currentTarget) },
    shown,
  );
}

function stateOf(active) {
  return h("span.us-state", {}, h(`i.us-dot${active ? ".on" : ""}`), active ? t("Active") : t("Deactivated"));
}

const ENTER = 240;
const opened = new Set();

function dialog({ title, mark, body, foot, close }) {
  const box = h("div.dlg.us-dlg", { role: "dialog", "aria-modal": "true", "aria-label": title, tabindex: "-1" });
  const back = h("div.dlg-back", { onpointerdown: (event) => event.target === back && close() }, box);
  replace(box, h("header.dlg-head", {}, mark, h("h2", {}, title)), body, h("footer.dlg-foot", {}, foot));
  box.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    close();
  });
  document.body.append(back);
  for (const each of opened) if (!each.isConnected) opened.delete(each);
  opened.add(back);
  return back;
}

function confirmOff(person, anchor, sure) {
  const close = () => {
    back.remove();
    if (anchor.isConnected) anchor.focus({ preventScroll: true });
  };
  const go = h("button.btn.sure", { type: "button", onclick: () => close() || sure() }, t("Deactivate"));
  const back = dialog({
    title: t("Deactivate {}'s access?", shownName(person)),
    mark: face(person),
    foot: [h("button.btn.ghost", { type: "button", onclick: close }, t("Cancel")), go],
    close,
  });
  go.focus();
}

function userRow(person, people, change, below) {
  const access = picker({
    label: t("Access of {}", shownName(person)),
    shown: person.active === null ? t("Company sign-in") : stateOf(person.active),
    why: whyAccess(person, people),
    open: (at) =>
      openMenu({
        anchor: at,
        label: t("Access of {}", shownName(person)),
        side: "bottom",
        groups: [
          {
            items: [true, false].map((on) => ({
              label: on ? t("Active") : t("Deactivated"),
              on: person.active === on,
              run: () => on !== person.active && (on ? change(person, { active: true }) : confirmOff(person, at, () => change(person, { active: false }))),
            })),
          },
        ],
      }),
  });
  const role = picker({
    label: t("Role of {}", shownName(person)),
    shown: roleName(person.role),
    why: whyRole(person, people),
    open: (at) =>
      openMenu({
        anchor: at,
        label: t("Role of {}", shownName(person)),
        side: "bottom",
        groups: [{ items: roleItems(person.role, (role) => change(person, { role })) }],
      }),
  });
  const named = h("span.set-two", {}, h("span.set-name", {}, shownName(person), person.you ? h("span.set-badge", {}, t("You")) : null));
  return h(`li.set-item.us-row${person.active === false ? ".off" : ""}`, {}, h("div.set-line", {}, face(person), named, access, role), below);
}

export function mountUsers(body, { ask, call, toast }) {
  let people = [];
  let line = null;
  let rows = [h("li.set-empty", {}, t("Loading…"))];
  const invited = unseen();
  const came = new Map();
  const list = h("ul.set-list", {}, rows);
  const count = h("span.set-count");
  const add = h("button.btn", { type: "button", onclick: () => (line ? close() : open()) });
  replace(body, h("section.set-section", {}, h("div.set-head", {}, h("h2", {}, t("Users")), count, h("span.grow"), add), list));
  relabel();

  function relabel() {
    replace(add, line ? t("Close") : [icon("plus"), t("Invite")]);
  }

  function open() {
    line = inviteLine({ call, toast, accepted, closed: close });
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
    people = [...people.filter((each) => each.id !== name), { id: name, name, from: "people", role, active: true }];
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

  function paint() {
    count.textContent = String(people.length);
    count.dataset.tip = t("{} active", people.filter((each) => each.active !== false).length);
    const hidden = () => (line || add).focus({ preventScroll: true });
    for (const row of rows) row.remove();
    rows = [...people].sort((one, other) => rank(one) - rank(other)).map((each) => entering(each, userRow(each, people, change, passwordRow(each.id, { toast, hidden }))));
    list.append(...rows);
  }

  function heard(told) {
    people = told.people;
    paint();
  }

  async function change(person, wanted) {
    const told = await ask("PUT", "/api/people", { name: person.id, ...wanted });
    if (!told) return;
    heard(told);
    if (wanted.role) toast(t("{} is now {}", shownName(person), roleName(wanted.role)));
    else toast(wanted.active ? t("{} reactivated", shownName(person)) : t("{} deactivated", shownName(person)));
  }

  async function load() {
    const told = await ask("GET", "/api/people");
    if (told) heard(told);
  }

  load();
  return {
    destroy: () => {
      for (const back of opened) back.remove();
      opened.clear();
    },
  };
}
