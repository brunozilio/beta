import { h, icon, replace } from "./dom.js";
import { openMenu } from "./menu.js";
import { roleItems, roleName } from "./people.js";
import { t } from "./words.js";

const passwords = new Map();

export function namesOf(text) {
  return [...new Set(text.split(",").map((each) => each.trim()).filter(Boolean))];
}

export function reasonsOf(refused) {
  const said = new Map();
  for (const { name, why } of refused) said.set(why, [...(said.get(why) || []), name]);
  return [...said].map(([why, names]) => (why.startsWith(`${names[0]} `) ? why : `${names.join(", ")}: ${why}`));
}

export const unseen = () => [...passwords.keys()].reverse();

export function passwordRow(name, { toast, hidden }) {
  if (!passwords.has(name)) return null;
  const code = h("code", {}, passwords.get(name));
  const select = () => window.getSelection()?.selectAllChildren(code);
  const copy = () => (navigator.clipboard ? navigator.clipboard.writeText(passwords.get(name)).then(() => toast(t("Copied")), select) : select());
  const hide = () => {
    passwords.delete(name);
    row.remove();
    hidden();
  };
  const row = h(
    "div.us-password",
    { role: "group", "aria-label": t("Password of {}, shown only now", name) },
    h("span.us-once", {}, t("Password, shown only now")),
    code,
    h("button.icon-btn", { type: "button", "aria-label": t("Copy the password of {}", name), "data-tip": t("Copy"), onclick: copy }, icon("copy")),
    h("button.icon-btn", { type: "button", "aria-label": t("Hide the password of {}", name), "data-tip": t("Hide"), onclick: hide }, icon("x")),
  );
  return row;
}

export function inviteLine({ call, toast, accepted, closed }) {
  const waiting = [];
  let role = "viewer";
  const problem = h("p.set-problem", { id: "us-refused", role: "alert" });
  const told = h("p.us-told", { role: "status" });
  const label = t("Username or email, separate with commas");
  const field = h("input.us-names", { "aria-label": label, "aria-describedby": "us-refused", placeholder: label, enterkeyhint: "send", autocapitalize: "none", autocomplete: "off", spellcheck: "false" });
  const pick = h("button.select.us-pick", { type: "button", "aria-haspopup": "listbox", onclick: choose });
  const form = h("form.set-line", { onsubmit: submit }, icon("person"), field, pick, h("button.btn.primary", { type: "submit" }, t("Invite")));
  const line = h("li.set-item.us-inviting", { onkeydown: key }, form, problem, told);
  chosen(role);

  function chosen(next) {
    role = next;
    replace(pick, roleName(role));
    pick.setAttribute("aria-label", `${t("Role")}: ${roleName(role)}`);
  }

  function choose() {
    openMenu({ anchor: pick, label: t("Role"), groups: [{ items: roleItems(role, chosen) }] });
  }

  function key(event) {
    const composing = event.isComposing || event.keyCode === 229;
    if (event.key === "Enter" && composing) event.preventDefault();
    if (event.key !== "Escape" || composing) return;
    event.preventDefault();
    closed();
  }

  function submit(event) {
    event.preventDefault();
    const names = namesOf(field.value).filter((name) => !waiting.some((each) => each.name === name));
    field.value = "";
    field.focus({ preventScroll: true });
    const idle = !waiting.length;
    waiting.push(...names.map((name) => ({ name, role })));
    if (idle && names.length) send();
  }

  async function send() {
    const refused = [];
    const made = [];
    refuse([]);
    for (const each of waiting) {
      try {
        const { name, key: password } = await call("POST", "/api/people", each);
        passwords.set(name, password);
        made.push(name);
        accepted(name, each.role);
      } catch (error) {
        refused.push({ name: each.name, why: error.message || String(error) });
      }
    }
    waiting.length = 0;
    told.textContent = made.length ? t("Password of {}, shown only now", made.join(", ")) : "";
    if (refused.length) refuse(refused);
  }

  function refuse(refused) {
    const reasons = reasonsOf(refused);
    if (reasons.length && !line.isConnected) return toast(reasons.join("\n"), true);
    replace(problem, reasons.map((each) => h("span", {}, each)));
    if (!reasons.length) return field.removeAttribute("aria-invalid");
    field.setAttribute("aria-invalid", "true");
    field.value = [...refused.map((each) => each.name), field.value.trim()].filter(Boolean).join(", ");
  }

  return { line, focus: () => field.focus({ preventScroll: true }) };
}
