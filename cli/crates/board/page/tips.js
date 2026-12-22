import { h } from "./dom.js";

const WAIT = 400;
const WARM = 300;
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

export function wholeOf(target) {
  const text = target.querySelector(target.dataset.whole);
  return text && (text.scrollWidth > text.clientWidth || text.scrollHeight > text.clientHeight + 1) ? text.textContent : "";
}

const TOLD = "[data-tip], [data-whole]";
const saidOf = (target) => target.dataset.tip || (target.dataset.whole ? wholeOf(target) : "");

export function watchTips(root) {
  let shown = null;
  let element = null;
  let timer = 0;
  let hidden = 0;
  const gone = new MutationObserver(() => shown && !shown.isConnected && hide());

  function show(target, instant) {
    const said = target.isConnected ? saidOf(target) : "";
    if (!said) return hide();
    element?.remove();
    shown = target;
    const side = target.dataset.side || "bottom";
    const spot = tipAt(target.getBoundingClientRect(), side);
    const keys = (target.dataset.keys || "").split(" ").filter(Boolean);
    element = h(`div.tip.${side}${instant ? ".instant" : ""}`, { role: "tooltip", style: { left: `${spot.left}px`, top: `${spot.top}px` } }, h("span.tip-in", {}, said, keys.map((each) => h("kbd", {}, each))));
    document.body.append(element);
    const moved = within(element.getBoundingClientRect(), { width: window.innerWidth, height: window.innerHeight });
    if (moved.x || moved.y) Object.assign(element.style, { left: `${spot.left + moved.x}px`, top: `${spot.top + moved.y}px` });
    gone.observe(document.body, { childList: true, subtree: true });
  }

  function hide() {
    clearTimeout(timer);
    timer = 0;
    if (shown) hidden = Date.now();
    gone.disconnect();
    shown = null;
    element?.remove();
    element = null;
  }

  function ask(target) {
    clearTimeout(timer);
    if (shown === target) return;
    if (shown || Date.now() - hidden < WARM) return show(target, true);
    timer = setTimeout(() => show(target, false), WAIT);
  }

  root.addEventListener("pointerover", (event) => {
    if (event.pointerType === "touch") return;
    const target = event.target.closest?.(TOLD);
    if (target) ask(target);
    else if (shown || timer) hide();
  });
  root.addEventListener("pointerleave", hide);
  root.addEventListener("pointerdown", hide);
  root.addEventListener("focusin", (event) => {
    const target = event.target.closest?.(TOLD);
    if (target && event.target.matches(":focus-visible") && document.documentElement.dataset.by !== "hand") ask(target);
  });
  root.addEventListener("focusout", hide);
  window.addEventListener("keydown", (event) => event.key === "Escape" && hide());
  window.addEventListener("scroll", hide, { capture: true, passive: true });
  window.addEventListener("hashchange", hide);
  window.addEventListener("popstate", hide);
  return hide;
}
