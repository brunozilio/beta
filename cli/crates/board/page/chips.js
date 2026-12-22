import { clock, ranFor } from "./apart.js";
import { h } from "./dom.js";
import { glyph } from "./glyphs.js";
import { t } from "./words.js";

const CLOSE = { duration: 180, easing: "cubic-bezier(0.25, 0.46, 0.45, 0.94)" };
const EDGE = 4;
const SETTLE = 400;
const GAP = 6;
const MARKS = { job: "terminal", agent: "agent" };
const calm = () => Boolean(globalThis.matchMedia?.("(prefers-reduced-motion: reduce)").matches);

function tone(each) {
  if (each.waits) return ".need";
  return each.failed ? ".fail" : "";
}

export function createChips({ onOpen, onEnd, now = Date.now }) {
  const lane = h("div.apcs-lane", { role: "toolbar", "aria-label": t("In the background") });
  const go = (by) => lane.scrollBy({ left: by * lane.clientWidth * 0.8, behavior: calm() ? "auto" : "smooth" });
  const back = h("button.apcs-arrow", { type: "button", tabindex: "-1", "aria-hidden": "true", hidden: true, onclick: () => go(-1) }, glyph("chevron"));
  const next = h("button.apcs-arrow", { type: "button", tabindex: "-1", "aria-hidden": "true", hidden: true, onclick: () => go(1) }, glyph("chevron"));
  const element = h("div.apcs", { hidden: true }, back, lane, next);
  const shown = new Map();
  let open = "";
  let closed = 0;
  let timer = 0;
  let drawn = "";

  function edges() {
    const before = lane.scrollLeft > EDGE;
    const after = lane.scrollLeft + lane.clientWidth < lane.scrollWidth - EDGE;
    back.hidden = !before;
    next.hidden = !after;
    element.dataset.edge = `${before ? "l" : ""}${after ? "r" : ""}`;
  }

  function end(each) {
    if (now() - closed < SETTLE) return;
    closed = now();
    onEnd(each);
  }

  function chipOf(each) {
    const time = h("time");
    const stop = h("button.apc-stop", { type: "button", tabindex: "-1", "aria-label": t("Cancel {}", each.name), "data-tip": t("Cancel"), "data-side": "top", onclick: () => end(shown.get(each.key).each) }, glyph("cross", 13));
    const name = h("span.apc-name", { "data-side": "top" }, each.name);
    const go = h("button.apc-open", { type: "button", onclick: () => onOpen(shown.get(each.key).each) }, h("span.apc-i", {}, glyph(MARKS[each.part.kind])), name, time);
    return { element: h("div.apc", {}, go, stop), go, name, stop, time };
  }

  function dress(chip, each) {
    chip.each = each;
    chip.element.className = `apc${tone(each).replace(".", " ")}${each.key === open ? " on" : ""}`;
    chip.go.setAttribute("aria-pressed", String(each.key === open));
    chip.name.dataset.full = each.whole;
    const said = each.waits ? t("Waiting|state") : each.failed ? t("Failed|state") : "";
    chip.go.setAttribute("aria-label", said ? `${each.name} · ${said}` : each.name);
    chip.stop.hidden = !each.running;
    chip.time.textContent = clock(ranFor(each, now()));
  }

  function leave(key, chip) {
    shown.delete(key);
    const gone = chip.element;
    if (gone.contains(document.activeElement)) lane.querySelector(".apc-open")?.focus({ preventScroll: true });
    if (calm() || !gone.animate || !element.offsetParent) return gone.remove();
    gone.inert = true;
    const width = gone.offsetWidth;
    const away = gone.animate([{ width: `${width}px`, marginRight: "0px", opacity: 1 }, { width: "0px", marginRight: `${-GAP}px`, opacity: 0 }], CLOSE);
    gone.style.overflow = "hidden";
    away.onfinish = () => (gone.remove(), edges());
  }

  function anchored(work) {
    const at = lane.getBoundingClientRect().left;
    const all = [...shown.values()].map((chip) => chip.element);
    const held = all.find((each) => each.matches(":hover") || each.contains(document.activeElement)) || (lane.scrollLeft > EDGE && all.find((each) => each.getBoundingClientRect().right > at));
    const before = held ? held.getBoundingClientRect().left : 0;
    work();
    if (held?.isConnected) lane.scrollLeft += held.getBoundingClientRect().left - before;
  }

  function lay(entries) {
    const wanted = new Map(entries.map((each) => [each.key, each]));
    for (const [key, chip] of [...shown]) if (!wanted.has(key)) leave(key, chip);
    let last = null;
    for (const each of entries) {
      const fresh = !shown.has(each.key);
      const chip = shown.get(each.key) || chipOf(each);
      shown.set(each.key, chip);
      dress(chip, each);
      const place = last ? last.nextSibling : lane.firstChild;
      if (chip.element !== place) lane.insertBefore(chip.element, place);
      if (fresh && !calm()) chip.element.classList.add("enter");
      last = chip.element;
    }
  }

  function sight() {
    const chip = shown.get(open);
    if (!chip) return;
    const [box, on] = [lane.getBoundingClientRect(), chip.element.getBoundingClientRect()];
    const margin = 44;
    if (on.left < box.left + margin) lane.scrollBy({ left: on.left - box.left - margin, behavior: calm() ? "auto" : "smooth" });
    else if (on.right > box.right - margin) lane.scrollBy({ left: on.right - box.right + margin, behavior: calm() ? "auto" : "smooth" });
  }

  function tick() {
    for (const chip of shown.values()) if (chip.each.running) chip.time.textContent = clock(ranFor(chip.each, now()));
  }

  function update(entries, opened = "") {
    const whole = JSON.stringify([opened, entries]);
    if (whole === drawn) return;
    drawn = whole;
    const moved = opened !== open;
    open = opened;
    element.hidden = !entries.length && !shown.size;
    anchored(() => lay(entries));
    element.hidden = !shown.size;
    if (moved) sight();
    edges();
    if (shown.size && !timer) timer = setInterval(tick, 1000);
    if (!shown.size && timer) timer = void clearInterval(timer);
  }

  function step(event) {
    const all = [...lane.querySelectorAll(".apc-open")];
    const at = all.indexOf(document.activeElement);
    if (event.key === "Delete" && at >= 0) return [...shown.values()].filter((chip) => chip.go === all[at] && chip.each.running).forEach((chip) => end(chip.each));
    const to = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: all.length - 1 }[event.key];
    if (to === undefined || at < 0) return;
    event.preventDefault();
    const target = all[Math.min(all.length - 1, Math.max(0, to))];
    target.focus({ preventScroll: true });
    target.parentNode.scrollIntoView({ block: "nearest", inline: "center", behavior: calm() ? "auto" : "smooth" });
  }

  lane.addEventListener("scroll", edges, { passive: true });
  lane.addEventListener("keydown", step);
  lane.addEventListener(
    "wheel",
    (event) => {
      if (event.ctrlKey || Math.abs(event.deltaX) >= Math.abs(event.deltaY) || lane.scrollWidth <= lane.clientWidth) return;
      event.preventDefault();
      lane.scrollLeft += event.deltaY;
    },
    { passive: false },
  );
  if (globalThis.ResizeObserver) new ResizeObserver(edges).observe(lane);

  return { element, update };
}
