import { drawing, el } from "./dom.js";

const KEPT = "language";
const PICKED = "language-picked";

export const LANGUAGES = { de: "Deutsch", en: "English", es: "Español", fr: "Français", it: "Italiano", pt: "Português" };

function chosen() {
  const kept = localStorage.getItem(KEPT);
  return Object.hasOwn(LANGUAGES, kept ?? "") ? kept : "";
}

export const wanted = () => chosen() || navigator.language || "";

export const keep = (code) => localStorage.setItem(KEPT, code);

export function choose(code) {
  keep(code);
  sessionStorage.setItem(PICKED, "1");
}

async function save(language) {
  const answer = await fetch("/api/me/language", { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ language }) }).catch(() => null);
  return Boolean(answer?.ok);
}

export async function settle({ language, saved }) {
  const code = chosen();
  if (!code || (saved && !sessionStorage.getItem(PICKED)) || !(await save(code))) return false;
  sessionStorage.removeItem(PICKED);
  return code !== language;
}

export function translated(code, language) {
  const name = new Intl.DisplayNames([language], { type: "language" }).of(code) ?? "";
  const named = name.charAt(0).toLocaleUpperCase(language) + name.slice(1);
  return named === LANGUAGES[code] ? "" : named;
}

function option(code, language) {
  const said = translated(code, language);
  const names = [el("span", { lang: code }, LANGUAGES[code]), ...(said ? [el("small", {}, said)] : [])];
  return el("li", { role: "option", id: `language-${code}`, "data-code": code, "aria-selected": String(code === language) }, names);
}

function listed(language, { pick, close }) {
  const options = Object.keys(LANGUAGES).map((code) => option(code, language));
  const list = el("ul", { role: "listbox", id: "languages", tabindex: "-1", "aria-labelledby": "speaking" }, options);
  let at = -1;
  const go = (to, shown = true) => {
    options[at]?.classList.remove("at");
    at = Math.max(0, Math.min(options.length - 1, to));
    options[at].classList.add("at");
    list.setAttribute("aria-activedescendant", options[at].id);
    if (shown) options[at].scrollIntoView({ block: "nearest" });
  };
  const keys = {
    ArrowDown: () => go(at + 1),
    ArrowUp: () => go(at - 1),
    Home: () => go(0),
    End: () => go(options.length - 1),
    Enter: () => pick(options[at].dataset.code),
    " ": () => pick(options[at].dataset.code),
    Escape: () => close(true),
  };
  list.addEventListener("keydown", (event) => {
    if (!keys[event.key]) return;
    event.preventDefault();
    keys[event.key]();
  });
  options.forEach((each, index) => {
    each.addEventListener("pointermove", () => index !== at && go(index, false));
    each.addEventListener("click", () => pick(each.dataset.code));
  });
  list.addEventListener("focusout", (event) => !event.relatedTarget?.closest?.("footer") && close(false));
  return { list, start: () => go(Object.keys(LANGUAGES).indexOf(language)) };
}

export function speaking({ words, language, name }, changed) {
  const button = el("button", { type: "button", id: "speaking", "aria-haspopup": "listbox", "aria-expanded": "false" }, drawing("globe"), `${words.language}: ${LANGUAGES[language]}`, drawing("down"));
  const footer = el("footer", {}, button);
  let list = null;
  const close = (back) => {
    const shown = list;
    list = null;
    shown?.remove();
    button.setAttribute("aria-expanded", "false");
    if (back) button.focus();
  };
  const pick = (code) => {
    choose(code);
    close(true);
    if (code !== language || name) changed();
  };
  button.addEventListener("click", () => {
    if (list) return close(true);
    const made = listed(language, { pick, close });
    list = made.list;
    footer.append(list);
    button.setAttribute("aria-expanded", "true");
    list.focus();
    made.start();
  });
  button.addEventListener("keydown", (event) => {
    if (list || !["ArrowUp", "ArrowDown"].includes(event.key)) return;
    event.preventDefault();
    button.click();
  });
  return footer;
}
