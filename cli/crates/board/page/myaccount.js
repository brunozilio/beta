import { LANGUAGES, KEPT, translated } from "/own/language.js";
import { h, icon, replace } from "./dom.js";
import { THEMES, learnMe, respoken, setTheme, state, toast } from "./app.js";
import { avatar, keepPicture, pictureOf, profileChanges, squarePhoto } from "./avatar.js";
import { uploadMark } from "./logos.js";
import { openMenu } from "./menu.js";
import { passkeysField } from "./passkeys.js";
import { rulesField } from "./rules.js";
import { language, t } from "./words.js";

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

function field(name, ...children) {
  return h("label.us-field", {}, h("span.us-label", {}, name), ...children);
}

export function mountAccount(body, ask) {
  let saved = { id: "", given: state.person, display: "", photo: "", picture: "", email: "", language: language() };
  let draft = { ...saved };
  let busy = false;
  const keys = passkeysField(() => loadKeys());
  const picker = h("input.us-file", { type: "file", accept: "image/png,image/jpeg,image/webp", tabindex: "-1", "aria-hidden": "true", onchange: take });
  const photo = h("div.us-photo");
  const name = h("input.input", { "aria-label": t("Name"), maxlength: 64, autocomplete: "name", spellcheck: "false", oninput: (event) => ((draft.display = event.target.value), paint()) });
  const email = h("input.input", { type: "email", "aria-label": t("Email"), maxlength: 254, autocomplete: "email", spellcheck: "false", oninput: (event) => ((draft.email = event.target.value), paint()) });
  const spoken = h("button.select.us-pick", { type: "button", "aria-haspopup": "listbox", "aria-label": t("Language"), onclick: (event) => languages(event.currentTarget) });
  const save = h("button.btn.primary", { type: "submit", disabled: true }, t("Save"));
  const discard = h("button.btn.ghost", { type: "button", onclick: () => ((draft = { ...saved }), fill(), paint()) }, t("Discard"));
  replace(
    body,
    h(
      "form.set-section.us-account",
      { "aria-label": t("My account"), novalidate: true, onsubmit: send },
      h("div.set-head", {}, h("h2", {}, t("My account"))),
      photo,
      h("div.us-pair", {}, field(t("Name"), name), field(t("Email"), email)),
      h("div.us-pair", {}, h("div.us-field", {}, h("span.us-label", {}, t("Language")), spoken), h("div.us-field", {}, h("span.us-label", {}, t("Theme")), themes())),
      h("div.us-field", {}, h("span.us-label", {}, t("Passkeys")), keys.element),
      h("div.us-actions", {}, save, discard),
    ),
    state.may.drive && !state.may.manage ? rulesField() : "",
  );

  function languages(anchor) {
    openMenu({
      anchor,
      label: t("Language"),
      side: "bottom",
      groups: [{ items: Object.keys(LANGUAGES).map((each) => ({ label: LANGUAGES[each], lang: each, note: translated(each, language()), on: each === draft.language, run: () => ((draft.language = each), paint()) })) }],
    });
  }

  function dirty() {
    return profileChanges(saved, draft).length > 0 || draft.language !== saved.language;
  }

  function fill() {
    name.value = draft.display;
    email.value = draft.email;
  }

  function paint() {
    const shown = { id: saved.id, name: draft.display.trim() || saved.given, photo: "" };
    const face = draft.picture ? h("span.us-face.huge.has-photo", { "aria-hidden": "true" }, h("img", { src: draft.picture, alt: "" })) : avatar(shown, { tag: "span.us-face.huge" });
    const upload = h("button.btn", { type: "button", onclick: () => picker.click() }, uploadMark(), t("Upload photo"));
    const remove = draft.picture ? h("button.btn.ghost", { type: "button", onclick: () => ((draft.picture = ""), paint()) }, t("Remove")) : null;
    replace(photo, face, h("div.us-actions", {}, upload, remove), picker);
    name.placeholder = saved.given;
    spoken.textContent = LANGUAGES[draft.language] || draft.language;
    save.disabled = !dirty() || busy;
    discard.hidden = !dirty();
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
    if (!dirty() || busy) return;
    const speak = draft.language;
    busy = true;
    paint();
    let told = null;
    for (const [method, path, sent] of profileChanges(saved, draft)) {
      told = await ask(method, path, sent);
      if (!told) break;
    }
    busy = false;
    const failed = profileChanges(saved, draft).length > 0 && !told;
    if (failed) return paint();
    if (told) learn(told, draft.picture);
    if (speak !== saved.language) {
      localStorage.setItem(KEPT, speak);
      await respoken();
      return toast(t("Account saved"));
    }
    toast(t("Account saved"));
    paint();
  }

  function learn(told, picture) {
    keepPicture(told.id, told.photo, picture);
    saved = { id: told.id, given: told.given, display: told.display, photo: told.photo, picture: told.photo ? picture : "", email: told.email || "", language: saved.language };
    draft = { ...saved };
    fill();
    const mine = state.people.find((each) => each.id === told.id);
    if (mine) Object.assign(mine, { name: told.name, photo: told.photo });
    learnMe(told);
  }

  async function loadKeys() {
    const asked = `/api/me?language=${encodeURIComponent(language())}`;
    const [account, me, people] = await Promise.all([ask("GET", "/api/account"), fetch(asked).then((answer) => answer.json()).catch(() => null), state.may.manage ? ask("GET", "/api/people") : null]);
    if (!account || !me) return;
    if (people?.people.find((each) => each.you)?.from === "owner") return keys.note(t("The owner keeps no passkeys"));
    if (account.passkeys === null) return keys.note(t("The company account keeps no passkeys"));
    keys.show(account, me);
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
  loadKeys();
  return {};
}
