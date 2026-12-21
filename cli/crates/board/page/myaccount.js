import { LANGUAGES, KEPT, translated } from "/own/language.js";
import { h, icon, replace } from "./dom.js";
import { THEMES, learnMe, setTheme, state, toast } from "./app.js";
import { avatar, keepPicture, pictureOf, profileChanges, squarePhoto } from "./avatar.js";
import { openMenu } from "./menu.js";
import { signsOf } from "./users.js";
import { language, t } from "./words.js";

function day(moment) {
  return new Intl.DateTimeFormat(language(), { dateStyle: "medium" }).format(new Date(moment));
}

function passkeyRow(passkey) {
  const when = passkey.used ? t("Added {} · Last used {}", day(passkey.added), day(passkey.used)) : t("Added {} · Never used", day(passkey.added));
  return h("li.set-item", {}, h("div.set-line", {}, h("span.set-tile", {}, icon("person")), h("span.set-two", {}, h("span.set-name", {}, passkey.name), h("span.set-sub", {}, when))));
}

const LOOKS = { light: { name: () => t("Light"), icon: "sun" }, dark: { name: () => t("Dark"), icon: "moon" }, system: { name: () => t("System"), icon: "monitor" } };

function themes() {
  const step = (event) => {
    const by = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[event.key];
    if (!by) return;
    event.preventDefault();
    const next = THEMES[(THEMES.indexOf(state.theme) + by + THEMES.length) % THEMES.length];
    setTheme(next);
    paint();
    group.querySelector(`[data-look="${next}"]`)?.focus();
  };
  const group = h("div.us-seg", { role: "radiogroup", "aria-label": t("Theme"), onkeydown: step });
  function paint() {
    replace(
      group,
      THEMES.map((id) => {
        const on = id === state.theme;
        return h(`button.us-seg-item${on ? ".on" : ""}`, { type: "button", role: "radio", "aria-checked": String(on), tabindex: on ? "0" : "-1", "data-look": id, onclick: () => (setTheme(id), paint()) }, icon(LOOKS[id].icon), LOOKS[id].name());
      }),
    );
  }
  paint();
  return group;
}

function languages(at) {
  const code = language();
  openMenu({
    anchor: at,
    label: t("Language"),
    side: "bottom",
    groups: [
      {
        items: Object.keys(LANGUAGES).map((each) => ({
          label: LANGUAGES[each],
          lang: each,
          note: translated(each, code),
          on: each === code,
          run: () => {
            if (each === code) return;
            localStorage.setItem(KEPT, each);
            location.reload();
          },
        })),
      },
    ],
  });
}

function field(name, ...children) {
  return h("div.us-field", {}, h("span.us-label", {}, name), ...children);
}

function profile(ask) {
  let saved = { id: "", given: state.person, display: "", photo: "", picture: "" };
  let draft = { ...saved };
  let busy = false;
  const picker = h("input.us-file", { type: "file", accept: "image/png,image/jpeg,image/webp", tabindex: "-1", "aria-hidden": "true", onchange: take });
  const photo = h("div.us-photo");
  const name = h("input.input", { "aria-label": t("Name"), maxlength: 64, autocomplete: "name", spellcheck: "false", oninput: (event) => ((draft.display = event.target.value), paint()) });
  const save = h("button.btn.primary", { type: "submit", disabled: true }, t("Save"));
  const discard = h("button.btn.ghost", { type: "button", onclick: () => ((draft = { ...saved }), (name.value = draft.display), paint()) }, t("Discard"));
  const form = h("form.us-profile", { "aria-label": t("Profile"), onsubmit: send }, photo, field(t("Name"), name), h("div.us-actions", {}, save, discard));

  function paint() {
    const shown = { id: saved.id, name: draft.display.trim() || saved.given, photo: "" };
    const face = draft.picture ? h("span.us-face.huge.has-photo", { "aria-hidden": "true" }, h("img", { src: draft.picture, alt: "" })) : avatar(shown, { tag: "span.us-face.huge" });
    const upload = h("button.btn", { type: "button", onclick: () => picker.click() }, icon("up"), t("Upload photo"));
    const remove = draft.picture ? h("button.btn.ghost", { type: "button", onclick: () => ((draft.picture = ""), paint()) }, t("Remove")) : null;
    replace(photo, face, h("div.us-actions", {}, upload, remove), picker);
    name.placeholder = saved.given;
    const dirty = profileChanges(saved, draft).length > 0;
    save.disabled = !dirty || busy;
    discard.hidden = !dirty;
  }

  async function take() {
    const file = picker.files?.[0];
    picker.value = "";
    if (!file) return;
    const made = await squarePhoto(file).catch(() => "");
    if (!made) return toast(t("That image cannot be read; choose another"), true);
    draft.picture = made;
    paint();
  }

  async function send(event) {
    event.preventDefault();
    const changes = profileChanges(saved, draft);
    if (!changes.length || busy) return;
    busy = true;
    paint();
    let told = null;
    for (const [method, path, body] of changes) {
      told = await ask(method, path, body);
      if (!told) break;
    }
    busy = false;
    if (told) {
      learn(told, draft.picture);
      toast(t("Account saved"));
    }
    paint();
  }

  function learn(told, picture) {
    keepPicture(told.id, told.photo, picture);
    saved = { id: told.id, given: told.given, display: told.display, photo: told.photo, picture: told.photo ? picture : "" };
    draft = { ...saved };
    name.value = saved.display;
    const mine = state.people.find((each) => each.id === told.id);
    if (mine) Object.assign(mine, { name: told.name, photo: told.photo });
    learnMe(told);
  }

  async function load() {
    const told = await ask("GET", "/api/profile");
    if (!told) return;
    const picture = told.photo ? await pictureOf(told.id, told.photo) : "";
    learn(told, picture);
    paint();
  }

  paint();
  load();
  return form;
}

export function mountAccount(body, ask) {
  const passkeys = h("div.us-passkeys", {}, h("p.set-empty", {}, t("Loading…")));
  const ways = h("span.set-sub");
  const chosen = h("button.select.us-pick", { type: "button", "aria-haspopup": "listbox", "aria-label": t("Language"), onclick: (event) => languages(event.currentTarget) }, LANGUAGES[language()] || language());
  replace(
    body,
    h(
      "section.set-section.us-account",
      {},
      h("div.set-head", {}, h("h2", {}, t("My account")), h("span.grow"), ways),
      profile(ask),
      h("div.us-pair", {}, field(t("Language"), chosen), field(t("Theme"), themes())),
      field(t("Passkeys"), passkeys),
    ),
  );

  function paint(account, me) {
    const manage = h("a.btn.us-manage", { href: "/own/account" }, icon("plus"), t("Add or remove passkeys"));
    if (me?.from === "owner") {
      ways.textContent = signsOf(me);
      return replace(passkeys, h("p.set-empty", {}, t("The owner enters with this computer's key and keeps no passkeys")));
    }
    if (account.passkeys === null) {
      ways.textContent = t("Company account");
      return replace(passkeys, h("p.set-empty", {}, t("You sign in with the company account, which keeps no passkeys here")));
    }
    ways.textContent = signsOf({ signs: ["password"], passkeys: account.passkeys.length });
    const held = account.passkeys.length ? h("ul.set-list", {}, account.passkeys.map(passkeyRow)) : h("p.set-empty", {}, t("No passkeys"));
    replace(passkeys, held, manage);
  }

  async function load() {
    const [account, people] = await Promise.all([ask("GET", "/api/account"), state.may.manage ? ask("GET", "/api/people") : null]);
    if (account) paint(account, people?.people.find((each) => each.you));
  }

  load();
  return {};
}
