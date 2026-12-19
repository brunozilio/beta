import { drawing, el, mark } from "./dom.js";

const LANGUAGES = { en: "English", pt: "Português", es: "Español", fr: "Français", de: "Deutsch", it: "Italiano" };
const KEPT = "language";
const root = document.getElementById("app");
const post = (path, body = {}) => fetch(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });

let tries = 0;

async function begin() {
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
  document.getElementById("icon").href = mark(brand);
  if (me.name === null) entering({ ...me, brand });
  else if (me.board) location.replace("/");
  else opening({ ...me, brand });
}

const logo = (brand) => el("img", { class: "logo", src: mark(brand), alt: "", width: 40, height: 40 });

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
        begin();
      },
    },
    Object.entries(LANGUAGES).map(([code, name]) => el("option", { value: code, selected: code === language }, name)),
  );
  return el("footer", {}, drawing("globe"), pick, drawing("down"));
}

function entering(me) {
  const { words, brand } = me;
  const problem = el("p", { class: "reason", id: "reason", role: "alert" });
  const typed = { autocapitalize: "none", spellcheck: "false" };
  const [name, named] = field("name", words.name, words.namehint, { autocomplete: "username", ...typed });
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
    const answer = await post("/api/enter", { name: name.value, password: password.value }).catch(() => null);
    enter.disabled = false;
    if (answer?.ok) begin();
    else refused(answer === null ? words.lost : answer.status === 429 ? words.busy : words.wrong);
  };
  root.replaceChildren(
    el(
      "div",
      { class: "enter" },
      logo(brand),
      el("h1", {}, words.headline, el("span", {}, words.account.replace("{}", brand))),
      el("form", { onsubmit }, named, secret, el("small", {}, words.forgot), problem, enter),
      others(me),
    ),
    speaking(me),
  );
  name.focus();
}

function opening({ words, name, brand }) {
  tries += 1;
  const said = el("p", { role: "status" }, tries > 8 ? words.missing : words.opening);
  const leave = async () => {
    await post("/api/leave");
    begin();
  };
  root.replaceChildren(el("div", { class: "enter waiting" }, logo(brand), said, el("button", { class: "link", onclick: leave }, `${words.leave} (${name})`)));
  setTimeout(() => said.isConnected && begin(), 2000);
}

begin();
