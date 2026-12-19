import { el } from "./dom.js";

const root = document.getElementById("app");
let tries = 0;
const post = (path, body = {}) => fetch(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });

async function begin() {
  const code = new URLSearchParams(location.hash.slice(1)).get("code");
  if (code) {
    history.replaceState(null, "", "/");
    await post("/api/enter", { key: code });
  }
  const me = await (await fetch("/api/me")).json();
  document.documentElement.lang = me.language;
  document.title = me.brand;
  if (me.name === null) entering(me);
  else if (me.board) location.replace("/");
  else opening(me);
}

function entering({ words, brand, sso }) {
  const problem = el("p", { class: "reason", role: "alert" });
  const name = el("input", { id: "name", autocomplete: "username", autocapitalize: "none", spellcheck: "false", required: true });
  const password = el("input", { type: "password", id: "password", autocomplete: "current-password", required: true });
  const enter = el("button", { class: "main" }, words.enter);
  const form = el(
    "form",
    {
      class: "enter",
      onsubmit: async (event) => {
        event.preventDefault();
        problem.textContent = "";
        enter.disabled = true;
        const answer = await post("/api/enter", { name: name.value, password: password.value }).catch(() => null);
        enter.disabled = false;
        if (answer?.ok) begin();
        else problem.textContent = answer === null ? words.lost : answer.status === 429 ? words.busy : words.wrong;
      },
    },
    el("h1", {}, brand),
    el("label", { for: "name" }, words.name),
    name,
    el("label", { for: "password" }, words.password),
    password,
    problem,
    enter,
    sso ? el("a", { class: "button", href: "/api/sso" }, words.sso) : null,
  );
  root.replaceChildren(form);
  name.focus();
}

function opening({ words, name }) {
  tries += 1;
  const said = el("p", { role: "status" }, tries > 8 ? words.missing : words.opening);
  const leave = async () => {
    await post("/api/leave");
    begin();
  };
  root.replaceChildren(el("div", { class: "enter" }, said, el("button", { onclick: leave }, `${words.leave} (${name})`)));
  setTimeout(() => said.isConnected && begin(), 2000);
}

begin();
