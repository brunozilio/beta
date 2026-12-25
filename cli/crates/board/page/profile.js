import { keep, LANGUAGES, translated } from "/own/language.js";
import { learnMe, respoken, setTheme, state, THEMES } from "./app.js";
import { avatar, keepPicture, pictureOf, squarePhoto } from "./avatar.js";
import { h, replace } from "./dom.js";
import { glyph } from "./glyphs.js";
import { openMenu } from "./menu.js";
import { passwordField } from "./password.js";
import { dataOf } from "./pictures.js";
import { rulesField } from "./rules.js";
import { broken, kept, pageHead, radios, savedMark } from "./setkit.js";
import { language, t } from "./words.js";

const LOOKS = { light: () => t("Light"), dark: () => t("Dark"), system: () => t("System") };

function line(name, ...body) {
  return h("section.pro-line", { "aria-label": name }, h("h2", {}, name), h("div", {}, body));
}

function looks() {
  const holder = h("div");
  const paint = (focus) => {
    const options = THEMES.map((id) => ({ id, name: LOOKS[id]() }));
    const choose = (id) => (setTheme(id), paint(true));
    replace(holder, radios("div.pro-looks", { label: t("Theme"), options, on: state.theme, choose }, (each) => [h(`i.${each.id}`, { "aria-hidden": "true" }, h("u"), h("u"), h("u")), h("span", {}, each.name)]));
    if (focus) holder.querySelector(".on")?.focus();
  };
  paint();
  return holder;
}

export function mountProfile(box, ctx) {
  const saved = savedMark();
  const picker = h("input.us-file", { type: "file", accept: "image/png,image/jpeg,image/webp", tabindex: "-1", "aria-hidden": "true", onchange: take });
  const photo = h("div.pro-photo");
  const name = kept(t("Name"), { autocomplete: "name", most: 64, save: (text) => store("PUT", "/api/profile", { name: text === mine.given ? "" : text }) });
  const email = kept(t("Email"), { type: "email", autocomplete: "email", most: 254, save: (text) => store("PUT", "/api/profile/email", { email: text }) });
  const spoken = h("button.select.pro-language", { type: "button", "aria-haspopup": "listbox", "aria-expanded": "false", onclick: languages });
  const fields = h("div");
  let mine = null;
  let picture = "";
  let busy = false;

  function languages() {
    const items = Object.keys(LANGUAGES).map((each) => ({ label: LANGUAGES[each], lang: each, note: translated(each, language()), on: each === language(), run: () => speak(each) }));
    openMenu({ anchor: spoken, label: t("Language"), side: "bottom", groups: [{ items }] });
  }

  async function speak(code) {
    if (!(await ctx.ask("PUT", "/api/me/language", { language: code }))) return;
    keep(code);
    if (code === language()) return saved.say();
    await respoken();
  }

  async function store(method, path, sent) {
    const told = await ctx.ask(method, path, sent);
    if (!told) return false;
    learn(told);
    saved.say();
    return true;
  }

  function learn(told) {
    mine = told;
    name.input.placeholder = told.given;
    name.learn(told.display || told.given);
    email.learn(told.email || "");
    secret.hidden = !told.password;
    const known = state.people.find((each) => each.id === told.id);
    if (known) Object.assign(known, { name: told.name, photo: told.photo });
    learnMe(told);
    paint();
  }

  function paint() {
    const face = avatar({ id: mine.id, name: mine.name, photo: mine.photo }, { tag: "span.us-face.huge" });
    const choose = () => picker.click();
    replace(
      photo,
      h("button.pro-face", { type: "button", disabled: busy, "aria-label": t("Change photo"), onclick: choose }, face, h("span", {}, glyph("pencil", 20))),
      h("button.btn", { type: "button", disabled: busy, onclick: choose }, mine.photo ? t("Change") : t("Add photo")),
      mine.photo ? h("button.btn.ghost", { type: "button", disabled: busy, onclick: () => portray("", "DELETE") }, t("Remove")) : null,
      picker,
    );
  }

  async function portray(made, method) {
    busy = true;
    paint();
    const told = await ctx.ask(method, "/api/profile/photo", made ? { photo: dataOf(made) } : undefined);
    busy = false;
    if (!told) return paint();
    if (made) keepPicture(told.id, told.photo, made);
    picture = made;
    learn(told);
    saved.say();
    photo.querySelector(".btn")?.focus({ preventScroll: true });
  }

  async function take() {
    const file = picker.files?.[0];
    picker.value = "";
    if (!file) return;
    const made = await squarePhoto(file).catch(() => "");
    if (!made) return ctx.toast(t("That image cannot be read; choose another"), true);
    if (made !== picture) portray(made, "PUT");
  }

  async function load() {
    const told = await ctx.api("GET", "/api/profile").catch(() => null);
    if (!told) return replace(fields, broken(t("Your profile did not load"), load));
    picture = told.photo ? await pictureOf(told.id, told.photo) : "";
    learn(told);
    replace(fields, line(t("Photo"), photo), line(t("Name"), name.input), line(t("Email"), email.input));
  }

  const secret = line(t("Password"), passwordField());
  secret.hidden = true;
  spoken.textContent = LANGUAGES[language()] || language();
  spoken.setAttribute("aria-label", `${t("Language")}: ${spoken.textContent}`);
  const rules = state.may.drive && !state.may.manage ? rulesField() : null;
  replace(box, h("div.pro", {}, pageHead(t("Profile"), ctx.back, saved.element), fields, line(t("Language"), spoken), line(t("Theme"), looks()), secret, rules));
  load();
  return {
    keep: () => "language",
    take: () => (saved.say(), spoken.focus({ preventScroll: true })),
  };
}
