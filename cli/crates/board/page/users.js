import { avatar } from "./avatar.js";
import { h, icon, replace } from "./dom.js";
import { openMenu } from "./menu.js";
import { many, t } from "./words.js";

export const ROLES = ["admin", "operator", "approver", "viewer"];

export function roleName(role) {
  return { owner: t("Owner"), admin: t("Administrator"), operator: t("Operator"), approver: t("Approver"), viewer: t("Viewer") }[role] || t("From company groups");
}

export function leaders(people) {
  return people.filter((each) => each.from === "people" && each.role === "admin" && each.active);
}

function last(person, people) {
  const leading = leaders(people);
  return leading.length === 1 && leading[0].id === person.id;
}

export function whyRole(person, people) {
  if (person.from === "sso") return t("Roles of people who sign in with the company account come from its groups; change them there");
  if (person.from === "owner") return t("The owner's role cannot change");
  if (person.you) return t("You cannot change your own role");
  return last(person, people) ? t("The last administrator stays an administrator") : "";
}

export function whyAccess(person, people) {
  if (person.from === "sso") return t("Access of people who sign in with the company account is set by the company");
  if (person.from === "owner") return t("The owner always has access");
  if (person.you) return t("You cannot deactivate yourself");
  return person.active && last(person, people) ? t("The last administrator stays active") : "";
}

export function signsOf(person) {
  const ways = [];
  if (person.signs.includes("sso")) ways.push(t("Company account"));
  if (person.signs.includes("password")) ways.push(t("Password"));
  if (person.passkeys) ways.push(many("{} passkey", "{} passkeys", person.passkeys, person.passkeys));
  if (person.from === "owner") ways.push(t("This computer's key"));
  return ways.join(" · ");
}

export function shownName(person) {
  return person.shown || person.name;
}

export function subOf(person) {
  const ways = signsOf(person);
  return shownName(person) === person.name ? ways : [person.name, ways].filter(Boolean).join(" · ");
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
    body: h("p.us-note", {}, t("{} is signed out and cannot sign in. The role and the tasks are kept.", shownName(person))),
    foot: [h("button.btn.ghost", { type: "button", onclick: close }, t("Cancel")), go],
    close,
  });
  go.focus();
}

function invite({ ask, toast }, anchor, done) {
  let role = "viewer";
  const close = () => {
    back.remove();
    if (anchor.isConnected) anchor.focus({ preventScroll: true });
  };
  const name = h("input.input", { "aria-label": t("Name"), placeholder: t("Name or email"), maxlength: 64, spellcheck: "false", autocomplete: "off" });
  const chosen = h("button.select.us-pick", { type: "button", "aria-haspopup": "listbox", "aria-label": t("Role"), onclick: (event) => choose(event.currentTarget) }, roleName(role));
  const problem = h("p.set-problem", { role: "alert" });
  const go = h("button.btn.primary", { type: "submit" }, t("Invite"));
  const form = h("form.us-invite", { onsubmit: send }, name, chosen, problem);
  const back = dialog({ title: t("Invite a person"), mark: h("span.set-tile", {}, icon("person")), body: form, foot: [h("button.btn.ghost", { type: "button", onclick: close }, t("Cancel")), go], close });
  go.setAttribute("form", (form.id = "us-invite"));
  name.focus();

  function choose(at) {
    openMenu({ anchor: at, label: t("Role"), groups: [{ items: ROLES.map((each) => ({ label: roleName(each), on: each === role, run: () => replace(at, roleName((role = each))) })) }] });
  }

  async function send(event) {
    event.preventDefault();
    go.disabled = true;
    const made = await ask("POST", "/api/people", { name: name.value.trim(), role });
    go.disabled = false;
    if (!made) return name.focus();
    done();
    shown(made);
  }

  function shown(made) {
    const copy = h("button.btn", { type: "button", onclick: () => navigator.clipboard?.writeText(made.key).then(() => toast(t("Copied"))) }, icon("copy"), t("Copy"));
    replace(form, h("p.us-note", {}, t("{} signs in with this name and password, shown only now.", made.name)), h("div.us-key", {}, h("code", {}, made.key), copy));
    replace(back.querySelector(".dlg-foot"), h("button.btn.primary", { type: "button", onclick: close }, t("Done")));
    copy.focus();
  }
}

function userRow(person, people, change) {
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
        groups: [{ items: ROLES.map((each) => ({ label: roleName(each), on: each === person.role, run: () => each !== person.role && change(person, { role: each }) })) }],
      }),
  });
  const named = h("span.set-two", {}, h("span.set-name", {}, shownName(person), person.you ? h("span.set-badge", {}, t("You")) : null), h("span.set-sub", {}, subOf(person)));
  return h(`li.set-item.us-row${person.active === false ? ".off" : ""}`, {}, h("div.set-line", {}, face(person), named, access, role));
}

export function mountUsers(body, { ask, toast }) {
  let people = [];
  const list = h("ul.set-list", {}, h("li.set-empty", {}, t("Loading…")));
  const count = h("span.set-count");
  const add = h("button.btn", { type: "button", onclick: (event) => invite({ ask, toast }, event.currentTarget, load) }, icon("plus"), t("Invite"));
  replace(body, h("section.set-section", {}, h("div.set-head", {}, h("h2", {}, t("Users")), count, h("span.grow"), add), list));

  function paint(told) {
    people = told.people;
    count.textContent = String(people.length);
    count.dataset.tip = t("{} active", people.filter((each) => each.active !== false).length);
    replace(list, people.map((each) => userRow(each, people, change)));
  }

  async function change(person, wanted) {
    const told = await ask("PUT", "/api/people", { name: person.id, ...wanted });
    if (!told) return;
    paint(told);
    if (wanted.role) toast(t("{} is now {}", shownName(person), roleName(wanted.role)));
    else toast(wanted.active ? t("{} reactivated", shownName(person)) : t("{} deactivated", shownName(person)));
  }

  async function load() {
    const told = await ask("GET", "/api/people");
    if (told) paint(told);
  }

  load();
  return {
    destroy: () => {
      for (const back of opened) back.remove();
      opened.clear();
    },
  };
}
