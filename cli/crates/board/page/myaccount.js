import { LANGUAGES, KEPT, translated } from "/own/language.js";
import { h, icon, replace } from "./dom.js";
import { state, toggleTheme } from "./app.js";
import { openMenu } from "./menu.js";
import { face, signsOf } from "./users.js";
import { language, t } from "./words.js";

function day(moment) {
  return new Intl.DateTimeFormat(language(), { dateStyle: "medium" }).format(new Date(moment));
}

function passkeyRow(passkey) {
  const when = passkey.used ? t("Added {} · Last used {}", day(passkey.added), day(passkey.used)) : t("Added {} · Never used", day(passkey.added));
  return h("li.set-item", {}, h("div.set-line", {}, h("span.set-tile", {}, icon("person")), h("span.set-two", {}, h("span.set-name", {}, passkey.name), h("span.set-sub", {}, when))));
}

function themes() {
  const all = [
    { id: "light", name: t("Light"), icon: "sun" },
    { id: "dark", name: t("Dark"), icon: "moon" },
  ];
  const pick = (each) => each.id !== state.theme && toggleTheme();
  const step = (event) => {
    if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key)) return;
    event.preventDefault();
    toggleTheme();
    event.currentTarget.querySelector(`[data-look="${state.theme}"]`)?.focus();
  };
  return h(
    "div.us-seg",
    { role: "radiogroup", "aria-label": t("Theme"), onkeydown: step },
    all.map((each) => {
      const on = each.id === state.theme;
      return h(`button.us-seg-item${on ? ".on" : ""}`, { type: "button", role: "radio", "aria-checked": String(on), tabindex: on ? "0" : "-1", "data-look": each.id, onclick: () => pick(each) }, icon(each.icon), each.name);
    }),
  );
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

export function mountAccount(body, ask) {
  const passkeys = h("div.us-passkeys", {}, h("p.set-empty", {}, t("Loading…")));
  const ways = h("span.set-sub");
  const chosen = h("button.select.us-pick", { type: "button", "aria-haspopup": "listbox", "aria-label": t("Language"), onclick: (event) => languages(event.currentTarget) }, LANGUAGES[language()] || language());
  replace(
    body,
    h(
      "section.set-section",
      {},
      h("div.set-head", {}, h("h2", {}, t("My account"))),
      h("div.us-me", {}, face(state.person, state.person, true), h("span.set-two", {}, h("span.set-name", {}, state.person), ways)),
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
