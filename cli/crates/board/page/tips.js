import { cutTip, putBy } from "./cuttip.js";
import { h } from "./dom.js";

const WAIT = 400;
const WARM = 300;
const LEAVE = 150;
const LOST = 60;
const TRIES = 12;
const GAP = 8;
const EDGE = 8;

export function tipAt(box, side) {
  if (side === "right") return { left: box.right + GAP, top: box.top + box.height / 2 };
  if (side === "top") return { left: box.left + box.width / 2, top: box.top - GAP };
  return { left: box.left + box.width / 2, top: box.bottom + GAP };
}

export function within(box, room) {
  const across = (start, end, size) => (end - start > size - 2 * EDGE ? EDGE - start : Math.max(EDGE - start, Math.min(0, size - EDGE - end)));
  return { x: across(box.left, box.right, room.width), y: across(box.top, box.bottom, room.height) };
}

const CONTROL = "button, a, [role=option], article, li";
const PARTS = 80;

const wide = (node) => node.scrollWidth > node.clientWidth;
const tall = (node) => node.scrollHeight > node.clientHeight + 1;

export function cutBy(node) {
  if (!node.clientWidth || !(wide(node) || tall(node))) return false;
  const style = getComputedStyle(node);
  if (wide(node) && style.textOverflow === "ellipsis") return true;
  const lines = style.webkitLineClamp;
  return Boolean(lines) && lines !== "none" && tall(node);
}

function controlOf(target) {
  const control = target.closest?.(CONTROL);
  return control && !control.childNodes.length ? control.parentElement : control;
}

function cutsIn(control) {
  const all = [...control.querySelectorAll("*")];
  if (all.length > PARTS) return [];
  const cut = [control, ...all].filter(cutBy);
  return cut.filter((node) => !cut.some((other) => other !== node && node.contains(other)));
}

export function cutsOf(target, root) {
  const control = controlOf(target);
  for (let node = target; node && node !== root; node = node.parentElement) {
    if (cutBy(node)) {
      const inner = cutsIn(node);
      return { anchor: node, cuts: inner.length ? inner : [node] };
    }
    if (node === control) break;
  }
  return control ? { anchor: control, cuts: cutsIn(control) } : { anchor: null, cuts: [] };
}

const wordsOf = ({ tip, cuts }) => [...cuts.map(textOf), tip].join("\n");
const exactOf = (node) => node.dataset?.full || node.textContent;
const textOf = (node) => exactOf(node).trim();
const coded = (node) => /mono/i.test(getComputedStyle(node).fontFamily);

const plainOf = (event) => !event.altKey && !event.ctrlKey && !event.metaKey;

export function watchTips(root) {
  let shown = null;
  let element = null;
  let timer = 0;
  let hidden = 0;
  let pending = null;
  let words = "";
  let lost = 0;
  let closing = 0;
  let source = null;
  let x = null;
  let over = false;
  let pressed = false;
  const holds = (node) => Boolean(element?.reach && node && element.contains(node));
  const awaited = () => Boolean(!shown && pending && source && document.activeElement === source);
  const engaged = () => over || pressed || holds(document.activeElement);
  const gone = new MutationObserver(() => shown && !shown.isConnected && !lost && (lost = setTimeout(missed, LOST)));

  function told(target) {
    const holder = target.closest?.("[data-tip]");
    const { anchor, cuts } = cutsOf(target, root);
    const tip = holder?.dataset.tip || "";
    if (!cuts.length) return tip ? { anchor: holder, tip, cuts } : null;
    const known = cuts.some((node) => textOf(node).includes(tip));
    return { anchor: holder?.contains(anchor) ? holder : anchor, tip: known ? "" : tip, cuts };
  }

  function named({ tip, anchor }, instant) {
    const keys = (anchor.dataset.keys || "").split(" ").filter(Boolean);
    const side = anchor.dataset.side || "bottom";
    const spot = tipAt(anchor.getBoundingClientRect(), side);
    element = h(`div.tip.${side}${instant ? ".instant" : ""}`, { role: "tooltip", style: { left: `${spot.left}px`, top: `${spot.top}px` } }, h("span.tip-in", {}, tip, keys.map((each) => h("kbd", {}, each))));
    document.body.append(element);
    const moved = within(element.getBoundingClientRect(), { width: window.innerWidth, height: window.innerHeight });
    if (moved.x || moved.y) Object.assign(element.style, { left: `${spot.left + moved.x}px`, top: `${spot.top + moved.y}px` });
  }

  function whole({ tip, cuts, hand }, instant) {
    const parts = cuts.map((node) => ({ text: textOf(node), code: coded(node) }));
    element = cutTip({ parts, more: tip, copied: cuts.map(exactOf).join("\n"), instant });
    document.body.append(element);
    putBy(element, cuts, hand ? x : null, root);
  }

  function show(found, instant) {
    if (!found.anchor.isConnected) return hide();
    drop();
    keep(found);
    found.cuts.length ? whole(found, instant) : named(found, instant);
    gone.observe(document.body, { childList: true, subtree: true });
  }

  function keep(found) {
    clearTimeout(lost);
    lost = 0;
    shown = found.anchor;
    words = wordsOf(found);
  }

  function missed() {
    lost = 0;
    if (!engaged()) hide();
  }

  function forget() {
    clearTimeout(timer);
    timer = 0;
    pending = null;
  }

  function stay() {
    clearTimeout(closing);
    closing = 0;
    forget();
  }

  function drop() {
    clearTimeout(closing);
    clearTimeout(lost);
    closing = lost = 0;
    if (shown) hidden = Date.now();
    gone.disconnect();
    const last = element;
    shown = element = null;
    over = pressed = false;
    last?.remove();
  }

  function hide() {
    forget();
    drop();
    source = null;
  }

  function due(tries) {
    if (pending.anchor.isConnected) {
      const found = pending;
      forget();
      return show(found, false);
    }
    if (tries >= TRIES) return hide();
    timer = setTimeout(due, LOST / TRIES, tries + 1);
  }

  const same = (found) => shown && (shown === found.anchor || (!shown.isConnected && words === wordsOf(found)));
  const waited = (found) => timer && wordsOf(pending) === wordsOf(found) && (pending.anchor === found.anchor || !pending.anchor.isConnected);

  function wait(found, time) {
    if (waited(found)) return (pending = found);
    clearTimeout(timer);
    pending = found;
    timer = setTimeout(due, time, 0);
  }

  function ask(target) {
    const found = target && told(target);
    if (!found) return (shown || timer) && hide();
    if (same(found)) return keep(found);
    if (waited(found)) return (pending = found);
    if (shown || Date.now() - hidden < WARM) return forget(), show(found, true);
    wait(found, WAIT);
  }

  function point(target) {
    over = holds(target);
    if (over) return stay();
    if (pressed) return;
    const found = target && told(target);
    if (found) found.hand = true;
    if (!element?.reach) {
      if (!found?.cuts.length || same(found)) return ask(target);
      if (shown) hide();
      return wait(found, WAIT);
    }
    if (found && (same(found) || words === wordsOf(found))) return stay(), keep(found);
    if (holds(document.activeElement)) return;
    source = null;
    closing ||= setTimeout(drop, LEAVE);
    found ? wait(found, found.cuts.length ? WAIT : LEAVE) : forget();
  }

  function steered(event) {
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
    const id = document.activeElement?.getAttribute?.("aria-activedescendant");
    if (id) requestAnimationFrame(() => ask(document.getElementById(id)));
  }

  function taken(event) {
    event.preventDefault();
    event.stopImmediatePropagation();
  }

  function escaped(event) {
    const back = holds(document.activeElement) ? source : null;
    if (over || back) taken(event);
    hide();
    if (!back?.isConnected) return;
    back.focus({ preventScroll: true });
    hide();
  }

  function tabbed(event) {
    if (!element?.reach || !source?.isConnected || !plainOf(event)) return;
    if (holds(document.activeElement)) {
      if (event.shiftKey) taken(event);
      return source.focus({ preventScroll: true });
    }
    if (event.shiftKey || document.activeElement !== source) return;
    taken(event);
    element.reach.focus({ preventScroll: true });
  }

  function keyed(event) {
    if (event.key === "Escape") return escaped(event);
    event.key === "Tab" ? tabbed(event) : steered(event);
  }

  root.addEventListener("pointermove", (event) => (x = event.clientX), { passive: true });
  root.addEventListener("pointerover", (event) => {
    if (event.pointerType === "touch") return;
    x = event.clientX ?? null;
    point(event.target);
  });
  root.addEventListener("pointerleave", () => (element?.reach ? point(null) : hide()));
  root.addEventListener("pointerdown", hide);
  root.addEventListener("focusin", (event) => {
    if (holds(event.target) || !event.target.matches?.(":focus-visible") || document.documentElement.dataset.by === "hand") return;
    ask(event.target);
    source = event.target.closest(".sel") ? null : event.target;
  });
  root.addEventListener("focusout", (event) => over || pressed || holds(event.relatedTarget) || (holds(event.target) && event.relatedTarget === source) || hide());
  window.addEventListener("pointerdown", (event) => {
    if (!holds(event.target)) return;
    pressed = true;
    event.stopImmediatePropagation();
  }, true);
  window.addEventListener("pointerup", (event) => {
    if (!pressed) return;
    pressed = false;
    point(event.target);
  }, true);
  window.addEventListener("pointercancel", () => (pressed = false), true);
  window.addEventListener("keydown", keyed, true);
  window.addEventListener("scroll", (event) => holds(event.target) || engaged() || awaited() || hide(), { capture: true, passive: true });
  window.addEventListener("hashchange", hide);
  window.addEventListener("popstate", hide);
  return hide;
}
