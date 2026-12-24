import { h, icon, replace } from "./dom.js";
import { t } from "./words.js";

const SAID = 1900;
const HIGH = 90;

export function savedMark() {
  const element = h("span.set-saved", { role: "status" });
  let timer = 0;
  return {
    element,
    say: (text = t("Saved")) => {
      clearTimeout(timer);
      replace(element, icon("check"), text);
      timer = setTimeout(() => replace(element), SAID);
    },
  };
}

export function kept(name, { type = "text", autocomplete, most, save }) {
  let saved = "";
  let last = null;
  let turn = Promise.resolve();
  const current = () => (last ? last.wanted : saved);
  const input = h("input.input", { type, "aria-label": name, maxlength: most, autocomplete, spellcheck: "false", onchange: change, onkeydown: (event) => (event.key === "Enter" ? input.blur() : event.key === "Escape" && ((input.value = current()), input.blur())) });
  async function change() {
    const wanted = input.value.trim();
    if (wanted === current()) return void (input.value = wanted);
    const mine = (last = { wanted });
    input.setAttribute("aria-busy", "true");
    turn = turn.then(() => save(wanted));
    await turn;
    if (last !== mine) return;
    last = null;
    input.removeAttribute("aria-busy");
    if (document.activeElement !== input || input.value.trim() === wanted) input.value = saved;
  }
  function learn(value) {
    saved = value;
    if (last || (document.activeElement === input && input.value.trim() !== value)) return;
    input.value = value;
  }
  return { input, learn };
}

export function pageHead(title, back, ...rest) {
  return h("header.set-top", {}, h("button.icon-btn.set-back", { type: "button", "aria-label": t("Back to settings"), onclick: back }, icon("left")), h("h1", { tabindex: "-1" }, title), rest);
}

export function stepOf(key, at, count) {
  const by = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[key];
  if (by) return (at + by + count) % count;
  return { Home: 0, End: count - 1 }[key] ?? -1;
}

export function radios(tag, { label, options, on, choose }, draw) {
  const all = options.map((each) => h(`button${each.id === on ? ".on" : ""}`, { type: "button", role: "radio", "aria-checked": String(each.id === on), tabindex: each.id === on || (!options.some((one) => one.id === on) && each === options[0]) ? "0" : "-1", "data-keep": `${label}:${each.id}`, disabled: each.off || null, onclick: () => each.id !== on && choose(each.id) }, draw ? draw(each) : each.name));
  const step = (event) => {
    const next = stepOf(event.key, all.indexOf(event.target.closest("button")), all.length);
    if (next < 0) return;
    event.preventDefault();
    all[next].focus();
    all[next].click();
  };
  return h(tag, { role: "radiogroup", "aria-label": label, onkeydown: step }, all);
}

export function scope(options) {
  return radios("div.set-scope", options);
}

export function shareOf(used) {
  return Math.round(Math.max(0, Math.min(100, Number(used) || 0)));
}

export function nearLimit(used) {
  return shareOf(used) >= HIGH;
}

export function meter(used, tag = "i.set-meter", high = nearLimit(used)) {
  return h(tag, { "aria-hidden": "true" }, h(`b${high ? ".high" : ""}`, { style: { width: `${Math.max(2, shareOf(used))}%` } }));
}

export function broken(text, again) {
  return h("div.set-broken", { role: "alert" }, h("p", {}, text), h("button.btn", { type: "button", onclick: again }, t("Try again")));
}

export function waitingLines(count) {
  return h("div.set-waiting", { "aria-hidden": "true" }, Array.from({ length: count }, () => h("i")));
}

export function unfolding(element, open = true) {
  if (!element?.animate || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return null;
  const whole = { height: `${element.offsetHeight}px`, opacity: 1 };
  const none = { height: "0px", opacity: 0 };
  element.style.overflow = "clip";
  const run = element.animate(open ? [none, whole] : [whole, none], { duration: open ? 250 : 150, easing: "cubic-bezier(0.25, 0.46, 0.45, 0.94)" });
  return run.finished.catch(() => {}).then(() => (element.style.overflow = ""));
}

export function repaint(element, draw) {
  const focused = element.contains(document.activeElement) ? document.activeElement : null;
  const kept = focused?.dataset.keep;
  draw();
  const again = focused?.isConnected ? focused : kept ? element.querySelector(`[data-keep="${CSS.escape(kept)}"]`) : null;
  if (again && again !== document.activeElement) again.focus({ preventScroll: true });
}
