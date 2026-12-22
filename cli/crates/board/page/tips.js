import { h } from "./dom.js";

const WAIT = 400;
const WARM = 300;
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
const textOf = (node) => (node.dataset?.full || node.textContent).trim();
const coded = (node) => /mono/i.test(getComputedStyle(node).fontFamily);

export function watchTips(root) {
  let shown = null;
  let element = null;
  let timer = 0;
  let hidden = 0;
  let pending = null;
  let words = "";
  let lost = 0;
  const gone = new MutationObserver(() => shown && !shown.isConnected && !lost && (lost = setTimeout(hide, LOST)));

  function told(target) {
    const holder = target.closest?.("[data-tip]");
    const { anchor, cuts } = cutsOf(target, root);
    const tip = holder?.dataset.tip || "";
    if (!cuts.length) return tip ? { anchor: holder, tip, cuts } : null;
    const known = cuts.some((node) => textOf(node).includes(tip));
    return { anchor: holder?.contains(anchor) ? holder : anchor, tip: known ? "" : tip, cuts };
  }

  function said({ tip, cuts, anchor }) {
    const keys = (anchor.dataset.keys || "").split(" ").filter(Boolean);
    if (!cuts.length) return h("span.tip-in", {}, tip, keys.map((each) => h("kbd", {}, each)));
    const parts = cuts.map((node) => h(`span.tip-part${coded(node) ? ".code" : ""}`, {}, textOf(node)));
    return h("span.tip-in.whole", {}, parts, tip ? h("span.tip-part.more", {}, tip) : null);
  }

  function show(found, instant) {
    const target = found.anchor;
    if (!target.isConnected) return hide();
    element?.remove();
    keep(found);
    const side = target.dataset.side || "bottom";
    const spot = tipAt(target.getBoundingClientRect(), side);
    element = h(`div.tip.${side}${instant ? ".instant" : ""}`, { role: "tooltip", style: { left: `${spot.left}px`, top: `${spot.top}px` } }, said(found));
    document.body.append(element);
    const moved = within(element.getBoundingClientRect(), { width: window.innerWidth, height: window.innerHeight });
    if (moved.x || moved.y) Object.assign(element.style, { left: `${spot.left + moved.x}px`, top: `${spot.top + moved.y}px` });
    gone.observe(document.body, { childList: true, subtree: true });
  }

  function keep(found) {
    clearTimeout(lost);
    lost = 0;
    shown = found.anchor;
    words = wordsOf(found);
  }

  function hide() {
    clearTimeout(timer);
    clearTimeout(lost);
    timer = lost = 0;
    pending = null;
    if (shown) hidden = Date.now();
    gone.disconnect();
    shown = null;
    element?.remove();
    element = null;
  }

  function due(tries) {
    if (pending.anchor.isConnected) return (timer = 0), show(pending, false);
    if (tries >= TRIES) return hide();
    timer = setTimeout(due, LOST / TRIES, tries + 1);
  }

  function ask(target) {
    const found = target && told(target);
    if (!found) return (shown || timer) && hide();
    if (shown && (shown === found.anchor || (!shown.isConnected && words === wordsOf(found)))) return keep(found);
    if (timer && !pending.anchor.isConnected && wordsOf(pending) === wordsOf(found)) return (pending = found);
    clearTimeout(timer);
    if (shown || Date.now() - hidden < WARM) return show(found, true);
    pending = found;
    timer = setTimeout(due, WAIT, 0);
  }

  function steered(event) {
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
    const id = document.activeElement?.getAttribute?.("aria-activedescendant");
    if (id) requestAnimationFrame(() => ask(document.getElementById(id)));
  }

  root.addEventListener("pointerover", (event) => {
    if (event.pointerType === "touch") return;
    ask(event.target);
  });
  root.addEventListener("pointerleave", hide);
  root.addEventListener("pointerdown", hide);
  root.addEventListener("focusin", (event) => {
    if (event.target.matches?.(":focus-visible") && document.documentElement.dataset.by !== "hand") ask(event.target);
  });
  root.addEventListener("focusout", hide);
  window.addEventListener("keydown", (event) => (event.key === "Escape" ? hide() : steered(event)));
  window.addEventListener("scroll", hide, { capture: true, passive: true });
  window.addEventListener("hashchange", hide);
  window.addEventListener("popstate", hide);
  return hide;
}
