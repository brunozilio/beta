import { drawing, el } from "./dom.js";

const LANGUAGES = { en: "English", pt: "Português", es: "Español", fr: "Français", de: "Deutsch", it: "Italiano" };
const KEPT = "language";
const root = document.getElementById("app");
const post = (path, body = {}) => fetch(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });

let tries = 0;

async function begin(typed = "") {
  const code = new URLSearchParams(location.hash.slice(1)).get("code");
  if (code) {
    history.replaceState(null, "", "/");
    await post("/api/enter", { key: code });
  }
  const language = localStorage.getItem(KEPT) || navigator.language || "";
  const me = await (await fetch(`/api/me?language=${encodeURIComponent(language)}`)).json();
  const brand = me.brand.charAt(0).toUpperCase() + me.brand.slice(1);
  document.documentElement.lang = me.language;
  document.title = brand;
  if (me.name === null) entering({ ...me, brand }, typed);
  else if (me.board) location.replace("/");
  else opening(me);
}

const logo = () => el("img", { class: "logo", src: "/own/logo.png", alt: "", width: 56, height: 56 });

function field(id, label, hint, given) {
  const input = el("input", { id, name: id, placeholder: hint, required: true, "aria-describedby": "reason", ...given });
  return [input, el("div", { class: "field" }, el("label", { for: id }, label), input)];
}

function others({ words, sso }) {
  const said = el("p", { class: "said", role: "status" });
  const tell = (text) => () => {
    said.textContent = text;
  };
  const tile = (name, icon, given) => el(given.href ? "a" : "button", { class: "tile", type: given.href ? null : "button", ...given }, drawing(icon), name);
  return [
    el("p", { class: "or" }, el("span", {}, words.or)),
    el(
      "div",
      { class: "tiles" },
      tile("Passkey", "passkey", { onclick: tell(words.nopasskey) }),
      tile("SSO", "company", sso ? { href: "/api/sso", title: words.sso } : { onclick: tell(words.nosso) }),
    ),
    said,
  ];
}

function speaking({ words, language }) {
  const pick = el(
    "select",
    {
      "aria-label": words.language,
      onchange: () => {
        localStorage.setItem(KEPT, pick.value);
        begin(document.querySelector("[name=name]")?.value);
      },
    },
    Object.entries(LANGUAGES).map(([code, name]) => el("option", { value: code, selected: code === language }, name)),
  );
  return el("footer", {}, drawing("globe"), pick, drawing("down"));
}

function screen(me, ...children) {
  const { words, brand } = me;
  root.replaceChildren(
    el("div", { class: "enter" }, logo(), el("h1", {}, words.headline, el("span", {}, words.account.replace("{}", brand))), ...children),
    speaking(me),
  );
}

function entering(me, typed = "") {
  const { words } = me;
  const [name, named] = field("name", words.name, words.namehint, { autocomplete: "username", autocapitalize: "none", spellcheck: "false", value: typed });
  const onsubmit = (event) => {
    event.preventDefault();
    const given = name.value.trim();
    if (given) proving(me, given);
  };
  screen(me, el("form", { onsubmit }, named, el("button", { class: "main" }, words.enter)), others(me));
  name.focus();
}

function proving(me, name) {
  const { words } = me;
  const problem = el("p", { class: "reason", id: "reason", role: "alert" });
  const who = el("input", { class: "known", name: "name", autocomplete: "username", value: name, readonly: true, tabindex: "-1", "aria-label": words.name });
  const other = el("button", { class: "link", type: "button", onclick: () => entering(me, name) }, words.other);
  const [password, secret] = field("password", words.password, words.passwordhint, { type: "password", autocomplete: "current-password" });
  const enter = el("button", { class: "main" }, words.enter);
  const refused = (text) => {
    problem.textContent = text;
    password.select();
  };
  const onsubmit = async (event) => {
    event.preventDefault();
    problem.textContent = "";
    enter.disabled = true;
    const answer = await post("/api/enter", { name, password: password.value }).catch(() => null);
    enter.disabled = false;
    if (answer?.ok) begin();
    else refused(answer === null ? words.lost : answer.status === 429 ? words.busy : words.wrong);
  };
  screen(me, el("form", { onsubmit }, el("div", { class: "who" }, who, other), secret, el("small", {}, words.forgot), problem, enter));
  password.focus();
}

function opening({ words, name }) {
  tries += 1;
  const said = el("p", { role: "status" }, tries > 8 ? words.missing : words.opening);
  const leave = async () => {
    await post("/api/leave");
    begin();
  };
  root.replaceChildren(el("div", { class: "enter waiting" }, logo(), said, el("button", { class: "link", onclick: leave }, `${words.leave} (${name})`)));
  setTimeout(() => said.isConnected && begin(), 2000);
}

begin();
