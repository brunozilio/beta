import { t } from "./words.js";

export function h(tag, props, ...children) {
  const [name, ...classes] = tag.split(".");
  const element = document.createElement(name || "div");
  if (classes.length) element.className = classes.join(" ");
  for (const [key, value] of Object.entries(props || {})) {
    if (value === undefined || value === null || value === false) continue;
    if (key === "class") element.className = [element.className, value].filter(Boolean).join(" ");
    else if (key === "style" && typeof value === "object") for (const [name, set] of Object.entries(value)) name.startsWith("--") ? element.style.setProperty(name, set) : (element.style[name] = set);
    else if (key.startsWith("on")) element.addEventListener(key.slice(2).toLowerCase(), value);
    else if (key === "html") element.innerHTML = value;
    else if (key === "value" && "value" in element) element.value = value;
    else if (key in element && typeof value !== "string") element[key] = value;
    else element.setAttribute(key, value === true ? "" : value);
  }
  append(element, children);
  return element;
}

function append(element, children) {
  for (const child of children.flat(Infinity)) {
    if (child === null || child === undefined || child === false) continue;
    element.append(child instanceof Node ? child : document.createTextNode(String(child)));
  }
}

export function replace(element, ...children) {
  element.replaceChildren();
  append(element, children);
  return element;
}

const SOFT = "cubic-bezier(0.25, 0.46, 0.45, 0.94)";

export function toast(message, options = {}) {
  const { error = false, action = null, stays = false } = options === true ? { error: true } : options;
  let stack = document.querySelector(".toast-stack");
  if (!stack) {
    stack = h("div.toast-stack");
    document.body.append(stack);
  }
  const text = String(message);
  const button = action && h("button.toast-action", { type: "button", onclick: () => (gone(), action.run()) }, action.label);
  const element = h(`div.toast${error ? ".error" : ""}`, { role: error ? "alert" : "status" }, h("span.toast-text", {}, text.charAt(0).toUpperCase() + text.slice(1)), button);
  stack.append(element);
  if (!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) element.animate?.([{ opacity: 0, transform: "translateY(6px)" }, { opacity: 1, transform: "none" }], { duration: 150, easing: SOFT });
  const timer = stays ? 0 : setTimeout(gone, error ? 7000 : action ? 6000 : 3500);
  function gone() {
    clearTimeout(timer);
    if (!element.isConnected || element.classList.contains("leaving")) return;
    element.classList.add("leaving");
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return element.remove();
    element.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: "translateY(6px)" }], { duration: 150, easing: SOFT, fill: "forwards" }).finished.then(() => element.remove());
  }
  return gone;
}

export function escape(text) {
  return String(text ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
}

const PATHS = {
  plus: '<path d="M12 5v14M5 12h14"/>',
  chart: '<path d="M5.5 19v-6M12 19V5M18.5 19v-9"/>',
  minus: '<path d="M5 12h14"/>',
  history: '<path d="M3.5 12a8.5 8.5 0 1 0 2.6-6.1"/><path d="M3.5 4v4h4"/><path d="M12 8v4.5l3 1.8"/>',
  expand: '<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>',
  bookmark: '<path d="M7 3.5h10a1 1 0 0 1 1 1V21l-6-4-6 4V4.5a1 1 0 0 1 1-1Z"/>',
  warn: '<path d="M12 4 21 19.5H3Z"/><path d="M12 10v4.5M12 17v.01"/>',
  sliders: '<path d="M4 8h9M17 8h3M4 16h3M11 16h9"/><circle cx="15" cy="8" r="2"/><circle cx="9" cy="16" r="2"/>',
  check: '<path d="m5 12.5 4.5 4.5L19 7.5"/>',
  undo: '<path d="M9 14 4.5 9.5 9 5"/><path d="M4.5 9.5H14a5.5 5.5 0 0 1 0 11h-3"/>',
  down: '<path d="m6 9 6 6 6-6"/>',
  up: '<path d="m6 15 6-6 6 6"/>',
  right: '<path d="m9 6 6 6-6 6"/>',
  left: '<path d="m15 6-6 6 6 6"/>',
  save: '<path d="M12 4.5v10.5M7.5 11l4.5 4.5 4.5-4.5M5 19.5h14"/>',
  x: '<path d="M6 6l12 12M18 6 6 18"/>',
  file: '<path d="M6.5 3.5h7l4 4V20a.5.5 0 0 1-.5.5h-10.5a.5.5 0 0 1-.5-.5V4a.5.5 0 0 1 .5-.5Z"/><path d="M13.5 3.5v4h4"/>',
  lines: '<path d="M4.5 7h15M4.5 12h15M4.5 17h10"/>',
  selection: '<rect x="4" y="5" width="16" height="14" rx="1.5"/><path d="M7.5 9.5h9M7.5 12.5h9M7.5 15.5h5"/>',
  filter: '<path d="M4 5h16l-6.2 7.4V19l-3.6-1.8v-4.8Z"/>',
  search: '<circle cx="10.5" cy="10.5" r="6"/><path d="m15 15 5 5"/>',
  folderPlus: '<path d="M3.5 7V18a1.5 1.5 0 0 0 1.5 1.5h7"/><path d="M3.5 7a1.5 1.5 0 0 1 1.5-1.5h4l2 2h8a1.5 1.5 0 0 1 1.5 1.5v3"/><circle cx="17.5" cy="17.5" r="4"/><path d="M17.5 15.5v4M15.5 17.5h4"/>',
  slash: '<rect x="4" y="4" width="16" height="16" rx="2.5"/><path d="m14 8-4 8"/>',
  auto: '<circle cx="12" cy="12" r="8.5"/><path d="m8.8 16 3.2-8.2 3.2 8.2M9.9 13.3h4.2"/>',
  hand: '<path d="M8 13V6.5a1.5 1.5 0 0 1 3 0V12M11 11V5a1.5 1.5 0 0 1 3 0v6M14 11V6.5a1.5 1.5 0 0 1 3 0V14c0 4-2.5 6.5-6 6.5-2.6 0-4-1.2-5.3-3.3L4 14.4a1.4 1.4 0 0 1 2.3-1.6L8 15"/>',
  code: '<path d="m8 8-4 4 4 4M16 8l4 4-4 4M13.5 5.5l-3 13"/>',
  plan: '<rect x="5" y="3.5" width="14" height="17" rx="1.5"/><path d="M8.5 8h7M8.5 12h7M8.5 16h4"/><path d="M5 8H3.5M5 12H3.5M5 16H3.5"/>',
  arrowUp: '<path d="M12 19V5M6 11l6-6 6 6"/>',
  copy: '<rect x="8.5" y="8.5" width="11" height="11" rx="1.5"/><path d="M15.5 8.5V5a1.5 1.5 0 0 0-1.5-1.5H5A1.5 1.5 0 0 0 3.5 5v9A1.5 1.5 0 0 0 5 15.5h3.5"/>',
  globe: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.4 2.4 3.5 5.3 3.5 8.5s-1.1 6.1-3.5 8.5c-2.4-2.4-3.5-5.3-3.5-8.5s1.1-6.1 3.5-8.5Z"/>',
  refresh: '<path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3"/><path d="M19.5 4.5v4h-4"/>',
  pull: '<circle cx="6" cy="5.5" r="2"/><circle cx="6" cy="18.5" r="2"/><circle cx="18" cy="18.5" r="2"/><path d="M6 7.5v9M18 16.5V9a2.5 2.5 0 0 0-2.5-2.5H12"/><path d="m14 4.5-2 2 2 2"/>',
  merged: '<circle cx="6" cy="5.5" r="2"/><circle cx="6" cy="18.5" r="2"/><circle cx="18" cy="12" r="2"/><path d="M6 7.5v9M6 7.5c0 3 2.5 4.5 10 4.5"/>',
  issue: '<path d="M12 3.5 20.5 12 12 20.5 3.5 12Z"/><path d="m12 8.5 3.5 3.5-3.5 3.5L8.5 12Z"/>',
  board: '<rect x="3.5" y="4.5" width="5" height="15" rx="1"/><rect x="9.5" y="4.5" width="5" height="10" rx="1"/><rect x="15.5" y="4.5" width="5" height="12.5" rx="1"/>',
  terminal: '<path d="m5 7 5 5-5 5M12 18h7"/>',
  stop: '<rect x="7" y="7" width="10" height="10" rx="1.5"/>',
  trash: '<path d="M4.5 6.5h15M9.5 6.5V4.5h5v2M6.5 6.5l1 13h9l1-13"/>',
  more: '<circle cx="5.5" cy="12" r="1.1" fill="currentColor"/><circle cx="12" cy="12" r="1.1" fill="currentColor"/><circle cx="18.5" cy="12" r="1.1" fill="currentColor"/>',
  sidebar: '<rect x="3.5" y="4.5" width="17" height="15" rx="1.5"/><path d="M9 4.5v15"/>',
  gear: '<path d="M12 2.55l8.1 4.65v9.6L12 21.45l-8.1-4.65V7.2L12 2.55z"/><circle cx="12" cy="12" r="3.15"/>',
  team: '<circle cx="9" cy="8.25" r="3.4"/><path d="M2.6 19.5c.45-3.45 3-5.4 6.4-5.4s5.95 1.95 6.4 5.4"/><path d="M15.75 5.4a3.15 3.15 0 0 1 0 5.85M18 14.55c1.95.75 3.15 2.4 3.45 4.95"/>',
  person: '<circle cx="12" cy="8.4" r="3.9"/><path d="M4.5 20.1c.75-3.45 3.75-5.4 7.5-5.4s6.75 1.95 7.5 5.4"/>',
  signout: '<path d="M9.9 4.2H6.6a1.8 1.8 0 0 0-1.8 1.8v12a1.8 1.8 0 0 0 1.8 1.8h3.3"/><path d="M15.6 7.8 19.8 12l-4.2 4.2M19.8 12h-9.6"/>',
  folder: '<path d="M3.5 7.5V6a1.5 1.5 0 0 1 1.5-1.5h4.2l2 2.2H19a1.5 1.5 0 0 1 1.5 1.5v9.3A1.5 1.5 0 0 1 19 19H5a1.5 1.5 0 0 1-1.5-1.5Z"/>',
  github: '<path fill="currentColor" stroke="none" transform="scale(1.5)" d="M8 0c4.42 0 8 3.58 8 8a8.013 8.013 0 0 1-5.45 7.59c-.4.08-.55-.17-.55-.38 0-.27.01-1.13.01-2.2 0-.75-.25-1.23-.54-1.48 1.78-.2 3.65-.88 3.65-3.95 0-.88-.31-1.59-.82-2.15.08-.2.36-1.02-.08-2.12 0 0-.67-.22-2.2.82-.64-.18-1.32-.27-2-.27-.68 0-1.36.09-2 .27-1.53-1.03-2.2-.82-2.2-.82-.44 1.1-.16 1.92-.08 2.12-.51.56-.82 1.28-.82 2.15 0 3.06 1.86 3.75 3.64 3.95-.23.2-.44.55-.51 1.07-.46.21-1.61.55-2.33-.66-.15-.24-.6-.83-1.23-.82-.67.01-.27.38.01.53.34.19.73.9.82 1.13.16.45.68 1.31 2.69.94 0 .67.01 1.3.01 1.49 0 .21-.15.45-.55.38A7.995 7.995 0 0 1 0 8c0-4.42 3.58-8 8-8Z"/>',
  git: '<circle cx="12" cy="6" r="2"/><circle cx="12" cy="18" r="2"/><circle cx="18" cy="12" r="2"/><path d="M12 8v8M13.4 7.4l3.2 3.2"/>',
  repo: '<path d="M6 4.5h11.5v13H7.5a1.5 1.5 0 0 0-1.5 1.5V4.5Z"/><path d="M6 19a1.5 1.5 0 0 0 1.5 1.5h10v-3"/>',
  bell: '<path d="M6.5 10a5.5 5.5 0 0 1 11 0c0 4.5 2 6 2 6h-15s2-1.5 2-6Z"/><path d="M10 19.2a2.2 2.2 0 0 0 4 0"/>',
  pause: '<path d="M9 6v12M15 6v12"/>',
  play: '<path d="M8 5.5v13l10-6.5Z"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>',
  moon: '<path d="M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10Z"/>',
  monitor: '<rect x="3" y="4" width="18" height="12.5" rx="2.5"/><path d="M8.5 20.5h7M12 16.5v4"/>',
  external: '<path d="M14 4.5h5.5V10M19.5 4.5 11 13M17 13.5v5a1 1 0 0 1-1 1H5.5a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1h5"/>',
  diff: '<path d="M12 4.5v7M8.5 8h7M8.5 17.5h7"/><rect x="4" y="3.5" width="16" height="17" rx="2"/>',
  updown: '<path d="M8.1 9.45 12 5.7l3.9 3.75M8.1 14.55 12 18.3l3.9-3.75"/>',
  home: '<path d="M4 11.5 12 5l8 6.5V19a1 1 0 0 1-1 1h-4.5v-5h-5v5H5a1 1 0 0 1-1-1Z"/>',
  link: '<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>',
  lock: '<rect x="5" y="11" width="14" height="9" rx="2.5"/><path d="M8.5 11V8a3.5 3.5 0 0 1 7 0v3"/>',
  sparkle: '<path d="M12 4v16M4 12h16M6.3 6.3l11.4 11.4M17.7 6.3 6.3 17.7"/>',
};

export function icon(name, extra = "") {
  const span = document.createElement("span");
  span.innerHTML = `<svg class="icon ${extra}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${PATHS[name] || ""}</svg>`;
  return span.firstElementChild;
}

export function ago(time) {
  const seconds = Math.max(0, (Date.now() - time) / 1000);
  if (seconds < 60) return t("now");
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return t("{}m", minutes);
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return t("{}h", hours);
  return t("{}d", Math.floor(hours / 24));
}

export function split(path) {
  const parts = String(path || "").split("/");
  const base = parts.pop();
  return { base, dir: parts.join("/") };
}

export function relative(path, root) {
  if (!path) return "";
  if (root && path.startsWith(root + "/")) return path.slice(root.length + 1);
  return path;
}
