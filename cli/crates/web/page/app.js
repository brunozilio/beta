import { drawing, el, field, logo, post } from "./dom.js";
import { watchFocus } from "./focus.js";
import { endedNote } from "./kept.js";
import { settle, speaking, wanted } from "./language.js";
import { recognized } from "./passkey.js";
import { enterBoard, keepPlace } from "./place.js";
import { asksAccess, permitting } from "./authorize.js";
import { NEXT, approving, asked, remember } from "./connect.js";

const root = document.getElementById("app");

let tries = 0;

const told = async () => (await fetch(`/api/me?language=${encodeURIComponent(wanted())}`)).json();

async function begin(step = entering) {
  const code = new URLSearchParams(location.hash.slice(1)).get("code");
  if (code) {
    history.replaceState(null, "", location.pathname + location.search);
    await post("/api/enter", { code });
  }
  let me = await told();
  if (me.name !== null && (await settle(me))) me = await told();
  const brand = me.brand.charAt(0).toUpperCase() + me.brand.slice(1);
  document.documentElement.lang = me.language;
  document.title = brand;
  remember();
  if (me.name === null) step({ ...me, brand });
  else if (asksAccess(location.pathname)) {
    sessionStorage.removeItem(NEXT);
    permitting({ ...me, brand }, () => begin());
  } else if (asked()) approving({ ...me, brand }, () => begin());
  else if (me.board) enterBoard();
  else opening(me);
}

function others(me) {
  const { words, sso } = me;
  const said = el("p", { class: "said", role: "status" });
  const tell = (text) => () => {
    said.textContent = text;
  };
  const passkey = async () => {
    said.textContent = "";
    const why = await recognized(me);
    if (why === null) begin();
    else said.textContent = why;
  };
  const tile = (name, icon, given) => el(given.href ? "a" : "button", { class: "tile", type: given.href ? null : "button", ...given }, drawing(icon), name);
  return [
    el("p", { class: "or" }, el("span", {}, words.or)),
    el(
      "div",
      { class: "tiles" },
      tile("Passkey", "passkey", { onclick: passkey }),
      tile("SSO", "company", sso ? { href: "/api/sso", title: words.sso, onclick: () => keepPlace() } : { onclick: tell(words.nosso) }),
    ),
    said,
  ];
}

function screen(me, again, ...children) {
  const { words, brand } = me;
  const ended = endedNote(words);
  root.replaceChildren(
    el("div", { class: "enter" }, logo(), el("h1", {}, words.headline, el("span", {}, words.account.replace("{}", brand))), ended ? el("p", { class: "ended", role: "status" }, ended) : null, ...children),
    speaking(me, () => begin(again)),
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
  screen(me, (next) => entering(next, name.value), el("form", { onsubmit }, named, el("button", { class: "main" }, words.enter)), others(me));
  name.focus();
}

function proving(me, name) {
  const { words } = me;
  const problem = el("p", { class: "reason", id: "reason", role: "alert" });
  const who = el("p", { class: "who" }, el("span", { class: "initial", "aria-hidden": true }, name.charAt(0).toUpperCase()), el("span", { class: "named" }, name));
  const kept = el("input", { class: "kept", name: "name", autocomplete: "username", value: name, readonly: true, tabindex: "-1", "aria-hidden": "true" });
  const back = el("button", { class: "plain", type: "button", onclick: () => entering(me, name) }, words.back);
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
  screen(me, (next) => proving(next, name), el("form", { onsubmit }, who, kept, secret, problem, el("div", { class: "choice" }, back, enter)));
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

watchFocus();
begin();
