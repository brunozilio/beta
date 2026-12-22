import { PLAIN, lookClass, painted } from "./ansi.js";
import { clock, ranFor } from "./apart.js";
import { copyButton } from "./diffblock.js";
import { h, icon, replace } from "./dom.js";
import { glyph } from "./glyphs.js";
import { t } from "./words.js";

const EVERY = 1000;
const PIECE = 65536;
const LINES = 3000;
const RUSH = 6;
const NEAR = 40;
const bytes = new TextEncoder();
const words = new TextDecoder();
const sizeOf = (text) => bytes.encode(text).length;

export function headOf({ mark, name, code = false, onBack, onEnd }) {
  const time = h("time");
  const stop = h("button.icon-btn", { type: "button", "aria-label": t("Cancel"), "data-tip": t("Cancel"), onclick: () => onEnd() }, glyph("cross"));
  const back = h("button.icon-btn", { type: "button", "aria-label": t("Back"), "data-tip": t("Back"), "data-keys": "Esc", onclick: () => onBack() }, icon("left"));
  const row = h("div.apart-head", {}, back, h("span.apart-i", {}, glyph(mark)), h(code ? "code.apart-name" : "span.apart-name", { tabindex: "0" }, name), time, stop);
  const element = h("header.apart-top", {}, row);
  const update = (each) => {
    time.textContent = each ? clock(ranFor(each, Date.now())) : "";
    stop.hidden = !each?.running;
  };
  return { element, update, add: (node) => stop.before(node) };
}

export function createLog({ read, later = setTimeout, cancel = clearTimeout, hidden = () => document.hidden }) {
  const lines = h("div.log-lines");
  const earlier = h("button.link.log-earlier", { type: "button", hidden: true, onclick: () => before() }, t("Earlier"));
  const end = h("p.log-end", { hidden: true });
  const element = h("div.log", { role: "log", tabindex: "0", "aria-live": "off" }, earlier, lines, end);
  let held = [];
  let look = PLAIN;
  let from = 0;
  let first = 0;
  let upto = null;
  let timer = 0;
  let live = true;
  let done = false;
  let on = true;
  let busy = false;
  let started = false;

  const follow = () => on && (element.scrollTop = element.scrollHeight);
  element.addEventListener("scroll", () => (on = element.scrollHeight - element.scrollTop - element.clientHeight < NEAR), { passive: true });

  function drawn(line) {
    const { parts, look: after } = painted(line.raw, line.look);
    line.after = after;
    replace(line.node, parts.length ? parts.map((part) => (lookClass(part.look) ? h("span", { class: lookClass(part.look) }, part.text) : part.text)) : " ");
  }

  function added(raw) {
    const line = { raw, look, node: h("div.log-line") };
    drawn(line);
    look = line.after;
    held.push(line);
    return line.node;
  }

  function trim() {
    if (!on || held.length <= LINES) return;
    for (const line of held.splice(0, held.length - LINES)) {
      from += sizeOf(line.raw) + 1;
      line.node.remove();
    }
  }

  function append(text) {
    if (!text) return;
    const [rest, ...more] = text.split("\n");
    const last = held.at(-1);
    const fresh = [];
    if (last) {
      last.raw += rest;
      drawn(last);
      look = last.after;
    } else fresh.push(added(rest));
    for (const raw of more) fresh.push(added(raw));
    lines.append(...fresh);
    trim();
  }

  function reset(piece) {
    held = [];
    look = PLAIN;
    from = piece.from;
    replace(lines);
  }

  function hideCut() {
    if (from > 0 && held.length > 1) held[0].node.hidden = true;
  }

  function paintEdges() {
    earlier.hidden = from <= first;
  }

  async function next(rush = 0) {
    timer = 0;
    if (!live || busy) return;
    if (hidden()) return plan();
    busy = true;
    const jump = rush >= RUSH && on;
    const piece = await read(jump ? null : upto);
    busy = false;
    if (!live) return;
    if (piece) {
      if (piece.kept && started) return;
      first = piece.first;
      const anew = upto === null || jump || piece.from !== upto;
      if (anew) reset(piece);
      append(piece.text);
      if (anew) hideCut();
      started = true;
      upto = piece.kept ? null : piece.end;
      paintEdges();
      follow();
      if (piece.kept) return;
      if (sizeOf(piece.text) >= PIECE - 4) return next(rush + 1);
      if (done && !piece.text) return;
    }
    plan();
  }

  function plan() {
    if (live && !timer) timer = later(() => next(), EVERY);
  }

  async function before() {
    if (busy || from <= first) return;
    busy = true;
    const start = Math.max(first, from - PIECE);
    const piece = await read(start);
    busy = false;
    if (!live || !piece || piece.kept) return;
    const text = words.decode(bytes.encode(piece.text).slice(0, Math.max(0, from - piece.from)));
    const whole = text + held.map((line) => line.raw).join("\n");
    const tall = element.scrollHeight;
    const at = element.scrollTop;
    reset(piece);
    const nodes = whole.split("\n").map(added);
    lines.append(...nodes);
    hideCut();
    first = piece.first;
    on = false;
    paintEdges();
    element.scrollTop = at + element.scrollHeight - tall;
  }

  function ended(said) {
    done = Boolean(said);
    if (end.textContent !== said) end.textContent = said;
    end.hidden = !said;
    follow();
  }

  function start() {
    live = true;
    next();
  }

  function stop() {
    live = false;
    cancel(timer);
    timer = 0;
  }

  return { element, start, stop, ended, text: () => held.filter((line) => !line.node.hidden).map((line) => painted(line.raw, PLAIN).parts.map((part) => part.text).join("")).join("\n") };
}

export const copyOf = (log) => copyButton(() => log.text());
