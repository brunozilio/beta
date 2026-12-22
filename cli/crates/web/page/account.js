import { drawing, el, field, logo } from "./dom.js";
import { watchFocus } from "./focus.js";
import { settle, speaking, wanted } from "./language.js";
import { added, device, missing, removed } from "./passkey.js";

const root = document.getElementById("app");

const asked = () => fetch(`/api/me?language=${encodeURIComponent(wanted())}`);

async function begin(said = "") {
  const [me, account] = await Promise.all([asked(), fetch("/api/account")]);
  if (account.status === 401) return location.replace("/");
  const { passkeys } = await account.json();
  let told = await me.json();
  if (await settle(told)) told = await (await asked()).json();
  const brand = told.brand.charAt(0).toUpperCase() + told.brand.slice(1);
  document.documentElement.lang = told.language;
  document.title = `${told.words.youraccount} · ${brand}`;
  listing({ ...told, brand, passkeys }, said);
}

function screen(me, title, ...children) {
  const who = el("p", { class: "who" }, el("span", { class: "initial", "aria-hidden": true }, me.name.charAt(0).toUpperCase()), el("span", { class: "named" }, me.name));
  root.replaceChildren(el("div", { class: "enter" }, logo(), el("h1", {}, title), who, ...children), speaking(me, () => begin()));
}

function day(me, moment) {
  return new Date(moment).toLocaleDateString(me.language, { day: "numeric", month: "short", year: "numeric" });
}

function row(me, passkey) {
  const { words } = me;
  const when = passkey.used ? words.passkeyused.replace("{}", day(me, passkey.used)) : words.passkeyadded.replace("{}", day(me, passkey.added));
  const remove = el("button", { class: "link", type: "button", "aria-label": `${words.remove} ${passkey.name}`, onclick: () => removing(me, passkey) }, words.remove);
  return el("li", {}, drawing("passkey"), el("span", { class: "named" }, passkey.name, el("small", {}, when)), remove);
}

function listing(me, said) {
  const { words, passkeys } = me;
  const why = passkeys === null ? words.passkeycompany : missing(me);
  const held = passkeys ?? [];
  const list = held.length ? el("ul", { class: "held" }, held.map((each) => row(me, each))) : null;
  const back = el("a", { class: "plain", href: "/" }, words.back);
  const add = el("button", { class: "main", type: "button", onclick: () => adding(me) }, words.passkeyadd);
  screen(
    me,
    words.youraccount,
    el("h2", {}, "Passkeys"),
    list,
    el("p", { class: "said", role: "status" }, said),
    why ? el("p", { class: "about" }, why) : null,
    el("div", { class: "choice" }, back, why ? null : add),
  );
}

function confirming(me, { title, fields, label, work, done }) {
  const { words } = me;
  const problem = el("p", { class: "reason", id: "reason", role: "alert" });
  const [password, secret] = field("password", words.password, words.passwordhint, { type: "password", autocomplete: "current-password" });
  const go = el("button", { class: "main" }, label);
  const back = el("button", { class: "plain", type: "button", onclick: () => listing(me, "") }, words.back);
  const onsubmit = async (event) => {
    event.preventDefault();
    problem.textContent = "";
    go.disabled = true;
    const why = await work(password.value);
    go.disabled = false;
    if (!why) return begin(done);
    problem.textContent = why;
    password.select();
  };
  const kept = el("input", { class: "kept", name: "name", autocomplete: "username", value: me.name, readonly: true, tabindex: "-1", "aria-hidden": "true" });
  screen(me, title, el("form", { onsubmit }, fields, kept, secret, problem, el("div", { class: "choice" }, back, go)));
  password.focus();
}

function adding(me) {
  const { words } = me;
  const [name, named] = field("label", words.passkeyname, words.passkeyname, { value: device(), maxlength: 64, autocomplete: "off" });
  const work = (password) => added(me, password, name.value);
  confirming(me, { title: words.passkeyadd, fields: named, label: words.enter, work, done: words.passkeydone });
}

function removing(me, passkey) {
  const { words } = me;
  const work = (password) => removed(me, password, passkey.id);
  confirming(me, { title: words.passkeyremove.replace("{}", passkey.name), fields: [], label: words.remove, work, done: words.passkeygone });
}

watchFocus();
begin();
